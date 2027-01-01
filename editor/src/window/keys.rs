//! The keyboard: the shortcuts, the arrow keys between the menu's columns, and F3 through the edits.

use crate::*;

/// One step (`step` = -1 or 1) from `pos` in a list of `len` entries, kept inside the list; None when the list is
/// empty (a tab with no groups shown, a definition with no tabs).
pub(crate) fn step_in(len: usize, pos: usize, step: i32) -> Option<usize> {
    let last = len.checked_sub(1)?;
    Some((pos as i64 + step as i64).clamp(0, last as i64) as usize)
}

/// Which row of the TopBar roving toolbar currently holds keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TopBarRow {
    Row2,
    Row1,
}

/// Which TopBar Row 1 dropdown triggers are registered on the current frame (for menu mnemonics).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TopMenuTriggers {
    pub file: Option<egui::Id>,
    pub view: Option<egui::Id>,
    pub compare: Option<egui::Id>,
    pub base: Option<egui::Id>,
    pub slot_a: Option<egui::Id>,
    pub slot_b: Option<egui::Id>,
}

/// Active roving keyboard focus state inside the TopBar (`ArrowUp` from top edge or `F6` / `Shift+F6` / `F10`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TopBarFocusState {
    pub row: TopBarRow,
    pub idx: usize,
    pub active_id: Option<egui::Id>,
    pub return_focus: Focus,
    pub applied: bool,
}

/// Which of the menu columns the arrow keys move in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Focus {
    Tabs,
    Groups,
    Items,
    Detail,
}

/// What kind of secondary sub-pane the right Detail panel currently splits into (for spatial focus and status hints).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DetailSubKind {
    #[default]
    None,
    HybridParams,
    SubChoices,
    Categorized,
    Orientations,
    CustomPanel,
}

/// Active horizontal strip inside the middle Items pane (`Focus::Items`), supporting left/right keyboard stepping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ItemStrip {
    CrossView { idx: usize },
    CrossFilter { idx: usize },
    FnMode { fold_id: Vec<String>, idx: usize },
    CustomKeySurface { fold_id: Vec<String>, idx: usize },
}

/// The keyboard shortcuts (`App::shortcuts`), named once so the menus and Settings show the same keys.
pub(crate) const KEY_OPEN: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);

pub(crate) const KEY_SAVE: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);

pub(crate) const KEY_SAVE_AS: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::S);

pub(crate) const KEY_SAVE_ALL: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT), egui::Key::S);

pub(crate) const KEY_FIND: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F);

pub(crate) const KEY_CLOSE: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::W);

pub(crate) const KEY_READ: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::R);

pub(crate) const KEY_READ_ALT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT), egui::Key::R);

pub(crate) const KEY_WRITE: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::W);

pub(crate) const KEY_WRITE_ALT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT), egui::Key::W);

pub(crate) const KEY_CAMERA: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::K);

pub(crate) const KEY_MODE_EDIT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Num1);

pub(crate) const KEY_MODE_EDIT_ALT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::ALT, egui::Key::Num1);

pub(crate) const KEY_MODE_COMPARE: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Num2);

pub(crate) const KEY_MODE_COMPARE_ALT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::ALT, egui::Key::Num2);

pub(crate) const KEY_SWAP: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::U);

/// Menu-bar mnemonic shortcut (`⌃ ⌥ <Key>` on macOS so `⌥` never steals accent typing; `Alt+<Key>` on Windows/Linux).
pub(crate) fn menu_mnemonic_shortcut(is_mac: bool, key: egui::Key) -> egui::KeyboardShortcut {
    let mods = if is_mac {
        egui::Modifiers { alt: true, ctrl: true, shift: false, mac_cmd: false, command: false }
    } else {
        egui::Modifiers::ALT
    };
    egui::KeyboardShortcut::new(mods, key)
}

/// Consume a keyboard shortcut only when modifiers match `s.modifiers` strictly (so `⌘ W` never
/// swallows `⇧ ⌘ W` or `⌥ ⌘ W`, and `⌘ R` never swallows `⌥ ⌘ R`).
pub(crate) fn consume_exact_shortcut(ctx: &egui::Context, s: &egui::KeyboardShortcut) -> bool {
    ctx.input_mut(|i| {
        let at = i.events.iter().position(|e| {
            matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == s.logical_key && modifiers.matches_exact(s.modifiers))
        });
        at.map(|at| i.events.remove(at)).is_some()
    })
}

pub(crate) const KEY_SETTINGS: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Comma);

pub(crate) const KEY_UNDO: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);

pub(crate) const KEY_REDO: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::Z);

/// Collapse all, in Edit and Compare (`App::fold_all`): Cmd/Ctrl+Shift+↑, the page's too. Arrows sit in the same place
/// on every keyboard layout; the editor has no other use for them with these modifiers, and outside a text field (which
/// keeps them for selecting) no browser or desktop it runs on is known to take them.
pub(crate) const KEY_COLLAPSE_ALL: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::ArrowUp);

/// Expand all, in Edit and Compare (`App::fold_all`): Cmd/Ctrl+Shift+↓, the page's too.
pub(crate) const KEY_EXPAND_ALL: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::ArrowDown);

/// Toggle the left Tabs column between full labels and the Sony-style compact icon rail (`Cmd/Ctrl+\`).
pub(crate) const KEY_TOGGLE_RAIL: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Backslash);

/// Toggle the left Groups column between full names and the Sony-style numbered badge rail (`Cmd/Ctrl+Shift+\`).
pub(crate) const KEY_TOGGLE_GROUPS_RAIL: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::Backslash);

/// Whether `ctx` targets an Apple OS (`Mac` or `IOS`) for keyboard shortcut presentation.
pub(crate) fn is_mac_os(ctx: &egui::Context) -> bool {
    matches!(ctx.os(), egui::os::OperatingSystem::Mac | egui::os::OperatingSystem::IOS)
}

fn shortcut_key_label(key: egui::Key) -> &'static str {
    match key {
        egui::Key::ArrowUp => "↑",
        egui::Key::ArrowDown => "↓",
        egui::Key::ArrowLeft => "←",
        egui::Key::ArrowRight => "→",
        egui::Key::Comma => ",",
        egui::Key::Period => ".",
        egui::Key::Minus => "−",
        egui::Key::Plus => "+",
        egui::Key::Equals => "=",
        egui::Key::Slash => "/",
        egui::Key::Semicolon => ";",
        egui::Key::Colon => ":",
        egui::Key::OpenBracket => "[",
        egui::Key::CloseBracket => "]",
        egui::Key::Backslash => "\\",
        _ => key.name(),
    }
}

/// Format `shortcut` for display using spaced Apple symbols on macOS (`⌘ O`, `⇧ ⌘ S`, `⌥ ⌘ S`, `⇧ ⌘ ↑`)
/// and standard `Ctrl+...` names on Windows and Linux (`Ctrl+O`, `Ctrl+Shift+S`, `Ctrl+Alt+S`, `Ctrl+Shift+↑`).
pub(crate) fn format_shortcut_for_os(shortcut: &egui::KeyboardShortcut, is_mac: bool) -> String {
    let m = shortcut.modifiers;
    let mut parts: Vec<&str> = Vec::with_capacity(5);
    if is_mac {
        if m.ctrl { parts.push("⌃"); }
        if m.alt { parts.push("⌥"); }
        if m.shift { parts.push("⇧"); }
        if m.mac_cmd || m.command { parts.push("⌘"); }
        parts.push(shortcut_key_label(shortcut.logical_key));
        parts.join(" ")
    } else {
        if m.ctrl || m.command { parts.push("Ctrl"); }
        if m.alt { parts.push("Alt"); }
        if m.shift { parts.push("Shift"); }
        parts.push(shortcut_key_label(shortcut.logical_key));
        parts.join("+")
    }
}

/// Format `shortcut` using the OS reported by `ctx`.
pub(crate) fn format_shortcut(ctx: &egui::Context, shortcut: &egui::KeyboardShortcut) -> String {
    format_shortcut_for_os(shortcut, is_mac_os(ctx))
}

/// A text field has the caret: the one focus that keeps the fold keys for itself. egui's `wants_keyboard_input` is true
/// for any control with the focus, a button reached by Tab or by a screen reader too.
pub(crate) fn typing(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

/// The search box's id (Edit and Compare have one each, never both on screen): Cmd/Ctrl+F focuses it.
pub(crate) const SEARCH_ID: &str = "search_box";

/// Consume exact-modifier-free key presses from `egui`'s event queue so modified shortcuts (`Alt+Arrow`, `Shift+Arrow`,
/// `Cmd+Arrow`) pass through untouched.
fn take_plain_keys<const N: usize>(ctx: &egui::Context, targets: [egui::Key; N]) -> [bool; N] {
    ctx.input_mut(|i| {
        targets.map(|target| {
            let at = i.events.iter().position(|e| {
                matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == target && modifiers.is_none())
            });
            at.map(|at| i.events.remove(at)).is_some()
        })
    })
}

/// Consume `Tab` or `Shift+Tab` for pane-to-pane navigation when no widget holds focus, cancelling
/// `egui`'s pending focus-direction traversal so `TopBar` controls do not steal focus on the first press.
fn consume_pane_tab(ctx: &egui::Context) -> (bool, bool) {
    let shift_tab = ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab));
    let plain_tab = !shift_tab && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab));
    if plain_tab || shift_tab {
        ctx.memory_mut(|m| {
            let dummy = egui::Id::new("camset_pane_tab_consume");
            m.interested_in_focus(dummy, egui::LayerId::new(egui::Order::Foreground, dummy));
            if let Some(f) = m.focused() {
                m.surrender_focus(f);
            }
        });
    }
    (plain_tab, shift_tab)
}

impl App {
    pub(crate) fn blocking_modal_open(&self) -> bool {
        self.pending.is_some()
            || self.def_replace.is_some()
            || self.copy_txn.untick_pending.is_some()
            || self.unsaved_ask.is_some()
            || (!self.recovered.is_empty() && !self.recovery_dismissed)
            || self.show_unchecked
            || self.show_draft_unlock
            || self.ftp.ftp_unlock.is_some()
            || self.ftp.ftp_save_prompt.is_some()
            || self.ftp.ftp_write_confirm
            || self.link_ui.connect_read_ask
    }

    pub(crate) fn modal_open(&self) -> bool {
        self.show_settings || self.link_ui.show_connect || self.link_ui.show_sdk_setup || self.show_history || self.show_backups || (self.show_samples && !self.on_welcome())
            || self.show_log || self.show_changes || self.link_ui.camera_report.is_some() || self.blocking_modal_open()
    }

    pub(crate) fn any_popup_or_menu_open(&self, ctx: &egui::Context) -> bool {
        self.had_popup_open_this_frame
            || any_bar_or_popup_open(ctx)
            || self.main_popup_id.get().is_some_and(|id| ctx.memory(|m| m.is_popup_open(id)))
            || self.cmp_mem.cmp_picker_id.get().is_some_and(|id| ctx.memory(|m| m.is_popup_open(id)))
    }

    pub(crate) fn enter_top_bar(&mut self, ctx: &egui::Context, row: TopBarRow, return_focus: Focus, via_arrow: bool) {
        let r1 = self.top_row1_ids.borrow().clone();
        let r2 = self.top_row2_ids.borrow().clone();
        let (target_row, active_id) = match row {
            TopBarRow::Row2 if !r2.is_empty() => (TopBarRow::Row2, r2.first().copied()),
            TopBarRow::Row2 if !r1.is_empty() => (TopBarRow::Row1, r1.first().copied()),
            TopBarRow::Row1 if !r1.is_empty() => (TopBarRow::Row1, r1.first().copied()),
            TopBarRow::Row1 if !r2.is_empty() => (TopBarRow::Row2, r2.first().copied()),
            _ => return,
        };
        self.top_bar_focus = Some(TopBarFocusState { row: target_row, idx: 0, active_id, return_focus, applied: false });
        self.top_bar_locked_id.set(None);
        self.top_bar_activate_id.set(None);
        self.nav_rail.menu_bar_focus = false;
        self.nav_rail.hover_suppressed_until_move = true;
        let arrow_now = via_arrow || ctx.input(|i| {
            [egui::Key::ArrowUp, egui::Key::ArrowDown, egui::Key::ArrowLeft, egui::Key::ArrowRight]
                .iter()
                .any(|&k| i.key_pressed(k))
        });
        self.apply_or_defer_top_bar_egui_focus(ctx, arrow_now);
    }

    /// Enter the TopBar anchored directly onto `target_id` inside `row` (used by `Cmd/Ctrl+F` and menu mnemonics).
    pub(crate) fn enter_top_bar_at(&mut self, ctx: &egui::Context, row: TopBarRow, target_id: egui::Id, return_focus: Focus) {
        let ids = match row {
            TopBarRow::Row1 => self.top_row1_ids.borrow().clone(),
            TopBarRow::Row2 => self.top_row2_ids.borrow().clone(),
        };
        let idx = ids.iter().position(|&id| id == target_id).unwrap_or(0);
        self.top_bar_focus = Some(TopBarFocusState {
            row,
            idx,
            active_id: Some(target_id),
            return_focus,
            applied: false,
        });
        self.top_bar_locked_id.set(None);
        self.top_bar_activate_id.set(None);
        self.nav_rail.menu_bar_focus = false;
        self.nav_rail.hover_suppressed_until_move = true;
        self.apply_or_defer_top_bar_egui_focus(ctx, false);
    }

    pub(crate) fn exit_top_bar(&mut self, ctx: &egui::Context) {
        let restored = self.top_bar_focus.take();
        self.top_bar_locked_id.set(None);
        self.top_bar_activate_id.set(None);
        self.nav_rail.menu_bar_focus = false;
        if let Some(tb) = restored {
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
            if tb.return_focus == Focus::Items && self.mode == Mode::Edit && self.view == View::Memories {
                self.enter_memories_pane(ctx);
            } else if tb.return_focus == Focus::Items && self.mode == Mode::Compare && !self.cmp_mem.compare_records {
                self.enter_compare_pane();
            } else {
                self.focus = tb.return_focus;
            }
        }
    }

    /// Exit the TopBar downward via `ArrowDown`, landing directly on the top workspace header bar
    /// (`Shooting Mode:` on Memories or Compare) when moving down into the workspace content area.
    fn exit_top_bar_down(&mut self, ctx: &egui::Context) {
        let was = self.top_bar_focus;
        self.exit_top_bar(ctx);
        let into_workspace = was.is_some_and(|tb| tb.return_focus != Focus::Tabs || tb.idx > 0);
        if into_workspace && self.mode == Mode::Edit && self.view == View::Memories {
            self.focus = Focus::Items;
            let rows_snap = self.cmp_mem.mem_bar_rows.borrow();
            if let Some(fr) = rows_snap.iter().position(|v| !v.is_empty()) {
                let col = self.cmp_mem.mem_saved_bar
                    .filter(|&(sr, _, _)| sr == fr)
                    .map(|(_, sc, _)| sc.min(rows_snap[fr].len().saturating_sub(1)))
                    .unwrap_or(0);
                self.cmp_mem.mem_bar_focus = Some((fr, col));
                self.cmp_mem.mem_bar_focus_id = rows_snap[fr].get(col).copied();
                self.cmp_mem.mem_last_in_table = false;
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
            } else if self.has_memories() {
                self.cmp_mem.mem_bar_focus = Some((0, 0));
                self.cmp_mem.mem_bar_focus_id = None;
                self.cmp_mem.mem_last_in_table = false;
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
            }
        } else if into_workspace && self.mode == Mode::Compare && !self.cmp_mem.compare_records {
            let rows_snap = self.cmp_mem.cmp_bar_rows.borrow();
            if let Some(fr) = rows_snap.iter().position(|v| !v.is_empty()) {
                self.focus = Focus::Items;
                let col = self.cmp_mem.cmp_saved_bar
                    .filter(|&(sr, _, _)| sr == fr)
                    .map(|(_, sc, _)| sc.min(rows_snap[fr].len().saturating_sub(1)))
                    .unwrap_or(0);
                self.cmp_mem.cmp_bar_focus = Some((fr, col));
                self.cmp_mem.cmp_bar_focus_id = rows_snap[fr].get(col).copied();
            }
        }
    }

    pub(crate) fn sync_top_bar_focus_after_ui(&mut self, ctx: &egui::Context) {
        self.top_bar_activate_id.set(None);
        if let Some(restored_tid) = crate::window::widgets::take_restored_menu_trigger(ctx) {
            let r1_pos = self.top_row1_ids.borrow().iter().position(|&id| id == restored_tid);
            let r2_pos = self.top_row2_ids.borrow().iter().position(|&id| id == restored_tid);
            let ret_focus = self.top_bar_focus.map_or(self.focus, |t| t.return_focus);
            if let Some(idx) = r1_pos {
                self.top_bar_focus = Some(TopBarFocusState {
                    row: TopBarRow::Row1,
                    idx,
                    active_id: Some(restored_tid),
                    return_focus: ret_focus,
                    applied: true,
                });
                self.nav_rail.hover_suppressed_until_move = true;
                self.focus_top_bar_slot(ctx);
            } else if let Some(idx) = r2_pos {
                self.top_bar_focus = Some(TopBarFocusState {
                    row: TopBarRow::Row2,
                    idx,
                    active_id: Some(restored_tid),
                    return_focus: ret_focus,
                    applied: true,
                });
                self.nav_rail.hover_suppressed_until_move = true;
                self.focus_top_bar_slot(ctx);
            }
        }
        if let Some(mut tb) = self.top_bar_focus {
            let ids = match tb.row {
                TopBarRow::Row1 => self.top_row1_ids.borrow(),
                TopBarRow::Row2 => self.top_row2_ids.borrow(),
            };
            if ids.is_empty() {
                return;
            }
            let search_id = egui::Id::new(SEARCH_ID);
            let clear_id = ctx.data(|d| d.get_temp::<Option<egui::Id>>(egui::Id::new("camset_clear_search_id")).flatten());
            if let Some(aid) = tb.active_id {
                if let Some(pos) = ids.iter().position(|&id| id == aid) {
                    tb.idx = pos;
                } else if clear_id == Some(aid) || (clear_id.is_none() && ids.contains(&search_id) && tb.row == TopBarRow::Row2 && self.search.is_empty()) {
                    if let Some(pos) = ids.iter().position(|&id| id == search_id) {
                        tb.idx = pos;
                    } else {
                        tb.idx = tb.idx.min(ids.len() - 1);
                    }
                } else {
                    let clamped = tb.idx.min(ids.len() - 1);
                    tb.idx = if ids[clamped] == search_id && ids.len() > 1 {
                        if clamped > 0 { clamped - 1 } else { clamped + 1 }
                    } else {
                        clamped
                    };
                }
            } else {
                tb.idx = tb.idx.min(ids.len() - 1);
            }
            tb.active_id = ids.get(tb.idx).copied();
            self.top_bar_focus = Some(tb);
        }
    }

    fn apply_or_defer_top_bar_egui_focus(&mut self, ctx: &egui::Context, arrow_unlocked_this_frame: bool) {
        const TOP_BAR_LOCK_FILTER: egui::EventFilter = egui::EventFilter {
            tab: false,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: true,
        };
        let Some(mut tb) = self.top_bar_focus else { return };
        let ids = match tb.row {
            TopBarRow::Row1 => self.top_row1_ids.borrow().clone(),
            TopBarRow::Row2 => self.top_row2_ids.borrow().clone(),
        };
        if ids.is_empty() {
            ctx.request_repaint();
            return;
        }
        tb.idx = tb.idx.min(ids.len() - 1);
        let target_id = ids[tb.idx];
        tb.active_id = Some(target_id);
        tb.applied = true;
        self.top_bar_focus = Some(tb);
        let search_id = egui::Id::new(SEARCH_ID);
        if target_id == search_id {
            ctx.memory_mut(|m| m.request_focus(search_id));
            self.top_bar_locked_id.set(None);
            if arrow_unlocked_this_frame {
                ctx.request_repaint();
            }
            return;
        }
        if arrow_unlocked_this_frame {
            // `egui::Memory::begin_pass` already armed `focus_direction` from an unlocked arrow key;
            // surrender widget focus so `end_pass` is a no-op, then request & lock `target_id` next frame.
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
            self.top_bar_locked_id.set(None);
            ctx.request_repaint();
            return;
        }
        let (cur_focused, had_last) = ctx.memory(|m| (m.focused(), m.had_focus_last_frame(target_id)));
        if cur_focused != Some(target_id) {
            ctx.memory_mut(|m| m.request_focus(target_id));
            self.top_bar_locked_id.set(None);
            ctx.request_repaint();
        } else if had_last {
            ctx.memory_mut(|m| m.set_focus_lock_filter(target_id, TOP_BAR_LOCK_FILTER));
            self.top_bar_locked_id.set(Some(target_id));
        } else {
            ctx.request_repaint();
        }
    }

    fn focus_top_bar_slot(&mut self, ctx: &egui::Context) {
        self.apply_or_defer_top_bar_egui_focus(ctx, false);
    }

    /// Handle roving toolbar navigation when `self.top_bar_focus` is active (`ArrowLeft`/`ArrowRight`,
    /// `ArrowUp` Row2->Row1, `ArrowDown` opens menu triggers or Row1->Row2->workspace, `Home`/`End`, `Escape`).
    fn top_bar_keyboard_nav(&mut self, ctx: &egui::Context) -> bool {
        let Some(mut tb) = self.top_bar_focus else { return false };
        if self.any_popup_or_menu_open(ctx) {
            return true;
        }
        let cur_focused = ctx.memory(|m| m.focused());
        let was_locked = cur_focused.is_some() && self.top_bar_locked_id.get() == cur_focused;
        let any_arrow_raw = ctx.input(|i| {
            [egui::Key::ArrowLeft, egui::Key::ArrowRight, egui::Key::ArrowUp, egui::Key::ArrowDown]
                .iter()
                .any(|&k| i.key_pressed(k))
        });
        let arrow_unlocked = any_arrow_raw && !was_locked;
        let ids_now = match tb.row {
            TopBarRow::Row1 => self.top_row1_ids.borrow().clone(),
            TopBarRow::Row2 => self.top_row2_ids.borrow().clone(),
        };
        let focused_id = ids_now.get(tb.idx).copied();
        let search_id = egui::Id::new(SEARCH_ID);
        let search_focused = cur_focused == Some(search_id);
        let [esc] = take_plain_keys(ctx, [egui::Key::Escape]);
        if esc {
            if search_focused && !self.search.is_empty() {
                self.search.clear();
                ctx.memory_mut(|m| m.surrender_focus(search_id));
                if self.view == View::Search {
                    self.view = View::Main;
                }
            }
            self.exit_top_bar(ctx);
            return true;
        }
        if search_focused && !self.search.is_empty() {
            let [up, down] = take_plain_keys(ctx, [egui::Key::ArrowUp, egui::Key::ArrowDown]);
            if up && tb.row == TopBarRow::Row2 && !self.top_row1_ids.borrow().is_empty() {
                tb.row = TopBarRow::Row1;
                tb.idx = 0;
                tb.active_id = self.top_row1_ids.borrow().first().copied();
                self.top_bar_focus = Some(tb);
                self.apply_or_defer_top_bar_egui_focus(ctx, arrow_unlocked);
                return true;
            }
            if down {
                self.exit_top_bar_down(ctx);
                return true;
            }
            return true;
        }
        let [left, right, up, down, home, end] = take_plain_keys(
            ctx,
            [
                egui::Key::ArrowLeft,
                egui::Key::ArrowRight,
                egui::Key::ArrowUp,
                egui::Key::ArrowDown,
                egui::Key::Home,
                egui::Key::End,
            ],
        );
        let len = ids_now.len();
        if left && len > 0 {
            tb.idx = tb.idx.saturating_sub(1);
            tb.active_id = ids_now.get(tb.idx).copied();
            self.top_bar_focus = Some(tb);
        } else if right && len > 0 {
            tb.idx = (tb.idx + 1).min(len - 1);
            tb.active_id = ids_now.get(tb.idx).copied();
            self.top_bar_focus = Some(tb);
        } else if home && len > 0 {
            tb.idx = 0;
            tb.active_id = ids_now.first().copied();
            self.top_bar_focus = Some(tb);
        } else if end && len > 0 {
            tb.idx = len - 1;
            tb.active_id = ids_now.get(tb.idx).copied();
            self.top_bar_focus = Some(tb);
        } else if up {
            if tb.row == TopBarRow::Row2 && !self.top_row1_ids.borrow().is_empty() {
                tb.row = TopBarRow::Row1;
                tb.idx = 0;
                tb.active_id = self.top_row1_ids.borrow().first().copied();
                self.top_bar_focus = Some(tb);
            }
        } else if down {
            if let Some(fid) = focused_id.filter(|&id| crate::window::widgets::is_menu_trigger(ctx, id)) {
                crate::window::widgets::request_open_menu_trigger(ctx, fid);
                return true;
            }
            if tb.row == TopBarRow::Row1 && !self.top_row2_ids.borrow().is_empty() {
                tb.row = TopBarRow::Row2;
                tb.idx = 0;
                tb.active_id = self.top_row2_ids.borrow().first().copied();
                self.top_bar_focus = Some(tb);
            } else {
                self.exit_top_bar_down(ctx);
                return true;
            }
        }
        let active_id = self.top_bar_focus.and_then(|t| match t.row {
            TopBarRow::Row1 => self.top_row1_ids.borrow().get(t.idx).copied(),
            TopBarRow::Row2 => self.top_row2_ids.borrow().get(t.idx).copied(),
        });
        if let Some(tid) = active_id.filter(|&id| id != search_id && cur_focused != Some(id)) {
            let [enter, space] = take_plain_keys(ctx, [egui::Key::Enter, egui::Key::Space]);
            if enter || space {
                self.top_bar_activate_id.set(Some(tid));
            }
        }
        self.apply_or_defer_top_bar_egui_focus(ctx, arrow_unlocked);
        true
    }

    fn handle_cmp_picker_keys(&mut self, ctx: &egui::Context) -> bool {
        if let Some(id) = self.cmp_mem.cmp_picker_id.get() {
            if !ctx.memory(|m| m.is_popup_open(id)) {
                self.cmp_mem.cmp_picker_id.set(None);
            }
        }
        if self.cmp_mem.cmp_picker_id.get().is_none() {
            return false;
        }
        if take_plain_keys(ctx, [egui::Key::Escape])[0] {
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
                m.close_popup();
            });
            self.cmp_mem.cmp_picker_id.set(None);
            self.detail_nav.detail_cursor.set(None);
            return true;
        }
        if !typing(ctx) {
            let [up, down, left, right, enter, space] = take_plain_keys(
                ctx,
                [
                    egui::Key::ArrowUp,
                    egui::Key::ArrowDown,
                    egui::Key::ArrowLeft,
                    egui::Key::ArrowRight,
                    egui::Key::Enter,
                    egui::Key::Space,
                ],
            );
            if up {
                self.detail_nav.detail_key_step.set(self.detail_nav.detail_key_step.get() - 1);
                self.detail_nav.detail_scroll_cursor.set(true);
            }
            if down {
                self.detail_nav.detail_key_step.set(self.detail_nav.detail_key_step.get() + 1);
                self.detail_nav.detail_scroll_cursor.set(true);
            }
            if left {
                self.cmp_mem.cmp_picker_x_step.set(self.cmp_mem.cmp_picker_x_step.get() - 1);
            }
            if right {
                self.cmp_mem.cmp_picker_x_step.set(self.cmp_mem.cmp_picker_x_step.get() + 1);
            }
            if enter || space {
                self.detail_nav.detail_key_activate.set(true);
            }
        }
        true
    }

    fn active_group_is_family(&self, tab: &str) -> bool {
        self.group.as_ref().is_some_and(|g| {
            self.tab_groups(tab).into_iter().any(|(name, family, _)| name == *g && family)
        })
    }

    /// Arrow keys and `Tab` / `Shift+Tab` pane traversal in Edit mode (`Focus::Tabs` ↔ `Groups` ↔ `Items` ↔ `Detail`).
    pub(crate) fn keyboard_nav(&mut self, ctx: &egui::Context) {
        self.detail_nav.detail_custom_arrow_frame.set(false);
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.nav_rail.show_collapsed_pill = false;
        }
        let nav_key = !typing(ctx) && ctx.input(|i| {
            i.key_pressed(egui::Key::ArrowLeft)
                || i.key_pressed(egui::Key::ArrowRight)
                || i.key_pressed(egui::Key::ArrowUp)
                || i.key_pressed(egui::Key::ArrowDown)
                || i.key_pressed(egui::Key::Tab)
                || i.key_pressed(egui::Key::Enter)
                || i.key_pressed(egui::Key::Space)
        });
        self.keyboard_nav_inner(ctx);
        if nav_key {
            self.nav_rail.hover_suppressed_until_move = true;
            match self.focus {
                Focus::Tabs => {
                    self.nav_rail.kbd_expand_tabs = self.tabs_rail_mode(ctx) == RailMode::AutoExpand;
                    self.nav_rail.kbd_expand_groups = false;
                    self.nav_rail.show_collapsed_pill = self.tabs_rail_mode(ctx) == RailMode::PinnedCollapsed && !self.nav_rail.menu_bar_focus;
                }
                Focus::Groups => {
                    self.nav_rail.kbd_expand_groups = self.groups_rail_mode(ctx) == RailMode::AutoExpand;
                    self.nav_rail.kbd_expand_tabs = false;
                    self.nav_rail.hover_expand_tabs = false;
                    self.nav_rail.tabs_enter_at = None;
                    self.nav_rail.tabs_leave_at = None;
                    self.nav_rail.show_collapsed_pill = self.groups_rail_mode(ctx) == RailMode::PinnedCollapsed;
                }
                Focus::Items | Focus::Detail => {
                    self.dismiss_rail_flyouts();
                    self.nav_rail.hover_saved_focus = None;
                    self.nav_rail.show_collapsed_pill = false;
                }
            }
        }
    }

    fn keyboard_nav_inner(&mut self, ctx: &egui::Context) {
        if self.modal_open() {
            return;
        }
        if self.handle_cmp_picker_keys(ctx) {
            return;
        }
        if self.top_bar_focus.is_some() {
            if self.any_popup_or_menu_open(ctx) {
                return;
            }
            let clicked_elsewhere = ctx.input(|i| i.pointer.any_pressed());
            if clicked_elsewhere {
                let search_id = egui::Id::new(SEARCH_ID);
                if ctx.memory(|m| m.focused()) != Some(search_id) {
                    self.release_non_text_focus(ctx);
                }
                self.top_bar_focus = None;
                self.top_bar_locked_id.set(None);
                self.top_bar_activate_id.set(None);
            } else if self.top_bar_keyboard_nav(ctx) {
                return;
            }
        }
        if self.mode == Mode::Compare {
            self.compare_keyboard_nav(ctx);
            return;
        }
        if self.mode == Mode::Edit && self.view == View::Main && !self.modal_open() {
            if let Some(id) = self.main_popup_id.get() {
                if !ctx.memory(|m| m.is_popup_open(id)) {
                    self.main_popup_id.set(None);
                    self.main_popup_cursor.set(None);
                } else {
                    if take_plain_keys(ctx, [egui::Key::Escape])[0] {
                        ctx.memory_mut(|m| {
                            if let Some(f) = m.focused() {
                                m.surrender_focus(f);
                            }
                            m.close_popup();
                        });
                        self.main_popup_id.set(None);
                        self.main_popup_cursor.set(None);
                        return;
                    }
                    if typing(ctx) {
                        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                            self.main_key_activate.set(true);
                        }
                    } else {
                        let [up, down, enter, space] = take_plain_keys(
                            ctx,
                            [egui::Key::ArrowUp, egui::Key::ArrowDown, egui::Key::Enter, egui::Key::Space],
                        );
                        if up {
                            self.main_popup_step.set(self.main_popup_step.get() - 1);
                        }
                        if down {
                            self.main_popup_step.set(self.main_popup_step.get() + 1);
                        }
                        if enter || space {
                            self.main_key_activate.set(true);
                        }
                    }
                    return;
                }
            }
        }
        if self.on_welcome()
            && !self.modal_open()
            && !typing(ctx)
            && !self.any_popup_or_menu_open(ctx)
        {
            let (n_cards, n_recent, n_samples) = self.welcome_counts();
            let total = n_cards + n_recent + n_samples;
            if total == 0 {
                return;
            }
            let (plain_tab, shift_tab) = consume_pane_tab(ctx);
            let [left, right, up, down] = take_plain_keys(
                ctx,
                [egui::Key::ArrowLeft, egui::Key::ArrowRight, egui::Key::ArrowUp, egui::Key::ArrowDown],
            );
            let mut cur = self.welcome_idx.min(total - 1);
            let mut moved = false;
            if plain_tab {
                cur = (cur + 1) % total;
                moved = true;
            } else if shift_tab {
                cur = (cur + total - 1) % total;
                moved = true;
            } else if cur < n_cards {
                if left {
                    cur = cur.saturating_sub(1);
                    moved = true;
                } else if right {
                    cur = (cur + 1).min(n_cards - 1);
                    moved = true;
                } else if down {
                    if n_recent > 0 {
                        cur = n_cards;
                    } else if n_samples > 0 {
                        cur = n_cards + n_recent;
                    }
                    moved = true;
                }
            } else if cur < n_cards + n_recent {
                if up {
                    cur = if cur == n_cards { 0 } else { cur - 1 };
                    moved = true;
                } else if down {
                    cur = (cur + 1).min(n_cards + n_recent - 1);
                    moved = true;
                } else if right && n_samples > 0 {
                    cur = n_cards + n_recent + (cur - n_cards).min(n_samples - 1);
                    moved = true;
                }
            } else if up {
                cur = if cur == n_cards + n_recent { n_cards - 1 } else { cur - 1 };
                moved = true;
            } else if down {
                cur = (cur + 1).min(total - 1);
                moved = true;
            } else if left && n_recent > 0 {
                cur = n_cards + (cur - (n_cards + n_recent)).min(n_recent - 1);
                moved = true;
            }
            if moved {
                self.welcome_idx = cur;
                self.release_non_text_focus(ctx);
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("welcome_scroll_focus"), true));
            }
            if (ctx.memory(|m| m.focused().is_none()) || self.top_mode_focused(ctx))
                && ctx.input_mut(|i| {
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                })
            {
                self.release_non_text_focus(ctx);
                self.welcome_activate.set(true);
            }
            return;
        }
        if self.mode != Mode::Edit
            || (self.doc.is_none() && self.ftp.ftp_doc.is_none())
            || self.modal_open()
            || typing(ctx)
            || self.any_popup_or_menu_open(ctx)
        {
            return;
        }
        let tab = match self.view.clone() {
            View::Tab(t) => Some(t),
            _ => None,
        };
        let is_all = self.view == View::All;
        let has_detail_pane = tab.is_some() || is_all;
        if !has_detail_pane && matches!(self.focus, Focus::Groups | Focus::Detail) {
            self.focus = Focus::Items;
        }
        if is_all && self.focus == Focus::Groups {
            self.focus = Focus::Items;
        }
        if self.focus != Focus::Items {
            self.items_has_grid_row.set(false);
        }
        let in_custom_detail = self.focus == Focus::Detail
            && self.detail_nav.detail_sub_kind.get() == DetailSubKind::CustomPanel;
        let (left, right, up, down, val_minus, val_plus) = ctx.input(|i| {
            if i.modifiers.alt || i.modifiers.command || i.modifiers.ctrl {
                (false, false, false, false, false, false)
            } else {
                (
                    i.key_pressed(egui::Key::ArrowLeft),
                    i.key_pressed(egui::Key::ArrowRight),
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::Minus) || i.key_pressed(egui::Key::OpenBracket),
                    i.key_pressed(egui::Key::Equals) || i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::CloseBracket),
                )
            }
        });
        if !in_custom_detail && (left || right || up || down || val_minus || val_plus) {
            self.keep_or_release_top_mode_focus(ctx);
        }
        // Single-content sidebar views (`Main`, `MyMenu`, `Search`, `Memories`, `Changes`, `Unmapped`, `Records`, `Ftp`):
        // 2-pane traversal between the Menu (`Focus::Tabs`) and the right content pane (`Focus::Items`),
        // with full arrow-key item navigation inside `Main` and `MyMenu` when `Focus::Items` is active.
        if !has_detail_pane {
            if ctx.memory(|m| m.focused().is_none()) || self.top_mode_focused(ctx) {
                let (plain_tab, shift_tab) = consume_pane_tab(ctx);
                if plain_tab || shift_tab {
                    self.keep_or_release_top_mode_focus(ctx);
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                    if self.focus == Focus::Tabs {
                        match self.view {
                            View::Memories => self.enter_memories_pane(ctx),
                            View::Main => {
                                self.focus = Focus::Items;
                                self.ensure_single_pane_selection();
                                let scroll_key = if self.main_row_idx.is_some() { "main_row_scroll_focus" } else { "main_scroll_focus" };
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new(scroll_key), true));
                            }
                            View::MyMenu => {
                                self.focus = Focus::Items;
                                self.ensure_single_pane_selection();
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mymenu_scroll_focus"), true));
                            }
                            _ => {
                                self.focus = Focus::Items;
                                self.ensure_single_pane_selection();
                            }
                        }
                    } else {
                        if self.view == View::Memories {
                            self.leave_memories_pane();
                        }
                        self.focus = Focus::Tabs;
                    }
                    return;
                }
            }
            match &self.view {
                View::Main => {
                    let tiles = self.main_active_tiles();
                    if self.focus == Focus::Tabs {
                        if right {
                            let _ = take_plain_keys(ctx, [egui::Key::ArrowRight]);
                            self.item_strip = None;
                            self.items_has_grid_row.set(false);
                            self.focus = Focus::Items;
                            self.ensure_single_pane_selection();
                            let scroll_key = if self.main_row_idx.is_some() { "main_row_scroll_focus" } else { "main_scroll_focus" };
                            ctx.data_mut(|d| d.insert_temp(egui::Id::new(scroll_key), true));
                        }
                        return;
                    }
                    if left || right || up || down {
                        let _ = take_plain_keys(
                            ctx,
                            [egui::Key::ArrowLeft, egui::Key::ArrowRight, egui::Key::ArrowUp, egui::Key::ArrowDown],
                        );
                    }
                    let (at, _) = self.main_tile_choices();
                    let tile_set_name = self
                        .schema
                        .camera
                        .main_tiles
                        .as_ref()
                        .and_then(|t| t.0.get(at).or_else(|| t.0.first()))
                        .map(|s| s.name.as_str());
                    let bottom_rows = self
                        .doc
                        .as_ref()
                        .map(|doc| self.main_bottom_rows(doc, self.target, tile_set_name, &tiles))
                        .unwrap_or_default();
                    let activate = (ctx.memory(|m| m.focused().is_none()) || self.top_mode_focused(ctx))
                        && ctx.input_mut(|i| {
                            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                                || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                        });
                    if activate {
                        self.keep_or_release_top_mode_focus(ctx);
                    }
                    let val_step = if val_plus { 1 } else if val_minus { -1 } else { 0 };
                    if let Some(r_raw) = self.main_row_idx {
                        if bottom_rows.is_empty() {
                            self.main_row_idx = None;
                        } else {
                            let r = r_raw.min(bottom_rows.len() - 1);
                            self.main_row_idx = Some(r);
                            if down {
                                if r + 1 < bottom_rows.len() {
                                    self.main_row_idx = Some(r + 1);
                                    self.main_mr_idx = 0;
                                    self.main_focus = Some(bottom_rows[r + 1].caption().to_string());
                                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("main_row_scroll_focus"), true));
                                }
                                return;
                            }
                            if up {
                                if r > 0 {
                                    self.main_row_idx = Some(r - 1);
                                    self.main_mr_idx = 0;
                                    self.main_focus = Some(bottom_rows[r - 1].caption().to_string());
                                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("main_row_scroll_focus"), true));
                                } else {
                                    self.main_row_idx = None;
                                    if !tiles.is_empty() {
                                        let layout = crate::pages::main_page::layout_main_tiles(&tiles);
                                        let max_row = layout.slots.last().map_or(0, |s| s.visual_row);
                                        let return_idx = self
                                            .main_last_tile_idx
                                            .filter(|&i| layout.slots.get(i).is_some_and(|s| s.visual_row == max_row))
                                            .or_else(|| layout.slots.iter().find(|s| s.visual_row == max_row).map(|s| s.index))
                                            .unwrap_or(0);
                                        self.main_focus = Some(tiles[return_idx].caption.clone());
                                        ctx.data_mut(|d| d.insert_temp(egui::Id::new("main_scroll_focus"), true));
                                    }
                                }
                                return;
                            }
                            match &bottom_rows[r] {
                                crate::pages::main_page::MainBottomRow::MrRecall { info, .. } => {
                                    let n_pills = 1 + info.mr_slots.len() + usize::from(self.has_memories());
                                    if left {
                                        if self.main_mr_idx > 0 {
                                            self.main_mr_idx -= 1;
                                        } else {
                                            self.focus = Focus::Tabs;
                                        }
                                    } else if right && n_pills > 0 {
                                        self.main_mr_idx = (self.main_mr_idx + 1).min(n_pills - 1);
                                    } else if activate {
                                        self.main_key_activate.set(true);
                                    }
                                }
                                crate::pages::main_page::MainBottomRow::Setting { .. }
                                | crate::pages::main_page::MainBottomRow::Fraction { .. } => {
                                    if left {
                                        self.focus = Focus::Tabs;
                                    } else if right || activate {
                                        self.main_key_activate.set(true);
                                    } else if val_step != 0 {
                                        self.main_key_val_step.set(val_step);
                                    }
                                }
                            }
                            return;
                        }
                    }
                    let cur = tiles.iter().position(|t| self.main_focus.as_deref() == Some(t.caption.as_str()));
                    if val_step != 0 {
                        self.main_key_val_step.set(val_step);
                    }
                    if activate {
                        self.main_key_activate.set(true);
                    }
                    if down && !bottom_rows.is_empty() && !tiles.is_empty() {
                        let layout = crate::pages::main_page::layout_main_tiles(&tiles);
                        let max_row = layout.slots.last().map_or(0, |s| s.visual_row);
                        if cur.is_some_and(|i| layout.slots.get(i).is_some_and(|s| s.visual_row >= max_row)) {
                            self.main_last_tile_idx = cur;
                            self.main_row_idx = Some(0);
                            self.main_mr_idx = 0;
                            self.main_focus = Some(bottom_rows[0].caption().to_string());
                            ctx.data_mut(|d| d.insert_temp(egui::Id::new("main_row_scroll_focus"), true));
                            return;
                        }
                    }
                    let dir = if left {
                        Some(crate::pages::main_page::MainNavDir::Left)
                    } else if right {
                        Some(crate::pages::main_page::MainNavDir::Right)
                    } else if down {
                        Some(crate::pages::main_page::MainNavDir::Down)
                    } else if up {
                        Some(crate::pages::main_page::MainNavDir::Up)
                    } else {
                        None
                    };
                    if let Some(dir) = dir {
                        match crate::pages::main_page::step_main_tile(&tiles, cur, dir) {
                            Some(next) => {
                                self.main_focus = Some(tiles[next].caption.clone());
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("main_scroll_focus"), true));
                            }
                            None if left => {
                                self.focus = Focus::Tabs;
                            }
                            None if up => {
                                self.enter_top_bar(ctx, TopBarRow::Row2, Focus::Items, true);
                            }
                            None => {}
                        }
                    }
                    return;
                }
                View::MyMenu => {
                    if self.focus == Focus::Tabs {
                        if right {
                            let _ = take_plain_keys(ctx, [egui::Key::ArrowRight]);
                            self.item_strip = None;
                            self.items_has_grid_row.set(false);
                            self.focus = Focus::Items;
                            self.ensure_single_pane_selection();
                            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mymenu_scroll_focus"), true));
                        }
                        return;
                    }
                    if left || up || down {
                        let _ = take_plain_keys(ctx, [egui::Key::ArrowLeft, egui::Key::ArrowUp, egui::Key::ArrowDown]);
                    }
                    if left {
                        self.focus = Focus::Tabs;
                        return;
                    }
                    if down || up {
                        self.step_mymenu_nav(ctx, if down { 1 } else { -1 });
                        return;
                    }
                    if ctx.memory(|m| m.focused().is_none())
                        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
                    {
                        self.activate_mymenu_selection();
                    }
                    return;
                }
                View::Memories => {
                    if self.focus == Focus::Tabs {
                        if right {
                            let _ = take_plain_keys(ctx, [egui::Key::ArrowRight]);
                            self.item_strip = None;
                            self.items_has_grid_row.set(false);
                            self.enter_memories_pane(ctx);
                        }
                        return;
                    }
                    if self.cmp_mem.cmp_picker_id.get().is_some() {
                        return;
                    }
                    let (home, end, enter_or_space) = ctx.input(|i| {
                        if i.modifiers.alt || i.modifiers.command || i.modifiers.ctrl {
                            (false, false, false)
                        } else {
                            (
                                i.key_pressed(egui::Key::Home),
                                i.key_pressed(egui::Key::End),
                                i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space),
                            )
                        }
                    });
                    if !(left || right || up || down || home || end || enter_or_space) {
                        return;
                    }
                    let _ = take_plain_keys(
                        ctx,
                        [
                            egui::Key::ArrowLeft,
                            egui::Key::ArrowRight,
                            egui::Key::ArrowUp,
                            egui::Key::ArrowDown,
                            egui::Key::Home,
                            egui::Key::End,
                            egui::Key::Enter,
                            egui::Key::Space,
                        ],
                    );
                    if let Some((mut r, mut c)) = self.cmp_mem.mem_bar_focus {
                        let rows_snap = self.cmp_mem.mem_bar_rows.borrow().clone();
                        let non_empty: Vec<usize> = rows_snap.iter().enumerate().filter_map(|(i, v)| (!v.is_empty()).then_some(i)).collect();
                        if non_empty.is_empty() {
                            return;
                        }
                        if rows_snap.get(r).is_none_or(Vec::is_empty) {
                            r = *non_empty.iter().min_by_key(|&&ri| ri.abs_diff(r)).unwrap();
                        }
                        let pos_r = non_empty.iter().position(|&x| x == r).unwrap_or(0);
                        let row_len = rows_snap[r].len();
                        c = c.min(row_len.saturating_sub(1));
                        if left {
                            if c > 0 {
                                c -= 1;
                                self.cmp_mem.mem_bar_focus = Some((r, c));
                                self.cmp_mem.mem_bar_focus_id = rows_snap[r].get(c).copied();
                                self.cmp_mem.mem_last_in_table = false;
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
                            } else {
                                self.leave_memories_pane();
                                self.focus = Focus::Tabs;
                            }
                        } else if right {
                            if c + 1 < row_len {
                                c += 1;
                                self.cmp_mem.mem_bar_focus = Some((r, c));
                                self.cmp_mem.mem_bar_focus_id = rows_snap[r].get(c).copied();
                                self.cmp_mem.mem_last_in_table = false;
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
                            }
                        } else if home {
                            self.cmp_mem.mem_bar_focus = Some((r, 0));
                            self.cmp_mem.mem_bar_focus_id = rows_snap[r].first().copied();
                            self.cmp_mem.mem_last_in_table = false;
                            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
                        } else if end {
                            let last_c = row_len.saturating_sub(1);
                            self.cmp_mem.mem_bar_focus = Some((r, last_c));
                            self.cmp_mem.mem_bar_focus_id = rows_snap[r].get(last_c).copied();
                            self.cmp_mem.mem_last_in_table = false;
                            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
                        } else if up {
                            if pos_r > 0 {
                                let prev_r = non_empty[pos_r - 1];
                                let prev_c = c.min(rows_snap[prev_r].len().saturating_sub(1));
                                self.cmp_mem.mem_bar_focus = Some((prev_r, prev_c));
                                self.cmp_mem.mem_bar_focus_id = rows_snap[prev_r].get(prev_c).copied();
                                self.cmp_mem.mem_last_in_table = false;
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
                            } else {
                                self.leave_memories_pane();
                                self.enter_top_bar(ctx, TopBarRow::Row2, Focus::Items, true);
                            }
                        } else if down {
                            if pos_r + 1 < non_empty.len() {
                                let next_r = non_empty[pos_r + 1];
                                let next_c = c.min(rows_snap[next_r].len().saturating_sub(1));
                                self.cmp_mem.mem_bar_focus = Some((next_r, next_c));
                                self.cmp_mem.mem_bar_focus_id = rows_snap[next_r].get(next_c).copied();
                                self.cmp_mem.mem_last_in_table = false;
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
                            } else if self.cmp_mem.mem_table_has_rows.get() {
                                self.cmp_mem.mem_bar_focus = None;
                                self.cmp_mem.mem_bar_focus_id = None;
                                self.cmp_mem.mem_saved_bar = None;
                                self.cmp_mem.mem_last_in_table = true;
                                self.cmp_mem.mem_enter_table = true;
                            }
                        } else if enter_or_space {
                            self.cmp_mem.mem_bar_activate.set(rows_snap[r].get(c).copied());
                        }
                        return;
                    }
                    if home {
                        if self.cmp_mem.mem_at_top_stop.get() || !self.cmp_mem.mem_table_has_rows.get() {
                            let rows_snap = self.cmp_mem.mem_bar_rows.borrow();
                            if let Some(fr) = rows_snap.iter().position(|v| !v.is_empty()) {
                                self.cmp_mem.mem_bar_focus = Some((fr, 0));
                                self.cmp_mem.mem_bar_focus_id = rows_snap[fr].first().copied();
                                self.cmp_mem.mem_last_in_table = false;
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
                                return;
                            }
                        } else {
                            self.cmp_mem.mem_enter_table = true;
                            return;
                        }
                    }
                    if up && (self.cmp_mem.mem_at_top_stop.get() || !self.cmp_mem.mem_table_has_rows.get()) {
                        let rows_snap = self.cmp_mem.mem_bar_rows.borrow();
                        if let Some(lr) = rows_snap.iter().rposition(|v| !v.is_empty()) {
                            self.cmp_mem.mem_bar_focus = Some((lr, 0));
                            self.cmp_mem.mem_bar_focus_id = rows_snap[lr].first().copied();
                            self.cmp_mem.mem_last_in_table = false;
                            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
                            return;
                        }
                    }
                    if left {
                        self.cmp_mem.mem_nav_x = -1;
                    } else if right {
                        self.cmp_mem.mem_nav_x = 1;
                    }
                    if up {
                        self.cmp_mem.mem_nav_y = -1;
                    } else if down {
                        self.cmp_mem.mem_nav_y = 1;
                    }
                    if enter_or_space {
                        self.cmp_mem.mem_nav_activate = true;
                    }
                    return;
                }
                _ => {
                    if left {
                        let _ = take_plain_keys(ctx, [egui::Key::ArrowLeft]);
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                        self.focus = Focus::Tabs;
                    } else if right {
                        let _ = take_plain_keys(ctx, [egui::Key::ArrowRight]);
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                        self.focus = Focus::Items;
                    }
                    return;
                }
            }
        }
        let in_family = tab.as_deref().is_some_and(|t| {
            matches!(self.sub_view, Some(GroupSubView::FamilyTable { .. })) || self.active_group_is_family(t)
        });
        // Linear Tab / Shift+Tab pane navigation when no text field holds focus (no focus trap inside Detail, CustomPanel, or TopBar).
        if ctx.memory(|m| m.focused().is_none()) || self.top_mode_focused(ctx) || in_custom_detail {
            let can_detail = if is_all {
                self.all_head.is_none() && (self.item.is_some() || self.item_head.is_some() || self.item_no_record.is_some())
            } else {
                !in_family && (
                    (self.item_head.is_none() && (self.item.is_some() || self.item_no_record.is_some()))
                    || self.item_head.as_ref().is_some_and(|p| tab.as_deref().is_some_and(|t| self.head_is_custom_entry(t, p)))
                )
            };
            let kind = self.detail_nav.detail_sub_kind.get();
            let has_sub = can_detail && !matches!(kind, DetailSubKind::None | DetailSubKind::CustomPanel);
            let (plain_tab, shift_tab) = consume_pane_tab(ctx);
            if plain_tab {
                self.keep_or_release_top_mode_focus(ctx);
                if in_custom_detail {
                    self.release_non_text_focus(ctx);
                }
                self.item_strip = None;
                self.items_has_grid_row.set(false);
                match self.focus {
                    Focus::Tabs => {
                        if is_all {
                            self.focus = Focus::Items;
                            self.all_scroll_to = true;
                        } else {
                            self.focus = Focus::Groups;
                        }
                    }
                    Focus::Groups => self.focus = Focus::Items,
                    Focus::Items => {
                        if can_detail {
                            self.release_non_text_focus(ctx);
                            self.focus = Focus::Detail;
                            self.detail_nav.detail_pane_sub.set(false);
                            self.detail_nav.detail_cursor.set(None);
                            self.detail_nav.detail_sub_cursor.set(None);
                            self.detail_nav.detail_custom_cursor.set(None);
                            self.detail_nav.detail_prev_widget.set(None);
                            self.detail_nav.detail_action_focus.set(None);
                            self.detail_nav.detail_scroll_cursor.set(true);
                        } else {
                            self.focus = Focus::Tabs;
                        }
                    }
                    Focus::Detail => {
                        if !self.detail_nav.detail_pane_sub.get() && has_sub {
                            self.detail_nav.detail_pane_sub.set(true);
                            if self.detail_nav.detail_sub_cursor.get().is_none() {
                                self.detail_nav.detail_sub_cursor.set(Some(0));
                            }
                            self.detail_nav.detail_sub_scroll.set(true);
                            self.detail_nav.detail_scroll_cursor.set(true);
                        } else {
                            self.focus = Focus::Tabs;
                            self.detail_nav.detail_pane_sub.set(false);
                            self.detail_nav.detail_cursor.set(None);
                            self.detail_nav.detail_sub_cursor.set(None);
                            self.detail_nav.detail_custom_cursor.set(None);
                            self.detail_nav.detail_prev_widget.set(None);
                            self.detail_nav.detail_action_focus.set(None);
                        }
                    }
                }
                return;
            }
            if shift_tab {
                self.keep_or_release_top_mode_focus(ctx);
                if in_custom_detail {
                    self.release_non_text_focus(ctx);
                }
                self.item_strip = None;
                self.items_has_grid_row.set(false);
                match self.focus {
                    Focus::Detail => {
                        if self.detail_nav.detail_pane_sub.get() {
                            self.detail_nav.detail_pane_sub.set(false);
                            if kind == DetailSubKind::Categorized {
                                self.detail_nav.detail_cursor.set(None);
                            }
                            self.detail_nav.detail_scroll_cursor.set(true);
                        } else {
                            self.focus = Focus::Items;
                            self.detail_nav.detail_pane_sub.set(false);
                            self.detail_nav.detail_cursor.set(None);
                            self.detail_nav.detail_sub_cursor.set(None);
                            self.detail_nav.detail_custom_cursor.set(None);
                            self.detail_nav.detail_prev_widget.set(None);
                            self.detail_nav.detail_action_focus.set(None);
                        }
                    }
                    Focus::Items => self.focus = if is_all { Focus::Tabs } else { Focus::Groups },
                    Focus::Groups => self.focus = Focus::Tabs,
                    Focus::Tabs => {
                        if has_sub {
                            self.release_non_text_focus(ctx);
                            self.focus = Focus::Detail;
                            self.detail_nav.detail_pane_sub.set(true);
                            if self.detail_nav.detail_sub_cursor.get().is_none() {
                                self.detail_nav.detail_sub_cursor.set(Some(0));
                            }
                            self.detail_nav.detail_sub_scroll.set(true);
                            self.detail_nav.detail_scroll_cursor.set(true);
                        } else if can_detail {
                            self.release_non_text_focus(ctx);
                            self.focus = Focus::Detail;
                            self.detail_nav.detail_pane_sub.set(false);
                            self.detail_nav.detail_cursor.set(None);
                            self.detail_nav.detail_sub_cursor.set(None);
                            self.detail_nav.detail_custom_cursor.set(None);
                            self.detail_nav.detail_prev_widget.set(None);
                            self.detail_nav.detail_action_focus.set(None);
                            self.detail_nav.detail_scroll_cursor.set(true);
                        } else {
                            self.focus = Focus::Items;
                            if is_all {
                                self.all_scroll_to = true;
                            }
                        }
                    }
                }
                return;
            }
        }
        // `View::All` (`All settings` in Edit mode): 3-pane navigation between Menu (Tabs) ↔ All settings (Items) ↔ Detail.
        if is_all && self.focus != Focus::Detail {
            let free = ctx.memory(|m| m.focused().is_none());
            if ctx.input(|i| i.modifiers.alt || i.modifiers.command || i.modifiers.ctrl) {
                return;
            }
            if self.focus == Focus::Tabs {
                let go_items = right || (free && take_plain_keys(ctx, [egui::Key::Enter])[0]);
                if go_items {
                    let _ = take_plain_keys(ctx, [egui::Key::ArrowRight]);
                    self.focus = Focus::Items;
                    self.all_scroll_to = true;
                }
                return;
            }
            if self.focus == Focus::Items {
                let [p_left, p_right, p_up, p_down, pg_up, pg_dn, home, end] = take_plain_keys(
                    ctx,
                    [
                        egui::Key::ArrowLeft,
                        egui::Key::ArrowRight,
                        egui::Key::ArrowUp,
                        egui::Key::ArrowDown,
                        egui::Key::PageUp,
                        egui::Key::PageDown,
                        egui::Key::Home,
                        egui::Key::End,
                    ],
                );
                let enter_or_space = free && {
                    let [enter, space] = take_plain_keys(ctx, [egui::Key::Enter, egui::Key::Space]);
                    enter || space
                };
                if p_up { self.all_nav_y = -1; }
                if p_down { self.all_nav_y = 1; }
                if pg_up { self.all_nav_y = -15; }
                if pg_dn { self.all_nav_y = 15; }
                if home { self.all_nav_y = i32::MIN; }
                if end { self.all_nav_y = i32::MAX; }
                if p_left || p_right || p_up || p_down || pg_up || pg_dn || home || end {
                    self.keep_or_release_top_mode_focus(ctx);
                }
                if let Some(key) = self.all_head.clone() {
                    if enter_or_space {
                        if !self.all_closed.remove(&key) {
                            self.all_closed.insert(key);
                        }
                    } else if p_left {
                        if !self.prefs.tree_fold_arrows() || self.all_closed.contains(&key) {
                            self.focus = Focus::Tabs;
                        } else {
                            self.all_closed.insert(key);
                        }
                    } else if p_right && !self.all_closed.remove(&key) {
                        self.all_nav_y = 1;
                    }
                } else if p_left {
                    self.focus = Focus::Tabs;
                } else if (p_right || enter_or_space) && (self.item.is_some() || self.item_head.is_some() || self.item_no_record.is_some()) {
                    self.release_non_text_focus(ctx);
                    self.focus = Focus::Detail;
                    self.item_strip = None;
                    self.detail_nav.detail_cursor.set(None);
                    self.detail_nav.detail_sub_cursor.set(None);
                    self.detail_nav.detail_custom_cursor.set(None);
                    self.detail_nav.detail_prev_widget.set(None);
                    self.detail_nav.detail_action_focus.set(None);
                    self.detail_nav.detail_scroll_cursor.set(true);
                    self.detail_nav.detail_pane_sub.set(false);
                }
                return;
            }
        }
        // In `Focus::Items`, handle horizontal strips, caret rows (enter child strip on Right), and 2D grids cleanly.
        if let (Focus::Items, Some(tab_name)) = (self.focus, tab.as_deref()) {
            if !matches!(self.sub_view, Some(GroupSubView::FamilyTable { .. })) {
                let free = ctx.memory(|m| m.focused().is_none());
                if self.item_strip.is_some() {
                    if left {
                        self.items_horiz_step = -1;
                        return;
                    }
                    if right {
                        self.items_horiz_step = 1;
                        return;
                    }
                    if free && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                        self.items_activate = true;
                        return;
                    }
                    // Up/Down remain available for `menu_handle_items_nav`.
                    return;
                }
                if let Some(path) = self.item_head.clone() {
                    if self.head_is_custom_entry(tab_name, &path) {
                        let enter = free && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) || i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
                        if right || enter {
                            let _ = take_plain_keys(ctx, [egui::Key::ArrowRight]);
                            self.release_non_text_focus(ctx);
                            self.focus = Focus::Detail;
                            self.item_strip = None;
                            self.detail_nav.detail_cursor.set(None);
                            self.detail_nav.detail_sub_cursor.set(None);
                            self.detail_nav.detail_custom_cursor.set(None);
                            self.detail_nav.detail_prev_widget.set(None);
                            self.detail_nav.detail_action_focus.set(None);
                            self.detail_nav.detail_pane_sub.set(false);
                            self.detail_nav.detail_scroll_cursor.set(true);
                            return;
                        }
                        if left {
                            let _ = take_plain_keys(ctx, [egui::Key::ArrowLeft]);
                            self.focus = Focus::Groups;
                            self.item_strip = None;
                            return;
                        }
                        return;
                    }
                    let group = self.group.clone().or_else(|| self.tab_groups(tab_name).first().map(|(g, _, _)| g.clone()));
                    if let Some(g) = group {
                        let fold_ids = if let Some((_, false, rows)) = self.tab_groups(tab_name).into_iter().find(|(n, _, _)| n == &g) {
                            let lines = self.view_lines(tab_name, &g, &rows);
                            self.heading_fold_ids(&lines, &rows, &path)
                        } else {
                            vec![path.clone()]
                        };
                        let keys: Vec<String> = fold_ids.iter().map(|fid| Self::fold_key(tab_name, &g, fid)).collect();
                        let folded = keys.iter().all(|k| self.folded.contains(k));
                        let toggle = free && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) || i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
                        if !self.prefs.tree_fold_arrows() && left {
                            self.focus = Focus::Groups;
                            self.item_strip = None;
                            return;
                        }
                        if toggle || (left && !folded) || (right && folded) {
                            if folded {
                                for k in &keys { self.folded.remove(k); }
                            } else {
                                for k in keys { self.folded.insert(k); }
                            }
                            self.remember_folds();
                            return;
                        }
                        if right && !folded {
                            self.items_horiz_step = 1;
                            return;
                        }
                        if left && folded {
                            self.focus = Focus::Groups;
                            self.item_strip = None;
                            return;
                        }
                    }
                }
                if self.items_has_grid_row.get() && (left || right) {
                    self.items_horiz_step = if right { 1 } else { -1 };
                    return;
                }
                let want_toggle = free && ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
                if self.sub_view.is_none() && self.camera_layout() && self.item_head.is_none() && (left || right || want_toggle) {
                    let group = self.group.clone().or_else(|| self.tab_groups(tab_name).first().map(|(g, _, _)| g.clone()));
                    if let Some(g) = group {
                        if let Some((_, false, rows)) = self.tab_groups(tab_name).into_iter().find(|(n, _, _)| n == &g) {
                            let lines = self.view_lines(tab_name, &g, &rows);
                            if let Some(cur) = Self::pick_row(&rows, self.item.as_ref(), self.item_key.as_ref()) {
                                let found_line = lines.iter().enumerate().find(|(li, l)| {
                                    matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if *index == cur && self.item_line == Some(*li))
                                }).or_else(|| lines.iter().enumerate().find(|(_, l)| {
                                    matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if *index == cur)
                                }));
                                if let Some((li, line)) = found_line {
                                    match line {
                                        Line::Row { .. } => {
                                            if let Some(fid) = menu_rows::own_row_fold_id(&lines, &rows, li) {
                                                if !self.camera_layout() || self.own_row_has_visible_clean_children(&lines, &rows, li) {
                                                    let key = Self::fold_key(tab_name, &g, &fid);
                                                    let folded = self.folded.contains(&key);
                                                    let toggle = want_toggle && ctx.input_mut(|i| {
                                                        i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                                                            || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                                                    });
                                                    if !self.prefs.tree_fold_arrows() && left {
                                                        self.focus = Focus::Groups;
                                                        self.item_strip = None;
                                                        return;
                                                    }
                                                    if toggle || (left && !folded) || (right && folded) {
                                                        if folded { self.folded.remove(&key); } else { self.folded.insert(key); }
                                                        self.remember_folds();
                                                        return;
                                                    }
                                                }
                                            }
                                        }
                                        Line::Screen { index, .. }
                                            if !self.camera_layout() || self.expert_hidden_settings() =>
                                        {
                                            let sc_key = Self::fold_key(tab_name, &g, &Self::screen_id(&rows[*index][0]));
                                            let is_open = self.folded.contains(&sc_key);
                                            let folded = !is_open;
                                            let toggle = want_toggle && ctx.input_mut(|i| {
                                                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                                                    || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                                            });
                                            if !self.prefs.tree_fold_arrows() && left {
                                                self.focus = Focus::Groups;
                                                self.item_strip = None;
                                                return;
                                            }
                                            if toggle || (left && !folded) || (right && folded) {
                                                if is_open { self.folded.remove(&sc_key); } else { self.folded.insert(sc_key); }
                                                self.remember_folds();
                                                return;
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if in_custom_detail {
            // Deterministic row-grouped 2D navigation over registered CustomPanel widgets (no ±45° cone traps,
            // no ghost seed ID, and no auto-focus trapping on DragValue/TextEdit).
            const ALL_LOCKED: egui::EventFilter = egui::EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            };
            let [p_left, p_right, p_up, p_down, p_home, p_end] = take_plain_keys(
                ctx,
                [
                    egui::Key::ArrowLeft,
                    egui::Key::ArrowRight,
                    egui::Key::ArrowUp,
                    egui::Key::ArrowDown,
                    egui::Key::Home,
                    egui::Key::End,
                ],
            );
            let any_arrow = p_left || p_right || p_up || p_down || p_home || p_end;
            if any_arrow {
                self.detail_nav.detail_custom_arrow_frame.set(true);
                self.release_non_text_focus(ctx);
                ctx.request_repaint();
            }
            let focused_now = ctx.memory(|m| m.focused());
            if let Some(fid) = focused_now {
                ctx.memory_mut(|m| m.set_focus_lock_filter(fid, ALL_LOCKED));
            }
            let widgets = crate::window::widgets::detail_custom_widgets(ctx);
            let rows = crate::window::widgets::group_detail_custom_rows(&widgets, self.detail_nav.detail_panel_rect.get());
            if rows.is_empty() {
                if p_left {
                    self.release_non_text_focus(ctx);
                    self.detail_nav.detail_prev_widget.set(None);
                    self.detail_nav.detail_custom_cursor.set(None);
                    self.detail_nav.detail_cursor.set(None);
                    self.detail_nav.detail_sub_cursor.set(None);
                    self.detail_nav.detail_action_focus.set(None);
                    self.detail_nav.detail_pane_sub.set(false);
                    self.focus = Focus::Items;
                }
                return;
            }
            let cur_id = self.detail_nav.detail_custom_cursor.get().or(focused_now);
            let (mut r_idx, mut c_idx) = cur_id
                .and_then(|cid| {
                    rows.iter().enumerate().find_map(|(ri, row)| {
                        row.iter().position(|w| w.id == cid).map(|ci| (ri, ci))
                    })
                })
                .unwrap_or((0, 0));
            let moved = if p_left {
                if c_idx > 0 {
                    c_idx -= 1;
                    true
                } else {
                    self.release_non_text_focus(ctx);
                    self.detail_nav.detail_prev_widget.set(None);
                    self.detail_nav.detail_custom_cursor.set(None);
                    self.detail_nav.detail_cursor.set(None);
                    self.detail_nav.detail_sub_cursor.set(None);
                    self.detail_nav.detail_action_focus.set(None);
                    self.detail_nav.detail_pane_sub.set(false);
                    self.focus = Focus::Items;
                    return;
                }
            } else if p_right {
                if c_idx + 1 < rows[r_idx].len() {
                    c_idx += 1;
                    true
                } else {
                    false
                }
            } else if p_up || p_down {
                let target_r = if p_up { r_idx.saturating_sub(1) } else { (r_idx + 1).min(rows.len() - 1) };
                if target_r != r_idx {
                    let cur_rect = rows[r_idx][c_idx].rect;
                    let cur_cx = cur_rect.center().x;
                    let best_c = rows[target_r]
                        .iter()
                        .enumerate()
                        .max_by(|(_, a), (_, b)| {
                            let ov_a = (a.rect.right().min(cur_rect.right()) - a.rect.left().max(cur_rect.left())).max(0.0);
                            let ov_b = (b.rect.right().min(cur_rect.right()) - b.rect.left().max(cur_rect.left())).max(0.0);
                            let dist_a = (a.rect.center().x - cur_cx).abs();
                            let dist_b = (b.rect.center().x - cur_cx).abs();
                            ov_a.total_cmp(&ov_b).then_with(|| dist_b.total_cmp(&dist_a))
                        })
                        .map_or(0, |(i, _)| i);
                    r_idx = target_r;
                    c_idx = best_c;
                    true
                } else {
                    false
                }
            } else if p_home {
                let changed = r_idx != 0 || c_idx != 0;
                r_idx = 0;
                c_idx = 0;
                changed
            } else if p_end {
                let target_r = rows.len() - 1;
                let changed = r_idx != target_r || c_idx != 0;
                r_idx = target_r;
                c_idx = 0;
                changed
            } else {
                false
            };
            let target = rows[r_idx][c_idx];
            self.detail_nav.detail_custom_cursor.set(Some(target.id));
            match target.kind {
                crate::window::widgets::DetailCustomWidgetKind::EditOnActivate => {
                    self.release_non_text_focus(ctx);
                    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                        crate::window::widgets::set_detail_custom_activate(ctx, Some(target.id));
                    }
                }
                crate::window::widgets::DetailCustomWidgetKind::FocusDirect => {
                    if moved {
                        self.detail_nav.detail_prev_widget.set(None);
                    }
                    if !any_arrow {
                        ctx.memory_mut(|m| {
                            if !m.has_focus(target.id) {
                                m.request_focus(target.id);
                            }
                            m.set_focus_lock_filter(target.id, ALL_LOCKED);
                        });
                    }
                    if focused_now != Some(target.id) {
                        if any_arrow {
                            ctx.request_repaint();
                        }
                        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                            crate::window::widgets::set_detail_custom_activate(ctx, Some(target.id));
                        }
                    } else if target.is_combo
                        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) || i.consume_key(egui::Modifiers::NONE, egui::Key::Space))
                    {
                        crate::window::widgets::set_detail_custom_activate(ctx, Some(target.id));
                    }
                }
            }
            return;
        }
        if left {
            let _ = take_plain_keys(ctx, [egui::Key::ArrowLeft]);
            self.item_strip = None;
            self.items_has_grid_row.set(false);
            self.focus = match self.focus {
                Focus::Detail => {
                    let kind = self.detail_nav.detail_sub_kind.get();
                    let sub = self.detail_nav.detail_pane_sub.get();
                    match (kind, sub) {
                        (DetailSubKind::HybridParams, false) => {
                            self.detail_nav.detail_key_x.set(-1);
                            return;
                        }
                        (DetailSubKind::HybridParams, true) => {
                            self.detail_nav.detail_key_x.set(-1);
                            return;
                        }
                        (DetailSubKind::Orientations, true) => {
                            self.detail_nav.detail_key_x.set(-1);
                            return;
                        }
                        (DetailSubKind::SubChoices, true) | (DetailSubKind::Categorized, true) => {
                            self.detail_nav.detail_pane_sub.set(false);
                            if kind == DetailSubKind::Categorized {
                                self.detail_nav.detail_cursor.set(None);
                            } else {
                                self.detail_nav.detail_scroll_cursor.set(true);
                            }
                            return;
                        }
                        _ => {
                            self.detail_nav.detail_cursor.set(None);
                            self.detail_nav.detail_sub_cursor.set(None);
                            self.detail_nav.detail_custom_cursor.set(None);
                            self.detail_nav.detail_prev_widget.set(None);
                            self.detail_nav.detail_action_focus.set(None);
                            self.detail_nav.detail_pane_sub.set(false);
                            Focus::Items
                        }
                    }
                }
                Focus::Items if tab.is_some() => Focus::Groups,
                _ => Focus::Tabs,
            };
        }
        if right {
            let _ = take_plain_keys(ctx, [egui::Key::ArrowRight]);
            match self.focus {
                Focus::Tabs => {
                    self.focus = Focus::Groups;
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                }
                Focus::Groups => {
                    self.focus = Focus::Items;
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                }
                Focus::Items if !in_family && self.item_head.is_none() && (self.item.is_some() || self.item_no_record.is_some()) => {
                    self.release_non_text_focus(ctx);
                    self.focus = Focus::Detail;
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                    self.detail_nav.detail_cursor.set(None);
                    self.detail_nav.detail_sub_cursor.set(None);
                    self.detail_nav.detail_custom_cursor.set(None);
                    self.detail_nav.detail_prev_widget.set(None);
                    self.detail_nav.detail_action_focus.set(None);
                    self.detail_nav.detail_scroll_cursor.set(true);
                    self.detail_nav.detail_pane_sub.set(false);
                }
                Focus::Detail => {
                    let kind = self.detail_nav.detail_sub_kind.get();
                    let sub = self.detail_nav.detail_pane_sub.get();
                    match (kind, sub) {
                        (DetailSubKind::HybridParams, _) => {
                            self.detail_nav.detail_key_x.set(1);
                            return;
                        }
                        (DetailSubKind::Orientations, true) => {
                            self.detail_nav.detail_key_x.set(1);
                            return;
                        }
                        (DetailSubKind::SubChoices, false) | (DetailSubKind::Orientations, false) => {
                            self.detail_nav.detail_pane_sub.set(true);
                            self.detail_nav.detail_sub_cursor.set(Some(0));
                            self.detail_nav.detail_sub_scroll.set(true);
                            return;
                        }
                        (DetailSubKind::Categorized, false) => {
                            self.detail_nav.detail_pane_sub.set(true);
                            self.detail_nav.detail_cursor.set(None);
                            self.detail_nav.detail_scroll_cursor.set(true);
                            return;
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if self.focus == Focus::Detail && has_detail_pane {
            let kind = self.detail_nav.detail_sub_kind.get();
            let sub = self.detail_nav.detail_pane_sub.get();
            if up || down {
                let _ = take_plain_keys(ctx, [egui::Key::ArrowUp, egui::Key::ArrowDown]);
            }
            if up {
                self.detail_nav.detail_key_step.set(self.detail_nav.detail_key_step.get() - 1);
                if sub { self.detail_nav.detail_sub_scroll.set(true); } else { self.detail_nav.detail_scroll_cursor.set(true); }
                if kind == DetailSubKind::Categorized && sub { self.detail_nav.detail_scroll_cursor.set(true); }
            }
            if down {
                self.detail_nav.detail_key_step.set(self.detail_nav.detail_key_step.get() + 1);
                if sub { self.detail_nav.detail_sub_scroll.set(true); } else { self.detail_nav.detail_scroll_cursor.set(true); }
                if kind == DetailSubKind::Categorized && sub { self.detail_nav.detail_scroll_cursor.set(true); }
            }
            if (sub && matches!(kind, DetailSubKind::HybridParams | DetailSubKind::SubChoices | DetailSubKind::Orientations))
                || kind == DetailSubKind::None
            {
                if val_minus {
                    self.detail_nav.detail_key_val_step.set(self.detail_nav.detail_key_val_step.get() - 1);
                }
                if val_plus {
                    self.detail_nav.detail_key_val_step.set(self.detail_nav.detail_key_val_step.get() + 1);
                }
            }
            if ctx.memory(|m| m.focused().is_none())
                && !ctx.memory(|m| m.any_popup_open())
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) || i.consume_key(egui::Modifiers::NONE, egui::Key::Space))
            {
                if kind == DetailSubKind::Categorized && !sub {
                    self.detail_nav.detail_pane_sub.set(true);
                    self.detail_nav.detail_cursor.set(None);
                    self.detail_nav.detail_scroll_cursor.set(true);
                } else {
                    self.detail_nav.detail_key_activate.set(true);
                }
            }
            return;
        }
        let step: i32 = if down { 1 } else if up { -1 } else { 0 };
        let (Some(tab), Focus::Groups) = (tab, self.focus) else { return };
        if step == 0 {
            return;
        }
        let _ = take_plain_keys(ctx, [egui::Key::ArrowUp, egui::Key::ArrowDown]);
        let _ = self.step_group_in_tab_or_wrap(ctx, &tab, step);
    }

    /// Keyboard navigation and value-picker routing in Compare mode: `Focus::Tabs` (left Menu) ↔
    /// `Focus::Items` (2D settings matrix and collapsible tab/group headings) ↔ active value picker.
    fn compare_keyboard_nav(&mut self, ctx: &egui::Context) {
        if self.cmp_mem.compare_records || self.primary_doc().is_none() || self.modal_open() {
            return;
        }
        // Branch B: Any other popup / context menu / text input keeps keys for itself.
        if self.any_popup_or_menu_open(ctx) || typing(ctx) {
            return;
        }
        if matches!(self.focus, Focus::Groups | Focus::Detail) {
            self.focus = Focus::Items;
        }
        if ctx.input(|i| i.modifiers.alt || i.modifiers.command || i.modifiers.ctrl) {
            return;
        }
        let (plain_tab, shift_tab) = consume_pane_tab(ctx);
        if plain_tab || shift_tab {
            self.release_non_text_focus(ctx);
            if self.focus == Focus::Tabs {
                self.enter_compare_pane();
            } else {
                self.leave_compare_pane();
                self.focus = Focus::Tabs;
            }
            return;
        }
        if self.focus == Focus::Tabs {
            let right = take_plain_keys(ctx, [egui::Key::ArrowRight])[0];
            let enter = take_plain_keys(ctx, [egui::Key::Enter])[0];
            if right || enter {
                self.release_non_text_focus(ctx);
                self.enter_compare_pane();
            }
            return;
        }
        let [left, right, up, down, pg_up, pg_dn, home, end] = take_plain_keys(
            ctx,
            [
                egui::Key::ArrowLeft,
                egui::Key::ArrowRight,
                egui::Key::ArrowUp,
                egui::Key::ArrowDown,
                egui::Key::PageUp,
                egui::Key::PageDown,
                egui::Key::Home,
                egui::Key::End,
            ],
        );
        let enter_or_space = {
            let [enter, space] = take_plain_keys(ctx, [egui::Key::Enter, egui::Key::Space]);
            enter || space
        };
        if left || right || up || down || pg_up || pg_dn || home || end {
            self.release_non_text_focus(ctx);
        }
        if let Some((mut r, mut c)) = self.cmp_mem.cmp_bar_focus {
            let rows_snap = self.cmp_mem.cmp_bar_rows.borrow().clone();
            let non_empty: Vec<usize> = rows_snap.iter().enumerate().filter_map(|(i, v)| (!v.is_empty()).then_some(i)).collect();
            if non_empty.is_empty() {
                self.cmp_mem.cmp_bar_focus = None;
                self.cmp_mem.cmp_bar_focus_id = None;
                self.focus = Focus::Tabs;
                return;
            }
            if !non_empty.contains(&r) {
                r = non_empty[0];
                c = 0;
            }
            let pos_r = non_empty.iter().position(|&x| x == r).unwrap_or(0);
            let row_len = rows_snap[r].len();
            c = c.min(row_len.saturating_sub(1));
            if left {
                if c > 0 {
                    c -= 1;
                    self.cmp_mem.cmp_bar_focus = Some((r, c));
                    self.cmp_mem.cmp_bar_focus_id = rows_snap[r].get(c).copied();
                } else {
                    self.leave_compare_pane();
                    self.focus = Focus::Tabs;
                }
            } else if right {
                if c + 1 < row_len {
                    self.cmp_mem.cmp_bar_focus = Some((r, c + 1));
                    self.cmp_mem.cmp_bar_focus_id = rows_snap[r].get(c + 1).copied();
                }
            } else if home {
                self.cmp_mem.cmp_bar_focus = Some((r, 0));
                self.cmp_mem.cmp_bar_focus_id = rows_snap[r].first().copied();
            } else if end {
                let last_c = row_len.saturating_sub(1);
                self.cmp_mem.cmp_bar_focus = Some((r, last_c));
                self.cmp_mem.cmp_bar_focus_id = rows_snap[r].get(last_c).copied();
            } else if up {
                if pos_r > 0 {
                    let prev_r = non_empty[pos_r - 1];
                    let prev_c = c.min(rows_snap[prev_r].len().saturating_sub(1));
                    self.cmp_mem.cmp_bar_focus = Some((prev_r, prev_c));
                    self.cmp_mem.cmp_bar_focus_id = rows_snap[prev_r].get(prev_c).copied();
                } else {
                    self.leave_compare_pane();
                    self.enter_top_bar(ctx, TopBarRow::Row2, Focus::Items, true);
                }
            } else if down {
                if pos_r + 1 < non_empty.len() {
                    let next_r = non_empty[pos_r + 1];
                    let next_c = c.min(rows_snap[next_r].len().saturating_sub(1));
                    self.cmp_mem.cmp_bar_focus = Some((next_r, next_c));
                    self.cmp_mem.cmp_bar_focus_id = rows_snap[next_r].get(next_c).copied();
                } else if self.cmp_mem.cmp_matrix_has_rows.get() {
                    self.cmp_mem.cmp_bar_focus = None;
                    self.cmp_mem.cmp_bar_focus_id = None;
                    self.cmp_mem.cmp_saved_bar = None;
                    self.cmp_mem.cmp_enter_matrix = true;
                }
            } else if enter_or_space {
                self.cmp_mem.cmp_bar_activate.set(Some(rows_snap[r][c]));
            }
            return;
        }
        if up && (self.cmp_mem.cmp_at_top_stop.get() || !self.cmp_mem.cmp_matrix_has_rows.get()) {
            let rows_snap = self.cmp_mem.cmp_bar_rows.borrow();
            if let Some(lr) = rows_snap.iter().rposition(|v| !v.is_empty()) {
                self.cmp_mem.cmp_bar_focus = Some((lr, 0));
                self.cmp_mem.cmp_bar_focus_id = rows_snap[lr].first().copied();
                return;
            }
        }
        if left {
            if self.cols.len() < 2 || !self.cmp_mem.cmp_matrix_has_rows.get() {
                self.cmp_mem.cmp_saved_bar = None;
                self.focus = Focus::Tabs;
            } else if let Some(key) = self.cmp_mem.cmp_head.clone() {
                if !self.prefs.tree_fold_arrows() || self.cmp_mem.matrix_closed.contains(&key) {
                    self.cmp_mem.cmp_saved_bar = None;
                    self.focus = Focus::Tabs;
                } else {
                    self.cmp_mem.matrix_closed.insert(key);
                }
            } else if self.cmp_mem.cmp_col == 0 {
                self.cmp_mem.cmp_saved_bar = None;
                self.focus = Focus::Tabs;
            } else {
                self.cmp_mem.cmp_col -= 1;
            }
        }
        if right {
            if let Some(key) = self.cmp_mem.cmp_head.clone() {
                if self.cmp_mem.matrix_closed.contains(&key) {
                    self.cmp_mem.matrix_closed.remove(&key);
                } else {
                    self.cmp_mem.cmp_nav_y = 1;
                }
            } else if self.cmp_mem.cmp_col + 1 < self.cols.len() {
                self.cmp_mem.cmp_col += 1;
            }
        }
        if up {
            self.cmp_mem.cmp_nav_y = -1;
        }
        if down {
            self.cmp_mem.cmp_nav_y = 1;
        }
        if pg_up {
            self.cmp_mem.cmp_nav_y = -15;
        }
        if pg_dn {
            self.cmp_mem.cmp_nav_y = 15;
        }
        if home {
            self.cmp_mem.cmp_nav_y = i32::MIN;
        }
        if end {
            self.cmp_mem.cmp_nav_y = i32::MAX;
        }
        if enter_or_space {
            if let Some(key) = self.cmp_mem.cmp_head.clone() {
                if !self.cmp_mem.matrix_closed.remove(&key) {
                    self.cmp_mem.matrix_closed.insert(key);
                }
            } else if self.cols.len() >= 2 {
                self.cmp_mem.cmp_nav_activate = true;
            }
        }
    }

    /// Collapse all and Expand all by the keys (`KEY_COLLAPSE_ALL`, `KEY_EXPAND_ALL`, `fold_all`), taken before the
    /// arrows move anything (`bar_nav`, `keyboard_nav`), only where something folds (Compare's table, a tab of Edit, the
    /// record map, the Memories page); a text field with the keyboard keeps them for its text, and an open menu, list or right-click
    /// menu for itself; never with Alt held too, as the page takes them.
    pub(crate) fn fold_keys(&mut self, ctx: &egui::Context) {
        let popup = self.any_popup_or_menu_open(ctx);
        if let Some(id) = self.refocus.take() {
            if !popup && self.top_bar_focus.is_none() {
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
        let here = matches!(self.mode, Mode::Compare) && !self.cmp_mem.compare_records || matches!((self.mode, &self.view), (Mode::Edit, View::All | View::Tab(_) | View::Records | View::Memories));
        if self.doc.is_none() || !here || typing(ctx) || popup {
            return;
        }
        // the shortcut's modifiers exactly (`matches_exact`): with Alt held too it is no fold, as on the page
        let take = |s: &egui::KeyboardShortcut| ctx.input_mut(|i| {
            let at = i.events.iter().position(|e| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == s.logical_key && modifiers.matches_exact(s.modifiers)));
            at.map(|at| i.events.remove(at)).is_some()
        });
        let collapse = take(&KEY_COLLAPSE_ALL);
        let expand = take(&KEY_EXPAND_ALL);
        if collapse || expand {
            if self.mode == Mode::Edit && self.focus == Focus::Detail {
                self.detail_nav.inline_fold_cmd.set(Some(!collapse));
                ctx.request_repaint();
            } else {
                self.fold_all(collapse);
            }
            // egui moves the focus a control has with the arrow too: it comes back the next frame
            self.refocus = ctx.memory(|m| m.focused());
        }
    }

    /// The arrows moved the menu's choice while a control had egui's focus (one reached by Tab or a screen reader): that
    /// control has it back the next frame (`refocus`), as egui moves its own focus with an arrow too. So the arrows move
    /// the choice, Tab and Shift+Tab move through the controls from the one focused, and Enter or Space press it.
    pub(crate) fn keep_focus(&mut self, ctx: &egui::Context) {
        if let Some(id) = ctx.memory(|m| m.focused()) {
            self.refocus = Some(id);
        }
    }

    /// Release focus from non-text widgets (such as TopBar buttons like `Edit`) when plain arrow or Tab
    /// navigation moves through panes, while preserving text inputs so typing keeps its caret.
    pub(crate) fn release_non_text_focus(&mut self, ctx: &egui::Context) {
        self.refocus = None;
        if !typing(ctx) {
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
        }
    }

    /// True when any TopBar control (other than the search box) holds egui's widget focus.
    pub(crate) fn top_mode_focused(&self, ctx: &egui::Context) -> bool {
        let Some(f) = ctx.memory(|m| m.focused()) else { return false };
        if f == egui::Id::new(SEARCH_ID) {
            return false;
        }
        self.top_mode_ids.get().contains(&Some(f))
            || self.top_row1_ids.borrow().contains(&f)
            || self.top_row2_ids.borrow().contains(&f)
    }

    /// Release focus if a TopBar mode button (`Edit` / `Compare`) holds it; otherwise preserve focus on
    /// content controls reached by Tab or a screen reader (`keep_focus`).
    pub(crate) fn keep_or_release_top_mode_focus(&mut self, ctx: &egui::Context) {
        if self.top_bar_focus.is_some() || self.any_popup_or_menu_open(ctx) {
            return;
        }
        if self.top_mode_focused(ctx) {
            self.release_non_text_focus(ctx);
        } else {
            self.keep_focus(ctx);
        }
    }

    /// Active slot targeted by Save shortcuts (focused Compare column's file when dirty or from camera, else A or B).
    fn save_target(&self) -> Option<Src> {
        match self.mode {
            Mode::Edit => self.can_save_for(Src::A).then_some(Src::A),
            Mode::Compare => self.cols.get(self.cmp_mem.cmp_col)
                .map(|c| c.src)
                .filter(|&s| s != Src::Base && self.can_save_for(s))
                .or_else(|| [Src::A, Src::B].into_iter().find(|&s| self.can_save_for(s))),
        }
    }

    /// Active slot targeted by Save As shortcuts (focused Compare column's editable/camera file, else A or B).
    fn save_as_target(&self) -> Option<Src> {
        match self.mode {
            Mode::Edit => self.can_save_as_for(Src::A).then_some(Src::A),
            Mode::Compare => self.cols.get(self.cmp_mem.cmp_col)
                .map(|c| c.src)
                .filter(|&s| s != Src::Base && self.can_save_as_for(s))
                .or_else(|| [Src::A, Src::B].into_iter().find(|&s| self.can_save_as_for(s))),
        }
    }

    /// Active slot targeted by Write shortcuts (`Src::A` in Edit, else focused Compare column's file or A/B).
    fn write_target(&self) -> Option<Src> {
        match self.mode {
            Mode::Edit => (self.doc.is_some() && self.send_blocked().is_none()).then_some(Src::A),
            Mode::Compare => self.cols.get(self.cmp_mem.cmp_col)
                .map(|c| c.src)
                .filter(|&s| s != Src::Base && self.doc_for(s).is_some() && self.send_blocked_for(s).is_none())
                .or_else(|| [Src::A, Src::B].into_iter().find(|&s| self.doc_for(s).is_some() && self.send_blocked_for(s).is_none())),
        }
    }

    /// The keyboard shortcuts besides undo, zoom and the arrows (listed in Settings > Appearance): open, save,
    /// search, close, read, write, connect, mode switches, menu mnemonics, Settings, F10/F6, next/previous edit,
    /// and Esc, which closes the topmost window or, with none open, clears the search.
    pub(crate) fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.blocking_modal_open() {
            return;
        }
        let modal = self.modal_open();
        let popup_open = self.any_popup_or_menu_open(ctx);
        let is_mac = is_mac_os(ctx);
        let pressed = |s: &egui::KeyboardShortcut| consume_exact_shortcut(ctx, s);
        if !popup_open {
            if !modal && (pressed(&KEY_MODE_EDIT) || (!typing(ctx) && pressed(&KEY_MODE_EDIT_ALT))) {
                if self.doc.is_some() || self.compare.is_none() {
                    self.mode = Mode::Edit;
                    self.nav_rail.hover_suppressed_until_move = true;
                    if self.view == View::Main && self.doc.is_some() {
                        self.focus = Focus::Items;
                        self.ensure_single_pane_selection();
                    }
                }
            }
            if !modal && (pressed(&KEY_MODE_COMPARE) || (!typing(ctx) && pressed(&KEY_MODE_COMPARE_ALT))) {
                self.mode = Mode::Compare;
                self.nav_rail.hover_suppressed_until_move = true;
            }
            if !modal && pressed(&KEY_OPEN) { self.ask(ctx, DialogKind::OpenA, None); }
            let ftp_active = self.mode == Mode::Edit && self.ftp.ftp_doc.is_some() && (self.view == View::Ftp || self.doc.is_none());
            if !modal && pressed(&KEY_SAVE_ALL) {
                if ftp_active {
                    self.open_ftp_save_prompt();
                } else if self.mode == Mode::Compare && (self.can_save_for(Src::A) || self.can_save_for(Src::B)) {
                    self.save_all(ctx);
                } else if let Some(src) = self.save_target() {
                    self.save_for(src, ctx);
                }
            }
            if !modal && pressed(&KEY_SAVE_AS) {
                if ftp_active {
                    self.open_ftp_save_prompt();
                } else if let Some(src) = self.save_as_target() {
                    self.save_as_for(src, ctx);
                }
            }
            if !modal && pressed(&KEY_SAVE) {
                if ftp_active {
                    self.open_ftp_save_prompt();
                } else if self.mode == Mode::Compare
                    && self.unsaved_for(Src::A) > 0
                    && self.unsaved_for(Src::B) > 0
                    && self.can_save_for(Src::A)
                    && self.can_save_for(Src::B)
                {
                    self.save_all(ctx);
                } else if let Some(src) = self.save_target() {
                    self.save_for(src, ctx);
                }
            }
            if !modal && pressed(&KEY_FIND) && (self.doc.is_some() || (self.mode == Mode::Compare && self.compare.is_some())) {
                self.dismiss_rail_flyouts();
                self.enter_top_bar_at(ctx, TopBarRow::Row2, egui::Id::new(SEARCH_ID), self.focus);
                ctx.memory_mut(|m| m.request_focus(egui::Id::new(SEARCH_ID)));
            }
            if !modal && pressed(&KEY_TOGGLE_GROUPS_RAIL) && self.mode == Mode::Edit && matches!(self.view, View::Tab(_)) && self.doc.is_some() {
                self.toggle_groups_rail(ctx);
            }
            if !modal && pressed(&KEY_TOGGLE_RAIL) && (self.doc.is_some() || self.compare.is_some() || self.ftp.ftp_doc.is_some()) {
                self.toggle_tabs_rail(ctx);
            }
            if !modal && (pressed(&KEY_WRITE) || pressed(&KEY_WRITE_ALT)) && self.have_helper() {
                if let Some(src) = self.write_target() {
                    self.send_to_camera_for(src);
                }
            }
            if !modal && pressed(&KEY_CLOSE) { self.close_file(); }
            if !modal && (pressed(&KEY_READ) || pressed(&KEY_READ_ALT)) && self.have_helper() && self.link_ui.camera_job.is_none() {
                if self.prefs.link.is_empty() { self.link_ui.show_connect = true; } else { self.start_camera_job(None); }
            }
            if !modal && pressed(&KEY_CAMERA) {
                self.link_ui.show_connect = !self.link_ui.show_connect;
                if !self.link_ui.show_connect {
                    clear_modal_open_marker(ctx, "connect");
                }
            }
            if pressed(&KEY_SETTINGS) {
                self.show_settings = !self.show_settings;
                if self.show_settings {
                    self.raise_settings = true;
                } else {
                    clear_modal_open_marker(ctx, "settings");
                }
            }
            if !modal && self.mode == Mode::Compare && !typing(ctx) && pressed(&KEY_SWAP) && self.compare.is_some() {
                self.swap_a_b();
            }
            if !modal && (!typing(ctx) || is_mac) {
                let tr = self.top_menu_triggers.get();
                let mut open_trigger = None;
                for (key, tid) in [
                    (egui::Key::F, tr.file),
                    (egui::Key::V, tr.view),
                    (egui::Key::C, tr.compare),
                    (egui::Key::E, tr.base),
                    (egui::Key::A, tr.slot_a),
                    (egui::Key::B, tr.slot_b),
                ] {
                    if tid.is_some() && pressed(&menu_mnemonic_shortcut(is_mac, key)) {
                        open_trigger = tid;
                        break;
                    }
                }
                if let Some(tid) = open_trigger {
                    self.dismiss_rail_flyouts();
                    self.enter_top_bar_at(ctx, TopBarRow::Row1, tid, self.focus);
                    crate::window::widgets::request_open_menu_trigger(ctx, tid);
                }
            }
            if !modal && self.mode == Mode::Edit && !typing(ctx) {
                let (next, prev) = ctx.input(|i| (i.key_pressed(egui::Key::F3) && !i.modifiers.shift, i.key_pressed(egui::Key::F3) && i.modifiers.shift));
                if next { self.step_edit(1); }
                if prev { self.step_edit(-1); }
                let back_nav = ctx.input_mut(|i| {
                    let alt_left = i.events.iter().position(|e| matches!(e, egui::Event::Key { key: egui::Key::ArrowLeft, pressed: true, modifiers, .. } if modifiers.matches_exact(egui::Modifiers::ALT)));
                    if let Some(at) = alt_left {
                        i.events.remove(at);
                        return true;
                    }
                    let cmd_lb = i.events.iter().position(|e| matches!(e, egui::Event::Key { key: egui::Key::OpenBracket, pressed: true, modifiers, .. } if modifiers.matches_exact(egui::Modifiers::COMMAND)));
                    cmd_lb.map(|at| i.events.remove(at)).is_some()
                });
                let fwd_nav = ctx.input_mut(|i| {
                    let alt_right = i.events.iter().position(|e| matches!(e, egui::Event::Key { key: egui::Key::ArrowRight, pressed: true, modifiers, .. } if modifiers.matches_exact(egui::Modifiers::ALT)));
                    if let Some(at) = alt_right {
                        i.events.remove(at);
                        return true;
                    }
                    let cmd_rb = i.events.iter().position(|e| matches!(e, egui::Event::Key { key: egui::Key::CloseBracket, pressed: true, modifiers, .. } if modifiers.matches_exact(egui::Modifiers::COMMAND)));
                    cmd_rb.map(|at| i.events.remove(at)).is_some()
                });
                if back_nav { self.nav_go_back(); }
                if fwd_nav { self.nav_go_forward(); }
            }
            if !modal {
                let (f10, f6, sf6) = ctx.input_mut(|i| {
                    let f10 = i.consume_key(egui::Modifiers::NONE, egui::Key::F10);
                    let sf6 = !f10 && i.consume_key(egui::Modifiers::SHIFT, egui::Key::F6);
                    let f6 = !f10 && !sf6 && i.consume_key(egui::Modifiers::NONE, egui::Key::F6);
                    (f10, f6, sf6)
                });
                if f10 {
                    self.nav_rail.hover_suppressed_until_move = true;
                    if self.top_bar_focus.is_some() {
                        self.exit_top_bar(ctx);
                    } else {
                        self.enter_top_bar(ctx, TopBarRow::Row1, self.focus, false);
                    }
                }
                let in_cmp_presets = self.mode == Mode::Compare && !self.cmp_mem.compare_records && self.focus == Focus::Items && self.cmp_mem.cmp_bar_focus.is_some();
                let has_cmp_presets = self.mode == Mode::Compare && !self.cmp_mem.compare_records && self.cmp_mem.cmp_bar_rows.borrow().iter().any(|v| !v.is_empty());
                let in_mem_bars = self.mode == Mode::Edit && self.view == View::Memories && self.focus == Focus::Items && self.cmp_mem.mem_bar_focus.is_some();
                let has_mem_bars = self.mode == Mode::Edit && self.view == View::Memories && self.cmp_mem.mem_bar_rows.borrow().iter().any(|v| !v.is_empty());
                if f6 {
                    self.nav_rail.hover_suppressed_until_move = true;
                    match self.top_bar_focus.map(|t| t.row) {
                        None if in_cmp_presets => {
                            self.cmp_mem.cmp_bar_focus = None;
                            self.cmp_mem.cmp_bar_focus_id = None;
                            self.cmp_mem.cmp_saved_bar = None;
                            if self.cmp_mem.cmp_matrix_has_rows.get() {
                                self.cmp_mem.cmp_enter_matrix = true;
                            } else {
                                self.focus = Focus::Tabs;
                            }
                        }
                        None if in_mem_bars => {
                            self.cmp_mem.mem_bar_focus = None;
                            self.cmp_mem.mem_bar_focus_id = None;
                            self.cmp_mem.mem_saved_bar = None;
                            if self.cmp_mem.mem_table_has_rows.get() {
                                self.cmp_mem.mem_last_in_table = true;
                                self.cmp_mem.mem_resume_table = true;
                            } else {
                                self.focus = Focus::Tabs;
                            }
                        }
                        None => self.enter_top_bar(ctx, TopBarRow::Row1, self.focus, false),
                        Some(TopBarRow::Row1) if !self.top_row2_ids.borrow().is_empty() => {
                            if let Some(mut tb) = self.top_bar_focus {
                                tb.row = TopBarRow::Row2;
                                tb.idx = 0;
                                tb.active_id = self.top_row2_ids.borrow().first().copied();
                                self.top_bar_focus = Some(tb);
                                self.focus_top_bar_slot(ctx);
                            }
                        }
                        Some(_) if has_cmp_presets => {
                            self.exit_top_bar(ctx);
                            self.focus = Focus::Items;
                            let pr = self.cmp_mem.cmp_presets_row_idx.get();
                            self.cmp_mem.cmp_bar_focus = Some((pr, 0));
                            self.cmp_mem.cmp_bar_focus_id = self.cmp_mem.cmp_bar_rows.borrow().get(pr).and_then(|v| v.first().copied());
                        }
                        Some(_) if has_mem_bars => {
                            self.exit_top_bar(ctx);
                            self.focus = Focus::Items;
                            let rows_snap = self.cmp_mem.mem_bar_rows.borrow();
                            if let Some(fr) = rows_snap.iter().position(|v| !v.is_empty()) {
                                self.cmp_mem.mem_bar_focus = Some((fr, 0));
                                self.cmp_mem.mem_bar_focus_id = rows_snap[fr].first().copied();
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
                            }
                        }
                        Some(_) => self.exit_top_bar(ctx),
                    }
                } else if sf6 {
                    self.nav_rail.hover_suppressed_until_move = true;
                    match self.top_bar_focus.map(|t| t.row) {
                        None if in_cmp_presets => {
                            self.cmp_mem.cmp_bar_focus = None;
                            self.cmp_mem.cmp_bar_focus_id = None;
                            self.enter_top_bar(ctx, TopBarRow::Row2, Focus::Items, false);
                        }
                        None if in_mem_bars => {
                            self.cmp_mem.mem_bar_focus = None;
                            self.cmp_mem.mem_bar_focus_id = None;
                            self.enter_top_bar(ctx, TopBarRow::Row2, Focus::Items, false);
                        }
                        None if has_cmp_presets => {
                            self.release_non_text_focus(ctx);
                            self.focus = Focus::Items;
                            let pr = self.cmp_mem.cmp_presets_row_idx.get();
                            self.cmp_mem.cmp_bar_focus = Some((pr, 0));
                            self.cmp_mem.cmp_bar_focus_id = self.cmp_mem.cmp_bar_rows.borrow().get(pr).and_then(|v| v.first().copied());
                        }
                        None if has_mem_bars => {
                            self.release_non_text_focus(ctx);
                            self.focus = Focus::Items;
                            let rows_snap = self.cmp_mem.mem_bar_rows.borrow();
                            if let Some(fr) = rows_snap.iter().position(|v| !v.is_empty()) {
                                self.cmp_mem.mem_bar_focus = Some((fr, 0));
                                self.cmp_mem.mem_bar_focus_id = rows_snap[fr].first().copied();
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
                            }
                        }
                        None => self.enter_top_bar(ctx, TopBarRow::Row2, self.focus, false),
                        Some(TopBarRow::Row2) if !self.top_row1_ids.borrow().is_empty() => {
                            if let Some(mut tb) = self.top_bar_focus {
                                tb.row = TopBarRow::Row1;
                                tb.idx = 0;
                                tb.active_id = self.top_row1_ids.borrow().first().copied();
                                self.top_bar_focus = Some(tb);
                                self.focus_top_bar_slot(ctx);
                            }
                        }
                        Some(_) => self.exit_top_bar(ctx),
                    }
                }
            }
        }
        // an open menu, dropdown, or context menu takes Esc itself (never also closing Settings or background state)
        if !popup_open
            && self.mode == Mode::Edit
            && self.focus == Focus::Detail
            && self.detail_nav.detail_editing_widget.get().is_some()
            && ctx.input(|i| i.key_pressed(egui::Key::Escape) && i.modifiers.is_none())
        {
            // Leave Key::Escape in input events for this frame so DragValue/TextEdit cancels uncommitted text cleanly,
            // while remaining in Focus::Detail (a second Escape returns to Focus::Items).
            self.detail_nav.detail_editing_widget.set(None);
            self.release_non_text_focus(ctx);
        } else if !popup_open && !(self.mode == Mode::Compare && self.cmp_mem.cmp_preset_save_open) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.nav_rail.hover_suppressed_until_move = true;
            if self.show_settings && self.settings_reset_ask.is_some() {
                self.settings_reset_ask = None;
            }
            else if self.link_ui.camera_report.is_some() { self.link_ui.camera_report = None; clear_modal_open_marker(ctx, "camera_report"); }
            else if self.show_unchecked { self.show_unchecked = false; clear_modal_open_marker(ctx, "unchecked"); }
            else if self.show_draft_unlock { self.show_draft_unlock = false; clear_modal_open_marker(ctx, "draft_unlock"); }
            else if self.link_ui.show_sdk_setup { self.link_ui.show_sdk_setup = false; clear_modal_open_marker(ctx, "sdk_setup"); }
            else if self.link_ui.show_connect { self.link_ui.show_connect = false; clear_modal_open_marker(ctx, "connect"); }
            else if self.show_history { self.show_history = false; clear_modal_open_marker(ctx, "history"); }
            else if self.show_backups { self.show_backups = false; clear_modal_open_marker(ctx, "backups"); }
            else if self.show_samples { self.show_samples = false; clear_modal_open_marker(ctx, "samples"); }
            else if self.show_log { self.show_log = false; clear_modal_open_marker(ctx, "messages"); }
            // Changes opens from Settings > About, over it, but the status bar's version brings Settings back over it:
            // of the two, the one on top
            else if self.show_changes && !(self.show_settings && settings_over_changes(ctx)) { self.show_changes = false; clear_modal_open_marker(ctx, "changes"); }
            else if self.show_settings { self.show_settings = false; clear_modal_open_marker(ctx, "settings"); }
            else if self.toast.is_some() { self.toast = None; }
            else if !self.search.is_empty() {
                self.search.clear();
                ctx.memory_mut(|m| m.surrender_focus(egui::Id::new(SEARCH_ID)));
                if self.view == View::Search { self.view = View::Main; }
            }
            else if ctx.memory(|m| m.focused()) == Some(egui::Id::new(SEARCH_ID)) {
                ctx.memory_mut(|m| m.surrender_focus(egui::Id::new(SEARCH_ID)));
                self.exit_top_bar(ctx);
            }
            else if self.mode == Mode::Compare && self.focus == Focus::Items && self.cmp_mem.cmp_bar_focus.take().is_some() {
                self.cmp_mem.cmp_bar_focus_id = None;
                self.cmp_mem.cmp_saved_bar = None;
                if self.cmp_mem.cmp_matrix_has_rows.get() {
                    self.cmp_mem.cmp_enter_matrix = true;
                } else {
                    self.focus = Focus::Tabs;
                }
            }
            else if self.mode == Mode::Edit && self.focus == Focus::Detail {
                if self.detail_nav.detail_pane_sub.get()
                    && matches!(self.detail_nav.detail_sub_kind.get(), DetailSubKind::HybridParams | DetailSubKind::SubChoices | DetailSubKind::Categorized | DetailSubKind::Orientations)
                {
                    self.detail_nav.detail_pane_sub.set(false);
                    if self.detail_nav.detail_sub_kind.get() == DetailSubKind::Categorized {
                        self.detail_nav.detail_cursor.set(None);
                    } else {
                        self.detail_nav.detail_scroll_cursor.set(true);
                    }
                } else if self.detail_nav.detail_ctx_custom_head.borrow().is_some() {
                    let fold_id = self.detail_nav.detail_ctx_custom_head.borrow_mut().take().expect("checked is_some");
                    self.release_non_text_focus(ctx);
                    self.item = None;
                    self.item_key = None;
                    self.item_line = None;
                    self.item_no_record = None;
                    self.item_head = Some(fold_id);
                    self.detail_nav.detail_pane_sub.set(false);
                    self.detail_nav.detail_cursor.set(None);
                    self.detail_nav.detail_sub_cursor.set(None);
                    self.detail_nav.detail_custom_cursor.set(None);
                    self.detail_nav.detail_prev_widget.set(None);
                    self.detail_nav.detail_action_focus.set(None);
                    self.detail_nav.detail_scroll_cursor.set(true);
                    ctx.request_repaint();
                } else {
                    self.release_non_text_focus(ctx);
                    self.focus = Focus::Items;
                    self.detail_nav.detail_prev_widget.set(None);
                    self.detail_nav.detail_custom_cursor.set(None);
                    self.detail_nav.detail_cursor.set(None);
                    self.detail_nav.detail_sub_cursor.set(None);
                    self.detail_nav.detail_action_focus.set(None);
                    self.detail_nav.detail_pane_sub.set(false);
                }
            }
            else if self.mode == Mode::Edit && self.sub_view.is_some() {
                self.nav_record_before_change();
                if let Some(GroupSubView::OptionPage { owner_key, owner_name, group, .. }) = self.sub_view.take() {
                    self.select(None, Some(group), Some((&owner_name, &owner_key)));
                }
                self.focus = Focus::Items;
            }
            else if self.nav_rail.kbd_expand_tabs
                || self.nav_rail.kbd_expand_groups
                || self.nav_rail.hover_expand_tabs
                || self.nav_rail.hover_expand_groups
                || (self.mode == Mode::Edit && matches!(self.focus, Focus::Tabs | Focus::Groups))
            {
                self.nav_rail.clear_temp();
                self.nav_rail.hover_suppressed_until_move = true;
                self.nav_rail.menu_bar_focus = false;
                if self.mode == Mode::Edit && self.view == View::Memories {
                    self.enter_memories_pane(ctx);
                } else if self.mode == Mode::Compare {
                    self.enter_compare_pane();
                } else {
                    self.focus = Focus::Items;
                }
            }
        }
        self.detail_nav.detail_editing_widget.set(
            if self.mode == Mode::Edit && self.focus == Focus::Detail && typing(ctx) {
                ctx.memory(|m| m.focused())
            } else {
                None
            },
        );
    }

    /// Edit mode: go to the next (`dir` 1) or previous (-1) edited setting of the set being edited, in menu order. Where
    /// the Menu shows the camera's menus, each edit in the menu a jump to it opens from the set's own menu
    /// (`jump_place`), the menus in their order, and the step shows that menu.
    pub(crate) fn step_edit(&mut self, dir: i32) {
        let Some(doc) = &self.doc else { return };
        let in_set = self.target != 0;
        let tab_idx = |t: &str| self.schema.tabs.iter().position(|x| x == t).unwrap_or(99);
        let menus: Vec<String> = self.menus().iter().map(|m| m.name.clone()).collect();
        let bind = self.bind_for(self.target);
        // in the order the rows are drawn (`menu_at`, a menu's `rank_in`); one row per setting and place, its records together
        let at = self.menu_at();
        let place = |s: &Setting| format!("{:?}{:?}{:?}{:?}", s.row, s.row_at, s.under_option, s.row_mode);
        // by the Menu entry that shows it (`entry_of`): a place of My Menu on the My Menu page, though the place itself is
        // Expert-only, and a setting the camera's menus do not hold under the entry for those, after the tabs
        let off = self.schema.camera.text.off_menu_name();
        type Edit = (usize, usize, i64, String, String, String, String, String, Option<String>);
        let mut edits: Vec<Edit> = doc.changes().into_iter()
            .filter(|(si, _)| *si == self.target)
            .filter_map(|(_, id)| self.schema.find(in_set, id))
            .filter(|s| self.expert_hidden_settings() || !Self::expert_only(s) || self.is_mymenu_place(s))
            .map(|s| {
                let (menu, entry, group) = self.jump_place(s, self.target, None);
                let menu_at = menu.as_ref().and_then(|m| menus.iter().position(|x| x == m)).unwrap_or(0);
                let shown = match &menu { Some(m) => self.listed_record(s, self.target, m), None => s.clone() };
                let rank = match &menu { Some(m) => self.rank_in(m, &bind).get(&s.key).copied().unwrap_or(s.order), None => at(s) };
                let entry = if self.is_mymenu_place(s) { self.schema.camera.text.my_menu_name().to_string() } else { entry };
                (menu_at, if entry == off { usize::MAX } else { tab_idx(self.layout_tab(&shown)) }, rank, entry, group, shown.name.clone(), place(&shown), shown.key.clone(), menu)
            })
            .collect();
        edits.sort();
        edits.dedup_by(|a, b| (a.0, &a.3, &a.4, &a.5, &a.6) == (b.0, &b.3, &b.4, &b.5, &b.6));
        if edits.is_empty() {
            self.status = format!("No edits in {}", self.schema.camera.target_name(self.target));
            return;
        }
        // the edit shown now, in the menu shown, on the page that shows its tab (`shown_view`: My Menu's tab on the My
        // Menu page, a tab the definition does not list under Other), and of two rows of one name the one `item_key` names
        let now = self.menu_shown();
        let selected_place = self.item_key.as_ref().and_then(|k| edits.iter().find(|e| &e.7 == k)).map(|e| e.6.clone())
            .or_else(|| self.item_key.as_ref().and_then(|k| self.schema.settings.iter().find(|s| &s.key == k)).map(place));
        let here = edits.iter().position(|e| e.8 == now && self.shown_view(View::Tab(e.3.clone())) == self.view && Some(&e.4) == self.group.as_ref() && Some(&e.5) == self.item.as_ref()
            && selected_place.as_ref().is_none_or(|p| *p == e.6 || !edits.iter().any(|o| o.5 == e.5 && o.4 == e.4 && o.6 == *p)));
        let n = edits.len();
        let k = match (here, dir > 0) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        let (_, _, _, tab, group, name, _, key, menu) = edits[k].clone();
        if let Some(m) = menu.filter(|m| Some(m) != now.as_ref()) {
            self.menu = Some(MenuChoice { name: m, target: self.target, opened: self.doc.as_ref().map_or(0, |d| d.opened) });
        }
        self.status = format!("Edit {} of {n}: {}", k + 1, self.schema.settings.iter().find(|s| s.key == key).map_or(name.clone(), |s| s.name.clone()));
        self.select(Some(self.shown_view(View::Tab(tab))), Some(group), Some((&name, &key)));
        self.focus = Focus::Items;
    }

    /// Re-enter the Memories content pane (`Focus::Items`) where focus last left off (table row or setup bar),
    /// defaulting to the top `Shooting Mode:` bar on first visit.
    pub(crate) fn enter_memories_pane(&mut self, ctx: &egui::Context) {
        self.focus = Focus::Items;
        if self.cmp_mem.mem_last_in_table && self.cmp_mem.mem_table_has_rows.get() {
            self.cmp_mem.mem_bar_focus = None;
            self.cmp_mem.mem_bar_focus_id = None;
            self.cmp_mem.mem_resume_table = true;
            return;
        }
        if let Some((sr, sc, sid)) = self.cmp_mem.mem_saved_bar {
            self.cmp_mem.mem_bar_focus = Some((sr, sc));
            self.cmp_mem.mem_bar_focus_id = sid;
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
            return;
        }
        let rows_snap = self.cmp_mem.mem_bar_rows.borrow();
        if let Some(fr) = rows_snap.iter().position(|v| !v.is_empty()) {
            self.cmp_mem.mem_bar_focus = Some((fr, 0));
            self.cmp_mem.mem_bar_focus_id = rows_snap[fr].first().copied();
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
        } else if self.has_memories() {
            self.cmp_mem.mem_bar_focus = Some((0, 0));
            self.cmp_mem.mem_bar_focus_id = None;
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
        } else {
            self.cmp_mem.mem_bar_focus = None;
            self.cmp_mem.mem_bar_focus_id = None;
            self.cmp_mem.mem_enter_table = true;
        }
    }

    /// Snapshot the active Memories sub-zone (`mem_bar_focus` vs. table cursor) before moving focus to `Tabs` or `TopBar`.
    pub(crate) fn leave_memories_pane(&mut self) {
        if let Some((r, c)) = self.cmp_mem.mem_bar_focus.take() {
            let id = self.cmp_mem.mem_bar_focus_id.take();
            self.cmp_mem.mem_saved_bar = Some((r, c, id));
            self.cmp_mem.mem_last_in_table = false;
        } else {
            self.cmp_mem.mem_last_in_table = true;
        }
    }

    /// Re-enter Compare's content pane (`Focus::Items`) at the last focused setup bar control or matrix row.
    pub(crate) fn enter_compare_pane(&mut self) {
        self.focus = Focus::Items;
        if let Some((sr, sc, sid)) = self.cmp_mem.cmp_saved_bar {
            self.cmp_mem.cmp_bar_focus = Some((sr, sc));
            self.cmp_mem.cmp_bar_focus_id = sid;
        } else if self.cmp_mem.cmp_matrix_has_rows.get() {
            self.cmp_mem.cmp_bar_focus = None;
            self.cmp_mem.cmp_bar_focus_id = None;
            self.cmp_mem.cmp_enter_matrix = true;
        } else {
            let lr = self.cmp_mem.cmp_presets_row_idx.get();
            self.cmp_mem.cmp_bar_focus = Some((lr, 0));
            self.cmp_mem.cmp_bar_focus_id = self.cmp_mem.cmp_bar_rows.borrow().get(lr).and_then(|v| v.first().copied());
        }
    }

    /// Snapshot Compare's setup bar focus before leaving `Focus::Items` for `Tabs` or `TopBar`.
    pub(crate) fn leave_compare_pane(&mut self) {
        if let Some((r, c)) = self.cmp_mem.cmp_bar_focus.take() {
            let id = self.cmp_mem.cmp_bar_focus_id.take();
            self.cmp_mem.cmp_saved_bar = Some((r, c, id));
        } else {
            self.cmp_mem.cmp_saved_bar = None;
        }
    }
}

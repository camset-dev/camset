//! The top bar: the file's badge and its firmware, the File menu, and the buttons for the camera and the pages.

use crate::*;

impl App {
    /// Register an enabled interactive TopBar control in visual left-to-right order, paint its focus ring strictly
    /// from the authoritative `(tb.row, tb.idx)` slot while roving top-bar focus is active (never stray `has_focus()`),
    /// and return `true` when fallback `Enter`/`Space` activation fired for this slot before `egui` focus settled.
    pub(crate) fn register_top_bar_slot(&self, ui: &egui::Ui, row: TopBarRow, resp: &egui::Response) -> bool {
        let slot_idx = match row {
            TopBarRow::Row1 => {
                let mut v = self.top_row1_ids.borrow_mut();
                let i = v.len();
                v.push(resp.id);
                i
            }
            TopBarRow::Row2 => {
                let mut v = self.top_row2_ids.borrow_mut();
                let i = v.len();
                v.push(resp.id);
                i
            }
        };
        let active = !self.modal_open()
            && !self.any_popup_or_menu_open(ui.ctx())
            && self.top_bar_focus.is_some_and(|tb| tb.row == row && tb.idx == slot_idx);
        if active {
            ui.ctx().data_mut(|d| d.insert_temp::<Option<egui::Id>>(egui::Id::new("camset_active_top_bar_id"), Some(resp.id)));
            if resp.id != egui::Id::new(SEARCH_ID) {
                paint_focus_ring(ui, resp);
            }
        }
        self.top_bar_activate_id.get() == Some(resp.id) && active
    }

    /// File name, save date and firmware badge of the opened file. Returns the file's layout when
    /// its Describe for support… was clicked.
    fn file_badge(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let Some(d) = &self.doc else {
            ui.label(RichText::new("no file").color(tone::weak(ui.visuals())));
            return None;
        };
        let src_tip = self.doc_identity_tooltip(Src::A);
        let model_chip = self.doc_model_and_camera(Src::A);
        let filename = self.display_name_for(Src::A);
        let multi = self.letters_in_use();
        let a_tone = Src::A.tone(ui.visuals());
        let name_rich = if multi {
            RichText::new(format!("A · {filename}")).strong().color(a_tone)
        } else {
            RichText::new(&filename).strong()
        };
        let is_rtl = ui.layout().prefer_right_to_left();
        let show_edit_anyway = self.offers_edit_anyway(d);
        let show_edit_draft = self.offers_edit_draft(d);
        let show_draft_on = !self.expert_unlock_edits() && self.draft_unlocked_for_doc(d);

        enum BadgeAct {
            OpenWith,
            EditDraft,
            EditAnyway,
            Describe,
        }
        let mut badge_slots: Vec<(egui::Response, BadgeAct)> = Vec::new();
        let mut open_draft_unlock = false;
        let mut open_unchecked = false;
        let mut export_clicked = false;
        let chosen;
        let msg = if is_rtl {
            let (ow_choice, ow_resp) = self.open_with_menu(ui);
            chosen = ow_choice;
            if let Some(r) = ow_resp {
                badge_slots.push((r, BadgeAct::OpenWith));
            }
            if show_edit_draft {
                let r = ui.small_button("Edit draft anyway…")
                    .on_hover_text("Unlock draft definition settings for editing outside Expert mode; edits are flagged as not checked");
                if r.clicked() { open_draft_unlock = true; }
                badge_slots.push((r, BadgeAct::EditDraft));
            } else if show_draft_on {
                ui.label(RichText::new("⚠ draft: editing on").small().color(tone::caution(ui.visuals())))
                    .on_hover_text("Draft settings unlocked for editing; unverified edits are flagged as not checked before saving or writing");
            }
            if show_edit_anyway {
                let r = ui.small_button("Edit anyway…").on_hover_text("Change the settings this firmware keeps where the editor expects them; the others stay locked");
                if r.clicked() { open_unchecked = true; }
                badge_slots.push((r, BadgeAct::EditAnyway));
            }
            let mut desc_resp = None;
            let m = self.firmware_badge_inner(ui, &d.edited, &d.signature, d.unchecked_ok, Some(&mut desc_resp));
            if let Some(r) = desc_resp {
                badge_slots.push((r, BadgeAct::Describe));
            }
            if let Some(chip) = &model_chip {
                ui.label(RichText::new(chip).small().color(tone::weak(ui.visuals()))).on_hover_text(&src_tip);
            }
            ui.label(name_rich).on_hover_text(&src_tip);
            m
        } else {
            ui.label(name_rich).on_hover_text(&src_tip);
            if let Some(chip) = &model_chip {
                ui.label(RichText::new(chip).small().color(tone::weak(ui.visuals()))).on_hover_text(&src_tip);
            }
            let mut desc_resp = None;
            let m = self.firmware_badge_inner(ui, &d.edited, &d.signature, d.unchecked_ok, Some(&mut desc_resp));
            if let Some(r) = desc_resp {
                badge_slots.push((r, BadgeAct::Describe));
            }
            if show_edit_anyway {
                let r = ui.small_button("Edit anyway…").on_hover_text("Change the settings this firmware keeps where the editor expects them; the others stay locked");
                if r.clicked() { open_unchecked = true; }
                badge_slots.push((r, BadgeAct::EditAnyway));
            }
            if show_edit_draft {
                let r = ui.small_button("Edit draft anyway…")
                    .on_hover_text("Unlock draft definition settings for editing outside Expert mode; edits are flagged as not checked");
                if r.clicked() { open_draft_unlock = true; }
                badge_slots.push((r, BadgeAct::EditDraft));
            } else if show_draft_on {
                ui.label(RichText::new("⚠ draft: editing on").small().color(tone::caution(ui.visuals())))
                    .on_hover_text("Draft settings unlocked for editing; unverified edits are flagged as not checked before saving or writing");
            }
            let (ow_choice, ow_resp) = self.open_with_menu(ui);
            chosen = ow_choice;
            if let Some(r) = ow_resp {
                badge_slots.push((r, BadgeAct::OpenWith));
            }
            m
        };
        if is_rtl {
            badge_slots.reverse();
        }
        for (resp, act) in badge_slots {
            let kbd_act = self.register_top_bar_slot(ui, TopBarRow::Row2, &resp);
            if kbd_act {
                match act {
                    BadgeAct::OpenWith => crate::window::widgets::request_open_menu_trigger(ui.ctx(), resp.id),
                    BadgeAct::EditDraft => open_draft_unlock = true,
                    BadgeAct::EditAnyway => open_unchecked = true,
                    BadgeAct::Describe => export_clicked = true,
                }
            }
        }
        let layout_out = if msg.is_some() {
            msg
        } else if export_clicked {
            Some(Self::layout_json(&d.edited))
        } else {
            None
        };
        if open_unchecked {
            self.unchecked_src = Src::A;
            self.show_unchecked = true;
        }
        if open_draft_unlock {
            self.draft_unlock_src = Src::A;
            self.show_draft_unlock = true;
        }
        if let Some(choice) = chosen {
            self.override_definition(choice);
        }
        layout_out
    }

    /// Expert mode: "Open with…" beside the file name, every definition found, and the one the file's header picks.
    /// The choice, when one was made (`override_definition` carries it out), and its trigger response.
    fn open_with_menu(&self, ui: &mut egui::Ui) -> (Option<Option<Origin>>, Option<egui::Response>) {
        let Some(d) = self.doc.as_ref().filter(|_| self.expert_tech_details()) else {
            return (None, None);
        };
        let mut pick = None;
        let title = if d.override_def.is_some() { "⚙ Open with… (chosen by hand)" } else { "Open with…" };
        let resp = focused_menu_button(ui, title, |ui| {
            let menu_id = ui.layer_id().id;
            ui.label(RichText::new("Read this file with another camera definition: the names shown become that definition's. Editing still needs a checked layout or Edit anyway, and a save or a write says which definition was used.").small().color(tone::weak(ui.visuals())));
            let first_r = ui.add_enabled(d.override_def.is_some(), egui::Button::new("The definition its header picks"));
            focus_first_on_open(ui, menu_id, &first_r);
            if first_r.clicked() {
                pick = Some(None);
                ui.close_menu();
            }
            ui.separator();
            let mut ow_items = Vec::new();
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for s in &self.defs.list {
                    let text = format!("{} firmware {} ({}{})", s.model, s.firmware(), s.origin.word(), if s.overridden { ", yours is used instead" } else { "" });
                    let path = s.origin.path().map(shown_path).unwrap_or_default();
                    let r = menu_check_row(ui, s.origin == self.schema.origin, text).on_hover_text(path);
                    focus_first_on_open(ui, menu_id, &r);
                    ow_items.push((r.clicked(), s.origin.clone()));
                }
            });
            for (clicked, orig) in ow_items {
                if clicked {
                    pick = Some(Some(orig));
                    ui.close_menu();
                }
            }
        }).response.on_hover_text("Expert mode: read this file with another camera definition");
        (pick, Some(resp))
    }

    /// Model, save date, and whether the file's record layout matches a verified firmware.
    /// Returns the file's layout (`layout_json`) when its Describe for support… was clicked.
    fn firmware_badge_inner(
        &self,
        ui: &mut egui::Ui,
        c: &CamSet,
        signature: &str,
        unchecked_ok: bool,
        mut describe_resp_out: Option<&mut Option<egui::Response>>,
    ) -> Option<String> {
        let is_rtl = ui.layout().prefer_right_to_left();
        let unknown = self.schema.layout(signature).filter(|_| self.schema.camera.knows(c) && c.checksums_ok()).is_none();
        let mut export_clicked = false;

        let mut render_export = |ui: &mut egui::Ui| -> bool {
            if !unknown {
                return false;
            }
            let r = ui.small_button("Describe for support…").on_hover_text("Save a description of how this file is laid out, without any settings values, so support for this firmware can be added");
            let clicked = r.clicked();
            if let Some(slot) = describe_resp_out.as_deref_mut() {
                *slot = Some(r);
            }
            clicked
        };

        if is_rtl && render_export(ui) {
            export_clicked = true;
        }
        // the video system the file was saved under, after the firmware, where the block says where it is
        let (video, video_tip) = video_badge(c);

        match self.schema.layout(signature).filter(|_| self.schema.camera.knows(c)) {
            _ if !c.checksums_ok() => {
                let info = if self.expert_tech_details() {
                    let which = if c.header_checksum_ok() { "trailer checksum".to_string() } else { Self::header_checksum_name(c) };
                    format!("{} · saved {}\nThe file's {which} does not match what its camera definition says: the file may be damaged, or the definition may not describe it. It is shown, but never edited.", c.model(), self.stamp_words(&c.timestamp()))
                } else {
                    format!("{} · saved {}\nThis settings file appears corrupted or incomplete, so it is open as view-only.", c.model(), self.stamp_words(&c.timestamp()))
                };
                ui.label(RichText::new("⚠ file looks damaged: view only").color(tone::bad(ui.visuals())).strong())
                    .on_hover_text(info);
            }
            Some(l) if self.schema.is_unverified_draft() => {
                let layout = if self.expert_tech_details() { format!(" (layout {signature})") } else { String::new() };
                let info = format!(
                    "{} · saved {}{video_tip}\nThis firmware is covered by an unverified draft definition{layout}: settings stay view-only unless unlocked with \"Edit draft anyway…\".\n{}",
                    c.model(), self.stamp_words(&c.timestamp()), l.note_shown(self.expert_tech_details())
                ).trim_end().to_string();
                ui.label(RichText::new(format!("⚠ draft firmware {}{video}", l.firmware)).color(tone::caution(ui.visuals())).strong())
                    .on_hover_text(info);
            }
            Some(l) if self.schema.is_mixed_draft() => {
                let layout = if self.expert_tech_details() { format!(" (layout {signature})") } else { String::new() };
                let detail = if self.schema.has_unverified_draft() {
                    format!(
                        "This firmware is covered by a partly verified definition ({} of {} settings verified on camera{layout}): camera-verified settings can be edited; unverified settings stay view-only unless unlocked with \"Edit draft anyway…\".",
                        self.schema.proved(),
                        self.schema.settings.len()
                    )
                } else {
                    format!(
                        "This firmware is covered by a partly verified definition ({} settings verified on camera{layout}): mapped settings can be edited; remaining camera menus have not been mapped yet.",
                        self.schema.proved()
                    )
                };
                let info = format!(
                    "{} · saved {}{video_tip}\n{detail}\n{}",
                    c.model(), self.stamp_words(&c.timestamp()), l.note_shown(self.expert_tech_details())
                ).trim_end().to_string();
                ui.label(RichText::new(format!("⚠ partly verified firmware {}{video}", l.firmware)).color(tone::caution(ui.visuals())).strong())
                    .on_hover_text(info);
            }
            Some(l) => {
                let layout = if self.expert_tech_details() { format!(" (layout {signature})") } else { String::new() };
                // the layout's note is the mapping team's words: Expert mode only (`note_shown`)
                let info = format!("{} · saved {}{video_tip}\nThis file's firmware has been checked: the editor knows where every setting is{layout}.\n{}", c.model(), self.stamp_words(&c.timestamp()), l.note_shown(self.expert_tech_details())).trim_end().to_string();
                ui.label(RichText::new(format!("✔ firmware {}{video}", l.firmware)).color(tone::ok(ui.visuals())))
                    .on_hover_text(info);
            }
            None if unchecked_ok => {
                let info = format!(
                    "{} · saved {}{video_tip}\nThe settings this firmware keeps where the editor expects them can be changed; the others stay locked. \
                     A value a newer firmware changed may be refused or changed by the camera; writing to the camera reads it first \
                     (↩ Put the camera back) and reads it back afterwards. Checked firmware: {}.",
                    c.model(), self.stamp_words(&c.timestamp()), self.schema.firmwares()
                );
                ui.label(RichText::new(format!("⚠ firmware {} not checked: editing on{video}", c.firmware())).color(tone::caution(ui.visuals())).strong())
                    .on_hover_text(info);
            }
            None if self.foreign_model(c).is_some() => {
                let model = c.model();
                ui.label(RichText::new(format!("⚠ {model} is not supported yet: view only")).color(tone::bad(ui.visuals())).strong())
                    .on_hover_text(format!("{}\nSupported so far: {}.", self.foreign_words(&model), self.defs.works_with().join(", ")));
            }
            None => {
                let layout = if self.expert_tech_details() { format!(" (layout {signature})") } else { String::new() };
                let info = format!(
                    "{} · saved {}{video_tip}\nThis file comes from a firmware the editor has not checked yet{layout}; \
                     a firmware update can move or resize settings. \
                     Settings are shown, but editing and saving are off so the file cannot be damaged.",
                    c.model(), self.stamp_words(&c.timestamp())
                );
                ui.label(RichText::new(format!("⚠ firmware {} not checked: view only{video}", c.firmware())).color(tone::bad(ui.visuals())).strong())
                    .on_hover_text(info);
            }
        };

        if !is_rtl && render_export(ui) {
            export_clicked = true;
        }

        if export_clicked {
            Some(Self::layout_json(c))
        } else {
            None
        }
    }

    pub(crate) fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().interact_size.y = 26.0;
        ui.spacing_mut().button_padding = egui::vec2(8.0, 4.0);

        let has_doc = self.doc.is_some();
        let has_any = has_doc || self.compare.is_some();
        let can_save = self.can_save();
        let can_save_as = self.can_save_as();
        let n_changes = self.doc.as_ref().map(|d| d.changes_len()).unwrap_or(0);
        let has_edits = !self.undo.is_empty() || !self.redo.is_empty() || n_changes > 0;
        let busy = self.link_ui.camera_job.is_some();

        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            // Mode switcher
            let edit_allowed = self.doc.is_some() || self.compare.is_none();
            let edit_sc = format_shortcut(&ctx, &KEY_MODE_EDIT);
            let edit_tip = if !edit_allowed {
                format!("File A is closed. Open a file as A (or move B to A in Compare) to use Edit mode. ({edit_sc})")
            } else if self.doc.is_some() && self.letters_in_use() {
                format!("Edit File A ({}) ({edit_sc})", self.display_name_for(Src::A))
            } else if self.doc.is_some() {
                format!("Edit {} ({edit_sc})", self.display_name_for(Src::A))
            } else {
                format!("Edit the open file ({edit_sc})")
            };
            let edit_resp = ui
                .add_enabled_ui(edit_allowed, |ui| {
                    toolbar_toggle_button(ui, self.mode == Mode::Edit, RichText::new("Edit").strong(), Some(egui::vec2(76.0, 26.0)))
                })
                .inner
                .on_hover_text(&edit_tip)
                .on_disabled_hover_text(&edit_tip);
            let edit_kbd = edit_allowed && self.register_top_bar_slot(ui, TopBarRow::Row1, &edit_resp);
            if edit_resp.clicked() || edit_kbd {
                let ptr_click = edit_resp.clicked() && ui.input(|i| i.pointer.any_released() || i.pointer.any_pressed());
                if ptr_click && !edit_kbd {
                    edit_resp.surrender_focus();
                    self.top_bar_focus = None;
                    self.top_bar_locked_id.set(None);
                    self.top_bar_activate_id.set(None);
                }
                self.mode = Mode::Edit;
                if ptr_click && !edit_kbd && self.view == View::Main && self.doc.is_some() {
                    self.focus = Focus::Items;
                    self.ensure_single_pane_selection();
                }
            }
            let cmp_sc = format_shortcut(&ctx, &KEY_MODE_COMPARE);
            let cmp_resp = toolbar_toggle_button(ui, self.mode == Mode::Compare, RichText::new("Compare").strong(), Some(egui::vec2(76.0, 26.0)))
                .on_hover_text(format!("Compare settings side by side (files A, B, Base, live vs memories, or shooting modes) ({cmp_sc})"));
            let cmp_kbd = self.register_top_bar_slot(ui, TopBarRow::Row1, &cmp_resp);
            if cmp_resp.clicked() || cmp_kbd {
                let ptr_click = cmp_resp.clicked() && ui.input(|i| i.pointer.any_released() || i.pointer.any_pressed());
                if ptr_click && !cmp_kbd {
                    cmp_resp.surrender_focus();
                    self.top_bar_focus = None;
                    self.top_bar_locked_id.set(None);
                    self.top_bar_activate_id.set(None);
                }
                self.mode = Mode::Compare;
            }
            self.top_mode_ids.set([Some(edit_resp.id), Some(cmp_resp.id)]);
            ui.separator();

            match self.mode {
                Mode::Edit => {
                    let ftp_active = self.ftp.ftp_doc.is_some() && (self.view == View::Ftp || self.doc.is_none());
                    // File group: File menu + View menu + Save button directly on the bar
                    self.file_menu(ui, can_save, can_save_as, has_edits);
                    self.view_menu(ui);
                    let ctx = ui.ctx().clone();
                    if ftp_active {
                        let tip = format!("Choose an encryption password and save as an encrypted FTPSET.DAT file ({})", format_shortcut(&ctx, &KEY_SAVE));
                        let r = ui.button("Save").on_hover_text(tip);
                        let kbd_act = self.register_top_bar_slot(ui, TopBarRow::Row1, &r);
                        if r.clicked() || kbd_act {
                            self.open_ftp_save_prompt();
                        }
                    } else if has_doc {
                        let save_tip = if self.can_quick_save_for(Src::A) {
                            format!("Save edits to {} ({})", self.display_name_for(Src::A), format_shortcut(&ctx, &KEY_SAVE))
                        } else if self.doc.as_ref().is_some_and(|d| d.unsaved() == 0 && matches!(d.source, Source::Camera { .. })) {
                            format!("Save the camera's settings to a .DAT file ({})", format_shortcut(&ctx, &KEY_SAVE))
                        } else {
                            format!("Save edited file (opens Save As on first save to protect the original file; {})", format_shortcut(&ctx, &KEY_SAVE))
                        };
                        let disabled_save_tip = if !self.editable() {
                            self.view_only_why(false)
                        } else {
                            "No unsaved edits to save (use File > Save As… to save a copy under a new name)".into()
                        };
                        let r = ui.add_enabled(can_save, egui::Button::new("Save")).on_hover_text(save_tip).on_disabled_hover_text(disabled_save_tip);
                        let kbd_act = can_save && self.register_top_bar_slot(ui, TopBarRow::Row1, &r);
                        if r.clicked() || kbd_act {
                            self.save_for(Src::A, ui.ctx());
                        }
                    }

                    // Undo and Redo: always shown when a file is open, so the row does not jump
                    if has_doc {
                        ui.separator();
                        let undo_tip = format!("Undo the last edit ({})", format_shortcut(&ctx, &KEY_UNDO));
                        let ur = ui.add_enabled(!self.undo.is_empty(), egui::Button::new("↺ Undo"))
                            .on_hover_text(&undo_tip)
                            .on_disabled_hover_text(format!("Nothing to undo ({})", format_shortcut(&ctx, &KEY_UNDO)));
                        let u_kbd = !self.undo.is_empty() && self.register_top_bar_slot(ui, TopBarRow::Row1, &ur);
                        if ur.clicked() || u_kbd {
                            self.undo();
                        }
                        let redo_tip = format!("Redo ({})", format_shortcut(&ctx, &KEY_REDO));
                        let rr = ui.add_enabled(!self.redo.is_empty(), egui::Button::new("↻ Redo"))
                            .on_hover_text(&redo_tip)
                            .on_disabled_hover_text(format!("Nothing to redo ({})", format_shortcut(&ctx, &KEY_REDO)));
                        let r_kbd = !self.redo.is_empty() && self.register_top_bar_slot(ui, TopBarRow::Row1, &rr);
                        if rr.clicked() || r_kbd {
                            self.redo();
                        }
                    }

                    // Camera group (deduplicated)
                    ui.separator();
                    let (dot_color, state_text, state_desc) = match &self.link_ui.link_state {
                        LinkState::Up { at } if self.link_ui.last_camera_report.as_ref().is_some_and(|r| !r.ok) => {
                            (tone::caution(ui.visuals()), "warning".to_string(), format!("The camera answered at {} with warnings", self.stamp_words(at)))
                        }
                        LinkState::Up { at } => {
                            (tone::ok(ui.visuals()), format!("last read {}", when_words(at)), format!("The camera answered at {}", self.stamp_words(at)))
                        }
                        LinkState::Down { why } => {
                            (tone::bad(ui.visuals()), "disconnected".to_string(), format!("Camera action failed: {why}"))
                        }
                        LinkState::Untried => {
                            (ui.visuals().text_color(), "not checked".to_string(), "No camera action yet this session".to_string())
                        }
                    };
                    let helper = self.have_helper();
                    let cam_btn_text = self.camera_button_text(true);
                    let which = self.prefs.current_camera().map(|i| &self.prefs.cameras[i])
                        .and_then(|k| camera_words(&k.name, Some(&self.defs.model_words(&k.model)))).map(|w| format!("{w}\n")).unwrap_or_default();
                    let cam_sc = format_shortcut(&ctx, &KEY_CAMERA);
                    let cam_tooltip = if helper {
                        format!("{which}{cam_btn_text} · {state_text}\n{state_desc}\nClick to open Connect to the camera ({cam_sc})")
                    } else {
                        format!("Reading from and writing to the camera need the camera link program, which is not in the download. Click to see how to set it up; settings files from the card work without it. ({cam_sc})")
                    };
                    let dot_color = if helper { dot_color } else { ui.visuals().text_color() };
                    let cr = ui.add(egui::Button::new(RichText::new(cam_btn_text).color(dot_color))).on_hover_text(cam_tooltip);
                    let c_kbd = self.register_top_bar_slot(ui, TopBarRow::Row1, &cr);
                    if cr.clicked() || c_kbd {
                        self.link_ui.show_connect = true;
                    }
                    if helper {
                        let rr = ui.add_enabled(!busy, egui::Button::new("⬇ Read")).on_hover_text(self.read_tip(&format!("; {}", format_shortcut(&ctx, &KEY_READ))));
                        let r_kbd = !busy && self.register_top_bar_slot(ui, TopBarRow::Row1, &rr);
                        if rr.clicked() || r_kbd {
                            self.start_camera_job(None);
                        }
                    }
                    let write_label = if n_changes > 0 { format!("⬆ Write ({n_changes})…") } else { "⬆ Write…".to_string() };
                    // off, with the reason on hover, whenever a write would be refused (the sample, a file view only, busy)
                    let blocked = self.send_blocked();
                    if helper && has_doc {
                        let wr_sc = format_shortcut(&ctx, &KEY_WRITE);
                        let wr_ok = blocked.is_none();
                        let wr = ui.add_enabled(wr_ok, egui::Button::new(write_label))
                            .on_hover_text(format!("Write this file to the camera: the camera is read first, then the Write window lists what changes before anything is written. The camera restarts ({wr_sc})"))
                            .on_disabled_hover_text(format!("{} ({wr_sc})", blocked.unwrap_or_default()));
                        let w_kbd = wr_ok && self.register_top_bar_slot(ui, TopBarRow::Row1, &wr);
                        if wr.clicked() || w_kbd {
                            self.send_to_camera();
                        }
                    }
                    if busy {
                        busy_spinner(ui);
                    }
                }
                Mode::Compare => {
                    let mut layout: Option<String> = None; // a badge's Describe for support… was clicked
                    self.compare_menu_bar(ui);
                    self.view_menu(ui);
                    if has_any {
                        ui.separator();
                        let ctx = ui.ctx().clone();
                        let can_u = !self.undo.is_empty();
                        let u_r = ui.add_enabled(can_u, egui::Button::new("↺ Undo"))
                            .on_hover_text(format!("Undo the last edit across A or B ({})", format_shortcut(&ctx, &KEY_UNDO)))
                            .on_disabled_hover_text(format!("Nothing to undo ({})", format_shortcut(&ctx, &KEY_UNDO)));
                        let u_kbd = can_u && self.register_top_bar_slot(ui, TopBarRow::Row1, &u_r);
                        if u_r.clicked() || u_kbd {
                            self.undo();
                        }
                        let can_r = !self.redo.is_empty();
                        let r_r = ui.add_enabled(can_r, egui::Button::new("↻ Redo"))
                            .on_hover_text(format!("Redo ({})", format_shortcut(&ctx, &KEY_REDO)))
                            .on_disabled_hover_text(format!("Nothing to redo ({})", format_shortcut(&ctx, &KEY_REDO)));
                        let r_kbd = can_r && self.register_top_bar_slot(ui, TopBarRow::Row1, &r_r);
                        if r_r.clicked() || r_kbd {
                            self.redo();
                        }
                    }
                    if self.compare.is_some() || self.base.is_some() {
                        ui.separator();
                        self.compare_base_menu(ui, &mut layout);
                    }
                    ui.separator();
                    self.compare_slot_menu(ui, Src::A, &mut layout);
                    ui.separator();
                    self.compare_slot_menu(ui, Src::B, &mut layout);
                    if let Some(l) = layout {
                        self.export_layout(ui.ctx(), l);
                    }
                }
            }

            // Right-aligned on Row 1: Settings button
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let sr = ui.button("⚙ Settings").on_hover_text(format!("Theme, text size, camera connection, backups, keyboard shortcuts and more ({})", format_shortcut(ui.ctx(), &KEY_SETTINGS)));
                let s_kbd = self.register_top_bar_slot(ui, TopBarRow::Row1, &sr);
                if sr.clicked() || s_kbd {
                    self.show_settings = !self.show_settings;
                }
            });
        });

        if self.mode == Mode::Edit && self.doc.is_none() {
            return;
        }

        ui.add_space(4.0);
        let mut defer_file_badge = false;
        let row2_narrow = ui.available_width() < if !self.menus().is_empty() { 1260.0 } else { 900.0 };
        let mut draw_row2 = |ui: &mut egui::Ui| match self.mode {
            Mode::Edit => {
                self.back_to_compare_ui(ui);
                if !self.menus().is_empty() {
                    self.top_bar_menu_selector(ui, None);
                    ui.separator();
                }
                ui.label("Editing:");
                let editing = self.editing_sets();
                let others: Vec<usize> = (1..self.n_sections()).filter(|s| !editing.contains(s)).collect();
                for s in editing {
                    let lbl = self.schema.camera.target_name(s);
                    let tip = self.section_tooltip(s);
                    let r = toolbar_toggle_button(ui, self.target == s, lbl, None).on_hover_text(tip);
                    let kbd_act = self.register_top_bar_slot(ui, TopBarRow::Row2, &r);
                    if r.clicked() || kbd_act {
                        self.target = s;
                    }
                }
                if self.expert_all_memories() && !others.is_empty() {
                    struct OtherGroup {
                        mode: Option<String>,
                        items: Vec<(usize, String, String)>,
                    }
                    let (_, raw_groups) = self.schema.camera.grouped_sections(&others);
                    let other_groups: Vec<OtherGroup> = raw_groups.into_iter().map(|(m, secs)| {
                        let items = secs.into_iter().map(|s| (s, self.schema.camera.target_name(s), self.section_tooltip(s))).collect();
                        OtherGroup { mode: m.map(str::to_string), items }
                    }).collect();
                    let combo_tip = if others.contains(&self.target) {
                        self.section_tooltip(self.target)
                    } else {
                        "Choose a memory set from another shooting mode".to_string()
                    };
                    let r = egui::ComboBox::from_id_salt("other_sets")
                        .selected_text(if others.contains(&self.target) { self.schema.camera.target_name(self.target) } else { "Other memories".into() })
                        .show_ui(ui, |ui| {
                            full_width_combo_menu(ui, |ui| {
                                for (idx, g) in other_groups.iter().enumerate() {
                                    if idx > 0 {
                                        ui.separator();
                                    }
                                    if let Some(mode) = &g.mode {
                                        ui.label(RichText::new(mode).small().strong().color(tone::weak(ui.visuals())));
                                    }
                                    for (s, lbl, tip) in &g.items {
                                        let sr = ui.selectable_value(&mut self.target, *s, lbl).on_hover_text(tip);
                                        focus_first_on_open(ui, ui.layer_id().id, &sr);
                                        if sr.has_focus() {
                                            sr.scroll_to_me(None);
                                        }
                                    }
                                }
                            });
                        });
                    let cb_resp = named(r.response, "Other memories to edit").on_hover_text(combo_tip);
                    crate::window::widgets::register_combo_trigger(ui.ctx(), cb_resp.id, cb_resp.id.with("popup"));
                    if self.register_top_bar_slot(ui, TopBarRow::Row2, &cb_resp) {
                        crate::window::widgets::request_open_menu_trigger(ui.ctx(), cb_resp.id);
                    }
                }
                ui.separator();
                let search_w = (ui.available_width() - 280.0).clamp(175.0, 260.0);
                let search_tip = format!("Search settings, menu groups, or option values ({})", format_shortcut(ui.ctx(), &KEY_FIND));
                let resp = named(ui.add(egui::TextEdit::singleline(&mut self.search).id(egui::Id::new(SEARCH_ID)).hint_text(RichText::new("🔍 Search settings…").color(tone::weak(ui.visuals()))).desired_width(search_w)), "Search settings, groups or values").on_hover_text(search_tip);
                let _ = self.register_top_bar_slot(ui, TopBarRow::Row2, &resp);
                // the pages that filter their own rows keep the search on them
                if resp.changed() && !self.search.trim().is_empty() && !matches!(self.view, View::Records | View::Unmapped | View::Memories) {
                    self.view = View::Search;
                }
                if self.mode == Mode::Edit && self.doc.is_some() && !self.search.trim().is_empty() && !matches!(self.view, View::Search | View::Memories | View::Records | View::Unmapped) {
                    let back_r = ui.button("← Back to search").on_hover_text("Return to your active search results");
                    let back_kbd = self.register_top_bar_slot(ui, TopBarRow::Row2, &back_r);
                    if back_r.clicked() || back_kbd {
                        self.exit_top_bar(ui.ctx());
                        self.view = View::Search;
                        self.focus = Focus::Items;
                    }
                }
                if !self.search.is_empty() {
                    let clr_r = named(ui.small_button("✖"), "Clear the search").on_hover_text("Clear the search");
                    ui.ctx().data_mut(|d| d.insert_temp::<Option<egui::Id>>(egui::Id::new("camset_clear_search_id"), Some(clr_r.id)));
                    let clr_kbd = self.register_top_bar_slot(ui, TopBarRow::Row2, &clr_r);
                    if clr_r.clicked() || clr_kbd {
                        self.search.clear();
                        if self.view == View::Search {
                            self.view = View::Main;
                        }
                    }
                } else {
                    ui.ctx().data_mut(|d| d.insert_temp::<Option<egui::Id>>(egui::Id::new("camset_clear_search_id"), None));
                }
                let oc_r = ui.checkbox(&mut self.only_changed, "Only edited");
                let oc_kbd = self.register_top_bar_slot(ui, TopBarRow::Row2, &oc_r);
                if oc_kbd {
                    self.only_changed = !self.only_changed;
                }

                if row2_narrow {
                    defer_file_badge = true;
                } else {
                    let badge_min_w = 530.0
                        + if self.doc.as_ref().is_some_and(|d| self.offers_edit_draft(d) || self.offers_edit_anyway(d)) { 115.0 } else { 0.0 }
                        + if self.expert_tech_details() { 95.0 } else { 0.0 };
                    if ui.available_width() >= badge_min_w {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let Some(layout) = self.file_badge(ui) {
                                self.export_layout(ui.ctx(), layout);
                            }
                        });
                    } else {
                        defer_file_badge = true;
                    }
                }
            }
            Mode::Compare => {
                let ctx = ui.ctx().clone();
                if self.doc.is_some() && self.compare.is_some() {
                    let sw_r = ui.button("⇄ Swap A ↔ B")
                        .on_hover_text(format!("Swap File A and File B in place ({}; keeps unsaved edits on both files)", format_shortcut(&ctx, &KEY_SWAP)));
                    let sw_kbd = self.register_top_bar_slot(ui, TopBarRow::Row2, &sw_r);
                    if sw_r.clicked() || sw_kbd {
                        self.swap_a_b();
                    }
                    ui.separator();
                } else if self.doc.is_none() && self.compare.is_some() {
                    let mv_r = ui.button("Move B → A")
                        .on_hover_text("Move File B into File A so you can edit it in Edit mode");
                    let mv_kbd = self.register_top_bar_slot(ui, TopBarRow::Row2, &mv_r);
                    if mv_r.clicked() || mv_kbd {
                        self.swap_a_b();
                    }
                    ui.separator();
                }
                if self.can_save_for(Src::A) && self.can_save_for(Src::B) {
                    let sa_r = ui.button("Save All")
                        .on_hover_text(format!("Save both File A and File B ({})", format_shortcut(&ctx, &KEY_SAVE_ALL)));
                    let sa_kbd = self.register_top_bar_slot(ui, TopBarRow::Row2, &sa_r);
                    if sa_r.clicked() || sa_kbd {
                        self.save_all(&ctx);
                    }
                    ui.separator();
                }
                if !self.any_mode_col(&self.cols) && !self.menus().is_empty() {
                    let cols = self.cols.clone();
                    let bar_menu = self.compare_menu();
                    let (diffs, _) = self.cached_compare_sidebar(&cols, false, bar_menu.as_deref());
                    self.top_bar_menu_selector(ui, diffs);
                    ui.separator();
                }
                // which settings are compared is the Menu's on the left (`compare_side_bar`), as in Edit
                let search_tip = format!("Search settings, menu groups, or option values ({})", format_shortcut(ui.ctx(), &KEY_FIND));
                let s_resp = named(ui.add(egui::TextEdit::singleline(&mut self.search).id(egui::Id::new(SEARCH_ID)).hint_text(RichText::new("🔍 Search settings…").color(tone::weak(ui.visuals()))).desired_width(200.0)), "Search settings, groups or values").on_hover_text(search_tip);
                let _ = self.register_top_bar_slot(ui, TopBarRow::Row2, &s_resp);
                ui.separator();
                let cur_filter = self.diff_filter();
                let mut picked_filter = None;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (f, lbl, tip) in [
                        (DiffFilter::All, "All", "Show every setting (both differing and matching)"),
                        (DiffFilter::Diffs, "Diffs", "Show only settings that differ between columns"),
                        (DiffFilter::Same, "Same", "Show only settings that match across columns"),
                    ] {
                        let fr = toolbar_toggle_button(ui, cur_filter == f, lbl, None).on_hover_text(tip);
                        let f_kbd = self.register_top_bar_slot(ui, TopBarRow::Row2, &fr);
                        if fr.clicked() || f_kbd {
                            picked_filter = Some(f);
                        }
                    }
                });
                if let Some(f) = picked_filter {
                    self.set_diff_filter(f);
                    if f != DiffFilter::Same {
                        self.prefs.matrix_only_diff = f == DiffFilter::Diffs;
                        self.prefs.save();
                    }
                }
                let raw_r = ui.checkbox(&mut self.show_raw, "Show raw values");
                let raw_kbd = self.register_top_bar_slot(ui, TopBarRow::Row2, &raw_r);
                if raw_kbd {
                    self.show_raw = !self.show_raw;
                }
                if raw_r.changed() || raw_kbd {
                    self.prefs.show_raw = self.show_raw;
                    self.prefs.save();
                }
                if self.expert_record_pages() {
                    let rm_r = ui.checkbox(&mut self.cmp_mem.compare_records, "Record map")
                        .on_hover_text("Every record in file order, mapped or not, so unmapped records can be compared next to their neighbours");
                    if self.register_top_bar_slot(ui, TopBarRow::Row2, &rm_r) {
                        self.cmp_mem.compare_records = !self.cmp_mem.compare_records;
                    }
                }
            }
        };
        if row2_narrow {
            ui.horizontal_wrapped(|ui| draw_row2(ui));
        } else {
            ui.horizontal(|ui| draw_row2(ui));
        }
        if defer_file_badge {
            ui.horizontal_wrapped(|ui| {
                if let Some(layout) = self.file_badge(ui) {
                    self.export_layout(ui.ctx(), layout);
                }
            });
        }
        // Dedicated active-file identity banner in Edit mode whenever Compare files (B or Base) are also open
        if self.mode == Mode::Edit && self.doc.is_some() && self.letters_in_use() {
            let a_name = self.display_name_for(Src::A);
            let a_edits = self.unsaved_for(Src::A);
            let a_hover = self.doc.as_ref().map(|d| format!("File A: {}", d.path.display())).unwrap_or_default();
            let swap_target = self.compare.is_some().then(|| self.display_name_for(Src::B));
            let base_name = self.base.is_some().then(|| self.display_name_for(Src::Base));
            let v = ui.visuals().clone();
            let mut do_swap = false;
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                egui::Frame::new()
                    .fill(tone::boxed(&v))
                    .stroke(egui::Stroke::new(1.0_f32, tone::focus(&v)))
                    .corner_radius(2.0)
                    .inner_margin(egui::Margin::symmetric(8, 2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(RichText::new(format!("Editing File A: {a_name}")).strong().color(Src::A.tone(&v)))
                                .on_hover_text(&a_hover);
                            if a_edits > 0 {
                                ui.label(RichText::new(format!("· {EDIT_MARK} {a_edits}")).small().color(tone::edit(&v)));
                            }
                        });
                    });
                if let Some(b_name) = swap_target {
                    let sw_r = ui.button(RichText::new(format!("⇄ Swap to File B ({b_name})")).color(Src::B.tone(&v)))
                        .on_hover_text(format!("Swap File A and File B so you edit {b_name} here (keeps unsaved edits on both files) ({})", format_shortcut(ui.ctx(), &KEY_SWAP)));
                    let sw_kbd = self.register_top_bar_slot(ui, TopBarRow::Row2, &sw_r);
                    if sw_r.clicked() || sw_kbd {
                        do_swap = true;
                    }
                }
                if let Some(base) = base_name {
                    ui.label(RichText::new(format!("Base: {base} (read-only)")).small().color(Src::Base.tone(&v)));
                }
            });
            if do_swap {
                self.swap_a_b();
            }
        }
        // which file each letter of the compare's column names is, said once
        if self.mode == Mode::Compare && self.letters_in_use() {
            ui.horizontal_wrapped(|ui| {
                for src in [Src::Base, Src::A, Src::B] {
                    if self.set_for(src).is_none() {
                        continue;
                    }
                    ui.label(RichText::new(format!("{} = {}", src.letter(), self.file_name_of(src))).color(src.tone(ui.visuals())));
                    ui.add_space(12.0);
                }
            });
            // file B or the base from another firmware of this camera: what that means, in normal-size text
            if let Some(note) = self.firmware_note() {
                ui.add(egui::Label::new(RichText::new(format!("⚠ {note}")).color(tone::caution(ui.visuals())).strong()).wrap());
            }
            if let Some(note) = self.video_systems_note() {
                ui.add(egui::Label::new(RichText::new(note).small().color(tone::caution(ui.visuals()))).wrap());
            }
        }
        if self.mode == Mode::Edit && self.target != 0 {
            ui.label(RichText::new(format!(
                "{} is a memory: changes here apply when it is recalled, not to the live settings.",
                self.schema.camera.target_name(self.target)
            )).small().italics());
        }
        if let Some(model) = self.foreign_a() {
            ui.label(RichText::new(format!("⚠ {}", self.foreign_words(&model))).color(tone::bad(ui.visuals())));
        }
    }

    /// The sets the "Editing:" row offers as buttons, the window's: `editing_sets_in` for the set edited and the menu
    /// shown, as the page's row has them.
    pub(crate) fn editing_sets(&self) -> Vec<usize> {
        self.editing_sets_in(self.target, self.menu_shown().as_deref())
    }

    /// The File menu: opening (and the recent files and bundled samples), saving, exporting, the kept copies, the edit history, closing.
    /// The View dropdown menu: one-shot expand/collapse (current view and entire file) and quick display toggles.
    fn view_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let has_doc = self.doc.is_some();
        let has_any = has_doc || self.compare.is_some() || self.base.is_some();
        let view_sc = format_shortcut(&ctx, &menu_mnemonic_shortcut(is_mac_os(&ctx), egui::Key::V));
        let vm = focused_menu_button(ui, "View ⏷", |ui| {
            let menu_id = ui.layer_id().id;
            ui.set_min_width(250.0);
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                let first_r = ui.add_enabled(has_any, egui::Button::new("Expand all in view").shortcut_text(format_shortcut(&ctx, &KEY_EXPAND_ALL)))
                    .on_hover_text("Expand every foldable group in the current view");
                focus_first_on_open(ui, menu_id, &first_r);
                if first_r.has_focus() { first_r.scroll_to_me(None); }
                if first_r.clicked() {
                    self.fold_all(false);
                    ui.close_menu();
                }
                let r2 = ui.add_enabled(has_any, egui::Button::new("Collapse all in view").shortcut_text(format_shortcut(&ctx, &KEY_COLLAPSE_ALL)))
                    .on_hover_text("Collapse every foldable group in the current view");
                focus_first_on_open(ui, menu_id, &r2);
                if r2.has_focus() { r2.scroll_to_me(None); }
                if r2.clicked() {
                    self.fold_all(true);
                    ui.close_menu();
                }
                ui.separator();
                let r3 = ui.add_enabled(has_doc, egui::Button::new("Expand entire file (all tabs)"))
                    .on_hover_text("Expand every tab, group, menu heading, and screen across the open file");
                focus_first_on_open(ui, menu_id, &r3);
                if r3.has_focus() { r3.scroll_to_me(None); }
                if r3.clicked() {
                    self.fold_entire_file(false);
                    ui.close_menu();
                }
                let r4 = ui.add_enabled(has_doc, egui::Button::new("Collapse entire file (all tabs)"))
                    .on_hover_text("Collapse every tab, group, and menu heading across the open file");
                focus_first_on_open(ui, menu_id, &r4);
                if r4.has_focus() { r4.scroll_to_me(None); }
                if r4.clicked() {
                    self.fold_entire_file(true);
                    ui.close_menu();
                }
                if has_any {
                    ui.separator();
                    let ctx = ui.ctx().clone();
                    let tabs_mode = self.tabs_rail_mode(&ctx);
                    ui.label(RichText::new("Menu pane").small().color(tone::weak(ui.visuals())));
                    for (m, lbl, tip) in [
                        (RailMode::PinnedOpen, "Pinned open", "Keep the Menu pane docked open at full width"),
                        (RailMode::AutoExpand, "Expandable (flyout)", "Keep compact icon rail and pop open on hover or arrow focus"),
                        (RailMode::PinnedCollapsed, "Pinned collapsed", "Lock compact Sony-style icon rail without auto-expanding"),
                    ] {
                        let mr = menu_check_row(ui, tabs_mode == m, lbl).on_hover_text(tip);
                        focus_first_on_open(ui, menu_id, &mr);
                        if mr.clicked() {
                            self.set_tabs_rail_mode(&ctx, m);
                            ui.close_menu();
                        }
                    }
                    if self.mode == Mode::Edit && matches!(self.view, View::Tab(_)) && has_doc {
                        ui.add_space(2.0);
                        let grp_mode = self.groups_rail_mode(&ctx);
                        ui.label(RichText::new("Subgroups pane").small().color(tone::weak(ui.visuals())));
                        for (m, lbl, tip) in [
                            (RailMode::PinnedOpen, "Pinned open", "Keep the Subgroups pane docked open at full width"),
                            (RailMode::AutoExpand, "Expandable (flyout)", "Keep compact numbered rail and pop open on hover or arrow focus"),
                            (RailMode::PinnedCollapsed, "Pinned collapsed", "Lock compact numbered rail without auto-expanding"),
                        ] {
                            let mr = menu_check_row(ui, grp_mode == m, lbl).on_hover_text(tip);
                            focus_first_on_open(ui, menu_id, &mr);
                            if mr.clicked() {
                                self.set_groups_rail_mode(&ctx, m);
                                ui.close_menu();
                            }
                        }
                    }
                }
                ui.separator();
                let cur_ai = self.prefs.clean_ai_help_mode();
                for (mode, label, tip) in [
                    (AiHelpMode::Brief, "Photographer guide: Brief", "Show concise 1-sentence AI summaries (real camera help always stays on top)"),
                    (AiHelpMode::Detailed, "Photographer guide: Detailed", "Show summary plus extended photographer tips"),
                    (AiHelpMode::Off, "Photographer guide: Off", "Hide AI photographer guide (keeps real camera help)"),
                ] {
                    let ar = menu_check_row(ui, cur_ai == mode, label).on_hover_text(tip);
                    focus_first_on_open(ui, menu_id, &ar);
                    if ar.clicked() {
                        self.set_ai_help_mode(mode);
                        ui.close_menu();
                    }
                }
                ui.separator();
                ui.label(RichText::new("Advanced / Expert").small().color(tone::weak(ui.visuals())));
                if self.mode == Mode::Edit && has_doc && self.places() {
                    let lr1 = menu_check_row(ui, !self.prefs.flat_list, "Layout: As on the camera")
                        .on_hover_text("Show rows grouped and ordered as they appear on the camera");
                    focus_first_on_open(ui, menu_id, &lr1);
                    if lr1.clicked() {
                        self.set_flat_list(false);
                        ui.close_menu();
                    }
                    let lr2 = menu_check_row(ui, self.prefs.flat_list, "Layout: Flat list")
                        .on_hover_text("Show each group's rows as a single flat list");
                    focus_first_on_open(ui, menu_id, &lr2);
                    if lr2.clicked() {
                        self.set_flat_list(true);
                        ui.close_menu();
                    }
                }
                let raw_r = menu_check_row(ui, self.prefs.show_raw, "Show raw values")
                    .on_hover_text("Show the stored number beside each value's name");
                focus_first_on_open(ui, menu_id, &raw_r);
                if raw_r.clicked() {
                    self.prefs.show_raw = !self.prefs.show_raw;
                    self.show_raw = self.prefs.show_raw;
                    self.prefs.save();
                    ui.close_menu();
                }
                let hid_r = menu_check_row(ui, self.expert_hidden_settings(), "Show hidden settings")
                    .on_hover_text("Show internal and off-menu settings that do not appear in the camera's own menus");
                focus_first_on_open(ui, menu_id, &hid_r);
                if hid_r.clicked() {
                    self.set_show_hidden_settings(!self.expert_hidden_settings());
                    ui.close_menu();
                }
                let unl_r = menu_check_row(ui, self.expert_unlock_edits(), "Unlock unverified settings")
                    .on_hover_text("Allow editing settings not yet verified on a camera body (Save and Write to camera still flag unchecked values)");
                focus_first_on_open(ui, menu_id, &unl_r);
                if unl_r.clicked() {
                    self.set_unlock_unproved_edits(!self.expert_unlock_edits());
                    ui.close_menu();
                }
                let exp_r = menu_check_row(ui, self.prefs.expert, "Expert mode")
                    .on_hover_text("Turn Expert mode options on or off (individual options are in Settings > Editing & Compare)");
                focus_first_on_open(ui, menu_id, &exp_r);
                if exp_r.clicked() {
                    self.prefs.expert = !self.prefs.expert;
                    self.sync_expert_state();
                    self.prefs.save();
                    ui.close_menu();
                }
            });
        }).response.on_hover_text(format!("Expand or collapse menus and quick display options ({view_sc})"));
        let mut tr = self.top_menu_triggers.get();
        tr.view = Some(vm.id);
        self.top_menu_triggers.set(tr);
        if self.register_top_bar_slot(ui, TopBarRow::Row1, &vm) {
            crate::window::widgets::request_open_menu_trigger(ui.ctx(), vm.id);
        }
    }

    fn file_menu(&mut self, ui: &mut egui::Ui, can_save: bool, can_save_as: bool, has_edits: bool) {
        let ctx = ui.ctx().clone();
        let has_doc = self.doc.is_some();
        let ftp_active = self.mode == Mode::Edit && self.ftp.ftp_doc.is_some() && (self.view == View::Ftp || self.doc.is_none());
        let n_changes = self.doc.as_ref().map(|d| d.changes_len()).unwrap_or(0);
        let mut open: Option<PathBuf> = None;
        let mut pick_sample: Option<(String, String)> = None;
        let fm = focused_menu_button(ui, "File ⏷", |ui| {
            let menu_id = ui.layer_id().id;
            ui.set_min_width(220.0);
            let first_r = ui.add(egui::Button::new("Open…").shortcut_text(format_shortcut(&ctx, &KEY_OPEN)));
            focus_first_on_open(ui, menu_id, &first_r);
            if first_r.clicked() {
                self.ask(ui.ctx(), DialogKind::OpenA, None);
                ui.close_menu();
            }
            if ui.button("FTP Settings (FTPSET.DAT)…")
                .on_hover_text("Open an encrypted Sony FTP settings file (FTPSET.DAT)")
                .clicked()
            {
                self.ask(ui.ctx(), DialogKind::OpenFtp, None);
                ui.close_menu();
            }
            let ftp_supported = self.doc.is_none()
                || self.schema.camera.ftp_server.is_some()
                || !self.schema.camera.ftp_records.is_empty();
            if self.have_helper()
                && ftp_supported
                && ui.add_enabled(self.link_ui.camera_job.is_none(), egui::Button::new("⬇ Read FTP from camera"))
                    .on_hover_text("Download the camera's live internal FTP transfer settings directly from memory (no file on the memory card needed)")
                    .clicked()
            {
                self.start_read_ftp();
                ui.close_menu();
            }
            ui.add_enabled_ui(!self.prefs.recent.is_empty(), |ui| {
                focused_submenu_button(ui, "Recent", |ui, close_parent| {
                    let sub_id = ui.layer_id().id;
                    for r in &self.prefs.recent {
                        let p = Path::new(r);
                        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                        // the folder too, so two cards' CAMSET01.DAT can be told apart
                        let folder = p.parent().and_then(|d| d.file_name()).map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
                        let label = if folder.is_empty() { name } else { format!("{name}  ({folder})") };
                        let br = ui.button(label).on_hover_text(r);
                        focus_first_on_open(ui, sub_id, &br);
                        if br.has_focus() { br.scroll_to_me(None); }
                        if br.clicked() {
                            open = Some(PathBuf::from(r));
                            *close_parent = true;
                        }
                    }
                });
            });
            let (verified, mixed, draft) = self.sample_groups_by_tier();
            ui.add_enabled_ui(!verified.is_empty() || !mixed.is_empty() || !draft.is_empty(), |ui| {
                focused_submenu_button(ui, "Samples", |ui, close_parent| {
                    let sub_id = ui.layer_id().id;
                    ui.set_min_width(240.0);
                    egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                        if !verified.is_empty() {
                            ui.label(RichText::new("Verified").small().color(tone::weak(ui.visuals())));
                            for entry in &verified {
                                let br = ui.button(format!("{} (fw {})", entry.words, entry.firmware))
                                    .on_hover_text(format!("Open scrubbed sample for {} firmware {}", entry.words, entry.firmware));
                                focus_first_on_open(ui, sub_id, &br);
                                if br.has_focus() { br.scroll_to_me(None); }
                                if br.clicked() {
                                    pick_sample = Some((entry.model.clone(), entry.firmware.clone()));
                                    *close_parent = true;
                                }
                            }
                        }
                        if !mixed.is_empty() {
                            if !verified.is_empty() {
                                ui.separator();
                            }
                            ui.label(RichText::new("Partly verified").small().color(tone::weak(ui.visuals())));
                            for entry in &mixed {
                                let br = ui.button(format!("{} (fw {})", entry.words, entry.firmware))
                                    .on_hover_text("Partly verified definition — camera-verified settings are editable; unverified settings open view-only until unlocked.");
                                focus_first_on_open(ui, sub_id, &br);
                                if br.has_focus() { br.scroll_to_me(None); }
                                if br.clicked() {
                                    pick_sample = Some((entry.model.clone(), entry.firmware.clone()));
                                    *close_parent = true;
                                }
                            }
                        }
                        if (!verified.is_empty() || !mixed.is_empty()) && !draft.is_empty() {
                            ui.separator();
                        }
                        if !draft.is_empty() {
                            ui.label(RichText::new("Draft (view-only)").small().color(tone::weak(ui.visuals())));
                            for entry in &draft {
                                let br = ui.button(format!("{} (fw {})", entry.words, entry.firmware))
                                    .on_hover_text("Draft definition — opens view-only by default; use \"Edit draft anyway…\" to try editing.");
                                focus_first_on_open(ui, sub_id, &br);
                                if br.has_focus() { br.scroll_to_me(None); }
                                if br.clicked() {
                                    pick_sample = Some((entry.model.clone(), entry.firmware.clone()));
                                    *close_parent = true;
                                }
                            }
                        }
                    });
                });
            });
            let save_enabled = ftp_active || (has_doc && can_save);
            let save_as_enabled = ftp_active || (has_doc && can_save_as);
            let save_hover = if ftp_active {
                "Choose an encryption password and save the open FTP settings as an encrypted Sony FTP settings file (FTPSET.DAT)"
            } else {
                "Save edits in place, or open Save As… on first save to protect the original file"
            };
            let save_as_hover = if ftp_active {
                "Choose an encryption password and save the open FTP settings as an encrypted Sony FTP settings file (FTPSET.DAT)"
            } else {
                "Save a copy under a new name (or onto a memory card)"
            };
            if ui.add_enabled(save_enabled, egui::Button::new("Save").shortcut_text(format_shortcut(&ctx, &KEY_SAVE)))
                .on_hover_text(save_hover)
                .clicked()
            {
                if ftp_active {
                    self.open_ftp_save_prompt();
                } else {
                    self.save_for(Src::A, ui.ctx());
                }
                ui.close_menu();
            }
            if ui.add_enabled(save_as_enabled, egui::Button::new("Save As…").shortcut_text(format_shortcut(&ctx, &KEY_SAVE_AS)))
                .on_hover_text(save_as_hover)
                .clicked()
            {
                if ftp_active {
                    self.open_ftp_save_prompt();
                } else {
                    self.save_as(ui.ctx());
                }
                ui.close_menu();
            }
            let csv_hover = if self.mode == Mode::Compare { "The comparison as shown, as a spreadsheet (export only)" } else { "Export the active memory or Live settings as a CSV spreadsheet" };
            if ui.add_enabled(has_doc, egui::Button::new("Export CSV…")).on_hover_text(csv_hover).clicked() {
                self.export_csv(ui.ctx());
                ui.close_menu();
            }
            ui.separator();
            if ui.button("📂 Backups…").on_hover_text("Every settings file as first opened, and the camera's settings at each read and around each write").clicked() {
                self.show_backups = true;
                self.backups = Self::list_backups();
                ui.close_menu();
            }
            let hist_label = if n_changes > 0 { format!("🕓 Edit history ({n_changes})…") } else { "🕓 Edit history…".to_string() };
            if ui.add_enabled(has_doc && has_edits, egui::Button::new(hist_label)).on_hover_text("Every edit of this session, with its before and after, each one revertable").clicked() {
                self.show_history = true;
                ui.close_menu();
            }
            if ui.add_enabled(has_doc && has_edits && self.editable(), egui::Button::new("↩ Revert all edits"))
                .on_hover_text("Put every setting in File A back to what it was when opened or last saved")
                .on_disabled_hover_text("No editable unsaved edits to revert")
                .clicked()
            {
                self.revert_all_for(Src::A);
                ui.close_menu();
            }
            ui.separator();
            if ui.add_enabled(has_doc, egui::Button::new("Close file").shortcut_text(format_shortcut(&ctx, &KEY_CLOSE))).on_hover_text("Close the open files; with edits not saved yet, it asks first: Save As…, Discard edits or Cancel").clicked() {
                self.close_file();
                ui.close_menu();
            }
        });
        let file_sc = format_shortcut(&ctx, &menu_mnemonic_shortcut(is_mac_os(&ctx), egui::Key::F));
        let fm_resp = fm.response.on_hover_text(format!("File menu: open, FTP, recent, samples, save, export CSV, backups, history, revert, close ({file_sc})"));
        let mut tr = self.top_menu_triggers.get();
        tr.file = Some(fm_resp.id);
        self.top_menu_triggers.set(tr);
        if self.register_top_bar_slot(ui, TopBarRow::Row1, &fm_resp) {
            crate::window::widgets::request_open_menu_trigger(ui.ctx(), fm_resp.id);
        }
        if let Some(p) = open { self.open(p); }
        if let Some((m, fw)) = pick_sample { self.open_sample_camera(&m, &fw); }
    }

    fn recent_menu(&self, ui: &mut egui::Ui) -> Option<PathBuf> {
        let mut pick = None;
        ui.add_enabled_ui(!self.prefs.recent.is_empty(), |ui| {
            focused_submenu_button(ui, "Recent", |ui, close_parent| {
                let sub_id = ui.layer_id().id;
                for r in &self.prefs.recent {
                    let p = Path::new(r);
                    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let folder = p.parent().and_then(|d| d.file_name()).map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
                    let label = if folder.is_empty() { name } else { format!("{name}  ({folder})") };
                    let br = ui.button(label).on_hover_text(r);
                    focus_first_on_open(ui, sub_id, &br);
                    if br.has_focus() { br.scroll_to_me(None); }
                    if br.clicked() {
                        pick = Some(PathBuf::from(r));
                        *close_parent = true;
                    }
                }
            });
        });
        pick
    }

    fn compare_menu_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let can_csv = self.primary_doc().is_some() && self.cols.len() >= 2;
        let has_any = self.doc.is_some() || self.compare.is_some() || self.base.is_some();
        let n_changes = self.doc.as_ref().map(|d| d.changes_len()).unwrap_or(0)
            + self.compare.as_ref().map(|d| d.changes_len()).unwrap_or(0);
        let has_history = has_any && (!self.undo.is_empty() || !self.redo.is_empty() || n_changes > 0);
        let cm = focused_menu_button(ui, "Compare ⏷", |ui| {
            let menu_id = ui.layer_id().id;
            ui.set_min_width(210.0);
            let can_save_a = self.can_save_for(Src::A);
            let can_save_b = self.can_save_for(Src::B);
            if can_save_a && can_save_b {
                let r = ui.add(egui::Button::new("Save All").shortcut_text(format_shortcut(&ctx, &KEY_SAVE_ALL)))
                    .on_hover_text("Save both File A and File B");
                focus_first_on_open(ui, menu_id, &r);
                if r.clicked() {
                    self.save_all(ui.ctx());
                    ui.close_menu();
                }
                ui.separator();
            } else if can_save_a || can_save_b {
                let src = if can_save_a { Src::A } else { Src::B };
                let label = format!("Save {}", src.letter());
                let r = ui.add(egui::Button::new(label).shortcut_text(format_shortcut(&ctx, &KEY_SAVE)))
                    .on_hover_text("Save edits (opens Save As… on first save to protect the original)");
                focus_first_on_open(ui, menu_id, &r);
                if r.clicked() {
                    self.save_for(src, ui.ctx());
                    ui.close_menu();
                }
                ui.separator();
            }
            if self.doc.is_some() && self.compare.is_some() {
                let r = ui.add(egui::Button::new("⇄ Swap A ↔ B").shortcut_text(format_shortcut(&ctx, &KEY_SWAP)))
                    .on_hover_text("Swap File A and File B in place (keeps unsaved edits on both files)");
                focus_first_on_open(ui, menu_id, &r);
                if r.clicked() {
                    self.swap_a_b();
                    ui.close_menu();
                }
                ui.separator();
            } else if self.doc.is_none() && self.compare.is_some() {
                let r = ui.button("Move B to File A (for Edit)").on_hover_text("Move File B into File A so you can edit it in Edit mode");
                focus_first_on_open(ui, menu_id, &r);
                if r.clicked() {
                    self.swap_a_b();
                    ui.close_menu();
                }
                ui.separator();
            }
            let csv_r = ui.add_enabled(can_csv, egui::Button::new("Export CSV…")).on_hover_text("The comparison as shown, as a spreadsheet (export only)");
            focus_first_on_open(ui, menu_id, &csv_r);
            if csv_r.clicked() {
                self.export_csv(ui.ctx());
                ui.close_menu();
            }
            ui.separator();
            let bk_r = ui.button("📂 Backups…").on_hover_text("Every settings file as first opened, and the camera's settings at each read and around each write");
            focus_first_on_open(ui, menu_id, &bk_r);
            if bk_r.clicked() {
                self.show_backups = true;
                self.backups = Self::list_backups();
                ui.close_menu();
            }
            let hist_label = if n_changes > 0 { format!("🕓 Edit history ({n_changes})…") } else { "🕓 Edit history…".to_string() };
            if ui.add_enabled(has_history, egui::Button::new(hist_label)).on_hover_text("Every edit of this session, with before and after, each revertable").clicked() {
                self.show_history = true;
                ui.close_menu();
            }
            ui.separator();
            if ui.add_enabled(has_any, egui::Button::new("Close all files").shortcut_text(format_shortcut(&ctx, &KEY_CLOSE))).on_hover_text("Close all open files; with unsaved edits, asks first").clicked() {
                self.close_file();
                ui.close_menu();
            }
        });
        let cmp_sc = format_shortcut(&ctx, &menu_mnemonic_shortcut(is_mac_os(&ctx), egui::Key::C));
        let cm_resp = cm.response.on_hover_text(format!("Compare menu: save, swap, export CSV, backups, history, close all ({cmp_sc})"));
        let mut tr = self.top_menu_triggers.get();
        tr.compare = Some(cm_resp.id);
        self.top_menu_triggers.set(tr);
        if self.register_top_bar_slot(ui, TopBarRow::Row1, &cm_resp) {
            crate::window::widgets::request_open_menu_trigger(ui.ctx(), cm_resp.id);
        }
    }

    fn compare_base_menu(&mut self, ui: &mut egui::Ui, layout_out: &mut Option<String>) {
        let mut recent = None;
        let bm = focused_menu_button(ui, RichText::new("Base ⏷").strong().color(Src::Base.tone(ui.visuals())), |ui| {
            let menu_id = ui.layer_id().id;
            ui.set_min_width(200.0);
            let first_r = ui.button("Open…").on_hover_text("Three-way compare: the read-only file A and B both started from");
            focus_first_on_open(ui, menu_id, &first_r);
            if first_r.clicked() {
                self.ask(ui.ctx(), DialogKind::OpenBase, None);
                ui.close_menu();
            }
            recent = self.recent_menu(ui);
            ui.separator();
            if ui.add_enabled(self.base.is_some(), egui::Button::new("Close Base")).on_hover_text("Close the base file (back to a two-way compare)").clicked() {
                self.close_base();
                ui.close_menu();
            }
        });
        let base_sc = format_shortcut(ui.ctx(), &menu_mnemonic_shortcut(is_mac_os(ui.ctx()), egui::Key::E));
        let bm_resp = bm.response.on_hover_text(format!("Base file menu: open or close read-only three-way baseline ({base_sc})"));
        let mut tr = self.top_menu_triggers.get();
        tr.base = Some(bm_resp.id);
        self.top_menu_triggers.set(tr);
        if self.register_top_bar_slot(ui, TopBarRow::Row1, &bm_resp) {
            crate::window::widgets::request_open_menu_trigger(ui.ctx(), bm_resp.id);
        }
        if let Some(p) = recent { self.open_base(p); }
        if let Some((_, c)) = &self.base {
            let base_name = self.display_name_for(Src::Base);
            let base_tip = self.doc_identity_tooltip(Src::Base);
            ui.label(RichText::new(base_name).strong().color(Src::Base.tone(ui.visuals()))).on_hover_text(&base_tip);
            if let Some(chip) = self.doc_model_and_camera(Src::Base) {
                ui.label(RichText::new(chip).small().color(tone::weak(ui.visuals()))).on_hover_text(&base_tip);
            }
            let sig = self.cached_base_signature(c);
            let mut desc_resp = None;
            if let Some(l) = self.firmware_badge_inner(ui, c, &sig, false, Some(&mut desc_resp)) {
                *layout_out = Some(l);
            }
            if let Some(dr) = desc_resp {
                if self.register_top_bar_slot(ui, TopBarRow::Row1, &dr) {
                    *layout_out = Some(Self::layout_json(c));
                }
            }
        } else {
            ui.label(RichText::new("none").color(tone::weak(ui.visuals())));
        }
    }

    pub(crate) fn cached_base_signature(&self, c: &CamSet) -> String {
        let ptr = c.sections.as_ptr() as usize;
        let len = c.sections.len();
        if let Some((p, l, ref sig)) = *self.caches.base_sig_cache.borrow() {
            if p == ptr && l == len {
                return sig.clone();
            }
        }
        let sig = c.layout_signature();
        *self.caches.base_sig_cache.borrow_mut() = Some((ptr, len, sig.clone()));
        sig
    }

    fn compare_slot_menu(&mut self, ui: &mut egui::Ui, src: Src, layout_out: &mut Option<String>) {
        let letter = src.letter();
        let helper = self.have_helper();
        let busy = self.link_ui.camera_job.is_some();
        let has_src = self.doc_for(src).is_some();
        let can_save = self.can_save_for(src);
        let can_save_as = self.can_save_as_for(src);
        let n_changes = self.doc_for(src).map(|d| d.changes_len()).unwrap_or(0);
        let n_unsaved = self.unsaved_for(src);
        let blocked = self.send_blocked_for(src);
        let mut recent = None;

        let ctx = ui.ctx().clone();
        let sm = focused_menu_button(ui, RichText::new(format!("{letter} ⏷")).strong().color(src.tone(ui.visuals())), |ui| {
            let menu_id = ui.layer_id().id;
            ui.set_min_width(220.0);
            let first_r = ui.add(egui::Button::new("Open…").shortcut_text(format_shortcut(&ctx, &KEY_OPEN)))
                .on_hover_text(format!("Open a settings file as file {letter}"));
            focus_first_on_open(ui, menu_id, &first_r);
            if first_r.clicked() {
                self.ask(ui.ctx(), if src == Src::A { DialogKind::OpenA } else { DialogKind::OpenB }, None);
                ui.close_menu();
            }
            recent = self.recent_menu(ui);
            if helper && ui.add_enabled(!busy, egui::Button::new("⬇ Read from camera").shortcut_text(format_shortcut(&ctx, &KEY_READ))).on_hover_text(format!("Read the camera's current settings into file {letter}")).clicked() {
                if src == Src::A { self.start_camera_job(None); } else { self.read_camera_into_b(); }
                ui.close_menu();
            }
            ui.separator();
            let save_as_tip = if self.doc_for(src).is_some_and(|d| d.unsaved() == 0 && matches!(d.source, Source::Camera { .. })) {
                format!("Save the camera's settings from file {letter} to a .DAT file")
            } else {
                format!("Save file {letter} under a new name")
            };
            let save_tip = if self.can_quick_save_for(src) {
                format!("Save edits to {}", self.display_name_for(src))
            } else {
                format!("Save file {letter} (opens Save As… on first save to protect the original)")
            };
            if ui.add_enabled(can_save, egui::Button::new("Save").shortcut_text(format_shortcut(&ctx, &KEY_SAVE))).on_hover_text(save_tip).clicked() {
                self.save_for(src, ui.ctx());
                ui.close_menu();
            }
            if ui.add_enabled(can_save_as, egui::Button::new("Save As…").shortcut_text(format_shortcut(&ctx, &KEY_SAVE_AS))).on_hover_text(save_as_tip).clicked() {
                self.save_as_for(src, ui.ctx());
                ui.close_menu();
            }
            if helper {
                let write_label = if n_changes > 0 { format!("⬆ Write to camera ({n_changes})…") } else { "⬆ Write to camera…".to_string() };
                if ui.add_enabled(has_src && blocked.is_none(), egui::Button::new(write_label).shortcut_text(format_shortcut(&ctx, &KEY_WRITE)))
                    .on_hover_text(format!("Write file {letter} to the camera (reads the camera first)"))
                    .on_disabled_hover_text(blocked.unwrap_or_default()).clicked()
                {
                    self.send_to_camera_for(src);
                    ui.close_menu();
                }
            }
            ui.separator();
            if ui.add_enabled(n_unsaved > 0 && self.editable_src(src), egui::Button::new("↩ Revert all edits")).on_hover_text(format!("Revert all edits in file {letter} back to when it was opened")).clicked() {
                self.revert_all_for(src);
                ui.close_menu();
            }
            if ui.add_enabled(has_src, egui::Button::new(format!("Close {letter}"))).on_hover_text(format!("Close file {letter}; with unsaved edits, asks first")).clicked() {
                if src == Src::A { self.close_a(); } else { self.close_b(); }
                ui.close_menu();
            }
        });
        let slot_key = if src == Src::A { egui::Key::A } else { egui::Key::B };
        let slot_sc = format_shortcut(ui.ctx(), &menu_mnemonic_shortcut(is_mac_os(ui.ctx()), slot_key));
        let sm_resp = sm.response.on_hover_text(format!("File {letter} menu: open, read, save, write, revert, close ({slot_sc})"));
        let mut tr = self.top_menu_triggers.get();
        if src == Src::A { tr.slot_a = Some(sm_resp.id); } else { tr.slot_b = Some(sm_resp.id); }
        self.top_menu_triggers.set(tr);
        if self.register_top_bar_slot(ui, TopBarRow::Row1, &sm_resp) {
            crate::window::widgets::request_open_menu_trigger(ui.ctx(), sm_resp.id);
        }
        if let Some(p) = recent {
            if src == Src::A { self.open(p); } else { self.open_compare(p); }
        }
        let mut quick_save_clicked = false;
        let mut edit_anyway_clicked = false;
        let mut edit_draft_clicked = false;
        if let Some(d) = self.doc_for(src) {
            let name = self.display_name_for(src);
            let chip = self.doc_model_and_camera(src);
            let tip = self.doc_identity_tooltip(src);
            let edits = d.changes_len();
            let offer_edit_anyway = self.offers_edit_anyway(d);
            let offer_edit_draft = self.offers_edit_draft(d);
            let draft_on = !self.expert_unlock_edits() && self.draft_unlocked_for_doc(d);
            ui.label(RichText::new(&name).strong().color(src.tone(ui.visuals()))).on_hover_text(&tip);
            if let Some(chip) = chip {
                ui.label(RichText::new(chip).small().color(tone::weak(ui.visuals()))).on_hover_text(&tip);
            }
            if edits > 0 {
                ui.label(RichText::new(format!("{EDIT_MARK}{edits}")).small().color(tone::edit(ui.visuals())))
                    .on_hover_text(format!("{edits} unsaved edit(s) in file {letter}"));
            }
            if can_save {
                let quick_tip = if self.can_quick_save_for(src) {
                    format!("Save edits to {name}")
                } else {
                    format!("Save file {letter} (opens Save As… on first save to protect the original)")
                };
                let sr = named(ui.small_button("Save"), &format!("Save {letter}")).on_hover_text(quick_tip);
                let s_kbd = self.register_top_bar_slot(ui, TopBarRow::Row1, &sr);
                if sr.clicked() || s_kbd {
                    quick_save_clicked = true;
                }
            }
            let mut desc_resp = None;
            if let Some(l) = self.firmware_badge_inner(ui, &d.edited, &d.signature, d.unchecked_ok, Some(&mut desc_resp)) {
                *layout_out = Some(l);
            }
            if let Some(dr) = desc_resp {
                if self.register_top_bar_slot(ui, TopBarRow::Row1, &dr) {
                    *layout_out = Some(Self::layout_json(&d.edited));
                }
            }
            if offer_edit_anyway {
                let er = ui.small_button("Edit anyway…").on_hover_text(format!("Allow editing compatible settings in file {letter}"));
                let e_kbd = self.register_top_bar_slot(ui, TopBarRow::Row1, &er);
                if er.clicked() || e_kbd {
                    edit_anyway_clicked = true;
                }
            }
            if offer_edit_draft {
                let dr = ui.small_button("Edit draft anyway…")
                    .on_hover_text(format!("Unlock draft definition settings in file {letter} for editing outside Expert mode"));
                let d_kbd = self.register_top_bar_slot(ui, TopBarRow::Row1, &dr);
                if dr.clicked() || d_kbd {
                    edit_draft_clicked = true;
                }
            } else if draft_on {
                ui.label(RichText::new("⚠ draft: editing on").small().color(tone::caution(ui.visuals())))
                    .on_hover_text(format!("Draft settings unlocked for editing in file {letter}; unverified edits are flagged as not checked before saving or writing"));
            }
        } else {
            ui.label(RichText::new("none").color(tone::weak(ui.visuals())));
        }
        if quick_save_clicked {
            self.save_for(src, ui.ctx());
        }
        if edit_anyway_clicked {
            self.unchecked_src = src;
            self.show_unchecked = true;
        }
        if edit_draft_clicked {
            self.draft_unlock_src = src;
            self.show_draft_unlock = true;
        }
    }
}

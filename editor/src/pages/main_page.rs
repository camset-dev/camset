//! The welcome page, and the Main page: the camera's own Main page tiles for the set edited.

use crate::*;

/// A bundled sample camera entry for the Sample cameras picker and `File > Samples` menu.
pub(crate) struct SampleEntry {
    pub(crate) model: String,
    pub(crate) firmware: String,
    pub(crate) words: String,
}

/// A Main tile whose live value the file does not hold (the shutter speed and aperture set on the dials), and why.
pub(crate) const ON_CAMERA: &str = "on the camera";

const ON_CAMERA_HOVER: &str = "The live settings in the file do not hold this value: it is set on the camera. The memories keep the value they were registered with.";

pub(crate) type ResolvedMainTile = (Vec<(Setting, Option<String>)>, Option<(String, String)>);

/// One rendered row inside the `"All Main settings"` grid below the `Main` tiles, shared between layout and keyboard navigation.
pub(crate) enum MainBottomRow {
    Fraction { caption: String, settings: Vec<Setting> },
    Setting { caption: String, label: String, setting: Box<Setting> },
    MrRecall { caption: String, info: ShootModeMainInfo },
}

impl MainBottomRow {
    pub(crate) fn caption(&self) -> &str {
        match self {
            Self::Fraction { caption, .. }
            | Self::Setting { caption, .. }
            | Self::MrRecall { caption, .. } => caption.as_str(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ShootModeDialLock {
    pub(crate) locked_by_dial: bool,
    pub(crate) setup_dial_setting: Option<Setting>,
    pub(crate) setup_dial_label: Option<String>,
    pub(crate) menu_override_active: bool,
}

impl App {
    /// Detect whether Stills Live `Shoot Mode` is controlled by the physical Mode Dial or overridden to `Set with Menu`.
    pub(crate) fn shoot_mode_dial_state(&self, doc: &Doc, s: &Setting, target: usize) -> Option<ShootModeDialLock> {
        if target != 0 || s.area != "global" {
            return None;
        }
        let is_stills_shoot_mode = (s.row.first().map(String::as_str) == Some("Shoot Mode")
            || s.name == "Exposure mode (P/A/S/M)"
            || s.name.starts_with("Shoot Mode Dial"))
            && (s.row_menus.is_empty() || !s.row_menus.iter().all(|m| m == "Movie" || m == "S&Q"));
        if !is_stills_shoot_mode || (s.scalar && self.schema.camera.dial().is_empty()) {
            return None;
        }
        let setup_dial_setting = self
            .schema
            .settings
            .iter()
            .find(|x| x.area == "global" && x.name.eq_ignore_ascii_case("Shooting Mode Dial"))
            .cloned();
        let setup_dial_label = setup_dial_setting
            .as_ref()
            .map(|ds| Self::describe(ds, doc.value(0, ds.slot())));
        let menu_override_active = setup_dial_label
            .as_deref()
            .is_some_and(|l| l.eq_ignore_ascii_case("Set with Menu"));
        let locked_by_dial = !s.scalar && !menu_override_active;
        (locked_by_dial || setup_dial_setting.is_some()).then_some(ShootModeDialLock {
            locked_by_dial,
            setup_dial_setting,
            setup_dial_label,
            menu_override_active,
        })
    }

    /// True when `s` is editable as a scalar choice/number in `target`, including Stills Live `Shoot Mode`
    /// once `Shooting Mode Dial` in Setup is set to `Set with Menu`.
    pub(crate) fn effective_scalar_in(&self, s: &Setting, target: usize) -> bool {
        s.scalar
            || (s.count == 1
                && matches!(s.size, 1 | 2 | 4 | 8)
                && s.values.len() >= 2
                && self.doc.as_ref().is_some_and(|doc| {
                    self.shoot_mode_dial_state(doc, s, target)
                        .is_some_and(|st| st.menu_override_active)
                }))
    }

    /// Whether a tile showing setting `s` alone changes it in place in set `target`, the window's tile and the page's
    /// alike (with editing on): a number with its range or two named values or more, held by the file in the shape it
    /// was mapped in, and not view only outside Expert mode (`locked_why`).
    pub(crate) fn tile_changes_in_place(&self, s: &Setting, target: usize) -> bool {
        self.effective_scalar_in(s, target) && self.doc.as_ref().is_some_and(|d| d.value(target, s.slot()).is_some()) && self.shape_ok_in(s, target)
            && !self.locked(s, target) && (self.edit_range(s).is_some() || s.values.len() >= 2)
    }

    /// The camera's Main page: a grid of tiles with the key settings (stills or movie), and the
    /// same settings below as rows to edit and compare. Values follow the set being edited.
    /// Whether the editor is currently on the welcome screen (no file or comparison open).
    pub(crate) fn on_welcome(&self) -> bool {
        (self.mode == Mode::Edit && self.doc.is_none() && self.ftp.ftp_doc.is_none())
            || (self.mode == Mode::Compare && self.doc.is_none() && self.compare.is_none() && self.base.is_none())
    }

    /// Return `(n_cards, n_recent, n_samples)` navigation stops currently visible on the welcome screen.
    pub(crate) fn welcome_counts(&self) -> (usize, usize, usize) {
        let n_cards = 2 + usize::from(!self.defs.samples().is_empty());
        let n_recent = self.prefs.recent.len();
        let n_samples = if self.show_samples && !self.defs.samples().is_empty() {
            let (v, m, d) = self.sample_groups_by_tier();
            v.len() + m.len() + d.len()
        } else {
            0
        };
        (n_cards, n_recent, n_samples)
    }

    /// One large clickable card of the welcome screen; true when clicked.
    fn welcome_card(ui: &mut egui::Ui, title: &str, sub: &str, active: bool, kbd_focused: bool) -> egui::Response {
        let id = ui.id().with(("welcome_card", title));
        let hovered = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let v = ui.visuals().clone();
        // Sony-orange selection when keyboard-focused; slightly shaded when hovered or expanded.
        let fill = if kbd_focused {
            tone::focus_tile(&v)
        } else if active || hovered {
            tone::boxed(&v)
        } else {
            tone::raised(&v)
        };
        let stroke = if kbd_focused || active {
            egui::Stroke::new(1.5_f32, tone::focus(&v))
        } else {
            egui::Stroke::NONE
        };
        let title_col = if kbd_focused { tone::focus_tile_fg(&v) } else { v.strong_text_color() };
        let sub_col = if kbd_focused { tone::focus_tile_cap(&v) } else { tone::weak(&v) };
        let resp = egui::Frame::new().fill(fill).stroke(stroke).corner_radius(2).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
            ui.set_min_size(egui::vec2(260.0, 120.0));
            ui.set_max_width(260.0);
            ui.vertical(|ui| {
                ui.add(egui::Label::new(RichText::new(title).size(20.0).strong().color(title_col)).selectable(false));
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(sub).color(sub_col)).selectable(false).wrap());
            });
        }).response.interact(egui::Sense::click());
        // named by its words, without the symbol in front
        let resp = as_button(resp, title.trim_start_matches(|c: char| !c.is_alphanumeric()));
        ui.ctx().data_mut(|d| d.insert_temp(id, resp.hovered()));
        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
        resp
    }

    /// The Recent files column rendered below the welcome cards.
    fn draw_welcome_recent_ui(
        &self,
        ui: &mut egui::Ui,
        focused_idx: Option<usize>,
        activate: bool,
        want_scroll: bool,
        pick_recent: &mut Option<String>,
    ) {
        ui.label(RichText::new("Recent files").strong());
        ui.add_space(4.0);
        for (i, r) in self.prefs.recent.iter().enumerate() {
            let name = Path::new(r).file_name().unwrap_or_default().to_string_lossy().to_string();
            let is_foc = focused_idx == Some(i);
            let resp = if is_foc {
                as_link(
                    ui.selectable_label(true, RichText::new(&name).strong().color(tone::chosen_text(ui.visuals()))).on_hover_text(r),
                    &name,
                )
            } else {
                as_link(ui.link(&name).on_hover_text(r), &name)
            };
            if is_foc && want_scroll {
                resp.scroll_to_me(Some(egui::Align::Center));
            }
            if resp.clicked() || (is_foc && activate) {
                *pick_recent = Some(r.clone());
            }
        }
    }

    /// Bundled sample camera tables grouped into Verified, Partly verified, and Draft (view-only).
    fn draw_sample_tiers_ui(&self, ui: &mut egui::Ui, id_salt: &str, pick: &mut Option<(String, String)>) {
        let (verified, mixed, draft) = self.sample_groups_by_tier();
        if verified.is_empty() && mixed.is_empty() && draft.is_empty() {
            ui.label("No bundled sample cameras found.");
            return;
        }
        struct SampleTier<'a> {
            key: &'static str,
            heading: String,
            note: Option<&'static str>,
            entries: &'a [SampleEntry],
            fixed_hover: Option<&'static str>,
        }
        let tiers = [
            SampleTier {
                key: "verified",
                heading: format!("Verified ({})", verified.len()),
                note: None,
                entries: &verified,
                fixed_hover: None,
            },
            SampleTier {
                key: "mixed",
                heading: format!("Partly verified ({})", mixed.len()),
                note: Some("Camera-proved core settings editable right away; remaining unverified settings open view-only until unlocked."),
                entries: &mixed,
                fixed_hover: Some("Partly verified definition — proved settings are editable; unverified settings open view-only until unlocked."),
            },
            SampleTier {
                key: "draft",
                heading: format!("Draft — view-only ({})", draft.len()),
                note: Some("Preliminary definitions not yet verified option-by-option on hardware; open view-only by default (use \"Edit draft anyway…\" to try editing)."),
                entries: &draft,
                fixed_hover: Some("Draft definition — opens view-only by default; use \"Edit draft anyway…\" to try editing."),
            },
        ];
        let mut drawn_any = false;
        for tier in tiers {
            if tier.entries.is_empty() { continue; }
            if drawn_any { ui.add_space(10.0); }
            drawn_any = true;
            ui.label(RichText::new(tier.heading).strong());
            if let Some(n) = tier.note {
                ui.add(egui::Label::new(RichText::new(n).small().color(tone::weak(ui.visuals()))).wrap());
            }
            ui.add_space(4.0);
            egui::Grid::new(format!("{id_salt}_{}", tier.key)).striped(true).num_columns(3).spacing([14.0, 4.0]).show(ui, |ui| {
                for entry in tier.entries {
                    ui.label(&entry.words);
                    ui.label(RichText::new(format!("fw {}", entry.firmware)).small().color(tone::weak(ui.visuals())));
                    let hover = tier.fixed_hover.map(str::to_string)
                        .unwrap_or_else(|| format!("Open scrubbed sample for {} firmware {}", entry.words, entry.firmware));
                    let btn = as_button(
                        ui.small_button("Open").on_hover_text(hover),
                        &format!("Open {} (fw {})", entry.words, entry.firmware),
                    );
                    if btn.clicked() {
                        *pick = Some((entry.model.clone(), entry.firmware.clone()));
                    }
                    ui.end_row();
                }
            });
        }
    }

    /// Inline Sample cameras column rendered below the welcome cards (and to the right of Recent files when present),
    /// styled like Recent files as a clean borderless list of clickable links.
    fn draw_welcome_samples_ui(
        &self,
        ui: &mut egui::Ui,
        focused_idx: Option<usize>,
        activate: bool,
        want_scroll: bool,
        pick: &mut Option<(String, String)>,
    ) {
        ui.label(RichText::new("Sample cameras").strong());
        ui.add(egui::Label::new(RichText::new("Verified and partly verified samples edit right away; Draft samples open view-only until unlocked with \"Edit draft anyway…\".").small().color(tone::weak(ui.visuals()))).wrap());
        ui.add_space(4.0);
        let (verified, mixed, draft) = self.sample_groups_by_tier();
        if verified.is_empty() && mixed.is_empty() && draft.is_empty() {
            ui.label(RichText::new("No bundled sample cameras found.").small().color(tone::weak(ui.visuals())));
            return;
        }
        let tiers: [(&str, &[SampleEntry], Option<&str>); 3] = [
            ("Verified", &verified, None),
            (
                "Partly verified",
                &mixed,
                Some("Partly verified sample — proved settings are editable; unverified settings open view-only until unlocked. Never load a sample file onto a real camera."),
            ),
            (
                "Draft — view-only",
                &draft,
                Some("Draft sample — opens view-only by default (use \"Edit draft anyway…\" to try editing). Never load a sample file onto a real camera."),
            ),
        ];
        let mut drawn_any = false;
        let mut s_idx = 0usize;
        for (heading, entries, fixed_hover) in tiers {
            if entries.is_empty() { continue; }
            if drawn_any { ui.add_space(8.0); }
            drawn_any = true;
            ui.label(RichText::new(heading).small().color(tone::weak(ui.visuals())));
            for entry in entries {
                let label = format!("{} (fw {})", entry.words, entry.firmware);
                let hover = fixed_hover.map(str::to_string).unwrap_or_else(|| {
                    format!("Open scrubbed sample for {} firmware {} (never load a sample file onto a real camera)", entry.words, entry.firmware)
                });
                let is_foc = focused_idx == Some(s_idx);
                let resp = if is_foc {
                    as_link(
                        ui.selectable_label(true, RichText::new(&label).strong().color(tone::chosen_text(ui.visuals()))).on_hover_text(hover),
                        &label,
                    )
                } else {
                    as_link(ui.link(&label).on_hover_text(hover), &label)
                };
                if is_foc && want_scroll {
                    resp.scroll_to_me(Some(egui::Align::Center));
                }
                if resp.clicked() || (is_foc && activate) {
                    *pick = Some((entry.model.clone(), entry.firmware.clone()));
                }
                s_idx += 1;
            }
        }
    }

    /// What the window shows before any file is open: the three ways in, the supported models, recent files.
    pub(crate) fn welcome_view(&mut self, ui: &mut egui::Ui) {
        let (n_cards, n_recent, n_samples) = self.welcome_counts();
        let total = n_cards + n_recent + n_samples;
        if total > 0 && self.welcome_idx >= total {
            self.welcome_idx = total - 1;
        }
        let w_idx = self.welcome_idx;
        let w_activate = self.welcome_activate.replace(false);
        let want_scroll = ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("welcome_scroll_focus")).unwrap_or(false));
        let rec_foc = (w_idx >= n_cards && w_idx < n_cards + n_recent).then(|| w_idx - n_cards);
        let samp_foc = (w_idx >= n_cards + n_recent).then(|| w_idx - (n_cards + n_recent));

        ui.add_space(40.0);
        egui::Frame::new().inner_margin(egui::Margin::symmetric(40, 0)).show(ui, |ui| {
            ui.heading(RichText::new("Camset Editor").size(30.0).strong());
            ui.add_space(6.0);
            ui.label(RichText::new("See and change your Sony camera's settings in plain words, compare setups, and write them back to the camera.").size(15.0));
            ui.add_space(24.0);
            let (mut read, mut open, mut sample) = (false, false, false);
            let helper = self.have_helper();
            let has_samples = !self.defs.samples().is_empty();
            let multi_samples = self.defs.samples().len() > 1;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.spacing_mut().item_spacing.y = 16.0;
                // the camera the read goes to, when the editor knows it: "Studio a1 II over the network"
                let read_sub = if helper { self.read_sub() } else { "Reading the camera needs an extra program you set up once. Click to see how.".to_string() };
                let open_sub = self.open_hint();
                let mut card_i = 0usize;
                // without the camera link program, files come first: that is what works
                if helper {
                    let is_foc = w_idx == card_i;
                    let r = Self::welcome_card(ui, "⬇ Read from camera", &read_sub, false, is_foc);
                    if is_foc && want_scroll { r.scroll_to_me(Some(egui::Align::Center)); }
                    if r.clicked() || (is_foc && w_activate) { read = true; self.welcome_idx = card_i; }
                    card_i += 1;
                }
                {
                    let is_foc = w_idx == card_i;
                    let r = Self::welcome_card(ui, "📂 Open a settings file", &open_sub, false, is_foc)
                        .on_hover_text(format!("Open a settings file saved by the camera ({})", format_shortcut(ui.ctx(), &KEY_OPEN)));
                    if is_foc && want_scroll { r.scroll_to_me(Some(egui::Align::Center)); }
                    if r.clicked() || (is_foc && w_activate) { open = true; self.welcome_idx = card_i; }
                    card_i += 1;
                }
                if !helper {
                    let is_foc = w_idx == card_i;
                    let r = Self::welcome_card(ui, "⬇ Read from camera", &read_sub, false, is_foc);
                    if is_foc && want_scroll { r.scroll_to_me(Some(egui::Align::Center)); }
                    if r.clicked() || (is_foc && w_activate) { read = true; self.welcome_idx = card_i; }
                    card_i += 1;
                }
                // offered when a definition names a sample that is there (`camera.sample`)
                if has_samples {
                    let is_foc = w_idx == card_i;
                    let r = Self::welcome_card(ui, "✨ Explore a sample", "Look around with a sample camera, no setup needed.", self.show_samples && multi_samples, is_foc);
                    if is_foc && want_scroll { r.scroll_to_me(Some(egui::Align::Center)); }
                    if r.clicked() || (is_foc && w_activate) { sample = true; self.welcome_idx = card_i; }
                }
            });
            if read {
                self.show_samples = false;
                if !helper || self.prefs.link.is_empty() { self.link_ui.show_connect = true; } else { self.start_camera_job(None); }
            }
            if open {
                self.show_samples = false;
                self.ask(ui.ctx(), DialogKind::OpenA, None);
            }
            if sample {
                if multi_samples {
                    self.show_samples = !self.show_samples;
                    if self.show_samples {
                        self.welcome_idx = n_cards + n_recent;
                    }
                } else {
                    self.open_sample();
                    if self.view == View::Main && self.doc.is_some() {
                        self.focus = crate::window::keys::Focus::Items;
                        self.ensure_single_pane_selection();
                    }
                }
            }
            ui.add_space(20.0);
            ui.label(RichText::new(NOT_SONY).small().color(tone::weak(ui.visuals())));
            // which editor this is: the status bar's version, at its right end (a click opens Settings > About), alone
            if self.defs.shipped_dir.is_none() {
                let looked: Vec<String> = self.defs.looked_in.iter().map(|d| shown_path(d)).collect();
                ui.label(RichText::new("The camera definitions that come with the editor were not found, so no settings file can be read yet. Reinstall the editor, or add a definition in ⚙ Settings > Camera support & web page.").color(tone::bad(ui.visuals())))
                    .on_hover_text(format!("Looked in:\n{}", looked.join("\n")));
            }
            let has_recent = !self.prefs.recent.is_empty();
            let show_samples = self.show_samples && has_samples;
            let mut pick_recent: Option<String> = None;
            let mut pick_sample: Option<(String, String)> = None;
            if has_recent && show_samples {
                ui.add_space(24.0);
                if ui.available_width() >= 480.0 {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 48.0;
                        ui.vertical(|ui| {
                            ui.set_min_width(180.0);
                            ui.set_max_width(280.0);
                            self.draw_welcome_recent_ui(ui, rec_foc, w_activate, want_scroll, &mut pick_recent);
                        });
                        ui.vertical(|ui| {
                            self.draw_welcome_samples_ui(ui, samp_foc, w_activate, want_scroll, &mut pick_sample);
                        });
                    });
                } else {
                    self.draw_welcome_recent_ui(ui, rec_foc, w_activate, want_scroll, &mut pick_recent);
                    ui.add_space(20.0);
                    self.draw_welcome_samples_ui(ui, samp_foc, w_activate, want_scroll, &mut pick_sample);
                }
            } else if has_recent {
                ui.add_space(24.0);
                self.draw_welcome_recent_ui(ui, rec_foc, w_activate, want_scroll, &mut pick_recent);
            } else if show_samples {
                ui.add_space(24.0);
                self.draw_welcome_samples_ui(ui, samp_foc, w_activate, want_scroll, &mut pick_sample);
            }
            ui.add_space(32.0);
            if let Some(r) = pick_recent {
                self.show_samples = false;
                self.open(PathBuf::from(r));
                if self.view == View::Main && self.doc.is_some() {
                    self.focus = crate::window::keys::Focus::Items;
                    self.ensure_single_pane_selection();
                }
            }
            if let Some((m, fw)) = pick_sample {
                self.show_samples = false;
                self.open_sample_camera(&m, &fw);
                if self.view == View::Main && self.doc.is_some() {
                    self.focus = crate::window::keys::Focus::Items;
                    self.ensure_single_pane_selection();
                }
            }
        });
    }

    /// Bundled sample cameras split into `(verified, mixed, draft)` entries.
    pub(crate) fn sample_groups_by_tier(&self) -> (Vec<SampleEntry>, Vec<SampleEntry>, Vec<SampleEntry>) {
        let mut verified = Vec::new();
        let mut mixed = Vec::new();
        let mut draft = Vec::new();
        for (i, _) in self.defs.samples() {
            let s = &self.defs.list[i];
            let item = SampleEntry {
                model: s.model.clone(),
                firmware: s.firmware().to_string(),
                words: s.model_words(),
            };
            if s.is_unverified_draft() {
                draft.push(item);
            } else if s.is_mixed_draft() {
                mixed.push(item);
            } else {
                verified.push(item);
            }
        }
        (verified, mixed, draft)
    }

    /// The Sample cameras picker window when shown over an open file (e.g. screenshot hook); on the welcome screen,
    /// `welcome_view` renders the list inline instead.
    pub(crate) fn samples_window(&mut self, ctx: &egui::Context) {
        if !self.show_samples || self.on_welcome() { return; }
        let mut shown = true;
        let mut pick: Option<(String, String)> = None;
        let resp = Self::prepare_window(
            &self.prefs,
            ctx,
            "samples",
            egui::Id::new("Sample cameras"),
            egui::Window::new("Sample cameras").open(&mut shown),
            [540.0, 460.0],
            [400.0, 280.0],
        )
        .show(ctx, |ui| {
            modal_window_scope(ui, "samples", None, |ui| {
            ui.add(egui::Label::new(
                RichText::new("Open a bundled scrubbed camera file to explore the editor without connecting a camera. Never load a sample file onto a real camera.")
                    .small()
                    .color(tone::weak(ui.visuals())),
            ).wrap());
            ui.add_space(8.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                self.draw_sample_tiers_ui(ui, "samples", &mut pick);
            });
            });
        });
        self.record_sub_window_rect("samples", resp.as_ref());
        if !shown {
            clear_modal_open_marker(ctx, "samples");
            self.show_samples = false;
        }
        if let Some((m, fw)) = pick {
            self.show_samples = false;
            self.open_sample_camera(&m, &fw);
        }
    }
}

/// One tile's laid-out geometry on the 4-column Main grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MainTileSlot {
    pub(crate) index: usize,
    pub(crate) visual_row: usize,
    pub(crate) col_start: usize,
    pub(crate) col_end: usize,
}

/// One sub-page of Main tiles (e.g. `Some("Main1")`, `Some("Main2")`, or `None` for single-page Stills).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MainPageGroup {
    pub(crate) name: Option<String>,
    /// Each visual row holds the indices into `tiles` rendered left-to-right on that row.
    pub(crate) rows: Vec<Vec<usize>>,
}

/// Full 2D layout of a Main tile set, shared between rendering and 2D keyboard navigation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MainLayout {
    pub(crate) pages: Vec<MainPageGroup>,
    pub(crate) slots: Vec<MainTileSlot>,
}

/// Direction for 2D keyboard navigation over the Main tile grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MainNavDir {
    Left,
    Right,
    Up,
    Down,
}

/// Summary of one body Memory Recall preset (`MR1`, `MR2`, `MR3`) for the active Main mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MainMrSlotInfo {
    pub(crate) section: usize,
    pub(crate) mr_code: String,
    pub(crate) slot_name: String,
    pub(crate) exp_badge: String,
    pub(crate) registered: Option<bool>,
    pub(crate) summary: String,
}

/// Camera-authentic `Main` `Shoot Mode` / `S&Q Shoot Mode` badge and `MR1`–`MR3` / `M1`–`M4` details.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ShootModeMainInfo {
    pub(crate) tile_badge: String,
    pub(crate) full_mode: String,
    pub(crate) hover_details: String,
    pub(crate) mr_slots: Vec<MainMrSlotInfo>,
    pub(crate) bank_label: String,
    pub(crate) has_dedicated_banks: bool,
}

pub(crate) fn is_shoot_mode_tile(tile: &Tile) -> bool {
    matches!(tile.caption.as_str(), "Shoot Mode" | "S&Q Shoot Mode" | "Exposure Mode")
}

/// Parse EV step, shot count, and optional `+`/`-` direction from a Sony bracket label
/// (e.g. `"0.3 EV 3 Img."`, `"Cont. Bracket: 0.5EV 5 Image"`, `"0.3EV 2 images Plus"`).
fn parse_bracket_spec(raw: &str) -> Option<String> {
    let mut ev: Option<String> = None;
    let mut imgs: Option<String> = None;
    let mut sign = "";
    let low = raw.to_ascii_lowercase();
    if low.contains("plus") || raw.trim_end().ends_with('+') {
        sign = "+";
    } else if low.contains("minus") || raw.trim_end().ends_with('-') {
        sign = "-";
    }
    let tokens: Vec<&str> = raw.split(|c: char| c.is_whitespace() || c == ':').filter(|t| !t.is_empty()).collect();
    for (i, tok) in tokens.iter().enumerate() {
        let tl = tok.to_ascii_lowercase();
        if ev.is_none() {
            if let Some(num) = tl.strip_suffix("ev") {
                if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit() || c == '.') {
                    ev = Some(format!("{}EV", num));
                    continue;
                }
            }
            if tl == "ev" && i > 0 && tokens[i - 1].chars().all(|c| c.is_ascii_digit() || c == '.') {
                ev = Some(format!("{}EV", tokens[i - 1]));
                continue;
            }
        }
        if imgs.is_none() && (tl.starts_with("img") || tl.starts_with("image")) && i > 0 && tokens[i - 1].chars().all(|c| c.is_ascii_digit()) {
            imgs = Some(tokens[i - 1].to_string());
        }
    }
    match (ev, imgs) {
        (Some(e), Some(n)) => Some(format!("{e} ×{n}{sign}")),
        (Some(e), None) => Some(e),
        _ => None,
    }
}

/// Parse delay seconds and optional shot count from a Sony self-timer label
/// (e.g. `"10 sec"`, `"Self-timer(Single): 2 sec"`, `"Self-timer(Cont.): 10 Sec. 3 Img."`).
fn parse_timer_spec(raw: &str) -> (Option<String>, Option<String>) {
    let mut secs: Option<String> = None;
    let mut imgs: Option<String> = None;
    let tokens: Vec<&str> = raw.split(|c: char| c.is_whitespace() || c == ':').filter(|t| !t.is_empty()).collect();
    for (i, tok) in tokens.iter().enumerate() {
        let tl = tok.to_ascii_lowercase();
        if secs.is_none() && (tl.starts_with("sec") || tl == "s") && i > 0 && tokens[i - 1].chars().all(|c| c.is_ascii_digit()) {
            secs = Some(tokens[i - 1].to_string());
        } else if imgs.is_none() && (tl.starts_with("img") || tl.starts_with("image")) && i > 0 && tokens[i - 1].chars().all(|c| c.is_ascii_digit()) {
            imgs = Some(tokens[i - 1].to_string());
        }
    }
    (secs, imgs)
}

pub(crate) fn compact_focus_area_badge(raw: &str) -> String {
    let t = raw.trim();
    let low = t.to_ascii_lowercase();
    if let Some(rest) = low.strip_prefix("tracking: ").or_else(|| low.strip_prefix("tracking af ")) {
        let r = rest.trim();
        return match r {
            "wide" => "Trk Wide".into(),
            "zone" => "Trk Zone".into(),
            "center" | "center fix" => "Trk Center".into(),
            "expand spot" | "expanded flexible spot" => "Trk Expand".into(),
            "spot xs" | "spot: xs" | "flexible spot xs" => "Trk Spot XS".into(),
            "spot s" | "spot: s" | "flexible spot s" => "Trk Spot S".into(),
            "spot m" | "spot: m" | "flexible spot m" => "Trk Spot M".into(),
            "spot l" | "spot: l" | "flexible spot l" => "Trk Spot L".into(),
            "spot xl" | "spot: xl" | "flexible spot xl" => "Trk Spot XL".into(),
            "custom 1" => "Trk Custom 1".into(),
            "custom 2" => "Trk Custom 2".into(),
            "custom 3" => "Trk Custom 3".into(),
            _ => t.to_string(),
        };
    }
    match low.as_str() {
        "expanded flexible spot" => "Expand Spot".into(),
        "flexible spot xs" | "spot: xs" => "Spot XS".into(),
        "flexible spot s" | "spot: s" => "Spot S".into(),
        "flexible spot m" | "spot: m" => "Spot M".into(),
        "flexible spot l" | "spot: l" => "Spot L".into(),
        "flexible spot xl" | "spot: xl" => "Spot XL".into(),
        _ => t.to_string(),
    }
}

pub(crate) fn compact_raw_file_type_badge(raw: &str) -> String {
    match raw.trim() {
        "Lossless Comp (L)" => "Lossless L".into(),
        "Lossless Comp (M)" => "Lossless M".into(),
        "Lossless Comp (S)" => "Lossless S".into(),
        "Lossless Comp" => "Lossless".into(),
        "Compressed(HQ)" | "Compressed (HQ)" => "Comp. HQ".into(),
        "Type Lossless Quality Priority" => "Lossless Qual.".into(),
        "Type Lossless Cont. Shoot Priority" => "Lossless Cont.".into(),
        other => other.to_string(),
    }
}

pub(crate) fn compact_white_balance_badge(raw: &str) -> String {
    match raw.trim() {
        "Fluor.: Warm White" | "Fluorescent Minus 1 Warm White" => "Fluor. Warm".into(),
        "Fluor.: Cool White" | "Fluorescent 0 White" => "Fluor. Cool".into(),
        "Fluor.: Day White" | "Fluorescent Plus 1 Day White" => "Fluor. Day W".into(),
        "Fluor.: Daylight" | "Fluorescent Plus 2 Day Light" => "Fluor. Day".into(),
        "Color Temp Color Filter" | "C.Temp./Filter" => "C.Temp/Filter".into(),
        "Custom White Balance Set" => "Custom Set".into(),
        "Custom White Balance" => "Custom WB".into(),
        "Underwater Auto" => "Underwater".into(),
        other => other.to_string(),
    }
}

pub(crate) fn shoot_mode_badge(raw_label: &str) -> String {
    let clean = raw_label
        .split_once(": ")
        .map_or(raw_label.trim(), |(_, r)| r.trim());
    if clean.is_empty() || clean == "—" || clean == "-" {
        return "—".into();
    }
    let low = clean.to_ascii_lowercase();
    match low.as_str() {
        "p" | "program auto" | "mode program" => "P".into(),
        "a" | "aperture priority" | "aperture prio." | "mode iris" => "A".into(),
        "s" | "shutter priority" | "mode shutter" => "S".into(),
        "m" | "manual exposure" | "manual exp." | "mode manual" => "M".into(),
        "flexible exp. mode" | "flexible exp." | "flex" => "Flex".into(),
        "intelligent auto" | "superior auto" | "auto" | "auto mode" | "ia" | "ia+" => "AUTO".into(),
        "mr1" | "cam.set1" => "MR1".into(),
        "mr2" | "cam.set2" => "MR2".into(),
        "mr3" | "cam.set3" => "MR3".into(),
        "mr m1" | "cam.set m1" => "MR M1".into(),
        "mr m2" | "cam.set m2" => "MR M2".into(),
        "mr m3" | "cam.set m3" => "MR M3".into(),
        "mr m4" | "cam.set m4" => "MR M4".into(),
        "memory recall" | "recall camera setting" | "mr" => "MR".into(),
        _ if low == "scene selection" || low.starts_with("scn") => "SCN".into(),
        _ => clean.to_string(),
    }
}

fn shoot_mode_full_words(badge: &str, raw_label: &str) -> String {
    match badge {
        "P" => "Program Auto (P)".into(),
        "A" => "Aperture Priority (A)".into(),
        "S" => "Shutter Priority (S)".into(),
        "M" => "Manual Exposure (M)".into(),
        "AUTO" => "Intelligent Auto (AUTO)".into(),
        "Flex" => "Flexible Exp. Mode".into(),
        "SCN" => {
            let clean = raw_label.trim();
            if clean.len() > 3 && clean.to_ascii_lowercase().starts_with("scn ") {
                format!("Scene Selection — {clean}")
            } else {
                "Scene Selection (SCN)".into()
            }
        }
        _ => raw_label.trim().to_string(),
    }
}

/// Pack `tiles` into camera-exact 4-column rows grouped by optional `tile.page` (`Main1`, `Main2`, …).
pub(crate) fn layout_main_tiles(tiles: &[Tile]) -> MainLayout {
    let mut pages: Vec<MainPageGroup> = Vec::new();
    let mut slots: Vec<MainTileSlot> = Vec::with_capacity(tiles.len());
    let mut visual_row = 0usize;
    let mut cur_page_name: Option<Option<&str>> = None;
    let mut col = 0usize;

    for (index, tile) in tiles.iter().enumerate() {
        let p_name = tile.page.as_deref().filter(|s| !s.is_empty());
        let new_page = cur_page_name != Some(p_name);
        if new_page {
            if !pages.is_empty() && col > 0 {
                visual_row += 1;
            }
            pages.push(MainPageGroup { name: p_name.map(str::to_string), rows: Vec::new() });
            cur_page_name = Some(p_name);
            col = 0;
        }
        let span = tile.span();
        let page = pages.last_mut().expect("page group just created");
        if col == 0 || col + span > 4 {
            if col > 0 {
                visual_row += 1;
            }
            page.rows.push(Vec::new());
            col = 0;
        }
        let row_vec = page.rows.last_mut().expect("row just created");
        row_vec.push(index);
        slots.push(MainTileSlot { index, visual_row, col_start: col, col_end: col + span });
        col += span;
        if col >= 4 {
            visual_row += 1;
            col = 0;
        }
    }

    MainLayout { pages, slots }
}

/// Step keyboard selection on the Main tile grid, respecting `col_span` and multi-page (`Main1`/`Main2`) rows.
/// Returns `None` on `MainNavDir::Left` from column 0 so the caller can return focus to the left tab rail.
pub(crate) fn step_main_tile(tiles: &[Tile], cur: Option<usize>, dir: MainNavDir) -> Option<usize> {
    if tiles.is_empty() {
        return None;
    }
    let layout = layout_main_tiles(tiles);
    let Some(i) = cur.filter(|&idx| idx < layout.slots.len()) else {
        return match dir {
            MainNavDir::Left => None,
            MainNavDir::Right | MainNavDir::Down | MainNavDir::Up => Some(0),
        };
    };
    let slot = layout.slots[i];
    match dir {
        MainNavDir::Left => {
            if slot.col_start == 0 {
                None
            } else {
                Some(i - 1)
            }
        }
        MainNavDir::Right => Some((i + 1).min(tiles.len() - 1)),
        MainNavDir::Down | MainNavDir::Up => {
            let max_row = layout.slots.last().map_or(0, |s| s.visual_row);
            let target_row = match dir {
                MainNavDir::Down => {
                    if slot.visual_row >= max_row {
                        return Some(i);
                    }
                    slot.visual_row + 1
                }
                MainNavDir::Up => {
                    if slot.visual_row == 0 {
                        return Some(i);
                    }
                    slot.visual_row - 1
                }
                _ => unreachable!(),
            };
            let cur_mid2 = slot.col_start + slot.col_end; // 2 * midpoint for exact integer comparison
            layout
                .slots
                .iter()
                .filter(|s| s.visual_row == target_row)
                .max_by(|a, b| {
                    let ov = |s: &MainTileSlot| s.col_end.min(slot.col_end).saturating_sub(s.col_start.max(slot.col_start));
                    let dist = |s: &MainTileSlot| (s.col_start + s.col_end).abs_diff(cur_mid2);
                    ov(a)
                        .cmp(&ov(b))
                        .then_with(|| dist(b).cmp(&dist(a)))
                        .then_with(|| b.col_start.cmp(&a.col_start))
                })
                .map(|s| s.index)
                .or(Some(i))
        }
    }
}

impl App {
    /// Allowed `camera.main_tiles` indices for the active menu and the default index among them.
    /// When the menu ties to 1 tile set (e.g. `Still` -> `Stills`), `buttons` is empty; when a
    /// switch position covers multiple tile sets (e.g. `S&Q` / `Time-lapse`), `buttons` lists just
    /// those sets; when no menu ties a tile set, `buttons` lists every set in `camera.main_tiles`.
    pub(crate) fn main_tile_choices(&self) -> (usize, Vec<usize>) {
        let Some(sets) = self.schema.camera.main_tiles.as_ref() else { return (0, Vec::new()) };
        if sets.0.is_empty() {
            return (0, Vec::new());
        }
        let tied = self.menu_shown().map(|m| self.menu_tile_sets(&m)).unwrap_or_default();
        if tied.len() == 1 {
            return (tied[0], Vec::new());
        }
        let choices: Vec<usize> = if tied.len() > 1 { tied } else { (0..sets.0.len()).collect() };
        let active = if choices.contains(&self.main_set) {
            self.main_set
        } else {
            // Prefer the tile set matching the currently edited set's mode (e.g. Time-lapse Memory 1..3),
            // falling back to the first allowed choice.
            self.set_mode(self.target)
                .and_then(|mode| choices.iter().copied().find(|&i| sets.0[i].name == mode))
                .unwrap_or(choices[0])
        };
        (active, choices)
    }

    /// The tile set the Main page shows (an index into `camera.main_tiles`), and whether the page offers its own buttons
    /// to pick one.
    #[cfg(test)]
    pub(crate) fn main_tile_set(&self) -> (usize, bool) {
        let (at, choices) = self.main_tile_choices();
        (at, choices.len() > 1)
    }

    /// The active Main page tiles for the currently selected menu/tile set.
    pub(crate) fn main_active_tiles(&self) -> Vec<Tile> {
        let (at, _) = self.main_tile_choices();
        match &self.schema.camera.main_tiles {
            Some(t) => t.0.get(at).or_else(|| t.0.first()).map(|s| s.tiles.clone()).unwrap_or_default(),
            None => Vec::new(),
        }
    }

    /// Ensure an item is selected when keyboard focus enters `Main` or `MyMenu`.
    pub(crate) fn ensure_single_pane_selection(&mut self) {
        match &self.view {
            View::Main => {
                let tiles = self.main_active_tiles();
                if let Some(r_idx) = self.main_row_idx {
                    let (at, _) = self.main_tile_choices();
                    let tile_set_name = self
                        .schema
                        .camera
                        .main_tiles
                        .as_ref()
                        .and_then(|t| t.0.get(at).or_else(|| t.0.first()))
                        .map(|s| s.name.as_str());
                    let n_rows = self
                        .doc
                        .as_ref()
                        .map(|doc| self.main_bottom_rows(doc, self.target, tile_set_name, &tiles).len())
                        .unwrap_or(0);
                    if n_rows == 0 {
                        self.main_row_idx = None;
                    } else if r_idx >= n_rows {
                        self.main_row_idx = Some(n_rows - 1);
                    }
                }
                if !tiles.is_empty() && !tiles.iter().any(|t| self.main_focus.as_deref() == Some(t.caption.as_str())) {
                    self.main_focus = Some(tiles[0].caption.clone());
                }
            }
            View::MyMenu => {
                self.ensure_mymenu_selection();
            }
            _ => {}
        }
    }

    /// Build the ordered list of rows shown in `"All Main settings"` below the `Main` tile grid.
    pub(crate) fn main_bottom_rows(
        &self,
        doc: &Doc,
        target: usize,
        tile_set_name: Option<&str>,
        tiles: &[Tile],
    ) -> Vec<MainBottomRow> {
        let mut rows = Vec::new();
        for tile in tiles {
            let caption = tile.caption.as_str();
            let (resolved, _) = self.main_tile_resolved(doc, target, tile_set_name, tile);
            let ss: Vec<Setting> = resolved.iter().map(|(s, _)| s.clone()).collect();
            if !self.expert_tech_details() && !self.prefs.flat_list && tile.kind == TileKind::Fraction && !ss.is_empty() {
                rows.push(MainBottomRow::Fraction {
                    caption: caption.to_string(),
                    settings: ss,
                });
                continue;
            }
            let multi = resolved.len() > 1;
            for (s, custom_lbl) in resolved {
                let label = if let Some(lbl) = custom_lbl {
                    lbl
                } else if multi {
                    let n = s.name.trim_start_matches(&format!("{caption}: ")).replace(&format!(" ({caption})"), "");
                    if n.to_lowercase().starts_with(&caption.to_lowercase()) { n } else { format!("{caption} – {n}") }
                } else {
                    caption.to_string()
                };
                rows.push(MainBottomRow::Setting {
                    caption: caption.to_string(),
                    label,
                    setting: Box::new(s),
                });
            }
            if is_shoot_mode_tile(tile) {
                let info = self.shoot_mode_tile_info(doc, target, tile_set_name, tile);
                if !info.mr_slots.is_empty() {
                    rows.push(MainBottomRow::MrRecall {
                        caption: caption.to_string(),
                        info,
                    });
                }
            }
        }
        rows
    }

    pub(crate) fn main_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let mut actions = Vec::new();
        let (at, choices) = self.main_tile_choices();
        ui.horizontal(|ui| {
            ui.heading(self.schema.camera.text.main_title());
            ui.add_space(12.0);
            if choices.len() > 1 {
                let names: Vec<(usize, String)> = self
                    .schema
                    .camera
                    .main_tiles
                    .as_ref()
                    .map(|t| choices.iter().filter_map(|&i| t.0.get(i).map(|s| (i, s.name.clone()))).collect())
                    .unwrap_or_default();
                let mut chosen = at;
                for (i, n) in names {
                    if ui.selectable_value(&mut chosen, i, n).clicked() {
                        self.main_set = chosen;
                    }
                }
            }
            if self.doc.is_some() {
                ui.add_space(12.0);
                ui.label(RichText::new("Enter change · −/+ step · ↓ all rows").small().color(tone::weak(ui.visuals())));
            }
        });
        ui.add_space(6.0);
        // a button clicked just now picks the set at once
        let (at, _) = self.main_tile_choices();
        let tile_set_name: Option<String> = self
            .schema
            .camera
            .main_tiles
            .as_ref()
            .and_then(|t| t.0.get(at).or_else(|| t.0.first()))
            .map(|s| s.name.clone());
        let tiles: Vec<Tile> = match &self.schema.camera.main_tiles {
            Some(t) => t.0.get(at).or_else(|| t.0.first()).map(|s| s.tiles.clone()).unwrap_or_default(),
            None => Vec::new(),
        };
        if tiles.is_empty() {
            ui.label("This camera's definition has no Main page tiles. The settings are in the tabs on the left.");
            return actions;
        }
        let Some(doc) = &self.doc else {
            ui.label("Open a settings file to see its values.");
            return actions;
        };
        let target = self.target;
        let mut pick_target: Option<usize> = None;
        let mut open_memories_bank: Option<String> = None;
        let mut open_setup_setting: Option<Setting> = None;
        let foreign = self.foreign_model(&doc.edited).is_some();
        // tiles: grouped into camera sub-pages (Main1 / Main2) with explicit 4-column rows honoring col_span.
        // Outer width of a 1-column tile is 150 (inner) + 20 (horizontal margin) = 170; gap between tiles is 6.
        // A tile of span s gets inner width 150*s + 26*(s-1) so its outer box aligns pixel-for-pixel with s single tiles.
        const UNIT_INNER_W: f32 = 150.0;
        const MARGIN_X: f32 = 10.0;
        const GAP: f32 = 6.0;
        let layout = layout_main_tiles(&tiles);
        if !tiles.iter().any(|t| self.main_focus.as_deref() == Some(t.caption.as_str())) {
            self.main_focus = Some(tiles[0].caption.clone());
        }
        let bottom_rows = self.main_bottom_rows(doc, target, tile_set_name.as_deref(), &tiles);
        if let Some(r) = self.main_row_idx {
            if bottom_rows.is_empty() {
                self.main_row_idx = None;
            } else if r >= bottom_rows.len() {
                self.main_row_idx = Some(bottom_rows.len() - 1);
            }
        }
        let mut pick: Option<String> = None;
        let mut jump_to_row: Option<usize> = None;
        let mut next_status: Option<String> = None;
        let editable_doc = self.editable();
        let pane_active = self.workspace_pane_focused(ui.ctx(), crate::window::keys::Focus::Items);
        let open_pop_at_start = self
            .main_popup_id
            .get()
            .filter(|id| ui.ctx().memory(|m| m.is_popup_open(*id)));
        let key_activate = self.main_key_activate.replace(false);
        let key_val_step = self.main_key_val_step.replace(0);
        let popup_step = self.main_popup_step.replace(0);
        let popup_activate = open_pop_at_start.is_some() && key_activate;
        let tile_activate = open_pop_at_start.is_none() && self.main_row_idx.is_none() && key_activate;
        let tile_val_step = if open_pop_at_start.is_none() && self.main_row_idx.is_none() { key_val_step } else { 0 };
        let row_activate = open_pop_at_start.is_none() && self.main_row_idx.is_some() && key_activate;
        let row_val_step = if open_pop_at_start.is_none() && self.main_row_idx.is_some() { key_val_step } else { 0 };
        let mut clear_popup_tracking = false;
        let mut opened_popup_id: Option<egui::Id> = None;
        let mut seen_open_popup = false;
        for (p_idx, page) in layout.pages.iter().enumerate() {
            if p_idx > 0 {
                ui.add_space(10.0);
            }
            if let Some(page_name) = &page.name {
                ui.label(RichText::new(page_name).strong());
                ui.add_space(4.0);
            }
            for (r_idx, row) in page.rows.iter().enumerate() {
                if r_idx > 0 {
                    ui.add_space(GAP);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(GAP, GAP);
                    for &tile_idx in row {
                        let tile = &tiles[tile_idx];
                        let span = tile.span() as f32;
                        let inner_w = UNIT_INNER_W * span + (2.0 * MARGIN_X + GAP) * (span - 1.0);
                        let caption = tile.caption.as_str();
                        let (resolved, badge_override) = self.main_tile_resolved(doc, target, tile_set_name.as_deref(), tile);
                        let settings: Vec<Setting> = resolved.into_iter().map(|(s, _)| s).collect();
                        let text = if let Some((ref badge, _)) = badge_override {
                            badge.clone()
                        } else {
                            self.tile_text_in_set(doc, target, tile_set_name.as_deref(), tile)
                        };
                        let on_camera = badge_override.is_none() && text == Self::live_text(tile);
                        let changed = settings.iter().any(|s| self.changed(s));
                        // a tile with one plain setting (a list of values or a number) can be edited in place
                        let single = match settings.as_slice() {
                            [s] if editable_doc && self.tile_changes_in_place(s, target) => Some(s.clone()),
                            _ => None,
                        };
                        let selected = self.main_focus.as_deref() == Some(caption);
                        let lit = selected && pane_active;
                        let spoken = format!("{caption}: {text}{}", if changed { ", edited" } else { "" });
                        let v = ui.visuals().clone();
                        let fill = if lit {
                            tone::focus_tile(&v)
                        } else if selected {
                            tone::muted_chosen(&v)
                        } else {
                            tone::raised(&v)
                        };
                        let ink = if lit {
                            tone::focus_tile_fg(&v)
                        } else if selected {
                            tone::muted_chosen_text(&v)
                        } else {
                            v.text_color()
                        };
                        let weak = if lit {
                            tone::focus_tile_cap(&v)
                        } else if selected {
                            tone::mix(tone::muted_chosen(&v), tone::muted_chosen_text(&v), 0.82)
                        } else {
                            tone::weak(&v)
                        };
                        // another camera's values are greyed out, as everywhere
                        let greyed = if lit {
                            tone::focus_tile_cap(&v)
                        } else if selected {
                            tone::mix(tone::muted_chosen(&v), tone::muted_chosen_text(&v), 0.82)
                        } else {
                            v.weak_text_color()
                        };
                        let resp = egui::Frame::new()
                            .fill(fill)
                            .corner_radius(2.0)
                            .inner_margin(egui::Margin::symmetric(MARGIN_X as i8, 6))
                            .show(ui, |ui| {
                                ui.set_min_size(egui::vec2(inner_w, 54.0));
                                ui.set_max_width(inner_w);
                                ui.vertical(|ui| {
                                    let cap = if changed {
                                        let mut job = egui::text::LayoutJob::default();
                                        let small = egui::TextStyle::Small.resolve(ui.style());
                                        job.append(caption, 0.0, egui::TextFormat::simple(small.clone(), weak));
                                        let ed_ink = if lit { tone::focus_tile_cap(&v) } else { tone::edit(&v) };
                                        job.append(&format!("  {EDIT_MARK} edited"), 0.0, egui::TextFormat::simple(small, ed_ink));
                                        egui::Label::new(job)
                                    } else {
                                        egui::Label::new(RichText::new(caption).small().color(weak))
                                    };
                                    ui.add(cap.truncate());
                                    let char_len = text.chars().count();
                                    let cap_chars = 13 * tile.span();
                                    let val_size = if char_len > cap_chars + 5 {
                                        13.5
                                    } else if char_len > cap_chars {
                                        15.5
                                    } else {
                                        18.0
                                    };
                                    let mut t = RichText::new(text).size(val_size).strong().color(if foreign { greyed } else { ink });
                                    if changed && !lit { t = t.color(tone::edit(&v)); }
                                    ui.add(egui::Label::new(t).truncate());
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        let resp = as_button(resp, &spoken);
                        let resp = if on_camera && tile.kind != TileKind::Keys {
                            resp.on_hover_text(ON_CAMERA_HOVER)
                        } else if on_camera && settings.is_empty() {
                            resp.on_hover_text("Camera-only display or action; not stored in a settings file.")
                        } else {
                            resp
                        };
                        // a number with no name yet says why on hover, and a value the camera keeps in more than one record what
                        // changing it changes (`copy_note`); Shoot Mode & compact Main badges add full camera details on hover
                        let mut why: Vec<String> = Vec::new();
                        if is_shoot_mode_tile(tile) {
                            let info = self.shoot_mode_tile_info(doc, target, tile_set_name.as_deref(), tile);
                            if !info.hover_details.is_empty() {
                                why.push(info.hover_details);
                            }
                        } else if let Some((_, ref ov_hover)) = badge_override {
                            if !ov_hover.is_empty() {
                                why.push(ov_hover.clone());
                            }
                        } else if let Some((_, full_hover)) = self.compact_non_shoot_tile_info(doc, target, tile) {
                            if !full_hover.is_empty() {
                                why.push(full_hover);
                            }
                        }
                        why.extend(settings.iter().filter_map(|s| self.unnamed_why(s, doc.value(target, s.slot()))));
                        why.extend(settings.iter().filter_map(|s| self.copy_note(s, target).map(|(w, _)| w)));
                        let resp = if why.is_empty() { resp } else { resp.on_hover_text(why.join("\n\n")) };
                        if resp.clicked() {
                            pick = Some(caption.to_string());
                        }
                        if selected && self.main_row_idx.is_none() && ui.data(|d| d.get_temp::<bool>(egui::Id::new("main_scroll_focus"))).unwrap_or(false) {
                            resp.scroll_to_me(Some(egui::Align::Center));
                            ui.data_mut(|d| d.insert_temp(egui::Id::new("main_scroll_focus"), false));
                        }
                        if let Some(s) = single {
                            // edit hint in the top-right corner, painted over the tile so its size stays the same
                            // a small down-pointing triangle (drawn, since the small font has no "▾" glyph)
                            let c = resp.rect.right_top() + egui::vec2(-10.0, 9.0);
                            let tri_col = if lit { tone::focus_tile_cap(ui.visuals()) } else { tone::weak(ui.visuals()) };
                            ui.painter().add(egui::Shape::convex_polygon(
                                vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(4.0, -2.0), c + egui::vec2(0.0, 3.0)],
                                tri_col, egui::Stroke::NONE));
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let id = ui.make_persistent_id(("tile_pop", at, caption));
                            let cur = doc.value(target, s.slot());
                            if selected && self.main_row_idx.is_none() && tile_val_step != 0 {
                                if let Some((lo, hi)) = self.edit_range(&s) {
                                    let step = s.step.unwrap_or(1).max(1);
                                    if let Some(cv) = cur {
                                        let next = (cv as i128).saturating_add((tile_val_step as i128) * (step as i128)).clamp(lo as i128, hi as i128) as i64;
                                        let snapped = snap_to_step(next, lo, hi, step);
                                        if snapped != cv {
                                            actions.push(Action::Set(target, s.slot(), snapped));
                                        }
                                    }
                                } else {
                                    let offered = self.offered_values(&s, target);
                                    if !offered.is_empty() {
                                        let pos = cur.and_then(|c| offered.iter().position(|(x, _)| *x == c)).unwrap_or(0);
                                        if let Some(ni) = crate::window::keys::step_in(offered.len(), pos, tile_val_step) {
                                            let next_v = offered[ni].0;
                                            if Some(next_v) != cur {
                                                actions.push(Action::Set(target, s.slot(), next_v));
                                            }
                                        }
                                    }
                                }
                            }
                            if resp.clicked() {
                                ui.memory_mut(|m| m.toggle_popup(id));
                                if let Some(v) = cur { ui.data_mut(|d| d.insert_temp(id.with("num"), v)); }
                                if ui.memory(|m| m.is_popup_open(id)) {
                                    opened_popup_id = Some(id);
                                    if self.edit_range(&s).is_some() {
                                        ui.data_mut(|d| d.insert_temp(id.with("focus_num"), true));
                                    } else {
                                        let offered = self.offered_values(&s, target);
                                        let cur_pos = cur.and_then(|cv| offered.iter().position(|(x, _)| *x == cv)).or_else(|| (!offered.is_empty()).then_some(0));
                                        self.main_popup_cursor.set(cur_pos);
                                    }
                                }
                            } else if selected && self.main_row_idx.is_none() && tile_activate {
                                ui.memory_mut(|m| m.open_popup(id));
                                opened_popup_id = Some(id);
                                if let Some(v) = cur { ui.data_mut(|d| d.insert_temp(id.with("num"), v)); }
                                if self.edit_range(&s).is_some() {
                                    ui.data_mut(|d| d.insert_temp(id.with("focus_num"), true));
                                } else {
                                    let offered = self.offered_values(&s, target);
                                    let cur_pos = cur.and_then(|cv| offered.iter().position(|(x, _)| *x == cv)).or_else(|| (!offered.is_empty()).then_some(0));
                                    self.main_popup_cursor.set(cur_pos);
                                }
                            }
                            let is_this_pop_open = ui.memory(|m| m.is_popup_open(id));
                            let was_this_pop_open = open_pop_at_start == Some(id);
                            if is_this_pop_open {
                                seen_open_popup = true;
                                self.main_popup_id.set(Some(id));
                            }
                            let mut set_to: Option<i64> = None;
                            // a number box needs clicks inside the popup, so only close it on clicks outside
                            let close = if self.edit_range(&s).is_some() { egui::PopupCloseBehavior::CloseOnClickOutside } else { egui::PopupCloseBehavior::CloseOnClick };
                            egui::popup_below_widget(ui, id, &resp, close, |ui| {
                                ui.memory_mut(|m| m.set_modal_layer(ui.layer_id()));
                                ui.set_min_width(220.0);
                                ui.label(RichText::new(caption).small().color(tone::weak(ui.visuals())));
                                // a value the camera keeps in more than one record: what a choice here changes, before it is made
                                if let Some((note, hover)) = self.copy_note(&s, target) {
                                    ui.set_max_width(320.0);
                                    ui.add(egui::Label::new(RichText::new(note).small().color(tone::note(ui.visuals()))).wrap()).on_hover_text(hover);
                                }
                                if let Some((lo, hi)) = self.edit_range(&s) {
                                    let step = s.step.unwrap_or(1).max(1);
                                    let mut v = ui.data(|d| d.get_temp::<i64>(id.with("num"))).or(cur).unwrap_or(lo);
                                    let want_focus_num = ui.data_mut(|d| d.get_temp::<bool>(id.with("focus_num")).unwrap_or(false));
                                    ui.horizontal(|ui| {
                                        let num_resp = named(ui.add(number_box(&s, &mut v, lo, hi, step)), caption);
                                        if want_focus_num {
                                            num_resp.request_focus();
                                            ui.data_mut(|d| d.insert_temp(id.with("focus_num"), false));
                                        }
                                        let snapped = snap_to_step(v, lo, hi, step);
                                        if ui.button("OK").clicked() || (was_this_pop_open && popup_activate) {
                                            if Some(snapped) != cur { set_to = Some(snapped); }
                                            ui.memory_mut(|m| m.close_popup());
                                            clear_popup_tracking = true;
                                        }
                                    });
                                    ui.data_mut(|d| d.insert_temp(id.with("num"), v));
                                } else {
                                    let offered = self.offered_values(&s, target);
                                    let mut cursor_idx: Option<usize> = None;
                                    if was_this_pop_open && !offered.is_empty() {
                                        let base = self
                                            .main_popup_cursor
                                            .get()
                                            .map(|i| i.min(offered.len() - 1))
                                            .or_else(|| cur.and_then(|cv| offered.iter().position(|(x, _)| *x == cv)))
                                            .unwrap_or(0);
                                        let next_ci = crate::window::keys::step_in(offered.len(), base, popup_step);
                                        self.main_popup_cursor.set(next_ci);
                                        cursor_idx = next_ci;
                                    } else if is_this_pop_open && !offered.is_empty() {
                                        cursor_idx = self.main_popup_cursor.get().map(|i| i.min(offered.len() - 1));
                                    }
                                    egui::ScrollArea::vertical()
                                        .id_salt(("tile_pop_scroll", at, caption))
                                        .max_height(ui.spacing().combo_height)
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            ui.set_min_width(ui.available_width());
                                            for (opt_i, (v, label)) in offered.into_iter().enumerate() {
                                                let grey = self.option_grey(&s, v, target, self.menu_shown().as_deref());
                                                let shown = if grey.is_some() { format!("{label} (greyed)") } else { label };
                                                let text = if grey.is_some() && cur != Some(v) && cursor_idx != Some(opt_i) {
                                                    RichText::new(shown).color(tone::weak(ui.visuals()))
                                                } else {
                                                    RichText::new(shown)
                                                };
                                                let is_cursor = cursor_idx == Some(opt_i);
                                                let is_saved = cur == Some(v);
                                                let mut opt_resp = if is_cursor {
                                                    let prev_sel = ui.visuals().selection;
                                                    let r = ui.selectable_label(true, text);
                                                    ui.visuals_mut().selection = prev_sel;
                                                    r
                                                } else if is_saved && cursor_idx.is_some() {
                                                    let prev_sel = ui.visuals().selection;
                                                    let bg = tone::muted_chosen(ui.visuals());
                                                    let fg = ui.visuals().text_color();
                                                    ui.visuals_mut().selection.bg_fill = bg;
                                                    ui.visuals_mut().selection.stroke = egui::Stroke::new(1.0_f32, fg);
                                                    let r = ui.selectable_label(true, text);
                                                    ui.visuals_mut().selection = prev_sel;
                                                    r
                                                } else {
                                                    ui.selectable_label(is_saved, text)
                                                };
                                                if is_cursor {
                                                    ui.painter().rect_stroke(opt_resp.rect, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                                                    if popup_step != 0 || opened_popup_id == Some(id) {
                                                        opt_resp.scroll_to_me(Some(egui::Align::Center));
                                                    }
                                                }
                                                if let Some((why, _)) = grey {
                                                    opt_resp = opt_resp.on_hover_text(why);
                                                }
                                                if opt_resp.clicked() && cur != Some(v) {
                                                    set_to = Some(v);
                                                    clear_popup_tracking = true;
                                                } else if was_this_pop_open && popup_activate && cursor_idx == Some(opt_i) {
                                                    if cur != Some(v) { set_to = Some(v); }
                                                    ui.memory_mut(|m| m.close_popup());
                                                    clear_popup_tracking = true;
                                                }
                                            }
                                        });
                                }
                            });
                            if let Some(v) = set_to { actions.push(Action::Set(target, s.slot(), v)); }
                        } else if is_shoot_mode_tile(tile) {
                            let c = resp.rect.right_top() + egui::vec2(-10.0, 9.0);
                            let tri_col = if lit { tone::focus_tile_cap(ui.visuals()) } else { tone::weak(ui.visuals()) };
                            ui.painter().add(egui::Shape::convex_polygon(
                                vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(4.0, -2.0), c + egui::vec2(0.0, 3.0)],
                                tri_col, egui::Stroke::NONE));
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let id = ui.make_persistent_id(("tile_dial_pop", at, caption));
                            if resp.clicked() {
                                ui.memory_mut(|m| m.toggle_popup(id));
                                if ui.memory(|m| m.is_popup_open(id)) {
                                    opened_popup_id = Some(id);
                                    self.main_popup_cursor.set(Some(0));
                                }
                            } else if selected && self.main_row_idx.is_none() && tile_activate {
                                ui.memory_mut(|m| m.open_popup(id));
                                opened_popup_id = Some(id);
                                self.main_popup_cursor.set(Some(0));
                            }
                            let is_this_pop_open = ui.memory(|m| m.is_popup_open(id));
                            let was_this_pop_open = open_pop_at_start == Some(id);
                            if is_this_pop_open {
                                seen_open_popup = true;
                                self.main_popup_id.set(Some(id));
                            }
                            let info = self.shoot_mode_tile_info(doc, target, tile_set_name.as_deref(), tile);
                            let dial_lock = settings.first().and_then(|s| self.shoot_mode_dial_state(doc, s, target));
                            enum DialPopAction {
                                OpenSetup(Box<Setting>),
                                SwitchTarget(usize),
                                OpenMemories(String),
                            }
                            let mut pop_items: Vec<(String, DialPopAction)> = Vec::new();
                            if let Some(ds) = dial_lock.as_ref().and_then(|dl| dl.setup_dial_setting.clone()) {
                                pop_items.push(("Open Shooting Mode Dial in Setup ›".to_string(), DialPopAction::OpenSetup(Box::new(ds))));
                            }
                            pop_items.push((if target == 0 { "Live (current)".to_string() } else { "Live".to_string() }, DialPopAction::SwitchTarget(0)));
                            for sl in &info.mr_slots {
                                let lbl = match sl.registered {
                                    Some(false) => format!("{} {} (empty)", sl.mr_code, sl.exp_badge),
                                    _ if sl.exp_badge == "—" => sl.mr_code.clone(),
                                    _ => format!("{} {}", sl.mr_code, sl.exp_badge),
                                };
                                pop_items.push((lbl, DialPopAction::SwitchTarget(sl.section)));
                            }
                            if self.has_memories() {
                                pop_items.push(("Open Memories ›".to_string(), DialPopAction::OpenMemories(info.bank_label.clone())));
                            }
                            egui::popup_below_widget(ui, id, &resp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                                ui.memory_mut(|m| m.set_modal_layer(ui.layer_id()));
                                ui.set_min_width(260.0);
                                ui.set_max_width(340.0);
                                ui.label(RichText::new(format!("Shoot Mode — {}", info.full_mode)).small().strong());
                                if dial_lock.as_ref().is_some_and(|dl| dl.locked_by_dial) {
                                    ui.add(egui::Label::new(RichText::new("Controlled by the physical Mode Dial on top of the camera when loading a settings file.").small().color(tone::weak(ui.visuals()))).wrap());
                                    if dial_lock.as_ref().and_then(|dl| dl.setup_dial_setting.as_ref()).is_some() {
                                        ui.add(egui::Label::new(RichText::new("Set Shooting Mode Dial to 'Set with Menu' in Setup to control P/A/S/M from menus and settings files.").small().color(tone::note(ui.visuals()))).wrap());
                                    }
                                } else if let Some((why, _)) = settings.first().and_then(|s| self.locked_why(s, target)) {
                                    ui.add(egui::Label::new(RichText::new(why).small().color(tone::weak(ui.visuals()))).wrap());
                                } else {
                                    ui.add(egui::Label::new(RichText::new("Switch to MR1–MR3 to edit the P/A/S/M mode saved in a memory slot.").small().color(tone::weak(ui.visuals()))).wrap());
                                }
                                ui.separator();
                                let mut cursor_idx: Option<usize> = None;
                                if was_this_pop_open && !pop_items.is_empty() {
                                    let base = self.main_popup_cursor.get().map(|i| i.min(pop_items.len() - 1)).unwrap_or(0);
                                    let next_ci = crate::window::keys::step_in(pop_items.len(), base, popup_step);
                                    self.main_popup_cursor.set(next_ci);
                                    cursor_idx = next_ci;
                                } else if is_this_pop_open && !pop_items.is_empty() {
                                    cursor_idx = self.main_popup_cursor.get().map(|i| i.min(pop_items.len() - 1));
                                }
                                for (opt_i, (label, act)) in pop_items.into_iter().enumerate() {
                                    let is_cursor = cursor_idx == Some(opt_i);
                                    let is_cur_target = matches!(act, DialPopAction::SwitchTarget(sec) if sec == target);
                                    let opt_resp = if is_cursor {
                                        let prev_sel = ui.visuals().selection;
                                        let r = ui.selectable_label(true, &label);
                                        ui.visuals_mut().selection = prev_sel;
                                        r
                                    } else {
                                        ui.selectable_label(is_cur_target, &label)
                                    };
                                    if is_cursor {
                                        ui.painter().rect_stroke(opt_resp.rect, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                                    }
                                    let hit = opt_resp.clicked() || (was_this_pop_open && popup_activate && cursor_idx == Some(opt_i));
                                    if hit {
                                        match act {
                                            DialPopAction::OpenSetup(ds) => open_setup_setting = Some(*ds),
                                            DialPopAction::SwitchTarget(sec) => pick_target = Some(sec),
                                            DialPopAction::OpenMemories(bank) => open_memories_bank = Some(bank),
                                        }
                                        ui.memory_mut(|m| m.close_popup());
                                        clear_popup_tracking = true;
                                    }
                                }
                            });
                        } else if selected && self.main_row_idx.is_none() && tile_activate {
                            if let Some(first_ri) = bottom_rows.iter().position(|r| r.caption() == caption) {
                                jump_to_row = Some(first_ri);
                            } else if on_camera {
                                next_status = Some(ON_CAMERA_HOVER.to_string());
                            }
                        }
                    }
                });
            }
        }
        if let Some(id) = opened_popup_id {
            self.main_popup_id.set(Some(id));
            seen_open_popup = true;
        }
        if clear_popup_tracking || !seen_open_popup {
            self.main_popup_id.set(None);
            self.main_popup_cursor.set(None);
        }
        if pick.is_some() {
            self.main_focus = pick;
            self.main_row_idx = None;
        }
        if let Some(ri) = jump_to_row {
            self.main_row_idx = Some(ri);
            self.main_mr_idx = 0;
            ui.data_mut(|d| d.insert_temp(egui::Id::new("main_row_scroll_focus"), true));
        }
        if let Some(msg) = next_status {
            self.status = msg;
        }
        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("All Main settings").strong());
        ui.add_space(4.0);
        let editable = self.editable();
        let want_row_scroll = ui.data(|d| d.get_temp::<bool>(egui::Id::new("main_row_scroll_focus"))).unwrap_or(false);
        let mut clicked_row: Option<(String, usize)> = None;
        let mut next_mr_idx: Option<usize> = None;
        let mut row_status: Option<String> = None;
        let mr_idx_now = self.main_mr_idx;
        let has_memories = self.has_memories();
        egui::Grid::new(("main_rows", at, target)).striped(true).num_columns(3).spacing([18.0, 4.0]).show(ui, |ui| {
            for (row_i, brow) in bottom_rows.iter().enumerate() {
                let caption = brow.caption();
                let row_focused = pane_active && self.main_row_idx == Some(row_i);
                let tile_linked = self.main_focus.as_deref() == Some(caption);
                match brow {
                    MainBottomRow::Fraction { settings: ss, .. } => {
                        let edited = ss.iter().any(|s| self.changed(s));
                        let lbl_txt = if edited { format!("{EDIT_MARK} {caption}") } else { caption.to_string() };
                        let r_lbl = if row_focused {
                            ui.horizontal(|ui| {
                                ui.selectable_label(true, RichText::new(&lbl_txt).strong().color(tone::chosen_text(ui.visuals())))
                            }).inner
                        } else {
                            let mut name = RichText::new(lbl_txt);
                            if edited {
                                name = name.color(tone::edit(ui.visuals()));
                            } else if tile_linked {
                                name = name.color(tone::focus_name(ui.visuals())).strong();
                            }
                            ui.add(egui::Label::new(name).sense(egui::Sense::click()))
                        }.on_hover_text(self.where_kept(&ss[0]));
                        if row_focused && want_row_scroll {
                            r_lbl.scroll_to_me(Some(egui::Align::Center));
                            ui.data_mut(|d| d.insert_temp(egui::Id::new("main_row_scroll_focus"), false));
                        }
                        if r_lbl.clicked() {
                            clicked_row = Some((caption.to_string(), row_i));
                        }
                        let matching_tile = tiles.iter().find(|t| t.caption == caption);
                        let shown = matching_tile
                            .map(|t| self.tile_text_in_set(doc, target, tile_set_name.as_deref(), t))
                            .unwrap_or_default();
                        ui.label(shown);
                        if row_focused && row_activate {
                            row_status = Some(ON_CAMERA_HOVER.to_string());
                        }
                        if edited && ui.small_button("Revert").clicked() {
                            actions.extend(self.revert_actions(&ss[..1], target));
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                    MainBottomRow::Setting { label, setting: s, .. } => {
                        let edited = self.changed(s);
                        let lbl_txt = if edited { format!("{EDIT_MARK} {label}") } else { label.clone() };
                        let r_lbl = if row_focused {
                            ui.horizontal(|ui| {
                                ui.selectable_label(true, RichText::new(&lbl_txt).strong().color(tone::chosen_text(ui.visuals())))
                            }).inner
                        } else {
                            let mut name = RichText::new(lbl_txt);
                            if edited {
                                name = name.color(tone::edit(ui.visuals()));
                            } else if tile_linked {
                                name = name.color(tone::focus_name(ui.visuals())).strong();
                            }
                            ui.add(egui::Label::new(name).sense(egui::Sense::click()))
                        }.on_hover_text(self.where_kept(s));
                        if row_focused && want_row_scroll {
                            r_lbl.scroll_to_me(Some(egui::Align::Center));
                            ui.data_mut(|d| d.insert_temp(egui::Id::new("main_row_scroll_focus"), false));
                        }
                        if r_lbl.clicked() {
                            clicked_row = Some((caption.to_string(), row_i));
                        }
                        self.compact_editor_nav(
                            ui,
                            target,
                            s,
                            crate::pages::detail::CompactNavOpts {
                                editable,
                                combo_width: 220.0,
                                key_activate: row_focused && row_activate,
                                key_val_step: if row_focused { row_val_step } else { 0 },
                            },
                            &mut actions,
                        );
                        // a fraction tile's part goes back with its other part (`revert_actions`)
                        if edited && ui.small_button("Revert").clicked() {
                            actions.extend(self.revert_actions(std::slice::from_ref(s), target));
                        } else if let Some(dl) = self.shoot_mode_dial_state(doc, s, target).filter(|d| d.locked_by_dial) {
                            if let Some(ds) = dl.setup_dial_setting {
                                if ui.small_button("Setup ›")
                                    .on_hover_text("Controlled by the physical Mode Dial — open Shooting Mode Dial in Setup to switch to Set with Menu")
                                    .clicked()
                                {
                                    open_setup_setting = Some(ds);
                                }
                            } else {
                                ui.label(RichText::new("Physical dial").small().color(tone::weak(ui.visuals())));
                            }
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                    MainBottomRow::MrRecall { info, .. } => {
                        let mr_title = if info.has_dedicated_banks {
                            format!("  ↳ {} MR1–MR3", info.bank_label)
                        } else if self.schema.camera.dial().is_empty() {
                            "  ↳ Memories MR1–MR3".to_string()
                        } else {
                            "  ↳ Dial MR1–MR3".to_string()
                        };
                        let r_lbl = if row_focused {
                            ui.horizontal(|ui| {
                                ui.selectable_label(true, RichText::new(&mr_title).small().strong().color(tone::chosen_text(ui.visuals())))
                            }).inner
                        } else {
                            ui.add(egui::Label::new(RichText::new(mr_title).small().color(tone::weak(ui.visuals()))).sense(egui::Sense::click()))
                        }.on_hover_text("Camera Memory Recall slots stored in this file (card M1–M4 presets live as separate CAMSET01–04.DAT files on the memory card). Click any slot to view or edit its Main tiles.");
                        if row_focused && want_row_scroll {
                            r_lbl.scroll_to_me(Some(egui::Align::Center));
                            ui.data_mut(|d| d.insert_temp(egui::Id::new("main_row_scroll_focus"), false));
                        }
                        if r_lbl.clicked() {
                            clicked_row = Some((caption.to_string(), row_i));
                        }
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                                let mut pill_idx = 0usize;
                                let live_btn = ui.selectable_label(target == 0, "Live")
                                    .on_hover_text("View and edit Live camera settings on Main");
                                if row_focused && mr_idx_now == pill_idx {
                                    ui.painter().rect_stroke(live_btn.rect, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                                }
                                if (live_btn.clicked() || (row_focused && row_activate && mr_idx_now == pill_idx)) && target != 0 {
                                    pick_target = Some(0);
                                }
                                if live_btn.clicked() {
                                    clicked_row = Some((caption.to_string(), row_i));
                                    next_mr_idx = Some(pill_idx);
                                }
                                pill_idx += 1;
                                for sl in &info.mr_slots {
                                    let pill = match sl.registered {
                                        Some(false) => format!("{} {} (empty)", sl.mr_code, sl.exp_badge),
                                        _ if sl.exp_badge == "—" => sl.mr_code.clone(),
                                        _ => format!("{} {}", sl.mr_code, sl.exp_badge),
                                    };
                                    let mut tip = format!("{} ({})", sl.slot_name, sl.mr_code);
                                    if let Some(reg) = sl.registered {
                                        tip.push_str(if reg { " — registered on body" } else { " — slot empty on body" });
                                    }
                                    if !sl.summary.is_empty() {
                                        tip.push_str(&format!("\n{}", sl.summary));
                                    }
                                    tip.push_str("\nClick to view or edit this memory slot on Main.");
                                    let btn = ui.selectable_label(target == sl.section, pill).on_hover_text(tip);
                                    if row_focused && mr_idx_now == pill_idx {
                                        ui.painter().rect_stroke(btn.rect, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                                    }
                                    if (btn.clicked() || (row_focused && row_activate && mr_idx_now == pill_idx)) && target != sl.section {
                                        pick_target = Some(sl.section);
                                    }
                                    if btn.clicked() {
                                        clicked_row = Some((caption.to_string(), row_i));
                                        next_mr_idx = Some(pill_idx);
                                    }
                                    pill_idx += 1;
                                }
                                if has_memories {
                                    let mem_btn = ui.small_button("Memories ›")
                                        .on_hover_text("Compare and copy Live and MR1–MR3 memory slots side by side");
                                    if row_focused && mr_idx_now == pill_idx {
                                        ui.painter().rect_stroke(mem_btn.rect, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                                    }
                                    if mem_btn.clicked() || (row_focused && row_activate && mr_idx_now == pill_idx) {
                                        open_memories_bank = Some(info.bank_label.clone());
                                    }
                                }
                            });
                            let sub_line = if let Some(cur_sl) = info.mr_slots.iter().find(|sl| sl.section == target) {
                                let state_txt = match cur_sl.registered {
                                    Some(true) => "registered",
                                    Some(false) => "empty on body",
                                    None => "saved slot",
                                };
                                if cur_sl.summary.is_empty() {
                                    format!("{} ({state_txt}) · card M1–M4 are stored as separate CAMSET01–04.DAT files", cur_sl.slot_name)
                                } else {
                                    format!("{} ({state_txt}): {} · card M1–M4 are separate CAMSET01–04.DAT files", cur_sl.slot_name, cur_sl.summary)
                                }
                            } else {
                                "Click MR1–MR3 to inspect each body preset on Main · card M1–M4 live as separate CAMSET01–04.DAT files".to_string()
                            };
                            ui.label(RichText::new(sub_line).small().color(tone::weak(ui.visuals())));
                        });
                        ui.label("");
                        ui.end_row();
                    }
                }
            }
        });
        if let Some((cap, ri)) = clicked_row {
            self.main_focus = Some(cap);
            self.main_row_idx = Some(ri);
            self.focus = crate::window::keys::Focus::Items;
        }
        if let Some(mi) = next_mr_idx {
            self.main_mr_idx = mi;
        }
        if let Some(msg) = row_status {
            self.status = msg;
        }
        if let Some(next_target) = pick_target {
            self.target = next_target;
        }
        if let Some(bank) = open_memories_bank {
            if self.schema.camera.modes().iter().any(|(m, _)| m.eq_ignore_ascii_case(&bank)) {
                self.cmp_mem.mem_bank = crate::pages::memories::MemBank::Mode(bank);
            } else {
                self.cmp_mem.mem_bank = crate::pages::memories::MemBank::Dial;
            }
            self.view = View::Memories;
        }
        if let Some(ds) = open_setup_setting {
            self.nav_record_before_change();
            self.go_to(&ds);
        }
        actions
    }

    /// A setting's hover in the lists: its full name and whether the memories keep it; the record number in
    /// Expert mode only.
    pub(crate) fn where_kept(&self, s: &Setting) -> String {
        let kept = if s.in_sets { "Live settings and memories" } else { "Live settings only; memories don't keep it" };
        if self.expert_tech_details() { format!("{}\n{kept} · record 0x{:04x}", s.name, s.id) } else { format!("{}\n{kept}", s.name) }
    }

    /// Settings a tile shows (the memory-only ones only when a memory set is being edited).
    fn tile_settings_in(&self, target: usize, tile: &Tile) -> Vec<Setting> {
        let keys = tile.keys_for(target);
        keys.iter().filter_map(|k| self.index_of_key(k).map(|i| self.schema.settings[i].clone())).collect()
    }

    /// Resolve a `Main` tile's active settings (plus optional custom row labels and optional `(badge, hover)` override)
    /// dynamically from the camera's active `Recording Media`, `File Format`, `JPEG/HEIF Switch`, and codec state.
    pub(crate) fn main_tile_resolved(
        &self,
        doc: &Doc,
        target: usize,
        tile_set_name: Option<&str>,
        tile: &Tile,
    ) -> ResolvedMainTile {
        if tile.caption == "Image Quality Settings" {
            if let Some(iq) = self.active_main_iq_settings(doc, target) {
                let summary = self.main_iq_tile_summary(doc, target);
                return (iq.into_iter().map(|(s, lbl)| (s, Some(lbl))).collect(), summary);
            }
        }
        if let Some((codec_ss, badge_override)) = self.active_main_codec_tile_settings(doc, target, tile_set_name, tile) {
            return (codec_ss.into_iter().map(|s| (s, None)).collect(), badge_override);
        }
        (self.tile_settings_in(target, tile).into_iter().map(|s| (s, None)).collect(), None)
    }

    /// Decode a `Shoot Mode` / exposure-mode record value, falling back to Sony's canonical mode table when a file
    /// holds an unprobed carousel/dial code (`0 = Intelligent Auto`, `2..5 = P/A/S/M`, `6/14 = Flexible Exp. Mode`,
    /// `5..7` or `8..10 = MR1..MR3`, `11..14 = MR M1..M4`) so `Main` never displays a raw integer.
    pub(crate) fn describe_shoot_mode_setting(s: &Setting, val: Option<i64>) -> String {
        let Some(v) = val else { return "—".into() };
        if let Some(lbl) = s.label_for(v) {
            return lbl.to_string();
        }
        let has_p_at_2 = s.values.iter().any(|(c, l)| *c == 2 && (l == "P" || l.contains("Program")));
        if has_p_at_2 {
            return match v {
                0 | 1 => "Intelligent Auto".into(),
                2 => "Program Auto".into(),
                3 => "Aperture Priority".into(),
                4 => "Shutter Priority".into(),
                5 => "Manual Exposure".into(),
                6 | 14 => "Flexible Exp. Mode".into(),
                7 => "Memory recall".into(),
                8 => "MR1".into(),
                9 => "MR2".into(),
                10 => "MR3".into(),
                11 => "MR M1".into(),
                12 => "MR M2".into(),
                13 => "MR M3".into(),
                _ => Self::describe(s, Some(v)),
            };
        }
        let has_p_at_1 = s.values.iter().any(|(c, l)| *c == 1 && (l == "P" || l.contains("Program")));
        if has_p_at_1 {
            return match v {
                0 => "Intelligent Auto".into(),
                1 => "P".into(),
                2 => "A".into(),
                3 => "S".into(),
                4 => "M".into(),
                5 => "MR1".into(),
                6 => "MR2".into(),
                7 => "MR3".into(),
                8 => "SCN".into(),
                _ => Self::describe(s, Some(v)),
            };
        }
        Self::describe(s, Some(v))
    }

    /// Compute the camera-authentic `Main` `Shoot Mode` / `S&Q Shoot Mode` badge (`P`, `A`, `S`, `M`, `AUTO`, `Flex`,
    /// `MR1 A`, `S&Q M`, `S&Q MR1 M`) and the active mode's `MR1`–`MR3` / `M1`–`M4` memory-recall breakdown.
    pub(crate) fn shoot_mode_tile_info(
        &self,
        doc: &Doc,
        target: usize,
        tile_set_name: Option<&str>,
        tile: &Tile,
    ) -> ShootModeMainInfo {
        let active_set_name = tile_set_name.or_else(|| {
            let (at, _) = self.main_tile_choices();
            self.schema.camera.main_tiles.as_ref()?.0.get(at).map(|s| s.name.as_str())
        });
        let prefix = if tile.caption == "S&Q Shoot Mode" { "S&Q " } else { "" };
        let modes = self.schema.camera.modes();
        let has_dedicated_banks = !modes.is_empty();
        let n_secs = doc.edited.sections.len();

        let (bank_label, bank_secs): (String, Vec<usize>) = if let Some(name) = active_set_name {
            if let Some((m_name, secs)) = modes.iter().find(|(m, _)| m.eq_ignore_ascii_case(name)) {
                (m_name.to_string(), secs.iter().copied().filter(|&s| s >= 1 && s < n_secs).collect())
            } else if !modes.is_empty() {
                let (m_name, secs) = modes[0];
                (m_name.to_string(), secs.iter().copied().filter(|&s| s >= 1 && s < n_secs).collect())
            } else {
                ("Memories".to_string(), self.dial_sets().into_iter().filter(|&s| s >= 1 && s < n_secs).collect())
            }
        } else {
            ("Memories".to_string(), self.dial_sets().into_iter().filter(|&s| s >= 1 && s < n_secs).collect())
        };

        let filled_setting = self.schema.settings.iter().find(|s| s.in_sets && s.name == "Memory slot filled");
        let tile_set_tiles: Option<&[Tile]> = self.schema.camera.main_tiles.as_ref().and_then(|mt| {
            active_set_name
                .and_then(|n| mt.0.iter().find(|s| s.name.eq_ignore_ascii_case(n)))
                .or_else(|| mt.0.first())
                .map(|s| s.tiles.as_slice())
        });

        let slot_exp_raw = |sec: usize| -> String {
            let mem_ss = self.tile_settings_in(sec, tile);
            if let Some(s) = mem_ss.first() {
                return Self::describe_shoot_mode_setting(s, doc.value(sec, s.slot()));
            }
            if let Some(exp) = &self.schema.camera.exposure {
                if !exp.memory_mode_key.is_empty() {
                    if let Some(i) = self.index_of_key(&exp.memory_mode_key) {
                        let s = &self.schema.settings[i];
                        return Self::describe_shoot_mode_setting(s, doc.value(sec, s.slot()));
                    }
                }
            }
            "—".into()
        };

        let slot_exposure_summary = |sec: usize| -> String {
            let Some(ts) = tile_set_tiles else { return String::new() };
            let mut parts = Vec::new();
            if let Some(ft) = ts.iter().find(|t| t.kind == TileKind::Fraction) {
                let f = |k: &Option<String>| {
                    k.as_ref()
                        .and_then(|k| self.index_of_key(k).map(|i| &self.schema.settings[i]))
                        .and_then(|s| doc.value(sec, s.slot()))
                };
                let sh = Self::format_fraction(f(&ft.numerator_key), f(&ft.denominator_key));
                if !sh.is_empty() && sh != "—" {
                    parts.push(sh);
                }
            }
            for cap in ["Aperture", "ISO"] {
                if let Some(t) = ts.iter().find(|t| t.caption.eq_ignore_ascii_case(cap)) {
                    let ss = self.tile_settings_in(sec, t);
                    if let Some(s) = ss.first() {
                        let v = self.row_value_in(sec, s);
                        if !v.is_empty() && v != "—" && v != Self::live_text(t) {
                            parts.push(v);
                        }
                    }
                }
            }
            parts.join(" · ")
        };

        let mr_slots: Vec<MainMrSlotInfo> = bank_secs
            .iter()
            .enumerate()
            .map(|(idx, &sec)| {
                let mr_code = format!("MR{}", idx + 1);
                let slot_name = self.schema.camera.target_name(sec);
                let registered = filled_setting
                    .and_then(|fs| doc.value(sec, fs.slot()).and_then(|v| fs.label_for(v)))
                    .map(|lbl| !lbl.eq_ignore_ascii_case("Empty"));
                let exp_raw = slot_exp_raw(sec);
                let exp_badge = shoot_mode_badge(&exp_raw);
                let summary = slot_exposure_summary(sec);
                MainMrSlotInfo { section: sec, mr_code, slot_name, exp_badge, registered, summary }
            })
            .collect();

        let find_mr_code_for_section = |sec: usize| -> String {
            if let Some(sl) = mr_slots.iter().find(|sl| sl.section == sec) {
                return sl.mr_code.clone();
            }
            for (_, secs) in &modes {
                if let Some(pos) = secs.iter().position(|&s| s == sec) {
                    return format!("MR{}", pos + 1);
                }
            }
            if let Some(pos) = self.dial_sets().iter().position(|&s| s == sec) {
                return format!("MR{}", pos + 1);
            }
            format!("MR{sec}")
        };

        let (tile_badge, full_mode) = if target > 0 {
            let mr_code = find_mr_code_for_section(target);
            let exp_raw = slot_exp_raw(target);
            let exp_badge = shoot_mode_badge(&exp_raw);
            let core = if exp_badge.is_empty() || exp_badge == "—" || exp_badge.starts_with("MR") {
                mr_code.clone()
            } else {
                format!("{mr_code} {exp_badge}")
            };
            let reg_note = filled_setting
                .and_then(|fs| doc.value(target, fs.slot()).and_then(|v| fs.label_for(v)))
                .map(|lbl| {
                    if lbl.eq_ignore_ascii_case("Empty") {
                        " — slot empty on camera body"
                    } else {
                        " — registered on camera body"
                    }
                })
                .unwrap_or("");
            let full = format!("{mr_code} · {}{reg_note}", shoot_mode_full_words(&exp_badge, &exp_raw));
            (format!("{prefix}{core}"), full)
        } else {
            let live_ss = self.tile_settings_in(0, tile);
            if live_ss.is_empty() {
                (Self::live_text(tile).to_string(), Self::live_text(tile).to_string())
            } else {
                let raw = Self::describe_shoot_mode_setting(&live_ss[0], doc.value(0, live_ss[0].slot()));
                let mut b = shoot_mode_badge(&raw);
                if b == "MR" {
                    let want_names: &[&str] = match active_set_name.unwrap_or("Stills") {
                        "Movie" => &["Movie Exposure Mode MR", "Recall Camera Setting", "Shooting Mode MR"],
                        "S&Q" | "Time-lapse" => &["S Q Exposure Mode MR", "Recall Camera Setting", "Shooting Mode MR"],
                        _ => &["Recall Camera Setting", "Shooting Mode MR"],
                    };
                    if let Some(mr_s) = want_names.iter().find_map(|wn| {
                        self.schema.settings.iter().find(|s| !s.in_sets && s.name == *wn)
                    }) {
                        let mr_lbl = Self::describe_shoot_mode_setting(mr_s, doc.value(0, mr_s.slot()));
                        let mapped = shoot_mode_badge(&mr_lbl);
                        if mapped.starts_with("MR") && mapped != "MR" {
                            b = mapped;
                        }
                    }
                }
                if let Some(slot_num) = b.strip_prefix("MR").and_then(|n| n.parse::<usize>().ok()) {
                    if let Some(sl) = mr_slots.get(slot_num.saturating_sub(1)) {
                        if !sl.exp_badge.is_empty() && sl.exp_badge != "—" && !sl.exp_badge.starts_with("MR") {
                            let core = format!("{b} {}", sl.exp_badge);
                            let full = format!("{b} · {}", shoot_mode_full_words(&sl.exp_badge, &sl.exp_badge));
                            (format!("{prefix}{core}"), full)
                        } else {
                            (format!("{prefix}{b}"), format!("{b} (Memory recall)"))
                        }
                    } else {
                        (format!("{prefix}{b}"), format!("{b} (Memory recall)"))
                    }
                } else if b.starts_with("MR M") {
                    (
                        format!("{prefix}{b}"),
                        format!("{b} (Card memory preset — stored on memory card)"),
                    )
                } else {
                    (format!("{prefix}{b}"), shoot_mode_full_words(&b, &raw))
                }
            }
        };

        let mut lines = vec![full_mode.clone()];
        if !mr_slots.is_empty() {
            let head = if has_dedicated_banks {
                format!("Camera Memory Recall ({bank_label} MR1–MR3):")
            } else if self.schema.camera.dial().is_empty() {
                "Camera Memory Recall (Memories MR1–MR3):".to_string()
            } else {
                "Camera Memory Recall (Dial MR1–MR3):".to_string()
            };
            let mut block = vec![head];
            for sl in &mr_slots {
                let mut line = format!("  • {} {}", sl.mr_code, sl.exp_badge);
                if sl.registered == Some(false) {
                    line.push_str(" (empty on body)");
                } else if !sl.summary.is_empty() {
                    line.push_str(&format!(" — {}", sl.summary));
                }
                block.push(line);
            }
            block.push("  • Card presets M1–M4 live as separate CAMSET01–04.DAT files on the memory card.".into());
            lines.push(block.join("\n"));
        }

        ShootModeMainInfo {
            tile_badge,
            full_mode,
            hover_details: lines.join("\n\n"),
            mr_slots,
            bank_label,
            has_dedicated_banks,
        }
    }

    /// Camera-concise badge and full hover explanation for 1-column Main tiles whose raw menu option text
    /// otherwise truncates off the critical suffix (`Drive Mode` `Lo`/`Mid`/`Hi`/`Hi+`/timer/bracket, `Focus Area`
    /// spot size, `RAW File Type` `L`/`M`/`S`, `White Balance` fluorescent tube).
    pub(crate) fn compact_non_shoot_tile_info(
        &self,
        doc: &Doc,
        target: usize,
        tile: &Tile,
    ) -> Option<(String, String)> {
        let ss = self.tile_settings_in(target, tile);
        if ss.len() != 1 {
            return None;
        }
        let s = &ss[0];
        let raw = self.row_value_in(target, s);
        if raw.is_empty() || raw == "—" {
            return None;
        }
        match tile.caption.as_str() {
            "Drive Mode" => Some(self.drive_mode_tile_info(doc, target, &raw)),
            "Focus Area" => {
                let short = compact_focus_area_badge(&raw);
                let hover = if short != raw { raw } else { String::new() };
                Some((short, hover))
            }
            "RAW File Type" => {
                let short = compact_raw_file_type_badge(&raw);
                let hover = if short != raw { raw } else { String::new() };
                Some((short, hover))
            }
            "White Balance" => {
                let short = compact_white_balance_badge(&raw);
                let hover = if short != raw { raw } else { String::new() };
                Some((short, hover))
            }
            _ => None,
        }
    }

    fn drive_mode_tile_info(&self, doc: &Doc, target: usize, raw: &str) -> (String, String) {
        let find_companion = |names: &[&str]| -> Option<String> {
            for want in names {
                if let Some(cs) = self.schema.settings.iter().find(|s| {
                    s.group == "Drive Mode"
                        && (target == 0 || s.in_sets)
                        && s.name.eq_ignore_ascii_case(want)
                }) {
                    let use_sec = if cs.in_sets { target } else { 0 };
                    let v = self.row_value_in(use_sec, cs);
                    if !v.is_empty() && v != "—" {
                        return Some(v);
                    }
                }
            }
            None
        };

        let extract_cont_speed = |txt: &str| -> Option<&'static str> {
            let low = txt.to_ascii_lowercase();
            if low.ends_with("hi+") || low.contains(": hi+") {
                Some("Hi+")
            } else if low.ends_with(" hi") || low.contains(": hi") {
                Some("Hi")
            } else if low.ends_with(" mid") || low.contains(": mid") {
                Some("Mid")
            } else if low.ends_with(" lo") || low.ends_with(" low") || low.contains(": lo") {
                Some("Lo")
            } else {
                None
            }
        };

        let eshutter_fps = |spd: &str| -> Option<String> {
            let cands: &[&str] = match spd {
                "Hi+" => &["Hi+(E-Shutter)", "Hi+ (E-Shutter)", "Hi+"],
                "Hi" => &["Hi(E-Shutter)", "Hi (E-Shutter)", "Hi"],
                "Mid" => &["Mid(E-Shutter)", "Mid (E-Shutter)", "Mid"],
                "Lo" => &["Lo(E-Shutter)", "Lo (E-Shutter)", "Lo"],
                _ => &[],
            };
            find_companion(cands).filter(|v| v.contains("images/s") || v.contains("fps"))
        };

        let low = raw.trim().to_ascii_lowercase();
        let _ = doc;

        // 1. Single Shooting
        if low == "single shooting" || low == "1 image shooting" {
            return ("Single".into(), "Single Shooting".into());
        }

        // 2. Speed Priority Continuous
        if low.contains("spd priority") || low.contains("speed prior") {
            return ("Spd Cont.".into(), raw.trim().to_string());
        }

        // 3. Single Burst Shooting
        if low.contains("single burst") || low == "drive mode burst shooting" {
            let sub = extract_cont_speed(raw).or_else(|| {
                find_companion(&["Drive Mode Single Burst Shooting"])
                    .and_then(|v| extract_cont_speed(&v))
            });
            return match sub {
                Some(spd) => (format!("Burst {spd}"), format!("Single Burst Shooting: {spd}")),
                None => ("Single Burst".into(), raw.trim().to_string()),
            };
        }

        // 4. Continuous Shooting (Hi+, Hi, Mid, Lo)
        if low.starts_with("continuous shooting") || low.starts_with("cont. shooting") {
            let spd = extract_cont_speed(raw).or_else(|| {
                find_companion(&[
                    "Drive memory - continuous shooting speed",
                    "Drive Mode / Continuous Shooting",
                    "Drive Mode Cont. Shooting",
                    "Drive Mode Cont. Shooting Limited",
                ])
                .and_then(|v| extract_cont_speed(&v))
            });
            return match spd {
                Some(s) => {
                    let badge = format!("Cont. {s}");
                    let mut hover = format!("Continuous Shooting: {s}");
                    if let Some(fps) = eshutter_fps(s) {
                        hover.push_str(&format!(" ({fps} E-Shutter)"));
                    }
                    (badge, hover)
                }
                None => ("Cont.".into(), raw.trim().to_string()),
            };
        }

        // 5. Self-timer (Continuous)
        if low.contains("self-timer(cont") || low.contains("cont. self timer") {
            let (mut secs, mut imgs) = parse_timer_spec(raw);
            let mut sub_txt = None;
            if secs.is_none() || imgs.is_none() {
                if let Some(sub) = find_companion(&[
                    "Drive memory - continuous self-timer variant",
                    "Drive Mode / Self-timer(Cont.)",
                    "Drive Mode Cont. Self Timer",
                ]) {
                    let (s2, i2) = parse_timer_spec(&sub);
                    if secs.is_none() { secs = s2; }
                    if imgs.is_none() { imgs = i2; }
                    sub_txt = Some(sub);
                }
            }
            let badge = match (&secs, &imgs) {
                (Some(s), Some(n)) => format!("Timer {s}s ×{n}"),
                (Some(s), None) => format!("Cont. {s}s"),
                _ => "Cont. Timer".into(),
            };
            let hover = match sub_txt {
                Some(st) if !st.to_ascii_lowercase().starts_with("self-timer") => format!("Self-timer (Cont.): {st}"),
                Some(st) => st,
                None => raw.trim().to_string(),
            };
            return (badge, hover);
        }

        // 6. Self-timer (Single)
        if low.contains("self-timer") || low == "self timer" {
            let (mut secs, _) = parse_timer_spec(raw);
            let mut sub_txt = None;
            if secs.is_none() {
                if let Some(sub) = find_companion(&[
                    "Drive memory - self-timer delay",
                    "Drive Mode / Self-timer(Single)",
                    "Drive Mode Self Timer",
                ]) {
                    secs = parse_timer_spec(&sub).0;
                    sub_txt = Some(sub);
                }
            }
            let badge = match secs {
                Some(s) => format!("Timer {s}s"),
                None => "Self-timer".into(),
            };
            let hover = match sub_txt {
                Some(st) if !st.to_ascii_lowercase().starts_with("self-timer") => format!("Self-timer (Single): {st}"),
                Some(st) => st,
                None => raw.trim().to_string(),
            };
            return (badge, hover);
        }

        // 7. Continuous Bracket & Single Bracket
        if low.contains("cont. bracket") {
            let sub = parse_bracket_spec(raw).or_else(|| {
                find_companion(&[
                    "Drive memory - continuous bracket setting",
                    "Cont. Bracket",
                    "Drive Mode Cont. Bracket",
                ])
                .and_then(|v| parse_bracket_spec(&v))
            });
            return match sub {
                Some(spec) => (format!("BRK C {spec}"), format!("Cont. Bracket ({spec})")),
                None => ("Cont. BRK".into(), raw.trim().to_string()),
            };
        }
        if low.contains("single bracket") || low.contains("bracket single") {
            let sub = parse_bracket_spec(raw).or_else(|| {
                find_companion(&[
                    "Drive memory - single bracket setting",
                    "Single Bracket",
                    "Drive Mode Bracket Single",
                ])
                .and_then(|v| parse_bracket_spec(&v))
            });
            return match sub {
                Some(spec) => (format!("BRK S {spec}"), format!("Single Bracket ({spec})")),
                None => ("Single BRK".into(), raw.trim().to_string()),
            };
        }

        // 8. Focus / WB / DRO / LPF Bracket & Remote
        if low.contains("focus bracket") {
            return ("Focus BRK".into(), "Focus Bracket".into());
        }
        if low.contains("white balance bracket") || low.contains("wb bracket") {
            let hl = if low.ends_with(": hi") {
                Some("Hi")
            } else if low.ends_with(": lo") {
                Some("Lo")
            } else {
                find_companion(&[
                    "Drive memory - white balance bracket step",
                    "Drive Mode / White Balance Bracket",
                    "Drive Mode White Balance Bracket",
                ])
                .and_then(|v| {
                    let vl = v.to_ascii_lowercase();
                    if vl.ends_with("hi") { Some("Hi") } else if vl.ends_with("lo") { Some("Lo") } else { None }
                })
            };
            return match hl {
                Some(s) => (format!("WB BRK {s}"), format!("White Balance Bracket: {s}")),
                None => ("WB BRK".into(), "White Balance Bracket".into()),
            };
        }
        if low.contains("dro bracket") || low.contains("dro adv bracket") {
            let hl = if low.ends_with(": hi") {
                Some("Hi")
            } else if low.ends_with(": lo") {
                Some("Lo")
            } else {
                find_companion(&[
                    "Drive memory - DRO bracket step",
                    "Drive Mode / DRO Bracket",
                    "Drive Mode DRO ADV Bracket",
                ])
                .and_then(|v| {
                    let vl = v.to_ascii_lowercase();
                    if vl.ends_with("hi") { Some("Hi") } else if vl.ends_with("lo") { Some("Lo") } else { None }
                })
            };
            return match hl {
                Some(s) => (format!("DRO BRK {s}"), format!("DRO Bracket: {s}")),
                None => ("DRO BRK".into(), "DRO Bracket".into()),
            };
        }
        if low.contains("lpf bracket") {
            return ("LPF BRK".into(), "LPF Bracket".into());
        }
        if low == "remote commander" {
            return ("Remote".into(), "Remote Commander".into());
        }
        if low == "drive mode motion shot" {
            return ("Motion Shot".into(), "Motion Shot".into());
        }

        (raw.trim().to_string(), String::new())
    }

    /// What a tile shows where the live settings hold no value for it: the definition's words (`live_text`), else
    /// "on the camera".
    pub(crate) fn live_text(tile: &Tile) -> &str {
        if tile.live_text.is_empty() { ON_CAMERA } else { &tile.live_text }
    }

    #[cfg(test)]
    pub(crate) fn tile_text(&self, doc: &Doc, target: usize, tile: &Tile) -> String {
        self.tile_text_in_set(doc, target, None, tile)
    }

    pub(crate) fn tile_text_in_set(&self, doc: &Doc, target: usize, tile_set_name: Option<&str>, tile: &Tile) -> String {
        if tile.kind == TileKind::Fraction {
            if target == 0 {
                return Self::live_text(tile).into();
            }
            let f = |k: &Option<String>| k.as_ref().and_then(|k| self.index_of_key(k).map(|i| &self.schema.settings[i])).and_then(|s| doc.value(target, s.slot()));
            return Self::format_fraction(f(&tile.numerator_key), f(&tile.denominator_key));
        }
        if is_shoot_mode_tile(tile) {
            return self.shoot_mode_tile_info(doc, target, tile_set_name, tile).tile_badge;
        }
        if let Some((short, _)) = self.compact_non_shoot_tile_info(doc, target, tile) {
            return short;
        }
        let (resolved, badge_override) = self.main_tile_resolved(doc, target, tile_set_name, tile);
        if let Some((badge, _)) = badge_override {
            return badge;
        }
        if resolved.is_empty() {
            return Self::live_text(tile).into();
        }
        resolved.iter().map(|(s, _)| {
            if !kept_in(s, target) {
                return "—".into();
            }
            match s.text {
                Some(_) => doc.edited.sections.get(target).and_then(|sc| sc.get(s.id)).and_then(|r| r.text()).unwrap_or_default(),
                None => Self::describe(s, doc.value(target, s.slot())),
            }
        }).collect::<Vec<_>>().join(" · ")
    }
}

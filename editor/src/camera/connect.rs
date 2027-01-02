//! Connect to the camera, and Settings > Camera link: the same camera cards in both (the link and the search, the
//! setup steps, the known cameras, the network address and login, the camera link program).

use crate::*;
use egui_extras::{Column, TableBuilder};

const TEXT_MIN: f32 = 24.0;

/// What the found-cameras table did this frame.
#[derive(Default)]
pub(crate) struct GridOutcome {
    /// The row picked with "Use this one".
    pub(crate) pick: Option<Discovered>,
    /// A name was typed: the known cameras changed.
    pub(crate) renamed: bool,
    /// A name field was left: the time to copy names into the credentials file.
    pub(crate) name_done: bool,
}

/// The "Cameras found" table: one row per camera the helper listed, with "Use this one" first, so it shows at any
/// window width without scrolling, then the person's own name for it (saved into the known cameras as typed), its
/// serial number and its MAC address (the row's, else the known camera's). The whole table fits the Connect and
/// Settings windows at their default width; a table still wider than the window scrolls sideways.
/// `expert`: Expert mode is on (an empty Serial cell's hover then names the raw id the search sent).
pub(crate) fn discovered_grid(ui: &mut egui::Ui, id: &str, found: &[Discovered], cams: &mut Vec<KnownCamera>, expert: bool) -> GridOutcome {
    let mut out = GridOutcome::default();
    // a table with drag-resizable columns: each starts at its initial width, clips its cell with ellipsis when
    // narrowed, and keeps its dragged widths for the session (egui_extras' own ui.data temp storage)
    let (body_lh, small_lh) = ui.fonts_mut(|f| (
        f.row_height(&egui::TextStyle::Body.resolve(ui.style())),
        f.row_height(&egui::TextStyle::Small.resolve(ui.style())),
    ));
    let head_h = ui.spacing().interact_size.y.max(body_lh + 4.0);
    let row_h = table_control_row_height(ui);
    egui::ScrollArea::horizontal()
        .id_salt((id, "scroll"))
        .auto_shrink([false, true])
        .scroll_source(egui::containers::scroll_area::ScrollSource::SCROLL_BAR | egui::containers::scroll_area::ScrollSource::MOUSE_WHEEL)
        .show(ui, |ui| {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 4.0);
            TableBuilder::new(ui)
                .id_salt(id)
                .striped(true)
                .resizable(true)
                .vscroll(false)
                .column(Column::initial(104.0).clip(true).at_least(88.0))     // "Use this one" (a button)
                .column(Column::initial(84.0).clip(true).at_least(TEXT_MIN))  // Model
                .column(Column::initial(210.0).clip(true).at_least(TEXT_MIN)) // Link
                .column(Column::initial(144.0).clip(true).at_least(80.0))     // Your name (a text field)
                .column(Column::initial(86.0).clip(true).at_least(TEXT_MIN))  // Serial
                .column(Column::initial(134.0).clip(true).at_least(TEXT_MIN)) // MAC address
                .header(head_h, |mut h| {
                    h.col(|ui| { ui.strong(""); });
                    h.col(|ui| { ui.strong("Model"); });
                    h.col(|ui| { ui.strong("Link"); });
                    h.col(|ui| { ui.strong("Your name").on_hover_text("Your own name for this camera; the editor names it so wherever it names the camera"); });
                    h.col(|ui| { ui.strong("Serial").on_hover_text("The body's serial number: a USB camera sends it, a network camera tells it when the editor first connects"); });
                    h.col(|ui| { ui.strong("MAC address").on_hover_text("The camera's network card: the search sends it, or for a camera answered at its address, this computer's network table. Each camera's user name and password are kept under it"); });
                })
                .body(|mut body| {
                    for (row, d) in found.iter().enumerate() {
                        let k = known_index(cams, d);
                        let (link, by_address) = d.link_lines();
                        // a link told in two lines is the row's height too, so its stripe covers it
                        let h = if by_address.is_some() { (body_lh + small_lh + 6.0).max(row_h) } else { row_h };
                        body.row(h, |mut tr| {
                            tr.col(|ui| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(ui.available_width(), h),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        if ui.button("Use this one").clicked() { out.pick = Some(d.clone()); }
                                    },
                                );
                            });
                            tr.col(|ui| {
                                let model = ui.add(egui::Label::new(&d.model).truncate());
                                if !d.name.trim().is_empty() { model.on_hover_text(format!("The camera's own name for itself: {}", d.name.trim())); }
                            });
                            tr.col(|ui| {
                                match by_address {
                                    Some(second) => {
                                        ui.vertical(|ui| {
                                            ui.add(egui::Label::new(link.clone()).truncate()).on_hover_text(d.link_hover());
                                            ui.add(egui::Label::new(RichText::new(second).small().color(tone::weak(ui.visuals()))).truncate()).on_hover_text(d.link_hover());
                                        });
                                    }
                                    None => {
                                        let r = ui.add(egui::Label::new(link.clone()).truncate());
                                        if expert { r.on_hover_text(d.link_hover()); }
                                    }
                                }
                            });
                            tr.col(|ui| {
                                let mut name = k.map(|i| cams[i].name.clone()).unwrap_or_default();
                                let can_name = k.is_some() || !d.serial().is_empty() || !norm_mac(&d.mac).is_empty() || d.is_network();
                                let r = name_field(ui, (id, "name", row), &mut name, can_name);
                                if r.changed() {
                                    let i = k.unwrap_or_else(|| remember_camera(cams, &d.as_known(&local_stamp())));
                                    cams[i].name = name;
                                    out.renamed = true;
                                }
                                out.name_done |= r.lost_focus();
                            });
                            tr.col(|ui| {
                                let known_ser = k.map(|i| cams[i].serial.as_str()).unwrap_or("");
                                let serial = preferred_serial(known_ser, d.serial());
                                if !serial.is_empty() && expert && !d.serial().is_empty() && d.serial() != serial {
                                    ui.add(egui::Label::new(RichText::new(&serial).monospace().small()).truncate())
                                        .on_hover_text(format!("Body serial number (USB search id: {})", d.serial()));
                                } else {
                                    id_cell(ui, &serial, &serial_why(d, expert));
                                }
                            });
                            tr.col(|ui| {
                                let mac = Some(norm_mac(&d.mac)).filter(|m| !m.is_empty()).or_else(|| k.map(|i| norm_mac(&cams[i].mac))).unwrap_or_default();
                                id_cell(ui, &mac, if d.by_address() { "This computer's network table held no MAC address for the camera's address. Learned when the editor first connects to it" } else { LEARNED_ON_CONNECT });
                            });
                        });
                    }
                });
        });
    });
    out
}

/// What the camera cards did this frame, for the window that shows them to act on (`App::camera_cards_done`).
#[derive(Default)]
pub(crate) struct CameraCardsOutcome {
    /// A preference changed: the preferences are saved.
    pub(crate) changed: bool,
    /// "Search for cameras" was pressed.
    pub(crate) search: bool,
    /// "Check Wi-Fi / LAN" was pressed.
    pub(crate) check_net: bool,
    /// The found camera picked with "Use this one".
    pub(crate) picked: Option<Discovered>,
    /// A name field was left: the time to copy names into the credentials file.
    pub(crate) names_done: bool,
    /// Save was pressed beside the user name and password.
    pub(crate) save_creds: bool,
    /// The known camera to forget.
    pub(crate) forget: Option<usize>,
}

fn probe_exe_name() -> String {
    format!("camset_probe{}", std::env::consts::EXE_SUFFIX)
}

fn probe_built_hint() -> &'static str {
    if cfg!(windows) {
        r"<camset-repo>\kit\probe\build\Release\camset_probe.exe (or kit\probe\build\camset_probe.exe)"
    } else {
        "<camset-repo>/kit/probe/build/camset_probe"
    }
}

/// Cached camera-link filesystem status (`connect.rs`) to avoid reading `network.json`, helper binaries,
/// and all 13 embedded probe sources on every idle/spinner frame.
#[derive(Clone)]
pub(crate) struct LinkFsCache {
    pub(crate) checked_at: std::time::Instant,
    pub(crate) link: String,
    pub(crate) probe_pref: Option<String>,
    pub(crate) macs: Vec<String>,
    pub(crate) creds_note: String,
    pub(crate) login_saved: bool,
    pub(crate) has_managed: bool,
    pub(crate) probe_path: Option<PathBuf>,
    pub(crate) probe_outdated: bool,
}

impl App {
    pub(crate) fn link_fs_snap(&self) -> LinkFsCache {
        let link = self.prefs.link.clone();
        let probe_pref = self.prefs.probe_path.clone();
        let macs = self.prefs.active_macs();
        if let Some(ref c) = *self.caches.link_fs_cache.borrow() {
            if c.checked_at.elapsed() < std::time::Duration::from_secs(2)
                && c.link == link
                && c.probe_pref == probe_pref
                && c.macs == macs
            {
                return c.clone();
            }
        }
        let (creds_note, login_saved) = if link == "network" {
            let (own, default) = credentials_state_for(&Self::read_credentials().unwrap_or_default(), &macs);
            (Self::credentials_note_from(own, default, !macs.is_empty()), own || default)
        } else {
            (String::new(), false)
        };
        let has_managed = self.has_managed_probe();
        let probe_path = self.probe_path();
        let probe_outdated = !cfg!(test) && probe_pref.is_none() && has_managed && managed_probe_outdated(&camset_editor::schema::config_dir());
        let snap = LinkFsCache {
            checked_at: std::time::Instant::now(),
            link,
            probe_pref,
            macs,
            creds_note,
            login_saved,
            has_managed,
            probe_path,
            probe_outdated,
        };
        *self.caches.link_fs_cache.borrow_mut() = Some(snap.clone());
        snap
    }

    /// Passive reachability check when opening Connect to the camera for a saved network camera.
    pub(crate) fn maybe_probe_known_network(&mut self) {
        if cfg!(test) || self.link_ui.net_check.is_some() {
            return;
        }
        let ip = if self.prefs.link == "network" && !self.prefs.camera_ip.trim().is_empty() {
            Some(self.prefs.camera_ip.trim().to_string())
        } else {
            self.prefs.cameras.iter()
                .filter(|k| (k.link == "network" || !k.ip.trim().is_empty()) && !k.ip.trim().is_empty())
                .max_by(|a, b| a.last_seen.cmp(&b.last_seen))
                .map(|k| k.ip.trim().to_string())
        };
        if let Some(ip) = ip {
            if self.link_ui.net_health.as_ref().is_none_or(|h| h.ip != ip) {
                self.start_net_check(ip);
            }
        }
    }

    /// What the camera link program is and how to get it, with an in-app SDK setup button, a link to Sony's SDK
    /// page, and a button to choose an existing program (the camera cards, when it is not found).
    fn helper_howto_ui(&mut self, ui: &mut egui::Ui) {
        let exe = probe_exe_name();
        let built = probe_built_hint();
        ui.add(egui::Label::new(format!(
            "Direct USB and network connections use {exe}. Standalone downloads omit Sony's Camera Remote SDK because Sony's agreement forbids redistributing it."
        )).wrap());
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(
            "Download Sony's free SDK zip to build camset_probe right inside the editor, or choose an existing build. SD-card settings files work without it."
        ).color(tone::weak(ui.visuals()))).wrap());
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("⚙ Set up from Sony SDK…")
                .on_hover_text("Check build tools and compile camset_probe locally from your downloaded Sony Camera Remote SDK zip")
                .clicked()
            {
                self.open_sdk_setup();
            }
            if ui.button(format!("Choose existing {exe}…"))
                .on_hover_text(format!("Select an already-built {exe} (for example {built})"))
                .clicked()
            {
                self.ask_titled(ui.ctx(), DialogKind::ProbePath, None, Some(format!("Choose {exe}")));
            }
            ui.hyperlink_to("Sony's Camera Remote SDK page", SONY_SDK_URL);
        });
    }

    /// The helper's own words about the last search: in Expert mode only, else a note that they are there. In Expert
    /// mode a failed search's words are its whole output, shown under Details from the camera link
    /// (`discover_text_ui`), and not twice.
    fn discover_detail_ui(&self, ui: &mut egui::Ui) {
        if self.link_ui.discover_detail.is_empty() { return; }
        if self.expert_tech_details() {
            if self.link_ui.discover_detail != self.link_ui.discover_text {
                ui.add(egui::Label::new(RichText::new(&self.link_ui.discover_detail).monospace().small().color(tone::weak(ui.visuals()))).wrap());
            }
        } else if self.link_ui.discovered.is_empty() {
            ui.label(RichText::new(EXPERT_LINK_NOTE).small().color(tone::weak(ui.visuals())));
        }
    }

    /// The helper's whole output from the last search, every row it sent included (the raw `id_hex` the serial
    /// number is read from): in Expert mode only, folded under the found table.
    fn discover_text_ui(&self, ui: &mut egui::Ui) {
        if !self.expert_tech_details() || self.link_ui.discover_text.is_empty() { return; }
        egui::CollapsingHeader::new("Details from the camera link").id_salt("discover_text").show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("discover_text_scroll").max_height(240.0).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&self.link_ui.discover_text).monospace().small().color(tone::weak(ui.visuals()))).wrap());
            });
        });
    }

    /// The setup steps follow `steps_open` when its value changes (a camera found or known folds them, none left opens
    /// them); otherwise they stay as they are.
    pub(crate) fn follow_steps_rule(&mut self) {
        let rule = steps_open(self.prefs.cameras.len(), self.link_ui.discovered.len());
        if rule != self.link_ui.steps_rule {
            self.link_ui.steps_rule = rule;
            self.link_ui.steps_shown = rule;
        }
    }

    /// The setup steps for the chosen link, from the camera definition (generic ones when it has none), each with a
    /// box to tick.
    fn setup_steps_ui(&mut self, ui: &mut egui::Ui) {
        let (steps, note) = self.setup_steps();
        if self.link_ui.connect_checks.len() < steps.len() { self.link_ui.connect_checks.resize(steps.len(), false); }
        for (i, step) in steps.iter().enumerate() {
            ui.checkbox(&mut self.link_ui.connect_checks[i], step.as_str());
        }
        if let Some(n) = note.filter(|n| !n.is_empty()) {
            ui.label(RichText::new(n).small().color(tone::weak(ui.visuals())));
        }
    }

    /// The setup steps for the chosen link and the note under them: the camera definition's, else generic ones
    /// (the window's camera cards and the web page's).
    pub(crate) fn setup_steps(&self) -> (Vec<String>, Option<String>) {
        let net = self.prefs.link == "network";
        let txt = &self.schema.camera.text;
        let steps: Vec<String> = match (net, &txt.connect_network_steps, &txt.connect_usb_steps) {
            (true, n, _) if !n.is_empty() => n.clone(),
            (false, _, u) if !u.is_empty() => u.clone(),
            (true, _, _) => [
                "Unplug any USB cable from the camera.",
                "Connect the camera to this computer's network (wired LAN or Wi-Fi).",
                "Turn on network remote control on the camera.",
                "If access authentication is on, save the camera's user name and password above.",
                "Leave the camera on the shooting screen (not in menus or memory recall).",
            ].map(String::from).to_vec(),
            (false, _, _) => [
                "Set USB connection mode to remote control on the camera.",
                "Insert a memory card in the camera.",
                "Connect the USB cable and close other apps that claim cameras.",
                "Leave the camera on the shooting screen (not in menus or memory recall).",
            ].map(String::from).to_vec(),
        };
        let note = if net { txt.connect_network_note.clone() } else { None };
        (steps, note)
    }

    /// The camera cards shown in Settings > Camera link. The window acts on what they did with `camera_cards_done`.
    pub(crate) fn camera_cards(&mut self, ui: &mut egui::Ui) -> CameraCardsOutcome {
        let mut out = CameraCardsOutcome::default();
        let busy = self.link_ui.camera_job.is_some();
        if !self.have_helper() {
            Self::settings_card(ui, "First: the camera link program", |ui| self.helper_howto_ui(ui));
        }
        Self::settings_card(ui, "Connection", |ui| {
            ui.horizontal(|ui| {
                ui.label("Connection method:");
                let mut net = self.prefs.link == "network";
                let was = net;
                if ui.radio_value(&mut net, false, "USB cable").clicked() { out.changed = true; }
                if ui.radio_value(&mut net, true, "Network (wired LAN or Wi-Fi)").clicked() { out.changed = true; }
                if net != was {
                    self.link_ui.connect_checks.clear();
                    self.link_ui.net_health = None;
                    self.link_ui.before_write = None;
                }
                self.prefs.link = if net { "network".into() } else { "usb".into() };
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(!busy && self.have_helper(), egui::Button::new("🔍 Search for cameras")).on_disabled_hover_text("Needs the camera link program: see the first card").on_hover_text(search_tip()).clicked() {
                    out.search = true;
                }
                if self.prefs.link == "network" {
                    let ip = self.prefs.camera_ip.trim();
                    let checking = self.link_ui.net_check.is_some();
                    if ui.add_enabled(!checking && !ip.is_empty(), egui::Button::new("Check Wi-Fi / LAN"))
                        .on_disabled_hover_text(if ip.is_empty() { "Enter the camera IP address below first" } else { "Checking the camera's Wi-Fi / LAN link…" })
                        .on_hover_text("Check Wi-Fi/LAN latency, packet loss, and whether the camera remote control port answers (without changing any setting)").clicked()
                    {
                        out.check_net = true;
                    }
                    if checking { busy_spinner(ui); }
                }
                if busy { busy_spinner(ui); }
            });
            if self.prefs.link == "network" {
                let ip = self.prefs.camera_ip.trim();
                if let Some(h) = self.link_ui.net_health.as_ref().filter(|h| h.ip == ip) {
                    let c = match h.grade {
                        NetGrade::Good => tone::ok(ui.visuals()),
                        NetGrade::Weak | NetGrade::ServiceDown => tone::caution(ui.visuals()),
                        NetGrade::Unreachable => tone::bad(ui.visuals()),
                    };
                    ui.add_space(4.0);
                    egui::Frame::new()
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .fill(tone::raised(ui.visuals()))
                        .stroke(egui::Stroke::new(1.0_f32, c.gamma_multiply(0.45)))
                        .show(ui, |ui| {
                            ui.label(RichText::new(&h.summary).color(c).strong());
                            ui.add(egui::Label::new(RichText::new(&h.detail).small().color(tone::weak(ui.visuals()))).wrap());
                        });
                }
            }
            if !self.link_ui.discover_msg.is_empty() {
                ui.add(egui::Label::new(RichText::new(&self.link_ui.discover_msg).small().color(tone::weak(ui.visuals()))).wrap());
            }
            self.discover_detail_ui(ui);
            if !self.link_ui.discovered.is_empty() {
                ui.add_space(4.0);
                let expert_tech = self.expert_tech_details();
                let g = discovered_grid(ui, "discovered", &self.link_ui.discovered, &mut self.prefs.cameras, expert_tech);
                out.changed |= g.renamed;
                out.names_done |= g.name_done;
                out.picked = g.pick;
                let matched = self.link_ui.discovered.iter().any(|d| self.active_matches_discovered(d));
                let color = if matched { tone::ok(ui.visuals()) } else { tone::caution(ui.visuals()) };
                ui.label(RichText::new(self.found_line()).color(color));
            }
            self.discover_text_ui(ui);
        });

        if self.prefs.link == "network" {
            Self::settings_card(ui, "Network address and camera login", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Camera IP address:");
                    if named(ui.add(egui::TextEdit::singleline(&mut self.prefs.camera_ip).hint_text(RichText::new("192.168.1.50").color(tone::weak(ui.visuals()))).desired_width(160.0)), "Camera IP address").changed() {
                        self.prefs.address_typed();
                        self.link_ui.net_health = None;
                        self.link_ui.before_write = None;
                        out.changed = true;
                    }
                    if let Some(h) = self.schema.camera.text.address_hint.as_deref().filter(|h| !h.is_empty()) {
                        ui.label(RichText::new(format!("({h})")).small().color(tone::weak(ui.visuals())));
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let login_hover = self.schema.camera.ui.as_ref()
                        .and_then(|u| u.diagnostics.as_ref())
                        .and_then(|d| d.login_hover.as_deref())
                        .unwrap_or("The user name and password set on the camera");
                    ui.label("Camera login:").on_hover_text(login_hover);
                    named(ui.add(egui::TextEdit::singleline(&mut self.link_ui.net_user).hint_text(RichText::new("user").color(tone::weak(ui.visuals()))).desired_width(110.0)), "Camera user name");
                    named(ui.add(egui::TextEdit::singleline(&mut self.link_ui.net_pass).password(true).hint_text(RichText::new("password").color(tone::weak(ui.visuals()))).desired_width(130.0)), "Camera password");
                    if ui.add_enabled(!self.link_ui.net_user.trim().is_empty() && !self.link_ui.net_pass.is_empty(), egui::Button::new("Save")).clicked() {
                        out.save_creds = true;
                    }
                });
                let link_snap = self.link_fs_snap();
                ui.add(egui::Label::new(RichText::new(&link_snap.creds_note).small().color(tone::weak(ui.visuals()))).wrap())
                    .on_hover_text(format!("Kept in {}", shown_path(&Self::credentials_path())));
            });
        }

        Self::settings_card(ui, "Writing to the camera", |ui| {
            if ui.checkbox(&mut self.prefs.expert_skip_pre_write_read, "Skip pre-write camera read & backup")
                .on_hover_text("Open the Write confirmation immediately (~10 s faster) without downloading a pre-write backup from the camera first. Local checks and flagged-value warnings still run, but no pre-write backup is saved for Put the camera back.")
                .changed()
            {
                out.changed = true;
            }
            if ui.checkbox(&mut self.prefs.expert_skip_post_write_verify, "Skip post-write verification")
                .on_hover_text("Finish as soon as the upload completes instead of waiting for the camera to restart and reading settings back to verify every record.")
                .changed()
            {
                out.changed = true;
            }
            if ui.checkbox(&mut self.prefs.expert_quiet_link, "Quiet camera status")
                .on_hover_text("Show camera read/write progress and results in the bottom status bar instead of opening a blocking popup. Click the bottom camera pill anytime for the full report or Retry controls.")
                .changed()
            {
                out.changed = true;
            }
        });

        self.follow_steps_rule();
        let mut shown = self.link_ui.steps_shown;
        Self::settings_card_folding(ui, "Camera setup checklist", &mut shown, |ui| self.setup_steps_ui(ui));
        self.link_ui.steps_shown = shown;

        let known_title = if self.prefs.cameras.is_empty() {
            "Known cameras".to_string()
        } else {
            format!("Known cameras ({})", self.prefs.cameras.len())
        };
        let mut known_open = self.link_ui.known_shown_settings.unwrap_or(!self.prefs.cameras.is_empty());
        let was_open = known_open;
        Self::settings_card_folding(ui, &known_title, &mut known_open, |ui| {
            if self.prefs.cameras.is_empty() {
                ui.label(RichText::new("None yet — remembered automatically when you pick or connect to a camera.").small().color(tone::weak(ui.visuals())));
                return;
            }
            ui.label(RichText::new("Optional custom names; network logins are saved per MAC address.").small().color(tone::weak(ui.visuals())));
            ui.add_space(4.0);
            // a table with drag-resizable columns, as the found cameras' (which says how the widths are kept)
            let body_lh = ui.fonts_mut(|f| f.row_height(&egui::TextStyle::Body.resolve(ui.style())));
            let row_h = ui.spacing().interact_size.y.max(body_lh + 6.0);
            egui::ScrollArea::horizontal()
                .id_salt("known_cameras_scroll")
                .auto_shrink([false, true])
                .scroll_source(egui::containers::scroll_area::ScrollSource::SCROLL_BAR | egui::containers::scroll_area::ScrollSource::MOUSE_WHEEL)
                .show(ui, |ui| {
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(12.0, 4.0);
                    TableBuilder::new(ui)
                        .id_salt("known_cameras")
                        .striped(true)
                        .resizable(true)
                        .vscroll(false)
                        .column(Column::initial(150.0).clip(true).at_least(80.0))     // Your name (a text field)
                        .column(Column::initial(84.0).clip(true).at_least(TEXT_MIN))  // Model
                        .column(Column::initial(86.0).clip(true).at_least(TEXT_MIN))  // Serial
                        .column(Column::initial(124.0).clip(true).at_least(TEXT_MIN)) // MAC address
                        .column(Column::initial(150.0).clip(true).at_least(TEXT_MIN)) // Last link
                        .column(Column::initial(100.0).clip(true).at_least(TEXT_MIN)) // Last seen
                        .column(Column::initial(56.0).clip(true).at_least(52.0))      // "Forget" (a button)
                        .header(row_h, |mut h| {
                            for name in ["Your name", "Model", "Serial", "MAC address", "Last link", "Last seen", ""] {
                                h.col(|ui| { ui.strong(name); });
                            }
                        })
                        .body(|mut body| {
                            for (i, k) in self.prefs.cameras.iter_mut().enumerate() {
                                body.row(row_h, |mut tr| {
                                    tr.col(|ui| {
                                        let r = name_field(ui, ("known_name", i), &mut k.name, true);
                                        out.changed |= r.changed();
                                        out.names_done |= r.lost_focus();
                                    });
                                    tr.col(|ui| { ui.add(egui::Label::new(k.model.clone()).truncate()); });
                                    tr.col(|ui| { id_cell(ui, &k.serial, LEARNED_ON_CONNECT); });
                                    tr.col(|ui| {
                                        let all = k.all_macs();
                                        let note = if all.len() > 1 {
                                            format!("All MAC addresses seen for this camera: {}", all.join(", "))
                                        } else {
                                            LEARNED_ON_CONNECT.to_string()
                                        };
                                        id_cell(ui, &k.mac, &note);
                                    });
                                    tr.col(|ui| { ui.add(egui::Label::new(k.link_text()).truncate()); });
                                    tr.col(|ui| { ui.add(egui::Label::new(when_words(&k.last_seen)).truncate()); });
                                    tr.col(|ui| {
                                        if ui.small_button("Forget").on_hover_text("Remove this camera from the list, and its user name and password and the trust in it from this computer").clicked() {
                                            out.forget = Some(i);
                                        }
                                    });
                                });
                            }
                        });
                });
            });
        });
        if known_open != was_open {
            self.link_ui.known_shown_settings = Some(known_open);
        }

        let link_snap = self.link_fs_snap();
        if self.have_helper() && (self.expert_tech_details() || self.prefs.probe_path.is_some() || link_snap.has_managed || link_snap.probe_outdated) {
            let helper_title = if link_snap.probe_outdated {
                "Camera link program · ⚠ Update available"
            } else if self.prefs.probe_path.is_some() {
                "Camera link program · ✔ Custom path"
            } else {
                "Camera link program · ✔ Ready"
            };
            let default_open = link_snap.probe_outdated || self.prefs.probe_path.is_some();
            let mut helper_open = self.link_ui.helper_shown.unwrap_or(default_open);
            let was_open = helper_open;
            Self::settings_card_folding(ui, helper_title, &mut helper_open, |ui| {
                let exe = probe_exe_name();
                ui.add(egui::Label::new(
                    RichText::new(format!("Uses {exe} (built locally from Sony's SDK)."))
                        .small()
                        .color(tone::weak(ui.visuals())),
                ).wrap());
                if link_snap.probe_outdated {
                    ui.add(egui::Label::new(
                        RichText::new("⚠ An updated camera link helper is included with this version of Camset Editor. Click 'Set up / Rebuild from SDK…' → 'Rebuild with installed SDK' to update it.")
                            .small()
                            .color(tone::caution(ui.visuals())),
                    ).wrap());
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label("Program:");
                    if ui.button("Set up / Rebuild from SDK…").clicked() {
                        self.open_sdk_setup();
                    }
                    if ui.button("Choose…").clicked() {
                        self.ask_titled(ui.ctx(), DialogKind::ProbePath, None, Some(format!("Choose {exe}")));
                    }
                    if self.prefs.probe_path.is_some() && ui.button("Find it by itself").on_hover_text("Forget the program chosen and look in the app folder, managed setup folder, and kit").clicked() {
                        self.prefs.probe_path = None;
                        self.caches.helper_seen.set(None);
                        *self.caches.link_fs_cache.borrow_mut() = None;
                        out.changed = true;
                    }
                });
                let found = &link_snap.probe_path;
                let helper_str = self.prefs.probe_path.clone().unwrap_or_else(|| found.as_ref().map(|p| format!("(found) {}", p.display())).unwrap_or_else(|| "(not found)".into()));
                ui.add(egui::Label::new(RichText::new(helper_str).monospace().small()).wrap());
            });
            if helper_open != was_open {
                self.link_ui.helper_shown = Some(helper_open);
            }
        }
        out
    }

    /// Act on what the camera cards did this frame, in either window that shows them.
    pub(crate) fn camera_cards_done(&mut self, out: CameraCardsOutcome) {
        if out.save_creds { self.save_credentials(); }
        if let Some(d) = out.picked { self.use_found_camera(&d); }
        if let Some(i) = out.forget { self.forget_camera(i); }
        if out.changed { self.prefs.save(); }
        if out.names_done { self.copy_names_to_credentials(); }
        if out.search { self.start_job(JobKind::Discover, None); }
        if out.check_net { self.start_net_check(self.prefs.camera_ip.clone()); }
    }

    /// Compact device-picker body for Connect to the camera (`Settings > Camera` holds full management cards).
    fn connect_dialog_ui(&mut self, ui: &mut egui::Ui) -> (CameraCardsOutcome, Option<usize>, Option<Discovered>, bool, bool) {
        let mut out = CameraCardsOutcome::default();
        let mut reconnect: Option<usize> = None;
        let mut connect_found: Option<Discovered> = None;
        let mut manual_read = false;
        let mut manage = false;
        let busy = self.link_ui.camera_job.is_some();
        let helper = self.have_helper();
        let link_snap = self.link_fs_snap();
        let v = ui.visuals().clone();

        // Compact header strip: label on left, Scan + Manage… on right.
        ui.horizontal(|ui| {
            ui.label(RichText::new("Cameras").small().strong().color(tone::weak(&v)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Manage…")
                    .on_hover_text("Rename, inspect serial/MAC, or forget saved cameras in Settings > Camera")
                    .clicked()
                {
                    manage = true;
                }
                let scanning = self.link_ui.camera_job.as_ref().is_some_and(|j| j.kind == JobKind::Discover);
                let scan_lbl = if scanning { "🔍 Scanning…" } else { "🔍 Scan" };
                if ui.add_enabled(!busy && helper, egui::Button::new(scan_lbl).small())
                    .on_disabled_hover_text(if busy { "Camera link is busy…" } else { "Needs the camera link program" })
                    .on_hover_text(search_tip())
                    .clicked()
                {
                    out.search = true;
                }
                if busy { busy_spinner(ui); }
            });
        });

        if let Some(job) = &self.link_ui.camera_job {
            let (title, line, _) = job.progress();
            ui.add_space(3.0);
            egui::Frame::new()
                .fill(tone::raised(&v))
                .corner_radius(2.0)
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        busy_spinner(ui);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(title).small().strong());
                            if !line.is_empty() {
                                ui.add(egui::Label::new(RichText::new(line).small().color(tone::weak(&v))).wrap());
                            }
                        });
                    });
                });
        }

        // Show helper banner only when missing or outdated.
        if !helper {
            ui.add_space(4.0);
            Self::settings_card(ui, "Camera link setup needed", |ui| self.helper_howto_ui(ui));
        } else if link_snap.probe_outdated {
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(tone::raised(&v))
                .stroke(egui::Stroke::new(1.0_f32, tone::caution(&v).gamma_multiply(0.45)))
                .corner_radius(2.0)
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("⚠ Helper update available.").small().color(tone::caution(&v)));
                        if ui.small_button("Rebuild…").clicked() {
                            self.open_sdk_setup();
                        }
                    });
                });
        }

        // Build unified device list (known cameras + unmatched newly discovered cameras).
        struct KnownRow {
            index: usize,
            title: String,
            link_txt: String,
            last_seen: String,
            found_hit: bool,
            grade: Option<NetGrade>,
            health_tip: String,
            health_err: Option<String>,
            checking_this: bool,
        }
        let checking_ip = self.link_ui.net_check.as_ref().map(|j| j.ip.clone());
        let known_rows: Vec<KnownRow> = self.prefs.cameras.iter().enumerate().map(|(i, k)| {
            let model = self.defs.model_words(&k.model);
            let title = camera_words(&k.name, Some(&model))
                .or_else(|| {
                    let fallback = k.label();
                    (!fallback.is_empty()).then(|| fallback.to_string())
                })
                .unwrap_or_else(|| "Camera".to_string());
            let ip = k.ip.trim();
            let found_hit = self.link_ui.discovered.iter().any(|d| known_index(&self.prefs.cameras, d) == Some(i));
            let checking_this = !ip.is_empty() && checking_ip.as_deref() == Some(ip);
            let health = (!ip.is_empty())
                .then(|| self.link_ui.net_health.as_ref().filter(|h| h.ip == ip))
                .flatten();
            let grade = health.map(|h| h.grade);
            let health_tip = health
                .map(|h| if h.detail.is_empty() { h.summary.clone() } else { format!("{}\n{}", h.summary, h.detail) })
                .unwrap_or_default();
            let health_err = health.and_then(|h| match h.grade {
                NetGrade::Weak | NetGrade::ServiceDown | NetGrade::Unreachable => Some(h.summary.clone()),
                NetGrade::Good => None,
            });
            let link_txt = if k.link == "network" && !ip.is_empty() {
                format!("LAN · {ip}")
            } else if k.link == "usb" {
                "USB".to_string()
            } else {
                k.link_text()
            };
            KnownRow { index: i, title, link_txt, last_seen: when_words(&k.last_seen), found_hit, grade, health_tip, health_err, checking_this }
        }).collect();

        let new_found: Vec<Discovered> = self.link_ui.discovered.iter()
            .filter(|d| known_index(&self.prefs.cameras, d).is_none())
            .cloned()
            .collect();

        ui.add_space(3.0);
        egui::Frame::new()
            .fill(tone::boxed(&v))
            .stroke(v.widgets.noninteractive.bg_stroke)
            .corner_radius(2.0)
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                if known_rows.is_empty() && new_found.is_empty() {
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(RichText::new("No saved cameras yet. Click Scan or open manual connection below.").small().color(tone::weak(&v))).wrap());
                    ui.add_space(4.0);
                } else {
                    let row_w = ui.available_width();
                    let text_max_w = (row_w - 84.0).max(140.0);
                    let mut first = true;
                    for row in known_rows {
                        if !first { ui.separator(); }
                        first = false;
                        let (dot_txt, dot_col) = if row.found_hit {
                            ("●", tone::ok(&v))
                        } else if let Some(g) = row.grade {
                            match g {
                                NetGrade::Good => ("●", tone::ok(&v)),
                                NetGrade::Weak | NetGrade::ServiceDown => ("●", tone::caution(&v)),
                                NetGrade::Unreachable => ("●", tone::weak(&v)),
                            }
                        } else {
                            ("○", tone::weak(&v))
                        };
                        let status_tip = if !row.health_tip.is_empty() {
                            row.health_tip.clone()
                        } else if row.found_hit {
                            "Found on this computer and ready to connect.".to_string()
                        } else if !row.last_seen.is_empty() {
                            format!("Last seen: {}", row.last_seen)
                        } else {
                            "Double-click row or click Connect to read settings.".to_string()
                        };
                        let mut info_rect = egui::Rect::NOTHING;
                        let mut btn_rect = egui::Rect::NOTHING;
                        ui.horizontal(|ui| {
                            let info_resp = ui.vertical(|ui| {
                                ui.set_max_width(text_max_w);
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.horizontal(|ui| {
                                    ui.set_max_width(text_max_w);
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    if row.checking_this {
                                        busy_spinner(ui);
                                    } else {
                                        ui.label(RichText::new(dot_txt).small().color(dot_col)).on_hover_text(&status_tip);
                                    }
                                    ui.add(egui::Label::new(RichText::new(&row.title).strong()).truncate()).on_hover_text(&status_tip);
                                    if !row.link_txt.is_empty() {
                                        ui.add(egui::Label::new(RichText::new(&row.link_txt).small().color(tone::weak(&v))).truncate()).on_hover_text(&status_tip);
                                    }
                                });
                                if let Some(err) = row.health_err.as_deref() {
                                    ui.add(egui::Label::new(RichText::new(err).small().color(tone::caution(&v))).wrap()).on_hover_text(&status_tip);
                                }
                            });
                            info_rect = info_resp.response.rect;
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let btn = ui.add_enabled(!busy && helper, egui::Button::new("Connect").small())
                                    .on_disabled_hover_text(if busy { "Camera link is busy…" } else { "Needs the camera link program" })
                                    .on_hover_text("Switch to this camera and read its live settings");
                                btn_rect = btn.rect;
                                if btn.clicked() {
                                    reconnect = Some(row.index);
                                }
                            });
                        });
                        if !busy && helper {
                            let mut dbl_rect = info_rect;
                            if btn_rect.width() > 0.0 {
                                dbl_rect.max.x = dbl_rect.max.x.min(btn_rect.min.x - 4.0);
                            }
                            if dbl_rect.width() > 8.0 && dbl_rect.height() > 4.0 {
                                let hovered = ui.rect_contains_pointer(dbl_rect);
                                if hovered {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    if ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary)) {
                                        reconnect = Some(row.index);
                                    }
                                }
                            }
                        }
                    }
                    for d in new_found {
                        if !first { ui.separator(); }
                        first = false;
                        let (link_lbl, _) = d.link_lines();
                        let title = if d.model.trim().is_empty() { "Found camera".to_string() } else { d.model.trim().to_string() };
                        let hover = d.link_hover();
                        let mut info_rect = egui::Rect::NOTHING;
                        let mut btn_rect = egui::Rect::NOTHING;
                        ui.horizontal(|ui| {
                            let info_resp = ui.horizontal(|ui| {
                                ui.set_max_width(text_max_w);
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui.label(RichText::new("●").small().color(tone::ok(&v))).on_hover_text(&hover);
                                ui.add(egui::Label::new(RichText::new(&title).strong()).truncate()).on_hover_text(&hover);
                                ui.add(egui::Label::new(RichText::new(&link_lbl).small().color(tone::weak(&v))).truncate()).on_hover_text(&hover);
                            });
                            info_rect = info_resp.response.rect;
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let btn = ui.add_enabled(!busy && helper, egui::Button::new("Connect").small())
                                    .on_disabled_hover_text(if busy { "Camera link is busy…" } else { "Needs the camera link program" })
                                    .on_hover_text("Save this camera and read its live settings");
                                btn_rect = btn.rect;
                                if btn.clicked() {
                                    connect_found = Some(d.clone());
                                }
                            });
                        });
                        if !busy && helper {
                            let mut dbl_rect = info_rect;
                            if btn_rect.width() > 0.0 {
                                dbl_rect.max.x = dbl_rect.max.x.min(btn_rect.min.x - 4.0);
                            }
                            if dbl_rect.width() > 8.0 && dbl_rect.height() > 4.0 {
                                let hovered = ui.rect_contains_pointer(dbl_rect);
                                if hovered {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    if ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary)) {
                                        connect_found = Some(d);
                                    }
                                }
                            }
                        }
                    }
                }
            });

        if !self.link_ui.discover_msg.is_empty() && self.link_ui.discovered.is_empty() {
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(&self.link_ui.discover_msg).small().color(tone::weak(&v))).wrap());
        }
        self.discover_detail_ui(ui);
        self.discover_text_ui(ui);

        // Progressive disclosure: manual USB/Network setup collapses cleanly for returning owners.
        let default_manual = self.prefs.cameras.is_empty() && self.link_ui.discovered.is_empty();
        let mut manual_open = self.link_ui.connect_manual_open.unwrap_or(default_manual);
        let manual_was = manual_open;
        let default_tips = self.prefs.cameras.is_empty() && self.link_ui.discovered.is_empty();
        let mut tips_open = self.link_ui.connect_tips_open.unwrap_or(default_tips);
        let tips_was = tips_open;

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let m_lbl = if manual_open { "▾ Other / manual connection" } else { "▸ Other / manual connection…" };
            if ui.add(egui::Button::new(RichText::new(m_lbl).small().color(tone::weak(&v))).frame(false)).clicked() {
                manual_open = !manual_open;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let t_lbl = if tips_open { "▾ Setup tips" } else { "? Setup tips" };
                if ui.add(egui::Button::new(RichText::new(t_lbl).small().color(tone::weak(&v))).frame(false)).clicked() {
                    tips_open = !tips_open;
                }
            });
        });

        if manual_open {
            ui.add_space(2.0);
            egui::Frame::new()
                .fill(tone::boxed(&v))
                .stroke(v.widgets.noninteractive.bg_stroke)
                .corner_radius(2.0)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let mut net = self.prefs.link == "network";
                        let was = net;
                        if ui.selectable_label(!net, "USB").clicked() { net = false; out.changed = true; }
                        if ui.selectable_label(net, "Network").clicked() { net = true; out.changed = true; }
                        if net != was {
                            self.link_ui.connect_checks.clear();
                            self.link_ui.net_health = None;
                            self.link_ui.before_write = None;
                            self.link_ui.login_edit_open = false;
                        }
                        self.prefs.link = if net { "network".into() } else { "usb".into() };
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add_enabled(!busy && helper, egui::Button::new("Connect and read from camera").small())
                                .on_disabled_hover_text("Needs the camera link program")
                                .clicked()
                            {
                                manual_read = true;
                            }
                        });
                    });
                    if self.prefs.link == "network" {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("IP:").small().color(tone::weak(&v)));
                            if named(ui.add(egui::TextEdit::singleline(&mut self.prefs.camera_ip)
                                .hint_text(RichText::new("192.168.1.50").color(tone::weak(&v)))
                                .desired_width(130.0)), "Camera IP address").changed()
                            {
                                self.prefs.address_typed();
                                self.link_ui.net_health = None;
                                self.link_ui.before_write = None;
                                out.changed = true;
                            }
                            let ip_empty = self.prefs.camera_ip.trim().is_empty();
                            let checking = self.link_ui.net_check.is_some();
                            let check_lbl = if checking { "Checking…" } else { "Check" };
                            if ui.add_enabled(!checking && !ip_empty, egui::Button::new(check_lbl).small())
                                .on_disabled_hover_text(if ip_empty { "Enter the camera IP address first" } else { "Checking Wi-Fi / LAN link…" })
                                .on_hover_text("Check latency, packet loss, and whether the remote control port answers")
                                .clicked()
                            {
                                out.check_net = true;
                            }
                            if checking {
                                busy_spinner(ui);
                            } else if let Some(h) = self.link_ui.net_health.as_ref().filter(|h| h.ip == self.prefs.camera_ip.trim()) {
                                let (txt, col) = match h.grade {
                                    NetGrade::Good => ("● Ready", tone::ok(&v)),
                                    NetGrade::Weak => ("● Weak", tone::caution(&v)),
                                    NetGrade::ServiceDown => ("● Service off", tone::caution(&v)),
                                    NetGrade::Unreachable => ("● Offline", tone::bad(&v)),
                                };
                                let tip = if h.detail.is_empty() { h.summary.clone() } else { format!("{}\n{}", h.summary, h.detail) };
                                ui.label(RichText::new(txt).small().color(col)).on_hover_text(tip);
                            }
                        });
                        ui.add_space(3.0);
                        if link_snap.login_saved && !self.link_ui.login_edit_open {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Login:").small().color(tone::weak(&v)));
                                ui.label(RichText::new("✔ Saved").small().color(tone::ok(&v)))
                                    .on_hover_text(format!("{}\nKept in {}", link_snap.creds_note, shown_path(&Self::credentials_path())));
                                if ui.small_button("Edit").clicked() {
                                    self.link_ui.login_edit_open = true;
                                }
                            });
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                let login_hover = self.schema.camera.ui.as_ref()
                                    .and_then(|u| u.diagnostics.as_ref())
                                    .and_then(|d| d.login_hover.as_deref())
                                    .unwrap_or("The user name and password set on the camera");
                                ui.label(RichText::new("Login:").small().color(tone::weak(&v)))
                                    .on_hover_text(login_hover);
                                named(ui.add(egui::TextEdit::singleline(&mut self.link_ui.net_user).hint_text(RichText::new("user").color(tone::weak(&v))).desired_width(88.0)), "Camera user name");
                                named(ui.add(egui::TextEdit::singleline(&mut self.link_ui.net_pass).password(true).hint_text(RichText::new("password").color(tone::weak(&v))).desired_width(104.0)), "Camera password");
                                if ui.add_enabled(!self.link_ui.net_user.trim().is_empty() && !self.link_ui.net_pass.is_empty(), egui::Button::new("Save").small()).clicked() {
                                    out.save_creds = true;
                                    self.link_ui.login_edit_open = false;
                                }
                                if link_snap.login_saved && ui.small_button("Cancel").clicked() {
                                    self.link_ui.login_edit_open = false;
                                    camset_editor::ftpset::wipe_string(&mut self.link_ui.net_pass);
                                }
                            });
                        }
                    }
                });
        }

        if tips_open {
            self.follow_steps_rule();
            let (steps, note) = self.setup_steps();
            ui.add_space(2.0);
            for step in &steps {
                ui.add(egui::Label::new(RichText::new(format!("• {step}")).small().color(tone::weak(&v))).wrap());
            }
            if let Some(n) = note.filter(|n| !n.is_empty()) {
                ui.add(egui::Label::new(RichText::new(n).small().color(tone::weak(&v))).wrap());
            }
        }

        if manual_open != manual_was {
            self.link_ui.connect_manual_open = Some(manual_open);
        }
        if tips_open != tips_was {
            self.link_ui.connect_tips_open = Some(tips_open);
        }

        (out, reconnect, connect_found, manual_read, manage)
    }

    /// Connect to the camera: compact device-picker dialog.
    pub(crate) fn connect_window(&mut self, ctx: &egui::Context) {
        if !self.link_ui.show_connect {
            self.link_ui.connect_was_open = false;
            self.link_ui.login_edit_open = false;
            self.link_ui.connect_manual_open = None;
            self.link_ui.connect_tips_open = None;
            return;
        }
        if !self.link_ui.connect_was_open {
            self.link_ui.connect_was_open = true;
            self.maybe_probe_known_network();
        }
        let mut open = true;
        let mut read = false;
        let mut cards = CameraCardsOutcome::default();
        let mut reconnect = None;
        let mut connect_found = None;
        let mut manage = false;
        let screen = ctx.content_rect();
        let avail = screen.shrink(12.0);
        let max_w = (avail.width() - 16.0).max(320.0);
        let max_h = (avail.height() - 44.0).max(200.0);
        let min_w = 360.0_f32.min(max_w);
        let default_w = 430.0_f32.clamp(min_w, max_w);
        let (pos, init_w) = match self.prefs.sub_windows.get("connect_picker").copied() {
            Some([sx, sy, sw, _]) if sx.is_finite() && sy.is_finite() && sw.is_finite() && sw >= 300.0 => {
                let cw = sw.clamp(min_w, max_w);
                let cx = sx.clamp(avail.left(), (avail.right() - cw).max(avail.left()));
                let cy = sy.clamp(avail.top(), (avail.bottom() - 220.0).max(avail.top()));
                (egui::pos2(cx, cy), cw)
            }
            _ => (Self::centered_window_pos(ctx, default_w, 240.0), default_w),
        };
        let mut inner_w: Option<f32> = None;
        let resp = egui::Window::new("Connect to the camera")
            .id(egui::Id::unique("Connect to the camera"))
            .open(&mut open)
            .resizable([true, false])
            .default_pos(pos)
            .default_size([init_w, max_h])
            .min_width(min_w)
            .max_width(max_w)
            .max_height(max_h)
            .constrain_to(screen)
            .show(ctx, |ui| {
                modal_window_scope(ui, "connect", None, |ui| {
                    inner_w = Some(ui.available_width());
                    egui::ScrollArea::vertical()
                        .max_height((max_h - 16.0).max(180.0))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            (cards, reconnect, connect_found, read, manage) = self.connect_dialog_ui(ui);
                        });
                });
            });
        if let Some(inner) = resp.as_ref().filter(|r| r.inner.is_some()) {
            let r = inner.response.rect;
            let w_save = inner_w.unwrap_or(r.width()).clamp(min_w, max_w);
            if r.is_finite() && w_save >= 200.0 && r.height() >= 80.0 {
                let rect = [r.min.x.round(), r.min.y.round(), w_save.round(), r.height().round()];
                if self.prefs.sub_windows.get("connect_picker").copied() != Some(rect) {
                    self.prefs.sub_windows.insert("connect_picker".to_string(), rect);
                    self.window_changed = Some(std::time::Instant::now());
                }
            }
        }
        self.camera_cards_done(cards);
        let close_reset = |app: &mut Self| {
            app.link_ui.show_connect = false;
            app.link_ui.connect_was_open = false;
            app.link_ui.login_edit_open = false;
            app.link_ui.connect_manual_open = None;
            app.link_ui.connect_tips_open = None;
        };
        if manage {
            close_reset(self);
            self.show_settings = true;
            self.settings_tab = SettingsTab::Camera;
        } else if let Some(i) = reconnect {
            if self.use_known_camera(i) {
                close_reset(self);
                if self.doc.is_some() {
                    self.link_ui.connect_read_ask = true;
                } else {
                    self.start_camera_job(None);
                }
            }
        } else if let Some(d) = connect_found {
            self.use_found_camera(&d);
            close_reset(self);
            if self.doc.is_some() {
                self.link_ui.connect_read_ask = true;
            } else {
                self.start_camera_job(None);
            }
        } else if read {
            close_reset(self);
            if self.doc.is_some() {
                self.link_ui.connect_read_ask = true;
            } else {
                self.start_camera_job(None);
            }
        } else if !open {
            clear_modal_open_marker(ctx, "connect");
            close_reset(self);
            camset_editor::ftpset::wipe_string(&mut self.link_ui.net_pass);
        }
    }

    /// Confirmation shown when choosing a camera in Connect while File A is already open,
    /// so a clean backup opened for writing is never silently replaced by a camera read.
    pub(crate) fn connect_read_window(&mut self, ctx: &egui::Context) {
        if !self.link_ui.connect_read_ask { return; }
        let Some(name) = self.doc.as_ref().map(|_| self.display_name_for(Src::A)) else {
            self.link_ui.connect_read_ask = false;
            return;
        };
        let mut choice: Option<u8> = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)).then_some(0);
        let cam_label = self.prefs.current_camera()
            .and_then(|i| camera_words(&self.prefs.cameras[i].name, Some(&self.defs.model_words(&self.prefs.cameras[i].model))))
            .unwrap_or_else(|| "the selected camera".to_string());
        let actions_spec = [
            (1u8, "Select camera only", format!("Keep File A open so you can inspect it or write it to {cam_label}.")),
            (2u8, "Compare with camera", format!("Read {cam_label} into File B and open Compare side by side.")),
            (3u8, "Read camera into File A", format!("Replace File A with {cam_label}'s current live settings.")),
        ];
        let card_ids: [egui::Id; 3] = [
            egui::Id::unique("connect_read_card_1"),
            egui::Id::unique("connect_read_card_2"),
            egui::Id::unique("connect_read_card_3"),
        ];
        let cancel_key = egui::Id::unique("connect_read_cancel_widget");
        let sel_key = egui::Id::unique("connect_read_sel_idx");
        let cancel_id = ctx.data(|d| d.get_temp::<egui::Id>(cancel_key)).unwrap_or(cancel_key);
        const LOCK_ARROWS_ESC: egui::EventFilter = egui::EventFilter {
            tab: false,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: true,
        };
        let (up, down) = ctx.input_mut(|i| {
            let u = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
            let d = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
            (u, d)
        });
        let mut sel_idx = ctx.data(|d| d.get_temp::<usize>(sel_key)).unwrap_or(0).min(3);
        if up || down {
            sel_idx = if down { (sel_idx + 1).min(3) } else { sel_idx.saturating_sub(1) };
            ctx.data_mut(|d| d.insert_temp(sel_key, sel_idx));
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
            ctx.request_repaint();
        }
        egui::Window::new("File already open")
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                modal_window_scope(ui, "connect_read_ask", Some(card_ids[0]), |ui| {
                    let tab_pressed = ui.input(|i| i.key_pressed(egui::Key::Tab));
                    if !up && !down && !tab_pressed && !ui.is_sizing_pass() {
                        let stops = [card_ids[0], card_ids[1], card_ids[2], cancel_id];
                        if let Some(pos) = ui.memory(|m| m.focused()).and_then(|f| stops.iter().position(|id| *id == f)) {
                            if pos != sel_idx {
                                sel_idx = pos;
                                ui.ctx().data_mut(|d| d.insert_temp(sel_key, sel_idx));
                            }
                        }
                    }
                    ui.set_min_width(440.0);
                    ui.add(egui::Label::new(RichText::new(format!("{name} is open as File A.")).strong()).wrap());
                    ui.add(egui::Label::new(RichText::new(format!("Choose how to proceed with {cam_label}:")).color(tone::weak(ui.visuals()))).wrap());
                    ui.add_space(10.0);
                    let v = ui.visuals().clone();
                    for (idx, (code, title, desc)) in actions_spec.iter().enumerate() {
                        let id = card_ids[idx];
                        let w = ui.available_width().max(260.0);
                        let is_foc = sel_idx == idx;
                        let bg = if is_foc { tone::raised(&v) } else { tone::boxed(&v) };
                        let frame_resp = egui::Frame::new()
                            .fill(bg)
                            .stroke(v.widgets.noninteractive.bg_stroke)
                            .corner_radius(4.0)
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_min_width(w - 26.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(RichText::new(*title).strong());
                                    ui.add(egui::Label::new(RichText::new(desc.as_str()).small().color(tone::weak(&v))).wrap());
                                });
                            });
                        let resp = ui.interact(frame_resp.response.rect, id, egui::Sense::click().union(egui::Sense::focusable_noninteractive()))
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let resp = named(resp, &format!("{title}: {desc}"));
                        if resp.hovered() && !is_foc {
                            ui.painter().rect_stroke(frame_resp.response.rect, 4.0, v.widgets.hovered.bg_stroke, egui::StrokeKind::Inside);
                        }
                        if is_foc {
                            crate::window::widgets::paint_focus_ring_rect(ui, frame_resp.response.rect);
                        }
                        let kbd_act = is_foc && ui.input_mut(|i| {
                            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                                || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                        });
                        if resp.clicked() || kbd_act {
                            choice = Some(*code);
                        }
                        if idx + 1 < actions_spec.len() {
                            ui.add_space(6.0);
                        }
                    }
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    let mut cancel_btn_id = cancel_id;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let cancel_btn = ui.add(egui::Button::new("Cancel").min_size(egui::vec2(84.0, 26.0)));
                        cancel_btn_id = cancel_btn.id;
                        ui.ctx().data_mut(|d| d.insert_temp(cancel_key, cancel_btn.id));
                        let cancel_foc = sel_idx == 3;
                        if cancel_foc {
                            crate::window::widgets::paint_focus_ring(ui, &cancel_btn);
                        }
                        let cancel_kbd = cancel_foc && ui.input_mut(|i| {
                            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                                || i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                        });
                        if cancel_btn.clicked() || cancel_kbd {
                            choice = Some(0);
                        }
                    });
                    if !up && !down && !ui.is_sizing_pass() {
                        let stops = [card_ids[0], card_ids[1], card_ids[2], cancel_btn_id];
                        if tab_pressed {
                            if let Some(pos) = ui.memory(|m| m.focused()).and_then(|f| stops.iter().position(|id| *id == f)) {
                                sel_idx = pos;
                                ui.ctx().data_mut(|d| d.insert_temp(sel_key, sel_idx));
                            }
                            ui.ctx().request_repaint();
                        } else {
                            let target_id = stops[sel_idx];
                            ui.memory_mut(|m| {
                                if !m.has_focus(target_id) {
                                    m.request_focus(target_id);
                                }
                                m.set_focus_lock_filter(target_id, LOCK_ARROWS_ESC);
                            });
                        }
                    }
                });
            });
        if let Some(c) = choice {
            ctx.data_mut(|d| d.remove_temp::<usize>(sel_key));
            clear_modal_open_marker(ctx, "connect_read_ask");
            self.link_ui.connect_read_ask = false;
            match c {
                1 => {
                    self.status = format!("Selected {cam_label}; kept {name} open.");
                }
                2 => {
                    self.read_camera_into_b();
                    self.mode = Mode::Compare;
                }
                3 => {
                    self.start_camera_job(None);
                }
                _ => {}
            }
        }
    }
}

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
    let (body_lh, small_lh, button_lh) = ui.fonts(|f| (
        f.row_height(&egui::TextStyle::Body.resolve(ui.style())),
        f.row_height(&egui::TextStyle::Small.resolve(ui.style())),
        f.row_height(&egui::TextStyle::Button.resolve(ui.style())),
    ));
    let stroke_pad = (ui.visuals().widgets.hovered.expansion + ui.visuals().widgets.hovered.bg_stroke.width).max(2.0);
    let btn_h = button_lh + 2.0 * ui.spacing().button_padding.y + 2.0 * stroke_pad;
    let head_h = ui.spacing().interact_size.y.max(body_lh + 4.0);
    let row_h = ui.spacing().interact_size.y.max(btn_h);
    egui::ScrollArea::horizontal().id_salt((id, "scroll")).auto_shrink([false, true]).drag_to_scroll(false).show(ui, |ui| {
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
        let creds_note = if link == "network" { self.credentials_note() } else { String::new() };
        let has_managed = self.has_managed_probe();
        let probe_path = self.probe_path();
        let probe_outdated = !cfg!(test) && probe_pref.is_none() && has_managed && managed_probe_outdated(&camset_editor::schema::config_dir());
        let snap = LinkFsCache {
            checked_at: std::time::Instant::now(),
            link,
            probe_pref,
            macs,
            creds_note,
            has_managed,
            probe_path,
            probe_outdated,
        };
        *self.caches.link_fs_cache.borrow_mut() = Some(snap.clone());
        snap
    }

    /// What the camera link program is and how to get it, with an in-app SDK setup button, a link to Sony's SDK
    /// page, and a button to choose an existing program (the camera cards, when it is not found).
    fn helper_howto_ui(&mut self, ui: &mut egui::Ui) {
        let exe = probe_exe_name();
        let built = probe_built_hint();
        ui.add(egui::Label::new(format!(
            "Reading from and writing to the camera go through the camera link program ({exe}). Standalone installs do not include it or Sony's Camera Remote SDK because Sony's agreement forbids redistributing the SDK."
        )).wrap());
        ui.add_space(2.0);
        ui.add(egui::Label::new(
            "Download Sony's free SDK zip from the page below, then build camset_probe directly inside Camset Editor (no repository clone needed), or point to an existing build."
        ).wrap());
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new("Without it, everything else works: copy settings files from the camera's card, edit them, and copy them back.").color(tone::weak(ui.visuals()))).wrap());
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
        } else {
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
            (true, _, _) => ["If a USB cable joins the camera to a computer, unplug it first.",
                "Connect the camera to the same network as this computer (wired LAN or Wi-Fi).",
                "Turn on the camera's network remote control.",
                "If the camera asks for access authentication, set a user name and password on it and enter the same pair once in the desktop app's Connect to the camera.",
                "Leave the camera on the shooting screen."].map(String::from).to_vec(),
            (false, _, _) => ["Put the camera in PC Remote mode.", "Put a memory card in the camera.",
                "Connect the cable and quit any other program that may hold the camera.",
                "Leave the camera on the shooting screen."].map(String::from).to_vec(),
        };
        let note = if net { txt.connect_network_note.clone() } else { None };
        (steps, note)
    }

    /// The camera cards, the same in Settings > Camera and in Connect to the camera: the link and the search, the
    /// setup steps (folded once a camera is known, open again after a search that finds nothing), the known cameras,
    /// the network address and login (network only) and the camera link helper. The window that shows them acts on
    /// what they did with `camera_cards_done`.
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
                        .corner_radius(4.0)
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

        self.follow_steps_rule();
        let mut shown = self.link_ui.steps_shown;
        Self::settings_card_folding(ui, "Set the camera up like this", &mut shown, |ui| self.setup_steps_ui(ui));
        self.link_ui.steps_shown = shown;

        Self::settings_card(ui, "Known cameras", |ui| {
            if self.prefs.cameras.is_empty() {
                ui.label(RichText::new("None yet. The editor remembers a camera when you pick it after a search, or when it connects to it.").small().color(tone::weak(ui.visuals())));
                return;
            }
            ui.label(RichText::new("Give each camera a name of your own. Each camera's user name and password are kept separately, under its MAC address.").small().color(tone::weak(ui.visuals())));
            ui.add_space(4.0);
            // a table with drag-resizable columns, as the found cameras' (which says how the widths are kept)
            let body_lh = ui.fonts(|f| f.row_height(&egui::TextStyle::Body.resolve(ui.style())));
            let row_h = ui.spacing().interact_size.y.max(body_lh + 6.0);
            egui::ScrollArea::horizontal().id_salt("known_cameras_scroll").auto_shrink([false, true]).drag_to_scroll(false).show(ui, |ui| {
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
                    ui.label("Camera login:").on_hover_text("The user name and password set on the camera (Access Authen. Settings)");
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

        let link_snap = self.link_fs_snap();
        if self.expert_tech_details() || self.prefs.probe_path.is_some() || link_snap.has_managed {
            Self::settings_card(ui, "Camera link program", |ui| {
                let exe = probe_exe_name();
                let built = probe_built_hint();
                ui.add(egui::Label::new(
                    RichText::new(format!(
                        "Reading and writing go through {exe} (built in-app from Sony's SDK or pointed at {built}, kept beside Sony's SDK libraries)."
                    ))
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

    /// Connect to the camera: the camera cards, the same as in Settings > Camera, and a button that connects and
    /// reads.
    pub(crate) fn connect_window(&mut self, ctx: &egui::Context) {
        if !self.link_ui.show_connect { return; }
        let mut open = true;
        let mut read = false;
        let mut cards = CameraCardsOutcome::default();
        let busy = self.link_ui.camera_job.is_some();
        egui::Window::new("Connect to the camera").open(&mut open).resizable(true).default_width(860.0).min_width(660.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(520.0).auto_shrink([false, true]).show(ui, |ui| {
                cards = self.camera_cards(ui);
            });
            ui.separator();
            ui.horizontal(|ui| {
                let helper = self.have_helper();
                if ui.add_enabled(!busy && helper, egui::Button::new("Connect and read from camera"))
                    .on_disabled_hover_text("Needs the camera link program: see the first card").clicked() { read = true; }
                ui.label(RichText::new("A Camera link window then reports what happened.").small().color(tone::weak(ui.visuals())));
            });
        });
        self.camera_cards_done(cards);
        if read { self.link_ui.show_connect = false; self.start_camera_job(None); }
        if !open {
            self.link_ui.show_connect = false;
            camset_editor::ftpset::wipe_string(&mut self.link_ui.net_pass);
        }
    }
}

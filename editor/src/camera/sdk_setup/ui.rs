use super::*;

impl App {
    /// Open the in-app Sony SDK setup window and trigger an initial build-tools check if needed.
    pub(crate) fn open_sdk_setup(&mut self) {
        self.link_ui.show_sdk_setup = true;
        self.link_ui.sdk_setup.fs_cache = None;
        if self.link_ui.sdk_setup.tools.is_none() && self.link_ui.sdk_setup.checking_tools.is_none() {
            self.start_sdk_tool_check();
        }
    }

    pub(crate) fn start_sdk_tool_check(&mut self) {
        if self.link_ui.sdk_setup.checking_tools.is_some() {
            return;
        }
        let slot: Arc<Mutex<Option<SdkToolStatus>>> = Arc::new(Mutex::new(None));
        let out = slot.clone();
        let wake_ctx = self.egui_ctx.clone();
        self.link_ui.sdk_setup.checking_tools = Some(slot);
        std::thread::spawn(move || {
            let status = check_build_tools();
            if let Ok(mut g) = out.lock() {
                *g = Some(status);
            }
            if let Some(ctx) = wake_ctx {
                ctx.request_repaint();
            }
        });
    }

    pub(crate) fn start_sdk_build(&mut self, source: SdkSource) {
        if self.link_ui.sdk_setup.building.is_some() {
            return;
        }
        self.link_ui.sdk_setup.last_outcome = None;
        self.link_ui.sdk_setup.last_log.clear();
        self.link_ui.sdk_setup.live_log_cache = (0, String::new());
        self.link_ui.sdk_setup.fs_cache = None;
        let prog = Arc::new(Mutex::new(SdkBuildProgress {
            stage: "Starting setup…".into(),
            log: String::new(),
            started: Instant::now(),
            cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            done: None,
        }));
        let worker = prog.clone();
        let config_dir = camset_editor::schema::config_dir();
        let wake_ctx = self.egui_ctx.clone();
        self.link_ui.sdk_setup.building = Some(prog);
        std::thread::spawn(move || {
            let outcome = run_sdk_build_sync(&config_dir, source, &worker);
            if let Ok(mut p) = worker.lock() {
                p.done = Some(outcome);
            }
            if let Some(ctx) = wake_ctx {
                ctx.request_repaint();
            }
        });
    }

    pub(crate) fn poll_sdk_setup(&mut self) {
        if let Some(slot) = &self.link_ui.sdk_setup.checking_tools {
            if let Some(res) = slot.lock().ok().and_then(|mut g| g.take()) {
                self.link_ui.sdk_setup.tools = Some(res);
                self.link_ui.sdk_setup.checking_tools = None;
            }
        }
        if let Some(prog) = &self.link_ui.sdk_setup.building {
            let finished = prog.lock().ok().and_then(|mut p| {
                p.done.take().map(|out| (out, std::mem::take(&mut p.log)))
            });
            if let Some((outcome, log)) = finished {
                self.link_ui.sdk_setup.building = None;
                self.link_ui.sdk_setup.last_log = log;
                self.link_ui.sdk_setup.live_log_cache = (0, String::new());
                self.link_ui.sdk_setup.fs_cache = None;
                *self.caches.link_fs_cache.borrow_mut() = None;
                if let SdkBuildOutcome::Ok { ref probe_path, .. } = outcome {
                    self.caches.helper_seen.set(None);
                    let mut save = false;
                    if self.prefs.probe_path.as_ref().is_some_and(|p| !Path::new(p).is_file()) {
                        self.prefs.probe_path = None;
                        save = true;
                    }
                    if self.probe_path().as_ref() != Some(probe_path) {
                        self.prefs.probe_path = Some(probe_path.display().to_string());
                        save = true;
                    }
                    if save {
                        self.prefs.save();
                    }
                    self.status = format!("Camera link ready: {}", shown_path(probe_path));
                }
                self.link_ui.sdk_setup.last_outcome = Some(outcome);
            }
        }
    }

    /// Floating window walking standalone users through verifying tools, supplying Sony's SDK zip, and building `camset_probe`.
    pub(crate) fn sdk_setup_window(&mut self, ctx: &egui::Context) {
        if !self.link_ui.show_sdk_setup {
            clear_modal_open_marker(ctx, "sdk_setup");
            return;
        }
        let mut shown = true;
        let mut recheck = false;
        let mut pick_zip = false;
        let mut pick_folder = false;
        let mut rebuild_existing = false;
        let mut copy_text: Option<String> = None;
        let mut cancel_build = false;
        let mut done_connect = false;

        let want_os = host_sdk_os().unwrap_or("OS");
        let building_snap = self.link_ui.sdk_setup.building.as_ref().and_then(|b| {
            b.lock().ok().map(|p| {
                if p.log.len() != self.link_ui.sdk_setup.live_log_cache.0 {
                    self.link_ui.sdk_setup.live_log_cache = (p.log.len(), p.log.clone());
                }
                (p.stage.clone(), p.started.elapsed().as_secs(), p.cancel.load(std::sync::atomic::Ordering::Relaxed))
            })
        });
        let checking = self.link_ui.sdk_setup.checking_tools.is_some();
        let tools = self.link_ui.sdk_setup.tools.clone();
        let tools_ready = tools.as_ref().is_some_and(|t| t.ready);
        let (sdk_cached, probe_outdated) = if cfg!(test) {
            (false, false)
        } else if let Some((at, ready, outdated)) = self.link_ui.sdk_setup.fs_cache {
            if at.elapsed() < Duration::from_secs(2) {
                (ready, outdated)
            } else {
                let cfg_dir = camset_editor::schema::config_dir();
                let ready = managed_sdk_ready(&cfg_dir);
                let outdated = ready && managed_probe_outdated(&cfg_dir);
                self.link_ui.sdk_setup.fs_cache = Some((Instant::now(), ready, outdated));
                (ready, outdated)
            }
        } else {
            let cfg_dir = camset_editor::schema::config_dir();
            let ready = managed_sdk_ready(&cfg_dir);
            let outdated = ready && managed_probe_outdated(&cfg_dir);
            self.link_ui.sdk_setup.fs_cache = Some((Instant::now(), ready, outdated));
            (ready, outdated)
        };
        let managed_root = shown_path(&managed_camera_link_dir(&camset_editor::schema::config_dir()));

        let resp = Self::prepare_window(
            &self.prefs,
            ctx,
            "sdk_setup",
            egui::Id::unique("Set up camera link"),
            egui::Window::new("Set up camera link").open(&mut shown),
            [600.0, 480.0],
            [460.0, 300.0],
        )
        .show(ctx, |ui| {
            modal_window_scope(ui, "sdk_setup", None, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add(egui::Label::new(
                RichText::new("Build camset_probe locally on this computer using Sony's free Camera Remote SDK. Nothing of Sony's SDK is bundled with Camset Editor; the unpacked SDK and built helper stay in your local Camset settings folder.")
                    .small()
                    .color(tone::weak(ui.visuals())),
            ).wrap());
            ui.add_space(6.0);

            Self::settings_card(ui, "1. Build tools", |ui| {
                ui.horizontal(|ui| {
                    if ui.add_enabled(!checking && building_snap.is_none(), egui::Button::new("Re-check")).clicked() {
                        recheck = true;
                    }
                    if checking {
                        busy_spinner(ui);
                        ui.label(RichText::new("Checking CMake and C++ compiler…").small().color(tone::weak(ui.visuals())));
                    }
                });
                if let Some(ts) = &tools {
                    ui.add_space(4.0);
                    for tool in [&ts.cmake, &ts.compiler] {
                        let color = if tool.ok { tone::ok(ui.visuals()) } else { tone::caution(ui.visuals()) };
                        let mark = if tool.ok { "✔" } else { "⚠" };
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("{mark} {}:", tool.name)).color(color).strong());
                            ui.label(&tool.detail);
                        });
                        if let Some(cmd) = &tool.hint_cmd {
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(16.0);
                                ui.label(RichText::new(cmd).monospace().small());
                                if ui.small_button("Copy").on_hover_text("Copy command").clicked() {
                                    copy_text = Some(cmd.clone());
                                }
                            });
                        }
                        if let Some(url) = tool.hint_url {
                            ui.horizontal(|ui| {
                                ui.add_space(16.0);
                                ui.hyperlink_to("CMake download page", url);
                            });
                        }
                    }
                    if let Some(note) = &ts.extra_note {
                        ui.add_space(4.0);
                        ui.add(egui::Label::new(RichText::new(note).small().color(tone::caution(ui.visuals()))).wrap());
                    }
                }
            });

            Self::settings_card(ui, "2. Download Sony's Camera Remote SDK", |ui| {
                ui.add(egui::Label::new(format!(
                    "Download the free Sony Camera Remote SDK for {want_os} (named CrSDK_v..._{want_os}.zip) under Sony's SDK agreement:"
                )).wrap());
                ui.hyperlink_to("Sony's Camera Remote SDK page", SONY_SDK_URL);
                if cfg!(target_os = "macos") {
                    ui.add(egui::Label::new(
                        RichText::new("Safari often unzips downloads automatically into a folder: either select that unzipped folder (or SimpleCli.zip inside it) below.")
                            .small()
                            .color(tone::weak(ui.visuals())),
                    ).wrap());
                }
            });

            Self::settings_card(ui, "3. Build camset_probe", |ui| {
                ui.label(RichText::new(format!("Builds into: {managed_root}")).small().color(tone::weak(ui.visuals())));
                if probe_outdated {
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(
                        RichText::new("⚠ This version of Camset Editor includes an updated camera link helper. Click 'Rebuild with installed SDK' to update it.")
                            .color(tone::caution(ui.visuals())),
                    ).wrap());
                }
                ui.add_space(4.0);
                let can_build = tools_ready && building_snap.is_none();
                let why = if building_snap.is_some() {
                    "Build already running"
                } else if !tools_ready {
                    "Install CMake and a C++ compiler first (step 1), then click Re-check"
                } else {
                    ""
                };
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(can_build, egui::Button::new("Select Sony SDK zip & build…"))
                        .on_disabled_hover_text(why)
                        .clicked()
                    {
                        pick_zip = true;
                    }
                    if ui.add_enabled(can_build, egui::Button::new("Select unpacked SDK folder & build…"))
                        .on_disabled_hover_text(why)
                        .clicked()
                    {
                        pick_folder = true;
                    }
                    if sdk_cached
                        && ui.add_enabled(can_build, egui::Button::new("Rebuild with installed SDK"))
                            .on_disabled_hover_text(why)
                            .clicked()
                    {
                        rebuild_existing = true;
                    }
                });

                if let Some((stage, secs, cancelling)) = &building_snap {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        busy_spinner(ui);
                        ui.label(RichText::new(format!("{stage} ({secs} s)")).strong());
                        if !*cancelling && ui.small_button("Cancel").clicked() {
                            cancel_build = true;
                        }
                    });
                }

                if let Some(outcome) = &self.link_ui.sdk_setup.last_outcome {
                    ui.add_space(6.0);
                    match outcome {
                        SdkBuildOutcome::Ok { probe_path, note } => {
                            let ok_c = tone::ok(ui.visuals());
                            egui::Frame::new()
                                .corner_radius(2.0)
                                .inner_margin(egui::Margin::same(8))
                                .fill(tone::raised(ui.visuals()))
                                .stroke(egui::Stroke::new(1.0_f32, ok_c.gamma_multiply(0.5)))
                                .show(ui, |ui| {
                                    ui.label(RichText::new("✔ Camera link program built and verified").color(ok_c).strong());
                                    ui.add(egui::Label::new(RichText::new(shown_path(probe_path)).monospace().small()).wrap());
                                    if let Some(n) = note {
                                        ui.add(egui::Label::new(RichText::new(n).small().color(tone::weak(ui.visuals()))).wrap());
                                    }
                                    ui.add_space(4.0);
                                    if ui.button("Done — connect to camera").clicked() {
                                        done_connect = true;
                                    }
                                });
                        }
                        SdkBuildOutcome::Err(msg) => {
                            let bad_c = tone::bad(ui.visuals());
                            egui::Frame::new()
                                .corner_radius(2.0)
                                .inner_margin(egui::Margin::same(8))
                                .fill(tone::raised(ui.visuals()))
                                .stroke(egui::Stroke::new(1.0_f32, bad_c.gamma_multiply(0.5)))
                                .show(ui, |ui| {
                                    ui.label(RichText::new("✖ Camera link setup did not finish").color(bad_c).strong());
                                    ui.add(egui::Label::new(RichText::new(msg)).wrap());
                                    if !self.link_ui.sdk_setup.last_log.trim().is_empty() && ui.small_button("Copy build log").clicked() {
                                        copy_text = Some(self.link_ui.sdk_setup.last_log.clone());
                                    }
                                });
                        }
                    }
                }

                let log_text = if building_snap.is_some() {
                    self.link_ui.sdk_setup.live_log_cache.1.as_str()
                } else {
                    self.link_ui.sdk_setup.last_log.as_str()
                };
                if !log_text.trim().is_empty() {
                    ui.add_space(6.0);
                    let open_by_default = matches!(self.link_ui.sdk_setup.last_outcome, Some(SdkBuildOutcome::Err(_)));
                    egui::CollapsingHeader::new("Build log").default_open(open_by_default).show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(180.0).stick_to_bottom(true).show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(log_text).monospace().small()).wrap());
                        });
                    });
                }
            });
            });
            });
        });
        self.record_sub_window_rect("sdk_setup", resp.as_ref());

        if !shown {
            self.link_ui.show_sdk_setup = false;
        }
        if cancel_build {
            if let Some(prog) = &self.link_ui.sdk_setup.building {
                if let Ok(mut p) = prog.lock() {
                    p.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    p.stage = "Cancelling…".into();
                }
            }
        }
        if let Some(t) = copy_text {
            ctx.copy_text(t);
            self.status = "Copied to clipboard".into();
        }
        if recheck {
            self.start_sdk_tool_check();
        }
        if pick_zip {
            self.ask_titled(ctx, DialogKind::SdkZip, None, Some("Select Sony Camera Remote SDK zip".into()));
        }
        if pick_folder {
            self.ask_titled(ctx, DialogKind::SdkFolder, None, Some("Select unpacked Sony SDK folder".into()));
        }
        if rebuild_existing {
            self.start_sdk_build(SdkSource::ExistingSdk);
        }
        if done_connect {
            self.link_ui.show_sdk_setup = false;
            self.link_ui.show_connect = true;
        }
    }
}


//! The status line under the window, the log of its last messages, and the toast a warning shows as.

use crate::*;

/// How many status messages the log keeps.
pub(crate) const STATUS_LOG: usize = 20;

/// How long a toast stays.
const TOAST_SECS: u64 = 12;

/// Semantic tone for bottom status bar text, message log rows, and web status indicators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StatusTone {
    Ok,
    Caution,
    Bad,
    Neutral,
}

/// Classify a status line semantically for color-coding without hardcoding UI theme colors.
pub(crate) fn classify_status(msg: &str) -> StatusTone {
    let m = msg.to_lowercase();
    if m.starts_with("sample camera opened:")
        || m.starts_with("draft sample opened ")
        || m.starts_with("partly verified sample opened ")
    {
        return StatusTone::Neutral;
    }
    if m.contains("not saved yet") || m.contains("edits are not saved") {
        return StatusTone::Caution;
    }
    if [
        "failed",
        "✖",
        "could not",
        "nothing written",
        "nothing read",
        "nothing was written",
        "nothing was read",
        "not reached",
        "not saved",
        "not found",
        "no camera found",
        "refusing",
        "cannot",
        "no address",
        "not accepted",
        "not written",
        "incomplete",
    ]
    .iter()
    .any(|w| m.contains(w))
    {
        return StatusTone::Bad;
    }
    if [
        "warning",
        "⚠",
        "differs",
        "differences",
        "may have been written",
        "no answer",
        "doubts",
        "unsaved",
        "restarting",
        "waiting for",
    ]
    .iter()
    .any(|w| m.contains(w))
    {
        return StatusTone::Caution;
    }
    if [
        "✔",
        "read from ",
        "ftp settings read",
        "camera confirmed",
        "camera accepted",
        "camera(s) found",
        "camera was read",
        "switched to ",
        "wrote ",
        "saved ",
    ]
    .iter()
    .any(|w| m.contains(w))
    {
        return StatusTone::Ok;
    }
    StatusTone::Neutral
}

/// A status message that matters enough to show as a toast as well: a warning, a failure, a refusal.
#[cfg(test)]
fn is_warning(msg: &str) -> bool {
    matches!(classify_status(msg), StatusTone::Bad | StatusTone::Caution)
}

impl App {
    /// A time stamp in words (`when_words`), with the stamp itself after it in Expert mode.
    pub(crate) fn stamp_words(&self, stamp: &str) -> String {
        stamp_in_words(stamp, self.expert_tech_details())
    }

    /// How the camera definition names the header checksum, for messages.
    pub(crate) fn header_checksum_name(c: &CamSet) -> String {
        format!("header checksum ({})", c.format().header_checksum.kind.name())
    }

    /// Keep a new status message in the log (the last `STATUS_LOG`), and show it as a toast when it matters.
    pub(crate) fn log_status(&mut self) {
        let quiet_toast = std::mem::take(&mut self.link_ui.suppress_toast_once);
        if self.status == self.status_seen { return; }
        self.status_seen = self.status.clone();
        self.status_tone = classify_status(&self.status);
        if self.status.trim().is_empty() { return; }
        self.status_log.push((when_words(&local_stamp()), self.status.clone()));
        if self.status_log.len() > STATUS_LOG { self.status_log.remove(0); }
        if matches!(self.status_tone, StatusTone::Bad | StatusTone::Caution) && !quiet_toast {
            self.toast = Some((self.status.clone(), std::time::Instant::now()));
        }
    }

    /// Clickable bottom-bar camera link pill following WCAG 1.4.1 (symbol + short text + semantic color).
    pub(crate) fn camera_status_pill(&mut self, ui: &mut egui::Ui) {
        let has_helper = self.have_helper();
        if !has_helper && matches!(self.link_ui.link_state, LinkState::Untried) && self.link_ui.last_camera_report.is_none() {
            return;
        }
        let v = ui.visuals();
        let link_word = match self.prefs.link.as_str() {
            "network" => "Network",
            "usb" => "USB",
            _ => "Camera",
        };
        let has_warn = matches!(self.link_ui.link_state, LinkState::Up { .. })
            && self.link_ui.last_camera_report.as_ref().is_some_and(|r| !r.ok);
        let (color, label, state_desc) = if let Some(job) = &self.link_ui.camera_job {
            let active = match job.kind {
                JobKind::Read => "Reading…",
                JobKind::BeforeWrite => "Reading before write…",
                JobKind::Send => "Writing…",
                JobKind::Verify => "Verifying…",
                JobKind::Discover => "Searching…",
                JobKind::ReadFtp => "Reading FTP…",
                JobKind::WriteFtp => "Writing FTP…",
            };
            (tone::caution(v), format!("{link_word} · {active}"), active.to_string())
        } else if has_warn {
            let at = match &self.link_ui.link_state {
                LinkState::Up { at } => format!("The camera answered at {} with warnings", self.stamp_words(at)),
                _ => "Connected with warnings".into(),
            };
            (tone::caution(v), format!("▲ {link_word} · warning"), at)
        } else {
            match &self.link_ui.link_state {
                LinkState::Up { at } => (
                    tone::ok(v),
                    format!("● {link_word} · {}", when_words(at)),
                    format!("Connected; last answered at {}", self.stamp_words(at)),
                ),
                LinkState::Down { why } => (
                    tone::bad(v),
                    format!("✖ {link_word} · failed"),
                    format!("Connection failed: {why}"),
                ),
                LinkState::Untried => (
                    tone::weak(v),
                    format!("• {link_word} · idle"),
                    "No camera action yet this session".to_string(),
                ),
            }
        };
        let cam_line = self.prefs.current_camera().map(|i| &self.prefs.cameras[i])
            .and_then(|k| camera_words(&k.name, Some(&self.defs.model_words(&k.model))))
            .unwrap_or_default();
        let report_line = self.link_ui.last_camera_report.as_ref().map(|r| {
            let detail = r.lines.first().map(|(l, _)| l.as_str()).unwrap_or("");
            if detail.is_empty() { r.title.clone() } else { format!("{}\n{detail}", r.title) }
        });
        let action_hint = if self.link_ui.last_camera_report.is_some() {
            "Click to open the last Camera link report (details / retry)"
        } else {
            "Click to open Connect to the camera"
        };
        let mut tip_parts = Vec::new();
        if !cam_line.is_empty() { tip_parts.push(cam_line); }
        tip_parts.push(state_desc);
        if let Some(rl) = report_line { tip_parts.push(rl); }
        tip_parts.push(action_hint.to_string());
        let hover = tip_parts.join("\n");

        let busy = self.link_ui.camera_job.is_some();
        let stroke_col = if matches!(self.link_ui.link_state, LinkState::Untried) && !busy {
            tone::palette_of(v).sep
        } else {
            color
        };
        let inner = egui::Frame::new()
            .fill(tone::boxed(v))
            .stroke(egui::Stroke::new(1.0_f32, stroke_col))
            .corner_radius(2.0)
            .inner_margin(egui::Margin::symmetric(6, 1))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if busy { busy_spinner_sized(ui, 12.0, Some(color)); }
                    ui.label(RichText::new(&label).small().strong().color(color));
                });
            })
            .response;
        let resp = as_button(inner.interact(egui::Sense::click()), &label)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(hover);
        if resp.clicked() {
            self.open_last_camera_report();
        }
        ui.separator();
    }

    /// The status line: the last message on up to two lines (all of it on hover); a click opens the last messages.
    pub(crate) fn status_line(&mut self, ui: &mut egui::Ui, width: f32) {
        let tone = if self.status == self.status_seen { self.status_tone } else { classify_status(&self.status) };
        let color = match tone {
            StatusTone::Ok => tone::ok(ui.visuals()),
            StatusTone::Caution => tone::caution(ui.visuals()),
            StatusTone::Bad => tone::bad(ui.visuals()),
            StatusTone::Neutral => ui.visuals().text_color(),
        };
        let mut job = egui::text::LayoutJob::single_section(self.status.clone(), egui::TextFormat::simple(
            egui::TextStyle::Body.resolve(ui.style()), color));
        job.wrap = egui::text::TextWrapping { max_width: width.max(80.0), max_rows: 2, break_anywhere: false, overflow_character: Some('…') };
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let cut = galley.elided;
        let r = ui.add(egui::Label::new(galley).sense(egui::Sense::click()));
        let r = if cut { r.on_hover_text(format!("{}\n\nClick for the last messages.", self.status)) } else { r.on_hover_text("Click for the last messages.") };
        if r.clicked() { self.show_log = !self.show_log; }
    }

    /// The last status messages, newest first.
    pub(crate) fn log_window(&mut self, ctx: &egui::Context) {
        if !self.show_log {
            clear_modal_open_marker(ctx, "messages");
            return;
        }
        let mut open = true;
        let mut clear = false;
        let resp = Self::prepare_window(
            &self.prefs,
            ctx,
            "messages",
            egui::Id::unique("Messages"),
            egui::Window::new("Messages").open(&mut open),
            [640.0, 420.0],
            [420.0, 240.0],
        )
        .show(ctx, |ui| {
            modal_window_scope(ui, "messages", None, |ui| {
            if !self.status_log.is_empty() {
                egui::Panel::bottom("messages_footer")
                    .frame(egui::Frame::NONE)
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        ui.separator();
                        if ui.small_button("Clear").clicked() { clear = true; }
                    });
            }
            if self.status_log.is_empty() { ui.label("No messages yet."); }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if !self.any_popup_or_menu_open(ui.ctx()) && !typing(ui.ctx()) {
                    let (up, down, pgu, pgd) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::PageUp), i.key_pressed(egui::Key::PageDown)));
                    let dy = if down { -40.0 } else if up { 40.0 } else if pgd { -260.0 } else if pgu { 260.0 } else { 0.0 };
                    if dy != 0.0 {
                        ui.scroll_with_delta(egui::vec2(0.0, dy));
                    }
                }
                egui::Grid::new("status_log").striped(true).num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                    for (at, msg) in self.status_log.iter().rev() {
                        ui.label(RichText::new(at).color(tone::weak(ui.visuals())).monospace());
                        let t = RichText::new(msg);
                        let colored = match classify_status(msg) {
                            StatusTone::Ok => t.color(tone::ok(ui.visuals())),
                            StatusTone::Caution => t.color(tone::caution(ui.visuals())),
                            StatusTone::Bad => t.color(tone::bad(ui.visuals())),
                            StatusTone::Neutral => t,
                        };
                        ui.add(egui::Label::new(colored).wrap());
                        ui.end_row();
                    }
                });
            });
            });
        });
        self.record_sub_window_rect("messages", resp.as_ref());
        if clear { self.status_log.clear(); }
        if !open { self.show_log = false; }
    }

    /// A message that matters, in a corner over the window for a while (`TOAST_SECS`), with the way to the log.
    pub(crate) fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some((msg, at)) = self.toast.clone() else { return };
        let left = std::time::Duration::from_secs(TOAST_SECS).saturating_sub(at.elapsed());
        if left.is_zero() { self.toast = None; return; }
        ctx.request_repaint_after(left);
        let (mut close, mut log) = (false, false);
        egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -44.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(440.0);
                ui.add(egui::Label::new(RichText::new(&msg).color(tone::caution(ui.visuals()))).wrap());
                ui.horizontal(|ui| {
                    if ui.small_button("Messages…").clicked() { log = true; }
                    if ui.small_button("Close").clicked() { close = true; }
                });
            });
        });
        if log { self.show_log = true; }
        if close || log { self.toast = None; }
    }
}

#[cfg(test)]
pub(crate) mod status_log_tests {
    use super::*;

    /// The log keeps the last messages once each; a warning also becomes a toast, a plain message does not.
    #[test]
    fn last_messages_kept_and_warnings_toasted() {
        let mut app = App::new(vec![], Prefs::default());
        for i in 0..30 {
            app.status = format!("Message {i}");
            app.log_status();
            app.log_status();
        }
        assert_eq!(app.status_log.len(), STATUS_LOG);
        assert_eq!(app.status_log.last().map(|m| m.1.as_str()), Some("Message 29"));
        assert_eq!(app.status_log.first().map(|m| m.1.as_str()), Some("Message 10"));
        assert!(app.toast.is_none());
        app.status = "Saved CAMSET02.DAT with 1 change(s) (warning: 11 settings files in that folder; the camera lists only 10)".into();
        app.log_status();
        assert!(app.toast.as_ref().is_some_and(|t| t.0.contains("only 10")));
        assert!(!is_warning("Opened CAMSET01.DAT"));
        assert!(is_warning("Save failed: the card is full"));
    }

    #[test]
    fn classify_status_and_quiet_toast_and_pill_glyphs() {
        assert_eq!(classify_status("Read from Studio over USB at 14:22"), StatusTone::Ok);
        assert_eq!(classify_status("Camera confirmed: it holds the file that was written"), StatusTone::Ok);
        assert_eq!(classify_status("1 camera found — switched to USB."), StatusTone::Ok);
        assert_eq!(classify_status("The camera was read. Your edits are not saved yet: choose what to do with them."), StatusTone::Caution);
        assert_eq!(classify_status("Camera read back with differences (see the Camera link window)"), StatusTone::Caution);
        assert_eq!(classify_status("Camera: nothing read (see the Camera link window)"), StatusTone::Bad);
        assert_eq!(classify_status("No camera found. Check the steps for the chosen link, then search again."), StatusTone::Bad);
        assert_eq!(classify_status("Opened CAMSET01.DAT"), StatusTone::Neutral);

        let mut app = App::new(vec![], Prefs::default());
        app.link_ui.suppress_toast_once = true;
        app.status = "Camera: nothing read: No camera found — click camera status for details".into();
        app.log_status();
        assert!(app.toast.is_none(), "quiet link suppresses warning toast while keeping status_log");
        assert_eq!(app.status_log.len(), 1);

        // Next unrelated warning without suppress_toast_once still spawns a toast.
        app.status = "Save failed: read-only card".into();
        app.log_status();
        assert!(app.toast.is_some());

        let ctx = egui::Context::default();
        crate::configure_fonts(&ctx);
        let _ = ctx.run_pass(egui::RawInput::default(), |_| {});
        for ch in ['●', '▲', '✖', '•', '✔', '⚠'] {
            let s = ch.to_string();
            assert!(ctx.fonts_mut(|f| f.has_glyphs(&egui::FontId::proportional(12.0), &s)), "missing glyph for {ch:?}");
        }
    }
}

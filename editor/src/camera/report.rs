//! What a camera job's outcome means for the open file, and the Camera link window that reports it.

use crate::*;

/// The outcome of a camera action, shown in its own window until dismissed.
#[derive(Clone)]
pub(crate) struct CameraReport {
    pub(crate) title: String,
    pub(crate) ok: bool,
    /// (text, is a warning)
    pub(crate) lines: Vec<(String, bool)>,
    pub(crate) probe: String,
    /// A failed job that "Try again" restarts (kind, file to upload).
    pub(crate) retry: Option<(JobKind, Option<PathBuf>)>,
    /// Offer to switch the link to USB and read (a network link failed after a write).
    pub(crate) offer_usb: bool,
    /// Offer "Put the camera back": the report of a write, whose copy from just before is kept.
    pub(crate) put_back: bool,
}

impl App {
    /// How a camera report names the camera the helper connected to: the person's name for it and its model as the
    /// definitions name it ("Studio body (ILCE-1M2 · α1 II)"); None when it has neither.
    fn report_camera(&self, name: &str, model: Option<&str>) -> Option<String> {
        camera_words(name, model.map(|m| self.defs.model_words(m)).as_deref())
    }

    pub(crate) fn diagnostic_causes(&self) -> Option<&std::collections::BTreeMap<String, String>> {
        self.schema.camera.ui.as_ref().and_then(|u| u.diagnostics.as_ref()).map(|d| &d.causes).filter(|m| !m.is_empty())
    }

    /// Record the latest camera report and open its window unless `expert_quiet_link` is suppressing connection popups.
    pub(crate) fn set_camera_report(&mut self, report: CameraReport) {
        self.link_ui.last_camera_report = Some(report.clone());
        if self.expert_quiet_link() {
            self.link_ui.camera_report = None;
            self.link_ui.suppress_toast_once = true;
            if self.status.contains("(see the Camera link window)") {
                let reason = cause_words_with(&report.probe, self.diagnostic_causes())
                    .or_else(|| report.lines.first().map(|(l, _)| l.trim().to_string()))
                    .filter(|s| !s.is_empty());
                if let Some(why) = reason {
                    let short: String = why.chars().take(120).collect();
                    let base = self.status.replace(" (see the Camera link window)", "");
                    self.status = format!("{base}: {short} — click camera status for details");
                } else {
                    self.status = self.status.replace("(see the Camera link window)", "(click camera status for details)");
                }
            }
        } else {
            self.link_ui.camera_report = Some(report);
        }
    }

    /// Open the most recent Camera link report window on demand (or Connect to the camera when none has run yet).
    pub(crate) fn open_last_camera_report(&mut self) {
        if let Some(report) = self.link_ui.last_camera_report.clone() {
            self.link_ui.camera_report = Some(report);
        } else {
            self.link_ui.show_connect = true;
        }
    }

    /// Finish a camera job whose thread has returned, and build the report window.
    pub(crate) fn poll_camera_job(&mut self) {
        let Some(job) = &self.link_ui.camera_job else { return };
        let done = job.result.lock().ok().and_then(|mut r| r.take());
        let Some(JobDone { res, wrote, took, ftp_bytes, ftp_servers }) = done else { return };
        let (kind, elapsed, agreed, as_b) = (job.kind, job.started.elapsed().as_secs(), job.agreed, job.as_b);
        let (skip_pre_read, skip_verify) = (job.skip_pre_read, job.skip_verify);
        let backup = job.backup.clone();
        let job_target = job.target.clone();
        self.link_ui.camera_job = None;
        // a read that brought its file back: how long it took joins the reads this computer has timed
        if let Some((via, secs)) = took {
            self.prefs.note_read(via, secs);
            self.prefs.save();
        }
        let now = local_stamp();
        // a connection was made when the helper named the camera (it does after every connect): the known cameras learn it
        let (known, serial) = match (&kind, &res) {
            (JobKind::Discover, _) => (None, String::new()),
            (_, Ok((_, text)) | Err(text)) => {
                let k = self.learn_camera(text);
                let s = self.camera_serial(k, text);
                (k, s)
            }
        };
        let name = self.named(known);
        match (kind, res) {
            (JobKind::Discover, Ok((_, text))) => {
                self.link_ui.discovered = text.lines().filter(|l| l.trim_start().starts_with('{'))
                    .filter_map(|l| serde_json::from_str::<Discovered>(l).ok()).collect();
                let mut switched: Option<String> = None;
                if self.link_ui.discovered.len() == 1 && !self.active_matches_discovered(&self.link_ui.discovered[0]) {
                    let only = self.link_ui.discovered[0].clone();
                    if (only.is_network() && self.prefs.link == "network") || (!only.is_network() && self.prefs.link == "usb") {
                        switched = Some(only.link_text());
                        self.use_found_camera(&only);
                    }
                }
                let direct_err = text.lines().find(|l| l.trim_start().starts_with("direct check of ")).map(|s| s.trim().to_string());
                self.link_ui.link_state = if self.link_ui.discovered.is_empty() { LinkState::Down { why: "no camera found".into() } } else { LinkState::Up { at: now.clone() } };
                #[cfg(not(test))]
                if self.link_ui.discovered.is_empty() && self.prefs.link == "network" && !self.prefs.camera_ip.trim().is_empty() {
                    self.start_net_check(self.prefs.camera_ip.clone());
                }
                let in_tmux = tmux_attributed();
                let tmux_note = if in_tmux {
                    " ⚠ Started inside tmux: macOS Local Network privacy immediately blocks LAN camera connections for programs started under tmux. Quit and launch Camset Editor from Finder or a regular Terminal.app tab outside tmux."
                } else {
                    ""
                };
                self.link_ui.discover_detail = if self.link_ui.discovered.is_empty() { direct_err.unwrap_or_default() } else { String::new() };
                self.link_ui.discover_text = text.trim().to_string();
                self.link_ui.discover_msg = if self.link_ui.discovered.is_empty() {
                    let said = cause_words_with(&text, self.diagnostic_causes()).unwrap_or_else(|| "No camera found. Check the steps for the chosen link, then search again.".into());
                    format!("{said}{tmux_note}")
                } else if let Some(where_) = switched {
                    format!("1 camera found — switched to {where_}.")
                } else { format!("{} camera(s) found.", self.link_ui.discovered.len()) };
                if self.link_ui.discovered.is_empty() { self.link_ui.steps_shown = true; } else { self.link_ui.connect_checks = vec![true; 16]; }
                self.status = self.link_ui.discover_msg.clone();
            }
            (JobKind::Discover, Err(text)) => {
                self.link_ui.discovered.clear();
                self.link_ui.steps_shown = true;
                self.link_ui.link_state = LinkState::Down { why: "search failed".into() };
                #[cfg(not(test))]
                if self.prefs.link == "network" && !self.prefs.camera_ip.trim().is_empty() {
                    self.start_net_check(self.prefs.camera_ip.clone());
                }
                self.link_ui.discover_detail = text.trim().to_string();
                self.link_ui.discover_text = text.trim().to_string();
                self.link_ui.discover_msg = cause_words_with(&text, self.diagnostic_causes()).unwrap_or_else(|| "The search could not run.".into());
                self.status = self.link_ui.discover_msg.clone();
            }
            (JobKind::Read, Ok((p, text))) if as_b => {
                self.link_ui.link_state = LinkState::Up { at: now.clone() };
                let edits = self.edits_hash_for(Src::B);
                if edits.is_some() && edits != agreed {
                    self.status = "The camera was read. Your edits to file B are not saved yet: choose what to do with them.".into();
                    self.guard(Replace::ReadDoneB { path: p, text, name, serial, at: now });
                } else {
                    self.finish_read_b(p, text, name, serial, now);
                }
            }
            (JobKind::Read, Ok((p, text))) => {
                self.link_ui.link_state = LinkState::Up { at: now.clone() };
                // edits made since the read was agreed to (or started) are not replaced without a question
                let edits = self.edits_hash();
                if edits.is_some() && edits != agreed {
                    self.status = "The camera was read. Your edits are not saved yet: choose what to do with them.".into();
                    self.guard(Replace::ReadDone { path: p, text, name, serial, at: now });
                } else {
                    self.finish_read(p, text, name, serial, now);
                }
            }
            (JobKind::Read, Err(text)) => {
                let shown = self.doc.as_ref().map(|d| d.path.file_name().unwrap_or_default().to_string_lossy().to_string());
                let mut own = Vec::new();
                if cause_words_with(&text, self.diagnostic_causes()).is_none() { own.push(("The camera could not be reached, so nothing was read.".to_string(), true)); }
                match shown {
                    Some(n) => own.push((format!("The file on screen is still {n}, loaded from disk. It is not the camera's current state."), true)),
                    None => own.push(("No file is open.".into(), false)),
                }
                if tmux_attributed() && self.prefs.link == "network" {
                    own.push(("⚠ Started inside tmux: macOS Local Network privacy blocks LAN connections (failing immediately with 'No route to host') for any program started inside tmux. Quit this window and launch Camset Editor from Finder or from a regular Terminal.app tab outside tmux.".to_string(), true));
                }
                let network = self.prefs.link == "network";
                let lines = failure_lines_with_causes(&text, network, own, self.read_failed_hint(network).as_deref(), self.diagnostic_causes());
                self.status = "Camera: nothing read (see the Camera link window)".into();
                self.link_ui.link_state = LinkState::Down { why: "not reached".into() };
                #[cfg(not(test))]
                if network && !self.prefs.camera_ip.trim().is_empty() {
                    self.start_net_check(self.prefs.camera_ip.clone());
                }
                self.set_camera_report(CameraReport { title: "✖ Nothing was read from the camera".into(), ok: false, lines, probe: text, retry: Some((JobKind::Read, None)), offer_usb: false, put_back: false });
            }
            (JobKind::BeforeWrite, Ok((p, text))) => {
                self.link_ui.link_state = LinkState::Up { at: now.clone() };
                let same_target = job_target.link.is_empty() || (
                    job_target.link == self.prefs.link && (job_target.link != "network" || (
                        job_target.ip == self.prefs.camera_ip.trim()
                        && (job_target.mac.is_empty() || job_target.mac == norm_mac(&self.prefs.camera_mac))
                    ))
                );
                if !same_target {
                    self.close_write_window();
                    self.link_ui.before_write = None;
                    let msg = "Nothing was written: the camera link changed while the camera was being read.".to_string();
                    if self.web_write.is_some() { self.web_write = Some(WebWrite::Failed(msg.clone())); }
                    self.status = msg;
                } else {
                    self.with_active_src(self.review_src, |app| app.took_before_write(p, text, now));
                }
            }
            (JobKind::BeforeWrite, Err(text)) => {
                // the window's Write window, or the page's Write, waits for this read
                let open = self.close_write_window() | self.web_write.is_some();
                self.link_ui.link_state = LinkState::Down { why: "not reached".into() };
                #[cfg(not(test))]
                if self.prefs.link == "network" && !self.prefs.camera_ip.trim().is_empty() {
                    self.start_net_check(self.prefs.camera_ip.clone());
                }
                let failed = "Nothing was written: the camera could not be read first. Before every write the editor reads the camera, to list what the write changes and to keep a copy for ↩ Put the camera back. The camera's settings are unchanged.";
                if self.web_write.is_some() {
                    self.web_write = Some(WebWrite::Failed(failed.to_string()));
                }
                if open {
                    let network = self.prefs.link == "network";
                    let own = vec![(failed.to_string(), true)];
                    let lines = failure_lines_with_causes(&text, network, own, self.read_failed_hint(network).as_deref(), self.diagnostic_causes());
                    self.status = "Camera: nothing written (see the Camera link window)".into();
                    self.set_camera_report(CameraReport { title: "✖ Nothing written".into(), ok: false, lines, probe: text, retry: Some((JobKind::BeforeWrite, None)), offer_usb: false, put_back: false });
                } else {
                    // the Write window was closed while the camera was read: nothing was asked of the camera
                    self.status = "The camera could not be read; nothing was written.".into();
                }
            }
            (JobKind::Send, Ok((p, text))) => {
                let (model, link) = probe_camera(&text);
                self.link_ui.last_send_skipped_pre_read = skip_pre_read;
                if skip_pre_read {
                    self.link_ui.camera_backup = None;
                } else if let Some(b) = backup.filter(|b| b.is_file()) {
                    self.link_ui.camera_backup = Some((local_stamp(), b));
                }
                let allow_put_back = !skip_pre_read;
                let who = self.report_camera(&name, model.as_deref()).unwrap_or_else(|| "model not named".into());
                let link_str = link.unwrap_or_else(|| "unknown link".into());
                let file_name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                self.link_ui.link_state = LinkState::Up { at: now.clone() };
                if skip_verify {
                    let mut lines = vec![
                        (format!("The camera ({who}, over {link_str}) accepted {file_name} and is restarting."), false),
                        ("Post-write read-back verification is turned off (Expert mode), so the editor did not wait for the restart or read the settings back. Leave the camera on until it finishes restarting.".into(), false),
                    ];
                    if allow_put_back {
                        lines.push(("The camera's settings from just before are kept: ↩ Put the camera back writes them again.".into(), false));
                    }
                    if let Some((_, sent)) = self.link_ui.sent.as_ref().map(|(sp, s)| (sp.clone(), s.clone())) {
                        lines.extend(self.with_active_src(self.link_ui.sent_src, |app| app.confirmed_write(&p, sent, link_str, &now, name, serial)));
                        self.remember_session();
                    }
                    self.status = "Camera accepted the file and is restarting (post-write verification skipped)".into();
                    self.set_camera_report(CameraReport { title: "✔ Upload accepted (read-back skipped)".into(), ok: true, lines, probe: text, retry: None, offer_usb: false, put_back: allow_put_back });
                } else {
                    self.status = format!("Wrote {file_name} to the camera; it is restarting. Reading it back…");
                    // the check: the camera's restart, then the usual read
                    let t = self.job_timing();
                    let mut lines = vec![
                        (format!("{who} ({link_str}) accepted {file_name} — restarting (~{}, verified in ~{}).", duration_words(t.restart_s), duration_words(t.restart_s + t.read_s)), false),
                    ];
                    if allow_put_back {
                        lines.push(("↩ Backup saved for Put the camera back.".into(), false));
                    }
                    self.set_camera_report(CameraReport { title: "✔ Written, now checking".into(), ok: true, lines, probe: text, retry: None, offer_usb: false, put_back: allow_put_back });
                    self.start_job(JobKind::Verify, None);
                }
            }
            (JobKind::Send, Err(text)) if wrote == Some(Wrote::Unconfirmed) => {
                // the camera may have taken the file: keep the copy from just before (unless skipped), offer it back, and check (unless skipped)
                let (model, link) = probe_camera(&text);
                self.link_ui.last_send_skipped_pre_read = skip_pre_read;
                if skip_pre_read {
                    self.link_ui.camera_backup = None;
                } else if let Some(b) = backup.filter(|b| b.is_file()) {
                    self.link_ui.camera_backup = Some((local_stamp(), b));
                }
                let allow_put_back = !skip_pre_read;
                let file = self.link_ui.sent.as_ref().map(|(p, _)| p.file_name().unwrap_or_default().to_string_lossy().to_string()).unwrap_or_else(|| "the file".into());
                let who = self.report_camera(&name, model.as_deref()).unwrap_or_else(|| "model not named".into());
                let mut lines = vec![
                    (format!("The camera ({who}, over {}) did not confirm that it took {file}. It may have been written, and the camera may be restarting.", link.unwrap_or_else(|| "unknown link".into())), true),
                    (if skip_verify {
                        "Post-write read-back verification is turned off (Expert mode). Once the camera finishes restarting, press Try again (or Read) to check what it holds.".to_string()
                    } else {
                        format!("The editor reads the camera's settings back when a restarted camera is usually back, in about {}, and compares them with what was sent: wait for that check before you write again.", duration_words(self.link_timing().restart_s))
                    }, false),
                ];
                if self.link_ui.camera_backup.is_some() {
                    lines.push(("The camera's settings from just before are kept: ↩ Put the camera back writes them again.".into(), false));
                }
                // a helper the job stopped: said first, without "try again", as the check that follows comes first
                if let Some(secs) = helper_timeout(&text) {
                    lines.insert(0, (format!("The camera connection timed out after {secs} s: the camera may have lost its link."), true));
                }
                if skip_verify {
                    self.status = "Camera: the file may have been written (read-back skipped)".into();
                    self.set_camera_report(CameraReport { title: "⚠ The file may have been written".into(), ok: false, lines, probe: text, retry: Some((JobKind::Verify, None)), offer_usb: false, put_back: allow_put_back });
                } else {
                    self.status = "Camera: the file may have been written; checking what the camera holds…".into();
                    self.set_camera_report(CameraReport { title: "⚠ The file may have been written".into(), ok: false, lines, probe: text, retry: None, offer_usb: false, put_back: allow_put_back });
                    self.start_job(JobKind::Verify, None);
                }
            }
            (JobKind::Send, Err(text)) => {
                self.status = "Camera: nothing written (see the Camera link window)".into();
                let retry = Some((JobKind::Send, self.link_ui.sent.as_ref().map(|(p, _)| p.clone())));
                let (why, retry) = match &wrote {
                    Some(Wrote::Mismatch(why)) => {
                        // the camera answered and was read: the file is what does not fit it
                        self.link_ui.link_state = LinkState::Up { at: now.clone() };
                        (format!("{why} The camera's settings are unchanged."), None)
                    }
                    Some(Wrote::NotRead) => {
                        self.link_ui.link_state = LinkState::Down { why: "not reached".into() };
                        ("The camera could not be read first, so nothing was written: the editor keeps a copy of the camera's settings before every write. Its settings are unchanged.".into(), retry)
                    }
                    _ => {
                        self.link_ui.link_state = LinkState::Down { why: "not reached".into() };
                        ("The camera did not accept the file, or was not reached. Its settings are unchanged.".into(), retry)
                    }
                };
                let lines = match &wrote {
                    Some(Wrote::Mismatch(_)) => vec![(why, true)],
                    _ => failure_lines_with_causes(&text, self.prefs.link == "network", vec![(why, true)], self.read_failed_hint(self.prefs.link == "network").as_deref(), self.diagnostic_causes()),
                };
                self.set_camera_report(CameraReport { title: "✖ Nothing written".into(), ok: false, lines, probe: text, retry, offer_usb: false, put_back: false });
            }
            (JobKind::Verify, Ok((p, text))) => {
                let (model, link) = probe_camera(&text);
                let link = link.unwrap_or_else(|| "unknown link".into());
                let who = self.report_camera(&name, model.as_deref()).unwrap_or_else(|| "model not named".into());
                let mut lines = vec![(format!("{who} ({link}) verified {elapsed} s after write."), false)];
                let mut ok = true;
                // the read-back, when it confirms the write (every record equal, or only the ones the camera changes on every load)
                let mut confirmed: Option<CamSet> = None;
                self.link_ui.link_state = LinkState::Up { at: now.clone() };
                let back = self.load(&p);
                if let Ok(back) = &back { self.link_ui.last_camera = Some((now.clone(), back.clone())); }
                match (back, &self.link_ui.sent) {
                    (Ok(back), Some((_, sent))) => {
                        let diffs = self.record_diff(sent, &back);
                        let sent_len = sent.physical_sections().len();
                        let back_len = back.physical_sections().len();
                        if sent_len != back_len {
                            ok = false;
                            lines.push((format!("The camera read back {back_len} section(s), while {sent_len} were written."), true));
                        }
                        if diffs.is_empty() && ok {
                            lines.push((if self.expert_tech_details() { "Every record read back equals the file that was written." } else { "All settings match what was written." }.to_string(), false));
                            confirmed = Some(back);
                        } else if !diffs.is_empty() {
                            let volatile = |sec: usize, id: u16| sec == 0 && self.schema.camera.volatile_records.contains(&id);
                            let flags: Vec<&(usize, u16, String)> = diffs.iter().filter(|(s, id, _)| volatile(*s, *id)).collect();
                            let real = diffs.len() - flags.len();
                            if real == 0 && ok {
                                let msg = self.schema.camera.text.volatile_note.as_deref()
                                    .filter(|t| !t.is_empty() && self.expert_tech_details())
                                    .map(|note| note.replace("{n}", &flags.len().to_string()))
                                    .unwrap_or_else(|| if flags.len() == 1 {
                                        "Only 1 startup-reset value differs; all other settings match.".to_string()
                                    } else {
                                        format!("Only {} startup-reset values differ; all other settings match.", flags.len())
                                    });
                                lines.push((msg, false));
                                confirmed = Some(back);
                            } else if real > 0 {
                                if self.expert_tech_details() { ok = false; lines.push((format!("{real} record(s) differ from the file that was written (plus {} the camera changes on every load):", flags.len()), true)); }
                                else { ok = false; lines.push((format!("{real} settings differ from what was written:"), true)); }
                                for (sec, id, name) in diffs.iter().filter(|d| !volatile(d.0, d.1)).take(20) {
                                    let place = self.schema.camera.target_name(*sec);
                                    let name = if name == "(unmapped)" { "a setting the editor does not know yet".to_string() } else { name.clone() };
                                    // the record number is for Expert mode
                                    lines.push((if self.expert_tech_details() { format!("    0x{id:04x} {place}: {name}") } else { format!("    {place}: {name}") }, true));
                                }
                            }
                        }
                    }
                    (Err(e), _) => {
                        ok = false;
                        lines.push(("The settings read back from the camera came back incomplete, so they could not be compared with what was written. Read the camera again.".into(), true));
                        if self.expert_tech_details() { lines.push((format!("    {e}"), true)); }
                    }
                    (_, None) => lines.push(("The editor kept no copy of what was written, so it cannot compare.".into(), true)),
                }
                // what the confirmation means for file A, and the report's line on it
                if let Some(back) = confirmed {
                    lines.extend(self.with_active_src(self.link_ui.sent_src, |app| app.confirmed_write(&p, back, link, &now, name, serial)));
                    self.remember_session();
                }
                self.status = if ok { "Camera confirmed: it holds the file that was written".into() } else { "Camera read back with differences (see the Camera link window)".into() };
                self.set_camera_report(CameraReport { title: if ok { "✔ Camera confirmed".into() } else { "⚠ Camera differs from what was written".into() }, ok, lines, probe: text, retry: None, offer_usb: false, put_back: !self.link_ui.last_send_skipped_pre_read });
            }
            (JobKind::Verify, Err(text)) => {
                self.status = "Camera: no answer after the write (see the Camera link window)".into();
                self.link_ui.link_state = LinkState::Down { why: "no answer after the write".into() };
                let network = self.prefs.link == "network";
                // the settings that cut the link, as the definition names them for this link
                let names: Vec<String> = self.schema.camera.link_records.iter().filter(|r| r.link == if network { "network" } else { "usb" } && !r.name.is_empty())
                    .map(|r| r.name.clone()).fold(Vec::new(), |mut v, n| { if !v.contains(&n) { v.push(n); } v });
                let what = match names.split_last() {
                    Some((last, [])) => format!("changes {last}"),
                    Some((last, rest)) => format!("changes {} or {last}", rest.join(", ")),
                    None => "turns the camera's network connection off or changes its USB mode".to_string(),
                };
                let said = format!("The file was sent, but the camera could not be reached for {} afterwards. If the written file {what}, the camera restarted with the link off: check it on the camera, then read the camera again.", duration_words(self.link_timing().timeout_s));
                self.set_camera_report(CameraReport { title: "⚠ Written, but the camera did not answer afterwards".into(), ok: false,
                    lines: failure_lines_with_causes(&text, network, vec![(said, true)], self.read_failed_hint(network).as_deref(), self.diagnostic_causes()), probe: text,
                    retry: Some((JobKind::Verify, None)), offer_usb: network, put_back: !self.link_ui.last_send_skipped_pre_read });
            }
            (JobKind::ReadFtp, Ok((_, text))) => {
                self.link_ui.link_state = LinkState::Up { at: now.clone() };
                let (_, link) = probe_camera(&text);
                let link = link.unwrap_or_else(|| "unknown link".into());
                let src = camset_editor::ftpset::FtpSource::Camera { link: link.clone(), read_at: now.clone() };
                let servers = ftp_servers.unwrap_or_default();
                let server_len = servers.len();
                let open_res = match ftp_bytes {
                    Some(plain) => self.open_ftp_plain_bytes_with_servers(PathBuf::from("FTPSET.DAT"), &plain, src, servers),
                    None => Err("FTP download produced no decrypted data".into()),
                };
                match open_res {
                    Ok(()) => {
                        self.status = format!("Read FTP settings from camera over {link}.");
                        let msg = if server_len > 0 {
                            format!(
                                "Downloaded over {link} at {} with {server_len} live server profile(s) and opened in FTP Settings.",
                                when_words(&now)
                            )
                        } else {
                            format!("Downloaded over {link} at {} and opened in FTP Settings.", when_words(&now))
                        };
                        let report = CameraReport {
                            title: "✔ FTP settings read from camera".into(),
                            ok: true,
                            lines: vec![(msg, false)],
                            probe: text,
                            retry: None,
                            offer_usb: false,
                            put_back: false,
                        };
                        self.link_ui.last_camera_report = Some(report);
                        self.link_ui.camera_report = None;
                    }
                    Err(why) => {
                        self.status = why.clone();
                        self.set_camera_report(CameraReport {
                            title: "✖ Could not read FTP settings from camera".into(),
                            ok: false,
                            lines: vec![(why, true)],
                            probe: text,
                            retry: Some((JobKind::ReadFtp, None)),
                            offer_usb: false,
                            put_back: false,
                        });
                    }
                }
            }
            (JobKind::ReadFtp, Err(text)) => {
                let network = self.prefs.link == "network";
                let own = vec![("The camera's FTP transfer settings could not be read.".into(), true)];
                let lines = failure_lines_with_causes(&text, network, own, self.read_failed_hint(network).as_deref(), self.diagnostic_causes());
                self.status = "Camera: FTP settings were not read (see the Camera link window)".into();
                self.link_ui.link_state = LinkState::Down { why: "not reached".into() };
                self.set_camera_report(CameraReport {
                    title: "✖ FTP settings not read".into(),
                    ok: false,
                    lines,
                    probe: text,
                    retry: Some((JobKind::ReadFtp, None)),
                    offer_usb: false,
                    put_back: false,
                });
            }
            (JobKind::WriteFtp, Ok((_, text))) => {
                self.link_ui.link_state = LinkState::Up { at: now.clone() };
                if let Some(ftp) = &mut self.ftp.ftp_doc {
                    ftp.commit_written();
                }
                self.status = "Camera accepted the FTP transfer settings.".into();
                self.set_camera_report(CameraReport {
                    title: "✔ FTP settings written to camera".into(),
                    ok: true,
                    lines: vec![("The camera accepted the FTP transfer settings.".into(), false)],
                    probe: text,
                    retry: None,
                    offer_usb: false,
                    put_back: false,
                });
            }
            (JobKind::WriteFtp, Err(text)) => {
                let network = self.prefs.link == "network";
                let ftp_msg = ftp_write_failure_line(&text);
                let lines = match ftp_msg {
                    Some(msg) if probe_cause(&text) == Some("upload_refused") => vec![(msg, true)],
                    Some(msg) => failure_lines_with_causes(&text, network, vec![(msg, true)], self.read_failed_hint(network).as_deref(), self.diagnostic_causes()),
                    None => failure_lines_with_causes(
                        &text,
                        network,
                        vec![("The camera did not accept the FTP transfer settings.".into(), true)],
                        self.read_failed_hint(network).as_deref(),
                        self.diagnostic_causes(),
                    ),
                };
                self.status = "Camera: FTP settings were not written (see the Camera link window)".into();
                self.set_camera_report(CameraReport {
                    title: "✖ FTP settings not written".into(),
                    ok: false,
                    lines,
                    probe: text,
                    retry: None,
                    offer_usb: false,
                    put_back: false,
                });
            }
        }
    }

    /// A read is done and may replace file A: open the download, and carry on as "read from the camera" only when
    /// it is the file that opened. A download that does not open leaves file A as it was, says so, and is never
    /// taken as the camera's settings.
    pub(crate) fn finish_read(&mut self, p: PathBuf, text: String, name: String, serial: String, now: String) {
        self.finish_read_for(Src::A, p, text, name, serial, now);
    }

    pub(crate) fn finish_read_b(&mut self, p: PathBuf, text: String, name: String, serial: String, now: String) {
        self.finish_read_for(Src::B, p, text, name, serial, now);
    }

    fn finish_read_for(&mut self, target: Src, p: PathBuf, text: String, name: String, serial: String, now: String) {
        let (model, link) = probe_camera(&text);
        let link = link.unwrap_or_else(|| "unknown link".into());
        let before = self.doc_for(target).map(|d| d.path.file_name().unwrap_or_default().to_string_lossy().to_string());
        let open_res = if target == Src::B {
            self.open_compare_with_source(p.clone(), Source::Camera { link: link.clone(), read_at: now.clone(), camera_name: name.clone(), serial: serial.clone() })
        } else {
            self.open_now(p.clone())
        };
        if let Err(e) = open_res {
            let mut lines = vec![("The camera was reached and its settings were read, but the file it gave could not be opened, so nothing was taken as the camera's settings. Read the camera again.".to_string(), true)];
            lines.push(match before {
                Some(n) => (format!("The file on screen is still {n}. It is not the camera's current state."), true),
                None => ("No file is open.".into(), false),
            });
            if self.expert_tech_details() { lines.push((format!("Details: {e}"), true)); }
            self.status = "Camera: the file read from the camera could not be opened (see the Camera link window)".into();
            self.set_camera_report(CameraReport { title: "✖ The file read from the camera could not be opened".into(), ok: false, lines, probe: text, retry: Some((JobKind::Read, None)), offer_usb: false, put_back: false });
            return;
        }
        let mut lines = Vec::new();
        let mut ok = true;
        let checksum_name = self.doc_for(target).map(|d| Self::header_checksum_name(&d.edited)).unwrap_or_default();
        let expert = self.expert_tech_details();
        let who = self.report_camera(&name, model.as_deref());
        let editable = self.editable_src(target);
        let view_only = self.with_active_src(target, |app| app.view_only_why(false));
        if let Some(d) = self.doc_for_mut(target) {
            d.source = Source::Camera { link: link.clone(), read_at: now.clone(), camera_name: name.clone(), serial: serial.clone() };
            let file_model = d.edited.model();
            let who_label = who.unwrap_or_else(|| "Camera".into());
            let model_mismatch = model.as_deref().filter(|m| *m != file_model);
            let ts = d.edited.timestamp();
            let clock_note = match (stamp_minutes(&ts), stamp_minutes(&now)) {
                (Some(a), Some(b)) => {
                    let diff = (b - a).abs();
                    if diff <= 10 { None }
                    else {
                        Some(format!("The camera's clock and this computer's differ by {}: the file is stamped {}, this computer says {}. The read itself is fine. If the camera's clock is wrong, set its date and time on the camera.", minutes_words(diff), stamp_in_words(&ts, expert), when_words(&now)))
                    }
                }
                _ => Some(format!("The file's time ({ts}) could not be compared with this computer's clock.")),
            };
            if clock_note.is_none() {
                lines.push((format!("{who_label} · {link} · {}", when_words(&ts)), model.is_none()));
            } else {
                lines.push((format!("Connected over {link} to {who_label}."), model.is_none()));
            }
            if let Some(m) = model_mismatch {
                ok = false;
                lines.push((format!("The file names {file_model} but the camera link found {m}."), true));
            }
            if let Some(note) = clock_note {
                lines.push((note, true));
            }
            if !d.edited.header_checksum_ok() {
                ok = false;
                if expert {
                    lines.push((format!("The file looks damaged ({checksum_name} does not match)."), true));
                } else {
                    lines.push(("This settings file appears corrupted or incomplete (its integrity check does not match).".to_string(), true));
                }
            }
            if d.edited.header_checksum_ok() && !editable { lines.push((view_only, true)); }
        }
        if target == Src::A {
            self.apply_open_fold_policy();
            *self.caches.menus_cache.borrow_mut() = Default::default();
        }
        self.status = if target == Src::B && self.doc.is_some() {
            "Your edits stay open as file A; file B is what the camera holds.".into()
        } else {
            format!("Read from {} over {link} at {}", if name.is_empty() { "the camera" } else { &name }, when_words(&now))
        };
        self.link_ui.link_state = LinkState::Up { at: now.clone() };
        if let Some(d) = self.doc_for(target) { self.link_ui.last_camera = Some((now.clone(), d.original.clone())); }
        self.prompt_unlock_if_needed(target);
        let report = CameraReport {
            title: if ok {
                if target == Src::B { "✔ Read into file B from the camera".into() } else { "✔ Read from the camera".into() }
            } else {
                "⚠ Read from the camera, with doubts".into()
            },
            ok,
            lines,
            probe: text,
            retry: None,
            offer_usb: false,
            put_back: false,
        };
        let has_warning = !report.ok || report.lines.iter().any(|(_, warn)| *warn);
        if has_warning {
            self.set_camera_report(report);
        } else {
            self.link_ui.last_camera_report = Some(report);
            self.link_ui.camera_report = None;
        }
    }

    /// The Write window's read of the camera is back. When the camera holds the layout of the file to be written
    /// (`write_check`: the same model and record layout, and the same video system where the block says where it
    /// is), the window lists what the write changes against it;
    /// otherwise the write ends here, with the reason. Either way the read is what the camera holds now.
    fn took_before_write(&mut self, p: PathBuf, text: String, now: String) {
        // the window's Write window, or the page's Write, waits for this read
        let page = self.web_write.is_some();
        let open = matches!(&self.pending, Some((Review::Send, _))) || page;
        let Some(doc) = &self.doc else {
            self.close_write_window();
            if page { self.web_write = Some(WebWrite::Failed("Nothing was written: no file is open in the editor any more.".into())); }
            return;
        };
        let format = doc.edited.format().clone();
        let copy = std::fs::read(&p).unwrap_or_default();
        let fits = write_check(&copy, &doc.edited.to_bytes(), Some(&format));
        let cam = CamSet::parse(&copy, &format).ok();
        if let Some(c) = &cam { self.link_ui.last_camera = Some((now.clone(), c.clone())); }
        match (fits, cam) {
            (Ok(()), Some(cam)) => {
                self.link_ui.before_write = Some(BeforeWrite { came: std::time::Instant::now(), path: p, cam, target: self.current_write_target() });
                // the Write window lists again, now judging every record that differs from what the camera holds too
                if let Some((Review::Send, _)) = &self.pending {
                    self.pending = Some((Review::Send, self.write_issues()));
                }
                if page { self.web_write = Some(WebWrite::Read); }
                self.status = if open { "The camera was read: the Write window lists what the write changes.".into() } else { "The camera was read; nothing was written.".into() };
            }
            (fits, _) => {
                self.close_write_window();
                let (why, retry) = match fits {
                    Err(Wrote::Mismatch(why)) => (format!("{why} The camera's settings are unchanged."), None),
                    _ => ("Nothing was written: the camera's settings came back incomplete, so they could not be compared with the file. Its settings are unchanged; try again.".to_string(), Some((JobKind::BeforeWrite, None))),
                };
                if page { self.web_write = Some(WebWrite::Failed(why.clone())); }
                if open {
                    self.status = "Camera: nothing written (see the Camera link window)".into();
                    self.set_camera_report(CameraReport { title: "✖ Nothing written".into(), ok: false, lines: vec![(why, true)], probe: text, retry, offer_usb: false, put_back: false });
                } else {
                    self.status = why;
                }
            }
        }
    }

    /// Close the Write window, if it is open (and say whether it was).
    pub(crate) fn close_write_window(&mut self) -> bool {
        let open = matches!(&self.pending, Some((Review::Send, _)));
        if open {
            self.pending = None;
            self.review_rev = None;
            self.show_write_safety_tip = false;
        }
        open
    }

    /// (section, id, name) of every record whose bytes differ between two files (header left out), in either file.
    pub(crate) fn record_diff(&self, a: &CamSet, b: &CamSet) -> Vec<(usize, u16, String)> {
        let mut out = Vec::new();
        let name_of = |si: usize, id: u16| {
            self.schema.settings.iter()
                .find(|s| s.id == id && if si == 0 { s.area == "global" } else { s.in_sets })
                .map(|s| s.name.clone()).unwrap_or_else(|| "(unmapped)".into())
        };
        let a_secs = a.physical_sections();
        let b_secs = b.physical_sections();
        for si in 0..a_secs.len().max(b_secs.len()) {
            let x = a_secs.get(si);
            let y = b_secs.get(si);
            if let Some(x) = x {
                for r in x.records() {
                    let other = y.and_then(|y| y.get(r.id));
                    if other.map(|o| o.value != r.value || o.elem_size != r.elem_size || o.count != r.count).unwrap_or(true) {
                        out.push((si, r.id, name_of(si, r.id)));
                    }
                }
            }
            if let Some(y) = y {
                for r in y.records() {
                    if x.and_then(|x| x.get(r.id)).is_none() {
                        out.push((si, r.id, name_of(si, r.id)));
                    }
                }
            }
        }
        out
    }

    /// Whether two files hold the same physical-section records, section by section, with the same values (header and attached card presets left out).
    pub(crate) fn same_records(a: &CamSet, b: &CamSet) -> bool {
        let ax = a.physical_sections();
        let bx = b.physical_sections();
        ax.len() == bx.len() && ax.iter().zip(bx).all(|(x, y)| x.records() == y.records())
    }

    /// The records the camera changes on every load (`ids`, of the live section) of `to`, made `from`'s.
    fn carry_volatile(to: &mut CamSet, from: &CamSet, ids: &[u16]) {
        let (Some(dst), Some(src)) = (to.sections.get_mut(0), from.sections.first()) else { return };
        for id in ids {
            if let (Some(r), Some(o)) = (dst.get_mut(*id), src.get(*id)) {
                if r.elem_size == o.elem_size && r.count == o.count { r.value = o.value.clone(); }
            }
        }
    }

    /// The camera's read-back (`back`, the file `p`) confirmed the write of `sent`: what that means for file A, and the
    /// confirmed report's line on it.
    ///
    /// File A read from the camera starts from the read-back now, as a camera read just now over `link`: the edits the
    /// camera took are edits no longer, and only edits it does not hold stay edits (made while the check ran, or, after
    /// ↩ Put the camera back, the ones on screen). The records the camera changes on every load take the read-back's
    /// values in the file and in the Undo and Redo steps, so they never show as edits. Undo and Redo stay, as after
    /// Save As: a step back is an edit against what the camera holds, and ↩ Put the camera back undoes the write
    /// itself. With no edits left, the journal of unsaved edits goes (`journal_at`, on the next frame).
    ///
    /// A file from disk is unchanged, so its edits stay edits; while they are the ones the camera holds, the counter
    /// and the question before they would be lost say so (`on_camera`).
    fn confirmed_write(&mut self, p: &Path, back: CamSet, link: String, now: &str, mut camera_name: String, mut serial: String) -> Vec<(String, bool)> {
        let src = self.undo_src;
        let who = if src == Src::B { "File B" } else { "File A" };
        let (Some((sent_path, sent)), Some(d)) = (&self.link_ui.sent, self.doc.as_mut()) else { return Vec::new() };
        let body_lim = d.body_section_limit();
        let same = d.edited.physical_sections() == sent.physical_sections();
        let had = d.changes_rc().iter().filter(|&&(si, _)| si < body_lim).count();
        let fits = back.sections.len() == body_lim && back.model() == d.edited.model() && back.layout_signature() == d.signature;
        let undo = if self.link_ui.last_send_skipped_pre_read { "" } else { " ↩ Put the camera back undoes this write." };
        if let Source::Camera { camera_name: prev_name, serial: prev_serial, .. } = &d.source {
            if fits {
                if camera_name.is_empty() { camera_name = prev_name.clone(); }
                if serial.is_empty() { serial = prev_serial.clone(); }
                let volatile = &self.schema.camera.volatile_records;
                if same {
                    for (si, sec) in back.sections.iter().cloned().enumerate() {
                        if si < d.edited.sections.len() {
                            d.edited.sections[si] = sec;
                        }
                    }
                    d.edited.header = back.header.clone();
                } else {
                    Self::carry_volatile(&mut d.edited, &back, volatile);
                }
                for step in self.undo.iter_mut().chain(self.redo.iter_mut()) {
                    if step.src == src {
                        Self::carry_volatile(&mut step.snapshot, &back, volatile);
                    }
                }
                d.signature = back.layout_signature();
                // what the camera holds now is what it wrote: the baseline the edits are judged against, as after a read
                for (si, sec) in back.sections.into_iter().enumerate() {
                    if si < d.baseline.sections.len() {
                        d.baseline.sections[si] = sec.clone();
                    }
                    if si < d.original.sections.len() {
                        d.original.sections[si] = sec;
                    }
                }
                d.baseline.header = back.header.clone();
                d.original.header = back.header;
                d.recovered = 0;   // recovered edits the file as opened did not show: the camera holds them now
                d.path = p.to_path_buf();
                d.source = Source::Camera { link, read_at: now.to_string(), camera_name, serial };
            d.saved = false;
            d.rev = next_open();
            let n = d.changes().len();
            self.caches.history_cache.borrow_mut().clear();
            if self.copy_txn.last_edit.as_ref().is_some_and(|(s, _, _)| *s == src) { self.copy_txn.last_edit = None; }
            if self.link_ui.on_camera.as_ref().is_some_and(|(on_src, ..)| *on_src == src) {
                self.link_ui.on_camera = None;
            }
            let line = match (n, had) {
                (0, 0) => "The camera holds what is on screen.".to_string(),
                (0, _) => format!("Edits applied on camera ({who} updated)."),
                (1, _) => format!("{who} now starts from what the camera holds. 1 edit on screen differs from it: it is not on the camera."),
                (n, _) => format!("{who} now starts from what the camera holds. {n} edits on screen differ from it: they are not on the camera."),
            };
            return vec![(format!("{line}{undo}"), false)];
            }
        }
        if same && had > 0 {
            let name = d.path.file_name().unwrap_or_default().to_string_lossy().to_string();
            self.link_ui.on_camera = Some((src, d.opened, d.rev, sent_path.clone()));
            let edits = if had == 1 { "Your edit is".to_string() } else { format!("Your {had} edits are") };
            return vec![(format!("{edits} on the camera now, but not saved to {name}: Save As… keeps them in a file.{undo}"), false)];
        }
        Vec::new()
    }

    /// The report window for the last camera action.
    pub(crate) fn camera_report_window(&mut self, ctx: &egui::Context) {
        let Some(r) = &self.link_ui.camera_report else { return };
        let mut close = false;
        let (retry, offer_usb, failed) = (r.retry.clone(), r.offer_usb, !r.ok);
        let put_back = self.link_ui.camera_backup.as_ref().filter(|_| r.put_back).map(|(at, _)| when_words(at));
        let (mut do_retry, mut do_connect, mut do_usb, mut do_put_back) = (false, false, false, false);
        let v = ctx.global_style().visuals.clone();
        let color = if r.ok { tone::ok(&v) } else { tone::bad(&v) };
        egui::Window::new("Camera link").collapsible(false).resizable(true).default_width(620.0).default_pos(Self::centered_window_pos(ctx, 620.0, 300.0)).constrain_to(ctx.content_rect()).show(ctx, |ui| {
            modal_window_scope(ui, "camera_report", None, |ui| {
            ui.label(RichText::new(&r.title).size(18.0).strong().color(color));
            ui.add_space(6.0);
            for (text, warn) in &r.lines {
                if *warn { ui.label(RichText::new(text).color(tone::caution(&v))); } else { ui.label(text); }
            }
            ui.add_space(6.0);
            if self.expert_tech_details() {
                let retries = r.probe.lines().filter(|l| l.starts_with("note: connect attempt")).count();
                if retries > 0 && r.ok {
                    ui.label(RichText::new(format!("The link retried {retries} time(s) before connecting; that is normal when the computer's own camera service grabs the camera first.")).small().color(tone::weak(ui.visuals())));
                }
                egui::CollapsingHeader::new("Details from the camera link").show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                        ui.label(RichText::new(if r.probe.trim().is_empty() { "(nothing)" } else { r.probe.trim() }).monospace().small());
                    });
                });
            } else if !r.probe.trim().is_empty() && (!r.ok || r.lines.iter().any(|(_, warn)| *warn)) {
                ui.label(RichText::new(EXPERT_LINK_NOTE).small().color(tone::weak(ui.visuals())));
            }
            let credentials = matches!(probe_cause(&r.probe), Some("credentials_missing" | "credentials_rejected"));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Close").clicked() { close = true; }
                if retry.is_some() && ui.add_enabled(self.link_ui.camera_job.is_none(), egui::Button::new("Try again")).clicked() { do_retry = true; }
                let (label, hover) = if credentials { ("Enter user name and password", "Open Connect to the camera: enter the user name and password set on the camera, and press Save") }
                    else { ("Change connection", "Open Connect to the camera: choose USB or network and find the camera") };
                if failed && ui.button(label).on_hover_text(hover).clicked() { do_connect = true; }
                let switch_usb_hover = self.schema.camera.ui.as_ref()
                    .and_then(|u| u.diagnostics.as_ref())
                    .and_then(|d| d.switch_usb_hover.as_deref())
                    .unwrap_or("Set the link to USB and read the camera");
                if offer_usb && ui.add_enabled(self.link_ui.camera_job.is_none(), egui::Button::new("Switch to USB and read")).on_hover_text(switch_usb_hover).clicked() { do_usb = true; }
                if let Some(at) = &put_back {
                    if ui.add_enabled(self.link_ui.camera_job.is_none(), egui::Button::new(format!("↩ Put the camera back as it was at {at}")))
                        .on_hover_text(format!("Write the camera's settings read at {at}, just before the last write; the camera restarts")).clicked() { do_put_back = true; }
                }
            });
            });
        });
        if close || do_retry || do_connect || do_usb || do_put_back {
            clear_modal_open_marker(ctx, "camera_report");
            self.link_ui.camera_report = None;
        }
        if do_put_back { self.put_camera_back(); }
        if do_retry {
            if let Some((kind, upload)) = retry { let _ = self.retry_job(kind, upload); }
        }
        if do_connect { self.link_ui.show_connect = true; }
        if do_usb {
            self.prefs.link = "usb".into();
            self.prefs.save();
            self.start_camera_job(None);
        }
    }
}

/// Plain-language diagnosis for camera-returned FTP upload warnings.
pub(crate) fn ftp_write_failure_line(text: &str) -> Option<String> {
    if text.contains("SetFTPServerSetting_Result_Invalid") {
        Some("One or more FTP server fields are invalid or exceed the camera's allowed length.".into())
    } else if text.contains("SetFTPServerSetting_Result_DeviceBusy") {
        Some("The camera is busy (an FTP transfer or menu operation may be in progress). Finish or cancel it on the camera and try again.".into())
    } else if text.contains("SetFTPServerSetting_Result_NG") {
        Some("The camera rejected the FTP server configuration. Check Host Name, Port, User Name, Password, and Directory values, then try again.".into())
    } else if text.contains("FTPTransferSetting_Read_Result_NG_password") {
        Some("The camera rejected the FTP transfer encryption password.".into())
    } else if text.contains("FTPTransferSetting_Read_Result_Invalid") {
        Some("The camera rejected this FTP settings file as invalid or meant for a different camera.".into())
    } else if text.contains("FTPTransferSetting_Read_Result_DeviceBusy") {
        Some("The camera is busy (an FTP transfer or menu operation may be in progress). Finish or cancel it on the camera and try again.".into())
    } else if text.contains("FTPTransferSetting_SaveRead_PasswordLengthOverMax") {
        Some("The FTP transfer encryption password exceeds the camera's maximum length.".into())
    } else if text.contains("FTPTransferSetting_SaveRead_PasswordIncludesInvalidCharacter") {
        Some("The FTP transfer encryption password contains a character the camera does not allow.".into())
    } else if text.contains("FTPTransferSetting_Read_Result_NG") {
        Some("The camera refused the FTP settings file during validation. Check any edited server fields (or try leaving Server Password blank, as Sony cameras omit server passwords from FTP setting files), leave the camera on the shooting screen, and make sure a memory card is inserted.".into())
    } else {
        None
    }
}

/// What a camera job's report says with the definition's link timing and words: a gap between the clocks, the
/// hints after a failed read and after a write the camera did not answer, the records it changes on every load.
#[cfg(test)]
mod link_report_tests {
    use super::*;
    use crate::test_support::{done, sample_app};

    /// A camera whose clock is off (12 hours after a reset) still gives a read that counts: the report says the gap
    /// as a caution and stays "✔", since the helper has just made the download.
    #[test]
    fn a_clock_gap_is_a_caution_not_a_doubt() {
        assert_eq!((minutes_words(35), minutes_words(720), minutes_words(1), minutes_words(2 * 1440 + 180)), ("35 minutes".into(), "12 hours".into(), "1 minute".into(), "2 days and 3 hours".into()));
        let (mut app, dir, user) = sample_app("clock", None);
        let f = dir.join("CAMSET01.DAT");
        let text = "found: ILCE-1M2 via IP at 192.0.2.1 (SSH)\nCamera: network 192.0.2.1 (authenticated)\nmodel: ILCE-1M2\n".to_string();
        // the sample's stamp against a clock twelve hours later than it
        let ts = app.doc.as_ref().unwrap().edited.timestamp();
        let later = stamp_minutes(&ts).unwrap() + 720;
        let (days, rest) = (later / 1440, later % 1440);
        let now = format!("{}_{:02}{:02}00", &ts[..8], rest / 60, rest % 60);
        let _ = days;
        app.finish_read(f, text, String::new(), String::new(), now);
        let r = app.link_ui.camera_report.as_ref().unwrap();
        assert!(r.ok && r.title.starts_with("✔"), "{} {:?}", r.title, r.lines);
        assert!(r.lines.iter().any(|(l, warn)| *warn && l.contains("differ by 12 hours") && l.contains("The read itself is fine")), "{:?}", r.lines);
        done(&dir, &user);
    }

    /// Link timing, the hints after a failed read and after a write that was not answered, and the note on the
    /// records the camera changes on every load.
    #[test]
    fn link_words_and_timing() {
        let (mut app, dir, user) = sample_app("link", None);
        assert_eq!(app.link_timing(), LinkTiming { read_s: 5, restart_s: 30, poll_s: 8, timeout_s: 180 });
        let job = CameraJob { timing: LinkTiming { read_s: 7, restart_s: 113, poll_s: 4, timeout_s: 300 }, ..CameraJob::finished(JobKind::Read, Err(String::new()), None) };
        assert!(job.progress().1.starts_with("Usually about 7 seconds"));
        // a write: leave the camera on for its restart and then the usual read
        let send = CameraJob { kind: JobKind::Send, ..job };
        assert!(send.progress().1.contains("Keep the camera on until the restart check finishes (~two minutes)"), "{}", send.progress().1);
        assert_eq!((duration_words(60), duration_words(180), duration_words(90), duration_words(1)), ("a minute".into(), "three minutes".into(), "90 seconds".into(), "1 second".into()));
        // a read that failed with no cause named: the definition's words for the link
        app.prefs.link = "usb".into();
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Read, Err("no camera\n".into()), None));
        app.poll_camera_job();
        let lines = &app.link_ui.camera_report.as_ref().unwrap().lines;
        assert!(lines.iter().any(|(l, _)| l.contains("USB Connection Mode on PC Remote")), "{lines:?}");
        // a write the camera did not answer after: the settings that cut the link, by the definition's names
        app.prefs.link = "network".into();
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Verify, Err(String::new()), None));
        app.poll_camera_job();
        let lines = &app.link_ui.camera_report.as_ref().unwrap().lines;
        assert!(lines.iter().any(|(l, _)| l.contains("for three minutes afterwards. If the written file changes Wired LAN Connect, Wi-Fi Connect or Remote Shooting,")), "{lines:?}");
        // the read-back differs only in a record the camera changes on every load
        let sample = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
        let mut back = sample.clone();
        let id = app.schema.camera.volatile_records[0];
        back.sections[0].get_mut(id).unwrap().value[0] ^= 1;
        let p = dir.join("verify.DAT");
        std::fs::write(&p, back.to_bytes()).unwrap();
        // plain words outside Expert mode, the definition's own in Expert mode
        app.link_ui.sent = Some((dir.join("SEND.DAT"), sample.clone()));
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Verify, Ok((p.clone(), String::new())), None));
        app.poll_camera_job();
        let lines = &app.link_ui.camera_report.as_ref().unwrap().lines;
        assert!(lines.iter().any(|(l, _)| l == "Only 1 startup-reset value differs; all other settings match."), "{lines:?}");
        app.prefs.expert = true;
        app.link_ui.sent = Some((dir.join("SEND.DAT"), sample));
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Verify, Ok((p, String::new())), None));
        app.poll_camera_job();
        app.prefs.expert = false;
        let lines = &app.link_ui.camera_report.as_ref().unwrap().lines;
        assert!(lines.iter().any(|(l, _)| l == "Only the 1 load toggle flag(s) differ, which flip on every load: the camera holds what was written."), "{lines:?}");
        done(&dir, &user);
        // without them: the link's usual times and the editor's own words
        let (mut app, dir, user) = sample_app("link_bare", Some(|v| {
            let c = v["camera"].as_object_mut().unwrap();
            c.remove("link_timing");
            for k in ["read_failed_usb", "read_failed_network", "volatile_note"] { c["text"].as_object_mut().unwrap().remove(k); }
        }));
        assert_eq!(app.link_timing(), LinkTiming::default());
        assert!(app.read_failed_hint(true).is_none());
        app.prefs.link = "usb".into();
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Read, Err("no camera\n".into()), None));
        app.poll_camera_job();
        assert!(app.link_ui.camera_report.as_ref().unwrap().lines.iter().any(|(l, _)| l.contains("set to remote control over USB")));
        done(&dir, &user);
    }

    /// `record_diff` compares both sent and read-back records (catching extra records in read-back and extra/missing
    /// sections), and `JobKind::Verify` never confirms a read-back whose section count differs.
    #[test]
    fn record_diff_and_verify_check_both_files_and_section_counts() {
        let (mut app, dir, user) = sample_app("diff_sym", None);
        let sent = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
        let mut extra_rec = sent.clone();
        let unused_id = (0x8000u16..0xffff).find(|id| sent.sections[0].get(*id).is_none()).unwrap();
        extra_rec.sections[0].push(crate::camset::Record { id: unused_id, elem_size: 1, count: 1, value: vec![1].into() });
        let diffs = app.record_diff(&sent, &extra_rec);
        assert!(diffs.iter().any(|(si, id, _)| *si == 0 && *id == unused_id), "{diffs:?}");

        let p = dir.join("verify_extra_rec.DAT");
        std::fs::write(&p, extra_rec.to_bytes()).unwrap();
        app.link_ui.sent = Some((dir.join("SEND.DAT"), sent.clone()));
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Verify, Ok((p, String::new())), None));
        app.poll_camera_job();
        assert_eq!(app.link_ui.camera_report.as_ref().map(|r| r.title.as_str()), Some("⚠ Camera differs from what was written"));

        // truncated read-back sections (even with volatile record present) must never confirm
        let mut trunc = sent.clone();
        trunc.sections.pop();
        let trunc_empty = {
            let mut t = sent.clone();
            t.sections.push(crate::camset::Section::new(Vec::new()));
            t
        };
        let p2 = dir.join("verify_extra_sec.DAT");
        std::fs::write(&p2, trunc_empty.to_bytes()).unwrap();
        app.link_ui.sent = Some((dir.join("SEND.DAT"), sent.clone()));
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Verify, Ok((p2, String::new())), None));
        app.poll_camera_job();
        let r = app.link_ui.camera_report.as_ref().unwrap();
        assert!(!r.ok && r.title.starts_with("⚠") && r.lines.iter().any(|(l, _)| l.contains("read back")), "{:?}", r.lines);
        assert!(!app.record_diff(&sent, &trunc).is_empty());
        done(&dir, &user);
    }

    #[test]
    fn clean_read_stays_quiet_without_modal_even_outside_expert_mode() {
        use crate::status::{classify_status, StatusTone};
        let (mut app, dir, user) = sample_app("quiet_clean_read", None);
        let p = dir.join("read_clean.DAT");
        std::fs::copy(dir.join("CAMSET01.DAT"), &p).unwrap();
        app.prefs.expert = false;
        app.prefs.expert_quiet_link = false;
        let model = app.doc.as_ref().unwrap().edited.model();
        let ts = app.doc.as_ref().unwrap().edited.timestamp();
        let probe = format!("found: {model} via USB\nCamera: USB\nmodel: {model}\n");
        app.finish_read(p, probe, "Studio".into(), String::new(), ts);
        assert!(app.link_ui.camera_report.is_none(), "clean read should not pop a blocking modal");
        let rep = app.link_ui.last_camera_report.as_ref().expect("last report retained for pill click");
        assert!(rep.ok && rep.lines.iter().all(|(_, w)| !w), "{:?}", rep.lines);
        assert_eq!(rep.lines.len(), 1, "clean read report uses one concise line: {:?}", rep.lines);
        assert_eq!(classify_status(&app.status), StatusTone::Ok);
        done(&dir, &user);
    }

    #[test]
    fn quiet_link_suppresses_popups_but_preserves_last_report_and_status() {
        use crate::status::{classify_status, StatusTone};
        let (mut app, dir, user) = sample_app("quiet_link", None);
        let p = dir.join("read_back.DAT");
        std::fs::copy(dir.join("CAMSET01.DAT"), &p).unwrap();

        app.prefs.expert = true;
        app.prefs.expert_quiet_link = true;
        app.sync_expert_state();

        // Failed read: no popup opened, concise status set without "see the Camera link window", last report saved.
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Read, Err("cause: no_camera\n".into()), None));
        app.poll_camera_job();
        assert!(app.link_ui.camera_report.is_none(), "quiet link must suppress failure popup");
        assert!(app.link_ui.last_camera_report.is_some());
        assert!(!app.status.contains("Camera link window"), "{}", app.status);
        assert_eq!(classify_status(&app.status), StatusTone::Bad);
        app.log_status();
        assert!(app.toast.is_none(), "quiet link failure must not pop warning toast");

        // Clicking status pill restores the stored Camera link report on demand.
        app.open_last_camera_report();
        assert!(app.link_ui.camera_report.as_ref().is_some_and(|r| !r.ok));
        app.link_ui.camera_report = None;

        // Successful read: no confirmation popup, last report updated as ok, status classified green/Ok.
        let model = app.doc.as_ref().unwrap().edited.model();
        let probe = format!("found: {model} via USB\nCamera: USB\nmodel: {model}\n");
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Read, Ok((p, probe)), None));
        app.poll_camera_job();
        assert!(app.link_ui.camera_report.is_none(), "quiet link must suppress success popup");
        let rep = app.link_ui.last_camera_report.as_ref().expect("last report stored");
        assert!(rep.ok, "expected ok=true report, got title={:?} lines={:?} status={:?}", rep.title, rep.lines, app.status);
        assert_eq!(classify_status(&app.status), StatusTone::Ok);

        // Turning quiet-link off restores normal popups immediately.
        app.prefs.expert_quiet_link = false;
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Read, Err("no camera\n".into()), None));
        app.poll_camera_job();
        assert!(app.link_ui.camera_report.is_some());

        done(&dir, &user);
    }

    #[test]
    fn ftp_write_failure_translates_warnings_to_plain_words() {
        for (probe, expect) in [
            ("cause: upload_refused\nsetftpserver: SetFTPServerSetting_Result_NG\n", "Host Name, Port, User Name, Password, and Directory"),
            ("cause: upload_refused\nsetftpserver: SetFTPServerSetting_Result_Invalid\n", "allowed length"),
            ("cause: upload_refused\nsetftpserver: SetFTPServerSetting_Result_DeviceBusy\n", "camera is busy"),
            ("cause: upload_refused\nuploadftp: FTPTransferSetting_Read_Result_NG\n", "during validation"),
            ("cause: upload_refused\nuploadftp: FTPTransferSetting_Read_Result_NG_password\n", "encryption password"),
            ("cause: upload_refused\nuploadftp: FTPTransferSetting_Read_Result_Invalid\n", "different camera"),
            ("cause: upload_refused\nuploadftp: FTPTransferSetting_Read_Result_DeviceBusy\n", "camera is busy"),
            ("uploadftp: FTPTransferSetting_SaveRead_PasswordLengthOverMax\n", "maximum length"),
            ("uploadftp: FTPTransferSetting_SaveRead_PasswordIncludesInvalidCharacter\n", "does not allow"),
        ] {
            let line = ftp_write_failure_line(probe).expect(probe);
            assert!(line.contains(expect), "{probe} -> {line}");
            assert!(!line.contains("SDK") && !line.contains("CrWarning"), "{line}");
        }
        assert!(ftp_write_failure_line("cause: no_answer\n").is_none());

        let (mut app, dir, user) = sample_app("ftp_write_report", None);
        app.link_ui.camera_job = Some(CameraJob::finished(
            JobKind::WriteFtp,
            Err("cause: upload_refused\nuploadftp: FTPTransferSetting_Read_Result_NG\n".into()),
            None,
        ));
        app.poll_camera_job();
        let rep = app.link_ui.camera_report.as_ref().expect("report opened");
        assert!(!rep.ok);
        assert_eq!(rep.lines.len(), 1, "should not duplicate generic upload_refused line: {:?}", rep.lines);
        assert!(rep.lines[0].1 && rep.lines[0].0.contains("during validation"), "{:?}", rep.lines);
        done(&dir, &user);
    }
}

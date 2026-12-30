//! Encrypted Sony FTP settings (`FTPSET.DAT`) editor UI and modal dialogs.

use crate::*;
use camset_editor::ftpset::{
    decrypt_case, ephemeral_password, is_case_file, wipe_string, FtpDoc, FtpFieldKind, FtpFieldView, FtpSource,
    LiveFtpServer,
};
use camset_editor::schema::FtpRecordDef;
use std::collections::BTreeMap;

/// Password prompt when opening an encrypted `CASE` file from disk or drag-and-drop.
pub(crate) struct FtpUnlockModal {
    pub(crate) path: PathBuf,
    pub(crate) bytes: Vec<u8>,
    pub(crate) password: String,
    pub(crate) error: String,
    pub(crate) focused: bool,
}

impl Drop for FtpUnlockModal {
    fn drop(&mut self) {
        wipe_string(&mut self.password);
        camset_editor::ftpset::wipe_bytes(&mut self.bytes);
    }
}

/// Password confirmation prompt before choosing where to save an encrypted `FTPSET.DAT`.
pub(crate) struct FtpSaveModal {
    pub(crate) password: String,
    pub(crate) confirm: String,
    pub(crate) error: String,
    pub(crate) focused: bool,
}

impl Drop for FtpSaveModal {
    fn drop(&mut self) {
        wipe_string(&mut self.password);
        wipe_string(&mut self.confirm);
    }
}

impl App {
    /// Look up optional record definitions (`camera.ftp_records`) for `model` without borrowing `self.ftp.ftp_doc`.
    fn ftp_record_defs_for_model(&self, model: &str) -> &BTreeMap<String, FtpRecordDef> {
        if self.schema.camera.model.as_deref() == Some(model)
            && !self.schema.camera.ftp_records.is_empty()
        {
            return &self.schema.camera.ftp_records;
        }
        self.defs
            .in_use()
            .find(|s| s.model == model && !s.camera.ftp_records.is_empty())
            .map_or(&self.schema.camera.ftp_records, |s| &s.camera.ftp_records)
    }

    /// Look up optional record definitions (`camera.ftp_records`) matching the open FTP document.
    pub(crate) fn ftp_record_defs(&self, ftp: &FtpDoc) -> &BTreeMap<String, FtpRecordDef> {
        self.ftp_record_defs_for_model(&ftp.edited.model())
    }

    /// Prompt for the password to decrypt `bytes` (never saved or logged) and open the FTP editor.
    pub(crate) fn open_ftp_bytes(&mut self, path: PathBuf, bytes: Vec<u8>) {
        self.ftp.ftp_unlock = Some(FtpUnlockModal {
            path,
            bytes,
            password: String::new(),
            error: String::new(),
            focused: false,
        });
    }

    /// If `path` is a Sony `CASE` encrypted file, queue the unlock prompt; returns `Ok(true)` if handled.
    pub(crate) fn maybe_open_ftp(&mut self, path: &Path) -> Result<bool, std::io::Error> {
        let bytes = camset_editor::schema::read_bytes_bounded(path, camset_editor::schema::MAX_DAT_BYTES)?;
        if is_case_file(&bytes) {
            self.open_ftp_bytes(path.to_path_buf(), bytes);
            return Ok(true);
        }
        Ok(false)
    }

    /// Decrypt `bytes` with `password` and open the resulting `FtpDoc` in `View::Ftp`.
    pub(crate) fn unlock_ftp_bytes(
        &mut self,
        path: PathBuf,
        bytes: &[u8],
        password: &str,
        source: FtpSource,
    ) -> Result<(), String> {
        let mut plain = decrypt_case(bytes, password).map_err(|e| e.to_string())?;
        let res = self.open_ftp_plain_bytes(path, &plain, source);
        camset_editor::ftpset::wipe_bytes(&mut plain);
        res
    }

    /// Open already-decrypted inner `SONY1` payload bytes as `self.ftp.ftp_doc`.
    pub(crate) fn open_ftp_plain_bytes(
        &mut self,
        path: PathBuf,
        plain: &[u8],
        source: FtpSource,
    ) -> Result<(), String> {
        self.open_ftp_plain_bytes_with_servers(path, plain, source, Vec::new())
    }

    /// Open already-decrypted inner `SONY1` payload bytes alongside optional live camera server profiles.
    pub(crate) fn open_ftp_plain_bytes_with_servers(
        &mut self,
        path: PathBuf,
        plain: &[u8],
        source: FtpSource,
        servers: Vec<LiveFtpServer>,
    ) -> Result<(), String> {
        let opened = self.defs.open(plain, false).map_err(|e| {
            format!(
                "The password was accepted, but this file is not a recognized Sony FTP settings file: {}",
                self.load_words(&path, &LoadError::Parse(e))
            )
        })?;
        // Adopt camera definition if no CAMSET.DAT is currently active so server/record context is populated.
        if self.doc.is_none() {
            self.adopt(opened.def);
        }
        let mut doc = FtpDoc::from_camset(path.clone(), source, opened.set);
        if !servers.is_empty() {
            doc = doc.with_live_servers(servers);
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let count = doc.server_count();
        self.status = if doc.has_live_servers() {
            format!("Opened encrypted FTP settings ({name}, {count} live server profiles)")
        } else if count > 0 {
            format!("Opened encrypted FTP settings ({name}, {count} server slots)")
        } else {
            format!("Opened encrypted FTP settings ({name})")
        };
        self.ftp.ftp_doc = Some(doc);
        self.ftp.ftp_server = 0;
        self.ftp.ftp_reveal_all = false;
        self.ftp.ftp_revealed.clear();
        self.ftp.ftp_live_revealed.clear();
        self.ftp.ftp_job_servers.clear();
        self.ftp.ftp_write_confirm = false;
        self.mode = Mode::Edit;
        self.view = View::Ftp;
        Ok(())
    }

    /// Close the open FTP settings file and wipe any transient FTP passwords.
    pub(crate) fn close_ftp(&mut self) {
        self.ftp.ftp_doc = None;
        self.ftp.ftp_server = 0;
        self.ftp.ftp_reveal_all = false;
        self.ftp.ftp_revealed.clear();
        self.ftp.ftp_live_revealed.clear();
        self.ftp.ftp_job_servers.clear();
        self.ftp.ftp_write_confirm = false;
        self.ftp.ftp_unlock = None;
        self.ftp.ftp_save_prompt = None;
        if let Some(mut pw) = self.ftp.ftp_save_pw.take() {
            wipe_string(&mut pw);
        }
        if self.view == View::Ftp {
            self.view = View::Main;
        }
    }

    /// Open `path` directly as an encrypted `CASE` FTP settings file without bypassing unsaved-edit guards.
    pub(crate) fn open_ftp_file_now(&mut self, path: &Path) {
        match self.maybe_open_ftp(path) {
            Ok(true) => {}
            Ok(false) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                self.status = format!("{name} is not an encrypted Sony FTP settings file (FTPSET.DAT).");
            }
            Err(e) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                self.status = format!("Could not read {name}: {}", io_words(&e, false));
            }
        }
    }

    /// Save the open FTP document encrypted with `password` to `dest` (`0600` on Unix).
    pub(crate) fn save_ftp_to(&mut self, dest: &Path, password: &str) -> Result<(), String> {
        if dest.parent().is_some_and(Self::is_own_folder) {
            return Err("Those folders hold the editor's backups; save to another folder".into());
        }
        let Some(ftp) = &mut self.ftp.ftp_doc else {
            return Err("No FTP settings file is open.".into());
        };
        let encrypted = ftp.encrypt_to_bytes(password)?;
        write_private_bytes(dest, &encrypted)
            .map_err(|e| format!("Could not save {}: {}", dest.display(), io_words(&e, true)))?;
        ftp.original = ftp.edited.clone();
        ftp.path = dest.to_path_buf();
        ftp.rev = ftp.rev.wrapping_add(1);
        let name = dest.file_name().unwrap_or_default().to_string_lossy().to_string();
        self.status = format!("Saved encrypted FTP settings to {name}");
        Ok(())
    }

    /// Trigger reading encrypted FTP transfer settings from the connected camera (guarding unsaved FTP edits).
    pub(crate) fn start_read_ftp(&mut self) {
        self.guard(Replace::ReadFtp);
    }

    /// Encrypt changed general FTP settings and/or stage edited live FTP server profiles for upload to the camera.
    pub(crate) fn start_write_ftp(&mut self) {
        if self.link_ui.camera_job.is_some() {
            self.status = "The camera link is busy: wait for the current camera action to finish, then try again.".into();
            return;
        }
        let Some(ftp) = &self.ftp.ftp_doc else {
            self.status = "No FTP settings file is open.".into();
            return;
        };
        let staged_servers = if ftp.has_live_servers() {
            if let Err(why) = ftp.validate_changed_servers(self.schema.camera.ftp_server.as_ref()) {
                self.status = why;
                return;
            }
            let general_changed = ftp.general_changed_count() > 0;
            let changed_servers: Vec<LiveFtpServer> = ftp.changed_live_servers().into_iter().cloned().collect();
            if !general_changed && changed_servers.is_empty() {
                self.status = "No FTP edits to write to the camera.".into();
                return;
            }
            if !general_changed {
                self.ftp.ftp_job_servers = changed_servers;
                self.run_job(JobKind::WriteFtp, None, None, None);
                return;
            }
            changed_servers
        } else {
            Vec::new()
        };
        let mut pw = ephemeral_password();
        let encrypted = match ftp.encrypt_to_bytes(&pw) {
            Ok(b) => b,
            Err(why) => {
                wipe_string(&mut pw);
                self.status = format!("Could not prepare FTP settings for camera write: {why}");
                return;
            }
        };
        let dir = Self::camera_dir();
        let _ = std::fs::create_dir_all(&dir);
        let tmp_path = dir.join(format!("ftp_upload_{}.DAT", file_stamp()));
        if let Err(e) = write_private_bytes(&tmp_path, &encrypted) {
            wipe_string(&mut pw);
            self.status = format!("Could not write temporary FTP file: {}", io_words(&e, true));
            return;
        }
        self.ftp.ftp_job_pw = Some(pw);
        self.ftp.ftp_job_servers = staged_servers;
        self.run_job(JobKind::WriteFtp, Some(tmp_path), None, None);
    }

    /// Open the FTP encryption-password & save prompt modal.
    pub(crate) fn open_ftp_save_prompt(&mut self) {
        self.ftp.ftp_save_prompt = Some(FtpSaveModal {
            password: String::new(),
            confirm: String::new(),
            error: String::new(),
            focused: false,
        });
    }

    /// Render the `View::Ftp` editor page.
    pub(crate) fn ftp_page(&mut self, ui: &mut egui::Ui) {
        let Some(ftp) = self.ftp.ftp_doc.as_ref() else {
            ui.vertical_centered(|ui| {
                ui.add_space(36.0);
                ui.heading("FTP Transfer Settings");
                ui.add_space(8.0);
                ui.label("Open an encrypted FTPSET.DAT file or read the camera's live internal FTP settings directly from camera memory (no file on the memory card needed).");
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button("Open FTPSET.DAT…").clicked() {
                        self.ask(ui.ctx(), DialogKind::OpenFtp, None);
                    }
                    if self.have_helper()
                        && ui.add_enabled(self.link_ui.camera_job.is_none(), egui::Button::new("⬇ Read FTP from camera")).clicked()
                    {
                        self.start_read_ftp();
                    }
                });
            });
            return;
        };

        let server_count = ftp.server_count_for(self.schema.camera.ftp_server.as_ref());
        let active_slot = if server_count > 0 && self.ftp.ftp_server >= server_count { 0 } else { self.ftp.ftp_server };
        let has_live_servers = ftp.has_live_servers();
        let edits = ftp.changed_count();
        let name = ftp.path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let model = ftp.edited.model();
        let firmware = ftp.edited.firmware();
        let rec_count = ftp.records().len();
        let server_tabs: Vec<(usize, String, usize)> = (0..server_count)
            .map(|slot| (slot, ftp.server_summary(slot), ftp.slot_changed_count(slot)))
            .collect();
        let defs = self.ftp_record_defs_for_model(&model);
        let server_fields = if server_count > 0 && !has_live_servers {
            ftp.server_fields(active_slot, defs)
        } else {
            Vec::new()
        };
        let general = ftp.general_fields(defs);
        self.ftp.ftp_server = active_slot;

        let helper = self.have_helper();
        let busy = self.link_ui.camera_job.is_some();

        ui.horizontal_wrapped(|ui| {
            ui.heading("FTP Settings");
            ui.add_space(6.0);
            ui.label(RichText::new(name).strong());
            ui.label(
                RichText::new(if self.expert_tech_details() {
                    format!("{model} · firmware {firmware} · {rec_count} record(s)")
                } else {
                    format!("{model} · firmware {firmware}")
                })
                .small()
                .color(tone::weak(ui.visuals())),
            );
            if edits > 0 {
                ui.label(RichText::new(format!("{EDIT_MARK} {edits} edit(s)")).color(tone::edit(ui.visuals())).strong());
            }
        });

        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Save Encrypted As…")
                .on_hover_text("Choose an encryption password and save as an encrypted Sony FTP settings file (FTPSET.DAT)")
                .clicked()
            {
                self.open_ftp_save_prompt();
            }
            if helper {
                if ui.add_enabled(!busy, egui::Button::new("⬇ Read FTP from camera"))
                    .on_hover_text("Download the camera's live internal FTP transfer settings directly from memory (no file on the memory card needed)")
                    .clicked()
                {
                    self.start_read_ftp();
                }
                if ui.add_enabled(!busy, egui::Button::new("⬆ Write FTP to camera…"))
                    .on_hover_text("Send these FTP transfer settings to the connected camera (without rebooting)")
                    .clicked()
                {
                    self.ftp.ftp_write_confirm = true;
                }
            }
            if ui.add_enabled(edits > 0, egui::Button::new("Revert all"))
                .on_hover_text("Undo all edits made to this FTP file")
                .clicked()
            {
                if let Some(d) = &mut self.ftp.ftp_doc {
                    d.revert_all();
                    self.status = "Reverted all FTP edits".into();
                }
            }
            if ui.button("Close FTP").clicked() {
                self.guard(Replace::CloseFtp);
                return;
            }
            ui.separator();
            ui.checkbox(&mut self.ftp.ftp_reveal_all, "Reveal masked fields")
                .on_hover_text("Sensitive fields (credentials and long paths) are masked by default");
        });

        ui.label(
            RichText::new("CASE password decryption keys and passwords stay in memory only and are never saved to disk or logs.")
                .small()
                .color(tone::weak(ui.visuals())),
        );
        ui.separator();

        if server_count > 0 {
            ui.label(RichText::new(format!("FTP Server Profiles ({server_count} slots)")).strong());
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (slot, summary, slot_edits) in &server_tabs {
                    let label = if *slot_edits > 0 {
                        format!("Server {}: {} ({slot_edits})", slot + 1, summary)
                    } else {
                        format!("Server {}: {}", slot + 1, summary)
                    };
                    let selected = self.ftp.ftp_server == *slot;
                    let text = if *slot_edits > 0 {
                        RichText::new(label).color(tone::edit(ui.visuals()))
                    } else {
                        RichText::new(label)
                    };
                    if ui.selectable_label(selected, text).clicked() {
                        self.ftp.ftp_server = *slot;
                    }
                }
            });
            ui.add_space(8.0);
            if has_live_servers {
                self.ftp_live_server_grid(ui, self.ftp.ftp_server);
            } else {
                ui.label(
                    RichText::new("Encrypted server credentials in an FTPSET.DAT backup file cannot be viewed or edited directly. Use Read FTP from camera to view and edit live server profiles.")
                        .small()
                        .color(tone::weak(ui.visuals())),
                );
                ui.add_space(4.0);
                self.ftp_fields_grid(ui, "ftp_server_grid", &server_fields);
            }
            ui.add_space(10.0);
        }

        if !general.is_empty() {
            egui::CollapsingHeader::new(RichText::new(format!("General FTP Settings ({})", general.len())).strong())
                .default_open(server_count == 0)
                .show(ui, |ui| {
                    self.ftp_fields_grid(ui, "ftp_general_grid", &general);
                });
        }
    }

    /// Render the editable 12-field live FTP server form for server slot `slot`.
    fn ftp_live_server_grid(&mut self, ui: &mut egui::Ui, slot: usize) {
        enum LiveRow<'a> {
            Text {
                key: &'static str,
                label: &'a str,
                val: &'a str,
                max_bytes: Option<usize>,
                sensitive: bool,
                enabled: bool,
                note: Option<(&'a str, bool)>,
            },
            Port {
                key: &'static str,
                label: &'a str,
                val: u16,
            },
            Bool {
                key: &'static str,
                label: &'a str,
                val: bool,
            },
            Choice {
                key: &'static str,
                label: &'a str,
                val: u8,
                choices: &'a [(u64, String)],
            },
        }

        let Some((cur, orig)) = self.ftp.ftp_doc.as_ref().and_then(|d| {
            Some((d.live_servers.get(slot)?.clone(), d.original_servers.get(slot)?.clone()))
        }) else {
            return;
        };
        let reveal_all = self.ftp.ftp_reveal_all;
        let changed = cur.changed_fields(&orig);
        let has_edits = !changed.is_empty();
        let is_changed = |k: &str| changed.contains(&k);

        let mut revert_server_cmd = false;
        let mut set_text_cmd: Option<(&'static str, String)> = None;
        let mut set_uint_cmd: Option<(&'static str, u64)> = None;
        let mut set_flag_cmd: Option<(&'static str, bool)> = None;
        let mut revert_field_cmd: Option<&'static str> = None;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Server {} (ID {})", slot + 1, cur.server_id))
                    .small()
                    .color(tone::weak(ui.visuals())),
            );
            if has_edits && ui.small_button(format!("↩ Revert server {}", slot + 1)).clicked() {
                revert_server_cmd = true;
            }
        });
        ui.add_space(4.0);

        let pw_note = if cur.password_exists && cur.password.is_empty() {
            Some(if has_edits {
                ("Required before writing edits (camera omits saved passwords)", true)
            } else {
                ("Not read from camera — enter if changing this server", false)
            })
        } else {
            None
        };
        let ftp_spec = self.schema.camera.ftp_server.as_ref();
        let lim = ftp_spec.map(|s| &s.limits);
        let empty_choices: &[(u64, String)] = &[];
        let rows = [
            LiveRow::Text { key: "display_name", label: "Display Name", val: &cur.display_name, max_bytes: lim.and_then(|l| l.display_name), sensitive: false, enabled: true, note: None },
            LiveRow::Text { key: "host_name", label: "Host Name", val: &cur.host_name, max_bytes: lim.and_then(|l| l.host_name), sensitive: false, enabled: true, note: None },
            LiveRow::Port { key: "port", label: "Port No", val: cur.port },
            LiveRow::Text { key: "user_name", label: "User Name", val: &cur.user_name, max_bytes: lim.and_then(|l| l.user_name), sensitive: true, enabled: true, note: None },
            LiveRow::Bool { key: "password_exists", label: "Use Password", val: cur.password_exists },
            LiveRow::Text { key: "password", label: "Password", val: &cur.password, max_bytes: lim.and_then(|l| l.password), sensitive: true, enabled: cur.password_exists, note: pw_note },
            LiveRow::Choice { key: "passive_mode", label: "Passive Mode", val: cur.passive_mode, choices: ftp_spec.map_or(empty_choices, |s| s.passive_mode.as_slice()) },
            LiveRow::Text { key: "destination_dir", label: "Destination Directory", val: &cur.destination_dir, max_bytes: lim.and_then(|l| l.destination_dir), sensitive: false, enabled: true, note: None },
            LiveRow::Choice { key: "secure_protocol", label: "Secure Protocol", val: cur.secure_protocol, choices: ftp_spec.map_or(empty_choices, |s| s.secure_protocol.as_slice()) },
            LiveRow::Choice { key: "directory_hierarchy", label: "Directory Hierarchy", val: cur.directory_hierarchy, choices: ftp_spec.map_or(empty_choices, |s| s.directory_hierarchy.as_slice()) },
            LiveRow::Choice { key: "overwrite", label: "Same File Name", val: cur.overwrite, choices: ftp_spec.map_or(empty_choices, |s| s.overwrite.as_slice()) },
            LiveRow::Choice { key: "root_cert_error", label: "Root Certificate Error", val: cur.root_cert_error, choices: ftp_spec.map_or(empty_choices, |s| s.root_cert_error.as_slice()) },
        ];

        egui::Grid::new(("ftp_live_server_grid", slot))
            .num_columns(3)
            .striped(true)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                for row in &rows {
                    let (key, label) = match row {
                        LiveRow::Text { key, label, .. }
                        | LiveRow::Port { key, label, .. }
                        | LiveRow::Bool { key, label, .. }
                        | LiveRow::Choice { key, label, .. } => (*key, *label),
                    };
                    let row_changed = is_changed(key);
                    ui.label(if row_changed {
                        RichText::new(label).color(tone::edit(ui.visuals()))
                    } else {
                        RichText::new(label)
                    });

                    match *row {
                        LiveRow::Text { key, val, max_bytes, sensitive, enabled, note, .. } => {
                            let is_revealed = reveal_all || self.ftp.ftp_live_revealed.contains(&(slot, key.to_string()));
                            let mut buf = val.to_string();
                            ui.horizontal(|ui| {
                                let resp = ui.add_enabled(
                                    enabled,
                                    egui::TextEdit::singleline(&mut buf)
                                        .id_salt(("ftp_live_txt", slot, key))
                                        .password(sensitive && !is_revealed)
                                        .desired_width(280.0),
                                );
                                if enabled && resp.changed() && buf != val {
                                    set_text_cmd = Some((key, buf.clone()));
                                }
                                wipe_string(&mut buf);
                                if sensitive {
                                    let eye = if is_revealed { "Hide" } else { "Show" };
                                    if ui
                                        .add_enabled(enabled, egui::Button::new(eye).small())
                                        .on_hover_text("Toggle showing this masked field")
                                        .clicked()
                                    {
                                        let rkey = (slot, key.to_string());
                                        if !self.ftp.ftp_live_revealed.remove(&rkey) {
                                            self.ftp.ftp_live_revealed.insert(rkey);
                                        }
                                    }
                                }
                                let len_label = match max_bytes {
                                    Some(max) => format!("{}/{max} chars", val.len()),
                                    None => format!("{} chars", val.len()),
                                };
                                ui.label(
                                    RichText::new(len_label)
                                        .small()
                                        .color(tone::weak(ui.visuals())),
                                );
                                if let Some((msg, caution)) = note {
                                    let col = if caution { tone::caution(ui.visuals()) } else { tone::weak(ui.visuals()) };
                                    ui.label(RichText::new(msg).small().color(col));
                                }
                            });
                        }
                        LiveRow::Port { key, val, .. } => {
                            let mut v = val as u64;
                            if ui.add(egui::DragValue::new(&mut v).range(1..=u16::MAX as u64)).changed() {
                                set_uint_cmd = Some((key, v));
                            }
                        }
                        LiveRow::Bool { key, val, .. } => {
                            let mut b = val;
                            let state_label = if val { "On" } else { "Off" };
                            if ui.checkbox(&mut b, state_label).changed() {
                                set_flag_cmd = Some((key, b));
                            }
                        }
                        LiveRow::Choice { key, val, choices, .. } => {
                            let cur_v = u64::from(val);
                            let cur_label = choices
                                .iter()
                                .find(|(n, _)| *n == cur_v)
                                .map_or_else(|| cur_v.to_string(), |(_, l)| l.clone());
                            egui::ComboBox::from_id_salt(("ftp_live_opt", slot, key))
                                .selected_text(cur_label)
                                .show_ui(ui, |ui| {
                                    full_width_combo_menu(ui, |ui| {
                                        for (n, l) in choices {
                                            let opt_lbl = if self.show_raw { format!("{l}  [{n}]") } else { l.clone() };
                                            if ui.selectable_label(*n == cur_v, opt_lbl).clicked() {
                                                set_uint_cmd = Some((key, *n));
                                            }
                                        }
                                    });
                                });
                        }
                    }

                    if row_changed {
                        if ui.small_button("↩").on_hover_text("Revert this field").clicked() {
                            revert_field_cmd = Some(key);
                        }
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });

        let spec_owned = self.schema.camera.ftp_server.clone();
        if let Some(ftp) = &mut self.ftp.ftp_doc {
            if revert_server_cmd {
                if ftp.revert_live_server(slot) {
                    self.status = format!("Reverted server {} edits", slot + 1);
                }
                return;
            }
            if let Some((field, mut text)) = set_text_cmd {
                if let Err(why) = ftp.set_live_server_field(slot, field, Some(&text), None, None, spec_owned.as_ref()) {
                    self.status = why;
                }
                wipe_string(&mut text);
            }
            if let Some((field, val)) = set_uint_cmd {
                if let Err(why) = ftp.set_live_server_field(slot, field, None, Some(val), None, spec_owned.as_ref()) {
                    self.status = why;
                }
            }
            if let Some((field, flag)) = set_flag_cmd {
                if let Err(why) = ftp.set_live_server_field(slot, field, None, None, Some(flag), spec_owned.as_ref()) {
                    self.status = why;
                }
            }
            if let Some(field) = revert_field_cmd {
                ftp.revert_live_server_field(slot, field);
            }
        }
    }

    fn ftp_fields_grid(&mut self, ui: &mut egui::Ui, grid_id: &str, fields: &[FtpFieldView]) {
        let show_ids = self.shows_record_ids();
        let reveal_all = self.ftp.ftp_reveal_all;
        let mut set_text_cmd: Option<(u16, usize, String)> = None;
        let mut set_uint_cmd: Option<(u16, usize, u64)> = None;
        let mut revert_cmd: Option<(u16, usize)> = None;

        egui::Grid::new(grid_id)
            .num_columns(4)
            .striped(true)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                for f in fields {
                    ui.horizontal(|ui| {
                        let lbl = if show_ids {
                            format!("{} [{}]", f.label, f.id_hex)
                        } else {
                            f.label.clone()
                        };
                        let text = if f.changed {
                            RichText::new(lbl).color(tone::edit(ui.visuals()))
                        } else {
                            RichText::new(lbl)
                        };
                        ui.label(text);
                    });

                    match &f.kind {
                        FtpFieldKind::Text { max_bytes, sensitive } => {
                            let is_revealed = reveal_all || self.ftp.ftp_revealed.contains(&(f.record_id, f.slot));
                            let mut val = f.text.clone();
                            ui.horizontal(|ui| {
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut val)
                                        .id_salt(("ftp_txt", f.record_id, f.slot))
                                        .password(*sensitive && !is_revealed)
                                        .desired_width(280.0),
                                );
                                if resp.changed() && val != f.text {
                                    set_text_cmd = Some((f.record_id, f.slot, val));
                                } else if *sensitive {
                                    wipe_string(&mut val);
                                }
                                if *sensitive {
                                    let eye = if is_revealed { "Hide" } else { "Show" };
                                    if ui.small_button(eye).on_hover_text("Toggle showing this masked field").clicked() {
                                        if self.ftp.ftp_revealed.contains(&(f.record_id, f.slot)) {
                                            self.ftp.ftp_revealed.remove(&(f.record_id, f.slot));
                                        } else {
                                            self.ftp.ftp_revealed.insert((f.record_id, f.slot));
                                        }
                                    }
                                }
                                ui.label(
                                    RichText::new(format!("{}/{} chars", f.text.len(), max_bytes))
                                        .small()
                                        .color(tone::weak(ui.visuals())),
                                );
                            });
                        }
                        FtpFieldKind::Uint { bytes } => {
                            let max_v = match bytes {
                                1 => u64::from(u8::MAX),
                                2 => u64::from(u16::MAX),
                                _ => u64::from(u32::MAX),
                            };
                            let mut v = f.uint.unwrap_or(0);
                            let resp = ui.add(egui::DragValue::new(&mut v).range(0..=max_v));
                            if resp.changed() {
                                set_uint_cmd = Some((f.record_id, f.slot, v));
                            }
                        }
                        FtpFieldKind::ByteFlag => {
                            let cur = f.uint.unwrap_or(0);
                            if !f.choices.is_empty() {
                                let cur_label = f
                                    .choices
                                    .iter()
                                    .find(|(n, _)| *n == cur)
                                    .map_or_else(|| cur.to_string(), |(_, l)| l.clone());
                                egui::ComboBox::from_id_salt(("ftp_opt", f.record_id, f.slot))
                                    .selected_text(cur_label)
                                    .show_ui(ui, |ui| {
                                        full_width_combo_menu(ui, |ui| {
                                            for (n, l) in &f.choices {
                                                let opt_lbl = if self.show_raw { format!("{l}  [{n}]") } else { l.clone() };
                                                if ui.selectable_label(*n == cur, opt_lbl).clicked() {
                                                    set_uint_cmd = Some((f.record_id, f.slot, *n));
                                                }
                                            }
                                        });
                                    });
                            } else {
                                let mut v = cur;
                                if ui.add(egui::DragValue::new(&mut v).range(0..=u64::from(u8::MAX))).changed() {
                                    set_uint_cmd = Some((f.record_id, f.slot, v));
                                }
                            }
                        }
                        FtpFieldKind::RawBytes { .. } => {
                            ui.label(RichText::new(&f.raw_hex).monospace().small().color(tone::weak(ui.visuals())));
                        }
                        FtpFieldKind::EncryptedBlob { populated, .. } => {
                            let msg = if *populated { "Camera-encrypted (set)" } else { "Camera-encrypted (empty)" };
                            ui.label(RichText::new(msg).small().color(tone::weak(ui.visuals())))
                                .on_hover_text("Stored camera-encrypted inside FTPSET.DAT. Use Read FTP from camera to view and edit live server profiles.");
                        }
                    }

                    if f.changed {
                        if ui.small_button("↩").on_hover_text("Revert this field").clicked() {
                            revert_cmd = Some((f.record_id, f.slot));
                        }
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });

        if let Some(ftp) = &mut self.ftp.ftp_doc {
            if let Some((id, slot, text)) = set_text_cmd {
                if let Err(why) = ftp.set_text(id, slot, &text) {
                    self.status = why;
                }
            }
            if let Some((id, slot, val)) = set_uint_cmd {
                if let Err(why) = ftp.set_uint(id, slot, val) {
                    self.status = why;
                }
            }
            if let Some((id, slot)) = revert_cmd {
                ftp.revert_field(id, slot);
            }
        }
    }

    /// Render FTP unlock, save-password, and camera write confirmation modal windows.
    pub(crate) fn ftp_modals(&mut self, ctx: &egui::Context) {
        if self.ftp.ftp_unlock.is_some() {
            let mut open = true;
            let mut unlock_now = false;
            let mut cancel = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            let file_label = self
                .ftp
                .ftp_unlock
                .as_ref()
                .map(|m| m.path.file_name().unwrap_or_default().to_string_lossy().to_string())
                .unwrap_or_default();
            egui::Window::new("Unlock Encrypted FTP Settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    modal_window_scope(ui, "ftp_unlock", None, |ui| {
                    let Some(m) = &mut self.ftp.ftp_unlock else { return };
                    ui.add(egui::Label::new(format!("Enter the encryption password for {file_label}:")).wrap());
                    ui.add_space(6.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut m.password)
                            .password(true)
                            .desired_width(280.0),
                    );
                    if !m.focused {
                        resp.request_focus();
                        m.focused = true;
                    }
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if !m.error.is_empty() {
                        ui.add_space(4.0);
                        ui.label(RichText::new(&m.error).color(tone::bad(ui.visuals())));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Unlock").clicked() || enter {
                            unlock_now = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                    });
                });
            if !open || cancel {
                if let Some(m) = &mut self.ftp.ftp_unlock {
                    wipe_string(&mut m.password);
                }
                clear_modal_open_marker(ctx, "ftp_unlock");
                self.ftp.ftp_unlock = None;
            } else if unlock_now {
                if let Some((path, bytes, mut pw)) = self
                    .ftp
                    .ftp_unlock
                    .as_ref()
                    .map(|m| (m.path.clone(), m.bytes.clone(), m.password.clone()))
                {
                    let res = self.unlock_ftp_bytes(path, &bytes, &pw, FtpSource::Disk);
                    wipe_string(&mut pw);
                    match res {
                        Ok(()) => {
                            clear_modal_open_marker(ctx, "ftp_unlock");
                            self.ftp.ftp_unlock = None;
                        }
                        Err(err) => {
                            if let Some(m) = &mut self.ftp.ftp_unlock {
                                m.error = err;
                                m.focused = false;
                            }
                        }
                    }
                }
            }
        }

        if self.ftp.ftp_save_prompt.is_some() {
            let mut open = true;
            let mut proceed_pw: Option<String> = None;
            let mut cancel = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            let unsaved_live_servers = self.ftp.ftp_doc.as_ref().map_or(0, |d| d.changed_live_server_count());
            egui::Window::new("Save Encrypted FTP Settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(380.0)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    modal_window_scope(ui, "ftp_save", None, |ui| {
                    let Some(m) = &mut self.ftp.ftp_save_prompt else { return };
                    if unsaved_live_servers > 0 {
                        ui.add(egui::Label::new(
                            RichText::new(format!(
                                "Note: {unsaved_live_servers} edited live server profile(s) are written directly to the camera and will not be included in a saved FTPSET.DAT backup until written to the camera and read back."
                            ))
                            .small()
                            .color(tone::caution(ui.visuals())),
                        ).wrap());
                        ui.add_space(6.0);
                    }
                    ui.label("Choose a password to encrypt this FTPSET.DAT file:");
                    ui.add_space(6.0);
                    ui.label("Password:");
                    let r1 = ui.add(
                        egui::TextEdit::singleline(&mut m.password)
                            .password(true)
                            .desired_width(280.0),
                    );
                    if !m.focused {
                        r1.request_focus();
                        m.focused = true;
                    }
                    ui.label("Confirm password:");
                    let r2 = ui.add(
                        egui::TextEdit::singleline(&mut m.confirm)
                            .password(true)
                            .desired_width(280.0),
                    );
                    if r1.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        r2.request_focus();
                    }
                    let enter = r2.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if !m.error.is_empty() {
                        ui.add_space(4.0);
                        ui.label(RichText::new(&m.error).color(tone::bad(ui.visuals())));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Choose file location…").clicked() || enter {
                            if m.password.is_empty() {
                                m.error = "Password cannot be empty.".into();
                            } else if m.password.len() > camset_editor::ftpset::MAX_PASSWORD_BYTES {
                                m.error = format!(
                                    "Password must be at most {} characters.",
                                    camset_editor::ftpset::MAX_PASSWORD_BYTES
                                );
                                m.focused = false;
                            } else if m.password != m.confirm {
                                m.error = "Passwords do not match.".into();
                                m.focused = false;
                            } else {
                                proceed_pw = Some(m.password.clone());
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                    });
                });
            if !open || cancel {
                if let Some(m) = &mut self.ftp.ftp_save_prompt {
                    wipe_string(&mut m.password);
                    wipe_string(&mut m.confirm);
                }
                clear_modal_open_marker(ctx, "ftp_save");
                self.ftp.ftp_save_prompt = None;
            } else if let Some(pw) = proceed_pw {
                clear_modal_open_marker(ctx, "ftp_save");
                self.ftp.ftp_save_prompt = None;
                self.ftp.ftp_save_pw = Some(pw);
                self.ask(ctx, DialogKind::SaveFtp, Some("FTPSET.DAT".into()));
            }
        }

        if self.ftp.ftp_write_confirm {
            let mut open = true;
            let mut confirm = false;
            let mut cancel = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            let summary = self.ftp.ftp_doc.as_ref().map(|ftp| {
                if ftp.has_live_servers() {
                    let live = ftp.changed_live_server_count();
                    let general = ftp.general_changed_count();
                    let err = ftp.validate_changed_servers(self.schema.camera.ftp_server.as_ref()).err();
                    let can_write = err.is_none() && (live > 0 || general > 0);
                    let prompt = match (live, general) {
                        (0, 0) => "No FTP changes have been made to write to the camera.".to_string(),
                        (l, 0) => format!("Write {l} edited FTP server profile(s) to the connected camera?"),
                        (0, g) => format!("Write {g} general FTP setting edit(s) to the connected camera?"),
                        (l, g) => format!("Write {l} edited FTP server profile(s) and {g} general FTP setting edit(s) to the connected camera?"),
                    };
                    (true, can_write, prompt, err)
                } else {
                    (false, true, "Write the current FTP transfer settings to the connected camera?".to_string(), None)
                }
            });
            if let Some((has_live, can_write, prompt, validation_err)) = summary {
                egui::Window::new("Write FTP Settings to Camera")
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .default_width(420.0)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        modal_window_scope(ui, "ftp_write_confirm", None, |ui| {
                        ui.add(egui::Label::new(prompt).wrap());
                        ui.add_space(4.0);
                        let sub = if has_live {
                            "Updates the camera in memory without rebooting. Entered server passwords stay in memory only until written."
                        } else {
                            "The camera replaces its FTP server profiles and settings in memory without rebooting."
                        };
                        ui.label(RichText::new(sub).small().color(tone::weak(ui.visuals())));
                        if let Some(err) = &validation_err {
                            ui.add_space(6.0);
                            ui.label(RichText::new(err).small().color(tone::bad(ui.visuals())));
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.add_enabled(can_write, egui::Button::new("Write FTP to camera")).clicked() {
                                confirm = true;
                            }
                            if ui.button("Cancel").clicked() {
                                cancel = true;
                            }
                        });
                        });
                    });
            } else {
                cancel = true;
            }
            if !open || cancel {
                self.ftp.ftp_write_confirm = false;
            } else if confirm {
                self.ftp.ftp_write_confirm = false;
                self.start_write_ftp();
            }
        } else {
            clear_modal_open_marker(ctx, "ftp_write_confirm");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{done, sample_app};
    use camset_editor::camset::Record;
    use eframe::App as _;
    use egui::accesskit::{Action as Ak, ActionRequest, Role};

    #[test]
    fn ftp_save_shortcuts_and_top_bar_save_open_ftp_save_prompt() {
        let (mut app, dir, user) = sample_app("ftp_save_ui", None);
        let mut ftp_set = app.doc.take().unwrap().edited;
        ftp_set.sections.truncate(1);
        ftp_set.sections[0] = crate::camset::Section::new(vec![Record { id: 0x03e2, elem_size: 1, count: 1, value: vec![0].into() }]);
        app.ftp.ftp_doc = Some(FtpDoc::from_camset(PathBuf::from("FTPSET.DAT"), FtpSource::Disk, ftp_set));
        app.view = View::Ftp;

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let out = ctx.run(egui::RawInput::default(), |c| app.update(c, &mut frame));
        assert!(app.ftp.ftp_save_prompt.is_none());

        let save_id = out
            .platform_output
            .accesskit_update
            .expect("accesskit tree")
            .nodes
            .into_iter()
            .find_map(|(id, n)| (n.role() == Role::Button && n.label() == Some("Save")).then_some(id))
            .expect("top bar Save button in View::Ftp");
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::AccessKitActionRequest(ActionRequest {
                    action: Ak::Click,
                    target: save_id,
                    data: None,
                })],
                ..Default::default()
            },
            |c| app.update(c, &mut frame),
        );
        assert!(app.ftp.ftp_save_prompt.is_some(), "top bar Save opens FTP save prompt");
        app.ftp.ftp_save_prompt = None;

        for modifiers in [egui::Modifiers::COMMAND, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT] {
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key: egui::Key::S,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    }],
                    ..Default::default()
                },
                |c| app.update(c, &mut frame),
            );
            assert!(app.ftp.ftp_save_prompt.is_some(), "shortcut {modifiers:?} opens FTP save prompt");
            app.ftp.ftp_save_prompt = None;
        }

        done(&dir, &user);
    }

    #[test]
    fn start_write_ftp_validates_live_servers_and_routes_server_only_or_general_writes() {
        let (mut app, dir, user) = sample_app("ftp_live_write", None);
        let mut ftp_set = app.doc.take().unwrap().edited;
        ftp_set.sections.truncate(1);
        ftp_set.sections[0] = crate::camset::Section::new(vec![
            Record { id: 0x0b98, elem_size: 17, count: 2, value: vec![0; 34].into() },
            Record { id: 0x03e2, elem_size: 1, count: 1, value: vec![0].into() },
        ]);
        let servers = vec![LiveFtpServer {
            server_id: 1,
            service_type: 1,
            display_name: "Lab".into(),
            host_name: "192.0.2.50".into(),
            port: 21,
            user_name: "cam".into(),
            password_exists: true,
            password: String::new(),
            passive_mode: 2,
            destination_dir: "/incoming".into(),
            secure_protocol: 1,
            directory_hierarchy: 1,
            overwrite: 1,
            root_cert_error: 2,
        }];
        app.open_ftp_plain_bytes_with_servers(PathBuf::from("FTPSET.DAT"), &ftp_set.to_bytes(), FtpSource::Disk, servers)
            .unwrap();
        let doc = app.ftp.ftp_doc.as_ref().unwrap();
        assert!(doc.has_live_servers());

        // 0 edits with live servers stops before running any job.
        app.start_write_ftp();
        assert!(app.link_ui.camera_job.is_none());
        assert!(app.status.contains("No FTP edits"), "{}", app.status);

        // Editing host without re-entering password fails client-side validation when password_exists is on.
        app.ftp.ftp_doc.as_mut().unwrap().set_live_server_field(0, "host_name", Some("192.0.2.51"), None, None, app.schema.camera.ftp_server.as_ref()).unwrap();
        app.start_write_ftp();
        assert!(app.link_ui.camera_job.is_none());
        assert!(app.status.contains("Use Password"), "{}", app.status);

        // Entering password makes validation pass and routes server-only edit to setftpserver.
        app.ftp.ftp_doc.as_mut().unwrap().set_live_server_field(0, "password", Some("pw123"), None, None, app.schema.camera.ftp_server.as_ref()).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let log_path = dir.join("probe_call.txt");
            let script = dir.join("fake_probe.sh");
            std::fs::write(
                &script,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"{}\"\ncat >> \"{}\"\necho \"FTP server settings accepted.\"\n",
                    log_path.display(),
                    log_path.display()
                ),
            )
            .unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
            app.prefs.probe_path = Some(script.display().to_string());
            app.prefs.link = "usb".into();

            app.start_write_ftp();
            assert!(app.link_ui.camera_job.is_some());
            while app.link_ui.camera_job.is_some() {
                std::thread::sleep(std::time::Duration::from_millis(10));
                app.poll_camera_job();
            }
            let rep = app.link_ui.camera_report.take().expect("report");
            assert!(rep.ok, "{:?}", rep.lines);
            let called = std::fs::read_to_string(&log_path).unwrap();
            assert!(called.lines().next().unwrap_or("").starts_with("setftpserver"), "{called}");
            assert!(called.contains("192.0.2.51"), "{called}");
            assert_eq!(app.ftp.ftp_doc.as_ref().unwrap().changed_count(), 0);
            assert!(app.ftp.ftp_doc.as_ref().unwrap().live_servers[0].password.is_empty());
        }

        // Disk backup document (no live servers) still renders and stays writeable even with 0 edits.
        app.open_ftp_plain_bytes(PathBuf::from("FTPSET.DAT"), &ftp_set.to_bytes(), FtpSource::Disk).unwrap();
        assert!(!app.ftp.ftp_doc.as_ref().unwrap().has_live_servers());

        // Unsaved FTP edits are guarded before CloseFtp / ReadFtp / OpenFtp / Close / Quit and saved FTP refuses own backup dir.
        app.ftp.ftp_doc.as_mut().unwrap().set_uint(0x03e2, 0, 1).unwrap();
        assert!(app.ftp_unsaved() > 0);
        app.guard(Replace::CloseFtp);
        assert!(matches!(app.unsaved_ask, Some(Replace::CloseFtp)));
        assert!(app.ftp.ftp_doc.is_some());
        if let Some(then) = app.unsaved_ask.take() {
            app.keep(then);
        }
        assert!(app.status.contains("FTP Settings stays open"), "{}", app.status);
        app.start_read_ftp();
        assert!(matches!(app.unsaved_ask, Some(Replace::ReadFtp)));
        app.unsaved_ask = None;
        let own_err = app.save_ftp_to(&App::originals_dir().join("FTPSET01.DAT"), "pw").unwrap_err();
        assert!(own_err.contains("editor's backups"), "{own_err}");

        done(&dir, &user);
    }
}

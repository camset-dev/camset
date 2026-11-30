//! Encrypted Sony FTP settings (`FTPSET.DAT`) editor UI and modal dialogs.

use crate::*;
use camset_editor::ftpset::{
    decrypt_case, ephemeral_password, is_case_file, wipe_string, FtpDoc, FtpFieldKind, FtpFieldView, FtpSource,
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
    /// Look up optional record definitions (`camera.ftp_records`) matching the open FTP document.
    pub(crate) fn ftp_record_defs(&self, ftp: &FtpDoc) -> &BTreeMap<String, FtpRecordDef> {
        if self.schema.camera.model.as_deref() == Some(ftp.edited.model().as_str())
            && !self.schema.camera.ftp_records.is_empty()
        {
            return &self.schema.camera.ftp_records;
        }
        self.defs
            .in_use()
            .find(|s| s.model == ftp.edited.model() && !s.camera.ftp_records.is_empty())
            .map_or(&self.schema.camera.ftp_records, |s| &s.camera.ftp_records)
    }

    /// Prompt for the password to decrypt `bytes` (never saved or logged) and open the FTP editor.
    pub(crate) fn open_ftp_bytes(&mut self, path: PathBuf, bytes: Vec<u8>) {
        self.ftp_unlock = Some(FtpUnlockModal {
            path,
            bytes,
            password: String::new(),
            error: String::new(),
            focused: false,
        });
    }

    /// If `path` is a Sony `CASE` encrypted file, queue the unlock prompt; returns `Ok(true)` if handled.
    pub(crate) fn maybe_open_ftp(&mut self, path: &Path) -> Result<bool, std::io::Error> {
        let bytes = std::fs::read(path)?;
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
        let plain = decrypt_case(bytes, password).map_err(|e| e.to_string())?;
        self.open_ftp_plain_bytes(path, &plain, source)
    }

    /// Open already-decrypted inner `SONY1` payload bytes as `self.ftp_doc`.
    pub(crate) fn open_ftp_plain_bytes(
        &mut self,
        path: PathBuf,
        plain: &[u8],
        source: FtpSource,
    ) -> Result<(), String> {
        let opened = self.defs.open(plain, false).map_err(|e| {
            format!(
                "Decrypted file did not match a known camera container: {}",
                self.load_words(&path, &LoadError::Parse(e))
            )
        })?;
        // Adopt camera definition if no CAMSET.DAT is currently active so server/record context is populated.
        if self.doc.is_none() {
            self.adopt(opened.def);
        }
        let doc = FtpDoc::from_camset(path.clone(), source, opened.set);
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let count = doc.server_count();
        self.status = if count > 0 {
            format!("Opened encrypted FTP settings ({name}, {count} server slots)")
        } else {
            format!("Opened encrypted FTP settings ({name})")
        };
        self.ftp_doc = Some(doc);
        self.ftp_server = 0;
        self.ftp_reveal_all = false;
        self.ftp_revealed.clear();
        self.ftp_write_confirm = false;
        self.mode = Mode::Edit;
        self.view = View::Ftp;
        Ok(())
    }

    /// Close the open FTP settings file and wipe any transient FTP passwords.
    pub(crate) fn close_ftp(&mut self) {
        self.ftp_doc = None;
        self.ftp_server = 0;
        self.ftp_reveal_all = false;
        self.ftp_revealed.clear();
        self.ftp_write_confirm = false;
        self.ftp_unlock = None;
        self.ftp_save_prompt = None;
        if let Some(mut pw) = self.ftp_save_pw.take() {
            wipe_string(&mut pw);
        }
        if self.view == View::Ftp {
            self.view = View::Main;
        }
    }

    /// Save the open FTP document encrypted with `password` to `dest` (`0600` on Unix).
    pub(crate) fn save_ftp_to(&mut self, dest: &Path, password: &str) -> Result<(), String> {
        let Some(ftp) = &mut self.ftp_doc else {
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

    /// Trigger reading encrypted FTP transfer settings from the connected camera.
    pub(crate) fn start_read_ftp(&mut self) {
        self.run_job(JobKind::ReadFtp, None, None, None);
    }

    /// Encrypt the current `FtpDoc` with a transient password and upload it to the camera via `camset_probe`.
    pub(crate) fn start_write_ftp(&mut self) {
        if self.camera_job.is_some() {
            self.status = "The camera link is busy: wait for the current camera action to finish, then try again.".into();
            return;
        }
        let Some(ftp) = &self.ftp_doc else {
            self.status = "No FTP settings file is open.".into();
            return;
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
        self.ftp_job_pw = Some(pw);
        self.run_job(JobKind::WriteFtp, Some(tmp_path), None, None);
    }

    /// Open the FTP encryption-password & save prompt modal.
    pub(crate) fn open_ftp_save_prompt(&mut self) {
        self.ftp_save_prompt = Some(FtpSaveModal {
            password: String::new(),
            confirm: String::new(),
            error: String::new(),
            focused: false,
        });
    }

    /// Render the `View::Ftp` editor page.
    pub(crate) fn ftp_page(&mut self, ui: &mut egui::Ui) {
        let Some(ftp) = self.ftp_doc.clone() else {
            ui.vertical_centered(|ui| {
                ui.add_space(36.0);
                ui.heading("FTP Transfer Settings");
                ui.add_space(8.0);
                ui.label("Open an encrypted FTPSET.DAT file or read FTP settings directly from the camera.");
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button("Open FTPSET.DAT…").clicked() {
                        self.ask(ui.ctx(), DialogKind::OpenFtp, None);
                    }
                    if self.have_helper()
                        && ui.add_enabled(self.camera_job.is_none(), egui::Button::new("⬇ Read FTP from camera")).clicked()
                    {
                        self.start_read_ftp();
                    }
                });
            });
            return;
        };

        let defs = self.ftp_record_defs(&ftp).clone();
        let server_count = ftp.server_count();
        if server_count > 0 && self.ftp_server >= server_count {
            self.ftp_server = 0;
        }
        let edits = ftp.changed_count();
        let name = ftp.path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let helper = self.have_helper();
        let busy = self.camera_job.is_some();

        ui.horizontal_wrapped(|ui| {
            ui.heading("FTP Settings");
            ui.add_space(6.0);
            ui.label(RichText::new(name).strong());
            ui.label(
                RichText::new(format!(
                    "{} · firmware {} · {} record(s)",
                    ftp.edited.model(),
                    ftp.edited.firmware(),
                    ftp.records().len()
                ))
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
                .on_hover_text("Choose an encryption password and save as a Sony CASE FTPSET.DAT file")
                .clicked()
            {
                self.ftp_save_prompt = Some(FtpSaveModal {
                    password: String::new(),
                    confirm: String::new(),
                    error: String::new(),
                    focused: false,
                });
            }
            if helper {
                if ui.add_enabled(!busy, egui::Button::new("⬇ Read FTP from camera"))
                    .on_hover_text("Download current FTP transfer settings from the connected camera")
                    .clicked()
                {
                    self.start_read_ftp();
                }
                if ui.add_enabled(!busy, egui::Button::new("⬆ Write FTP to camera…"))
                    .on_hover_text("Send these FTP transfer settings to the connected camera (without rebooting)")
                    .clicked()
                {
                    self.ftp_write_confirm = true;
                }
            }
            if ui.add_enabled(edits > 0, egui::Button::new("Revert all"))
                .on_hover_text("Undo all edits made to this FTP file")
                .clicked()
            {
                if let Some(d) = &mut self.ftp_doc {
                    d.revert_all();
                    self.status = "Reverted all FTP edits".into();
                }
            }
            if ui.button("Close FTP").clicked() {
                self.close_ftp();
                return;
            }
            ui.separator();
            ui.checkbox(&mut self.ftp_reveal_all, "Reveal masked fields")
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
                for slot in 0..server_count {
                    let summary = ftp.server_summary(slot);
                    let slot_edits = ftp.slot_changed_count(slot);
                    let label = if slot_edits > 0 {
                        format!("Server {}: {} ({slot_edits})", slot + 1, summary)
                    } else {
                        format!("Server {}: {}", slot + 1, summary)
                    };
                    let selected = self.ftp_server == slot;
                    let text = if slot_edits > 0 {
                        RichText::new(label).color(tone::edit(ui.visuals()))
                    } else {
                        RichText::new(label)
                    };
                    if ui.selectable_label(selected, text).clicked() {
                        self.ftp_server = slot;
                    }
                }
            });
            ui.add_space(8.0);
            let fields = ftp.server_fields(self.ftp_server, &defs);
            self.ftp_fields_grid(ui, "ftp_server_grid", &fields);
            ui.add_space(10.0);
        }

        let general = ftp.general_fields(&defs);
        if !general.is_empty() {
            egui::CollapsingHeader::new(RichText::new(format!("General FTP Settings ({})", general.len())).strong())
                .default_open(server_count == 0)
                .show(ui, |ui| {
                    self.ftp_fields_grid(ui, "ftp_general_grid", &general);
                });
        }
    }

    fn ftp_fields_grid(&mut self, ui: &mut egui::Ui, grid_id: &str, fields: &[FtpFieldView]) {
        let show_ids = self.shows_record_ids();
        let reveal_all = self.ftp_reveal_all;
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
                            let is_revealed = reveal_all || self.ftp_revealed.contains(&(f.record_id, f.slot));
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
                                }
                                if *sensitive {
                                    let eye = if is_revealed { "Hide" } else { "Show" };
                                    if ui.small_button(eye).on_hover_text("Toggle showing this masked field").clicked() {
                                        if self.ftp_revealed.contains(&(f.record_id, f.slot)) {
                                            self.ftp_revealed.remove(&(f.record_id, f.slot));
                                        } else {
                                            self.ftp_revealed.insert((f.record_id, f.slot));
                                        }
                                    }
                                }
                                ui.label(
                                    RichText::new(format!("{}/{} B", f.text.len(), max_bytes))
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
                                        for (n, l) in &f.choices {
                                            if ui.selectable_label(*n == cur, format!("{l} ({n})")).clicked() {
                                                set_uint_cmd = Some((f.record_id, f.slot, *n));
                                            }
                                        }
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

        if let Some(ftp) = &mut self.ftp_doc {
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
        if self.ftp_unlock.is_some() {
            let mut open = true;
            let mut unlock_now = false;
            let mut cancel = false;
            let file_label = self
                .ftp_unlock
                .as_ref()
                .map(|m| m.path.file_name().unwrap_or_default().to_string_lossy().to_string())
                .unwrap_or_default();
            egui::Window::new("Unlock Encrypted FTP Settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    let Some(m) = &mut self.ftp_unlock else { return };
                    ui.label(format!("Enter the encryption password for {file_label}:"));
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
            if !open || cancel {
                self.ftp_unlock = None;
            } else if unlock_now {
                if let Some((path, bytes, mut pw)) = self
                    .ftp_unlock
                    .as_ref()
                    .map(|m| (m.path.clone(), m.bytes.clone(), m.password.clone()))
                {
                    let res = self.unlock_ftp_bytes(path, &bytes, &pw, FtpSource::Disk);
                    wipe_string(&mut pw);
                    match res {
                        Ok(()) => {
                            self.ftp_unlock = None;
                        }
                        Err(err) => {
                            if let Some(m) = &mut self.ftp_unlock {
                                m.error = err;
                            }
                        }
                    }
                }
            }
        }

        if self.ftp_save_prompt.is_some() {
            let mut open = true;
            let mut proceed_pw: Option<String> = None;
            let mut cancel = false;
            egui::Window::new("Save Encrypted FTP Settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    let Some(m) = &mut self.ftp_save_prompt else { return };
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
                                    "Password must be at most {} bytes.",
                                    camset_editor::ftpset::MAX_PASSWORD_BYTES
                                );
                            } else if m.password != m.confirm {
                                m.error = "Passwords do not match.".into();
                            } else {
                                proceed_pw = Some(m.password.clone());
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            if !open || cancel {
                self.ftp_save_prompt = None;
            } else if let Some(pw) = proceed_pw {
                self.ftp_save_prompt = None;
                self.ftp_save_pw = Some(pw);
                self.ask(ctx, DialogKind::SaveFtp, Some("FTPSET.DAT".into()));
            }
        }

        if self.ftp_write_confirm {
            let mut open = true;
            let mut confirm = false;
            let mut cancel = false;
            egui::Window::new("Write FTP Settings to Camera")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("Write the current FTP transfer settings to the connected camera?");
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("The camera replaces its FTP server profiles and settings in memory without rebooting.")
                            .small()
                            .color(tone::weak(ui.visuals())),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Write FTP to camera").clicked() {
                            confirm = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            if !open || cancel {
                self.ftp_write_confirm = false;
            } else if confirm {
                self.ftp_write_confirm = false;
                self.start_write_ftp();
            }
        }
    }
}

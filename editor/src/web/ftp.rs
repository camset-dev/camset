//! HTTP API endpoints for encrypted Sony FTP transfer settings (`FTPSET.DAT`).

use super::*;
use camset_editor::ftpset::{is_case_file, wipe_bytes, FtpFieldKind, FtpFieldView, FtpSource};

fn ftp_field_json(f: &FtpFieldView) -> Value {
    let (kind, max_bytes, sensitive, bytes) = match &f.kind {
        FtpFieldKind::Text { max_bytes, sensitive } => ("text", Some(*max_bytes), *sensitive, None),
        FtpFieldKind::Uint { bytes } => ("uint", None, false, Some(*bytes)),
        FtpFieldKind::ByteFlag => ("flag", None, false, Some(1)),
        FtpFieldKind::RawBytes { bytes } => ("bytes", None, false, Some(*bytes)),
    };
    json!({
        "record_id": f.record_id,
        "id_hex": f.id_hex,
        "slot": f.slot,
        "label": f.label,
        "kind": kind,
        "max_bytes": max_bytes,
        "sensitive": sensitive,
        "bytes": bytes,
        "text": f.text,
        "uint": f.uint,
        "raw_hex": f.raw_hex,
        "changed": f.changed,
        "choices": f.choices.iter().map(|(v, l)| json!([v, l])).collect::<Vec<_>>(),
    })
}

impl App {
    /// Summary metadata for `state.ftp`, or `null` when no FTP file is open.
    pub(super) fn web_ftp_summary(&self) -> Value {
        let Some(ftp) = &self.ftp_doc else {
            return Value::Null;
        };
        json!({
            "name": ftp.path.file_name().unwrap_or_default().to_string_lossy(),
            "model": ftp.edited.model(),
            "firmware": ftp.edited.firmware(),
            "servers": ftp.server_count(),
            "edits": ftp.changed_count(),
            "rev": ftp.rev,
        })
    }

    /// Full FTP settings page payload for `server_slot`.
    pub(super) fn web_ftp_payload(&self, server_slot: usize) -> Value {
        let Some(ftp) = &self.ftp_doc else {
            return json!({ "open": false });
        };
        let defs = self.ftp_record_defs(ftp);
        let server_count = ftp.server_count();
        let slot = if server_count > 0 { server_slot.min(server_count - 1) } else { 0 };
        let servers: Vec<Value> = (0..server_count)
            .map(|i| {
                json!({
                    "index": i,
                    "label": format!("Server {}", i + 1),
                    "summary": ftp.server_summary(i),
                    "edits": ftp.slot_changed_count(i),
                })
            })
            .collect();
        let server_fields: Vec<Value> = ftp.server_fields(slot, defs).iter().map(ftp_field_json).collect();
        let general_fields: Vec<Value> = ftp.general_fields(defs).iter().map(ftp_field_json).collect();
        json!({
            "open": true,
            "name": ftp.path.file_name().unwrap_or_default().to_string_lossy(),
            "model": ftp.edited.model(),
            "firmware": ftp.edited.firmware(),
            "records": ftp.records().len(),
            "edits": ftp.changed_count(),
            "slot": slot,
            "servers": servers,
            "server_fields": server_fields,
            "general_fields": general_fields,
            "record_ids": self.shows_record_ids(),
            "has_helper": self.have_helper(),
            "busy": self.camera_job.is_some(),
        })
    }

    /// Handle an uploaded `CASE` file before touching `CAMSET` documents; returns `Some(reply)` when handled.
    pub(super) fn web_try_ftp_open(&mut self, r: &WebRequest) -> Option<WebReply> {
        if !is_case_file(&r.body) {
            return None;
        }
        let raw_name = percent_decode(&r.file_name);
        let name = safe_name(&raw_name);
        let name = if name.is_empty() { "FTPSET.DAT".to_string() } else { name };
        if let Some((_, mut prev)) = self.web_ftp_pending.take() {
            wipe_bytes(&mut prev);
        }
        self.web_ftp_pending = Some((name.clone(), r.body.clone()));
        Some(WebReply::json(json!({ "ftp_locked": true, "name": name })))
    }

    pub(super) fn web_answer_ftp(&mut self, action: &str, body: &Value, from: &str) -> WebReply {
        let slot = body["server"].as_u64().unwrap_or(0) as usize;
        match action {
            "ftp_unlock" => {
                let Some(pw) = body["password"].as_str() else {
                    return WebReply::error(400, "Enter the password for the encrypted FTP file.");
                };
                let Some((name, bytes)) = self.web_ftp_pending.clone() else {
                    return WebReply::error(409, "No encrypted FTP file is waiting to be unlocked.");
                };
                match self.unlock_ftp_bytes(PathBuf::from(&name), &bytes, pw, FtpSource::Disk) {
                    Ok(()) => {
                        if let Some((_, mut pending)) = self.web_ftp_pending.take() {
                            wipe_bytes(&mut pending);
                        }
                        self.status = format!("{} {from}", self.status);
                        WebReply::json(json!({ "ok": true, "ftp": self.web_ftp_payload(0) }))
                    }
                    Err(why) => WebReply::error(400, &why),
                }
            }
            "ftp_unlock_cancel" => {
                if let Some((_, mut pending)) = self.web_ftp_pending.take() {
                    wipe_bytes(&mut pending);
                }
                WebReply::json(json!({ "ok": true }))
            }
            "ftp_state" => WebReply::json(self.web_ftp_payload(slot)),
            "ftp_set" => {
                let Some(record_id) = body["record"].as_u64().and_then(|v| u16::try_from(v).ok()) else {
                    return WebReply::error(400, "Name a record number.");
                };
                let rec_slot = body["slot"].as_u64().unwrap_or(0) as usize;
                let Some(ftp) = &mut self.ftp_doc else {
                    return WebReply::error(409, "No FTP settings file is open.");
                };
                let res = if let Some(text) = body["text"].as_str() {
                    ftp.set_text(record_id, rec_slot, text)
                } else if let Some(val) = body["uint"].as_u64() {
                    ftp.set_uint(record_id, rec_slot, val)
                } else {
                    return WebReply::error(400, "Send a text or integer value.");
                };
                if let Err(why) = res {
                    return WebReply::error(400, &why);
                }
                WebReply::json(json!({ "ok": true, "ftp": self.web_ftp_payload(slot) }))
            }
            "ftp_revert" => {
                let Some(record_id) = body["record"].as_u64().and_then(|v| u16::try_from(v).ok()) else {
                    return WebReply::error(400, "Name a record number.");
                };
                let rec_slot = body["slot"].as_u64().unwrap_or(0) as usize;
                let Some(ftp) = &mut self.ftp_doc else {
                    return WebReply::error(409, "No FTP settings file is open.");
                };
                if ftp.revert_field(record_id, rec_slot) {
                    self.status = format!("FTP field reverted {from}");
                }
                WebReply::json(json!({ "ok": true, "ftp": self.web_ftp_payload(slot) }))
            }
            "ftp_revert_all" => {
                let Some(ftp) = &mut self.ftp_doc else {
                    return WebReply::error(409, "No FTP settings file is open.");
                };
                ftp.revert_all();
                self.status = format!("Reverted all FTP edits {from}");
                WebReply::json(json!({ "ok": true, "ftp": self.web_ftp_payload(slot) }))
            }
            "ftp_close" => {
                if self.ftp_doc.is_none() {
                    return WebReply::error(409, "No FTP settings file is open.");
                }
                self.close_ftp();
                self.status = format!("FTP settings closed {from}");
                WebReply::json(json!({ "ok": true }))
            }
            "ftp_download" => {
                let Some(pw) = body["password"].as_str() else {
                    return WebReply::error(400, "Enter a password to encrypt the downloaded FTP file.");
                };
                let Some(ftp) = &self.ftp_doc else {
                    return WebReply::error(409, "No FTP settings file is open.");
                };
                let bytes = match ftp.encrypt_to_bytes(pw) {
                    Ok(b) => b,
                    Err(why) => return WebReply::error(400, &why),
                };
                let name = safe_name(&ftp.path.file_name().unwrap_or_default().to_string_lossy());
                let name = if name.is_empty() { "FTPSET.DAT".to_string() } else { name };
                self.status = format!("Encrypted FTP settings downloaded {from}");
                WebReply {
                    status: 200,
                    content_type: "application/octet-stream",
                    body: bytes,
                    download: Some(name),
                    keep: false,
                }
            }
            "ftp_read" => {
                if !self.have_helper() {
                    return WebReply::error(409, "Camera link program not found.");
                }
                if self.camera_job.is_some() {
                    return WebReply::error(409, "The editor is busy with the camera; wait for it to finish.");
                }
                self.start_read_ftp();
                WebReply::json(json!({ "ok": true }))
            }
            "ftp_write" => {
                if self.ftp_doc.is_none() {
                    return WebReply::error(409, "No FTP settings file is open.");
                }
                if !self.have_helper() {
                    return WebReply::error(409, "Camera link program not found.");
                }
                if self.camera_job.is_some() {
                    return WebReply::error(409, "The editor is busy with the camera; wait for it to finish.");
                }
                self.start_write_ftp();
                WebReply::json(json!({ "ok": true }))
            }
            _ => WebReply::error(404, "The editor has no such request."),
        }
    }
}

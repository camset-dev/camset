//! HTTP API endpoints for encrypted Sony FTP transfer settings (`FTPSET.DAT`).

use super::*;
use camset_editor::ftpset::{is_case_file, wipe_bytes, FtpFieldKind, FtpFieldView, FtpSource};

pub(super) const WEB_FTP_IN_DESKTOP: &str = "Encrypted FTP settings and passwords stay on the computer running the editor (or over loopback / HTTPS) by default. Turn on \"Use HTTPS (TLS)\" or tick \"Allow FTP settings over the local network\" in Settings > Camera support & web page (or pass --web-tls / --web-allow-ftp).";

fn ftp_field_json(f: &FtpFieldView) -> Value {
    let (kind, max_bytes, sensitive, bytes, populated, raw_hex) = match &f.kind {
        FtpFieldKind::Text { max_bytes, sensitive } => ("text", Some(*max_bytes), *sensitive, None, None, f.raw_hex.as_str()),
        FtpFieldKind::Uint { bytes } => ("uint", None, false, Some(*bytes), None, f.raw_hex.as_str()),
        FtpFieldKind::ByteFlag => ("flag", None, false, Some(1), None, f.raw_hex.as_str()),
        FtpFieldKind::RawBytes { bytes } => ("bytes", None, false, Some(*bytes), None, f.raw_hex.as_str()),
        FtpFieldKind::EncryptedBlob { bytes, populated } => ("encrypted", None, true, Some(*bytes), Some(*populated), ""),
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
        "populated": populated,
        "text": f.text,
        "uint": f.uint,
        "raw_hex": raw_hex,
        "changed": f.changed,
        "choices": f.choices.iter().map(|(v, l)| json!([v, l])).collect::<Vec<_>>(),
    })
}

fn live_choices_json(spec: Option<&camset_editor::schema::FtpServerSpec>) -> Value {
    let pack = |c: &[(u64, String)]| -> Vec<Value> { c.iter().map(|(v, l)| json!([v, l])).collect() };
    let empty: &[(u64, String)] = &[];
    json!({
        "passive_mode": pack(spec.map_or(empty, |s| s.passive_mode.as_slice())),
        "secure_protocol": pack(spec.map_or(empty, |s| s.secure_protocol.as_slice())),
        "directory_hierarchy": pack(spec.map_or(empty, |s| s.directory_hierarchy.as_slice())),
        "overwrite": pack(spec.map_or(empty, |s| s.overwrite.as_slice())),
        "root_cert_error": pack(spec.map_or(empty, |s| s.root_cert_error.as_slice())),
    })
}

impl App {
    /// Summary metadata for `state.ftp`, or `null` when no FTP file is open.
    pub(super) fn web_ftp_summary(&self) -> Value {
        let Some(ftp) = &self.ftp.ftp_doc else {
            return Value::Null;
        };
        json!({
            "name": ftp.path.file_name().unwrap_or_default().to_string_lossy(),
            "model": ftp.edited.model(),
            "firmware": ftp.edited.firmware(),
            "servers": ftp.server_count(),
            "live_servers": ftp.has_live_servers(),
            "edits": ftp.changed_count(),
            "rev": ftp.rev,
        })
    }

    /// Full FTP settings page payload for `server_slot`.
    pub(super) fn web_ftp_payload(&self, server_slot: usize) -> Value {
        let Some(ftp) = &self.ftp.ftp_doc else {
            return json!({ "open": false });
        };
        let defs = self.ftp_record_defs(ftp);
        let server_count = ftp.server_count_for(self.schema.camera.ftp_server.as_ref());
        let slot = if server_count > 0 { server_slot.min(server_count - 1) } else { 0 };
        let has_live = ftp.has_live_servers();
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
        let server_fields: Vec<Value> = if has_live {
            Vec::new()
        } else {
            ftp.server_fields(slot, defs).iter().map(ftp_field_json).collect()
        };
        let general_fields: Vec<Value> = ftp.general_fields(defs).iter().map(ftp_field_json).collect();
        let live_server = if has_live {
            ftp.live_servers
                .get(slot)
                .zip(ftp.original_servers.get(slot))
                .map(|(srv, orig)| {
                    json!({
                        "slot": slot,
                        "server_id": srv.server_id,
                        "display_name": srv.display_name,
                        "host_name": srv.host_name,
                        "port": srv.port,
                        "destination_dir": srv.destination_dir,
                        "user_name": srv.user_name,
                        "password_exists": srv.password_exists,
                        "password_entered": !srv.password.is_empty(),
                        "password_len": srv.password.len(),
                        "passive_mode": srv.passive_mode,
                        "secure_protocol": srv.secure_protocol,
                        "directory_hierarchy": srv.directory_hierarchy,
                        "overwrite": srv.overwrite,
                        "root_cert_error": srv.root_cert_error,
                        "changed_fields": srv.changed_fields(orig),
                    })
                })
                .unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let ftp_spec = self.schema.camera.ftp_server.as_ref();
        let write_error = if has_live {
            ftp.validate_changed_servers(ftp_spec).err()
        } else {
            None
        };
        json!({
            "open": true,
            "name": ftp.path.file_name().unwrap_or_default().to_string_lossy(),
            "model": ftp.edited.model(),
            "firmware": ftp.edited.firmware(),
            "records": ftp.records().len(),
            "edits": ftp.changed_count(),
            "live_servers": has_live,
            "live_server_edits": ftp.changed_live_server_count(),
            "general_edits": ftp.general_changed_count(),
            "write_error": write_error,
            "live_choices": if has_live { live_choices_json(ftp_spec) } else { Value::Null },
            "limits": ftp_spec.map(|s| json!(s.limits)).unwrap_or(Value::Null),
            "live_server": live_server,
            "slot": slot,
            "servers": servers,
            "server_fields": server_fields,
            "general_fields": general_fields,
            "record_ids": self.shows_record_ids(),
            "show_raw": self.show_raw,
            "expert_tech": self.expert_tech_details(),
            "has_helper": self.have_helper(),
            "busy": self.link_ui.camera_job.is_some(),
        })
    }

    /// True when FTP secrets may be handled for `peer` (explicit opt-in, desktop/unit test without LAN exposure, HTTPS, or loopback peer).
    pub(super) fn web_ftp_allowed_for_peer(&self, peer: &str) -> bool {
        self.prefs.web_allow_ftp
            || self.web_cli.as_ref().is_some_and(|c| c.allow_ftp)
            || self.web.as_ref().is_none_or(|w| !w.everyone || w.tls)
            || peer.parse::<std::net::IpAddr>().is_ok_and(super::server::Gate::is_loopback_ip)
    }

    /// Handle an uploaded `CASE` file before touching `CAMSET` documents; returns `Some(reply)` when handled.
    pub(super) fn web_try_ftp_open(&mut self, r: &WebRequest) -> Option<WebReply> {
        if !is_case_file(&r.body) {
            return None;
        }
        if !self.web_ftp_allowed_for_peer(&r.peer) {
            return Some(WebReply::error(403, WEB_FTP_IN_DESKTOP));
        }
        let raw_name = percent_decode(&r.file_name);
        let name = safe_name(&raw_name);
        let name = if name.is_empty() { "FTPSET.DAT".to_string() } else { name };
        if let Some((_, mut prev)) = self.ftp.web_ftp_pending.take() {
            wipe_bytes(&mut prev);
        }
        self.ftp.ftp_unlock_fails = (0, None);
        self.ftp.web_ftp_pending = Some((name.clone(), r.body.clone()));
        Some(WebReply::json(json!({ "ftp_locked": true, "name": name })))
    }

    pub(super) fn web_answer_ftp(&mut self, action: &str, peer: &str, body: &Value, from: &str) -> WebReply {
        if !self.web_ftp_allowed_for_peer(peer) {
            return WebReply::error(403, WEB_FTP_IN_DESKTOP);
        }
        let slot = body["server"].as_u64().unwrap_or(0) as usize;
        match action {
            "ftp_unlock" => {
                if let (fails, Some(last)) = self.ftp.ftp_unlock_fails {
                    if fails >= 5 && last.elapsed() < std::time::Duration::from_secs(2) {
                        return WebReply::error(429, "Too many wrong FTP passwords; wait a moment and try again.");
                    }
                }
                let Some(pw) = body["password"].as_str() else {
                    return WebReply::error(400, "Enter the password for the encrypted FTP file.");
                };
                let Some((name, mut bytes)) = self.ftp.web_ftp_pending.take() else {
                    return WebReply::error(409, "No encrypted FTP file is waiting to be unlocked.");
                };
                match self.unlock_ftp_bytes(PathBuf::from(&name), &bytes, pw, FtpSource::Disk) {
                    Ok(()) => {
                        wipe_bytes(&mut bytes);
                        self.ftp.ftp_unlock_fails = (0, None);
                        self.status = format!("{} {from}", self.status);
                        WebReply::json(json!({ "ok": true, "ftp": self.web_ftp_payload(0) }))
                    }
                    Err(why) => {
                        let fails = self.ftp.ftp_unlock_fails.0.saturating_add(1);
                        self.ftp.ftp_unlock_fails = (fails, Some(std::time::Instant::now()));
                        if fails >= 10 {
                            wipe_bytes(&mut bytes);
                            return WebReply::error(429, "Too many wrong FTP passwords; open the encrypted FTP file again.");
                        }
                        self.ftp.web_ftp_pending = Some((name, bytes));
                        WebReply::error(400, &why)
                    }
                }
            }
            "ftp_unlock_cancel" => {
                if let Some((_, mut pending)) = self.ftp.web_ftp_pending.take() {
                    wipe_bytes(&mut pending);
                }
                self.ftp.ftp_unlock_fails = (0, None);
                WebReply::json(json!({ "ok": true }))
            }
            "ftp_state" => WebReply::json(self.web_ftp_payload(slot)),
            "ftp_set" => {
                let Some(record_id) = body["record"].as_u64().and_then(|v| u16::try_from(v).ok()) else {
                    return WebReply::error(400, "Name a record number.");
                };
                let rec_slot = body["slot"].as_u64().unwrap_or(0) as usize;
                let Some(ftp) = &self.ftp.ftp_doc else {
                    return WebReply::error(409, "No FTP settings file is open.");
                };
                let defs = self.ftp_record_defs(ftp);
                let ro = (0..ftp.server_count()).flat_map(|i| ftp.server_fields(i, defs).into_iter())
                    .chain(ftp.general_fields(defs))
                    .find(|f| f.record_id == record_id && f.slot == rec_slot)
                    .is_some_and(|f| matches!(f.kind, FtpFieldKind::RawBytes { .. } | FtpFieldKind::EncryptedBlob { .. }));
                if ro {
                    return WebReply::error(409, "This FTP field is read-only here.");
                }
                let Some(ftp) = &mut self.ftp.ftp_doc else {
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
            "ftp_set_server" => {
                let server_slot = body["slot"].as_u64().or_else(|| body["server"].as_u64()).unwrap_or(slot as u64) as usize;
                let Some(field) = body["field"].as_str() else {
                    return WebReply::error(400, "Name a field to update.");
                };
                let ftp_spec = self.schema.camera.ftp_server.as_ref();
                let Some(ftp) = &mut self.ftp.ftp_doc else {
                    return WebReply::error(409, "No FTP settings file is open.");
                };
                if let Err(why) = ftp.set_live_server_field(
                    server_slot,
                    field,
                    body["text"].as_str(),
                    body["uint"].as_u64(),
                    body["flag"].as_bool(),
                    ftp_spec,
                ) {
                    return WebReply::error(400, &why);
                }
                WebReply::json(json!({ "ok": true, "ftp": self.web_ftp_payload(server_slot) }))
            }
            "ftp_revert" => {
                let Some(record_id) = body["record"].as_u64().and_then(|v| u16::try_from(v).ok()) else {
                    return WebReply::error(400, "Name a record number.");
                };
                let rec_slot = body["slot"].as_u64().unwrap_or(0) as usize;
                let Some(ftp) = &mut self.ftp.ftp_doc else {
                    return WebReply::error(409, "No FTP settings file is open.");
                };
                if ftp.revert_field(record_id, rec_slot) {
                    self.status = format!("FTP field reverted {from}");
                }
                WebReply::json(json!({ "ok": true, "ftp": self.web_ftp_payload(slot) }))
            }
            "ftp_revert_server" => {
                let server_slot = body["slot"].as_u64().or_else(|| body["server"].as_u64()).unwrap_or(slot as u64) as usize;
                let Some(ftp) = &mut self.ftp.ftp_doc else {
                    return WebReply::error(409, "No FTP settings file is open.");
                };
                let changed = match body["field"].as_str() {
                    Some(field) => ftp.revert_live_server_field(server_slot, field),
                    None => ftp.revert_live_server(server_slot),
                };
                if changed {
                    self.status = format!("FTP server field reverted {from}");
                }
                WebReply::json(json!({ "ok": true, "ftp": self.web_ftp_payload(server_slot) }))
            }
            "ftp_revert_all" => {
                let Some(ftp) = &mut self.ftp.ftp_doc else {
                    return WebReply::error(409, "No FTP settings file is open.");
                };
                ftp.revert_all();
                self.status = format!("Reverted all FTP edits {from}");
                WebReply::json(json!({ "ok": true, "ftp": self.web_ftp_payload(slot) }))
            }
            "ftp_close" => {
                if self.ftp.ftp_doc.is_none() {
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
                let Some(ftp) = &self.ftp.ftp_doc else {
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
                if self.link_ui.camera_job.is_some() {
                    return WebReply::error(409, "The editor is busy with the camera; wait for it to finish.");
                }
                self.start_read_ftp();
                WebReply::json(json!({ "ok": true }))
            }
            "ftp_write" => {
                let Some(ftp) = &self.ftp.ftp_doc else {
                    return WebReply::error(409, "No FTP settings file is open.");
                };
                if ftp.has_live_servers() {
                    if ftp.changed_count() == 0 {
                        return WebReply::error(400, "No FTP edits to write to the camera.");
                    }
                    if let Err(why) = ftp.validate_changed_servers(self.schema.camera.ftp_server.as_ref()) {
                        return WebReply::error(400, &why);
                    }
                }
                if !self.have_helper() {
                    return WebReply::error(409, "Camera link program not found.");
                }
                if self.link_ui.camera_job.is_some() {
                    return WebReply::error(409, "The editor is busy with the camera; wait for it to finish.");
                }
                self.start_write_ftp();
                WebReply::json(json!({ "ok": true }))
            }
            _ => WebReply::error(404, "The editor has no such request."),
        }
    }
}

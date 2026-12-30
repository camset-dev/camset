use super::*;
use camset_editor::schema::{UNMAPPED_PAGE_WORDS, UNMAPPED_WORDS};
use serde_json::{json, Value};

impl App {
    /// Every edited setting, as the window's All edits lists them (`edit_lines`): where, which setting (its key, which
    /// the page's Revert names; none for bytes no setting covers, reverted by their record), what it was and is.
    pub(super) fn web_changes(&self) -> Value {
        let Some(doc) = &self.doc else { return json!({ "changes": [] }) };
        let changes: Vec<Value> = self.edit_lines(&doc.original, &doc.edited).into_iter().map(|l| {
            let loc = l.key.as_deref().and_then(|k| self.index_of_key(k))
                .or_else(|| self.setting_index_of(l.si > 0, l.id))
                .map(|idx| {
                    let s = &self.schema.settings[idx];
                    let (menu, entry, group) = self.jump_place(s, l.si, None);
                    (s.tab.clone(), s.group.clone(), entry, group, menu)
                });
            let (tab, group, open_tab, open_group, open_menu) = match loc {
                Some((t, g, ot, og, om)) => (Some(t), Some(g), Some(ot), Some(og), om),
                None => (None, None, None, None, None),
            };
            json!({
                "section": l.si, "id": l.id, "key": l.key, "where": self.schema.camera.target_name(l.si), "name": l.name, "was": l.before, "now": l.after,
                "revert_words": self.edit_line_revert_words(&l, false),
                "tab": tab, "group": group, "open_tab": open_tab, "open_group": open_group, "open_menu": open_menu,
            })
        }).collect();
        json!({ "changes": changes })
    }

    /// A file sent up from the page, checked to be a settings file the camera saved and kept in the
    /// editor's own folder (camera/web) under its own name, in a folder of its own named by the time it came and
    /// `tag` ("B_", "Base_" or none): the page and the window name it, and offer to save or download it, by the
    /// name it came with, never one with a time stamp.
    pub(super) fn web_upload_path(&self, r: &WebRequest, tag: &str) -> Result<PathBuf, WebReply> {
        let given = percent_decode(&r.file_name);
        if let Err(e) = self.defs.open(&r.body, false) {
            // plain words; the parser's own (offsets, checksums) in Expert mode only
            let why = self.load_words(Path::new(&given), &LoadError::Parse(e));
            return Err(WebReply::error(400, &format!("Not opened: {why} Choose a settings file the camera saved.")));
        }
        let name = safe_name(given.rsplit(['/', '\\']).next().unwrap_or(""));
        let name = if name.is_empty() { "upload.DAT".to_string() } else { name };
        let dir = Self::camera_dir().join("web");
        let tag = tag.trim_end_matches('_');
        let stem = if tag.is_empty() { file_stamp() } else { format!("{}_{tag}", file_stamp()) };
        // two files in the same second each get a folder of their own: the first name free is claimed by making it
        // (another editor writing there at the same moment gets the next)
        let claimed = std::fs::create_dir_all(&dir).and_then(|_| {
            (1..1000).map(|n| if n == 1 { dir.join(&stem) } else { dir.join(format!("{stem}_{n}")) })
                .find(|f| std::fs::create_dir(f).is_ok())
                .ok_or_else(|| std::io::Error::other("no free folder name for the upload"))
        });
        let dir_made = claimed.map_err(|e| {
            let details = details(self.expert_tech_details(), &e);
            WebReply::error(500, &format!("The file could not be kept on the editor's computer: {}{details}", io_words(&e, true)))
        })?;
        let path = dir_made.join(&name);
        if let Err(e) = write_atomic(&path, &r.body) {
            let _ = std::fs::remove_dir(&dir_made);
            let details = details(self.expert_tech_details(), &e);
            return Err(WebReply::error(500, &format!("The file could not be kept on the editor's computer: {}{details}", io_words(&e, true))));
        }
        self.prune_uploads(&dir, &path);
        Ok(path)
    }

    /// What the page sent up is kept for the latest `WEB_UPLOADS_KEPT` (each file in a folder of its own; a file an
    /// older editor kept directly in `dir` counts as one); older ones are removed, except one that holds a file open
    /// now (A, B or the base) or `new`, the one just kept.
    pub(super) fn prune_uploads(&self, dir: &Path, new: &Path) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let open: Vec<&Path> = self.doc.iter().map(|d| d.path.as_path())
            .chain(self.compare.iter().map(|d| d.path.as_path()))
            .chain(self.base.iter().map(|(p, _)| p.as_path()))
            .chain(std::iter::once(new)).collect();
        let mut kept: Vec<(std::time::SystemTime, PathBuf)> = rd.flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file() || t.is_dir()))
            .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), e.path()))
            .collect();
        // newest first (by time, then by name: the names start with the time they were kept)
        kept.sort_by(|a, b| b.cmp(a));
        for (_, p) in kept.into_iter().skip(WEB_UPLOADS_KEPT) {
            if open.iter().any(|o| o.starts_with(&p)) {
                continue;
            }
            let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        }
    }

    /// Open a file the editor keeps or opened before, as the window's Backups and Recent do; over unsaved edits
    /// only when the page says to discard them (`web_unsaved`).
    pub(super) fn web_open(&mut self, path: PathBuf, discard: bool) -> WebReply {
        if let Some(no) = self.web_unsaved(discard) {
            return no;
        }
        match self.open_now(path) {
            Ok(()) => WebReply::json(json!({ "ok": true })),
            Err(_) => WebReply::error(400, &self.page_status()),
        }
    }

    pub(super) fn web_open_for(&mut self, src: Src, path: PathBuf, discard: bool, from: &str) -> WebReply {
        match src {
            Src::A => self.web_open(path, discard),
            Src::B => {
                if self.primary_doc().is_none() {
                    return WebReply::error(409, "No file is open in the editor. Read the camera or open a file first.");
                }
                if let Some(no) = self.web_unsaved_for(Src::B, discard) {
                    return no;
                }
                match self.load(&path) {
                    Ok(c) => {
                        if let Some(why) = self.compare_refusal(&c, "file B") {
                            return WebReply::error(409, &why);
                        }
                    }
                    Err(e) => return WebReply::error(400, &e),
                }
                match self.open_compare_now(path) {
                    Ok(()) => {
                        self.status = format!("{} {from}", self.status);
                        WebReply::json(json!({ "ok": true }))
                    }
                    Err(why) => WebReply::error(409, &why),
                }
            }
            Src::Base => {
                if self.compare.is_none() {
                    return WebReply::error(409, "Open file B first: the base is the file A and B both started from.");
                }
                match self.load(&path) {
                    Ok(c) => {
                        if let Some(why) = self.compare_refusal(&c, "the base file") {
                            return WebReply::error(409, &why);
                        }
                    }
                    Err(e) => return WebReply::error(400, &e),
                }
                self.open_base(path.clone());
                if !self.base.as_ref().is_some_and(|(p, _)| *p == path) {
                    return WebReply::error(500, &self.page_status());
                }
                self.status = format!("{} {from}", self.status);
                WebReply::json(json!({ "ok": true }))
            }
        }
    }

    /// The status line as the page gets it: the window's may name a file's folder and the camera's address or MAC
    /// address; the page's names the open files by name, any other folder of this user's from "~", and no address.
    pub(super) fn page_status(&self) -> String {
        // the page's own address is shown in the desktop app's Settings, never in a reply
        if self.status.starts_with(WEB_ON) {
            return WEB_ON_FOR_PAGE.to_string();
        }
        let mut s = self.status.clone();
        let mut known: Vec<&Path> = self.doc.iter().map(|d| d.path.as_path())
            .chain(self.compare.iter().map(|d| d.path.as_path()))
            .chain(self.base.iter().map(|(p, _)| p.as_path())).collect();
        known.sort_by_key(|p| std::cmp::Reverse(p.as_os_str().len()));
        for p in known {
            if let Some(name) = p.file_name().filter(|_| p.is_absolute()) {
                s = s.replace(&p.display().to_string(), &name.to_string_lossy());
            }
            if let Some(dir) = p.parent().filter(|d| d.is_absolute() && d.parent().is_some()) {
                s = s.replace(&dir.display().to_string(), &dir.file_name().unwrap_or_default().to_string_lossy());
            }
        }
        let home = home_folder();
        if !home.as_os_str().is_empty() {
            s = s.replace(&home.display().to_string(), "~");
        }
        without_addresses(&s)
    }

    /// A request that replaces file A while an unsaved-edits confirmation is open in the window or while A has unsaved
    /// edits: refused (409) unless the prompt is cleared and the page says to discard them (`ask`).
    pub(super) fn web_unsaved(&self, discard: bool) -> Option<WebReply> {
        self.web_unsaved_for(Src::A, discard)
    }

    pub(super) fn web_unsaved_for(&self, src: Src, discard: bool) -> Option<WebReply> {
        if self.unsaved_ask.is_some() {
            return Some(WebReply::error(409, "Finish answering the unsaved-edits prompt in the editor window first."));
        }
        let n = self.unsaved_for(src);
        let camera = if self.edits_on_camera_for(src) { ", written to the camera but not saved to a file," } else { "," };
        (n > 0 && !discard).then(|| WebReply::error(409, &match src {
            Src::B => format!("File B has unsaved edits ({n}){camera} and this would replace them. Download file B to keep them, or try again and choose to discard them."),
            _ => format!("The editor has unsaved edits ({n}){camera} and this would replace them. Download the file to keep them, or try again and choose to discard them."),
        }))
    }

    pub(super) fn web_unsaved_all(&self, discard: bool) -> Option<WebReply> {
        if self.unsaved_ask.is_some() {
            return Some(WebReply::error(409, "Finish answering the unsaved-edits prompt in the editor window first."));
        }
        let (na, nb) = (self.unsaved_for(Src::A), self.unsaved_for(Src::B));
        let n = na + nb;
        (n > 0 && !discard).then(|| WebReply::error(409, &format!(
            "The editor has unsaved edits ({n}) and closing would lose them. Download the files to keep them, or try again and choose to discard them.")))
    }

    /// `revision` as the page carries it (a JSON number would lose digits): the file the Write window checked. Not the
    /// state's "rev" (`web_rev`), which changes with whatever the page shows.
    #[cfg(test)]
    pub(super) fn write_rev(&self) -> String {
        self.revision().map(|r| format!("{r:016x}")).unwrap_or_default()
    }

    /// The editor's preferences the page shows in its Settings. Every switch in `WEB_EDITABLE_PREFS` can be toggled
    /// from an authenticated browser session (`web_allow_ftp` still requires HTTPS, loopback, or existing opt-in).
    /// Theme, font, zoom, and row spacing stay per-browser in the web UI.
    pub(super) fn web_prefs(&self) -> Value {
        let p = &self.prefs;
        let has_custom_paths = p.web_tls_cert.as_deref().is_some_and(|s| !s.trim().is_empty())
            && p.web_tls_key.as_deref().is_some_and(|s| !s.trim().is_empty());
        let cli_active = self.web_cli.as_ref().is_some_and(|c| c.transport_active);
        let eff_port = if cli_active { self.web.as_ref().map_or(p.web_port.unwrap_or(DEFAULT_PORT), |w| w.bind_addr.port()) } else { p.web_port.unwrap_or(DEFAULT_PORT) };
        let eff_local = if cli_active { self.web.as_ref().map_or(p.web_local_only, |w| !w.everyone) } else { p.web_local_only };
        let eff_tls = if cli_active { self.web.as_ref().map_or(p.web_tls, |w| w.tls) } else { p.web_tls };
        let eff_tls_custom = if cli_active { self.web.as_ref().map_or(p.web_tls_custom, |w| matches!(w.tls_mode, super::tls::WebTlsMode::Custom { .. })) } else { p.web_tls_custom };
        let mut out = json!({
            "expert": p.expert, "show_raw": p.show_raw, "show_record_ids": p.show_record_ids, "show_proof": p.show_proof,
            "flat_list": p.flat_list, "show_no_record": p.show_no_record, "search_all_tabs": p.search_all_tabs,
            "allow_unobserved": p.allow_unobserved, "allow_raw_edits": p.allow_raw_edits,
            "matrix_only_diff": p.matrix_only_diff, "all_memory_cols": p.all_memory_cols, "backup_on_save": p.backup_on_save,
            "reopen_last": p.reopen_last, "definitions_dir": shown_path(&self.defs.user_dir),
            "prefs_path": "the editor's settings folder",
            "theme": p.theme(), "light": p.light, "highlight_mode": p.clean_highlight_mode().slug(), "highlight_color": p.highlight_hex(), "font": p.font(), "zoom": p.clean_zoom(), "density": p.density,
            "web_at_start": p.web_at_start, "web_local_only": eff_local, "web_port": eff_port,
            "web_allow_ftp": p.web_allow_ftp || self.web_cli.as_ref().is_some_and(|c| c.allow_ftp),
            "web_tls": eff_tls,
            "web_tls_custom": eff_tls_custom,
            "web_tls_has_custom_paths": has_custom_paths,
            "web_tls_mode": match self.web.as_ref().map(|w| &w.tls_mode) {
                Some(super::tls::WebTlsMode::SelfSigned) => "self-signed",
                Some(super::tls::WebTlsMode::Custom { .. }) => "custom",
                Some(super::tls::WebTlsMode::Off) => "off",
                None if !p.web_tls => "off",
                None if p.web_tls_custom => "custom",
                None => "self-signed",
            },
            "web_running_port": self.web.as_ref().map(|w| w.bind_addr.port()),
            "web_running_local_only": self.web.as_ref().map(|w| !w.everyone),
            "web_running_tls": self.web.as_ref().map(|w| w.tls),
            "web_running_tls_custom": self.web.as_ref().map(|w| matches!(w.tls_mode, super::tls::WebTlsMode::Custom { .. })),
            "web_tls_summary": self.web.as_ref().and_then(|w| w.tls_summary.clone()),
            "web_error": self.web_error,
            "page_sets": WEB_EDITABLE_PREFS,
            "desktop": ["theme", "light", "highlight_mode", "highlight_color", "font", "zoom", "density"],
        });
        out["expert_mode_copies"] = json!(p.expert_mode_copies);
        out["expert_all_memories"] = json!(p.expert_all_memories);
        out["expert_hidden_settings"] = json!(p.expert_hidden_settings);
        out["expert_record_pages"] = json!(p.expert_record_pages);
        out["expert_tech_details"] = json!(p.expert_tech_details);
        out["expert_unlock_edits"] = json!(p.expert_unlock_edits);
        out["expert_quiet_link"] = json!(p.expert_quiet_link);
        out["expert_skip_pre_write_read"] = json!(p.expert_skip_pre_write_read);
        out["expert_skip_post_write_verify"] = json!(p.expert_skip_post_write_verify);
        out["write_safety_seen"] = json!(p.write_safety_seen);
        out["expert_menu_open"] = json!(p.clean_menu_open().slug());
        out["ai_help_mode"] = json!(p.clean_ai_help_mode().slug());
        out["fold_arrow_mode"] = json!(p.fold_arrow_slug());
        out["camera_menu_open"] = json!(self.web_camera_open_targets());
        out["compare_presets"] = json!(p.compare_presets);
        out
    }

    /// Privacy-safe list of per-camera/per-definition targets for `expert_camera_menu_open` over the Web API.
    /// Never exposes IP addresses, MAC addresses, or body serial numbers.
    pub(super) fn web_camera_open_targets(&self) -> Vec<Value> {
        let mut counts: std::collections::BTreeMap<(String, String), usize> = Default::default();
        let base_of = |k: &KnownCamera| {
            if !k.name.trim().is_empty() {
                k.name.trim().to_string()
            } else {
                self.defs.model_words(&k.model)
            }
        };
        for k in &self.prefs.cameras {
            *counts.entry((base_of(k), k.link.clone())).or_insert(0) += 1;
        }
        let mut seen_idx: std::collections::BTreeMap<(String, String), usize> = Default::default();
        let mut seen_raw: std::collections::BTreeSet<String> = Default::default();
        let mut out = Vec::new();
        for k in &self.prefs.cameras {
            let scope = k.scope_key();
            if !seen_raw.insert(scope.clone()) {
                continue;
            }
            let key_pair = (base_of(k), k.link.clone());
            let total = counts.get(&key_pair).copied().unwrap_or(1);
            let idx = if total > 1 {
                let n = seen_idx.entry(key_pair).or_insert(0);
                let cur = *n;
                *n += 1;
                Some(cur)
            } else {
                None
            };
            let mode = self.prefs.camera_menu_open_override(&scope).map_or("", MenuOpenMode::slug);
            out.push(json!({
                "id": k.web_scope_id(),
                "label": k.safe_web_label(&self.defs.model_words(&k.model), idx),
                "mode": mode,
            }));
        }
        if let Some(def) = self.fold_def_id() {
            if self.active_known_camera_for(None).is_none() && seen_raw.insert(def.clone()) {
                let mode = self.prefs.camera_menu_open_override(&def).map_or("", MenuOpenMode::slug);
                out.push(json!({
                    "id": format!("def:{def}"),
                    "label": format!("{} (fw {}, file definition)", self.schema.model_words(), self.schema.firmware()),
                    "mode": mode,
                }));
            }
        }
        for raw_key in self.prefs.expert_camera_menu_open.keys() {
            if !seen_raw.insert(raw_key.clone()) {
                continue;
            }
            let mode = self.prefs.camera_menu_open_override(raw_key).map_or("", MenuOpenMode::slug);
            let (id, label) = if raw_key.starts_with("ser:") || raw_key.starts_with("mac:") || raw_key.starts_with("ip:") || raw_key.starts_with("model:") {
                (format!("cam:{:016x}", fnv1a(raw_key.as_bytes())), "Saved camera".to_string())
            } else {
                (format!("def:{raw_key}"), raw_key.replace("_fw", " fw "))
            };
            out.push(json!({ "id": id, "label": label, "mode": mode }));
        }
        out
    }

    fn web_resolve_menu_open_target(&self, id: &str) -> Result<String, (u16, String)> {
        if id.starts_with("cam:") {
            if let Some(k) = self.prefs.cameras.iter().find(|k| k.web_scope_id() == id) {
                return Ok(k.scope_key());
            }
            if let Some(k) = self.prefs.expert_camera_menu_open.keys().find(|raw| format!("cam:{:016x}", fnv1a(raw.as_bytes())) == id) {
                return Ok(k.clone());
            }
            return Err((404, "Unknown camera override.".into()));
        }
        if let Some(def) = id.strip_prefix("def:") {
            let trimmed = def.trim();
            if trimmed.is_empty() || trimmed.contains(['/', '\\', '\0']) {
                return Err((400, "Invalid camera definition override.".into()));
            }
            return Ok(trimmed.to_string());
        }
        Err((400, "Invalid camera override id.".into()))
    }

    /// Update the global or per-camera Expert menu-opening policy from the Web UI.
    pub(super) fn web_set_menu_open(&mut self, body: &Value) -> Result<String, (u16, String)> {
        let mode_raw = body["mode"].as_str().unwrap_or("").trim();
        let cam_opt = body["camera"].as_str().map(str::trim).filter(|s| !s.is_empty());
        let valid = matches!(mode_raw, "" | "default" | "remember" | "expanded" | "collapsed");
        if !valid {
            return Err((400, "Choose remember, expanded, or collapsed.".into()));
        }
        let said = if let Some(cam_id) = cam_opt {
            let key = self.web_resolve_menu_open_target(cam_id)?;
            self.prefs.set_camera_menu_open_override(&key, mode_raw);
            if matches!(mode_raw, "" | "default") {
                "Per-camera menu state: follow default".to_string()
            } else {
                format!("Per-camera menu state: {}", MenuOpenMode::from_slug(mode_raw).label())
            }
        } else {
            self.prefs.expert_menu_open = match mode_raw {
                "" | "default" | "remember" => String::new(),
                other => other.to_string(),
            };
            format!("Menu state when opening a file: {}", self.prefs.clean_menu_open().label())
        };
        if self.doc.is_some() {
            self.apply_open_fold_policy();
        }
        self.prefs.save();
        Ok(said)
    }

    /// Update the sticky AI Photographer guide mode (`brief`, `detailed`, `off`) from the Web UI.
    pub(super) fn web_set_ai_help_mode(&mut self, body: &Value) -> Result<String, (u16, String)> {
        let raw = body["mode"].as_str().unwrap_or("").trim();
        let mode = match raw {
            "brief" => AiHelpMode::Brief,
            "detailed" => AiHelpMode::Detailed,
            "off" => AiHelpMode::Off,
            _ => return Err((400, "Choose brief, detailed, or off.".into())),
        };
        self.set_ai_help_mode(mode);
        Ok(format!("Photographer guide (AI): {}", mode.label()))
    }

    /// Change any switch in `WEB_EDITABLE_PREFS` from the authenticated page's Settings.
    /// `web_allow_ftp` stays gated by A2 (HTTPS, loopback, or existing `--web-allow-ftp` opt-in).
    pub(super) fn web_set_pref(&mut self, name: &str, value: &Value, peer: &str) -> Result<String, (u16, String)> {
        if !WEB_EDITABLE_PREFS.contains(&name) {
            return Err((400, "That is set in the desktop app.".into()));
        }
        if name == "fold_arrow_mode" {
            let Some(raw) = value.as_str() else { return Err((400, "Choose camera or tree.".into())) };
            let norm = match raw.trim() {
                "" | "camera" => "",
                "tree" => "tree",
                _ => return Err((400, "Choose camera or tree.".into())),
            };
            self.prefs.fold_arrow_mode = norm.into();
            self.prefs.save();
            return Ok(format!(
                "Collapsible row arrow keys: {}",
                if norm == "tree" { "collapse/expand first (Tree view)" } else { "move between panes (Sony camera)" }
            ));
        }
        let Some(v) = value.as_bool() else { return Err((400, "Send true or false.".into())) };
        let said = match name {
            "show_record_ids" => {
                self.prefs.show_record_ids = v;
                "Record IDs beside setting names"
            }
            "show_proof" => {
                self.prefs.show_proof = v;
                "Whether each setting was proved"
            }
            "show_raw" => {
                self.prefs.show_raw = v;
                self.show_raw = v;
                "Raw numeric codes"
            }
            "flat_list" => {
                self.set_flat_list(v);
                "A group's settings as one flat list"
            }
            "show_no_record" => {
                self.set_show_no_record(v);
                "The camera's menu rows the file does not hold"
            }
            "search_all_tabs" => {
                self.set_search_all_tabs(v);
                "Search every tab"
            }
            "matrix_only_diff" => {
                self.prefs.matrix_only_diff = v;
                self.cmp_mem.matrix_only_diff = v;
                self.cmp_mem.matrix_only_same = false;
                "Compare starts with only the differences"
            }
            "all_memory_cols" => {
                self.prefs.all_memory_cols = v;
                if self.doc.is_some() && self.cols.iter().all(|c| c.src == Src::A) {
                    self.cols = self.start_cols();
                }
                "A second shooting mode's memories in the default columns"
            }
            "expert" => {
                self.prefs.expert = v;
                "Expert mode"
            }
            "expert_mode_copies" => {
                self.prefs.expert_mode_copies = v;
                "Separate shooting-mode copies"
            }
            "expert_all_memories" => {
                self.prefs.expert_all_memories = v;
                "Every memory set in Editing and Compare"
            }
            "expert_hidden_settings" => {
                self.prefs.expert_hidden_settings = v;
                "Internal, derived, and split settings"
            }
            "expert_record_pages" => {
                self.prefs.expert_record_pages = v;
                "Unmapped records and Record map pages"
            }
            "expert_tech_details" => {
                self.prefs.expert_tech_details = v;
                "Mapping notes, record addresses, Open with…, and diagnostic logs"
            }
            "expert_unlock_edits" => {
                self.prefs.expert_unlock_edits = v;
                "Unlock view-only, unverified, and protected settings for editing"
            }
            "expert_quiet_link" => {
                self.prefs.expert_quiet_link = v;
                "Skip camera connection popups"
            }
            "expert_skip_pre_write_read" => {
                self.prefs.expert_skip_pre_write_read = v;
                "Skip pre-write camera read and change check"
            }
            "expert_skip_post_write_verify" => {
                self.prefs.expert_skip_post_write_verify = v;
                "Skip post-write read-back verification"
            }
            "write_safety_seen" => {
                self.prefs.write_safety_seen = v;
                "Write safety tip acknowledged"
            }
            "allow_unobserved" => {
                self.prefs.allow_unobserved = v;
                self.allow_unobserved = v;
                "Offer values not checked on the camera yet"
            }
            "allow_raw_edits" => {
                self.prefs.allow_raw_edits = v;
                self.allow_raw_edits = v;
                "Allow raw edits on unmapped records"
            }
            "backup_on_save" => {
                self.prefs.backup_on_save = v;
                "Keep a copy of a file before Save As replaces it"
            }
            "reopen_last" => {
                self.prefs.reopen_last = v;
                "Reopen the last files, mode and page at start"
            }
            "web_at_start" => {
                self.prefs.web_at_start = v;
                "Turn the web page on when the editor starts"
            }
            "web_allow_ftp" => {
                if v && !self.web_ftp_allowed_for_peer(peer) {
                    return Err((403, super::ftp::WEB_FTP_IN_DESKTOP.into()));
                }
                self.prefs.web_allow_ftp = v;
                if let Some(cli) = &mut self.web_cli {
                    cli.allow_ftp = v;
                }
                "Allow FTP settings over plain HTTP on the local network"
            }
            _ => return Err((400, "That is set in the desktop app.".into())),
        };
        self.caches.rows_cache.borrow_mut().clear();
        self.sync_expert_state();
        self.prefs.save();
        Ok(format!("{said}: {}", if v { "on" } else { "off" }))
    }

    /// Reset only the switches the web page may change (`WEB_DISPLAY_PREFS`) back to `Prefs::default()`,
    /// preserving all desktop-only preferences, recent files, backups settings, saved cameras, and web settings.
    pub(super) fn web_reset_display_prefs(&mut self) -> String {
        let d = Prefs::default();
        self.prefs.show_record_ids = d.show_record_ids;
        self.prefs.show_proof = d.show_proof;
        self.prefs.show_raw = d.show_raw;
        self.show_raw = d.show_raw;
        self.set_flat_list(d.flat_list);
        self.set_show_no_record(d.show_no_record);
        self.set_search_all_tabs(d.search_all_tabs);
        self.prefs.matrix_only_diff = d.matrix_only_diff;
        self.cmp_mem.matrix_only_diff = d.matrix_only_diff;
        self.cmp_mem.matrix_only_same = false;
        self.prefs.all_memory_cols = d.all_memory_cols;
        if self.doc.is_some() && self.cols.iter().all(|c| c.src == Src::A) {
            self.cols = self.start_cols();
        }
        self.prefs.expert_all_memories = d.expert_all_memories;
        self.prefs.expert_hidden_settings = d.expert_hidden_settings;
        self.prefs.expert_record_pages = d.expert_record_pages;
        self.prefs.expert_quiet_link = d.expert_quiet_link;
        self.prefs.expert_menu_open = d.expert_menu_open;
        self.prefs.expert_camera_menu_open = d.expert_camera_menu_open;
        self.prefs.ai_help_mode = d.ai_help_mode;
        self.prefs.fold_arrow_mode = d.fold_arrow_mode;
        self.caches.rows_cache.borrow_mut().clear();
        self.sync_expert_state();
        if self.doc.is_some() {
            self.apply_open_fold_policy();
        }
        self.prefs.save();
        "Display preferences reset to defaults".into()
    }

    /// The Unmapped records page (`unmapped_view`): every record of the set no setting names, its shape and value,
    /// changeable as a number while Allow raw edits is on. `q` matches the record id, `only` keeps the edited ones.
    pub(super) fn web_unmapped(&self, target: usize, q: &str, only: bool) -> Value {
        // a file of no sections (a damaged or hand-made one) has no rows
        let Some((section, orig)) = self.doc.as_ref().and_then(|d| d.edited.sections.get(target).zip(d.original.sections.get(target))) else {
            return json!({ "rows": [] });
        };
        let in_set = target != 0;
        let rows: Vec<Value> = section.records().iter()
            .filter(|r| self.schema.find(in_set, r.id).is_none())
            .filter_map(|r| {
                let hex = format!("0x{:04x}", r.id);
                let changed = orig.get(r.id).is_some_and(|o| o.value != r.value);
                ((q.is_empty() || hex.contains(q)) && (!only || changed)).then(|| json!({
                    "id": r.id, "hex": hex, "shape": format!("{}×{}", r.elem_size, r.count), "value": r.display_value(), "int": r.as_int(), "changed": changed,
                }))
            }).collect();
        json!({ "allow_raw_edits": self.allow_raw_edits, "editable": self.editable() && self.allow_raw_edits, "rows": rows,
            "about": UNMAPPED_PAGE_WORDS })
    }

    /// The record map (`records_view`): every record of the set in file order with its byte offset, shape, the
    /// setting it belongs to and its value; a record longer than 8 bytes carries its bytes (all of them, or those
    /// in `open`) with the fields the definition knows in it; a setting's link lands where Edit shows it in the page's
    /// camera menu `menu` (`web_place`).
    pub(super) fn web_records(&self, target: usize, q: &str, only_unmapped: bool, only_edited: bool, open: Option<&[u16]>, menu: Option<&str>) -> Value {
        let Some(doc) = &self.doc else { return json!({ "rows": [] }) };
        let in_set = target != 0;
        // fields the definition knows inside array records (16-bit fields at byte offsets): id -> [(offset, name, index)]
        let mut fields: BTreeMap<u16, Vec<(u16, String, u16)>> = BTreeMap::new();
        for s in &self.schema.settings {
            if let Some(ix) = s.index.filter(|ix| ix & camset::FIELD != 0) {
                if (in_set && s.in_sets) || (!in_set && s.area == "global") {
                    fields.entry(s.id).or_default().push((ix & !camset::FIELD, s.name.clone(), ix));
                }
            }
        }
        // where each record starts, by the framing of the file's container block
        let offsets = doc.edited.record_offsets(target);
        // a file of no sections (a damaged or hand-made one) has no rows
        let (Some(section), Some(orig)) = (doc.edited.sections.get(target), doc.original.sections.get(target)) else { return json!({ "rows": [] }) };
        let mut rows = Vec::new();
        for (ri, r) in section.records().iter().enumerate() {
            let off = offsets.get(ri).copied().unwrap_or_default();
            let setting = self.schema.find(in_set, r.id);
            let edited = orig.get(r.id).is_some_and(|o| o.value != r.value);
            let value = match setting {
                Some(s) if s.text.is_some() => r.text().unwrap_or_default(),
                Some(s) if s.scalar && s.index.is_none() => Self::describe(s, r.as_int()),
                Some(s) if !s.scalar && s.index.is_none() => Self::describe_record_elements(s, r).unwrap_or_else(|| r.display_value()),
                Some(_) => r.display_value(),
                None => String::new(),
            };
            let hex = format!("0x{:04x}", r.id);
            if (only_unmapped && setting.is_some()) || (only_edited && !edited) {
                continue;
            }
            if !q.is_empty() && !hex.contains(q) && !setting.is_some_and(|s| s.name.to_lowercase().contains(q) || s.group.to_lowercase().contains(q)) && !value.to_lowercase().contains(q) {
                continue;
            }
            let big = r.value.len() > 8;
            let bytes = (big && open.is_none_or(|o| o.contains(&r.id))).then(|| {
                let mut dump = String::new();
                for (n, chunk) in r.value.chunks(16).enumerate() {
                    let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
                    let asc: String = chunk.iter().map(|&b| if (32..127).contains(&b) { b as char } else { '.' }).collect();
                    dump += &format!("{:04x}  {:<47}  {}\n", n * 16, hex.join(" "), asc);
                }
                let mut known = Vec::new();
                if let Some(fs) = fields.get(&r.id) {
                    dump += "fields:\n";
                    let mut fs = fs.clone();
                    fs.sort();
                    for (off, name, ix) in fs {
                        let v = r.get(Some(ix)).map(|v| v.to_string()).unwrap_or_default();
                        dump += &format!("  @{off:<4} {name} = {v}\n");
                        known.push(json!([off, name, v]));
                    }
                }
                json!({ "dump": dump.trim_end(), "fields": known })
            });
            let raw = r.display_value();
            let short = if raw.chars().count() > 24 { format!("{}…", raw.chars().take(24).collect::<String>()) } else { raw.clone() };
            let setting = setting.map(|s| self.with_place(json!({ "key": s.key, "name": s.name, "tab": s.tab, "group": s.group, "note": s.note_shown(self.expert_tech_details()),
                "title": match fields.get(&r.id) { Some(fs) if fs.len() > 1 => format!("{} known fields ({}, …)", fs.len(), s.name), _ => s.name.clone() } }), s, target, menu));
            rows.push(json!({ "offset": format!("{off:06x}"), "id": r.id, "hex": hex, "shape": format!("{}×{}", r.elem_size, r.count), "big": big,
                "setting": setting, "value": value, "raw": short, "raw_full": raw, "edited": edited, "bytes": bytes }));
        }
        let name = self.schema.camera.target_name(target);
        json!({ "name": name, "title": format!("{name}: records in file order"), "rows": rows, "unmapped_words": UNMAPPED_WORDS })
    }

    /// The Backups window's list (`list_backups`), newest first, and the two folders it comes from (home as "~").
    /// Each copy by its folder ("originals" or "camera") and its file name, which `open_backup` takes: no folder of
    /// this computer.
    pub(super) fn web_backups(&self) -> Value {
        let list: Vec<Value> = Self::list_backups().iter().map(|b| json!({ "when": b.when, "kind": b.kind, "folder": b.folder,
            "name": b.path.file_name().unwrap_or_default().to_string_lossy() })).collect();
        json!({ "dirs": { "originals": shown_path(&Self::originals_dir()), "camera": shown_path(&Self::camera_dir()) }, "list": list })
    }

    /// The copy `open_backup` opens, out of the Backups list as it is now (`list`): only a copy it holds, which the page
    /// names by its folder ("originals" or "camera") and its file name, the copy's own within its folder. The list may
    /// have changed since the page was given it (a read, a write or a file opened adds copies at the top and moves the
    /// rest down, and the other folder may hold a copy of the same name): the copy named is opened wherever it is in
    /// the list now, or none. A page older than the editor names no folder and is asked to reload. Two names in one
    /// folder that read the same as text (a name that is not valid Unicode) are refused rather than either opened.
    pub(super) fn listed_backup(list: Vec<Backup>, folder: Option<&str>, name: Option<&str>) -> Result<Backup, WebReply> {
        let not_kept = || WebReply::error(400, "That is not one of the copies the editor keeps.");
        let Some(name) = name else { return Err(not_kept()) };
        let Some(folder) = folder else {
            return Err(WebReply::error(400, "This page is older than the editor: reload the page, then open the copy again."));
        };
        let mut same = list.into_iter().filter(|b| b.folder == folder && b.path.file_name().is_some_and(|f| f.to_string_lossy() == name));
        match (same.next(), same.next()) {
            (Some(b), None) => Ok(b),
            (None, _) => Err(not_kept()),
            (Some(_), Some(_)) => Err(WebReply::error(409, "Two copies in that folder have names the page cannot tell apart: open the copy from Backups in the desktop app.")),
        }
    }

    /// The Edit history window: every record each edit of the session changed, with its value before and after
    /// (snapshot i is the file before edit i; the next snapshot for the same file, or that file as it is now, is after).
    pub(super) fn web_history(&self) -> Value {
        if self.primary_doc().is_none() { return json!({ "steps": [] }); }
        let mut steps = Vec::new();
        for (i, entry) in self.undo.iter().enumerate() {
            let Some(doc) = self.doc_for(entry.src) else { continue };
            let (_, after) = self.history_after(i, &doc.edited);
            // setting by setting, as the window's History lists them (`edit_lines`), a Revert putting back that setting alone
            for l in self.edit_lines(&entry.snapshot, after) {
                let loc = l.key.as_deref().and_then(|k| self.index_of_key(k))
                    .or_else(|| self.setting_index_of(l.si > 0, l.id))
                    .map(|idx| {
                        let s = &self.schema.settings[idx];
                        let (menu, tab_entry, group) = self.jump_place(s, l.si, None);
                        (s.tab.clone(), s.group.clone(), tab_entry, group, menu)
                    });
                let (tab, group, open_tab, open_group, open_menu) = match loc {
                    Some((t, g, ot, og, om)) => (Some(t), Some(g), Some(ot), Some(og), om),
                    None => (None, None, None, None, None),
                };
                steps.push(json!({
                    "step": i, "src": Self::web_src(entry.src), "file": entry.src.letter(),
                    "section": l.si, "id": l.id, "key": l.key, "name": self.placed_name(l.si, &l.name),
                    "before": l.before, "after": l.after,
                    "revert": self.editable_src(entry.src), "revert_words": self.history_revert_words(i, &l, &doc.edited),
                    "tab": tab, "group": group, "open_tab": open_tab, "open_group": open_group, "open_menu": open_menu,
                }));
            }
        }
        json!({ "steps": steps })
    }

    /// What the state carries of the camera for the top bar's 📷 button and the welcome page, every few seconds: the
    /// link as a word, whether the editor is busy with the camera, and the button's text, colour and hover text,
    /// naming the camera by the person's name for it, never by its address.
    pub(super) fn web_camera_button(&self) -> Value {
        let p = &self.prefs;
        let (state, up) = match &self.link_ui.link_state {
            LinkState::Up { at } => (format!("last read {}", when_words(at)), Some(true)),
            LinkState::Down { .. } => ("disconnected".to_string(), Some(false)),
            LinkState::Untried => ("not checked".to_string(), None),
        };
        // the window's words (`camera_button_text`), without the address
        let text = self.camera_button_text(false);
        let which = p.current_camera().and_then(|i| camera_words(&p.cameras[i].name, Some(&self.defs.model_words(&p.cameras[i].model)))).map(|w| format!("{w}\n")).unwrap_or_default();
        json!({
            "link": p.link, "busy": self.link_ui.camera_job.is_some(),
            "button": { "text": text, "up": up, "tip": format!("{which}{text} · {state}\nClick to open Connect to the camera") },
        })
    }

    /// The camera cards of Connect to the camera and Settings > Camera link (`camera_cards`, and the answer of every
    /// camera request): the link, the last search and what it found, the setup steps and their ticks, the known
    /// cameras, the address and whether a login is saved for the camera, the helper's file name; and the top bar's
    /// 📷 button.
    /// Sanitized status snapshot of the in-app Sony Camera Remote SDK setup helper for the web UI.
    pub(super) fn web_sdk_status(&self) -> Value {
        use crate::camera::sdk_setup::{
            host_sdk_os, managed_camera_link_dir, managed_probe_outdated, managed_sdk_ready, SdkBuildOutcome, SONY_SDK_URL,
        };
        let scrub = |s: &str| {
            let home = home_folder();
            let out = if !home.as_os_str().is_empty() {
                s.replace(&home.display().to_string(), "~")
            } else {
                s.to_string()
            };
            without_addresses(&out)
        };
        let cfg_dir = camset_editor::schema::config_dir();
        let sdk_cached = if cfg!(test) { false } else { managed_sdk_ready(&cfg_dir) };
        let probe_outdated = sdk_cached && managed_probe_outdated(&cfg_dir);
        let tools = self.link_ui.sdk_setup.tools.as_ref().map(|t| {
            json!({
                "ready": t.ready,
                "cmake": { "ok": t.cmake.ok, "name": t.cmake.name, "detail": scrub(&t.cmake.detail), "hint_cmd": t.cmake.hint_cmd, "hint_url": t.cmake.hint_url },
                "compiler": { "ok": t.compiler.ok, "name": t.compiler.name, "detail": scrub(&t.compiler.detail), "hint_cmd": t.compiler.hint_cmd, "hint_url": t.compiler.hint_url },
                "extra_note": t.extra_note.as_deref().map(scrub),
            })
        });
        let building = self.link_ui.sdk_setup.building.as_ref().and_then(|b| {
            b.lock().ok().map(|p| {
                let tail: String = if p.log.len() > 24_000 {
                    let start = p.log.char_indices().rev().nth(23_999).map_or(0, |(i, _)| i);
                    p.log[start..].to_string()
                } else {
                    p.log.clone()
                };
                json!({
                    "stage": scrub(&p.stage),
                    "secs": p.started.elapsed().as_secs(),
                    "cancelling": p.cancel.load(std::sync::atomic::Ordering::Relaxed),
                    "log": scrub(&tail),
                })
            })
        });
        let outcome = self.link_ui.sdk_setup.last_outcome.as_ref().map(|o| match o {
            SdkBuildOutcome::Ok { probe_path, note } => json!({
                "ok": true,
                "probe_path": shown_path(probe_path),
                "note": note.as_deref().map(scrub),
            }),
            SdkBuildOutcome::Err(msg) => json!({
                "ok": false,
                "error": scrub(msg),
            }),
        });
        let log_tail = if self.link_ui.sdk_setup.last_log.len() > 24_000 {
            let start = self.link_ui.sdk_setup.last_log.char_indices().rev().nth(23_999).map_or(0, |(i, _)| i);
            scrub(&self.link_ui.sdk_setup.last_log[start..])
        } else {
            scrub(&self.link_ui.sdk_setup.last_log)
        };
        json!({
            "want_os": host_sdk_os().unwrap_or("OS"),
            "sony_url": SONY_SDK_URL,
            "managed_dir": shown_path(&managed_camera_link_dir(&cfg_dir)),
            "checking_tools": self.link_ui.sdk_setup.checking_tools.is_some(),
            "tools": tools,
            "sdk_cached": sdk_cached,
            "probe_outdated": probe_outdated,
            "building": building,
            "outcome": outcome,
            "log": log_tail,
            "max_upload_bytes": MAX_SDK_UPLOAD_BODY,
        })
    }

    pub(super) fn web_camera(&self, peer: &str) -> Value {
        let (p, expert) = (&self.prefs, self.expert_tech_details());
        let cams = &p.cameras;
        let found: Vec<Value> = self.link_ui.discovered.iter().enumerate().map(|(i, d)| {
            let k = known_index(cams, d);
            let (link, second) = d.link_lines();
            let known_ser = k.map(|i| cams[i].serial.as_str()).unwrap_or("");
            let serial = preferred_serial(known_ser, d.serial());
            let mac = Some(norm_mac(&d.mac)).filter(|m| !m.is_empty()).or_else(|| k.map(|i| norm_mac(&cams[i].mac))).unwrap_or_default();
            json!({ "index": i, "model": d.model, "own_name": d.name.trim(), "link": link, "link_note": second, "link_hover": d.link_hover(),
                "name": k.map(|i| cams[i].name.clone()).unwrap_or_default(),
                "can_name": k.is_some() || !d.serial().is_empty() || !norm_mac(&d.mac).is_empty() || d.is_network(),
                "serial": serial, "serial_why": serial_why(d, expert), "mac": mac,
                "mac_why": if d.by_address() { "This computer's network table held no MAC address for the camera's address. Learned when the editor first connects to it" } else { LEARNED_ON_CONNECT } })
        }).collect();
        let known: Vec<Value> = cams.iter().enumerate().map(|(i, k)| json!({ "index": i, "name": k.name, "model": k.model, "serial": k.serial,
            "mac": k.mac, "ip": k.ip, "link": k.link_text(), "last_seen": when_words(&k.last_seen) })).collect();
        let found_line = self.found_line();
        let (steps, note) = self.setup_steps();
        let checks: Vec<bool> = (0..steps.len()).map(|i| self.link_ui.connect_checks.get(i).copied().unwrap_or(false)).collect();
        // the steps follow their rule when it changes (`follow_steps_rule`), else stay as they were left
        let rule = steps_open(cams.len(), self.link_ui.discovered.len());
        let helper = match (&p.probe_path, self.probe_path()) {
            (Some(chosen), _) => file_name_of(chosen),
            (None, Some(f)) => format!("(found) {}", file_name_of(&f.display().to_string())),
            (None, None) => "(not found)".into(),
        };
        // whether a login is saved for the camera the next action goes to: never the file's place, never the pair
        let (own, default) = credentials_state_for(&Self::read_credentials().unwrap_or_default(), &p.active_macs());
        let login_note = match (own, default) {
            (true, _) => "A user name and password are saved on the editor's computer for this camera.",
            (false, true) => "This camera has no user name and password of its own on the editor's computer; the default pair saved there is used.",
            (false, false) => "No user name and password are saved yet. They are entered in the desktop app, on the computer that runs the editor.",
        };
        // the top bar's camera button, its colour and its hover text
        let (state, said, up) = match &self.link_ui.link_state {
            LinkState::Up { at } => (format!("last read {}", when_words(at)), format!("The camera answered at {}", self.stamp_words(at)), Some(true)),
            LinkState::Down { why } => ("disconnected".to_string(), format!("Camera action failed: {why}"), Some(false)),
            LinkState::Untried => ("not checked".to_string(), "No camera action yet this session".to_string(), None),
        };
        let text = self.camera_button_text(true);
        let which = p.current_camera().and_then(|i| camera_words(&cams[i].name, Some(&self.defs.model_words(&cams[i].model)))).map(|w| format!("{w}\n")).unwrap_or_default();
        let login_allowed = self.web_ftp_allowed_for_peer(peer);
        let login_disabled_why = (!login_allowed).then_some(
            "Camera network logins require HTTPS (TLS), a local loopback connection, or \"Allow FTP settings over plain HTTP\" (--web-allow-ftp).",
        );
        let mut out = json!({
            "link": p.link, "ip": p.camera_ip, "address_hint": self.schema.camera.text.address_hint.as_deref().filter(|h| !h.is_empty()),
            "busy": self.link_ui.camera_job.is_some(), "msg": self.link_ui.discover_msg, "search_tip": search_tip(),
            "detail": if expert && self.link_ui.discover_detail != self.link_ui.discover_text { self.link_ui.discover_detail.as_str() } else { "" },
            "detail_note": (!expert && self.link_ui.discovered.is_empty() && !self.link_ui.discover_detail.is_empty()).then_some(EXPERT_LINK_NOTE),
            "text": if expert { self.link_ui.discover_text.as_str() } else { "" },
            "found": found,
            "found_line": found_line,
            "known": known, "learned": LEARNED_ON_CONNECT, "steps": steps, "steps_note": note.filter(|n| !n.is_empty()), "checks": checks,
            "steps_open": if rule != self.link_ui.steps_rule { rule } else { self.link_ui.steps_shown },
            "have_helper": self.have_helper(),
            "helper": helper,
            "probe_custom": p.probe_path.is_some(),
            "credentials_note": (p.link == "network").then_some(login_note),
            "login_saved": own || default,
            "login_allowed": login_allowed,
            "login_disabled_why": login_disabled_why,
            "sdk": self.web_sdk_status(),
            "button": { "text": text, "up": up, "tip": format!("{which}{text} · {state}\n{said}\nClick to open Connect to the camera") },
        });
        let ip = p.camera_ip.trim();
        out["net_checking"] = json!(self.link_ui.net_check.is_some());
        if p.link == "network" {
            if let Some(h) = self.link_ui.net_health.as_ref().filter(|h| h.ip == ip) {
                out["net_health"] = json!({
                    "ip": h.ip,
                    "grade": h.grade.as_str(),
                    "sent": h.sent,
                    "received": h.received,
                    "avg_ms": h.avg_ms,
                    "ptp_open": h.ptp_open,
                    "summary": h.summary,
                    "detail": h.detail,
                });
            }
        }
        out
    }
}

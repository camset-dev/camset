use super::server::*;
use super::*;
use serde_json::{json, Value};

impl App {
    pub(crate) fn web_answer(&mut self, r: &WebRequest) -> WebReply {
        self.poll_net_check();
        let body: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
        let action = body["action"].as_str().unwrap_or(r.name.as_str());
        let target = body["target"].as_u64().unwrap_or(0) as usize;
        let edit_only = matches!(action,
            "all_settings" | "tab" | "main" | "unmapped" | "records" | "raw_set"
            | "memories" | "recall" | "register" | "memory_copy"
            | "mymenu_page" | "mymenu" | "mymenu_slot" | "changes"
        );
        let needs_any = !edit_only && !matches!(action,
            "state" | "read" | "read_b" | "open" | "dismiss" | "retry" | "put_back" | "sample" | "backups" | "open_backup"
            | "prefs" | "reset_display_prefs" | "changelog" | "open_recent" | "clear_recent" | "reload_schemas" | "camera_link" | "camera_search"
            | "camera_use" | "camera_name" | "camera_forget" | "camera_check" | "camera_steps" | "switch_usb"
            | "camera_cards" | "camera_net_check" | "camera_report" | "open_last_report" | "send_cancel"
            | "ftp_unlock" | "ftp_unlock_cancel" | "ftp_state" | "ftp_set" | "ftp_set_server" | "ftp_revert"
            | "ftp_revert_server" | "ftp_revert_all" | "ftp_close" | "ftp_download" | "ftp_read" | "ftp_write"
        );
        if edit_only && self.doc.is_none() {
            return WebReply::error(409, "No file A is open in the editor. Read the camera or open a file first.");
        }
        if needs_any && self.primary_doc().is_none() {
            return WebReply::error(409, "No file is open in the editor. Read the camera or open a file first.");
        }
        let target_src = if matches!(action, "set" | "revert" | "restore" | "activate") {
            match Self::web_write_src(&body) {
                Ok(s) => s,
                Err(e) => return e,
            }
        } else if action == "csv" && self.doc.is_none() {
            Src::B
        } else {
            Src::A
        };
        if matches!(action, "set" | "revert" | "restore" | "activate") && self.doc_for(target_src).is_none() {
            return WebReply::error(409, if target_src == Src::B { "No file B is open." } else { "No file A is open." });
        }
        let needs_target = matches!(action, "all_settings" | "tab" | "main" | "set" | "revert" | "restore" | "activate" | "unmapped" | "records" | "raw_set" | "csv");
        let target_ok = if matches!(action, "set" | "revert" | "restore" | "activate") {
            target < self.n_sections_for(target_src)
        } else {
            self.shown_sections_for(target_src).contains(&target)
        };
        if needs_target && !target_ok {
            return WebReply::error(400, "This file has no such set.");
        }
        let from = "from the web page".to_string();
        let discard = r.discard || body["discard"].as_bool() == Some(true);
        if let Some(m) = body["menu"].as_str().filter(|m| action != "state" && self.schema.camera.menu_named(m).is_none()) {
            return WebReply::error(400, &format!("This camera's definition has no camera menu named \"{m}\". The page asks for its menus again in a moment; try again then."));
        }
        let by_filter = match action {
            "recall" | "register" => body["shown"].as_bool() == Some(true),
            "csv" => body["compare"].as_bool() == Some(true) && body["live_modes"].as_bool() != Some(true),
            "copy" | "copy_rows" | "merge" => true,
            _ => false,
        };
        if by_filter && !self.menus().is_empty() && !body["menu"].is_string() {
            return WebReply::error(400, "Not done: the page did not say which camera menu its rows are in. Reload the page and try again.");
        }
        let menu = self.web_menu(&body, target);
        let menu = menu.as_deref();
        match action {
            "state" | "all_settings" | "tab" | "option_page" | "family_table" | "main" | "set" | "revert" | "restore"
            | "revert_record" | "revert_flagged" | "activate" | "undo" | "redo" | "changes"
            | "changelog" | "mymenu_page" | "mymenu" | "mymenu_slot" => {
                self.web_answer_menu_edit(action, target, target_src, menu, &body, &from)
            }
            "memories" | "recall" | "register" | "memory_copy" | "compare" | "compare_records"
            | "compare_live_modes" | "copy_live_mode" | "compare_cell" | "copy" | "copy_rows" | "merge" => {
                self.web_answer_memories_compare(action, menu, &body, &from)
            }
            "read" | "read_b" | "send_check" | "send_cancel" | "send" | "put_back" | "dismiss" | "retry"
            | "switch_usb" | "camera_search" | "camera_net_check" | "camera_cards" | "camera_report" | "open_last_report"
            | "camera_link" | "camera_use" | "camera_name" | "camera_forget" | "camera_check" | "camera_steps" => {
                self.web_answer_camera_link(action, discard, &body, &from)
            }
            "ftp_unlock" | "ftp_unlock_cancel" | "ftp_state" | "ftp_set" | "ftp_set_server" | "ftp_revert"
            | "ftp_revert_server" | "ftp_revert_all" | "ftp_close" | "ftp_download" | "ftp_read" | "ftp_write" => {
                self.web_answer_ftp(action, &r.peer, &body, &from)
            }
            _ => self.web_answer_files_prefs(action, r, target, discard, &body, &from),
        }
    }

    fn web_answer_menu_edit(&mut self, action: &str, target: usize, target_src: Src, menu: Option<&str>, body: &Value, from: &str) -> WebReply {
        match action {
            "state" => {
                let t = if self.shown_sections().contains(&target) { target } else { 0 };
                let m = self.web_menu(body, t);
                WebReply::json(self.web_state_in(t, m.as_deref()))
            }
            "all_settings" => WebReply::json(self.web_all_settings(target, menu)),
            "tab" => WebReply::json(self.web_tab(target, menu, body["tab"].as_str(), body["q"].as_str().unwrap_or(""))),
            "option_page" => WebReply::json(self.web_option_page(target, menu, body)),
            "family_table" => WebReply::json(self.web_family_table(target, menu, body)),
            "main" => WebReply::json(self.web_main(target, body["set"].as_u64().unwrap_or(0) as usize, menu)),
            "set" => {
                let col_check = if let Some(c) = body.get("col").filter(|c| !c.is_null()) {
                    match self.col_from_json(c) {
                        Some(col) if !col.editable() => Err((409, "The base file is read-only and never changed.")),
                        Some(col) if col.src == target_src && col.section == target => Ok(()),
                        _ => Err((400, "This file has no such column.")),
                    }
                } else {
                    Ok(())
                };
                self.with_active_src(target_src, |app| app.web_set(target, body, from, col_check))
            }
            "revert" if body["key"].as_str() == Some(MYMENU_LINE) && !self.expert_unlock_edits() => {
                self.with_active_src(target_src, |app| {
                    if !app.editable() {
                        return WebReply::error(409, &app.view_only_why(true));
                    }
                    let (words, acts) = app.mymenu_revert_all();
                    if let Some(why) = app.apply(acts) {
                        return WebReply::error(409, &why);
                    }
                    app.status = app.with_moved(format!("{words} {from}"));
                    WebReply::json(json!({ "ok": true }))
                })
            }
            "revert" => self.with_active_src(target_src, |app| {
                let Some(linked) = app.web_linked(target, body["key"].as_str().unwrap_or("")) else { return WebReply::error(404, "No such setting here.") };
                if !app.editable() {
                    return WebReply::error(409, &app.view_only_why(true));
                }
                if let Some(why) = app.apply(app.revert_actions(&linked, target)) {
                    return WebReply::error(409, &why);
                }
                app.status = app.with_moved(format!("{} reverted {from}", linked[0].name));
                WebReply::json(json!({ "ok": true }))
            }),
            "restore" => self.with_active_src(target_src, |app| {
                let Some(linked) = app.web_linked(target, body["key"].as_str().unwrap_or("")) else { return WebReply::error(404, "No such setting here.") };
                if !app.editable() {
                    return WebReply::error(409, &app.view_only_why(true));
                }
                let odd = linked.iter().filter(|l| l.copy_of.is_some() && !app.shape_ok_in(l, target) && app.put_back_value(l, target).is_some()).count();
                let Some((words, acts)) = app.put_back_choice(&linked, target) else {
                    if odd > 0 {
                        return WebReply::error(409, &app.left_alone(Left { copies_shape: odd, ..Default::default() }));
                    }
                    return WebReply::error(409, "Nothing to put back: this setting holds what the camera keeps here.");
                };
                match app.web_untick_apply(acts, body) {
                    Ok(()) => {}
                    Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
                    Err(Err(why)) => return WebReply::error(409, &why),
                }
                app.status = app.with_moved(app.with_left(&format!("{}: {} {from}", linked[0].name, words.to_lowercase()), Left { copies_shape: odd, ..Default::default() }));
                WebReply::json(json!({ "ok": true }))
            }),
            "revert_record" => {
                if !self.editable() {
                    return WebReply::error(409, &self.view_only_why(true));
                }
                let si = body["section"].as_u64().and_then(|i| usize::try_from(i).ok()).unwrap_or(usize::MAX);
                let Some(id) = body["id"].as_u64().and_then(|i| u16::try_from(i).ok()) else { return WebReply::error(400, "Name a record.") };
                if si >= self.n_sections() {
                    return WebReply::error(400, "This file has no such set.");
                }
                let (words, acts) = if self.mymenu_record(si, id) { self.mymenu_revert_all() } else { (format!("Record 0x{id:04x} reverted"), vec![Action::Revert(si, (id, None))]) };
                if let Some(why) = self.apply(acts) {
                    return WebReply::error(409, &why);
                }
                self.status = self.with_moved(format!("{words} {from}"));
                WebReply::json(json!({ "ok": true }))
            }
            "revert_flagged" => {
                let src = match Self::web_write_src(body) { Ok(s) => s, Err(e) => return e };
                if self.doc_for(src).is_none() {
                    return WebReply::error(409, if src == Src::B { "No file B is open." } else { "No file A is open." });
                }
                self.with_active_src(src, |app| {
                    if !app.editable() {
                        return WebReply::error(409, &app.view_only_why(true));
                    }
                    let fixes: Vec<Vec<Action>> = app.write_issues().iter().filter_map(|is| app.issue_fix(is).map(|(_, a)| a)).collect();
                    let n = fixes.len();
                    match app.web_untick_apply(fixes.into_iter().flatten().collect(), body) {
                        Ok(()) => {}
                        Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
                        Err(Err(why)) => return WebReply::error(409, &why),
                    }
                    app.status = app.with_moved(format!("{n} flagged value(s) reverted {from}"));
                    WebReply::json(json!({ "ok": true }))
                })
            }
            "activate" => {
                let col_check = if let Some(c) = body.get("col").filter(|c| !c.is_null()) {
                    match self.col_from_json(c) {
                        Some(col) if !col.editable() => Err((409, "The base file is read-only and never changed.")),
                        Some(col) if col.src == target_src && col.section == target => Ok(()),
                        _ => Err((400, "This file has no such column.")),
                    }
                } else {
                    Ok(())
                };
                self.with_active_src(target_src, |app| {
                    if let Err((status, why)) = col_check {
                        return WebReply::error(status, why);
                    }
                    let col_mode = body.get("col").and_then(|c| c.get(2)).and_then(Value::as_str).filter(|m| app.menu_named(m).is_some()).map(str::to_string);
                    let act_menu = col_mode.clone().or_else(|| app.web_menu(body, target));
                    let act_menu_ref = act_menu.as_deref();
                    let key = body["key"].as_str().unwrap_or("");
                    let Some(linked) = (match col_mode.as_deref() {
                        Some(m) => app.web_mode_linked(target, m, key),
                        None => act_menu_ref.and_then(|m| app.web_linked_in(target, Some(m), key)),
                    }).or_else(|| app.web_linked(target, key)) else {
                        return WebReply::error(404, "No such setting here.");
                    };
                    if !app.editable() {
                        return WebReply::error(409, &app.view_only_why(true));
                    }
                    let clause_arg = body.get("clause").filter(|v| !v.is_null());
                    let picked = match clause_arg {
                        Some(v) => {
                            let Some(ci) = v.as_u64().and_then(|i| usize::try_from(i).ok()) else {
                                return WebReply::error(400, "Clause must be a non-negative integer.");
                            };
                            app.active_grey_rules(&linked[0], target, act_menu_ref).get(ci).and_then(|l| l.activate.clone())
                        }
                        None => app.activate_rule(&linked[0], target, act_menu_ref),
                    };
                    let Some((sec, slot, unlock, name, label)) = picked else {
                        app.status = "Nothing to activate here: the camera does not grey this setting out now, or not in this menu's modes.".to_string();
                        return WebReply::error(409, &app.status);
                    };
                    if let Some(why) = app.activate_blocked_why(sec, slot, unlock) {
                        app.status = why.clone();
                        return WebReply::error(409, &why);
                    }
                    match app.web_untick_apply(vec![Action::Set(sec, slot, unlock)], body) {
                        Ok(()) => {}
                        Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
                        Err(Err(why)) => return WebReply::error(409, &why),
                    }
                    app.status = app.with_moved(format!("{name} set to {label} {from}"));
                    WebReply::json(json!({ "ok": true }))
                })
            }
            "undo" | "redo" => self.web_answer_undo_redo(action == "undo"),
            "changes" => WebReply::json(self.web_changes()),
            "changelog" => WebReply::json(json!({ "blocks": changelog_blocks(CHANGELOG) })),
            "mymenu_page" if !self.has_mymenu_page() => WebReply::error(409, &format!("This camera's definition has no {}.", self.schema.camera.text.my_menu_name())),
            "mymenu_page" => WebReply::json(self.web_mymenu(if self.shown_sections().contains(&target) { target } else { 0 }, menu)),
            "mymenu" | "mymenu_slot" => self.web_answer_mymenu(action, body, from),
            _ => WebReply::error(404, "The editor has no such request."),
        }
    }

    fn web_answer_undo_redo(&mut self, undo: bool) -> WebReply {
        let stack = if undo { &self.undo } else { &self.redo };
        if let Some(pos) = stack.iter().rposition(|e| self.editable_src(e.src)) {
            let _ = pos;
            if undo { self.undo(); } else { self.redo(); }
        } else if let Some(src) = stack.last().map(|e| e.src) {
            return WebReply::error(409, &self.with_active_src(src, |a| a.view_only_why(true)));
        } else if !self.editable() && !self.editable_src(Src::B) {
            return WebReply::error(409, &self.view_only_why(true));
        }
        WebReply::json(json!({ "ok": true }))
    }

    fn web_answer_mymenu(&mut self, action: &str, body: &Value, from: &str) -> WebReply {
        if action == "mymenu" {
            let Some(s) = self.schema.settings.iter().find(|s| Some(s.key.as_str()) == body["key"].as_str()).cloned() else {
                return WebReply::error(404, "No such setting.");
            };
            if !self.editable() {
                return WebReply::error(409, &self.view_only_why(true));
            }
            if !self.web_has_mymenu() {
                return WebReply::error(409, &format!("This file has no {} records", self.schema.camera.text.my_menu_name()));
            }
            let Some(code) = s.menu_code else {
                return WebReply::error(400, &format!("This item has no {} entry on the camera (it is part of another item's screen)", self.schema.camera.text.my_menu_name()));
            };
            let done = if body["add"].as_bool().unwrap_or(true) {
                self.mymenu_add(code)
            } else {
                self.mymenu_remove(code).ok_or_else(|| format!("Not in {}", self.schema.camera.text.my_menu_name()))
            };
            return match done {
                Ok((actions, message)) => {
                    if let Some(why) = self.apply(actions) {
                        return WebReply::error(409, &why);
                    }
                    self.status = format!("{}: {message}; {from}", s.name);
                    WebReply::json(json!({ "ok": true, "message": message }))
                }
                Err(why) => WebReply::error(400, &why),
            };
        }
        let name = self.schema.camera.text.my_menu_name().to_string();
        if !self.editable() {
            return WebReply::error(409, &self.view_only_why(true));
        }
        if !self.web_has_mymenu() {
            return WebReply::error(409, &format!("This file has no {name} records"));
        }
        let (p, i) = (body["page"].as_u64().unwrap_or(u64::MAX) as usize, body["item"].as_u64().unwrap_or(u64::MAX) as usize);
        let held = self.mymenu_pages().and_then(|pages| pages.get(p)?.get(i).copied());
        let Some(code) = held.filter(|c| Some(*c) == body["code"].as_i64()) else {
            return WebReply::error(409, &format!("{name} changed since the page showed it; look at it again and try once more."));
        };
        let done = match body["do"].as_str() {
            Some("remove") => self.mymenu_remove(code).ok_or_else(|| format!("Not in {name}")),
            Some("up") => self.mymenu_move(p, i, -1).ok_or_else(|| "This item cannot move up: it is the first on its page.".to_string()),
            Some("down") => self.mymenu_move(p, i, 1).ok_or_else(|| "This item cannot move down: it is the last on its page.".to_string()),
            Some("set") => match body["to"].as_i64() {
                Some(to) => self.mymenu_set(p, i, to),
                None => return WebReply::error(400, "Choose the item to put in this place."),
            },
            _ => return WebReply::error(400, &format!("A place of {name} can only have its item taken out, moved up or down, or another item put in it.")),
        };
        match done {
            Ok((actions, message)) => {
                if let Some(why) = self.apply(actions) {
                    return WebReply::error(409, &why);
                }
                self.status = format!("{message}; {from}");
                WebReply::json(json!({ "ok": true, "message": message }))
            }
            Err(why) => WebReply::error(400, &why),
        }
    }

    fn web_answer_memories_compare(&mut self, action: &str, menu: Option<&str>, body: &Value, from: &str) -> WebReply {
        match action {
            "memories" | "recall" | "register" | "memory_copy" if self.dial_sets().is_empty() => {
                WebReply::error(409, "This camera's definition names no mode-dial memories.")
            }
            "memories" => WebReply::json(self.web_memories(
                body["q"].as_str().unwrap_or(""),
                body["all"].as_bool(),
                body["only_diff"].as_bool(),
                body["bank"].as_str(),
                body["slot"].as_u64().map(|v| v as usize),
                body["selected"].as_u64().map(|v| v as usize),
                body["tab"].as_str(),
                body["keep"].as_str(),
            )),
            "recall" | "register" => self.web_recall(action == "recall", body, from),
            "memory_copy" => self.web_memory_copy(body, from),
            "compare" | "compare_records" => {
                let cols = match self.web_cols(body) { Ok(c) => c, Err(e) => return e };
                let q = body["q"].as_str().unwrap_or("").trim();
                let diff_filter = self.web_diff_filter(body);
                let raw = body["raw"].as_bool().unwrap_or(self.show_raw);
                if action == "compare_records" {
                    return WebReply::json(self.web_compare_records(&cols, q, diff_filter, raw, menu));
                }
                let entry = Self::web_entry(body);
                let three = match body["three"].as_str().unwrap_or("all") {
                    "a" => ThreeFilter::AOnly,
                    "b" => ThreeFilter::BOnly,
                    "both" => ThreeFilter::Both,
                    "conflicts" => ThreeFilter::Conflicts,
                    _ => ThreeFilter::All,
                };
                let keep = body["keep"].as_str().filter(|k| !k.is_empty());
                WebReply::json(self.web_compare(&cols, q, (menu, &entry), (diff_filter, keep), raw, three))
            }
            "compare_live_modes" => {
                if !self.has_live_modes() {
                    return WebReply::error(409, "This camera definition does not define multiple shooting-mode menus.");
                }
                let src = match body["src"].as_str() {
                    Some("b") => Src::B,
                    Some("a") => Src::A,
                    _ => self.effective_live_mode_src(),
                };
                if self.set_for(src).is_none() {
                    return WebReply::error(409, if src == Src::B { "No file B is open." } else { "No file A is open." });
                }
                let modes: Vec<String> = match body["modes"].as_array() {
                    Some(arr) => {
                        if arr.len() > Self::MAX_WEB_MODES {
                            return WebReply::error(400, "Too many modes requested at once.");
                        }
                        let mut out = Vec::with_capacity(arr.len());
                        for m in arr.iter().filter_map(Value::as_str).filter(|m| self.menu_named(m).is_some()) {
                            if !out.iter().any(|x| x == m) {
                                out.push(m.to_string());
                            }
                        }
                        out
                    }
                    None => self.menus().iter().map(|m| m.name.clone()).collect(),
                };
                let set_options = self.mode_set_options(src);
                let slot = body["slot"].as_u64().map(|n| n as usize).filter(|s| set_options.iter().any(|(o, _)| *o == Some(*s)));
                let q = body["q"].as_str().unwrap_or("").trim();
                let entry = Self::web_entry(body);
                let only_diff = body["only_diff"].as_bool().unwrap_or(self.matrix_only_diff);
                let include_only = body["include_mode_only"].as_bool().unwrap_or(self.live_mode_include_only);
                let raw = body["raw"].as_bool().unwrap_or(self.show_raw);
                let keep = body["keep"].as_str().filter(|k| !k.is_empty());
                WebReply::json(self.web_compare_live_modes(src, &modes, slot, q, &entry, (only_diff, include_only, keep), raw))
            }
            "copy_live_mode" => self.web_answer_copy_live_mode(body, from),
            "compare_cell" => {
                let src = match Self::web_write_src(body) { Ok(s) => s, Err(e) => return e };
                if self.doc_for(src).is_none() {
                    return WebReply::error(409, if src == Src::B { "No file B is open." } else { "No file A is open." });
                }
                let target = body["target"].as_u64().unwrap_or(0) as usize;
                if target >= self.n_sections_for(src) {
                    return WebReply::error(400, "This file has no such set.");
                }
                let explicit_mode = body["mode"].as_str().filter(|m| self.menu_named(m).is_some());
                let key = body["key"].as_str().unwrap_or("");
                self.with_active_src(src, |app| {
                    let cell_menu_owned = explicit_mode.map(str::to_string).or_else(|| app.web_menu(body, target));
                    let cell_menu = cell_menu_owned.as_deref();
                    let Some(linked) = (match explicit_mode {
                        Some(m) => app.web_mode_linked(target, m, key),
                        None => cell_menu.and_then(|m| app.web_linked_in(target, Some(m), key)),
                    }).or_else(|| app.web_linked(target, key)) else {
                        return WebReply::error(404, "No such setting here.");
                    };
                    WebReply::json(json!({ "row": app.web_row_in(target, cell_menu, &linked) }))
                })
            }
            "copy" | "copy_rows" => self.web_answer_copy(action == "copy", menu, body, from),
            "merge" => self.web_answer_merge(menu, body, from),
            _ => WebReply::error(404, "The editor has no such request."),
        }
    }

    fn web_answer_copy_live_mode(&mut self, body: &Value, from: &str) -> WebReply {
        if !self.has_live_modes() {
            return WebReply::error(409, "This camera definition does not define multiple shooting-mode menus.");
        }
        let src = match body["src"].as_str() {
            Some("b") => Src::B,
            Some("a") => Src::A,
            _ => self.effective_live_mode_src(),
        };
        if self.doc_for(src).is_none() {
            return WebReply::error(409, if src == Src::B { "No file B is open." } else { "No file A is open." });
        }
        if !self.editable_src(src) {
            return WebReply::error(409, &self.with_active_src(src, |app| app.view_only_why(true)));
        }
        let (Some(from_mode), Some(to_mode)) = (body["from_mode"].as_str(), body["to_mode"].as_str()) else {
            return WebReply::error(400, "Name the source and destination modes.");
        };
        if self.menu_named(from_mode).is_none() || self.menu_named(to_mode).is_none() || from_mode == to_mode {
            return WebReply::error(400, "Choose two distinct camera modes.");
        }
        let set_options = self.mode_set_options(src);
        let slot = match &body["slot"] {
            Value::Null => None,
            v => match v.as_u64() {
                Some(n) if set_options.iter().any(|(o, _)| *o == Some(n as usize)) => Some(n as usize),
                _ => return WebReply::error(400, "No such saved Memory slot here."),
            },
        };
        let modes: Vec<String> = match body["modes"].as_array() {
            Some(arr) => {
                if arr.len() > Self::MAX_WEB_MODES {
                    return WebReply::error(400, "Too many modes requested at once.");
                }
                let mut out = Vec::with_capacity(arr.len());
                for m in arr.iter().filter_map(Value::as_str).filter(|m| self.menu_named(m).is_some()) {
                    if !out.iter().any(|x| x == m) {
                        out.push(m.to_string());
                    }
                }
                if out.is_empty() {
                    self.menus().iter().map(|m| m.name.clone()).collect()
                } else {
                    out
                }
            }
            None => self.menus().iter().map(|m| m.name.clone()).collect(),
        };
        let all_union = self.live_mode_union_rows(&BarKey::All, "", &modes, slot);
        let chosen: Vec<&Row> = if body["all"].as_bool() == Some(true) {
            all_union.iter().collect()
        } else if let Some(keys) = body["keys"].as_array() {
            if keys.len() > Self::MAX_WEB_KEYS {
                return WebReply::error(400, "Too many settings requested at once.");
            }
            let mut by_key: std::collections::HashMap<&str, &Row> = std::collections::HashMap::with_capacity(all_union.len());
            for row in &all_union {
                for s in &row.2 {
                    by_key.entry(s.key.as_str()).or_insert(row);
                }
            }
            let mut out = Vec::new();
            let mut seen_keys = std::collections::HashSet::with_capacity(keys.len());
            for k in keys.iter().filter_map(Value::as_str) {
                if !seen_keys.insert(k) {
                    continue;
                }
                match by_key.get(k) {
                    Some(&r) => out.push(r),
                    None => return WebReply::error(404, "No such setting here."),
                }
            }
            out
        } else if let Some(key) = body["key"].as_str() {
            match all_union.iter().find(|(_, _, l)| l.iter().any(|s| s.key == key)) {
                Some(r) => vec![r],
                None => return WebReply::error(404, "No such setting here."),
            }
        } else {
            return WebReply::error(400, "Name a setting or rows to copy.");
        };
        let bulk = body["all"].as_bool() == Some(true) || body["keys"].is_array();
        self.rows_set.take();
        if bulk {
            self.copying_over(chosen.iter().copied());
        }
        let (mut actions, mut n, mut name) = (Vec::new(), 0, String::new());
        for (_, _, linked) in &chosen {
            let row_acts = self.copy_live_mode_row(src, linked, from_mode, to_mode, slot);
            if !row_acts.is_empty() { n += 1; }
            actions.extend(row_acts);
            if name.is_empty() { name.clone_from(&linked[0].name); }
        }
        if bulk {
            if let Some(to_sec) = self.mode_section_for(src, to_mode, slot) {
                let mode_idx = self.menus().iter().position(|m| m.name == to_mode);
                self.pin_families_for(None, Col::with_mode(src, to_sec, mode_idx), &mut actions);
            }
        }
        let left = self.copy_skipped.get();
        match self.web_untick_apply_for_copy(actions, body) {
            Ok(()) => {}
            Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
            Err(Err(why)) => return WebReply::error(409, &why),
        }
        let said = if bulk {
            format!("{n} setting(s) copied from {from_mode} into {to_mode} {from}")
        } else {
            format!("{name} copied from {from_mode} into {to_mode} {from}")
        };
        self.status = self.with_moved(self.with_left(&said, left));
        WebReply::json(json!({ "ok": true, "n": n, "left": left.total(), "message": self.left_alone(left) }))
    }

    fn web_answer_copy(&mut self, single: bool, menu: Option<&str>, body: &Value, from: &str) -> WebReply {
        let to = &body["to"];
        let dsts: Option<Vec<Col>> = if to.get(0).is_some_and(Value::is_array) {
            let Some(arr) = to.as_array() else { unreachable!() };
            if arr.len() > Self::MAX_WEB_COLS {
                return WebReply::error(400, "Too many columns requested at once.");
            }
            let mut out = Vec::with_capacity(arr.len());
            let mut bad = false;
            for v in arr {
                match self.col_from_json(v) {
                    Some(c) => if !out.contains(&c) { out.push(c); },
                    None => { bad = true; break; }
                }
            }
            if bad { None } else { Some(out) }
        } else {
            self.col_from_json(to).map(|c| vec![c])
        };
        let (Some(src), Some(dsts)) = (self.col_from_json(&body["from"]), dsts.filter(|d| !d.is_empty())) else {
            return WebReply::error(400, "A column names a file that is not open, or a set this file does not show.");
        };
        if dsts.iter().any(|d| !d.editable() || *d == src) {
            return WebReply::error(400, "Values only go into another column of file A or file B: the base file is read-only.");
        }
        for d in &dsts {
            if !self.editable_src(d.src) {
                return WebReply::error(409, &self.with_active_src(d.src, |app| app.view_only_why(true)));
            }
        }
        let copy_all = !single && body["all"].as_bool() == Some(true);
        let keys: Vec<&str> = if single {
            vec![body["key"].as_str().unwrap_or("")]
        } else if copy_all {
            Vec::new()
        } else {
            let Some(arr) = body["keys"].as_array() else {
                return WebReply::error(400, "Name rows to copy.");
            };
            if arr.len() > Self::MAX_WEB_KEYS {
                return WebReply::error(400, "Too many settings requested at once.");
            }
            let mut dedup = Vec::with_capacity(arr.len());
            let mut seen = std::collections::HashSet::with_capacity(arr.len());
            for k in arr.iter().filter_map(Value::as_str) {
                if seen.insert(k) {
                    dedup.push(k);
                }
            }
            dedup
        };
        let copy_cols: Vec<Col> = std::iter::once(src).chain(dsts.iter().copied()).collect();
        let copy_menu = (!Self::any_mode_col(&copy_cols)).then_some(menu).flatten();
        let all_in_menu = (*self.compare_rows_in(copy_menu, &BarKey::All, "", &copy_cols)).clone();
        let shown = match copy_menu {
            Some(_) => (*self.compare_rows_in(copy_menu, &Self::web_entry(body), "", &copy_cols)).clone(),
            None => Vec::new(),
        };
        let rows = (*self.compare_rows_in(None, &BarKey::All, "", &copy_cols)).clone();
        self.rows_set.take();
        let (mut actions, mut n, mut name) = (Vec::new(), 0, String::new());
        let mut chosen: Vec<&Row> = Vec::new();
        if copy_all {
            chosen.extend(all_in_menu.iter());
        } else {
            let mut by_key: std::collections::HashMap<&str, &Row> = std::collections::HashMap::with_capacity(shown.len() + rows.len());
            let mut by_copy: std::collections::HashMap<&str, &Row> = std::collections::HashMap::new();
            let any_mode = Self::any_mode_col(&copy_cols);
            for row in shown.iter().chain(rows.iter()) {
                for s in &row.2 {
                    by_key.entry(s.key.as_str()).or_insert(row);
                    if any_mode {
                        for ck in &s.copies {
                            by_copy.entry(ck.as_str()).or_insert(row);
                        }
                    }
                }
            }
            for key in &keys {
                let row = by_key.get(*key).copied().or_else(|| any_mode.then(|| by_copy.get(*key).copied()).flatten());
                match row {
                    Some(row) => chosen.push(row),
                    None => return WebReply::error(404, "No such setting here."),
                }
            }
        }
        if !single {
            self.copying_over(chosen.iter().copied());
        }
        for (_, _, linked) in chosen {
            for d in &dsts {
                let row = self.copy_row(linked, src, *d);
                n += usize::from(!row.is_empty());
                actions.extend(row);
            }
            name.clone_from(&linked[0].name);
        }
        if !single {
            for d in &dsts {
                self.pin_families_for((src.src == d.src).then_some(src.section), *d, &mut actions);
            }
        }
        let left = self.copy_skipped.get();
        match self.web_untick_apply_for_copy(actions, body) {
            Ok(()) => {}
            Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
            Err(Err(why)) => return WebReply::error(409, &why),
        }
        let (f, t) = (self.col_name(src), dsts.iter().map(|d| self.col_name(*d)).collect::<Vec<_>>().join(", "));
        let said = if single { format!("{name} copied from {f} into {t} {from}") } else { format!("{n} row(s) copied from {f} into {t} {from}") };
        self.status = self.with_moved(self.with_left(&said, left));
        WebReply::json(json!({ "ok": true, "n": n, "left": left.total(), "message": self.left_alone(left) }))
    }

    fn web_answer_merge(&mut self, menu: Option<&str>, body: &Value, from: &str) -> WebReply {
        let col = |k: &str| self.col_from_json(&body[k]);
        let (Some(tb), Some(ta), Some(tbb)) = (col("base"), col("a"), col("b")) else {
            return WebReply::error(400, "A merge takes a Base, an A and a B column that are open.");
        };
        if (tb.src, ta.src, tbb.src) != (Src::Base, Src::A, Src::B) {
            return WebReply::error(400, "A merge takes a Base, an A and a B column, in that order.");
        }
        let (want, take, dest, said) = match body["kind"].as_str().unwrap_or("") {
            "b_into_a" => (Three::BOnly, tbb, ta, "of B's changes merged into A"),
            "a_into_b" => (Three::AOnly, ta, tbb, "of A's changes merged into B"),
            "conflicts_b" => (Three::Conflict, tbb, ta, "conflicts resolved with B's values"),
            "conflicts_base" => (Three::Conflict, tb, ta, "conflicts reset to the base values"),
            "conflicts_a_to_b" => (Three::Conflict, ta, tbb, "conflicts resolved with A's values"),
            "conflicts_base_to_b" => (Three::Conflict, tb, tbb, "conflicts reset to the base values"),
            _ => return WebReply::error(400, "No such merge."),
        };
        if !self.editable_src(dest.src) {
            return WebReply::error(409, &self.with_active_src(dest.src, |app| app.view_only_why(true)));
        }
        let entry = Self::web_entry(body);
        self.rows_set.take();
        let rows = self.compare_rows_in(menu, &entry, body["q"].as_str().unwrap_or("").trim(), &[tb, ta, tbb]);
        let (actions, n) = self.merge_rows_into(&rows, (tb, ta, tbb), want, take, dest);
        let left = self.copy_skipped.get();
        match self.web_untick_apply_for_copy(actions, body) {
            Ok(()) => {}
            Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
            Err(Err(why)) => return WebReply::error(409, &why),
        }
        self.status = self.with_moved(self.with_left(&format!("{n} {said} {from}"), left));
        WebReply::json(json!({ "ok": true, "n": n, "left": left.total(), "message": self.left_alone(left) }))
    }

    fn web_answer_camera_link(&mut self, action: &str, discard: bool, body: &Value, from: &str) -> WebReply {
        let idle = self.camera_job.is_none();
        let ok = || WebReply::json(json!({ "ok": true }));
        let cards = |app: &Self| WebReply::json(json!({ "ok": true, "camera": app.web_camera() }));
        let index = |k: &str| body[k].as_u64().and_then(|i| usize::try_from(i).ok());
        match action {
            "read" | "read_b" | "switch_usb" | "camera_search" | "send" | "put_back" if !idle => {
                WebReply::error(409, "The editor is busy with the camera; wait for it to finish.")
            }
            "read" => {
                if let Some(no) = self.web_unsaved(discard) { return no; }
                let agreed = self.edits_hash();
                self.read_as_b = false;
                self.run_job(JobKind::Read, None, agreed, None);
                ok()
            }
            "read_b" => {
                if let Some(no) = self.web_unsaved_for(Src::B, discard) { return no; }
                let agreed = self.edits_hash_for(Src::B);
                self.read_as_b = true;
                self.run_job(JobKind::Read, None, agreed, None);
                if self.camera_job.is_none() { self.read_as_b = false; }
                ok()
            }
            "send_check" => self.web_answer_send_check(body),
            "send_cancel" => { self.web_write = None; ok() }
            "send" => self.web_answer_send(body),
            "put_back" => {
                if self.camera_backup.is_none() {
                    return WebReply::error(409, "No copy of the camera from before a write is kept in this session.");
                }
                self.camera_report = None;
                self.put_camera_back();
                ok()
            }
            "dismiss" => { self.camera_report = None; ok() }
            "retry" => match self.camera_report.as_ref().and_then(|c| c.retry.clone()) {
                Some((JobKind::BeforeWrite, _)) => WebReply::error(409, "Press Write again: it reads the camera first, then lists what the write changes."),
                Some((kind, upload)) if idle => {
                    let prev = self.camera_report.take();
                    match self.retry_job(kind, upload) {
                        Ok(()) => ok(),
                        Err(why) => {
                            self.camera_report = prev;
                            WebReply::error(409, &why)
                        }
                    }
                }
                _ => WebReply::error(409, "Nothing to try again now."),
            },
            "switch_usb" => {
                if let Some(no) = self.web_unsaved(discard) { return no; }
                if self.prefs.link != "usb" { self.before_write = None; }
                self.prefs.link = "usb".into();
                self.prefs.save();
                self.camera_report = None;
                let agreed = self.edits_hash();
                self.run_job(JobKind::Read, None, agreed, None);
                ok()
            }
            "camera_search" => { self.start_job(JobKind::Discover, None); cards(self) }
            "camera_net_check" => {
                if self.net_check.is_some() || self.camera_job.is_some() {
                    return WebReply::error(409, "A camera or network check is already running.");
                }
                if self.prefs.link != "network" { return WebReply::error(400, "Switch connection method to Network first."); }
                if self.prefs.camera_ip.trim().is_empty() { return WebReply::error(400, "No camera IP address is set yet."); }
                self.start_net_check(self.prefs.camera_ip.clone());
                cards(self)
            }
            "camera_cards" => cards(self),
            "camera_report" => match &self.camera_report {
                _ if !self.expert_tech_details() => WebReply::error(409, "The camera link's own messages are shown in Expert mode, set in the desktop app."),
                Some(r) => WebReply::json(json!({ "probe": if r.probe.trim().is_empty() { "(nothing)" } else { r.probe.trim() } })),
                None => WebReply::error(409, "No camera report is open."),
            },
            "open_last_report" => {
                if self.last_camera_report.is_some() {
                    self.open_last_camera_report();
                    ok()
                } else {
                    WebReply::error(409, "No camera report yet.")
                }
            }
            "camera_link" => self.web_answer_camera_link_config(body, from),
            "camera_use" => match index("index").and_then(|i| self.discovered.get(i)).cloned() {
                Some(d) => { self.use_found_camera(&d); cards(self) }
                None => WebReply::error(400, "No such camera in the search's list."),
            },
            "camera_name" => {
                let name: String = body["name"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(60).collect();
                if let Some(i) = index("known") {
                    let Some(k) = self.prefs.cameras.get_mut(i) else { return WebReply::error(400, "No such known camera.") };
                    k.name = name;
                } else if let Some(i) = index("found") {
                    let Some(d) = self.discovered.get(i).cloned() else { return WebReply::error(400, "No such camera in the search's list.") };
                    let k = known_index(&self.prefs.cameras, &d);
                    if k.is_none() && d.serial().is_empty() && norm_mac(&d.mac).is_empty() && !d.is_network() {
                        return WebReply::error(400, "This camera cannot be told apart yet: name it once the editor has connected to it.");
                    }
                    let i = k.unwrap_or_else(|| remember_camera(&mut self.prefs.cameras, &d.as_known(&local_stamp())));
                    self.prefs.cameras[i].name = name;
                } else {
                    return WebReply::error(400, "Name a known camera or a found one.");
                }
                self.prefs.save();
                self.status = format!("Camera name saved {from}");
                cards(self)
            }
            "camera_forget" => match index("index").filter(|&i| i < self.prefs.cameras.len()) {
                Some(i) => {
                    let k = self.prefs.cameras.remove(i);
                    if k.has_mac(&self.prefs.camera_mac) {
                        self.prefs.camera_mac.clear();
                        self.before_write = None;
                    }
                    if !k.ip.trim().is_empty() && self.prefs.camera_ip.trim() == k.ip.trim() {
                        self.prefs.camera_ip.clear();
                        self.net_health = None;
                        self.before_write = None;
                    }
                    self.prefs.save();
                    self.status = format!("{} taken off the list {from}", if k.label().is_empty() { "The camera" } else { k.label() });
                    cards(self)
                }
                None => WebReply::error(400, "No such known camera."),
            },
            "camera_check" => {
                let n = self.setup_steps().0.len();
                let Some(i) = index("index").filter(|&i| i < n) else { return WebReply::error(400, "No such step.") };
                if self.connect_checks.len() < n { self.connect_checks.resize(n, false); }
                self.connect_checks[i] = body["value"].as_bool().unwrap_or(false);
                cards(self)
            }
            "camera_steps" => {
                self.follow_steps_rule();
                self.steps_shown = body["open"].as_bool().unwrap_or(!self.steps_shown);
                cards(self)
            }
            _ => WebReply::error(404, "The editor has no such request."),
        }
    }

    fn web_answer_send_check(&mut self, body: &Value) -> WebReply {
        let read = body["read"].as_bool() == Some(true);
        let src = if read {
            match Self::web_write_src(body) { Ok(s) => s, Err(e) => return e }
        } else {
            match body["src"].as_str() {
                Some(_) => match Self::web_write_src(body) { Ok(s) => s, Err(e) => return e },
                None => self.review_src,
            }
        };
        if !read && self.camera_job.as_ref().is_some_and(|j| j.kind == JobKind::BeforeWrite) {
            return WebReply::json(json!({ "reading": true, "src": Self::web_src(self.review_src) }));
        }
        if let Some(why) = self.send_blocked_for(src) {
            self.web_write = None;
            return WebReply::error(409, &why);
        }
        if read {
            self.before_write = None;
            self.review_src = src;
            self.web_write = Some(WebWrite::Reading);
            self.run_job(JobKind::BeforeWrite, None, None, None);
            if self.camera_job.is_none() {
                self.web_write = None;
                let msg = self.camera_report.as_ref().or(self.last_camera_report.as_ref())
                    .map_or_else(|| self.page_status(), |r| r.lines.first().map_or(r.title.clone(), |l| l.0.clone()));
                return WebReply::error(409, &msg);
            }
            return WebReply::json(json!({ "reading": true, "src": Self::web_src(src) }));
        }
        if let Some(WebWrite::Failed(why)) = &self.web_write {
            let why = why.clone();
            self.web_write = None;
            return WebReply::error(409, &why);
        }
        if self.fresh_before_write().is_none() || src != self.review_src {
            return WebReply::error(409, "Press Write again: it reads the camera first, so the window can list what this write changes on the camera now.");
        }
        let rev = self.revision_for(src).map(|r| format!("{r:016x}")).unwrap_or_default();
        let (issues, words, summary, warnings, leave_on) = self.with_active_src(src, |app| {
            let listed = app.write_issues();
            let issues: Vec<Value> = listed.iter().map(|is| {
                let (head, line) = is.kind.heading();
                let fix = app.issue_fix(is).map(|(w, _)| w);
                json!({ "name": is.name, "value": is.value, "reason": is.reason, "kind": head, "kind_line": line, "edited": fix.is_some(), "fix": fix,
                    "camera_only": is.kind == IssueKind::CameraOnly })
            }).collect();
            let theirs = listed.iter().filter(|is| is.kind == IssueKind::CameraOnly).count();
            let flagged = listed.len() - theirs;
            let words = json!({ "issues": (flagged > 0).then(|| Self::issues_words(flagged)), "todo": ISSUES_TODO, "all_clear": app.all_clear(),
                "camera_only": (theirs > 0).then(|| camera_only_words(theirs)) });
            let summary: Vec<Value> = app.send_summary().into_iter().map(|(t, warn)| json!([t, warn])).collect();
            let leave_on = format!("{}.", check_words(&app.job_timing()));
            (issues, words, summary, app.link_warnings(), leave_on)
        });
        WebReply::json(json!({ "src": Self::web_src(src), "summary": summary, "warnings": warnings, "issues": issues, "words": words, "rev": rev, "leave_on": leave_on }))
    }

    fn web_answer_send(&mut self, body: &Value) -> WebReply {
        let src = match body["src"].as_str() {
            Some(_) => match Self::web_write_src(body) { Ok(s) => s, Err(e) => return e },
            None => self.review_src,
        };
        if let Some(why) = self.send_blocked_for(src) {
            return WebReply::error(409, &why);
        }
        let want_rev = self.revision_for(src).map(|r| format!("{r:016x}")).unwrap_or_default();
        if body["rev"].as_str() != Some(want_rev.as_str()) {
            return WebReply::error(409, "Nothing written: the file changed since the Write window was opened (it was opened or edited elsewhere). Open Write again to check what will be written.");
        }
        if src != self.review_src {
            self.web_write = None;
            return WebReply::error(409, "Nothing written: the Write window was opened for the other file. Open Write again to check what will be written.");
        }
        let target = self.current_write_target();
        let Some(before) = self.before_write.take().filter(|b| b.came.elapsed() <= BEFORE_WRITE_FRESH && b.target == target) else {
            self.web_write = None;
            return WebReply::error(409, "Nothing written: the camera was read more than five minutes ago. Press Write again: it reads the camera first and lists what it holds now.");
        };
        self.web_write = None;
        match self.send_with_for(src, Some(before.path)) {
            Ok(()) => WebReply::json(json!({ "ok": true })),
            Err(why) => WebReply::error(409, &why),
        }
    }

    fn web_answer_camera_link_config(&mut self, body: &Value, from: &str) -> WebReply {
        let link = body["link"].as_str().unwrap_or("");
        if !matches!(link, "usb" | "network") {
            return WebReply::error(400, "Choose usb or network.");
        }
        let ip = body["ip"].as_str().map(str::trim);
        if ip.is_some_and(|ip| ip.len() > 64 || !ip.chars().all(|c| c.is_ascii_alphanumeric() || ".:-_%".contains(c))) {
            return WebReply::error(400, "That is not a network address: type it as the camera shows it, e.g. 192.168.1.50.");
        }
        let met = |ip: &str| ip == self.prefs.camera_ip.trim() || self.prefs.cameras.iter().any(|k| k.ip.trim() == ip);
        if ip.is_some_and(|ip| !ip.is_empty() && !met(ip)) {
            return WebReply::error(409, "The page can choose an address the editor has met a camera at. Search for the camera, or type a new address in the desktop app.");
        }
        if link != self.prefs.link {
            self.connect_checks.clear();
            self.net_health = None;
            self.before_write = None;
        }
        self.prefs.link = link.into();
        if let Some(ip) = ip {
            if ip != self.prefs.camera_ip.trim() {
                self.net_health = None;
                self.before_write = None;
            }
            self.prefs.camera_ip = ip.to_string();
            self.prefs.address_typed();
        }
        self.prefs.save();
        self.status = format!("Camera link: {} {from}", if link == "usb" { "USB" } else { "network" });
        WebReply::json(json!({ "ok": true, "camera": self.web_camera() }))
    }

    fn web_answer_files_prefs(&mut self, action: &str, r: &WebRequest, target: usize, discard: bool, body: &Value, from: &str) -> WebReply {
        let ok = || WebReply::json(json!({ "ok": true }));
        let q = body["q"].as_str().unwrap_or("").trim().to_lowercase();
        let index = |k: &str| body[k].as_u64().and_then(|i| usize::try_from(i).ok());
        match action {
            "open_b" => {
                if let Some(no) = self.web_unsaved_for(Src::B, discard) { return no; }
                let path = match self.web_upload_path(r, "B_") { Ok(p) => p, Err(e) => return e };
                if let Some(why) = self.load(&path).ok().and_then(|c| self.compare_refusal(&c, "file B")) {
                    return WebReply::error(409, &why);
                }
                if let Err(why) = self.open_compare_now(path.clone()) {
                    return WebReply::error(409, &why);
                }
                if !self.compare.as_ref().is_some_and(|d| d.path == path) {
                    return WebReply::error(500, &self.page_status());
                }
                self.status = format!("{} {from}", self.status);
                ok()
            }
            "open_base" if self.compare.is_none() => WebReply::error(409, "Open file B first: the base is the file A and B both started from."),
            "open_base" => {
                let path = match self.web_upload_path(r, "Base_") { Ok(p) => p, Err(e) => return e };
                if let Some(why) = self.load(&path).ok().and_then(|c| self.compare_refusal(&c, "the base file")) {
                    return WebReply::error(409, &why);
                }
                self.open_base(path.clone());
                if !self.base.as_ref().is_some_and(|(p, _)| *p == path) {
                    return WebReply::error(500, &self.page_status());
                }
                self.status = format!("{} {from}", self.status);
                ok()
            }
            "close_base" if self.base.is_none() => WebReply::error(409, "No base file is open."),
            "close_base" => { self.close_base(); self.status = format!("Base file closed (back to a two-way compare) {from}"); ok() }
            "close_a" => {
                if self.doc.is_none() { return WebReply::error(409, "No file A is open."); }
                if let Some(no) = self.web_unsaved_for(Src::A, discard) { return no; }
                self.close_a_now();
                self.status = format!("File A closed {from}");
                ok()
            }
            "close_b" => {
                if self.compare.is_none() { return WebReply::error(409, "No file B is open."); }
                if let Some(no) = self.web_unsaved_for(Src::B, discard) { return no; }
                self.close_b_now();
                self.status = format!("File B closed {from}");
                ok()
            }
            "close_all" => {
                if let Some(no) = self.web_unsaved_all(discard) { return no; }
                self.close_file_now();
                self.status = format!("All files closed {from}");
                ok()
            }
            "swap_ab" => {
                if self.compare.is_none() {
                    return WebReply::error(409, "Open file B in Compare to swap or move it to file A.");
                }
                self.swap_a_b();
                self.status = format!("{} {from}", self.status);
                ok()
            }
            "revert_all" => {
                let src = match Self::web_write_src(body) { Ok(s) => s, Err(e) => return e };
                if self.doc_for(src).is_none() {
                    return WebReply::error(409, if src == Src::B { "No file B is open." } else { "No file A is open." });
                }
                if !self.editable_src(src) {
                    return WebReply::error(409, &self.with_active_src(src, |a| a.view_only_why(true)));
                }
                self.revert_all_for(src);
                self.status = format!("{} {from}", self.status);
                ok()
            }
            "file" => {
                let src = match Self::web_write_src(body) { Ok(s) => s, Err(e) => return e };
                let Some(doc) = self.doc_for(src) else {
                    return WebReply::error(409, if src == Src::B { "No file B is open." } else { "No file is open." });
                };
                if !self.can_save_as_for(src) {
                    let why = self.with_active_src(src, |a| a.view_only_cause(true));
                    return WebReply::error(409, &format!("Not downloaded: this file is view only, as {why}"));
                }
                let (bytes, name) = (doc.edited.to_bytes(), safe_name(&self.suggested_name(doc)));
                let sample = doc.source == Source::Sample || self.defs.is_sample(&doc.edited);
                if let Err(e) = CamSet::parse(&bytes, doc.edited.format()) {
                    return WebReply::error(500, &format!("Not downloaded: the edited file did not read back as a settings file. Undo the last edit, then download again.{}", details(self.expert_tech_details(), &e)));
                }
                self.status = format!("File downloaded {from}");
                if sample { self.status += &format!(". {SAMPLE_NOT_FOR_A_CAMERA}"); }
                WebReply { status: 200, content_type: "application/octet-stream", body: bytes, download: Some(name), keep: false }
            }
            "open" => {
                if let Some(reply) = self.web_try_ftp_open(r) {
                    return reply;
                }
                if let Some(no) = self.web_unsaved(discard) { return no; }
                let path = match self.web_upload_path(r, "") { Ok(p) => p, Err(e) => return e };
                match self.open_now(path) {
                    Ok(()) => ok(),
                    Err(_) => WebReply::error(400, &self.page_status()),
                }
            }
            "unmapped" | "records" if !self.expert_record_pages() => {
                WebReply::error(409, "Unmapped records and the record map are shown in Expert mode (⚙ Settings, Editing & Compare).")
            }
            "unmapped" => WebReply::json(self.web_unmapped(target, &q, body["only"].as_bool().unwrap_or(false))),
            "records" => {
                let open: Option<Vec<u16>> = body["open"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64().and_then(|i| u16::try_from(i).ok())).collect());
                let (unmapped, edited) = (body["only_unmapped"].as_bool().unwrap_or(false), body["only_edited"].as_bool().unwrap_or(false));
                WebReply::json(self.web_records(target, &q, unmapped, edited, open.as_deref(), self.web_menu(body, target).as_deref()))
            }
            "raw_set" => {
                let (Some(id), Some(v)) = (body["id"].as_u64().and_then(|i| u16::try_from(i).ok()), body["value"].as_i64()) else {
                    return WebReply::error(400, "Name a record and a number.");
                };
                if !self.editable() || !self.allow_raw_edits {
                    return WebReply::error(409, "Raw edits are off: tick Allow raw edits on the Unmapped records page (Expert mode).");
                }
                let Some(rec) = self.doc.as_ref().and_then(|d| d.edited.sections.get(target)?.get(id)).cloned() else {
                    return WebReply::error(404, "This set has no such record.");
                };
                if self.schema.find(target != 0, id).is_some() {
                    return WebReply::error(400, "This record is mapped: change it as its setting.");
                }
                if rec.as_int().is_none() {
                    return WebReply::error(400, "This record does not hold one number, so it cannot be changed here.");
                }
                let mut probe = rec.clone();
                if probe.put(None, v).is_err() || probe.as_int() != Some(v) {
                    return WebReply::error(400, &format!("{v} does not fit record 0x{id:04x} ({} byte(s)).", rec.elem_size));
                }
                if let Some(why) = self.apply(vec![Action::Set(target, (id, None), v)]) {
                    return WebReply::error(409, &why);
                }
                self.status = format!("Record 0x{id:04x} set to {v} {from}");
                ok()
            }
            "prefs" => match self.web_set_pref(body["name"].as_str().unwrap_or(""), &body["value"]) {
                Ok(said) => {
                    self.status = format!("{said} {from}");
                    WebReply::json(json!({ "ok": true, "prefs": self.web_prefs() }))
                }
                Err((status, why)) => WebReply::error(status, &why),
            },
            "reset_display_prefs" => {
                let said = self.web_reset_display_prefs();
                self.status = format!("{said} {from}");
                WebReply::json(json!({ "ok": true, "prefs": self.web_prefs() }))
            }
            "backups" => WebReply::json(self.web_backups()),
            "open_backup" => match Self::listed_backup(Self::list_backups(), body["folder"].as_str(), body["name"].as_str()) {
                Ok(b) => match Self::parse_src_str(body["src"].as_str()) {
                    Ok(src) => self.web_open_for(src, b.path, discard, from),
                    Err(no) => no,
                },
                Err(no) => no,
            },
            "history" => WebReply::json(self.web_history()),
            "revert_history" => self.web_answer_revert_history(body, from),
            "sample" => {
                if let Some(no) = self.web_unsaved(discard) { return no; }
                if self.defs.samples().is_empty() {
                    return WebReply::error(409, "There is no sample to explore: no camera definition found names one.");
                }
                match (body["model"].as_str(), body["firmware"].as_str()) {
                    (Some(model), Some(fw)) => {
                        let has = self.defs.samples().into_iter().any(|(i, _)| {
                            let s = &self.defs.list[i];
                            s.model == model && s.firmware() == fw
                        });
                        if !has {
                            return WebReply::error(404, "No sample found for that camera.");
                        }
                        self.open_sample_by_camera_now(model, fw);
                    }
                    _ => self.open_sample_now(),
                }
                ok()
            }
            "open_recent" => match index("index").and_then(|i| self.prefs.recent.get(i)).cloned() {
                Some(p) => match Self::parse_src_str(body["src"].as_str()) {
                    Ok(src) => self.web_open_for(src, PathBuf::from(p), discard, from),
                    Err(no) => no,
                },
                None => WebReply::error(400, "No such recent file."),
            },
            "clear_recent" => {
                self.prefs.recent.clear();
                self.prefs.save();
                self.status = format!("Recent files cleared {from}");
                ok()
            }
            "csv" => self.web_csv(target, &q, body, from),
            "layout" => {
                let src = match body["src"].as_str().unwrap_or("a") {
                    "a" => Src::A,
                    "b" => Src::B,
                    "base" => Src::Base,
                    _ => return WebReply::error(400, "Name file a, b or base."),
                };
                let Some(c) = self.set_for(src) else { return WebReply::error(409, "That file is not open.") };
                let text = Self::layout_json(c);
                self.status = format!("Layout downloaded {from}");
                WebReply { status: 200, content_type: "application/octet-stream", body: text.into_bytes(), download: Some("camera_layout.json".into()), keep: false }
            }
            "reload_schemas" => {
                self.reload_definitions();
                self.status = format!("{} {from}", self.definitions_loaded());
                WebReply::json(json!({ "ok": true, "n": self.defs.list.len() }))
            }
            "edit_anyway" => {
                let src = match Self::web_write_src(body) { Ok(s) => s, Err(e) => return e };
                if self.doc_for(src).is_none() {
                    return WebReply::error(409, if src == Src::B { "No file B is open." } else { "No file is open." });
                }
                let res = self.with_active_src(src, |app| {
                    let Some(d) = &app.doc else { return Err("No file is open.".to_string()) };
                    if !app.offers_edit_anyway(d) {
                        return Err("\"Edit anyway…\" is not offered for this file.".to_string());
                    }
                    let fw = d.edited.firmware();
                    if let Some(d) = &mut app.doc { d.unchecked_ok = true; }
                    app.status = format!("Editing a firmware {fw} file: settings it holds in another shape stay view-only {from}");
                    Ok(())
                });
                match res {
                    Ok(()) => ok(),
                    Err(why) => WebReply::error(409, &why),
                }
            }
            "edit_draft" => {
                let src = match Self::web_write_src(body) { Ok(s) => s, Err(e) => return e };
                if self.doc_for(src).is_none() {
                    return WebReply::error(409, if src == Src::B { "No file B is open." } else { "No file is open." });
                }
                let res = self.with_active_src(src, |app| {
                    let Some(d) = &app.doc else { return Err("No file is open.".to_string()) };
                    if !app.offers_edit_draft(d) {
                        return Err("Draft editing is not offered for this file.".to_string());
                    }
                    let model = app.schema.model.clone();
                    let fw = app.schema.firmwares();
                    if let Some(d) = &mut app.doc { d.draft_ok = true; }
                    app.status = format!("Draft editing on for {model} firmware {fw}: edits are flagged as not checked before saving or writing {from}");
                    Ok(())
                });
                match res {
                    Ok(()) => ok(),
                    Err(why) => WebReply::error(409, &why),
                }
            }
            _ => WebReply::error(404, "The editor has no such request."),
        }
    }

    fn web_answer_revert_history(&mut self, body: &Value, from: &str) -> WebReply {
        let index = |k: &str| body[k].as_u64().and_then(|i| usize::try_from(i).ok());
        let (Some(step), Some(si), Some(id)) = (index("step"), index("section"), body["id"].as_u64().and_then(|i| u16::try_from(i).ok())) else {
            return WebReply::error(400, "Name the edit: its step, set and record.");
        };
        let key = body["key"].as_str();
        let Some((src, name, acts)) = self.undo.get(step).and_then(|entry| {
            let d = self.doc_for(entry.src)?;
            let before = &entry.snapshot;
            let rec = before.sections.get(si)?.get(id)?;
            let (_, after) = self.history_after(step, &d.edited);
            let key = if key.is_none() && self.mymenu_record(si, id) { Some(MYMENU_LINE) } else { key };
            let (name, acts) = match key {
                None => (format!("Record 0x{id:04x}"), vec![Action::SetRecord(si, rec.clone())]),
                Some(k) => {
                    let line = self.edit_lines(before, after).into_iter().find(|l| l.si == si && l.id == id && l.key.as_deref() == Some(k))?;
                    (self.placed_name(si, &line.name), line.put_back(before, &d.edited))
                }
            };
            Some((entry.src, name, acts))
        }) else {
            return WebReply::error(400, "The history has no such edit.");
        };
        if !self.editable_src(src) {
            return WebReply::error(409, &self.with_active_src(src, |app| app.view_only_why(true)));
        }
        let res = self.with_active_src(src, |app| {
            app.web_untick_apply(acts, body)?;
            app.status = app.with_moved(format!("{name} put back as it was before edit {} {from}", step + 1));
            Ok(())
        });
        if let Err(e) = res {
            return match e {
                Ok(ask) => WebReply::json(json!({ "ask": ask })),
                Err(why) => WebReply::error(409, &why),
            };
        }
        WebReply::json(json!({ "ok": true }))
    }
}

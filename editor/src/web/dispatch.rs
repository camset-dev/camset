use super::server::*;
use super::*;
use serde_json::{json, Value};

impl App {
    pub(crate) fn web_answer(&mut self, r: &WebRequest) -> WebReply {
        self.poll_net_check();
        self.poll_sdk_setup();
        let body: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
        let action = body["action"].as_str().unwrap_or(r.name.as_str());
        let target = body["target"].as_u64().unwrap_or(0) as usize;
        let edit_only = matches!(action,
            "all_settings" | "tab" | "main" | "unmapped" | "records" | "raw_set"
            | "memories" | "recall" | "register" | "memory_copy"
            | "mymenu_page" | "mymenu" | "mymenu_slot" | "changes" | "override_definition" | "pp_copy" | "pp_reset"
        );
        let needs_any = !edit_only && !matches!(action,
            "state" | "read" | "read_b" | "open" | "dismiss" | "retry" | "put_back" | "sample" | "backups" | "open_backup"
            | "prefs" | "menu_open" | "ai_help_mode" | "show_hidden" | "unlock_unproved" | "compare_preset" | "reset_display_prefs" | "reset_all_prefs" | "add_definition" | "web_server"
            | "changelog" | "open_recent" | "clear_recent" | "reload_schemas" | "camera_link" | "camera_search"
            | "camera_use" | "camera_use_known" | "camera_name" | "camera_forget" | "camera_login" | "camera_check" | "camera_steps" | "switch_usb"
            | "camera_cards" | "camera_net_check" | "camera_report" | "open_last_report" | "send_cancel"
            | "sdk_status" | "sdk_recheck" | "sdk_rebuild" | "sdk_cancel" | "sdk_auto_probe" | "sdk_upload"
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
            "csv" => body["compare"].as_bool() == Some(true),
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
                self.web_answer_menu_edit(action, target, target_src, menu, &r.peer, &body, &from)
            }
            "memories" | "recall" | "register" | "memory_copy" | "compare" | "compare_records"
            | "compare_cell" | "copy" | "copy_rows" | "merge" => {
                self.web_answer_memories_compare(action, menu, &body, &from)
            }
            "read" | "read_b" | "send_check" | "send_cancel" | "send" | "put_back" | "dismiss" | "retry"
            | "switch_usb" | "camera_search" | "camera_net_check" | "camera_cards" | "camera_report" | "open_last_report"
            | "camera_link" | "camera_use" | "camera_use_known" | "camera_name" | "camera_forget" | "camera_login" | "camera_check" | "camera_steps"
            | "sdk_status" | "sdk_recheck" | "sdk_rebuild" | "sdk_cancel" | "sdk_auto_probe" | "sdk_upload" => {
                self.web_answer_camera_link(action, r, discard, &body, &from)
            }
            "ftp_unlock" | "ftp_unlock_cancel" | "ftp_state" | "ftp_set" | "ftp_set_server" | "ftp_revert"
            | "ftp_revert_server" | "ftp_revert_all" | "ftp_close" | "ftp_download" | "ftp_read" | "ftp_write" => {
                self.web_answer_ftp(action, &r.peer, &body, &from)
            }
            _ => self.web_answer_files_prefs(action, r, target, discard, &body, &from),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn web_answer_menu_edit(&mut self, action: &str, target: usize, target_src: Src, menu: Option<&str>, peer: &str, body: &Value, from: &str) -> WebReply {
        match action {
            "state" => {
                let avail = self.shown_sections();
                let t = if avail.contains(&target) { target } else { avail.first().copied().unwrap_or(0) };
                let m = self.web_menu(body, t);
                let ftp_allowed = self.web_ftp_allowed_for_peer(peer);
                let poll_sig = format!("{}:{ftp_allowed}", self.web_poll_sig(t, m.as_deref()));
                if body["since_rev"].as_str() == Some(poll_sig.as_str()) {
                    return WebReply::json(json!({ "unchanged": true, "poll_sig": poll_sig, "rev": self.web_rev() }));
                }
                let mut st = self.web_state_in(t, m.as_deref());
                st["ftp_allowed"] = json!(ftp_allowed);
                st["ftp_disabled_why"] = if ftp_allowed { Value::Null } else { json!(super::ftp::WEB_FTP_IN_DESKTOP) };
                if !ftp_allowed {
                    st["ftp"] = Value::Null;
                }
                st["poll_sig"] = json!(poll_sig);
                WebReply::json(st)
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
            "mymenu_page" => {
                let avail = self.shown_sections();
                let t = if avail.contains(&target) { target } else { avail.first().copied().unwrap_or(0) };
                WebReply::json(self.web_mymenu(t, menu))
            }
            "mymenu" | "mymenu_slot" => self.web_answer_mymenu(action, body, from),
            "pp_copy" | "pp_reset" => {
                if !self.editable() {
                    return WebReply::error(409, &self.view_only_why(true));
                }
                let tab = body["tab"].as_str().unwrap_or("");
                let group = body["group"].as_str().unwrap_or("");
                let owner_key = body["owner_key"].as_str().unwrap_or("");
                let owner_name = body["owner_name"].as_str().unwrap_or("");
                let profile = body["profile"].as_str().unwrap_or("");
                let copy_fam = self.schema.camera.families.iter().find(|f| f.copy_reset);
                let fam_name = copy_fam.map_or("profile", |f| f.title.as_str());
                if profile.is_empty() {
                    return WebReply::error(400, &format!("Choose a {fam_name} slot."));
                }
                let groups = self.tab_groups_in(target, menu, tab, "", false);
                let Some((_, false, rows)) = groups.into_iter().find(|(n, f, _)| !*f && n == group) else {
                    return WebReply::error(404, &format!("No such {fam_name} group."));
                };
                let Some(own) = self.find_owner_in(&rows, owner_key, owner_name).cloned() else {
                    return WebReply::error(404, &format!("No {fam_name} row found."));
                };
                let valid_slot = |p: &str| {
                    if let Some(f) = copy_fam {
                        let cols: std::collections::BTreeSet<String> = self
                            .schema
                            .settings
                            .iter()
                            .filter(|s| s.group.starts_with(&f.prefix))
                            .map(|s| f.column_title(&s.group))
                            .collect();
                        cols.contains(p)
                            || own.values.iter().any(|(_, l)| {
                                l == p && (cols.contains(l.as_str()) || l.split_whitespace().next().is_some_and(|t| cols.contains(t)))
                            })
                    } else {
                        own.values.iter().any(|(_, l)| l == p)
                    }
                };
                if !valid_slot(profile) {
                    return WebReply::error(400, &format!("Choose a {fam_name} slot."));
                }
                let (acts, msg) = if action == "pp_copy" {
                    let dst = body["dst"].as_str().unwrap_or("");
                    if dst.is_empty() || dst == profile || !valid_slot(dst) {
                        return WebReply::error(400, &format!("Choose a different destination {fam_name} slot."));
                    }
                    let a = self.pp_copy_actions(&rows, &own, profile, dst);
                    (a, format!("Copied {profile} parameters to {dst}"))
                } else {
                    let Some(a) = self.pp_reset_actions(&rows, &own, profile) else {
                        return WebReply::error(409, "No matching factory sample file is available for defaults.");
                    };
                    (a, format!("Reset {profile} to factory defaults"))
                };
                if acts.is_empty() {
                    return WebReply::json(json!({ "ok": true, "changed": 0, "message": "No parameters needed updating." }));
                }
                let changed = acts.len();
                if let Some(why) = self.apply(acts) {
                    return WebReply::error(409, &why);
                }
                self.status = format!("{msg}; {from}");
                WebReply::json(json!({ "ok": true, "changed": changed, "message": msg }))
            }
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
            "memories" | "recall" | "register" | "memory_copy" if !self.has_memories() => {
                WebReply::error(409, if self.dial_sets().is_empty() {
                    "This camera's definition names no mode-dial memories."
                } else {
                    "This preset file holds a single memory slot with no live settings: edit it in the menu tabs or compare it in Compare."
                })
            }
            "memories" => WebReply::json(self.web_memories(memories::WebMemoriesQuery {
                q: body["q"].as_str().unwrap_or(""),
                all: body["all"].as_bool(),
                only_diff: body["only_diff"].as_bool(),
                diff_filter: body["diff_filter"].as_str().and_then(DiffFilter::parse),
                bank: body["bank"].as_str(),
                selected: body["selected"].as_u64().map(|v| v as usize),
                slots: body["slots"].as_array().map(|arr| arr.iter().filter_map(|v| v.as_u64().map(|n| n as usize)).collect()),
                tab_filter: body["tab"].as_str(),
                tabs_filter: body["tabs"].as_array().map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()),
                keep: body["keep"].as_str(),
            })),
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
        let copy_menu = (!self.any_mode_col(&copy_cols)).then_some(menu).flatten();
        let (mut actions, mut n, mut name) = (Vec::new(), 0, String::new());
        let mut chosen: Vec<Row> = Vec::new();
        let mut skipped_per_body = 0usize;
        if copy_all {
            let include_pb = body["include_per_body"].as_bool().unwrap_or(false);
            self.copy_txn.rows_set.take();
            for d in &dsts {
                let (acts, copied_n, sk_pb) = self.copy_all_across_menus(src, *d, include_pb);
                n += copied_n;
                skipped_per_body += sk_pb;
                actions.extend(acts);
            }
        } else if keys.len() == 1 {
            // Fast path for single-row arrow/cell copies: try the active menu/entry once before wider fallbacks.
            let target_key = keys[0];
            let any_mode = self.any_mode_col(&copy_cols);
            let match_row = |list: &[Row]| -> Option<Row> {
                list.iter().find(|row| {
                    row.2.iter().any(|s| s.key == target_key || (any_mode && s.copies.iter().any(|ck| ck == target_key)))
                }).cloned()
            };
            let hit = copy_menu
                .and_then(|_| match_row(&self.compare_rows_in(copy_menu, &Self::web_entry(body), "", &copy_cols)))
                .or_else(|| match_row(&self.compare_rows_in(None, &BarKey::All, "", &copy_cols)))
                .or_else(|| match_row(&self.compare_all_rows_unfiltered(&copy_cols)));
            match hit {
                Some(row) => chosen.push(row),
                None => return WebReply::error(404, "No such setting here."),
            }
        } else {
            let shown = match copy_menu {
                Some(_) => self.compare_rows_in(copy_menu, &Self::web_entry(body), "", &copy_cols),
                None => std::rc::Rc::new(Vec::new()),
            };
            let rows = self.compare_rows_in(None, &BarKey::All, "", &copy_cols);
            let unfiltered = self.compare_all_rows_unfiltered(&copy_cols);
            let mut by_key: std::collections::HashMap<&str, &Row> = std::collections::HashMap::with_capacity(shown.len() + rows.len());
            let mut by_copy: std::collections::HashMap<&str, &Row> = std::collections::HashMap::new();
            let any_mode = self.any_mode_col(&copy_cols);
            for row in shown.iter().chain(rows.iter()).chain(unfiltered.iter()) {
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
                    Some(row) => chosen.push(row.clone()),
                    None => return WebReply::error(404, "No such setting here."),
                }
            }
        }
        if !copy_all {
            self.copy_txn.rows_set.take();
            if !single {
                self.copying_over(chosen.iter());
            }
            for (_, _, linked) in &chosen {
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
        }
        let left = self.copy_txn.copy_skipped.get();
        match self.web_untick_apply_for_copy(actions, body) {
            Ok(()) => {}
            Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
            Err(Err(why)) => return WebReply::error(409, &why),
        }
        let (f, t) = (self.col_name(src), dsts.iter().map(|d| self.col_name(*d)).collect::<Vec<_>>().join(", "));
        let mut said = if single { format!("{name} copied from {f} into {t} {from}") } else { format!("{n} row(s) copied from {f} into {t} {from}") };
        if skipped_per_body > 0 {
            said.push_str(&format!(" ({skipped_per_body} per-body ID/calibration setting(s) preserved)"));
        }
        let mut msg = self.left_alone(left);
        if skipped_per_body > 0 {
            let note = format!("{skipped_per_body} per-body ID/calibration setting(s) preserved.");
            msg = if msg.is_empty() { note } else { format!("{msg} {note}") };
        }
        for d in &dsts {
            if let Some(rem) = self.empty_dest_reminder(*d) {
                msg = if msg.is_empty() { rem.clone() } else { format!("{msg} {rem}") };
                said.push(' ');
                said.push_str(&rem);
            }
        }
        self.status = self.with_moved(self.with_left(&said, left));
        WebReply::json(json!({ "ok": true, "n": n, "left": left.total(), "message": msg }))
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
        self.copy_txn.rows_set.take();
        let rows = self.compare_rows_in(menu, &entry, body["q"].as_str().unwrap_or("").trim(), &[tb, ta, tbb]);
        let (actions, n) = self.merge_rows_into(&rows, (tb, ta, tbb), want, take, dest);
        let left = self.copy_txn.copy_skipped.get();
        match self.web_untick_apply_for_copy(actions, body) {
            Ok(()) => {}
            Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
            Err(Err(why)) => return WebReply::error(409, &why),
        }
        self.status = self.with_moved(self.with_left(&format!("{n} {said} {from}"), left));
        WebReply::json(json!({ "ok": true, "n": n, "left": left.total(), "message": self.left_alone(left) }))
    }

    fn web_answer_camera_link(&mut self, action: &str, r: &WebRequest, discard: bool, body: &Value, from: &str) -> WebReply {
        let idle = self.link_ui.camera_job.is_none();
        let ok = || WebReply::json(json!({ "ok": true }));
        let peer = r.peer.as_str();
        let cards = |app: &Self| WebReply::json(json!({ "ok": true, "camera": app.web_camera(peer) }));
        let index = |k: &str| body[k].as_u64().and_then(|i| usize::try_from(i).ok());
        match action {
            "read" | "read_b" | "switch_usb" | "camera_search" | "send" | "put_back" if !idle => {
                WebReply::error(409, "The editor is busy with the camera; wait for it to finish.")
            }
            "read" => {
                if let Some(no) = self.web_unsaved(discard) { return no; }
                let agreed = self.edits_hash();
                self.link_ui.read_as_b = false;
                self.run_job(JobKind::Read, None, agreed, None);
                ok()
            }
            "read_b" => {
                if let Some(no) = self.web_unsaved_for(Src::B, discard) { return no; }
                let agreed = self.edits_hash_for(Src::B);
                self.link_ui.read_as_b = true;
                self.run_job(JobKind::Read, None, agreed, None);
                if self.link_ui.camera_job.is_none() { self.link_ui.read_as_b = false; }
                ok()
            }
            "send_check" => self.web_answer_send_check(body),
            "send_cancel" => { self.web_write = None; ok() }
            "send" => self.web_answer_send(body),
            "put_back" => {
                if self.link_ui.camera_backup.is_none() {
                    return WebReply::error(409, "No copy of the camera from before a write is kept in this session.");
                }
                self.link_ui.camera_report = None;
                self.put_camera_back();
                ok()
            }
            "dismiss" => { self.link_ui.camera_report = None; ok() }
            "retry" => match self.link_ui.camera_report.as_ref().and_then(|c| c.retry.clone()) {
                Some((JobKind::BeforeWrite, _)) => WebReply::error(409, "Press Write again: it reads the camera first, then lists what the write changes."),
                Some((kind, upload)) if idle => {
                    let prev = self.link_ui.camera_report.take();
                    match self.retry_job(kind, upload) {
                        Ok(()) => ok(),
                        Err(why) => {
                            self.link_ui.camera_report = prev;
                            WebReply::error(409, &why)
                        }
                    }
                }
                _ => WebReply::error(409, "Nothing to try again now."),
            },
            "switch_usb" => {
                if let Some(no) = self.web_unsaved(discard) { return no; }
                if self.prefs.link != "usb" { self.link_ui.before_write = None; }
                self.prefs.link = "usb".into();
                self.prefs.save();
                self.link_ui.camera_report = None;
                let agreed = self.edits_hash();
                self.run_job(JobKind::Read, None, agreed, None);
                ok()
            }
            "camera_search" => { self.start_job(JobKind::Discover, None); cards(self) }
            "camera_net_check" => {
                if self.link_ui.net_check.is_some() || self.link_ui.camera_job.is_some() {
                    return WebReply::error(409, "A camera or network check is already running.");
                }
                if self.prefs.link != "network" { return WebReply::error(400, "Switch connection method to Network first."); }
                if self.prefs.camera_ip.trim().is_empty() { return WebReply::error(400, "No camera IP address is set yet."); }
                self.start_net_check(self.prefs.camera_ip.clone());
                cards(self)
            }
            "camera_cards" => {
                if body["probe"].as_bool() == Some(true) {
                    self.maybe_probe_known_network();
                }
                cards(self)
            }
            "camera_report" => match &self.link_ui.camera_report {
                _ if !self.expert_tech_details() => WebReply::error(409, "The camera link's own messages are shown in Expert mode (⚙ Settings > Editing & Compare)."),
                Some(r) => WebReply::json(json!({ "probe": if r.probe.trim().is_empty() { "(nothing)" } else { r.probe.trim() } })),
                None => WebReply::error(409, "No camera report is open."),
            },
            "open_last_report" => {
                if self.link_ui.last_camera_report.is_some() {
                    self.open_last_camera_report();
                    ok()
                } else {
                    WebReply::error(409, "No camera report yet.")
                }
            }
            "camera_link" => self.web_answer_camera_link_config(peer, body, from),
            "camera_use" => match index("index").and_then(|i| self.link_ui.discovered.get(i)).cloned() {
                Some(d) => { self.use_found_camera(&d); cards(self) }
                None => WebReply::error(400, "No such camera in the search's list."),
            },
            "camera_use_known" => match index("index").filter(|&i| i < self.prefs.cameras.len()) {
                Some(i) => {
                    self.use_known_camera(i);
                    cards(self)
                }
                None => WebReply::error(400, "No such known camera."),
            },
            "camera_name" => {
                let name: String = body["name"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(60).collect();
                if let Some(i) = index("known") {
                    let Some(k) = self.prefs.cameras.get_mut(i) else { return WebReply::error(400, "No such known camera.") };
                    k.name = name;
                } else if let Some(i) = index("found") {
                    let Some(d) = self.link_ui.discovered.get(i).cloned() else { return WebReply::error(400, "No such camera in the search's list.") };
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
                    self.forget_camera(i);
                    self.status = format!("{} {from}", self.status);
                    cards(self)
                }
                None => WebReply::error(400, "No such known camera."),
            },
            "camera_login" => {
                if !self.web_ftp_allowed_for_peer(peer) {
                    return WebReply::error(
                        403,
                        "Camera network logins require HTTPS (TLS), a local loopback connection, or \"Allow FTP settings over plain HTTP\" (--web-allow-ftp).",
                    );
                }
                let user = body["user"].as_str().unwrap_or("").trim();
                let pass = body["password"].as_str().unwrap_or("");
                if user.is_empty() || user.len() > 128 || user.chars().any(char::is_control) {
                    return WebReply::error(400, "Enter a valid camera user name.");
                }
                if pass.is_empty() || pass.len() > 256 || pass.chars().any(char::is_control) {
                    return WebReply::error(400, "Enter a valid camera password.");
                }
                self.link_ui.net_user = user.to_string();
                self.link_ui.net_pass = pass.to_string();
                self.save_credentials();
                camset_editor::ftpset::wipe_string(&mut self.link_ui.net_user);
                camset_editor::ftpset::wipe_string(&mut self.link_ui.net_pass);
                if self.status.starts_with("The camera login was not saved:") {
                    return WebReply::error(500, &self.page_status());
                }
                cards(self)
            }
            "sdk_status" => {
                if self.link_ui.sdk_setup.tools.is_none() && self.link_ui.sdk_setup.checking_tools.is_none() {
                    self.start_sdk_tool_check();
                }
                WebReply::json(json!({ "ok": true, "sdk": self.web_sdk_status(), "camera": self.web_camera(peer) }))
            }
            "sdk_recheck" => {
                self.start_sdk_tool_check();
                WebReply::json(json!({ "ok": true, "sdk": self.web_sdk_status(), "camera": self.web_camera(peer) }))
            }
            "sdk_rebuild" => {
                if self.link_ui.sdk_setup.building.is_some() {
                    return WebReply::error(409, "Camera link setup is already running.");
                }
                let cfg_dir = camset_editor::schema::config_dir();
                if !crate::camera::sdk_setup::managed_sdk_ready(&cfg_dir) {
                    return WebReply::error(409, "No installed Sony SDK was found yet. Upload a Sony Camera Remote SDK .zip first.");
                }
                self.start_sdk_build(crate::camera::sdk_setup::SdkSource::ExistingSdk);
                WebReply::json(json!({ "ok": true, "sdk": self.web_sdk_status(), "camera": self.web_camera(peer) }))
            }
            "sdk_cancel" => {
                if let Some(prog) = &self.link_ui.sdk_setup.building {
                    if let Ok(mut p) = prog.lock() {
                        p.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        p.stage = "Cancelling…".into();
                    }
                }
                WebReply::json(json!({ "ok": true, "sdk": self.web_sdk_status() }))
            }
            "sdk_auto_probe" => {
                self.prefs.probe_path = None;
                self.caches.helper_seen.set(None);
                self.prefs.save();
                self.status = format!("Camera link program set to automatic lookup {from}");
                cards(self)
            }
            "sdk_upload" => {
                if self.link_ui.sdk_setup.building.is_some() {
                    return WebReply::error(409, "Camera link setup is already running.");
                }
                let Some(zip_path) = r.temp_upload.as_ref().and_then(|t| t.take()) else {
                    return WebReply::error(400, "Choose a Sony SDK .zip file to upload.");
                };
                if let Err(err) = crate::camera::sdk_setup::inspect_zip_archive(
                    &zip_path,
                    MAX_SDK_UPLOAD_BODY as u64,
                    10_000,
                    1536 << 20,
                ) {
                    let _ = std::fs::remove_file(&zip_path);
                    let home = home_folder();
                    let cleaned = if !home.as_os_str().is_empty() {
                        err.replace(&home.display().to_string(), "~")
                    } else {
                        err
                    };
                    return WebReply::error(400, &without_addresses(&cleaned));
                }
                self.start_sdk_build(crate::camera::sdk_setup::SdkSource::UploadedZip(zip_path));
                WebReply::json(json!({ "ok": true, "sdk": self.web_sdk_status(), "camera": self.web_camera(peer) }))
            }
            "camera_check" => {
                let n = self.setup_steps().0.len();
                let Some(i) = index("index").filter(|&i| i < n) else { return WebReply::error(400, "No such step.") };
                if self.link_ui.connect_checks.len() < n { self.link_ui.connect_checks.resize(n, false); }
                self.link_ui.connect_checks[i] = body["value"].as_bool().unwrap_or(false);
                cards(self)
            }
            "camera_steps" => {
                self.follow_steps_rule();
                self.link_ui.steps_shown = body["open"].as_bool().unwrap_or(!self.link_ui.steps_shown);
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
        if !read && self.link_ui.camera_job.as_ref().is_some_and(|j| j.kind == JobKind::BeforeWrite) {
            return WebReply::json(json!({ "reading": true, "src": Self::web_src(self.review_src) }));
        }
        if let Some(why) = self.send_blocked_for(src) {
            self.web_write = None;
            return WebReply::error(409, &why);
        }
        if read {
            self.link_ui.before_write = None;
            self.review_src = src;
            if self.expert_skip_pre_write_read() {
                self.web_write = None;
            } else {
                self.web_write = Some(WebWrite::Reading);
                self.run_job(JobKind::BeforeWrite, None, None, None);
                if self.link_ui.camera_job.is_none() {
                    self.web_write = None;
                    let msg = self.link_ui.camera_report.as_ref().or(self.link_ui.last_camera_report.as_ref())
                        .map_or_else(|| self.page_status(), |r| r.lines.first().map_or(r.title.clone(), |l| l.0.clone()));
                    return WebReply::error(409, &msg);
                }
                return WebReply::json(json!({ "reading": true, "src": Self::web_src(src) }));
            }
        }
        if let Some(WebWrite::Failed(why)) = &self.web_write {
            let why = why.clone();
            self.web_write = None;
            return WebReply::error(409, &why);
        }
        if (!self.expert_skip_pre_write_read() && self.fresh_before_write().is_none()) || src != self.review_src {
            return WebReply::error(409, "Press Write again: it reads the camera first, so the window can list what this write changes on the camera now.");
        }
        let rev = self.revision_for(src).map(|r| format!("{r:016x}")).unwrap_or_default();
        let (issues, words, summary, warnings, leave_on, review) = self.with_active_src(src, |app| {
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
            let leave_on = app.leave_on_words();
            let model = app.write_review_model(&listed, true);
            let changes_json = match model.changes {
                Some(WriteChanges::Unread { text, warn }) => json!({ "kind": "unread", "heading": "Changes on camera", "text": text, "warn": warn }),
                Some(WriteChanges::NoChanges { heading, text }) => json!({ "kind": "none", "heading": heading, "text": text }),
                Some(WriteChanges::Diff { heading, rows, more_named }) => json!({
                    "kind": "diff",
                    "heading": heading,
                    "rows": rows.into_iter().map(|r| json!({ "name": r.name, "before": r.before, "after": r.after })).collect::<Vec<_>>(),
                    "more": more_named,
                }),
                None => Value::Null,
            };
            let review = json!({
                "chips": model.chips.into_iter().map(|c| json!({ "label": c.label, "tooltip": c.tooltip })).collect::<Vec<_>>(),
                "changes": changes_json,
                "footer": model.footer_summary,
                "safety_seen": app.prefs.write_safety_seen,
                "safety_bullets": model.safety_bullets,
            });
            (issues, words, summary, app.link_warnings(), leave_on, review)
        });
        let unreg_raw = self.unregistered_edited_slots_on_camera(src);
        let slot_list: String = unreg_raw.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", ");
        let unreg_warning = if unreg_raw.is_empty() {
            Value::Null
        } else {
            json!(self.unregistered_write_warning(&slot_list))
        };
        let unreg_slots: Vec<Value> = unreg_raw
            .into_iter()
            .map(|(sec, name)| json!({ "section": sec, "name": name }))
            .collect();
        WebReply::json(json!({ "src": Self::web_src(src), "summary": summary, "warnings": warnings, "issues": issues, "words": words, "rev": rev, "leave_on": leave_on, "review": review, "unregistered_slots": unreg_slots, "unregistered_warning": unreg_warning }))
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
        let before_path = if let Some(before) = self.link_ui.before_write.take().filter(|b| b.came.elapsed() <= BEFORE_WRITE_FRESH && b.target == target) {
            Some(before.path)
        } else if self.expert_skip_pre_write_read() {
            None
        } else {
            self.web_write = None;
            return WebReply::error(409, "Nothing written: the camera was read more than five minutes ago. Press Write again: it reads the camera first and lists what it holds now.");
        };
        self.web_write = None;
        match self.send_with_for(src, before_path) {
            Ok(()) => WebReply::json(json!({ "ok": true })),
            Err(why) => WebReply::error(409, &why),
        }
    }

    fn web_answer_camera_link_config(&mut self, peer: &str, body: &Value, from: &str) -> WebReply {
        let link = body["link"].as_str().unwrap_or("");
        if !matches!(link, "usb" | "network") {
            return WebReply::error(400, "Choose usb or network.");
        }
        let ip = body["ip"].as_str().map(str::trim);
        if ip.is_some_and(|ip| ip.len() > 64 || !ip.chars().all(|c| c.is_ascii_alphanumeric() || ".:-_%".contains(c))) {
            return WebReply::error(400, "That is not a network address: type it as the camera shows it, e.g. 192.168.1.50.");
        }
        if link != self.prefs.link {
            self.link_ui.connect_checks.clear();
            self.link_ui.net_health = None;
            self.link_ui.before_write = None;
        }
        self.prefs.link = link.into();
        if let Some(ip) = ip {
            if ip != self.prefs.camera_ip.trim() {
                self.link_ui.net_health = None;
                self.link_ui.before_write = None;
            }
            self.prefs.camera_ip = ip.to_string();
            self.prefs.address_typed();
        }
        self.prefs.save();
        self.status = format!("Camera link: {} {from}", if link == "usb" { "USB" } else { "network" });
        WebReply::json(json!({ "ok": true, "camera": self.web_camera(peer) }))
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
            "override_definition" => {
                if !self.expert_tech_details() {
                    return WebReply::error(403, "Choosing another camera definition by hand requires Expert technical details in ⚙ Settings.");
                }
                if body["index"].is_null() {
                    self.override_definition(None);
                    self.status = format!("{} {from}", self.status);
                    return ok();
                }
                let Some(i) = index("index").filter(|&i| i < self.defs.list.len()) else {
                    return WebReply::error(400, "No such camera definition.");
                };
                if self.total_unsaved() > 0 {
                    let def = &self.defs.list[i];
                    return WebReply::error(409, &format!("Reading with {} firmware {} would strand unsaved edits: save or undo your edits first.", def.model, def.firmware()));
                }
                let origin = self.defs.list[i].origin.clone();
                self.override_definition(Some(origin.clone()));
                if self.doc.as_ref().and_then(|d| d.override_def.as_ref()) != Some(&origin) {
                    return WebReply::error(409, &self.page_status());
                }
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
            "export_card_preset" => {
                let src = match Self::web_write_src(body) { Ok(s) => s, Err(e) => return e };
                if self.doc_for(src).is_none() {
                    return WebReply::error(409, if src == Src::B { "No file B is open." } else { "No file is open." });
                }
                if !self.can_save_as_for(src) {
                    let why = self.with_active_src(src, |a| a.view_only_cause(true));
                    return WebReply::error(409, &format!("Not exported: this file is view only, as {why}"));
                }
                let from_sec = body["from"].as_u64().map(|n| n as usize).unwrap_or(0);
                let Some(slot) = body["slot"].as_u64().and_then(|n| u8::try_from(n).ok()) else {
                    return WebReply::error(400, "Choose a card preset slot.");
                };
                let (bytes, fname, slot_label) = match self.build_card_preset_bytes(src, from_sec, slot) {
                    Ok((b, fnm, lbl, ..)) => (b, fnm, lbl),
                    Err(why) => return WebReply::error(400, &why),
                };
                let sample = self.doc_for(src).is_some_and(|d| d.source == Source::Sample || self.defs.is_sample(&d.edited));
                self.status = format!("Exported {slot_label} ({fname}) {from}");
                if sample { self.status += &format!(". {SAMPLE_NOT_FOR_A_CAMERA}"); }
                WebReply { status: 200, content_type: "application/octet-stream", body: bytes, download: Some(safe_name(&fname)), keep: false }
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
            "prefs" => match self.web_set_pref(body["name"].as_str().unwrap_or(""), &body["value"], &r.peer) {
                Ok(said) => {
                    self.status = format!("{said} {from}");
                    WebReply::json(json!({ "ok": true, "prefs": self.web_prefs() }))
                }
                Err((status, why)) => WebReply::error(status, &why),
            },
            "menu_open" => match self.web_set_menu_open(body) {
                Ok(said) => {
                    self.status = format!("{said} {from}");
                    WebReply::json(json!({
                        "ok": true,
                        "prefs": self.web_prefs(),
                        "fold_scope": self.web_fold_scope(),
                        "effective_menu_open": self.effective_menu_open_mode().slug(),
                    }))
                }
                Err((status, why)) => WebReply::error(status, &why),
            },
            "ai_help_mode" => match self.web_set_ai_help_mode(body) {
                Ok(said) => {
                    self.status = format!("{said} {from}");
                    WebReply::json(json!({
                        "ok": true,
                        "prefs": self.web_prefs(),
                        "ai_help_mode": self.prefs.clean_ai_help_mode().slug(),
                    }))
                }
                Err((status, why)) => WebReply::error(status, &why),
            },
            "show_hidden" => {
                let on = body["on"].as_bool().unwrap_or(!self.expert_hidden_settings());
                self.set_show_hidden_settings(on);
                self.status = format!(
                    "{} {from}",
                    if on { "Showing hidden camera settings" } else { "Hiding off-menu camera settings" }
                );
                WebReply::json(json!({
                    "ok": true,
                    "prefs": self.web_prefs(),
                    "show_hidden": self.expert_hidden_settings(),
                }))
            }
            "unlock_unproved" => {
                let on = body["on"].as_bool().unwrap_or(!self.expert_unlock_edits());
                self.set_unlock_unproved_edits(on);
                self.status = format!(
                    "{} {from}",
                    if on { "Unlocked unproved settings for editing" } else { "Locked unproved settings" }
                );
                WebReply::json(json!({
                    "ok": true,
                    "prefs": self.web_prefs(),
                    "unlock_unproved": self.expert_unlock_edits(),
                }))
            }
            "compare_preset" => match body["op"].as_str().unwrap_or("") {
                "save" => {
                    let name = body["name"].as_str().unwrap_or("");
                    let Some(raw_cols) = body["cols"].as_array() else {
                        return WebReply::error(400, "Send a list of columns to save.");
                    };
                    let mut parsed_cols = Vec::with_capacity(raw_cols.len());
                    for entry in raw_cols {
                        let (src, section, mode) = if let Some(arr) = entry.as_array() {
                            (
                                arr.first().and_then(Value::as_str),
                                arr.get(1).and_then(Value::as_u64),
                                arr.get(2).and_then(Value::as_str),
                            )
                        } else if let Some(obj) = entry.as_object() {
                            (
                                obj.get("src").and_then(Value::as_str),
                                obj.get("section").and_then(Value::as_u64),
                                obj.get("mode").and_then(Value::as_str),
                            )
                        } else {
                            return WebReply::error(400, "Each saved column must be [src, section] or [src, section, mode].");
                        };
                        let Some(src) = src.filter(|s| matches!(*s, "a" | "b" | "base")) else {
                            return WebReply::error(400, "Column source must be \"a\", \"b\", or \"base\".");
                        };
                        let Some(sec_u64) = section.filter(|&s| s < 64) else {
                            return WebReply::error(400, "Column section index must be between 0 and 63.");
                        };
                        let mode_clean = match mode {
                            None => None,
                            Some(m) => {
                                let t = m.trim();
                                if t.is_empty() || t.chars().count() > 32 {
                                    return WebReply::error(400, "Column mode name must be 1 to 32 characters.");
                                }
                                Some(t.to_string())
                            }
                        };
                        parsed_cols.push(SavedCompareCol {
                            src: src.to_string(),
                            section: sec_u64 as usize,
                            mode: mode_clean,
                        });
                    }
                    match self.prefs.save_compare_preset(name, parsed_cols) {
                        Ok(kept) => {
                            self.prefs.save();
                            self.status = format!("Saved Compare preset \"{kept}\" {from}");
                            WebReply::json(json!({
                                "ok": true,
                                "saved_presets": self.prefs.compare_presets,
                                "prefs": self.web_prefs(),
                            }))
                        }
                        Err(why) => WebReply::error(400, &why),
                    }
                }
                "delete" => {
                    let name = body["name"].as_str().unwrap_or("");
                    if name.trim().is_empty() {
                        return WebReply::error(400, "Specify the preset name to delete.");
                    }
                    let removed = self.prefs.delete_compare_preset(name);
                    if !removed {
                        return WebReply::error(404, "Saved preset not found.");
                    }
                    self.prefs.save();
                    self.status = format!("Deleted saved Compare preset \"{}\" {from}", name.trim());
                    WebReply::json(json!({
                        "ok": true,
                        "saved_presets": self.prefs.compare_presets,
                        "prefs": self.web_prefs(),
                    }))
                }
                _ => WebReply::error(400, "Use op \"save\" or \"delete\"."),
            },
            "fold_entire_file" => {
                let collapse = body["collapse"].as_bool().unwrap_or(false);
                self.fold_entire_file(collapse);
                self.status = format!("{} {from}", if collapse { "Collapsed entire file" } else { "Expanded entire file" });
                WebReply::json(json!({ "ok": true }))
            }
            "reset_display_prefs" => {
                let said = self.web_reset_display_prefs();
                self.status = format!("{said} {from}");
                WebReply::json(json!({ "ok": true, "prefs": self.web_prefs() }))
            }
            "reset_all_prefs" => {
                let ctx = self.egui_ctx.clone().unwrap_or_default();
                self.apply_reset_all_prefs(&ctx);
                self.status = format!("{} {from}", self.status);
                WebReply::json(json!({ "ok": true, "prefs": self.web_prefs() }))
            }
            "add_definition" => self.web_add_definition(r, discard, from),
            "web_server" => self.web_answer_server_control(body, from),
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

    fn web_add_definition(&mut self, r: &WebRequest, replace: bool, from: &str) -> WebReply {
        let given = percent_decode(&r.file_name);
        let shown = safe_name(given.rsplit(['/', '\\']).next().unwrap_or("definition.json"));
        let shown = if shown.is_empty() { "definition.json".to_string() } else { shown };
        if r.body.is_empty() {
            return WebReply::error(400, "Choose a camera definition .json file to upload.");
        }
        if r.body.len() > camset_editor::schema::MAX_JSON_BYTES {
            return WebReply::error(413, &format!("{shown} is too large to be a camera definition."));
        }
        let Ok(text) = std::str::from_utf8(&r.body) else {
            return WebReply::error(400, &format!("{shown} was not added: it is not valid UTF-8 text."));
        };
        let s = match Schema::from_text(text) {
            Ok(s) => s,
            Err(e) => {
                use camset_editor::schema::{NOT_A_DEFINITION, NOT_JSON};
                let (plain, reader) = match (e.strip_prefix(NOT_JSON), e.strip_prefix(NOT_A_DEFINITION)) {
                    (Some(m), _) => ("it is not a readable definition file: it may be damaged, or another kind of file".to_string(), Some(m.trim().trim_start_matches('(').trim_end_matches(')'))),
                    (_, Some(m)) => ("it is not a camera definition this editor can use: a part every camera definition has is missing or not in the form this editor reads, so it may be damaged, or made for another version of the editor".to_string(), Some(m.trim_start_matches(':').trim())),
                    _ => (format!("it is not a camera definition this editor can use: {e}"), None),
                };
                return WebReply::error(400, &format!("{shown} was not added: {plain}.{}", reader.map(|m| details(self.expert_tech_details(), m)).unwrap_or_default()));
            }
        };
        if !camset_editor::schema::safe_file_part(&s.model) || !camset_editor::schema::safe_file_part(s.firmware()) {
            return WebReply::error(400, &format!("{shown} was not added: its model or firmware holds characters a file name cannot hold."));
        }
        let fname = s.file_name();
        let dir = self.defs.user_dir.clone();
        let dest = dir.join(&fname);
        if dest.exists() && !replace {
            if std::fs::read_to_string(&dest).is_ok_and(|existing| existing == text) {
                let msg = format!("{} firmware {} is in your definitions already, as it is in {shown}.", s.model, s.firmware());
                self.status = msg.clone();
                return WebReply::json(json!({ "ok": true, "unchanged": true, "message": msg, "n": self.defs.list.len() }));
            }
            return WebReply::json(json!({
                "confirm_replace": true,
                "model": s.model,
                "firmware": s.firmware(),
                "file": fname,
            }));
        }
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| write_atomic(&dest, text.as_bytes())) {
            let det = details(self.expert_tech_details(), &e);
            return WebReply::error(500, &format!("{shown} was not added: {}{det}", io_words(&e, true)));
        }
        self.reload_definitions();
        if self.doc.is_some() {
            self.repick();
        }
        let over = if self.defs.shipped(&s.model, s.firmware()).is_some() { " It is used in place of the built-in one." } else { "" };
        self.status = format!("Added {} firmware {} (yours).{over} {from}", s.model, s.firmware());
        WebReply::json(json!({
            "ok": true,
            "added": format!("{} firmware {}", s.model, s.firmware()),
            "message": self.page_status(),
            "n": self.defs.list.len(),
        }))
    }

    fn web_answer_server_control(&mut self, body: &Value, from: &str) -> WebReply {
        let op = body["op"].as_str().unwrap_or("");
        match op {
            "config" => {
                if self.web_cli.as_ref().is_some_and(|c| c.transport_active) {
                    if let Some(w) = &self.web {
                        let p = w.bind_addr.port();
                        self.prefs.web_port = Some(p).filter(|&x| x != DEFAULT_PORT);
                        self.prefs.web_local_only = !w.everyone;
                        self.prefs.web_tls = w.tls;
                        if let WebTlsMode::Custom { cert, key } = &w.tls_mode {
                            self.prefs.web_tls_custom = true;
                            self.prefs.web_tls_cert = Some(cert.display().to_string());
                            self.prefs.web_tls_key = Some(key.display().to_string());
                        } else {
                            self.prefs.web_tls_custom = false;
                        }
                    }
                    if let Some(cli) = &mut self.web_cli {
                        cli.transport_active = false;
                    }
                }
                if let Some(port_v) = body.get("port") {
                    let Some(port) = port_v.as_u64().and_then(|p| u16::try_from(p).ok()).filter(|&p| p >= 1024) else {
                        return WebReply::error(400, "Choose a port between 1024 and 65535.");
                    };
                    self.prefs.web_port = Some(port).filter(|&p| p != DEFAULT_PORT);
                }
                if let Some(local) = body.get("local_only") {
                    let Some(v) = local.as_bool() else { return WebReply::error(400, "Send true or false for local_only."); };
                    self.prefs.web_local_only = v;
                }
                if let Some(tls) = body.get("tls") {
                    let Some(v) = tls.as_bool() else { return WebReply::error(400, "Send true or false for tls."); };
                    self.prefs.web_tls = v;
                }
                if let Some(custom) = body.get("tls_custom") {
                    let Some(v) = custom.as_bool() else { return WebReply::error(400, "Send true or false for tls_custom."); };
                    if v {
                        let has_paths = self.prefs.web_tls_cert.as_deref().is_some_and(|s| !s.trim().is_empty())
                            && self.prefs.web_tls_key.as_deref().is_some_and(|s| !s.trim().is_empty());
                        if !has_paths {
                            return WebReply::error(400, "Choose custom PEM certificate and private key paths in the desktop app first.");
                        }
                    }
                    self.prefs.web_tls_custom = v;
                }
                self.prefs.save();
                self.status = format!("Web page settings updated {from}");
                WebReply::json(json!({ "ok": true, "prefs": self.web_prefs() }))
            }
            "restart" => {
                if let Err(why) = self.prefs_tls_mode() {
                    return WebReply::error(400, &format!("The web page could not restart: {why}"));
                }
                self.pending_web_action = Some((Instant::now() + Duration::from_millis(150), PendingWebAction::Restart));
                if let Some(ctx) = &self.egui_ctx {
                    ctx.request_repaint_after(Duration::from_millis(160));
                }
                WebReply::json(json!({
                    "ok": true,
                    "restarting": true,
                    "scheme": if self.prefs.web_tls { "https" } else { "http" },
                    "port": self.prefs.web_port.unwrap_or(DEFAULT_PORT),
                    "code": self.web.as_ref().map(|w| w.code.clone()),
                }))
            }
            "regenerate_tls" => {
                self.prefs.web_tls = true;
                self.prefs.web_tls_custom = false;
                self.prefs.save();
                self.pending_web_action = Some((Instant::now() + Duration::from_millis(150), PendingWebAction::RegenerateSelfSigned));
                if let Some(ctx) = &self.egui_ctx {
                    ctx.request_repaint_after(Duration::from_millis(160));
                }
                WebReply::json(json!({
                    "ok": true,
                    "restarting": true,
                    "scheme": "https",
                    "port": self.prefs.web_port.unwrap_or(DEFAULT_PORT),
                    "code": self.web.as_ref().map(|w| w.code.clone()),
                }))
            }
            "new_code" => {
                let fresh = new_code();
                self.pending_web_action = Some((Instant::now() + Duration::from_millis(150), PendingWebAction::RotateCode(fresh.clone())));
                if let Some(ctx) = &self.egui_ctx {
                    ctx.request_repaint_after(Duration::from_millis(160));
                }
                WebReply::json(json!({ "ok": true, "new_code": fresh }))
            }
            _ => WebReply::error(400, "Unknown web_server operation."),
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

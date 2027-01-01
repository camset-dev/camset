use super::*;
use serde_json::{json, Value};

/// Query and view parameters for `App::web_memories`.
#[derive(Default)]
pub(super) struct WebMemoriesQuery<'a> {
    pub(super) q: &'a str,
    pub(super) all: Option<bool>,
    pub(super) only_diff: Option<bool>,
    pub(super) diff_filter: Option<DiffFilter>,
    pub(super) bank: Option<&'a str>,
    pub(super) selected: Option<usize>,
    pub(super) slots: Option<Vec<usize>>,
    pub(super) tab_filter: Option<&'a str>,
    pub(super) tabs_filter: Option<Vec<String>>,
    pub(super) keep: Option<&'a str>,
}

impl App {
    /// The settings the default dial memory bank keeps (including `area == "set"` settings stored per slot), for a search `q`.
    #[cfg(test)]
    pub(super) fn web_memory_rows(&self, q: &str) -> Vec<(String, String, Vec<Setting>)> {
        let dial = self.dial_sets();
        let default_mode = dial.first().copied().and_then(|s| self.schema.camera.memory_mode(s));
        self.web_memory_rows_for_mode(q, default_mode)
    }

    #[cfg(test)]
    pub(super) fn web_memory_rows_for_mode(&self, q: &str, mode_hint: Option<&str>) -> Vec<(String, String, Vec<Setting>)> {
        self.memory_page_rows_for_mode(q.trim(), mode_hint).iter().filter(|r| r.2[0].in_sets).cloned().collect()
    }

    fn web_memory_rows_for_cols(&self, q: &str, mode_hint: Option<&str>, cols: &[Col]) -> Vec<(String, String, Vec<Setting>)> {
        self.memory_page_rows_for_cols(q.trim(), mode_hint, cols).iter().filter(|r| r.2[0].in_sets).cloned().collect()
    }

    /// The Memories page as the window's (`memories_view`): mode-dial memories, other shooting-mode memory banks,
    /// slot summary strip, category filter tabs, and click-to-edit per cell.
    /// When optional parameters (`bank`, `selected`, `tab_filter`) are omitted, defaults preserve dial memories + `all`.
    pub(super) fn web_memories(&self, query: WebMemoriesQuery<'_>) -> Value {
        let WebMemoriesQuery { q, all, only_diff, diff_filter, bank, selected, slots, tab_filter, tabs_filter, keep } = query;
        let cam = &self.schema.camera;
        let dial = self.dial_sets();
        let others: Vec<usize> = (1..self.n_sections())
            .filter(|s| self.doc_has_section(*s) && !dial.contains(s))
            .collect();
        let banks_list = self.memory_bank_list();
        let dial_hint = cam.text.memory_dial_hint.clone().filter(|t| !t.is_empty());
        let register_menu = cam.text.memory_register_menu.clone().filter(|t| !t.is_empty());
        let df = diff_filter.unwrap_or_else(|| {
            match only_diff {
                Some(true) => DiffFilter::Diffs,
                Some(false) => DiffFilter::All,
                None => self.memories_diff_filter(),
            }
        });
        let only_diff = df == DiffFilter::Diffs;
        let editable = self.editable();
        let named = |list: &[usize]| list.iter().map(|&m| json!([m, cam.target_name(m)])).collect::<Vec<_>>();

        let mut active_bank = "dial".to_string();
        let mut all_flag = false;
        let mut shown: Vec<usize> = Vec::new();
        let mut summary_baselines: Vec<usize> = Vec::new();
        let mut mode_hint: Option<&str> = None;

        if let Some(ref req_slots) = slots {
            let req_mems: Vec<usize> = req_slots
                .iter()
                .copied()
                .filter(|&s| s >= 1 && s < self.n_sections() && self.doc_has_section(s))
                .collect();
            if !req_mems.is_empty() {
                let single_hit = banks_list.iter().find(|b| req_mems.iter().all(|s| b.1.contains(s)));
                if let Some(b) = single_hit {
                    active_bank = if b.2 { "dial".to_string() } else { format!("mode:{}", b.0) };
                    shown = b.1.clone();
                    summary_baselines = vec![0; shown.len()];
                    mode_hint = Some(b.0.as_str());
                    all_flag = false;
                } else {
                    all_flag = true;
                    shown = banks_list.iter().flat_map(|b| b.1.iter().copied()).collect();
                    let lead = if req_slots.contains(&0) { 0 } else { req_mems[0] };
                    summary_baselines = vec![lead; shown.len()];
                    mode_hint = None;
                }
            }
        }
        if shown.is_empty() && bank.is_some() {
            if let Some(m_name) = bank.and_then(|b| b.strip_prefix("mode:")) {
                if let Some(b) = banks_list.iter().find(|b| b.0 == m_name) {
                    active_bank = format!("mode:{}", b.0);
                    shown = b.1.clone();
                    summary_baselines = vec![0; shown.len()];
                    mode_hint = Some(b.0.as_str());
                }
            }
        }
        if shown.is_empty() {
            all_flag = all.unwrap_or(self.prefs.all_memory_cols) && !others.is_empty();
            shown = dial.iter().chain(others.iter().filter(|_| all_flag)).copied().collect();
            summary_baselines = vec![0; shown.len()];
            mode_hint = shown.first().and_then(|&s| cam.memory_mode(s));
        }

        let bank_choices: Vec<Value> = banks_list.iter().map(|(m, secs, is_dial)| {
            let id = if *is_dial { "dial".to_string() } else { format!("mode:{m}") };
            let lbl = self.schema.camera.bank_range_label(m, secs);
            let menu_name = self.schema.camera.menu_of_mode(m).map(|md| md.name.as_str());
            let slot_labels: Vec<Value> = secs.iter().map(|&s| json!([s, cam.slot_in_mode_label(m, s), cam.target_name(s)])).collect();
            json!({ "id": id, "mode": m, "menu": menu_name, "label": lbl, "active": active_bank == id, "is_dial": is_dial, "sections": secs, "slot_labels": slot_labels })
        }).collect();

        let eff_mode_hint = (!all_flag).then_some(mode_hint).flatten();
        let all_bank_cols: Vec<usize> = std::iter::once(0).chain(shown.iter().copied()).collect();
        let active_cols: Vec<usize> = if let Some(ref req_slots) = slots {
            if req_slots.is_empty() {
                Vec::new()
            } else {
                all_bank_cols.iter().copied().filter(|s| req_slots.contains(s)).collect()
            }
        } else if let Some(sel) = selected.filter(|s| shown.contains(s)) {
            vec![0, sel]
        } else {
            all_bank_cols.clone()
        };
        let full_bank_cols: Vec<Col> = all_bank_cols.iter().map(|&sec| self.memory_col(sec, eff_mode_hint)).collect();
        let active_pair_cols: Vec<Col> = active_cols.iter().map(|&sec| self.memory_col(sec, eff_mode_hint)).collect();
        let kept_bank = self.web_memory_rows_for_cols(q, eff_mode_hint, &full_bank_cols);
        let kept = self.web_memory_rows_for_cols(q, eff_mode_hint, &active_pair_cols);
        let mut tabs: Vec<(String, usize)> = Vec::new();
        for (tab, _, _) in &kept {
            match tabs.iter_mut().find(|(t, _)| t == tab) {
                Some((_, c)) => *c += 1,
                None => tabs.push((tab.clone(), 1)),
            }
        }
        let active_tabs: Option<Vec<String>> = if let Some(req_tabs) = tabs_filter {
            if req_tabs.is_empty() {
                Some(Vec::new())
            } else {
                let valid: Vec<String> = tabs
                    .iter()
                    .map(|(t, _)| t.clone())
                    .filter(|t| req_tabs.iter().any(|rt| rt == t))
                    .collect();
                if valid.is_empty() || valid.len() == tabs.len() {
                    None
                } else {
                    Some(valid)
                }
            }
        } else {
            tab_filter
                .filter(|t| tabs.iter().any(|(x, _)| x == t))
                .map(|t| vec![t.to_string()])
        };
        let active_tab = active_tabs.as_ref().and_then(|v| (v.len() == 1).then(|| v[0].as_str()));
        let tab_json: Vec<Value> = tabs.iter().map(|(t, c)| json!({ "name": t, "count": c, "color": css_color(tab_color(cam, t)) })).collect();

        fn item_json(it: crate::pages::memories::MemorySummaryItem) -> Value {
            json!({ "caption": it.caption, "text": it.text, "differs": it.differs, "edited": it.edited })
        }
        fn summary_json(card: crate::pages::memories::MemorySummaryCard) -> Value {
            json!({
                "section": card.section,
                "name": card.name,
                "short": card.short,
                "empty": card.empty,
                "diff_count": card.diff_count,
                "edited_count": card.edited_count,
                "shoot_mode": card.shoot_mode.map(item_json),
                "exposure": card.exposure.into_iter().map(item_json).collect::<Vec<_>>(),
                "hud": card.hud.into_iter().map(item_json).collect::<Vec<_>>(),
            })
        }
        let card_secs: Vec<usize> = if all_flag && slots.is_some() {
            shown.iter().copied().filter(|s| active_cols.contains(s)).collect()
        } else {
            shown.clone()
        };
        let card_bases: Vec<usize> = if all_flag && slots.is_some() {
            let lead = if active_cols.contains(&0) { 0 } else { active_cols.first().copied().unwrap_or(0) };
            vec![lead; card_secs.len()]
        } else {
            summary_baselines.clone()
        };
        let summary_cards: Vec<Value> = self.memory_summary_cards(&card_secs, &card_bases, eff_mode_hint, &kept_bank)
            .into_iter().map(summary_json).collect();
        let active_mems: Vec<usize> = active_cols.iter().copied().filter(|&s| s > 0).collect();
        let selected_sec = selected
            .filter(|s| shown.contains(s))
            .or_else(|| (active_mems.len() == 1 && active_cols.contains(&0)).then(|| active_mems[0]));
        let base_sec = active_cols.first().copied().unwrap_or(0);
        let live_summary = self.memory_summary_cards(&[0], &[0], eff_mode_hint, &kept_bank).into_iter().next().map(summary_json);

        let buttons = self.web_whole_sets(!q.trim().is_empty());
        let base_col = self.memory_col(base_sec, eff_mode_hint);
        let live_menu = eff_mode_hint.and_then(|m| self.schema.camera.menu_of_mode(m)).map(|m| m.name.as_str());
        let any_mode = self.any_mode_col(&active_pair_cols);
        let eff_menu = (!any_mode).then_some(live_menu).flatten();
        let format_mem_cell = |cols_ref: &[Col], c: Col, cell_s: &Setting, v: Option<i64>, st: bool, frac: Option<&(Setting, Setting, String)>| -> String {
            if !st {
                return "—".to_string();
            }
            if let Some((n, d, _)) = frac {
                let nr = self.col_record(cols_ref, c, n);
                let dr = self.col_record(cols_ref, c, d);
                Self::format_fraction(self.col_value(c, nr), self.col_value(c, dr))
            } else if cell_s.text.is_some() {
                self.col_text(c, cell_s).unwrap_or_default()
            } else {
                Self::describe(cell_s, v)
            }
        };
        let mut groups: Vec<Value> = Vec::new();
        for (tab, group, linked) in &kept {
            if active_tabs.as_ref().is_some_and(|v| !v.iter().any(|f| f == tab)) {
                continue;
            }
            let s = &linked[0];
            let kept_row = keep == Some(s.key.as_str());
            let info = self.row_info(&active_pair_cols, None, s);
            let edited_row = df == DiffFilter::Diffs && info.edited.iter().any(|&e| e);
            if df != DiffFilter::All && active_pair_cols.len() >= 2 && !kept_row && !edited_row && !df.keeps(info.differs) {
                continue;
            }
            let frac = self.combined_fraction(s);
            let build_sec_cell = |sec: usize, include_takes: bool| -> Value {
                let (cols_ref, c, v, stored, is_ed, raw_diff) = if let Some(ci) = active_cols.iter().position(|&x| x == sec) {
                    (
                        active_pair_cols.as_slice(),
                        active_pair_cols[ci],
                        info.vals[ci],
                        info.stored[ci],
                        info.edited[ci],
                        info.differs_at(ci),
                    )
                } else {
                    let c_other = self.memory_col(sec, eff_mode_hint);
                    let pair_info = self.row_info(&[base_col, c_other], None, s);
                    (
                        full_bank_cols.as_slice(),
                        c_other,
                        pair_info.vals[1],
                        pair_info.stored[1],
                        pair_info.edited[1],
                        pair_info.differs_at(1),
                    )
                };
                let cell_s = self.col_record(cols_ref, c, s);
                let cell_linked: Vec<Setting> = if self.any_mode_col(cols_ref) {
                    linked.iter().map(|l| self.col_record(cols_ref, c, l).clone()).collect()
                } else {
                    linked.clone()
                };
                let eff_m = (!self.any_mode_col(cols_ref)).then_some(live_menu).flatten();
                let inactive_why = if stored && !is_ed {
                    self.cell_inactive_why(cols_ref, c, cell_s, eff_m)
                } else {
                    None
                };
                let txt = format_mem_cell(cols_ref, c, cell_s, v, stored, frac.as_ref());
                let differs = raw_diff && inactive_why.is_none();
                let mut cell = json!({
                    "section": sec,
                    "key": cell_s.key,
                    "text": txt,
                    "value": v,
                    "stored": stored,
                    "differs": differs,
                    "edited": is_ed,
                    "editable": editable && self.cell_editable(c, &cell_linked),
                    "why": self.unnamed_why(cell_s, v),
                    "copies": self.copy_note_bound_for(c.src, cell_s, c.section, &Bind::Menu).map(|(w, _)| w),
                });
                if include_takes {
                    let (into_base, from_base) = self.arrows_between_cols(cols_ref, base_col, c, s);
                    cell["takes"] = json!([into_base, from_base]);
                    cell["into_live"] = json!(Self::arrow_words(&cam.target_name(sec), &cam.target_name(base_sec)));
                    cell["from_live"] = json!(Self::arrow_words(&cam.target_name(base_sec), &cam.target_name(sec)));
                }
                if let Some(ref iw) = inactive_why {
                    cell["inactive"] = json!(true);
                    cell["inactive_why"] = json!(iw);
                }
                if is_ed { cell["was"] = json!(self.col_was(c, cell_s)); }
                if txt.chars().count() > 30 { cell["text_full"] = json!(txt); }
                let _ = eff_menu;
                cell
            };
            let live_obj = build_sec_cell(0, false);
            let cells: Vec<Value> = shown.iter().map(|&m| build_sec_cell(m, true)).collect();
            let arrows: Vec<Value> = active_pair_cols.windows(2).map(|w| {
                let (into_l, into_r) = self.arrows_between_cols(&active_pair_cols, w[0], w[1], s);
                json!([into_l, into_r])
            }).collect();

            let row = json!({
                "key": s.key,
                "name": self.compare_title_in(&active_pair_cols, &(tab.clone(), group.clone(), linked.clone())),
                "in_sets": s.in_sets,
                "record_id": self.shows_record_ids().then(|| s.record_id_hex()),
                "live": live_obj,
                "cells": cells,
                "arrows": arrows,
            });
            let same = groups.last().is_some_and(|g| g["tab"] == tab.as_str() && g["group"] == group.as_str());
            if !same {
                groups.push(json!({ "tab": tab, "group": group, "color": css_color(tab_color(cam, tab)), "rows": [] }));
            }
            if let Some(rows) = groups.last_mut().and_then(|g| g["rows"].as_array_mut()) {
                rows.push(row);
            }
        }
        let mut out = json!({
            "title": self.memories_title(),
            "intro": self.memories_lead(),
            "dial": named(&dial),
            "others": named(&others),
            "all": all_flag,
            "cols": named(&shown),
            "editable": editable,
            "only_diff": only_diff,
            "diff_filter": match df {
                DiffFilter::All => "all",
                DiffFilter::Diffs => "diffs",
                DiffFilter::Same => "same",
            },
            "hints": { "recall": dial_hint, "register": register_menu },
            "buttons": buttons,
            "groups": groups,
        });
        out["mode"] = json!("bank");
        out["bank"] = json!(active_bank);
        out["banks"] = json!(bank_choices);
        out["tabs"] = json!(tab_json);
        out["total_rows"] = json!(kept.len());
        out["tab"] = json!(active_tab);
        out["tabs_active"] = json!(active_tabs);
        out["selected"] = json!(selected_sec);
        out["active_cols"] = json!(active_cols);
        out["base_section"] = json!(base_sec);
        out["live_menu"] = json!(live_menu);
        out["live_only_label"] = json!(cam.short_name(0));
        out["live_summary"] = live_summary.unwrap_or(Value::Null);
        out["summary"] = json!(summary_cards);
        out["card_preset_targets"] = match (cam.card_presets(), self.doc.as_ref().filter(|d| !d.is_standalone_preset())) {
            (Some(cp), Some(d)) => {
                let vsys = d.edited.video_system().map(|(b, _)| b);
                let total = cam.total_card_preset_slots();
                json!((1..=total).filter_map(|i| {
                    let slot = u8::try_from(i).ok()?;
                    let si = cam.card_preset_section(slot)?;
                    Some(json!({
                        "slot": slot,
                        "section": si,
                        "mode": cam.memory_mode(si),
                        "name": cam.target_name(si),
                        "file": cp.file_name(slot, vsys),
                    }))
                }).collect::<Vec<_>>())
            }
            _ => Value::Null,
        };
        out
    }

    /// The Whole sets buttons of Compare and the Memories page, in the window's words (`recall_words`,
    /// `register_words`): each dial memory's section, buttons and hovers; `narrowed`: a search or a tab narrows the
    /// rows shown, which the hovers say does not narrow the copy.
    pub(super) fn web_whole_sets(&self, narrowed: bool) -> Vec<Value> {
        if !self.doc_has_section(0) {
            return Vec::new();
        }
        let every = self.whole_set_note(narrowed);
        let max_s = self.n_sections();
        (1..max_s).filter(|&m| self.doc_has_section(m)).map(|m| {
            let (recall, recall_tip, _) = self.recall_words(m, &every, "");
            let (register, register_tip, _) = self.register_words(m, &every, "");
            let empty = self.col_is_unedited_empty(Col::a(m));
            json!({
                "section": m, "recall": recall, "recall_tip": recall_tip,
                "register": register, "register_tip": register_tip, "empty": empty,
            })
        }).collect()
    }

    /// Recall a dial memory into the live settings, or register the live settings into it, as the
    /// window's buttons do: every setting the memories keep, whatever the page's search and tab show
    /// (`memory_rows`), through `copy_row` and `apply`, so it is one step to undo and shows in All
    /// edits. Only a request that says `shown: true` copies just the rows its search `q` and `tab` leave, or, from
    /// Compare, the rows its entry of the Menu (`entry`) shows in the camera's menu the request names (`compare_rows`;
    /// `web_answer` refuses one that names none where the definition lists menus), never a menu of the editor's own.
    pub(super) fn web_recall(&mut self, recall: bool, body: &Value, from: &str) -> WebReply {
        if !self.editable() {
            return WebReply::error(409, &self.view_only_why(true));
        }
        let allow_any = body["slot_any"].as_bool() == Some(true) && body["shown"].as_bool() != Some(true);
        let Some(m) = body["memory"]
            .as_u64()
            .map(|m| m as usize)
            .filter(|&m| m >= 1 && m < self.n_sections() && self.doc_has_section(m) && (allow_any || self.dial_sets().contains(&m)))
        else {
            return WebReply::error(400, "Not one of the camera's memories.");
        };
        if recall && self.col_is_unedited_empty(Col::a(m)) {
            return WebReply::error(409, &self.empty_memory_slot_tip());
        }
        let (live, memory) = (Col::a(0), Col::a(m));
        let (src, dst) = if recall { (memory, live) } else { (live, memory) };
        let q = body["q"].as_str().unwrap_or("").trim();
        // the rows the page's Compare shows: its entry of the Menu (All settings where it names none) in its menu
        let rows = if body["shown"].as_bool() == Some(true) {
            let menu = self.web_menu(body, body["target"].as_u64().unwrap_or(0) as usize);
            let cols = self.web_cols(body).unwrap_or_else(|_| vec![live, memory]);
            self.compare_rows_in(menu.as_deref(), &Self::web_entry(body), q, &cols).iter().filter(|r| r.2[0].in_sets).cloned().collect()
        } else {
            self.memory_rows()
        };
        self.copy_txn.rows_set.take();
        self.copying_over(rows.iter());
        let mut actions: Vec<Action> = rows.iter().flat_map(|r| self.copy_row(&r.2, src, dst)).collect();
        if body["shown"].as_bool() != Some(true) {
            actions.extend(self.copy_memory_shoot_mode_actions(src.section, dst.section, None));
        }
        let n = actions.len();
        self.pin_families(Some(src.section), dst.section, &mut actions);
        let left = self.copy_txn.copy_skipped.get();
        // a switch that keeps copies apart, changed by the copy without its family: the window's question first
        match self.web_untick_apply(actions, body) {
            Ok(()) => {}
            Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
            Err(Err(why)) => return WebReply::error(409, &why),
        }
        let from = format!(" {from}");
        let (_, _, said) = if recall { self.recall_words(m, "", &from) } else { self.register_words(m, "", &from) };
        let empty_note = (!recall).then(|| self.empty_dest_reminder(Col::a(m))).flatten();
        let mut msg = self.left_alone(left);
        if let Some(ref rem) = empty_note {
            msg = if msg.is_empty() { rem.clone() } else { format!("{msg} {rem}") };
        }
        self.status = self.with_moved(self.with_left(&said, left));
        if let Some(ref rem) = empty_note {
            self.status.push(' ');
            self.status.push_str(rem);
        }
        WebReply::json(json!({ "ok": true, "n": n, "left": left.total(), "message": msg }))
    }

    /// One row's arrow on the Memories page: a memory's value into the live settings (⬅) or the live
    /// value into the memory (➡), every record of the setting, through `copy_row` and `apply`.
    pub(super) fn web_memory_copy(&mut self, body: &Value, from: &str) -> WebReply {
        let section = |k: &str| body[k].as_u64().map_or(usize::MAX, |v| v as usize);
        let (a, b) = (section("from"), section("to"));
        let memory = |s: usize| s >= 1 && s < self.n_sections() && self.doc_has_section(s);
        let pair_allowed = body["pair"].as_bool() == Some(true) && a != b && memory(a) && memory(b);
        if !(pair_allowed || a == 0 && memory(b) || b == 0 && memory(a)) {
            return WebReply::error(400, "A value goes between the live settings and one memory.");
        }
        let key = body["key"].as_str().unwrap_or("");
        let live_mode_idx = body["mode"].as_str().and_then(|m| self.mode_index(m));
        let col_of = |sec: usize| if sec == 0 { Col::with_mode(Src::A, 0, live_mode_idx) } else { Col::a(sec) };
        let (from_col, to_col) = (col_of(a), col_of(b));
        let found = self.compare_all_rows_unfiltered(&[from_col, to_col])
            .iter()
            .filter(|r| r.2[0].in_sets)
            .find(|r| r.2.iter().any(|s| s.key == key))
            .cloned()
            .or_else(|| self.memory_rows().into_iter().find(|r| r.2.iter().any(|s| s.key == key)));
        let Some((_, _, linked)) = found else {
            return WebReply::error(404, "No such setting in the memories.");
        };
        if !self.editable() {
            return WebReply::error(409, &self.view_only_why(true));
        }
        self.copy_txn.rows_set.take();
        let actions = self.copy_row(&linked, from_col, to_col);
        let n = actions.len();
        let left = self.copy_txn.copy_skipped.get();
        // one row is an edit of it: a switch that keeps copies apart, changed by it, asks first as the window does
        match self.web_untick_apply(actions, body) {
            Ok(()) => {}
            Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
            Err(Err(why)) => return WebReply::error(409, &why),
        }
        let cam = &self.schema.camera;
        let said = format!("{}: the value from {} put into {} {from}", linked[0].name, cam.target_name(a), cam.target_name(b));
        self.status = self.with_moved(self.with_left(&said, left));
        WebReply::json(json!({ "ok": true, "n": n, "left": left.total(), "message": self.left_alone(left) }))
    }
}

use super::*;
use serde_json::{json, Value};

/// Query and view parameters for `App::web_memories`.
#[derive(Default)]
pub(super) struct WebMemoriesQuery<'a> {
    pub(super) q: &'a str,
    pub(super) all: Option<bool>,
    pub(super) only_diff: Option<bool>,
    pub(super) bank: Option<&'a str>,
    pub(super) selected: Option<usize>,
    pub(super) tab_filter: Option<&'a str>,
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

    pub(super) fn web_memory_rows_for_mode(&self, q: &str, mode_hint: Option<&str>) -> Vec<(String, String, Vec<Setting>)> {
        self.memory_page_rows_for_mode(q.trim(), mode_hint).iter().filter(|r| r.2[0].in_sets).cloned().collect()
    }

    /// The Memories page as the window's (`memories_view`): mode-dial memories, other shooting-mode memory banks,
    /// slot summary strip, category filter tabs, and click-to-edit per cell.
    /// When optional parameters (`bank`, `selected`, `tab_filter`) are omitted, defaults preserve dial memories + `all`.
    pub(super) fn web_memories(&self, query: WebMemoriesQuery<'_>) -> Value {
        let WebMemoriesQuery { q, all, only_diff, bank, selected, tab_filter, keep } = query;
        let cam = &self.schema.camera;
        let dial = self.dial_sets();
        let others: Vec<usize> = (1..self.n_sections()).filter(|s| !dial.contains(s)).collect();
        let banks_list = self.memory_bank_list();
        let dial_hint = cam.text.memory_dial_hint.clone().filter(|t| !t.is_empty());
        let register_menu = cam.text.memory_register_menu.clone().filter(|t| !t.is_empty());
        let only_diff = only_diff.unwrap_or(self.prefs.memories_only_diff);
        let editable = self.editable();
        let named = |list: &[usize]| list.iter().map(|&m| json!([m, cam.target_name(m)])).collect::<Vec<_>>();

        let mut active_bank = "dial".to_string();
        let mut all_flag = false;
        let mut shown: Vec<usize> = Vec::new();
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        let mut summary_baselines: Vec<usize> = Vec::new();
        let mut mode_hint: Option<&str> = None;

        if let Some(m_name) = bank.and_then(|b| b.strip_prefix("mode:")) {
            if let Some(b) = banks_list.iter().find(|b| b.0 == m_name) {
                active_bank = format!("mode:{}", b.0);
                shown = b.1.clone();
                summary_baselines = vec![0; shown.len()];
                pairs = shown.iter().map(|&m| (0, m)).collect();
                mode_hint = Some(b.0.as_str());
            }
        }
        if shown.is_empty() {
            all_flag = all.unwrap_or(self.prefs.all_memory_cols) && !others.is_empty();
            shown = dial.iter().chain(others.iter().filter(|_| all_flag)).copied().collect();
            summary_baselines = vec![0; shown.len()];
            pairs = shown.iter().map(|&m| (0, m)).collect();
            mode_hint = shown.first().and_then(|&s| cam.memory_mode(s));
        }

        let bank_choices: Vec<Value> = banks_list.iter().map(|(m, secs, is_dial)| {
            let id = if *is_dial { "dial".to_string() } else { format!("mode:{m}") };
            let lbl = self.schema.camera.bank_range_label(m, secs);
            let menu_name = self.schema.camera.menu_of_mode(m).map(|md| md.name.as_str());
            json!({ "id": id, "mode": m, "menu": menu_name, "label": lbl, "active": active_bank == id, "is_dial": is_dial, "sections": secs })
        }).collect();

        let kept = self.web_memory_rows_for_mode(q, (!all_flag).then_some(mode_hint).flatten());
        let mut tabs: Vec<(String, usize)> = Vec::new();
        for (tab, _, _) in &kept {
            match tabs.iter_mut().find(|(t, _)| t == tab) {
                Some((_, c)) => *c += 1,
                None => tabs.push((tab.clone(), 1)),
            }
        }
        let active_tab = tab_filter.filter(|t| tabs.iter().any(|(x, _)| x == t));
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
        let summary_cards: Vec<Value> = self.memory_summary_cards(&shown, &summary_baselines, mode_hint, &kept)
            .into_iter().map(summary_json).collect();
        let selected_sec = selected.filter(|s| shown.contains(s)).or_else(|| shown.first().copied());
        let live_summary = self.memory_summary_cards(&[0], &[0], mode_hint, &kept).into_iter().next().map(summary_json);
        let diff_pairs: Vec<(usize, usize)> = selected_sec.filter(|_| selected.is_some()).map(|s| vec![(0, s)]).unwrap_or(pairs);

        let buttons = self.web_whole_sets(!q.trim().is_empty());
        let live = Col::a(0);

        let bank_pair_cols: Vec<Col> = std::iter::once(0).chain(shown.iter().copied()).map(Col::a).collect();
        let eff_menu = mode_hint.and_then(|m| self.schema.camera.menu_of_mode(m)).map(|m| m.name.as_str());
        let mut groups: Vec<Value> = Vec::new();
        for (tab, group, linked) in &kept {
            if active_tab.is_some_and(|f| f != tab.as_str()) {
                continue;
            }
            let s = &linked[0];
            let kept_row = keep == Some(s.key.as_str());
            let edited_row = self.mem_col_edited(live, s) || shown.iter().any(|&m| self.mem_col_edited(Col::a(m), s));
            let cell_inactive: Vec<Option<String>> = shown.iter().map(|&m| {
                let c = Col::a(m);
                if self.mem_cell_stored(c, s) && !self.mem_col_edited(c, s) {
                    self.cell_inactive_why(&bank_pair_cols, c, s, eff_menu)
                } else {
                    None
                }
            }).collect();
            let any_diff = diff_pairs.iter().any(|&(l, r_sec)| {
                let r_inact = shown.iter().position(|&m| m == r_sec).and_then(|i| cell_inactive[i].as_ref()).is_some();
                !r_inact && self.mem_cols_differ(l, r_sec, s)
            });
            if only_diff && !kept_row && !edited_row && !any_diff {
                continue;
            }
            let lv = self.col_value(live, s);
            let live_edited = self.mem_col_edited(live, s);
            let live_text = if self.mem_cell_stored(live, s) { self.memory_cell_text(live, s) } else { "—".to_string() };
            let live_stored = self.mem_cell_stored(live, s);
            let live_inactive = if live_stored && !live_edited {
                self.cell_inactive_why(&bank_pair_cols, live, s, eff_menu)
            } else {
                None
            };
            let mut live_obj = json!({
                "section": 0,
                "text": live_text,
                "value": lv,
                "stored": live_stored,
                "edited": live_edited,
                "editable": editable && self.cell_editable(live, linked),
                "why": self.unnamed_why(s, lv),
                "copies": self.copy_note(s, 0).map(|(w, _)| w),
            });
            if let Some(ref iw) = live_inactive {
                live_obj["inactive"] = json!(true);
                live_obj["inactive_why"] = json!(iw);
            }
            if live_edited { live_obj["was"] = json!(self.col_was(live, s)); }
            if live_text.chars().count() > 30 { live_obj["text_full"] = json!(live_text); }

            let cells: Vec<Value> = shown.iter().enumerate().map(|(idx, &m)| {
                let c = Col::a(m);
                let v = self.col_value(c, s);
                let stored = self.mem_cell_stored(c, s);
                let is_ed = self.mem_col_edited(c, s);
                let inactive_why = cell_inactive[idx].as_deref();
                let txt = if stored { self.memory_cell_text(c, s) } else { "—".to_string() };
                let differs = inactive_why.is_none() && self.memory_differs(c, s);
                let (into_live, from_live) = self.arrows_between(live, c, s);
                let mut cell = json!({
                    "section": m, "text": txt, "value": v, "stored": stored, "differs": differs, "edited": is_ed,
                    "editable": editable && self.cell_editable(c, linked),
                    "why": self.unnamed_why(s, v),
                    "copies": self.copy_note(s, m).map(|(w, _)| w),
                    "takes": [into_live, from_live],
                    "into_live": Self::arrow_words(&cam.target_name(m), &cam.target_name(0)),
                    "from_live": Self::arrow_words(&cam.target_name(0), &cam.target_name(m)),
                });
                if let Some(iw) = inactive_why {
                    cell["inactive"] = json!(true);
                    cell["inactive_why"] = json!(iw);
                }
                if is_ed { cell["was"] = json!(self.col_was(c, s)); }
                if txt.chars().count() > 30 { cell["text_full"] = json!(txt); }
                cell
            }).collect();

            let row = json!({
                "key": s.key,
                "name": self.flat_setting_title(group, s),
                "in_sets": s.in_sets,
                "record_id": self.shows_record_ids().then(|| s.record_id_hex()),
                "live": live_obj,
                "cells": cells,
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
        out["selected"] = json!(selected_sec);
        out["live_summary"] = live_summary.unwrap_or(Value::Null);
        out["summary"] = json!(summary_cards);
        out
    }

    /// The Whole sets buttons of Compare and the Memories page, in the window's words (`recall_words`,
    /// `register_words`): each dial memory's section, buttons and hovers; `narrowed`: a search or a tab narrows the
    /// rows shown, which the hovers say does not narrow the copy.
    pub(super) fn web_whole_sets(&self, narrowed: bool) -> Vec<Value> {
        let every = self.whole_set_note(narrowed);
        let max_s = self.n_sections();
        (1..max_s).map(|m| {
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
        let Some(m) = body["memory"].as_u64().map(|m| m as usize).filter(|&m| m >= 1 && m < self.n_sections() && (allow_any || self.dial_sets().contains(&m))) else {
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
        let memory = |s: usize| s >= 1 && s < self.n_sections();
        let pair_allowed = body["pair"].as_bool() == Some(true) && a != b && memory(a) && memory(b);
        if !(pair_allowed || a == 0 && memory(b) || b == 0 && memory(a)) {
            return WebReply::error(400, "A value goes between the live settings and one memory.");
        }
        let key = body["key"].as_str().unwrap_or("");
        let Some((_, _, linked)) = self.web_memory_rows_for_mode("", None).into_iter().find(|r| r.2.iter().any(|s| s.key == key)) else {
            return WebReply::error(404, "No such setting in the memories.");
        };
        if !self.editable() {
            return WebReply::error(409, &self.view_only_why(true));
        }
        self.copy_txn.rows_set.take();
        let actions = self.copy_row(&linked, Col::a(a), Col::a(b));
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

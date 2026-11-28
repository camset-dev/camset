use super::*;
use serde_json::{json, Value};

impl App {
    /// The settings the memory sets keep, as the window's Memories page lists them (`matrix_rows`,
    /// the rows whose setting is in the sets), for a search `q` of the page's own (empty: all).
    pub(super) fn web_memory_rows(&self, q: &str) -> Vec<(String, String, Vec<Setting>)> {
        self.matrix_rows_for(q.trim(), None).into_iter().filter(|r| r.2[0].in_sets).collect()
    }

    /// The Memories page as the window's (`memories_view`): mode-dial memories, other shooting-mode memory banks,
    /// side-by-side mode comparison, slot summary strip, category filter tabs, and click-to-edit per cell.
    /// When optional parameters (`bank`, `slot`, `selected`, `tab_filter`) are omitted, defaults preserve dial memories + `all`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn web_memories(&self, q: &str, all: Option<bool>, only_diff: Option<bool>, bank: Option<&str>, slot: Option<usize>, selected: Option<usize>, tab_filter: Option<&str>, keep: Option<&str>) -> Value {
        let cam = &self.schema.camera;
        let dial = self.dial_sets();
        let others: Vec<usize> = (1..self.n_sections()).filter(|s| !dial.contains(s)).collect();
        let banks_list = self.memory_bank_list();
        let dial_hint = cam.text.memory_dial_hint.clone().filter(|t| !t.is_empty());
        let register_menu = cam.text.memory_register_menu.clone().filter(|t| !t.is_empty());
        let only_diff = only_diff.unwrap_or(self.prefs.memories_only_diff);
        let editable = self.editable();
        let named = |list: &[usize]| list.iter().map(|&m| json!([m, cam.target_name(m)])).collect::<Vec<_>>();

        let mut is_compare = false;
        let mut active_bank = "dial".to_string();
        let mut all_flag = false;
        let mut shown: Vec<usize> = Vec::new();
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        let mut summary_baselines: Vec<usize> = Vec::new();
        let mut mode_hint: Option<&str> = None;
        let mut cmp_meta: Option<Value> = None;

        if let Some(rest) = bank.and_then(|b| b.strip_prefix("compare:")).filter(|_| banks_list.len() >= 2) {
            let mut it = rest.splitn(2, ':');
            let l_want = it.next().unwrap_or("");
            let r_want = it.next().unwrap_or("");
            let left_b = banks_list.iter().find(|b| b.0 == l_want).unwrap_or(&banks_list[0]);
            let right_b = banks_list.iter().find(|b| b.0 == r_want).unwrap_or(&banks_list[1]);
            let n_pairs = left_b.1.len().min(right_b.1.len());
            let slot_idx = slot.filter(|&i| i < n_pairs);
            let idxs: Vec<usize> = match slot_idx { Some(i) => vec![i], None => (0..n_pairs).collect() };
            for i in idxs {
                let (lm, rm) = (left_b.1[i], right_b.1[i]);
                shown.push(lm);
                shown.push(rm);
                summary_baselines.push(rm);
                summary_baselines.push(lm);
                pairs.push((lm, rm));
            }
            is_compare = true;
            active_bank = format!("compare:{}:{}", left_b.0, right_b.0);
            let slots: Vec<Value> = (0..n_pairs).map(|i| json!([i, format!("Slot {}", i + 1)])).collect();
            let mode_names: Vec<&str> = banks_list.iter().map(|b| b.0.as_str()).collect();
            cmp_meta = Some(json!({ "left": left_b.0, "right": right_b.0, "modes": mode_names, "slot": slot_idx, "slots": slots }));
        } else if let Some(m_name) = bank.and_then(|b| b.strip_prefix("mode:")) {
            if let Some(b) = banks_list.iter().find(|b| b.0 == m_name) {
                active_bank = format!("mode:{}", b.0);
                shown = b.1.clone();
                summary_baselines = vec![0; shown.len()];
                pairs = shown.iter().map(|&m| (0, m)).collect();
                mode_hint = Some(b.0.as_str());
            }
        }
        if !is_compare && shown.is_empty() {
            all_flag = all.unwrap_or(self.prefs.all_memory_cols) && !others.is_empty();
            shown = dial.iter().chain(others.iter().filter(|_| all_flag)).copied().collect();
            summary_baselines = vec![0; shown.len()];
            pairs = shown.iter().map(|&m| (0, m)).collect();
            mode_hint = shown.first().and_then(|&s| cam.memory_mode(s));
        }

        let bank_choices: Vec<Value> = banks_list.iter().map(|(m, secs, is_dial)| {
            let id = if *is_dial { "dial".to_string() } else { format!("mode:{m}") };
            let lbl = match (secs.first(), secs.last()) {
                (Some(first), Some(last)) if secs.len() > 1 => {
                    let s0 = self.schema.camera.short_name(*first);
                    let s1 = self.schema.camera.short_name(*last);
                    format!("{m} ({s0}–{s1})")
                }
                _ => m.clone(),
            };
            json!({ "id": id, "mode": m, "label": lbl, "active": !is_compare && active_bank == id, "is_dial": is_dial, "sections": secs })
        }).collect();

        let kept = self.web_memory_rows(q);
        let mut tabs: Vec<(String, usize)> = Vec::new();
        for (tab, _, _) in &kept {
            match tabs.iter_mut().find(|(t, _)| t == tab) {
                Some((_, c)) => *c += 1,
                None => tabs.push((tab.clone(), 1)),
            }
        }
        let active_tab = tab_filter.filter(|t| tabs.iter().any(|(x, _)| x == t));
        let tab_json: Vec<Value> = tabs.iter().map(|(t, c)| json!({ "name": t, "count": c, "color": css_color(tab_color(cam, t)) })).collect();

        let summary_json = |card: crate::pages::memories::MemorySummaryCard| {
            json!({
                "section": card.section,
                "name": card.name,
                "short": card.short,
                "diff_count": card.diff_count,
                "edited_count": card.edited_count,
                "items": card.items.into_iter().map(|it| json!({
                    "caption": it.caption, "text": it.text, "differs": it.differs, "edited": it.edited
                })).collect::<Vec<_>>(),
            })
        };
        let summary_cards: Vec<Value> = self.memory_summary_cards(&shown, &summary_baselines, mode_hint, &kept)
            .into_iter().map(&summary_json).collect();
        let selected_sec = if !is_compare {
            selected.filter(|s| shown.contains(s)).or_else(|| shown.first().copied())
        } else {
            None
        };
        let live_summary = if !is_compare {
            self.memory_summary_cards(&[0], &[0], mode_hint, &kept).into_iter().next().map(summary_json)
        } else {
            None
        };
        let diff_pairs: Vec<(usize, usize)> = if !is_compare {
            selected_sec.filter(|_| selected.is_some()).map(|s| vec![(0, s)]).unwrap_or_else(|| pairs.clone())
        } else {
            pairs.clone()
        };

        let buttons = self.web_whole_sets(!q.trim().is_empty());
        let live = Col::a(0);

        let mut groups: Vec<Value> = Vec::new();
        for (tab, group, linked) in &kept {
            if active_tab.is_some_and(|f| f != tab.as_str()) {
                continue;
            }
            let s = &linked[0];
            let kept_row = keep == Some(s.key.as_str());
            if only_diff && !kept_row && !diff_pairs.iter().any(|&(l, r_sec)| self.mem_cols_differ(l, r_sec, s)) {
                continue;
            }
            let lv = self.col_value(live, s);
            let live_edited = self.mem_col_edited(live, s);
            let live_text = if self.mem_cell_stored(live, s) { self.memory_cell_text(live, s) } else { "—".to_string() };
            let mut live_obj = json!({
                "section": 0,
                "text": live_text,
                "value": lv,
                "stored": self.mem_cell_stored(live, s),
                "edited": live_edited,
                "editable": editable && self.cell_editable(live, linked),
                "why": self.unnamed_why(s, lv),
                "copies": self.copy_note(s, 0).map(|(w, _)| w),
            });
            if live_edited { live_obj["was"] = json!(self.col_was(live, s)); }
            if live_text.chars().count() > 30 { live_obj["text_full"] = json!(live_text); }

            let cells: Vec<Value> = shown.iter().map(|&m| {
                let c = Col::a(m);
                let v = self.col_value(c, s);
                let stored = self.mem_cell_stored(c, s);
                let is_ed = self.mem_col_edited(c, s);
                let txt = if stored { self.memory_cell_text(c, s) } else { "—".to_string() };
                let differs = if is_compare {
                    pairs.iter().any(|&(l, r_sec)| (m == l || m == r_sec) && self.mem_cols_differ(l, r_sec, s))
                } else {
                    self.memory_differs(c, s)
                };
                let mut cell = json!({
                    "section": m, "text": txt, "value": v, "stored": stored, "differs": differs, "edited": is_ed,
                    "editable": editable && self.cell_editable(c, linked),
                    "why": self.unnamed_why(s, v),
                    "copies": self.copy_note(s, m).map(|(w, _)| w),
                    "takes": [!self.locked(s, 0), !self.locked(s, m)],
                    "into_live": Self::arrow_words(&cam.target_name(m), &cam.target_name(0)),
                    "from_live": Self::arrow_words(&cam.target_name(0), &cam.target_name(m)),
                });
                if is_ed { cell["was"] = json!(self.col_was(c, s)); }
                if txt.chars().count() > 30 { cell["text_full"] = json!(txt); }
                cell
            }).collect();

            let mut row = json!({
                "key": s.key,
                "name": self.setting_title(s),
                "in_sets": s.in_sets,
                "record_id": self.shows_record_ids().then(|| s.record_id_hex()),
                "live": live_obj,
                "cells": cells,
            });
            if is_compare {
                let pair_objs: Vec<Value> = pairs.iter().enumerate().map(|(pi, &(lm, rm))| {
                    let (lc, rc) = (Col::a(lm), Col::a(rm));
                    let (into_l, into_r) = self.arrows_between(lc, rc, s);
                    json!({
                        "li": 2 * pi,
                        "ri": 2 * pi + 1,
                        "left_sec": lm,
                        "right_sec": rm,
                        "differs": self.mem_cols_differ(lm, rm, s),
                        "takes": [into_l, into_r],
                        "into_left": Self::arrow_words(&cam.target_name(rm), &cam.target_name(lm)),
                        "into_right": Self::arrow_words(&cam.target_name(lm), &cam.target_name(rm)),
                    })
                }).collect();
                row["pairs"] = json!(pair_objs);
            }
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
        out["mode"] = json!(if is_compare { "compare" } else { "bank" });
        out["bank"] = json!(active_bank);
        out["banks"] = json!(bank_choices);
        out["compare_modes"] = cmp_meta.unwrap_or(Value::Null);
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
        self.dial_sets().into_iter().map(|m| {
            let (recall, recall_tip, _) = self.recall_words(m, &every, "");
            let (register, register_tip, _) = self.register_words(m, &every, "");
            json!({ "section": m, "recall": recall, "recall_tip": recall_tip, "register": register, "register_tip": register_tip })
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
            return WebReply::error(400, "Not one of the mode dial's memories.");
        };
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
        self.rows_set.take();
        self.copying_over(rows.iter());
        let mut actions: Vec<Action> = rows.iter().flat_map(|r| self.copy_row(&r.2, src, dst)).collect();
        let n = actions.len();
        self.pin_families(Some(src.section), dst.section, &mut actions);
        let left = self.copy_skipped.get();
        // a switch that keeps copies apart, changed by the copy without its family: the window's question first
        match self.web_untick_apply(actions, body) {
            Ok(()) => {}
            Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask })),
            Err(Err(why)) => return WebReply::error(409, &why),
        }
        let from = format!(" {from}");
        let (_, _, said) = if recall { self.recall_words(m, "", &from) } else { self.register_words(m, "", &from) };
        self.status = self.with_moved(self.with_left(&said, left));
        WebReply::json(json!({ "ok": true, "n": n, "left": left.total(), "message": self.left_alone(left) }))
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
        let Some((_, _, linked)) = self.web_memory_rows("").into_iter().find(|r| r.2.iter().any(|s| s.key == key)) else {
            return WebReply::error(404, "No such setting in the memories.");
        };
        if !self.editable() {
            return WebReply::error(409, &self.view_only_why(true));
        }
        self.rows_set.take();
        let actions = self.copy_row(&linked, Col::a(a), Col::a(b));
        let n = actions.len();
        let left = self.copy_skipped.get();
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

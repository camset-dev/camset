use super::*;
use camset_editor::schema::UNMAPPED_WORDS;
use serde_json::{json, Value};

impl App {
    /// Where Compare's Open in Edit on its row of `s` lands in set `target`, Compare showing menu `menu`, as the window's
    /// (`open_in_edit_from_compare`): where that menu lists the setting's row, that row there (`open_key` where it shows
    /// another record than `s`), else where a jump to `s` lands (`web_place`).
    pub(super) fn compare_place(&self, s: &Setting, target: usize, menu: Option<&str>) -> serde_json::Map<String, Value> {
        match menu.and_then(|m| self.row_in_menu(s, target, m).map(|row| (m, row))) {
            Some((m, row)) => {
                let mut out = self.web_place(&row, target, Some(m));
                if row.key != s.key {
                    out.insert("open_key".into(), json!(row.key));
                }
                out
            }
            None => self.web_place(s, target, menu),
        }
    }

    /// Serialize `Col` for web JSON (`["a", 0]` or `["a", 0, "Still"]` when pinning a mode).
    pub(super) fn col_to_json(&self, c: Col) -> Value {
        match self.col_mode_name(c) {
            Some(m) => json!([Self::web_src(c.src), c.section, m]),
            None => json!([Self::web_src(c.src), c.section]),
        }
    }

    /// A compare column as the page names it, `["a" | "b" | "base", section]` or `["a" | "b" | "base", section, mode]`:
    /// None unless that file is open, `section` exists in the file, and optional `mode` exists in `menus`.
    pub(super) fn col_from_json(&self, v: &Value) -> Option<Col> {
        let src = match v.get(0)?.as_str()? {
            "a" => Src::A,
            "b" => Src::B,
            "base" => Src::Base,
            _ => return None,
        };
        let section = usize::try_from(v.get(1)?.as_u64()?).ok()?;
        let mode = match v.get(2) {
            None | Some(Value::Null) => None,
            Some(mv) => {
                let name = mv.as_str()?;
                Some(self.mode_index(name)?)
            }
        };
        (self.set_for(src).is_some() && section < self.n_sections_for(src)).then_some(Col::with_mode(src, section, mode))
    }

    /// A column's file as the page names it.
    pub(super) fn web_src(src: Src) -> &'static str {
        match src {
            Src::A => "a",
            Src::B => "b",
            Src::Base => "base",
        }
    }

    pub(super) const MAX_WEB_COLS: usize = 64;
    pub(super) const MAX_WEB_MODES: usize = 64;
    pub(super) const MAX_WEB_KEYS: usize = 4096;

    /// The columns the page asks for (`cols`: `[file, set]` or `[file, set, mode]` each, the first the baseline),
    /// each checked as `col_from_json` checks it; with none named, the window's own columns, less those
    /// whose file is not open or whose set is absent (`prune_cols`). The page keeps its own
    /// columns, so it never moves the window's.
    pub(super) fn web_cols(&self, body: &Value) -> Result<Vec<Col>, WebReply> {
        match body.get("cols") {
            None | Some(Value::Null) => {
                Ok(self.cols.iter().copied().filter(|c| self.set_for(c.src).is_some() && c.section < self.n_sections_for(c.src)).collect())
            }
            Some(Value::Array(list)) => {
                if list.len() > Self::MAX_WEB_COLS {
                    return Err(WebReply::error(400, "Too many columns requested at once."));
                }
                let mut out = Vec::with_capacity(list.len());
                for v in list {
                    let c = self.col_from_json(v).ok_or_else(|| WebReply::error(400, "A column names a file that is not open, or a set this file does not show."))?;
                    if !out.contains(&c) {
                        out.push(c);
                    }
                }
                Ok(out)
            }
            Some(_) => Err(WebReply::error(400, "The columns are a list of [file, set].")),
        }
    }

    /// The files of the compare as its bar shows them: A, B and the base, each with its name and
    /// firmware badge (plus model, save date, editability, change count and write status for A and B); null when not open.
    pub(super) fn web_compare_files(&mut self) -> Value {
        let issues_a = self.issue_count_for(Src::A);
        let issues_b = self.issue_count_for(Src::B);
        let side = |src: Src, doc: Option<&Doc>| doc.map(|d| {
            let editable = self.doc_editable(d);
            let changes = d.changes().len();
            let view_only = (!editable).then(|| {
                if src == Src::A {
                    self.view_only_why(true)
                } else {
                    format!("View only: {}", self.view_only_cause_for(src, true))
                }
            });
            let (source, camera_name) = match &d.source {
                Source::Camera { camera_name, .. } => ("camera", camera_name.as_str()),
                Source::Sample => ("sample", ""),
                Source::Disk => ("disk", ""),
            };
            json!({
                "name": d.path.file_name().unwrap_or_default().to_string_lossy(),
                "source": source,
                "camera_name": camera_name,
                "saved": self.stamp_words(&d.edited.timestamp()),
                "opened": d.opened,
                "model": d.edited.model(),
                "model_words": self.camset_model_words(&d.edited),
                "firmware": self.schema.layout(&d.signature).map(|l| l.firmware.clone()),
                "badge": self.web_badge(&d.edited, &d.signature, d.unchecked_ok),
                "editable": editable,
                "can_save": self.can_save_for(src),
                "can_save_as": self.can_save_as_for(src),
                "view_only": view_only,
                "changes": changes,
                "issues": if src == Src::B { issues_b } else { issues_a },
                "on_camera": self.edits_on_camera_for(src).then(|| Self::on_camera_words(changes)),
                "send_blocked": self.send_blocked_for(src),
                "edit_anyway": self.offers_edit_anyway(d),
                "edit_draft": self.offers_edit_draft(d),
                "draft_editing": !self.expert_unlock_edits() && self.draft_unlocked_for_doc(d),
                "unlock": self.web_unlock_info(d),
                "sample_words": (d.source == Source::Sample || self.defs.is_sample(&d.edited)).then_some(SAMPLE_NOT_FOR_A_CAMERA),
            })
        });
        let base = self.base.as_ref().map(|(p, c)| json!({
            "name": p.file_name().unwrap_or_default().to_string_lossy(),
            "saved": self.stamp_words(&c.timestamp()), "model": c.model(),
            "badge": self.web_badge(c, &c.layout_signature(), false),
        }));
        json!({
            "a": side(Src::A, self.doc.as_ref()),
            "b": side(Src::B, self.compare.as_ref()),
            "base": base,
        })
    }

    /// The state's "compare": file B and the base (null when not open), the window's columns as
    /// the page's first ones, the window's "Only rows that differ" and "Show raw values" as the
    /// page's first choices, and the tabs its tab list offers.
    pub(super) fn web_compare_state(&mut self) -> Value {
        let files = self.web_compare_files();
        let cols: Vec<Value> = self.web_cols(&Value::Null).unwrap_or_default().iter().map(|c| self.col_to_json(*c)).collect();
        json!({
            "b": files["b"], "base": files["base"], "cols": cols,
            "only_diff_default": self.prefs.matrix_only_diff, "show_raw": self.show_raw,
            "tabs": self.schema.tabs,
            // the window's line under the files when they were saved under different video systems; null when not
            "video_note": self.video_systems_note(),
            // the window's line when file B or the base is from another firmware of this camera (`firmware_note`)
            "firmware_note": self.firmware_note(),
        })
    }

    /// What the compare page and the record map share: the columns as headed (`col_name`, the
    /// file's letter and whether it takes values; the page colours a file by its letter), the files,
    /// the sets the column picker offers in the camera's menu `menu` and those of the columns chosen (`picker_sets`, as
    /// the window's picker: [set, short name, name]) and the dial memories for the Whole sets row.
    pub(super) fn web_compare_frame(&mut self, cols: &[Col], menu: Option<&str>) -> Value {
        let files = self.web_compare_files();
        let sets = self.picker_sets(menu, cols);
        let all_sets = self.all_compare_sections();
        let modes: Vec<&str> = self.menus().iter().map(|m| m.name.as_str()).collect();
        let cols: Vec<Value> = cols.iter().map(|c| {
            let sys = self.set_for(c.src).and_then(|d| d.video_system().and_then(|(_, n)| n));
            json!({
                "src": Self::web_src(c.src), "section": c.section, "mode": self.col_mode_name(*c),
                "name": self.col_name(*c), "letter": c.src.letter(),
                "short": self.schema.camera.short_name(c.section), "editable": c.editable() && self.editable_src(c.src),
                "system": sys,
            })
        }).collect();
        let sections: Vec<Value> = sets.into_iter()
            .map(|s| json!([s, self.schema.camera.short_name(s), self.schema.camera.target_name(s)])).collect();
        let all_sections: Vec<Value> = all_sets.iter()
            .map(|&s| json!([s, self.schema.camera.short_name(s), self.schema.camera.target_name(s)])).collect();
        let (_, raw_groups) = self.schema.camera.grouped_sections(&all_sets);
        let section_groups: Vec<Value> = raw_groups.into_iter().map(|(mode_opt, secs)| {
            let entries: Vec<Value> = secs.into_iter().map(|s| {
                let lbl = mode_opt.map_or_else(|| self.schema.camera.short_name(s), |m| self.schema.camera.slot_in_mode_label(m, s));
                json!([s, lbl])
            }).collect();
            json!({ "mode": mode_opt, "sections": entries })
        }).collect();
        let shown_src = if self.doc.is_some() { Src::A } else { Src::B };
        let dial: Vec<Value> = self.dial_sets_up_to(self.n_sections_for(shown_src)).into_iter().map(|s| json!([s, self.schema.camera.target_name(s)])).collect();
        // in the window's words; the page's own "Only the rows shown" box says when a copy is narrowed
        json!({ "cols": cols, "files": files, "sections": sections, "all_sections": all_sections,
            "section_groups": section_groups, "modes": modes, "dial": dial,
            "mixed_systems": self.video_systems_note().is_some(),
            "editable": self.editable(), "editable_a": self.editable(), "editable_b": self.editable_src(Src::B),
            "whole_sets": self.web_whole_sets(false) })
    }

    /// The three-way columns among the page's: the first Base, A and B column, when a base is open
    /// (`three_cols` for the window's columns).
    pub(super) fn web_three_cols(&self, cols: &[Col]) -> Option<(Col, Col, Col)> {
        self.base.as_ref()?;
        let find = |src: Src| cols.iter().copied().find(|c| c.src == src);
        Some((find(Src::Base)?, find(Src::A)?, find(Src::B)?))
    }

    /// The compare matrix as the window's `matrix_view` draws it for the page's columns (the first
    /// is the baseline), search `q`, entry of the Menu in the camera's menu (`entry_rows`), "Only rows that differ",
    /// "Show raw values" and three-way filter: the counts over the table, the three-way summary, and each row shown with
    /// its cells (text, highlights, whether it takes a value in place), the arrows between its columns and its mark on the
    /// change map. The row of setting `keep` (the one last changed from the page's compare) stays shown whatever
    /// "Only rows that differ" and the three-way filter say, as the window's does (`cmp_kept`), so the rows and the
    /// cursor do not move under the person's hand. The Menu as the window's Compare bar has it (`entries`: `compare_bar`,
    /// each entry's rows and how many of them differ), the entry shown (`entry`: the one asked for while the bar lists
    /// it, else "All settings") and, where the definition lists menus, each menu's rows that differ (`menus`:
    /// `menu_differences`). The rows are the window's (`compare_rows`), which of them differ its too (`row_differs`);
    /// a row of a setting the camera keeps per-mode copies of says whose copy it shows (`"mode"`,
    /// `compare_mode_label`).
    /// Resolve the active Compare diff filter from `"diff_filter"` (`"all" | "diff" | "same"`),
    /// falling back to legacy `"only_diff"` boolean and `self.matrix_only_diff`.
    pub(super) fn web_diff_filter(&self, body: &Value) -> DiffFilter {
        if let Some(f) = body["diff_filter"].as_str().and_then(DiffFilter::parse) {
            return f;
        }
        if body["only_diff"].as_bool().unwrap_or(self.matrix_only_diff) {
            DiffFilter::Diffs
        } else {
            DiffFilter::All
        }
    }

    pub(super) fn web_compare(&mut self, cols: &[Col], q: &str, (menu, entry): (Option<&str>, &BarKey), (diff_filter, keep): (DiffFilter, Option<&str>), raw: bool, three_filter: ThreeFilter) -> Value {
        let any_mode = Self::any_mode_col(cols);
        let menu = (!any_mode).then_some(menu).flatten().filter(|m| self.menu_named(m).is_some());
        let mut out = self.web_compare_frame(cols, menu);
        for (k, v) in [("total", json!(0)), ("shown", json!(0)), ("diffs", json!(0)), ("three", Value::Null), ("counts", json!([])), ("rows", json!([])), ("entries", json!([]))] {
            out[k] = v;
        }
        let entry = if self.bar_keys(true, 0, menu, q, false).contains(entry) { entry.clone() } else { BarKey::All };
        out["entry"] = json!(Self::web_entry_key(&entry));
        let Some(_doc) = self.primary_doc() else { return out };
        let differs = |s: &Setting| self.row_differs(cols, s);
        // the bar of Compare and each menu's differences, the window's own functions (`compare_bar`, `menu_differences`),
        // for the page's columns
        out["entries"] = json!(self.compare_bar_in(menu, q, cols, &differs).into_iter().map(|e| json!({
            "key": Self::web_entry_key(&e.key), "name": e.label, "color": e.color.map(css_color), "count": e.count, "differ": e.badge, "title": e.hover,
        })).collect::<Vec<_>>());
        if !any_mode && menu.is_some() {
            let counts = self.menu_differences_in(q, cols, &differs);
            out["menus"] = json!(self.menus().iter().zip(counts).map(|(m, n)| json!({ "name": m.name, "differ": n })).collect::<Vec<_>>());
        }
        // a search that finds settings only the memories keep, none shown with these columns: why (`compare_memory_note`)
        if let Some(note) = self.compare_memory_note(menu, q, cols) {
            out["memory_note"] = json!(note);
        }
        if cols.len() < 2 {
            return out;
        }
        // the entry's rows, the window's (`compare_rows`): in a camera's menu in its layout, each holding the record for
        // it, and the window's standing of each (`row_info`: its baseline the first column that keeps its setting)
        let rows = self.compare_rows_in(menu, &entry, q, cols);
        let infos: std::collections::HashMap<&str, RowInfo> = rows.iter().map(|r| (r.2[0].key.as_str(), self.row_info(cols, None, &r.2[0]))).collect();
        let counts: Vec<usize> = (0..cols.len()).map(|i| rows.iter().filter(|r| infos[r.2[0].key.as_str()].differs_at(i)).count()).collect();
        let three = if any_mode { None } else { self.web_three_cols(cols) };
        let word = |t: Three| match t {
            Three::Same => "same",
            Three::AOnly => "a",
            Three::BOnly => "b",
            Three::Both => "both",
            Three::Conflict => "conflict",
        };
        if let Some(tc) = three {
            let classes: Vec<Three> = rows.iter().map(|r| self.three_way(tc, &r.2[0])).collect();
            let count = |k: Three| classes.iter().filter(|c| **c == k).count();
            let tags: serde_json::Map<String, Value> = [Three::AOnly, Three::BOnly, Three::Both, Three::Conflict, Three::Same].into_iter()
                .map(|t| (word(t).to_string(), json!([t.tag().0, t.tag().1]))).collect();
            let filters: Vec<Value> = [(ThreeFilter::All, "all"), (ThreeFilter::AOnly, "a"), (ThreeFilter::BOnly, "b"), (ThreeFilter::Both, "both"), (ThreeFilter::Conflicts, "conflicts")]
                .into_iter().map(|(f, w)| json!([w, f.label()])).collect();
            let (tb, ta, tbb) = tc;
            out["three"] = json!({
                "a": count(Three::AOnly), "b": count(Three::BOnly), "both": count(Three::Both), "conflict": count(Three::Conflict),
                "cols": [[Self::web_src(tb.src), tb.section], [Self::web_src(ta.src), ta.section], [Self::web_src(tbb.src), tbb.section]],
                "against": format!("{} against {} and {}", self.col_name(tb), self.col_name(ta), self.col_name(tbb)),
                "tags": tags, "filters": filters,
            });
        }
        let kept = |s: &Setting| keep == Some(s.key.as_str());
        let shown: Vec<&(String, String, Vec<Setting>)> = rows.iter()
            .filter(|r| diff_filter.keeps(differs(&r.2[0])) || kept(&r.2[0]))
            .filter(|r| three.is_none_or(|tc| three_filter.keeps(self.three_way(tc, &r.2[0]))) || kept(&r.2[0]))
            .collect();
        let mut diffs = 0;
        let list: Vec<Value> = shown.iter().map(|(t, g, linked)| {
            let s = &linked[0];
            let info = &infos[s.key.as_str()];
            let class = three.map(|tc| self.three_way(tc, s));
            let mut mark = "same";
            let cells: Vec<Value> = cols.iter().enumerate().map(|(i, c)| {
                let cell_s = self.col_record(cols, *c, s);
                let cell_linked: Vec<Setting> = if any_mode {
                    linked.iter().map(|l| self.col_record(cols, *c, l).clone()).collect()
                } else {
                    linked.to_vec()
                };
                let v = info.vals[i];
                let st = info.stored[i];
                let frac = self.combined_fraction(s);
                let mut text = if !st {
                    "—".to_string()
                } else if let Some((n, d, _)) = &frac {
                    let nr = self.col_record(cols, *c, n);
                    let dr = self.col_record(cols, *c, d);
                    Self::format_fraction(self.col_value(*c, nr), self.col_value(*c, dr))
                } else if cell_s.text.is_some() {
                    self.col_text(*c, cell_s).unwrap_or_default()
                } else if !cell_s.scalar && cell_s.index.is_none() && v.is_none() {
                    self.set_for(c.src)
                        .and_then(|set| set.sections.get(c.section)?.get(cell_s.id))
                        .and_then(|r| Self::describe_record_elements(cell_s, r))
                        .unwrap_or_else(|| Self::describe(cell_s, v))
                } else {
                    Self::describe(cell_s, v)
                };
                if let Some(v) = v.filter(|_| raw && st && cell_s.text.is_none() && frac.is_none()) {
                    text = format!("{}  [{v}]", Self::describe(cell_s, Some(v)));
                }
                let edited = info.edited[i];
                let differs_here = info.differs_at(i);
                if edited {
                    mark = "edited";
                } else if differs_here && mark == "same" {
                    mark = "differs";
                }
                let mut cell = json!({
                    "text": text, "value": v, "stored": st, "present": st,
                    "section": c.section, "key": cell_s.key,
                    "differs": differs_here, "edited": edited,
                });
                if any_mode && st {
                    let shared: Vec<String> = cols.iter().enumerate()
                        .filter(|&(j, oc)| j != i && info.stored[j] && self.same_storage(cols, *c, *oc, s))
                        .map(|(_, oc)| self.col_name(*oc))
                        .collect();
                    if !shared.is_empty() {
                        cell["shared_with"] = json!(shared);
                    }
                }
                if st && c.editable() && (self.locked_for(c.src, cell_s, c.section) || self.compare_why(cell_s).is_some()) {
                    cell["locked"] = json!(true);
                }
                // a value of file A that can change opens the picker in place (`cell_editable`); an edit says what it was
                if st && self.cell_editable(*c, &cell_linked) {
                    cell["editable"] = json!(true);
                }
                if edited {
                    cell["was"] = json!(self.col_was(*c, cell_s));
                }
                // what puts it back where the camera keeps it, where the plain Revert does not serve (`put_back_choice_for`)
                if c.editable() && self.editable_src(c.src) && st {
                    if let Some((words, _)) = self.put_back_choice_for(&cell_linked, *c) {
                        cell["put_back"] = json!(words);
                    }
                }
                // the window cuts a long value short and shows it whole on hover
                if text.chars().count() > 30 {
                    cell["text_full"] = json!(text);
                }
                // a number with no name yet says why on hover (`unnamed_why`), a value of file A or B that is view only
                // outside Expert mode why it takes none (`locked_why`), and one the camera keeps in more than one record
                // what changing it changes (`copy_note`), as the window's cell
                let editable_side = st && c.editable();
                let why: Vec<String> = self.unnamed_why(cell_s, v).filter(|_| st).into_iter()
                    .chain(self.locked_why_for(c.src, cell_s, c.section).filter(|_| editable_side).map(|(w, _)| w))
                    .chain(self.compare_why(cell_s).filter(|_| editable_side))
                    .chain(self.fraction_words(cell_s).filter(|_| editable_side))
                    .chain(self.copy_note_bound_for(c.src, cell_s, c.section, &Bind::Menu).filter(|_| st).map(|(w, _)| w)).collect();
                if !why.is_empty() {
                    cell["why"] = json!(why.join("\n\n"));
                }
                if self.video_systems_note().is_some() {
                    if let Some(other) = st.then(|| v.and_then(|vv| {
                        let sys = self.set_for(c.src)?.video_system()?.1?;
                        cell_s.other_system(vv, Some(&sys)).map(str::to_string)
                    })).flatten() {
                        cell["other_system"] = json!(other);
                    }
                }
                cell
            }).collect();
            if class == Some(Three::Conflict) && mark != "edited" {
                mark = "conflict";
            }
            let arrows: Vec<Value> = (1..cols.len()).map(|i| {
                let (l, r) = self.arrows_between_cols(cols, cols[i - 1], cols[i], s);
                json!([l, r])
            }).collect();
            let d = differs(s);
            diffs += usize::from(d);
            // the sets where the setting is view only outside Expert mode (`locked_why`): no copy goes there,
            // as the window's right-click menu offers none (`copy_targets`)
            let max_sec = self.primary_doc().map_or(1, |doc| doc.edited.sections.len().max(1));
            let locked: Vec<usize> = (0..max_sec).filter(|&si| {
                let any_unlocked = [Src::A, Src::B].into_iter().any(|src| self.doc_for(src).is_some() && !self.locked_for(src, s, si));
                !any_unlocked || self.compare_why(s).is_some()
            }).collect();
            // its name opens it in Edit in the first column of file A that keeps it (the page's `cmpOpenInEdit`), where
            // the window's Open in Edit lands from this menu (`compare_place`)
            let first_a = cols.iter().find(|c| c.src == Src::A && self.col_present(cols, **c, s)).copied();
            let into = first_a.map_or(0, |c| c.section);
            let open_s = first_a.map(|fc| self.col_record(cols, fc, s)).unwrap_or(s);
            let open_menu = first_a.and_then(|fc| self.col_mode_name(fc)).or(menu);
            let mut row = json!({
                "tab": t, "group": g, "color": css_color(tab_color(&self.schema.camera, t)),
                "key": s.key, "name": self.compare_title(&(t.clone(), g.clone(), linked.clone())), "record": format!("0x{:04x}", s.id), "in_sets": s.in_sets, "live": kept_in(s, 0), "locked": locked,
                // the name's hover, as the window's (the record number in Expert mode only), by the setting's own name
                "where": self.where_kept(self.def_of(s)),
                "three": class.map(word), "differs": d, "mark": mark, "arrows": arrows, "cells": cells,
            });
            if !s.help.is_empty() {
                row["help"] = json!(s.help);
            }
            if let Some(o) = row.as_object_mut() {
                o.extend(self.compare_place(open_s, into, open_menu));
                if let Some(m) = first_a.and_then(|fc| self.col_mode_name(fc)) {
                    o.insert("open_menu".into(), json!(m));
                }
                // which mode's copy the row shows (`compare_mode_label`)
                if !any_mode {
                    if let Some(label) = self.compare_mode_label(s, menu) {
                        o.insert("mode".into(), json!(label));
                    }
                }
            }
            row
        }).collect();
        out["total"] = json!(rows.len());
        out["shown"] = json!(list.len());
        out["diffs"] = json!(diffs);
        out["counts"] = json!(counts);
        out["rows"] = json!(list);
        out
    }

    /// JSON payload for the side-by-side Live Modes compare session (`session: "live_modes"`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn web_compare_live_modes(
        &mut self,
        src: Src,
        mode_cols: &[String],
        slot: Option<usize>,
        q: &str,
        entry: &BarKey,
        (only_diff, include_only, keep): (bool, bool, Option<&str>),
        raw: bool,
    ) -> Value {
        let files = self.web_compare_files();
        let all_modes: Vec<String> = self.menus().iter().map(|m| m.name.clone()).collect();
        let set_options = self.mode_set_options(src);
        let editable = src != Src::Base && self.editable_src(src);
        let mode_secs: Vec<Option<usize>> = mode_cols.iter().map(|m| self.mode_section_for(src, m, slot)).collect();
        let col_name = |m: &str, sec_opt: Option<usize>| match sec_opt {
            Some(sec) if slot.is_some() => format!("{m} · {}", self.schema.camera.short_name(sec)),
            _ => m.to_string(),
        };
        let entries: Vec<Value> = self.live_mode_bar(src, mode_cols, q, slot).into_iter().map(|e| json!({
            "key": Self::web_entry_key(&e.key),
            "name": e.label,
            "color": e.color.map(css_color),
            "count": e.count,
            "differ": e.badge,
            "title": e.hover,
        })).collect();
        let mut out = json!({
            "session": "live_modes",
            "src": Self::web_src(src),
            "slot": slot,
            "set_options": set_options.iter().map(|(o, l)| json!([o, l])).collect::<Vec<_>>(),
            "editable": editable,
            "files": files,
            "all_modes": all_modes,
            "cols": [],
            "entries": entries,
            "entry": Self::web_entry_key(entry),
            "total": 0,
            "shown": 0,
            "diffs": 0,
            "mode_only_count": 0,
            "counts": [],
            "rows": [],
        });
        if mode_cols.len() < 2 || self.set_for(src).is_none() {
            out["cols"] = json!(mode_cols.iter().enumerate().map(|(ci, m)| json!({
                "mode": m, "name": col_name(m, mode_secs[ci]), "section": mode_secs[ci], "editable": editable,
            })).collect::<Vec<_>>());
            return out;
        }
        let rows = self.live_mode_union_rows(entry, q, mode_cols, slot);
        let evals: Vec<LiveModeRow> = rows.iter().map(|r| self.eval_live_mode_row(src, mode_cols, r, slot, raw)).collect();
        let mode_only_count = evals.iter().filter(|e| e.mode_only && !e.differs).count();
        let counts: Vec<usize> = (0..mode_cols.len()).map(|ci| evals.iter().filter(|e| e.cells[ci].differs).count()).collect();
        let kept = |ev: &LiveModeRow| keep == Some(ev.linked[0].key.as_str());
        let shown: Vec<(&Row, &LiveModeRow)> = rows.iter().zip(&evals)
            .filter(|(_, ev)| !only_diff || ev.differs || (include_only && ev.mode_only) || kept(ev))
            .collect();
        let mut diffs = 0;
        let json_rows: Vec<Value> = shown.iter().map(|(_, ev)| {
            if ev.differs {
                diffs += 1;
            }
            let first_cell = ev.cells.iter().find(|c| c.present);
            let first_rec = first_cell.map(|c| &c.record).unwrap_or(&ev.linked[0]);
            let first_sec = first_cell.map(|c| c.section).unwrap_or(0);
            let first_mode = ev.cells.iter().zip(mode_cols).find(|(c, _)| c.present).map(|(_, m)| m.as_str());
            let mark = match ev.mark {
                RowMark::Edited => "edited",
                RowMark::Conflict => "conflict",
                RowMark::Differs => "differs",
                RowMark::Same => "same",
            };
            let cells: Vec<Value> = ev.cells.iter().enumerate().map(|(ci, cell)| {
                let cell_col = Col::with_mode(src, cell.section, None);
                let mut cjson = json!({
                    "present": cell.present,
                    "section": cell.section,
                    "key": cell.record.key,
                    "text": cell.text,
                    "differs": ci > 0 && cell.differs,
                    "edited": cell.edited,
                    "editable": cell.editable,
                    "shared_with": cell.shared_with,
                    "lock": cell.present && (self.locked_for(src, &cell.record, cell.section) || self.compare_why(&cell.record).is_some()),
                });
                if cell.edited {
                    cjson["was"] = json!(cell.was);
                }
                if cell.text.chars().count() > 30 {
                    cjson["text_full"] = json!(cell.text);
                }
                if cell.present {
                    let why: Vec<String> = self.unnamed_why(&cell.record, cell.val).into_iter()
                        .chain(self.locked_why_for(src, &cell.record, cell.section).map(|(w, _)| w))
                        .chain(self.compare_why(&cell.record))
                        .chain(self.fraction_words(&cell.record))
                        .collect();
                    if !why.is_empty() {
                        cjson["why"] = json!(why.join("\n\n"));
                    }
                    if editable {
                        if let Some((words, _)) = self.put_back_choice_for(&cell.linked, cell_col) {
                            cjson["put_back"] = json!(words);
                        }
                    }
                }
                cjson
            }).collect();
            let arrows: Vec<Value> = ev.arrows.iter().map(|&(l, r)| json!([l, r])).collect();
            let share_switch = self.share_switch_of_for(src, first_rec, first_sec).map(|sw| json!({
                "key": sw.key,
                "name": sw.name,
                "separate": sw.separate,
                "separate_val": sw.separate_val,
                "shared_val": sw.shared_val,
                "now_label": sw.now_label,
                "next_label": sw.next_label,
                "next_value": if sw.separate { sw.shared_val } else { sw.separate_val },
                "editable": sw.editable,
            }));
            let mut row = json!({
                "tab": ev.tab,
                "group": ev.group,
                "color": css_color(tab_color(&self.schema.camera, &ev.tab)),
                "key": ev.linked[0].key,
                "section": first_sec,
                "name": ev.title,
                "where": self.where_kept(self.def_of(first_rec)),
                "differs": ev.differs,
                "mode_only": ev.mode_only,
                "mark": mark,
                "arrows": arrows,
                "cells": cells,
                "first_mode": first_mode,
                "share_switch": share_switch,
            });
            if !first_rec.help.is_empty() {
                row["help"] = json!(first_rec.help);
            }
            if let Some(o) = row.as_object_mut() {
                o.extend(self.compare_place(first_rec, first_sec, first_mode));
            }
            row
        }).collect();
        out["cols"] = json!(mode_cols.iter().enumerate().map(|(ci, m)| json!({
            "mode": m, "name": col_name(m, mode_secs[ci]), "section": mode_secs[ci], "editable": editable, "count": counts[ci],
        })).collect::<Vec<_>>());
        out["total"] = json!(evals.len());
        out["shown"] = json!(shown.len());
        out["diffs"] = json!(diffs);
        out["mode_only_count"] = json!(mode_only_count);
        out["counts"] = json!(counts);
        out["rows"] = json!(json_rows);
        out
    }

    /// The compare's record map as the window's `records_matrix` draws it: every record of the
    /// baseline column's set in file order, with its offset in the file, shape and setting (null
    /// for one not mapped), and each column's value, marked where it differs from the baseline; a setting's link lands
    /// where Edit shows it in the page's camera menu `menu` (`web_place`).
    pub(super) fn web_compare_records(&mut self, cols: &[Col], q: &str, diff_filter: DiffFilter, raw: bool, menu: Option<&str>) -> Value {
        let mut out = self.web_compare_frame(cols, menu);
        out["total"] = json!(0);
        out["rows"] = json!([]);
        let Some(&base) = cols.first() else { return out };
        let Some(base_set) = self.set_for(base.src) else { return out };
        let Some(base_sec) = base_set.sections.get(base.section) else { return out };
        // where each record starts, by the framing of the file's container block
        let offsets = base_set.record_offsets(base.section);
        let in_set = base.section != 0;
        let q = q.to_lowercase();
        let mut rows = Vec::new();
        for (ri, r) in base_sec.records.iter().enumerate() {
            let off = offsets.get(ri).copied().unwrap_or_default();
            let setting = self.schema.find(in_set, r.id);
            let cell = |rec: Option<&camset_editor::camset::Record>| -> String {
                match rec {
                    None => "—".into(),
                    Some(rec) => match setting {
                        Some(s) if s.text.is_some() => rec.text().unwrap_or_default(),
                        Some(s) if s.scalar && s.index.is_none() => if raw { format!("{} [{}]", Self::describe(s, rec.as_int()), rec.display_value()) } else { Self::describe(s, rec.as_int()) },
                        Some(s) if !s.scalar && s.index.is_none() => match Self::describe_record_elements(s, rec) {
                            Some(desc) if raw => format!("{desc} [{}]", rec.display_value()),
                            Some(desc) => desc,
                            None => rec.display_value(),
                        },
                        _ => rec.display_value(),
                    },
                }
            };
            let values: Vec<(String, bool)> = cols.iter().map(|c| {
                let rec = self.set_for(c.src).and_then(|s| s.sections.get(c.section)).and_then(|s| s.get(r.id));
                (cell(rec), rec.is_some_and(|x| x.value != r.value))
            }).collect();
            if !diff_filter.keeps(values.iter().any(|(_, d)| *d)) {
                continue;
            }
            let id = format!("0x{:04x}", r.id);
            if !q.is_empty() && !id.contains(&q) && !setting.is_some_and(|s| s.name.to_lowercase().contains(&q) || s.group.to_lowercase().contains(&q))
                && !values.iter().any(|(v, _)| v.to_lowercase().contains(&q))
            {
                continue;
            }
            rows.push(json!({
                "offset": format!("{off:06x}"), "id": id, "shape": format!("{}×{}", r.elem_size, r.count),
                "setting": setting.map(|s| self.with_place(json!({ "key": s.key, "name": s.name, "tab": s.tab, "group": s.group, "note": s.note_shown(self.expert_tech_details()) }), s, base.section, menu)),
                "cells": values.iter().map(|(v, d)| json!({ "text": v, "differs": d })).collect::<Vec<_>>(),
            }));
        }
        out["total"] = json!(base_sec.records.len());
        out["rows"] = json!(rows);
        out["unmapped_words"] = json!(UNMAPPED_WORDS);
        out
    }

    /// Export CSV: Edit mode's set with the page's search and Only edited, or (`compare`) the columns the page's
    /// Compare shows, its search and its entry of the Menu in its camera's menu, only the rows that differ and the raw
    /// values as asked; named as the window names it.
    pub(super) fn web_csv(&mut self, target: usize, q: &str, body: &Value, from: &str) -> WebReply {
        if body["live_modes"].as_bool() == Some(true) {
            let src = match body["src"].as_str() {
                Some("b") => Src::B,
                Some("a") => Src::A,
                _ => self.effective_live_mode_src(),
            };
            if self.set_for(src).is_none() {
                return WebReply::error(409, if src == Src::B { "No file B is open." } else { "No file A is open." });
            }
            let modes: Vec<String> = match body["modes"].as_array() {
                Some(a) => a.iter().filter_map(Value::as_str).filter(|m| self.menu_named(m).is_some()).map(str::to_string).collect(),
                None => self.menus().iter().map(|m| m.name.clone()).collect(),
            };
            if modes.len() < 2 {
                return WebReply::error(400, "Show at least two modes to export a Shooting Modes comparison.");
            }
            let set_options = self.mode_set_options(src);
            let slot = match &body["slot"] {
                Value::Null => None,
                v => match v.as_u64() {
                    Some(n) if set_options.iter().any(|(o, _)| *o == Some(n as usize)) => Some(n as usize),
                    _ => return WebReply::error(400, "No such saved Memory slot here."),
                },
            };
            let only_diff = body["only_diff"].as_bool().unwrap_or(self.matrix_only_diff);
            let include_only = body["include_mode_only"].as_bool().unwrap_or(self.live_mode_include_only);
            let raw = body["raw"].as_bool().unwrap_or(self.show_raw);
            let entry = Self::web_entry(body);
            let (text, n) = self.live_modes_csv_text(src, &modes, slot, &entry, q, only_diff, include_only, raw);
            let stem = self.doc_for(src).and_then(|d| d.path.file_stem()).map_or_else(|| "CAMSET".into(), |s| s.to_string_lossy().to_string());
            let name = format!("{stem}_live_modes.csv");
            self.status = format!("Exported {n} rows as {name} {from}");
            return WebReply { status: 200, content_type: "text/csv", body: text.into_bytes(), download: Some(safe_name(&name)), keep: false };
        }
        let compare = body["compare"].as_bool().unwrap_or(false);
        let cols: Vec<Col> = match body["cols"].as_array() {
            Some(a) if compare => match a.iter().map(|v| self.col_from_json(v)).collect::<Option<Vec<Col>>>() {
                Some(c) => c,
                None => return WebReply::error(400, "A column names a file that is not open or a set that is not shown."),
            },
            // the window's own columns, without the files no longer open
            _ => self.cols.iter().copied().filter(|c| self.set_for(c.src).is_some()).collect(),
        };
        if compare && cols.len() < 2 {
            return WebReply::error(400, "Show at least two columns to export a comparison.");
        }
        let (diff_filter, raw) = (self.web_diff_filter(body), body["raw"].as_bool().unwrap_or(self.show_raw));
        // the rows the page's Compare shows, as the window exports its own (`csv_text_in`): its entry of the Menu
        // (`entry`) in its camera's menu (`menu`)
        let entry = Self::web_entry(body);
        let menu = self.web_menu(body, target);
        let only = !compare && body["only"].as_bool().unwrap_or(false);
        let (text, n) = self.csv_text_filtered(menu.as_deref(), compare.then_some((cols.as_slice(), diff_filter, raw)), target, q, &entry, only);
        let stem = self.primary_doc().and_then(|d| d.path.file_stem()).map_or_else(|| "CAMSET".into(), |s| s.to_string_lossy().to_string());
        let name = if compare { format!("{stem}_compare.csv") } else { format!("{stem}_{}.csv", self.schema.camera.target_name(target).replace(' ', "_").to_lowercase()) };
        self.status = format!("Exported {n} rows as {name} {from}");
        WebReply { status: 200, content_type: "text/csv", body: text.into_bytes(), download: Some(safe_name(&name)), keep: false }
    }
}

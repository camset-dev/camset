use crate::*;

impl App {
    // --- Live Modes compare session (side-by-side across camera menus in one file) ---

    /// Whether the loaded camera definition defines at least two shooting-mode menus.
    pub(crate) fn has_live_modes(&self) -> bool {
        self.menus().len() >= 2
    }

    /// Which file (`Src::A` or `Src::B`) Live Modes inspects, falling back to whichever is open.
    pub(crate) fn effective_live_mode_src(&self) -> Src {
        if self.set_for(self.live_mode_src).is_some() {
            self.live_mode_src
        } else if self.doc.is_some() {
            Src::A
        } else {
            Src::B
        }
    }

    /// Saved shooting mode string in `section` of file `src`, read via `camera.live_mode` / `camera.mode_sets`.
    pub(crate) fn set_mode_in(&self, src: Src, section: usize) -> Option<String> {
        self.set_for(src).and_then(|c| self.modes().of(c, section))
    }

    /// Memory sections (`1..`) belonging to camera menu `menu` in file `src`, in section order.
    pub(crate) fn menu_memory_sections(&self, src: Src, menu: &str) -> Vec<usize> {
        let Some(m) = self.menu_named(menu) else { return Vec::new() };
        (1..self.n_sections_for(src))
            .filter(|&s| self.schema.camera.memory_mode(s).is_some_and(|x| m.modes.iter().any(|y| y == x)))
            .collect()
    }

    /// Selectable set options inside Shooting Modes (`None` = Live current settings, `Some(k)` = k-th memory per mode).
    pub(crate) fn mode_set_options(&self, src: Src) -> Vec<(Option<usize>, String)> {
        let mut out = vec![(None, "Live".to_string())];
        let menus: Vec<Vec<usize>> = self.menus().iter().map(|m| self.menu_memory_sections(src, &m.name)).collect();
        let max_k = menus.iter().map(Vec::len).max().unwrap_or(0);
        let dial = self.dial_sets();
        for k in 0..max_k {
            let secs_at_k: Vec<usize> = menus.iter().filter_map(|v| v.get(k).copied()).collect();
            if secs_at_k.len() < 2 {
                continue;
            }
            let label = secs_at_k.iter().copied()
                .find(|s| dial.contains(s))
                .map(|s| self.schema.camera.target_name(s))
                .unwrap_or_else(|| format!("Memory {}", k + 1));
            out.push((Some(k), label));
        }
        out
    }

    /// Section index (`0` for Live, or memory section) for menu `menu` given `slot` in file `src`.
    pub(crate) fn mode_section_for(&self, src: Src, menu: &str, slot: Option<usize>) -> Option<usize> {
        match slot {
            None => Some(0),
            Some(k) => self.menu_memory_sections(src, menu).get(k).copied(),
        }
    }

    /// Resolve which record in `section` holds menu `menu`'s setting `s` inside file `src`.
    pub(crate) fn mode_record_in<'a>(&'a self, src: Src, section: usize, s: &'a Setting, menu: &str) -> &'a Setting {
        let bind = match self.set_mode_in(src, section) {
            Some(m) => Bind::Set(Some(m)),
            None => Bind::Menu,
        };
        self.row_record(s, menu, &bind)
    }

    /// Resolve which live record in section 0 holds menu `menu`'s setting `s` inside file `src`.
    #[cfg(test)]
    pub(crate) fn live_mode_record<'a>(&'a self, src: Src, s: &'a Setting, menu: &str) -> &'a Setting {
        self.mode_record_in(src, 0, s, menu)
    }

    /// Collect main-tile canonical setting keys for `BarKey::Main` in Shooting Modes across active menus.
    fn live_mode_tile_keys(&self, mode_cols: &[String]) -> std::collections::HashSet<String> {
        let mut out = std::collections::HashSet::new();
        let Some(sets) = self.schema.camera.main_tiles.as_ref() else { return out };
        for (idx, set) in sets.0.iter().enumerate() {
            let wanted = set.name.is_empty()
                || mode_cols.iter().any(|m| self.menu_tile_set(m) == Some(idx));
            if !wanted {
                continue;
            }
            for tile in &set.tiles {
                for k in tile.keys.iter().chain(&tile.memory_keys).chain(&tile.numerator_key).chain(&tile.denominator_key) {
                    if let Some(i) = self.index_of_key(k) {
                        let s = &self.schema.settings[i];
                        out.insert(self.main_of(s).unwrap_or(s).key.clone());
                    }
                }
            }
        }
        out
    }

    /// Deduplicated union of logical settings for Shooting Modes (`slot = None` Live; `Some(k)` memory sets),
    /// filtered by `entry`, `q`, and visible `mode_cols`.
    /// Build the union of rows across `mode_cols`, ordered canonically and filtered by `entry`, `q`, and visible `mode_cols`.
    pub(crate) fn unified_mode_union_rows(
        &self,
        entry: &BarKey,
        q: &str,
        mode_cols: &[String],
        only_in_sets: bool,
        include_set_area: bool,
    ) -> Vec<Row> {
        let q = Self::query(q);
        let has_my_menu = self.has_mymenu_page();
        let my_menu = self.schema.camera.text.my_menu_name();
        let tab_idx: std::collections::HashMap<&str, usize> = self.schema.tabs.iter().enumerate().map(|(i, t)| (t.as_str(), i + 1)).collect();
        let tab_idx = |t: &str| if has_my_menu && t == my_menu { 0 } else { tab_idx.get(t).copied().unwrap_or(99) };
        let shown = |s: &&Setting| {
            let area_ok = if only_in_sets {
                s.in_sets
            } else {
                s.area == "global" || (include_set_area && s.area == "set")
            };
            area_ok
                && self.main_of(s).is_none()
                && (self.expert_hidden_settings() || !Self::expert_only(s) || self.is_mymenu_place(s))
        };
        let rank = self.camera_layout().then(|| self.menu_rank());
        let at = |s: &Setting| rank.as_ref().and_then(|r| r.get(&s.key).copied()).unwrap_or(s.order);
        let mm_records: &[u16] = self.schema.camera.my_menu.as_ref().map_or(&[], |m| m.records.as_slice());
        let mm_pos = |s: &Setting| {
            if self.is_mymenu_place(s) {
                (0u8, mm_records.iter().position(|&r| r == s.id).unwrap_or(usize::MAX), s.index.unwrap_or(0))
            } else {
                (1u8, 0, 0)
            }
        };

        let mut list: Vec<&Setting> = self.schema.settings.iter().filter(shown).collect();
        list.sort_by_key(|s| (
            tab_idx(if self.is_mymenu_place(s) { my_menu } else { s.tab.as_str() }),
            mm_pos(s),
            at(s),
        ));

        let mut by_name: std::collections::HashMap<&str, Vec<&Setting>> = Default::default();
        for s in &list {
            by_name.entry(s.name.as_str()).or_default().push(*s);
        }
        let mut seen: std::collections::HashSet<&str> = Default::default();
        let mut rows: Vec<Row> = Vec::new();
        for s in list {
            if seen.contains(s.key.as_str()) {
                continue;
            }
            let mut linked: Vec<Setting> = vec![s.clone()];
            seen.insert(s.key.as_str());
            for o in by_name.get(s.name.as_str()).into_iter().flatten() {
                if !seen.contains(o.key.as_str()) && self.same_row(s, o) {
                    seen.insert(o.key.as_str());
                    linked.push((*o).clone());
                }
            }
            rows.push((s.tab.clone(), s.group.clone(), linked));
        }

        // Include tile records (e.g. Shutter Speed fraction parts) not already present in the base list.
        let held: std::collections::HashSet<String> = rows.iter().flat_map(|r| r.2.iter().map(|s| s.key.clone())).collect();
        for s in self.tile_records("") {
            let keep = if only_in_sets { s.in_sets } else { s.area == "global" || (include_set_area && s.area == "set") };
            if !keep || self.main_of(&s).is_some() || held.contains(&s.key) {
                continue;
            }
            let at_i = rows.iter().rposition(|r| r.0 == s.tab && r.1 == s.group)
                .or_else(|| rows.iter().rposition(|r| r.0 == s.tab))
                .map_or(rows.len(), |i| i + 1);
            rows.insert(at_i, (s.tab.clone(), s.group.clone(), vec![s]));
        }
        let rows = self.collapse_fraction_rows(rows);

        let my_menu_name = self.schema.camera.text.my_menu_name().to_string();
        let tile_keys = matches!(entry, BarKey::Main).then(|| self.live_mode_tile_keys(mode_cols));
        let matches_search = |s: &Setting| -> bool {
            if q.is_empty() {
                return true;
            }
            if self.is_mymenu_place(s) {
                return self.place_found(s, &q);
            }
            if Self::matches_query(s, &q) {
                return true;
            }
            if mode_cols.iter().any(|m| Self::matches_query(&s.place_in(m), &q)) {
                return true;
            }
            s.copies.iter().filter_map(|k| self.index_of_key(k)).map(|i| &self.schema.settings[i])
                .any(|c| Self::matches_query(c, &q))
        };

        let mut filtered: Vec<Row> = Vec::new();
        for (_, _, mut linked) in rows {
            let lead = &linked[0];
            let rm = self.menus_of(lead);
            let matching_menu = mode_cols.iter().find(|m| rm.is_empty() || rm.iter().any(|x| x == *m)).cloned();
            let Some(m) = matching_menu else { continue };
            if !linked.iter().any(&matches_search) {
                continue;
            }
            let (canon_tab, canon_group) = if self.is_mymenu_place(lead) {
                (my_menu_name.clone(), self.place_page(lead))
            } else {
                let placed = lead.place_in(&m);
                (self.entry_here(&placed), self.group_here(&placed))
            };
            let in_entry = match entry {
                BarKey::All => !(mode_cols.len() >= 2 && (self.is_mymenu_place(lead) || canon_tab == my_menu_name)),
                BarKey::Main => tile_keys.as_ref().is_some_and(|tk| linked.iter().any(|p| tk.contains(&p.key))),
                BarKey::MyMenu => self.is_mymenu_place(lead) || canon_tab == my_menu_name,
                BarKey::Tab(t) => canon_tab == *t,
            };
            if !in_entry {
                continue;
            }
            for item in &mut linked {
                if item.shown_in.is_none() {
                    *item = item.place_in(&m);
                }
            }
            let out_tab = if matches!(entry, BarKey::Main) {
                self.schema.camera.text.main_title().to_string()
            } else {
                canon_tab
            };
            filtered.push((out_tab, canon_group, linked));
        }

        let mut first: std::collections::HashMap<(String, String), usize> = Default::default();
        for (i, r) in filtered.iter().enumerate() {
            first.entry((r.0.clone(), r.1.clone())).or_insert(i);
        }
        let mut keyed: Vec<((usize, usize), Row)> = filtered.into_iter()
            .map(|r| ((tab_idx(&r.0), first[&(r.0.clone(), r.1.clone())]), r))
            .collect();
        keyed.sort_by_key(|(k, _)| *k);
        keyed.into_iter().map(|(_, r)| r).collect()
    }

    pub(crate) fn live_mode_union_rows(&self, entry: &BarKey, q: &str, mode_cols: &[String], slot: Option<usize>) -> Vec<Row> {
        let in_set = slot.is_some();
        self.unified_mode_union_rows(entry, q, mode_cols, in_set, in_set)
    }

    /// Evaluate one logical row across all active Shooting Modes columns in file `src` for `slot` (`None` = Live).
    pub(crate) fn eval_live_mode_row(&self, src: Src, mode_cols: &[String], row: &Row, slot: Option<usize>, raw: bool) -> LiveModeRow {
        let s = &row.2[0];
        let rm = self.menus_of(s);
        let frac = self.combined_fraction(s);
        let file_editable = src != Src::Base && self.editable_src(src);

        let mut cells: Vec<LiveModeCell> = Vec::with_capacity(mode_cols.len());
        let mut frac_vals: Vec<Option<(Option<i64>, Option<i64>)>> = Vec::with_capacity(mode_cols.len());
        let mut frac_recs: Vec<Option<(Setting, Setting)>> = Vec::with_capacity(mode_cols.len());

        for m in mode_cols {
            let sec_opt = self.mode_section_for(src, m, slot);
            let sec = sec_opt.unwrap_or(0);
            let col = Col::with_mode(src, sec, self.mode_index(m));
            let rec = self.mode_record_in(src, sec, s, m).clone();
            let cell_linked: Vec<Setting> = row.2.iter().map(|p| self.mode_record_in(src, sec, p, m).clone()).collect();
            let listed_here = rm.is_empty() || rm.iter().any(|x| x == m);
            let present = sec_opt.is_some() && listed_here && kept_in(&rec, sec);
            if !present {
                frac_vals.push(None);
                frac_recs.push(None);
                cells.push(LiveModeCell {
                    present: false,
                    section: sec,
                    record: rec,
                    linked: cell_linked,
                    val: None,
                    text: "—".into(),
                    differs: false,
                    edited: false,
                    was: String::new(),
                    editable: false,
                    shared_with: Vec::new(),
                });
                continue;
            }
            let val = self.col_value(col, &rec);
            let (text, edited, was, fpair, frec) = if let Some((ref n, ref d, _)) = frac {
                let nr = self.mode_record_in(src, sec, n, m).clone();
                let dr = self.mode_record_in(src, sec, d, m).clone();
                let nv = self.col_value(col, &nr);
                let dv = self.col_value(col, &dr);
                let txt = Self::format_fraction(nv, dv);
                let doc = self.doc_for(src);
                let orig_n = doc.and_then(|d0| d0.original_value(sec, nr.slot()));
                let orig_d = doc.and_then(|d0| d0.original_value(sec, dr.slot()));
                let ed = file_editable && (orig_n != nv || orig_d != dv);
                let was_str = if ed { Self::format_fraction(orig_n, orig_d) } else { String::new() };
                (txt, ed, was_str, Some((nv, dv)), Some((nr, dr)))
            } else {
                let mut txt = if rec.text.is_some() {
                    self.col_text(col, &rec).unwrap_or_default()
                } else if !rec.scalar && rec.index.is_none() && val.is_none() {
                    self.doc_for(src).map_or_else(|| Self::describe(&rec, val), |d0| Self::describe_in_set(&d0.edited, sec, &rec))
                } else {
                    Self::describe(&rec, val)
                };
                if raw && rec.text.is_none() {
                    if let Some(v) = val {
                        txt = format!("{txt}  [{v}]");
                    }
                }
                let doc = self.doc_for(src);
                let ed = file_editable && doc.is_some_and(|d0| Self::setting_changed_in(d0, sec, &rec));
                let was_str = if ed { self.col_was(col, &rec) } else { String::new() };
                (txt, ed, was_str, None, None)
            };
            let editable = self.cell_editable(col, &cell_linked);
            frac_vals.push(fpair);
            frac_recs.push(frec);
            cells.push(LiveModeCell {
                present: true,
                section: sec,
                record: rec,
                linked: cell_linked,
                val,
                text,
                differs: false,
                edited,
                was,
                editable,
                shared_with: Vec::new(),
            });
        }

        // Note which other visible modes bind to the exact same section + record key.
        for i in 0..cells.len() {
            if !cells[i].present {
                continue;
            }
            cells[i].shared_with = (0..cells.len())
                .filter(|&j| j != i && cells[j].present && cells[j].section == cells[i].section && cells[j].record.key == cells[i].record.key)
                .map(|j| mode_cols[j].clone())
                .collect();
        }

        let base = cells.iter().position(|c| c.present);
        if let Some(b) = base {
            for i in 0..cells.len() {
                if i == b || !cells[i].present {
                    continue;
                }
                cells[i].differs = if frac.is_some() {
                    frac_vals[i] != frac_vals[b]
                } else if cells[i].record.text.is_some() {
                    cells[i].text != cells[b].text
                } else {
                    cells[i].val != cells[b].val
                };
            }
        }

        let differs = cells.iter().any(|c| c.differs);
        let mode_only = cells.iter().any(|c| c.present) && cells.iter().any(|c| !c.present);
        let edited = cells.iter().any(|c| c.edited);
        let mark = if edited { RowMark::Edited } else if differs { RowMark::Differs } else { RowMark::Same };

        let mut arrows = Vec::with_capacity(mode_cols.len().saturating_sub(1));
        for i in 1..mode_cols.len() {
            let (l, r) = (&cells[i - 1], &cells[i]);
            if !l.present || !r.present || (l.section == r.section && l.record.key == r.record.key) {
                arrows.push((false, false));
                continue;
            }
            let diff_pair = if frac.is_some() {
                frac_vals[i - 1] != frac_vals[i]
            } else if l.record.text.is_some() {
                l.text != r.text
            } else {
                l.val != r.val
            };
            if !diff_pair || !file_editable {
                arrows.push((false, false));
                continue;
            }
            let can_take = |src_c: &LiveModeCell, dst_c: &LiveModeCell, dst_frac: Option<&(Setting, Setting)>, src_frac: Option<&(Setting, Setting)>| -> bool {
                let sc = Col::with_mode(src, src_c.section, None);
                let dc = Col::with_mode(src, dst_c.section, None);
                if self.locked_for(src, &dst_c.record, dst_c.section) || self.compare_why(&dst_c.record).is_some() {
                    return false;
                }
                if let (Some((dn, dd)), Some((sn, sd))) = (dst_frac, src_frac) {
                    !self.locked_for(src, dn, dst_c.section) && !self.locked_for(src, dd, dst_c.section)
                        && self.col_value(sc, sn).is_some() && self.col_value(sc, sd).is_some()
                        && self.col_value(dc, dn).is_some() && self.col_value(dc, dd).is_some()
                        && self.shape_ok_for_src(sn, src_c.section, src) && self.shape_ok_for_src(sd, src_c.section, src)
                        && self.shape_ok_for_src(dn, dst_c.section, src) && self.shape_ok_for_src(dd, dst_c.section, src)
                } else {
                    dst_c.linked.iter().all(|p| !self.locked_for(src, p, dst_c.section) && self.shape_ok_for_src(p, dst_c.section, src))
                }
            };
            let into_l = can_take(r, l, frac_recs[i - 1].as_ref(), frac_recs[i].as_ref())
                && r.linked.iter().all(|p| self.shape_ok_for_src(p, r.section, src));
            let into_r = can_take(l, r, frac_recs[i].as_ref(), frac_recs[i - 1].as_ref())
                && l.linked.iter().all(|p| self.shape_ok_for_src(p, l.section, src));
            arrows.push((into_l, into_r));
        }

        LiveModeRow {
            tab: row.0.clone(),
            group: row.1.clone(),
            title: self.compare_title(row),
            linked: row.2.clone(),
            cells,
            arrows,
            differs,
            mode_only,
            mark,
        }
    }

    /// Actions copying a row's setting (including fractions or twin records) from `from_mode` into `to_mode`
    /// within `slot` (`None` = Live section 0; `Some(k)` = memory set) of file `src`.
    pub(crate) fn copy_live_mode_row(&self, src: Src, linked: &[Setting], from_mode: &str, to_mode: &str, slot: Option<usize>) -> Vec<Action> {
        if src == Src::Base || !self.editable_src(src) || from_mode == to_mode || linked.is_empty() {
            return Vec::new();
        }
        let (Some(from_sec), Some(to_sec)) = (self.mode_section_for(src, from_mode, slot), self.mode_section_for(src, to_mode, slot)) else {
            return Vec::new();
        };
        let from_col = Col::with_mode(src, from_sec, None);
        let to_col = Col::with_mode(src, to_sec, None);
        let lead = &linked[0];
        let rm = self.menus_of(lead);
        if !rm.is_empty() && (!rm.iter().any(|m| m == from_mode) || !rm.iter().any(|m| m == to_mode)) {
            return Vec::new();
        }
        let wrap = |a: Action| if src == Src::B { Action::For(Src::B, Box::new(a)) } else { a };

        // Handle combined fraction tiles atomically across numerator and denominator.
        let mut with_other: Vec<Setting>;
        let parts: &[Setting] = match self.fraction_of(lead).filter(|_| self.compare_why(lead).is_none()) {
            None => linked,
            Some((num, den, _)) => {
                let frac_parts = [num, den];
                let pairs: Vec<(Setting, Setting)> = frac_parts.iter()
                    .map(|p| (self.mode_record_in(src, from_sec, p, from_mode).clone(), self.mode_record_in(src, to_sec, p, to_mode).clone()))
                    .collect();
                if pairs.iter().all(|(s_r, d_r)| (from_sec == to_sec && s_r.key == d_r.key) || self.col_value(from_col, s_r) == self.col_value(to_col, d_r)) {
                    return Vec::new();
                }
                let whole = pairs.iter().all(|(s_r, d_r)| {
                    self.col_value(from_col, s_r).is_some()
                        && self.col_value(to_col, d_r).is_some()
                        && !self.locked_for(src, d_r, to_sec)
                        && self.shape_ok_for_src(s_r, from_sec, src)
                        && self.shape_ok_for_src(d_r, to_sec, src)
                });
                let shown = self.copy_shown.borrow().as_ref().is_none_or(|keys| frac_parts.iter().all(|p| keys.contains(&p.key)));
                if !whole || !shown {
                    let mut left = self.copy_skipped.get();
                    left.fraction += 1;
                    self.copy_skipped.set(left);
                    return Vec::new();
                }
                with_other = linked.to_vec();
                with_other.extend(frac_parts.into_iter().filter(|p| !linked.iter().any(|l| l.key == p.key)));
                &with_other
            }
        };

        let mut actions = Vec::new();
        let mut left = self.copy_skipped.get();
        let sys = self.system_in_src(src, to_sec);
        let (mut locked_hit, mut other_hit) = (false, false);

        for part in parts {
            let s_rec = self.mode_record_in(src, from_sec, part, from_mode);
            let d_rec = self.mode_record_in(src, to_sec, part, to_mode);
            if from_sec == to_sec && s_rec.key == d_rec.key {
                continue;
            }
            if !kept_in(s_rec, from_sec) || !kept_in(d_rec, to_sec) {
                continue;
            }
            if self.place_why(d_rec).is_some() {
                left.places += 1;
                continue;
            }
            if self.expert_why(d_rec).is_some() {
                left.expert += 1;
                continue;
            }
            if !self.shape_ok_for_src(s_rec, from_sec, src) || !self.shape_ok_for_src(d_rec, to_sec, src) {
                left.shape += 1;
                continue;
            }
            if d_rec.text.is_some() {
                let Some(st) = self.col_text(from_col, s_rec) else { continue };
                if self.col_text(to_col, d_rec).as_deref() == Some(st.as_str()) {
                    continue;
                }
                if self.locked_for(src, d_rec, to_sec) {
                    locked_hit = true;
                } else {
                    actions.push(wrap(Action::SetText(to_sec, d_rec.id, st)));
                    self.rows_set.borrow_mut().push((to_sec, d_rec.slot()));
                }
                continue;
            }
            let (Some(sv), Some(dv)) = (self.col_value(from_col, s_rec), self.col_value(to_col, d_rec)) else { continue };
            if sv == dv {
                self.rows_set.borrow_mut().push((to_sec, d_rec.slot()));
                continue;
            }
            if self.locked_for(src, d_rec, to_sec) {
                locked_hit = true;
            } else if d_rec.other_system(sv, sys.as_deref()).is_some() {
                other_hit = true;
            } else {
                actions.push(wrap(Action::Set(to_sec, d_rec.slot(), sv)));
                self.rows_set.borrow_mut().push((to_sec, d_rec.slot()));
            }
        }
        left.locked += usize::from(locked_hit);
        left.other_system += usize::from(other_hit);
        self.copy_skipped.set(left);
        actions
    }

    /// Sidebar category entries (`All settings`, `Main`, `My Menu`, tabs) for Shooting Modes with counts & diff badges.
    pub(crate) fn live_mode_bar(&self, src: Src, mode_cols: &[String], q: &str, slot: Option<usize>) -> Vec<BarEntry> {
        let off = self.schema.camera.text.off_menu_name();
        let all_union = self.live_mode_union_rows(&BarKey::All, q, mode_cols, slot);
        let diff_keys: std::collections::HashSet<String> = all_union.iter()
            .filter(|r| self.eval_live_mode_row(src, mode_cols, r, slot, false).differs)
            .map(|r| r.2[0].key.clone())
            .collect();

        let mut keys = vec![BarKey::All];
        if self.schema.camera.main_tiles.as_ref().is_some_and(|t| !t.0.is_empty()) {
            keys.push(BarKey::Main);
        }
        if self.has_mymenu_page() {
            keys.push(BarKey::MyMenu);
        }
        for t in self.menu_tabs() {
            if all_union.iter().any(|r| r.0 == t) {
                keys.push(BarKey::Tab(t));
            }
        }

        keys.into_iter().map(|key| {
            let sub = if matches!(key, BarKey::All) {
                all_union.clone()
            } else {
                self.live_mode_union_rows(&key, q, mode_cols, slot)
            };
            let count = sub.len();
            let badge = sub.iter().filter(|r| diff_keys.contains(&r.2[0].key)).count();
            let (label, color, hover) = match &key {
                BarKey::All => (ALL_SETTINGS.to_string(), None, None),
                BarKey::Main => (self.schema.camera.text.main_title().to_string(), None, None),
                BarKey::MyMenu => {
                    let name = self.schema.camera.text.my_menu_name();
                    (name.to_string(), Some(tab_color(&self.schema.camera, name)), None)
                }
                BarKey::Tab(t) => (t.clone(), Some(tab_color(&self.schema.camera, t)), (t == off).then(|| Self::off_menu_hover().to_string())),
            };
            BarEntry { key, label, color, hover, count: Some(count), badge }
        }).collect()
    }
}


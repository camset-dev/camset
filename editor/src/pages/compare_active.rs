//! Unified active-row filtering, per-cell dimming, and active-gate caching for Compare and Memories.
//!
//! When `Show hidden settings` is unchecked in Camera Layout mode:
//! - Pure per-row predicates depend only on `self.def_of(&r.2[0])` and `cols` (never on `BarKey`),
//!   preserving `BarKey::Main ⊆ BarKey::All` and `⋃ Tab ∪ MyMenu == All`.
//! - `area == "set"` rows are never dropped (their inactive cells are dimmed instead).
//! - Any row with an unsaved edit in any column of `cols` is always kept visible.

use crate::pages::image_quality::{
    codec_active_keys_for_format, iq_file_format_row, iq_is_dual_slot, iq_is_heif, iq_row_gates, iq_setting_info,
};
use crate::*;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

impl App {
    /// Whether `section` in `src` has any unsaved edits relative to the opened file.
    pub(crate) fn section_has_edits(&self, src: Src, section: usize) -> bool {
        let Some(doc) = self.doc_for(src) else {
            return false;
        };
        let (Some(orig), Some(cur)) = (doc.original.sections.get(section), doc.edited.sections.get(section)) else {
            return false;
        };
        if orig.records().len() != cur.records().len() {
            return true;
        }
        orig.records().iter().any(|orec| cur.get(orec.id).is_none_or(|crec| crec.value != orec.value))
    }

    /// True when `c` is a memory slot marked `Empty` (`Not set up on camera`) with no unsaved edits.
    pub(crate) fn col_is_unedited_empty(&self, c: Col) -> bool {
        c.section > 0 && self.section_memory_empty(c.src, c.section) && !self.section_has_edits(c.src, c.section)
    }

    /// Valid columns in `cols` used for gating active rows (excluding unedited unregistered memory slots
    /// whenever at least one active column exists).
    pub(crate) fn active_filter_cols(&self, cols: &[Col]) -> Vec<Col> {
        let fallback = [Col::a(self.target)];
        let eff = if cols.is_empty() { fallback.as_slice() } else { cols };
        let valid: Vec<Col> = eff
            .iter()
            .copied()
            .filter(|c| self.set_for(c.src).is_some() && c.section < self.n_sections_for(c.src) && self.src_has_section(c.src, c.section))
            .collect();
        let active: Vec<Col> = valid.iter().copied().filter(|c| !self.col_is_unedited_empty(*c)).collect();
        if active.is_empty() { valid } else { active }
    }

    /// Whether Compare/Memories active-row filtering is currently enabled.
    pub(crate) fn compare_active_filter_enabled(&self) -> bool {
        !self.expert_hidden_settings()
            && self.camera_layout()
            && !self.menus().is_empty()
            && self.primary_doc().is_some()
    }

    /// Resolve the active codec heading and allowed setting keys across `cols` from `camera.ui.codec_groups`.
    /// Returns `(has_tagged, active_keys)`.
    pub(crate) fn active_codec_keys_for_heading(
        &self,
        heading: &str,
        cols: &[Col],
    ) -> (bool, std::collections::HashSet<String>) {
        let mut allowed = std::collections::HashSet::new();
        let Some(cg) = self.schema.camera.ui.as_ref()
            .and_then(|u| u.codec_groups.iter().find(|c| c.heading.last().is_some_and(|h| h == heading)))
        else {
            return (false, allowed);
        };
        let has_tagged = cg.formats.iter().any(|f| {
            f.fps_key.is_some()
                || f.playback_fps_key.is_some()
                || f.record_setting_key.is_some()
                || !f.record_setting_by_rate.is_empty()
        });
        if !has_tagged {
            return (false, allowed);
        }
        let Some(ff_s) = cg.file_format_key.as_deref()
            .and_then(|k| self.index_of_key(k))
            .map(|i| &self.schema.settings[i])
        else {
            return (false, allowed);
        };
        let mut all_codec_keys = std::collections::HashSet::new();
        for f in &cg.formats {
            for k in [&f.fps_key, &f.playback_fps_key, &f.capture_fps_key, &f.record_setting_key].into_iter().flatten() {
                all_codec_keys.insert(k.as_str());
            }
            for rr in &f.record_setting_by_rate {
                all_codec_keys.insert(rr.key.as_str());
            }
        }
        let active_cols = {
            let base_cols = self.active_filter_cols(cols);
            let matching: Vec<Col> = base_cols
                .iter()
                .copied()
                .filter(|&c| match self.col_effective_menu(c) {
                    None => true,
                    Some(m) => {
                        let fm = self.menus_of(ff_s);
                        fm.is_empty() || fm.iter().any(|x| x == m)
                    }
                })
                .collect();
            if matching.is_empty() { base_cols } else { matching }
        };
        // Non-codec rows under the same heading (e.g. Interval Time, Video Light) stay allowed.
        for s in &self.schema.settings {
            if !Self::expert_only(s)
                && s.row.first().map(String::as_str) == Some(heading)
                && !all_codec_keys.contains(s.key.as_str())
            {
                allowed.insert(s.key.clone());
            }
        }
        for &c in &active_cols {
            let ff_sec = if ff_s.in_sets { c.section } else { 0 };
            let ff_val = self.col_value(Col::with_mode(c.src, ff_sec, None), ff_s);
            if ff_val.is_none() {
                for k in &all_codec_keys {
                    allowed.insert((*k).to_string());
                }
                continue;
            }
            let (rec_k, cap_k, rs_k) = codec_active_keys_for_format(cg, ff_val, |k| {
                let idx = self.index_of_key(k)?;
                let rs = &self.schema.settings[idx];
                let rsec = if rs.in_sets { c.section } else { 0 };
                self.col_value(Col::with_mode(c.src, rsec, None), rs)
            });
            for k in [rec_k, cap_k, rs_k].into_iter().flatten() {
                allowed.insert(k);
            }
        }
        (true, allowed)
    }

    /// Matching parent selector settings for an `under_option` setting `def`.
    fn parent_selectors_for<'a>(&'a self, def: &'a Setting) -> Vec<&'a Setting> {
        let Some(r0) = def.row.first().map(String::as_str) else {
            return Vec::new();
        };
        self.schema
            .settings
            .iter()
            .filter(|p| {
                !Self::expert_only(p)
                    && p.row.as_slice() == [r0]
                    && p.under_option.is_none()
                    && !p.values.is_empty()
                    && p.key != def.key
            })
            .collect()
    }

    /// Label normalized for tolerant `under_option` comparison (case, whitespace).
    fn norm_opt(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase()
    }

    /// True when `parent_label` activates `under_option`.
    fn parent_matches_option(parent_label: &str, under_opt: &str) -> bool {
        let pl = Self::norm_opt(parent_label);
        let uo = Self::norm_opt(under_opt);
        if pl == uo {
            return true;
        }
        // Tolerate short vs parenthetical Creative Look labels, e.g. "ST" vs "ST(Standard)".
        let p_short = pl.split('(').next().unwrap_or(&pl).trim();
        let u_short = uo.split('(').next().unwrap_or(&uo).trim();
        !p_short.is_empty() && p_short == u_short
    }

    /// Check whether a single `area == "global"` setting `def` is active inside column `c`, returning
    /// `Some(plain_reason)` when column `c`'s parent selector makes it dormant.
    fn parent_inactive_reason_in(&self, cols: &[Col], c: Col, def: &Setting) -> Option<String> {
        let def = self.main_of(def).unwrap_or(def);
        if def.area != "global" {
            return None;
        }
        let r0 = def.row.first().map(String::as_str).unwrap_or("");
        let any_mode = self.any_mode_col(cols);
        let c_menu = self.col_effective_menu(c);
        let read_lbl = |p: &Setting| -> Option<String> {
            let rec = if any_mode {
                self.col_record(cols, c, p)
            } else if let Some(m) = c_menu {
                self.mode_record_in(c.src, c.section, p, m)
            } else {
                p
            };
            let sec = if rec.in_sets { c.section } else { 0 };
            self.col_value(Col::with_mode(c.src, sec, None), rec)
                .and_then(|v| rec.label_for(v))
                .map(|l| l.trim().to_string())
        };

        // 1. Declarative parent-to-child enablement gates from `camera.ui.parent_gates`
        if let Some(gates) = self.schema.camera.ui.as_ref().map(|u| u.parent_gates.as_slice()) {
            for gate in gates {
                if !gate.matches_child(&def.key) {
                    continue;
                }
                if let Some(pi) = self.index_of_key(&gate.parent_key) {
                    let p_ref = &self.schema.settings[pi];
                    let parent = if any_mode {
                        self.col_record(cols, c, p_ref)
                    } else if let Some(m) = c_menu {
                        self.mode_record_in(c.src, c.section, p_ref, m)
                    } else {
                        p_ref
                    };
                    let p_sec = if parent.in_sets { c.section } else { 0 };
                    if let Some(pv) = self.col_value(Col::with_mode(c.src, p_sec, None), parent) {
                        if !gate.enabled_values.contains(&pv) {
                            let lbl = Self::describe(parent, Some(pv));
                            return Some(format!("Inactive here because {} is {lbl}", parent.name));
                        }
                    }
                }
            }
        }

        // 2. Explicit `under_option` gating against the parent selector on `row: [r0]`.
        if let Some(uo) = def.under_option.as_deref() {
            let parents = self.parent_selectors_for(def);
            if !parents.is_empty() {
                let mut saw_any = false;
                let mut matched = false;
                let mut last_lbl = String::new();
                for p in &parents {
                    if let Some(lbl) = read_lbl(p) {
                        saw_any = true;
                        last_lbl = lbl.clone();
                        if Self::parent_matches_option(&lbl, uo) {
                            matched = true;
                            break;
                        }
                    }
                }
                if saw_any && !matched {
                    return Some(format!("Inactive here because {r0} is {last_lbl}"));
                }
            }
        }

        None
    }

    fn is_vertical_orientation_row(&self, def: &Setting) -> bool {
        self.schema.camera.ui.as_ref().is_some_and(|u| {
            u.orientation_groups.iter().any(|og| {
                og.entries.iter().any(|e| e.orientation != "horizontal" && e.keys.contains(&def.key))
            })
        })
    }

    /// Plain-language reason column `c` holds an inactive / dimmed value for `cell_s`, or `None` when active.
    pub(crate) fn cell_inactive_why(
        &self,
        cols: &[Col],
        c: Col,
        cell_s: &Setting,
        menu: Option<&str>,
    ) -> Option<String> {
        let eff_menu = menu.or_else(|| self.col_effective_menu(c));
        if let Some(m) = eff_menu {
            let rm = self.menus_of(cell_s);
            if !rm.is_empty() && !rm.iter().any(|x| x == m) {
                return Some(format!("Not used in {m}"));
            }
        }
        if self.col_is_unedited_empty(c) {
            return Some(self.empty_memory_slot_tip());
        }
        let def = self.def_of(cell_s);
        if let Some(why) = self.parent_inactive_reason_in(cols, c, def) {
            return Some(why);
        }
        if let Some(iq_why) = self.iq_inactive_reason_in(c, def) {
            return Some(iq_why);
        }
        let g = self.grey(cell_s, c.section, eff_menu);
        if g.dim {
            if let Some(in_w) = self.grey_in_words(cell_s) {
                return Some(in_w);
            }
            if let Some(note) = g.note {
                return Some(format!("Inactive here ({note})"));
            }
            return Some("Inactive on the camera with the current settings".into());
        }
        None
    }

    /// IQ-specific per-column inactive reason for mixed columns or `Show hidden`.
    fn iq_inactive_reason_in(&self, c: Col, def: &Setting) -> Option<String> {
        let iq = self.schema.camera.ui.as_ref()?.image_quality.as_ref()?;
        let (spec_row, col, _) = iq_setting_info(iq, def)?;
        if iq_is_dual_slot(iq) {
            if let Some(rm) = self.find_stills_recording_media() {
                let rm_sec = if rm.in_sets { c.section } else { 0 };
                let sort_val = iq.sort_value;
                let rm_val = self.col_value(Col::with_mode(c.src, rm_sec, None), rm);
                let rm_lbl = rm_val.and_then(|v| rm.label_for(v)).unwrap_or("");
                let sort_lbl = sort_val.and_then(|sv| rm.label_for(sv)).unwrap_or("sort mode");
                let is_sort = sort_val.is_some() && rm_val == sort_val;
                match col {
                    crate::pages::image_quality::IqCol::Standard if is_sort => {
                        return Some(format!("Inactive here because {} is {sort_lbl}", rm.name));
                    }
                    crate::pages::image_quality::IqCol::Slot1
                    | crate::pages::image_quality::IqCol::Slot2
                        if !is_sort && !rm_lbl.is_empty() =>
                    {
                        return Some(format!("Inactive here because {} is {rm_lbl}", rm.name));
                    }
                    _ => {}
                }
            }
        }
        let fmt_row = iq_file_format_row(iq);
        let fmt_key = fmt_row.and_then(|fr| match col {
            crate::pages::image_quality::IqCol::Standard => fr.standard_key.as_deref(),
            crate::pages::image_quality::IqCol::Slot1 => fr.slot1_key.as_deref(),
            crate::pages::image_quality::IqCol::Slot2 => fr.slot2_key.as_deref(),
        });
        let gate = spec_row.gate.as_deref().unwrap_or("always");
        if let Some(fs) = fmt_key.and_then(|k| self.index_of_key(k)).map(|i| &self.schema.settings[i]) {
            let fsec = if fs.in_sets { c.section } else { 0 };
            let fv = self.col_value(Col::with_mode(c.src, fsec, None), fs);
            let flbl = fv.and_then(|v| fs.label_for(v)).unwrap_or("—");
            let (raw_ok, jh_ok) = iq_row_gates(fmt_row, col, fv);
            if gate == "raw" && !raw_ok {
                return Some(format!("Inactive here because {} is {flbl}", fs.name));
            }
            if matches!(gate, "jh" | "jpeg" | "heif") && !jh_ok {
                return Some(format!("Inactive here because {} is {flbl}", fs.name));
            }
        }
        if matches!(gate, "jpeg" | "heif") {
            if let Some(sw) = iq.jh_switch_key.as_deref().and_then(|k| self.index_of_key(k)).map(|i| &self.schema.settings[i]) {
                let ssec = if sw.in_sets { c.section } else { 0 };
                let sw_v = self.col_value(Col::with_mode(c.src, ssec, None), sw);
                let sw_lbl = sw_v.and_then(|v| sw.label_for(v)).unwrap_or("");
                if let Some(is_heif) = iq_is_heif(iq, sw_v) {
                    if (gate == "jpeg" && is_heif) || (gate == "heif" && !is_heif) {
                        return Some(format!("Inactive here because {} is {sw_lbl}", sw.name));
                    }
                }
            }
        }
        None
    }

    /// Hash key capturing active Compare/Memories gate state across `cols` for `rows_cache`.
    pub(crate) fn compare_active_cache_key(&self, cols: Option<&[Col]>) -> u64 {
        let Some(cols) = cols else { return 0 };
        if !self.compare_active_filter_enabled() {
            return 0;
        }
        let mut h = DefaultHasher::new();
        1u8.hash(&mut h);
        self.compare_iq_cache_key(Some(cols)).hash(&mut h);
        let active_cols = self.active_filter_cols(cols);
        for &c in &active_cols {
            (c.src as u8, c.section, c.mode).hash(&mut h);
            self.col_is_unedited_empty(c).hash(&mut h);
        }
        let codec_headings: Vec<&str> = self.schema.camera.ui.as_ref()
            .map(|u| u.codec_groups.iter().filter_map(|cg| cg.heading.last().map(String::as_str)).collect())
            .unwrap_or_default();
        for heading in &codec_headings {
            let (tagged, keys) = self.active_codec_keys_for_heading(heading, &active_cols);
            tagged.hash(&mut h);
            if tagged {
                let mut sorted: Vec<&str> = keys.iter().map(String::as_str).collect();
                sorted.sort_unstable();
                sorted.hash(&mut h);
            }
        }
        // Hash every parent selector referenced by `under_option` or `camera.ui.parent_gates`.
        let under_opt_rows: std::collections::HashSet<&str> = self.schema.settings.iter()
            .filter(|s| !Self::expert_only(s) && s.under_option.is_some())
            .filter_map(|s| s.row.first().map(String::as_str))
            .collect();
        let ui_parent_keys: std::collections::HashSet<&str> = self.schema.camera.ui.as_ref()
            .map(|u| u.parent_gates.iter().map(|g| g.parent_key.as_str()).collect())
            .unwrap_or_default();
        for p in &self.schema.settings {
            if Self::expert_only(p) || p.values.is_empty() {
                continue;
            }
            let is_under_opt_parent = p.row.len() == 1
                && p.under_option.is_none()
                && under_opt_rows.contains(p.row[0].as_str());
            if is_under_opt_parent || ui_parent_keys.contains(p.key.as_str()) {
                p.key.hash(&mut h);
                for &c in &active_cols {
                    let sec = if p.in_sets { c.section } else { 0 };
                    self.col_value(Col::with_mode(c.src, sec, None), p).hash(&mut h);
                }
            }
        }
        // Hash declared dedup twins so divergent twins never stay collapsed.
        if let Some(twins) = self.schema.camera.ui.as_ref().map(|u| u.dedup_twins.as_slice()) {
            for twin in twins {
                for k in std::iter::once(&twin.primary_key).chain(&twin.duplicate_keys) {
                    if let Some(si) = self.index_of_key(k) {
                        let s = &self.schema.settings[si];
                        s.key.hash(&mut h);
                        for &c in &active_cols {
                            let sec = if s.in_sets { c.section } else { 0 };
                            self.col_value(Col::with_mode(c.src, sec, None), s).hash(&mut h);
                        }
                    }
                }
            }
        }
        // Hash whether any gated global row currently holds an unsaved edit.
        for s in &self.schema.settings {
            if s.area != "global" || Self::expert_only(s) {
                continue;
            }
            let r0 = s.row.first().map(String::as_str).unwrap_or("");
            let is_ui_gated = self.schema.camera.ui.as_ref().is_some_and(|u| {
                u.parent_gates.iter().any(|g| g.matches_child(&s.key))
            });
            if s.under_option.is_some()
                || is_ui_gated
                || codec_headings.contains(&r0)
                || self.is_vertical_orientation_row(s)
            {
                let edited = active_cols.iter().any(|c| {
                    c.editable()
                        && self.doc_for(c.src).is_some_and(|d| Self::setting_changed_in(d, if s.in_sets { c.section } else { 0 }, s))
                });
                if edited {
                    s.key.hash(&mut h);
                }
            }
        }
        h.finish()
    }

    /// Filter out dormant Compare/Memories rows when `Show hidden settings` is unchecked.
    /// Runs AFTER `filter_compare_iq_rows`; strictly preserves `area == "set"` rows and edited rows.
    pub(crate) fn filter_compare_active_rows(&self, rows: &[Row], cols: &[Col]) -> Option<Vec<Row>> {
        if !self.compare_active_filter_enabled() {
            return None;
        }
        let active_cols = self.active_filter_cols(cols);
        if active_cols.is_empty() {
            return None;
        }
        let codec_gates: Vec<(String, (bool, std::collections::HashSet<String>))> = self.schema.camera.ui.as_ref()
            .map(|u| {
                u.codec_groups.iter()
                    .filter_map(|cg| cg.heading.last().cloned())
                    .map(|h| {
                        let g = self.active_codec_keys_for_heading(&h, &active_cols);
                        (h, g)
                    })
                    .collect()
            })
            .unwrap_or_default();

        let row_edited = |linked: &[Setting]| -> bool {
            active_cols.iter().any(|c| {
                c.editable()
                    && self.doc_for(c.src).is_some_and(|doc| {
                        linked
                            .iter()
                            .any(|ls| Self::setting_changed_in(doc, if ls.in_sets { c.section } else { 0 }, ls))
                    })
            })
        };

        let twin_primary: std::collections::HashMap<&str, &Setting> = self.schema.camera.ui.as_ref()
            .map(|u| {
                let mut m = std::collections::HashMap::new();
                for twin in &u.dedup_twins {
                    if let Some(pi) = self.index_of_key(&twin.primary_key) {
                        let primary = &self.schema.settings[pi];
                        for dk in &twin.duplicate_keys {
                            m.insert(dk.as_str(), primary);
                        }
                    }
                }
                m
            })
            .unwrap_or_default();

        let keep_row = |r: &Row| -> bool {
            let def = self.def_of(&r.2[0]);
            if r.2.iter().any(|ls| self.def_of(ls).area == "set") || row_edited(&r.2) {
                return true;
            }
            let r0 = def.row.first().map(String::as_str).unwrap_or("");
            if let Some((_, (tagged, allowed))) = codec_gates.iter().find(|(h, _)| h == r0) {
                if *tagged && !allowed.contains(&def.key) {
                    return false;
                }
            }
            let canon = self.main_of(def).unwrap_or(def);
            if let Some(primary) = twin_primary.get(canon.key.as_str()) {
                let same_in_all = active_cols.iter().all(|&c| {
                    let d_sec = if canon.in_sets { c.section } else { 0 };
                    let p_sec = if primary.in_sets { c.section } else { 0 };
                    self.col_value(Col::with_mode(c.src, d_sec, None), canon)
                        == self.col_value(Col::with_mode(c.src, p_sec, None), primary)
                });
                if same_in_all {
                    return false;
                }
            }
            // Keep `def` if active in at least one active column.
            active_cols
                .iter()
                .any(|&c| self.parent_inactive_reason_in(cols, c, def).is_none())
        };

        if rows.iter().all(keep_row) {
            None
        } else {
            Some(rows.iter().filter(|r| keep_row(r)).cloned().collect())
        }
    }

    // --- Cross-file My Menu append-to-bottom & whole-My Menu copy ---

    /// Read all My Menu pages for `src` (`sections[0]`), checking scalar array storage.
    pub(crate) fn mymenu_pages_for(&self, src: Src) -> Option<Vec<Vec<i64>>> {
        let mm = self.schema.camera.my_menu.as_ref().filter(|m| !m.records.is_empty())?;
        let set = self.set_for(src)?;
        let sec = set.sections.first()?;
        let mut pages: Vec<Vec<i64>> = mm
            .records
            .iter()
            .map(|&id| {
                let r = sec.get(id).filter(|r| r.count > 0 && matches!(r.elem_size, 1 | 2 | 4 | 8))?;
                Some((0..r.count).map(|i| r.get(Some(i)).unwrap_or(mm.empty)).collect())
            })
            .collect::<Option<Vec<_>>>()?;
        for &(s, p, i, code) in self.copy_txn.mymenu_staged.borrow().iter() {
            if s == src {
                if let Some(slot) = pages.get_mut(p).and_then(|pg| pg.get_mut(i)) {
                    *slot = code;
                }
            }
        }
        Some(pages)
    }

    /// Find `(page, item)` holding `code` inside `src`'s My Menu.
    pub(crate) fn mymenu_find_in(&self, src: Src, code: i64) -> Option<(usize, usize)> {
        let pages = self.mymenu_pages_for(src)?;
        pages
            .iter()
            .enumerate()
            .find_map(|(p, page)| page.iter().position(|&c| c == code).map(|i| (p, i)))
    }

    /// First append slot at the bottom of `src`'s My Menu (after the last occupied item if space remains on a later
    /// page, else first empty slot in page order so pages stay packed with zero gaps).
    pub(crate) fn mymenu_append_slot_in(&self, src: Src) -> Option<(usize, usize)> {
        let mm = self.schema.camera.my_menu.as_ref()?;
        let pages = self.mymenu_pages_for(src)?;
        let used = pages.iter().flatten().filter(|&&c| c != mm.empty).count();
        let max = if mm.max_items > 0 {
            mm.max_items
        } else {
            pages.iter().map(Vec::len).sum()
        };
        if used >= max {
            return None;
        }
        // Scan backward to place immediately after the last non-empty item when possible.
        let mut last_used: Option<(usize, usize)> = None;
        for (p, page) in pages.iter().enumerate() {
            for (i, &c) in page.iter().enumerate() {
                if c != mm.empty {
                    last_used = Some((p, i));
                }
            }
        }
        if let Some((lp, li)) = last_used {
            let mut next_p = lp;
            let mut next_i = li + 1;
            while next_p < pages.len() {
                while next_i < pages[next_p].len() {
                    if pages[next_p][next_i] == mm.empty {
                        return Some((next_p, next_i));
                    }
                    next_i += 1;
                }
                next_p += 1;
                next_i = 0;
            }
        }
        for (p, page) in pages.iter().enumerate() {
            if let Some(i) = page.iter().position(|&c| c == mm.empty) {
                return Some((p, i));
            }
        }
        None
    }

    /// Whether a single-row cross-file Live->Live My Menu copy from `from` to `to` can append `s`'s item to the
    /// bottom of `to`'s My Menu. Returns `Ok((page, item, record_id, slot_idx, code))` or `Err(plain_reason)`.
    pub(crate) fn mymenu_copy_item_plan(
        &self,
        from: Col,
        to: Col,
        s: &Setting,
    ) -> Result<(usize, usize, u16, u16, i64), String> {
        let mm = self
            .schema
            .camera
            .my_menu
            .as_ref()
            .ok_or_else(|| "This camera has no My Menu.".to_string())?;
        let name = self.schema.camera.text.my_menu_name();
        let Some(code) = self.col_value(from, s) else {
            return Err(format!("No {name} item stored here."));
        };
        if code == mm.empty {
            return Err("This slot is empty.".to_string());
        }
        if let Some((p, i)) = self.mymenu_find_in(to.src, code) {
            let lbl = s.label_for(code).unwrap_or("This item");
            return Err(format!(
                "{lbl} is already in {name} (page {}, item {})",
                p + 1,
                i + 1
            ));
        }
        let Some((p, i)) = self.mymenu_append_slot_in(to.src) else {
            return Err(format!("{name} is full."));
        };
        let rec_id = *mm
            .records
            .get(p)
            .ok_or_else(|| format!("{name} has no page {}.", p + 1))?;
        Ok((p, i, rec_id, i as u16, code))
    }

    /// Atomically copy all My Menu pages (`mm.records`) 1:1 from `from.src` Live to `to.src` Live.
    pub(crate) fn copy_whole_mymenu(&self, from: Col, to: Col) -> Vec<Action> {
        if !to.editable() || !self.editable_src(to.src) || from.src == to.src || from.section != 0 || to.section != 0 {
            return Vec::new();
        }
        let Some(mm) = self.schema.camera.my_menu.as_ref() else {
            return Vec::new();
        };
        let (Some(src_pages), Some(dst_pages)) = (self.mymenu_pages_for(from.src), self.mymenu_pages_for(to.src)) else {
            return Vec::new();
        };
        let wrap = |a: Action| {
            if to.src == Src::B {
                Action::For(Src::B, Box::new(a))
            } else {
                a
            }
        };
        let mut actions = Vec::new();
        for (p, &rec_id) in mm.records.iter().enumerate() {
            let (Some(sp), Some(dp)) = (src_pages.get(p), dst_pages.get(p)) else {
                continue;
            };
            let len = sp.len().min(dp.len());
            for i in 0..len {
                if sp[i] != dp[i] {
                    actions.push(wrap(Action::Set(0, (rec_id, Some(i as u16)), sp[i])));
                }
            }
        }
        actions
    }

    /// True when `s` is a per-body identity or meter-calibration setting preserved by default during Copy ALL.
    pub(crate) fn is_per_body_setting(s: &Setting) -> bool {
        !Self::expert_only(s) && s.per_body
    }

    /// Inline status reminder when copying/registering into a memory slot still marked `Empty` (`Not set up on camera`).
    pub(crate) fn empty_dest_reminder(&self, to: Col) -> Option<String> {
        if to.section > 0 && self.section_memory_empty(to.src, to.section) {
            let via = self.memory_register_breadcrumb()
                .map(|p| format!(" via {p}"))
                .unwrap_or_default();
            Some(format!(
                "Note: {} is not set up on the camera yet — save to it once on the camera{via}.",
                self.col_name(to)
            ))
        } else {
            None
        }
    }

    /// Copy all non-expert settings across every camera menu (plus whole My Menu on Live↔Live cross-file copies),
    /// optionally preserving per-body `Set File Name`, `Title Name`, and `Exposure Std. Adjust`.
    pub(crate) fn copy_all_across_menus(
        &self,
        from: Col,
        to: Col,
        include_per_body: bool,
    ) -> (Vec<Action>, usize, usize) {
        if !to.editable() || !self.editable_src(to.src) || from == to {
            return (Vec::new(), 0, 0);
        }
        let cross_file = from.src != to.src;
        let skip_per_body = cross_file && !include_per_body;
        let cols_pair = [from, to];
        let all_rows = self.compare_all_rows_unfiltered(&cols_pair);
        self.copying_over(all_rows.iter());
        let mut actions = Vec::new();
        let mut copied_rows = 0usize;
        let mut skipped_per_body = 0usize;
        let mut seen_mm = false;
        for (_, _, linked) in all_rows.iter() {
            if self.is_mymenu_place(self.def_of(&linked[0])) {
                if cross_file && from.section == 0 && to.section == 0 && !seen_mm {
                    seen_mm = true;
                    let mm_acts = self.copy_whole_mymenu(from, to);
                    if !mm_acts.is_empty() {
                        copied_rows += 1;
                    }
                    actions.extend(mm_acts);
                }
                continue;
            }
            if skip_per_body && linked.iter().any(|s| Self::is_per_body_setting(self.def_of(s))) {
                skipped_per_body += 1;
                continue;
            }
            let row_acts = self.copy_row(linked, from, to);
            if !row_acts.is_empty() {
                copied_rows += 1;
            }
            actions.extend(row_acts);
        }
        // Ensure destination `r.main` stays aligned with destination's saved live mode on cross-menu copies.
        self.pin_families_for((from.src == to.src).then_some(from.section), to, &mut actions);
        (actions, copied_rows, skipped_per_body)
    }
}

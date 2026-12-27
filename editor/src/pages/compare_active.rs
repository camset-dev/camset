//! Unified active-row filtering, per-cell dimming, and active-gate caching for Compare and Memories.
//!
//! When `Show hidden settings` is unchecked in Camera Layout mode:
//! - Pure per-row predicates depend only on `self.def_of(&r.2[0])` and `cols` (never on `BarKey`),
//!   preserving `BarKey::Main ⊆ BarKey::All` and `⋃ Tab ∪ MyMenu == All`.
//! - `area == "set"` rows are never dropped (their inactive cells are dimmed instead).
//! - Any row with an unsaved edit in any column of `cols` is always kept visible.

use crate::pages::image_quality::{
    bind_missing_movie_rec_codec, classify_codec_row, CodecEntry, CodecKind, CodecRowKind,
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
        if orig.records.len() != cur.records.len() {
            return true;
        }
        orig.records.iter().any(|orec| cur.get(orec.id).is_none_or(|crec| crec.value != orec.value))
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
            .filter(|c| self.set_for(c.src).is_some() && c.section < self.n_sections_for(c.src))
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

    /// Resolve the active codec heading (`"Movie Settings"`, `"S&Q Settings"`, `"Time-lapse Settings"`)
    /// and allowed setting keys across `cols` when that heading has codec-tagged rows.
    /// Returns `(has_tagged, active_keys)`.
    pub(crate) fn active_codec_keys_for_heading(
        &self,
        heading: &str,
        cols: &[Col],
    ) -> (bool, std::collections::HashSet<String>) {
        let mut allowed = std::collections::HashSet::new();
        let Some(ff_s) = self.schema.settings.iter().find(|s| {
            s.placed()
                && !Self::expert_only(s)
                && s.row.as_slice() == ["File Format"]
                && s.values.iter().any(|(_, l)| l.contains("XAVC"))
        }) else {
            return (false, allowed);
        };
        let mut codecs: Vec<String> = ff_s
            .values
            .iter()
            .map(|(_, l)| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        codecs.sort_by_key(|c| std::cmp::Reverse(c.len()));
        codecs.dedup();
        if codecs.is_empty() {
            return (false, allowed);
        }
        let kind = match heading {
            "S&Q Settings" => CodecKind::Sq,
            "Time-lapse Settings" => CodecKind::Timelapse,
            _ => CodecKind::Movie,
        };
        let mut entries: Vec<CodecEntry> = Vec::new();
        for (idx, s) in self.schema.settings.iter().enumerate() {
            if Self::expert_only(s) || s.row.first().map(String::as_str) != Some(heading) {
                continue;
            }
            let (rkind, codec, rate_tokens, derived) = classify_codec_row(s.name.trim(), s, &codecs);
            entries.push(CodecEntry {
                row_idx: idx,
                kind: rkind,
                codec,
                rate_tokens,
                derived,
            });
        }
        if entries.is_empty() {
            return (false, allowed);
        }
        bind_missing_movie_rec_codec(&mut entries, &codecs, kind);
        let has_tagged_rec = entries.iter().any(|e| e.kind == CodecRowKind::RecFrameRate && e.codec.is_some());
        let has_tagged_rs = entries.iter().any(|e| e.kind == CodecRowKind::RecordSetting && e.codec.is_some());
        if !has_tagged_rec && !has_tagged_rs {
            return (false, allowed);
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
        for e in &entries {
            if matches!(e.kind, CodecRowKind::IntervalTime | CodecRowKind::Other) {
                allowed.insert(self.schema.settings[e.row_idx].key.clone());
            }
        }
        for &c in &active_cols {
            let ff_sec = if ff_s.in_sets { c.section } else { 0 };
            let active_codec = self
                .col_value(Col::with_mode(c.src, ff_sec, None), ff_s)
                .and_then(|v| ff_s.label_for(v))
                .map(str::trim)
                .filter(|l| !l.is_empty() && *l != "—");
            let Some(codec_lbl) = active_codec else {
                // Unknown codec in this column: keep all non-derived rows so nothing hides by mistake.
                for e in &entries {
                    if !e.derived {
                        allowed.insert(self.schema.settings[e.row_idx].key.clone());
                    }
                }
                continue;
            };
            let rec_rate_entry = if !has_tagged_rec {
                entries.iter().find(|e| e.kind == CodecRowKind::RecFrameRate && !e.derived)
            } else {
                entries
                    .iter()
                    .find(|e| e.kind == CodecRowKind::RecFrameRate && !e.derived && e.codec.as_deref() == Some(codec_lbl))
            };
            if let Some(e) = rec_rate_entry {
                allowed.insert(self.schema.settings[e.row_idx].key.clone());
            }
            let cap_entry = entries
                .iter()
                .find(|e| e.kind == CodecRowKind::CaptureFrameRate && e.codec.as_deref() == Some(codec_lbl))
                .or_else(|| entries.iter().find(|e| e.kind == CodecRowKind::CaptureFrameRate && e.codec.is_none()));
            if let Some(e) = cap_entry {
                allowed.insert(self.schema.settings[e.row_idx].key.clone());
            }
            let rec_rate_label = rec_rate_entry.map(|e| {
                let rs = &self.schema.settings[e.row_idx];
                let rsec = if rs.in_sets { c.section } else { 0 };
                Self::describe(rs, self.col_value(Col::with_mode(c.src, rsec, None), rs))
            });
            let (pri_tok, fallback_tok) = rec_rate_label
                .as_deref()
                .map_or((None, None), crate::pages::image_quality::rate_candidates_pub);
            let match_codec_rs: Vec<&CodecEntry> = if !has_tagged_rs {
                entries.iter().filter(|e| e.kind == CodecRowKind::RecordSetting).collect()
            } else {
                entries
                    .iter()
                    .filter(|e| e.kind == CodecRowKind::RecordSetting && e.codec.as_deref() == Some(codec_lbl))
                    .collect()
            };
            let active_rs = if !has_tagged_rs {
                match_codec_rs.first().copied()
            } else if !match_codec_rs.is_empty() {
                pri_tok
                    .and_then(|tok| match_codec_rs.iter().find(|e| e.rate_tokens.iter().any(|t| t == tok)).copied())
                    .or_else(|| {
                        fallback_tok.and_then(|tok| {
                            match_codec_rs.iter().find(|e| e.rate_tokens.iter().any(|t| t == tok)).copied()
                        })
                    })
                    .or_else(|| entries.iter().find(|e| e.kind == CodecRowKind::RecordSetting && e.codec.is_none()))
            } else {
                None
            };
            if let Some(e) = active_rs {
                allowed.insert(self.schema.settings[e.row_idx].key.clone());
            }
        }
        (true, allowed)
    }

    /// True when the named codec heading has codec-tagged rows in the current schema.
    pub(crate) fn codec_heading_is_tagged(&self, heading: &str) -> bool {
        let Some(ff_s) = self.schema.settings.iter().find(|s| {
            s.placed()
                && !Self::expert_only(s)
                && s.row.as_slice() == ["File Format"]
                && s.values.iter().any(|(_, l)| l.contains("XAVC"))
        }) else {
            return false;
        };
        let mut codecs: Vec<String> = ff_s
            .values
            .iter()
            .map(|(_, l)| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        codecs.sort_by_key(|c| std::cmp::Reverse(c.len()));
        codecs.dedup();
        if codecs.is_empty() {
            return false;
        }
        self.schema.settings.iter().any(|s| {
            !Self::expert_only(s)
                && s.row.first().map(String::as_str) == Some(heading)
                && {
                    let (rkind, codec, _, _) = classify_codec_row(s.name.trim(), s, &codecs);
                    codec.is_some() && matches!(rkind, CodecRowKind::RecFrameRate | CodecRowKind::RecordSetting)
                }
        })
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

    /// Evaluate whether `Picture Profile` is active (`!= "Off"`) in column `c`.
    fn picture_profile_active_in(&self, cols: &[Col], c: Col) -> Option<String> {
        let pps: Vec<&Setting> = self
            .schema
            .settings
            .iter()
            .filter(|p| {
                !Self::expert_only(p)
                    && p.row.as_slice() == ["Picture Profile"]
                    && p.under_option.is_none()
                    && !p.values.is_empty()
            })
            .collect();
        if pps.is_empty() {
            return None;
        }
        let c_menu = self.col_effective_menu(c);
        let any_mode = self.any_mode_col(cols);
        for p in pps {
            let rec = if any_mode {
                self.col_record(cols, c, p)
            } else if let Some(m) = c_menu {
                self.mode_record_in(c.src, c.section, p, m)
            } else {
                p
            };
            let sec = if rec.in_sets { c.section } else { 0 };
            if let Some(lbl) = self
                .col_value(Col::with_mode(c.src, sec, None), rec)
                .and_then(|v| rec.label_for(v))
            {
                let low = lbl.trim().to_ascii_lowercase();
                if !low.is_empty() && low != "off" && low != "—" {
                    return Some(lbl.trim().to_string());
                }
            }
        }
        None
    }

    /// Check whether a single `area == "global"` setting `def` is active inside column `c`, returning
    /// `Some(plain_reason)` when column `c`'s parent selector makes it dormant.
    fn parent_inactive_reason_in(&self, cols: &[Col], c: Col, def: &Setting) -> Option<String> {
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

        // 1. Creative Look sub-parameters are inactive whenever Picture Profile is not Off.
        if r0 == "Creative Look" && def.under_option.is_some() {
            if let Some(pp) = self.picture_profile_active_in(cols, c) {
                return Some(format!("Inactive here because Picture Profile is {pp}"));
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

        // 3. Interval Shoot Func. children (other than the master toggle).
        if r0 == "Interval Shoot Func." && def.row.len() >= 2 && def.row[1] != "Interval Shooting" {
            if let Some(toggle) = self.schema.settings.iter().find(|p| {
                !Self::expert_only(p)
                    && p.row.as_slice() == ["Interval Shoot Func.", "Interval Shooting"]
                    && !p.values.is_empty()
            }) {
                if let Some(lbl) = read_lbl(toggle) {
                    if lbl.eq_ignore_ascii_case("off") {
                        return Some("Inactive here because Interval Shooting is Off".into());
                    }
                }
            }
        }

        // 4. BULB Timer Settings children (other than the master toggle).
        if r0 == "BULB Timer Settings" && def.row.len() >= 2 && def.row[1] != "BULB Timer" {
            if let Some(toggle) = self.schema.settings.iter().find(|p| {
                !Self::expert_only(p)
                    && p.row.as_slice() == ["BULB Timer Settings", "BULB Timer"]
                    && !p.values.is_empty()
            }) {
                if let Some(lbl) = read_lbl(toggle) {
                    if lbl.eq_ignore_ascii_case("off") {
                        return Some("Inactive here because BULB Timer is Off".into());
                    }
                }
            }
        }

        // 5. Reg. Flash Shooting Set children gated on Shutter Speed Range / ISO toggles.
        if r0 == "Reg. Flash Shooting Set" && def.row.len() >= 2 {
            let sub = def.row[1].as_str();
            let toggle_match = if sub == "Shutter Speed Range" {
                Some("Shutter Speed Range")
            } else if sub == "ISO" {
                Some("ISO")
            } else {
                None
            };
            if let Some(tm) = toggle_match {
                if let Some(toggle) = self.schema.settings.iter().find(|p| {
                    !Self::expert_only(p)
                        && p.row.as_slice() == ["Reg. Flash Shooting Set"]
                        && p.name.to_ascii_lowercase().contains(&tm.to_ascii_lowercase())
                        && !p.values.is_empty()
                }) {
                    if let Some(lbl) = read_lbl(toggle) {
                        let low = lbl.to_ascii_lowercase();
                        if low == "off" || low == "not ticked" || low == "unchecked" || low == "no" {
                            return Some(format!("Inactive here because {tm} is {lbl}"));
                        }
                    }
                }
            }
        }

        // 6. Reg. Custom Shoot Set override value rows gated on their matching `: registered` toggle.
        if r0 == "Reg. Custom Shoot Set" && !Self::is_registered_toggle(def) {
            if let Some(toggle) = self.matching_hold_registered_toggle(def) {
                if let Some(lbl) = read_lbl(toggle) {
                    let low = lbl.to_ascii_lowercase();
                    if low == "off" || low == "not ticked" || low == "unchecked" || low == "no" || low == "not registered" {
                        return Some("Inactive here because this Recall Custom hold override is not ticked".into());
                    }
                }
            }
        }

        // 7. Switch V/H AF Area vertical orientation rows.
        if Self::is_vertical_orientation_row(def) {
            if let Some(sw) = self.schema.settings.iter().find(|p| {
                !Self::expert_only(p) && p.row.as_slice() == ["Switch V/H AF Area"] && !p.values.is_empty()
            }) {
                if let Some(lbl) = read_lbl(sw) {
                    if lbl.eq_ignore_ascii_case("off") {
                        return Some("Inactive here because Switch V/H AF Area is Off".into());
                    }
                }
            }
        }

        None
    }

    fn is_registered_toggle(s: &Setting) -> bool {
        let low = s.name.to_ascii_lowercase();
        low.contains(": registered") || (low.starts_with("recall custom hold") && low.ends_with("registered"))
    }

    fn matching_hold_registered_toggle<'a>(&'a self, def: &'a Setting) -> Option<&'a Setting> {
        let base_low = def.name.trim().to_ascii_lowercase();
        let hold_row = def.row.as_slice();
        self.schema.settings.iter().find(|p| {
            !Self::expert_only(p)
                && p.row.as_slice() == hold_row
                && Self::is_registered_toggle(p)
                && {
                    let pn = p.name.trim().to_ascii_lowercase();
                    let stripped = pn
                        .strip_suffix(": registered")
                        .or_else(|| pn.strip_suffix(" registered"))
                        .unwrap_or(&pn)
                        .trim();
                    let stripped = stripped
                        .strip_prefix("recall custom hold:")
                        .unwrap_or(stripped)
                        .trim();
                    !stripped.is_empty() && (stripped == base_low || base_low.starts_with(stripped))
                }
        })
    }

    fn is_vertical_orientation_row(def: &Setting) -> bool {
        let low = def.name.to_ascii_lowercase();
        low.contains("grip up")
            || low.contains("grip down")
            || low.contains("90 degrees")
            || low.contains("270 degrees")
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
            return Some(Self::EMPTY_MEMORY_SLOT_TIP.to_string());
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
        if def.row.first().map(String::as_str) != Some("Image Quality Settings") {
            return None;
        }
        let (prefix, col, _) = crate::pages::image_quality::parse_iq_setting_name(&def.name, def)?;
        if self.schema_has_dual_slot_iq() {
            if let Some(rm) = self.find_stills_recording_media() {
                let rm_sec = if rm.in_sets { c.section } else { 0 };
                let rm_lbl = self
                    .col_value(Col::with_mode(c.src, rm_sec, None), rm)
                    .and_then(|v| rm.label_for(v))
                    .unwrap_or("");
                let is_sort = rm_lbl == "Sort Recording";
                match col {
                    crate::pages::image_quality::IqCol::Standard if is_sort => {
                        return Some("Inactive here because Recording Media is Sort Recording".into());
                    }
                    crate::pages::image_quality::IqCol::Slot1
                    | crate::pages::image_quality::IqCol::Slot2
                        if !is_sort && !rm_lbl.is_empty() =>
                    {
                        return Some(format!("Inactive here because Recording Media is {rm_lbl}"));
                    }
                    _ => {}
                }
            }
        }
        let fmt_s = self.schema.settings.iter().find(|cand| {
            !Self::expert_only(cand)
                && cand.row.first().map(String::as_str) == Some("Image Quality Settings")
                && crate::pages::image_quality::parse_iq_name(&cand.name, cand)
                    .is_some_and(|(cp, cc)| cc == col && cp.eq_ignore_ascii_case("File Format"))
        });
        let p_low = prefix.to_ascii_lowercase();
        if let Some(fs) = fmt_s {
            let fsec = if fs.in_sets { c.section } else { 0 };
            let flbl = self
                .col_value(Col::with_mode(c.src, fsec, None), fs)
                .and_then(|v| fs.label_for(v))
                .unwrap_or("—");
            let (raw_ok, jh_ok) = crate::pages::image_quality::format_gating_for_label(flbl);
            if p_low.contains("raw") && !raw_ok {
                return Some(format!("Inactive here because File Format is {flbl}"));
            }
            if (p_low.contains("quality") || p_low.contains("image size")) && !jh_ok {
                return Some(format!("Inactive here because File Format is {flbl}"));
            }
        }
        if p_low.starts_with("jpeg ") || p_low.starts_with("heif ") {
            if let Some(sw) = self.schema.settings.iter().find(|cand| {
                !Self::expert_only(cand)
                    && cand.row.as_slice() == ["JPEG/HEIF Switch"]
                    && cand.values.iter().any(|(_, l)| l.to_ascii_uppercase().starts_with("HEIF"))
            }) {
                let ssec = if sw.in_sets { c.section } else { 0 };
                let sw_lbl = self
                    .col_value(Col::with_mode(c.src, ssec, None), sw)
                    .and_then(|v| sw.label_for(v))
                    .unwrap_or("");
                let is_heif = sw_lbl.to_ascii_uppercase().starts_with("HEIF");
                if p_low.starts_with("jpeg ") && is_heif {
                    return Some("Inactive here because JPEG/HEIF Switch is HEIF".into());
                }
                if p_low.starts_with("heif ") && !sw_lbl.is_empty() && !is_heif {
                    return Some("Inactive here because JPEG/HEIF Switch is JPEG".into());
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
        for heading in ["Movie Settings", "S&Q Settings", "Time-lapse Settings"] {
            let (tagged, keys) = self.active_codec_keys_for_heading(heading, &active_cols);
            tagged.hash(&mut h);
            if tagged {
                let mut sorted: Vec<&str> = keys.iter().map(String::as_str).collect();
                sorted.sort_unstable();
                sorted.hash(&mut h);
            }
        }
        // Hash every parent selector value referenced by `under_option`, `Picture Profile`, or toggle gates.
        for p in &self.schema.settings {
            if Self::expert_only(p) || p.values.is_empty() {
                continue;
            }
            let r0 = p.row.first().map(String::as_str).unwrap_or("");
            let is_gate = (p.row.len() == 1
                && p.under_option.is_none()
                && matches!(
                    r0,
                    "Picture Profile"
                        | "Creative Look"
                        | "White Balance"
                        | "Drive Mode"
                        | "Bracket Settings"
                        | "Zebra Level"
                        | "Metering Mode"
                        | "ISO AUTO Min. SS"
                        | "Soft Skin Effect"
                        | "D-Range Optimizer"
                        | "Framing Stabilizer"
                        | "Pixel Shift Multi Shoot."
                        | "Self-timer Type"
                        | "Touch Panel Settings"
                        | "Shooting Screen"
                        | "Reg. Flash Shooting Set"
                        | "Switch V/H AF Area"
                ))
                || (p.row.as_slice() == ["Interval Shoot Func.", "Interval Shooting"]
                    || p.row.as_slice() == ["BULB Timer Settings", "BULB Timer"])
                || (r0 == "Reg. Custom Shoot Set" && Self::is_registered_toggle(p));
            if is_gate {
                p.key.hash(&mut h);
                for &c in &active_cols {
                    let sec = if p.in_sets { c.section } else { 0 };
                    self.col_value(Col::with_mode(c.src, sec, None), p).hash(&mut h);
                }
            }
        }
        // Hash global WB fine-tune twin values across active_cols so divergent twins never stay collapsed.
        for s in &self.schema.settings {
            if s.area == "global"
                && !Self::expert_only(s)
                && s.group == "White Balance"
                && s.name.starts_with("WB fine-tune")
            {
                s.key.hash(&mut h);
                for &c in &active_cols {
                    let sec = if s.in_sets { c.section } else { 0 };
                    self.col_value(Col::with_mode(c.src, sec, None), s).hash(&mut h);
                }
            }
        }
        // Hash whether any gated global row currently holds an unsaved edit.
        for s in &self.schema.settings {
            if s.area != "global" || Self::expert_only(s) {
                continue;
            }
            let r0 = s.row.first().map(String::as_str).unwrap_or("");
            if s.under_option.is_some()
                || matches!(
                    r0,
                    "Movie Settings"
                        | "S&Q Settings"
                        | "Time-lapse Settings"
                        | "Interval Shoot Func."
                        | "BULB Timer Settings"
                        | "Reg. Flash Shooting Set"
                        | "Reg. Custom Shoot Set"
                )
                || Self::is_vertical_orientation_row(s)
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
        let movie_c = self.active_codec_keys_for_heading("Movie Settings", &active_cols);
        let sq_c = self.active_codec_keys_for_heading("S&Q Settings", &active_cols);
        let tl_c = self.active_codec_keys_for_heading("Time-lapse Settings", &active_cols);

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

        // Precompute duplicate-named global WB fine-tune twins; only collapse duplicates holding identical values.
        let mut wb_primary: std::collections::HashMap<(String, String, String), &Setting> = Default::default();
        for s in &self.schema.settings {
            if s.area == "global"
                && !Self::expert_only(s)
                && s.group == "White Balance"
                && s.name.starts_with("WB fine-tune")
            {
                wb_primary
                    .entry((s.tab.clone(), s.group.clone(), s.name.clone()))
                    .or_insert(s);
            }
        }

        let keep_row = |r: &Row| -> bool {
            let def = self.def_of(&r.2[0]);
            if r.2.iter().any(|ls| self.def_of(ls).area == "set") || row_edited(&r.2) {
                return true;
            }
            let r0 = def.row.first().map(String::as_str).unwrap_or("");
            match r0 {
                "Movie Settings" if movie_c.0 => {
                    if !movie_c.1.contains(&def.key) {
                        return false;
                    }
                }
                "S&Q Settings" if sq_c.0 => {
                    if !sq_c.1.contains(&def.key) {
                        return false;
                    }
                }
                "Time-lapse Settings" if tl_c.0 && !tl_c.1.contains(&def.key) => {
                    return false;
                }
                _ => {}
            }
            if def.area == "global"
                && def.group == "White Balance"
                && def.name.starts_with("WB fine-tune")
            {
                let id = (def.tab.clone(), def.group.clone(), def.name.clone());
                if let Some(primary) = wb_primary.get(&id) {
                    if def.key != primary.key {
                        let same_in_all = active_cols.iter().all(|&c| {
                            let d_sec = if def.in_sets { c.section } else { 0 };
                            let p_sec = if primary.in_sets { c.section } else { 0 };
                            self.col_value(Col::with_mode(c.src, d_sec, None), def)
                                == self.col_value(Col::with_mode(c.src, p_sec, None), primary)
                        });
                        if same_in_all {
                            return false;
                        }
                    }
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

    /// True when `s` is a per-body ID or factory meter-calibration setting that cross-file `Copy ALL settings`
    /// preserves by default (`Set File Name`, `Title Name`, `Exposure Std. Adjust`).
    pub(crate) fn is_per_body_setting(s: &Setting) -> bool {
        if Self::expert_only(s) {
            return false;
        }
        let r0 = s.row.first().map(String::as_str).unwrap_or("");
        if r0 == "Exposure Std. Adjust" {
            return true;
        }
        if s.row.as_slice() == ["File/Folder Settings", "Set File Name"]
            || s.row.as_slice() == ["File Settings", "Title Name Settings"]
        {
            return true;
        }
        s.name.eq_ignore_ascii_case("File Name (prefix)") || s.name.eq_ignore_ascii_case("Title Name")
    }

    /// Inline status reminder when copying/registering into a memory slot still marked `Empty` (`Not set up on camera`).
    pub(crate) fn empty_dest_reminder(&self, to: Col) -> Option<String> {
        if to.section > 0 && self.section_memory_empty(to.src, to.section) {
            Some(format!(
                "Note: {} is not set up on the camera yet — save to it once on the camera via MENU → Shooting → Shooting Mode → Camera Set. Memory.",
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

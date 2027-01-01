//! The Memories page: mode-specific memory banks (Memories 1–3, Movie, S&Q, Time-lapse),
//! side-by-side mode comparison (e.g. Stills vs Movie), top slot summary strip, category filter
//! chips, dedicated `⇄` transfer gutters, and click-to-edit on every cell.

use crate::*;
use egui_extras::{Column, TableBuilder};

/// Which bank or mode comparison the Memories page is currently displaying.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) enum MemBank {
    #[default]
    Dial,
    Mode(String),
}

/// One headline item inside a top summary card for a memory slot.
#[derive(Clone)]
pub(crate) struct MemorySummaryItem {
    pub(crate) caption: String,
    pub(crate) text: String,
    pub(crate) differs: bool,
    pub(crate) edited: bool,
}

/// Compact summary card for one displayed memory column (camera HUD hero + 2-column grid).
#[derive(Clone)]
pub(crate) struct MemorySummaryCard {
    pub(crate) section: usize,
    pub(crate) name: String,
    pub(crate) short: String,
    pub(crate) empty: bool,
    pub(crate) diff_count: usize,
    pub(crate) edited_count: usize,
    pub(crate) shoot_mode: Option<MemorySummaryItem>,
    pub(crate) exposure: Vec<MemorySummaryItem>,
    pub(crate) hud: Vec<MemorySummaryItem>,
}

fn short_mode_code(label: &str) -> String {
    let clean = label.split_once(": ").map_or(label.trim(), |(_, r)| r.trim());
    if clean.is_empty() || clean == "—" {
        return "—".into();
    }
    let low = clean.to_ascii_lowercase();
    if low == "p" || low.contains("program") {
        "P".into()
    } else if low == "a" || low.contains("aperture") {
        "A".into()
    } else if low == "s" || low.contains("shutter") {
        "S".into()
    } else if low == "m" || low.contains("manual") {
        "M".into()
    } else if low.contains("flexible") {
        "Flex".into()
    } else if low.contains("auto") || low == "ia" || low == "ia+" {
        "AUTO".into()
    } else if low.contains("scene") {
        "SCN".into()
    } else if low.contains("s&q") || low.contains("slow") {
        "S&Q".into()
    } else if low.contains("time-lapse") || low.contains("interval") {
        "T-L".into()
    } else if low.contains("movie") {
        "Movie".into()
    } else if clean.chars().count() <= 6 {
        clean.to_string()
    } else {
        clean.chars().take(5).collect()
    }
}

fn format_aperture_val(s: &Setting, val: Option<i64>) -> String {
    let Some(v) = val else { return "—".into(); };
    if let Some(lbl) = s.label_for(v) {
        return lbl.to_string();
    }
    if let Some(txt) = App::photographer_number(s, v) {
        return txt;
    }
    if v <= 0 {
        return "—".into();
    }
    v.to_string()
}

enum MemTableCol {
    Data(usize),
    Gutter {
        left: usize,
        right: usize,
        label: String,
        hover: String,
    },
}

struct MemoriesLayout {
    table_cols: Vec<MemTableCol>,
    data_sections: Vec<usize>,
    #[cfg(test)]
    shown_pairs: Vec<(usize, usize)>,
}

impl App {
    /// Whether this camera definition and open file expose memory slots.
    pub(crate) fn has_memories(&self) -> bool {
        !self.dial_sets().is_empty()
    }

    /// Whether `label` is a camera menu row (`memory_menu_rows` or `text.memory_register_menu`) that opens Memories directly.
    pub(crate) fn is_memory_register_label(&self, label: &str) -> bool {
        if !self.has_memories() {
            return false;
        }
        if self.schema.camera.text.memory_register_menu.as_deref().filter(|t| !t.is_empty()) == Some(label) {
            return true;
        }
        self.schema.camera.ui.as_ref().is_some_and(|u| u.memory_menu_rows.iter().any(|r| r == label))
    }

    /// Heading of the memories page, e.g. "Memories 1, 2, 3": the definition's words (`text.memories_title`), "{list}"
    /// standing for the dial's memories.
    pub(crate) fn memories_title(&self) -> String {
        let list = self.dial_sets().iter().map(|m| m.to_string()).collect::<Vec<_>>().join(", ");
        let title = self.schema.camera.text.memories_title.as_deref().filter(|t| !t.is_empty()).unwrap_or("Memories {list}");
        let out = title.replace("{list}", &list).trim().to_string();
        if out.is_empty() { "Memories".into() } else { out }
    }

    /// What the memories page says the memories are (`text.memories_intro`).
    pub(crate) fn memories_intro(&self) -> String {
        self.schema
            .camera
            .text
            .memories_intro
            .clone()
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "The camera's memories. Each holds a copy of the shooting settings registered into it.".into())
    }

    /// What the Memories page says under its heading, in the window and on the web page: the definition's words, and
    /// how a difference and an edit are shown.
    pub(crate) fn memories_lead(&self) -> String {
        format!("{} Values that differ from the baseline are shaded; your edits are orange with a pencil. Click any editable cell to adjust it.", self.memories_intro())
    }

    /// All shooting-mode memory banks configured in the schema (`(mode_name, sections, is_dial)`), ordered cleanly.
    pub(crate) fn memory_bank_list(&self) -> Vec<(String, Vec<usize>, bool)> {
        let n = self.n_sections();
        let dial = self.dial_sets();
        let mut out: Vec<(String, Vec<usize>, bool)> = self.schema.camera.modes()
            .into_iter()
            .map(|(m, secs)| {
                let valid: Vec<usize> = secs.iter().copied().filter(|&s| s >= 1 && s < n).collect();
                let is_dial = !dial.is_empty() && valid == dial;
                (m.to_string(), valid, is_dial)
            })
            .filter(|(_, secs, _)| !secs.is_empty())
            .collect();
        if out.is_empty() && !dial.is_empty() {
            out.push(("Memories".into(), dial, true));
        } else if !out.is_empty() {
            let covered: std::collections::BTreeSet<usize> = out.iter().flat_map(|(_, secs, _)| secs.iter().copied()).collect();
            let extra: Vec<usize> = (1..n).filter(|s| !covered.contains(s)).collect();
            if !extra.is_empty() {
                out.push(("Other Memories".into(), extra, false));
            }
        }
        out
    }

    /// Build compact top camera-HUD cards for `sections` against `baselines` (0 = Live when empty or shorter),
    /// combining `main_tiles` (when present) with `exposure` + `in_sets` rows so every camera works cleanly.
    pub(crate) fn memory_summary_cards(
        &self,
        sections: &[usize],
        baselines: &[usize],
        mode_hint: Option<&str>,
        kept: &[(String, String, Vec<Setting>)],
    ) -> Vec<MemorySummaryCard> {
        let refs: Vec<&(String, String, Vec<Setting>)> = kept.iter().collect();
        self.memory_summary_cards_refs(sections, baselines, mode_hint, &refs)
    }

    pub(crate) fn memory_summary_cards_refs(
        &self,
        sections: &[usize],
        baselines: &[usize],
        mode_hint: Option<&str>,
        kept: &[&(String, String, Vec<Setting>)],
    ) -> Vec<MemorySummaryCard> {
        let Some(doc) = &self.doc else { return Vec::new() };
        let kept_sig: Vec<(String, String)> = kept.iter().map(|r| (r.0.clone(), r.1.clone())).collect();
        let cache_key: crate::MemCardsCacheKey = (
            self.schema_gen,
            self.schema.settings.len(),
            doc.opened,
            doc.rev,
            sections.to_vec(),
            baselines.to_vec(),
            mode_hint.map(str::to_string),
            self.prefs.show_raw,
            self.expert_hidden_settings(),
            self.camera_layout(),
            kept_sig,
        );
        if let Some((_, hit)) = self.caches.mem_cards_cache.borrow().iter().find(|(k, _)| *k == cache_key) {
            return hit.clone();
        }
        let cam = &self.schema.camera;
        let mut card_cols: Vec<Col> = Vec::with_capacity(1 + sections.len() + baselines.len());
        card_cols.push(self.memory_col(0, mode_hint));
        for &sec in sections.iter().chain(baselines.iter()) {
            let c = self.memory_col(sec, mode_hint);
            if !card_cols.contains(&c) {
                card_cols.push(c);
            }
        }
        let find_tile_set = |hint: Option<&str>| {
            let mt = cam.main_tiles.as_ref()?;
            hint.and_then(|h| mt.0.iter().find(|ts| ts.name.eq_ignore_ascii_case(h)))
                .or_else(|| mt.0.first())
        };
        let setting_val_in = |sec: usize, hint: Option<&str>, s: &Setting| -> (String, bool) {
            if sec > 0 && !s.in_sets {
                return ("—".into(), false);
            }
            let c = self.memory_col(sec, hint);
            let rec = self.col_record(&card_cols, c, s);
            if rec.text.is_some() {
                let txt = self.col_text(c, rec).unwrap_or_default();
                let orig = doc.original.sections.get(sec).and_then(|x| x.get(rec.id)).and_then(|r| r.text()).unwrap_or_default();
                return (if txt.is_empty() { "—".into() } else { txt.clone() }, txt != orig);
            }
            let cur = self.col_value(c, rec);
            let edited = doc.original_value(sec, rec.slot()) != cur;
            let txt = Self::describe(rec, cur);
            (txt, edited)
        };
        let keys_val_in = |sec: usize, hint: Option<&str>, keys: &[&str]| -> (String, bool) {
            let mut parts = Vec::new();
            let mut edited = false;
            for &k in keys {
                let Some(si) = self.index_of_key(k) else { continue };
                let s = &self.schema.settings[si];
                if sec > 0 && !s.in_sets {
                    continue;
                }
                let (txt, ed) = setting_val_in(sec, hint, s);
                if ed {
                    edited = true;
                }
                if !txt.trim().is_empty() && txt.trim() != "—" {
                    parts.push(txt);
                }
            }
            let joined = parts.join(" · ");
            (if joined.is_empty() { "—".into() } else { joined }, edited)
        };
        let mode_score = |hint: Option<&str>, s: &Setting| -> i32 {
            let low = s.name.to_ascii_lowercase();
            let menus = cam.menus_of(s);
            let h = hint.unwrap_or("Stills");
            if h.eq_ignore_ascii_case("Movie") {
                if low.contains("movie") { 3 } else if menus.contains(&"Movie") && !low.contains("stills") && !low.contains("s&q") { 2 } else { 0 }
            } else if h.eq_ignore_ascii_case("S&Q") {
                if low.contains("s&q") { 3 } else if menus.contains(&"S&Q") && !low.contains("stills") { 2 } else { 0 }
            } else if h.to_ascii_lowercase().contains("time-lapse") {
                if low.contains("time-lapse") || low.contains("interval") { 3 } else { 1 }
            } else if low.contains("movie") || low.contains("s&q") || low.contains("time-lapse") {
                0
            } else if low.contains("stills") || menus.contains(&"Still") {
                3
            } else {
                2
            }
        };
        let find_named = |sec: usize, hint: Option<&str>, names: &[&str]| -> Option<Setting> {
            let iter = if kept.is_empty() {
                None
            } else {
                kept.iter()
                    .filter_map(|(_, _, linked)| linked.first())
                    .filter(|s| {
                        (sec == 0 || s.in_sets)
                            && !Self::expert_only(s)
                            && s.under_option.is_none()
                            && names.iter().any(|n| {
                                s.name.eq_ignore_ascii_case(n)
                                    || s.row.last().is_some_and(|l| l.eq_ignore_ascii_case(n))
                            })
                    })
                    .max_by_key(|s| mode_score(hint, s))
                    .cloned()
            };
            iter.or_else(|| {
                self.schema.settings.iter()
                    .filter(|s| {
                        (sec == 0 || s.in_sets)
                            && !Self::expert_only(s)
                            && s.under_option.is_none()
                            && s.copy_of.is_none()
                            && names.iter().any(|n| {
                                s.name.eq_ignore_ascii_case(n)
                                    || s.row.last().is_some_and(|l| l.eq_ignore_ascii_case(n))
                            })
                    })
                    .max_by_key(|s| mode_score(hint, s))
                    .cloned()
            })
        };

        let built: Vec<MemorySummaryCard> = sections.iter().enumerate().map(|(idx, &m)| {
            let hint = mode_hint.or_else(|| cam.memory_mode(m));
            let base = baselines.get(idx).copied().unwrap_or(0);
            let col = self.memory_col(m, hint);
            let base_col = self.memory_col(base, hint);
            let pair_cols = [base_col, col];
            let setting_val = |sec: usize, s: &Setting| setting_val_in(sec, hint, s);
            let keys_val = |sec: usize, keys: &[&str]| keys_val_in(sec, hint, keys);
            let ts = find_tile_set(hint);
            let tile_by = |captions: &[&str]| -> Option<&Tile> {
                let ts = ts?;
                captions.iter().find_map(|c| ts.tiles.iter().find(|t| t.caption.eq_ignore_ascii_case(c)))
            };

            // 1. Shoot Mode badge (`short_labels` from definition when present)
            let shoot_mode = {
                let mode_pair = |sec: usize| -> (String, String, bool) {
                    let sec_col = self.memory_col(sec, hint);
                    let short_code = |s: &Setting, txt: &str| {
                        let rec = self.col_record(&card_cols, sec_col, s);
                        self.col_value(sec_col, rec)
                            .and_then(|v| rec.short_label_for(v))
                            .map(str::to_string)
                            .unwrap_or_else(|| short_mode_code(txt))
                    };
                    if let Some(t) = ts.and_then(|s| s.tiles.iter().find(|t| t.role.as_deref() == Some("shoot_mode"))) {
                        for k in t.keys_for(sec) {
                            if let Some(s) = self.index_of_key(k).map(|i| &self.schema.settings[i]) {
                                let (txt, edited) = setting_val(sec, s);
                                if txt != "—" {
                                    return (short_code(s, &txt), txt, edited);
                                }
                            }
                        }
                    }
                    if let Some(hud) = cam.ui.as_ref().and_then(|u| u.memories_hud.as_ref()) {
                        if let Some(k) = hud.mode_key.as_deref() {
                            if let Some(s) = self.index_of_key(k).map(|i| &self.schema.settings[i]) {
                                let (txt, edited) = setting_val(sec, s);
                                if txt != "—" {
                                    return (short_code(s, &txt), txt, edited);
                                }
                            }
                        }
                    }
                    if let Some(exp) = &cam.exposure {
                        let k = if sec == 0 { exp.mode_key.as_str() } else { exp.memory_mode_key.as_str() };
                        if !k.is_empty() {
                            if let Some(s) = self.index_of_key(k).map(|i| &self.schema.settings[i]) {
                                let (txt, edited) = setting_val(sec, s);
                                return (short_code(s, &txt), txt, edited);
                            }
                        }
                    }
                    if let Some(s) = find_named(sec, hint, &["Shoot Mode"]) {
                        let (txt, edited) = setting_val(sec, &s);
                        return (short_code(&s, &txt), txt, edited);
                    }
                    ("—".into(), "—".into(), false)
                };
                let (code, txt, edited) = mode_pair(m);
                let differs = if m == base || code == "—" {
                    false
                } else {
                    let (bcode, _, _) = mode_pair(base);
                    bcode != "—" && code != bcode
                };
                (code != "—").then_some(MemorySummaryItem { caption: code, text: txt, differs, edited })
            };

            // 2. Hero Exposure Strip (captions from `camera.ui.memories_hud`)
            let hud_spec = cam.ui.as_ref().and_then(|u| u.memories_hud.as_ref());
            let shutter_item = {
                let shutter_pair = |sec: usize| -> (String, bool) {
                    if sec == 0 {
                        return ("—".into(), false);
                    }
                    if let Some(t) = ts.and_then(|s| s.tiles.iter().find(|t| t.kind == TileKind::Fraction)) {
                        if let (Some(nk), Some(dk)) = (t.numerator_key.as_deref(), t.denominator_key.as_deref()) {
                            if let (Some(ns), Some(ds)) = (
                                self.index_of_key(nk).map(|i| &self.schema.settings[i]),
                                self.index_of_key(dk).map(|i| &self.schema.settings[i]),
                            ) {
                                let nv = self.col_value(Col::a(sec), ns);
                                let dv = self.col_value(Col::a(sec), ds);
                                let ed = doc.original_value(sec, ns.slot()) != nv || doc.original_value(sec, ds.slot()) != dv;
                                return (Self::format_fraction(nv, dv), ed);
                            }
                        }
                    }
                    if let Some(sh_key) = hud_spec.and_then(|h| h.shutter_key.as_deref()) {
                        if let Some(sh_s) = self.index_of_key(sh_key).map(|i| &self.schema.settings[i]) {
                            let (txt, edited) = setting_val(sec, sh_s);
                            if txt != "—" {
                                return (txt, edited);
                            }
                        }
                    }
                    let ns = cam.exposure.as_ref()
                        .map(|e| e.shutter.memory_numerator_key.as_str())
                        .filter(|k| !k.is_empty())
                        .or_else(|| hud_spec.and_then(|h| h.shutter_num_key.as_deref()))
                        .and_then(|k| self.index_of_key(k))
                        .map(|i| &self.schema.settings[i]);
                    let ds = cam.exposure.as_ref()
                        .map(|e| e.shutter.memory_denominator_key.as_str())
                        .filter(|k| !k.is_empty())
                        .or_else(|| hud_spec.and_then(|h| h.shutter_den_key.as_deref()))
                        .and_then(|k| self.index_of_key(k))
                        .map(|i| &self.schema.settings[i]);
                    if let (Some(ns), Some(ds)) = (ns, ds) {
                        let nv = self.col_value(Col::a(sec), ns);
                        let dv = self.col_value(Col::a(sec), ds);
                        let ed = doc.original_value(sec, ns.slot()) != nv || doc.original_value(sec, ds.slot()) != dv;
                        return (Self::format_fraction(nv, dv), ed);
                    }
                    ("—".into(), false)
                };
                let (txt, edited) = shutter_pair(m);
                let differs = if m == base || txt == "—" {
                    false
                } else {
                    let (btxt, _) = shutter_pair(base);
                    btxt != "—" && btxt != txt
                };
                let shutter_cap = hud_spec
                    .and_then(|h| h.shutter_caption.as_deref())
                    .or_else(|| ts.and_then(|s| s.tiles.iter().find(|t| t.kind == TileKind::Fraction)).map(|t| t.caption.as_str()))
                    .unwrap_or("—");
                MemorySummaryItem { caption: shutter_cap.into(), text: txt, differs, edited }
            };

            let aperture_item = {
                let ap_pair = |sec: usize| -> (String, bool, Option<String>) {
                    let sec_col = self.memory_col(sec, hint);
                    if let Some(t) = tile_by(&["Aperture"]) {
                        for k in t.keys_for(sec) {
                            if let Some(si) = self.index_of_key(k) {
                                let s = &self.schema.settings[si];
                                if sec > 0 && !s.in_sets {
                                    continue;
                                }
                                let rec = self.col_record(&card_cols, sec_col, s);
                                let v = self.col_value(sec_col, rec);
                                let txt = format_aperture_val(rec, v);
                                if txt != "—" {
                                    return (txt, doc.original_value(sec, rec.slot()) != v, Some(t.caption.clone()));
                                }
                            }
                        }
                    }
                    let exp_ap = cam.exposure.as_ref().and_then(|e| {
                        let k = if sec > 0 && !e.aperture.memory_key.is_empty() {
                            e.aperture.memory_key.as_str()
                        } else {
                            e.aperture.key.as_str()
                        };
                        (!k.is_empty()).then(|| self.index_of_key(k).map(|i| &self.schema.settings[i])).flatten()
                    });
                    let s_opt = exp_ap
                        .filter(|s| sec == 0 || s.in_sets)
                        .or_else(|| {
                            (sec > 0).then(|| {
                                hud_spec
                                    .and_then(|h| h.aperture_key.as_deref())
                                    .and_then(|k| self.index_of_key(k))
                                    .map(|i| &self.schema.settings[i])
                                    .filter(|s| s.in_sets)
                            }).flatten()
                        });
                    if let Some(s) = s_opt {
                        let rec = self.col_record(&card_cols, sec_col, s);
                        let v = self.col_value(sec_col, rec);
                        return (format_aperture_val(rec, v), doc.original_value(sec, rec.slot()) != v, Some(rec.display_title()));
                    }
                    ("—".into(), false, None)
                };
                let (txt, edited, fb_cap) = ap_pair(m);
                let differs = if m == base || txt == "—" {
                    false
                } else {
                    let (btxt, _, _) = ap_pair(base);
                    btxt != "—" && btxt != txt
                };
                let aperture_cap = hud_spec
                    .and_then(|h| h.aperture_caption.as_deref())
                    .map(str::to_string)
                    .or(fb_cap)
                    .or_else(|| tile_by(&["Aperture"]).map(|t| t.caption.clone()))
                    .unwrap_or_else(|| "—".into());
                MemorySummaryItem { caption: aperture_cap, text: txt, differs, edited }
            };

            #[derive(Clone, Copy)]
            enum HeroKind {
                Iso,
                Comp,
            }
            let resolve_hud_cell = |kind: HeroKind, caption_opt: Option<&str>, tile_caps: &[&str], row_names: &[&str]| -> MemorySummaryItem {
                let pair_for = |sec: usize| -> (String, bool, Option<String>) {
                    if let Some(t) = tile_by(tile_caps) {
                        let res = keys_val(sec, &t.keys_for(sec));
                        if res.0 != "—" {
                            return (res.0, res.1, Some(t.caption.clone()));
                        }
                    }
                    match kind {
                        HeroKind::Iso => {
                            if let Some(k) = hud_spec.and_then(|h| h.iso_key.as_deref()) {
                                if let Some(si) = self.index_of_key(k) {
                                    let s = &self.schema.settings[si];
                                    if sec == 0 || s.in_sets {
                                        let res = setting_val(sec, s);
                                        if res.0 != "—" {
                                            return (res.0, res.1, Some(s.display_title()));
                                        }
                                    }
                                }
                            }
                            if let Some(exp) = &cam.exposure {
                                let k = if sec > 0 && !exp.iso.memory_key.is_empty() { exp.iso.memory_key.as_str() } else { exp.iso.key.as_str() };
                                if !k.is_empty() {
                                    if let Some(si) = self.index_of_key(k) {
                                        let s = &self.schema.settings[si];
                                        if sec == 0 || s.in_sets {
                                            let res = setting_val(sec, s);
                                            if res.0 != "—" {
                                                return (res.0, res.1, Some(s.display_title()));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        HeroKind::Comp => {
                            if let Some(k) = hud_spec.and_then(|h| h.comp_key.as_deref()) {
                                if let Some(si) = self.index_of_key(k) {
                                    let s = &self.schema.settings[si];
                                    if sec == 0 || s.in_sets {
                                        let res = setting_val(sec, s);
                                        if res.0 != "—" {
                                            return (res.0, res.1, Some(s.display_title()));
                                        }
                                    }
                                }
                            }
                            if let Some(k) = cam.exposure.as_ref().map(|e| e.comp_key.as_str()).filter(|k| !k.is_empty()) {
                                if let Some(si) = self.index_of_key(k) {
                                    let s = &self.schema.settings[si];
                                    if sec == 0 || s.in_sets {
                                        let res = setting_val(sec, s);
                                        if res.0 != "—" {
                                            return (res.0, res.1, Some(s.display_title()));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if let Some(s) = find_named(sec, hint, row_names) {
                        let res = setting_val(sec, &s);
                        return (res.0, res.1, Some(s.display_title()));
                    }
                    ("—".into(), false, None)
                };
                let (txt, edited, fb_cap) = pair_for(m);
                let caption = caption_opt
                    .map(str::to_string)
                    .or(fb_cap)
                    .or_else(|| tile_by(tile_caps).map(|t| t.caption.clone()))
                    .unwrap_or_else(|| "—".into());
                if txt.trim().is_empty() || txt.trim() == "—" {
                    return MemorySummaryItem { caption, text: "—".into(), differs: false, edited: false };
                }
                let differs = if m == base {
                    false
                } else {
                    let (btxt, _, _) = pair_for(base);
                    btxt.trim() != "—" && !btxt.trim().is_empty() && btxt != txt
                };
                MemorySummaryItem { caption, text: txt, differs, edited }
            };

            let iso_item = resolve_hud_cell(
                HeroKind::Iso,
                hud_spec.and_then(|h| h.iso_caption.as_deref()),
                &["ISO"],
                &["ISO"],
            );
            let ev_item = resolve_hud_cell(
                HeroKind::Comp,
                hud_spec.and_then(|h| h.comp_caption.as_deref()),
                &["Exposure Comp."],
                &["Exposure Comp."],
            );
            let exposure = vec![shutter_item, aperture_item, iso_item, ev_item];

            // 3. Camera HUD 2-Column Parameter Grid (driven by `camera.ui.memories_hud`)
            let is_video_bank = hint.is_some_and(|h| {
                cam.ui
                    .as_ref()
                    .is_some_and(|u| u.movie_menus.iter().any(|m| m.eq_ignore_ascii_case(h)))
                    || !h.eq_ignore_ascii_case("Stills") && !h.eq_ignore_ascii_case("Still")
            });
            let hud_items = cam.ui.as_ref()
                .and_then(|u| u.memories_hud.as_ref())
                .and_then(|h| {
                    hint.and_then(|hm| {
                        h.by_mode
                            .iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case(hm))
                            .map(|(_, v)| v.as_slice())
                    })
                    .or_else(|| Some(if is_video_bank { h.video_items.as_slice() } else { h.stills_items.as_slice() }))
                })
                .unwrap_or(&[]);
            let mut hud: Vec<MemorySummaryItem> = hud_items.iter()
                .filter_map(|spec| {
                    let pair_for = |sec: usize| -> (String, bool) {
                        if let Some(t) = ts.and_then(|s| {
                            spec.tile_captions.iter().find_map(|c| s.tiles.iter().find(|t| t.caption.eq_ignore_ascii_case(c)))
                        }) {
                            let res = keys_val(sec, &t.keys_for(sec));
                            if res.0 != "—" {
                                return res;
                            }
                        }
                        let krefs: Vec<&str> = spec.keys.iter().map(String::as_str).collect();
                        keys_val(sec, &krefs)
                    };
                    let (txt, edited) = pair_for(m);
                    if txt.trim().is_empty() || txt.trim() == "—" {
                        return None;
                    }
                    let differs = if m == base {
                        false
                    } else {
                        let (btxt, _) = pair_for(base);
                        btxt.trim() != "—" && !btxt.trim().is_empty() && btxt != txt
                    };
                    Some(MemorySummaryItem { caption: spec.caption.clone(), text: txt, differs, edited })
                })
                .collect();
            hud.truncate(8);

            let is_empty = self.section_memory_empty(Src::A, m);
            let single_col = [col];
            let edited_count = kept.iter().filter(|r| {
                self.row_info(&single_col, None, &r.2[0]).edited.first().copied().unwrap_or(false)
            }).count();
            let eff_menu = (!self.any_mode_col(&pair_cols))
                .then(|| hint.and_then(|hm| cam.menu_of_mode(hm)).map(|md| md.name.as_str()))
                .flatten();
            let diff_count = if m == base || (is_empty && edited_count == 0) {
                0
            } else {
                kept.iter().filter(|r| {
                    let s = &r.2[0];
                    let info = self.row_info(&pair_cols, None, s);
                    if !info.differs_at(1) {
                        return false;
                    }
                    let cell_s = self.col_record(&pair_cols, col, s);
                    info.edited[1] || self.cell_inactive_why(&pair_cols, col, cell_s, eff_menu).is_none()
                }).count()
            };

            MemorySummaryCard {
                section: m,
                name: cam.target_name(m),
                short: cam.short_name(m),
                empty: is_empty,
                diff_count,
                edited_count,
                shoot_mode,
                exposure,
                hud,
            }
        }).collect();
        let mut cache = self.caches.mem_cards_cache.borrow_mut();
        if cache.len() >= 4 {
            cache.remove(0);
        }
        cache.push((cache_key, built.clone()));
        built
    }

    /// Resolve the active bank's section numbers and mode hint for the Memories page.
    pub(crate) fn active_bank_sections(&self, banks: &[(String, Vec<usize>, bool)], dial: &[usize]) -> (Vec<usize>, Option<String>) {
        match &self.cmp_mem.mem_bank {
            MemBank::Mode(name) => {
                let secs = banks.iter().find(|b| b.0 == *name).map(|b| b.1.clone()).unwrap_or_else(|| dial.to_vec());
                (secs, Some(name.clone()))
            }
            MemBank::Dial => {
                let secs = if !dial.is_empty() { dial.to_vec() } else { banks.first().map(|b| b.1.clone()).unwrap_or_default() };
                let hint = secs.first().and_then(|&s| self.schema.camera.memory_mode(s)).map(str::to_string);
                (secs, hint)
            }
        }
    }

    /// Resolve any explicitly soloed memory slot in the active bank (`None` = multi-slot view).
    pub(crate) fn selected_bank_slot(&self, bank_secs: &[usize]) -> Option<usize> {
        if let Some(ref slots) = self.cmp_mem.mem_selected_slots {
            let mems: Vec<usize> = bank_secs.iter().copied().filter(|s| slots.contains(s)).collect();
            return (mems.len() == 1).then(|| mems[0]);
        }
        self.cmp_mem.mem_selected_slot.filter(|s| bank_secs.contains(s))
    }

    /// Resolve the ordered columns (`0` = Live when selected, plus selected memory slots in `bank_secs`)
    /// shown on the Memories page. Defaults to `[0, ...bank_secs]` (Live + all slots in the bank).
    pub(crate) fn active_memory_columns(&self, bank_secs: &[usize]) -> Vec<usize> {
        let mut all_cols = Vec::with_capacity(1 + bank_secs.len());
        all_cols.push(0);
        all_cols.extend_from_slice(bank_secs);
        if let Some(ref slots) = self.cmp_mem.mem_selected_slots {
            let kept: Vec<usize> = all_cols.iter().copied().filter(|s| slots.contains(s)).collect();
            let has_mem = kept.iter().any(|&s| s > 0);
            if has_mem {
                return kept;
            }
        } else if let Some(solo) = self.cmp_mem.mem_selected_slot.filter(|s| bank_secs.contains(s)) {
            return vec![0, solo];
        }
        all_cols
    }

    fn set_memory_columns(&mut self, bank_secs: &[usize], cols: Option<Vec<usize>>) {
        let mut all_cols = Vec::with_capacity(1 + bank_secs.len());
        all_cols.push(0);
        all_cols.extend_from_slice(bank_secs);
        match cols {
            None => {
                self.cmp_mem.mem_selected_slots = None;
                self.cmp_mem.mem_selected_slot = None;
            }
            Some(list) => {
                let norm: Vec<usize> = all_cols.iter().copied().filter(|s| list.contains(s)).collect();
                let mems: Vec<usize> = norm.iter().copied().filter(|&s| s > 0).collect();
                if mems.is_empty() || norm == all_cols {
                    self.cmp_mem.mem_selected_slots = None;
                    self.cmp_mem.mem_selected_slot = None;
                } else {
                    self.cmp_mem.mem_selected_slot = (mems.len() == 1 && norm.contains(&0)).then(|| mems[0]);
                    self.cmp_mem.mem_selected_slots = Some(norm);
                }
            }
        }
        self.cmp_mem.mem_kept = None;
    }

    /// Open a setting from Memories in Edit, switching target and mode menu appropriately.
    fn open_edit_memory(&mut self, s: &Setting, section: usize) {
        self.mode = Mode::Edit;
        self.target = if kept_in(s, section) { section } else { 0 };
        if let Some(m) = self.schema.camera.memory_mode(self.target).and_then(|mode| self.schema.camera.menu_of_mode(mode)) {
            let mname = m.name.clone();
            self.set_menu(&mname);
        }
        self.go_to(s);
    }

    /// Translate and copy the active mode's `Shoot Mode` between Live (`0`) and a memory slot (`sec >= 1`)
    /// during whole-slot `Save Live Here` (`0 -> sec`) and `Load into Live` (`sec -> 0`).
    pub(crate) fn copy_memory_shoot_mode_actions(
        &self,
        from_sec: usize,
        to_sec: usize,
        mode_hint: Option<&str>,
    ) -> Vec<Action> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new(); };
        if (from_sec == 0) == (to_sec == 0)
            || from_sec >= self.n_sections()
            || to_sec >= self.n_sections()
        {
            return Vec::new();
        }
        let mem_sec = if from_sec == 0 { to_sec } else { from_sec };
        let cam = &self.schema.camera;
        let hint = mode_hint.or_else(|| cam.memory_mode(mem_sec));
        let ts = cam.main_tiles.as_ref().and_then(|mt| {
            hint.and_then(|h| mt.0.iter().find(|s| s.name.eq_ignore_ascii_case(h)))
                .or_else(|| mt.0.first())
        });
        let shoot_tile = ts.and_then(|s| s.tiles.iter().find(|t| t.role.as_deref() == Some("shoot_mode")));
        let resolve_for = |sec: usize| -> Option<&Setting> {
            if let Some(t) = shoot_tile {
                for k in t.keys_for(sec) {
                    if let Some(s) = self.index_of_key(k).map(|i| &self.schema.settings[i]) {
                        if kept_in(s, sec) {
                            return Some(s);
                        }
                    }
                }
            }
            if sec > 0 {
                if let Some(k) = cam.ui.as_ref().and_then(|u| u.memories_hud.as_ref()).and_then(|h| h.mode_key.as_deref()) {
                    if let Some(s) = self.index_of_key(k).map(|i| &self.schema.settings[i]) {
                        if kept_in(s, sec) {
                            return Some(s);
                        }
                    }
                }
            }
            let exp = cam.exposure.as_ref()?;
            let k = if sec == 0 { exp.mode_key.as_str() } else { exp.memory_mode_key.as_str() };
            (!k.is_empty())
                .then(|| self.index_of_key(k).map(|i| &self.schema.settings[i]))
                .flatten()
                .filter(|s| kept_in(s, sec))
        };
        let (Some(src_s), Some(dst_s)) = (resolve_for(from_sec), resolve_for(to_sec)) else {
            return Vec::new();
        };
        if self.locked_for(Src::A, dst_s, to_sec)
            || !self.shape_ok_for_src(dst_s, to_sec, Src::A)
            || !shape_ok_for(&doc.edited, from_sec, src_s)
        {
            return Vec::new();
        }
        if to_sec == 0
            && !self.expert_unlock_edits()
            && self.shoot_mode_dial_state(doc, dst_s, 0).is_some_and(|dl| dl.locked_by_dial)
        {
            return Vec::new();
        }
        let Some(src_val) = doc.value(from_sec, src_s.slot()) else { return Vec::new(); };
        let Some(src_lbl) = src_s.label_for(src_val) else { return Vec::new(); };
        let src_code = short_mode_code(src_lbl);
        if matches!(src_code.as_str(), "—" | "-") || src_code.starts_with("MR") {
            return Vec::new();
        }
        let dst_val = dst_s.values.iter()
            .filter(|(_, l)| !l.contains(": ") && !l.starts_with("MR"))
            .find(|(_, l)| {
                if src_code == "SCN" {
                    l.eq_ignore_ascii_case(src_lbl)
                } else {
                    short_mode_code(l) == src_code
                }
            })
            .or_else(|| {
                dst_s.values.iter().find(|(_, l)| {
                    if src_code == "SCN" {
                        l.eq_ignore_ascii_case(src_lbl)
                    } else {
                        short_mode_code(l) == src_code
                    }
                })
            })
            .map(|(v, _)| *v);
        let Some(target_v) = dst_val else { return Vec::new(); };
        if doc.value(to_sec, dst_s.slot()) == Some(target_v) {
            self.copy_txn.rows_set.borrow_mut().push((to_sec, dst_s.slot()));
            return Vec::new();
        }
        self.copy_txn.rows_set.borrow_mut().push((to_sec, dst_s.slot()));
        vec![Action::Set(to_sec, dst_s.slot(), target_v)]
    }

    /// Register a Memories header control or slot card in `mem_bar_rows[row_idx]`, paint its focus ring
    /// when active, and return `true` when keyboard `Enter`/`Space` activated it this frame.
    fn register_mem_bar_slot(
        &mut self,
        ui: &egui::Ui,
        row_idx: usize,
        resp: &egui::Response,
        ring_rect: Option<egui::Rect>,
    ) -> bool {
        let col_idx = {
            let mut rows = self.cmp_mem.mem_bar_rows.borrow_mut();
            while rows.len() <= row_idx {
                rows.push(Vec::new());
            }
            let idx = rows[row_idx].len();
            rows[row_idx].push(resp.id);
            idx
        };
        if resp.clicked() && self.mode == Mode::Edit {
            self.focus = Focus::Items;
            self.cmp_mem.mem_bar_focus = Some((row_idx, col_idx));
            self.cmp_mem.mem_bar_focus_id = Some(resp.id);
            self.cmp_mem.mem_saved_bar = None;
            self.cmp_mem.mem_last_in_table = false;
        }
        let is_active = self.workspace_pane_focused(ui.ctx(), Focus::Items)
            && self.cmp_mem.mem_bar_focus.is_some()
            && (self.cmp_mem.mem_bar_focus_id == Some(resp.id)
                || (self.cmp_mem.mem_bar_focus_id.is_none() && self.cmp_mem.mem_bar_focus == Some((row_idx, col_idx))));
        if is_active {
            if let Some(rr) = ring_rect {
                crate::window::widgets::paint_focus_ring_rect(ui, rr);
            } else {
                crate::window::widgets::paint_focus_ring(ui, resp);
            }
            let scroll_id = egui::Id::new("mem_bar_scroll_focus");
            if ui.ctx().data_mut(|d| d.remove_temp::<bool>(scroll_id)).unwrap_or(false) {
                resp.scroll_to_me(None);
            }
        }
        if self.cmp_mem.mem_bar_activate.get() == Some(resp.id) {
            self.cmp_mem.mem_bar_activate.set(None);
            return true;
        }
        false
    }

    /// Keep `mem_bar_focus` anchored to `mem_bar_focus_id` across bank switches and filter toggles.
    fn reconcile_mem_bar_focus(&mut self) {
        let Some((cur_r, cur_c)) = self.cmp_mem.mem_bar_focus else {
            self.cmp_mem.mem_bar_focus_id = None;
            return;
        };
        let rows = self.cmp_mem.mem_bar_rows.borrow();
        if let Some(aid) = self.cmp_mem.mem_bar_focus_id {
            for (ri, row) in rows.iter().enumerate() {
                if let Some(ci) = row.iter().position(|&id| id == aid) {
                    self.cmp_mem.mem_bar_focus = Some((ri, ci));
                    return;
                }
            }
        }
        let non_empty: Vec<usize> = rows.iter().enumerate().filter_map(|(i, v)| (!v.is_empty()).then_some(i)).collect();
        let Some(&best_r) = non_empty.iter().min_by_key(|&&ri| ri.abs_diff(cur_r)) else {
            self.cmp_mem.mem_bar_focus = None;
            self.cmp_mem.mem_bar_focus_id = None;
            return;
        };
        let best_c = cur_c.min(rows[best_r].len().saturating_sub(1));
        self.cmp_mem.mem_bar_focus = Some((best_r, best_c));
        self.cmp_mem.mem_bar_focus_id = rows[best_r].get(best_c).copied();
    }

    /// Top Compare-style `Shooting Mode:` selector (`Stills: | Live | 1 | 2 | 3`, `Movie: | Live | 1 | 2 | 3`, …)
    /// and handoff button into unified Compare.
    fn memories_bank_bar_ui(&mut self, ui: &mut egui::Ui, banks: &[(String, Vec<usize>, bool)], dial: &[usize]) {
        let mut next_state: Option<(MemBank, Vec<usize>, Option<Vec<usize>>)> = None;
        let view_w = (ui.clip_rect().width() - 12.0).max(220.0);
        let live_lbl = self.schema.camera.short_name(0);
        let (cur_bank_secs, _) = self.active_bank_sections(banks, dial);
        let cur_active_cols = self.active_memory_columns(&cur_bank_secs);
        let alt_held = ui.input(|i| i.modifiers.alt);

        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(view_w);
            ui.label(RichText::new("Shooting Mode:").strong());
            for (b_idx, (mode, secs, is_dial)) in banks.iter().enumerate() {
                let bank_val = if *is_dial { MemBank::Dial } else { MemBank::Mode(mode.clone()) };
                let is_active_bank = (*is_dial && matches!(self.cmp_mem.mem_bank, MemBank::Dial))
                    || matches!(&self.cmp_mem.mem_bank, MemBank::Mode(n) if n == mode);
                let mut all_for_bank = Vec::with_capacity(1 + secs.len());
                all_for_bank.push(0);
                all_for_bank.extend_from_slice(secs);
                let all_on = is_active_bank && cur_active_cols == all_for_bank;

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if b_idx > 0 {
                        ui.label(RichText::new("│").small().color(tone::weak(ui.visuals())));
                    }
                    let mut grp_on = all_on;
                    let grp_tip = format!("Select all {mode} columns (Live and every {mode} memory slot)");
                    let grp_resp = named(
                        ui.toggle_value(&mut grp_on, RichText::new(format!("{mode}:")).small()),
                        &format!("{mode} group"),
                    )
                    .on_hover_text(grp_tip);
                    let grp_kbd = self.register_mem_bar_slot(ui, 0, &grp_resp, None);
                    if grp_resp.changed() || grp_kbd {
                        next_state = Some((bank_val.clone(), secs.clone(), None));
                    }

                    let mut live_on = is_active_bank && cur_active_cols.contains(&0);
                    let live_resp = named(
                        ui.toggle_value(&mut live_on, &live_lbl),
                        &format!("{mode} {live_lbl}"),
                    )
                    .on_hover_text(format!("Toggle {live_lbl} column in {mode}"));
                    let live_kbd = self.register_mem_bar_slot(ui, 0, &live_resp, None);
                    if live_resp.changed() || live_kbd {
                        let next_cols = if !is_active_bank {
                            None
                        } else if cur_active_cols.contains(&0) {
                            let without: Vec<usize> = cur_active_cols.iter().copied().filter(|&s| s != 0).collect();
                            if without.is_empty() { Some(cur_active_cols.clone()) } else { Some(without) }
                        } else {
                            let mut with_live = vec![0];
                            with_live.extend(cur_active_cols.iter().copied().filter(|&s| s != 0));
                            Some(with_live)
                        };
                        next_state = Some((bank_val.clone(), secs.clone(), next_cols));
                    }

                    for &sec in secs {
                        let slot_lbl = self.schema.camera.slot_in_mode_label(mode, sec);
                        let full_short = self.schema.camera.short_name(sec);
                        let mut slot_on = is_active_bank && cur_active_cols.contains(&sec);
                        let is_empty = self.section_memory_empty(Src::A, sec);
                        let btn_rt = if is_empty && !slot_on {
                            RichText::new(&slot_lbl).color(tone::weak(ui.visuals()))
                        } else {
                            RichText::new(&slot_lbl)
                        };
                        let mut tip = format!("Toggle {full_short} column (Alt-click: solo beside Live)");
                        if is_empty {
                            tip.push_str(&format!("\n\n{}", self.empty_memory_slot_tip()));
                        }
                        let s_resp = named(
                            ui.toggle_value(&mut slot_on, btn_rt),
                            &format!("{mode} {full_short}"),
                        )
                        .on_hover_text(tip);
                        let s_kbd = self.register_mem_bar_slot(ui, 0, &s_resp, None);
                        if s_resp.changed() || s_kbd {
                            let next_cols = if alt_held || !is_active_bank {
                                Some(vec![0, sec])
                            } else if cur_active_cols.contains(&sec) {
                                let without: Vec<usize> = cur_active_cols.iter().copied().filter(|&s| s != sec).collect();
                                if without.iter().any(|&s| s > 0) {
                                    Some(without)
                                } else {
                                    Some(cur_active_cols.clone())
                                }
                            } else {
                                let mut added = cur_active_cols.clone();
                                added.push(sec);
                                Some(added)
                            };
                            next_state = Some((bank_val.clone(), secs.clone(), next_cols));
                        }
                    }
                });
            }
            let (bank_secs, bank_mode) = self.active_bank_sections(banks, dial);
            if !bank_secs.is_empty() {
                ui.separator();
                let cmp_btn = ui.button("Compare all slots in Compare ↗")
                    .on_hover_text("Open Live and every slot in this bank side by side in Compare");
                let kbd_act = self.register_mem_bar_slot(ui, 0, &cmp_btn, None);
                if cmp_btn.clicked() || kbd_act {
                    let live_mode_idx = bank_mode
                        .as_deref()
                        .and_then(|m| self.schema.camera.menu_of_mode(m))
                        .and_then(|md| self.mode_index(&md.name));
                    self.cols = std::iter::once(Col::with_mode(Src::A, 0, live_mode_idx))
                        .chain(bank_secs.into_iter().map(Col::a))
                        .collect();
                    self.mode = Mode::Compare;
                    self.cmp_mem.compare_records = false;
                    self.cmp_mem.diff_cursor = None;
                    self.cmp_mem.cmp_head = None;
                    self.cmp_mem.scroll_to_row = None;
                }
            }
        });
        if let Some((b, b_secs, cols_opt)) = next_state {
            self.cmp_mem.mem_bank = b;
            self.set_memory_columns(&b_secs, cols_opt);
        }
    }

    fn memories_live_vs_bank_layout(
        &self,
        active_cols: Vec<usize>,
        editable: bool,
    ) -> MemoriesLayout {
        let first_sec = active_cols.first().copied().unwrap_or(0);
        let mut table_cols = vec![MemTableCol::Data(first_sec)];
        #[cfg(test)]
        let mut shown_pairs = Vec::new();
        for w in active_cols.windows(2) {
            let (l, r) = (w[0], w[1]);
            if editable {
                table_cols.push(MemTableCol::Gutter {
                    left: l,
                    right: r,
                    label: "⇄".into(),
                    hover: format!(
                        "Copy between {} and {}",
                        self.schema.camera.target_name(l),
                        self.schema.camera.target_name(r)
                    ),
                });
            }
            table_cols.push(MemTableCol::Data(r));
            #[cfg(test)]
            shown_pairs.push((l, r));
        }
        MemoriesLayout {
            table_cols,
            data_sections: active_cols,
            #[cfg(test)]
            shown_pairs,
        }
    }

    /// Compact `Live Settings (Baseline)` summary bar + responsive grid of preset slot cards
    /// (with diff/edit badges and `Load into Live` / `Save Live Here` actions on each card).
    fn memories_summary_cards_ui(
        &mut self,
        ui: &mut egui::Ui,
        bank_sections: &[usize],
        selected_slot: Option<usize>,
        mode_hint: Option<&str>,
        kept: &[&(String, String, Vec<Setting>)],
        editable: bool,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if bank_sections.is_empty() {
            return actions;
        }
        let live_card = self.memory_summary_cards_refs(&[0], &[0], mode_hint, kept).into_iter().next();
        let baselines = vec![0; bank_sections.len()];
        let slot_cards = self.memory_summary_cards_refs(bank_sections, &baselines, mode_hint, kept);
        let active_cols = self.active_memory_columns(bank_sections);
        let every = self.whole_set_note(!self.search.trim().is_empty());
        let mut clicked_slot: Option<usize> = None;
        let mut whole_copy: Option<(usize, usize, String)> = None;

        ui.add_space(4.0);
        let v = ui.visuals().clone();
        let solo_note = if selected_slot.is_some() && bank_sections.len() > 1 {
            "soloing selected slot (click card again to show all)"
        } else if bank_sections.len() > 1 {
            "all slots shown side by side below (click a card to solo one)"
        } else {
            "shown beside Live below"
        };
        let slot_heading = match (&self.schema.camera.memory_sets, mode_hint) {
            (Some(m), _) if !m.dial.is_empty() && bank_sections == m.dial.as_slice() => {
                format!("Mode-Dial Presets — {solo_note}")
            }
            (_, Some(mode)) if !mode.is_empty() => {
                format!("{mode} Memory Slots — {solo_note}")
            }
            _ => format!("Memory Slots — {solo_note}"),
        };
        let mut clicked_slot_focus: Option<egui::Id> = None;
        let collapsing = egui::CollapsingHeader::new(RichText::new(slot_heading).small().strong())
            .id_salt("mem_slot_overview")
            .default_open(true)
            .show(ui, |ui| {
                // Pattern 1 4-up scorecard strip: [Live Settings (Baseline)] on the left alongside [1], [2], [3],
                // clamped to the ScrollArea viewport width so cards wrap cleanly on narrow viewports without overflow.
                let mut all_cards: Vec<(bool, &MemorySummaryCard)> = Vec::with_capacity(1 + slot_cards.len());
                if let Some(ref live) = live_card {
                    all_cards.push((true, live));
                }
                for c in &slot_cards {
                    all_cards.push((false, c));
                }
                if all_cards.is_empty() {
                    return;
                }
                let view_w = (ui.clip_rect().width() - 32.0).max(220.0);
                let gap = 8.0_f32;
                let col_gap_hud = 8.0_f32;
                let body_font = egui::TextStyle::Body.resolve(ui.style());
                let small_font = egui::TextStyle::Small.resolve(ui.style());
                let btn_pad_x = ui.spacing().button_padding.x;
                let (needed_inner_w, max_inner_w) = ui.fonts(|f| {
                    let mw_body = |s: &str| f.layout_no_wrap(s.to_string(), body_font.clone(), Color32::WHITE).size().x;
                    let mw_small = |s: &str| f.layout_no_wrap(s.to_string(), small_font.clone(), Color32::WHITE).size().x;
                    let mut max_cell_w = 0.0_f32;
                    let mut max_hero_w = 0.0_f32;
                    let mut max_head_w = 0.0_f32;
                    for &(is_live, card) in &all_cards {
                        let title = if is_live { "Live Settings (Baseline)" } else { card.name.as_str() };
                        let badge_w = if is_live {
                            mw_small("Baseline") + 16.0
                        } else if card.empty && card.edited_count == 0 {
                            mw_small("Not set up on camera") + 16.0
                        } else {
                            mw_small(&format!("{} differ", card.diff_count.max(10))) + 8.0
                        };
                        max_head_w = max_head_w.max(mw_body(title) + badge_w + 10.0);

                        let mut hero_line_w = 18.0_f32;
                        if let Some(sm) = &card.shoot_mode {
                            hero_line_w += mw_body(&sm.caption) + 16.0;
                        }
                        for (ei, exp) in card.exposure.iter().enumerate() {
                            if ei > 0 {
                                hero_line_w += mw_small("·") + 10.0;
                            }
                            let et = if exp.edited { format!("{EDIT_MARK} {}", exp.text) } else { exp.text.clone() };
                            hero_line_w += mw_small(&et) + 5.0;
                        }
                        max_hero_w = max_hero_w.max(hero_line_w);

                        for item in card.hud.iter().take(4) {
                            let vt = if item.edited { format!("{EDIT_MARK} {}", item.text) } else { item.text.clone() };
                            max_cell_w = max_cell_w.max(mw_small(&item.caption)).max(mw_small(&vt));
                        }
                    }
                    let two_col_hud_w = 2.0 * (max_cell_w + 4.0) + col_gap_hud;
                    let btns_w = mw_small("Load into Live") + mw_small("Save Live Here") + 4.0 * btn_pad_x + 14.0;
                    let min_in = two_col_hud_w.max(max_hero_w).max(btns_w).max(max_head_w).ceil() + 6.0;
                    let max_in = (min_in + 36.0).max(275.0 * (body_font.size / 14.0).max(1.0));
                    (min_in, max_in)
                });
                let min_outer_w = (needed_inner_w + 20.0).min(view_w);
                let max_outer_w = (max_inner_w + 20.0).max(min_outer_w);
                let fit_cols = ((view_w + gap) / (min_outer_w + gap)).floor() as usize;
                let cols = fit_cols.clamp(1, all_cards.len().min(4));
                let outer_w = ((view_w - gap * (cols - 1) as f32) / cols as f32).floor().clamp(min_outer_w, max_outer_w);
                let inner_w = (outer_w - 20.0).max(128.0);

                for (ri, chunk) in all_cards.chunks(cols).enumerate() {
                    if ri > 0 {
                        ui.add_space(6.0);
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for &(is_live, card) in chunk {
                            let col_shown = active_cols.contains(&card.section);
                            let is_selected = !is_live && Some(card.section) == selected_slot;
                            let upper_id = ui.make_persistent_id(("mem_card_upper", card.section));
                            let hovered = !is_live && ui.ctx().read_response(upper_id).is_some_and(|r| r.hovered());
                            let fill = if is_live {
                                tone::mix(v.panel_fill, tone::raised(&v), 0.45)
                            } else if is_selected {
                                tone::mix(tone::raised(&v), v.selection.bg_fill, 0.14)
                            } else if hovered {
                                tone::mix(tone::raised(&v), v.selection.bg_fill, 0.07)
                            } else {
                                tone::raised(&v)
                            };
                            let stroke = if is_live {
                                if card.edited_count > 0 {
                                    egui::Stroke::new(1.0_f32, tone::edit(&v).gamma_multiply(0.65))
                                } else {
                                    v.widgets.noninteractive.bg_stroke
                                }
                            } else if is_selected {
                                egui::Stroke::new(1.5_f32, tone::focus(&v))
                            } else if hovered {
                                egui::Stroke::new(1.2_f32, tone::mix(v.widgets.hovered.bg_stroke.color, tone::focus(&v), 0.5))
                            } else if card.edited_count > 0 {
                                egui::Stroke::new(1.0_f32, tone::edit(&v).gamma_multiply(0.65))
                            } else {
                                v.widgets.noninteractive.bg_stroke
                            };
                            ui.scope(|ui| {
                                if !col_shown {
                                    ui.multiply_opacity(0.55);
                                }
                                let card_frame = egui::Frame::new()
                                    .fill(fill)
                                    .stroke(stroke)
                                    .corner_radius(2.0)
                                    .inner_margin(egui::Margin::symmetric(9, 6))
                                    .show(ui, |ui| {
                                        ui.vertical(|ui| {
                                            ui.set_width(inner_w);
                                            ui.set_max_width(inner_w);
                                            ui.spacing_mut().item_spacing.y = 3.0;
                                            let upper_resp = ui.vertical(|ui| {
                                                ui.set_width(inner_w);
                                                ui.set_max_width(inner_w);
                                                ui.spacing_mut().item_spacing.y = 3.0;
                                                ui.horizontal_wrapped(|ui| {
                                                    let card_title = if is_live {
                                                        "Live Settings (Baseline)"
                                                    } else {
                                                        card.name.as_str()
                                                    };
                                                    ui.add(egui::Label::new(RichText::new(card_title).strong()).selectable(false));
                                                    if is_live {
                                                        egui::Frame::new()
                                                            .fill(tone::boxed(&v))
                                                            .stroke(egui::Stroke::new(1.0_f32, v.widgets.noninteractive.bg_stroke.color))
                                                            .corner_radius(2.0)
                                                            .inner_margin(egui::Margin::symmetric(5, 1))
                                                            .show(ui, |ui| {
                                                                ui.label(RichText::new("Baseline").small().color(tone::weak(&v)));
                                                            });
                                                    } else if is_selected && bank_sections.len() > 1 {
                                                        ui.label(RichText::new("● Selected (click to show all)").small().color(tone::focus(&v)).strong());
                                                    } else if is_selected {
                                                        ui.label(RichText::new("● Selected").small().color(tone::focus(&v)).strong());
                                                    }
                                                    if !is_live && card.empty {
                                                        egui::Frame::new()
                                                            .fill(tone::boxed(&v))
                                                            .stroke(egui::Stroke::new(1.0_f32, v.widgets.noninteractive.bg_stroke.color))
                                                            .corner_radius(2.0)
                                                            .inner_margin(egui::Margin::symmetric(5, 1))
                                                            .show(ui, |ui| {
                                                                ui.label(RichText::new("Not set up on camera").small().color(tone::weak(&v)));
                                                            })
                                                            .response
                                                            .on_hover_text(self.empty_memory_slot_tip());
                                                    }
                                                    let diff_lbl = if is_live || (card.empty && card.edited_count == 0) {
                                                        String::new()
                                                    } else {
                                                        match card.diff_count {
                                                            0 => "Same".to_string(),
                                                            1 => "1 differs".to_string(),
                                                            n => format!("{n} differ"),
                                                        }
                                                    };
                                                    if !diff_lbl.is_empty() {
                                                        ui.label(RichText::new(diff_lbl).small().color(tone::weak(&v)));
                                                    }
                                                    if card.edited_count > 0 {
                                                        ui.label(RichText::new(format!("{EDIT_MARK} {}", card.edited_count)).small().color(tone::edit(&v)).strong());
                                                    }
                                                });
                                                // Tier 2 — Hero Exposure bar: boxed Shoot Mode + 4 exposure tiles
                                                if card.shoot_mode.is_some() || !card.exposure.is_empty() {
                                                    let hero_fill = tone::mix(v.panel_fill, tone::boxed(&v), 0.55);
                                                    let hero_w = (inner_w - 12.0).max(112.0);
                                                    egui::Frame::new()
                                                        .fill(hero_fill)
                                                        .stroke(v.widgets.noninteractive.bg_stroke)
                                                        .corner_radius(2.0)
                                                        .inner_margin(egui::Margin::symmetric(6, 3))
                                                        .show(ui, |ui| {
                                                            ui.vertical(|ui| {
                                                                ui.set_max_width(hero_w);
                                                                ui.horizontal_wrapped(|ui| {
                                                                    ui.spacing_mut().item_spacing = egui::vec2(5.0, 2.0);
                                                                    if let Some(sm) = &card.shoot_mode {
                                                                        let box_stroke = if sm.edited {
                                                                            egui::Stroke::new(1.0_f32, tone::edit(&v))
                                                                        } else if !is_live && sm.differs {
                                                                            egui::Stroke::new(1.0_f32, tone::focus(&v))
                                                                        } else {
                                                                            v.widgets.noninteractive.bg_stroke
                                                                        };
                                                                        let code_col = if sm.edited {
                                                                            tone::edit(&v)
                                                                        } else if is_selected {
                                                                            tone::focus(&v)
                                                                        } else {
                                                                            v.strong_text_color()
                                                                        };
                                                                        egui::Frame::new()
                                                                            .fill(tone::boxed(&v))
                                                                            .stroke(box_stroke)
                                                                            .corner_radius(2.0)
                                                                            .inner_margin(egui::Margin::symmetric(5, 1))
                                                                            .show(ui, |ui| {
                                                                                ui.add(egui::Label::new(RichText::new(&sm.caption).strong().color(code_col)).selectable(false))
                                                                                    .on_hover_text(format!("Shoot Mode: {}", sm.text));
                                                                            });
                                                                    }
                                                                    for (ei, exp) in card.exposure.iter().enumerate() {
                                                                        if ei > 0 {
                                                                            ui.label(RichText::new("·").small().color(tone::weak(&v)));
                                                                        }
                                                                        let mut val = RichText::new(if exp.edited { format!("{EDIT_MARK} {}", exp.text) } else { exp.text.clone() }).small();
                                                                        if exp.edited {
                                                                            val = val.color(tone::edit(&v)).strong();
                                                                        } else if !is_live && card.empty {
                                                                            val = val.color(tone::weak(&v));
                                                                        } else if !is_live && exp.differs {
                                                                            val = val.strong().background_color(tone::differs(&v));
                                                                        } else if exp.text.trim() == "—" {
                                                                            val = val.color(tone::weak(&v));
                                                                        } else {
                                                                            val = val.strong();
                                                                        }
                                                                        ui.add(egui::Label::new(val).selectable(false))
                                                                            .on_hover_text(format!("{}: {}", exp.caption, exp.text));
                                                                    }
                                                                });
                                                            });
                                                        });
                                                }
                                                // Tier 3 — Compact 2×2 top-4 key role traits (wrapped rather than truncated so full text always shows)
                                                let top_traits: Vec<&MemorySummaryItem> = card.hud.iter().take(4).collect();
                                                if !top_traits.is_empty() {
                                                    let cell_w = ((inner_w - col_gap_hud) / 2.0).floor().max(58.0);
                                                    ui.vertical(|ui| {
                                                        ui.spacing_mut().item_spacing.y = 2.0;
                                                        for pair in top_traits.chunks(2) {
                                                            ui.horizontal(|ui| {
                                                                ui.set_max_width(inner_w);
                                                                ui.spacing_mut().item_spacing.x = col_gap_hud;
                                                                for item in pair {
                                                                    ui.vertical(|ui| {
                                                                        ui.set_width(cell_w);
                                                                        ui.set_max_width(cell_w);
                                                                        ui.spacing_mut().item_spacing.y = 0.0;
                                                                        ui.add(egui::Label::new(RichText::new(&item.caption).small().color(tone::weak(&v))).wrap().selectable(false));
                                                                        let mut txt = RichText::new(if item.edited { format!("{EDIT_MARK} {}", item.text) } else { item.text.clone() }).small();
                                                                        if item.edited {
                                                                            txt = txt.color(tone::edit(&v)).strong();
                                                                        } else if !is_live && card.empty {
                                                                            txt = txt.color(tone::weak(&v));
                                                                        } else if !is_live && item.differs {
                                                                            txt = txt.strong().background_color(tone::differs(&v));
                                                                        }
                                                                        ui.add(egui::Label::new(txt).wrap().selectable(false))
                                                                            .on_hover_text(format!("{}: {}", item.caption, item.text));
                                                                    });
                                                                }
                                                            });
                                                        }
                                                    });
                                                }
                                            }).response;
                                            if !is_live {
                                                let upper_hit = named(
                                                    ui.interact(upper_resp.rect, upper_id, egui::Sense::click().union(egui::Sense::focusable_noninteractive()))
                                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                        .on_hover_text(if is_selected && bank_sections.len() > 1 {
                                                            "Click to show all slots side by side again".to_string()
                                                        } else {
                                                            format!("Click to solo {} beside Live", self.section_tooltip(card.section))
                                                        }),
                                                    &format!("Inspect {}", card.name),
                                                );
                                                let card_kbd = self.register_mem_bar_slot(ui, 1, &upper_hit, None);
                                                if upper_hit.clicked() || card_kbd {
                                                    clicked_slot = Some(card.section);
                                                    clicked_slot_focus = Some(upper_hit.id);
                                                }
                                                if card.empty && card.edited_count == 0 {
                                                    let via = self.memory_register_breadcrumb()
                                                        .map(|p| format!(" ({p})"))
                                                        .unwrap_or_default();
                                                    ui.label(RichText::new(format!("Save to this slot once on the camera{via} to turn it on.")).small().color(tone::weak(&v)));
                                                }
                                            }
                                            ui.separator();
                                            if is_live {
                                                ui.label(RichText::new("Active camera baseline").small().color(tone::weak(&v)));
                                            } else {
                                                ui.horizontal_wrapped(|ui| {
                                                    let (_, recall_tip, recall_said) = self.recall_words(card.section, &every, "");
                                                    let (_, reg_tip, reg_said) = self.register_words(card.section, &every, "");
                                                    let can_recall = editable && !(card.empty && card.edited_count == 0);
                                                    let empty_tip = self.empty_memory_slot_tip();
                                                    let recall_btn = ui.add_enabled(can_recall, egui::Button::new("Load into Live").small())
                                                        .on_hover_text(if card.empty && card.edited_count == 0 { empty_tip.as_str() } else { recall_tip.as_str() })
                                                        .on_disabled_hover_text(&empty_tip);
                                                    let recall_kbd = can_recall && self.register_mem_bar_slot(ui, 2, &recall_btn, None);
                                                    if recall_btn.clicked() || recall_kbd {
                                                        whole_copy = Some((card.section, 0, recall_said));
                                                    }
                                                    let save_btn = ui.add_enabled(editable, egui::Button::new("Save Live Here").small())
                                                        .on_hover_text(reg_tip);
                                                    let save_kbd = editable && self.register_mem_bar_slot(ui, 2, &save_btn, None);
                                                    if save_btn.clicked() || save_kbd {
                                                        let mut said = reg_said;
                                                        if let Some(rem) = self.empty_dest_reminder(Col::a(card.section)) {
                                                            said.push(' ');
                                                            said.push_str(&rem);
                                                        }
                                                        whole_copy = Some((0, card.section, said));
                                                    }
                                                });
                                            }
                                        });
                                    });
                                if !is_live
                                    && self.workspace_pane_focused(ui.ctx(), Focus::Items)
                                    && self.cmp_mem.mem_bar_focus.is_some()
                                    && self.cmp_mem.mem_bar_focus_id == Some(upper_id)
                                {
                                    crate::window::widgets::paint_focus_ring_rect(ui, card_frame.response.rect);
                                }
                            });
                        }
                    });
                }
            });
        if collapsing.body_returned.is_none() {
            let hdr_kbd = self.register_mem_bar_slot(ui, 1, &collapsing.header_response, None);
            if hdr_kbd {
                let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    ui.make_persistent_id("mem_slot_overview"),
                    true,
                );
                state.toggle(ui);
                state.store(ui.ctx());
            }
        }
        ui.add_space(4.0);

        if let Some(sec) = clicked_slot {
            let cur_cols = self.active_memory_columns(bank_sections);
            let next_cols = if cur_cols == vec![0, sec] && bank_sections.len() > 1 {
                None
            } else {
                Some(vec![0, sec])
            };
            self.set_memory_columns(bank_sections, next_cols);
            if let Some(fid) = clicked_slot_focus {
                self.focus = Focus::Items;
                self.cmp_mem.mem_bar_focus = Some((1, 0));
                self.cmp_mem.mem_bar_focus_id = Some(fid);
                self.cmp_mem.mem_last_in_table = false;
            }
        }
        if let Some((from_sec, to_sec, said)) = whole_copy {
            let mem_rows = self.memory_rows();
            self.copying_over(mem_rows.iter());
            for r in &mem_rows {
                actions.extend(self.copy_row(&r.2, Col::a(from_sec), Col::a(to_sec)));
            }
            actions.extend(self.copy_memory_shoot_mode_actions(from_sec, to_sec, mode_hint));
            self.pin_families(Some(from_sec), to_sec, &mut actions);
            self.status = said;
        }
        actions
    }

    /// Memories 1–3 and other mode banks: selectable preset slot cards (`Live (Reference)` + bank slots)
    /// paired with a focused 2-column `Live` vs. selected slot inspector, category filters, and click-to-edit cells.
    pub(crate) fn memories_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let mut actions = Vec::new();
        self.cmp_mem.mem_bar_rows.borrow_mut().clear();
        if self.doc.is_none() {
            ui.label("Open a settings file to see its memories.");
            return actions;
        }
        let dial = self.dial_sets();
        let banks = self.memory_bank_list();
        if dial.is_empty() && banks.is_empty() {
            ui.label("This camera has no stored memory slots Camset knows of.");
            return actions;
        }
        let editable = self.editable();
        let text_scale = (ui.text_style_height(&egui::TextStyle::Body) / 14.0).max(1.0);
        let header_cap_w = ui.available_width().clamp(240.0, (1480.0 * text_scale).ceil());
        let mut early_return = false;
        let mut bank_secs = Vec::new();
        let mut mode_hint = None;
        let mut all = std::rc::Rc::new(Vec::new());
        let mut selected_slot = None;
        ui.vertical(|ui| {
            ui.set_max_width(header_cap_w);
            ui.heading(self.memories_title());
            ui.label(RichText::new(self.memories_lead()).small().color(tone::weak(ui.visuals())));
            ui.add_space(6.0);

            self.memories_bank_bar_ui(ui, &banks, &dial);
            if self.mode != Mode::Edit {
                early_return = true;
                return;
            }

            let (bs, mh) = self.active_bank_sections(&banks, &dial);
            let full_bank_cols: Vec<Col> = std::iter::once(self.memory_col(0, mh.as_deref()))
                .chain(bs.iter().copied().map(Col::a))
                .collect();
            let all_bank = self.memory_page_rows_for_cols(&self.search, mh.as_deref(), &full_bank_cols);
            let kept_cards: Vec<&(String, String, Vec<Setting>)> = all_bank.iter().filter(|r| r.2[0].in_sets).collect();
            let sel = self.selected_bank_slot(&bs);
            self.cmp_mem.mem_selected_slot = sel;
            actions.extend(self.memories_summary_cards_ui(ui, &bs, sel, mh.as_deref(), &kept_cards, editable));
            let cur_cols = self.active_memory_columns(&bs);
            let active_pair_cols: Vec<Col> = cur_cols.iter().map(|&sec| self.memory_col(sec, mh.as_deref())).collect();
            all = self.memory_page_rows_for_cols(&self.search, mh.as_deref(), &active_pair_cols);
            bank_secs = bs;
            mode_hint = mh;
            selected_slot = sel;
        });
        if early_return {
            return actions;
        }
        let kept: Vec<&(String, String, Vec<Setting>)> = all.iter().filter(|r| r.2[0].in_sets).collect();
        let _ = selected_slot;
        let active_cols = self.active_memory_columns(&bank_secs);
        let layout = self.memories_live_vs_bank_layout(active_cols, editable);

        let rows_opt = ui.vertical(|ui| {
            ui.set_max_width(header_cap_w);
            self.memories_filter_bar_ui(ui, &kept, mode_hint.as_deref(), &layout.data_sections, editable, &mut actions)
        }).inner;
        let Some(rows) = rows_opt else {
            self.cmp_mem.mem_table_has_rows.set(false);
            self.cmp_mem.mem_at_top_stop.set(true);
            self.reconcile_mem_bar_focus();
            return actions;
        };
        actions.extend(self.memories_table_ui(ui, editable, mode_hint.as_deref(), &layout.table_cols, &layout.data_sections, &rows));
        self.reconcile_mem_bar_focus();
        actions
    }

    /// Category chips, diff toggle, fold buttons, `Copy shown rows`, and filtered `in_sets` rows (`None` when empty after rendering the empty note).
    #[allow(clippy::too_many_arguments)]
    fn memories_filter_bar_ui<'a>(
        &mut self,
        ui: &mut egui::Ui,
        kept: &[&'a (String, String, Vec<Setting>)],
        mode_hint: Option<&str>,
        data_sections: &[usize],
        editable: bool,
        actions: &mut Vec<Action>,
    ) -> Option<Vec<&'a (String, String, Vec<Setting>)>> {
        let mut tabs: Vec<(String, usize)> = Vec::new();
        for &(tab, _, _) in kept {
            match tabs.iter_mut().find(|(t, _)| t == tab) {
                Some((_, c)) => *c += 1,
                None => tabs.push((tab.clone(), 1)),
            }
        }
        if self.cmp_mem.mem_tab_filter.as_ref().is_some_and(|t| !tabs.iter().any(|(x, _)| x == t)) {
            self.cmp_mem.mem_tab_filter = None;
        }

        let mut fold_every = None;
        let view_w = (ui.clip_rect().width() - 12.0).max(220.0);
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(view_w);
            let ctx = ui.ctx().clone();
            let keys = |s: &egui::KeyboardShortcut| format_shortcut(&ctx, s);
            let col_btn = ui.small_button("Collapse all").on_hover_text(format!("Fold every group ({})", keys(&KEY_COLLAPSE_ALL)));
            let col_kbd = self.register_mem_bar_slot(ui, 3, &col_btn, None);
            if col_btn.clicked() || col_kbd { fold_every = Some(true); }
            let exp_btn = ui.small_button("Expand all").on_hover_text(format!("Open every group ({})", keys(&KEY_EXPAND_ALL)));
            let exp_kbd = self.register_mem_bar_slot(ui, 3, &exp_btn, None);
            if exp_btn.clicked() || exp_kbd { fold_every = Some(false); }
            ui.separator();
            let base_sec = data_sections.first().copied().unwrap_or(0);
            let diff_label = if base_sec == 0 && data_sections.len() == 2 {
                "Only rows that differ from Live".to_string()
            } else {
                "Only rows that differ".to_string()
            };
            let diff_hover = "Show only the settings where the shown columns hold different values";
            let diff_resp = ui.checkbox(&mut self.prefs.memories_only_diff, diff_label).on_hover_text(diff_hover);
            let diff_kbd = self.register_mem_bar_slot(ui, 3, &diff_resp, None);
            if diff_kbd {
                self.prefs.memories_only_diff = !self.prefs.memories_only_diff;
            }
            if diff_resp.changed() || diff_kbd {
                self.cmp_mem.mem_kept = None;
                self.prefs.save();
            }
            if !self.search.trim().is_empty() {
                ui.label(RichText::new(format!("The settings that match \"{}\".", self.search.trim())).small().color(tone::weak(ui.visuals())));
                let sa_btn = ui.small_button("Show all").on_hover_text("Clear the search");
                let sa_kbd = self.register_mem_bar_slot(ui, 3, &sa_btn, None);
                if sa_btn.clicked() || sa_kbd { self.search.clear(); }
            }
        });
        if tabs.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(view_w);
                ui.label(RichText::new("Category:").small().color(tone::weak(ui.visuals())));
                let all_btn = ui.selectable_label(self.cmp_mem.mem_tab_filter.is_none(), format!("All ({})", kept.len()));
                let all_kbd = self.register_mem_bar_slot(ui, 4, &all_btn, None);
                if all_btn.clicked() || all_kbd {
                    self.cmp_mem.mem_tab_filter = None;
                }
                for (tab, count) in &tabs {
                    let on = self.cmp_mem.mem_tab_filter.as_deref() == Some(tab.as_str());
                    let lbl = RichText::new(format!("{tab} ({count})")).color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                    let tb_btn = ui.selectable_label(on, lbl);
                    let tb_kbd = self.register_mem_bar_slot(ui, 4, &tb_btn, None);
                    if tb_btn.clicked() || tb_kbd {
                        self.cmp_mem.mem_tab_filter = if on { None } else { Some(tab.clone()) };
                    }
                }
            });
        }
        ui.add_space(6.0);

        let active_pair_cols: Vec<Col> = data_sections.iter().map(|&sec| self.memory_col(sec, mode_hint)).collect();
        let rows: Vec<&(String, String, Vec<Setting>)> = kept.iter()
            .copied()
            .filter(|(t, _, _)| self.cmp_mem.mem_tab_filter.as_deref().is_none_or(|f| f == t.as_str()))
            .filter(|r| {
                if !self.prefs.memories_only_diff {
                    return true;
                }
                let s = &r.2[0];
                if self.cmp_mem.mem_kept.as_deref() == Some(s.key.as_str()) {
                    return true;
                }
                let info = self.row_info(&active_pair_cols, None, s);
                info.edited.iter().any(|&e| e) || info.differs
            })
            .collect();

        if editable && !rows.is_empty() && data_sections.len() >= 2 {
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(view_w);
                let mr = focused_menu_button(ui, format!("Copy shown rows ({}) ▾", rows.len()), |ui| {
                    let menu_id = ui.layer_id().id;
                    ui.set_min_width(220.0);
                    for &from_sec in data_sections {
                        for &to_sec in data_sections {
                            if from_sec == to_sec {
                                continue;
                            }
                            let (fnm, tnm) = (self.schema.camera.target_name(from_sec), self.schema.camera.target_name(to_sec));
                            let br = ui.button(format!("{fnm} → {tnm}"));
                            crate::window::widgets::focus_first_on_open(ui, menu_id, &br);
                            if br.clicked() {
                                let from_c = self.memory_col(from_sec, mode_hint);
                                let to_c = self.memory_col(to_sec, mode_hint);
                                let copied = self.copy_group_rows(&rows, from_c, to_c, actions);
                                let mut msg = format!("{copied} row(s) copied from {fnm} into {tnm}");
                                if let Some(rem) = self.empty_dest_reminder(to_c) {
                                    msg.push(' ');
                                    msg.push_str(&rem);
                                }
                                self.status = msg;
                                ui.close_menu();
                            }
                        }
                    }
                }).response.on_hover_text("Copy only the currently filtered rows between the shown columns");
                if self.register_mem_bar_slot(ui, 3, &mr, None) {
                    crate::window::widgets::request_open_menu_trigger(ui.ctx(), mr.id);
                }
            });
        }

        if let Some(collapse) = fold_every {
            self.fold_all(collapse);
        }
        let q = self.search.trim().to_string();
        if q != self.cmp_mem.mem_search_seen {
            if !q.is_empty() {
                for (t, g, _) in &rows {
                    self.cmp_mem.mem_closed.remove(&format!("{t} > {g}"));
                }
            }
            self.cmp_mem.mem_search_seen = q;
        }
        if rows.is_empty() {
            ui.label(if self.prefs.memories_only_diff {
                "No memory holds another value than the live settings here."
            } else {
                "No settings match."
            });
            return None;
        }
        Some(rows)
    }

    /// Memories settings table body with collapsible group headers, inline pickers, context menus, and transfer gutters.
    fn memories_table_ui(
        &mut self,
        ui: &mut egui::Ui,
        editable: bool,
        mode_hint: Option<&str>,
        table_cols: &[MemTableCol],
        data_sections: &[usize],
        rows: &[&(String, String, Vec<Setting>)],
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let active_pair_cols: Vec<Col> = data_sections.iter().map(|&sec| self.memory_col(sec, mode_hint)).collect();
        let any_mode = self.any_mode_col(&active_pair_cols);
        let eff_menu: Option<String> = (!any_mode)
            .then(|| mode_hint.and_then(|m| self.schema.camera.menu_of_mode(m)).map(|m| m.name.clone()))
            .flatten();
        let mut by_group: std::collections::HashMap<(&str, &str), Vec<&Row>> = Default::default();
        for &r in rows {
            by_group.entry((r.0.as_str(), r.1.as_str())).or_default().push(r);
        }
        let mut toggle: Option<String> = None;
        let mut heads: std::collections::HashMap<String, egui::Id> = Default::default();
        let mut focus_now: Option<String> = None;
        let mut open_edit: Option<(Setting, usize)> = None;
        let mut mem_kept_next: Option<String> = None;
        let mut clicked_row: Option<(usize, String)> = None;
        let mut last_group = String::new();
        let mut stops_len = 0usize;
        {
            let mut seen_g = String::new();
            for (tab, group, _) in rows {
                let g = format!("{tab} > {group}");
                if g != seen_g {
                    stops_len += 1;
                    seen_g = g;
                }
                if !self.cmp_mem.mem_closed.contains(&seen_g) {
                    stops_len += 1;
                }
            }
        }
        let mem_cursor_id = egui::Id::new(("mem_row_cursor", data_sections.to_vec()));
        let mut mem_cursor = if stops_len == 0 {
            0
        } else {
            ui.ctx().data(|d| d.get_temp::<usize>(mem_cursor_id)).unwrap_or(0).min(stops_len - 1)
        };
        let mut mem_scroll_now = false;
        if self.cmp_mem.mem_enter_table {
            self.cmp_mem.mem_enter_table = false;
            self.cmp_mem.mem_resume_table = false;
            mem_cursor = 0;
            self.cmp_mem.mem_col = 0;
            self.cmp_mem.mem_last_in_table = true;
            self.cmp_mem.mem_saved_bar = None;
            mem_scroll_now = true;
        } else if self.cmp_mem.mem_resume_table {
            self.cmp_mem.mem_resume_table = false;
            self.cmp_mem.mem_last_in_table = true;
            self.cmp_mem.mem_saved_bar = None;
            mem_scroll_now = true;
        }
        let nav_y = std::mem::take(&mut self.cmp_mem.mem_nav_y);
        let nav_x = std::mem::take(&mut self.cmp_mem.mem_nav_x);
        let mem_activate = std::mem::take(&mut self.cmp_mem.mem_nav_activate);
        let mut return_to_bars = false;
        if stops_len > 0 && self.cmp_mem.mem_bar_focus.is_none() && self.focus == Focus::Items {
            self.cmp_mem.mem_last_in_table = true;
            if nav_y < 0 && mem_cursor == 0 {
                return_to_bars = true;
            } else if nav_y != 0 {
                mem_cursor = (mem_cursor as isize + nav_y as isize).clamp(0, stops_len as isize - 1) as usize;
                mem_scroll_now = true;
            }
        } else if stops_len == 0 && nav_y < 0 && self.cmp_mem.mem_bar_focus.is_none() && self.focus == Focus::Items {
            return_to_bars = true;
        }
        if return_to_bars {
            let bar_rows = self.cmp_mem.mem_bar_rows.borrow();
            if let Some(lr) = bar_rows.iter().rposition(|v| !v.is_empty()) {
                self.cmp_mem.mem_bar_focus = Some((lr, 0));
                self.cmp_mem.mem_bar_focus_id = bar_rows[lr].first().copied();
                self.cmp_mem.mem_last_in_table = false;
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mem_bar_scroll_focus"), true));
            }
        }
        let table_focused = self.workspace_pane_focused(ui.ctx(), Focus::Items) && self.cmp_mem.mem_bar_focus.is_none();
        let mut mem_col = self.cmp_mem.mem_col;
        let mut next_stop_idx = mem_cursor;
        let mut return_to_tabs = false;
        let mut stop_idx = 0usize;
        self.cmp_mem.mem_table_has_rows.set(stops_len > 0);
        self.cmp_mem.mem_at_top_stop.set(mem_cursor == 0);
        let mut clicked_stop: Option<(usize, usize)> = None;

        let data_n = table_cols.iter().filter(|c| matches!(c, MemTableCol::Data(_))).count().max(1);
        let gutter_n = table_cols.iter().filter(|c| matches!(c, MemTableCol::Gutter { .. })).count();
        let col_gap = 10.0_f32;
        let gutter_w = if editable { Self::transfer_gutter_w(true, true) } else { 0.0 };
        let view_w = (ui.clip_rect().width() - 16.0).max(260.0);
        let room = (view_w - col_gap * (table_cols.len() as f32) - gutter_w * (gutter_n as f32)).max(240.0);
        let name_w = (room * 0.28).clamp(150.0, 300.0);
        let value_w = ((room - name_w) / data_n as f32).clamp(90.0, 220.0);
        let row_h = ui.spacing().interact_size.y.max(Self::ARROW.y + 4.0);
        let bank_sig: Vec<usize> = data_sections.to_vec();
        let fit = (name_w, value_w, bank_sig.clone(), editable);
        let fit_key = egui::Id::new("memories_fit_v2");
        let refit = ui.data(|d| d.get_temp::<(f32, f32, Vec<usize>, bool)>(fit_key).as_ref() != Some(&fit));
        if refit { ui.data_mut(|d| d.insert_temp(fit_key, fit)); }
        let table_id = ("memories_bank", bank_sig);
        let total_cols = 1 + table_cols.len();
        let shown_data_cols: Vec<usize> = table_cols.iter().filter_map(|c| match c { MemTableCol::Data(s) => Some(*s), _ => None }).collect();

        ui.scope(|ui| {
            let row_wash = tone::row_wash(ui.visuals(), table_focused);
            let normal_ink = ui.visuals().text_color();
            ui.visuals_mut().selection.bg_fill = row_wash;
            ui.visuals_mut().selection.stroke.color = normal_ink;
            ui.spacing_mut().item_spacing = egui::vec2(col_gap, 4.0);
            let mut t = TableBuilder::new(ui)
                .id_salt(table_id)
                .striped(true)
                .resizable(true)
                .vscroll(false)
                .column(Column::initial(name_w).clip(true).at_least(60.0));
            for col in table_cols {
                match col {
                    MemTableCol::Data(_) => {
                        t = t.column(Column::initial(value_w).clip(true).at_least(56.0));
                    }
                    MemTableCol::Gutter { .. } => {
                        t = t.column(Column::exact(gutter_w).resizable(false));
                    }
                }
            }
            if refit { t.reset(); }
            t.header(row_h, |mut h| {
                h.col(|ui| { ui.strong("Setting"); });
                for col in table_cols {
                    match col {
                        MemTableCol::Data(sec) => {
                            let label = if *sec == 0 { "Live".to_string() } else { self.schema.camera.target_name(*sec) };
                            h.col(|ui| { ui.strong(label); });
                        }
                        MemTableCol::Gutter { label, hover, .. } => {
                            h.col(|ui| {
                                Self::transfer_gutter_bg(ui);
                                Self::transfer_gutter_header(ui, label, hover);
                            });
                        }
                    }
                }
            })
                .body(|mut body| {
                    let clip = body.ui_mut().clip_rect();
                    let active_pick = self.cmp_mem.cmp_picker_id.get();
                    for (tab, group, linked) in rows {
                        let g = format!("{tab} > {group}");
                        let closed = self.cmp_mem.mem_closed.contains(&g);
                        if g != last_group {
                            let grp_stop = stop_idx;
                            stop_idx += 1;
                            let is_grp_cur = table_focused && grp_stop == mem_cursor;
                            if is_grp_cur {
                                if mem_activate {
                                    toggle = Some(g.clone());
                                } else if nav_x > 0 {
                                    if closed {
                                        toggle = Some(g.clone());
                                    } else if grp_stop + 1 < stops_len {
                                        next_stop_idx = grp_stop + 1;
                                        mem_col = 0;
                                        mem_scroll_now = true;
                                    }
                                } else if nav_x < 0 {
                                    if self.prefs.tree_fold_arrows() && !closed {
                                        toggle = Some(g.clone());
                                    } else {
                                        return_to_tabs = true;
                                    }
                                }
                            }
                            body.row(row_h, |mut tr| {
                                tr.col(|ui| {
                                    let head = RichText::new(format!("{} {g}", if closed { "⏵" } else { "⏷" })).strong().color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                                    let r = ui.scope(|ui| { ui.set_width(ui.max_rect().width()); ui.add(egui::Label::new(head).truncate().sense(egui::Sense::click())) }).inner;
                                    heads.insert(g.clone(), r.id);
                                    if is_grp_cur {
                                        crate::window::widgets::paint_focus_ring_rect(ui, r.rect);
                                        if mem_scroll_now { r.scroll_to_me(None); }
                                    }
                                    if r.on_hover_text(if closed { "Click to show this group's settings" } else { "Click to fold this group's settings" }).clicked() {
                                        clicked_stop = Some((grp_stop, 0));
                                        toggle = Some(g.clone());
                                    }
                                });
                                if editable && shown_data_cols.len() >= 2 {
                                    let grp_rows = by_group.get(&(tab.as_str(), group.as_str())).map(Vec::as_slice).unwrap_or(&[]);
                                    tr.col(|ui| {
                                        focused_menu_button(ui, "Copy group ▾", |ui| {
                                            let menu_id = ui.layer_id().id;
                                            ui.set_min_width(210.0);
                                            for &from_sec in &shown_data_cols {
                                                for &to_sec in &shown_data_cols {
                                                    if from_sec == to_sec {
                                                        continue;
                                                    }
                                                    let (fnm, tnm) = (self.schema.camera.target_name(from_sec), self.schema.camera.target_name(to_sec));
                                                    let br = ui.button(format!("{fnm} → {tnm}"));
                                                    crate::window::widgets::focus_first_on_open(ui, menu_id, &br);
                                                    if br.clicked() {
                                                        let from_c = self.memory_col(from_sec, mode_hint);
                                                        let to_c = self.memory_col(to_sec, mode_hint);
                                                        let copied = self.copy_group_rows(grp_rows, from_c, to_c, &mut actions);
                                                        let mut msg = format!("{copied} row(s) in {group} copied from {fnm} into {tnm}");
                                                        if let Some(rem) = self.empty_dest_reminder(to_c) {
                                                            msg.push(' ');
                                                            msg.push_str(&rem);
                                                        }
                                                        self.status = msg;
                                                        ui.close_menu();
                                                    }
                                                }
                                            }
                                        }).response.on_hover_text(format!("Copy all shown rows in {group} between Live and this memory slot"));
                                    });
                                    for _ in 2..total_cols { tr.col(|_| {}); }
                                } else {
                                    for _ in 1..total_cols { tr.col(|_| {}); }
                                }
                            });
                            last_group = g.clone();
                        }
                        if closed {
                            continue;
                        }
                        let cur_stop = stop_idx;
                        stop_idx += 1;
                        let is_mem_cur = cur_stop == mem_cursor;
                        let s = &linked[0];
                        let mut active_slot_id: Option<usize> = None;
                        if table_focused && is_mem_cur {
                            let mut row_slots: Vec<usize> = Vec::new();
                            let mut next_slot_id = 0usize;
                            row_slots.push(0); // Setting name
                            for col_spec in table_cols {
                                match col_spec {
                                    MemTableCol::Data(_) => {
                                        next_slot_id += 1;
                                        row_slots.push(next_slot_id * 10);
                                    }
                                    MemTableCol::Gutter { left: lsec, right: rsec, .. } if editable => {
                                        let (lc, rc) = (self.memory_col(*lsec, mode_hint), self.memory_col(*rsec, mode_hint));
                                        let (into_l, into_r) = self.arrows_between_cols(&active_pair_cols, lc, rc, s);
                                        next_slot_id += 1;
                                        if into_l { row_slots.push(next_slot_id * 10 + 1); }
                                        if into_r { row_slots.push(next_slot_id * 10 + 2); }
                                    }
                                    MemTableCol::Gutter { .. } => {}
                                }
                            }
                            mem_col = mem_col.min(row_slots.len().saturating_sub(1));
                            if nav_x > 0 && mem_col + 1 < row_slots.len() {
                                mem_col += 1;
                            } else if nav_x < 0 {
                                if mem_col > 0 { mem_col -= 1; } else { return_to_tabs = true; }
                            }
                            active_slot_id = row_slots.get(mem_col).copied();
                            if mem_activate && active_slot_id == Some(0) {
                                let into = active_pair_cols.iter().copied()
                                    .find(|&col| self.col_present(&active_pair_cols, col, s))
                                    .map_or(0, |col| col.section);
                                open_edit = Some((s.clone(), into));
                            }
                        }
                        let top = body.ui_mut().cursor().top();
                        let on_screen = top <= clip.bottom() + row_h * 4.0 && top + row_h >= clip.top() - row_h * 4.0;
                        let row_has_focus = is_mem_cur || self.cmp_mem.mem_focus_group.as_deref() == Some(g.as_str());
                        let row_has_picker = active_pick.is_some_and(|pid| {
                            active_pair_cols.iter().any(|&col| {
                                Self::picker_id(self.col_record(&active_pair_cols, col, s), col) == pid
                            })
                        });
                        if !on_screen && !row_has_focus && !row_has_picker {
                            body.row(row_h, |mut tr| {
                                for _ in 0..total_cols {
                                    tr.col(|_| {});
                                }
                            });
                            continue;
                        }
                        let info = self.row_info(&active_pair_cols, None, s);
                        let frac = self.combined_fraction(s);
                        let row_title = self.compare_title_in(&active_pair_cols, &(tab.to_string(), group.to_string(), (*linked).clone()));
                        let mut slot_seq = 0usize;
                        let mut data_col_idx = 0usize;
                        body.row(row_h, |mut tr| {
                            tr.set_selected(is_mem_cur);
                            tr.col(|ui| {
                                if is_mem_cur {
                                    tone::paint_row_left_bar(ui, ui.clip_rect(), table_focused);
                                }
                                ui.horizontal(|ui| {
                                    ui.set_width(ui.max_rect().width());
                                    ui.add_space(5.0);
                                    let name_rt = if is_mem_cur {
                                        RichText::new(&row_title).strong().color(ui.visuals().strong_text_color())
                                    } else {
                                        RichText::new(&row_title)
                                    };
                                    let r = ui.add(egui::Label::new(name_rt).truncate().selectable(false).sense(egui::Sense::click()))
                                        .on_hover_text("Click to open this setting in Edit")
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if table_focused && is_mem_cur && active_slot_id == Some(0) {
                                        crate::window::widgets::paint_focus_ring_rect(ui, r.rect);
                                    }
                                    if table_focused && is_mem_cur && mem_scroll_now {
                                        r.scroll_to_me(None);
                                    }
                                    if r.clicked() {
                                        clicked_stop = Some((cur_stop, 0));
                                        clicked_row = Some((cur_stop, s.key.clone()));
                                        let into = active_pair_cols.iter().copied()
                                            .find(|&col| self.col_present(&active_pair_cols, col, s))
                                            .map_or(0, |col| col.section);
                                        open_edit = Some((s.clone(), into));
                                    }
                                });
                            });

                            for col_spec in table_cols {
                                match col_spec {
                                    MemTableCol::Data(_sec) => {
                                        let col_i = data_col_idx;
                                        data_col_idx += 1;
                                        slot_seq += 1;
                                        let cell_slot = slot_seq * 10;
                                        let c = active_pair_cols[col_i];
                                        let (v, stored, is_edited) = (info.vals[col_i], info.stored[col_i], info.edited[col_i]);
                                        let cell_s_owned = self.col_record(&active_pair_cols, c, s).clone();
                                        let cell_s = &cell_s_owned;
                                        let cell_linked_owned: Vec<Setting>;
                                        let cell_linked: &[Setting] = if any_mode {
                                            cell_linked_owned = linked.iter().map(|l| self.col_record(&active_pair_cols, c, l).clone()).collect();
                                            &cell_linked_owned
                                        } else {
                                            linked
                                        };
                                        let inactive_why = if stored && !is_edited {
                                            self.cell_inactive_why(&active_pair_cols, c, cell_s, eff_menu.as_deref())
                                        } else {
                                            None
                                        };
                                        let is_inactive = inactive_why.is_some();
                                        let differs = info.differs_at(col_i) && !is_inactive;
                                        let cell_text = self.format_compare_cell(&active_pair_cols, c, cell_s, v, stored, frac.as_ref());
                                        let changeable = editable && self.cell_editable(c, cell_linked);
                                        let pick_id = Self::picker_id(cell_s, c);

                                        tr.col(|ui| {
                                            let row_lit = table_focused && is_mem_cur;
                                            let shown_rt = if !stored || is_inactive {
                                                RichText::new(cell_text).color(tone::weak(ui.visuals()))
                                            } else {
                                                RichText::new(cell_text)
                                            };
                                            let w = ui.max_rect().width().max(40.0);
                                            let mut resp = Self::value_cell_w(ui, shown_rt, differs, is_edited, Some(w)).interact(egui::Sense::click());
                                            let cell_kbd_foc = row_lit && active_slot_id == Some(cell_slot);
                                            if cell_kbd_foc {
                                                crate::window::widgets::paint_focus_ring_rect(ui, resp.rect);
                                            }
                                            if resp.clicked() {
                                                clicked_stop = Some((cur_stop, 1));
                                                clicked_row = Some((cur_stop, s.key.clone()));
                                            }
                                            if !stored { return; }
                                            if let Some(ref iw) = inactive_why { resp = resp.on_hover_text(iw); }
                                            if let Some(w_txt) = self.unnamed_why(cell_s, v) { resp = resp.on_hover_text(w_txt); }
                                            if is_edited { resp = resp.on_hover_text(format!("was {}", self.col_was(c, cell_s))); }
                                            if let Some((why, _)) = self.locked_why_for(c.src, cell_s, c.section) { resp = resp.on_hover_text(why); }
                                            if let Some(why) = self.fraction_words(cell_s) { resp = resp.on_hover_text(why); }
                                            if let Some((note, _)) = self.copy_note_bound_for(c.src, cell_s, c.section, &Bind::Menu) { resp = resp.on_hover_text(note); }
                                            if changeable {
                                                resp = resp.on_hover_text("Click to change this value; right-click for more")
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            }
                                            if resp.has_focus() { focus_now = Some(g.clone()); }
                                            let pending = changeable && ui.data_mut(|d| d.remove_temp::<bool>(pick_id.with("pending"))).is_some();
                                            let kbd_open = changeable && cell_kbd_foc && mem_activate;
                                            if changeable && (resp.clicked() || pending || kbd_open) {
                                                Self::open_compare_picker(ui, pick_id, resp.clicked());
                                            }
                                            if changeable && self.compare_picker(ui, pick_id, &resp, c, cell_linked, &mut actions) {
                                                mem_kept_next = Some(s.key.clone());
                                            }
                                            let copy_targets: Vec<Col> = if !editable || self.compare_why(cell_s).is_some() {
                                                Vec::new()
                                            } else {
                                                active_pair_cols.iter().copied()
                                                    .filter(|&dst| {
                                                        let dr = self.col_record(&active_pair_cols, dst, s);
                                                        dst != c
                                                            && self.col_present(&active_pair_cols, dst, s)
                                                            && !self.locked_for(dst.src, dr, dst.section)
                                                    })
                                                    .collect()
                                            };
                                            focused_context_menu(&resp, |ui| {
                                                if changeable && ui.button("Change…").on_hover_text("Choose another value here").clicked() {
                                                    ui.data_mut(|d| d.insert_temp(pick_id.with("pending"), true));
                                                    ui.ctx().request_repaint();
                                                    ui.close_menu();
                                                }
                                                if !copy_targets.is_empty() {
                                                    for tg in &copy_targets {
                                                        let tname = self.schema.camera.target_name(tg.section);
                                                        if ui.button(format!("Copy to {tname}")).clicked() {
                                                            actions.extend(self.copy_row(linked, c, *tg));
                                                            ui.close_menu();
                                                        }
                                                    }
                                                }
                                                if ui.button(format!("Open in Edit: {}", self.schema.camera.target_name(c.section))).clicked() {
                                                    open_edit = Some((cell_s.clone(), c.section));
                                                    ui.close_menu();
                                                }
                                                if is_edited && editable {
                                                    let (words, acts) = self.cell_revert_for(cell_linked, c);
                                                    if ui.button(words).clicked() {
                                                        actions.extend(acts);
                                                        ui.close_menu();
                                                    }
                                                }
                                                if editable {
                                                    if let Some((words, fix)) = self.put_back_choice_for(cell_linked, c) {
                                                        if ui.button(words).clicked() {
                                                            actions.extend(fix);
                                                            ui.close_menu();
                                                        }
                                                    }
                                                }
                                            });
                                        });
                                    }
                                    MemTableCol::Gutter { left: lsec, right: rsec, .. } => {
                                        if editable {
                                            slot_seq += 1;
                                        }
                                        let g_slot_base = slot_seq * 10;
                                        tr.col(|ui| {
                                            Self::transfer_gutter_bg(ui);
                                            if !editable { return; }
                                            let (lc, rc) = (self.memory_col(*lsec, mode_hint), self.memory_col(*rsec, mode_hint));
                                            let (into_l, into_r) = self.arrows_between_cols(&active_pair_cols, lc, rc, s);
                                            let need_w = 2.0 * Self::ARROW.x + Self::ARROW_GAP;
                                            let pad_x = ((ui.available_width() - need_w) * 0.5).max(0.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = Self::ARROW_GAP;
                                                if pad_x > 0.0 {
                                                    ui.add_space(pad_x - Self::ARROW_GAP.min(pad_x));
                                                }
                                                let say = |words: &str, into_c: Col| {
                                                    let rec = self.col_record(&active_pair_cols, into_c, s);
                                                    [Some(words.to_string()), self.fraction_words(rec), self.copy_note_bound_for(into_c.src, rec, into_c.section, &Bind::Menu).map(|(n, _)| n)]
                                                        .into_iter().flatten().collect::<Vec<_>>().join("\n\n")
                                                };
                                                if into_l {
                                                    let back = Self::arrow_words(&self.schema.camera.target_name(*rsec), &self.schema.camera.target_name(*lsec));
                                                    let b = Self::transfer_arrow_button(ui, "←", &say(&back, lc), Src::A.tone(ui.visuals()));
                                                    let kbd_l = table_focused && is_mem_cur && active_slot_id == Some(g_slot_base + 1);
                                                    if kbd_l { crate::window::widgets::paint_focus_ring_rect(ui, b.rect); }
                                                    if b.has_focus() { focus_now = Some(g.clone()); }
                                                    if b.clicked() || (kbd_l && mem_activate) { actions.extend(self.copy_row(linked, rc, lc)); }
                                                } else {
                                                    ui.allocate_exact_size(Self::ARROW, egui::Sense::hover());
                                                }
                                                if into_r {
                                                    let to = Self::arrow_words(&self.schema.camera.target_name(*lsec), &self.schema.camera.target_name(*rsec));
                                                    let b = Self::transfer_arrow_button(ui, "→", &say(&to, rc), Src::A.tone(ui.visuals()));
                                                    let kbd_r = table_focused && is_mem_cur && active_slot_id == Some(g_slot_base + 2);
                                                    if kbd_r { crate::window::widgets::paint_focus_ring_rect(ui, b.rect); }
                                                    if b.has_focus() { focus_now = Some(g.clone()); }
                                                    if b.clicked() || (kbd_r && mem_activate) { actions.extend(self.copy_row(linked, lc, rc)); }
                                                } else {
                                                    ui.allocate_exact_size(Self::ARROW, egui::Sense::hover());
                                                }
                                            });
                                        });
                                    }
                                }
                            }
                        });
                    }
                });
        });

        if let Some((stop_i, col_i)) = clicked_stop {
            self.focus = Focus::Items;
            self.cmp_mem.mem_bar_focus = None;
            self.cmp_mem.mem_bar_focus_id = None;
            self.cmp_mem.mem_saved_bar = None;
            self.cmp_mem.mem_last_in_table = true;
            next_stop_idx = stop_i;
            mem_col = col_i;
        }
        if stops_len > 0 {
            ui.ctx().data_mut(|d| d.insert_temp(mem_cursor_id, next_stop_idx.min(stops_len - 1)));
        }
        self.cmp_mem.mem_col = mem_col;
        if return_to_tabs {
            self.cmp_mem.mem_last_in_table = true;
            self.cmp_mem.mem_saved_bar = None;
            self.focus = Focus::Tabs;
        }
        if let Some((_, key)) = clicked_row {
            self.focus = Focus::Items;
            mem_kept_next = Some(key);
        }
        if let Some(k) = mem_kept_next {
            self.cmp_mem.mem_kept = Some(k);
        }
        if let Some((s, sec)) = open_edit {
            self.open_edit_memory(&s, sec);
        }
        let was = std::mem::replace(&mut self.cmp_mem.mem_focus_group, focus_now);
        if self.cmp_mem.mem_focus_group.is_none() {
            if let Some(id) = was.filter(|g| self.cmp_mem.mem_closed.contains(g)).and_then(|g| heads.get(&g).copied()) {
                ui.memory_mut(|m| m.request_focus(id));
                self.refocus = Some(id);
            }
        }
        if let Some(g) = toggle {
            if !self.cmp_mem.mem_closed.remove(&g) {
                self.cmp_mem.mem_closed.insert(g);
            }
        }
        actions
    }

    /// One wording per memory action, the same in Compare, on the Memories page and on the web page. Recalling a
    /// whole memory into the live settings: the button, its hover (with `every`, `whole_set_note`) and the status
    /// line after it (`from`: " from the web page", or nothing).
    pub(crate) fn recall_words(&self, m: usize, every: &str, from: &str) -> (String, String, String) {
        let name = self.schema.camera.target_name(m);
        let hint = self.schema.camera.text.memory_dial_hint.as_deref()
            .filter(|t| !t.is_empty() && self.schema.camera.is_dial(m));
        let hover = match hint {
            Some(h) => format!("Make the live settings what {name} holds (what {} does on the camera).{every}", h.replace("{m}", &m.to_string())),
            None => format!("Make the live settings what {name} holds (what recalling it on the camera does).{every}"),
        };
        (format!("Recall {name} ➡ Live"), hover, format!("{name} recalled into the live settings{from}; save, or write to the camera, to keep it"))
    }

    /// Registering the live settings into a whole memory, as `recall_words`.
    pub(crate) fn register_words(&self, m: usize, every: &str, from: &str) -> (String, String, String) {
        let name = self.schema.camera.target_name(m);
        let menu = self.schema.camera.text.memory_register_menu.as_deref().filter(|t| !t.is_empty());
        let hover = match menu {
            Some(r) => format!("Store the live settings into {name} (what {r} does on the camera).{every}"),
            None => format!("Store the live settings into {name} (what registering it on the camera does).{every}"),
        };
        (format!("Register Live ➡ {name}"), hover, format!("Live settings registered into {name}{from}; save, or write to the camera, to keep it"))
    }

    /// The sentence a whole-set button's hover ends with while a search or a tab narrows the rows shown: every
    /// setting the memories keep is copied all the same.
    pub(crate) fn whole_set_note(&self, narrowed: bool) -> String {
        if !narrowed { return String::new(); }
        format!(" All {} settings the memories keep are copied, not only the rows shown.", self.memory_rows().len())
    }

    /// A copy arrow's hover, in Compare and on the Memories page: "Put the value from Memory 1 into Live settings".
    pub(crate) fn arrow_words(from: &str, to: &str) -> String {
        format!("Put the value from {from} into {to}")
    }

    /// One value in a table of columns: a pale fill where it differs from the column it is compared with, orange
    /// with a pencil where it is your edit (the colour and the mark are kept for edits). A fixed width (`width`), or
    /// as wide as its text up to 300 points; the full text on hover when it is cut short.
    pub(crate) fn value_cell_w(ui: &mut egui::Ui, text: impl Into<RichText>, differs: bool, edited: bool, width: Option<f32>) -> egui::Response {
        let v = ui.visuals().clone();
        let fill = if differs { tone::differs(&v) } else { Color32::TRANSPARENT };
        let stroke = if edited { egui::Stroke::new(1.0_f32, tone::edit(&v)) } else { egui::Stroke::NONE };
        let text: RichText = text.into();
        let full = text.text().to_string();
        let shown = if edited { RichText::new(format!("{EDIT_MARK} {full}")).color(tone::edit(&v)) } else { text };
        let mut clipped = false;
        let r = egui::Frame::new().fill(fill).stroke(stroke).inner_margin(egui::Margin::symmetric(4, 1)).corner_radius(2.0)
            .show(ui, |ui| {
                // Subtract the Frame's 2×4px horizontal inner_margin (+ 2px breathing room) so the outer Frame rect
                // fits cleanly inside `width` and never clips its right-hand border/focus ring against the column clip rect.
                match width { Some(w) => ui.set_width((w - 10.0).max(16.0)), None => ui.set_max_width(300.0) }
                let plain_len_text = if edited { format!("{EDIT_MARK} {full}") } else { full.clone() };
                let font = egui::TextStyle::Body.resolve(ui.style());
                let text_w = ui.fonts(|f| f.layout_no_wrap(plain_len_text, font, Color32::WHITE).size().x);
                let label_r = ui.add(egui::Label::new(shown).truncate().selectable(false));
                clipped = text_w > label_r.rect.width() + 0.5;
            }).response;
        if clipped || full.chars().count() > 30 { r.on_hover_text(full) } else { r }
    }

    /// Every setting the memory sets keep, whatever the search and the Compare tab filter show: what recalling or
    /// registering a whole memory copies (the Memories page's buttons, Compare's Whole sets, the page's).
    pub(crate) fn memory_rows(&self) -> Vec<(String, String, Vec<Setting>)> {
        self.matrix_rows_for("", None).into_iter().filter(|r| r.2[0].in_sets).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_banks_cards_and_compare_modes_diff() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();

        let banks = app.memory_bank_list();
        assert!(banks.iter().any(|(name, secs, is_dial)| name == "Stills" && *is_dial && secs == &[1, 2, 3]));
        assert!(banks.iter().any(|(name, secs, is_dial)| name == "Movie" && !*is_dial && secs == &[4, 5, 6]));

        let cards = app.memory_summary_cards(&[1, 2, 3], &[0, 0, 0], Some("Stills"), &[]);
        assert_eq!(cards.len(), 3);
        assert!(cards.iter().all(|c| c.shoot_mode.is_some() && !c.exposure.is_empty() && !c.hud.is_empty()));

        let live_cards = app.memory_summary_cards(&[0], &[0], Some("Stills"), &[]);
        assert_eq!(live_cards.len(), 1);
        assert_eq!(live_cards[0].section, 0);
        assert_eq!(live_cards[0].diff_count, 0);
        assert!(live_cards[0].shoot_mode.is_some() && !live_cards[0].hud.is_empty());

        let (bank_secs, _) = app.active_bank_sections(&banks, &app.dial_sets());
        assert_eq!(bank_secs, vec![1, 2, 3]);
        assert_eq!(app.selected_bank_slot(&bank_secs), None, "all bank slots shown side by side by default");
        app.cmp_mem.mem_selected_slot = Some(3);
        assert_eq!(app.selected_bank_slot(&bank_secs), Some(3));
        app.cmp_mem.mem_selected_slot = Some(99);
        assert_eq!(app.selected_bank_slot(&bank_secs), None, "invalid slot falls back to all bank slots");

        let movie_rows: Vec<_> = app.memory_page_rows_for_mode("", Some("Movie")).iter().filter(|r| r.2[0].in_sets).cloned().collect();
        let shared = movie_rows.iter()
            .find(|r| r.2[0].in_sets && r.2[0].scalar && r.2[0].offered(false).len() >= 2 && app.locked_why(&r.2[0], 4).is_none())
            .expect("in_sets editable setting");
        let s = &shared.2[0];
        let was_4 = app.col_value(Col::a(4), s);
        let (other, _) = s.offered(false).into_iter().find(|(v, _)| Some(*v) != was_4).unwrap();
        assert!(app.apply(vec![Action::Set(4, s.slot(), other)]).is_none());
        let movie_pair = [app.memory_col(0, Some("Movie")), Col::a(4)];
        let movie_eff_menu = (!app.any_mode_col(&movie_pair)).then_some("Movie");
        let expected_movie_diffs = movie_rows.iter().filter(|r| {
            let lead = &r.2[0];
            let info = app.row_info(&movie_pair, None, lead);
            if !info.differs_at(1) {
                return false;
            }
            let cell_s = app.col_record(&movie_pair, Col::a(4), lead);
            info.edited[1] || app.cell_inactive_why(&movie_pair, Col::a(4), cell_s, movie_eff_menu).is_none()
        }).count();
        let cards_with_diff = app.memory_summary_cards(&[4], &[0], Some("Movie"), &movie_rows);
        assert_eq!(cards_with_diff[0].diff_count, expected_movie_diffs);

        // Default layout shows Live + all 3 dial slots side by side, and every row is strictly `in_sets`.
        let kept_in_sets: Vec<_> = app.memory_page_rows_for_mode("", Some("Stills")).iter().filter(|r| r.2[0].in_sets).cloned().collect();
        assert!(kept_in_sets.iter().all(|r| r.2[0].in_sets), "Memories must only include settings stored in memory sets");
        assert!(
            app.schema.settings.iter().any(|s| s.tab == "Setup" && !s.in_sets)
                && !kept_in_sets.iter().any(|(_, _, linked)| !linked[0].in_sets || linked[0].name == "Monitor Brightness"),
            "Body-global Setup settings not stored in memory slots must never appear in Memories"
        );
        let default_cols = app.active_memory_columns(&bank_secs);
        assert_eq!(default_cols, vec![0, 1, 2, 3]);
        let default_layout = app.memories_live_vs_bank_layout(default_cols, true);
        assert_eq!(default_layout.data_sections, vec![0, 1, 2, 3]);
        assert_eq!(default_layout.shown_pairs, vec![(0, 1), (1, 2), (2, 3)]);

        // Selecting 1 and 2 without Live compares Still Memory 1 directly against Still Memory 2.
        app.set_memory_columns(&bank_secs, Some(vec![1, 2]));
        assert_eq!(app.active_memory_columns(&bank_secs), vec![1, 2]);
        let pair_layout = app.memories_live_vs_bank_layout(app.active_memory_columns(&bank_secs), true);
        assert_eq!(pair_layout.shown_pairs, vec![(1, 2)]);
    }

    #[test]
    fn memories_and_compare_report_identical_diff_counts_across_live_modes_set_only_and_empty_slots() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        app.prefs.expert = false;
        app.prefs.flat_list = false;
        app.sync_expert_state();

        // 1. Mutate the open file's original state (simulating a camera-saved file, not unsaved user edits) so:
        //    - Live (`section 0`) was saved in Movie mode with a distinct Stills shadow copy vs Movie active value
        //      on a split per-mode setting (e.g. White Balance).
        //    - Memory-only (`area == "set"`) Shoot Mode differs between Still Memory 2 and Still Memory 3.
        //    - Still Memory 1 (`section 1`) carries the unregistered `Empty` marker (`Not set up on camera`),
        //      while Still Memory 2 and Still Memory 3 are registered and differ on an `in_sets` setting.
        let filled_spec = app.schema.camera.ui.as_ref().and_then(|u| u.memory_filled.as_ref()).cloned().expect("memory_filled");
        let filled_key = filled_spec.key.as_deref().unwrap();
        let filled_s = app.schema.settings[app.index_of_key(filled_key).unwrap()].clone();
        let filled_val = filled_spec.filled_values[0];
        let empty_val = (0..=2).find(|v| !filled_spec.filled_values.contains(v)).unwrap_or(0);

        let live_mode_spec = app.schema.camera.live_mode.clone().expect("live_mode");
        let live_mode_s = app.schema.settings[app.index_of_key(&live_mode_spec.key).unwrap()].clone();
        let movie_live_val = live_mode_spec.modes.iter()
            .find_map(|(k, v)| (v == "Movie").then(|| k.parse::<i64>().ok()).flatten())
            .expect("Movie live_mode code");

        let split_main = app.schema.settings.iter().find(|s| {
            s.in_sets && s.area == "global" && s.scalar && !s.copies.is_empty() && s.values.len() >= 3
                && app.copy_for_menu(s, "Still").is_some()
                && app.copy_for_menu(s, "Movie").is_some()
        }).cloned().expect("split per-mode setting");
        let split_still_copy = app.copy_for_menu(&split_main, "Still").unwrap().clone();
        let split_movie_copy = app.copy_for_menu(&split_main, "Movie").unwrap().clone();
        let v_a = split_main.values[0].0;
        let v_b = split_main.values[1].0;
        let v_c = split_main.values[2].0;

        let set_only = app.schema.settings.iter().find(|s| {
            s.area == "set" && s.in_sets && s.scalar && !s.expert && s.values.len() >= 2
                && app.menus_of(s).iter().any(|m| m == "Still")
        }).cloned().expect("set-only Stills setting");
        let sv_1 = set_only.values[0].0;
        let sv_2 = set_only.values[1].0;

        {
            let doc = app.doc.as_mut().unwrap();
            let put = |cs: &mut CamSet, sec: usize, id: u16, idx: Option<u16>, val: i64| {
                if let Some(rec) = cs.sections.get_mut(sec).and_then(|s| s.get_mut(id)) {
                    let _ = rec.put(idx, val);
                }
            };
            for cs in [&mut doc.original, &mut doc.edited] {
                // Save file in Movie mode: Live active + Movie copy = v_c, Stills shadow copy = v_a.
                put(cs, 0, live_mode_s.id, live_mode_s.index, movie_live_val);
                put(cs, 0, split_main.id, split_main.index, v_c);
                put(cs, 0, split_movie_copy.id, split_movie_copy.index, v_c);
                put(cs, 0, split_still_copy.id, split_still_copy.index, v_a);
                // Slot 1: unregistered (Empty), slots 2 & 3: registered.
                put(cs, 1, filled_s.id, filled_s.index, empty_val);
                put(cs, 2, filled_s.id, filled_s.index, filled_val);
                put(cs, 3, filled_s.id, filled_s.index, filled_val);
                // Slot 2 agrees with Stills Live (v_a), Slot 3 differs (v_b).
                for (sec, val) in [(1, v_c), (2, v_a), (3, v_b)] {
                    put(cs, sec, split_main.id, split_main.index, val);
                    put(cs, sec, split_still_copy.id, split_still_copy.index, val);
                }
                // Memory-only setting (`!kept_in(s, 0)`): Slot 2 = sv_1, Slot 3 = sv_2 -> must count as a diff!
                put(cs, 1, set_only.id, set_only.index, sv_1);
                put(cs, 2, set_only.id, set_only.index, sv_1);
                put(cs, 3, set_only.id, set_only.index, sv_2);
            }
            doc.opened = doc.opened.wrapping_add(1);
            doc.rev = doc.rev.wrapping_add(1);
        }
        assert_eq!(app.set_mode_in(Src::A, 0).as_deref(), Some("Movie"));
        assert!(app.section_memory_empty(Src::A, 1));
        assert!(!app.section_memory_empty(Src::A, 2));
        assert!(!app.section_memory_empty(Src::A, 3));

        // 2. Compare `Stills: Live, 1, 2, 3` vs Web Memories `Stills: Live, 1, 2, 3` (only_diff = true):
        //    unregistered slot 1 stays visible in cards & columns, set-only diff (2 vs 3) is included,
        //    Live uses its Stills copy (`v_a`, not Movie's `v_c`), and total diff count matches 100%.
        let still_mi = app.mode_index("Still").expect("Still menu");
        let cmp_with_live = vec![Col::with_mode(Src::A, 0, Some(still_mi)), Col::a(1), Col::a(2), Col::a(3)];
        let cmp_rows_live = app.compare_rows_in(None, &BarKey::All, "", &cmp_with_live);
        let cmp_diff_keys_live: Vec<String> = cmp_rows_live.iter()
            .filter(|r| app.row_info(&cmp_with_live, None, &r.2[0]).differs)
            .map(|r| r.2[0].key.clone())
            .collect();
        assert!(cmp_diff_keys_live.contains(&set_only.key), "set-only diff between 2 and 3 must appear");
        assert!(cmp_diff_keys_live.contains(&split_main.key), "split setting diff (Slot 3 vs Stills Live) must appear");

        let mem_live_reply = crate::web::tests::answer(
            &mut app,
            "memories",
            serde_json::json!({ "only_diff": true, "slots": [0, 1, 2, 3] }),
        );
        assert_eq!(mem_live_reply.status, 200);
        let mj_live: serde_json::Value = serde_json::from_slice(&mem_live_reply.body).unwrap();
        // Unregistered slot 1 remains visible in both `summary` cards and `active_cols` / `cells`!
        assert_eq!(mj_live["active_cols"], serde_json::json!([0, 1, 2, 3]));
        let summary_arr = mj_live["summary"].as_array().unwrap();
        assert_eq!(summary_arr.len(), 3);
        assert_eq!(summary_arr[0]["section"], 1);
        assert_eq!(summary_arr[0]["empty"], true);
        let mem_rows_live: Vec<&serde_json::Value> = mj_live["groups"].as_array().unwrap()
            .iter()
            .flat_map(|g| g["rows"].as_array().unwrap())
            .collect();
        let mem_diff_keys_live: Vec<String> = mem_rows_live.iter()
            .map(|r| r["key"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            mem_diff_keys_live, cmp_diff_keys_live,
            "Memories (Stills: Live, 1, 2, 3) and Compare (Stills: Live, 1, 2, 3) must produce identical diff rows"
        );
        let split_row = mem_rows_live.iter().find(|r| r["key"] == split_main.key).unwrap();
        assert_eq!(split_row["live"]["value"], serde_json::json!(v_a), "Memories Live column must read Stills copy, not Movie active record");
        assert_eq!(split_row["cells"][1]["differs"], serde_json::json!(false), "Slot 2 matches Stills Live");
        assert_eq!(split_row["cells"][2]["differs"], serde_json::json!(true), "Slot 3 differs from Stills Live");

        // 3. Toggle `Live` OFF (`Stills: 1, 2, 3`): leading Slot 1 is unregistered (`Empty`), so Slot 1
        //    stays visible (dimmed) while Slot 2 becomes the row baseline and Compare vs Memories diff counts match!
        let cmp_no_live = vec![Col::a(1), Col::a(2), Col::a(3)];
        let cmp_rows_no_live = app.compare_rows_in(Some("Still"), &BarKey::All, "", &cmp_no_live);
        let cmp_diff_keys_no_live: Vec<String> = cmp_rows_no_live.iter()
            .filter(|r| app.row_info(&cmp_no_live, None, &r.2[0]).differs)
            .map(|r| r.2[0].key.clone())
            .collect();

        let mem_no_live_reply = crate::web::tests::answer(
            &mut app,
            "memories",
            serde_json::json!({ "only_diff": true, "slots": [1, 2, 3] }),
        );
        assert_eq!(mem_no_live_reply.status, 200);
        let mj_no_live: serde_json::Value = serde_json::from_slice(&mem_no_live_reply.body).unwrap();
        assert_eq!(mj_no_live["active_cols"], serde_json::json!([1, 2, 3]));
        let mem_rows_no_live: Vec<&serde_json::Value> = mj_no_live["groups"].as_array().unwrap()
            .iter()
            .flat_map(|g| g["rows"].as_array().unwrap())
            .collect();
        let mem_diff_keys_no_live: Vec<String> = mem_rows_no_live.iter()
            .map(|r| r["key"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            mem_diff_keys_no_live, cmp_diff_keys_no_live,
            "Memories (Stills: 1, 2, 3) and Compare (Stills: 1, 2, 3) must produce identical diff rows when Slot 1 is unregistered"
        );
        let set_row = mem_rows_no_live.iter().find(|r| r["key"] == set_only.key).unwrap();
        assert_eq!(set_row["cells"][0]["inactive"], serde_json::json!(true), "unregistered Slot 1 stays visible and dimmed");
        assert_eq!(set_row["cells"][0]["differs"], serde_json::json!(false), "unregistered Slot 1 does not false-diff");
        assert_eq!(set_row["cells"][1]["differs"], serde_json::json!(false), "registered Slot 2 serves as baseline");
        assert_eq!(set_row["cells"][2]["differs"], serde_json::json!(true), "registered Slot 3 diffs against Slot 2");

        // Diagnostic check across all 16 shipped definitions on their sample files:
        // Compare default cols (`[Col::a(0), ...dial]` in opening menu) vs Memories (`[Still · Live, ...dial]`).
        let sample_entries = app.defs.samples();
        for (idx, _) in sample_entries {
            let mut a = App::new(vec![], Prefs::default());
            let model = a.defs.list[idx].model.clone();
            let fw = a.defs.list[idx].firmware().to_string();
            a.open_sample_by_camera_now(&model, &fw);
            a.prefs.expert = false;
            a.prefs.flat_list = false;
            a.sync_expert_state();
            let dial = a.dial_sets();
            if dial.is_empty() {
                continue;
            }
            let cmp_default_cols: Vec<Col> = std::iter::once(Col::a(0)).chain(dial.iter().copied().map(Col::a)).collect();
            let cmp_menu = (!a.any_mode_col(&cmp_default_cols)).then(|| a.compare_menu()).flatten();
            let cmp_rows = a.compare_rows_in(cmp_menu.as_deref(), &BarKey::All, "", &cmp_default_cols);

            let still_mi = cmp_menu.as_deref().and_then(|m| a.mode_index(m));
            let cmp_pinned_cols: Vec<Col> = std::iter::once(Col::with_mode(Src::A, 0, still_mi)).chain(dial.iter().copied().map(Col::a)).collect();
            let cmp_pinned_rows = a.compare_rows_in(None, &BarKey::All, "", &cmp_pinned_cols);

            let banks = a.memory_bank_list();
            let (bs, mh) = a.active_bank_sections(&banks, &dial);
            let mem_cols: Vec<Col> = std::iter::once(a.memory_col(0, mh.as_deref())).chain(bs.iter().copied().map(Col::a)).collect();
            let mem_all = a.memory_page_rows_for_cols("", mh.as_deref(), &mem_cols);
            let mem_in_sets_n = mem_all.iter().filter(|r| r.2[0].in_sets).count();
            if mh.is_some() {
                let cmp_pinned_in_sets = cmp_pinned_rows.iter().filter(|r| r.2[0].in_sets).count();
                assert_eq!(
                    mem_in_sets_n,
                    cmp_pinned_in_sets,
                    "{model} fw {fw}: Memories and Compare (mode-pinned Live) must agree on stored row count"
                );
            } else {
                let cmp_all_modes = a.compare_rows_in(None, &BarKey::All, "", &mem_cols);
                assert_eq!(
                    mem_in_sets_n,
                    cmp_all_modes.iter().filter(|r| r.2[0].in_sets).count(),
                    "{model} fw {fw}: Unbanked Memories and all-mode Compare must agree on stored row count"
                );
            }
            assert!(
                !mem_all.iter().any(|r| r.2[0].not_on_camera()),
                "{model} fw {fw}: not_on_camera rows must never leak outside Show hidden"
            );
            let _ = cmp_rows;
        }
    }

    #[test]
    fn memories_shoot_mode_recall_register_and_per_mode_huds_across_all_modes() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.prefs.expert = false;
        app.sync_expert_state();

        let mem_mode_key = app.schema.camera.exposure.as_ref().unwrap().memory_mode_key.clone();
        let mem_mode_s = app.schema.settings[app.index_of_key(&mem_mode_key).unwrap()].clone();
        let val_p = mem_mode_s.values.iter().find(|(_, l)| l == "P").unwrap().0;
        let val_a = mem_mode_s.values.iter().find(|(_, l)| l == "A").unwrap().0;
        let val_s = mem_mode_s.values.iter().find(|(_, l)| l == "S").unwrap().0;
        let val_m = mem_mode_s.values.iter().find(|(_, l)| l == "M").unwrap().0;

        // 1. Even if hardware-only registration stamp 0x11ad holds 1 (P), Stills Memories 2 & 3 must read
        //    exposure.memory_mode_key (`set:0x0b8d`) and show `A`!
        {
            let doc = app.doc.as_mut().unwrap();
            for sec in [2usize, 3usize] {
                for cs in [&mut doc.original, &mut doc.edited] {
                    if let Some(hw) = cs.sections.get_mut(sec).and_then(|s| s.get_mut(0x11ad)) {
                        let _ = hw.put(None, 1);
                    }
                    if let Some(mm) = cs.sections.get_mut(sec).and_then(|s| s.get_mut(mem_mode_s.id)) {
                        let _ = mm.put(mem_mode_s.index, val_a);
                    }
                }
            }
            doc.rev = doc.rev.wrapping_add(1);
        }
        app.caches.mem_cards_cache.borrow_mut().clear();
        let stills_cards = app.memory_summary_cards(&[1, 2, 3], &[0, 0, 0], Some("Stills"), &[]);
        assert_eq!(stills_cards[1].shoot_mode.as_ref().map(|x| x.caption.as_str()), Some("A"));
        assert_eq!(stills_cards[2].shoot_mode.as_ref().map(|x| x.caption.as_str()), Some("A"));

        // 2. Per-mode HUD captions across Stills, Movie, S&Q, and Time-lapse:
        //    - Stills includes Focus Mode & Metering (never dropped onto non-in_sets custom holds).
        //    - Movie top-4 shows Rec Rate, Format, Rec Set, Focus Mode (no S&Q FPS or Interval).
        //    - S&Q top-4 shows Rec Rate, S&Q FPS, Format, Rec Set (no Interval).
        //    - Time-lapse top-4 shows Rec Rate, Interval, Format, Rec Set (no S&Q FPS).
        let stills_caps: Vec<&str> = stills_cards[1].hud.iter().map(|i| i.caption.as_str()).collect();
        assert!(stills_caps.contains(&"Focus Mode"), "Stills HUD must include Focus Mode: {stills_caps:?}");
        assert!(stills_caps.contains(&"Metering"), "Stills HUD must include Metering: {stills_caps:?}");

        let movie_cards = app.memory_summary_cards(&[4, 5, 6], &[0, 0, 0], Some("Movie"), &[]);
        let movie_top4: Vec<&str> = movie_cards[0].hud.iter().take(4).map(|i| i.caption.as_str()).collect();
        assert_eq!(movie_top4, vec!["Rec Rate", "Format", "Rec Set", "Focus Mode"]);

        let sq_cards = app.memory_summary_cards(&[7, 8, 9], &[0, 0, 0], Some("S&Q"), &[]);
        let sq_top4: Vec<&str> = sq_cards[0].hud.iter().take(4).map(|i| i.caption.as_str()).collect();
        assert_eq!(sq_top4, vec!["Rec Rate", "S&Q FPS", "Format", "Rec Set"]);

        let tl_cards = app.memory_summary_cards(&[10, 11, 12], &[0, 0, 0], Some("Time-lapse"), &[]);
        let tl_top4: Vec<&str> = tl_cards[0].hud.iter().take(4).map(|i| i.caption.as_str()).collect();
        assert_eq!(tl_top4, vec!["Rec Rate", "Interval", "Format", "Rec Set"]);

        // 3. Whole-slot `Save Live Here` (0 -> sec) and `Load into Live` (sec -> 0) translate Shoot Mode
        //    between per-mode `global:*` codes and `set:0x0b8d` across Stills, Movie, S&Q, and Time-lapse!
        //    Unlock Stills Live Shoot Mode via Shooting Mode Dial -> Set with Menu first so Load into Live
        //    can also write Stills Live Shoot Mode.
        let dial_spec = app.schema.camera.ui.as_ref().and_then(|u| u.shoot_mode_dial.as_ref()).cloned().unwrap();
        let dial_s = app.schema.settings[app.index_of_key(dial_spec.override_key.as_deref().unwrap()).unwrap()].clone();
        let menu_ov_v = dial_spec.menu_override_value.unwrap();
        assert!(app.apply(vec![Action::Set(0, dial_s.slot(), menu_ov_v)]).is_none());

        // Mark slots 2, 5, 8, 11 registered so web recall is permitted on each bank.
        let filled_spec = app.schema.camera.ui.as_ref().and_then(|u| u.memory_filled.as_ref()).cloned().unwrap();
        let filled_s = app.schema.settings[app.index_of_key(filled_spec.key.as_deref().unwrap()).unwrap()].clone();
        let filled_v = filled_spec.filled_values[0];
        {
            let doc = app.doc.as_mut().unwrap();
            for sec in [2usize, 5, 8, 11] {
                for cs in [&mut doc.original, &mut doc.edited] {
                    if let Some(r) = cs.sections.get_mut(sec).and_then(|s| s.get_mut(filled_s.id)) {
                        let _ = r.put(filled_s.index, filled_v);
                    }
                }
            }
            doc.rev = doc.rev.wrapping_add(1);
        }

        for (mode_name, sec, want_code, mem_code_for_recall, recall_short) in [
            ("Stills", 2usize, "A", val_s, "S"),
            ("Movie", 5usize, "A", val_s, "S"),
            ("S&Q", 8usize, "M", val_a, "A"),
            ("Time-lapse", 11usize, "A", val_m, "M"),
        ] {
            let ts = app.schema.camera.main_tiles.as_ref().unwrap().0.iter().find(|t| t.name == mode_name).unwrap();
            let live_key = ts.tiles.iter().find(|t| t.role.as_deref() == Some("shoot_mode")).unwrap().keys[0].clone();
            let live_s = app.schema.settings[app.index_of_key(&live_key).unwrap()].clone();
            let live_target_v = live_s.values.iter().find(|(_, l)| short_mode_code(l) == want_code).unwrap().0;

            // Set Live Shoot Mode to `want_code` and destination slot's stored Shoot Mode to P (`val_p`),
            // then run whole-slot Register (Save Live Here: `0 -> sec`).
            assert!(app.apply(vec![
                Action::Set(0, live_s.slot(), live_target_v),
                Action::Set(sec, mem_mode_s.slot(), val_p),
            ]).is_none());
            let reg_acts = app.copy_memory_shoot_mode_actions(0, sec, Some(mode_name));
            assert!(!reg_acts.is_empty(), "{mode_name}: Save Live Here must produce Shoot Mode action");
            assert!(app.apply(reg_acts).is_none());
            app.caches.mem_cards_cache.borrow_mut().clear();
            let card_after_save = &app.memory_summary_cards(&[sec], &[0], Some(mode_name), &[])[0];
            assert_eq!(
                card_after_save.shoot_mode.as_ref().map(|x| x.caption.as_str()),
                Some(want_code),
                "{mode_name} slot {sec}: Save Live Here must store {want_code}"
            );

            // Now set slot `sec` to `mem_code_for_recall` and run Web `recall` (`slot_any: true`) -> Live must become `recall_short`!
            assert!(app.apply(vec![Action::Set(sec, mem_mode_s.slot(), mem_code_for_recall)]).is_none());
            if let Some(lm) = app.schema.camera.live_mode.clone() {
                if let Some((k, _)) = lm.modes.iter().find(|(_, m)| m.eq_ignore_ascii_case(mode_name)) {
                    let lm_s = app.schema.settings[app.index_of_key(&lm.key).unwrap()].clone();
                    let _ = app.apply(vec![Action::Set(0, lm_s.slot(), k.parse::<i64>().unwrap())]);
                }
            }
            let reply = crate::web::tests::answer(
                &mut app,
                "recall",
                serde_json::json!({ "memory": sec, "slot_any": true }),
            );
            assert_eq!(reply.status, 200, "{mode_name} recall status: {}", String::from_utf8_lossy(&reply.body));
            let live_now = app.doc.as_ref().unwrap().value(0, live_s.slot()).unwrap();
            let live_lbl = live_s.label_for(live_now).unwrap();
            assert_eq!(
                short_mode_code(live_lbl),
                recall_short,
                "{mode_name} slot {sec}: Load into Live must set Live Shoot Mode to {recall_short} (got {live_lbl})"
            );
        }
    }
}

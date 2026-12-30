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

    /// Display text for setting `s` in column `c`, combining shutter-speed fraction records outside Expert mode.
    pub(crate) fn memory_cell_text(&self, c: Col, s: &Setting) -> String {
        if let Some((n, d, _)) = self.combined_fraction(s) {
            return Self::format_fraction(self.col_value(c, &n), self.col_value(c, &d));
        }
        if s.text.is_some() {
            self.col_text(c, s).unwrap_or_default()
        } else {
            Self::describe(s, self.col_value(c, s))
        }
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
        let find_tile_set = |hint: Option<&str>| {
            let mt = cam.main_tiles.as_ref()?;
            hint.and_then(|h| mt.0.iter().find(|ts| ts.name.eq_ignore_ascii_case(h)))
                .or_else(|| mt.0.first())
        };
        let setting_val = |sec: usize, s: &Setting| -> (String, bool) {
            if sec > 0 && !s.in_sets {
                return ("—".into(), false);
            }
            let c = Col::a(sec);
            if s.text.is_some() {
                let txt = self.col_text(c, s).unwrap_or_default();
                let orig = doc.original.sections.get(sec).and_then(|x| x.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
                return (if txt.is_empty() { "—".into() } else { txt.clone() }, txt != orig);
            }
            let cur = self.col_value(c, s);
            let edited = doc.original_value(sec, s.slot()) != cur;
            let txt = Self::describe(s, cur);
            (txt, edited)
        };
        let keys_val = |sec: usize, keys: &[&str]| -> (String, bool) {
            let mut parts = Vec::new();
            let mut edited = false;
            for &k in keys {
                let Some(si) = self.index_of_key(k) else { continue };
                let s = &self.schema.settings[si];
                if sec > 0 && !s.in_sets {
                    continue;
                }
                let (txt, ed) = setting_val(sec, s);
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
            let col = Col::a(m);
            let ts = find_tile_set(hint);
            let tile_by = |captions: &[&str]| -> Option<&Tile> {
                let ts = ts?;
                captions.iter().find_map(|c| ts.tiles.iter().find(|t| t.caption.eq_ignore_ascii_case(c)))
            };

            // 1. Shoot Mode badge (`short_labels` from definition when present)
            let shoot_mode = {
                let mode_pair = |sec: usize| -> (String, String, bool) {
                    if let Some(t) = ts.and_then(|s| s.tiles.iter().find(|t| t.role.as_deref() == Some("shoot_mode"))) {
                        for k in t.keys_for(sec) {
                            if let Some(s) = self.index_of_key(k).map(|i| &self.schema.settings[i]) {
                                let (txt, edited) = setting_val(sec, s);
                                if txt != "—" {
                                    let sc = self.col_value(Col::a(sec), s)
                                        .and_then(|v| s.short_label_for(v))
                                        .map(str::to_string)
                                        .unwrap_or_else(|| short_mode_code(&txt));
                                    return (sc, txt, edited);
                                }
                            }
                        }
                    }
                    if let Some(hud) = cam.ui.as_ref().and_then(|u| u.memories_hud.as_ref()) {
                        if let Some(k) = hud.mode_key.as_deref() {
                            if let Some(s) = self.index_of_key(k).map(|i| &self.schema.settings[i]) {
                                let (txt, edited) = setting_val(sec, s);
                                if txt != "—" {
                                    let sc = self.col_value(Col::a(sec), s)
                                        .and_then(|v| s.short_label_for(v))
                                        .map(str::to_string)
                                        .unwrap_or_else(|| short_mode_code(&txt));
                                    return (sc, txt, edited);
                                }
                            }
                        }
                    }
                    if let Some(exp) = &cam.exposure {
                        let k = if sec == 0 { exp.mode_key.as_str() } else { exp.memory_mode_key.as_str() };
                        if !k.is_empty() {
                            if let Some(s) = self.index_of_key(k).map(|i| &self.schema.settings[i]) {
                                let (txt, edited) = setting_val(sec, s);
                                let sc = self.col_value(Col::a(sec), s)
                                    .and_then(|v| s.short_label_for(v))
                                    .map(str::to_string)
                                    .unwrap_or_else(|| short_mode_code(&txt));
                                return (sc, txt, edited);
                            }
                        }
                    }
                    if let Some(s) = find_named(sec, hint, &["Shoot Mode"]) {
                        let (txt, edited) = setting_val(sec, &s);
                        let sc = self.col_value(Col::a(sec), &s)
                            .and_then(|v| s.short_label_for(v))
                            .map(str::to_string)
                            .unwrap_or_else(|| short_mode_code(&txt));
                        return (sc, txt, edited);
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
                    if let Some(t) = tile_by(&["Aperture"]) {
                        for k in t.keys_for(sec) {
                            if let Some(si) = self.index_of_key(k) {
                                let s = &self.schema.settings[si];
                                if sec > 0 && !s.in_sets {
                                    continue;
                                }
                                let v = self.col_value(Col::a(sec), s);
                                let txt = format_aperture_val(s, v);
                                if txt != "—" {
                                    return (txt, doc.original_value(sec, s.slot()) != v, Some(t.caption.clone()));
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
                        let v = self.col_value(Col::a(sec), s);
                        return (format_aperture_val(s, v), doc.original_value(sec, s.slot()) != v, Some(s.display_title()));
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
                .map(|h| if is_video_bank { h.video_items.as_slice() } else { h.stills_items.as_slice() })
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
            let edited_count = kept.iter().filter(|r| {
                let s = &r.2[0];
                if let Some((n, d, _)) = self.combined_fraction(s) {
                    doc.original_value(m, n.slot()) != self.col_value(col, &n)
                        || doc.original_value(m, d.slot()) != self.col_value(col, &d)
                } else {
                    doc.original_value(m, s.slot()) != self.col_value(col, s)
                }
            }).count();
            let diff_count = if m == base || (is_empty && edited_count == 0) {
                0
            } else {
                kept.iter().filter(|r| self.mem_cols_differ(base, m, &r.2[0])).count()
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

    /// Resolve the single memory slot currently inspected beside Live in the active bank.
    pub(crate) fn selected_bank_slot(&self, bank_secs: &[usize]) -> Option<usize> {
        self.cmp_mem.mem_selected_slot.filter(|s| bank_secs.contains(s)).or_else(|| bank_secs.first().copied())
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

    /// Register a Memories header control or slot card in `mem_bar_rows[row_idx]`, paint its focus ring
    /// when active, and return `true` when keyboard `Enter`/`Space` activated it this frame.
    fn register_mem_bar_slot(
        &self,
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

    /// Top mode-bank selector (`Stills`, `Movie`, …) and handoff button into unified Compare for all bank slots.
    fn memories_bank_bar_ui(&mut self, ui: &mut egui::Ui, banks: &[(String, Vec<usize>, bool)], dial: &[usize]) {
        let mut next_bank: Option<(MemBank, Option<usize>)> = None;
        let view_w = (ui.clip_rect().width() - 12.0).max(220.0);
        let show_modes = banks.len() >= 2 || !self.schema.camera.modes().is_empty();
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(view_w);
            if show_modes {
                ui.label(RichText::new("Shooting Mode:").strong());
                for (mode, secs, is_dial) in banks {
                    let on = (*is_dial && matches!(self.cmp_mem.mem_bank, MemBank::Dial))
                        || matches!(&self.cmp_mem.mem_bank, MemBank::Mode(n) if n == mode);
                    let lbl = self.schema.camera.bank_range_label(mode, secs);
                    let tip = match (secs.first(), secs.last()) {
                        (Some(&first), Some(&last)) if self.expert_tech_details() => {
                            if first == last {
                                format!("Show {mode} memory slots beside Live settings (section {first})")
                            } else {
                                format!("Show {mode} memory slots beside Live settings (sections {first}–{last})")
                            }
                        }
                        _ => format!("Show {mode} memory slots beside Live settings"),
                    };
                    let resp = ui.selectable_label(on, lbl).on_hover_text(tip);
                    let kbd_act = self.register_mem_bar_slot(ui, 0, &resp, None);
                    if (resp.clicked() || kbd_act) && !on {
                        let b = if *is_dial { MemBank::Dial } else { MemBank::Mode(mode.clone()) };
                        next_bank = Some((b, secs.first().copied()));
                    }
                    if resp.clicked() {
                        self.focus = Focus::Items;
                        self.cmp_mem.mem_bar_focus_id = Some(resp.id);
                    }
                }
            }
            let (bank_secs, bank_mode) = self.active_bank_sections(banks, dial);
            if !bank_secs.is_empty() {
                if show_modes {
                    ui.separator();
                }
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
        if let Some((b, first_slot)) = next_bank {
            self.cmp_mem.mem_bank = b;
            self.cmp_mem.mem_selected_slot = first_slot;
            self.cmp_mem.mem_kept = None;
        }
    }

    fn memories_live_vs_bank_layout(
        &self,
        data_sections: Vec<usize>,
        editable: bool,
    ) -> MemoriesLayout {
        let mut table_cols = vec![MemTableCol::Data(0)];
        let mut shown_pairs = Vec::new();
        for &m in &data_sections {
            if editable {
                table_cols.push(MemTableCol::Gutter {
                    left: 0,
                    right: m,
                    label: "⇄".into(),
                    hover: format!("Copy between Live settings and {}", self.schema.camera.target_name(m)),
                });
            }
            table_cols.push(MemTableCol::Data(m));
            shown_pairs.push((0, m));
        }
        MemoriesLayout { table_cols, data_sections, shown_pairs }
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
        let every = self.whole_set_note(!self.search.trim().is_empty());
        let mut clicked_slot: Option<usize> = None;
        let mut whole_copy: Option<(usize, usize, String)> = None;

        ui.add_space(4.0);
        let v = ui.visuals().clone();
        let slot_heading = match (&self.schema.camera.memory_sets, mode_hint) {
            (Some(m), _) if !m.dial.is_empty() && bank_sections == m.dial.as_slice() => {
                "Mode-Dial Presets — click a slot to see or edit what it changes from Live".to_string()
            }
            (_, Some(mode)) if !mode.is_empty() => {
                format!("{mode} Memory Slots — click a slot to see or edit what it changes from Live")
            }
            _ => "Memory Slots — click a slot to see or edit what it changes from Live".to_string(),
        };
        let mut clicked_slot_focus: Option<egui::Id> = None;
        let collapsing = egui::CollapsingHeader::new(RichText::new(slot_heading).small().strong())
            .id_salt("mem_slot_overview")
            .default_open(true)
            .show(ui, |ui| {
                // Clamp layout to the ScrollArea viewport width so cards and the baseline bar wrap instead of
                // growing the ScrollArea content bounds rightward.
                let view_w = (ui.clip_rect().width() - 32.0).max(220.0);
                if let Some(live) = &live_card {
                    let bar_w = (view_w - 24.0).max(180.0);
                    egui::Frame::new()
                        .fill(tone::mix(v.panel_fill, tone::raised(&v), 0.5))
                        .stroke(v.widgets.noninteractive.bg_stroke)
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(bar_w);
                                ui.set_max_width(bar_w);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Live Settings (Baseline)").strong());
                                    if let Some(sm) = &live.shoot_mode {
                                        egui::Frame::new()
                                            .fill(tone::boxed(&v))
                                            .stroke(v.widgets.noninteractive.bg_stroke)
                                            .corner_radius(2.0)
                                            .inner_margin(egui::Margin::symmetric(5, 1))
                                            .show(ui, |ui| {
                                                let col = if sm.edited { tone::edit(&v) } else { v.strong_text_color() };
                                                ui.label(RichText::new(&sm.caption).small().strong().color(col))
                                                    .on_hover_text(&sm.text);
                                            });
                                    }
                                    if live.edited_count > 0 {
                                        ui.label(RichText::new(format!("{EDIT_MARK} {}", live.edited_count)).small().color(tone::edit(&v)).strong());
                                    }
                                    let live_strip: Vec<&MemorySummaryItem> = live.exposure.iter()
                                        .filter(|it| it.text.trim() != "—")
                                        .chain(live.hud.iter().take(4))
                                        .collect();
                                    if !live_strip.is_empty() {
                                        ui.separator();
                                    }
                                    let small = egui::TextStyle::Small.resolve(ui.style());
                                    for (idx, item) in live_strip.iter().enumerate() {
                                        if idx > 0 {
                                            ui.label(RichText::new("·").small().color(tone::weak(&v)));
                                        }
                                        let val_txt = if item.edited { format!("{EDIT_MARK} {}", item.text) } else { item.text.clone() };
                                        let mut job = egui::text::LayoutJob::default();
                                        job.append(&format!("{}: ", item.caption), 0.0, egui::TextFormat::simple(small.clone(), tone::weak(&v)));
                                        let val_color = if item.edited { tone::edit(&v) } else { v.text_color() };
                                        job.append(&val_txt, 0.0, egui::TextFormat::simple(small.clone(), val_color));
                                        ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend))
                                            .on_hover_text(format!("{}: {}", item.caption, item.text));
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);
                }

                let cols: usize = if view_w >= 760.0 { 3 } else if view_w >= 480.0 { 2 } else { 1 };
                let gap = 10.0_f32;
                let outer_w = ((view_w - gap * (cols - 1) as f32) / cols as f32).floor().max(180.0);
                let inner_w = (outer_w - 24.0).max(150.0);

                for (ri, chunk) in slot_cards.chunks(cols).enumerate() {
                    if ri > 0 {
                        ui.add_space(6.0);
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for card in chunk {
                            let is_selected = Some(card.section) == selected_slot;
                            let upper_id = ui.make_persistent_id(("mem_card_upper", card.section));
                            let hovered = ui.ctx().read_response(upper_id).is_some_and(|r| r.hovered());
                            let fill = if is_selected {
                                tone::mix(tone::raised(&v), v.selection.bg_fill, 0.16)
                            } else if hovered {
                                tone::mix(tone::raised(&v), v.selection.bg_fill, 0.08)
                            } else {
                                tone::raised(&v)
                            };
                            let stroke = if is_selected {
                                v.widgets.hovered.bg_stroke
                            } else if hovered {
                                egui::Stroke::new(1.2_f32, tone::mix(v.widgets.hovered.bg_stroke.color, tone::focus(&v), 0.5))
                            } else if card.edited_count > 0 {
                                egui::Stroke::new(1.0_f32, tone::edit(&v).gamma_multiply(0.65))
                            } else {
                                v.widgets.noninteractive.bg_stroke
                            };
                            let card_frame = egui::Frame::new()
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(2.0)
                                .inner_margin(egui::Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(inner_w);
                                        ui.set_max_width(inner_w);
                                        let upper_resp = ui.vertical(|ui| {
                                            ui.set_width(inner_w);
                                            ui.set_max_width(inner_w);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.add(egui::Label::new(RichText::new(&card.name).strong()).selectable(false));
                                                if is_selected {
                                                    ui.label(RichText::new("● Selected").small().color(tone::focus(&v)).strong());
                                                }
                                                if card.empty {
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
                                                let diff_lbl = if card.empty && card.edited_count == 0 {
                                                    String::new()
                                                } else {
                                                    match card.diff_count {
                                                        0 => "Matches Live".to_string(),
                                                        1 => "1 change from Live".to_string(),
                                                        n => format!("{n} changes from Live"),
                                                    }
                                                };
                                                if !diff_lbl.is_empty() {
                                                    ui.label(RichText::new(diff_lbl).small().color(tone::weak(&v)));
                                                }
                                                if card.edited_count > 0 {
                                                    ui.label(RichText::new(format!("{EDIT_MARK} {}", card.edited_count)).small().color(tone::edit(&v)).strong());
                                                }
                                            });
                                            // Hero HUD bar: boxed Shoot Mode + 4 exposure tiles (capped cleanly to inner_w)
                                            if card.shoot_mode.is_some() || !card.exposure.is_empty() {
                                                let hero_fill = tone::mix(v.panel_fill, tone::boxed(&v), 0.55);
                                                let hero_w = (inner_w - 14.0).max(120.0);
                                                egui::Frame::new()
                                                    .fill(hero_fill)
                                                    .stroke(v.widgets.noninteractive.bg_stroke)
                                                    .corner_radius(2.0)
                                                    .inner_margin(egui::Margin::symmetric(6, 4))
                                                    .show(ui, |ui| {
                                                        ui.vertical(|ui| {
                                                            ui.set_max_width(hero_w);
                                                            ui.horizontal_wrapped(|ui| {
                                                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 2.0);
                                                                if let Some(sm) = &card.shoot_mode {
                                                                    let box_stroke = if sm.edited {
                                                                        egui::Stroke::new(1.0_f32, tone::edit(&v))
                                                                    } else if sm.differs {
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
                                                                    } else if card.empty {
                                                                        val = val.color(tone::weak(&v));
                                                                    } else if exp.differs {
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
                                            // 2-column camera HUD parameter grid (clamped strictly to card width so 960px never overflows)
                                            if !card.hud.is_empty() {
                                                ui.add_space(2.0);
                                                let col_gap_hud = 6.0_f32;
                                                let cell_w = ((inner_w - col_gap_hud) / 2.0).floor().max(64.0);
                                                for pair in card.hud.chunks(2) {
                                                    ui.horizontal(|ui| {
                                                        ui.set_max_width(inner_w);
                                                        ui.spacing_mut().item_spacing.x = col_gap_hud;
                                                        for item in pair {
                                                            ui.vertical(|ui| {
                                                                ui.set_width(cell_w);
                                                                ui.set_max_width(cell_w);
                                                                ui.spacing_mut().item_spacing.y = 0.0;
                                                                ui.add(egui::Label::new(RichText::new(&item.caption).small().color(tone::weak(&v))).truncate().selectable(false));
                                                                let mut txt = RichText::new(if item.edited { format!("{EDIT_MARK} {}", item.text) } else { item.text.clone() }).small();
                                                                if item.edited {
                                                                    txt = txt.color(tone::edit(&v)).strong();
                                                                } else if card.empty {
                                                                    txt = txt.color(tone::weak(&v));
                                                                } else if item.differs {
                                                                    txt = txt.strong().background_color(tone::differs(&v));
                                                                }
                                                                ui.add(egui::Label::new(txt).truncate().selectable(false))
                                                                    .on_hover_text(format!("{}: {}", item.caption, item.text));
                                                            });
                                                        }
                                                    });
                                                }
                                            }
                                            ui.add_space(3.0);
                                        }).response;
                                        let upper_hit = named(
                                            ui.interact(upper_resp.rect, upper_id, egui::Sense::click().union(egui::Sense::focusable_noninteractive()))
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .on_hover_text(format!("Click to inspect {} beside Live", self.section_tooltip(card.section))),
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
                                        ui.separator();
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
                                    });
                                });
                            if self.workspace_pane_focused(ui.ctx(), Focus::Items)
                                && self.cmp_mem.mem_bar_focus.is_some()
                                && self.cmp_mem.mem_bar_focus_id == Some(upper_id)
                            {
                                crate::window::widgets::paint_focus_ring_rect(ui, card_frame.response.rect);
                            }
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
            self.cmp_mem.mem_selected_slot = Some(sec);
            self.cmp_mem.mem_kept = None;
            if let Some(fid) = clicked_slot_focus {
                self.focus = Focus::Items;
                self.cmp_mem.mem_bar_focus = Some((1, 0));
                self.cmp_mem.mem_bar_focus_id = Some(fid);
            }
        }
        if let Some((from_sec, to_sec, said)) = whole_copy {
            let mem_rows = self.memory_rows();
            self.copying_over(mem_rows.iter());
            for r in &mem_rows {
                actions.extend(self.copy_row(&r.2, Col::a(from_sec), Col::a(to_sec)));
            }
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
        ui.heading(self.memories_title());
        ui.label(RichText::new(self.memories_lead()).small().color(tone::weak(ui.visuals())));
        ui.add_space(6.0);

        self.memories_bank_bar_ui(ui, &banks, &dial);
        if self.mode != Mode::Edit {
            return actions;
        }

        let (bank_secs, mode_hint) = self.active_bank_sections(&banks, &dial);
        let all = self.memory_page_rows_for_mode(&self.search, mode_hint.as_deref());
        let kept: Vec<&(String, String, Vec<Setting>)> = all.iter().filter(|r| r.2[0].in_sets).collect();
        let selected_slot = self.selected_bank_slot(&bank_secs);
        self.cmp_mem.mem_selected_slot = selected_slot;

        actions.extend(self.memories_summary_cards_ui(ui, &bank_secs, selected_slot, mode_hint.as_deref(), &kept, editable));

        let focus_secs: Vec<usize> = selected_slot.into_iter().collect();
        let layout = self.memories_live_vs_bank_layout(focus_secs, editable);

        let Some(rows) = self.memories_filter_bar_ui(ui, &kept, mode_hint.as_deref(), &layout.shown_pairs, &layout.data_sections, editable, &mut actions) else {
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
        shown_pairs: &[(usize, usize)],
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
            let diff_label = "Only rows that differ from Live";
            let diff_hover = "Show only the settings where a memory holds another value than the live settings";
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
                    if all_btn.clicked() {
                        self.focus = Focus::Items;
                        self.cmp_mem.mem_bar_focus_id = Some(all_btn.id);
                    }
                }
                for (tab, count) in &tabs {
                    let on = self.cmp_mem.mem_tab_filter.as_deref() == Some(tab.as_str());
                    let lbl = RichText::new(format!("{tab} ({count})")).color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                    let tb_btn = ui.selectable_label(on, lbl);
                    let tb_kbd = self.register_mem_bar_slot(ui, 4, &tb_btn, None);
                    if tb_btn.clicked() || tb_kbd {
                        self.cmp_mem.mem_tab_filter = if on { None } else { Some(tab.clone()) };
                        if tb_btn.clicked() {
                            self.focus = Focus::Items;
                            self.cmp_mem.mem_bar_focus_id = Some(tb_btn.id);
                        }
                    }
                }
            });
        }
        ui.add_space(6.0);

        let active_pair_cols: Vec<Col> = data_sections.iter().copied().map(Col::a).collect();
        let eff_menu: Option<String> = mode_hint.and_then(|m| self.schema.camera.menu_of_mode(m)).map(|m| m.name.clone());
        let rows: Vec<&(String, String, Vec<Setting>)> = kept.iter()
            .copied()
            .filter(|(t, _, _)| self.cmp_mem.mem_tab_filter.as_deref().is_none_or(|f| f == t.as_str()))
            .filter(|r| {
                let s = &r.2[0];
                !self.prefs.memories_only_diff
                    || self.cmp_mem.mem_kept.as_deref() == Some(s.key.as_str())
                    || data_sections.iter().any(|&sec| self.mem_col_edited(Col::a(sec), s))
                    || shown_pairs.iter().any(|&(l, r_sec)| {
                        let rc = Col::a(r_sec);
                        let r_inact = self.mem_cell_stored(rc, s)
                            && !self.mem_col_edited(rc, s)
                            && self.cell_inactive_why(&active_pair_cols, rc, s, eff_menu.as_deref()).is_some();
                        !r_inact && self.mem_cols_differ(l, r_sec, s)
                    })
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
                                let copied = self.copy_group_rows(&rows, Col::a(from_sec), Col::a(to_sec), actions);
                                let mut msg = format!("{copied} row(s) copied from {fnm} into {tnm}");
                                if let Some(rem) = self.empty_dest_reminder(Col::a(to_sec)) {
                                    msg.push(' ');
                                    msg.push_str(&rem);
                                }
                                self.status = msg;
                                ui.close_menu();
                            }
                        }
                    }
                }).response.on_hover_text("Copy only the currently filtered rows between Live and this memory slot");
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
        let active_pair_cols: Vec<Col> = data_sections.iter().copied().map(Col::a).collect();
        let eff_menu: Option<String> = mode_hint.and_then(|m| self.schema.camera.menu_of_mode(m)).map(|m| m.name.clone());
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
            mem_cursor = 0;
            self.cmp_mem.mem_col = 0;
            mem_scroll_now = true;
        }
        let nav_y = std::mem::take(&mut self.cmp_mem.mem_nav_y);
        let nav_x = std::mem::take(&mut self.cmp_mem.mem_nav_x);
        let mem_activate = std::mem::take(&mut self.cmp_mem.mem_nav_activate);
        let mut return_to_bars = false;
        if stops_len > 0 && self.cmp_mem.mem_bar_focus.is_none() && self.focus == Focus::Items {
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
                                                        let copied = self.copy_group_rows(grp_rows, Col::a(from_sec), Col::a(to_sec), &mut actions);
                                                        let mut msg = format!("{copied} row(s) in {group} copied from {fnm} into {tnm}");
                                                        if let Some(rem) = self.empty_dest_reminder(Col::a(to_sec)) {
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
                                        let (into_l, into_r) = self.arrows_between(Col::a(*lsec), Col::a(*rsec), s);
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
                                let into = shown_data_cols.iter().copied().find(|&sec| kept_in(s, sec)).unwrap_or(0);
                                open_edit = Some((s.clone(), into));
                            }
                        }
                        let top = body.ui_mut().cursor().top();
                        let on_screen = top <= clip.bottom() + row_h * 4.0 && top + row_h >= clip.top() - row_h * 4.0;
                        let row_has_focus = is_mem_cur || self.cmp_mem.mem_focus_group.as_deref() == Some(g.as_str());
                        let row_has_picker = active_pick.is_some_and(|pid| shown_data_cols.iter().any(|&sec| Self::picker_id(s, Col::a(sec)) == pid));
                        if !on_screen && !row_has_focus && !row_has_picker {
                            body.row(row_h, |mut tr| {
                                for _ in 0..total_cols {
                                    tr.col(|_| {});
                                }
                            });
                            continue;
                        }
                        let mut slot_seq = 0usize;
                        body.row(row_h, |mut tr| {
                            tr.set_selected(table_focused && is_mem_cur);
                            tr.col(|ui| {
                                ui.scope(|ui| {
                                    ui.set_width(ui.max_rect().width());
                                    let name_rt = if table_focused && is_mem_cur {
                                        RichText::new(self.flat_setting_title(group, s)).strong().color(tone::chosen_text(ui.visuals()))
                                    } else {
                                        RichText::new(self.flat_setting_title(group, s))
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
                                        let into = shown_data_cols.iter().copied().find(|&sec| kept_in(s, sec)).unwrap_or(0);
                                        open_edit = Some((s.clone(), into));
                                    }
                                });
                            });

                            for col_spec in table_cols {
                                match col_spec {
                                    MemTableCol::Data(sec) => {
                                        slot_seq += 1;
                                        let cell_slot = slot_seq * 10;
                                        let c = Col::a(*sec);
                                        let stored = self.mem_cell_stored(c, s);
                                        let is_edited = self.mem_col_edited(c, s);
                                        let inactive_why = if stored && !is_edited {
                                            self.cell_inactive_why(&active_pair_cols, c, s, eff_menu.as_deref())
                                        } else {
                                            None
                                        };
                                        let is_inactive = inactive_why.is_some();
                                        let differs = *sec != 0 && !is_inactive && self.mem_cols_differ(0, *sec, s);
                                        let cell_text = if stored { self.memory_cell_text(c, s) } else { "—".to_string() };
                                        let v = self.col_value(c, s);
                                        let changeable = editable && self.cell_editable(c, linked);
                                        let pick_id = Self::picker_id(s, c);

                                        tr.col(|ui| {
                                            let row_lit = table_focused && is_mem_cur;
                                            let shown_rt = if !stored || is_inactive {
                                                RichText::new(cell_text).color(if row_lit { tone::chosen_text(ui.visuals()) } else { tone::weak(ui.visuals()) })
                                            } else if row_lit && !differs && !is_edited {
                                                RichText::new(cell_text).color(tone::chosen_text(ui.visuals()))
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
                                            if let Some(w_txt) = self.unnamed_why(s, v) { resp = resp.on_hover_text(w_txt); }
                                            if is_edited { resp = resp.on_hover_text(format!("was {}", self.col_was(c, s))); }
                                            if let Some((why, _)) = self.locked_why(s, c.section) { resp = resp.on_hover_text(why); }
                                            if let Some(why) = self.fraction_words(s) { resp = resp.on_hover_text(why); }
                                            if let Some((note, _)) = self.copy_note(s, c.section) { resp = resp.on_hover_text(note); }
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
                                            if changeable && self.compare_picker(ui, pick_id, &resp, c, linked, &mut actions) {
                                                mem_kept_next = Some(s.key.clone());
                                            }
                                            let copy_targets: Vec<Col> = if !editable || self.compare_why(s).is_some() {
                                                Vec::new()
                                            } else {
                                                shown_data_cols.iter().copied()
                                                    .filter(|&dst| dst != *sec && kept_in(s, dst) && !self.locked(s, dst))
                                                    .map(Col::a)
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
                                                    open_edit = Some((s.clone(), c.section));
                                                    ui.close_menu();
                                                }
                                                if is_edited && editable {
                                                    let (words, acts) = self.cell_revert_for(linked, c);
                                                    if ui.button(words).clicked() {
                                                        actions.extend(acts);
                                                        ui.close_menu();
                                                    }
                                                }
                                                if editable {
                                                    if let Some((words, fix)) = self.put_back_choice_for(linked, c) {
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
                                            let (lc, rc) = (Col::a(*lsec), Col::a(*rsec));
                                            let (into_l, into_r) = self.arrows_between(lc, rc, s);
                                            let need_w = 2.0 * Self::ARROW.x + Self::ARROW_GAP;
                                            let pad_x = ((ui.available_width() - need_w) * 0.5).max(0.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = Self::ARROW_GAP;
                                                if pad_x > 0.0 {
                                                    ui.add_space(pad_x - Self::ARROW_GAP.min(pad_x));
                                                }
                                                let say = |words: &str, into: usize| {
                                                    [Some(words.to_string()), self.fraction_words(s), self.copy_note(s, into).map(|(n, _)| n)]
                                                        .into_iter().flatten().collect::<Vec<_>>().join("\n\n")
                                                };
                                                if into_l {
                                                    let back = Self::arrow_words(&self.schema.camera.target_name(*rsec), &self.schema.camera.target_name(*lsec));
                                                    let b = Self::transfer_arrow_button(ui, "←", &say(&back, *lsec), Src::A.tone(ui.visuals()));
                                                    let kbd_l = table_focused && is_mem_cur && active_slot_id == Some(g_slot_base + 1);
                                                    if kbd_l { crate::window::widgets::paint_focus_ring_rect(ui, b.rect); }
                                                    if b.has_focus() { focus_now = Some(g.clone()); }
                                                    if b.clicked() || (kbd_l && mem_activate) { actions.extend(self.copy_row(linked, rc, lc)); }
                                                } else {
                                                    ui.allocate_exact_size(Self::ARROW, egui::Sense::hover());
                                                }
                                                if into_r {
                                                    let to = Self::arrow_words(&self.schema.camera.target_name(*lsec), &self.schema.camera.target_name(*rsec));
                                                    let b = Self::transfer_arrow_button(ui, "→", &say(&to, *rsec), Src::A.tone(ui.visuals()));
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
            next_stop_idx = stop_i;
            mem_col = col_i;
        }
        if stops_len > 0 {
            ui.ctx().data_mut(|d| d.insert_temp(mem_cursor_id, next_stop_idx.min(stops_len - 1)));
        }
        self.cmp_mem.mem_col = mem_col;
        if return_to_tabs {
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

    /// Whether two sections differ on `s` (combining fraction parts outside Expert mode).
    /// Settings stored only in memories (`!kept_in(s, 0)`) do not count as differing against Live section `0`.
    pub(crate) fn mem_cols_differ(&self, left_sec: usize, right_sec: usize, s: &Setting) -> bool {
        if !kept_in(s, left_sec) || !kept_in(s, right_sec) {
            return false;
        }
        let (l, r) = (Col::a(left_sec), Col::a(right_sec));
        if let Some((n, d, _)) = self.combined_fraction(s) {
            return (self.col_value(l, &n), self.col_value(l, &d)) != (self.col_value(r, &n), self.col_value(r, &d));
        }
        if s.text.is_some() {
            self.col_text(l, s) != self.col_text(r, s)
        } else {
            self.col_value(l, s) != self.col_value(r, s)
        }
    }

    /// Whether `s` holds a value in column `c`.
    pub(crate) fn mem_cell_stored(&self, c: Col, s: &Setting) -> bool {
        if let Some((n, dn, _)) = self.combined_fraction(s) {
            self.col_value(c, &n).is_some() && self.col_value(c, &dn).is_some()
        } else if s.text.is_some() {
            self.col_text(c, s).is_some()
        } else {
            self.col_value(c, s).is_some()
        }
    }

    /// Whether `s` was edited relative to original in column `c`.
    pub(crate) fn mem_col_edited(&self, c: Col, s: &Setting) -> bool {
        if !kept_in(s, c.section) {
            return false;
        }
        self.doc.as_ref().is_some_and(|d| {
            if let Some((n, dn, _)) = self.combined_fraction(s) {
                (kept_in(&n, c.section) && d.original_value(c.section, n.slot()) != self.col_value(c, &n))
                    || (kept_in(&dn, c.section) && d.original_value(c.section, dn.slot()) != self.col_value(c, &dn))
            } else if s.text.is_some() {
                d.original.sections.get(c.section).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()) != self.col_text(c, s)
            } else {
                d.original_value(c.section, s.slot()) != self.col_value(c, s)
            }
        })
    }

    /// Whether a memory's column holds another value of `s` than the live settings (its text or fraction parts).
    pub(crate) fn memory_differs(&self, c: Col, s: &Setting) -> bool {
        self.mem_cols_differ(0, c.section, s)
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
                match width { Some(w) => ui.set_width(w), None => ui.set_max_width(300.0) }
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
        assert_eq!(app.selected_bank_slot(&bank_secs), Some(1));
        app.cmp_mem.mem_selected_slot = Some(3);
        assert_eq!(app.selected_bank_slot(&bank_secs), Some(3));
        app.cmp_mem.mem_selected_slot = Some(99);
        assert_eq!(app.selected_bank_slot(&bank_secs), Some(1), "invalid slot falls back cleanly");

        let rows = app.matrix_rows_for("", None);
        let kept_in_sets: Vec<_> = rows.iter().filter(|r| r.2[0].in_sets).cloned().collect();
        let shared = rows.iter()
            .find(|r| r.2[0].in_sets && r.2[0].scalar && r.2[0].offered(false).len() >= 2 && app.locked_why(&r.2[0], 1).is_none())
            .expect("in_sets editable setting");
        let s = &shared.2[0];
        let was_4 = app.col_value(Col::a(4), s);
        let (other, _) = s.offered(false).into_iter().find(|(v, _)| Some(*v) != was_4).unwrap();
        assert!(!app.mem_cols_differ(1, 4, s) || app.col_value(Col::a(1), s) != was_4);
        assert!(app.apply(vec![Action::Set(4, s.slot(), other)]).is_none());
        let now_1 = app.col_value(Col::a(1), s);
        assert_eq!(app.mem_cols_differ(1, 4, s), now_1 != Some(other));
        assert!(app.mem_col_edited(Col::a(4), s));
        let cards_with_diff = app.memory_summary_cards(&[4], &[0], Some("Movie"), &kept_in_sets);
        assert_eq!(cards_with_diff[0].diff_count, kept_in_sets.iter().filter(|r| app.mem_cols_differ(0, 4, &r.2[0])).count());
    }
}

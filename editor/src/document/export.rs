//! What the editor exports: the CSV of a set or of Compare's columns, and the layout of a file for support.

use crate::*;

/// A spreadsheet cell of the CSV export: quoted, its quotes doubled. A text a spreadsheet would take for a formula
/// (starting with =, +, -, @, a tab or a carriage return, as a copyright or artist text from a shared file may) gets
/// a ' in front, so it stays text; a plain number ("-0.3") is left as it is.
fn csv_cell(t: &str) -> String {
    // a sign, digits, and at most one point with digits on both sides
    let number = |s: &str| {
        let s = s.strip_prefix(['+', '-']).unwrap_or(s);
        let (int, frac) = s.split_once('.').unwrap_or((s, "0"));
        !int.is_empty() && !frac.is_empty() && int.chars().chain(frac.chars()).all(|c| c.is_ascii_digit())
    };
    let formula = t.starts_with(['=', '+', '-', '@', '\t', '\r']) && !number(t);
    let t = if formula { format!("'{t}") } else { t.to_string() };
    format!("\"{}\"", t.replace('"', "\"\""))
}

impl App {
    /// Write the settings as a spreadsheet-friendly CSV (export only: the camera file is never
    /// built from a CSV, so a stray edit in a spreadsheet cannot corrupt a settings file).
    /// Edit mode: the set being edited, one row per setting (with file B's value when loaded).
    /// Compare mode: the rows and columns currently shown.
    pub(crate) fn export_csv(&mut self, ctx: &egui::Context) {
        let Some(doc) = self.primary_doc() else { return };
        let stem = doc.path.file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "CAMSET".into());
        let suggested = if self.mode == Mode::Compare { format!("{stem}_compare.csv") } else { format!("{stem}_{}.csv", self.schema.camera.target_name(self.target).replace(' ', "_").to_lowercase()) };
        self.ask(ctx, DialogKind::ExportCsv, Some(suggested));
    }

    /// Write the CSV export as `p`, the name the Export CSV dialog gave: Compare mode's columns as shown, or Edit
    /// mode's set with the search and Only edited.
    pub(crate) fn export_csv_to(&mut self, p: PathBuf) {
        if self.primary_doc().is_none() { return; }
        if p.parent().is_some_and(Self::is_own_folder) {
            self.status = "Not exported: those folders hold the editor's backups; choose another folder".into();
            return;
        }
        let matches_open = self.doc.as_ref().is_some_and(|d| same_file(&p, &d.path))
            || self.compare.as_ref().is_some_and(|d| same_file(&p, &d.path))
            || self.base.as_ref().is_some_and(|(bp, _)| same_file(&p, bp))
            || self.ftp_doc.as_ref().is_some_and(|f| same_file(&p, &f.path));
        if matches_open {
            self.status = "Not exported: refusing to overwrite an open settings file; choose a CSV filename".into();
            return;
        }
        let compare = (self.mode == Mode::Compare && self.cols.len() >= 2).then_some((self.cols.as_slice(), self.diff_filter(), self.show_raw));
        let (text, n) = self.csv_text_filtered(self.compare_menu().as_deref(), compare, self.target, &self.search, &self.compare_key(), self.only_changed);
        match write_atomic(&p, text.as_bytes()) {
            Ok(_) => self.status = format!("Exported {n} rows to {}", p.display()),
            Err(e) => self.status = format!("Not exported: {}{}", io_words(&e, true), details(self.expert_tech_details(), format_args!("{}: {e}", p.display()))),
        }
    }

    /// CSV export for the side-by-side Shooting Modes Compare session across `mode_cols`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn live_modes_csv_text(
        &self,
        src: Src,
        mode_cols: &[String],
        slot: Option<usize>,
        entry: &BarKey,
        q: &str,
        only_diff: bool,
        include_mode_only: bool,
        raw: bool,
    ) -> (String, usize) {
        if self.set_for(src).is_none() || mode_cols.len() < 2 {
            return (String::new(), 0);
        }
        let quote = csv_cell;
        let expert = self.expert_tech_details();
        let mut head = vec!["Tab".to_string(), "Group".into(), "Setting".into()];
        if expert {
            head.push("Record".into());
        }
        head.extend(mode_cols.iter().map(|m| {
            let title = match (slot, self.mode_section_for(src, m, slot)) {
                (Some(_), Some(sec)) => format!("{m} ({})", self.schema.camera.target_name(sec)),
                _ => m.clone(),
            };
            quote(&title)
        }));
        let mut lines = vec![head.join(",")];
        let mut n = 0;
        let rows = self.live_mode_union_rows(entry, q, mode_cols, slot);
        for row in &rows {
            let ev = self.eval_live_mode_row(src, mode_cols, row, slot, false);
            if only_diff && !(ev.differs || (include_mode_only && ev.mode_only)) {
                continue;
            }
            let frac = self.combined_fraction(&row.2[0]);
            let name = frac.as_ref().map_or_else(|| self.full_name(&row.2[0]), |(_, _, cap)| cap.clone());
            let mut csv_row = vec![quote(&ev.tab), quote(&ev.group), quote(&name)];
            if expert {
                csv_row.push(format!("0x{:04x}", row.2[0].id));
            }
            for cell in &ev.cells {
                let t = if !cell.present {
                    String::new()
                } else if raw && cell.record.text.is_none() && frac.is_none() {
                    if let Some(v) = cell.val {
                        format!("{} [{}]", cell.text, v)
                    } else {
                        cell.text.clone()
                    }
                } else {
                    cell.text.clone()
                };
                csv_row.push(quote(&t));
            }
            lines.push(csv_row.join(","));
            n += 1;
        }
        (format!("\u{feff}{}\n", lines.join("\n")), n)
    }

    /// The CSV export and its number of rows, Compare's in the camera's menu the window shows (`csv_text_in`).
    #[cfg(test)]
    pub(crate) fn csv_text(&self, compare: Option<(&[Col], bool, bool)>, target: usize, q: &str, entry: &BarKey, only_changed: bool) -> (String, usize) {
        self.csv_text_in(self.compare_menu().as_deref(), compare, target, q, entry, only_changed)
    }

    /// The CSV export and its number of rows, delegating to `csv_text_filtered`.
    #[cfg(test)]
    pub(crate) fn csv_text_in(&self, menu: Option<&str>, compare: Option<(&[Col], bool, bool)>, target: usize, q: &str, entry: &BarKey, only_changed: bool) -> (String, usize) {
        self.csv_text_filtered(
            menu,
            compare.map(|(cols, only_diff, raw)| (cols, if only_diff { DiffFilter::Diffs } else { DiffFilter::All }, raw)),
            target,
            q,
            entry,
            only_changed,
        )
    }

    /// The CSV export and its number of rows. `compare`: the columns (the first is the baseline), diff filter,
    /// raw values beside the labels, the rows of Compare's Menu entry `entry` in the camera's menu `menu` as
    /// Compare shows them (`compare_rows`): its Tab column the entry or tab a row is under, its Group the group, Setting
    /// the row's title, each value the record the row shows in that menu. Else the settings of set `target` (`entry`
    /// unused). `q` is a search as the search box takes it, `only_changed` Edit mode's Only edited.
    pub(crate) fn csv_text_filtered(&self, menu: Option<&str>, compare: Option<(&[Col], DiffFilter, bool)>, target: usize, q: &str, entry: &BarKey, only_changed: bool) -> (String, usize) {
        if self.primary_doc().is_none() { return (String::new(), 0); }
        let quote = csv_cell;
        let mut lines: Vec<String> = Vec::new();
        let mut n = 0;
        if let Some((cols, diff_filter, raw)) = compare.filter(|(cols, _, _)| cols.len() >= 2) {
            // the record number is Expert mode's, as in the set's export
            let expert = self.expert_tech_details();
            let mut head = vec!["Tab".to_string(), "Group".into(), "Setting".into()];
            if expert {
                head.push("Record".into());
            }
            head.extend(cols.iter().map(|c| quote(&self.col_name_with_file(*c))));
            lines.push(head.join(","));
            for (tab, group, linked) in self.compare_rows_in(menu, entry, q, cols).iter() {
                let s = &linked[0];
                // the window's standing of the row (`row_info`: its baseline the first column that keeps its setting)
                let info = self.row_info(cols, None, s);
                let differs = info.differs;
                if !diff_filter.keeps(differs) {
                    continue;
                }
                // the definition's full name of the record the row shows, whatever the menu titles it
                let frac = self.combined_fraction(s);
                let name = frac.as_ref().map_or_else(|| self.full_name(s), |(_, _, cap)| cap.clone());
                let mut row = vec![quote(tab), quote(group), quote(&name)];
                if expert {
                    row.push(format!("0x{:04x}", s.id));
                }
                for (i, c) in cols.iter().enumerate() {
                    let stored = info.stored[i];
                    let cs = self.col_record(cols, *c, s);
                    let v = info.vals[i];
                    let text = if !stored {
                        String::new()
                    } else if let Some((n, d, _)) = &frac {
                        let nr = self.col_record(cols, *c, n);
                        let dr = self.col_record(cols, *c, d);
                        Self::format_fraction(self.col_value(*c, nr), self.col_value(*c, dr))
                    } else if cs.text.is_some() {
                        self.col_text(*c, cs).unwrap_or_default()
                    } else {
                        Self::describe(cs, v)
                    };
                    row.push(quote(&if raw && stored && cs.text.is_none() && frac.is_none() { format!("{text} [{}]", v.map(|v| v.to_string()).unwrap_or_default()) } else { text }));
                }
                lines.push(row.join(","));
                n += 1;
            }
        } else {
            let Some(doc) = &self.doc else { return (String::new(), 0) };
            // the record number, the stored number and the mapping team's note are Expert mode's
            let expert = self.expert_tech_details();
            let head: &[&str] = if expert { &["Tab", "Group", "Setting", "Record", "Value", "Raw", "Original", "Note"] } else { &["Tab", "Group", "Setting", "Value", "Original"] };
            lines.push(head.join(","));
            let tab_idx = |t: &str| self.schema.tabs.iter().position(|x| x == t).unwrap_or(99);
            let q = q.to_lowercase();
            let mut list: Vec<&Setting> = self.settings_in(target, None)
                .filter(|s| q.is_empty() || Self::matches_query(s, &q))
                .filter(|s| !only_changed || Self::setting_changed_in(doc, target, s))
                .collect();
            list.sort_by_key(|s| (tab_idx(&s.tab), s.order));
            // the rows written so far, by name
            let mut written: std::collections::HashMap<&str, Vec<&Setting>> = Default::default();
            for s in list {
                // one setting kept in several records: one row (`Setting::twin_of`); a setting of the same name in
                // another group is a row of its own
                let same = written.entry(s.name.as_str()).or_default();
                if same.iter().any(|o| o.twin_of(s)) {
                    continue;
                }
                same.push(s);
                let cur = doc.value(target, s.slot());
                let orig = doc.original_value(target, s.slot());
                let value = match s.text {
                    Some(_) => doc.edited.sections.get(target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default(),
                    None => Self::describe(s, cur),
                };
                let was = quote(&if let Some(orig_rec) = s.text.as_ref().and_then(|_| doc.original.sections.get(target)?.get(s.id)) {
                    let orig_text = orig_rec.text().unwrap_or_default();
                    if orig_text != value { orig_text } else { String::new() }
                } else if cur != orig {
                    Self::describe(s, orig)
                } else {
                    String::new()
                });
                let row = if expert {
                    vec![quote(&s.tab), quote(&s.group), quote(&s.name), format!("0x{:04x}", s.id), quote(&value), cur.map(|v| v.to_string()).unwrap_or_default(), was, quote(&s.note)]
                } else {
                    vec![quote(&s.tab), quote(&s.group), quote(&s.name), quote(&value), was]
                };
                lines.push(row.join(","));
                n += 1;
            }
        }
        // a byte-order mark so Excel opens the file as UTF-8
        (format!("\u{feff}{}\n", lines.join("\n")), n)
    }

    /// Ask where to save a file's record layout (`layout_json`); `on_dialog` writes it.
    pub(crate) fn export_layout(&mut self, ctx: &egui::Context, layout: String) {
        self.ask(ctx, DialogKind::ExportLayout(layout), Some("camera_layout.json".into()));
    }

    /// A file's record layout (ids and shapes, no values) as JSON, so support for its firmware
    /// can be added.
    pub(crate) fn layout_json(c: &CamSet) -> String {
        let sections: Vec<serde_json::Value> = c.sections.iter().map(|s| serde_json::json!({
            "records": s.records.iter().map(|r| serde_json::json!([r.id, r.elem_size, r.count])).collect::<Vec<_>>()
        })).collect();
        let doc = serde_json::json!({
            "model": c.model(),
            "timestamp": c.timestamp(),
            "firmware": c.firmware(),
            "firmware_bytes": c.firmware_bytes().iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "video_system": c.video_system().map(|(v, name)| serde_json::json!({ "byte": format!("{v:02x}"), "name": name })),
            "header_checksum_ok": c.header_checksum_ok(),
            "trailer_checksum_ok": c.trailer_checksum_ok(),
            "signature": c.layout_signature(),
            "sections": sections,
        });
        serde_json::to_string_pretty(&doc).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The CSV of a set has one row per setting as the Menu shows them: a setting kept in several records once (its
    /// records folded, `Setting::twin_of`), but every setting of a name other groups share (PP1's to PP11's Black
    /// Level, the Recall Custom holds) a row of its own. Outside Expert mode no Record, Raw or Note column (record
    /// numbers and the mapping team's notes); in Expert mode those three. The window's and the page's export alike.
    #[test]
    fn the_csv_of_a_set_has_every_setting() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let list: Vec<Setting> = app.settings_in(0, None).cloned().collect();
        let rows = list.iter().enumerate().filter(|(i, s)| !list[..*i].iter().any(|o| o.twin_of(s))).count();
        assert!(rows > 1800, "{rows} rows for {} settings", list.len());
        let (text, n) = app.csv_text(None, 0, "", &BarKey::All, false);
        assert_eq!(n, rows, "one row per setting, records of one setting once");
        let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
        assert_eq!((lines[0], lines.len()), ("Tab,Group,Setting,Value,Original", rows + 1));
        for pp in 1..=11 {
            assert!(lines.iter().any(|l| l.contains(&format!("\"Picture Profile PP{pp}\",\"Black Level\""))), "PP{pp}'s Black Level");
        }
        let noted = list.iter().find(|s| s.note.len() > 40 && !s.note.contains('"')).expect("a setting with a note");
        assert!(!text.contains(&noted.note), "no mapping note outside Expert mode");
        // Drive Mode's two records: one row
        let drive = list.iter().find(|s| s.key == "global:0x02b5").unwrap();
        assert_eq!(lines.iter().filter(|l| l.contains(&format!("\"{}\",\"{}\",\"Drive Mode\",", drive.tab, drive.group))).count(), 1);
        app.prefs.expert = true;
        let (text, n) = app.csv_text(None, 0, "", &BarKey::All, false);
        let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
        assert_eq!(lines[0], "Tab,Group,Setting,Record,Value,Raw,Original,Note");
        assert!(n >= rows && text.contains(&noted.note));
        // the page's export is the same text
        app.prefs.expert = false;
        let r = crate::web::tests::answer(&mut app, "csv", serde_json::json!({ "target": 0 }));
        assert_eq!(String::from_utf8(r.body).unwrap(), app.csv_text(None, 0, "", &BarKey::All, false).0);
    }

    /// In a camera menu, Compare's CSV names each row by the full definition name of the bound record
    /// ("ISO (stills)" in every menu when saved in Stills) so the exported CSV stays unambiguous outside Expert mode.
    #[test]
    fn the_compare_csv_names_each_record_in_full_in_a_menu() {
        let (app, dir, user) = crate::test_support::sample_app("csv_menus", Some(crate::test_support::stub_menus));
        let iso = app.schema.settings.iter().find(|s| s.key == "global:0x0334").cloned().unwrap();
        let mode = app.set_mode(0).expect("the sample names the mode it was saved in");
        let bound = app.schema.settings.iter().find(|s| iso.copies.contains(&s.key) && s.copy_for.contains(&mode)).cloned().unwrap();
        let (text, _) = app.csv_text_in(Some("Movie"), Some((&[Col::a(0), Col::a(1)], false, false)), 0, "", &BarKey::All, false);
        let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().skip(1).collect();
        let rows = app.compare_rows(Some("Movie"), &BarKey::All, "");
        assert_eq!(lines.len(), rows.len());
        for (line, (tab, group, linked)) in lines.iter().zip(rows.iter()) {
            let want = format!("{},{},{},", csv_cell(tab), csv_cell(group), csv_cell(&app.full_name(&linked[0])));
            assert!(line.starts_with(&want), "{line} / {want}");
        }
        assert!(rows.iter().any(|r| r.2[0].key == bound.key), "the Movie menu's row shows the copy of the file's saved mode");
        assert!(lines.iter().any(|l| l.contains(&format!(",{},", csv_cell(&bound.name)))), "{}", bound.name);
        crate::test_support::done(&dir, &user);
    }

    /// E-29: a CSV cell a spreadsheet would take for a formula stays text; numbers and plain words are as they were.
    #[test]
    fn csv_cells_never_formulas() {
        assert_eq!(csv_cell("=HYPERLINK(\"http://x\",\"y\")"), "\"'=HYPERLINK(\"\"http://x\"\",\"\"y\"\")\"");
        for t in ["+1+cmd", "-2+3", "@SUM(A1)", "\tx", "\rx", "+0.3 EV", "-", "-1.", "+.5"] {
            assert!(csv_cell(t).starts_with("\"'"), "{t}");
        }
        for t in ["-0.3", "+1.0", "42", "-7", "ISO 50", "Off", "", "a=b"] {
            assert_eq!(csv_cell(t), format!("\"{t}\""), "{t}");
        }
    }

    #[test]
    fn export_csv_refuses_open_dat_paths_and_own_backup_folder() {
        let dir = std::env::temp_dir().join(format!("camset_export_guard_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let dat_a = dir.join("CAMSET01.DAT");
        let original = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
        std::fs::write(&dat_a, original).unwrap();

        let mut app = App::new(vec![], Prefs::default());
        app.open(dat_a.clone());

        app.export_csv_to(dat_a.clone());
        assert!(app.status.contains("refusing to overwrite an open settings file"), "{}", app.status);
        assert_eq!(std::fs::read(&dat_a).unwrap(), original);

        let own_csv = App::originals_dir().join("leak.csv");
        app.export_csv_to(own_csv.clone());
        assert!(app.status.contains("editor's backups"), "{}", app.status);
        assert!(!own_csv.exists());

        let ok_csv = dir.join("export.csv");
        app.export_csv_to(ok_csv.clone());
        assert!(app.status.starts_with("Exported "), "{}", app.status);
        assert!(std::fs::read_to_string(&ok_csv).unwrap().contains("Tab,Group,Setting"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

use crate::*;

#[cfg(test)]
pub(crate) mod copy_tests {
    use super::*;

    /// File B and the base are read with file A's definition and copied from into A. Another model's file, where A's
    /// names mean nothing, is not compared: the status (the page: its refusal) says what it is and why. One from another
    /// firmware of the same camera is compared, with a line the window's Compare bar and the page's draw, and the status
    /// says, naming the firmware and what it means (copies take only the settings that sit where the editor expects
    /// them in both: `copies_leave_other_shapes_alone` and `the_page_leaves_other_shapes_alone`). A file A opened while
    /// B is open closes a B of another model, and says why; a B of another firmware stays, with the line.
    #[test]
    fn compare_takes_only_a_file_of_file_as_camera() {
        use crate::write::safety_tests::{other_firmware, other_model};
        let dir = std::env::temp_dir().join(format!("camset_compare_like_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, c: &CamSet| { let p = dir.join(name); std::fs::write(&p, c.to_bytes()).unwrap(); p };
        let (model, firmware) = (file("MODEL.DAT", &other_model()), file("OLD.DAT", &other_firmware()));
        let note = |name: &str| format!("{name} is from firmware 2.00 of this camera, file A from firmware 4.00. A firmware update can move settings: the editor reads both files the way file A's firmware keeps them, so a setting the other firmware keeps elsewhere can show a wrong value here, and only the settings that sit where the editor expects them in both files are copied across.");
        let state = |app: &mut App| -> serde_json::Value { serde_json::from_slice(&crate::web::tests::answer(app, "state", serde_json::json!({})).body).unwrap() };
        // what the window's Compare bar draws (its second frame)
        let drawn = |app: &mut App| -> Vec<String> {
            let ctx = egui::Context::default();
            let mut frame = eframe::Frame::_new_kittest();
            let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(app, ctx, &mut frame));
            crate::test_support::texts(&ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(app, ctx, &mut frame)).shapes)
        };
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        // another model: not compared, as B or as the base, in the window and on the page
        app.open_compare(model.clone());
        assert!(app.compare.is_none() && app.mode != Mode::Compare, "not opened");
        assert!(app.status.starts_with("Not compared: file B is from a ILCE-0TEST (firmware 4.00) and file A from a ILCE-1M2.") && app.status.contains("camera definition"), "{}", app.status);
        let r = crate::web::tests::upload(&mut app, "open_b", &other_model().to_bytes(), "MODEL_B.DAT");
        let j: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
        assert!(r.status == 409 && j["error"].as_str().unwrap().starts_with("Not compared: file B is from a ILCE-0TEST"), "{j}");
        assert!(app.compare.is_none());
        // another firmware of the same camera: compared, with the line in the window, on the page and in the status
        app.open_compare(firmware.clone());
        assert!(app.compare.is_some() && app.mode == Mode::Compare, "{}", app.status);
        assert_eq!(app.firmware_note(), Some(note("File B")));
        assert!(app.status.ends_with(&note("File B")), "{}", app.status);
        assert!(drawn(&mut app).contains(&format!("⚠ {}", note("File B"))), "the window's Compare bar draws the line");
        assert_eq!(state(&mut app)["compare"]["firmware_note"], serde_json::json!(note("File B")));
        app.open_base(model.clone());
        assert!(app.base.is_none() && app.status.starts_with("Not compared: the base file is from a ILCE-0TEST"), "{}", app.status);
        app.open_base(firmware.clone());
        assert!(app.base.is_some() && app.firmware_note() == Some(format!("{} {}", note("File B").split(" A firmware").next().unwrap(), note("The base file"))), "{:?}", app.firmware_note());
        app.close_base();
        // the page's open_b of another firmware: compared, the line in its state
        assert_eq!(crate::web::tests::upload(&mut app, "open_b", &other_firmware().to_bytes(), "OLD_B.DAT").status, 200);
        assert_eq!(state(&mut app)["compare"]["firmware_note"], serde_json::json!(note("File B")));
        // file B of file A's firmware: no line
        let same = file("SAME.DAT", &app.doc.as_ref().unwrap().edited.clone());
        app.open_compare(same.clone());
        assert!(app.firmware_note().is_none() && state(&mut app)["compare"]["firmware_note"].is_null());
        assert!(!drawn(&mut app).iter().any(|t| t.contains("A firmware update can move settings")));
        // a file A of another firmware opened while B is open: B stays, with the line, and the status says it
        app.open(firmware);
        assert_eq!(app.compare.as_ref().map(|d| d.path.clone()), Some(same.clone()));
        let back = "File B is from firmware 4.00 of this camera, file A from firmware 2.00.";
        assert!(app.firmware_note().is_some_and(|n| n.starts_with(back)) && app.status.contains(back), "{}", app.status);
        // a file A of another model: B closes, and the status says why
        app.open(model);
        assert!(app.compare.is_none() && app.status.contains("Not compared: file B is from a ILCE-1M2 (firmware 4.00) and file A from a ILCE-0TEST."), "{}", app.status);
        assert!(app.cols.iter().all(|c| c.src == Src::A));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Copying a memory's value into Live (and Live into every memory) really changes file A.
    #[test]
    fn copy_between_live_and_memories() {
        // a file this layout's bodies wrote, from private/ when it is there (its header naming the definition's model,
        // firmware and layout), else the built-in sample
        let sample = crate::test_support::private_files(|c, def| {
            c.checksums_ok() && def.camera.knows(c) && def.layout(&c.layout_signature()).is_some()
                && def.camera.dial().first().is_some_and(|&m| def.settings.iter().any(|s| {
                    s.in_sets && s.scalar && s.area == "global" && !App::expert_only(s)
                        && c.sections.first().and_then(|sec| sec.get(s.id)).and_then(|r| r.get(s.index))
                            .zip(c.sections.get(m).and_then(|sec| sec.get(s.id)).and_then(|r| r.get(s.index)))
                            .is_some_and(|(l, r)| l != r)
                }))
        })
            .into_iter().next()
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions").join("ILCE-1M2_fw4.00.DAT"));
        let mut app = App::new(vec![], Prefs::default());
        app.open(sample);
        assert!(app.editable(), "sample must be editable");
        let dial = app.dial_sets();
        assert!(!dial.is_empty());
        // a setting stored in the memories whose Memory 1 value differs from Live (not one of Expert mode's own records,
        // which Compare copies in Expert mode only: `expert_why`)
        let s = app.schema.settings.iter().filter(|s| s.in_sets && s.scalar && s.area == "global" && !App::expert_only(s))
            .find(|s| { let l = app.col_value(Col::a(0), s); let m = app.col_value(Col::a(dial[0]), s); l.is_some() && m.is_some() && l != m })
            .cloned().expect("a setting that differs between Live and Memory 1");
        let want = app.col_value(Col::a(dial[0]), &s);
        let acts = app.copy_row(std::slice::from_ref(&s), Col::a(dial[0]), Col::a(0));
        assert!(!acts.is_empty());
        app.apply(acts);
        assert_eq!(app.col_value(Col::a(0), &s), want, "{} not copied into Live", s.name);
        // with Live and every memory shown, Live copies into all the memories
        app.cols = std::iter::once(0).chain(dial.iter().copied()).map(Col::a).collect();
        let targets = app.copy_targets(Col::a(0), &s);
        assert_eq!(targets, dial.iter().map(|d| Col::a(*d)).collect::<Vec<_>>());
        let mut acts = Vec::new();
        for t in &targets { acts.extend(app.copy_row(std::slice::from_ref(&s), Col::a(0), *t)); }
        app.apply(acts);
        for d in &dial { assert_eq!(app.col_value(Col::a(*d), &s), want, "{} not copied into section {d}", s.name); }
        // a live-only setting offers Live alone
        if let Some(lo) = app.schema.settings.iter().find(|s| !s.in_sets && s.area == "global").cloned() {
            assert_eq!(app.copy_targets(Col::a(dial[0]), &lo), vec![Col::a(0)]);
        }
    }

    /// Compare shows one row per setting as the Edit page has it (`same_row`): the records the editor writes together are
    /// one row, and a parameter of a family (each Picture Profile's Black Level) is a row of its own under its own group,
    /// which names the profile, so copying it from file B changes that one only; what the window's and the page's
    /// summaries count are those rows.
    #[test]
    fn compare_rows_are_one_per_setting() {
        let mut app = App::new(vec![], Prefs::default());
        // as before menus, whatever the shipped definition lists (this test is not about the menus)
        crate::test_support::as_before_menus(&mut app);
        app.open_sample_now();
        let rows = app.matrix_rows_for("", None);
        assert!(rows.iter().all(|r| r.2.iter().all(|s| app.same_row(&r.2[0], s))), "a row holds linked records only");
        let keys: Vec<&str> = rows.iter().flat_map(|r| r.2.iter().map(|s| s.key.as_str())).collect();
        let unique: std::collections::HashSet<&str> = keys.iter().copied().collect();
        assert_eq!(keys.len(), unique.len(), "each setting once");
        // (My Menu's places, rows of Compare outside Expert mode too since its left bar is Edit's, are linked from My
        // Menu's page, never as a row of a tab: no page link takes one there)
        for r in rows.iter().filter(|r| !app.is_mymenu_place(&r.2[0])) {
            let linked = app.web_linked(0, &r.2[0].key).unwrap();
            let mut a: Vec<&str> = linked.iter().map(|s| s.key.as_str()).collect();
            let mut b: Vec<&str> = r.2.iter().map(|s| s.key.as_str()).collect();
            a.sort_unstable();
            b.sort_unstable();
            assert_eq!(a, b, "Compare's row holds what the Edit page and the page link, for {}", r.2[0].name);
        }
        // two settings of one name in two groups of a family: rows of their own, each under its own group
        let fam = app.schema.camera.families.iter().find(|f| !f.prefix.is_empty()).cloned().expect("a family");
        let (one, two) = rows.iter().filter(|r| r.1.starts_with(&fam.prefix) && r.2[0].scalar && app.locked_why(&r.2[0], 0).is_none() && app.shape_ok_in(&r.2[0], 0))
            .find_map(|r| rows.iter().find(|o| o.2[0].name == r.2[0].name && o.1 != r.1 && o.2[0].scalar && app.locked_why(&o.2[0], 0).is_none()).map(|o| (r.clone(), o.clone())))
            .expect("one parameter in two profiles");
        assert!(one.1 != two.1 && one.2[0].key != two.2[0].key);
        // file B holds other values in both; copying the first row changes that profile alone
        let pick = |s: &Setting, cur: i64| s.range.map(|(lo, hi)| if cur < hi { cur + s.step.unwrap_or(1).max(1) } else { lo })
            .or_else(|| s.values.iter().map(|(v, _)| *v).find(|v| *v != cur)).unwrap();
        let mut b = app.doc.as_ref().unwrap().original.clone();
        let (a1, a2) = (app.col_value(Col::a(0), &one.2[0]).unwrap(), app.col_value(Col::a(0), &two.2[0]).unwrap());
        let (b1, b2) = (pick(&one.2[0], a1), pick(&two.2[0], a2));
        b.sections[0].get_mut(one.2[0].id).unwrap().put(one.2[0].index, b1).unwrap();
        b.sections[0].get_mut(two.2[0].id).unwrap().put(two.2[0].index, b2).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        let acts = app.copy_row(&one.2, Col::b(0), Col::a(0));
        app.apply(acts);
        assert_eq!((app.col_value(Col::a(0), &one.2[0]), app.col_value(Col::a(0), &two.2[0])), (Some(b1), Some(a2)), "the other profile is left as it was");
        // the page counts the same rows
        let j: serde_json::Value = serde_json::from_slice(&crate::web::tests::answer(&mut app, "compare", serde_json::json!({ "cols": [["a", 0], ["b", 0]], "diff_filter": "all" })).body).unwrap();
        // (Compare's All for the page's columns: the rows as before menus and the records a Main tile shows that those
        // leave out, a memory's own with a memory column only, which these are not)
        assert_eq!(j["total"], serde_json::json!(app.compare_rows_in(None, &BarKey::All, "", &[Col::a(0), Col::b(0)]).len()));
        assert_eq!(j["rows"].as_array().unwrap().len() as u64, j["shown"].as_u64().unwrap());
        assert!(j["rows"].as_array().unwrap().iter().filter(|r| r["key"] == serde_json::json!(one.2[0].key) || r["key"] == serde_json::json!(two.2[0].key)).count() == 2, "both rows on the page");
        // every row Compare lists is under one entry of its Menu (a tab, Other, the entry for what the menus do not
        // hold, My Menu), and All settings holds those rows and no other; Main shows some of them again, its tiles'.
        // Without menus, and in each of the camera's menus
        let partition = |app: &App, menu: Option<&str>| {
            let mut all: Vec<String> = app.compare_rows(menu, &BarKey::All, "").iter().map(|r| r.2[0].key.clone()).collect();
            let records: std::collections::HashSet<String> = app.compare_rows(menu, &BarKey::All, "").iter().flat_map(|r| r.2.iter().map(|s| s.key.clone())).collect();
            let mut under: Vec<String> = Vec::new();
            for k in app.bar_keys(true, 0, menu, "", false) {
                let rows = app.compare_rows(menu, &k, "");
                match k {
                    BarKey::All => {}
                    BarKey::Main => assert!(rows.iter().flat_map(|r| r.2.iter()).all(|s| records.contains(&s.key)), "{menu:?}: Main's rows are All settings'"),
                    _ => under.extend(rows.iter().map(|r| r.2[0].key.clone())),
                }
            }
            let n = under.len();
            under.sort();
            under.dedup();
            assert_eq!(under.len(), n, "{menu:?}: each row under one entry");
            all.sort();
            assert_eq!(under, all, "{menu:?}: All settings holds every entry's rows, and only those");
        };
        partition(&app, None);
        let my_menu = app.schema.camera.text.my_menu_name().to_string();
        assert!(app.compare_rows(None, &BarKey::MyMenu, "").iter().any(|r| r.2[0].tab == my_menu), "My Menu's own setting under My Menu");
        let (app, dir, user) = crate::test_support::sample_app("cmp_one_entry", Some(crate::test_support::stub_menus));
        for m in app.menus().iter().map(|m| m.name.clone()).collect::<Vec<_>>() {
            partition(&app, Some(&m));
        }
        crate::test_support::done(&dir, &user);
    }

    /// One setting the camera keeps in several records (the reviewer's case: Exposure Comp., three records the Edit page
    /// links and writes together) is one row in Compare and on the Memories page, and every way of changing it there
    /// changes all its records: the window's arrow and copy, the window's picker, the page's copy and its picker.
    #[test]
    fn records_written_together_are_copied_together() {
        let mut app = App::new(vec![], Prefs::default());
        // as before menus, whatever the shipped definition lists (this test is not about the menus)
        crate::test_support::as_before_menus(&mut app);
        app.open_sample_now();
        let rows = app.matrix_rows_for("", None);
        let row = rows.iter().find(|r| r.2.len() >= 3 && r.2.iter().all(|s| s.scalar && s.values.len() >= 3 && app.shape_ok_in(s, 0) && app.locked_why(s, 0).is_none()))
            .cloned().expect("a setting kept in three records");
        let linked = row.2.clone();
        assert_eq!(rows.iter().filter(|r| r.2.iter().any(|s| linked.iter().any(|l| l.key == s.key))).count(), 1, "one row for all its records");
        let label_of = |v: i64| linked[0].label_for(v).map(str::to_string);
        let cur = app.col_value(Col::a(0), &linked[0]).unwrap();
        let other = linked[0].values.iter().map(|(v, _)| *v).find(|v| *v != cur && linked[0].checked_on_camera(*v, 0)).expect("another value");
        // each record's own number for that value, as `apply` writes it (`Setting::twin_value`)
        let want: Vec<Option<i64>> = linked.iter().map(|l| l.values.iter().find(|(_, lab)| Some(lab.clone()) == label_of(other)).map(|(v, _)| *v)).collect();
        let held = |app: &App| linked.iter().map(|l| app.col_value(Col::a(0), l)).collect::<Vec<_>>();
        let mut b = app.doc.as_ref().unwrap().original.clone();
        for (l, v) in linked.iter().zip(&want) {
            b.sections[0].get_mut(l.id).unwrap().put(l.index, v.unwrap()).unwrap();
        }
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        // the window's arrow (a copy of the row)
        let acts = app.copy_row(&row.2, Col::b(0), Col::a(0));
        app.apply(acts);
        assert_eq!(held(&app), want, "the window's copy takes every record");
        assert!(app.write_issues().is_empty(), "as the camera writes it: nothing to list");
        app.undo();
        // the window's picker, as Compare's cell sets it
        app.apply(vec![Action::Set(0, row.2[0].slot(), other)]);
        assert_eq!(held(&app), want, "the window's picker takes every record");
        app.undo();
        // the page's copy and its picker
        assert_eq!(crate::web::tests::answer(&mut app, "copy", serde_json::json!({ "from": ["b", 0], "to": ["a", 0], "key": linked[1].key })).status, 200);
        assert_eq!(held(&app), want, "the page's copy takes every record");
        app.undo();
        assert_eq!(crate::web::tests::answer(&mut app, "set", serde_json::json!({ "target": 0, "key": linked[1].key, "value": want[1], "col": ["a", 0] })).status, 200);
        assert_eq!(held(&app), want, "the page's picker takes every record");
        // the Memories page: one row, its arrow copies the records the memories keep together
        let mem = app.memory_rows();
        let kept: Vec<&Setting> = linked.iter().filter(|l| l.in_sets).collect();
        if !kept.is_empty() {
            assert_eq!(mem.iter().filter(|r| r.2.iter().any(|s| kept.iter().any(|k| k.key == s.key))).count(), 1, "one Memories row");
            let r = mem.iter().find(|r| r.2.iter().any(|s| s.key == kept[0].key)).unwrap();
            let m = app.dial_sets()[0];
            let acts = app.copy_row(&r.2, Col::a(0), Col::a(m));
            app.apply(acts);
            for k in &kept {
                assert_eq!(app.col_value(Col::a(m), k), app.col_value(Col::a(0), k), "{} copied with the others", k.key);
            }
        }
    }

    /// In a compare a value copies only into the columns of file A that are shown, in their order.
    #[test]
    fn copy_targets_are_the_shown_columns_of_file_a() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample();
        assert!(app.n_sections() > 1, "the sample holds memories");
        let s = app.schema.settings.iter().find(|s| s.in_sets && s.area == "global").cloned()
            .expect("a setting stored in the memories");
        // file B's live settings beside file A's: a value in B goes into A's Live only
        app.cols = vec![Col::b(0), Col::a(0)];
        assert_eq!(app.copy_targets(Col::b(0), &s), vec![Col::a(0)]);
        // a value in A's Live has nowhere to go: file B is never edited
        app.cols = vec![Col::a(0), Col::b(0)];
        assert!(app.copy_targets(Col::a(0), &s).is_empty());
        // with A's Memory 1 shown too: two targets, in the order shown
        app.cols = vec![Col::b(0), Col::a(0), Col::a(1)];
        assert_eq!(app.copy_targets(Col::b(0), &s), vec![Col::a(0), Col::a(1)]);
        // a setting the memories do not store goes into Live only
        if let Some(lo) = app.schema.settings.iter().find(|s| !s.in_sets && s.area == "global").cloned() {
            assert_eq!(app.copy_targets(Col::b(0), &lo), vec![Col::a(0)]);
        }
    }

    /// Column names are short: the file's letter and the section, or the plain section with file A alone.
    #[test]
    fn column_names_are_short() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample();
        assert_eq!(app.col_name(Col::a(0)), "Live settings");
        assert_eq!(app.col_name(Col::a(1)), "Still Memory 1");
        let other = app.doc.as_ref().unwrap().edited.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("other.DAT"), other.clone()));
        assert_eq!(app.col_name(Col::a(0)), "A · Live");
        assert_eq!(app.col_name(Col::a(1)), "A · Still Memory 1");
        assert_eq!(app.col_name(Col::b(0)), "B · Live");
        app.base = Some((PathBuf::from("base.DAT"), other));
        assert_eq!(app.col_name(Col::base(0)), "Base · Live");
        // an export, read away from the Compare bar, names the file as well
        assert_eq!(app.col_name_with_file(Col::b(0)), "B · Live (other.DAT)");
    }

    /// The arrows between two columns point only into file A, and only where the values differ.
    #[test]
    fn arrows_point_into_file_a_where_values_differ() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample();
        assert!(app.editable(), "the sample must be editable");
        let both = |app: &App, s: &Setting| app.col_value(Col::a(0), s).is_some() && app.col_value(Col::a(1), s).is_some();
        let kept = app.schema.settings.iter().find(|s| s.in_sets && s.area == "global" && s.scalar && both(&app, s))
            .cloned().expect("a setting kept in the memories");
        let live_only = app.schema.settings.iter().find(|s| !s.in_sets && s.area == "global" && app.col_value(Col::a(0), s).is_some())
            .cloned().expect("a live-only setting");
        // file B and the base: copies of the sample, so every value is equal at first
        let same = app.doc.as_ref().unwrap().edited.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("other.DAT"), same.clone()));
        app.base = Some((PathBuf::from("base.DAT"), same.clone()));
        assert_eq!(app.arrows_between(Col::b(0), Col::a(0), &kept), (false, false));
        // a made-up value in B's live settings: an arrow points into A and B
        let v = app.col_value(Col::a(0), &kept).unwrap();
        let mut other = same.clone();
        other.sections[0].get_mut(kept.id).unwrap().put(kept.index, v ^ 1).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("other.DAT"), other));
        assert_eq!(app.arrows_between(Col::b(0), Col::a(0), &kept), (true, true));
        assert_eq!(app.arrows_between(Col::a(0), Col::b(0), &kept), (true, true));
        // B and the base differ too: B is editable, base is read-only
        assert_eq!(app.arrows_between(Col::b(0), Col::base(0), &kept), (true, false));
        // A's live settings beside its Memory 1: both take a value, unless the memories do not keep the setting
        let m = app.col_value(Col::a(1), &kept).unwrap();
        app.doc.as_mut().unwrap().edited.sections[1].get_mut(kept.id).unwrap().put(kept.index, if m == v { v ^ 1 } else { m }).unwrap();
        assert_eq!(app.arrows_between(Col::a(0), Col::a(1), &kept), (true, true));
        assert_eq!(app.arrows_between(Col::a(0), Col::a(1), &live_only), (false, false));
    }

    #[test]
    fn mirror_sync_between_0x0180_and_0x018c() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample();
        assert!(app.doc.is_some());
        // Edit set:0x0180 in memory set 1 (section 1) at offset 288
        let test_val = 280; // f/2.8
        app.apply(vec![Action::Set(1, (0x0180, Some(camset::FIELD | 288)), test_val)]);
        let doc = app.doc.as_ref().unwrap();
        let r_live = doc.edited.sections[0].get(0x018c).unwrap();
        assert_eq!(r_live.get(Some(camset::FIELD | 288)), Some(test_val));

        // Now edit global:0x018c in section 0 at offset 288 to something else
        let test_val2 = 400; // f/4.0
        app.apply(vec![Action::Set(0, (0x018c, Some(camset::FIELD | 288)), test_val2)]);
        let doc = app.doc.as_ref().unwrap();
        let r_set = doc.edited.sections[1].get(0x0180).unwrap();
        assert_eq!(r_set.get(Some(camset::FIELD | 288)), Some(test_val2));

        // Also test memory set 2 (section 2) at offset 288 -> live offset 320 + 288 = 608
        let test_val3 = 560; // f/5.6
        app.apply(vec![Action::Set(2, (0x0180, Some(camset::FIELD | 288)), test_val3)]);
        let doc = app.doc.as_ref().unwrap();
        let r_live = doc.edited.sections[0].get(0x018c).unwrap();
        assert_eq!(r_live.get(Some(camset::FIELD | 608)), Some(test_val3));

        let test_val4 = 800; // f/8.0
        app.apply(vec![Action::Set(0, (0x018c, Some(camset::FIELD | 608)), test_val4)]);
        let doc = app.doc.as_ref().unwrap();
        let r_set = doc.edited.sections[2].get(0x0180).unwrap();
        assert_eq!(r_set.get(Some(camset::FIELD | 288)), Some(test_val4));
        // the copy is the definition's (camera.mirrors), not the program's
        let m = &app.schema.camera.mirrors[0];
        assert_eq!((m.live_record, m.set_record, m.element_bytes, m.first_section), (0x018c, 0x0180, Some(320), 1));
    }

    /// A whole record put back or replaced is copied too: Revert of every edit (the record as opened) and a record
    /// replaced whole (the History's Revert).
    #[test]
    fn mirror_follows_whole_records() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample();
        let field = |app: &App, sec: usize, id: u16, at: u16| app.doc.as_ref().unwrap().edited.sections[sec].get(id).unwrap().get(Some(camset::FIELD | at));
        let was = field(&app, 1, 0x0180, 288);
        app.apply(vec![Action::Set(1, (0x0180, Some(camset::FIELD | 288)), 280)]);
        assert_eq!(field(&app, 0, 0x018c, 288), Some(280));
        // Revert of the whole record: the live copy goes back too
        app.apply(vec![Action::Revert(1, (0x0180, None))]);
        assert_eq!((field(&app, 1, 0x0180, 288), field(&app, 0, 0x018c, 288)), (was, was));
        // a live record replaced whole: every memory set's copy follows
        let mut live = app.doc.as_ref().unwrap().edited.sections[0].get(0x018c).unwrap().clone();
        live.value[2 * 320 + 288..2 * 320 + 290].copy_from_slice(&560u16.to_le_bytes());
        app.apply(vec![Action::SetRecord(0, live)]);
        assert_eq!(field(&app, 3, 0x0180, 288), Some(560));
    }

    /// A file whose live record is not one element per memory set of the definition's size: nothing is copied, and
    /// the status line says so when it opens.
    #[test]
    fn mirror_off_for_another_shape() {
        let dir = crate::definitions::definitions_tests::scratch("mirror_shape");
        let mut c = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
        let r = c.sections[0].get_mut(0x018c).unwrap();
        r.count = 11;
        r.value.truncate(11 * 320);
        let f = dir.join("CAMSET01.DAT");
        std::fs::write(&f, c.to_bytes()).unwrap();
        let mut app = App::new(vec![], Prefs::default());
        app.open(f);
        assert!(app.status.contains("is not kept in step with its copy for this file"), "{}", app.status);
        let live = app.doc.as_ref().unwrap().edited.sections[0].get(0x018c).unwrap().clone();
        app.doc.as_mut().unwrap().unchecked_ok = true;
        app.apply(vec![Action::Set(1, (0x0180, Some(camset::FIELD | 288)), 280)]);
        assert_eq!(app.doc.as_ref().unwrap().edited.sections[0].get(0x018c).unwrap(), &live, "nothing copied");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// My Menu with `n` items at the top of its first page (added when the sample holds fewer), taken as an edit.
    fn fill_mymenu(app: &mut App, n: usize) {
        let mm = app.schema.camera.my_menu.clone().unwrap();
        while app.mymenu_pages().unwrap()[0].iter().filter(|&&c| c != mm.empty).count() < n {
            let code = app.schema.settings.iter().filter_map(|s| s.menu_code).find(|&c| app.mymenu_find(c).is_none()).unwrap();
            let (acts, _) = app.mymenu_add(code).unwrap();
            assert_eq!(app.apply(acts), None);
        }
    }

    /// My Menu's places, as its page shows them: page by page, place by place (the definition's settings of the records
    /// `camera.my_menu` names).
    pub(super) fn place_keys(app: &App) -> Vec<String> {
        let mm = app.schema.camera.my_menu.clone().unwrap();
        let mut places: Vec<&Setting> = app.schema.settings.iter().filter(|s| app.is_mymenu_place(s)).collect();
        places.sort_by_key(|s| (mm.records.iter().position(|&r| r == s.id), s.index));
        places.into_iter().map(|s| s.key.clone()).collect()
    }

    /// Integration review finding 2: My Menu in Compare. With items in My Menu's places, for a definition without menus
    /// and one with the stub's, in both layouts, outside Expert mode and in it, in each menu (or none) and for a search
    /// or none: every record of every row of All settings sits in exactly one row under exactly one entry other than All
    /// and Main, and those list nothing All lacks (by every record of a row); Main's records are All's; and without a
    /// search My Menu lists what Edit's My Menu page shows: one row per place, page by page, then its own tab's rows,
    /// outside Expert mode too, and in Expert mode nowhere else (not under the entry for what the menus do not hold).
    #[test]
    fn my_menu_in_compare_as_on_its_page() {
        use crate::test_support::{done, sample_app, strip_menus, stub_menus};
        for (with_menus, stub) in [(false, strip_menus as fn(&mut serde_json::Value)), (true, stub_menus)] {
            let (mut app, dir, user) = sample_app("cmp_mymenu", Some(stub));
            fill_mymenu(&mut app, 2);
            let places = place_keys(&app);
            assert_eq!(places.len(), 42);
            for flat in [false, true] {
                app.prefs.flat_list = flat;
                for expert in [false, true] {
                    app.prefs.expert = expert;
                    let menus: Vec<Option<String>> = std::iter::once(None).chain(app.menus().iter().map(|m| Some(m.name.clone()))).collect();
                    for menu in &menus {
                        let menu = menu.as_deref();
                        for q in ["", "iso"] {
                            let at = format!("menus {with_menus} flat {flat} expert {expert} menu {menu:?} q {q:?}");
                            let records = |k: &BarKey| -> Vec<String> { app.compare_rows(menu, k, q).iter().flat_map(|r| r.2.iter().map(|s| s.key.clone())).collect() };
                            let all = records(&BarKey::All);
                            let mut sorted = all.clone();
                            sorted.sort();
                            sorted.dedup();
                            assert_eq!(sorted.len(), all.len(), "{at}: each record of All once");
                            let mut under: Vec<String> = Vec::new();
                            for k in app.bar_keys(true, 0, menu, q, false) {
                                match k {
                                    BarKey::All => {}
                                    BarKey::Main => assert!(records(&k).iter().all(|r| sorted.binary_search(r).is_ok()), "{at}: Main's records are All's"),
                                    k => under.extend(records(&k)),
                                }
                            }
                            under.sort();
                            assert_eq!(under, sorted, "{at}: each record of All under one entry, and nothing else");
                            if q.is_empty() {
                                let mine: Vec<Vec<String>> = app.compare_rows(menu, &BarKey::MyMenu, q).iter().map(|r| r.2.iter().map(|s| s.key.clone()).collect()).collect();
                                let own: Vec<Vec<String>> = app.mymenu_groups().into_iter().flat_map(|(_, rows)| rows.into_iter().map(|r| r.into_iter().map(|s| s.key).collect())).collect();
                                let want: Vec<Vec<String>> = places.iter().map(|p| vec![p.clone()]).chain(own).collect();
                                let mut got = mine.clone();
                                for r in got.iter_mut() { r.sort(); }
                                let mut want_sorted = want.clone();
                                for r in want_sorted.iter_mut() { r.sort(); }
                                assert_eq!(got, want_sorted, "{at}: My Menu's rows as its page shows them");
                                let off = app.schema.camera.text.off_menu_name().to_string();
                                assert!(!records(&BarKey::Tab(off)).iter().any(|r| places.contains(r)), "{at}: no place under the entry for what the menus do not hold");
                            }
                        }
                    }
                }
            }
            // Edit's side: a place is under My Menu's page only, in Expert mode too
            app.prefs.flat_list = false;
            app.prefs.expert = true;
            let place = app.schema.settings.iter().find(|s| s.key == places[0]).cloned().unwrap();
            assert_eq!(app.entry_of(&place), app.schema.camera.text.my_menu_name());
            assert_eq!(app.view_of(&place), View::MyMenu);
            assert!(app.menu_tabs().iter().all(|t| !app.settings_in(0, Some(t)).any(|s| s.key == place.key)), "under no tab");
            done(&dir, &user);
        }
    }

    /// The decision on a fraction's two parts: in every way Compare writes, the two parts of a fraction tile (the
    /// definition's own tile: the Shutter Speed tile's `numerator_key` and `denominator_key`) go together, from the same
    /// column, in one undo step, or not at all, so the speed written is always the source's. The arrows and a
    /// right-click copy (`copy_row`), the picker (none for one part), a copy over rows with both parts shown or one
    /// (`copying_over`: left, and said), the page's copy and copy of the rows shown, a merge in the window
    /// (`merge_rows`) and on the page, a register from the live settings (which keep neither part: nothing written,
    /// nothing said), and a memory that keeps one part only (left, said, no arrow); the words where one presses name
    /// both parts. Without menus and in each of the stub's menus, in Expert mode, where Compare copies them (outside it
    /// they are view only: `a_fractions_parts_are_view_only_outside_expert_mode`).
    #[test]
    fn a_fractions_two_parts_are_copied_together() {
        use crate::test_support::{done, sample_app, strip_menus, stub_menus, SAMPLE_BYTES};
        for (with_menus, stub) in [(false, strip_menus as fn(&mut serde_json::Value)), (true, stub_menus)] {
            let (mut app, dir, user) = sample_app("cmp_fraction", Some(stub));
            app.prefs.expert = true;
            let tile = app.schema.camera.main_tiles.clone().unwrap().0[0].tiles.iter().find(|t| t.kind == TileKind::Fraction).cloned().unwrap();
            let find = |app: &App, k: &str| app.schema.settings.iter().find(|s| s.key == k).cloned().unwrap();
            let (num, den) = (find(&app, tile.numerator_key.as_deref().unwrap()), find(&app, tile.denominator_key.as_deref().unwrap()));
            let (m1, m2) = (app.dial_sets()[0], app.dial_sets()[1]);
            // a file whose memories hold the speeds given (numerator, denominator)
            let file = |speeds: &[(usize, i64, i64)]| {
                let mut c = test_parse(SAMPLE_BYTES).unwrap();
                for &(m, n, d) in speeds {
                    c.sections[m].get_mut(num.id).unwrap().put(num.index, n).unwrap();
                    c.sections[m].get_mut(den.id).unwrap().put(den.index, d).unwrap();
                }
                c
            };
            let f = dir.join("CAMSET02.DAT");
            std::fs::write(&f, file(&[(m1, 2, 1), (m2, 1, 2)]).to_bytes()).unwrap();
            app.open(f);
            let speed = |app: &App, c: Col| (app.col_value(c, &num), app.col_value(c, &den));
            let (a1, a2) = (Col::a(m1), Col::a(m2));
            let (two, half) = ((Some(2), Some(1)), (Some(1), Some(2)));
            assert_eq!((speed(&app, a1), speed(&app, a2)), (two, half));
            let page = |app: &mut App, name: &str, mut body: serde_json::Value, menu: Option<&str>| -> serde_json::Value {
                if let Some(m) = menu { body["menu"] = serde_json::json!(m); }
                let a = crate::web::tests::answer(app, name, body);
                assert_eq!(a.status, 200, "{name}: {}", String::from_utf8_lossy(&a.body));
                serde_json::from_slice(&a.body).unwrap()
            };
            // with menus, Compare always shows one (and the page names it in every request)
            let menus: Vec<Option<String>> = if app.menus().is_empty() { vec![None] } else { app.menus().iter().map(|m| Some(m.name.clone())).collect() };
            for menu in &menus {
                let menu = menu.as_deref();
                let at = format!("menus {with_menus} menu {menu:?}");
                let main = app.compare_rows(menu, &BarKey::Main, "");
                let row_of = |k: &str| main.iter().find(|r| r.2.iter().any(|s| s.key == k)).cloned().unwrap();
                let (nrow, drow) = (row_of(&num.key), row_of(&den.key));
                // the words where one presses, and no picker for one part
                let words = app.fraction_words(&nrow.2[0]).unwrap();
                assert!(words.contains(&num.name) && words.contains(&den.name) && words.contains(&tile.caption), "{at}: {words}");
                assert!(!app.cell_editable(a2, &nrow.2) && !app.cell_editable(a2, &drow.2), "{at}: no value of one part alone");
                // an arrow or a right-click copy of either part: both, from that column, undone in one step
                for row in [&nrow, &drow] {
                    assert_eq!(app.arrows_between(a1, a2, &row.2[0]), (true, true), "{at}");
                    assert!(app.copy_targets(a1, &row.2[0]).contains(&a2));
                    let acts = app.copy_row(&row.2, a1, a2);
                    app.apply(acts);
                    assert_eq!(speed(&app, a2), two, "{at}: {}", row.2[0].name);
                    app.undo();
                    assert_eq!(speed(&app, a2), half, "{at}: one undo step");
                }
                // a copy over rows: one part shown is left, and said; both shown, the source's speed
                app.copying_over([&nrow]);
                assert!(app.copy_row(&nrow.2, a1, a2).is_empty());
                assert_eq!(app.copy_txn.copy_skipped.get().fraction, 1);
                app.apply(Vec::new());
                assert!(app.status.contains("two parts of a value a Main tile shows as a fraction") && speed(&app, a2) == half, "{at}: {}", app.status);
                app.copying_over([&nrow, &drow]);
                let acts: Vec<Action> = [&nrow, &drow].iter().flat_map(|r| app.copy_row(&r.2, a1, a2)).collect();
                app.apply(acts);
                assert_eq!(speed(&app, a2), two, "{at}: both shown");
                app.undo();
                // the page: a copy of one part, a copy of the rows shown with one part and with both
                page(&mut app, "copy", serde_json::json!({ "from": ["a", m1], "to": ["a", m2], "key": num.key, "entry": "main" }), menu);
                assert_eq!(speed(&app, a2), two, "{at}: the page's copy");
                app.undo();
                let j = page(&mut app, "copy_rows", serde_json::json!({ "from": ["a", m1], "to": ["a", m2], "keys": [num.key], "entry": "main" }), menu);
                assert!(j["message"].as_str().is_some_and(|m| m.contains("as a fraction")) && speed(&app, a2) == half, "{at}: {j}");
                page(&mut app, "copy_rows", serde_json::json!({ "from": ["a", m1], "to": ["a", m2], "keys": [num.key, den.key], "entry": "main" }), menu);
                assert_eq!(speed(&app, a2), two, "{at}: the page's copy of both");
                app.undo();
                // a merge: base 1/2, A 1/4 (its denominator changed), B 3/2 (its numerator): B's speed, in the window
                // and on the page; with only the numerator shown, nothing
                app.apply(vec![Action::Set(m2, den.slot(), 4)]);
                app.base = Some((PathBuf::from("base.DAT"), file(&[(m1, 2, 1), (m2, 1, 2)])));
                app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), file(&[(m1, 2, 1), (m2, 3, 2)])));
                let cols = (Col::base(m2), a2, Col::b(m2));
                let all = app.compare_rows(menu, &BarKey::All, "");
                let (acts, _) = app.merge_rows(&all, cols, Three::BOnly, Col::b(m2));
                app.apply(acts);
                assert_eq!(speed(&app, a2), (Some(3), Some(2)), "{at}: the window's merge");
                app.undo();
                let j = page(&mut app, "merge", serde_json::json!({ "base": ["base", m2], "a": ["a", m2], "b": ["b", m2], "kind": "b_into_a", "entry": "all" }), menu);
                assert_eq!(speed(&app, a2), (Some(3), Some(2)), "{at}: the page's merge: {j}");
                app.undo();
                let one: Vec<Row> = all.iter().filter(|r| r.2[0].key != den.key).cloned().collect();
                let (acts, _) = app.merge_rows(&one, cols, Three::BOnly, Col::b(m2));
                app.apply(acts);
                assert_eq!(speed(&app, a2), (Some(1), Some(4)), "{at}: one part shown: left");
                app.undo();
                (app.base, app.compare) = (None, None);
                // a register from the live settings, which keep neither part: the memory's speed as it was, nothing said
                let j = page(&mut app, "register", serde_json::json!({ "memory": m1, "shown": true, "entry": "main" }), menu);
                assert!(speed(&app, a1) == two && !j["message"].as_str().unwrap_or("").contains("fraction"), "{at}: {j}");
                app.undo();
            }
            // a memory that keeps one part only: no arrow, the copy left and counted
            for s in app.schema.settings.iter_mut().filter(|s| s.key == den.key) { s.in_sets = false; }
            app.schema_gen += 1;
            assert_eq!(app.arrows_between(a1, a2, &num), (false, false));
            app.copy_txn.copy_skipped.set(Default::default());
            assert!(app.copy_row(std::slice::from_ref(&num), a1, a2).is_empty() && app.copy_txn.copy_skipped.get().fraction == 1);
            done(&dir, &user);
        }
    }

    /// Integration review finding 6, as corrected: Compare's Main lists every record a Main tile shows, outside Expert
    /// mode too, the Shutter Speed tile's two parts (Expert-only records a memory keeps) included, each titled with the
    /// tile's label first (`compare_title`); All settings holds them, each under one entry; without menus and in each
    /// of the stub's menus, the window's rows and the page's alike.
    #[test]
    fn compares_main_lists_every_record_a_tile_shows() {
        use crate::test_support::{done, sample_app, strip_menus, stub_menus};
        for (with_menus, stub) in [(false, strip_menus as fn(&mut serde_json::Value)), (true, stub_menus)] {
            let (mut app, dir, user) = sample_app("cmp_main_tiles", Some(stub));
            let sets = app.schema.camera.main_tiles.clone().unwrap().0;
            let menus: Vec<Option<String>> = std::iter::once(None).chain(app.menus().iter().map(|m| Some(m.name.clone()))).collect();
            for menu in &menus {
                let menu = menu.as_deref();
                let at = format!("menus {with_menus} menu {menu:?}");
                // a memory of this menu among the columns, so a memory's own records are listed (`lists_memory_settings`),
                // the window's and the page's alike
                let mem = menu.map_or(1, |m| app.menu_sets(Some(m)).into_iter().find(|&s| s != 0).unwrap_or(1));
                app.cols = vec![Col::a(0), Col::a(mem)];
                let tiles = &sets[menu.and_then(|m| app.menu_tile_set(m)).unwrap_or(0)].tiles;
                let main = app.compare_rows(menu, &BarKey::Main, "");
                let shown: Vec<String> = main.iter().flat_map(|r| r.2.iter().map(|s| s.key.clone())).collect();
                // every record each tile shows, as that menu's row shows it (bound by the mode the file was saved in,
                // `compare_record`, whichever menu is viewed: the sample was saved in Stills)
                for t in tiles {
                    if matches!(
                        t.caption.as_str(),
                        "Image Quality Settings"
                            | "Rec Frame Rate"
                            | "Record Setting"
                            | "S&Q Frame Rate Settings"
                            | "S&Q Record Setting"
                            | "Frame Rate Settings"
                    ) && !app.menus().is_empty()
                        && !app.expert_hidden_settings()
                    {
                        assert!(main.iter().any(|r| r.1 == t.caption), "{at}: active {} rows shown", t.caption);
                        continue;
                    }
                    for k in t.keys.iter().chain(&t.memory_keys).chain(&t.numerator_key).chain(&t.denominator_key) {
                        let s = app.schema.settings.iter().find(|s| &s.key == k).unwrap();
                        let want = match menu { Some(m) => app.compare_record(s, m).map_or_else(|| s.key.clone(), |b| b.key), None => s.key.clone() };
                        assert!(shown.contains(&want), "{at}: {} of {}", s.name, t.caption);
                    }
                }
                // a memory's own record holds no value in the live settings' column, and takes none there
                for s in app.tile_records("").iter().filter(|s| s.area != "global") {
                    assert_eq!(app.col_value(Col::a(0), s), None, "{at}: {} in the live settings", s.name);
                    assert!(app.col_value(Col::a(1), s).is_some(), "{at}: {} in a memory", s.name);
                }
                // the fraction's two parts, under the tile, its label first
                let shutter = tiles.iter().find(|t| t.kind == TileKind::Fraction).expect("the Shutter Speed tile");
                for k in shutter.numerator_key.iter().chain(&shutter.denominator_key) {
                    let row = main.iter().find(|r| r.2.iter().any(|s| &s.key == k)).unwrap();
                    let title = app.compare_title(row);
                    assert!(row.1 == shutter.caption && title.to_lowercase().starts_with(&shutter.caption.to_lowercase()), "{at}: {title}");
                }
                // All holds them, each record under one entry other than All and Main
                let records = |k: &BarKey| -> Vec<String> { app.compare_rows(menu, k, "").iter().flat_map(|r| r.2.iter().map(|s| s.key.clone())).collect() };
                let mut all = records(&BarKey::All);
                let n = all.len();
                all.sort();
                all.dedup();
                assert_eq!(n, all.len(), "{at}: each record of All once");
                assert!(shown.iter().all(|k| all.binary_search(k).is_ok()), "{at}: Main's records are All's");
                let mut under: Vec<String> = app.bar_keys(true, 0, menu, "", false).into_iter().filter(|k| !matches!(k, BarKey::All | BarKey::Main)).flat_map(|k| records(&k)).collect();
                under.sort();
                assert_eq!(under, all, "{at}: each record of All under one entry");
                // the page: the same rows under Main, with the same titles
                let mut body = serde_json::json!({ "cols": [["a", 0], ["a", mem]], "entry": "main", "diff_filter": "all" });
                if let Some(m) = menu { body["menu"] = serde_json::json!(m); }
                let a = crate::web::tests::answer(&mut app, "compare", body);
                let j: serde_json::Value = serde_json::from_slice(&a.body).unwrap();
                let page: Vec<(String, String)> = j["rows"].as_array().unwrap().iter().map(|r| (r["key"].as_str().unwrap().to_string(), r["name"].as_str().unwrap().to_string())).collect();
                let window: Vec<(String, String)> = main.iter().map(|r| (r.2[0].key.clone(), app.compare_title(r))).collect();
                assert_eq!(page, window, "{at}: the page's Main as the window's");
                // with the live settings alone, none of a memory's own records: they hold none of them
                let live = app.compare_rows_in(menu, &BarKey::Main, "", &[Col::a(0)]);
                assert!(live.iter().all(|r| r.2.iter().all(|s| s.area != "set")), "{at}: no memory record with the live settings alone");
            }
            done(&dir, &user);
        }
    }

    /// Second integration review, MUST 1: outside Expert mode Compare's Revert on a place of My Menu puts back all of My
    /// Menu's places as the file was opened, in one undo step, and says so before the press; never one place alone (two
    /// items, the first moved down: a Revert of that place alone would hold one item twice). Expert mode as before.
    #[test]
    fn a_places_revert_in_compare_puts_back_all_of_my_menu() {
        use crate::test_support::{done, sample_app, strip_menus};
        let (mut app, dir, user) = sample_app("cmp_mymenu_revert", Some(strip_menus));
        let opened = app.mymenu_pages().unwrap();
        fill_mymenu(&mut app, 2);
        let (acts, _) = app.mymenu_move(0, 0, 1).unwrap();
        app.apply(acts);
        let moved = app.mymenu_pages().unwrap();
        let place = app.schema.settings.iter().find(|s| s.key == place_keys(&app)[0]).cloned().unwrap();
        let (words, acts) = app.cell_revert(std::slice::from_ref(&place), 0);
        assert_eq!(words, "Revert My Menu (all its items, as the file was opened)");
        app.apply(acts);
        assert_eq!(app.mymenu_pages().unwrap(), opened, "My Menu as the file was opened");
        app.undo();
        assert_eq!(app.mymenu_pages().unwrap(), moved, "one undo step");
        app.prefs.expert = true;
        let (words, acts) = app.cell_revert(std::slice::from_ref(&place), 0);
        assert_eq!((words.as_str(), acts.len()), ("Revert", 1), "Expert mode: that place");
        done(&dir, &user);
    }

    /// Second integration review, MUST 2: Compare's rows under a search follow the files: an item put into My Menu on
    /// its page is found at once (and gone after an undo), and a place is found by the item file B holds there too.
    #[test]
    fn compares_rows_under_a_search_follow_the_files() {
        use crate::test_support::{done, sample_app, strip_menus};
        let (mut app, dir, user) = sample_app("cmp_mymenu_search", Some(strip_menus));
        let mm = app.schema.camera.my_menu.clone().unwrap();
        let place = app.schema.settings.iter().find(|s| s.key == place_keys(&app)[0]).cloned().unwrap();
        let (code, label) = place.values.iter().filter(|(v, _)| *v != mm.empty && app.mymenu_find(*v).is_none() && app.mymenu_add(*v).is_ok())
            .find(|(_, l)| app.compare_rows(None, &BarKey::MyMenu, l).is_empty()).cloned().expect("an item no place holds");
        let found = |app: &App| app.compare_rows(None, &BarKey::MyMenu, &label).iter().filter(|r| app.is_mymenu_place(&r.2[0])).count();
        assert_eq!(found(&app), 0);
        let (acts, _) = app.mymenu_add(code).unwrap();
        app.apply(acts);
        assert_eq!(found(&app), 1, "{label}: found once put in");
        app.undo();
        assert_eq!(found(&app), 0, "{label}: gone after an undo");
        let mut b = app.doc.as_ref().unwrap().edited.clone();
        b.sections[0].get_mut(place.id).unwrap().put(place.index, code).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        assert_eq!(found(&app), 1, "{label}: the item file B holds there");
        done(&dir, &user);
    }

    /// The reviewer's third look: a Revert of a fraction's part puts back both parts, as the file was opened, in one
    /// step, in either mode, and says so before the press: Compare's cell in the window, the page's revert (Expert mode,
    /// the only one in which the page finds the part), and All edits and History, which list the two as one line.
    /// The scenario: in Expert mode an arrow from B takes both parts (0,0 becomes B's 1,2); then Expert mode off.
    #[test]
    fn a_fractions_parts_are_reverted_together() {
        use crate::test_support::{done, sample_app, strip_menus};
        let (mut app, dir, user) = sample_app("cmp_fraction_revert", Some(strip_menus));
        let tile = app.schema.camera.main_tiles.clone().unwrap().0[0].tiles.iter().find(|t| t.kind == TileKind::Fraction).cloned().unwrap();
        let find = |app: &App, k: &Option<String>| app.schema.settings.iter().find(|s| Some(&s.key) == k.as_ref()).cloned().unwrap();
        let (num, den) = (find(&app, &tile.numerator_key), find(&app, &tile.denominator_key));
        let m = app.dial_sets()[0];
        let speed = |app: &App| (app.col_value(Col::a(m), &num), app.col_value(Col::a(m), &den));
        let opened = speed(&app);
        let (n0, d0) = (opened.0.unwrap(), opened.1.unwrap());
        let mut b = app.doc.as_ref().unwrap().edited.clone();
        b.sections[m].get_mut(num.id).unwrap().put(num.index, n0 + 1).unwrap();
        b.sections[m].get_mut(den.id).unwrap().put(den.index, d0 + 2).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        let theirs = (Some(n0 + 1), Some(d0 + 2));
        app.prefs.expert = true;
        let acts = app.copy_row(std::slice::from_ref(&num), Col::b(m), Col::a(m));
        app.apply(acts);
        assert_eq!(speed(&app), theirs, "the arrow took both parts");
        // Compare's cell Revert, out of Expert mode and in it
        for expert in [false, true] {
            app.prefs.expert = expert;
            let (words, acts) = app.cell_revert(std::slice::from_ref(&num), m);
            assert!(words.contains(&num.name) && words.contains(&den.name) && words.contains(&tile.caption), "{words}");
            app.apply(acts);
            assert_eq!(speed(&app), opened, "expert {expert}: both parts as the file was opened");
            app.undo();
            assert_eq!(speed(&app), theirs, "one undo step");
        }
        // the page's revert, in Expert mode
        let a = crate::web::tests::answer(&mut app, "revert", serde_json::json!({ "target": m, "key": num.key }));
        assert_eq!(a.status, 200, "{}", String::from_utf8_lossy(&a.body));
        assert_eq!(speed(&app), opened, "the page: both parts");
        app.undo();
        // All edits and History: the two parts one line, whose Revert puts back both
        for expert in [false, true] {
            app.prefs.expert = expert;
            let doc = app.doc.as_ref().unwrap();
            let lines: Vec<EditLine> = app.edit_lines(&doc.original, &doc.edited).into_iter().filter(|l| l.slots.contains(&num.slot()) || l.slots.contains(&den.slot())).collect();
            assert_eq!(lines.len(), 1, "expert {expert}: one line for the two parts");
            assert!(lines[0].slots.contains(&num.slot()) && lines[0].slots.contains(&den.slot()));
            app.apply(lines[0].slots.iter().map(|&slot| Action::Revert(m, slot)).collect());
            assert_eq!(speed(&app), opened, "expert {expert}: All edits' Revert");
            app.undo();
            let step = app.undo.len() - 1;
            let doc = app.doc.as_ref().unwrap();
            let line = app.history_lines(step, &doc.edited).iter().find(|l| l.slots.contains(&num.slot())).cloned().unwrap();
            assert!(line.slots.contains(&den.slot()), "expert {expert}: History's line holds both");
            let acts = line.put_back(&app.undo[step].snapshot, &doc.edited);
            app.history_revert(acts);
            assert_eq!(speed(&app), opened, "expert {expert}: History's Revert");
            app.undo();
        }
        done(&dir, &user);
    }

    /// Unknown saved mode (`compare_record`): a file whose live-mode record holds a value no mode names
    /// compares by the live record in every menu, even with ISO's movie copy apart from it when opened.
    /// The row's note still speaks in the menu binding (`copy_note_bound`, `Bind::Menu`), so it names Still alone -
    /// the stills copy is in step, and the S&Q menu's copy under that binding is the movie copy apart - where Edit's
    /// note (every menu the setting itself here, as Compare's rows now are) names Still and S&Q. An edit of the row
    /// writes the live record and takes the copies in step with it along, never the movie copy apart. The page the
    /// same, its row labelled "Live" (`compare_mode_label`).
    #[test]
    fn a_compare_rows_note_names_the_menus_compare_shows() {
        use crate::test_support::{done, sample_app, stub_menus, SAMPLE_BYTES};
        let (mut app, dir, user) = sample_app("cmp_note_bind", Some(stub_menus));
        let rec = app.schema.settings.iter().find(|s| Some(&s.key) == app.schema.camera.live_mode.as_ref().map(|m| &m.key)).cloned().unwrap();
        let (iso, movie) = ["global:0x0334", "global:0x0df4"].map(|k| app.schema.settings.iter().find(|s| s.key == k).cloned().unwrap()).into();
        let mut c = test_parse(SAMPLE_BYTES).unwrap();
        c.sections[0].get_mut(rec.id).unwrap().put(rec.index, 9).unwrap();
        let held = c.sections[0].get(movie.id).unwrap().get(movie.index).unwrap();
        let other = movie.values.iter().map(|(v, _)| *v).find(|v| *v != held).unwrap();
        c.sections[0].get_mut(movie.id).unwrap().put(movie.index, other).unwrap();
        let f = dir.join("CAMSET04.DAT");
        std::fs::write(&f, c.to_bytes()).unwrap();
        app.open(f);
        // the mode is not known: every menu's Compare row shows the live record
        let row_of = |app: &App, m: &str| app.compare_rows(Some(m), &BarKey::All, "").iter()
            .find(|r| r.2.iter().any(|s| s.key == iso.key || s.copy_of.as_deref() == Some(iso.key.as_str())))
            .map(|r| r.2[0].clone()).expect("one ISO row");
        for m in ["Still", "Movie", "S&Q"] {
            assert_eq!(row_of(&app, m).key, iso.key, "{m}: the live record, the mode not known");
        }
        let row = row_of(&app, "Movie");
        let (compare, _) = app.copy_note_bound(&row, 0, &Bind::Menu).unwrap();
        assert!(compare.starts_with("Changing this changes it in the Still menu too"), "{compare}");
        // the same row told of by Edit's binding (each menu the setting itself here, as Compare's rows now are)
        let (edit, _) = app.copy_note(&row, 0).unwrap();
        assert!(edit.starts_with("Changing this changes it in the Still and S&Q menus too"), "{edit}");
        // the change itself: every menu's Compare row moves with it, the movie copy apart stays
        let v = movie.values.iter().map(|(v, _)| *v).find(|v| *v != other && *v != held).unwrap();
        app.apply(vec![Action::Set(0, row.slot(), v)]);
        for m in ["Still", "Movie", "S&Q"] {
            assert_eq!(app.col_value(Col::a(0), &row_of(&app, m)), Some(v), "{m}: the Compare row changed with it");
        }
        assert_eq!(app.col_value(Col::a(0), &movie), Some(other), "the movie copy apart stayed");
        app.undo();
        // the page's Compare cell says the same, and the row labels the fallback
        let a = crate::web::tests::answer(&mut app, "compare", serde_json::json!({ "cols": [["a", 0], ["a", 1]], "menu": "Movie", "diff_filter": "all" }));
        let j: serde_json::Value = serde_json::from_slice(&a.body).unwrap();
        let r = j["rows"].as_array().unwrap().iter().find(|r| r["key"] == iso.key.as_str()).cloned().unwrap();
        assert!(r["cells"][0]["why"].as_str().is_some_and(|w| w.contains("in the Still menu too")), "{r}");
        assert_eq!(r["mode"].as_str(), Some("Live"));
        done(&dir, &user);
    }

    /// Follow-up 3: a fraction's two parts changed in two steps (two Expert-mode edits, one part each) never come apart in
    /// History: the first step's line holds both parts, and its Revert puts the pair back as it was before that step
    /// (the second step's part too), a pair a file held, never one part from one state and one from another; its words
    /// say so; All edits' line puts both back as the file was opened.
    #[test]
    fn a_fractions_parts_changed_in_two_steps_go_back_together() {
        use crate::test_support::{done, sample_app, strip_menus};
        let (mut app, dir, user) = sample_app("cmp_fraction_steps", Some(strip_menus));
        let tile = app.schema.camera.main_tiles.clone().unwrap().0[0].tiles.iter().find(|t| t.kind == TileKind::Fraction).cloned().unwrap();
        let find = |app: &App, k: &Option<String>| app.schema.settings.iter().find(|s| Some(&s.key) == k.as_ref()).cloned().unwrap();
        let (num, den) = (find(&app, &tile.numerator_key), find(&app, &tile.denominator_key));
        let m = app.dial_sets()[0];
        let speed = |app: &App| (app.col_value(Col::a(m), &num), app.col_value(Col::a(m), &den));
        let opened = speed(&app);
        app.prefs.expert = true;
        app.apply(vec![Action::Set(m, num.slot(), opened.0.unwrap() + 1)]);
        app.copy_txn.last_edit = None;
        app.apply(vec![Action::Set(m, den.slot(), opened.1.unwrap() + 3)]);
        assert_eq!(app.undo.len(), 2);
        for expert in [false, true] {
            app.prefs.expert = expert;
            let doc = app.doc.as_ref().unwrap();
            let line = app.history_lines(0, &doc.edited).iter().find(|l| l.slots.contains(&num.slot())).cloned().unwrap();
            assert!(line.slots.contains(&den.slot()), "expert {expert}: the first step's line holds both parts");
            assert!(app.edit_line_revert_words(&line, true).is_some_and(|w| w.contains(&tile.caption)), "expert {expert}: its words");
            // the reviewer's finding 2: the later change to the other part goes back too, and its words say so; the
            // second step's line, with nothing changed since, says nothing of the kind, the page as the window
            let words = app.history_revert_words(0, &line, &doc.edited).unwrap();
            assert!(words.contains(&format!("A later edit changed {} since", den.name)), "expert {expert}: {words}");
            let second = app.history_lines(1, &doc.edited).iter().find(|l| l.slots.contains(&den.slot())).cloned().unwrap();
            assert!(!app.history_revert_words(1, &second, &doc.edited).unwrap().contains("later edit"), "expert {expert}");
            let j: serde_json::Value = serde_json::from_slice(&crate::web::tests::answer(&mut app, "history", serde_json::json!({})).body).unwrap();
            assert!(j["steps"].as_array().unwrap().iter().any(|s| s["step"] == 0 && s["revert_words"].as_str().is_some_and(|w| w.contains("A later edit changed"))), "expert {expert}: the page");
            let doc = app.doc.as_ref().unwrap();
            let acts = line.put_back(&app.undo[0].snapshot, &doc.edited);
            app.history_revert(acts);
            assert_eq!(speed(&app), opened, "expert {expert}: the pair as before that step");
            app.undo();
            let doc = app.doc.as_ref().unwrap();
            let lines: Vec<EditLine> = app.edit_lines(&doc.original, &doc.edited).into_iter().filter(|l| l.slots.contains(&num.slot()) || l.slots.contains(&den.slot())).collect();
            assert!(lines.len() == 1 && app.edit_line_revert_words(&lines[0], false).is_some_and(|w| w.contains("together")), "expert {expert}: All edits' one line");
        }
        done(&dir, &user);
    }

    /// Second integration review, MUST 3: Edit's Main shows the Shutter Speed tile but changes it nowhere (a tile of two
    /// settings is not edited in place), so outside Expert mode Compare writes neither of its parts: no arrow, picker
    /// or copy target, a copy leaves them and says so, the reason is where one presses, in the window and on the page.
    /// Each part is under one entry besides Main (the one that shows it).
    #[test]
    fn a_fractions_parts_are_view_only_outside_expert_mode() {
        use crate::test_support::{done, sample_app, strip_menus};
        let (mut app, dir, user) = sample_app("cmp_fraction_ro", Some(strip_menus));
        let tile = app.schema.camera.main_tiles.clone().unwrap().0[0].tiles.iter().find(|t| t.kind == TileKind::Fraction).cloned().unwrap();
        let num = app.schema.settings.iter().find(|s| Some(&s.key) == tile.numerator_key.as_ref()).cloned().unwrap();
        let m = app.dial_sets()[0];
        let mut b = app.doc.as_ref().unwrap().edited.clone();
        let cur = app.col_value(Col::a(m), &num).unwrap();
        b.sections[m].get_mut(num.id).unwrap().put(num.index, cur + 1).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(m), Col::b(m)], false);
        let why = app.compare_why(&num).expect("a reason outside Expert mode");
        assert!(why.contains(&tile.caption) && why.contains("Expert mode"), "{why}");
        assert_eq!(app.arrows_between(Col::b(m), Col::a(m), &num), (false, false));
        assert!(!app.cell_editable(Col::a(m), std::slice::from_ref(&num)) && app.copy_targets(Col::b(m), &num).is_empty());
        app.copy_txn.copy_skipped.set(Default::default());
        assert!(app.copy_row(std::slice::from_ref(&num), Col::b(m), Col::a(m)).is_empty() && app.copy_txn.copy_skipped.get().expert == 1);
        app.apply(Vec::new());
        assert!(app.status.contains("internal camera value"), "{}", app.status);
        let a = crate::web::tests::answer(&mut app, "compare", serde_json::json!({ "cols": [["a", m], ["b", m]], "entry": "main", "diff_filter": "all" }));
        let j: serde_json::Value = serde_json::from_slice(&a.body).unwrap();
        let row = j["rows"].as_array().unwrap().iter().find(|r| r["key"] == num.key.as_str()).cloned().unwrap();
        assert!(row["cells"][0]["why"].as_str().is_some_and(|w| w.contains(&tile.caption)) && row["arrows"][0] == serde_json::json!([false, false]), "{row}");
        // one entry besides Main: the one that shows it (`entry_here`)
        let under: Vec<BarKey> = app.bar_keys(true, 0, None, "", false).into_iter().filter(|k| !matches!(k, BarKey::All | BarKey::Main))
            .filter(|k| app.compare_rows(None, k, "").iter().any(|r| r.2.iter().any(|s| s.key == num.key))).collect();
        assert_eq!(under, vec![BarKey::Tab(app.entry_of(&num))]);
        app.prefs.expert = true;
        assert!(app.compare_why(&num).is_none() && app.arrows_between(Col::b(m), Col::a(m), &num) == (true, true), "Expert mode: bidirectional arrows, taking the two together");
        done(&dir, &user);
    }

    /// Integration review finding 2: outside Expert mode a place of My Menu is never written from Compare, in the window
    /// or on the page, whichever way: no arrow into file A, no picker, no copy target, a copy of its row leaves it and
    /// says how many it left and why (the arrows, the right-click copy, the buttons over the rows shown, the page's
    /// copy, copy of the rows shown and merge), the page's set refuses it, and the reason is in the cell where one would
    /// press; Open in Edit opens it on My Menu's page. Expert mode copies it as before.
    #[test]
    fn my_menus_places_are_changed_on_its_page_only() {
        use crate::test_support::{done, sample_app, strip_menus};
        let (mut app, dir, user) = sample_app("cmp_mymenu_ro", Some(strip_menus));
        fill_mymenu(&mut app, 2);
        let keys = place_keys(&app);
        let place = app.schema.settings.iter().find(|s| s.key == keys[0]).cloned().unwrap();
        let append_place = app.schema.settings.iter().find(|s| s.key == keys[2]).cloned().unwrap();
        let code = app.col_value(Col::a(0), &place).unwrap();
        let other = place.values.iter().map(|(v, _)| *v).find(|v| *v != code && app.mymenu_find(*v).is_none() && *v != app.schema.camera.my_menu.as_ref().unwrap().empty).unwrap();
        let mut b = app.doc.as_ref().unwrap().edited.clone();
        b.sections[0].get_mut(place.id).unwrap().put(place.index, other).unwrap();
        app.base = Some((PathBuf::from("base.DAT"), app.doc.as_ref().unwrap().edited.clone()));
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
        let ask = |app: &mut App, name: &str, body: serde_json::Value| -> (u16, serde_json::Value) {
            let a = crate::web::tests::answer(app, name, body);
            (a.status, serde_json::from_slice(&a.body).unwrap_or(serde_json::Value::Null))
        };
        // Direct in-cell editing stays blocked outside Expert mode.
        let why = app.place_why(&place).expect("outside Expert mode, a reason");
        assert!(why.contains("My Menu page"), "{why}");
        assert!(!app.cell_editable(Col::a(0), std::slice::from_ref(&place)), "no picker");
        let (status, _) = ask(&mut app, "set", serde_json::json!({ "target": 0, "key": place.key, "value": other, "col": ["a", 0] }));
        assert!(status >= 400 && app.col_value(Col::a(0), &place) == Some(code), "the page's set refuses it: {status}");
        // Cross-file Live -> Live single-item copy appends to the bottom of destination My Menu without overwriting slot 0.
        assert!(app.arrows_between(Col::b(0), Col::a(0), &place).1, "B -> A append arrow enabled");
        assert_eq!(app.copy_targets(Col::b(0), &place), vec![Col::a(0)]);
        let (status, _) = ask(&mut app, "copy", serde_json::json!({ "from": ["b", 0], "to": ["a", 0], "key": place.key }));
        assert_eq!(status, 200);
        assert_eq!(app.col_value(Col::a(0), &place), Some(code), "slot 0 untouched");
        assert_eq!(app.col_value(Col::a(0), &append_place), Some(other), "appended to bottom (page 1, item 3)");
        // Once the item is already present in A's My Menu, arrows and copies skip it with a clear message.
        assert!(!app.arrows_between(Col::b(0), Col::a(0), &place).1, "no B -> A arrow once already in A");
        assert!(app.copy_targets(Col::b(0), &place).is_empty(), "no copy target once already in A");
        app.copy_txn.copy_skipped.set(Default::default());
        assert!(app.copy_row(std::slice::from_ref(&place), Col::b(0), Col::a(0)).is_empty(), "a duplicate copy leaves it");
        assert_eq!(app.copy_txn.copy_skipped.get().places, 1);
        app.apply(Vec::new());
        assert!(app.status.contains("1 of My Menu's places left as it was") && app.status.contains("My Menu page"), "{}", app.status);
        let (_, j) = ask(&mut app, "compare", serde_json::json!({ "cols": [["a", 0], ["b", 0]], "entry": "mymenu", "diff_filter": "all" }));
        let row = j["rows"].as_array().unwrap().iter().find(|r| r["key"] == place.key.as_str()).cloned().expect("the place's row");
        assert!(row["cells"][0]["why"].as_str().is_some_and(|w| w.contains("My Menu page")) && row["cells"][0].get("editable").is_none() && row["arrows"][0][0] == serde_json::json!(false), "{row}");
        for (name, body) in [
            ("copy", serde_json::json!({ "from": ["b", 0], "to": ["a", 0], "key": place.key })),
            ("copy_rows", serde_json::json!({ "from": ["b", 0], "to": ["a", 0], "keys": [place.key] })),
            ("merge", serde_json::json!({ "base": ["base", 0], "a": ["a", 0], "b": ["b", 0], "kind": "b_into_a", "entry": "mymenu" })),
        ] {
            let (status, j) = ask(&mut app, name, body);
            assert_eq!(status, 200, "{name}: {j}");
            assert!(j["message"].as_str().is_some_and(|m| m.contains("of My Menu's places left as it was") && m.contains("My Menu page")), "{name}: {j}");
            assert_eq!(app.col_value(Col::a(0), &place), Some(code), "{name}: the place as it was");
        }
        // the page: its link on the place's row opens My Menu's page by the place's key, which the page's My Menu
        // answer gives that place, so the page marks it as the window does
        assert_eq!((row["open_tab"].as_str(), row.get("open_key").and_then(|k| k.as_str()).unwrap_or(row["key"].as_str().unwrap())), (Some(app.schema.camera.text.my_menu_name()), place.key.as_str()), "{row}");
        let (_, mm) = ask(&mut app, "mymenu_page", serde_json::json!({ "target": 0 }));
        assert_eq!(mm["pages"][0]["places"][0]["key"].as_str(), Some(place.key.as_str()));
        // Open in Edit opens it on My Menu's page
        app.open_in_edit_from_compare(&place, 0);
        assert!(app.mode == Mode::Edit && app.view == View::MyMenu, "{:?}", app.view);
        assert_eq!(app.item_key.as_deref(), Some(place.key.as_str()));
        // Expert mode: overwrites in place as before
        (app.mode, app.prefs.expert) = (Mode::Compare, true);
        assert!(app.place_why(&place).is_none() && app.cell_editable(Col::a(0), std::slice::from_ref(&place)) && app.arrows_between(Col::b(0), Col::a(0), &place) == (true, true));
        let acts = app.copy_row(std::slice::from_ref(&place), Col::b(0), Col::a(0));
        app.apply(acts);
        assert_eq!(app.col_value(Col::a(0), &place), Some(other), "Expert mode copies it");
        done(&dir, &user);
    }
}

/// The settings only the memories keep (`area` "set": a slot's focus frames, its stored exposure and mode, and a flag of
/// unknown meaning), listed in Compare whenever a memory slot is one of the columns compared, where Edit lists them for
/// that slot, and everything Compare does with a row holding for them.
#[cfg(test)]
pub(crate) mod memory_settings_tests {
    use super::*;
    use crate::test_support::{done, sample_app, strip_menus};

    /// The settings only the memories keep, as Edit shows them outside Expert mode (or in it).
    fn memory_only(app: &App) -> Vec<Setting> {
        app.schema.settings.iter().filter(|s| s.area == "set" && (app.prefs.expert || !App::expert_only(s))).cloned().collect()
    }

    fn keys_in(rows: &[Row]) -> std::collections::HashSet<String> {
        rows.iter().flat_map(|r| r.2.iter().map(|s| s.key.clone())).collect()
    }

    /// Listed where Edit lists them for the slot: with a memory of the menu's own modes among the columns, under the same
    /// entries and groups as Edit's for that memory (a slot registered in Movie under Movie's menu); with the live
    /// settings alone, nowhere; with two slots of different modes, in each of their menus and in no other; in Expert
    /// mode with any memory column in any menu, as Edit offers every set there. No row twice (a tile's records).
    #[test]
    fn memory_only_settings_are_listed_with_a_memory_of_the_menu_among_the_columns() {
        let (mut app, dir, user) = sample_app("cmp_mem_rows", None);
        let mem = memory_only(&app);
        // All 103 non-expert "set" settings (including proved set:0x00cb Finder Frame Rate).
        assert_eq!(mem.len(), 103, "the a1 II's settings only the memories keep, outside Expert mode");
        let got = |app: &App, m: &str, e: &BarKey, cols: &[Col]| keys_in(&app.compare_rows_in(Some(m), e, "", cols));
        let none_of = |keys: &std::collections::HashSet<String>| mem.iter().all(|s| !keys.contains(&s.key));
        let all_of = |app: &App, m: &str, keys: &std::collections::HashSet<String>| mem.iter()
            .filter(|s| s.copy_of.is_none())
            .all(|s| keys.contains(&app.compare_record(s, m).map_or_else(|| s.key.clone(), |r| r.key)));
        let (live, still, movie, mixed) = ([Col::a(0)], [Col::a(0), Col::a(1)], [Col::a(0), Col::a(4)], [Col::a(1), Col::a(4)]);
        assert!(none_of(&got(&app, "Still", &BarKey::All, &live)), "the live settings alone hold none of them");
        assert!(all_of(&app, "Still", &got(&app, "Still", &BarKey::All, &still)), "a Still memory: every one in the Still menu");
        assert!(none_of(&got(&app, "Movie", &BarKey::All, &still)), "not in the Movie menu, which a Still memory is not in");
        assert!(all_of(&app, "Movie", &got(&app, "Movie", &BarKey::All, &movie)), "a Movie memory: every one in the Movie menu");
        let mixed_rows = app.compare_rows_in(None, &BarKey::All, "", &mixed);
        let mixed_keys = keys_in(&mixed_rows);
        for s in mem.iter().filter(|s| s.copy_of.is_none()) {
            let rm = app.menus_of(s);
            let in_still_or_movie = rm.is_empty() || rm.iter().any(|x| x == "Still" || x == "Movie");
            if in_still_or_movie {
                assert!(mixed_keys.contains(&s.key), "a Still and a Movie memory: {} ({}) listed in cross-mode compare", s.name, s.key);
                assert_eq!(
                    app.col_record(&mixed, Col::a(1), s).key,
                    app.mode_record_in(Src::A, 1, s, "Still").key,
                    "Still column resolves Still record for {}",
                    s.name
                );
                assert_eq!(
                    app.col_record(&mixed, Col::a(4), s).key,
                    app.mode_record_in(Src::A, 4, s, "Movie").key,
                    "Movie column resolves Movie record for {}",
                    s.name
                );
            }
        }
        assert!(
            mixed_rows.iter().all(|r| {
                let rm = app.menus_of(&r.2[0]);
                rm.is_empty() || rm.iter().any(|x| x == "Still" || x == "Movie")
            }),
            "and in no other (no S&Q-only rows in Still+Movie compare)"
        );
        // under Edit's entries and groups for that memory
        for (m, t) in [("Still", 1), ("Movie", 4)] {
            for tab in ["Shooting", "Focus"] {
                let edit: Vec<(String, String)> = app.tab_groups_in(t, Some(m), tab, "", false).into_iter()
                    .flat_map(|(g, _, rows)| rows.into_iter().flatten().filter(|s| s.area == "set").map(move |s| (g.clone(), s.key)))
                    .collect();
                let cols = [Col::a(0), Col::a(t)];
                let cmp: Vec<(String, String)> = app.compare_rows_in(Some(m), &BarKey::Tab(tab.into()), "", &cols).iter()
                    .flat_map(|r| r.2.iter().filter(|s| s.area == "set").map(|s| (r.1.clone(), s.key.clone())).collect::<Vec<_>>())
                    .collect();
                // Edit's, and besides them only a Main tile's records (a fraction's parts, Expert-only), as All always lists
                let tiles: std::collections::HashSet<String> = app.tile_records("").into_iter().map(|s| s.key).collect();
                assert!(edit.iter().all(|x| cmp.contains(x)), "{m} > {tab}: Edit's rows for memory {t} under the same groups: {edit:?} / {cmp:?}");
                assert!(cmp.iter().all(|x| edit.contains(x) || tiles.contains(&x.1)), "{m} > {tab}: nothing else but a tile's records");
                assert!(!cmp.is_empty());
            }
        }
        // no row twice, a tile's memory records too
        let rows = app.compare_rows_in(Some("Still"), &BarKey::All, "", &still);
        let n: usize = rows.iter().map(|r| r.2.len()).sum();
        assert_eq!(n, keys_in(&rows).len(), "no setting twice in All");
        // Expert mode: any memory column in any menu
        app.prefs.expert = true;
        let mem_x = memory_only(&app);
        let keys = got(&app, "Movie", &BarKey::All, &still);
        assert!(mem_x.iter().all(|s| keys.contains(&s.key)), "Expert mode: a Still memory's in the Movie menu too");
        app.prefs.expert = false;
        // the window's own columns
        app.cols = still.to_vec();
        assert!(all_of(&app, "Still", &keys_in(&app.compare_rows(Some("Still"), &BarKey::All, ""))), "the window's Compare, by its columns");
        app.cols = live.to_vec();
        assert!(none_of(&keys_in(&app.compare_rows(Some("Still"), &BarKey::All, ""))));
        done(&dir, &user);
    }

    /// A definition without menus: All settings and the definition's tabs list them with a memory column, under their
    /// own tab and group; with the live settings alone, nowhere.
    #[test]
    fn without_menus_they_are_all_settings_rows_with_a_memory_column() {
        let (app, dir, user) = sample_app("cmp_mem_flat", Some(strip_menus));
        let mem = memory_only(&app);
        let all = keys_in(&app.compare_rows_in(None, &BarKey::All, "", &[Col::a(0), Col::a(1)]));
        assert!(mem.iter().all(|s| all.contains(&s.key)), "missing {:?}", mem.iter().filter(|s| !all.contains(&s.key)).map(|s| &s.key).collect::<Vec<_>>());
        assert!(mem.iter().all(|s| !keys_in(&app.compare_rows_in(None, &BarKey::All, "", &[Col::a(0)])).contains(&s.key)));
        // under the entries Edit lists them in for that memory (each under its definition's group, as Compare without menus
        // groups every row)
        let tiles: std::collections::HashSet<String> = app.tile_records("").into_iter().map(|s| s.key).collect();
        for tab in app.menu_tabs() {
            let edit: std::collections::HashSet<String> = app.tab_groups_in(1, None, &tab, "", false).into_iter()
                .flat_map(|(_, _, rows)| rows.into_iter().flatten().filter(|s| s.area == "set").map(|s| s.key)).collect();
            let rows = app.compare_rows_in(None, &BarKey::Tab(tab.clone()), "", &[Col::a(0), Col::a(1)]);
            let cmp: std::collections::HashSet<String> = rows.iter().flat_map(|r| r.2.iter().filter(|s| s.area == "set").map(|s| s.key.clone())).collect();
            assert!(edit.is_subset(&cmp), "{tab}: Edit's rows for memory 1");
            assert!(cmp.iter().all(|k| edit.contains(k) || tiles.contains(k)), "{tab}: nothing else but a tile's records");
            assert!(rows.iter().all(|r| r.2.iter().filter(|s| s.area == "set").all(|s| r.1 == s.group)), "{tab}: each under its definition's group");
        }
        done(&dir, &user);
    }

    /// Their differences are counted among the slots that keep them: the live settings hold none of them, so a live
    /// baseline is no difference; the first column that keeps a setting is its row's baseline. The cells, the counts and
    /// the window's and the page's marks alike.
    #[test]
    fn memory_only_rows_differ_among_the_slots_never_against_the_live_settings() {
        let (mut app, dir, user) = sample_app("cmp_mem_diff", None);
        let mem = memory_only(&app);
        let x = mem.iter().find(|s| s.key == "set:0x019c").cloned().unwrap();
        let y = mem.iter().find(|s| s.key == "set:0x019e").cloned().unwrap();
        let cols = [Col::a(0), Col::a(1), Col::a(2)];
        // Mark slot 1 as registered so both memory columns are active (factory sample leaves all slots Empty).
        {
            let d = app.doc.as_mut().unwrap();
            let filled = app.schema.settings.iter().find(|s| s.in_sets && s.area == "set" && s.values.iter().any(|(_, l)| l == "Empty") && s.values.iter().any(|(_, l)| l.starts_with("Registered"))).cloned().unwrap();
            let reg = filled.values.iter().find_map(|(v, l)| l.starts_with("Registered").then_some(*v)).unwrap();
            d.original.sections[1].get_mut(filled.id).unwrap().put(filled.index, reg).unwrap();
            d.edited = d.original.clone();
            d.baseline = d.original.clone();
        }
        let v = app.col_value(Col::a(1), &x).unwrap();
        app.prefs.expert = true;
        assert!(app.apply(vec![Action::Set(2, x.slot(), v + 10)]).is_none());
        app.prefs.expert = false;
        let ix = app.row_info(&cols, None, &x);
        assert_eq!(ix.stored, vec![false, true, true], "the live settings keep none of them");
        assert_eq!(ix.base, Some(1), "the first column that keeps it is the row's baseline");
        assert!(ix.differs && !ix.differs_at(1) && ix.differs_at(2) && !ix.differs_at(0));
        let iy = app.row_info(&cols, None, &y);
        assert!(!iy.differs && !(0..3).any(|i| iy.differs_at(i)), "the same in both memories: no difference, the live baseline holding nothing");
        assert!(app.row_differs(&cols, &x) && !app.row_differs(&cols, &y));
        // the page's cells and counts
        let j: serde_json::Value = serde_json::from_slice(&crate::web::tests::answer(&mut app, "compare", serde_json::json!({ "cols": [["a", 0], ["a", 1], ["a", 2]], "diff_filter": "all", "entry": "tab:Focus", "menu": "Still" })).body).unwrap();
        let row = |k: &str| j["rows"].as_array().unwrap().iter().find(|r| r["key"] == k).cloned().unwrap_or_else(|| panic!("{k} listed"));
        let (rx, ry) = (row(&x.key), row(&y.key));
        assert_eq!(rx["cells"][0]["stored"], false);
        assert_eq!(rx["cells"][0]["text"], "—");
        assert_eq!((rx["cells"][1]["differs"].as_bool(), rx["cells"][2]["differs"].as_bool()), (Some(false), Some(true)));
        assert_ne!(rx["mark"], "same", "an edit of the second memory: differs");
        assert_eq!(ry["mark"], "same");
        assert_eq!(rx["live"], false, "the page knows the live settings keep none of it");
        done(&dir, &user);
    }

    /// Everything Compare does with a row holds for them: an arrow or the picker copies between the memories (never into
    /// the live settings, which do not keep them), Revert puts a value back, a merge takes B's, the CSV lists them, Open in
    /// Edit opens the memory that keeps them on their row. A box's X and Y and its size are copied one by one, as Edit
    /// writes them (no rule ties them: the definition's frame data is read only to be checked).
    #[test]
    fn everything_compare_does_with_a_row_holds_for_them() {
        let (mut app, dir, user) = sample_app("cmp_mem_ops", None);
        let mem = memory_only(&app);
        let x = mem.iter().find(|s| s.key == "set:0x019c").cloned().unwrap();
        let cols = vec![Col::a(0), Col::a(1), Col::a(2)];
        app.cols = cols.clone();
        let v1 = app.col_value(Col::a(1), &x).unwrap();
        // copy targets and the picker: the other memory, never the live settings
        assert_eq!(app.copy_targets(Col::a(1), &x), vec![Col::a(2)]);
        assert!(!app.cell_editable(Col::a(0), std::slice::from_ref(&x)), "no picker in the live column");
        assert!(app.copy_row(std::slice::from_ref(&x), Col::a(1), Col::a(0)).is_empty(), "nothing into the live settings");
        // an arrow from M2 into M1, then Revert
        app.prefs.expert = true;
        assert!(app.apply(vec![Action::Set(2, x.slot(), v1 + 6)]).is_none());
        app.prefs.expert = false;
        let acts = app.copy_row(std::slice::from_ref(&x), Col::a(2), Col::a(1));
        assert!(!acts.is_empty());
        assert!(app.apply(acts).is_none());
        assert_eq!(app.col_value(Col::a(1), &x), Some(v1 + 6), "copied between the memories");
        let (_, back) = app.cell_revert(std::slice::from_ref(&x), 1);
        assert!(app.apply(back).is_none());
        assert_eq!(app.col_value(Col::a(1), &x), Some(v1), "Revert puts it back");
        // the CSV: the live column empty, the memories' values
        let (csv, _) = app.csv_text_in(Some("Still"), Some((&cols, false, false)), 0, "", &BarKey::Tab("Focus".into()), false);
        let line = csv.lines().find(|l| l.contains(&x.name)).unwrap_or_else(|| panic!("{} in the CSV", x.name));
        assert!(line.split(',').nth(3).is_some_and(|c| c.is_empty() || c == "\"\""), "the live settings keep none of it: {line}");
        // Open in Edit: the memory that keeps it, on its row
        app.open_in_edit_from_compare(&x, 1);
        assert_eq!((app.target, app.item_key.as_deref()), (1, Some(x.key.as_str())));
        app.mode = Mode::Compare;
        // a merge: B's change to a memory's frame comes into A
        let mut b = app.doc.as_ref().unwrap().edited.clone();
        b.sections[1].get_mut(x.id).unwrap().put(x.index, v1 + 2).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        app.base = Some((PathBuf::from("base.DAT"), app.doc.as_ref().unwrap().edited.clone()));
        let three = (Col::base(1), Col::a(1), Col::b(1));
        app.cols = vec![three.0, three.1, three.2];
        let rows = app.compare_rows_in(Some("Still"), &BarKey::Tab("Focus".into()), "", &app.cols.clone());
        assert!(rows.iter().any(|r| r.2[0].key == x.key), "listed with these memory columns");
        let (acts, n) = app.merge_rows(&rows, three, Three::BOnly, three.2);
        assert!(n >= 1 && app.apply(acts).is_none());
        assert_eq!(app.col_value(Col::a(1), &x), Some(v1 + 2), "the merge took B's value");
        done(&dir, &user);
    }

    /// An unproved Expert memory-set flag (simulated on `set:0x00cb`) is hidden outside Expert mode; in Expert mode
    /// Compare lists it where Edit does for that memory, and with Expert edits locked (`expert_unlock_edits = false`)
    /// it is view only there (no proof stands for it: `locked_why`): no picker, no copy target, no arrow, even where
    /// the two memories hold other values; unlocked it takes them.
    #[test]
    fn the_unknown_flag_is_view_only_in_compare_as_in_edit() {
        let (mut app, dir, user) = sample_app("cmp_mem_flag", Some(|v: &mut serde_json::Value| {
            let s = v["settings"].as_array_mut().unwrap().iter_mut().find(|s| s["key"] == "set:0x00cb").unwrap();
            let obj = s.as_object_mut().unwrap();
            obj.insert("expert".into(), serde_json::Value::Bool(true));
            obj.remove("proved");
            obj.insert("unproved_reason".into(), serde_json::json!({"kind": "state", "why": "Unproved memory flag"}));
        }));
        let u = app.schema.settings.iter().find(|s| s.key == "set:0x00cb").cloned().unwrap();
        assert!(u.expert, "unproved test flag set:0x00cb is Expert-only");
        let tab = u.row_tab.as_deref().unwrap_or(&u.tab).to_string();
        let cols = vec![Col::a(0), Col::a(1), Col::a(2)];
        assert!(!app.tab_groups_in(1, Some("Still"), tab.as_str(), "", false).into_iter().any(|(_, _, rows)| rows.iter().flatten().any(|s| s.key == u.key)), "hidden from Edit outside Expert mode");
        assert!(!app.compare_rows_in(Some("Still"), &BarKey::Tab(tab.clone()), "", &cols).iter().any(|r| r.2.iter().any(|s| s.key == u.key)), "hidden from Compare outside Expert mode");
        app.prefs.expert = true;
        let edit_group = app.tab_groups_in(1, Some("Still"), tab.as_str(), "", false).into_iter().find(|(_, _, rows)| rows.iter().flatten().any(|s| s.key == u.key)).map(|(g, ..)| g);
        let rows = app.compare_rows_in(Some("Still"), &BarKey::Tab(tab.clone()), "", &cols);
        let cmp_group = rows.iter().find(|r| r.2.iter().any(|s| s.key == u.key)).map(|r| r.1.clone());
        assert!(edit_group.is_some() && cmp_group == edit_group, "under Edit's group: {edit_group:?} / {cmp_group:?}");
        app.cols = cols;
        let v = app.col_value(Col::a(1), &u).unwrap();
        assert!(app.apply(vec![Action::Set(2, u.slot(), v ^ 1)]).is_none());
        app.prefs.expert_unlock_edits = false;
        assert!(app.locked(&u, 1) && app.locked(&u, 2), "Edit: view only when Expert edits are locked");
        assert!(!app.cell_editable(Col::a(1), std::slice::from_ref(&u)) && app.copy_targets(Col::a(2), &u).is_empty(), "no picker, no copy target");
        assert_eq!(app.arrows_between(Col::a(1), Col::a(2), &u), (false, false), "no arrow though the memories differ");
        assert!(app.row_info(&app.cols.clone(), None, &u).differs, "its difference is counted, as any row's");
        app.prefs.expert_unlock_edits = true;
        assert!(app.cell_editable(Col::a(1), std::slice::from_ref(&u)) && app.copy_targets(Col::a(2), &u) == vec![Col::a(1)], "Expert mode unlocked: as Edit's row");
        done(&dir, &user);
    }

    /// A search that would find one of them with no memory of the menu among the columns says why none is shown.
    #[test]
    fn a_search_says_why_a_memorys_setting_is_not_shown() {
        let (mut app, dir, user) = sample_app("cmp_mem_search", None);
        let note = |app: &App, cols: &[Col], q: &str| app.compare_memory_note(Some("Still"), q, cols);
        let words = note(&app, &[Col::a(0)], "AF point position").expect("a note");
        assert!(words.contains("kept only in the memories"), "{words}");
        assert!(note(&app, &[Col::a(0), Col::a(1)], "AF point position").is_none(), "shown: no note");
        assert!(note(&app, &[Col::a(0)], "").is_none() && note(&app, &[Col::a(0)], "Bluetooth").is_none(), "no search, or none of them found: no note");
        assert!(note(&app, &[Col::a(0)], "White Balance").is_some_and(|w| w.contains("kept only in the memories")), "White Balance matches memory-set Custom WB records");
        let j: serde_json::Value = serde_json::from_slice(&crate::web::tests::answer(&mut app, "compare", serde_json::json!({ "cols": [["a", 0], ["a", 1]], "q": "AF point position", "menu": "Movie" })).body).unwrap();
        assert!(j["memory_note"].as_str().is_some_and(|w| w.contains("kept only in the memories")), "the page, in the Movie menu with a Still memory: {}", j["memory_note"]);
        done(&dir, &user);
    }

    #[test]
    fn combined_shutter_raw_bounds_and_base_order() {
        use crate::test_support::{done, sample_app};
        let (mut app, dir, user) = sample_app("cmp_combined_raw", None);
        // 1. Format fraction & combined Shutter Speed outside Expert mode
        assert_eq!(App::format_fraction(Some(1), Some(250)), "1/250");
        assert_eq!(App::format_fraction(Some(2), Some(1)), "2\"");
        assert_eq!(App::format_fraction(Some(0), Some(0)), "—");
        let tile = app.schema.camera.main_tiles.clone().unwrap().0[0].tiles.iter().find(|t| t.kind == TileKind::Fraction).cloned().unwrap();
        let find = |app: &App, k: &str| app.schema.settings.iter().find(|s| s.key == k).cloned().unwrap();
        let (num, den) = (find(&app, tile.numerator_key.as_deref().unwrap()), find(&app, tile.denominator_key.as_deref().unwrap()));
        let cols = vec![Col::a(0), Col::a(1), Col::a(2)];
        let main = app.compare_rows_in(Some("Still"), &BarKey::Main, "", &cols);
        let frac_rows: Vec<&Row> = main.iter().filter(|r| r.2.iter().any(|s| s.key == num.key || s.key == den.key)).collect();
        assert_eq!(frac_rows.len(), 1, "one combined fraction row outside Expert mode");
        assert_eq!(app.compare_title(frac_rows[0]), tile.caption);
        assert_eq!(frac_rows[0].2.len(), 2);
        app.prefs.expert = true;
        assert!(app.apply(vec![Action::Set(1, num.slot(), 1), Action::Set(1, den.slot(), 125), Action::Set(2, num.slot(), 1), Action::Set(2, den.slot(), 250)]).is_none());
        app.prefs.expert = false;
        assert!(app.row_differs(&cols, &frac_rows[0].2[0]), "denominator difference triggers row_differs");
        let info = app.row_info(&cols, None, &frac_rows[0].2[0]);
        assert!(info.differs && info.differs_at(2) && !info.differs_at(1));
        assert_eq!(app.compare_rows_in(Some("Still"), &BarKey::Main, "", &cols).iter().filter(|r| r.2[0].key == num.key || r.2[0].key == den.key).count(), 1);
        // Show hidden keeps combined fraction rows intact; Expert technical details splits them.
        app.set_show_hidden_settings(true);
        assert!(app.combined_fraction(&num).is_some(), "Show hidden keeps fraction rows combined");
        assert_eq!(app.compare_rows_in(Some("Still"), &BarKey::Main, "", &cols).iter().filter(|r| r.2.iter().any(|s| s.key == num.key || s.key == den.key)).count(), 1);
        app.prefs.expert_tech_details = true;
        assert!(app.combined_fraction(&num).is_none(), "Expert technical details splits fraction rows");
        app.prefs.expert_tech_details = false;
        app.set_show_hidden_settings(false);

        // 2. Raw integer bounds editing only when Expert mode + Allow raw edits, never overriding choices or fractions
        app.prefs.expert = true;
        app.allow_raw_edits = false;
        let raw_s = app.schema.settings.iter()
            .find(|s| s.scalar && s.text.is_none() && s.range.is_none() && s.values.len() < 2 && s.raw_bounds().is_some() && s.area == "global" && app.col_value(Col::a(0), s).is_some() && app.shape_ok_in(s, 0))
            .cloned().unwrap();
        assert_eq!(app.edit_range(&raw_s), None);
        assert!(!app.cell_editable(Col::a(0), std::slice::from_ref(&raw_s)));
        app.allow_raw_edits = true;
        assert_eq!(app.edit_range(&raw_s), raw_s.raw_bounds());
        assert!(app.cell_editable(Col::a(0), std::slice::from_ref(&raw_s)));
        assert!(!app.cell_editable(Col::a(1), std::slice::from_ref(&num)), "fraction halves remain non-editable");
        let choice = app.schema.settings.iter().find(|s| s.scalar && s.range.is_none() && s.values.len() >= 2).cloned().unwrap();
        assert_eq!(app.edit_range(&choice), None, "choices never replaced with raw numeric box");
        done(&dir, &user);
    }

    #[test]
    fn editable_b_bidirectional_undo_history_and_swap() {
        let (mut app, dir, user) = sample_app("cmp_bidir_b", None);
        let sample = app.doc.as_ref().unwrap().edited.clone();
        let b_path = dir.join("compare_b.DAT");
        std::fs::write(&b_path, sample.to_bytes()).unwrap();
        let base_path = dir.join("compare_base.DAT");
        std::fs::write(&base_path, sample.to_bytes()).unwrap();
        app.open_compare_now(b_path.clone()).unwrap();
        app.open_base(base_path.clone());
        app.cols = vec![Col::base(0), Col::a(0), Col::b(0)];

        let s = app.schema.settings.iter()
            .find(|x| x.scalar && x.range.is_none() && x.text.is_none() && x.area == "global" && x.values.len() >= 3
                && app.shape_ok_in(x, 0) && app.locked_why(x, 0).is_none() && x.copies.is_empty() && x.copy_of.is_none())
            .cloned().unwrap();
        let orig = app.col_value(Col::a(0), &s).unwrap();
        let vals: Vec<i64> = s.offered(false).into_iter().map(|(v, _)| v).filter(|v| *v != orig).collect();
        let (v_a, v_b) = (vals[0], vals[1]);

        // Edit A and B with interleaved unified Undo/Redo
        assert!(app.apply(vec![Action::Set(0, s.slot(), v_a)]).is_none());
        assert!(app.apply(vec![Action::For(Src::B, Box::new(Action::Set(0, s.slot(), v_b)))]).is_none());
        assert_eq!(app.col_value(Col::a(0), &s), Some(v_a));
        assert_eq!(app.col_value(Col::b(0), &s), Some(v_b));
        assert_eq!((app.unsaved_for(Src::A), app.unsaved_for(Src::B), app.total_unsaved()), (1, 1, 2));

        // Both sides are editable, arrows point both ways, Base is read-only
        assert_eq!(app.arrows_between(Col::base(0), Col::a(0), &s), (false, true));
        assert_eq!(app.arrows_between(Col::a(0), Col::b(0), &s), (true, true));
        assert!(!Col::base(0).editable() && Col::a(0).editable() && Col::b(0).editable());
        assert!(app.cell_editable(Col::b(0), std::slice::from_ref(&s)));
        assert!(!app.cell_editable(Col::base(0), std::slice::from_ref(&s)));

        // history_lines covers B cleanly
        let b_edited = app.compare.as_ref().unwrap().edited.clone();
        assert!(!app.history_lines(1, &b_edited).is_empty());

        // copy_row B <- A and Base immutability (break edit coalescing to test distinct undo steps)
        app.copy_txn.last_edit = None;
        let to_base = app.copy_row(std::slice::from_ref(&s), Col::a(0), Col::base(0));
        assert!(to_base.is_empty());
        let to_b = app.copy_row(std::slice::from_ref(&s), Col::a(0), Col::b(0));
        assert!(app.apply(to_b).is_none());
        assert_eq!(app.col_value(Col::b(0), &s), Some(v_a));

        // Undo brings B back to v_b, then to orig; Redo restores B to v_b
        app.undo();
        assert_eq!(app.col_value(Col::b(0), &s), Some(v_b));
        app.undo();
        assert_eq!(app.col_value(Col::b(0), &s), Some(orig));
        app.redo();
        assert_eq!(app.col_value(Col::b(0), &s), Some(v_b));

        // Three-way merge conflict into B
        let rows = vec![("".into(), "".into(), vec![s.clone()])];
        let (acts, n) = app.merge_rows_into(&rows, (Col::base(0), Col::a(0), Col::b(0)), Three::Conflict, Col::a(0), Col::b(0));
        assert_eq!(n, 1);
        assert!(app.apply(acts).is_none());
        assert_eq!(app.col_value(Col::b(0), &s), Some(v_a));

        // Close A keeps B open in Compare
        app.close_a_now();
        assert!(app.doc.is_none() && app.compare.is_some());
        assert!(app.primary_doc().is_some());
        app.close_b_now();
        assert!(app.primary_doc().is_none());
        done(&dir, &user);
    }

    #[test]
    fn memory_summary_cards_skip_dash_items_and_cap_at_five() {
        let (mut app, dir, user) = sample_app("mem_summary_skip_dash", None);
        // Set shutter numerator/denominator to 0/0 in Memory 1 so format_fraction produces "—"
        let tiles = &app.schema.camera.main_tiles.as_ref().unwrap().0[0].tiles;
        if let Some(frac) = tiles.iter().find(|t| t.kind == TileKind::Fraction) {
            if let (Some(nk), Some(dk)) = (&frac.numerator_key, &frac.denominator_key) {
                if let (Some(ns), Some(ds)) = (
                    app.index_of_key(nk).map(|i| app.schema.settings[i].slot()),
                    app.index_of_key(dk).map(|i| app.schema.settings[i].slot()),
                ) {
                    app.prefs.expert = true;
                    app.apply(vec![Action::Set(1, ns, 0), Action::Set(1, ds, 0)]);
                    app.prefs.expert = false;
                }
            }
        }
        let cards = app.memory_summary_cards(&[1], &[0], Some("Stills"), &[]);
        assert_eq!(cards.len(), 1);
        assert!(!cards[0].hud.is_empty() && cards[0].hud.len() <= 8);
        assert!(cards[0].hud.iter().all(|it| !it.text.trim().is_empty() && it.text.trim() != "—"), "dash/empty HUD items skipped: {:?}", cards[0].hud.iter().map(|i| (&i.caption, &i.text)).collect::<Vec<_>>());
        done(&dir, &user);
    }

    #[test]
    fn unified_mode_union_resolves_per_mode_copies() {
        let (app, dir, user) = sample_app("unified_mode_union", Some(crate::test_support::stub_menus));
        let modes: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
        assert!(modes.len() >= 2, "expected multiple menus");
        let rows = app.unified_mode_union_rows(&BarKey::All, "", &modes, false, false);
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| app.main_of(&r.2[0]).is_none()), "no duplicate copy rows in union");
        let lead = rows.iter().find(|r| !r.2[0].copies.is_empty()).expect("setting with mode copies");
        let _ = app.mode_record_in(Src::A, 0, &lead.2[0], &modes[0]);
        done(&dir, &user);
    }

    #[test]
    fn compare_and_change_detection_handle_multi_byte_text_settings() {
        let (mut app, dir, user) = sample_app("text_cmp", None);
        let text_s = app.schema.settings.iter()
            .find(|s| s.text.is_some() && !app.locked(s, 0) && app.shape_ok_in(s, 0))
            .cloned()
            .expect("text setting in sample definition");
        let t0 = app.col_text(Col::a(0), &text_s).unwrap();
        let rule = text_s.text.as_ref().unwrap();
        assert!(rule.max_len >= 2);
        let c0 = t0.chars().next().filter(|c| rule.charset.contains(*c)).unwrap_or('A');
        let alt = if t0.chars().nth(1) == Some('Z') { 'Y' } else { 'Z' };
        let t1 = format!("{c0}{alt}");
        assert_ne!(t0, t1);

        let base_snap = app.doc.as_ref().unwrap().edited.clone();
        app.base = Some((dir.join("BASE.DAT"), base_snap.clone()));
        app.compare = Some(Doc::for_compare(dir.join("B.DAT"), base_snap));

        assert!(!App::setting_changed_in(app.doc.as_ref().unwrap(), 0, &text_s));
        assert!(app.apply(vec![Action::SetText(0, text_s.id, t1.clone())]).is_none());

        assert!(App::setting_changed_in(app.doc.as_ref().unwrap(), 0, &text_s));
        assert_eq!(app.col_text(Col::a(0), &text_s), Some(t1.clone()));
        assert_eq!(app.col_text(Col::b(0), &text_s), Some(t0.clone()));
        assert!(app.row_differs(&[Col::a(0), Col::b(0)], &text_s));

        let three = app.three_way((Col::base(0), Col::a(0), Col::b(0)), &text_s);
        assert_eq!(three, Three::AOnly);
        assert_eq!(app.arrows_between(Col::a(0), Col::b(0), &text_s), (true, true));

        let info = app.row_info(&[Col::a(0), Col::b(0)], Some((Col::base(0), Col::a(0), Col::b(0))), &text_s);
        assert!(info.differs);
        assert!(info.edited[0]);
        assert!(!info.edited[1]);
        assert!(info.col_differs[1]);

        assert!(app.counts_in(0, None, Some(text_s.tab.as_str())) >= 1);
        let (csv, n) = app.csv_text(None, 0, "", &BarKey::All, true);
        assert!(n >= 1 && csv.contains(&text_s.name) && csv.contains(&t1));

        let copy_acts = app.copy_row(std::slice::from_ref(&text_s), Col::a(0), Col::b(0));
        assert!(matches!(
            copy_acts.as_slice(),
            [Action::For(Src::B, inner)] if matches!(inner.as_ref(), Action::SetText(0, id, t) if *id == text_s.id && t == &t1)
        ));
        assert!(app.apply(copy_acts).is_none());
        assert_eq!(app.col_text(Col::b(0), &text_s), Some(t1));
        assert!(!app.row_differs(&[Col::a(0), Col::b(0)], &text_s));

        done(&dir, &user);
    }

    #[test]
    fn unified_compare_supports_mode_cols_extra_memories_reorder_and_group_copy() {
        let (mut app, dir, user) = sample_app("cmp_unified", Some(crate::test_support::stub_menus));
        let all_secs = app.all_compare_sections();
        let dial = app.dial_sets();
        assert!(all_secs.contains(&0) && all_secs.contains(&4) && all_secs.len() > dial.len() + 1, "extra memories included: {all_secs:?}");

        app.cols = vec![Col::with_mode(Src::A, 0, Some(0)), Col::with_mode(Src::A, 0, Some(1)), Col::a(4)];
        assert!(app.reorder_col(1, -1));
        assert_eq!(app.cols, vec![Col::with_mode(Src::A, 0, Some(1)), Col::with_mode(Src::A, 0, Some(0)), Col::a(4)]);
        assert!(!app.reorder_col(0, -1));

        let urows = app.compare_rows_in(None, &BarKey::All, "", &app.cols);
        assert!(!urows.is_empty());
        assert!(urows.iter().all(|r| app.main_of(&r.2[0]).is_none()));

        let mode_pair = [Col::with_mode(Src::A, 0, Some(0)), Col::with_mode(Src::A, 0, Some(1))];
        if let Some(shared) = urows.iter().find(|r| {
            let s = &r.2[0];
            s.copies.is_empty()
                && app.col_present(&mode_pair, mode_pair[0], s)
                && app.col_present(&mode_pair, mode_pair[1], s)
                && app.same_storage(&mode_pair, mode_pair[0], mode_pair[1], s)
        }) {
            assert_eq!(app.arrows_between_cols(&mode_pair, mode_pair[0], mode_pair[1], &shared.2[0]), (false, false));
        }

        app.cols = vec![Col::a(0), Col::a(4)];
        let rows = (*app.compare_rows_in(None, &BarKey::All, "", &app.cols)).clone();
        let (target_group, target_s, want_val, orig_val) = rows.iter().find_map(|(_, grp, linked)| {
            let s = &linked[0];
            if s.text.is_some() || !s.in_sets || !s.scalar || app.locked(s, 4) || app.compare_why(s).is_some() || app.fraction_of(s).is_some() || !app.shape_ok_in(s, 0) || !app.shape_ok_in(s, 4) {
                return None;
            }
            let va = app.col_value(Col::a(0), s)?;
            let vb = app.col_value(Col::a(4), s)?;
            if va != vb {
                Some((grp.clone(), s.clone(), va, vb))
            } else {
                let alt = s.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != vb)?;
                Some((grp.clone(), s.clone(), alt, vb))
            }
        }).expect("editable differing setting in section 4");
        if app.col_value(Col::a(0), &target_s) != Some(want_val) {
            app.apply(vec![Action::Set(0, target_s.slot(), want_val)]);
            app.copy_txn.last_edit = None;
        }
        let grp_rows: Vec<&Row> = rows.iter().filter(|r| r.1 == target_group).collect();
        let mut acts = Vec::new();
        let copied = app.copy_group_rows(&grp_rows, Col::a(0), Col::a(4), &mut acts);
        assert!(copied >= 1 && !acts.is_empty());
        assert!(app.apply(acts).is_none());
        assert_eq!(app.col_value(Col::a(4), &target_s), Some(want_val));
        app.undo();
        assert_eq!(app.col_value(Col::a(4), &target_s), Some(orig_val));

        done(&dir, &user);
    }

    #[test]
    fn mode_pinned_bulk_copy_pins_main_and_memories_include_set_area() {
        let (mut app, dir, user) = sample_app("cmp_mode_pin", Some(crate::test_support::stub_menus));
        app.prefs.expert = true;

        // Finding 7: memory_page_rows_shared includes area == "set" settings such as set:0x0b8d.
        let mrows = app.memory_page_rows_shared("");
        assert!(mrows.iter().any(|r| r.2.iter().any(|s| s.key == "set:0x0b8d")), "expected set:0x0b8d in Memories");

        // Finding 6: mode-pinned bulk copy (dst.mode.is_some()) pins r.main.slot to the active mode copy's new value.
        let cur_mode = app.set_mode_in(Src::A, 0).expect("live mode known");
        let mi = app.menus().iter().position(|m| m.modes.contains(&cur_mode)).unwrap();
        let menu_name = app.menus()[mi].name.clone();
        let (main_s, active_copy) = app.schema.settings.iter().find_map(|s| {
            if !s.copies.is_empty() && s.scalar && s.area == "global" && app.doc.as_ref().unwrap().value(0, s.slot()).is_some() {
                let c = app.copy_for_menu(s, &menu_name)?.clone();
                Some((s.clone(), c))
            } else {
                None
            }
        }).expect("setting with active mode copy");
        let new_v = active_copy.offered(false).into_iter().map(|(v, _)| v)
            .find(|&v| Some(v) != app.doc.as_ref().unwrap().value(0, active_copy.slot()))
            .unwrap();
        let mut acts = vec![Action::Set(0, active_copy.slot(), new_v)];
        app.pin_families_for(None, Col::with_mode(Src::A, 0, Some(mi)), &mut acts);
        assert!(acts.iter().any(|a| matches!(a, Action::Set(0, slot, v) if *slot == main_s.slot() && *v == new_v)));
        done(&dir, &user);
    }

    #[test]
    fn compare_picker_categorized_and_collapsible_subsections_work_end_to_end() {
        use crate::test_support::{done, sample_app, texts};
        use eframe::App as _;

        let (mut app, dir, user) = sample_app("cmp_rec3_rec4", None);
        app.prefs.expert = true;
        app.sync_expert_state();

        // Pick a categorized Custom Key setting under Setup › Operation Customize with >= 20 offered options.
        let mut alt_pick = None;
        let ck_s = app.schema.settings.iter().find(|s| {
            if s.tab != "Setup" || s.group != "Operation Customize" || s.text.is_some() || !s.scalar || !app.shape_ok_in(s, 0) {
                return false;
            }
            let Some(cur) = app.doc.as_ref().and_then(|d| d.value(0, s.slot())) else { return false };
            if !app.has_categorized_picker(Src::A, 0, s, Some(cur)) {
                return false;
            }
            if let Some(alt) = s.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != cur) {
                alt_pick = Some((cur, alt));
                true
            } else {
                false
            }
        }).expect("categorized Custom Key setting in Setup › Operation Customize").clone();
        let (orig_v, alt_v) = alt_pick.unwrap();

        let mut b = app.doc.as_ref().unwrap().edited.clone();
        b.sections[0].get_mut(ck_s.id).unwrap().put(ck_s.index, alt_v).unwrap();
        app.base = Some((PathBuf::from("base.DAT"), app.doc.as_ref().unwrap().edited.clone()));
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
        app.cmp_mem.compare_entry = BarKey::Tab("Setup".into());

        // Rec 4: Operation Customize resolves collapsible 3rd-level sub-sections.
        let menu = app.compare_menu();
        let setup_rows = app.compare_rows(menu.as_deref(), &BarKey::Tab("Setup".into()), "");
        let op_subs = App::resolve_rows_sub_sections(&setup_rows, app.schema.camera.ui.as_ref());
        let ck_idx = setup_rows.iter().position(|(_, g, l)| g == "Operation Customize" && l.iter().any(|s| s.key == ck_s.key))
            .expect("ck_s row in Compare Setup");
        let ck_sub = op_subs[ck_idx].clone().expect("expected 3rd-level sub-section on Operation Customize row");
        assert!(op_subs.iter().any(|s| s.as_deref().is_some_and(|lbl| lbl.starts_with("Fn Menu"))), "expected Fn Menu sub-section");

        // Run Compare window in Setup tab and verify "Copy section ▾" renders.
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0));
        let _ = ctx.run(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ctx| app.update(ctx, &mut frame));
        let out = ctx.run(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ctx| app.update(ctx, &mut frame));
        let drawn = texts(&out.shapes);
        assert!(drawn.iter().any(|t| t == "Copy section ▾"), "expected 'Copy section ▾' in Compare matrix: {drawn:?}");

        // Folding the sub-section removes it from the unfolded rows; diff jump unfolds it again.
        let sub_key = ("Setup".to_string(), format!("Operation Customize\0{ck_sub}"));
        app.cmp_mem.matrix_closed.insert(sub_key.clone());
        app.cmp_mem.diff_step = 1;
        let _ = ctx.run(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ctx| app.update(ctx, &mut frame));
        assert!(!app.cmp_mem.matrix_closed.contains(&sub_key), "diff jump must unfold closed sub-section");

        // Rec 3: Opening Compare picker on ck_s renders the categorized browser & filter inside the popup without Focus::Detail.
        app.focus = Focus::Items;
        let pick_id = App::picker_id(&ck_s, Col::a(0));
        ctx.memory_mut(|m| m.open_popup(pick_id));
        let _ = ctx.run(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ctx| app.update(ctx, &mut frame));
        let pop_out = ctx.run(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ctx| app.update(ctx, &mut frame));
        let pop_texts = texts(&pop_out.shapes);
        let has_filter = pop_out.platform_output.accesskit_update.as_ref().is_some_and(|u| {
            u.nodes.iter().any(|(_, n)| {
                n.role() == egui::accesskit::Role::TextInput
                    && (n.placeholder() == Some("Filter options…") || n.label().is_some_and(|s| s.contains("Filter options")))
            })
        }) || pop_texts.iter().any(|t| t.contains("Filter options"));
        assert!(pop_texts.iter().any(|t| t == "All"), "expected 'All' category in Compare picker popup: {pop_texts:?}");
        assert!(has_filter, "expected option filter input inside Compare picker popup");
        assert_ne!(app.focus, Focus::Detail, "Compare picker must never switch app.focus to Focus::Detail");
        assert_eq!(app.col_value(Col::a(0), &ck_s), Some(orig_v));

        done(&dir, &user);
    }

    #[test]
    fn compare_keeps_screen_members_and_orders_multimode_marker_display() {
        let (app, dir, user) = sample_app("cmp_screen_order", None);
        let focus = app.entry_rows_in(Some("Still"), &BarKey::Tab("Focus".into()), "", None);
        let fa_rows: Vec<&Setting> = focus.iter()
            .filter(|(_, g, _)| g == "Focus Area")
            .map(|(_, _, r)| &r[0])
            .collect();
        let fa_pos = fa_rows.iter().position(|s| s.screen).expect("Focus Area screen master");
        let move_amt_pos = fa_rows.iter().position(|s| s.row.first().map(String::as_str) == Some("AF Frame Move Amt")).expect("AF Frame Move Amt");
        assert!(fa_pos < move_amt_pos, "Focus Area before AF Frame Move Amt");
        assert!(
            fa_rows[move_amt_pos + 1..].iter().all(|s| s.row.first().map(String::as_str) != Some("Focus Area")),
            "no Focus Area screen members dropped after AF Frame Move Amt: {:?}",
            fa_rows.iter().map(|s| (&s.name, &s.row)).collect::<Vec<_>>(),
        );

        let union = app.unified_mode_union_rows(&BarKey::Tab("Shooting".into()), "", &["Movie".into(), "S&Q".into()], false, false);
        let mut md_tops: Vec<String> = Vec::new();
        for (_, g, r) in &union {
            if g == "Marker Display" {
                if let Some(t) = r[0].row.first() {
                    if !md_tops.contains(t) {
                        md_tops.push(t.clone());
                    }
                }
            }
        }
        assert_eq!(md_tops, vec!["Marker Display", "Center Marker", "Aspect Marker", "Safety Zone", "Guideframe"]);
        done(&dir, &user);
    }

    #[test]
    fn compare_image_quality_active_rows_right_pane_and_empty_memory_badges() {
        let (mut app, dir, user) = sample_app("cmp_iq_empty", None);

        // 1. Horizontal sweep across all shipped definitions: zero `(one slot)` display labels anywhere.
        for def in &app.defs.list {
            for s in &def.settings {
                let hum = s.display_title();
                assert!(!hum.contains("(one slot"), "{}: un-humanized (one slot) in {hum}", def.model);
            }
        }

        let rm = app.find_stills_recording_media().expect("Recording Media").clone();
        let slot1_v = rm.values.iter().find_map(|(v, l)| (l == "Slot 1").then_some(*v)).unwrap();
        let sort_v = rm.values.iter().find_map(|(v, l)| (l == "Sort Recording").then_some(*v)).unwrap();
        let ff_std = app.schema.settings.iter().find(|s| s.key == "global:0x01da").unwrap().clone();
        let ff_s1 = app.schema.settings.iter().find(|s| s.key == "global:0x01e6").unwrap().clone();
        let ff_s2 = app.schema.settings.iter().find(|s| s.key == "global:0x01f2").unwrap().clone();
        let raw_s2 = app.schema.settings.iter().find(|s| s.key == "global:0x01f4").unwrap().clone();
        let filled_s = app.schema.settings.iter().find(|s| s.key == "set:0x023c").unwrap().clone();

        let cols = vec![Col::a(0), Col::a(1), Col::a(2), Col::a(3)];
        app.mode = Mode::Compare;
        app.cols = cols.clone();

        // 2. Put all 4 columns on Sort Recording, Slot 1 = RAW (0), Slot 2 = HEIF (2),
        // while dormant non-Sort File Format (0x01da) and dormant RAW File Type (Slot 2) (0x01f4) differ between Live and 1..3.
        let mut acts = Vec::new();
        for sec in 0..=3 {
            acts.push(Action::Set(sec, rm.slot(), sort_v));
            acts.push(Action::Set(sec, ff_s1.slot(), 0)); // RAW
            acts.push(Action::Set(sec, ff_s2.slot(), 2)); // HEIF
            acts.push(Action::Set(sec, ff_std.slot(), if sec == 0 { 2 } else { 4 })); // RAW & HEIF vs HEIF
            acts.push(Action::Set(sec, raw_s2.slot(), if sec == 0 { 2 } else { 7 })); // Lossless Comp (L) vs Compressed
        }
        // Mark Still 1 Registered (4), leave Still 2 & 3 Empty (2).
        acts.push(Action::Set(1, filled_s.slot(), 4));
        acts.push(Action::Set(2, filled_s.slot(), 2));
        acts.push(Action::Set(3, filled_s.slot(), 2));
        app.apply(acts);
        // Commit baseline so those differences aren't treated as unsaved session edits.
        let committed = app.doc.as_ref().unwrap().edited.clone();
        app.doc.as_mut().unwrap().original = committed;

        // With Show hidden settings off: dormant (Single / Simult.) rows and dormant RAW File Type (Slot 2) are hidden!
        app.prefs.expert = false;
        app.sync_expert_state();
        let shoot_rows = app.compare_rows_in(Some("Still"), &BarKey::Tab("Shooting".into()), "", &cols);
        let iq_keys: Vec<String> = shoot_rows.iter()
            .filter(|r| r.2[0].row.first().map(String::as_str) == Some("Image Quality Settings"))
            .map(|r| r.2[0].key.clone())
            .collect();
        assert!(iq_keys.contains(&ff_s1.key) && iq_keys.contains(&ff_s2.key), "active Sort Recording formats must show: {iq_keys:?}");
        assert!(!iq_keys.contains(&ff_std.key), "dormant non-Sort File Format must stay hidden under Sort Recording: {iq_keys:?}");
        assert!(!iq_keys.contains(&raw_s2.key), "dormant RAW File Type (Slot 2) must stay hidden when Slot 2 is HEIF: {iq_keys:?}");
        assert!(
            shoot_rows.iter()
                .filter(|r| r.2[0].row.first().map(String::as_str) == Some("Image Quality Settings"))
                .all(|r| !app.row_differs(&cols, &r.2[0])),
            "zero phantom Image Quality Settings diffs when active Sort Recording cells match"
        );

        // 3. When Show hidden settings is checked: all rows appear, `(Single / Simult.)` replaces `(one slot)`,
        // and right-pane `active_grey_rules` explains why dormant rows are inactive + offers one-click Activate.
        app.prefs.expert = true;
        app.prefs.expert_hidden_settings = true;
        app.sync_expert_state();
        let hidden_rows = app.compare_rows_in(Some("Still"), &BarKey::Tab("Shooting".into()), "", &cols);
        let std_row = hidden_rows.iter().find(|r| r.2[0].key == ff_std.key).expect("non-Sort row visible when Show hidden settings is checked");
        assert!(
            app.compare_title_in(&cols, std_row).starts_with("File Format (Single / Simult.)"),
            "unexpected title: {}",
            app.compare_title_in(&cols, std_row)
        );
        let std_rules = app.active_grey_rules(&ff_std, 0, Some("Still"));
        assert!(
            std_rules.iter().any(|l| l.text.contains("Sort Recording") && l.activate.as_ref().is_some_and(|a| a.4 == "Slot 1")),
            "expected Sort Recording inactive explanation + Activate to Slot 1: {:?}",
            std_rules.iter().map(|l| &l.text).collect::<Vec<_>>()
        );
        let raw_s2_rules = app.active_grey_rules(&raw_s2, 0, Some("Still"));
        assert!(
            raw_s2_rules.iter().any(|l| l.text.contains("HEIF") && l.activate.as_ref().is_some_and(|a| a.4 == "RAW")),
            "expected Slot 2 HEIF inactive explanation + Activate to RAW: {:?}",
            raw_s2_rules.iter().map(|l| &l.text).collect::<Vec<_>>()
        );
        assert!(app.image_quality_role_note(&ff_std).unwrap().contains("Simult. Recording"));
        assert!(app.image_quality_role_note(&ff_s1).unwrap().contains("Sort Recording"));

        // 4. Switch all 4 columns to Recording Media = Slot 1 (non-Sort) with Show hidden settings off:
        // (Slot 1) and (Slot 2) hide, and the active row is plain "File Format" matching the camera screen!
        app.prefs.expert = false;
        app.sync_expert_state();
        let mut to_slot1 = Vec::new();
        for sec in 0..=3 {
            to_slot1.push(Action::Set(sec, rm.slot(), slot1_v));
        }
        app.apply(to_slot1);
        let committed2 = app.doc.as_ref().unwrap().edited.clone();
        app.doc.as_mut().unwrap().original = committed2;

        let non_sort_rows = app.compare_rows_in(Some("Still"), &BarKey::Tab("Shooting".into()), "", &cols);
        let ns_iq: Vec<(String, String)> = non_sort_rows.iter()
            .filter(|r| r.2[0].row.first().map(String::as_str) == Some("Image Quality Settings"))
            .map(|r| (r.2[0].key.clone(), app.compare_title_in(&cols, r)))
            .collect();
        assert!(ns_iq.iter().any(|(k, t)| k == &ff_std.key && t == "File Format"), "expected camera-matched plain 'File Format': {ns_iq:?}");
        assert!(!ns_iq.iter().any(|(k, _)| k == &ff_s1.key || k == &ff_s2.key), "Sort Recording rows must hide when off Sort: {ns_iq:?}");

        // 5. Empty memory slot detection & Web `/api/compare` parity: Still 1 is Registered, Still 2 & 3 are Empty.
        assert!(!app.section_memory_empty(Src::A, 0));
        assert!(!app.section_memory_empty(Src::A, 1));
        assert!(app.section_memory_empty(Src::A, 2));
        assert!(app.section_memory_empty(Src::A, 3));

        let ans = crate::web::tests::answer(&mut app, "compare", serde_json::json!({
            "cols": [["a", 0], ["a", 1], ["a", 2], ["a", 3]],
            "entry": "tab:Shooting",
            "diff_filter": "all",
        }));
        let j: serde_json::Value = serde_json::from_slice(&ans.body).unwrap();
        let jcols = j["cols"].as_array().unwrap();
        assert!(jcols[0].get("empty").is_none() && jcols[1].get("empty").is_none(), "Live and registered Still 1 must not carry empty flag: {jcols:?}");
        assert_eq!(jcols[2]["empty"], serde_json::json!(true));
        assert_eq!(jcols[3]["empty"], serde_json::json!(true));
        let emp_a: Vec<u64> = j["empty_sections"]["a"].as_array().unwrap().iter().filter_map(serde_json::Value::as_u64).collect();
        assert!(!emp_a.contains(&1) && emp_a.contains(&2) && emp_a.contains(&3), "empty_sections.a: {emp_a:?}");

        done(&dir, &user);
    }

    #[test]
    fn compare_and_memories_enforce_camera_menu_mode_parity_across_all_16_definitions() {
        let (mut app, dir, user) = sample_app("cmp_mode_parity_16_defs", None);
        let samples: Vec<(String, String)> = app
            .defs
            .samples()
            .into_iter()
            .map(|(i, _)| {
                let d = &app.defs.list[i];
                (d.model.clone(), d.firmware().to_string())
            })
            .collect();
        assert!(samples.len() >= 16 && samples.len() == app.defs.list.len());

        let mut mode_banks_checked = 0usize;
        let mut dual_slot_iq_checked = 0usize;

        for (model, fw) in &samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(model, fw);
            app.prefs.expert = false;
            app.prefs.flat_list = false;
            app.sync_expert_state();

            let menus: Vec<(usize, String, Vec<String>)> = app
                .menus()
                .iter()
                .enumerate()
                .map(|(i, m)| (i, m.name.clone(), m.modes.clone()))
                .collect();
            if menus.len() >= 2 {
                for (mi, menu_name, menu_modes) in &menus {
                    let mem_secs: Vec<usize> = (1..app.n_sections())
                        .filter(|&sec| {
                            app.schema
                                .camera
                                .memory_mode(sec)
                                .is_some_and(|mm| menu_modes.iter().any(|x| x == mm))
                        })
                        .collect();
                    let cols: Vec<Col> = std::iter::once(Col::with_mode(Src::A, 0, Some(*mi)))
                        .chain(mem_secs.iter().copied().map(Col::a))
                        .collect();

                    // 1. Single-mode Compare (`Live (mode) + mode memories`) never leaks rows outside `menu_name`.
                    let rows = app.compare_rows_in(None, &BarKey::All, "", &cols);
                    assert!(!rows.is_empty(), "{tag} ({menu_name}): expected non-empty Compare rows");
                    for (_, grp, linked) in rows.iter() {
                        let lead = &linked[0];
                        let rm = app.menus_of(lead);
                        assert!(
                            rm.is_empty() || rm.iter().any(|x| x == menu_name),
                            "{tag} ({menu_name}): out-of-mode row {:?} (group {grp}, menus {rm:?}) leaked into Compare",
                            lead.name
                        );
                    }
                    if menu_name != "Still" {
                        assert!(
                            !rows.iter().any(|r| r.0 == "Shooting" && r.2[0].name.starts_with("JPEG/HEIF Switch")),
                            "{tag} ({menu_name}): Still-only Shooting > JPEG/HEIF Switch must never appear in {menu_name} Compare"
                        );
                    }

                    // 2. Memory-only selection (`[S&Q 1, S&Q 2, S&Q 3]` without Live) auto-syncs menu and hides out-of-mode rows.
                    if mem_secs.len() >= 2 {
                        mode_banks_checked += 1;
                        app.set_menu("Still");
                        let mem_only_cols: Vec<Col> = mem_secs.iter().copied().map(Col::a).collect();
                        // Simulate picker selection via Web `/api/compare` and Desktop `set_menu` sync.
                        app.cols = mem_only_cols.clone();
                        let eff = app.col_effective_menu(mem_only_cols[0]);
                        assert_eq!(eff, Some(menu_name.as_str()), "{tag}: memory section effective menu mismatch");
                        app.set_menu(menu_name);
                        let mem_only_rows = app.compare_rows(app.compare_menu().as_deref(), &BarKey::All, "");
                        for (_, grp, linked) in mem_only_rows.iter() {
                            let rm = app.menus_of(&linked[0]);
                            assert!(
                                rm.is_empty() || rm.iter().any(|x| x == menu_name),
                                "{tag} ({menu_name} memories only): out-of-mode row {:?} (group {grp}, menus {rm:?}) leaked",
                                linked[0].name
                            );
                        }
                        if menu_name != "Still" {
                            assert!(
                                !mem_only_rows.iter().any(|r| r.0 == "Shooting" && r.2[0].name.starts_with("JPEG/HEIF Switch")),
                                "{tag} ({menu_name} memories only): Shooting > JPEG/HEIF Switch leaked"
                            );
                        }

                        // 3. Mixed-mode Compare (`Still · Live` + `S&Q · Live` + `S&Q 1`): Still-only rows are absent (`—`)
                        //    in `S&Q 1` and never create a false diff between `S&Q · Live` and `S&Q 1`.
                        if menu_name != "Still" {
                            if let Some((still_mi, _, _)) = menus.iter().find(|(_, n, _)| n == "Still") {
                                let sq_only_pair = vec![
                                    Col::with_mode(Src::A, 0, Some(*mi)),
                                    Col::a(mem_secs[0]),
                                ];
                                let mixed_cols = vec![
                                    Col::with_mode(Src::A, 0, Some(*mi)),
                                    Col::a(mem_secs[0]),
                                    Col::with_mode(Src::A, 0, Some(*still_mi)),
                                ];
                                let mixed_rows = app.compare_rows_in(None, &BarKey::All, "", &mixed_cols);
                                for (_, _, linked) in mixed_rows.iter() {
                                    let lead = &linked[0];
                                    let rm = app.menus_of(lead);
                                    if !rm.is_empty() && !rm.iter().any(|x| x == menu_name) {
                                        assert!(
                                            !app.col_present(&mixed_cols, Col::a(mem_secs[0]), lead),
                                            "{tag} ({menu_name}): Still-only {:?} must be absent (—) in memory section {}",
                                            lead.name,
                                            mem_secs[0]
                                        );
                                        assert!(
                                            !app.row_differs(&sq_only_pair, lead),
                                            "{tag} ({menu_name}): Still-only {:?} must never flag a diff between {menu_name} Live and memory {}",
                                            lead.name,
                                            mem_secs[0]
                                        );
                                    }
                                }
                            }
                        }

                        // 4. Memories page mode-bank filtering (Desktop & Web `/api/memories`) excludes out-of-mode rows.
                        if let Some(bank_mode) = app.schema.camera.memory_mode(mem_secs[0]).map(str::to_string) {
                            let mem_page_rows = app.memory_page_rows_for_mode("", Some(&bank_mode));
                            for (_, _, linked) in mem_page_rows.iter() {
                                let rm = app.menus_of(&linked[0]);
                                assert!(
                                    rm.is_empty() || rm.iter().any(|x| x == menu_name),
                                    "{tag} Memories ({bank_mode}): out-of-mode row {:?} leaked",
                                    linked[0].name
                                );
                            }
                            if menu_name != "Still" {
                                let web_mem = crate::web::tests::answer(
                                    &mut app,
                                    "memories",
                                    serde_json::json!({ "bank": format!("mode:{bank_mode}"), "only_diff": false }),
                                );
                                let wj: serde_json::Value = serde_json::from_slice(&web_mem.body).unwrap();
                                let wshoot_names: Vec<&str> = wj["groups"]
                                    .as_array()
                                    .unwrap()
                                    .iter()
                                    .filter(|g| g["tab"] == "Shooting")
                                    .flat_map(|g| g["rows"].as_array().unwrap())
                                    .filter_map(|r| r["name"].as_str())
                                    .collect();
                                assert!(
                                    !wshoot_names.iter().any(|n| n.starts_with("JPEG/HEIF Switch")),
                                    "{tag} Web Memories ({bank_mode}): Shooting > JPEG/HEIF Switch leaked"
                                );
                            }
                        }
                    }
                }
            }

            // 5. Across every dual-slot definition, Compare hides inactive Image Quality Settings rows when Show hidden is off.
            app.set_menu("Still");
            if let Some(rm) = app.cached_rec_media_iq() {
                if let (Some(slot1_v), Some(sort_v)) = (
                    rm.values.iter().find_map(|(v, l)| (l == "Slot 1").then_some(*v)),
                    rm.values.iter().find_map(|(v, l)| (l == "Sort Recording").then_some(*v)),
                ) {
                    dual_slot_iq_checked += 1;
                    let still_mi = app.mode_index("Still");
                    let cols = vec![
                        Col::with_mode(Src::A, 0, still_mi),
                        Col::a(1),
                    ];
                    app.apply(vec![Action::Set(0, rm.slot(), slot1_v), Action::Set(1, rm.slot(), slot1_v)]);
                    let slot1_rows = app.compare_rows_in(Some("Still"), &BarKey::Tab("Shooting".into()), "", &cols);
                    let has_sort_slot2 = slot1_rows.iter().any(|r| {
                        r.2[0].row.first().map(String::as_str) == Some("Image Quality Settings")
                            && r.2[0].name.contains("(Slot 2)")
                    });
                    assert!(!has_sort_slot2, "{tag}: (Slot 2) rows must hide when all compared columns use Slot 1");

                    app.apply(vec![Action::Set(0, rm.slot(), sort_v), Action::Set(1, rm.slot(), sort_v)]);
                    let sort_rows = app.compare_rows_in(Some("Still"), &BarKey::Tab("Shooting".into()), "", &cols);
                    let has_one_slot = sort_rows.iter().any(|r| {
                        r.2[0].row.first().map(String::as_str) == Some("Image Quality Settings")
                            && r.2[0].name.contains("(one slot)")
                    });
                    assert!(!has_one_slot, "{tag}: (one slot) rows must hide when all compared columns use Sort Recording");
                }
            }
        }

        assert!(mode_banks_checked >= 20, "expected >= 20 mode-banked memory groups checked, got {mode_banks_checked}");
        assert!(dual_slot_iq_checked >= 10, "expected >= 10 dual-slot definitions checked, got {dual_slot_iq_checked}");

        done(&dir, &user);
    }

    #[test]
    fn dormant_rows_hide_and_dim_inactive_cells_in_compare_and_memories() {
        let (mut app, dir, user) = sample_app("batch1_dormant_dim", None);
        let pp = app.schema.settings.iter().find(|s| s.key == "global:0x0053").cloned().unwrap();
        let pp_st = app.schema.settings.iter().find(|s| s.key == "global:0x0e12").cloned().unwrap();
        let pp_mv = pp.copies.iter().filter_map(|k| app.schema.settings.iter().find(|s| &s.key == k && s.copy_for.iter().any(|m| m == "Movie"))).next().cloned();
        let ff = app.schema.settings.iter().find(|s| s.key == "global:0x0200").cloned().unwrap();
        let mut a = app.doc.as_ref().unwrap().original.clone();
        for s in std::iter::once(&pp).chain(std::iter::once(&pp_st)).chain(pp_mv.as_ref()) {
            a.sections[0].get_mut(s.id).unwrap().put(s.index, 0).unwrap();
            a.sections[1].get_mut(s.id).unwrap().put(s.index, 0).unwrap();
        }
        // XAVC S 4K (7) so XAVC HS 8K row (global:0x0202) is dormant.
        a.sections[0].get_mut(ff.id).unwrap().put(ff.index, 7).unwrap();
        a.sections[1].get_mut(ff.id).unwrap().put(ff.index, 7).unwrap();
        let b = a.clone();
        {
            let d = app.doc.as_mut().unwrap();
            d.original = a.clone();
            d.edited = a.clone();
            d.baseline = a;
        }
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        app.prefs.expert = false;
        app.prefs.expert_hidden_settings = false;
        app.sync_expert_state();

        let cols = [Col::a(0), Col::b(0)];
        let rows_off = app.compare_rows_in(Some("Movie"), &BarKey::All, "", &cols);
        assert!(!rows_off.iter().any(|r| r.2.iter().any(|s| matches!(s.key.as_str(), "global:0x04e9[0]" | "global:0x0515[0]" | "global:0x04e9[1]" | "global:0x0515[1]"))), "PP1/PP2 hidden when Off");
        assert!(!rows_off.iter().any(|r| r.2.iter().any(|s| s.key == "global:0x0202")), "XAVC HS 8K row hidden on XAVC S 4K");
        let wmem = crate::web::tests::answer(&mut app, "memories", serde_json::json!({ "bank": "mode:Movie", "only_diff": false }));
        let wmj: serde_json::Value = serde_json::from_slice(&wmem.body).unwrap();
        let wm_keys: Vec<&str> = wmj["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap()).filter_map(|r| r["key"].as_str()).collect();
        assert!(!wm_keys.iter().any(|k| matches!(*k, "global:0x04e9[0]" | "global:0x0515[0]" | "global:0x04e9[1]" | "global:0x0515[1]")), "Memories hides dormant PP sub-rows");

        // Show hidden ON restores dormant PP and codec rows.
        app.prefs.expert = true;
        app.prefs.expert_hidden_settings = true;
        app.sync_expert_state();
        let rows_on = app.compare_rows_in(Some("Movie"), &BarKey::All, "", &cols);
        assert!(rows_on.iter().any(|r| r.2.iter().any(|s| matches!(s.key.as_str(), "global:0x04e9[0]" | "global:0x0515[0]"))), "PP1 visible with Show hidden");
        assert!(rows_on.iter().any(|r| r.2.iter().any(|s| s.key == "global:0x0202")), "XAVC HS 8K visible with Show hidden");

        // Mixed PP1 (A) vs Off (B) shows PP1 with B cell dimmed and explained, while PP2 stays hidden.
        app.prefs.expert = false;
        app.prefs.expert_hidden_settings = false;
        app.sync_expert_state();
        app.doc.as_mut().unwrap().edited.sections[0].get_mut(pp.id).unwrap().put(pp.index, 1).unwrap();
        if let Some(ref mv) = pp_mv {
            app.doc.as_mut().unwrap().edited.sections[0].get_mut(mv.id).unwrap().put(mv.index, 1).unwrap();
        }
        app.schema_gen += 1;
        let cmp = crate::web::tests::answer(&mut app, "compare", serde_json::json!({ "cols": [["a", 0], ["b", 0]], "menu": "Movie", "diff_filter": "all" }));
        let cj: serde_json::Value = serde_json::from_slice(&cmp.body).unwrap();
        let crows = cj["rows"].as_array().unwrap();
        let pp1 = crows.iter().find(|r| matches!(r["key"].as_str(), Some("global:0x04e9[0]" | "global:0x0515[0]"))).expect("PP1 shown when active in A");
        assert_eq!(pp1["cells"][1]["inactive"], serde_json::json!(true), "{pp1}");
        assert!(pp1["cells"][1]["inactive_why"].as_str().is_some_and(|w| !w.is_empty()), "{pp1}");
        assert!(!crows.iter().any(|r| matches!(r["key"].as_str(), Some("global:0x04e9[1]" | "global:0x0515[1]"))), "PP2 stays hidden");

        // Single-slot IQ check on ILCE-6700: RAW File Type hides when File Format = JPEG.
        app.open_sample_by_camera_now("ILCE-6700", "2.00");
        app.prefs.expert = false;
        app.prefs.expert_hidden_settings = false;
        app.sync_expert_state();
        let ff67 = app.schema.settings.iter().find(|s| s.key == "global:0x01d8").cloned().unwrap();
        let mut c67 = app.doc.as_ref().unwrap().original.clone();
        c67.sections[0].get_mut(ff67.id).unwrap().put(ff67.index, 3).unwrap(); // JPEG
        {
            let d = app.doc.as_mut().unwrap();
            d.original = c67.clone();
            d.edited = c67.clone();
            d.baseline = c67.clone();
        }
        app.schema_gen += 1;
        let sq_cols = [Col::a(0)];
        let jpeg_rows = app.compare_rows_in(Some("Still"), &BarKey::All, "", &sq_cols);
        assert!(!jpeg_rows.iter().any(|r| r.2.iter().any(|s| s.key == "global:0x01da")), "RAW File Type hidden when File Format = JPEG");
        c67.sections[0].get_mut(ff67.id).unwrap().put(ff67.index, 0).unwrap(); // RAW
        {
            let d = app.doc.as_mut().unwrap();
            d.original = c67.clone();
            d.edited = c67.clone();
            d.baseline = c67;
        }
        app.schema_gen += 1;
        let raw_rows = app.compare_rows_in(Some("Still"), &BarKey::All, "", &sq_cols);
        assert!(raw_rows.iter().any(|r| r.2.iter().any(|s| s.key == "global:0x01da")), "RAW File Type shown when File Format = RAW");

        done(&dir, &user);
    }

    #[test]
    fn unregistered_empty_slots_and_write_precheck() {
        let (mut app, dir, user) = sample_app("batch1_empty_precheck", None);
        // Factory sample has all 12 slots Empty.
        let mem = crate::web::tests::answer(&mut app, "memories", serde_json::json!({ "bank": "dial", "only_diff": false }));
        let mj: serde_json::Value = serde_json::from_slice(&mem.body).unwrap();
        assert_eq!(mj["summary"][0]["empty"], serde_json::json!(true));
        assert_eq!(mj["summary"][0]["diff_count"], serde_json::json!(0));

        let rec = crate::web::tests::answer(&mut app, "recall", serde_json::json!({ "memory": 1 }));
        assert_eq!(rec.status, 409);
        assert!(String::from_utf8_lossy(&rec.body).contains("Not set up on the camera yet"));

        let reg = crate::web::tests::answer(&mut app, "register", serde_json::json!({ "memory": 1 }));
        assert_eq!(reg.status, 200);
        let rj: serde_json::Value = serde_json::from_slice(&reg.body).unwrap();
        assert!(rj["message"].as_str().is_some_and(|m| m.contains("Camera Set. Memory")) || app.status.contains("Camera Set. Memory"), "{rj} / {}", app.status);

        // Write pre-check detects edited slots still marked Empty on the connected camera.
        let (mut app2, dir2, user2) = sample_app("batch1_empty_bw", None);
        let cam_empty = app2.doc.as_ref().unwrap().original.clone();
        let mut cam_reg = cam_empty.clone();
        crate::test_support::mark_memory_registered(&app2, &mut cam_reg, 1);
        app2.link_ui.before_write = Some(crate::job::BeforeWrite {
            came: std::time::Instant::now(),
            path: dir2.join("cam.DAT"),
            cam: cam_empty,
            target: app2.current_write_target(),
        });
        assert!(app2.unregistered_edited_slots_on_camera(Src::A).is_empty(), "no edited slot yet");
        let s = app2.schema.settings.iter().find(|s| s.in_sets && s.area == "global" && s.scalar && s.values.len() >= 2 && s.text.is_none() && s.range.is_none() && !app2.locked(s, 1)).cloned().unwrap();
        let v = app2.col_value(Col::a(1), &s).unwrap();
        let nv = s.values.iter().map(|(x, _)| *x).find(|x| *x != v).unwrap();
        app2.doc.as_mut().unwrap().edited.sections[1].get_mut(s.id).unwrap().put(s.index, nv).unwrap();
        assert_eq!(app2.unregistered_edited_slots_on_camera(Src::A), vec![(1, app2.schema.camera.target_name(1))]);
        app2.link_ui.before_write.as_mut().unwrap().cam = cam_reg;
        assert!(app2.unregistered_edited_slots_on_camera(Src::A).is_empty(), "clears once slot is registered on camera");

        done(&dir, &user);
        done(&dir2, &user2);
    }

    #[test]
    fn mode_pinned_three_way_compare_and_merge() {
        let (mut app, dir, user) = sample_app("batch1_mode_3way", None);
        let base_c = app.doc.as_ref().unwrap().original.clone();
        // SAMPLE_BYTES is saved in Stills, so keep ISO (global:0x0334) and ISO (stills) (global:0x0df2) in step in B.
        let iso = app.schema.settings.iter().find(|s| s.key == "global:0x0334").cloned().unwrap();
        let iso_st = app.schema.settings.iter().find(|s| s.key == "global:0x0df2").cloned().unwrap();
        let old_v = base_c.sections[0].get(iso.id).unwrap().get(iso.index).unwrap();
        let new_v = iso.values.iter().map(|(v, _)| *v).find(|v| *v != old_v).unwrap();
        let mut b_c = base_c.clone();
        b_c.sections[0].get_mut(iso.id).unwrap().put(iso.index, new_v).unwrap();
        b_c.sections[0].get_mut(iso_st.id).unwrap().put(iso_st.index, new_v).unwrap();
        app.base = Some((PathBuf::from("base.DAT"), base_c));
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b_c));
        let still_mi = app.mode_index("Still").expect("Still menu");
        let cols = vec![
            Col::with_mode(Src::Base, 0, Some(still_mi)),
            Col::with_mode(Src::A, 0, Some(still_mi)),
            Col::with_mode(Src::B, 0, Some(still_mi)),
        ];
        app.cols = cols.clone();
        assert_eq!(app.three_cols(), Some((cols[0], cols[1], cols[2])));
        assert_eq!(app.three_way((cols[0], cols[1], cols[2]), &iso), Three::BOnly);

        let cmp = crate::web::tests::answer(
            &mut app,
            "compare",
            serde_json::json!({ "cols": [["base", 0, "Still"], ["a", 0, "Still"], ["b", 0, "Still"]], "menu": "Still", "diff_filter": "all" }),
        );
        assert_eq!(cmp.status, 200);
        let cj: serde_json::Value = serde_json::from_slice(&cmp.body).unwrap();
        assert!(cj["three"]["b"].as_u64().unwrap() >= 1, "{cj}");

        let mrg = crate::web::tests::answer(
            &mut app,
            "merge",
            serde_json::json!({ "base": ["base", 0, "Still"], "a": ["a", 0, "Still"], "b": ["b", 0, "Still"], "kind": "b_into_a", "menu": "Still" }),
        );
        assert_eq!(mrg.status, 200, "{}", String::from_utf8_lossy(&mrg.body));
        assert_eq!(app.col_value(Col::a(0), &iso), Some(new_v));
        assert_eq!(app.col_value(Col::a(0), &iso_st), Some(new_v));

        done(&dir, &user);
    }

    #[test]
    fn copy_all_across_menus_and_whole_mymenu_respects_per_body() {
        let (mut app, dir, user) = sample_app("batch1_copy_all_menus", None);
        let orig = app.doc.as_ref().unwrap().original.clone();
        let mut b = orig.clone();

        let iso_live = app.schema.settings.iter().find(|s| s.key == "global:0x0334").cloned().unwrap();
        let iso_st = app.schema.settings.iter().find(|s| s.key == "global:0x0df2").cloned().unwrap();
        let iso_mv = app.schema.settings.iter().find(|s| s.key == "global:0x0df4").cloned().unwrap();
        let fn_pre = app.schema.settings.iter().find(|s| s.key == "global:0x0b5b").cloned().unwrap();
        let title = app.schema.settings.iter().find(|s| s.key == "global:0x0b5c").cloned().unwrap();
        let exp_std = app.schema.settings.iter().find(|s| s.key == "global:0x0346").cloned().unwrap();
        let mm_key = copy_tests::place_keys(&app)[0].clone();
        let mm_s = app.schema.settings.iter().find(|s| s.key == mm_key).cloned().unwrap();

        let pick_diff = |s: &Setting, cur: i64| s.values.iter().map(|(v, _)| *v).find(|v| *v != cur).unwrap();
        let st_old = orig.sections[0].get(iso_st.id).unwrap().get(iso_st.index).unwrap();
        let st_new = pick_diff(&iso_st, st_old);
        let mv_old = orig.sections[0].get(iso_mv.id).unwrap().get(iso_mv.index).unwrap();
        let mv_new = pick_diff(&iso_mv, mv_old);
        let exp_old = orig.sections[0].get(exp_std.id).unwrap().get(exp_std.index).unwrap();
        let exp_new = pick_diff(&exp_std, exp_old);
        let mm_empty = app.schema.camera.my_menu.as_ref().unwrap().empty;
        let mm_old = orig.sections[0].get(mm_s.id).unwrap().get(mm_s.index).unwrap();
        let mm_new = mm_s.values.iter().map(|(v, _)| *v).find(|v| *v != mm_old && *v != mm_empty).unwrap();
        let fn_old = orig.sections[0].get(fn_pre.id).unwrap().text().unwrap();
        let title_old = orig.sections[0].get(title.id).unwrap().text().unwrap();

        b.sections[0].get_mut(iso_live.id).unwrap().put(iso_live.index, st_new).unwrap();
        b.sections[0].get_mut(iso_st.id).unwrap().put(iso_st.index, st_new).unwrap();
        b.sections[0].get_mut(iso_mv.id).unwrap().put(iso_mv.index, mv_new).unwrap();
        b.sections[0].get_mut(exp_std.id).unwrap().put(exp_std.index, exp_new).unwrap();
        b.sections[0].get_mut(mm_s.id).unwrap().put(mm_s.index, mm_new).unwrap();
        b.sections[0].get_mut(fn_pre.id).unwrap().set_text("ZZZ").unwrap();
        b.sections[0].get_mut(title.id).unwrap().set_text("BODY_B").unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));

        // Default cross-file Copy ALL skips per-body settings while copying Stills, Movie, and whole My Menu.
        let r = crate::web::tests::answer(
            &mut app,
            "copy_rows",
            serde_json::json!({ "from": ["b", 0], "to": ["a", 0], "menu": "Still", "all": true }),
        );
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        assert_eq!(app.col_value(Col::a(0), &iso_st), Some(st_new), "Stills copy copied");
        assert_eq!(app.col_value(Col::a(0), &iso_mv), Some(mv_new), "Movie copy copied");
        assert_eq!(app.col_value(Col::a(0), &mm_s), Some(mm_new), "My Menu copied");
        assert_eq!(app.col_text(Col::a(0), &fn_pre).as_deref(), Some(fn_old.as_str()), "File Name (prefix) preserved");
        assert_eq!(app.col_text(Col::a(0), &title).as_deref(), Some(title_old.as_str()), "Title Name preserved");
        assert_eq!(app.col_value(Col::a(0), &exp_std), Some(exp_old), "Exposure Std. Adjust preserved");

        // Opt-in include_per_body copies those too.
        let r2 = crate::web::tests::answer(
            &mut app,
            "copy_rows",
            serde_json::json!({ "from": ["b", 0], "to": ["a", 0], "menu": "Still", "all": true, "include_per_body": true }),
        );
        assert_eq!(r2.status, 200);
        assert_eq!(app.col_text(Col::a(0), &fn_pre).as_deref(), Some("ZZZ"));
        assert_eq!(app.col_text(Col::a(0), &title).as_deref(), Some("BODY_B"));
        assert_eq!(app.col_value(Col::a(0), &exp_std), Some(exp_new));

        done(&dir, &user);
    }

    #[test]
    fn cross_mode_memory_only_compare_hides_and_dims_still_only_rows() {
        for (model, fw) in [("ILCE-1M2", "4.00"), ("ILCE-7M5", "2.00")] {
            let tag = format!("{model}_fw{fw}");
            let (mut app, dir, user) = sample_app(&format!("cmp_xmode_{tag}"), None);
            app.open_sample_by_camera_now(model, fw);
            app.recovered.clear();
            let Some(still_sec) = (1..app.n_sections()).find(|&sec| {
                app.col_effective_menu(Col::a(sec)) == Some("Still")
            }) else {
                done(&dir, &user);
                continue;
            };
            let Some(movie_sec) = (1..app.n_sections()).find(|&sec| {
                app.col_effective_menu(Col::a(sec)) == Some("Movie")
            }) else {
                done(&dir, &user);
                continue;
            };
            let mem_cols = vec![Col::a(still_sec), Col::a(movie_sec)];
            assert!(app.any_mode_col(&mem_cols), "{tag}: Still {still_sec} vs Movie {movie_sec} must activate cross-mode compare");

            // Find Still-only Shooting > JPEG/HEIF Switch row.
            let jpeg_switch = app.schema.settings.iter().find(|s| {
                s.name.starts_with("JPEG/HEIF Switch")
                    && {
                        let rm = app.menus_of(s);
                        !rm.is_empty() && rm.iter().any(|x| x == "Still") && !rm.iter().any(|x| x == "Movie")
                    }
            }).cloned();
            let Some(s) = jpeg_switch else {
                panic!("{tag}: expected Still-only JPEG/HEIF Switch row");
            };

            // Show hidden OFF: absent in Movie column, zero false diff, no cross-mode copy allowed.
            app.set_show_hidden_settings(false);
            assert!(app.col_present(&mem_cols, Col::a(still_sec), &s), "{tag}: JPEG/HEIF Switch must be present in Still {still_sec}");
            assert!(!app.col_present(&mem_cols, Col::a(movie_sec), &s), "{tag}: JPEG/HEIF Switch must be absent in Movie {movie_sec}");
            assert!(!app.row_differs(&mem_cols, &s), "{tag}: Still-only JPEG/HEIF Switch must never flag a diff against Movie {movie_sec}");
            assert!(app.copy_row(std::slice::from_ref(&s), Col::a(still_sec), Col::a(movie_sec)).is_empty(), "{tag}: cross-mode copy must be blocked");

            // Show hidden ON: Movie cell explains "Not used in Movie" (dimmed) and still does not diff.
            app.set_show_hidden_settings(true);
            assert_eq!(
                app.cell_inactive_why(&mem_cols, Col::a(movie_sec), &s, None).as_deref(),
                Some("Not used in Movie"),
                "{tag}: Show hidden must explain Not used in Movie"
            );
            assert!(!app.row_differs(&mem_cols, &s), "{tag}: Still-only JPEG/HEIF Switch must still not diff when Show hidden is on");

            // Live promoted to Still · Live (as compare_view.rs and compare.js do when paired with Movie 1).
            let still_mi = app.mode_index("Still");
            let live_movie_cols = vec![Col::with_mode(Src::A, 0, still_mi), Col::a(movie_sec)];
            assert!(app.any_mode_col(&live_movie_cols), "{tag}: Still · Live + Movie {movie_sec} must activate cross-mode compare");
            assert!(!app.row_differs(&live_movie_cols, &s), "{tag}: Still · Live + Movie {movie_sec} must not false-diff Still-only JPEG/HEIF Switch");

            // Web /api/compare reports cross_mode: true for memory-only Still 1 vs Movie 1.
            let resp = crate::web::tests::answer(
                &mut app,
                "compare",
                serde_json::json!({ "cols": [["a", still_sec], ["a", movie_sec]], "menu": "Still" }),
            );
            assert_eq!(resp.status, 200);
            let wj: serde_json::Value = serde_json::from_slice(&resp.body).unwrap();
            assert_eq!(wj["cross_mode"], serde_json::json!(true), "{tag}: /api/compare must emit cross_mode=true for Still {still_sec} vs Movie {movie_sec}");

            done(&dir, &user);
        }
    }
}

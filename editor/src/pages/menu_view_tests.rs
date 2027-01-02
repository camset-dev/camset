use crate::pages::menu_view::{custom_hold_matrix, hold_short_titles};
use crate::*;

/// The camera's menus in the window (the definition's `camera.menus`, stubbed onto the sample's in memory): the
/// selector, the Menu's entries in Edit and in Compare, Compare's rows per menu, the "Editing:" row, the Main page's
/// tiles, the detail panel's name, the jumps and the arrow keys in the Menu; and without menus, the window as before.
#[cfg(test)]
mod menus_window_tests {
    use super::*;
    use crate::test_support::{done, sample_app, strip_menus, stub_menus, stub_menus_and_a_place, texts, SAMPLE_BYTES};
    use egui::accesskit::{Action as Ak, ActionRequest, NodeId, Role, Toggled};

    /// What a screen reader is told of each control and label: its node, role, name (a label's words) and pressed
    /// state.
    type Said = Vec<(NodeId, Role, String, Option<Toggled>)>;

    /// The window run frame by frame, as a screen reader is told it.
    struct Window {
        ctx: egui::Context,
    }

    impl Window {
        fn new() -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            Window { ctx }
        }

        /// One frame with `events`: the texts it draws and what it tells a screen reader.
        fn run(&mut self, app: &mut App, events: Vec<egui::Event>) -> (Vec<String>, Said) {
            let out = self.ctx.run_ui(egui::RawInput { events: crate::test_support::with_test_modifiers(events), ..Default::default() }, |ui| app.run_root_ui(ui));
            let said = out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string(), n.toggled()))).collect())
                .unwrap_or_default();
            (texts(&out.shapes), said)
        }

        /// Two frames, the window settled: the second's.
        fn settle(&mut self, app: &mut App) -> (Vec<String>, Said) {
            let _ = self.run(app, vec![]);
            self.run(app, vec![])
        }

        /// A screen reader's click on the one control of `role` named `name`, then the window settled.
        fn click(&mut self, app: &mut App, said: &Said, role: Role, name: &str) -> (Vec<String>, Said) {
            let hit: Vec<NodeId> = said.iter().filter(|(_, r, l, _)| *r == role && l == name).map(|(id, ..)| *id).collect();
            assert_eq!(hit.len(), 1, "{name}: {said:?}");
            let _ = self.run(app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: hit[0], data: None })]);
            self.settle(app)
        }

        /// An arrow key, plain or with Alt, then a frame more.
        fn key(&mut self, app: &mut App, key: egui::Key, alt: bool) {
            let modifiers = if alt { egui::Modifiers::ALT } else { egui::Modifiers::NONE };
            let _ = self.run(app, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
            let _ = self.run(app, vec![]);
        }
    }

    /// The pressed state of each button named `name`.
    fn buttons(said: &Said, name: &str) -> Vec<Option<Toggled>> {
        said.iter().filter(|(_, r, l, _)| *r == Role::Button && l == name).map(|(.., t)| *t).collect()
    }

    /// Whether `got` holds `want` in that order, other texts between them.
    fn in_order(got: &[String], want: &[String]) -> bool {
        let mut at = 0;
        want.iter().all(|w| match got[at..].iter().position(|g| g == w) {
            Some(p) => {
                at += p + 1;
                true
            }
            None => false,
        })
    }

    /// Setting `s` given another value than file A's live settings hold, in file `c`'s.
    fn other_value(app: &App, c: &mut CamSet, s: &Setting) {
        let cur = app.col_value(Col::a(0), s).unwrap();
        let v = s.values.iter().map(|(v, _)| *v).find(|v| *v != cur).or_else(|| s.range.map(|(lo, hi)| if cur < hi { cur + 1 } else { lo })).unwrap();
        c.sections[0].get_mut(s.id).unwrap().put(s.index, v).unwrap();
    }

    /// A row's names: its entry, group and records' keys.
    fn names(rows: &[Row]) -> Vec<(String, String, Vec<String>)> {
        rows.iter().map(|r| (r.0.clone(), r.1.clone(), r.2.iter().map(|s| s.key.clone()).collect())).collect()
    }

    /// The live record of the shooting mode a file was saved in, and the number it holds for a mode of menu `menu`.
    fn saved_in(app: &App, menu: &str) -> (Setting, i64) {
        let lm = app.schema.camera.live_mode.clone().unwrap();
        let modes = app.menu_named(menu).unwrap().modes.clone();
        let code = lm.modes.iter().find(|(_, m)| modes.contains(m)).map(|(c, _)| c.parse::<i64>().unwrap()).unwrap();
        (app.schema.settings.iter().find(|s| s.key == lm.key).unwrap().clone(), code)
    }

    /// The ISO setting, which the camera keeps a copy of per shooting mode, the menu the sample opens on, another menu
    /// whose rows show its copy, and that copy.
    fn iso_and_its_copy(app: &App) -> (Setting, String, String, Setting) {
        let iso = app.schema.settings.iter().find(|s| s.key == "global:0x0334").unwrap().clone();
        let own = app.menu_shown().unwrap();
        let other = app.menus().iter().map(|m| m.name.clone()).find(|m| *m != own && app.copy_for_menu(&iso, m).is_some()).unwrap();
        let copy = app.copy_for_menu(&iso, &other).unwrap().clone();
        (iso, own, other, copy)
    }

    /// Without menus in the definition the window is as before: no selector, Edit's Menu the same entries with the same
    /// words, Compare's rows the ones it always had (All settings) and no list of tabs, its left bar's entries Edit's
    /// with All settings first, a tab's rows those of All settings Edit lists under it.
    #[test]
    fn without_menus_the_window_is_as_before() {
        let (mut app, dir, user) = sample_app("e2_none", Some(strip_menus));
        assert!(app.menus().is_empty() && app.menu_shown().is_none());
        app.view = View::Tab(app.menu_tabs()[0].clone());
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        app.prefs.groups_rail_mode = Some(RailMode::PinnedOpen);
        let mut w = Window::new();
        let (drawn, _) = w.settle(&mut app);
        let label = app.schema.camera.text.menus_label().to_string();
        assert!(!drawn.contains(&label), "no selector");
        // the Menu's words: Main, My Menu, each tab with how many visible rows it lists (no Edit All settings)
        let mut want = vec![app.schema.camera.text.main_title().to_string(), app.mymenu_entry_words().0];
        want.extend(app.menu_tabs().into_iter().filter(|t| app.side_bar_lists(t)).map(|t| format!("{t}  ({})", app.visible_count(Some(&t)))));
        assert!(in_order(&drawn, &want), "{want:?} in {drawn:?}");
        assert!(!drawn.iter().any(|t| t.starts_with(&format!("{ALL_SETTINGS}  ("))), "Edit sidebar omits All settings: {drawn:?}");
        let edit = app.bar_keys(false, 0, None, "", false);
        assert!(!edit.contains(&BarKey::All));
        // Compare: file B with one value changed, two columns
        let rows = app.build_matrix_rows("", None, false);
        let changed = rows.iter().map(|r| r.2[0].clone()).find(|s| s.scalar && s.values.len() >= 2 && app.col_value(Col::a(0), s).is_some()).unwrap();
        let mut b = app.doc.as_ref().unwrap().original.clone();
        other_value(&app, &mut b, &changed);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
        let (drawn, said) = w.settle(&mut app);
        assert!(!drawn.contains(&label), "no selector");
        assert!(!said.iter().any(|(_, r, l, _)| *r == Role::ComboBox || l == "Tab compared"), "no list of tabs: the Menu picks");
        // All settings: the rows Compare always had, and the records a Main tile shows that those leave out (`tile_records`),
        // each a row beside its group: with no memory among these columns (A's and B's live settings) those the live
        // settings hold; a memory's own (a fraction's Expert-only parts too) wait for a memory column
        let every: Vec<Setting> = app.tile_records("");
        assert!(!every.is_empty());
        let tiles: Vec<String> = every.iter().filter(|s| s.area != "set").map(|s| s.key.clone()).collect();
        let shown = names(&app.matrix_rows());
        assert_eq!(shown.iter().filter(|r| !tiles.contains(&r.2[0])).cloned().collect::<Vec<_>>(), names(&rows), "All settings: the rows Compare always had");
        assert_eq!(shown.iter().filter(|r| tiles.contains(&r.2[0])).count(), tiles.len(), "and each tile record the live settings hold once");
        assert!(every.iter().filter(|s| s.area == "set").all(|s| !shown.iter().any(|r| r.2[0] == s.key)), "a memory's own records wait for a memory column");
        assert_eq!(names(&app.matrix_rows_for("", None)), names(&rows), "the Memories page's and a recall's rows without them");
        // and those are the definition's live settings outside Expert mode, and My Menu's places as its page shows them
        // (Compare's left bar is Edit's for every definition: All holds My Menu's places too), each record in one row
        let mut records: Vec<String> = rows.iter().flat_map(|r| r.2.iter().map(|s| s.key.clone())).collect();
        let n = records.len();
        records.sort();
        records.dedup();
        let mut want: Vec<String> = app.schema.settings.iter().filter(|s| s.area == "global" && ((!App::expert_only(s) && !s.not_on_camera()) || app.is_mymenu_place(s))).map(|s| s.key.clone()).collect();
        want.sort();
        assert_eq!((n, &records), (want.len(), &want), "every live setting once");
        assert_eq!(app.cmp_mem.mm_rows.len(), rows.len() + tiles.len());
        let cols = app.cols.clone();
        let entries = app.compare_bar(None, "", &|s| app.row_differs(&cols, s));
        let cmp_keys = app.bar_keys(true, 0, None, "", false);
        assert_eq!(entries.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), cmp_keys, "Compare keeps All settings last");
        assert_eq!(cmp_keys[..cmp_keys.len() - 1], edit[..], "Compare matches Edit's entries plus All settings");
        assert!(drawn.contains(&format!("{ALL_SETTINGS}  ({})", rows.len() + tiles.len())), "{drawn:?}");
        assert!(entries.last().unwrap().badge >= 1, "the row that differs");
        // a tab's rows: those of All settings Edit lists under it, under its name; each of them under one entry only
        let all: Vec<String> = app.matrix_rows().iter().map(|r| r.2[0].key.clone()).collect();
        let mut seen = std::collections::HashSet::new();
        for k in &edit {
            let BarKey::Tab(t) = k else { continue };
            let mut got: Vec<String> = Vec::new();
            for r in app.compare_rows(None, k, "").iter() {
                assert!(r.0 == *t && all.contains(&r.2[0].key) && seen.insert(r.2[0].key.clone()), "{t}: {}", r.2[0].name);
                got.extend(r.2.iter().map(|s| s.key.clone()));
            }
            // the records of the rows Edit's own page lists under that tab (`tab_groups`), not Compare's code, and the
            // records a Main tile shows that it shows (`tile_records`), but a memory's own, which wait for a memory column
            // (these columns are A's and B's live settings)
            let mut want: Vec<String> = app.tab_groups(t).into_iter().flat_map(|(_, _, rows)| rows.into_iter().flatten().map(|s| s.key)).collect();
            want.extend(app.tile_records("").into_iter().filter(|s| app.entry_of(s) == *t && s.area != "set").map(|s| s.key));
            got.sort();
            want.sort();
            want.dedup();
            assert_eq!(got, want, "{t}: the records Edit lists under it");
        }
        done(&dir, &user);
    }

    fn two_menus(v: &mut serde_json::Value) {
        stub_menus(v);
        v["camera"]["menus"] = serde_json::json!([{ "name": "Photo", "modes": ["Stills"] }, { "name": "Video", "modes": ["Movie", "S&Q", "Time-lapse"] }]);
        v["camera"]["text"]["menus_label"] = serde_json::json!("Shooting mode:");
    }

    fn four_menus(v: &mut serde_json::Value) {
        stub_menus(v);
        v["camera"]["menus"] = serde_json::json!([
            { "name": "Still", "modes": ["Stills"] }, { "name": "Movie", "modes": ["Movie"] },
            { "name": "S&Q", "modes": ["S&Q"] }, { "name": "Interval", "modes": ["Time-lapse"] },
        ]);
    }

    /// Two menus and four draw two and four buttons, in the definition's order and labelled from it, after the
    /// definition's words (or the editor's own), in Edit and in Compare; each a button named by its label and telling
    /// a screen reader whether it is pressed, the menu shown alone pressed.
    #[test]
    fn two_and_four_menus_draw_a_button_each() {
        // (the test's tag, the menus stubbed on, their names, the words before their buttons)
        type Case<'a> = (&'a str, fn(&mut serde_json::Value), &'a [&'a str], &'a str);
        let cases: [Case; 2] = [
            ("e2_two", two_menus, &["Photo", "Video"], "Shooting mode:"),
            ("e2_four", four_menus, &["Still", "Movie", "S&Q", "Interval"], "Camera menu:"),
        ];
        for (tag, stub, want, label) in cases {
            let (mut app, dir, user) = sample_app(tag, Some(stub));
            assert_eq!(app.menus().iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), want);
            app.view = View::Tab(app.menu_tabs()[0].clone());
            let mut w = Window::new();
            for mode in [Mode::Edit, Mode::Compare] {
                app.mode = mode;
                let (drawn, said) = w.settle(&mut app);
                let section = if mode == Mode::Edit { "Edit" } else { "Compare" };
                assert!(said.iter().any(|(_, r, l, _)| *r == Role::Label && l == label), "{section}: the words before the buttons: {said:?}");
                let shown = app.menu_shown().unwrap();
                for n in want {
                    let pressed = if *n == shown { Toggled::True } else { Toggled::False };
                    assert_eq!(buttons(&said, n), vec![Some(pressed)], "{section}: {n}: {said:?}");
                }
                let order: Vec<String> = std::iter::once(label).chain(want.iter().copied()).map(str::to_string).collect();
                assert!(in_order(&drawn, &order), "{section}: {order:?} in {drawn:?}");
            }
            done(&dir, &user);
        }
    }

    /// The selector opens on the menu of the mode the file was saved in, whose button says so on hover; a click shows
    /// another menu, in Edit and in Compare, and changes no byte of the file; a file saved in another mode opens on
    /// that mode's menu.
    #[test]
    fn the_menu_opens_on_the_files_mode_and_a_click_changes_no_byte() {
        let (mut app, dir, user) = sample_app("e2_open", Some(stub_menus));
        let mode = app.set_mode(0).expect("the sample says the mode it was saved in");
        let own = app.menus().iter().find(|m| m.modes.contains(&mode)).unwrap().name.clone();
        let other = app.menus().iter().map(|m| m.name.clone()).find(|m| *m != own).unwrap();
        assert_eq!(app.menu_shown().as_deref(), Some(own.as_str()));
        assert!(app.menu_hover(&own).contains(&format!("This file was saved in {mode} mode.")), "{}", app.menu_hover(&own));
        assert!(!app.menu_hover(&other).contains("This file was saved in"));
        let before = app.doc.as_ref().unwrap().edited.to_bytes();
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, &own), vec![Some(Toggled::True)]);
        let (_, said) = w.click(&mut app, &said, Role::Button, &other);
        assert_eq!(app.menu_shown().as_deref(), Some(other.as_str()));
        assert_eq!((buttons(&said, &other), buttons(&said, &own)), (vec![Some(Toggled::True)], vec![Some(Toggled::False)]));
        // the same in Compare, one choice for both
        app.mode = Mode::Compare;
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, &other), vec![Some(Toggled::True)], "Compare follows the menu chosen");
        let _ = w.click(&mut app, &said, Role::Button, &own);
        assert_eq!(app.menu_shown().as_deref(), Some(own.as_str()));
        let doc = app.doc.as_ref().unwrap();
        assert!(doc.edited.to_bytes() == before && doc.changes().is_empty() && app.undo.is_empty(), "a menu picked changes no byte of the file");
        // a file saved in the other menu's mode opens on that menu
        let (rec, code) = saved_in(&app, &other);
        let mut c = test_parse(SAMPLE_BYTES).unwrap();
        c.sections[0].get_mut(rec.id).unwrap().put(rec.index, code).unwrap();
        let f = dir.join("CAMSET02.DAT");
        std::fs::write(&f, c.to_bytes()).unwrap();
        app.mode = Mode::Edit;
        app.open(f);
        let (_, said) = w.settle(&mut app);
        assert_eq!(app.menu_shown().as_deref(), Some(other.as_str()));
        assert_eq!(buttons(&said, &other), vec![Some(Toggled::True)]);
        done(&dir, &user);
    }

    /// Compare's left bar is Edit's: All settings, then Edit's entries in the menu shown, each with how many rows it
    /// lists and, as its badge, how many of them differ; the menu's button counts its differences too. A click on an
    /// entry shows its rows alone, in the camera's layout of that menu; each menu lists the rows its own layout has.
    #[test]
    fn compare_has_edits_entries_with_the_rows_that_differ() {
        let (mut app, dir, user) = sample_app("e2_cmp", Some(stub_menus_and_a_place));
        let menu = app.menu_shown().unwrap();
        let edit = app.bar_keys(false, 0, Some(&menu), "", false);
        let tab = edit.iter().find(|k| matches!(k, BarKey::Tab(_))).unwrap().clone();
        // file B: one value changed, of a row of the first tab Compare lists in this menu
        let first = app.compare_rows(Some(&menu), &tab, "").iter().map(|r| r.2[0].clone()).find(|s| s.scalar && s.values.len() >= 2 && app.col_value(Col::a(0), s).is_some()).unwrap();
        let mut b = app.doc.as_ref().unwrap().original.clone();
        other_value(&app, &mut b, &first);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        let mut w = Window::new();
        let (drawn, said) = w.settle(&mut app);
        let cols = app.cols.clone();
        let label = {
            let differs = |s: &Setting| app.row_differs(&cols, s);
            let entries = app.compare_bar(Some(&menu), "", &differs);
            let cmp_keys = app.bar_keys(true, 0, Some(&menu), "", false);
            assert_eq!(entries.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), cmp_keys, "Compare keeps All settings last");
            assert_eq!(cmp_keys[..cmp_keys.len() - 1], edit[..]);
            for e in &entries {
                let rows = app.compare_rows(Some(&menu), &e.key, "");
                assert_eq!((e.count, e.badge), (Some(rows.len()), rows.iter().filter(|r| differs(&r.2[0])).count()), "{}", e.label);
                assert!(drawn.contains(&format!("{}  ({})", e.label, rows.len())), "{} drawn: {drawn:?}", e.label);
            }
            let badge = |k: &BarKey| entries.iter().find(|e| e.key == *k).unwrap().badge;
            assert!(badge(&BarKey::All) >= 1 && badge(&tab) >= 1, "the row that differs counts on All settings and on its tab");
            let at = app.menus().iter().position(|m| m.name == menu).unwrap();
            assert!(app.menu_differences("", &differs)[at] >= 1, "and on its menu's button");
            entries.iter().find(|e| e.key == tab).map(|e| format!("{}  ({})", e.label, e.count.unwrap())).unwrap()
        };
        // a click on the tab: its rows alone, as the camera's layout of this menu has them
        let _ = w.click(&mut app, &said, Role::Button, &label);
        assert_eq!(app.compare_key(), tab);
        let BarKey::Tab(t) = &tab else { unreachable!() };
        let rows = app.compare_rows(Some(&menu), &tab, "");
        assert_eq!(names(&app.matrix_rows()), names(&rows));
        assert!(rows.iter().all(|r| r.0 == *t) && app.cmp_mem.mm_rows.len() == rows.len());
        // each menu its own rows: a row of Movie mode's menus only, placed in S&Q's otherwise than in Movie's
        let lists = |m: &str| app.compare_rows(Some(m), &BarKey::All, "").iter().any(|r| r.2.iter().any(|s| s.key == "global:0x02e9"));
        let modes_menus: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
        assert_eq!(modes_menus.iter().map(|m| lists(m)).collect::<Vec<_>>(), [false, true, true], "{modes_menus:?}");
        // an entry the menu shown no longer lists gives way to All settings
        app.cmp_mem.compare_entry = BarKey::Tab("A tab of no menu".into());
        let _ = w.settle(&mut app);
        assert_eq!(app.compare_key(), BarKey::All);
        done(&dir, &user);
    }

    /// Two files saved in different modes compare by the mode the open file was saved in:
    /// a row of a setting the camera keeps a copy of per mode is read, in both columns and in every
    /// menu, from the copy of file A's saved mode - never from the menu shown's own mode's, and never from file B's.
    #[test]
    fn files_saved_in_different_modes_compare_like_for_like() {
        let (mut app, dir, user) = sample_app("e2_like", Some(stub_menus));
        let (iso, own, other, copy) = iso_and_its_copy(&app);
        // file B saved in the other menu's mode, its ISO other than file A's, its copy for that menu as file A's
        let (rec, code) = saved_in(&app, &other);
        let mut b = app.doc.as_ref().unwrap().original.clone();
        b.sections[0].get_mut(rec.id).unwrap().put(rec.index, code).unwrap();
        other_value(&app, &mut b, &iso);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b.clone()));
        let cols = vec![Col::a(0), Col::b(0)];
        // the copy of the mode file A was saved in (Stills, whose menu it opens on is `own`)
        let saved_copy = app.copy_for_menu(&iso, &own).cloned().unwrap();
        let row_of = |app: &App, m: &str| -> Row {
            let bound = app.compare_record(&iso, m).map_or_else(|| iso.key.clone(), |x| x.key);
            app.compare_rows(Some(m), &BarKey::All, "").iter().find(|r| r.2[0].key == bound).cloned().unwrap()
        };
        // in each menu both columns read that menu's active mode copy: the files agree there, however they were saved
        for (m, want) in [(&own, &saved_copy), (&other, &copy)] {
            let r = row_of(&app, m);
            assert_eq!(r.2[0].key, want.key, "{m}: both columns read the menu's active mode copy");
            assert!(!app.row_differs(&cols, &r.2[0]), "{m}: the columns agree on {}", r.2[0].name);
        }
        // neither the setting itself nor the other menu's mode's copy is a row there: file B's live record, other
        // than file A's, is not what the columns read
        assert!(!app.compare_rows(Some(&other), &BarKey::All, "").iter().any(|r| r.2[0].key == iso.key || r.2[0].key == saved_copy.key), "the setting itself and the other mode's copy are no rows there");
        // the copy the columns read changed in file B: they differ now, in each menu
        other_value(&app, &mut b, &saved_copy);
        other_value(&app, &mut b, &copy);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        for m in [&own, &other] {
            assert!(app.row_differs(&cols, &row_of(&app, m).2[0]), "{m}: the columns differ on it now");
        }
        // the window draws that menu's rows so: the copy's row, in both columns
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, cols, true);
        app.set_menu(&other);
        let mut w = Window::new();
        let _ = w.settle(&mut app);
        assert!(app.matrix_rows().iter().any(|r| r.2[0].key == copy.key));
        done(&dir, &user);
    }

    /// The "Editing:" row offers the live settings and the memory sets of the menu shown, outside Expert mode: Movie's
    /// memories in the Movie menu, not the dial's; the set edited stays offered in another menu; Expert mode and a
    /// definition without menus as before.
    #[test]
    fn the_menus_memory_sets_are_offered_outside_expert() {
        let (mut app, dir, user) = sample_app("e2_sets", Some(stub_menus));
        assert!(!app.prefs.expert);
        let movie: Vec<usize> = (1..app.n_sections()).filter(|&s| app.schema.camera.memory_mode(s) == Some("Movie")).collect();
        assert!(!movie.is_empty());
        app.set_menu("Movie");
        assert_eq!(app.editing_sets(), [vec![0], movie.clone()].concat());
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        for &s in &movie {
            assert_eq!(buttons(&said, &app.schema.camera.target_name(s)).len(), 1, "{}: {said:?}", app.schema.camera.target_name(s));
        }
        for s in app.dial_sets() {
            assert!(buttons(&said, &app.schema.camera.target_name(s)).is_empty(), "not in the Movie menu: {}", app.schema.camera.target_name(s));
        }
        let name = app.schema.camera.target_name(movie[0]);
        let _ = w.click(&mut app, &said, Role::Button, &name);
        assert_eq!((app.target, app.menu_shown().as_deref()), (movie[0], Some("Movie")));
        // another menu while a Movie memory is edited: its sets, and the one edited
        app.set_menu("Still");
        let offered = app.editing_sets();
        assert!(offered.contains(&movie[0]) && app.menu_sets(Some("Still")).iter().all(|s| offered.contains(s)), "{offered:?}");
        // Expert mode: the live settings and the dial's memories as buttons, the others in their list, as before
        app.prefs.expert = true;
        assert_eq!(app.editing_sets(), [vec![0], app.dial_sets()].concat());
        done(&dir, &user);
        let (app, dir, user) = sample_app("e2_sets_none", None);
        assert_eq!(app.editing_sets(), [vec![0], app.dial_sets()].concat(), "without menus as before");
        done(&dir, &user);
    }

    /// The Main page shows the tiles of the menu shown, where the definition ties a tile set to it, without its own
    /// buttons to pick a set; without menus, its buttons as before.
    #[test]
    fn main_shows_the_tiles_of_the_menu_shown() {
        let (mut app, dir, user) = sample_app("e2_main", Some(stub_menus));
        let sets = app.schema.camera.main_tiles.clone().unwrap().0;
        app.view = View::Main;
        let mut w = Window::new();
        for m in app.menus().to_vec() {
            app.set_menu(&m.name);
            let tied = app.menu_tile_sets(&m.name);
            let at = sets.iter().position(|s| Some(&s.name) == m.main_tiles.as_ref()).unwrap();
            assert_eq!(app.main_tile_set(), (at, tied.len() > 1));
            let (_, said) = w.settle(&mut app);
            assert!(buttons(&said, &sets[0].name).is_empty(), "{}: no buttons of the Main page's own: {said:?}", m.name);
            if tied.len() > 1 {
                for &idx in &tied {
                    assert!(!buttons(&said, &sets[idx].name).is_empty(), "{}: tied tile set {} has a button", m.name, sets[idx].name);
                }
            }
            // a tile only this set has
            let only = sets[at].tiles.iter().map(|t| t.caption.clone()).find(|c| sets.iter().enumerate().all(|(i, s)| i == at || s.tiles.iter().all(|t| t.caption != *c)));
            if let Some(c) = only {
                assert!(said.iter().any(|(_, r, l, _)| *r == Role::Button && l.starts_with(&format!("{c}: "))), "{}: {c}: {said:?}", m.name);
            }
        }
        done(&dir, &user);
        let (mut app, dir, user) = sample_app("e2_main_none", Some(strip_menus));
        app.view = View::Main;
        assert_eq!(app.main_tile_set(), (0, true));
        let (_, said) = Window::new().settle(&mut app);
        assert_eq!(buttons(&said, &sets[0].name).len(), 1, "without menus, the Main page's own buttons");
        done(&dir, &user);
    }

    /// Where a menu titles a row as the camera draws it, the detail panel names the setting in full.
    #[test]
    fn the_detail_panel_names_the_setting_in_full() {
        let (mut app, dir, user) = sample_app("e2_detail", Some(stub_menus));
        let (_, _, other, copy) = iso_and_its_copy(&app);
        app.set_menu(&other);
        // the record that menu's ISO row shows (a jump to the setting itself opens the file's mode's menu)
        app.go_to(&copy);
        assert_eq!(app.menu_shown(), Some(other));
        let title = app.item.clone().unwrap();
        assert!(title != copy.name, "the row titled as the camera draws it: {title}");
        let (drawn, _) = Window::new().settle(&mut app);
        assert!(drawn.contains(&title) && drawn.contains(&copy.name), "{title} and {} in {drawn:?}", copy.name);
        done(&dir, &user);
    }

    /// Compare's Open in Edit opens the setting in the menu Compare shows, and ← Back to Compare comes back to its row;
    /// a search's result opens the menu that shows it.
    #[test]
    fn jumps_open_the_menu_that_shows_the_setting() {
        let (mut app, dir, user) = sample_app("e2_jumps", Some(stub_menus));
        let (iso, _, other, copy) = iso_and_its_copy(&app);
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::a(1)], false);
        app.set_menu(&other);
        // when the file's saved mode is known, Compare binds the active viewed menu's own copy (matching Edit)
        let row = app.compare_rows(Some(&other), &BarKey::All, "").iter()
            .find(|r| r.2.iter().any(|s| s.key == iso.key || s.copy_of.as_deref() == Some(iso.key.as_str())))
            .cloned().unwrap();
        let bound = row.2[0].clone();
        assert_eq!(bound.key, copy.key, "the active menu's own copy");
        app.open_in_edit_from_compare(&bound, 0);
        assert!(app.mode == Mode::Edit);
        assert_eq!((app.menu_shown().as_deref(), app.item_key.as_deref()), (Some(other.as_str()), Some(copy.key.as_str())));
        assert_eq!(app.cmp_mem.from_compare.as_ref().map(|f| f.row.clone()), Some((row.0.clone(), bound.key.clone())));
        let mut w = Window::new();
        let _ = w.settle(&mut app);
        assert!(app.cmp_mem.from_compare.is_some(), "Edit shows the setting it was given");
        app.back_to_compare();
        let _ = w.settle(&mut app);
        let at = app.compare_rows(Some(&other), &BarKey::All, "").iter().position(|r| r.2[0].key == bound.key);
        assert!(app.mode == Mode::Compare && app.cmp_mem.diff_cursor == at, "back on its row");
        // the search: a setting only Movie mode's menus list, from Still's, opens the menu of the file's mode or the
        // first that lists it
        app.mode = Mode::Edit;
        app.set_menu("Still");
        let tc = app.schema.settings.iter().filter(|s| s.group == "TC/UB" && s.placed() && s.area == "global" && !s.expert)
            .find(|s| app.search_hits_in(0, Some("Still"), &s.name, None).iter().filter(|(h, _)| h.name == s.name).count() == 1).unwrap().clone();
        let to = app.search_hits_in(0, Some("Still"), &tc.name, None).into_iter().find(|(h, _)| h.key == tc.key).and_then(|(_, m)| m).unwrap();
        assert_ne!(to, "Still");
        (app.search, app.view) = (tc.name.clone(), View::Search);
        let (_, said) = w.settle(&mut app);
        // egui exposes hyperlinks with Role::Link to screen readers
        let _ = w.click(&mut app, &said, Role::Link, &tc.name);
        assert_eq!(app.menu_shown(), Some(to));
        assert!(!app.search.is_empty() && matches!(app.view, View::Tab(_)));
        done(&dir, &user);
    }

    /// The search page ("Search (c)"): the hits grouped by their places - each place's words drawn once as its
    /// group's heading, its rows under it, no Where column of repeated words - and the scope switch of two state
    /// labels, "All tabs" (the default) and "This tab", which restricts the hits to the entry the window showed
    /// before the search (the tab the search overlays); a page that is no tab leaves the scope without its entry,
    /// and the search falls back to every tab.
    #[test]
    fn the_search_groups_its_hits_and_scopes_to_the_tab_shown() {
        let (mut app, dir, user) = sample_app("e2_search_groups", Some(stub_menus));
        let mut w = Window::new();
        // the entry shown while the search opens: the one "This tab" means
        app.view = View::Tab("Shooting".into());
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        let _ = w.settle(&mut app);
        assert_eq!(app.prefs.search_tab.as_deref(), Some("Shooting"), "the entry shown is kept for the scope");
        (app.search, app.view) = ("audio".into(), View::Search);
        let (drawn, said) = w.settle(&mut app);
        // the switch: both states drawn, the current one marked
        assert_eq!(buttons(&said, "All tabs"), vec![Some(Toggled::True)]);
        assert_eq!(buttons(&said, "This tab"), vec![Some(Toggled::False)]);
        // the grouping: each place's words one heading drawn once, its rows under it, no Where column
        assert!(!drawn.iter().any(|t| t == "Where"), "the Where column is gone");
        let groups = app.search_groups_in(0, app.menu_shown().as_deref(), "audio", None);
        assert!(groups.len() > 1 && groups.iter().any(|(_, h)| h.len() > 1), "the case: several places, one of several hits");
        let mut last = 0;
        for (at, hits) in &groups {
            assert_eq!(drawn.iter().filter(|t| *t == at).count(), 1, "{at}: the place's words drawn once, as its group's heading");
            let head = drawn.iter().position(|t| t == at).unwrap();
            assert!(head >= last, "{at}: the groups in the hits' order");
            let first = hits.first().map(|(s, _)| s.name.as_str());
            let at_row = drawn.iter().position(|t| Some(t.as_str()) == first).unwrap_or_else(|| panic!("{at}: its first hit drawn"));
            assert!(at_row > head, "{at}: its rows under their heading");
            last = head;
        }
        // "This tab": the Shooting entry's hits alone
        let (_, said) = w.click(&mut app, &said, Role::Button, "This tab");
        assert!(!app.prefs.search_all_tabs, "the switch is kept in the preferences");
        assert_eq!(app.search_scope_tab(), Some("Shooting"));
        assert_eq!(buttons(&said, "This tab"), vec![Some(Toggled::True)]);
        let (scoped, _) = w.settle(&mut app);
        let want = app.search_hits_in(0, app.menu_shown().as_deref(), "audio", Some("Shooting"));
        let all = app.search_hits_in(0, app.menu_shown().as_deref(), "audio", None);
        assert!(!want.is_empty() && want.len() < all.len(), "the case: the scope leaves hits out");
        for (s, _) in &want {
            assert!(scoped.iter().any(|t| t == &s.name), "{}: a scoped hit drawn", s.name);
        }
        for (s, _) in all.iter().filter(|(s, _)| !want.iter().any(|(w, _)| w.key == s.key)) {
            assert!(!scoped.iter().any(|t| t == &s.name), "{}: a hit of another entry is not drawn", s.name);
        }
        // and back to "All tabs"
        let _ = w.click(&mut app, &said, Role::Button, "All tabs");
        assert!(app.prefs.search_all_tabs);
        // a page that is no tab leaves the scope without its entry: every tab, as "All tabs"
        app.view = View::Main;
        let _ = w.settle(&mut app);
        assert_eq!(app.prefs.search_tab, None, "another page clears the entry kept for the scope");
        app.prefs.search_all_tabs = false;
        app.view = View::Search;
        assert_eq!(app.search_scope_tab(), None, "no tab shown: the search falls back to every tab");
        done(&dir, &user);
    }

    /// Up and Down, while the arrow keys move in the Menu, step through its own entries: Main, My Menu, every tab,
    /// Other and what the menus do not hold, with menus or without; in Compare All settings first, the arrows with Alt
    /// left to the differences.
    #[test]
    fn up_and_down_step_through_the_bars_own_entries() {
        for (tag, stub) in [("e2_keys", None), ("e2_keys_menus", Some(stub_menus as fn(&mut serde_json::Value)))] {
            let (mut app, dir, user) = sample_app(tag, stub);
            let menu = app.menu_shown();
            let off = BarKey::Tab(app.schema.camera.text.off_menu_name().to_string());
            let default_keys = app.bar_keys(false, 0, menu.as_deref(), "", false);
            assert!(!default_keys.contains(&off), "{tag}: off-menu entry stays hidden outside Expert mode: {default_keys:?}");
            app.prefs.expert = true;
            let keys = app.bar_keys(false, 0, menu.as_deref(), "", false);
            assert!(keys[0] == BarKey::Main && keys[1] == BarKey::MyMenu && keys.last() == Some(&off) && !keys.contains(&BarKey::All), "{tag}: {keys:?}");
            let views = app.edit_sidebar_views();
            (app.view, app.focus) = (views[0].clone(), Focus::Tabs);
            app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
            let mut w = Window::new();
            let _ = w.settle(&mut app);
            for v in &views[1..] {
                w.key(&mut app, egui::Key::ArrowDown, false);
                assert_eq!(app.view, *v, "{tag}");
            }
            w.key(&mut app, egui::Key::ArrowDown, false);
            assert_eq!(app.view, View::Ftp, "{tag}: the last sidebar entry (FTP Settings) stays");
            for v in views[..views.len() - 1].iter().rev() {
                w.key(&mut app, egui::Key::ArrowUp, false);
                assert_eq!(app.view, *v, "{tag}");
            }
            assert!(app.focus == Focus::Tabs);
            if !app.menus().is_empty() {
                let first_menu = app.menu_shown().unwrap();
                w.key(&mut app, egui::Key::ArrowUp, false);
                assert!(app.nav_rail.menu_bar_focus, "{tag}: ArrowUp from first entry focuses Camera menu switcher");
                w.key(&mut app, egui::Key::ArrowRight, false);
                assert_ne!(app.menu_shown().as_deref(), Some(first_menu.as_str()), "{tag}: ArrowRight on Camera menu switcher switches menu");
                w.key(&mut app, egui::Key::ArrowLeft, false);
                assert_eq!(app.menu_shown().as_deref(), Some(first_menu.as_str()), "{tag}: ArrowLeft returns to first menu");
                w.key(&mut app, egui::Key::ArrowDown, false);
                assert!(!app.nav_rail.menu_bar_focus, "{tag}: ArrowDown leaves Camera menu switcher back to sidebar list");
            }
            // Compare: a click on an entry, then the arrows
            (app.mode, app.cols) = (Mode::Compare, vec![Col::a(0), Col::a(1)]);
            let (_, said) = w.settle(&mut app);
            let ckeys = app.bar_keys(true, 0, menu.as_deref(), "", false);
            let all = format!("{ALL_SETTINGS}  ({})", app.compare_rows(menu.as_deref(), &BarKey::All, "").len());
            let _ = w.click(&mut app, &said, Role::Button, &all);
            assert!(app.compare_key() == BarKey::All && app.focus == Focus::Tabs);
            w.key(&mut app, egui::Key::ArrowUp, false);
            assert_eq!(app.compare_key(), ckeys[ckeys.len() - 2], "{tag}");
            w.key(&mut app, egui::Key::ArrowDown, true);
            assert_eq!(app.compare_key(), ckeys[ckeys.len() - 2], "{tag}: Alt+Down is the next difference");
            w.key(&mut app, egui::Key::ArrowDown, false);
            assert_eq!(app.compare_key(), BarKey::All, "{tag}");
            done(&dir, &user);
        }
    }

    #[test]
    fn shooting_mode_custom_hold_matrix_and_polarity() {
        let (app, dir, user) = sample_app("mv_custom_hold", None);
        let groups = app.tab_groups("Shooting");
        let (_, family, rows) = groups.iter().find(|(n, _, _)| n == "Shooting Mode").expect("Shooting Mode group");
        assert!(!family);
        let lines = app.view_lines("Shooting", "Shooting Mode", rows);
        let start = lines.iter().position(|l| matches!(l, Line::Heading { label, .. } if label == "Reg. Custom Shoot Set"))
            .expect("Reg. Custom Shoot Set heading");
        let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
        let (end_li, matrix) = custom_hold_matrix(&lines, rows, &def_names, start, app.schema.camera.ui.as_ref()).expect("3-hold custom matrix");
        assert_eq!(matrix.holds, vec!["Recall Custom hold 1", "Recall Custom hold 2", "Recall Custom hold 3"]);
        assert_eq!(matrix.rows.len(), 13, "all 13 custom hold parameters paired across 3 holds");
        assert!(matrix.rows.iter().all(|r| r.name != "Continuous speed (remembered)"),
            "auxiliary Continuous speed (remembered) is omitted from clean matrix");
        assert!(matrix.extra_rows.is_empty(), "all companion and bracket rows attach to parent parameters (got {:?})", matrix.extra_rows.len());
        assert!(!lines[end_li..].iter().any(|l| matches!(l, Line::Heading { label, .. } if label.contains("Recall Custom hold"))),
            "no bracket or hold sub-headings leak below Reg. Custom Shoot Set");

        let sub_labels = |param: &str| -> Vec<String> {
            matrix.rows.iter().find(|r| r.canon == param).map(|r| r.subs.iter().map(|s| s.label.clone()).collect()).unwrap_or_default()
        };
        assert!(matrix.rows.iter().any(|r| r.name == "AF Lvl for Crossing"), "camera display label AF Lvl for Crossing");
        assert!(matrix.rows.iter().any(|r| r.name == "AF Trk for Spd Chng"), "camera display label AF Trk for Spd Chng");
        assert_eq!(matrix.rows[10].name, "AF Lvl for Crossing");
        assert_eq!(matrix.rows[11].name, "AF Trk for Spd Chng");
        assert_eq!(matrix.rows[12].name, "AF On");
        let iso_subs = sub_labels("ISO");
        assert!(iso_subs.contains(&"ISO AUTO Min".to_string()) && iso_subs.contains(&"ISO AUTO Max".to_string()), "{iso_subs:?}");
        assert_eq!(sub_labels("Metering Mode"), vec!["Spot size"]);
        let drive_subs = sub_labels("Drive Mode");
        for want in ["Cont. Bracket", "Single Bracket", "WB Bracket", "DRO Bracket", "Bracket Order"] {
            assert!(drive_subs.contains(&want.to_string()), "missing {want} in {drive_subs:?}");
        }
        assert!(crate::pages::menu_view::HoldSubTrigger::ParentValues(vec![0]).matches_parent_value(Some(0)));
        assert!(!crate::pages::menu_view::HoldSubTrigger::ParentValues(vec![0]).matches_parent_value(Some(5)));
        for param in ["ISO", "Metering Mode", "Drive Mode"] {
            let row = matrix.rows.iter().find(|r| r.canon == param).expect(param);
            assert!(row.subs.iter().any(|s| matches!(s.trigger, crate::pages::menu_view::HoldSubTrigger::ParentValues(ref v) if !v.is_empty())), "missing ParentValues trigger for {param}");
        }

        assert_eq!(hold_short_titles(&matrix.holds), vec!["Hold 1", "Hold 2", "Hold 3"]);
        for mr in &matrix.rows {
            for cell in &mr.cells {
                let c = cell.as_ref().expect("every hold has every param");
                let reg = &rows[c.reg_idx][0];
                assert_eq!((c.on_value, c.off_value), (Some(0), Some(1)), "inverted polarity (0 = Registered, 1 = Not registered) for {}", reg.key);
                assert!(c.val_idx.is_some(), "paired value row present for {}", mr.name);
            }
        }
        let mem_s = app.schema.settings.iter().find(|s| s.group == "Shooting Mode" && s.row == ["Camera Set. Memory"] && !s.in_sets).unwrap();
        assert!(app.is_internal_mode_row(mem_s, 0));
        assert!(!app.is_internal_mode_row(mem_s, 1));
        for s in app.schema.settings.iter().filter(|s| s.group == "Shooting Mode" && s.row == ["Shoot Mode"] && s.in_sets) {
            assert!(app.is_internal_mode_row(s, 0));
            assert!(app.is_internal_mode_row(s, 1));
        }
        // Verify clicking `⏷ ISO` in the desktop UI collapses ISO AUTO Min / Max to `⏵ ISO`, and clicking again expands them.
        let (mut ui_app, ui_dir, ui_user) = sample_app("mv_custom_hold_ui", None);
        ui_app.set_menu("Still");
        ui_app.select(Some(View::Tab("Shooting".into())), Some("Shooting Mode".into()), None);
        ui_app.fold_all(true);
        let ui_groups = ui_app.tab_groups("Shooting");
        let (_, _, ui_rows) = ui_groups.iter().find(|(n, _, _)| n == "Shooting Mode").unwrap();
        let ui_lines = ui_app.view_lines("Shooting", "Shooting Mode", ui_rows);
        for l in &ui_lines {
            if let Line::Heading { label, path, at, .. } = l {
                if label == "Reg. Custom Shoot Set" {
                    let fid = menu_rows::fold_id(path, at);
                    ui_app.folded.remove(&App::fold_key("Shooting", "Shooting Mode", &fid));
                    ui_app.item = None;
                    ui_app.item_key = None;
                    ui_app.item_head = Some(fid);
                }
            }
        }
        let mut w = Window::new();
        let (txt0, said0) = w.settle(&mut ui_app);
        assert!(txt0.iter().any(|t| t == "⏷ ISO"), "expected expanded ISO toggle button: {txt0:?}");
        assert!(txt0.iter().any(|t| t.contains("↳ ISO AUTO Min")), "expected ↳ ISO AUTO Min visible initially: {txt0:?}");
        let (txt1, said1) = w.click(&mut ui_app, &said0, Role::Button, "⏷ ISO");
        assert!(txt1.iter().any(|t| t == "⏵ ISO"), "expected ISO to collapse after clicking ⏷ ISO: {txt1:?}");
        assert!(!txt1.iter().any(|t| t.contains("↳ ISO AUTO Min")), "↳ ISO AUTO Min should be hidden when collapsed: {txt1:?}");
        let (txt2, _) = w.click(&mut ui_app, &said1, Role::Button, "⏵ ISO");
        assert!(txt2.iter().any(|t| t == "⏷ ISO"), "expected ISO to expand after clicking ⏵ ISO: {txt2:?}");
        assert!(txt2.iter().any(|t| t.contains("↳ ISO AUTO Min")), "↳ ISO AUTO Min should reappear when expanded: {txt2:?}");
        done(&ui_dir, &ui_user);

        // Verify array-backed `: registered` rows on ILCE-7M5_fw2.00 pair Aperture & Shutter Speed so all 14 rows appear.
        let (mut app7, dir7, user7) = sample_app("mv_custom_hold_7m5", None);
        let p7 = dir7.join("ILCE-7M5.DAT");
        std::fs::write(&p7, include_bytes!("../../definitions/ILCE-7M5_fw2.00.DAT")).unwrap();
        app7.open(p7);
        app7.set_menu("Still");
        let g7 = app7.tab_groups("Shooting");
        let (_, _, rows7) = g7.iter().find(|(n, _, _)| n == "Shooting Mode").expect("7M5 Shooting Mode group");
        let lines7 = app7.view_lines("Shooting", "Shooting Mode", rows7);
        let start7 = lines7.iter().position(|l| matches!(l, Line::Heading { label, .. } if label == "Reg. Custom Shoot Set"))
            .expect("7M5 Reg. Custom Shoot Set heading");
        let def7: Vec<String> = rows7.iter().map(|r| app7.def_of(&r[0]).name.clone()).collect();
        let (_, m7) = custom_hold_matrix(&lines7, rows7, &def7, start7, app7.schema.camera.ui.as_ref()).expect("7M5 3-hold custom matrix");
        assert_eq!(m7.rows.len(), 14, "all 14 ILCE-7M5 custom hold rows paired (got {:?})", m7.rows.iter().map(|r| &r.name).collect::<Vec<_>>());
        assert!(m7.rows.iter().any(|r| r.name == "Aperture" && r.cells.iter().all(|c| c.as_ref().is_some_and(|c| c.reg_elem.is_some() && c.val_idx.is_some()))));
        assert!(m7.rows.iter().any(|r| r.name == "Shutter Speed" && r.cells.iter().all(|c| c.as_ref().is_some_and(|c| c.reg_elem.is_some() && c.val_idx.is_some()))));
        assert!(m7.extra_rows.is_empty(), "expected no orphan rows on 7M5, got {:?}", m7.extra_rows.len());
        done(&dir7, &user7);
        done(&dir, &user);
    }

    #[test]
    fn flat_list_can_always_switch_back_to_as_on_the_camera() {
        let (mut app, dir, user) = sample_app("mv_flat_back", None);
        // Select a setting in the first tab so `item_key` points outside the family tab.
        let first_tab = app.menu_tabs()[0].clone();
        let (g0, _, rows0) = app.tab_groups(&first_tab).into_iter().find(|(_, fam, _)| !*fam).unwrap();
        let s0 = rows0[0][0].clone();
        app.select(Some(View::Tab(first_tab)), Some(g0), Some((&s0.name, &s0.key)));

        // Locate a tab with a standalone family table in Flat list mode.
        app.prefs.flat_list = true;
        let (fam_tab, fam_title, expected_home) = app.menu_tabs().into_iter().find_map(|t| {
            let (title, _, _) = app.tab_groups(&t).into_iter().find(|(_, fam, _)| *fam)?;
            let f = app.schema.camera.families.iter().find(|f| !f.prefix.is_empty() && f.title == title)?;
            let home = app.family_home(&f.prefix, app.schema.settings.iter())?.to_string();
            Some((t, title, home))
        }).expect("standalone family table in flat list");

        // 1. Standalone family table screen in Flat list does NOT clutter the header with layout switch pills;
        //    switching back via Settings/View lands on its home group.
        app.view = View::Tab(fam_tab.clone());
        app.group = Some(fam_title.clone());
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, "As on the camera").len(), 0, "header omits layout switch: {said:?}");
        assert_eq!(buttons(&said, "Flat list").len(), 0);
        app.set_flat_list(false);
        let _ = w.settle(&mut app);
        assert!(!app.prefs.flat_list);
        assert_eq!(app.view, View::Tab(fam_tab.clone()));
        assert_eq!(app.group.as_deref(), Some(expected_home.as_str()));

        // 2. Empty tab (`groups.is_empty()`) also omits the header switch and can exit Flat list via View/Settings.
        app.prefs.flat_list = true;
        app.only_changed = true;
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, "As on the camera").len(), 0);
        app.set_flat_list(false);
        assert!(!app.prefs.flat_list);
        app.only_changed = false;

        // 3. Drilled-in FamilyTable sub-view also omits header layout switch and toggles cleanly via `set_flat_list`.
        app.group = Some(expected_home.clone());
        app.sub_view = Some(GroupSubView::FamilyTable {
            tab: fam_tab.clone(),
            group: expected_home.clone(),
            family_title: fam_title,
        });
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, "As on the camera").len(), 0);
        assert_eq!(buttons(&said, "Flat list").len(), 0);
        app.set_flat_list(true);
        assert!(app.prefs.flat_list);

        // 4. Narrow viewport still renders cleanly without header layout switch clutter.
        app.group = Some(expected_home);
        let run_narrow = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> Said {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 600.0))),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string(), n.toggled()))).collect())
                .unwrap_or_default()
        };
        let _ = run_narrow(&mut w, &mut app, vec![]);
        let said_narrow = run_narrow(&mut w, &mut app, vec![]);
        assert!(said_narrow.iter().all(|(_, r, l, _)| !(*r == Role::Button && l == "As on the camera")));
        app.set_flat_list(false);
        assert!(!app.prefs.flat_list);

        done(&dir, &user);
    }

    #[test]
    fn hybrid_right_pane_edits_profile_and_look_parameters_inline() {
        let (mut app, dir, user) = sample_app("mv_hybrid", None);
        let tab = "Exposure/Color";
        let group = "Color/Tone";
        let rows = app.tab_groups(tab).into_iter().find(|(n, _, _)| n == group).unwrap().2;
        let pp = rows.iter().find(|r| r[0].key == "global:0x0053").unwrap()[0].clone();
        app.select(Some(View::Tab(tab.into())), Some(group.into()), Some((&pp.name, &pp.key)));
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        app.prefs.groups_rail_mode = Some(RailMode::PinnedOpen);

        let mut w = Window::new();
        let run_sized = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> (Vec<String>, Said, Option<egui::Rect>) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            let mut expand_rect = None;
            let said: Said = out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| {
                    let lbl = n.label().or(n.value())?;
                    if n.role() == Role::Button && lbl == "Open in center pane" {
                        expand_rect = n.bounds().map(|b| egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)));
                    }
                    Some((*id, n.role(), lbl.to_string(), n.toggled()))
                }).collect())
                .unwrap_or_default();
            (texts(&out.shapes), said, expand_rect)
        };
        let _ = run_sized(&mut w, &mut app, vec![]);
        let (drawn, said, expand_before) = run_sized(&mut w, &mut app, vec![]);
        assert!(drawn.iter().any(|t| t == "Parameters:"), "hybrid inspector shows Parameters bar: {drawn:?}");
        assert!(drawn.iter().any(|t| t == "Black Level"), "hybrid inspector renders PP parameters inline at rest: {drawn:?}");
        assert_eq!(buttons(&said, "Open in center pane").len(), 1);
        assert_eq!(buttons(&said, "Compare all").len(), 1);

        // Dragging the resizable divider bar between the top and bottom inspector sections moves the split cleanly.
        let r0 = expand_before.expect("Expand button bounds");
        let split_rect = egui::containers::panel::PanelState::load(&w.ctx, app.nav_rail.detail_split_top_id.expect("detail_split_top_id"))
            .expect("detail_split_top panel state")
            .outer_rect;
        let bar_pos = egui::pos2(split_rect.center().x, split_rect.bottom());
        let drag_to = egui::pos2(bar_pos.x, bar_pos.y + 60.0);
        let _ = run_sized(&mut w, &mut app, vec![
            egui::Event::PointerMoved(bar_pos),
            egui::Event::PointerButton { pos: bar_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        ]);
        let _ = run_sized(&mut w, &mut app, vec![egui::Event::PointerMoved(drag_to)]);
        let _ = run_sized(&mut w, &mut app, vec![
            egui::Event::PointerButton { pos: drag_to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ]);
        let (_, _, expand_after) = run_sized(&mut w, &mut app, vec![]);
        let r1 = expand_after.expect("Expand button bounds after resize");
        assert!(r1.top() > r0.top() + 20.0, "dragging split bar downward increases top pane height: before={}, after={}", r0.top(), r1.top());

        // Clicking Open in center pane opens the center OptionPage sub-view.
        let (_, said) = w.settle(&mut app);
        let _ = w.click(&mut app, &said, Role::Button, "Open in center pane");
        assert!(matches!(app.sub_view, Some(GroupSubView::OptionPage { ref owner_key, .. }) if owner_key == "global:0x0053"));

        // Selecting Creative Look shows all 8 parameter labels in full without truncation (and in camera order).
        app.sub_view = None;
        let cl = rows.iter().find(|r| r[0].key == "global:0x0371").unwrap()[0].clone();
        app.select(None, Some(group.into()), Some((&cl.name, &cl.key)));
        let _ = run_sized(&mut w, &mut app, vec![]);
        let (drawn_cl, said_cl, _) = run_sized(&mut w, &mut app, vec![]);
        assert!(!drawn_cl.iter().any(|t| (t.contains('…') || t.ends_with("...")) && t != "Open…" && t != "Save As…" && t != "🔍 Search settings…"), "no truncated inline labels at 1200x800: {drawn_cl:?}");
        assert_eq!(buttons(&said_cl, "Open in center pane").len(), 1);
        assert_eq!(buttons(&said_cl, "Compare all").len(), 1);
        let out_tall = w.ctx.run_ui(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 1000.0))),
            ..Default::default()
        }, |ui| app.run_root_ui(ui));
        let drawn_cl_tall = texts(&out_tall.shapes);
        let cam_order = ["Contrast", "Highlights", "Shadows", "Fade", "Saturation", "Sharpness", "Sharpness Range", "Clarity"];
        let mut last_pos = None;
        for full_label in cam_order {
            let pos = drawn_cl_tall.iter().position(|t| t == full_label)
                .unwrap_or_else(|| panic!("Creative Look label '{full_label}' must appear in full without truncation: {drawn_cl_tall:?}"));
            if let Some(prev) = last_pos {
                assert!(pos > prev, "Creative Look parameter '{full_label}' out of camera order: {drawn_cl_tall:?}");
            }
            last_pos = Some(pos);
        }

        done(&dir, &user);
    }

    #[test]
    fn all_definition_and_ui_glyphs_have_font_coverage() {
        fn walk_chars(v: &serde_json::Value, out: &mut std::collections::BTreeSet<char>) {
            match v {
                serde_json::Value::String(s) => {
                    for ch in s.chars() {
                        if !ch.is_control() && !ch.is_whitespace() && !matches!(ch, '\u{fe0e}' | '\u{fe0f}') {
                            out.insert(ch);
                        }
                    }
                }
                serde_json::Value::Array(arr) => for x in arr { walk_chars(x, out); },
                serde_json::Value::Object(map) => for x in map.values() { walk_chars(x, out); },
                _ => {}
            }
        }
        let mut chars = std::collections::BTreeSet::new();
        let defs_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions");
        for entry in std::fs::read_dir(&defs_dir).expect("definitions directory") {
            let p = entry.unwrap().path();
            if p.extension().and_then(|e| e.to_str()) == Some("json") {
                let raw = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                let val: serde_json::Value = serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                walk_chars(&val, &mut chars);
            }
        }
        fn collect_src_glyphs(dir: &Path, out: &mut std::collections::BTreeSet<char>) {
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    if p.file_name().and_then(|n| n.to_str()) == Some("web") {
                        continue;
                    }
                    collect_src_glyphs(&p, out);
                    continue;
                }
                let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !fname.ends_with(".rs") || fname.ends_with("_tests.rs") {
                    continue;
                }
                let Ok(txt) = std::fs::read_to_string(&p) else { continue };
                for line in txt.lines() {
                    let code = line.split("//").next().unwrap_or("");
                    let mut in_str = false;
                    let mut escaped = false;
                    for ch in code.chars() {
                        if !in_str {
                            if ch == '"' {
                                in_str = true;
                            }
                            continue;
                        }
                        if escaped {
                            escaped = false;
                            continue;
                        }
                        if ch == '\\' {
                            escaped = true;
                            continue;
                        }
                        if ch == '"' {
                            in_str = false;
                            continue;
                        }
                        if !ch.is_ascii() && !ch.is_control() && !ch.is_whitespace() && !matches!(ch, '\u{fe0e}' | '\u{fe0f}') {
                            out.insert(ch);
                        }
                    }
                }
            }
        }
        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        collect_src_glyphs(&src_dir, &mut chars);
        for ch in "±·×α–—•…›‹←→↔↩↺⇄−+⏵⏶⏷⏴▲▶▸▾◀●⚙⚠✏✔✖✨➡⬆⬇📂📷🔍🔒🔗★☆".chars() {
            if !ch.is_control() && !ch.is_whitespace() && !matches!(ch, '\u{fe0e}' | '\u{fe0f}') {
                chars.insert(ch);
            }
        }
        let font_id = egui::FontId::proportional(14.0);
        for slug in ["inter", "system", "ubuntu", "hack"] {
            let ctx = egui::Context::default();
            crate::configure_fonts_for(&ctx, slug);
            let _ = ctx.run_pass(egui::RawInput::default(), |_| {});
            let missing: Vec<String> = ctx.fonts_mut(|f| {
                chars.iter()
                    .filter(|&&c| !f.has_glyph(&font_id, c))
                    .map(|&c| format!("{c:?} (U+{:04X})", c as u32))
                    .collect()
            });
            assert!(missing.is_empty(), "Proportional font stack '{slug}' is missing glyphs: {missing:?}");
        }
    }

    #[test]
    fn ordered_scales_render_stepped_dropdown_and_exclude_plain_enums() {
        let (mut app, dir, user) = sample_app("mv_scale", None);
        let exp_comp = app.schema.settings.iter().find(|s| s.name == "Exposure Comp.").unwrap().clone();
        let focus_mode = app.schema.settings.iter().find(|s| s.name == "Focus Mode").unwrap().clone();
        assert!(crate::pages::detail::is_ordered_scale(&exp_comp));
        assert!(!crate::pages::detail::is_ordered_scale(&focus_mode));

        app.select(
            Some(View::Tab(app.layout_tab(&exp_comp).to_string())),
            Some(app.shown_group_of(&exp_comp)),
            Some((&exp_comp.name, &exp_comp.key)),
        );
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App| -> (Vec<String>, Vec<(String, Role, bool)>) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            let nodes = out.platform_output.accesskit_update.map(|t| {
                t.nodes.iter().filter_map(|(_, n)| {
                    let lbl = n.label().or(n.value())?.to_string();
                    Some((lbl, n.role(), n.is_disabled()))
                }).collect()
            }).unwrap_or_default();
            (texts(&out.shapes), nodes)
        };
        let _ = step(&mut w, &mut app);
        let (drawn, nodes) = step(&mut w, &mut app);
        assert!(drawn.iter().any(|t| t == " − ") && drawn.iter().any(|t| t == " + "), "stepper buttons drawn: {drawn:?}");
        assert!(nodes.iter().any(|(l, r, _)| *r == Role::Button && l == "Exposure Comp.: previous value"));
        assert!(nodes.iter().any(|(l, r, _)| *r == Role::Button && l == "Exposure Comp.: next value"));

        for s in app.schema.settings.iter_mut().filter(|x| x.key == exp_comp.key) {
            s.proved = None;
        }
        app.schema_gen += 1;
        let _ = step(&mut w, &mut app);
        let (_, locked_nodes) = step(&mut w, &mut app);
        assert_eq!(locked_nodes.iter().find(|(l, r, _)| *r == Role::Button && l == "Exposure Comp.: previous value").map(|(_, _, d)| *d), Some(true));
        assert_eq!(locked_nodes.iter().find(|(l, r, _)| *r == Role::Button && l == "Exposure Comp.: next value").map(|(_, _, d)| *d), Some(true));
        done(&dir, &user);
    }

    #[test]
    fn stepped_scale_dropdown_scrolls_and_selects_on_right_side_of_popup() {
        let (mut app, dir, user) = sample_app("mv_scale_right_scroll", None);
        let exp_comp = app.schema.settings.iter().find(|s| s.name == "Exposure Comp.").unwrap().clone();
        assert!(crate::pages::detail::is_ordered_scale(&exp_comp));
        app.mode = Mode::Edit;
        app.select(
            Some(View::Tab(app.layout_tab(&exp_comp).to_string())),
            Some(app.shown_group_of(&exp_comp)),
            Some((&exp_comp.name, &exp_comp.key)),
        );
        let before = app.col_value(Col::a(0), &exp_comp).unwrap();

        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> Vec<(String, Role, egui::Rect)> {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            out.platform_output.accesskit_update.map(|t| {
                t.nodes.iter().filter_map(|(_, n)| {
                    let lbl = n.label().or(n.value())?.to_string();
                    let b = n.bounds()?;
                    let rect = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
                    Some((lbl, n.role(), rect))
                }).collect()
            }).unwrap_or_default()
        };
        let settle = |w: &mut Window, app: &mut App| -> Vec<(String, Role, egui::Rect)> {
            let _ = step(w, app, vec![]);
            step(w, app, vec![])
        };

        let nodes = settle(&mut w, &mut app);
        let (_, _, combo_rect) = nodes.iter()
            .find(|(_, r, rc)| *r == Role::ComboBox && rc.left() > 600.0 && rc.width() >= 130.0)
            .cloned()
            .expect("stepped scale ComboBox in right detail panel");

        // Open the dropdown popup by clicking the ComboBox center.
        let click_at = |w: &mut Window, app: &mut App, pos: egui::Pos2| {
            let _ = step(w, app, vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            ]);
            let _ = step(w, app, vec![
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
            ]);
            settle(w, app)
        };
        let open_nodes = click_at(&mut w, &mut app, combo_rect.center());

        let is_ev_opt = |l: &str, r: &Role, rc: &egui::Rect| -> bool {
            l.ends_with(" EV")
                && rc.left() >= combo_rect.left() - 8.0
                && rc.left() <= combo_rect.left() + 32.0
                && rc.top() > combo_rect.bottom() - 4.0
                && !matches!(r, Role::ComboBox | Role::Label | Role::Unknown)
        };
        let popup_opts_before: Vec<(String, egui::Rect)> = open_nodes.iter()
            .filter(|(l, r, rc)| is_ev_opt(l, r, rc))
            .map(|(l, _, rc)| (l.clone(), *rc))
            .collect();
        assert!(popup_opts_before.len() >= 3, "expected open popup EV options, got: {popup_opts_before:?}");

        // Every visible popup option row must span across the right side of the popup (not shrink to narrow text width).
        for (lbl, rc) in &popup_opts_before {
            assert!(
                rc.right() >= combo_rect.right() - 32.0,
                "popup option {lbl:?} too narrow ({rc:?}) for combo ({combo_rect:?})"
            );
        }
        let sample_before = popup_opts_before.first().cloned().unwrap();

        // Scroll with the mouse wheel while hovering on the far right side of the popup, well past the EV label text.
        let right_x = combo_rect.right() - 28.0;
        let wheel_pos = egui::pos2(right_x, combo_rect.bottom() + 80.0);
        let _ = step(&mut w, &mut app, vec![
            egui::Event::PointerMoved(wheel_pos),
            egui::Event::MouseWheel { phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -320.0),
                modifiers: egui::Modifiers::NONE, },
        ]);
        let scrolled_nodes = settle(&mut w, &mut app);
        let popup_opts_after: Vec<(String, egui::Rect)> = scrolled_nodes.iter()
            .filter(|(l, r, rc)| is_ev_opt(l, r, rc))
            .map(|(l, _, rc)| (l.clone(), *rc))
            .collect();
        let moved_up = popup_opts_after.iter()
            .find(|(l, _)| l == &sample_before.0)
            .is_none_or(|(_, rc)| rc.top() < sample_before.1.top() - 40.0);
        assert!(moved_up, "expected popup to scroll up from right-side wheel event; before={sample_before:?}, after={popup_opts_after:?}");

        // Clicking on the far right side of a visible non-current EV option inside the popup must select it.
        let cur_label = exp_comp.label_for(before).unwrap_or_default().to_string();
        let popup_top = combo_rect.bottom();
        let popup_bottom = popup_top + w.ctx.global_style().spacing.combo_height;
        let (target_lbl, target_rect) = popup_opts_after.iter()
            .find(|(l, rc)| l != &cur_label && rc.center().y > popup_top + 10.0 && rc.center().y < popup_bottom - 10.0)
            .cloned()
            .expect("visible non-current EV option after scrolling");
        let want_val = exp_comp.values.iter().find(|(_, l)| l == &target_lbl).unwrap().0;
        let _ = click_at(&mut w, &mut app, egui::pos2(right_x, target_rect.center().y));
        assert_eq!(app.col_value(Col::a(0), &exp_comp), Some(want_val), "clicking right side of {target_lbl:?} must apply EV value");

        done(&dir, &user);
    }

    #[test]
    fn keyboard_nav_moves_into_detail_panel_and_back() {
        let (mut app, dir, user) = sample_app("mv_detail_nav", None);
        let fm = app.schema.settings.iter()
            .find(|s| s.name == "Focus Mode" && !crate::pages::detail::is_ordered_scale(s))
            .unwrap()
            .clone();
        app.mode = Mode::Edit;
        app.select(
            Some(View::Tab(app.layout_tab(&fm).to_string())),
            Some(app.shown_group_of(&fm)),
            Some((&fm.name, &fm.key)),
        );
        app.focus = crate::window::keys::Focus::Items;
        let mut w = Window::new();
        let _ = w.settle(&mut app);

        let before = app.col_value(Col::a(0), &fm);
        w.key(&mut app, egui::Key::ArrowRight, false);
        assert_eq!(app.focus, crate::window::keys::Focus::Detail, "Right from Items enters Focus::Detail");
        let _ = w.settle(&mut app);

        let offered = app.offered_values(&fm, 0);
        let cur_pos = before.and_then(|v| offered.iter().position(|(x, _)| *x == v)).unwrap_or(0);
        let step_key = if cur_pos == 0 { egui::Key::ArrowDown } else { egui::Key::ArrowUp };
        w.key(&mut app, step_key, false);
        let _ = w.settle(&mut app);
        w.key(&mut app, egui::Key::Enter, false);
        let _ = w.settle(&mut app);

        assert_ne!(app.col_value(Col::a(0), &fm), before, "Enter in Focus::Detail commits stepped value");
        assert!(!app.undo.is_empty());

        w.key(&mut app, egui::Key::ArrowLeft, false);
        assert_eq!(app.focus, crate::window::keys::Focus::Items, "Left returns to Focus::Items");
        done(&dir, &user);
    }

    #[test]
    fn hybrid_inline_expand_collapse_stays_in_right_pane_and_history_navigates_back_forward() {
        let (mut app, dir, user) = sample_app("mv_hybrid_nav", None);
        let tab = "Exposure/Color";
        let group = "Color/Tone";
        let rows = app.tab_groups(tab).into_iter().find(|(n, _, _)| n == group).unwrap().2;
        let pp = rows.iter().find(|r| r[0].key == "global:0x0053").unwrap()[0].clone();
        app.select(Some(View::Tab(tab.into())), Some(group.into()), Some((&pp.name, &pp.key)));
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        app.prefs.groups_rail_mode = Some(RailMode::PinnedOpen);

        let mut w = Window::new();
        w.ctx.all_styles_mut(|s| s.animation_time = 0.0);
        type Positioned = Vec<(NodeId, Role, String, Option<egui::Rect>)>;
        let run_sized = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> (Vec<String>, Positioned) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            let said: Positioned = out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| {
                    let lbl = n.label().or(n.value())?;
                    let rect = n.bounds().map(|b| egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)));
                    Some((*id, n.role(), lbl.to_string(), rect))
                }).collect())
                .unwrap_or_default();
            (texts(&out.shapes), said)
        };
        let click_right = |w: &mut Window, app: &mut App, said: &Positioned, label: &str| -> (Vec<String>, Positioned) {
            let id = said.iter()
                .find(|(_, r, l, rect)| *r == Role::Button && l == label && rect.is_some_and(|rc| rc.left() >= 700.0))
                .map(|(id, ..)| *id)
                .unwrap_or_else(|| panic!("missing right-pane button {label}: {said:?}"));
            let _ = run_sized(w, app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: id, data: None })]);
            let _ = run_sized(w, app, vec![]);
            run_sized(w, app, vec![])
        };

        let _ = run_sized(&mut w, &mut app, vec![]);
        let (drawn0, said0) = run_sized(&mut w, &mut app, vec![]);
        assert!(drawn0.iter().any(|t| t == "Black Gamma (2)"), "inline sub-group heading shown: {drawn0:?}");
        assert!(!drawn0.iter().any(|t| t == "Black Gamma Range"), "sub-group parameters start collapsed at rest: {drawn0:?}");

        let (drawn_exp, said_exp) = click_right(&mut w, &mut app, &said0, "Expand all");
        assert!(app.sub_view.is_none(), "inline Expand all must not open center sub-view");
        assert!(drawn_exp.iter().any(|t| t == "Black Gamma Range"), "inline Expand all reveals sub-group parameters: {drawn_exp:?}");

        let (drawn_col, said_col) = click_right(&mut w, &mut app, &said_exp, "Collapse all");
        assert!(app.sub_view.is_none(), "inline Collapse all must not open center sub-view");
        assert!(!drawn_col.iter().any(|t| t == "Black Gamma Range"), "inline Collapse all hides sub-group parameters: {drawn_col:?}");

        let _ = click_right(&mut w, &mut app, &said_col, "Open in center pane");
        assert!(matches!(app.sub_view, Some(GroupSubView::OptionPage { ref owner_key, .. }) if owner_key == "global:0x0053"));
        assert!(!app.nav_back.is_empty(), "navigating to sub_view pushes Back history");

        assert!(app.nav_go_back());
        assert!(app.sub_view.is_none(), "Back restores detail inspection without sub_view");
        assert!(!app.nav_forward.is_empty());

        assert!(app.nav_go_forward());
        assert!(matches!(app.sub_view, Some(GroupSubView::OptionPage { ref owner_key, .. }) if owner_key == "global:0x0053"));
        done(&dir, &user);
    }

    #[test]
    fn dial_customize_panel_and_memories_cards_fit_without_right_overflow() {
        let (mut app, dir, user) = sample_app("mv_overflow", None);
        app.set_flat_list(false);
        app.prefs.expert = false;
        let tab = "Setup";
        let group = "Dial Customize";
        app.select(Some(View::Tab(tab.into())), Some(group.into()), None);

        type NodeBounds = (String, Role, Option<egui::Rect>);
        let mut w = Window::new();
        let step_at = |w: &mut Window, app: &mut App, width: f32| -> (Vec<String>, Vec<NodeBounds>) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 720.0))),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            let nodes = out.platform_output.accesskit_update.map(|t| {
                t.nodes.iter().filter_map(|(_, n)| {
                    let lbl = n.label().or(n.value())?.to_string();
                    let rect = n.bounds().map(|b| egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)));
                    Some((lbl, n.role(), rect))
                }).collect()
            }).unwrap_or_default();
            (texts(&out.shapes), nodes)
        };
        let _ = step_at(&mut w, &mut app, 1024.0);
        let (_, nodes) = step_at(&mut w, &mut app, 1024.0);
        // Right detail panel starts around 1024 - 330 = ~694; center pane widgets must not extend past the detail pane or window edge.
        let overflowed: Vec<_> = nodes.iter()
            .filter(|(l, r, _)| *r != Role::Window && !l.contains("Exposure Comp.") && !l.starts_with("Help"))
            .filter_map(|(l, _, rc)| rc.filter(|r| r.right() > 1025.0).map(|r| (l.clone(), r.right())))
            .collect();
        assert!(overflowed.is_empty(), "No UI nodes overflow 1024px viewport: {overflowed:?}");

        // Memories page: lay-person labels + no overflow at 960px width (860px height accommodates wrapped top Row 2)
        app.view = View::Memories;
        let step_mem = |w: &mut Window, app: &mut App| -> (Vec<String>, Vec<NodeBounds>) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 860.0))),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            let nodes = out.platform_output.accesskit_update.map(|t| {
                t.nodes.iter().filter_map(|(_, n)| {
                    let lbl = n.label().or(n.value())?.to_string();
                    let rect = n.bounds().map(|b| egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)));
                    Some((lbl, n.role(), rect))
                }).collect()
            }).unwrap_or_default();
            (texts(&out.shapes), nodes)
        };
        let _ = step_mem(&mut w, &mut app);
        let (drawn_mem, nodes_mem) = step_mem(&mut w, &mut app);
        assert!(drawn_mem.iter().any(|t| t == "Shooting Mode:"), "Expected Shooting Mode: bar label: {drawn_mem:?}");
        assert!(drawn_mem.iter().any(|t| t == "Live Settings (Baseline)"), "Expected Live Settings baseline bar: {drawn_mem:?}");
        assert!(drawn_mem.iter().any(|t| t == "Load into Live"), "Expected Load into Live button: {drawn_mem:?}");
        assert!(drawn_mem.iter().any(|t| t == "Save Live Here"), "Expected Save Live Here button: {drawn_mem:?}");
        assert!(!drawn_mem.iter().any(|t| t == "Recall → Live" || t == "Bank:"), "{drawn_mem:?}");
        let mem_overflow: Vec<_> = nodes_mem.iter()
            .filter(|(_, r, _)| *r != Role::Window)
            .filter_map(|(l, _, rc)| rc.filter(|r| r.right() > 961.0).map(|r| (l.clone(), r.right())))
            .collect();
        assert!(mem_overflow.is_empty(), "Memories page cards must not overflow 960px width: {mem_overflow:?}");

        done(&dir, &user);
    }

    #[test]
    fn not_on_camera_settings_are_hidden_outside_expert_mode_and_shown_in_expert_mode() {
        let (mut app, dir, user) = sample_app("mv_not_on_cam", None);
        let noc = app.schema.settings.iter().find(|s| s.not_on_camera() && s.index.is_some()).cloned()
            .expect("not_on_camera family setting in shipped definition");
        let fam_title = app.family_title_of(&noc).unwrap().to_string();
        app.prefs.expert = true;
        app.prefs.expert_hidden_settings = true;
        let all_fam = app.group_families(&app.tab_groups(&noc.tab).into_iter().find(|(_, _, r)| !r.is_empty() && r.iter().flatten().any(|s| app.family_title_of(s) == Some(fam_title.as_str()))).unwrap().2);
        let norm_pp = &all_fam.iter().find(|(t, _)| t == &fam_title).unwrap().1;
        let noc_col_label = app.family_column(norm_pp, &noc.group);
        let on_cam = norm_pp.iter().find(|s| !s.not_on_camera()).cloned().expect("on-camera family setting");
        let on_cam_col_label = app.family_column(norm_pp, &on_cam.group);
        app.prefs.expert = false;

        // Hidden at presentation layer outside Expert mode: web_family, desktop pp_table, search_view
        app.prefs.expert = false;
        let web_norm = app.web_family(0, None, &fam_title, norm_pp);
        let web_profiles: Vec<&str> = web_norm["profiles"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert!(!web_profiles.contains(&noc_col_label.as_str()), "web_family omits not_on_camera profile: {web_profiles:?}");
        assert!(web_profiles.iter().all(|p| !p.is_empty()), "web_family has no blank columns: {web_profiles:?}");
        assert!(web_profiles.contains(&on_cam_col_label.as_str()), "web_family keeps on-camera profile: {web_profiles:?}");

        let fam_group = app.tab_groups(&noc.tab).into_iter().find(|(_, fam, r)| *fam && r.iter().flatten().any(|s| s.key == noc.key)).map(|(g, ..)| g);
        let w = Window::new();
        if let Some(fg) = fam_group {
            app.prefs.flat_list = true;
            app.select(Some(View::Tab(noc.tab.clone())), Some(fg), None);
            let _ = w.ctx.run_ui(egui::RawInput::default(), |ui| app.run_root_ui(ui));
            let out = w.ctx.run_ui(egui::RawInput::default(), |ui| app.run_root_ui(ui));
            let drawn = texts(&out.shapes);
            assert!(!drawn.iter().any(|t| t == &noc_col_label), "pp_table hides not_on_camera column outside Expert mode: {drawn:?}");
            assert!(drawn.iter().any(|t| t == &on_cam_col_label), "pp_table shows on-camera column: {drawn:?}");
            app.prefs.flat_list = false;
        }

        // Desktop Search view omits not_on_camera settings outside Expert mode
        app.view = View::Search;
        app.prefs.search_all_tabs = true;
        app.search = noc.group.clone();
        let out_search = w.ctx.run_ui(egui::RawInput::default(), |ui| app.run_root_ui(ui));
        assert!(!texts(&out_search.shapes).iter().any(|t| t == &noc.name), "search_view hides not_on_camera rows outside Expert mode");
        assert!(app.search_groups_in(0, None, &noc.group, None).iter().all(|(_, h)| h.iter().all(|(s, _)| s.key != noc.key)));
        let ws = app.web_search(0, None, &noc.group.to_lowercase(), None);
        assert!(ws["groups"].as_array().unwrap().iter().all(|g| g["rows"].as_array().unwrap().iter().all(|r| r["key"] != noc.key)), "web_search hides not_on_camera outside Expert mode");
        let wta = app.web_tab_any(0, None, &noc.group.to_lowercase());
        assert!(wta["groups"].as_array().unwrap().iter().all(|g| g["rows"].as_array().unwrap().iter().all(|r| r["key"] != noc.key)), "web_tab_any hides not_on_camera outside Expert mode");
        let cmp = app.compare_rows(None, &BarKey::All, &noc.group);
        assert!(cmp.iter().all(|r| r.2.iter().all(|s| s.key != noc.key)), "compare_rows hides not_on_camera outside Expert mode");
        app.prefs.flat_list = true;
        app.search.clear();
        let all_flat = app.all_edit_groups();
        assert!(all_flat.iter().all(|g| g.rows.iter().flatten().all(|s| s.key != noc.key)), "flat All settings hides not_on_camera outside Expert mode");
        app.prefs.flat_list = false;

        // Shown in Expert mode
        app.prefs.expert = true;
        app.prefs.expert_hidden_settings = true;
        let web_exp = app.web_family(0, None, &fam_title, norm_pp);
        let exp_profiles: Vec<&str> = web_exp["profiles"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert!(exp_profiles.contains(&noc_col_label.as_str()), "web_family shows not_on_camera profile in Expert mode: {exp_profiles:?}");
        assert!(app.compare_rows(None, &BarKey::All, &noc.group).iter().any(|r| r.2.iter().any(|s| s.key == noc.key)), "compare_rows shows not_on_camera in Expert mode");
        assert!(app.search_groups_in(0, None, &noc.group, None).iter().any(|(_, h)| h.iter().any(|(s, _)| s.key == noc.key)), "search_groups_in shows not_on_camera in Expert mode");
        app.prefs.flat_list = true;
        assert!(app.all_edit_groups().iter().any(|g| g.rows.iter().flatten().any(|s| s.key == noc.key)), "flat All settings shows not_on_camera in Expert mode");
        app.prefs.flat_list = false;

        // Internal `Drive Mode (menu choice)` mirror (`global:0x13d4`) is Expert-only and hidden outside Expert mode.
        let dm_mc = app.schema.settings.iter().find(|s| s.key == "global:0x13d4").expect("global:0x13d4");
        assert!(dm_mc.expert, "Drive Mode (menu choice) must carry expert: true");
        app.prefs.expert = false;
        app.prefs.expert_hidden_settings = false;
        app.set_menu("Still");
        let dm_clean = app.tab_groups("Shooting").into_iter().find(|(g, _, _)| g == "Drive Mode").expect("Drive Mode group").2;
        assert!(!dm_clean.iter().flatten().any(|s| s.key == "global:0x13d4"), "global:0x13d4 hidden outside Expert mode");
        app.prefs.expert = true;
        app.prefs.expert_hidden_settings = true;
        let dm_exp = app.tab_groups("Shooting").into_iter().find(|(g, _, _)| g == "Drive Mode").expect("Drive Mode group").2;
        assert!(dm_exp.iter().flatten().any(|s| s.key == "global:0x13d4"), "global:0x13d4 shown in Expert mode");

        done(&dir, &user);
    }

    #[test]
    fn compare_places_my_menu_at_top_and_simplifies_row_titles() {
        let (app, dir, user) = sample_app("mv_mymenu_order", Some(crate::test_support::stub_menus));
        let my_menu = app.schema.camera.text.my_menu_name().to_string();
        let rows = app.build_matrix_rows("", None, false);
        let first_mm = rows.iter().position(|r| r.0 == my_menu).expect("My Menu row in flat Compare");
        let first_tab = rows.iter().position(|r| r.0 == app.schema.tabs[0]).expect("First camera tab in flat Compare");
        assert!(first_mm < first_tab, "My Menu must sort before {} in flat Compare ({first_mm} vs {first_tab})", app.schema.tabs[0]);

        let mm_place = rows.iter().find(|r| app.is_mymenu_place(&r.2[0])).expect("My Menu place row");
        let title = app.compare_title(mm_place);
        assert!(!title.starts_with(&format!("{}: ", mm_place.1)), "Redundant page prefix stripped from Compare row title: {title}");

        // Mode compare excludes global My Menu rows from All settings, while keeping My Menu entry reachable
        let mode_cols: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
        let mode_all = app.unified_mode_union_rows(&BarKey::All, "", &mode_cols, false, false);
        assert!(!mode_all.iter().any(|r| app.is_mymenu_place(&r.2[0])), "Shooting-mode All settings omits global My Menu places");
        let mode_mm = app.unified_mode_union_rows(&BarKey::MyMenu, "", &mode_cols, false, false);
        assert!(!mode_mm.is_empty(), "Explicit MyMenu tab still lists My Menu rows");

        done(&dir, &user);
    }

    #[test]
    fn all_themes_render_without_overflow_and_respect_spacing_standards() {
        let (mut app, dir, user) = sample_app("mv_themes_ux", Some(stub_menus));
        let b = app.doc.as_ref().unwrap().edited.clone();
        let tab0 = app.schema.tabs[0].clone();
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        let mut w = Window::new();

        // 1. Density presets preserve monotonic spacing and keep standard interactive control minimums.
        let mut spacings = Vec::new();
        for d in [0_u8, 1, 2] {
            app.prefs.density = d;
            let _ = w.settle(&mut app);
            let sp = w.ctx.global_style().spacing.clone();
            let btn_font = egui::TextStyle::Button.resolve(&w.ctx.global_style());
            let btn_lh = w.ctx.fonts_mut(|f| f.row_height(&btn_font));
            let min_ctrl_h = (btn_lh + 2.0 * sp.button_padding.y).floor();
            assert!(
                sp.interact_size.y >= 18.0 && sp.interact_size.y >= min_ctrl_h,
                "density {d} target height {:.1} < max(18.0, {min_ctrl_h:.1})",
                sp.interact_size.y
            );
            spacings.push((sp.item_spacing.y, sp.button_padding.y, sp.interact_size.y));
        }
        assert!(spacings[0].0 < spacings[1].0 && spacings[1].0 < spacings[2].0, "item_spacing monotonic: {spacings:?}");
        assert!(spacings[0].1 < spacings[1].1 && spacings[1].1 < spacings[2].1, "button_padding monotonic: {spacings:?}");
        assert!(spacings[0].2 < spacings[1].2 && spacings[1].2 < spacings[2].2, "interact_size.y monotonic: {spacings:?}");
        app.prefs.density = 1;

        // 2. Settings > Appearance fits standard (860px) and minimum (660px) widths + 130% zoom without horizontal overflow.
        app.show_settings = true;
        app.settings_tab = SettingsTab::Appearance;
        for (vp_w, zoom) in [(1280.0_f32, 1.0_f32), (860.0, 1.0), (660.0, 1.0), (860.0, 1.3)] {
            app.prefs.zoom = zoom;
            let w_case = Window::new();
            let raw = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(vp_w, 900.0))),
                ..Default::default()
            };
            let _ = w_case.ctx.run_ui(raw(), |ui| app.run_root_ui(ui));
            let out = w_case.ctx.run_ui(raw(), |ui| app.run_root_ui(ui));
            let logical_w = w_case.ctx.content_rect().width();
            let rect = w_case.ctx.memory(|m| m.area_rect(settings_window_id())).expect("Settings window rect");
            assert!(
                rect.width() <= logical_w + 1.0,
                "Settings width {:.1} overflows logical viewport {logical_w:.1} (vp {vp_w} at zoom {zoom})",
                rect.width()
            );
            let drawn = texts(&out.shapes);
            assert!(drawn.iter().any(|t| t == "Theme:"), "missing Theme: label at ({vp_w}, {zoom})");
            assert!(drawn.iter().any(|t| t == "Follow the system"), "missing Follow the system at ({vp_w}, {zoom})");
            assert!(!drawn.iter().any(|t| t == "Dracula"), "theme chip grid should be gone when closed at ({vp_w}, {zoom})");
        }
        app.prefs.zoom = 1.0;

        // Interactive click opens the grouped Theme selector ComboBox via AccessKit and switches the active theme.
        app.prefs.density = 0;
        let _ = w.settle(&mut app);
        let out_combo = w.ctx.run_ui(egui::RawInput::default(), |ui| app.run_root_ui(ui));
        let combo_h = out_combo.platform_output.accesskit_update.as_ref()
            .and_then(|u| u.nodes.iter().find(|(_, n)| n.role() == Role::ComboBox && n.label() == Some("Theme selector")))
            .and_then(|(_, n)| n.bounds())
            .map(|b| (b.y1 - b.y0) as f32)
            .expect("Theme selector combo bounds");
        assert!(combo_h >= 18.0, "theme combo height {combo_h:.1} < 18.0 in compact density");
        app.prefs.density = 1;
        let (_, said) = w.settle(&mut app);
        let (open_drawn, open_said) = w.click(&mut app, &said, Role::ComboBox, "Theme selector");
        // AccessKit (`open_said`) exposes every item inside the scrollable ComboBox popup even when clipped past 360px.
        let open_labels: Vec<&str> = open_drawn
            .iter()
            .map(String::as_str)
            .chain(open_said.iter().map(|(_, _, l, _)| l.as_str()))
            .collect();
        for group in tone::ThemeGroup::ALL {
            assert!(open_labels.contains(&group.label()), "missing group header {} in open theme dropdown", group.label());
        }
        for theme in tone::ThemeId::ALL {
            assert!(open_labels.contains(&theme.label()), "missing theme {} in open theme dropdown", theme.label());
        }
        let _ = w.click(&mut app, &open_said, Role::Button, "Dracula");
        assert_eq!(app.prefs.theme(), "dracula");

        // 3. Every theme + "system" renders cleanly across Settings, Edit pages, Memories, and Compare.
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        let mut empty_app = App::new(vec![], Prefs::default());
        for slug in std::iter::once("system").chain(tone::ThemeId::ALL.iter().map(|t| t.slug())) {
            app.prefs.set_theme(slug);
            app.show_settings = true;
            app.mode = Mode::Edit;
            for view in [View::Main, View::Tab(tab0.clone()), View::Memories] {
                app.view = view;
                let _ = w.settle(&mut app);
            }
            if let Some(id) = tone::ThemeId::from_slug(slug) {
                assert_eq!(tone::palette_of(&w.ctx.global_style().visuals).panel, id.palette().panel, "active panel mismatch for {slug}");
            }
            app.show_settings = false;
            (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
            let _ = w.settle(&mut app);

            empty_app.prefs.set_theme(slug);
            let _ = w.settle(&mut empty_app);
        }

        done(&dir, &user);
    }

    #[test]
    fn compare_group_copy_button_never_clips_across_densities_and_themes() {
        fn has_text_shape(s: &egui::Shape, needle: &str) -> bool {
            match s {
                egui::Shape::Text(t) => t.galley.text().contains(needle),
                egui::Shape::Vec(v) => v.iter().any(|child| has_text_shape(child, needle)),
                _ => false,
            }
        }

        let (mut app, dir, user) = sample_app("mv_cmp_copy_clip", Some(stub_menus));
        let b = app.doc.as_ref().unwrap().edited.clone();
        let base_cam = b.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);

        for (theme, density, with_base) in [
            ("one-dark", 0_u8, false),
            ("one-dark", 1, false),
            ("one-dark", 2, false),
            ("hc-dark", 2, false),
            ("github-light", 1, false),
            ("one-dark", 1, true),
        ] {
            app.base = with_base.then(|| (PathBuf::from("base.DAT"), base_cam.clone()));
            app.cols = if with_base {
                vec![Col::base(0), Col::a(0), Col::b(0)]
            } else {
                vec![Col::a(0), Col::b(0)]
            };
            assert_eq!(app.three_cols().is_some(), with_base);
            app.prefs.set_theme(theme);
            app.prefs.density = density;
            let w = Window::new();
            let raw = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1150.0))),
                ..Default::default()
            };
            let _ = w.ctx.run_ui(raw(), |ui| app.run_root_ui(ui));
            let out = w.ctx.run_ui(raw(), |ui| app.run_root_ui(ui));

            let style = w.ctx.global_style();
            let min_btn_h = w.ctx.fonts_mut(|f| f.row_height(&egui::TextStyle::Button.resolve(&style)))
                + 2.0 * style.spacing.button_padding.y;
            let stroke_w = style.visuals.widgets.inactive.bg_stroke.width;

            let btn_bounds: Vec<egui::accesskit::Rect> = out.platform_output.accesskit_update.as_ref()
                .map(|u| {
                    u.nodes.iter()
                        .filter(|(_, n)| n.role() == Role::Button && n.label() == Some("Copy group ▾"))
                        .filter_map(|(_, n)| n.bounds())
                        .collect()
                })
                .unwrap_or_default();
            assert!(!btn_bounds.is_empty(), "expected Copy group button for ({theme}, density={density}, base={with_base})");

            let copy_clips: Vec<egui::Rect> = out.shapes.iter()
                .filter(|cs| has_text_shape(&cs.shape, "Copy group"))
                .map(|cs| cs.clip_rect)
                .collect();
            assert!(!copy_clips.is_empty(), "expected painted Copy group shape for ({theme}, density={density})");

            let half_stroke = stroke_w * 0.5;
            let mut checked = 0_usize;

            for bnd in &btn_bounds {
                let bh = (bnd.y1 - bnd.y0) as f32;
                assert!(bh >= min_btn_h - 0.5, "button height {bh:.1} < min {min_btn_h:.1}");
                if (bnd.y0 as f32) < 0.0 || (bnd.y1 as f32) > 1050.0 {
                    continue;
                }
                let ym = (bnd.y0 + bnd.y1) as f32 * 0.5;
                let hit = copy_clips.iter().find(|c| {
                    c.contains(egui::pos2((bnd.x0 + bnd.x1) as f32 * 0.5, ym))
                }).unwrap_or_else(|| panic!("matching clip_rect for visible Copy group button ({theme}, d={density}, base={with_base}): bnd={bnd:?}, clips={copy_clips:?}"));
                assert!(hit.left() <= bnd.x0 as f32 - half_stroke, "left border clipped ({theme}, d={density}, base={with_base}): clip {:?} vs btn {:?}", hit, bnd);
                assert!(hit.top() <= bnd.y0 as f32 - half_stroke, "top border clipped ({theme}, d={density}, base={with_base}): clip {:?} vs btn {:?}", hit, bnd);
                assert!(hit.bottom() >= bnd.y1 as f32 + half_stroke, "bottom border clipped ({theme}, d={density}, base={with_base}): clip {:?} vs btn {:?}", hit, bnd);
                assert!(hit.right() >= bnd.x1 as f32 + half_stroke, "right border clipped ({theme}, d={density}, base={with_base}): clip {:?} vs btn {:?}", hit, bnd);
                checked += 1;
            }
            assert!(checked >= 2, "expected at least 2 fully visible Copy group buttons checked, got {checked} ({theme}, d={density}, base={with_base})");
        }

        done(&dir, &user);
    }

    #[test]
    fn compare_pane_highlighting_keyboard_navigation_and_editing() {
        fn accent_bars(out: &egui::FullOutput, accent: Color32) -> Vec<egui::Rect> {
            fn walk(s: &egui::Shape, accent: Color32, out: &mut Vec<egui::Rect>) {
                match s {
                    egui::Shape::Rect(r) if r.fill == accent && (r.rect.height() - 2.0).abs() < 0.5 && r.rect.width() > 80.0 => {
                        out.push(r.rect);
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|c| walk(c, accent, out)),
                    _ => {}
                }
            }
            let mut out_bars = Vec::new();
            for cs in &out.shapes {
                walk(&cs.shape, accent, &mut out_bars);
            }
            out_bars
        }

        let (mut app, dir, user) = sample_app("mv_cmp_kbd", Some(stub_menus));
        app.recovered.clear();
        let b = app.doc.as_ref().unwrap().edited.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff, app.focus) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false, Focus::Tabs);

        let mut w = Window::new();
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        let press = |w: &mut Window, app: &mut App, key: egui::Key, modifiers: egui::Modifiers| -> egui::FullOutput {
            let ev = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
            let raw = |mods, mut events: Vec<egui::Event>| {
                events.insert(0, egui::Event::ModifiersChanged(mods));
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                    events: crate::test_support::with_test_modifiers(events),
                    ..Default::default()
                }
            };
            let _ = w.ctx.run_ui(raw(modifiers, vec![ev]), |ui| app.run_root_ui(ui));
            w.ctx.run_ui(raw(egui::Modifiers::NONE, vec![]), |ui| app.run_root_ui(ui))
        };
        let step_empty = |w: &mut Window, app: &mut App| -> egui::FullOutput {
            let raw = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                ..Default::default()
            };
            let _ = w.ctx.run_ui(raw(), |ui| app.run_root_ui(ui));
            w.ctx.run_ui(raw(), |ui| app.run_root_ui(ui))
        };

        let out_menu = step_empty(&mut w, &mut app);
        let accent = tone::focus(&w.ctx.global_style().visuals);
        let menu_bars = accent_bars(&out_menu, accent);
        assert!(menu_bars.iter().any(|r| r.left() < 200.0 && r.width() < 260.0), "sidebar accent bar missing in Menu focus: {menu_bars:?}");
        assert!(!menu_bars.iter().any(|r| r.width() > 400.0), "matrix bar should not be accented while Menu focused: {menu_bars:?}");
        assert!(texts(&out_menu.shapes).iter().any(|t| t.contains("Pane: Menu")), "missing Menu pane status");

        // 1. Right enters Matrix pane on first setting row; pane highlight moves to Matrix.
        let out_mat = press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.focus, Focus::Items);
        assert!(app.cmp_mem.diff_cursor.is_some() && app.cmp_mem.cmp_head.is_none());
        let mat_bars = accent_bars(&out_mat, accent);
        assert!(mat_bars.iter().any(|r| r.width() > 400.0), "matrix accent bar missing in Matrix focus: {mat_bars:?}");
        assert!(!mat_bars.iter().any(|r| r.left() < 200.0 && r.width() < 260.0), "sidebar bar should be inactive in Matrix focus: {mat_bars:?}");
        assert!(texts(&out_mat.shapes).iter().any(|t| t.contains("Pane: Matrix")));

        // 2. Step Up onto Group heading, then Tab heading; fold/unfold with Left/Right/Enter; Left on folded Tab returns to Menu.
        let first_ri = app.cmp_mem.diff_cursor.unwrap();
        press(&mut w, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
        assert!(matches!(app.cmp_mem.cmp_head.as_ref(), Some((_, g)) if !g.is_empty()), "expected Group heading, got {:?}", app.cmp_mem.cmp_head);
        let grp_key = app.cmp_mem.cmp_head.clone().unwrap();
        press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(app.cmp_mem.matrix_closed.contains(&grp_key), "Enter folds focused Group heading");
        press(&mut w, &mut app, egui::Key::Space, egui::Modifiers::NONE);
        assert!(!app.cmp_mem.matrix_closed.contains(&grp_key), "Space unfolds focused Group heading");

        press(&mut w, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
        let tab_key = app.cmp_mem.cmp_head.clone().expect("expected Tab heading above first Group");
        assert!(tab_key.1.is_empty(), "expected Tab heading key: {tab_key:?}");
        // Default fold_arrow_mode ("camera") moves straight to Menu without folding the Tab heading.
        press(&mut w, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert!(!app.cmp_mem.matrix_closed.contains(&tab_key) && app.focus == Focus::Tabs, "Default Sony camera mode moves straight to Menu without collapsing Tab heading");
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        app.cmp_mem.cmp_head = Some(tab_key.clone());
        app.cmp_mem.diff_cursor = None;
        let _ = step_empty(&mut w, &mut app);
        // Opt-in "tree" mode folds on first Left, returns to Menu on second Left.
        app.prefs.fold_arrow_mode = "tree".into();
        press(&mut w, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert!(app.cmp_mem.matrix_closed.contains(&tab_key) && app.focus == Focus::Items, "Left folds open Tab heading");
        press(&mut w, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(app.focus, Focus::Tabs, "Left on folded Tab heading returns to Menu pane");
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.focus, Focus::Items);
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert!(!app.cmp_mem.matrix_closed.contains(&tab_key), "Right unfolds folded Tab heading");
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.cmp_mem.cmp_head.as_ref(), Some(&grp_key), "Right on open Tab steps into first Group");
        press(&mut w, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
        assert!(app.cmp_mem.cmp_head.is_none() && app.cmp_mem.diff_cursor == Some(first_ri), "Down returns to first row");
        app.prefs.fold_arrow_mode.clear();

        // 3. PageDown/End/Home move vertically, and Left/Right step horizontally across columns.
        press(&mut w, &mut app, egui::Key::End, egui::Modifiers::NONE);
        let last_ri = app.cmp_mem.diff_cursor.expect("End selects last row");
        assert!(last_ri > first_ri);
        press(&mut w, &mut app, egui::Key::Home, egui::Modifiers::NONE);
        assert_eq!(app.cmp_mem.cmp_head.as_ref(), Some(&tab_key), "Home returns to top Tab heading");
        press(&mut w, &mut app, egui::Key::PageDown, egui::Modifiers::NONE);
        assert!(app.cmp_mem.diff_cursor.is_some());

        app.cmp_mem.cmp_head = None;
        app.cmp_mem.diff_cursor = Some(first_ri);
        app.cmp_mem.cmp_col = 0;
        let _ = step_empty(&mut w, &mut app);
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.cmp_mem.cmp_col, 1, "Right moves from column 0 to column 1");
        press(&mut w, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(app.cmp_mem.cmp_col, 0, "Left moves back to column 0");
        press(&mut w, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(app.focus, Focus::Tabs, "Left from column 0 returns to Menu pane");
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.focus, Focus::Items);

        // 4. Keyboard editing: enum (cancel with Escape, edit File A and File B with Enter), numeric range, and text.
        let cmp_menu = app.compare_menu();
        let rows = app.compare_rows(cmp_menu.as_deref(), &app.compare_key(), "");
        let enum_ri = rows.iter().position(|r| {
            let s = &r.2[0];
            app.cell_editable(Col::a(0), &r.2)
                && app.edit_range(s).is_none()
                && s.text.is_none()
                && s.option_tree().is_none()
                && app.offered_values(s, 0).len() >= 2
        }).expect("editable enum row");
        let enum_s = rows[enum_ri].2[0].clone();
        let before_a = app.col_value(Col::a(0), &enum_s);
        let offered_a = app.offered_values(&enum_s, 0);
        let enum_step = if before_a.and_then(|v| offered_a.iter().position(|(x, _)| *x == v)).unwrap_or(0) == 0 {
            egui::Key::ArrowDown
        } else {
            egui::Key::ArrowUp
        };

        (app.cmp_mem.cmp_head, app.cmp_mem.diff_cursor, app.cmp_mem.cmp_col, app.cmp_mem.scroll_to_row) = (None, Some(enum_ri), 0, Some(enum_ri));
        let _ = step_empty(&mut w, &mut app);
        let out_pick = press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(app.cmp_mem.cmp_picker_id.get().is_some(), "Enter opens Compare value picker on editable cell");
        assert!(texts(&out_pick.shapes).iter().any(|t| t.contains("Pane: Value")));
        press(&mut w, &mut app, enum_step, egui::Modifiers::NONE);
        press(&mut w, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(app.cmp_mem.cmp_picker_id.get().is_none(), "Escape closes Compare picker");
        assert_eq!(app.col_value(Col::a(0), &enum_s), before_a, "Escape cancels without committing");

        press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        press(&mut w, &mut app, enum_step, egui::Modifiers::NONE);
        press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(app.cmp_mem.cmp_picker_id.get().is_none(), "Enter commits enum option and closes picker");
        assert_ne!(app.col_value(Col::a(0), &enum_s), before_a, "File A value edited via keyboard");

        // Edit File B on the same row after moving to column 1.
        let before_b = app.col_value(Col::b(0), &enum_s);
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.cmp_mem.cmp_col, 1);
        press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        press(&mut w, &mut app, enum_step, egui::Modifiers::NONE);
        press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        assert_ne!(app.col_value(Col::b(0), &enum_s), before_b, "File B value edited via keyboard");

        // Alt+ArrowDown difference step + Alt+ArrowLeft copy still work seamlessly.
        let _ = step_empty(&mut w, &mut app);
        press(&mut w, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(app.cmp_mem.cmp_col, 0);
        if let Some(num_ri) = rows.iter().position(|r| {
            let s = &r.2[0];
            app.cell_editable(Col::a(0), &r.2) && s.text.is_none() && app.edit_range(s).is_some_and(|(lo, hi)| hi > lo)
        }) {
            let num_s = rows[num_ri].2[0].clone();
            let (lo, hi) = app.edit_range(&num_s).unwrap();
            let cur_n = app.col_value(Col::a(0), &num_s).unwrap();
            let n_key = if cur_n < hi { egui::Key::ArrowUp } else if cur_n > lo { egui::Key::ArrowDown } else { egui::Key::ArrowUp };
            (app.cmp_mem.cmp_head, app.cmp_mem.diff_cursor, app.cmp_mem.cmp_col, app.cmp_mem.scroll_to_row) = (None, Some(num_ri), 0, Some(num_ri));
            let _ = step_empty(&mut w, &mut app);
            press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
            assert!(app.cmp_mem.cmp_picker_id.get().is_some(), "numeric picker opened");
            press(&mut w, &mut app, n_key, egui::Modifiers::NONE);
            press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
            assert!(app.cmp_mem.cmp_picker_id.get().is_none(), "Enter commits numeric picker");
            assert_ne!(app.col_value(Col::a(0), &num_s), Some(cur_n), "numeric range value changed via keyboard");
        }

        if let Some(txt_ri) = rows.iter().position(|r| app.cell_editable(Col::a(0), &r.2) && r.2[0].text.is_some()) {
            (app.cmp_mem.cmp_head, app.cmp_mem.diff_cursor, app.cmp_mem.cmp_col, app.cmp_mem.scroll_to_row) = (None, Some(txt_ri), 0, Some(txt_ri));
            let _ = step_empty(&mut w, &mut app);
            press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
            assert!(app.cmp_mem.cmp_picker_id.get().is_some(), "text picker opened");
            assert!(crate::window::keys::typing(&w.ctx), "opening text picker focuses its TextEdit");
            press(&mut w, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
            assert!(app.cmp_mem.cmp_picker_id.get().is_none(), "Escape closes text picker cleanly");
        }

        // Alt+ArrowDown difference step & Alt+ArrowLeft copy still work without disturbing Focus.
        app.focus = Focus::Items;
        (app.cmp_mem.cmp_head, app.cmp_mem.diff_cursor, app.cmp_mem.cmp_col) = (None, Some(enum_ri), 0);
        let _ = step_empty(&mut w, &mut app);
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::ALT);
        assert_eq!(app.focus, Focus::Items);
        press(&mut w, &mut app, egui::Key::ArrowDown, egui::Modifiers::ALT);
        assert!(app.cmp_mem.diff_cursor.is_some() && app.cmp_mem.cmp_head.is_none());

        done(&dir, &user);
    }

    /// Compare omits the redundant bottom "Selected row:" text-copy dock so the comparison matrix keeps
    /// full vertical space, while keyboard row cursor navigation stays active and setting help appears on hover.
    #[test]
    fn compare_omits_bottom_selected_row_dock_and_keeps_row_cursor() {
        let (mut app, dir, user) = sample_app("mv_cmp_dock", Some(stub_menus));
        app.recovered.clear();
        let mut b = app.doc.as_ref().unwrap().edited.clone();
        let cmp_menu = app.schema.camera.menus.first().map(|m| m.name.as_str());
        let first_rows = app.compare_rows(cmp_menu, &BarKey::All, "");
        let s0 = first_rows[0].2[0].clone();
        other_value(&app, &mut b, &s0);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff, app.focus) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false, Focus::Items);

        let mut w = Window::new();
        let run_view = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> egui::FullOutput {
            let raw = |evs| egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                events: evs,
                ..Default::default()
            };
            let _ = w.ctx.run_ui(raw(events), |ui| app.run_root_ui(ui));
            w.ctx.run_ui(raw(vec![]), |ui| app.run_root_ui(ui))
        };

        let out0 = run_view(&mut w, &mut app, vec![]);
        let drawn0 = texts(&out0.shapes);
        assert!(!drawn0.iter().any(|t| t.contains("Selected row:")), "bottom Selected row dock must be removed: {drawn0:?}");
        assert!(!drawn0.iter().any(|t| t == "Copy all text" || t == "Copy text"), "bottom copy buttons must be removed");

        // Stepping down with ArrowDown from row 0 onto row 1 still updates diff_cursor cleanly without any bottom dock.
        app.cmp_mem.diff_cursor = Some(0);
        let _ = run_view(&mut w, &mut app, vec![]);
        let mut out1 = out0;
        for _ in 0..4 {
            out1 = run_view(&mut w, &mut app, vec![egui::Event::Key {
                key: egui::Key::ArrowDown,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]);
            if app.cmp_mem.diff_cursor == Some(1) && app.cmp_mem.cmp_head.is_none() {
                break;
            }
        }
        assert_eq!(app.cmp_mem.diff_cursor, Some(1));
        assert!(!texts(&out1.shapes).iter().any(|t| t.contains("Selected row:")));

        done(&dir, &user);
    }

    #[test]
    fn compare_column_header_reordering_uses_single_header_menu() {
        let (mut app, dir, user) = sample_app("mv_cmp_hdr_menu", Some(stub_menus));
        app.recovered.clear();
        let b = app.doc.as_ref().unwrap().edited.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff, app.focus) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false, Focus::Items);

        let mut w = Window::new();
        let run_view = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> egui::FullOutput {
            let raw = |evs| egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                events: evs,
                ..Default::default()
            };
            let _ = w.ctx.run_ui(raw(events), |ui| app.run_root_ui(ui));
            w.ctx.run_ui(raw(vec![]), |ui| app.run_root_ui(ui))
        };

        let out0 = run_view(&mut w, &mut app, vec![]);
        let drawn0 = texts(&out0.shapes);
        assert!(!drawn0.iter().any(|t| t == "◀" || t == "▶"), "duplicate inline column move buttons removed: {drawn0:?}");
        let mut chev_btns: Vec<(f32, _)> = out0.platform_output.accesskit_update.as_ref()
            .into_iter()
            .flat_map(|u| u.nodes.iter())
            .filter(|(_, n)| n.role() == Role::Button && n.label() == Some("▾"))
            .map(|(id, n)| (n.bounds().map_or(0.0, |b| b.x0 as f32), *id))
            .collect();
        chev_btns.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(chev_btns.len(), 2, "each compare column should expose one ▾ header menu button");

        let out_menu = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: chev_btns[1].1, data: None,
        })]);
        let drawn_menu = texts(&out_menu.shapes);
        assert!(drawn_menu.iter().any(|t| t == "Make baseline"));
        assert!(drawn_menu.iter().any(|t| t == "Move left"));
        assert!(drawn_menu.iter().any(|t| t == "Remove column"));

        let move_left_id = out_menu.platform_output.accesskit_update.as_ref()
            .and_then(|u| u.nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label() == Some("Move left")))
            .map(|(id, _)| *id)
            .expect("Move left menu button");
        let _ = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: move_left_id, data: None,
        })]);
        assert_eq!(app.cols, vec![Col::b(0), Col::a(0)]);

        done(&dir, &user);
    }

    #[test]
    fn pane_focus_bar_has_clear_gap_and_never_shifts_layout() {
        fn collect(shapes: &[egui::epaint::ClippedShape], accent: Color32) -> (Vec<egui::Rect>, Vec<(egui::Pos2, String)>) {
            fn walk(s: &egui::Shape, accent: Color32, bars: &mut Vec<egui::Rect>, txt: &mut Vec<(egui::Pos2, String)>) {
                match s {
                    egui::Shape::Rect(r) if r.fill == accent && (r.rect.height() - 2.0).abs() < 0.25 && r.rect.width() > 80.0 => {
                        bars.push(r.rect);
                    }
                    egui::Shape::Text(t) => txt.push((t.pos, t.galley.text().to_string())),
                    egui::Shape::Vec(v) => v.iter().for_each(|c| walk(c, accent, bars, txt)),
                    _ => {}
                }
            }
            let (mut bars, mut txt) = (Vec::new(), Vec::new());
            shapes.iter().for_each(|c| walk(&c.shape, accent, &mut bars, &mut txt));
            (bars, txt)
        }

        let (mut app, dir, user) = sample_app("mv_pane_gap", Some(stub_menus));
        app.recovered.clear();
        let b = app.doc.as_ref().unwrap().edited.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        let tab0 = app.schema.tabs[0].clone();
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        app.prefs.groups_rail_mode = Some(RailMode::PinnedOpen);
        let mut w = Window::new();

        let render = |w: &mut Window, app: &mut App| -> egui::FullOutput {
            let raw = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                ..Default::default()
            };
            let _ = w.ctx.run_ui(raw(), |ui| app.run_root_ui(ui));
            w.ctx.run_ui(raw(), |ui| app.run_root_ui(ui))
        };

        for density in [0_u8, 1, 2] {
            app.prefs.density = density;
            app.mode = Mode::Edit;
            app.view = View::Tab(tab0.clone());
            let mut edit_head_ys: Vec<(f32, f32)> = Vec::new();
            for focus in [Focus::Tabs, Focus::Groups, Focus::Items, Focus::Detail] {
                app.focus = focus;
                let out = render(&mut w, &mut app);
                let accent = tone::focus(&w.ctx.global_style().visuals);
                let (bars, txt) = collect(&out.shapes, accent);
                assert_eq!(bars.len(), 1, "expected 1 active pane focus bar in Edit {focus:?} density {density}");
                let bar = bars[0];
                let min_text_top = txt.iter()
                    .filter(|(p, t)| !t.trim().is_empty() && p.y >= bar.top() - 1.0 && p.x >= bar.left() - 2.0 && p.x <= bar.right() + 2.0)
                    .map(|(p, _)| p.y)
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    min_text_top - bar.bottom() >= 7.5,
                    "pane focus bar too close to text in Edit {focus:?} d={density}: bar_bottom={}, text_top={min_text_top}",
                    bar.bottom()
                );
                let menu_y = txt.iter().find(|(_, t)| t == "Menu").map(|(p, _)| p.y).expect("Menu heading");
                let tab_y = txt.iter().filter(|(_, t)| t == &tab0).map(|(p, _)| p.y).min_by(|a, b| a.total_cmp(b)).expect("tab heading");
                edit_head_ys.push((menu_y, tab_y));
            }
            for wpair in edit_head_ys.windows(2) {
                assert!((wpair[0].0 - wpair[1].0).abs() < 0.01 && (wpair[0].1 - wpair[1].1).abs() < 0.01, "focus change shifted Edit layout: {edit_head_ys:?}");
            }

            (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
            let mut cmp_head_ys: Vec<(f32, f32)> = Vec::new();
            for focus in [Focus::Tabs, Focus::Items] {
                app.focus = focus;
                let out = render(&mut w, &mut app);
                let accent = tone::focus(&w.ctx.global_style().visuals);
                let (bars, txt) = collect(&out.shapes, accent);
                assert_eq!(bars.len(), 1, "expected 1 active pane focus bar in Compare {focus:?} density {density}");
                let bar = bars[0];
                let min_text_top = txt.iter()
                    .filter(|(p, t)| !t.trim().is_empty() && p.y >= bar.top() - 1.0 && p.x >= bar.left() - 2.0 && p.x <= bar.right() + 2.0)
                    .map(|(p, _)| p.y)
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    min_text_top - bar.bottom() >= 7.5,
                    "pane focus bar too close to text in Compare {focus:?} d={density}: bar_bottom={}, text_top={min_text_top}",
                    bar.bottom()
                );
                let menu_y = txt.iter().find(|(_, t)| t == "Menu").map(|(p, _)| p.y).expect("Compare Menu heading");
                let setting_y = txt.iter().find(|(_, t)| t == "Setting").map(|(p, _)| p.y).expect("Compare Setting header");
                cmp_head_ys.push((menu_y, setting_y));
            }
            assert!((cmp_head_ys[0].0 - cmp_head_ys[1].0).abs() < 0.01 && (cmp_head_ys[0].1 - cmp_head_ys[1].1).abs() < 0.01, "focus change shifted Compare layout: {cmp_head_ys:?}");
        }

        done(&dir, &user);
    }

    #[test]
    fn muted_selection_uses_neutral_surface_fill() {
        let w = Window::new();
        for id in tone::ThemeId::ALL {
            let p = id.palette();
            w.ctx.set_visuals(tone::visuals_for(*id));
            let mut seen = None;
            let _ = w.ctx.run_ui(egui::RawInput::default(), |root_ui| { egui::CentralPanel::default().show(root_ui, |ui| {
                    App::with_muted_selection(ui, false, |ui| {
                        seen = Some((ui.visuals().selection.bg_fill, ui.visuals().selection.stroke.color));
                    });
                });
            });
            let (bg, fg) = seen.expect("muted selection captured");
            assert_eq!(bg, tone::neutral_muted_bg(p), "{}: muted selection bg {:?} must use neutral surface fill", id.slug(), bg);
            assert_ne!(bg, p.sel_bg, "{}: muted selection bg must not glow active Sony orange", id.slug());
            assert_eq!(fg, p.strong, "{}: muted selection fg {:?} must use strong readable text", id.slug(), fg);
        }
    }

    #[test]
    fn edit_mode_identifies_active_file_and_swaps_with_b() {
        let (mut app, dir, user) = sample_app("mv_edit_active_file", Some(stub_menus));
        app.recovered.clear();
        let dir_a = dir.join("dir_a");
        let dir_b = dir.join("dir_b");
        std::fs::create_dir_all(&dir_a).unwrap();
        std::fs::create_dir_all(&dir_b).unwrap();
        let p_a = dir_a.join("CAMSET01.DAT");
        let p_b = dir_b.join("CAMSET01.DAT");
        let p_base = dir.join("CAMSET00.DAT");
        std::fs::write(&p_a, SAMPLE_BYTES).unwrap();
        std::fs::write(&p_b, SAMPLE_BYTES).unwrap();
        std::fs::write(&p_base, SAMPLE_BYTES).unwrap();

        app.open_now(p_a).unwrap();
        app.open_compare_now(p_b).unwrap();
        app.open_base(p_base);

        assert_eq!(app.display_name_for(Src::A), "CAMSET01.DAT (dir_a)");
        assert_eq!(app.display_name_for(Src::B), "CAMSET01.DAT (dir_b)");
        assert_eq!(app.display_name_for(Src::Base), "CAMSET00.DAT");

        app.mode = Mode::Edit;
        assert!(app.current_window_title().starts_with("Editing File A: CAMSET01.DAT (dir_a) — "));

        let mut w = Window::new();
        let run_view = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> egui::FullOutput {
            let raw = |evs| egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                events: evs,
                ..Default::default()
            };
            let _ = w.ctx.run_ui(raw(events), |ui| app.run_root_ui(ui));
            w.ctx.run_ui(raw(vec![]), |ui| app.run_root_ui(ui))
        };

        let out0 = run_view(&mut w, &mut app, vec![]);
        let drawn0 = texts(&out0.shapes);
        assert!(drawn0.iter().any(|t| t == "Editing File A: CAMSET01.DAT (dir_a)"), "expected File A banner: {drawn0:?}");
        assert!(drawn0.iter().any(|t| t == "A · CAMSET01.DAT (dir_a)"));
        assert!(drawn0.iter().any(|t| t == "⇄ Swap to File B (CAMSET01.DAT (dir_b))"));
        assert!(drawn0.iter().any(|t| t == "Base: CAMSET00.DAT (read-only)"));

        // Make an edit on File A, then click Swap to File B via AccessKit
        let s = app.schema.settings.iter()
            .find(|x| x.scalar && x.range.is_none() && x.text.is_none() && x.area == "global" && x.values.len() >= 2
                && app.shape_ok_in(x, 0) && app.locked_why(x, 0).is_none() && x.copies.is_empty() && x.copy_of.is_none())
            .cloned().unwrap();
        let orig = app.col_value(Col::a(0), &s).unwrap();
        let other = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != orig).unwrap();
        assert!(app.apply(vec![Action::Set(0, s.slot(), other)]).is_none());
        assert_eq!((app.unsaved_for(Src::A), app.unsaved_for(Src::B)), (1, 0));

        let out_dirty = run_view(&mut w, &mut app, vec![]);
        let swap_id = out_dirty.platform_output.accesskit_update.as_ref()
            .and_then(|u| u.nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label() == Some("⇄ Swap to File B (CAMSET01.DAT (dir_b))")))
            .map(|(id, _)| *id)
            .expect("Swap to File B button");
        let out_swapped = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: swap_id, data: None })]);
        assert_eq!(app.display_name_for(Src::A), "CAMSET01.DAT (dir_b)");
        assert_eq!(app.display_name_for(Src::B), "CAMSET01.DAT (dir_a)");
        assert_eq!((app.unsaved_for(Src::A), app.unsaved_for(Src::B)), (0, 1));
        assert!(app.current_window_title().starts_with("Editing File A: CAMSET01.DAT (dir_b) — "));
        let drawn_swapped = texts(&out_swapped.shapes);
        assert!(drawn_swapped.iter().any(|t| t == "Editing File A: CAMSET01.DAT (dir_b)"));
        assert!(drawn_swapped.iter().any(|t| t == "A · CAMSET01.DAT (dir_b)"));
        assert!(drawn_swapped.iter().any(|t| t == "⇄ Swap to File B (CAMSET01.DAT (dir_a))"));

        // Undo continues to undo the edit even after it moved to File B
        app.undo();
        assert_eq!((app.unsaved_for(Src::A), app.unsaved_for(Src::B)), (0, 0));

        // Closing File A while B remains open disables Edit mode, and swap_a_b promotes B back to A
        app.mode = Mode::Compare;
        app.close_a_now();
        let out_closed = run_view(&mut w, &mut app, vec![]);
        let edit_disabled = out_closed.platform_output.accesskit_update.as_ref()
            .and_then(|u| u.nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label() == Some("Edit")))
            .is_some_and(|(_, n)| n.is_disabled());
        assert!(edit_disabled, "Edit mode button should be disabled when File A is closed and File B is open");
        assert!(app.swap_a_b());
        assert!(app.doc.is_some() && app.compare.is_none());

        done(&dir, &user);
    }

    #[test]
    fn memory_sets_grouped_pickers_and_expert_section_tooltips() {
        let (mut app, dir, user) = sample_app("mv_mem_grouped", Some(stub_menus));
        app.recovered.clear();
        assert_eq!(app.section_tooltip(4), "Movie Memory 1");

        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::a(1)], false);
        let mut w = Window::new();
        let (drawn_cmp, said_cmp) = w.settle(&mut app);
        for hdr in ["Stills:", "Movie:", "S&Q:", "Time-lapse:"] {
            assert!(drawn_cmp.iter().any(|t| t == hdr), "missing grouped picker label {hdr:?}: {drawn_cmp:?}");
        }
        assert!(!drawn_cmp.iter().any(|t| t == "S4" || t == "S10" || t == "S12"), "legacy S4-S12 picker labels removed: {drawn_cmp:?}");
        for a11y in ["A Still 1", "A Movie 1", "A S&Q 1", "A TL 1"] {
            assert!(said_cmp.iter().any(|(_, _, lbl, _)| lbl == a11y), "missing AccessKit picker label {a11y:?}");
        }

        // Memories page shows Compare-style grouped mode & slot toggles (`Stills: | Live | 1 | 2 | 3`, …).
        (app.mode, app.view) = (Mode::Edit, View::Memories);
        let (drawn_mem, said_mem) = w.settle(&mut app);
        for hdr in ["Stills:", "Movie:", "S&Q:", "Time-lapse:", "Live", "1", "2", "3"] {
            assert!(drawn_mem.iter().any(|t| t == hdr), "missing Compare-style Memories toggle {hdr:?}: {drawn_mem:?}");
        }
        for a11y in ["Stills group", "Stills Live", "Stills Still 1", "Movie Movie 1"] {
            assert!(said_mem.iter().any(|(_, _, lbl, _)| lbl == a11y), "missing Memories AccessKit toggle label {a11y:?}");
        }

        // Turning Expert technical details on appends `(section N)` in section tooltips, plus `(Empty)` on unregistered slots.
        app.prefs.expert = true;
        app.sync_expert_state();
        assert_eq!(app.section_tooltip(4), "Movie Memory 1 (section 4)");
        assert!(
            app.col_hover(Col::a(10)).starts_with("Time-lapse Memory 1 (section 10) (Not set up)\n"),
            "unexpected empty-slot col_hover: {}",
            app.col_hover(Col::a(10))
        );
        let filled_s = app.schema.settings.iter().find(|s| s.in_sets && s.area == "set" && s.name == "Memory slot filled").unwrap().clone();
        let reg_v = filled_s.values.iter().find_map(|(v, l)| l.starts_with("Registered").then_some(*v)).unwrap();
        app.apply(vec![Action::Set(10, filled_s.slot(), reg_v)]);
        assert_eq!(app.col_hover(Col::a(10)), "Time-lapse Memory 1 (section 10)");

        done(&dir, &user);
    }

    #[test]
    fn compare_segmented_filter_and_beyond_compare_toolbar() {
        let (mut app, dir, user) = sample_app("mv_cmp_bc_parity", Some(stub_menus));
        app.recovered.clear();
        let p_a = dir.join("A.DAT");
        let p_b = dir.join("B.DAT");
        std::fs::write(&p_a, SAMPLE_BYTES).unwrap();
        std::fs::write(&p_b, SAMPLE_BYTES).unwrap();
        app.open_now(p_a).unwrap();
        app.open_compare_now(p_b).unwrap();

        (app.mode, app.cols, app.focus) = (Mode::Compare, vec![Col::a(0), Col::b(0)], Focus::Items);
        app.cmp_mem.matrix_closed.clear();
        let cols_ab = vec![Col::a(0), Col::b(0)];
        let qualifies = |app: &App, x: &Setting| x.area == "global" && x.scalar && x.range.is_none() && x.text.is_none()
            && x.copies.is_empty() && x.copy_of.is_none() && !x.expert
            && x.offered(false).len() >= 2 && app.shape_ok_in(x, 0) && app.locked_why(x, 0).is_none()
            && app.combined_fraction(x).is_none();
        let all_rows = app.compare_rows_in(app.compare_menu().as_deref(), &BarKey::All, "", &cols_ab);
        let chosen_tab = all_rows.iter()
            .map(|(tab, _, _)| tab.clone())
            .find(|tab| {
                let rows = app.compare_rows_in(app.compare_menu().as_deref(), &BarKey::Tab(tab.clone()), "", &cols_ab);
                let mut seen = Vec::new();
                for r in rows.iter() {
                    if qualifies(&app, &r.2[0]) {
                        let t = app.compare_title(r);
                        if !seen.contains(&t) { seen.push(t); }
                    }
                }
                seen.len() >= 2
            })
            .expect("expected a Compare tab with at least two editable global live settings");
        app.cmp_mem.compare_entry = BarKey::Tab(chosen_tab);
        let tab_rows = app.compare_rows_in(app.compare_menu().as_deref(), &app.cmp_mem.compare_entry, "", &cols_ab);
        let mut picked = Vec::new();
        for r in tab_rows.iter() {
            if qualifies(&app, &r.2[0]) {
                let t = app.compare_title(r);
                if !picked.iter().any(|(_, pt, ps): &(&Row, String, Setting)| pt == &t || ps.slot() == r.2[0].slot()) {
                    picked.push((r, t, r.2[0].clone()));
                    if picked.len() == 2 { break; }
                }
            }
        }
        assert_eq!(picked.len(), 2, "expected two distinct editable settings in selected Compare tab");
        let (_, title_diff, s_diff) = picked[0].clone();
        let (_, title_same, _s_same) = picked[1].clone();
        let orig_diff = app.col_value(Col::a(0), &s_diff).unwrap();
        let alt_diff = s_diff.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != orig_diff).unwrap();
        assert!(app.apply(vec![Action::Set(0, s_diff.slot(), alt_diff)]).is_none());

        app.set_diff_filter(DiffFilter::All);

        let mut w = Window::new();
        let run_view = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> egui::FullOutput {
            let raw = |evs| egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                events: evs,
                ..Default::default()
            };
            let _ = w.ctx.run_ui(raw(events), |ui| app.run_root_ui(ui));
            w.ctx.run_ui(raw(vec![]), |ui| app.run_root_ui(ui))
        };

        let out_all = run_view(&mut w, &mut app, vec![]);
        let drawn_all = texts(&out_all.shapes);
        for lbl in ["⇄ Swap A ↔ B", "All", "Diffs", "Same", "← Copy Left", "Copy Right →"] {
            assert!(drawn_all.iter().any(|t| t == lbl), "missing Beyond Compare control {lbl:?}: {drawn_all:?}");
        }
        let has_row = |drawn: &[String], name: &str| drawn.iter().any(|t| t == name || t.starts_with(&format!("{name} ")));
        assert!(has_row(&drawn_all, &title_diff) && has_row(&drawn_all, &title_same), "All filter should show both rows: diff={title_diff:?}, same={title_same:?}, drawn={drawn_all:?}");

        // Switch to Diffs -> only s_diff shown
        let diffs_id = out_all.platform_output.accesskit_update.as_ref()
            .and_then(|u| u.nodes.iter().find(|(_, n)| n.label() == Some("Diffs")))
            .map(|(id, _)| *id)
            .expect("Diffs filter button");
        let out_diffs = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: diffs_id, data: None,
        })]);
        assert_eq!(app.diff_filter(), DiffFilter::Diffs);
        let drawn_diffs = texts(&out_diffs.shapes);
        assert!(has_row(&drawn_diffs, &title_diff), "Diffs filter must show differing row");
        assert!(!has_row(&drawn_diffs, &title_same), "Diffs filter must hide matching row");

        // Switch to Same -> only s_same shown
        let same_id = out_diffs.platform_output.accesskit_update.as_ref()
            .and_then(|u| u.nodes.iter().find(|(_, n)| n.label() == Some("Same")))
            .map(|(id, _)| *id)
            .expect("Same filter button");
        let out_same = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: same_id, data: None,
        })]);
        assert_eq!(app.diff_filter(), DiffFilter::Same);
        let drawn_same = texts(&out_same.shapes);
        assert!(has_row(&drawn_same, &title_same), "Same filter must show matching row");
        assert!(!has_row(&drawn_same, &title_diff), "Same filter must hide differing row");

        // Select Diffs row 0 (`s_diff`) and click Copy Right → toolbar button to copy A -> B
        app.set_diff_filter(DiffFilter::Diffs);
        app.cmp_mem.diff_cursor = Some(0);
        app.cmp_mem.cmp_col = 0;
        let out_sel = run_view(&mut w, &mut app, vec![]);
        let cp_right_id = out_sel.platform_output.accesskit_update.as_ref()
            .and_then(|u| u.nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label() == Some("Copy Right →")))
            .map(|(id, _)| *id)
            .expect("Copy Right toolbar button");
        let _ = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: cp_right_id, data: None,
        })]);
        assert_eq!(app.col_value(Col::b(0), &s_diff), Some(alt_diff), "Copy Right toolbar button copied A into B");

        // Cmd/Ctrl+U swaps File A and File B in Compare
        let _ = run_view(&mut w, &mut app, vec![egui::Event::Key {
            key: egui::Key::U,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }]);
        assert_eq!(app.display_name_for(Src::A), "B.DAT");
        assert_eq!(app.display_name_for(Src::B), "A.DAT");

        // Drag-reorder column helper `move_col` shifts columns cleanly
        app.cols = vec![Col::a(0), Col::a(1), Col::b(0)];
        app.cmp_mem.cmp_col = 1;
        assert!(app.move_col(2, 0));
        assert_eq!(app.cols, vec![Col::b(0), Col::a(0), Col::a(1)]);
        assert_eq!(app.cmp_mem.cmp_col, 2, "focused column tracks moved slice");

        done(&dir, &user);
    }

    #[test]
    fn sq_timelapse_label_key_save_all_and_cross_mode_matrix_ui() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let sq = app.schema.camera.menus.iter().find(|m| m.name == "S&Q").expect("S&Q menu def");
        assert_eq!(sq.display_label(), "S&Q / Time-lapse");

        // Menu selector renders "S&Q / Time-lapse" while selecting internal "S&Q" menu
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        assert!(
            said.iter().any(|(_, r, l, _)| *r == Role::Button && l == "S&Q / Time-lapse"),
            "menu selector must render 'S&Q / Time-lapse'"
        );
        let (_, after_sq) = w.click(&mut app, &said, Role::Button, "S&Q / Time-lapse");
        assert_eq!(app.menu.as_ref().map(|m| m.name.as_str()), Some("S&Q"));
        assert!(after_sq.iter().any(|(_, r, l, _)| *r == Role::Button && l == "S&Q / Time-lapse"));
        let _ = w.click(&mut app, &after_sq, Role::Button, "Still");

        // Setup > Operation Customize: toggle "Compare across modes (...)" and filter by "Only differences"
        app.select(Some(View::Tab("Setup".into())), Some("Operation Customize".into()), None);
        app.fold_all(false);
        let (_, op_said) = w.settle(&mut app);
        let cmp_lbl = op_said
            .iter()
            .find(|(_, r, l, _)| *r == Role::Button && l.starts_with("Compare across modes"))
            .map(|(_, _, l, _)| l.clone())
            .expect("Compare across modes button");
        let (mat_drawn, mat_said) = w.click(&mut app, &op_said, Role::Button, &cmp_lbl);
        for expected in ["Control", "Still", "Movie", "Playback"] {
            assert!(mat_drawn.iter().any(|t| t == expected), "cross-mode matrix missing column {expected:?}: {mat_drawn:?}");
        }
        let diff_chk = mat_said
            .iter()
            .find(|(_, r, l, _)| *r == Role::CheckBox && l.starts_with("Only differences"))
            .map(|(_, _, l, _)| l.clone())
            .expect("Only differences checkbox");
        let (after_diff_drawn, _) = w.click(&mut app, &mat_said, Role::CheckBox, &diff_chk);
        assert!(
            after_diff_drawn.len() < mat_drawn.len(),
            "Only differences must reduce visible matrix rows ({} -> {})",
            mat_drawn.len(),
            after_diff_drawn.len()
        );

        // KEY_SAVE_ALL quick-saves both File A and File B when dirty on saved working copies
        let (mut save_app, dir, user) = sample_app("save_all_shortcut", None);
        save_app.recovered.clear();
        let cam_bytes = crate::test_support::camera_file();
        let p_a = dir.join("A.DAT");
        let p_b = dir.join("B.DAT");
        std::fs::write(&p_a, &cam_bytes).unwrap();
        std::fs::write(&p_b, &cam_bytes).unwrap();
        save_app.open_now(p_a).unwrap();
        save_app.open_compare_now(p_b).unwrap();
        save_app.save_to_for(Src::A, dir.join("A_work.DAT"));
        save_app.save_to_for(Src::B, dir.join("B_work.DAT"));
        let pick = save_app.schema.settings.iter()
            .find(|x| x.area == "global" && x.scalar && x.range.is_none() && x.text.is_none()
                && x.copies.is_empty() && x.copy_of.is_none() && x.proved.is_some()
                && x.offered(false).len() >= 2 && save_app.shape_ok_in(x, 0) && save_app.locked_why(x, 0).is_none())
            .cloned().unwrap();
        let cur_val = save_app.col_value(Col::a(0), &pick).unwrap();
        let alt_val = pick.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != cur_val).unwrap();
        save_app.copy_txn.last_edit = None;
        assert!(save_app.apply(vec![Action::Set(0, pick.slot(), alt_val)]).is_none());
        save_app.copy_txn.last_edit = None;
        assert!(save_app.apply(vec![Action::For(Src::B, Box::new(Action::Set(0, pick.slot(), alt_val)))]).is_none());
        assert!(save_app.can_quick_save_for(Src::A) && save_app.can_quick_save_for(Src::B));
        let mut sw = Window::new();
        let _ = sw.settle(&mut save_app);
        let _ = sw.run(&mut save_app, vec![egui::Event::Key {
            key: KEY_SAVE_ALL.logical_key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: KEY_SAVE_ALL.modifiers,
        }]);
        assert_eq!(save_app.unsaved_for(Src::A), 0, "KEY_SAVE_ALL saved File A");
        assert_eq!(save_app.unsaved_for(Src::B), 0, "KEY_SAVE_ALL saved File B");
        done(&dir, &user);
    }

    fn collect_test_focus_bars(shapes: &[egui::epaint::ClippedShape], accent: Color32) -> (Vec<egui::Rect>, Vec<(egui::Pos2, String)>) {
        fn walk(s: &egui::Shape, accent: Color32, bars: &mut Vec<egui::Rect>, txt: &mut Vec<(egui::Pos2, String)>) {
            match s {
                egui::Shape::Rect(r) if r.fill == accent && (r.rect.height() - 2.0).abs() < 0.25 && r.rect.width() > 60.0 => {
                    bars.push(r.rect);
                }
                egui::Shape::Text(t) => txt.push((t.pos, t.galley.text().to_string())),
                egui::Shape::Vec(v) => v.iter().for_each(|c| walk(c, accent, bars, txt)),
                _ => {}
            }
        }
        let (mut bars, mut txt) = (Vec::new(), Vec::new());
        shapes.iter().for_each(|c| walk(&c.shape, accent, &mut bars, &mut txt));
        (bars, txt)
    }

    fn sized_step(w: &mut Window, app: &mut App, events: Vec<egui::Event>) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
            events: crate::test_support::with_test_modifiers(events),
            ..Default::default()
        };
        w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
    }

    fn sized_settle(w: &mut Window, app: &mut App) -> egui::FullOutput {
        let _ = sized_step(w, app, vec![]);
        sized_step(w, app, vec![])
    }

    fn sized_key(w: &mut Window, app: &mut App, key: egui::Key) -> egui::FullOutput {
        let _ = sized_step(w, app, vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        sized_step(w, app, vec![])
    }

    #[test]
    fn detail_hybrid_params_subpane_focus_and_keyboard_navigation() {
        let (mut app, dir, user) = sample_app("mv_detail_hybrid", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;

        let (tab, group, pp, opt_val, opt_label, head_idx, param) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                rows.iter().find_map(|r| {
                    let s = &r[0];
                    let dp = app.drill_pages(s);
                    dp.iter().find_map(|page| {
                        let (ov, _) = s.values.iter().find(|(v, l)| *l == page.option && s.offerable(*v) && s.established(*v))?;
                        let sub_rows = app.option_page_rows(&rows, s, &page.option);
                        let sub_lines = app.option_page_lines(&sub_rows);
                        let mut stop_i = 1usize;
                        let mut k = 0usize;
                        while k < sub_lines.len() {
                            match &sub_lines[k] {
                                Line::Heading { depth: 0, .. } => {
                                    let mut end = k + 1;
                                    while end < sub_lines.len() {
                                        match &sub_lines[end] {
                                            Line::Heading { depth: 0, .. } | Line::Row { depth: 0, .. } | Line::Screen { depth: 0, .. } | Line::More | Line::Mode(_) => break,
                                            _ => end += 1,
                                        }
                                    }
                                    let slice = &sub_lines[(k + 1)..end];
                                    let first_edit = slice.iter().find_map(|l| match l {
                                        Line::Row { index, .. } => {
                                            let p = &sub_rows[*index][0];
                                            (p.scalar
                                                && app.doc.as_ref().unwrap().value(0, p.slot()).is_some()
                                                && app.locked_why(p, 0).is_none()
                                                && (app.edit_range(p).is_some() || p.offered(false).len() >= 2))
                                                .then(|| p.clone())
                                        }
                                        _ => None,
                                    });
                                    if slice.iter().any(|l| matches!(l, Line::Row { .. })) {
                                        if let Some(p) = first_edit {
                                            return Some((t.clone(), g.clone(), s.clone(), *ov, page.option.clone(), stop_i, p));
                                        }
                                        stop_i += 1;
                                    }
                                    k = end;
                                }
                                Line::Row { .. } => {
                                    stop_i += 1;
                                    k += 1;
                                }
                                _ => k += 1,
                            }
                        }
                        None
                    })
                })
            })
        }).expect("hybrid drillable setting with collapsible parameter heading");

        let _ = app.apply(vec![Action::Set(0, pp.slot(), opt_val)]);
        app.undo.clear();
        app.inspect_opt.borrow_mut().insert(pp.key.clone(), opt_label);
        app.select(Some(View::Tab(tab)), Some(group), Some((&pp.name, &pp.key)));
        app.focus = Focus::Items;

        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);
        let out_top = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail, "Right enters Detail pane");
        assert!(!app.detail_nav.detail_pane_sub.get(), "Detail starts in top pill pane");
        assert_eq!(app.detail_nav.detail_sub_kind.get(), DetailSubKind::HybridParams);
        assert!(
            !texts(&out_top.shapes).iter().any(|t| t.contains("Tab: switch to params") || t.contains("Params focused")),
            "inline Tab/Params hint should not clutter Detail header"
        );
        let accent = tone::focus(&w.ctx.global_style().visuals);
        let (bars_top, _) = collect_test_focus_bars(&out_top.shapes, accent);
        assert_eq!(bars_top.len(), 1, "expected 1 active focus bar on Detail top pane");
        let top_bar = bars_top[0];

        let out_bot = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Detail);
        assert!(app.detail_nav.detail_pane_sub.get(), "Tab moves focus to bottom Parameters box");
        assert!(
            !texts(&out_bot.shapes).iter().any(|t| t.contains("Params focused") || t.contains("Tab: options")),
            "inline Params focused hint should not clutter Detail header"
        );
        let (bars_bot, txt_bot) = collect_test_focus_bars(&out_bot.shapes, accent);
        assert_eq!(bars_bot.len(), 1, "expected 1 active focus bar on bottom Parameters box");
        let bot_bar = bars_bot[0];
        assert!(bot_bar.top() > top_bar.bottom(), "bottom Parameters bar sits below top pane bar");
        let min_text_top = txt_bot.iter()
            .filter(|(p, t)| !t.trim().is_empty() && p.y >= bot_bar.top() - 1.0 && p.x >= bot_bar.left() - 2.0 && p.x <= bot_bar.right() + 2.0)
            .map(|(p, _)| p.y)
            .fold(f32::INFINITY, f32::min);
        assert!(min_text_top - bot_bar.bottom() >= 7.5, "bottom focus bar needs clear breathing room: bar={}, text={min_text_top}", bot_bar.bottom());

        for _ in 0..head_idx {
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        }
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let out_expanded = sized_settle(&mut w, &mut app);
        let drawn_exp = texts(&out_expanded.shapes);
        assert!(drawn_exp.iter().any(|t| t == &param.name), "ArrowRight expands inline section revealing {}", param.name);

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let val_before = app.doc.as_ref().unwrap().value(0, param.slot());
        let adj_key = match (app.edit_range(&param), val_before) {
            (Some((_, hi)), Some(cur)) if cur >= hi => egui::Key::Minus,
            _ => egui::Key::Equals,
        };
        let _ = sized_key(&mut w, &mut app, adj_key);
        let val_after = app.doc.as_ref().unwrap().value(0, param.slot());
        assert_ne!(val_after, val_before, "step key edited inline parameter value");
        assert!(!app.undo.is_empty());

        let out_esc = sized_key(&mut w, &mut app, egui::Key::Escape);
        assert_eq!(app.focus, Focus::Detail, "Esc returns to Detail top pane first");
        assert!(!app.detail_nav.detail_pane_sub.get(), "Esc exits bottom Parameters box");
        let (bars_back, _) = collect_test_focus_bars(&out_esc.shapes, accent);
        assert_eq!(bars_back.len(), 1);
        assert!((bars_back[0].top() - top_bar.top()).abs() < 1.0, "top focus bar restored cleanly");

        app.detail_nav.detail_cursor.set(Some(0));
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items, "ArrowLeft from first pill returns to Items");

        // Linear Tab / Shift+Tab pane navigation (no focus trap inside Detail)
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!((app.focus, app.detail_nav.detail_pane_sub.get()), (Focus::Detail, false));
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!((app.focus, app.detail_nav.detail_pane_sub.get()), (Focus::Detail, true));
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!((app.focus, app.detail_nav.detail_pane_sub.get()), (Focus::Tabs, false), "Tab exits Detail bottom to Tabs");
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Groups);
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Items);

        let shift_tab = |w: &mut Window, app: &mut App| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                events: vec![egui::Event::ModifiersChanged(egui::Modifiers::SHIFT), egui::Event::Key {
                    key: egui::Key::Tab,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::SHIFT,
                }],
                ..Default::default()
            };
            let _ = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            let _ = sized_step(w, app, vec![]);
        };
        shift_tab(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Groups, "Shift+Tab returns from Items to Groups");
        shift_tab(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Tabs, "Shift+Tab returns from Groups to Tabs");
        shift_tab(&mut w, &mut app);
        assert_eq!((app.focus, app.detail_nav.detail_pane_sub.get()), (Focus::Detail, true), "Shift+Tab wraps from Tabs into Detail bottom");
        shift_tab(&mut w, &mut app);
        assert_eq!((app.focus, app.detail_nav.detail_pane_sub.get()), (Focus::Detail, false), "Shift+Tab moves from Detail bottom to Detail top");
        shift_tab(&mut w, &mut app);
        assert_eq!((app.focus, app.detail_nav.detail_pane_sub.get()), (Focus::Items, false), "Shift+Tab exits Detail top to Items");

        done(&dir, &user);
    }

    #[test]
    fn detail_sub_choices_subpane_focus_and_keyboard_navigation() {
        let (mut app, dir, user) = sample_app("mv_detail_subchoices", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;

        let (tab, group, s, opt_val, sub) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                rows.iter().find_map(|r| {
                    let s = &r[0];
                    if s.text.is_some() || app.edit_range(s).is_some() || s.values.len() < 2 || !app.drill_pages(s).is_empty() || !app.option_pages(s).is_empty() {
                        return None;
                    }
                    let beside = if app.camera_layout() {
                        app.beside(s).into_iter().filter(|(x, _)| !app.is_family(x)).collect::<Vec<_>>()
                    } else {
                        app.beside(s)
                    };
                    beside.into_iter().find_map(|(sub, opt)| {
                        let (ov, _) = s.values.iter().find(|(v, l)| *l == opt && s.offerable(*v) && s.established(*v))?;
                        (sub.scalar
                            && app.doc.as_ref().unwrap().value(0, sub.slot()).is_some()
                            && app.locked_why(&sub, 0).is_none()
                            && (app.edit_range(&sub).is_some() || sub.offered(false).len() >= 2))
                            .then(|| (t.clone(), g.clone(), s.clone(), *ov, sub))
                    })
                })
            })
        }).expect("setting with visible editable sub-choice");

        let _ = app.apply(vec![Action::Set(0, s.slot(), opt_val)]);
        app.undo.clear();
        app.select(Some(View::Tab(tab)), Some(group), Some((&s.name, &s.key)));
        app.focus = Focus::Items;

        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);
        let mut out_top = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        if app.focus == Focus::Items {
            out_top = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        }
        assert_eq!(app.focus, Focus::Detail);
        assert_eq!(app.detail_nav.detail_sub_kind.get(), DetailSubKind::SubChoices);
        assert!(!app.detail_nav.detail_pane_sub.get());
        let accent = tone::focus(&w.ctx.global_style().visuals);
        let (bars_top, _) = collect_test_focus_bars(&out_top.shapes, accent);
        assert_eq!(bars_top.len(), 1);
        let top_bar = bars_top[0];

        let out_bot = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail);
        assert!(app.detail_nav.detail_pane_sub.get(), "Right moves into bottom SubChoices box");
        let (bars_bot, txt_bot) = collect_test_focus_bars(&out_bot.shapes, accent);
        assert_eq!(bars_bot.len(), 1, "single focus bar on bottom SubChoices box");
        let bot_bar = bars_bot[0];
        assert!(bot_bar.top() > top_bar.bottom());
        let min_text_top = txt_bot.iter()
            .filter(|(p, t)| !t.trim().is_empty() && p.y >= bot_bar.top() - 1.0 && p.x >= bot_bar.left() - 2.0 && p.x <= bot_bar.right() + 2.0)
            .map(|(p, _)| p.y)
            .fold(f32::INFINITY, f32::min);
        assert!(min_text_top - bot_bar.bottom() >= 7.5);

        let sub_before = app.doc.as_ref().unwrap().value(0, sub.slot());
        let adj_key = match (app.edit_range(&sub), sub_before) {
            (Some((_, hi)), Some(cur)) if cur >= hi => egui::Key::Minus,
            _ => egui::Key::Equals,
        };
        let _ = sized_key(&mut w, &mut app, adj_key);
        assert_ne!(app.doc.as_ref().unwrap().value(0, sub.slot()), sub_before, "step key updated sub-choice value");

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        assert!(!app.detail_nav.detail_pane_sub.get(), "ArrowUp from first sub-choice returns to top options");
        assert_eq!(app.focus, Focus::Detail);

        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert!(app.detail_nav.detail_pane_sub.get(), "Tab re-enters SubChoices box");
        let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
        assert!(!app.detail_nav.detail_pane_sub.get(), "Escape steps back to top options");
        assert_eq!(app.focus, Focus::Detail);

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items, "ArrowLeft returns to Items");

        done(&dir, &user);
    }

    #[test]
    fn items_strips_carets_and_grids_keyboard_navigation() {
        let (mut app, dir, user) = sample_app("mv_items_strips", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;

        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);

        let (ck_tab, ck_group, ck_fold_id, ck_surf_count) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                crate::pages::customize::cross_mode_matrix(&app, &lines, &rows)?;
                lines.iter().enumerate().find_map(|(li, l)| {
                    let Line::Heading { path, at, .. } = l else { return None };
                    let (_, panel) = crate::pages::customize::custom_key_panel(&lines, &rows, li, app.schema.camera.ui.as_ref())?;
                    let cnt = crate::pages::customize::Surface::ALL.iter()
                        .filter(|&&sf| panel.controls.iter().any(|c| c.surface == sf))
                        .count();
                    (cnt >= 2).then(|| (t.clone(), g.clone(), menu_rows::fold_id(path, at), cnt))
                })
            })
        }).expect("Custom Key group with >= 2 surfaces and cross-mode matrix");

        app.select(Some(View::Tab(ck_tab.clone())), Some(ck_group.clone()), None);
        app.fold_all(false);
        app.focus = Focus::Items;
        app.select(None, app.group.clone(), None);
        app.item_head = Some(ck_fold_id.clone());

        let _ = sized_settle(&mut w, &mut app);
        let accent = tone::focus(&w.ctx.global_style().visuals);

        // In Master-Detail camera layout, Custom Key/Dial Set. is a single summary row in Items:
        // ArrowRight enters Detail directly; ArrowLeft returns to Items; second ArrowLeft exits to Groups.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail, "Right on Custom Key summary row enters Detail");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items, "Left returns from Detail to Items");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Groups, "Left on Items exits to Groups");
        let _ = ck_surf_count;
        app.focus = Focus::Items;
        app.select(None, app.group.clone(), None);
        app.item_head = Some(ck_fold_id);
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items);

        // CrossView strip -> Compare across modes -> CrossFilter checkbox -> 2D CrossRow navigation -> Detail.
        app.item_strip = Some(ItemStrip::CrossView { idx: 0 });
        app.item_head = None;
        let _ = sized_settle(&mut w, &mut app);
        let out_mat = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items);
        assert!(matches!(app.item_strip, Some(ItemStrip::CrossView { idx: 1 })));
        let drawn_mat = texts(&out_mat.shapes);
        assert!(drawn_mat.iter().any(|t| t == "Control"), "CrossView Right switches live to cross-mode matrix");

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        assert!(matches!(app.item_strip, Some(ItemStrip::CrossFilter { .. })));
        for _ in 0..8 {
            if let Some(ItemStrip::CrossFilter { idx }) = app.item_strip {
                let prev = idx;
                let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
                if matches!(app.item_strip, Some(ItemStrip::CrossFilter { idx: next }) if next == prev) || app.focus == Focus::Detail {
                    break;
                }
                if app.focus == Focus::Detail {
                    break;
                }
            }
        }
        // Explicitly test focusing checkbox index and toggling with Space.
        app.focus = Focus::Items;
        app.item_strip = Some(ItemStrip::CrossFilter { idx: 0 });
        let _ = sized_settle(&mut w, &mut app);
        for _ in 0..=ck_surf_count {
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        }
        let out_sp = sized_key(&mut w, &mut app, egui::Key::Space);
        let (sp_bars, drawn_diff) = collect_test_focus_bars(&out_sp.shapes, accent);
        assert_eq!(sp_bars.len(), 1);
        assert!(drawn_diff.iter().all(|(_, t)| t != "Control") || drawn_diff.len() <= drawn_mat.len());

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        assert!(app.item_strip.is_none());
        assert!(app.items_has_grid_row.get(), "Down from CrossFilter enters CrossRow 2D grid");
        let cell0 = app.item_key.clone();
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items, "Right inside CrossRow moves to next mode column");
        assert_ne!(app.item_key, cell0);
        for _ in 0..4 {
            if app.focus == Focus::Detail {
                break;
            }
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        }
        assert_eq!(app.focus, Focus::Detail, "Right past last CrossRow column enters Detail");

        // Switch CrossView back from Compare across modes to By section via ArrowLeft.
        app.focus = Focus::Items;
        app.item_strip = Some(ItemStrip::CrossView { idx: 1 });
        let _ = sized_settle(&mut w, &mut app);
        let out_by_sec = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert!(matches!(app.item_strip, Some(ItemStrip::CrossView { idx: 0 })));
        assert!(!texts(&out_by_sec.shapes).iter().any(|t| t == "Control"), "CrossView Left switches back to By section");

        // Fn Menu: Fn set strip + 2D FnTile grid navigation.
        let (fn_tab, fn_group, fn_fold_id) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                lines.iter().enumerate().find_map(|(li, l)| {
                    let Line::Heading { path, at, .. } = l else { return None };
                    let (_, grid) = crate::pages::customize::fn_menu_grid(&lines, &rows, li, app.schema.camera.ui.as_ref())?;
                    (grid.groups.len() >= 2).then(|| (t.clone(), g.clone(), menu_rows::fold_id(path, at)))
                })
            })
        }).expect("Fn Menu group with >= 2 Fn set tabs");

        app.select(Some(View::Tab(fn_tab)), Some(fn_group), None);
        app.fold_all(false);
        app.focus = Focus::Items;
        app.select(None, app.group.clone(), None);
        app.item_head = Some(fn_fold_id);
        let _ = sized_settle(&mut w, &mut app);

        // In Master-Detail camera layout, Fn Menu Settings is a single summary row in Items:
        // ArrowRight enters Detail directly; ArrowLeft returns to Items.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail, "Right on Fn Menu summary row enters Detail");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items, "Left returns from Detail to Items");

        done(&dir, &user);
    }

    #[test]
    fn keyboard_folding_and_improved_panels_work_cleanly() {
        let (mut app, dir, user) = sample_app("mv_ui_improvements", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;

        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);

        // 1. Own-row (Drive Mode): first ArrowRight unfolds in place; second enters Detail; ArrowLeft steps back and folds.
        let (own_tab, own_group, own_s, own_fid) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                lines.iter().enumerate().find_map(|(li, l)| {
                    let Line::Row { index, .. } = l else { return None };
                    let fid = menu_rows::own_row_fold_id(&lines, &rows, li)?;
                    Some((t.clone(), g.clone(), rows[*index][0].clone(), fid))
                })
            })
        }).expect("own row with fold_id");
        let own_fk = App::fold_key(&own_tab, &own_group, &own_fid);
        app.select(Some(View::Tab(own_tab)), Some(own_group), Some((&own_s.name, &own_s.key)));
        app.folded.insert(own_fk.clone());
        app.focus = Focus::Items;
        let _ = sized_settle(&mut w, &mut app);

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items, "Right on folded own-row unfolds it in place");
        assert!(!app.folded.contains(&own_fk), "own-row fold key cleared after Right");

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail, "second Right enters Detail");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items, "Left returns from Detail to Items");
        // Default fold_arrow_mode ("camera") steps straight to Groups without folding own-row.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Groups, "Default Sony camera mode moves straight to Groups");
        assert!(!app.folded.contains(&own_fk), "Default Sony camera mode must not fold own-row on Left");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items);
        // Opt-in "tree" mode folds own-row on first Left, steps to Groups on second Left.
        app.prefs.fold_arrow_mode = "tree".into();
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items, "Left on unfolded own-row folds it");
        assert!(app.folded.contains(&own_fk), "own-row fold key re-added after Left");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Groups, "Left on folded own-row steps back to Groups");
        app.prefs.fold_arrow_mode.clear();

        // 2. Focus Area Line::Screen: ArrowRight opens screen (with 3-orientation table); ArrowRight -> Detail; ArrowLeft -> closes screen.
        let (scr_tab, scr_group, scr_s) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                lines.iter().find_map(|l| {
                    let Line::Screen { index, .. } = l else { return None };
                    Some((t.clone(), g.clone(), rows[*index][0].clone()))
                })
            })
        }).expect("Focus Area screen row");
        let scr_fk = App::fold_key(&scr_tab, &scr_group, &App::screen_id(&scr_s));
        app.select(Some(View::Tab(scr_tab)), Some(scr_group), Some((&scr_s.name, &scr_s.key)));
        app.folded.remove(&scr_fk);
        app.focus = Focus::Items;
        let _ = sized_settle(&mut w, &mut app);

        let out_open = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail, "Right on clean-mode Focus Area screen row enters Detail directly");
        let scr_txt = texts(&out_open.shapes);
        assert!(
            scr_txt.iter().any(|t| t == "Horizontal") && scr_txt.iter().any(|t| t == "Vertical (Grip Up)"),
            "shows orientation guidance in Detail: {scr_txt:?}"
        );

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items, "Left returns from Detail to Items");

        // 3. Preset Focus/Zoom shows decoded Preset 1..6 table in Detail in Normal mode (no raw array slots).
        if let Some((pfz_tab, pfz_grp, pfz_fid)) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                lines.iter().find_map(|l| match l {
                    Line::Heading { label, path, at, .. } if label == "Preset Focus/Zoom" => {
                        Some((t.clone(), g.clone(), menu_rows::fold_id(path, at)))
                    }
                    _ => None,
                })
            })
        }) {
            app.select(Some(View::Tab(pfz_tab)), Some(pfz_grp), None);
            app.fold_all(false);
            app.item = None;
            app.item_key = None;
            app.item_head = Some(pfz_fid);
            let (pfz_txt, _) = w.settle(&mut app);
            assert!(pfz_txt.iter().any(|t| t == "Preset 1") && pfz_txt.iter().any(|t| t == "Preset 6"), "decoded Preset 1..6 shown: {pfz_txt:?}");
            assert!(!pfz_txt.iter().any(|t| t.starts_with('[') && t.contains(", 0,")), "no raw array string in Normal mode");
        }

        // 4. Dial Customize shows Separate M mode, M Mode / Other Modes table, and My Dial 1..3 grid in Detail.
        if let Some((dial_tab, dial_grp, dial_fid)) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                lines.iter().enumerate().find_map(|(li, l)| {
                    crate::pages::customize::dial_wheel_panel(&lines, &rows, li, app.schema.camera.ui.as_ref())?;
                    let Line::Heading { path, at, .. } = l else { return None };
                    Some((t.clone(), g.clone(), menu_rows::fold_id(path, at)))
                })
            })
        }) {
            app.select(Some(View::Tab(dial_tab.clone())), Some(dial_grp.clone()), None);
            app.fold_all(false);
            app.item = None;
            app.item_key = None;
            app.item_head = Some(dial_fid);
            let tall = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 1200.0))),
                ..Default::default()
            };
            let _ = w.ctx.run_ui(tall(), |ui| app.run_root_ui(ui));
            let dial_txt = texts(&w.ctx.run_ui(tall(), |ui| app.run_root_ui(ui)).shapes);
            assert!(dial_txt.iter().any(|t| t.contains("Separate M mode")), "Separate checkbox shown: {dial_txt:?}");
            let my_dial_fid = app.tab_groups(&dial_tab).into_iter()
                .find(|(g, fam, _)| !*fam && g == &dial_grp)
                .and_then(|(_, _, rows)| {
                    let lines = app.view_lines(&dial_tab, &dial_grp, &rows);
                    lines.iter().enumerate().find_map(|(li, l)| {
                        crate::pages::customize::my_dial_grid(&lines, &rows, li, app.schema.camera.ui.as_ref())?;
                        let Line::Heading { path, at, .. } = l else { return None };
                        Some(menu_rows::fold_id(path, at))
                    })
                })
                .expect("My Dial Settings heading in Dial Customize");
            app.item = None;
            app.item_key = None;
            app.item_head = Some(my_dial_fid);
            let _ = w.ctx.run_ui(tall(), |ui| app.run_root_ui(ui));
            let my_dial_txt = texts(&w.ctx.run_ui(tall(), |ui| app.run_root_ui(ui)).shapes);
            assert!(my_dial_txt.iter().any(|t| t == "My Dial 1") && my_dial_txt.iter().any(|t| t == "My Dial 3"), "My Dial grid shown: {my_dial_txt:?}");
        }

        done(&dir, &user);
    }

    #[test]
    fn white_balance_custom_1_3_fine_tune_grid_live_and_memory() {
        let (mut app, dir, user) = sample_app("mv_wb_custom_grid", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;

        let (wb_tab, wb_group, wb_s) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                lines.iter().find_map(|l| {
                    let Line::Row { index, .. } = l else { return None };
                    let s = &rows[*index][0];
                    (s.row.as_slice() == ["White Balance"]
                        && s.under_option.is_none()
                        && s.values.iter().any(|(_, l)| l == "Custom 1"))
                        .then(|| (t.clone(), g.clone(), s.clone()))
                })
            })
        }).expect("White Balance row");
        let c1_val = wb_s.values.iter().find_map(|(v, l)| (l == "Custom 1").then_some(*v)).expect("Custom 1 option");
        let g_gm = app.schema.settings.iter().find(|s| {
            s.area == "global"
                && s.under_option.as_deref() == Some("Custom 1")
                && crate::pages::detail::grid_2d_axis(s) == Some("y")
        }).expect("global Custom 1 G-M").clone();
        let s_gm = app.schema.settings.iter().find(|s| {
            s.area == "set"
                && s.copy_of.is_none()
                && s.under_option.as_deref() == Some("Custom 1")
                && crate::pages::detail::grid_2d_axis(s) == Some("y")
        }).expect("set Custom 1 G-M").clone();
        let test_gm = [250, 500, 750, 1000]
            .into_iter()
            .find(|&v| {
                let d = app.doc.as_ref().unwrap();
                d.original_value(0, g_gm.slot()) != Some(v)
                    && d.original_value(1, g_gm.slot()) != Some(v)
                    && d.original_value(1, s_gm.slot()) != Some(v)
            })
            .unwrap();
        assert_eq!(
            crate::pages::detail::companion_global_sync(1, &s_gm, &app.schema.settings).map(|c| c.key.as_str()),
            Some(g_gm.key.as_str())
        );
        app.apply(vec![
            Action::Set(0, wb_s.slot(), c1_val),
            Action::Set(1, wb_s.slot(), c1_val),
            Action::Set(0, g_gm.slot(), test_gm),
            Action::Set(1, g_gm.slot(), test_gm),
            Action::Set(1, s_gm.slot(), test_gm),
        ]);

        let tall_settle = |w: &mut Window, app: &mut App| -> Vec<String> {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0));
            let _ = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
            let out = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
            texts(&out.shapes)
        };

        app.target = 0;
        app.select(Some(View::Tab(wb_tab.clone())), Some(wb_group.clone()), Some((&wb_s.name, &wb_s.key)));
        app.focus = Focus::Detail;
        let mut w = Window::new();
        let live_txt = tall_settle(&mut w, &mut app);
        assert!(live_txt.iter().any(|t| t == "For Custom 1: White Balance Fine-Tune Grid"), "Live Custom 1 WB pad missing: {live_txt:?}");
        assert!(live_txt.iter().any(|t| t.starts_with("(G-M: ") && t.ends_with("; A-B kept on camera)")), "Live Custom 1 body A-B badge missing: {live_txt:?}");
        assert!(live_txt.iter().any(|t| t.contains("For Custom WB 1–3, Live settings in a settings file store only the G–M shift")), "Live Custom 1 caption missing: {live_txt:?}");

        app.target = 1;
        let mem_txt = tall_settle(&mut w, &mut app);
        assert!(mem_txt.iter().any(|t| t == "For Custom 1: White Balance Fine-Tune Grid"), "Memory Custom 1 WB pad missing: {mem_txt:?}");
        assert!(!mem_txt.iter().any(|t| t.contains("A-B kept on camera")), "Memory Custom 1 should show 2D A-B/G-M coords: {mem_txt:?}");
        let gm_titles = mem_txt.iter().filter(|t| t.starts_with("For Custom 1: ") && t.contains("G-M")).count();
        assert_eq!(gm_titles, 1, "Memory slot should deduplicate matching G-M sub-choice card: {mem_txt:?}");

        done(&dir, &user);
    }

    #[test]
    fn wave_a_checklists_disp_playback_filter_and_ctemp_ui() {
        let (mut app, dir, user) = sample_app("mv_wave_a", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;

        let tall_settle = |w: &mut Window, app: &mut App| -> Vec<String> {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0));
            let _ = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
            let out = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
            texts(&out.shapes)
        };
        let mut w = Window::new();

        // 1. C.Temp./Filter combined Kelvin + 2D grid + Column 3 inline summary.
        let (wb_tab, wb_group, wb_s) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                rows.iter().find_map(|r| {
                    let s = &r[0];
                    (s.row.as_slice() == ["White Balance"]
                        && s.under_option.is_none()
                        && s.values.iter().any(|(_, l)| l == "C.Temp./Filter"))
                        .then(|| (t.clone(), g.clone(), s.clone()))
                })
            })
        }).expect("White Balance row");
        let ctemp_val = wb_s.values.iter().find_map(|(v, l)| (l == "C.Temp./Filter").then_some(*v)).unwrap();
        app.apply(vec![Action::Set(0, wb_s.slot(), ctemp_val)]);
        app.target = 0;
        app.select(Some(View::Tab(wb_tab)), Some(wb_group), Some((&wb_s.name, &wb_s.key)));
        app.focus = Focus::Detail;
        let wb_txt = tall_settle(&mut w, &mut app);
        assert!(wb_txt.iter().any(|t| t == "For C.Temp./Filter: White Balance Fine-Tune Grid"), "C.Temp. grid title missing: {wb_txt:?}");
        assert!(wb_txt.iter().any(|t| t == "Color Temp."), "Color Temp. bar label missing: {wb_txt:?}");
        assert!(wb_txt.iter().any(|t| t.contains("C.Temp./Filter  (") && t.contains('K')), "Column 3 inline Kelvin summary missing: {wb_txt:?}");

        // 2. Drive Mode Limit, Different Set for Still/Mv, DISP Monitor/Finder, Rating Set, & Playback Filter Condition.
        let select_heading = |app: &mut App, want: &str| -> (String, String, Vec<Vec<String>>) {
            app.schema.tabs.iter().find_map(|t| {
                app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                    let lines = app.view_lines(t, &g, &rows);
                    let fids: Vec<Vec<String>> = lines.iter().filter_map(|l| {
                        let Line::Heading { label, path, at, .. } = l else { return None };
                        (label == want || path.first().is_some_and(|p| p == want))
                            .then(|| menu_rows::fold_id(path, at))
                    }).collect();
                    (!fids.is_empty()).then(|| (t.clone(), g, fids))
                })
            }).unwrap_or_else(|| panic!("missing heading {want}"))
        };

        for (want, needle) in [
            ("Drive Mode Limit", " allowed"),
            ("Different Set for Still/Mv", " separate"),
            ("DISP (Screen Disp) Set", " screens"),
            ("Rating Set(Custom Key)", " active"),
            ("Copy", "This Date"),
        ] {
            let (t, g, fids) = select_heading(&mut app, want);
            app.select(Some(View::Tab(t.clone())), Some(g.clone()), None);
            app.fold_all(true);
            for fid in &fids {
                app.folded.remove(&App::fold_key(&t, &g, fid));
            }
            app.item = None;
            app.item_key = None;
            app.item_head = Some(fids[0].clone());
            let txt = tall_settle(&mut w, &mut app);
            assert!(txt.iter().any(|x| x.contains(needle)), "{want}: expected summary containing {needle:?} in {txt:?}");
            if want == "Rating Set(Custom Key)" {
                assert!(
                    txt.iter().any(|x| x == "★" || x == "✔ ★") && txt.iter().any(|x| x.contains("★★★★★")),
                    "star buttons missing: {txt:?}"
                );
            }
        }

        let (pfc_t, pfc_g, pfc_fids) = select_heading(&mut app, "Playback Filter Condition");
        app.select(Some(View::Tab(pfc_t.clone())), Some(pfc_g.clone()), None);
        app.fold_all(true);
        for fid in &pfc_fids {
            app.folded.remove(&App::fold_key(&pfc_t, &pfc_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(pfc_fids[0].clone());
        let pfc_txt = tall_settle(&mut w, &mut app);
        assert!(pfc_txt.iter().any(|x| x == "No filters active" || x.ends_with(" active")), "Playback Filter summary missing: {pfc_txt:?}");
        assert!(pfc_txt.iter().any(|x| x == "Selected on camera card"), "Date/Folder card summary missing: {pfc_txt:?}");
        assert!(!pfc_txt.iter().any(|x| x.contains("never set")), "Internal never set flags should stay hidden in Normal mode: {pfc_txt:?}");

        done(&dir, &user);
    }

    #[test]
    fn wave_b_memories_hud_gauges_image_quality_and_sq_speed_ui() {
        assert_eq!(
            crate::pages::image_quality::sq_speed_summary("120fps", "24p").as_deref(),
            Some("120fps → 24p · 5× slower (0.20×)")
        );
        assert_eq!(
            crate::pages::image_quality::sq_speed_summary("120fps", "23.98p").as_deref(),
            Some("120fps → 23.98p · 5× slower (0.20×)")
        );
        assert_eq!(
            crate::pages::image_quality::sq_speed_summary("1fps", "60p").as_deref(),
            Some("1fps → 60p · 60× faster")
        );
        assert_eq!(
            crate::pages::image_quality::timelapse_speed_summary("2s", "30p").as_deref(),
            Some("2s interval · 30p · 60× faster")
        );
        assert_eq!(crate::pages::detail::gauge_geometry(-9, 9, 1), Some(true));
        assert_eq!(crate::pages::detail::gauge_geometry(7500, 10500, 250), Some(false));

        let (mut app, dir, user) = sample_app("mv_wave_b", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;

        // 1. Memories HUD cards populate shoot mode badge, 4-cell exposure strip, and 2-col HUD grid.
        let cards = app.memory_summary_cards(&[1, 2, 3], &[0, 0, 0], Some("Stills"), &[]);
        assert_eq!(cards.len(), 3);
        for c in &cards {
            assert!(c.shoot_mode.is_some(), "{} missing shoot_mode badge", c.name);
            assert_eq!(c.exposure.len(), 4, "{} missing 4-cell exposure strip", c.name);
            assert!(!c.hud.is_empty(), "{} missing HUD parameters", c.name);
        }

        // 2. Dual-card Image Quality Settings & active-codec S&Q Settings panels.
        let mut w = Window::new();
        let tall_settle = |w: &mut Window, app: &mut App| -> Vec<String> {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0));
            let _ = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
            let out = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
            texts(&out.shapes)
        };
        let select_heading = |app: &mut App, want: &str| -> (String, String, Vec<Vec<String>>) {
            app.schema.tabs.iter().find_map(|t| {
                app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                    let lines = app.view_lines(t, &g, &rows);
                    let fids: Vec<Vec<String>> = lines.iter().filter_map(|l| {
                        let Line::Heading { label, path, at, .. } = l else { return None };
                        (label == want || path.first().is_some_and(|p| p == want))
                            .then(|| menu_rows::fold_id(path, at))
                    }).collect();
                    (!fids.is_empty()).then(|| (t.clone(), g, fids))
                })
            }).unwrap_or_else(|| panic!("missing heading {want}"))
        };

        let rm_s = app.schema.settings.iter().find(|s| {
            !App::expert_only(s)
                && s.values.iter().any(|(_, l)| l == "Sort Recording")
                && s.values.iter().any(|(_, l)| l == "Slot 1")
        }).expect("Recording Media setting").clone();
        let slot1_v = rm_s.values.iter().find_map(|(v, l)| (l == "Slot 1").then_some(*v)).unwrap();
        let sort_v = rm_s.values.iter().find_map(|(v, l)| (l == "Sort Recording").then_some(*v)).unwrap();

        app.set_menu("Still");
        let (iq_t, iq_g, iq_fids) = select_heading(&mut app, "Image Quality Settings");
        app.select(Some(View::Tab(iq_t.clone())), Some(iq_g.clone()), None);
        app.fold_all(true);
        for fid in &iq_fids {
            app.folded.remove(&App::fold_key(&iq_t, &iq_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(iq_fids[0].clone());

        app.apply(vec![Action::Set(0, rm_s.slot(), slot1_v)]);
        let std_txt = tall_settle(&mut w, &mut app);
        let std_tbl = &std_txt[..std_txt.iter().position(|x| x == "Recording Media options").unwrap_or(std_txt.len())];
        assert!(std_tbl.iter().any(|x| x == "Slot 1"), "Slot 1 column header missing for Recording Media = Slot 1: {std_tbl:?}");
        assert!(!std_tbl.iter().any(|x| x == "Slot 2"), "Slot 2 column should stay hidden for Recording Media = Slot 1: {std_tbl:?}");

        app.apply(vec![Action::Set(0, rm_s.slot(), sort_v)]);
        let sort_txt = tall_settle(&mut w, &mut app);
        let sort_tbl = &sort_txt[..sort_txt.iter().position(|x| x == "Recording Media options").unwrap_or(sort_txt.len())];
        assert!(
            sort_tbl.iter().any(|x| x == "Slot 1") && sort_tbl.iter().any(|x| x == "Slot 2"),
            "Sort Recording Slot 1 / Slot 2 headers missing: {sort_tbl:?}"
        );

        app.set_menu("Movie");
        let (sq_t, sq_g, sq_fids) = select_heading(&mut app, "S&Q Settings");
        app.select(Some(View::Tab(sq_t.clone())), Some(sq_g.clone()), None);
        app.fold_all(true);
        for fid in &sq_fids {
            app.folded.remove(&App::fold_key(&sq_t, &sq_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(sq_fids[0].clone());
        let sq_txt = tall_settle(&mut w, &mut app);
        assert!(
            sq_txt.iter().any(|x| x.starts_with("Active format: ")),
            "Active format badge missing in S&Q Settings: {sq_txt:?}"
        );
        assert!(
            !sq_txt.iter().any(|x| x.contains("Record Setting (XAVC ")),
            "Inactive codec suffix should stay hidden by default: {sq_txt:?}"
        );

        // 3. ILCE-7M5 now has main_tiles; verify HUD cards both with main_tiles and with main_tiles == None fallback.
        app.open_sample_by_camera_now("ILCE-7M5", "2.00");
        assert!(app.has_main_page(), "ILCE-7M5 should expose main_tiles");
        let m5_cards = app.memory_summary_cards(&[1, 2, 3], &[0, 0, 0], Some("Stills"), &[]);
        assert_eq!(m5_cards.len(), 3);
        for c in &m5_cards {
            assert!(c.shoot_mode.is_some(), "ILCE-7M5 {} missing shoot_mode badge", c.name);
            assert_eq!(c.exposure.len(), 4, "ILCE-7M5 {} missing 4-cell exposure strip", c.name);
            assert!(!c.hud.is_empty(), "ILCE-7M5 {} missing HUD parameters", c.name);
        }
        app.schema.camera.main_tiles = None;
        assert!(!app.has_main_page(), "clearing main_tiles exercises the fallback path");
        let m5_fallback = app.memory_summary_cards(&[1, 2, 3], &[0, 0, 0], Some("Stills"), &[]);
        assert_eq!(m5_fallback.len(), 3);
        for c in &m5_fallback {
            assert!(c.shoot_mode.is_some(), "ILCE-7M5 fallback {} missing shoot_mode badge", c.name);
            assert_eq!(c.exposure.len(), 4, "ILCE-7M5 fallback {} missing 4-cell exposure strip", c.name);
            assert!(!c.hud.is_empty(), "ILCE-7M5 fallback {} missing HUD parameters", c.name);
        }

        done(&dir, &user);
    }

    #[test]
    fn detail_panel_responsive_default_width_and_saved_pref() {
        use crate::pages::menu_view::detail_panel_bounds;

        // Pure sizing math across viewport widths and saved values.
        assert_eq!(detail_panel_bounds(594.0, None), (340.0, 340.0, 340.0));
        assert_eq!(detail_panel_bounds(770.0, None), (400.0, 340.0, 510.0));
        assert_eq!(detail_panel_bounds(850.0, None), (425.0, 340.0, 590.0));
        assert_eq!(detail_panel_bounds(1010.0, None), (505.0, 340.0, 750.0));
        assert_eq!(detail_panel_bounds(1300.0, None), (640.0, 340.0, 1040.0));
        assert_eq!(detail_panel_bounds(850.0, Some(f32::NAN)), (425.0, 340.0, 590.0));
        assert_eq!(detail_panel_bounds(850.0, Some(-10.0)), (425.0, 340.0, 590.0));
        assert_eq!(detail_panel_bounds(850.0, Some(999.0)), (590.0, 340.0, 590.0));
        assert_eq!(detail_panel_bounds(850.0, Some(150.0)), (340.0, 340.0, 590.0));

        // Rendering at 1280x900 with pinned Tabs opens wider than the legacy 330px fixed width.
        let (mut app, dir, user) = sample_app("mv_detail_width_default", None);
        app.recovered.clear();
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        app.prefs.groups_rail_mode = Some(RailMode::PinnedOpen);
        let tab0 = app.schema.tabs[0].clone();
        app.view = View::Tab(tab0);
        app.focus = Focus::Detail;
        let mut w = Window::new();
        let detail_rect_w = |w: &mut Window| -> f32 {
            w.ctx.data_mut(|d| d.get_persisted::<egui::containers::panel::PanelState>(d.get_temp::<egui::Id>(egui::Id::unique("camset_detail_panel_id")).expect("detail_panel_id")))
                .expect("Detail PanelState")
                .outer_rect
                .width()
        };
        let out_default = sized_settle(&mut w, &mut app);
        let accent = tone::focus(&w.ctx.global_style().visuals);
        let (bars_default, _) = collect_test_focus_bars(&out_default.shapes, accent);
        assert_eq!(bars_default.len(), 1);
        let default_bar_w = bars_default[0].width();
        let default_panel_w = detail_rect_w(&mut w);
        assert!(default_panel_w >= 400.0 && default_bar_w >= 390.0, "1280px window should open Detail wider than legacy 330px (panel_w={default_panel_w}, bar_w={default_bar_w})");

        // Saved user splitter preference is respected on startup and springs back after temporary narrowing.
        app.prefs.detail_width = Some(480.0);
        let mut w_saved = Window::new();
        let out_saved = sized_settle(&mut w_saved, &mut app);
        let (bars_saved, _) = collect_test_focus_bars(&out_saved.shapes, accent);
        assert_eq!(bars_saved.len(), 1);
        let saved_bar_w = bars_saved[0].width();
        let saved_panel_w = detail_rect_w(&mut w_saved);
        assert!(
            (saved_panel_w - 480.0).abs() <= 4.0 && saved_bar_w > default_bar_w + 50.0,
            "expected saved Detail width ~480pt vs default {default_panel_w:.1}pt: default_bar={default_bar_w}, saved_bar={saved_bar_w}, saved_panel={saved_panel_w}"
        );

        let step_at = |w: &mut Window, app: &mut App, width: f32, time: f64| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 900.0))),
                time: Some(time),
                events: vec![],
                ..Default::default()
            };
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let _ = step_at(&mut w_saved, &mut app, 800.0, 1.0);
        let _ = step_at(&mut w_saved, &mut app, 800.0, 1.05);
        let w_narrow = detail_rect_w(&mut w_saved);
        assert!(w_narrow < 460.0, "expected narrow 800px window to clamp Detail smaller, got {w_narrow:.1}");
        let _ = step_at(&mut w_saved, &mut app, 1280.0, 1.1);
        let _ = step_at(&mut w_saved, &mut app, 1280.0, 1.15);
        let w_restored = detail_rect_w(&mut w_saved);
        assert!(
            (w_restored - 480.0).abs() <= 4.0,
            "saved Detail width must spring back to ~480pt after window widens: got {w_restored:.1}"
        );

        // Switching from 4-pane Tab view to 3-pane All settings widens auto Detail automatically.
        app.prefs.detail_width = None;
        let _ = step_at(&mut w_saved, &mut app, 1280.0, 1.2);
        let _ = step_at(&mut w_saved, &mut app, 1280.0, 1.25);
        let w_tab = detail_rect_w(&mut w_saved);
        app.view = View::All;
        let _ = step_at(&mut w_saved, &mut app, 1280.0, 1.3);
        let _ = step_at(&mut w_saved, &mut app, 1280.0, 1.35);
        let w_all = detail_rect_w(&mut w_saved);
        assert!(
            w_all > w_tab + 40.0,
            "auto Detail width should widen when switching Tab -> All settings: tab={w_tab:.1}, all={w_all:.1}"
        );

        done(&dir, &user);
    }

    #[test]
    fn settings_reset_display_layout_and_all_prefs_ui_flow() {
        use crate::window::settings::ResetAsk;

        let (mut app, dir, user) = sample_app("mv_settings_reset", None);
        app.recovered.clear();
        let tab0 = app.schema.tabs[0].clone();
        app.view = View::Tab(tab0);
        app.prefs.detail_width = Some(350.0);

        let mut w = Window::new();
        // Settle once on a tab view so `PanelState` for `detail` is persisted in egui memory at ~350pt.
        let _ = sized_settle(&mut w, &mut app);
        let before_w = w.ctx
            .data_mut(|d| d.get_persisted::<egui::containers::panel::PanelState>(d.get_temp::<egui::Id>(egui::Id::unique("camset_detail_panel_id")).expect("detail_panel_id")))
            .expect("Detail panel state should be persisted after rendering")
            .outer_rect
            .width();
        assert!((before_w - 350.0).abs() <= 5.0, "expected custom Detail panel width ~350pt, got {before_w:.1}");
        // Also seed a persisted split-panel state to verify non-active PanelState entries are wiped.
        let split_id = egui::Id::unique("detail_split_top");
        w.ctx.data_mut(|d| d.insert_persisted(split_id, egui::containers::panel::PanelState {
            outer_rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 220.0)),
        }));

        app.prefs.set_theme("dracula");
        app.prefs.zoom = 1.3;
        app.prefs.density = 2;
        app.prefs.show_raw = true;
        app.show_raw = true;
        app.prefs.flat_list = true;
        app.prefs.expert = true;
        app.prefs.window = Some([1500.0, 950.0]);
        app.prefs.window_pos = Some([80.0, 60.0]);
        app.prefs.recent = vec!["/tmp/A.DAT".into()];
        app.prefs.camera_ip = "192.0.2.10".into();
        app.prefs.web_port = Some(9090);
        app.prefs.backup_on_save = false;
        app.prefs.reopen_last = true;

        app.show_settings = true;
        app.settings_tab = SettingsTab::Appearance;

        let read_said = |out: &egui::FullOutput| -> Said {
            out.platform_output.accesskit_update.as_ref()
                .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string(), n.toggled()))).collect())
                .unwrap_or_default()
        };
        let find_btn = |said: &Said, name: &str| -> NodeId {
            let hits: Vec<NodeId> = said.iter().filter(|(_, r, l, _)| *r == Role::Button && l == name).map(|(id, ..)| *id).collect();
            assert_eq!(hits.len(), 1, "expected unique button `{name}` in {said:?}");
            hits[0]
        };

        // Cancel flow preserves customized theme and prefs
        let out = sized_settle(&mut w, &mut app);
        let id_reset_disp = find_btn(&read_said(&out), "Reset display & layout defaults…");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: id_reset_disp, data: None })]);
        let out = sized_settle(&mut w, &mut app);
        assert_eq!(app.settings_reset_ask, Some(ResetAsk::DisplayLayout));

        let id_cancel = find_btn(&read_said(&out), "Cancel");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: id_cancel, data: None })]);
        let out = sized_settle(&mut w, &mut app);
        assert_eq!(app.settings_reset_ask, None);
        assert_eq!(app.prefs.theme(), "dracula");

        // Confirm display & layout reset: inspect immediately after click frame before next frame's menu_view recreates PanelState
        let id_reset_disp = find_btn(&read_said(&out), "Reset display & layout defaults…");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: id_reset_disp, data: None })]);
        let out = sized_settle(&mut w, &mut app);
        let id_confirm_disp = find_btn(&read_said(&out), "Confirm reset");
        let out_reset = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: id_confirm_disp, data: None })]);

        assert_eq!(app.settings_reset_ask, None);
        assert_eq!(app.prefs.theme(), "system");
        assert!((app.prefs.zoom - 1.0).abs() < 0.001);
        assert_eq!(app.prefs.density, 1);
        assert!(!app.prefs.show_raw && !app.show_raw);
        assert!(!app.prefs.flat_list);
        assert!(!app.prefs.expert);
        assert_eq!((app.prefs.detail_width, app.prefs.window, app.prefs.window_pos), (None, None, None));
        assert!(
            w.ctx.data_mut(|d| d.get_persisted::<egui::containers::panel::PanelState>(split_id)).is_none(),
            "persisted split panel state must be cleared immediately on reset"
        );
        assert!(matches!(app.window_save, crate::WindowSave::PendingReset | crate::WindowSave::Hold { .. }));
        // If egui ran a second pass inside the click frame, PendingReset already emitted InnerSize([1280, 860])
        if matches!(app.window_save, crate::WindowSave::Hold { .. }) {
            let cmds = &out_reset.viewport_output.get(&egui::ViewportId::ROOT).expect("root viewport output").commands;
            assert!(cmds.iter().any(|c| matches!(c, egui::ViewportCommand::InnerSize(s) if *s == egui::vec2(1280.0, 860.0))));
        }
        // Preserved non-display preferences
        assert_eq!(app.prefs.recent, vec!["/tmp/A.DAT"]);
        assert_eq!(app.prefs.camera_ip, "192.0.2.10");
        assert_eq!(app.prefs.web_port, Some(9090));
        assert!(!app.prefs.backup_on_save);
        assert!(app.prefs.reopen_last);

        // Settle into Hold and verify live Detail panel width snapped back to responsive default (~425pt vs 480pt)
        let out = sized_settle(&mut w, &mut app);
        assert!(matches!(app.window_save, crate::WindowSave::Hold { .. }));
        let after_w = w.ctx
            .data_mut(|d| d.get_persisted::<egui::containers::panel::PanelState>(d.get_temp::<egui::Id>(egui::Id::unique("camset_detail_panel_id")).expect("detail_panel_id")))
            .expect("Detail panel state re-populated after settle")
            .outer_rect
            .width();
        assert!(
            (after_w - before_w).abs() >= 40.0,
            "Detail panel should snap back to responsive default width: before={before_w:.1}, after={after_w:.1}"
        );
        app.prefs.last_a = Some("/tmp/A.DAT".into());
        let id_reset_all = find_btn(&read_said(&out), "Reset all preferences…");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: id_reset_all, data: None })]);
        let out = sized_settle(&mut w, &mut app);
        assert_eq!(app.settings_reset_ask, Some(ResetAsk::AllPrefs));

        let id_confirm_all = find_btn(&read_said(&out), "Reset all preferences");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: id_confirm_all, data: None })]);
        let _ = sized_settle(&mut w, &mut app);

        assert_eq!(app.settings_reset_ask, None);
        assert!(app.prefs.recent.is_empty());
        assert!(app.prefs.camera_ip.is_empty());
        assert_eq!(app.prefs.web_port, None);
        assert_eq!(app.prefs.last_a, None);
        assert!(app.prefs.backup_on_save);
        assert!(!app.prefs.reopen_last);
        assert!(app.doc.is_some(), "open document must remain open");

        done(&dir, &user);
    }

    #[test]
    fn edit_all_settings_lists_folds_selects_and_edits() {
        let (mut app, dir, user) = sample_app("mv_edit_all_settings", None);
        app.recovered.clear();
        assert_ne!(app.view, View::All, "default opening view stays on first tab");

        let read_said = |out: &egui::FullOutput| -> Said {
            out.platform_output.accesskit_update.as_ref()
                .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string(), n.toggled()))).collect())
                .unwrap_or_default()
        };

        let mut w = Window::new();
        let out_start = sized_settle(&mut w, &mut app);
        let said_start = read_said(&out_start);
        let entries = app.edit_entries(0, app.menu_shown().as_deref(), "", false);
        assert!(entries.iter().all(|e| e.key != BarKey::All), "Edit sidebar omits All settings");
        assert!(said_start.iter().all(|(_, r, l, _)| !(*r == Role::Button && l.starts_with(&format!("{ALL_SETTINGS}  (")))));

        // Programmatic `View::All` still folds, navigates, selects, and edits cleanly.
        app.view = View::All;
        app.focus = Focus::Items;
        let out_all = sized_settle(&mut w, &mut app);
        assert_eq!(app.view, View::All);
        assert_eq!(app.focus, Focus::Items);
        let drawn_all = texts(&out_all.shapes);
        assert!(drawn_all.iter().any(|t| t == ALL_SETTINGS));
        assert!(drawn_all.iter().any(|t| t.contains("settings")));

        // `Collapse all` / `Expand all` (via fold_all & keyboard shortcuts) collapse and expand tabs + groups cleanly.
        app.fold_all(true);
        let _ = sized_settle(&mut w, &mut app);
        assert!(!app.all_closed.is_empty(), "Collapse all closes all tab and group headings");
        assert!(app.all_head.is_some(), "Collapse all moves focus to a visible heading");

        let _ = sized_step(&mut w, &mut app, vec![egui::Event::Key {
            key: KEY_EXPAND_ALL.logical_key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: KEY_EXPAND_ALL.modifiers,
        }]);
        let _ = sized_settle(&mut w, &mut app);
        assert!(app.all_closed.is_empty(), "KEY_EXPAND_ALL expands all headings");

        // Down from the first Tab heading steps through headings to the first setting row and reveals it in Detail.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        for _ in 0..8 {
            if app.all_head.is_none() && app.item.is_some() {
                break;
            }
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        }
        assert!(app.all_head.is_none() && app.item.is_some() && app.item_key.is_some(), "Down reaches a setting row");

        // Linear Tab cycles Menu -> All settings -> Detail (-> bottom sub-pane if present) -> Menu cleanly.
        app.focus = Focus::Tabs;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Items, "Tab in View::All skips Groups and moves from Menu to All settings");
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Detail, "Tab moves from All settings row into Detail");
        if app.detail_nav.detail_sub_kind.get() != DetailSubKind::None {
            let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
            assert!(app.detail_nav.detail_pane_sub.get(), "Tab reaches Detail bottom sub-pane when split");
        }
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Tabs, "Tab wraps linearly back to Menu without trapping inside Detail");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::SHIFT,
        }]);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail, "Shift+Tab wraps back to Detail");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::SHIFT,
        }]);
        let _ = sized_settle(&mut w, &mut app);
        if app.detail_nav.detail_sub_kind.get() != DetailSubKind::None {
            assert_eq!(app.focus, Focus::Detail);
            let _ = sized_step(&mut w, &mut app, vec![egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::SHIFT,
            }]);
            let _ = sized_settle(&mut w, &mut app);
        }
        assert_eq!(app.focus, Focus::Items);

        // Editing an item visible in `all_edit_groups` updates the All settings badge cleanly.
        let editable_s = app.all_edit_groups().into_iter().flat_map(|g| g.rows.into_iter().map(move |r| (g.group.clone(), r)))
            .find(|(_, r)| r[0].scalar && app.locked_why(&r[0], 0).is_none() && r[0].offered(false).len() >= 2)
            .expect("editable choice row in View::All");
        let s0 = &editable_s.1[0];
        let cur = app.doc.as_ref().unwrap().value(0, s0.slot()).unwrap();
        let next = s0.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != cur).unwrap();
        app.apply(vec![Action::Set(0, s0.slot(), next)]);
        let _ = sized_settle(&mut w, &mut app);
        let entries_after = app.edit_entries(0, app.menu_shown().as_deref(), "", false);
        assert!(entries_after.iter().any(|e| matches!(e.key, BarKey::Tab(_)) && e.badge >= 1));

        done(&dir, &user);
    }

    #[test]
    fn pane_to_pane_navigation_across_all_views_and_compare() {
        let (mut app, dir, user) = sample_app("mv_pane_nav", None);
        app.recovered.clear();
        let mut w = Window::new();
        let shift_tab = vec![egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::SHIFT,
        }];

        // 1. Single-content views (`Main`, `MyMenu`, `Changes`): Tab/Shift+Tab and Left/Right toggle Tabs <-> Items
        //    without losing focus to TopBar widgets, and Up/Down on Tabs works even from `View::Changes`.
        (app.mode, app.view, app.focus) = (Mode::Edit, View::Main, Focus::Tabs);
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Items, "Tab in View::Main enters content pane");
        assert!(w.ctx.memory(|m| m.focused()).is_none(), "no TopBar widget stole Tab focus");
        let _ = sized_step(&mut w, &mut app, shift_tab.clone());
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Tabs, "Shift+Tab in View::Main returns to Menu");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items, "Right in View::Main enters content pane");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Tabs, "Left in View::Main returns to Menu");

        (app.view, app.focus) = (View::Changes, Focus::Tabs);
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Items, "Tab in View::Changes enters content pane");
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Tabs, "Tab in View::Changes returns to Menu");
        assert!(w.ctx.memory(|m| m.focused()).is_none());
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        assert_eq!(app.view, View::Ftp, "Down in Menu from View::Changes steps to FTP Settings");

        // 2. `*family` group in flat list skips invisible `Focus::Detail` on Tab/Shift+Tab/Right.
        app.prefs.flat_list = true;
        let (fam_tab, fam_group) = app.schema.tabs.iter()
            .find_map(|t| app.tab_groups(t).into_iter().find(|(_, fam, _)| *fam).map(|(g, _, _)| (t.clone(), g)))
            .expect("family group");
        app.select(Some(View::Tab(fam_tab)), Some(fam_group), None);
        app.focus = Focus::Tabs;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Groups);
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Items);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items, "Right inside *family table does not enter invisible Detail");
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Tabs, "Tab from *family table wraps directly to Menu");
        let _ = sized_step(&mut w, &mut app, shift_tab.clone());
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Items, "Shift+Tab from Menu skips invisible Detail on *family group");

        // 3. Stale `items_has_grid_row` clears when leaving `Focus::Items`.
        app.items_has_grid_row.set(true);
        app.focus = Focus::Groups;
        let _ = sized_settle(&mut w, &mut app);
        assert!(!app.items_has_grid_row.get(), "stale grid-row flag clears outside Focus::Items");

        // 4. Click-to-focus on standard `detail_panel`.
        app.prefs.flat_list = false;
        let (std_tab, std_group, std_s) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let first_s = app.group_lines(&rows).iter().find_map(|l| match l {
                    Line::Row { index, .. } => Some(rows[*index][0].clone()),
                    _ => None,
                })?;
                app.drill_pages(&first_s).is_empty().then_some((t.clone(), g, first_s))
            })
        }).expect("standard non-drill setting");
        app.select(Some(View::Tab(std_tab)), Some(std_group), Some((&std_s.name, &std_s.key)));
        app.focus = Focus::Items;
        let _ = sized_settle(&mut w, &mut app);
        let click_pos = egui::pos2(1150.0, 450.0);
        let _ = sized_step(&mut w, &mut app, vec![
            egui::Event::PointerMoved(click_pos),
            egui::Event::PointerButton { pos: click_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        ]);
        let _ = sized_step(&mut w, &mut app, vec![
            egui::Event::PointerMoved(click_pos),
            egui::Event::PointerButton { pos: click_pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ]);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail, "Clicking standard detail_panel focuses Focus::Detail");

        // 5. Compare mode: Tab/Shift+Tab toggle Menu <-> Matrix cleanly without TopBar focus leak.
        let orig = app.doc.as_ref().unwrap().original.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), orig));
        (app.mode, app.cols, app.focus) = (Mode::Compare, vec![Col::a(0), Col::b(0)], Focus::Tabs);
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Items, "Tab in Compare moves from Menu to Matrix");
        assert!(w.ctx.memory(|m| m.focused()).is_none(), "no TopBar widget stole Tab focus in Compare");
        let _ = sized_step(&mut w, &mut app, shift_tab);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Tabs, "Shift+Tab in Compare returns from Matrix to Menu");

        done(&dir, &user);
    }

    #[test]
    fn arrows_work_immediately_on_main_and_single_content_views() {
        let (mut app, dir, user) = sample_app("mv_arrows_initial", None);
        assert_eq!(app.focus, crate::window::keys::Focus::Tabs, "initial focus starts on Menu sidebar");

        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);
        let first_view = app.view.clone();
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let _ = sized_settle(&mut w, &mut app);
        assert_ne!(app.view, first_view, "ArrowDown immediately steps in Menu sidebar after open");
        assert_eq!(app.focus, crate::window::keys::Focus::Tabs);

        // On Main: ArrowRight enters the Main tile grid (Focus::Items), and ArrowDown/Right/Left navigate tiles
        // instead of jumping out to the left Menu sidebar; ArrowLeft from column 0 returns to Focus::Tabs.
        app.view = View::Main;
        app.focus = crate::window::keys::Focus::Tabs;
        app.main_focus = None;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.view, View::Main);
        assert_eq!(app.focus, crate::window::keys::Focus::Items);
        let tile0 = app.main_focus.clone().expect("ArrowRight selects first Main tile");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.view, View::Main, "ArrowDown in focused Main pane must stay on Main");
        assert_eq!(app.focus, crate::window::keys::Focus::Items);
        let tile_row2 = app.main_focus.clone().expect("ArrowDown moves to next row of Main tiles");
        assert_ne!(tile_row2, tile0, "ArrowDown moves tile selection down one row");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_ne!(app.main_focus.as_deref(), Some(tile_row2.as_str()), "ArrowRight moves to next tile");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.main_focus.as_deref(), Some(tile_row2.as_str()), "ArrowLeft moves back to column 0");
        assert_eq!(app.focus, crate::window::keys::Focus::Items);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, crate::window::keys::Focus::Tabs, "ArrowLeft from column 0 returns to left sidebar");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let _ = sized_settle(&mut w, &mut app);
        assert_ne!(app.view, View::Main, "ArrowDown in Focus::Tabs steps to next sidebar entry");

        // On MyMenu: ArrowRight enters MyMenu (Focus::Items), and ArrowDown/Up step through MyMenu rows
        // instead of jumping out to the left Menu sidebar; ArrowLeft returns to Focus::Tabs.
        app.view = View::MyMenu;
        app.focus = crate::window::keys::Focus::Tabs;
        app.item_key = None;
        app.item = None;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.view, View::MyMenu);
        assert_eq!(app.focus, crate::window::keys::Focus::Items);
        let first_mm = app.item_key.clone().expect("ArrowRight selects first My Menu row");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.view, View::MyMenu, "ArrowDown in focused MyMenu pane must stay on MyMenu");
        assert_eq!(app.focus, crate::window::keys::Focus::Items);
        assert_ne!(app.item_key.as_deref(), Some(first_mm.as_str()), "ArrowDown steps to next My Menu row");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.item_key.as_deref(), Some(first_mm.as_str()), "ArrowUp steps back to first My Menu row");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, crate::window::keys::Focus::Tabs);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let _ = sized_settle(&mut w, &mut app);
        assert_ne!(app.view, View::MyMenu, "ArrowDown in Focus::Tabs steps out of MyMenu");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.view, View::MyMenu);
        done(&dir, &user);
    }

    #[test]
    fn welcome_arrows_and_main_escapes_edit_button_focus_trap() {
        use egui::accesskit::{Action as A11y, ActionRequest, Role};
        let user = crate::definitions::definitions_tests::scratch("mv_welcome_nav_user");
        let mut app = crate::definitions::definitions_tests::app_with(&user);
        app.recovered.clear();
        assert!(app.on_welcome());
        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);
        let (n_cards, n_recent, _) = app.welcome_counts();
        assert!(n_cards >= 2, "expected Welcome cards");
        assert_eq!(app.welcome_idx, 0);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.welcome_idx, 1, "ArrowRight moves across Welcome cards");
        assert!(w.ctx.memory(|m| m.focused()).is_none(), "Welcome arrow must not leave focus on Edit button");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.welcome_idx, 0, "ArrowLeft moves back to first Welcome card");
        for _ in 1..n_cards {
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        }
        assert_eq!(app.welcome_idx, n_cards - 1);
        let _ = sized_key(&mut w, &mut app, egui::Key::Enter);
        let _ = sized_settle(&mut w, &mut app);
        if app.defs.samples().len() > 1 {
            assert!(app.show_samples, "Enter on Explore a sample expands sample list");
            assert_eq!(app.welcome_idx, n_cards + n_recent, "focus advances to first sample camera");
        }
        let _ = std::fs::remove_dir_all(&user);

        // On View::Main, even when the TopBar "Edit" button holds egui focus, plain arrows immediately
        // release it and move across Main tiles so Tab and Enter work right away.
        let (mut app, dir, user) = sample_app("mv_edit_focus_trap", None);
        app.recovered.clear();
        app.view = View::Main;
        app.focus = Focus::Items;
        app.ensure_single_pane_selection();
        let mut w = Window::new();
        let out = sized_settle(&mut w, &mut app);
        let edit_a11y_id = out
            .platform_output
            .accesskit_update
            .as_ref()
            .and_then(|u| {
                u.nodes.iter().find_map(|(id, node)| {
                    (node.role() == Role::Button && node.label() == Some("Edit")).then_some(*id)
                })
            })
            .expect("TopBar Edit button in AccessKit tree");
        let _ = sized_step(
            &mut w,
            &mut app,
            vec![egui::Event::AccessKitActionRequest(ActionRequest { action: A11y::Focus, target_tree: egui::accesskit::TreeId::ROOT, target_node: edit_a11y_id, data: None,
            })],
        );
        let _ = sized_settle(&mut w, &mut app);
        assert!(w.ctx.memory(|m| m.focused()).is_some(), "Edit button should hold focus before ArrowRight");
        let before_tile = app.main_focus.clone();
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert!(w.ctx.memory(|m| m.focused()).is_none(), "ArrowRight must release TopBar Edit focus");
        assert_ne!(app.main_focus, before_tile, "ArrowRight must move Main tile selection");
        assert_eq!(app.focus, Focus::Items);
        done(&dir, &user);
    }

    #[test]
    fn arrows_traverse_tabs_groups_items_detail_and_back() {
        use crate::window::keys::Focus;

        let (mut app, dir, user) = sample_app("mv_arrows_roundtrip", None);
        let fm = app.schema.settings.iter()
            .find(|s| s.name == "Focus Mode" && !crate::pages::detail::is_ordered_scale(s))
            .unwrap()
            .clone();
        let fm_tab = app.layout_tab(&fm).to_string();
        let fm_group = app.shown_group_of(&fm);

        app.mode = Mode::Edit;
        app.select(Some(View::Tab(fm_tab.clone())), Some(fm_group.clone()), Some((&fm.name, &fm.key)));
        app.focus = Focus::Tabs;

        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);

        // Tabs -> Groups -> Items -> Detail and back to Tabs via Left.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Groups, "Right from Tabs enters Groups");

        let group_before = app.group.clone();
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Groups);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.group, group_before, "Up returns to original Group");

        app.select(Some(View::Tab(fm_tab)), Some(fm_group), Some((&fm.name, &fm.key)));
        app.focus = Focus::Groups;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Items, "Right from Groups enters Items");

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail, "Right from Items enters Detail on multi-option setting");

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Items, "Left from Detail returns to Items");

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Groups, "Left from Items returns to Groups");

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Tabs, "Left from Groups returns to Tabs");

        // Clicking a non-navigable single-value setting's detail_panel does not steal Focus::Detail from Items.
        if let Some(ro) = app.schema.settings.iter().find(|s| {
            s.text.is_none()
                && s.values.len() <= 1
                && s.range.is_none()
                && app.edit_range(s).is_none()
                && app.shown_group_of(s) != "*family"
                && !app.schema.is_unverified_draft()
        }).cloned() {
            let tab = app.layout_tab(&ro).to_string();
            let grp = app.shown_group_of(&ro);
            app.select(Some(View::Tab(tab)), Some(grp), Some((&ro.name, &ro.key)));
            app.focus = Focus::Items;
            let out = sized_settle(&mut w, &mut app);
            let accent = w.ctx.global_style().visuals.selection.stroke.color;
            if let Some((click_pos, _)) = collect_test_focus_bars(&out.shapes, accent)
                .1
                .into_iter()
                .find(|(p, t)| t == &ro.name && p.x > 650.0)
            {
                let _ = sized_step(&mut w, &mut app, vec![
                    egui::Event::PointerMoved(click_pos),
                    egui::Event::PointerButton { pos: click_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
                    egui::Event::PointerMoved(click_pos),
                    egui::Event::PointerButton { pos: click_pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
                ]);
                let _ = sized_settle(&mut w, &mut app);
                assert_eq!(app.focus, Focus::Items, "clicking non-navigable detail panel keeps Focus::Items");
            }
        }

        done(&dir, &user);
    }

    #[test]
    fn open_file_and_compare_identity_surfaces_model_fw_camera_serial_and_disambiguation() {
        let (mut app, dir, user) = sample_app("mv_cam_identity", Some(stub_menus));
        app.recovered.clear();

        // Disk file: model & firmware shown, no fabricated body serial number.
        let disk_tip = app.doc_identity_tooltip(Src::A);
        assert!(disk_tip.contains("ILCE-1M2") && disk_tip.contains("firmware 4.00"), "{disk_tip}");
        assert!(disk_tip.contains("do not store a camera serial number"), "{disk_tip}");
        assert!(!disk_tip.contains("S/N "), "disk file never fabricates serial: {disk_tip}");

        // Camera read: model, firmware, body nickname, and serial surface in Desktop UI + title, never in web /api/state or About.
        let dir_b = dir.join("body_b");
        std::fs::create_dir_all(&dir_b).unwrap();
        let p_b = dir_b.join("CAMSET01.DAT");
        std::fs::write(&p_b, SAMPLE_BYTES).unwrap();

        app.doc.as_mut().unwrap().source = Source::Camera {
            link: "USB".into(),
            read_at: "20261203_100000".into(),
            camera_name: "Body A".into(),
            serial: "SN-AAA-111".into(),
        };
        assert_eq!(app.doc_model_and_camera(Src::A).as_deref(), Some("ILCE-1M2 · α1 II · Body A · S/N SN-AAA-111"));
        assert_eq!(app.doc_identity_tag(Src::A).as_deref(), Some("ILCE-1M2 · α1 II · fw 4.00 · Body A · S/N SN-AAA-111"));
        let edit_title = app.current_window_title();
        assert!(edit_title.contains("ILCE-1M2 · α1 II") && edit_title.contains("fw 4.00") && edit_title.contains("Body A") && edit_title.contains("S/N SN-AAA-111"), "{edit_title}");

        let mut w = Window::new();
        let out_edit = sized_settle(&mut w, &mut app);
        let drawn_edit = texts(&out_edit.shapes);
        assert!(drawn_edit.iter().any(|t| t == "ILCE-1M2 · α1 II · Body A · S/N SN-AAA-111"), "Edit top bar shows identity: {drawn_edit:?}");

        // Second file with identical basename from another camera body: Compare disambiguates by nickname + serial.
        app.open_compare_with_source(p_b, Source::Camera {
            link: "network".into(),
            read_at: "20261203_100500".into(),
            camera_name: "Body B".into(),
            serial: "SN-BBB-222".into(),
        }).unwrap();
        assert_eq!(app.display_name_for(Src::A), "CAMSET01.DAT (Body A · S/N SN-AAA-111)");
        assert_eq!(app.display_name_for(Src::B), "CAMSET01.DAT (Body B · S/N SN-BBB-222)");

        app.mode = Mode::Compare;
        app.cols = vec![Col::a(0), Col::b(0)];
        let out_cmp = sized_settle(&mut w, &mut app);
        let drawn_cmp = texts(&out_cmp.shapes);
        assert!(drawn_cmp.iter().any(|t| t == "ILCE-1M2 · α1 II · Body A · S/N SN-AAA-111"), "Compare bar shows A identity: {drawn_cmp:?}");
        assert!(drawn_cmp.iter().any(|t| t == "ILCE-1M2 · α1 II · Body B · S/N SN-BBB-222"), "Compare bar shows B identity: {drawn_cmp:?}");

        let base_hover = app.col_hover(Col::a(0));
        let full_hover = app.col_hover_with_doc(Col::a(0));
        assert!(!base_hover.contains("SN-AAA-111"), "col_hover stays clean: {base_hover}");
        assert!(full_hover.contains("Body A") && full_hover.contains("S/N SN-AAA-111"), "col_hover_with_doc includes identity: {full_hover}");

        let cmp_title = app.current_window_title();
        assert!(cmp_title.contains("SN-AAA-111") && cmp_title.contains("SN-BBB-222"), "{cmp_title}");

        // Web /api/state and About details expose model/camera nickname (web) but NEVER raw body serials.
        let st_json = app.web_state(0).to_string();
        assert!(!st_json.contains("SN-AAA-111") && !st_json.contains("SN-BBB-222"), "web /api/state must never expose serials: {st_json}");
        let st: serde_json::Value = serde_json::from_str(&st_json).unwrap();
        assert_eq!(st["file"]["camera_name"], "Body A");
        assert_eq!(st["file"]["model_words"], "ILCE-1M2 · α1 II");
        assert_eq!(st["compare"]["b"]["camera_name"], "Body B");
        assert!(!app.about_details().contains("SN-AAA-111") && !app.about_details().contains("SN-BBB-222"));

        done(&dir, &user);
    }

    #[test]
    fn wave_c_tcub_interval_flash_zebra_touchpad_af_canvas_and_file_preview_ui() {
        use crate::pages::camera_panels::{
            interval_duration_summary, movie_file_preview, parse_bracket_label, stills_file_preview,
            zebra_band_summary,
        };

        assert_eq!(
            interval_duration_summary(Some(1), Some(3), Some(30)).as_deref(),
            Some("Shooting Time: 0h 01min 27sec  (30 shots × 00:03, + 00:01 start)")
        );
        assert_eq!(zebra_band_summary(false, 70, 5, 100, 109).0, "65% – 75% IRE (70% ± 5%)");
        assert_eq!(zebra_band_summary(true, 70, 5, 100, 109).0, "100+ IRE (100% – 109%+)");
        let still_prev = camset_editor::schema::UiFilePreviewSpec {
            kind: Some("still".into()),
            default_folder: Some("100MSDCF".into()),
            date_folder: Some("100YMMDD".into()),
            default_prefix: Some("DSC".into()),
            sample_stem: Some("DSC00001".into()),
            sample_ext: Some(".ARW".into()),
            ..Default::default()
        };
        assert_eq!(stills_file_preview("DSC", "Standard Form", "Series", Some(&still_prev)), "DCIM/100MSDCF/DSC00001.ARW  (Series)");
        let movie_prev = camset_editor::schema::UiFilePreviewSpec {
            kind: Some("movie".into()),
            movie_formats: vec![camset_editor::schema::UiMovieFormatSpec {
                match_values: vec![0],
                match_token: Some("cam id".into()),
                template: "{cam_id}{reel:03}{cam_pos}0001_YYMMDD_0000.MP4".into(),
            }],
            ..Default::default()
        };
        assert_eq!(
            movie_file_preview(Some(0), "Cam ID+Reel#+... ", "TITLE", Some("A"), Some(12), Some("L"), Some(&movie_prev)),
            "A012L0001_YYMMDD_0000.MP4"
        );
        assert_eq!(parse_bracket_label("0.3EV 5"), Some(("0.3 EV".into(), "5".into())));
        assert_eq!(parse_bracket_label("1.0EV 2+"), Some(("1.0 EV".into(), "2+".into())));

        let (mut app, dir, user) = sample_app("mv_wave_c", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;

        // 1. Dynamic `Setting::frame` range resolution for Custom 1 box X coordinate in Memory 1.
        let custom1_x = app.schema.settings.iter()
            .find(|s| s.name == "Custom 1 box position: X (horizontal)")
            .expect("Custom 1 box position X")
            .clone();
        assert_eq!(custom1_x.range, None);
        let (cx_lo, cx_hi) = app.edit_range_in(1, &custom1_x).expect("resolved Custom 1 box X frame bounds");
        assert!(cx_lo > 0 && cx_hi < 639 && (cx_lo..=cx_hi).contains(&320), "unexpected bounds ({cx_lo}, {cx_hi})");

        let mut w = Window::new();
        let tall_settle = |w: &mut Window, app: &mut App| -> Vec<String> {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1600.0));
            let _ = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
            let out = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
            texts(&out.shapes)
        };
        let select_heading = |app: &mut App, want: &str| -> (String, String, Vec<Vec<String>>) {
            app.schema.tabs.iter().find_map(|t| {
                app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                    let lines = app.view_lines(t, &g, &rows);
                    let fids: Vec<Vec<String>> = lines.iter().filter_map(|l| {
                        let Line::Heading { label, path, at, .. } = l else { return None };
                        (label == want || path.first().is_some_and(|p| p == want))
                            .then(|| menu_rows::fold_id(path, at))
                    }).collect();
                    (!fids.is_empty()).then(|| (t.clone(), g, fids))
                })
            }).unwrap_or_else(|| panic!("missing heading {want}"))
        };

        // 2. Time Code Preset & User Bit Preset panel (lives in Movie / S&Q menus).
        app.set_menu("Movie");
        let tc_hr = app.schema.settings.iter().find(|s| s.name == "Time Code Preset: hours").expect("TC hours").clone();
        app.apply(vec![Action::Set(0, tc_hr.slot(), 1)]);
        let (tc_t, tc_g, tc_fids) = select_heading(&mut app, "Time Code Preset");
        let (_, _, ub_fids) = select_heading(&mut app, "User Bit Preset");
        app.select(Some(View::Tab(tc_t.clone())), Some(tc_g.clone()), None);
        app.fold_all(true);
        for fid in tc_fids.iter().chain(ub_fids.iter()) {
            app.folded.remove(&App::fold_key(&tc_t, &tc_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(tc_fids[0].clone());
        let tc_txt = tall_settle(&mut w, &mut app);
        assert!(tc_txt.iter().any(|t| t.starts_with("01:00:00")), "TC readout missing: {tc_txt:?}");
        assert!(tc_txt.iter().any(|t| t == "Reset"), "TC Reset button missing: {tc_txt:?}");
        app.item_head = Some(ub_fids[0].clone());
        let ub_txt = tall_settle(&mut w, &mut app);
        assert!(ub_txt.iter().any(|t| t == "00 00 00 00"), "UB hex readout missing: {ub_txt:?}");

        // 3. Interval Shoot Func. MM:SS + shooting span & Cont. Bracket 2D matrix.
        app.set_menu("Still");
        let (iv_t, iv_g, iv_fids) = select_heading(&mut app, "Interval Shoot Func.");
        app.select(Some(View::Tab(iv_t.clone())), Some(iv_g.clone()), None);
        app.fold_all(true);
        for fid in &iv_fids {
            app.folded.remove(&App::fold_key(&iv_t, &iv_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(iv_fids[0].clone());
        let iv_txt = tall_settle(&mut w, &mut app);
        assert!(iv_txt.iter().any(|t| t.contains("Shooting Time:")), "Interval Shooting Time footer missing: {iv_txt:?}");

        let dm = app.schema.settings.iter()
            .find(|s| s.row.as_slice() == ["Drive Mode"] && s.values.iter().any(|(_, l)| l == "Cont. Bracket"))
            .expect("Drive Mode")
            .clone();
        let cb_v = dm.values.iter().find_map(|(v, l)| (l == "Cont. Bracket").then_some(*v)).unwrap();
        app.apply(vec![Action::Set(0, dm.slot(), cb_v)]);
        app.select(Some(View::Tab(iv_t)), Some(iv_g), Some((&dm.name, &dm.key)));
        app.focus = Focus::Detail;
        let brk_txt = tall_settle(&mut w, &mut app);
        assert!(brk_txt.iter().any(|t| t == "EV step × frames grid"), "Cont. Bracket 2D matrix missing: {brk_txt:?}");

        // 4. Reg. Flash Shooting Set 2-row camera panel.
        let (rf_t, rf_g, rf_fids) = select_heading(&mut app, "Reg. Flash Shooting Set");
        app.select(Some(View::Tab(rf_t.clone())), Some(rf_g.clone()), None);
        app.fold_all(true);
        for fid in &rf_fids {
            app.folded.remove(&App::fold_key(&rf_t, &rf_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(rf_fids[0].clone());
        let rf_txt = tall_settle(&mut w, &mut app);
        assert!(
            rf_txt.iter().any(|t| t.contains("Shutter Speed Range")) && rf_txt.iter().any(|t| t == "AUTO Min:"),
            "Reg. Flash panel labels missing: {rf_txt:?}"
        );

        // 5. Zebra Level Custom 1 inline IRE band card.
        let zl = app.schema.settings.iter()
            .find(|s| s.row.as_slice() == ["Zebra Level"] && s.under_option.is_none() && s.values.iter().any(|(_, l)| l == "Custom 1"))
            .expect("Zebra Level")
            .clone();
        let zl_c1 = zl.values.iter().find_map(|(v, l)| (l == "Custom 1").then_some(*v)).unwrap();
        app.apply(vec![Action::Set(0, zl.slot(), zl_c1)]);
        app.fold_all(false);
        let c1_type = app.schema.settings.iter()
            .find(|s| s.name == "Zebra Level > Custom 1 > Type")
            .expect("Zebra Custom 1 Type")
            .clone();
        app.open_page_of(&c1_type.key);
        let zl_txt = tall_settle(&mut w, &mut app);
        assert!(
            zl_txt.iter().any(|t| t.contains("IRE")) && zl_txt.iter().any(|t| t == "109%+"),
            "Zebra IRE band card missing: {zl_txt:?}"
        );

        // 6. Touch Pad Operation Area 9-zone picker.
        let op = app.schema.settings.iter()
            .find(|s| s.row.as_slice() == ["Touch Pad Settings", "Operation Area"] && s.values.len() >= 9)
            .expect("Touch Pad Operation Area")
            .clone();
        let (op_t, op_g) = (app.layout_tab(&op).to_string(), app.shown_group_of(&op));
        app.select(Some(View::Tab(op_t)), Some(op_g), Some((&op.name, &op.key)));
        app.focus = Focus::Detail;
        let op_txt = tall_settle(&mut w, &mut app);
        assert!(
            op_txt.iter().any(|t| t == "Whole Screen") && op_txt.iter().any(|t| t == "Left:") && op_txt.iter().any(|t| t == "Right:"),
            "Touch Pad Operation Area picker missing: {op_txt:?}"
        );

        // 7. File/Folder Settings live preview.
        let (fp_t, fp_g, fp_fids) = select_heading(&mut app, "File/Folder Settings");
        app.select(Some(View::Tab(fp_t.clone())), Some(fp_g.clone()), None);
        app.fold_all(true);
        for fid in &fp_fids {
            app.folded.remove(&App::fold_key(&fp_t, &fp_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(fp_fids[0].clone());
        let fp_txt = tall_settle(&mut w, &mut app);
        assert!(fp_txt.iter().any(|t| t.contains("DCIM/") && t.contains(".ARW")), "File/Folder preview missing: {fp_txt:?}");

        // 8. 640x480 AF frame canvas in Memory 1 Detail pane.
        app.target = 1;
        let af_x = app.schema.settings.iter()
            .find(|s| s.name == "AF point position X (current)")
            .expect("AF point position X")
            .clone();
        let (af_t, af_g) = (app.layout_tab(&af_x).to_string(), app.shown_group_of(&af_x));
        app.select(Some(View::Tab(af_t)), Some(af_g), Some((&af_x.name, &af_x.key)));
        app.focus = Focus::Detail;
        let af_txt = tall_settle(&mut w, &mut app);
        assert!(af_txt.iter().any(|t| t == "Center (320, 240)"), "AF frame canvas missing: {af_txt:?}");

        done(&dir, &user);
    }

    #[test]
    fn appearance_font_selector_switches_and_resets_to_inter() {
        let (mut app, dir, user) = sample_app("mv_font_selector", Some(stub_menus));
        app.recovered.clear();
        assert_eq!(app.prefs.font(), "inter");

        app.show_settings = true;
        app.settings_tab = SettingsTab::Appearance;
        let mut w = Window::new();
        let out = sized_settle(&mut w, &mut app);
        let drawn = texts(&out.shapes);
        for lbl in ["Font:", "Inter", "System UI", "Ubuntu", "Hack"] {
            assert!(drawn.iter().any(|t| t == lbl), "Settings > Appearance missing {lbl:?}: {drawn:?}");
        }
        assert_eq!(app.applied_font, "inter");

        for slug in ["ubuntu", "system", "hack"] {
            app.prefs.font = slug.into();
            let _ = sized_settle(&mut w, &mut app);
            assert_eq!(app.applied_font, slug);
        }

        app.prefs.reset_display_and_layout();
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.prefs.font(), "inter");
        assert_eq!(app.applied_font, "inter");

        done(&dir, &user);
    }

    #[test]
    fn shortcut_formatter_and_monospace_fallback_cover_mac_windows_and_linux() {
        let cases = [
            (&KEY_OPEN, "⌘ O", "Ctrl+O"),
            (&KEY_SAVE, "⌘ S", "Ctrl+S"),
            (&KEY_SAVE_AS, "⇧ ⌘ S", "Ctrl+Shift+S"),
            (&KEY_SAVE_ALL, "⌥ ⌘ S", "Ctrl+Alt+S"),
            (&KEY_SWAP, "⌘ U", "Ctrl+U"),
            (&KEY_FIND, "⌘ F", "Ctrl+F"),
            (&KEY_CLOSE, "⌘ W", "Ctrl+W"),
            (&KEY_READ, "⌘ R", "Ctrl+R"),
            (&KEY_SETTINGS, "⌘ ,", "Ctrl+,"),
            (&KEY_UNDO, "⌘ Z", "Ctrl+Z"),
            (&KEY_REDO, "⇧ ⌘ Z", "Ctrl+Shift+Z"),
            (&KEY_COLLAPSE_ALL, "⇧ ⌘ ↑", "Ctrl+Shift+↑"),
            (&KEY_EXPAND_ALL, "⇧ ⌘ ↓", "Ctrl+Shift+↓"),
        ];
        for (shortcut, mac_expected, non_mac_expected) in cases {
            assert_eq!(format_shortcut_for_os(shortcut, true), mac_expected);
            assert_eq!(format_shortcut_for_os(shortcut, false), non_mac_expected);
        }

        let ctx = egui::Context::default();
        for (os, expect_mac) in [
            (egui::os::OperatingSystem::Mac, true),
            (egui::os::OperatingSystem::Windows, false),
            (egui::os::OperatingSystem::Nix, false),
        ] {
            ctx.set_os(os);
            assert_eq!(is_mac_os(&ctx), expect_mac, "{os:?}");
            for (shortcut, mac_expected, non_mac_expected) in cases {
                let want = if expect_mac { mac_expected } else { non_mac_expected };
                assert_eq!(format_shortcut(&ctx, shortcut), want, "{os:?}");
            }
        }

        let shortcut_glyphs = ['⌘', '⇧', '⌥', '⌃', '↑', '↓', '←', '→', '−'];
        for slug in ["inter", "system", "ubuntu", "hack"] {
            let ctx = egui::Context::default();
            crate::configure_fonts_for(&ctx, slug);
            let _ = ctx.run_pass(egui::RawInput::default(), |_| {});
            for fam_id in [egui::FontId::proportional(14.0), egui::FontId::monospace(14.0)] {
                let missing: Vec<char> = ctx.fonts_mut(|f| {
                    shortcut_glyphs
                        .iter()
                        .copied()
                        .filter(|&c| !f.has_glyph(&fam_id, c))
                        .collect()
                });
                assert!(missing.is_empty(), "font stack '{slug}' ({:?}) missing shortcut glyphs: {missing:?}", fam_id.family);
            }
        }
    }

    #[test]
    fn interval_shoot_and_focus_area_row_boxes_align_without_overlap() {
        let (mut app, dir, user) = sample_app("mv_layout_align", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;

        let mut w = Window::new();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1200.0));
        let settle_shapes = |w: &mut Window, app: &mut App| -> (Vec<(egui::Pos2, String)>, Vec<egui::Rect>) {
            let sel_bg = w.ctx.global_style().visuals.selection.bg_fill;
            let _ = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
            let out = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
            fn walk(s: &egui::Shape, sel_bg: Color32, txts: &mut Vec<(egui::Pos2, String)>, rects: &mut Vec<egui::Rect>) {
                match s {
                    egui::Shape::Text(t) => txts.push((t.pos, t.galley.text().to_string())),
                    egui::Shape::Rect(r) if r.fill == sel_bg && r.rect.height() >= 14.0 => rects.push(r.rect),
                    egui::Shape::Vec(v) => v.iter().for_each(|c| walk(c, sel_bg, txts, rects)),
                    _ => {}
                }
            }
            let (mut txts, mut rects) = (Vec::new(), Vec::new());
            out.shapes.iter().for_each(|c| walk(&c.shape, sel_bg, &mut txts, &mut rects));
            (txts, rects)
        };

        // 1. Interval Shoot Func.: footer sits below rows cleanly, and Shooting Interval (1..=60s) uses seconds only.
        app.set_menu("Still");
        let (iv_t, iv_g, iv_fids) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                let fids: Vec<Vec<String>> = lines.iter().filter_map(|l| {
                    let Line::Heading { label, path, at, .. } = l else { return None };
                    (label == "Interval Shoot Func.").then(|| menu_rows::fold_id(path, at))
                }).collect();
                (!fids.is_empty()).then(|| (t.clone(), g, fids))
            })
        }).expect("Interval Shoot Func. heading");
        app.select(Some(View::Tab(iv_t.clone())), Some(iv_g.clone()), None);
        app.fold_all(true);
        for fid in &iv_fids {
            app.folded.remove(&App::fold_key(&iv_t, &iv_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(iv_fids[0].clone());
        let (iv_txts, _) = settle_shapes(&mut w, &mut app);
        let y_of = |needle: &str| -> f32 {
            iv_txts.iter()
                .find(|(_, t)| t == needle || t.starts_with(needle))
                .unwrap_or_else(|| panic!("missing {needle:?} in {iv_txts:?}"))
                .0.y
        };
        let y_start = y_of("Shooting Start Time");
        let y_iv = y_of("Shooting Interval");
        let y_shots = y_of("Number of Shots");
        let y_footer = y_of("Shooting Time:");
        assert!(y_start + 14.0 <= y_iv, "Start Time ({y_start}) must sit above Interval ({y_iv})");
        assert!(y_iv + 14.0 <= y_shots, "Interval ({y_iv}) must sit cleanly above Shots ({y_shots}) without overlap");
        assert!(y_shots + 14.0 <= y_footer, "Shooting Time footer ({y_footer}) must sit below Shots ({y_shots})");
        assert!(
            iv_txts.iter().any(|(p, t)| (p.y - y_start).abs() <= 6.0 && t.ends_with(" m")),
            "Shooting Start Time (multi-minute) must keep minutes field: {iv_txts:?}"
        );
        assert!(
            !iv_txts.iter().any(|(p, t)| (p.y - y_iv).abs() <= 6.0 && t.ends_with(" m")),
            "Shooting Interval (1..=60s) must render seconds only without minutes field: {iv_txts:?}"
        );

        // 2. Focus > Focus Area: selection boxes align vertically and share Column 2 alignment across split grids.
        let (_, _, focus_rows) = app.tab_groups("Focus").into_iter().find(|(g, _, _)| g == "Focus Area").expect("Focus Area group");
        let lines = app.view_lines("Focus", "Focus Area", &focus_rows);
        let fa_idx = lines.iter().find_map(|l| match l {
            Line::Screen { index, .. } => Some(*index),
            Line::Row { index, .. } if focus_rows[*index][0].row.first().map(String::as_str) == Some("Focus Area") => Some(*index),
            _ => None,
        }).expect("Focus Area row");
        let af_reg_idx = focus_rows.iter().position(|r| r[0].row.as_slice() == ["AF Area Registration"]).expect("AF Area Registration row");
        let fa_s = focus_rows[fa_idx][0].clone();
        let af_reg_s = focus_rows[af_reg_idx][0].clone();
        app.fold_all(false);

        let assert_row_aligned = |w: &mut Window, app: &mut App, s: &Setting, label_prefix: &str, val_str: &str| -> egui::Rect {
            app.select(Some(View::Tab("Focus".into())), Some("Focus Area".into()), Some((&s.name, &s.key)));
            app.focus = Focus::Items;
            let (txts, rects) = settle_shapes(w, app);
            let r1 = rects.iter().copied().find(|r| {
                txts.iter().any(|(p, t)| t.starts_with(label_prefix) && r.contains(*p))
            }).unwrap_or_else(|| panic!("missing selection box for {label_prefix:?}"));
            let mut r2_cands: Vec<egui::Rect> = rects.iter().copied().filter(|r| {
                r.left() > r1.right() && txts.iter().any(|(p, t)| t == val_str && r.contains(*p))
            }).collect();
            r2_cands.sort_by(|a, b| a.left().total_cmp(&b.left()));
            let r2 = r2_cands.first().copied().unwrap_or_else(|| panic!("missing value selection box for {label_prefix:?} ({val_str:?})"));
            assert!((r1.top() - r2.top()).abs() <= 0.5, "{label_prefix}: top mismatch r1={r1:?} r2={r2:?}");
            assert!((r1.height() - r2.height()).abs() <= 0.5, "{label_prefix}: height mismatch r1={r1:?} r2={r2:?}");
            assert!((r1.center().y - r2.center().y).abs() <= 0.5, "{label_prefix}: center.y mismatch r1={r1:?} r2={r2:?}");
            r2
        };

        let fa_val_str = app.row_value(&fa_s);
        let fa_r2 = assert_row_aligned(&mut w, &mut app, &fa_s, "Focus Area", &fa_val_str);
        let reg_val_str = app.row_value(&af_reg_s);
        let reg_r2 = assert_row_aligned(&mut w, &mut app, &af_reg_s, "AF Area Registration", &reg_val_str);
        assert!(
            (fa_r2.left() - reg_r2.left()).abs() <= 1.0,
            "value column must align horizontally across split Focus Area grids: Focus Area={fa_r2:?}, AF Area Reg={reg_r2:?}"
        );

        done(&dir, &user);
    }

    #[test]
    fn egui_grid_cells_never_use_bare_scope_or_add_enabled_ui() {
        use crate::no_camera_facts::{outside_tests, rust_files, rust_lines, test_module_files};

        const SAFE_WRAPPERS: &[&str] = &[
            "horizontal",
            "horizontal_wrapped",
            "horizontal_top",
            "vertical",
            "vertical_centered",
            "allocate_ui_with_layout",
            "show_ui",
            "popup_below_widget",
            "context_menu",
        ];
        const UNSAFE_WRAPPERS: &[&str] = &[
            "ui.scope(",
            "ui.scope_builder(",
            "ui.add_enabled_ui(",
            "ui.push_id(",
        ];
        const GRID_HELPERS: &[&str] = &[
            "fn draw_panel_choice_cell(",
            "fn draw_checkbox_cell(",
            "fn draw_compact_iq_cell(",
            "fn compact_editor_nav(",
            "fn inline_param_row(",
            "fn mymenu_pick(",
        ];

        fn prev_ident_before_paren(bytes: &[u8], open_paren: usize) -> Option<&str> {
            let mut end = open_paren;
            while end > 0 && bytes[end - 1].is_ascii_whitespace() {
                end -= 1;
            }
            let mut start = end;
            while start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
                start -= 1;
            }
            (start < end).then(|| std::str::from_utf8(&bytes[start..end]).unwrap_or(""))
        }

        fn find_matching_paren(bytes: &[u8], open_paren: usize) -> Option<usize> {
            let mut depth = 0usize;
            for (idx, &b) in bytes.iter().enumerate().skip(open_paren) {
                if b == b'(' {
                    depth += 1;
                } else if b == b')' {
                    depth -= 1;
                    if depth == 0 {
                        return Some(idx);
                    }
                }
            }
            None
        }

        fn find_grid_show_body(bytes: &[u8], grid_start: usize) -> Option<usize> {
            let new_open = grid_start + "egui::Grid::new(".len() - 1;
            let mut pos = find_matching_paren(bytes, new_open)? + 1;
            let text = std::str::from_utf8(bytes).ok()?;
            while pos < bytes.len() {
                while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                    pos += 1;
                }
                if bytes.get(pos) == Some(&b'.') {
                    pos += 1;
                    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                        pos += 1;
                    }
                    if text[pos..].starts_with("show(") {
                        let show_open = pos + "show".len();
                        let show_close = find_matching_paren(bytes, show_open)?;
                        let inner = &text[show_open + 1..show_close];
                        let bar1 = inner.find('|')?;
                        let bar2 = inner[bar1 + 1..].find('|')? + bar1 + 1;
                        let brace_rel = inner[bar2 + 1..].find('{')?;
                        return Some(show_open + 1 + bar2 + 1 + brace_rel);
                    }
                    while pos < bytes.len() && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'_') {
                        pos += 1;
                    }
                    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                        pos += 1;
                    }
                    if bytes.get(pos) == Some(&b'(') {
                        pos = find_matching_paren(bytes, pos)? + 1;
                    }
                    continue;
                }
                break;
            }
            None
        }

        fn find_fn_body(bytes: &[u8], fn_start: usize) -> Option<usize> {
            let text = std::str::from_utf8(bytes).ok()?;
            let open_paren = text[fn_start..].find('(')? + fn_start;
            let close_paren = find_matching_paren(bytes, open_paren)?;
            let mut brace_rel = None;
            let mut i = close_paren + 1;
            while i < bytes.len() {
                if bytes[i] == b'{' {
                    brace_rel = Some(i);
                    break;
                }
                if bytes[i] == b';' {
                    break;
                }
                i += 1;
            }
            brace_rel
        }

        fn audit_body(
            rel: &str,
            kind: &str,
            code: &str,
            byte_lines: &[usize],
            body_open: usize,
            violations: &mut Vec<String>,
        ) {
            let bytes = code.as_bytes();
            let mut brace_safe = vec![false];
            let mut paren_safe: Vec<bool> = Vec::new();
            let mut i = body_open + 1;
            while i < bytes.len() && !brace_safe.is_empty() {
                let in_safe = *brace_safe.last().unwrap_or(&false) || paren_safe.iter().any(|&s| s);
                if !in_safe {
                    if let Some(pat) = UNSAFE_WRAPPERS.iter().find(|p| code[i..].starts_with(**p)) {
                        let line_no = byte_lines[i];
                        violations.push(format!(
                            "{rel}:{line_no} ({kind}): bare `{pat}` without an enclosing `ui.horizontal(|ui| ...)` breaks egui::Grid LEFT_CENTER vertical alignment"
                        ));
                    }
                }
                match bytes[i] {
                    b'(' => {
                        let safe_call = prev_ident_before_paren(bytes, i)
                            .is_some_and(|id| SAFE_WRAPPERS.contains(&id));
                        paren_safe.push(safe_call);
                    }
                    b')' => {
                        let _ = paren_safe.pop();
                    }
                    b'{' => {
                        brace_safe.push(in_safe);
                    }
                    b'}' => {
                        let _ = brace_safe.pop();
                    }
                    _ => {}
                }
                i += 1;
            }
        }

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut sources = Vec::new();
        rust_files(&root.join("src"), &mut sources);
        sources.sort();
        let tests = test_module_files(&sources);
        let mut audited_roots = 0usize;
        let mut violations = Vec::new();

        for f in sources.iter().filter(|f| f.file_name().is_some_and(|n| n != "test_support.rs") && !tests.contains(f)) {
            let raw = std::fs::read_to_string(f).unwrap();
            let lines = outside_tests(rust_lines(&raw));
            let mut code = String::new();
            let mut byte_lines = Vec::new();
            for l in &lines {
                code.push_str(&l.code);
                code.push('\n');
                byte_lines.resize(code.len(), l.no);
            }
            let rel = f.strip_prefix(root).unwrap_or(f).display().to_string();
            let bytes = code.as_bytes();

            for (at, _) in code.match_indices("egui::Grid::new(") {
                if let Some(body_open) = find_grid_show_body(bytes, at) {
                    audited_roots += 1;
                    audit_body(&rel, "egui::Grid", &code, &byte_lines, body_open, &mut violations);
                }
            }
            for helper in GRID_HELPERS {
                for (at, _) in code.match_indices(helper) {
                    if let Some(body_open) = find_fn_body(bytes, at) {
                        audited_roots += 1;
                        let name = helper.trim_start_matches("fn ").trim_end_matches('(');
                        audit_body(&rel, name, &code, &byte_lines, body_open, &mut violations);
                    }
                }
            }
        }

        assert!(audited_roots >= 40, "expected >= 40 audited egui::Grid and cell helper roots, got {audited_roots}");
        assert!(
            violations.is_empty(),
            "found bare ui.scope / ui.add_enabled_ui / ui.push_id inside egui::Grid or grid cell helpers:\n{}",
            violations.join("\n")
        );
    }

    struct ClippedTextRow {
        seq: usize,
        text_id: usize,
        vis: egui::Rect,
        text: String,
    }

    struct ClippedShapes {
        txts: Vec<ClippedTextRow>,
        clashes: Vec<String>,
        rects: Vec<(usize, egui::Rect, egui::Color32)>,
        occluders: Vec<(usize, egui::Rect)>,
    }

    fn walk_clipped_shapes(shapes: &[egui::epaint::ClippedShape]) -> ClippedShapes {
        fn walk_one(seq: &mut usize, clip: egui::Rect, s: &egui::Shape, next_tid: &mut usize, out: &mut ClippedShapes) {
            let ClippedShapes { txts, clashes, rects, occluders } = out;
            match s {
                egui::Shape::Text(t) => {
                    let cur_seq = *seq;
                    *seq += 1;
                    let full = t.galley.text();
                    if full.contains('🔥') {
                        clashes.push(full.to_string());
                    }
                    let text_id = *next_tid;
                    *next_tid += 1;
                    if t.angle == 0.0 && !t.galley.rows.is_empty() {
                        for row in &t.galley.rows {
                            let row_txt: String = row.glyphs.iter().map(|g| g.chr).collect();
                            if row_txt.trim().is_empty() {
                                continue;
                            }
                            let vis = row.visuals.mesh_bounds.translate(t.pos.to_vec2() + row.pos.to_vec2()).intersect(clip);
                            if vis.width() > 1.0 && vis.height() > 1.0 {
                                txts.push(ClippedTextRow { seq: cur_seq, text_id, vis, text: row_txt });
                            }
                        }
                    } else if !full.trim().is_empty() {
                        let vis = t.visual_bounding_rect().intersect(clip);
                        if vis.width() > 1.0 && vis.height() > 1.0 {
                            txts.push(ClippedTextRow { seq: cur_seq, text_id, vis, text: full.to_string() });
                        }
                    }
                }
                egui::Shape::Rect(r) => {
                    let cur_seq = *seq;
                    *seq += 1;
                    let vis = r.rect.intersect(clip);
                    if r.fill.a() >= 200 && vis.width() >= 300.0 && vis.height() >= 200.0 {
                        occluders.push((cur_seq, vis));
                    }
                    if r.rect.height() >= 14.0 && r.fill != Color32::TRANSPARENT {
                        rects.push((cur_seq, r.rect, r.fill));
                    }
                }
                egui::Shape::Vec(v) => {
                    for c in v {
                        walk_one(seq, clip, c, next_tid, out);
                    }
                }
                _ => {
                    *seq += 1;
                }
            }
        }

        let mut seq = 0usize;
        let mut next_tid = 0usize;
        let mut out = ClippedShapes { txts: Vec::new(), clashes: Vec::new(), rects: Vec::new(), occluders: Vec::new() };
        for cs in shapes {
            walk_one(&mut seq, cs.clip_rect, &cs.shape, &mut next_tid, &mut out);
        }
        out
    }

    fn settle_check_clashes(w: &mut Window, app: &mut App, size: egui::Vec2, label: &str) -> egui::FullOutput {
        app.toast = None;
        w.ctx.options_mut(|o| o.warn_on_id_clash = true);
        w.ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut out = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |__root_ui| {
            app.run_root_ui(__root_ui);
        });
        for _ in 0..4 {
            let needs_more = out
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .is_some_and(|v| v.repaint_delay.is_zero());
            out = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |__root_ui| {
                app.run_root_ui(__root_ui);
            });
            if !needs_more {
                break;
            }
        }
        let clipped = walk_clipped_shapes(&out.shapes);
        assert!(clipped.clashes.is_empty(), "{label}: egui ID clash detected: {:?}", clipped.clashes);
        out
    }

    fn assert_clean_frame(w: &mut Window, app: &mut App, size: egui::Vec2, label: &str) -> egui::FullOutput {
        let out = settle_check_clashes(w, app, size, label);
        let ClippedShapes { txts, occluders, .. } = walk_clipped_shapes(&out.shapes);

        for i in 0..txts.len() {
            let a = &txts[i];
            let a_s = a.vis.shrink2(egui::vec2(1.5, 2.0));
            if !a_s.is_positive() {
                continue;
            }
            for b in &txts[(i + 1)..] {
                if a.text_id == b.text_id {
                    continue;
                }
                let b_s = b.vis.shrink2(egui::vec2(1.5, 2.0));
                if !b_s.is_positive() {
                    continue;
                }
                let inter = a_s.intersect(b_s);
                if !inter.is_positive() {
                    continue;
                }
                let occluded = occluders.iter().any(|(seq_r, occ)| {
                    *seq_r > a.seq && *seq_r < b.seq && occ.intersects(inter)
                });
                assert!(
                    occluded,
                    "{label}: overlapping visible text in frame:\n  A: {:?} @ {:?}\n  B: {:?} @ {:?}\n  intersection: {inter:?}",
                    a.text, a.vis, b.text, b.vis
                );
            }
        }
        out
    }

    #[test]
    fn all_views_and_unfolded_menus_have_no_id_clashes_or_text_overlaps() {
        let default_size = egui::vec2(DEFAULT_WINDOW_SIZE[0], DEFAULT_WINDOW_SIZE[1]);
        let mut w = Window::new();
        crate::configure_fonts_for(&w.ctx, "inter");

        // 1. Welcome screen with recent files AND inline Sample cameras side-by-side at 1280x860
        let welcome_user = crate::definitions::definitions_tests::scratch("mv_clean_welcome");
        let mut welcome_app = crate::definitions::definitions_tests::app_with(&welcome_user);
        welcome_app.prefs.recent = vec![
            "/tmp/sample_a.DAT".into(),
            "/tmp/sample_b.DAT".into(),
        ];
        welcome_app.show_samples = true;
        assert_clean_frame(&mut w, &mut welcome_app, default_size, "Welcome inline samples");
        let _ = std::fs::remove_dir_all(&welcome_user);

        // 2. Open sample camera: sweep Main, All (with/without search clear button), Memories, MyMenu, every (menu, tab, group) unfolded, Compare, Settings tabs
        let (mut app, dir, user) = sample_app("mv_clean_all", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();

        for (vname, view, q) in [
            ("Main", View::Main, ""),
            ("All (no search)", View::All, ""),
            ("All (search clear btn)", View::All, "ISO"),
            ("Memories", View::Memories, ""),
        ] {
            app.mode = Mode::Edit;
            app.search = q.to_string();
            app.select(Some(view), None, None);
            assert_clean_frame(&mut w, &mut app, default_size, vname);
        }
        app.search.clear();

        if app.schema.camera.my_menu.is_some() {
            app.mode = Mode::Edit;
            app.select(Some(View::MyMenu), None, None);
            assert_clean_frame(&mut w, &mut app, default_size, "MyMenu");
        }

        let menu_names: Vec<String> = if app.menus().is_empty() {
            vec![String::new()]
        } else {
            app.menus().iter().map(|m| m.name.clone()).collect()
        };
        for m in &menu_names {
            if !m.is_empty() {
                app.set_menu(m);
            }
            let tabs = app.menu_tabs();
            for tab in &tabs {
                let groups = app.tab_groups(tab);
                for (gname, is_fam, _) in groups {
                    if is_fam {
                        continue;
                    }
                    app.mode = Mode::Edit;
                    app.select(Some(View::Tab(tab.clone())), Some(gname.clone()), None);
                    app.fold_all(false);
                    let where_lbl = format!("Menu({m}) > {tab} > {gname}");
                    assert_clean_frame(&mut w, &mut app, default_size, &where_lbl);
                }
            }
        }

        app.mode = Mode::Compare;
        assert_clean_frame(&mut w, &mut app, default_size, "Compare");

        app.mode = Mode::Edit;
        app.show_settings = true;
        for st in SettingsTab::ALL {
            app.settings_tab = st;
            assert_clean_frame(&mut w, &mut app, default_size, &format!("Settings({st:?})"));
        }
        app.show_settings = false;

        // 3. Draft banner + Expert Open with... + active search clear button (widest top bar combination at 1280x860)
        if let Some((draft_model, draft_fw)) = app.defs.samples().into_iter().find_map(|(i, _)| {
            let s = &app.defs.list[i];
            s.is_unverified_draft().then(|| (s.model.clone(), s.firmware().to_string()))
        }) {
            app.open_sample_by_camera_now(&draft_model, &draft_fw);
            app.prefs.expert = true;
            app.prefs.expert_tech_details = true;
            app.sync_expert_state();
            app.search = "ISO".into();
            if let Some(first_tab) = app.menu_tabs().into_iter().next() {
                app.select(Some(View::Tab(first_tab)), None, None);
            }
            assert_clean_frame(&mut w, &mut app, default_size, &format!("Draft wide topbar ({draft_model} {draft_fw})"));
        }

        done(&dir, &user);
    }

    #[test]
    fn all_menu_groups_align_selection_boxes_and_split_grid_columns() {
        let (mut app, dir, user) = sample_app("mv_all_grid_align", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();

        let mut w = Window::new();
        crate::configure_fonts_for(&w.ctx, "inter");
        let sweep_size = egui::vec2(1280.0, 2400.0);

        let menu_names: Vec<String> = if app.menus().is_empty() {
            vec![String::new()]
        } else {
            app.menus().iter().map(|m| m.name.clone()).collect()
        };

        let mut tested_rows = 0usize;
        let mut tested_split_groups = 0usize;
        let mut seen_group_sigs: std::collections::HashSet<(String, String, Vec<String>)> = Default::default();

        for m in &menu_names {
            if !m.is_empty() {
                app.set_menu(m);
            }
            for tab in app.menu_tabs() {
                for (gname, is_fam, rows) in app.tab_groups(&tab) {
                    if is_fam {
                        continue;
                    }
                    let lines = app.view_lines(&tab, &gname, &rows);
                    let row_sig: Vec<String> = rows.iter().map(|r| r[0].key.clone()).collect();
                    if !seen_group_sigs.insert((tab.clone(), gname.clone(), row_sig)) {
                        continue;
                    }
                    app.fold_all(false);
                    let hidden_lines = menu_rows::hidden(&lines, &rows, |p| {
                        app.folded.contains(&App::fold_key(&tab, &gname, p))
                    });
                    let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                    let mut hold_matrix_ranges: Vec<(usize, usize)> = Vec::new();
                    for (li, l) in lines.iter().enumerate() {
                        if matches!(l, Line::Heading { .. }) {
                            if let Some((end_li, _)) = custom_hold_matrix(&lines, &rows, &def_names, li, app.schema.camera.ui.as_ref()) {
                                hold_matrix_ranges.push((li, end_li));
                            }
                        }
                    }

                    let mut sample_indices: Vec<(usize, bool, String)> = Vec::new();
                    let mut after_break = true;
                    let mut saw_sub = false;
                    let mut saw_screen = false;
                    for (li, l) in lines.iter().enumerate() {
                        if hidden_lines[li] {
                            continue;
                        }
                        let in_hold_matrix = hold_matrix_ranges.iter().any(|&(s, e)| li >= s && li < e);
                        match l {
                            Line::Heading { .. } | Line::More | Line::Mode(_) => {
                                after_break = true;
                            }
                            Line::Screen { index, depth } | Line::Row { index, depth } => {
                                let is_scr = matches!(l, Line::Screen { .. });
                                let is_caret = menu_rows::own_row_fold_id(&lines, &rows, li).is_some();
                                let s = &rows[*index][0];
                                if app.is_internal_mode_row(s, app.target) {
                                    continue;
                                }
                                let title = if is_scr {
                                    menu_rows::with_words(
                                        s.row.last().map(String::as_str).unwrap_or(s.name.as_str()),
                                        s.row_words(s.row.len().saturating_sub(1)),
                                    )
                                } else {
                                    app.setting_title(s)
                                };
                                let want_variant = !in_hold_matrix
                                    && (after_break
                                        || (is_scr && !saw_screen)
                                        || (*depth > 0 && !saw_sub)
                                        || is_caret);
                                if want_variant && !sample_indices.iter().any(|(idx, ..)| *idx == *index) {
                                    sample_indices.push((*index, *depth == 0 && !is_scr, title));
                                    after_break = false;
                                    if is_scr { saw_screen = true; }
                                    if *depth > 0 { saw_sub = true; }
                                }
                            }
                            Line::NoRecord { .. } => {}
                        }
                    }

                    let base_folded = app.folded.clone();
                    let mut items_r2_lefts: Vec<(String, f32)> = Vec::new();
                    for (idx, _top_plain, title) in &sample_indices {
                        let s = &rows[*idx][0];
                        app.select(Some(View::Tab(tab.clone())), Some(gname.clone()), Some((&s.name, &s.key)));
                        app.focus = Focus::Items;
                        let out = settle_check_clashes(
                            &mut w,
                            &mut app,
                            sweep_size,
                            &format!("Align({m} > {tab} > {gname} > {})", s.name),
                        );
                        let sel_bg = w.ctx.global_style().visuals.selection.bg_fill;
                        let folded_stayed_same = app.folded == base_folded;
                        if !folded_stayed_same {
                            app.folded = base_folded.clone();
                        }
                        let ClippedShapes { txts, rects, .. } = walk_clipped_shapes(&out.shapes);
                        let Some(r1) = rects.iter().copied().find(|(_, r, f)| {
                            *f == sel_bg
                                && r.left() < 780.0
                                && txts.iter().any(|tr| {
                                    let clean = tr.text.trim_start_matches("● ").trim_start();
                                    r.intersects(tr.vis) && (clean == title || clean.starts_with(title))
                                })
                        }).map(|(_, r, _)| r) else {
                            continue;
                        };
                        let mut same_band: Vec<egui::Rect> = rects.iter().copied().filter_map(|(_, r, f)| {
                            (f == sel_bg
                                && r.left() > r1.right()
                                && r.left() < 860.0
                                && (r.center().y - r1.center().y).abs() <= 10.0)
                                .then_some(r)
                        }).collect();
                        same_band.sort_by(|a, b| a.left().total_cmp(&b.left()));
                        if let Some(r2) = same_band.first().copied() {
                            tested_rows += 1;
                            assert!(
                                (r1.top() - r2.top()).abs() <= 0.5
                                    && (r1.height() - r2.height()).abs() <= 0.5
                                    && (r1.center().y - r2.center().y).abs() <= 0.5,
                                "Selection boxes misaligned in {m} > {tab} > {gname} > {}:\n  r1={r1:?}\n  r2={r2:?}",
                                s.name
                            );
                            if folded_stayed_same && same_band.len() == 1 && r1.width() <= 280.0 {
                                items_r2_lefts.push((s.name.clone(), r2.left()));
                            }
                        }
                    }
                    if items_r2_lefts.len() >= 2 {
                        tested_split_groups += 1;
                        let min_x = items_r2_lefts.iter().map(|(_, x)| *x).fold(f32::INFINITY, f32::min);
                        let max_x = items_r2_lefts.iter().map(|(_, x)| *x).fold(f32::NEG_INFINITY, f32::max);
                        assert!(
                            (max_x - min_x) <= 1.0,
                            "Split-grid value columns misaligned in {m} > {tab} > {gname}: {items_r2_lefts:?}"
                        );
                    }
                }
            }
        }
        assert!(tested_rows >= 40, "expected >= 40 aligned menu rows tested, got {tested_rows}");
        assert!(tested_split_groups >= 1, "expected >= 1 split-grid group tested, got {tested_split_groups}");

        // Cross-definition custom panel sweep: every shipped sample with Interval Shoot Func. / BULB Timer Settings
        let samples: Vec<(String, String)> = app.defs.samples().into_iter().map(|(i, _)| {
            let s = &app.defs.list[i];
            (s.model.clone(), s.firmware().to_string())
        }).collect();
        let mut tested_timer_defs = 0usize;
        for (model, fw) in samples {
            app.open_sample_by_camera_now(&model, &fw);
            app.recovered.clear();
            app.prefs.flat_list = false;
            app.prefs.expert = false;
            app.sync_expert_state();
            let menus_for_def: Vec<String> = if app.menus().is_empty() {
                vec![String::new()]
            } else {
                app.menus().iter().take(1).map(|m| m.name.clone()).collect()
            };
            for m in menus_for_def {
                if !m.is_empty() {
                    app.set_menu(&m);
                }
                for tab in app.menu_tabs() {
                    for (gname, is_fam, rows) in app.tab_groups(&tab) {
                        if is_fam {
                            continue;
                        }
                        if !rows.iter().any(|r| r[0].row.first().is_some_and(|h| h == "Interval Shoot Func." || h == "BULB Timer Settings")) {
                            continue;
                        }
                        let lines = app.view_lines(&tab, &gname, &rows);
                        let has_iv = lines.iter().any(|l| matches!(l, Line::Heading { label, .. } if label == "Interval Shoot Func." || label == "BULB Timer Settings"));
                        if !has_iv {
                            continue;
                        }
                        tested_timer_defs += 1;
                        app.select(Some(View::Tab(tab.clone())), Some(gname.clone()), None);
                        app.fold_all(false);
                        let out = assert_clean_frame(
                            &mut w,
                            &mut app,
                            sweep_size,
                            &format!("Timer panel ({model} {fw} > {tab} > {gname})"),
                        );
                        let ClippedShapes { txts, .. } = walk_clipped_shapes(&out.shapes);
                        if let Some(footer_t) = txts.iter().find(|t| t.text.starts_with("Shooting Time:") || t.text.starts_with("Total Cycle:")) {
                            let footer_r = footer_t.vis;
                            for field in ["Shooting Start Time", "Shooting Interval", "Number of Shots", "Exposure Time"] {
                                if let Some(ft) = txts.iter().find(|t| t.text == field) {
                                    let fr = ft.vis;
                                    assert!(
                                        fr.bottom() <= footer_r.top() + 1.0,
                                        "{model} {fw}: footer ({footer_r:?}) must sit below {field} ({fr:?})"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(tested_timer_defs >= 1, "expected at least 1 definition with Interval/BULB timer panel, got {tested_timer_defs}");

        done(&dir, &user);
    }

    #[test]
    fn zoom_and_hack_font_and_themes_have_no_id_clashes_or_text_overlaps() {
        let sweep_groups = [
            ("Shooting", "Shooting Mode"),
            ("Shooting", "Drive Mode"),
            ("Shooting", "Image Quality/Rec"),
            ("Shooting", "File"),
            ("Exposure/Color", "White Balance"),
            ("Exposure/Color", "Color/Tone"),
            ("Focus", "Focus Area"),
            ("Focus", "AF/MF"),
            ("Playback", "Playback Option"),
            ("Setup", "Operation Customize"),
            ("Setup", "Dial Customize"),
            ("Setup", "Setup Option"),
        ];

        let welcome_user = crate::definitions::definitions_tests::scratch("mv_z_w_shared");
        let mut welcome_app = crate::definitions::definitions_tests::app_with(&welcome_user);
        welcome_app.recovered.clear();
        welcome_app.prefs.recent = vec!["/tmp/sample_a.DAT".into(), "/tmp/sample_b.DAT".into()];
        welcome_app.show_samples = true;

        let (mut app, dir, user) = sample_app("mv_z_shared", None);
        app.recovered.clear();
        let first_menu = (!app.menus().is_empty()).then(|| app.menus()[0].name.clone());

        let mut run_case = |tag: &str, font: &str, zoom: f32, density: u8, theme: &str| {
            let logical = egui::vec2(DEFAULT_WINDOW_SIZE[0] / zoom, DEFAULT_WINDOW_SIZE[1] / zoom);
            let mut w = Window::new();
            crate::configure_fonts_for(&w.ctx, font);
            w.ctx.set_zoom_factor(zoom);

            // Welcome with inline samples + recent files
            welcome_app.prefs.font = font.into();
            welcome_app.prefs.zoom = zoom;
            welcome_app.prefs.density = density;
            welcome_app.prefs.set_theme(theme);
            assert_clean_frame(&mut w, &mut welcome_app, logical, &format!("{tag} Welcome"));

            // Opened verified sample across views + representative unfolded custom panels
            app.folded.clear();
            app.cmp_mem.matrix_closed.clear();
            app.prefs.flat_list = false;
            app.prefs.expert = false;
            app.sync_expert_state();
            app.prefs.font = font.into();
            app.prefs.zoom = zoom;
            app.prefs.density = density;
            app.prefs.set_theme(theme);
            if let Some(m) = &first_menu {
                app.set_menu(m);
            }

            for (vname, view, q) in [
                ("Main", View::Main, ""),
                ("All", View::All, ""),
                ("All search", View::All, "ISO"),
                ("Memories", View::Memories, ""),
            ] {
                app.mode = Mode::Edit;
                app.search = q.into();
                app.select(Some(view), None, None);
                assert_clean_frame(&mut w, &mut app, logical, &format!("{tag} {vname}"));
            }
            app.search.clear();

            if app.schema.camera.my_menu.is_some() {
                app.mode = Mode::Edit;
                app.select(Some(View::MyMenu), None, None);
                assert_clean_frame(&mut w, &mut app, logical, &format!("{tag} MyMenu"));
            }

            for (tab, gname) in sweep_groups {
                let groups = app.tab_groups(tab);
                let Some((_, _, rows)) = groups.into_iter().find(|(g, fam, _)| !*fam && g == gname) else {
                    continue;
                };
                // Pick a White Balance or AF position item when present so 2D grids & canvases render in Detail
                let pick = rows.iter().find_map(|r| {
                    let s = &r[0];
                    (s.name == "White Balance" || s.name.contains("AF point"))
                        .then(|| (s.name.clone(), s.key.clone()))
                });
                app.mode = Mode::Edit;
                match pick {
                    Some((n, k)) => app.select(Some(View::Tab(tab.into())), Some(gname.into()), Some((&n, &k))),
                    None => app.select(Some(View::Tab(tab.into())), Some(gname.into()), None),
                }
                app.fold_all(false);
                assert_clean_frame(&mut w, &mut app, logical, &format!("{tag} {tab} > {gname}"));
            }

            app.mode = Mode::Compare;
            assert_clean_frame(&mut w, &mut app, logical, &format!("{tag} Compare"));

            app.mode = Mode::Edit;
            app.show_settings = true;
            for st in [SettingsTab::Appearance, SettingsTab::Editing, SettingsTab::About] {
                app.settings_tab = st;
                assert_clean_frame(&mut w, &mut app, logical, &format!("{tag} Settings({st:?})"));
            }
            app.show_settings = false;
        };

        run_case("z130_inter", "inter", 1.3, 1, "dark");
        run_case("z150_inter", "inter", 1.5, 1, "dark");
        run_case("hack_spacious_light", "hack", 1.0, 2, "github-light");
        run_case("hc_dark", "inter", 1.3, 1, "high-contrast-dark");
        run_case("hc_light", "inter", 1.0, 1, "high-contrast-light");

        if let Some((draft_model, draft_fw)) = app.defs.samples().into_iter().find_map(|(i, _)| {
            let s = &app.defs.list[i];
            s.is_unverified_draft().then(|| (s.model.clone(), s.firmware().to_string()))
        }) {
            app.link_ui.suppress_toast_once = true;
            app.open_sample_by_camera_now(&draft_model, &draft_fw);
            app.toast = None;
            app.mode = Mode::Edit;
            app.prefs.expert = true;
            app.prefs.expert_tech_details = true;
            app.sync_expert_state();
            app.search = "ISO".into();
            if let Some(t0) = app.menu_tabs().into_iter().next() {
                app.select(Some(View::Tab(t0)), None, None);
            }
            for (tag, font, zoom, density, theme) in [
                ("z130_inter", "inter", 1.3_f32, 1_u8, "dark"),
                ("hack_spacious_light", "hack", 1.0_f32, 2_u8, "github-light"),
            ] {
                let logical = egui::vec2(DEFAULT_WINDOW_SIZE[0] / zoom, DEFAULT_WINDOW_SIZE[1] / zoom);
                let mut w = Window::new();
                crate::configure_fonts_for(&w.ctx, font);
                w.ctx.set_zoom_factor(zoom);
                app.prefs.font = font.into();
                app.prefs.zoom = zoom;
                app.prefs.density = density;
                app.prefs.set_theme(theme);
                assert_clean_frame(&mut w, &mut app, logical, &format!("{tag} Draft wide topbar"));
            }
        }

        let _ = std::fs::remove_dir_all(&welcome_user);
        done(&dir, &user);
    }

    #[test]
    fn all_16_definitions_designer_panels_orientations_and_memories() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        let samples: Vec<(String, String)> = app.defs.samples().into_iter()
            .map(|(i, _)| {
                let d = &app.defs.list[i];
                (d.model.clone(), d.firmware().to_string())
            })
            .collect();
        assert!(samples.len() >= 16 && samples.len() == app.defs.list.len(), "expected >= 16 shipped samples");

        let mut single_slot_iq_count = 0usize;
        let mut dual_slot_iq_count = 0usize;
        let mut af_canvas_bodies = 0usize;

        for (model, fw) in &samples {
            app.open_sample_by_camera_now(model, fw);
            app.prefs.expert = false;
            app.sync_expert_state();
            let is_partial_no_draft = app.schema.is_mixed_draft() && !app.schema.has_unverified_draft();
            let doc = app.doc.as_ref().expect("sample doc");

            assert!(app.has_memories(), "{model}: expected has_memories");
            assert!(!app.dial_sets().is_empty(), "{model}: expected non-empty dial_sets");
            assert!(!app.memories_title().trim().is_empty(), "{model}: empty memories_title");
            assert!(!app.memories_intro().trim().is_empty(), "{model}: empty memories_intro");
            if app.schema.camera.dial().is_empty() {
                assert!(
                    !app.memories_intro().contains("mode-dial"),
                    "{model}: dial-less memories_intro must not mention mode-dial: {}",
                    app.memories_intro()
                );
                let (_, hover, _) = app.recall_words(app.dial_sets()[0], "", "");
                assert!(
                    !hover.contains("turning the dial"),
                    "{model}: dial-less recall_words must not say turning the dial: {hover}"
                );
            }

            let iq_rows = app.tab_groups("Shooting").into_iter()
                .find(|(g, fam, _)| !*fam && g == "Image Quality/Rec")
                .map(|(_, _, r)| r)
                .unwrap_or_else(|| panic!("{model}: missing Shooting > Image Quality/Rec"));
            let iq_lines = app.view_lines("Shooting", "Image Quality/Rec", &iq_rows);
            let rec_media = app.schema.settings.iter().find(|o| {
                o.placed() && o.tab == "Shooting" && !App::expert_only(o) && o.values.iter().any(|(_, l)| l == "Sort Recording")
            }).cloned();
            let mut found_codec = false;
            let mut found_iq = false;
            for (li, l) in iq_lines.iter().enumerate() {
                if let Line::Heading { label, .. } = l {
                    if matches!(label.as_str(), "Movie Settings" | "S&Q Settings" | "Time-lapse Settings") {
                        assert!(
                            crate::pages::customize::custom_key_panel(&iq_lines, &iq_rows, li, app.schema.camera.ui.as_ref()).is_none(),
                            "{model}: codec heading {label} hijacked by custom_key_panel"
                        );
                        if crate::pages::image_quality::codec_settings_block(&iq_lines, &iq_rows, li, app.schema.camera.ui.as_ref()).is_some() {
                            found_codec = true;
                        }
                    } else if let Some((_, iq)) = crate::pages::image_quality::image_quality_block(&iq_lines, &iq_rows, rec_media.clone(), li, app.schema.camera.ui.as_ref()) {
                        found_iq = true;
                        if iq.has_dual_slots { dual_slot_iq_count += 1; } else { single_slot_iq_count += 1; }
                    }
                } else if matches!(l, Line::Row { depth: 0, .. }) {
                    if let Some((_, iq)) = crate::pages::image_quality::single_slot_image_quality_block(&iq_lines, &iq_rows, li, app.schema.camera.ui.as_ref()) {
                        found_iq = true;
                        assert!(!iq.has_dual_slots);
                        single_slot_iq_count += 1;
                    }
                }
            }
            if !is_partial_no_draft {
                assert!(found_codec, "{model}: expected at least one codec_settings_block");
            }
            assert!(found_iq || is_partial_no_draft, "{model}: expected image_quality_block or single_slot_image_quality_block");

            let mut fn_count = 0usize;
            let mut ck_count = 0usize;
            let mut dw_count = 0usize;
            for (_, _, s_rows) in app.tab_groups("Setup").into_iter().filter(|(_, fam, _)| !*fam) {
                let s_lines = app.group_lines(&s_rows);
                for (li, l) in s_lines.iter().enumerate() {
                    if matches!(l, Line::Heading { .. }) {
                        if crate::pages::customize::fn_menu_grid(&s_lines, &s_rows, li, app.schema.camera.ui.as_ref()).is_some() {
                            fn_count += 1;
                        } else if crate::pages::customize::dial_wheel_panel(&s_lines, &s_rows, li, app.schema.camera.ui.as_ref()).is_some() {
                            dw_count += 1;
                        } else if crate::pages::customize::custom_key_panel(&s_lines, &s_rows, li, app.schema.camera.ui.as_ref()).is_some() {
                            ck_count += 1;
                        }
                    }
                }
            }
            if !is_partial_no_draft {
                assert!(fn_count >= 1, "{model}: expected fn_menu_grid (got {fn_count})");
                assert!(ck_count >= 2, "{model}: expected >= 2 custom_key_panel sections (got {ck_count})");
                assert!(dw_count >= 1, "{model}: expected >= 1 dial_wheel_panel section (got {dw_count})");
            }

            let fa_orient = app.collect_orientation_rows("Focus Area", 0, false);
            if !is_partial_no_draft || !fa_orient.is_empty() {
                assert!(
                    !fa_orient.is_empty() && fa_orient.iter().all(|(_, cols)| cols.iter().all(Option::is_some)),
                    "{model}: incomplete Focus Area orientation table"
                );
            }
            let reg_orient = app.collect_orientation_rows("AF Area Registration", 0, false);
            if !is_partial_no_draft || !reg_orient.is_empty() {
                assert!(
                    !reg_orient.is_empty() && reg_orient.iter().all(|(_, cols)| cols.iter().all(Option::is_some)),
                    "{model}: incomplete AF Area Registration orientation table"
                );
            }

            if app.schema.settings.iter().any(|s| app.resolve_af_frame_pair(doc, 1, s).is_some()) {
                af_canvas_bodies += 1;
            }

            if let Some((_, _, fl_rows)) = app.tab_groups("Exposure/Color").into_iter().find(|(g, fam, _)| !*fam && g == "Flash") {
                let fl_lines = app.group_lines(&fl_rows);
                for (li, l) in fl_lines.iter().enumerate() {
                    if let Line::Heading { .. } = l {
                        if let Some((_, rf)) = crate::pages::camera_panels::reg_flash_block(&fl_lines, &fl_rows, li, app.schema.camera.ui.as_ref()) {
                            if rf.ss_toggle.is_none() && (rf.ss_min.is_some() || rf.ss_max.is_some()) {
                                let sum = rf.collapsed_summary(&app, &fl_rows).unwrap().0;
                                assert!(sum.contains("Shutter Speed Range"), "{model}: missing SS summary: {sum}");
                            }
                        }
                    }
                }
            }
        }
        assert!(dual_slot_iq_count >= 11, "expected >= 11 dual-slot IQ definitions, got {dual_slot_iq_count}");
        assert!(single_slot_iq_count >= 5, "expected >= 5 single-slot IQ definitions, got {single_slot_iq_count}");
        assert!(af_canvas_bodies >= 16, "expected >= 16 definitions to resolve 2D AF frame pairs, got {af_canvas_bodies}");
    }

    #[test]
    fn idle_views_reach_frame_quiescence_and_retain_layout_caches() {
        use std::time::{Duration, Instant};

        fn run_until_quiescent(w: &mut Window, app: &mut App, size: egui::Vec2, sim_time: &mut f64, max_passes: usize) -> (usize, egui::FullOutput) {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for pass in 1..=max_passes {
                *sim_time += 1.0 / 30.0;
                let input = egui::RawInput {
                    screen_rect: Some(rect),
                    time: Some(*sim_time),
                    predicted_dt: 1.0 / 30.0,
                    ..Default::default()
                };
                let out = w.ctx.run_ui(input, |__root_ui| {
                    app.run_root_ui(__root_ui);
                });
                let is_quiescent = out.viewport_output.values().all(|v| v.repaint_delay == Duration::MAX);
                if is_quiescent {
                    return (pass, out);
                }
            }
            *sim_time += 1.0 / 30.0;
            let final_out = w.ctx.run_ui(egui::RawInput {
                screen_rect: Some(rect),
                time: Some(*sim_time),
                predicted_dt: 1.0 / 30.0,
                ..Default::default()
            }, |__root_ui| {
                app.run_root_ui(__root_ui);
            });
            let causes = w.ctx.repaint_causes();
            let delays: Vec<_> = final_out.viewport_output.iter().map(|(id, v)| (*id, v.repaint_delay)).collect();
            panic!("view did not reach Duration::MAX quiescence within {max_passes} passes: {delays:?}; causes={causes:?}");
        }

        let (mut app, dir, user) = sample_app("mv_idle_quiescence", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();
        app.toast = None;

        let mut w = Window::new();
        w.ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let size = egui::vec2(1280.0, 900.0);
        let mut sim_time = 100.0_f64;

        let _ = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);

        // 1. Standard Edit pages reach frame quiescence quickly with zero spinning timers.
        app.mode = Mode::Edit;
        app.view = View::Main;
        let _ = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);

        app.view = View::All;
        let _ = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);

        app.view = View::Memories;
        let _ = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);

        app.select(Some(View::Tab("Shooting".into())), Some("Drive Mode".into()), None);
        app.fold_all(false);
        let _ = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);

        app.select(Some(View::Tab("Focus".into())), Some("Focus Area".into()), None);
        let _ = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);

        let wb_s = app.schema.settings.iter()
            .find(|s| s.row.as_slice() == ["White Balance"] && s.under_option.is_none())
            .expect("White Balance setting")
            .clone();
        app.select(Some(View::Tab("Exposure/Color".into())), Some("White Balance".into()), Some((&wb_s.name, &wb_s.key)));
        let _ = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);

        // Verify cache pointer retention across consecutive idle frames on Edit tab.
        let listed_before = app.caches.menus_cache.borrow().listed.last().map(|(_, r)| std::rc::Rc::clone(r)).expect("listed cache");
        let tabs_before = app.caches.menus_cache.borrow().tab_groups.last().map(|(_, r)| std::rc::Rc::clone(r)).expect("tab_groups cache");
        let doc_changes_before = app.doc.as_ref().unwrap().changes_rc();
        let edit_lines_before = app.doc_edit_lines(app.doc.as_ref().unwrap());
        let (passes_after_idle, _) = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 2);
        assert_eq!(passes_after_idle, 1, "already-settled view must remain quiescent in 1 frame");
        let listed_after = app.caches.menus_cache.borrow().listed.last().map(|(_, r)| std::rc::Rc::clone(r)).unwrap();
        let tabs_after = app.caches.menus_cache.borrow().tab_groups.last().map(|(_, r)| std::rc::Rc::clone(r)).unwrap();
        let doc_changes_after = app.doc.as_ref().unwrap().changes_rc();
        let edit_lines_after = app.doc_edit_lines(app.doc.as_ref().unwrap());
        assert!(std::rc::Rc::ptr_eq(&listed_before, &listed_after), "listed cache must stay Rc-identical across idle frames");
        assert!(std::rc::Rc::ptr_eq(&tabs_before, &tabs_after), "tab_groups cache must stay Rc-identical across idle frames");
        assert!(std::rc::Rc::ptr_eq(&doc_changes_before, &doc_changes_after), "Doc::changes cache must stay Rc-identical");
        assert!(std::rc::Rc::ptr_eq(&edit_lines_before, &edit_lines_after), "doc_edit_lines cache must stay Rc-identical");

        // 2. Compare (2-column Live vs M1 and mode-pinned Modes) reaches quiescence and retains rows_cache.
        let b = app.doc.as_ref().unwrap().original.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        app.mode = Mode::Compare;
        app.cols = vec![Col::a(0), Col::a(1)];
        let _ = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);
        let std_rows_before = app.compare_rows(app.compare_menu().as_deref(), &app.compare_key(), &app.search);
        let (cmp_idle_passes, _) = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 2);
        assert_eq!(cmp_idle_passes, 1, "settled Compare view must remain quiescent in 1 frame");
        let std_rows_after = app.compare_rows(app.compare_menu().as_deref(), &app.compare_key(), &app.search);
        assert!(std::rc::Rc::ptr_eq(&std_rows_before, &std_rows_after), "standard Compare rows_cache must be retained");

        let menu_count = app.menus().len();
        if menu_count >= 2 {
            app.cols = (0..menu_count).map(|mi| Col::with_mode(Src::A, 0, Some(mi))).collect();
            let _ = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);
            let mode_rows_before = app.compare_rows(None, &app.compare_key(), &app.search);
            let (mode_idle_passes, _) = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 2);
            assert_eq!(mode_idle_passes, 1, "settled mode-pinned Compare view must remain quiescent in 1 frame");
            let mode_rows_after = app.compare_rows(None, &app.compare_key(), &app.search);
            assert!(std::rc::Rc::ptr_eq(&mode_rows_before, &mode_rows_after), "mode-pinned Compare rows must be retained in rows_cache");
        }

        // 3. Dirty recovery journal schedules bounded wakeups (~2s) rather than 0ms spinning, and returns to MAX once flushed.
        app.mode = Mode::Edit;
        app.select(Some(View::Tab("Exposure/Color".into())), Some("White Balance".into()), Some((&wb_s.name, &wb_s.key)));
        let _ = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);
        let wb_cur = app.doc.as_ref().unwrap().value(0, wb_s.slot());
        let wb_alt = wb_s.values.iter().map(|(v, _)| *v).find(|v| Some(*v) != wb_cur && wb_s.offerable(*v)).expect("alt WB option");
        assert!(app.apply(vec![Action::Set(0, wb_s.slot(), wb_alt)]).is_none());
        app.toast = None;
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut dirty_delay = Duration::ZERO;
        for _ in 0..4 {
            sim_time += 1.0 / 30.0;
            let dirty_out = w.ctx.run_ui(egui::RawInput {
                screen_rect: Some(rect),
                time: Some(sim_time),
                predicted_dt: 1.0 / 30.0,
                ..Default::default()
            }, |__root_ui| {
                app.run_root_ui(__root_ui);
            });
            dirty_delay = dirty_out.viewport_output.get(&egui::ViewportId::ROOT).unwrap().repaint_delay;
            if !dirty_delay.is_zero() {
                break;
            }
        }
        assert!(
            dirty_delay >= Duration::from_millis(500) && dirty_delay <= recovery::WAIT + Duration::from_millis(50),
            "dirty journal timer must wait calmly (~2s), not spin at 0ms (got {dirty_delay:?})"
        );
        let _ = app.journal_at(Instant::now() + recovery::WAIT);
        let (flushed_passes, _) = run_until_quiescent(&mut w, &mut app, size, &mut sim_time, 30);
        assert!(flushed_passes <= 5, "flushing journal must restore quiescence quickly (got {flushed_passes} passes)");

        // 4. Busy spinner widget throttles repaints cleanly (~80ms) instead of 0ms 144Hz spin-loop.
        let spin_ctx = egui::Context::default();
        let mut spin_delay = Duration::ZERO;
        let mut spin_t = 10.0_f64;
        for _ in 0..4 {
            spin_t += 0.02;
            let spin_out = spin_ctx.run_ui(egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 80.0))),
                time: Some(spin_t),
                predicted_dt: 0.02,
                ..Default::default()
            }, |root_ui| { egui::CentralPanel::default().show(root_ui, |ui| {
                    let _ = crate::window::widgets::busy_spinner(ui);
                });
            });
            spin_delay = spin_out.viewport_output.get(&egui::ViewportId::ROOT).unwrap().repaint_delay;
        }
        assert!(
            spin_delay >= Duration::from_millis(50) && spin_delay <= Duration::from_millis(200),
            "busy_spinner must throttle repaints between 50ms and 200ms (got {spin_delay:?})"
        );

        done(&dir, &user);
    }

    #[test]
    fn interval_shoot_func_rows_and_controls_do_not_overlap() {
        let (mut app, dir, user) = sample_app("mv_interval_no_overlap", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();
        app.set_menu("Still");

        // Turn Interval Shooting On so all rows and interactive SpinButtons render live.
        if let Some(master) = app.schema.settings.iter().find(|s| {
            s.row.first().is_some_and(|r| r == "Interval Shoot Func.")
                && s.name.contains("Interval Shooting")
                && s.values.iter().any(|(_, l)| l == "On")
        }).cloned() {
            let on_v = master.values.iter().find(|(_, l)| l == "On").unwrap().0;
            let _ = app.apply(vec![Action::Set(0, master.slot(), on_v)]);
        }

        let (iv_t, iv_g, iv_fids) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                let fids: Vec<Vec<String>> = lines.iter().filter_map(|l| {
                    let Line::Heading { label, path, at, .. } = l else { return None };
                    (label == "Interval Shoot Func.").then(|| menu_rows::fold_id(path, at))
                }).collect();
                (!fids.is_empty()).then(|| (t.clone(), g, fids))
            })
        }).expect("Interval Shoot Func. heading");
        app.select(Some(View::Tab(iv_t.clone())), Some(iv_g.clone()), None);
        app.fold_all(true);
        for fid in &iv_fids {
            app.folded.remove(&App::fold_key(&iv_t, &iv_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(iv_fids[0].clone());

        let mut w = Window::new();
        let out = settle_check_clashes(&mut w, &mut app, egui::vec2(1280.0, 900.0), "Interval Shoot Func.");
        let ClippedShapes { txts, .. } = walk_clipped_shapes(&out.shapes);

        let find_txt = |prefix: &str| -> egui::Rect {
            txts.iter()
                .find(|t| t.text == prefix || t.text.starts_with(prefix))
                .unwrap_or_else(|| panic!("missing text starting with {prefix:?}"))
                .vis
        };
        let r_start = find_txt("Shooting Start Time");
        let r_iv = find_txt("Shooting Interval");
        let r_shots = find_txt("Number of Shots");
        let r_footer = find_txt("Shooting Time:");

        assert!(r_start.bottom() <= r_iv.top() + 0.5, "Start Time {r_start:?} overlaps Interval {r_iv:?}");
        assert!(r_iv.bottom() <= r_shots.top() + 0.5, "Interval {r_iv:?} overlaps Number of Shots {r_shots:?}");
        assert!(r_shots.bottom() <= r_footer.top() + 0.5, "Number of Shots {r_shots:?} overlaps Footer {r_footer:?}");

        let spins: Vec<egui::Rect> = out.platform_output.accesskit_update.as_ref()
            .map(|u| {
                u.nodes.iter()
                    .filter(|(_, n)| n.role() == Role::SpinButton)
                    .filter_map(|(_, n)| n.bounds())
                    .map(|b| egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)))
                    .filter(|r| r.top() >= r_start.top() - 12.0 && r.bottom() <= r_footer.top() + 4.0)
                    .collect()
            })
            .unwrap_or_default();
        assert!(spins.len() >= 3, "expected at least 3 SpinButtons inside Interval Shoot Func., got {spins:?}");

        for s in &spins {
            assert!(s.is_positive() && s.left().is_finite() && s.bottom() <= r_footer.top() + 0.5, "SpinButton {s:?} must sit above footer {r_footer:?}");
            for lbl in [r_start, r_iv, r_shots, r_footer] {
                assert!(!s.shrink(0.5).intersects(lbl.shrink(0.5)), "SpinButton {s:?} overlaps label {lbl:?}");
            }
        }
        for i in 0..spins.len() {
            for j in (i + 1)..spins.len() {
                assert!(!spins[i].shrink(0.5).intersects(spins[j].shrink(0.5)), "SpinButtons overlap: {:?} vs {:?}", spins[i], spins[j]);
            }
        }
        // Controls on each row must sit strictly to the right of its label and stay vertically aligned with it.
        for (row_name, lbl_r) in [("Shooting Start Time", r_start), ("Shooting Interval", r_iv), ("Number of Shots", r_shots)] {
            let row_spins: Vec<egui::Rect> = spins.iter().copied().filter(|s| (s.center().y - lbl_r.center().y).abs() <= 8.0).collect();
            assert!(!row_spins.is_empty(), "{row_name}: expected SpinButton on row ({lbl_r:?}) among {spins:?}");
            for rs in row_spins {
                assert!(rs.left() >= lbl_r.right() - 0.5, "{row_name}: SpinButton {rs:?} overlaps label {lbl_r:?}");
            }
        }

        done(&dir, &user);
    }

    #[test]
    fn interval_shoot_func_respects_camera_grey_not_master_toggle() {
        fn find_text_colors(shapes: &[egui::epaint::ClippedShape], out: &mut Vec<(egui::Rect, String, egui::Color32)>) {
            for cs in shapes {
                match &cs.shape {
                    egui::Shape::Text(t) => {
                        let txt = t.galley.text();
                        if !txt.trim().is_empty() {
                            let c = t.override_text_color.or_else(|| {
                                t.galley.job.sections.first()
                                    .map(|s| s.format.color)
                                    .filter(|c| *c != egui::Color32::PLACEHOLDER)
                            }).unwrap_or(t.fallback_color);
                            out.push((t.visual_bounding_rect().intersect(cs.clip_rect), txt.to_string(), c));
                        }
                    }
                    egui::Shape::Vec(vs) => {
                        for s in vs {
                            find_text_colors(
                                &[egui::epaint::ClippedShape::new(cs.clip_rect, s.clone())],
                                out,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }

        fn open_interval_panel(w: &mut Window, app: &mut App) -> (egui::FullOutput, Vec<(egui::Rect, String, egui::Color32)>, egui::Color32) {
            app.set_menu("Still");
            let (iv_t, iv_g, iv_fids) = app.schema.tabs.iter().find_map(|t| {
                app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                    let lines = app.view_lines(t, &g, &rows);
                    let fids: Vec<Vec<String>> = lines.iter().filter_map(|l| {
                        let Line::Heading { label, path, at, .. } = l else { return None };
                        (label == "Interval Shoot Func.").then(|| menu_rows::fold_id(path, at))
                    }).collect();
                    (!fids.is_empty()).then(|| (t.clone(), g, fids))
                })
            }).expect("Interval Shoot Func. heading");
            app.select(Some(View::Tab(iv_t.clone())), Some(iv_g.clone()), None);
            app.fold_all(true);
            for fid in &iv_fids {
                app.folded.remove(&App::fold_key(&iv_t, &iv_g, fid));
            }
            app.item = None;
            app.item_key = None;
            app.item_head = Some(iv_fids[0].clone());
            let out = settle_check_clashes(w, app, egui::vec2(1280.0, 900.0), "Interval Shoot Func. grey");
            let mut colors = Vec::new();
            find_text_colors(&out.shapes, &mut colors);
            let weak_c = tone::weak(&w.ctx.global_style().visuals);
            (out, colors, weak_c)
        }

        fn combo_states_in_band(out: &egui::FullOutput, top_y: f32, bot_y: f32) -> Vec<(egui::Rect, bool)> {
            out.platform_output.accesskit_update.as_ref()
                .map(|u| {
                    u.nodes.iter()
                        .filter(|(_, n)| n.role() == Role::ComboBox)
                        .filter_map(|(_, n)| {
                            let b = n.bounds()?;
                            let r = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
                            (r.top() >= top_y - 12.0 && r.bottom() <= bot_y + 12.0).then_some((r, n.is_disabled()))
                        })
                        .collect()
                })
                .unwrap_or_default()
        }

        // 1. ILCE-1M2 (fw 4.00) with Interval Shooting = OFF: sibling labels and ComboBoxes stay active & enabled.
        let (mut app, dir, user) = sample_app("mv_interval_grey_fix", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();
        assert_eq!(app.schema.model, "ILCE-1M2");
        let iv_master = app.schema.settings.iter().find(|s| {
            s.row.as_slice() == ["Interval Shoot Func.", "Interval Shooting"]
        }).cloned().expect("ILCE-1M2 Interval Shooting");
        let off_v = iv_master.values.iter().find(|(_, l)| l.eq_ignore_ascii_case("OFF")).unwrap().0;
        let _ = app.apply(vec![Action::Set(0, iv_master.slot(), off_v)]);

        let mut w = Window::new();
        let (out1, colors1, weak1) = open_interval_panel(&mut w, &mut app);
        let find_lbl = |colors: &[(egui::Rect, String, egui::Color32)], name: &str| -> (egui::Rect, egui::Color32) {
            colors.iter()
                .find(|(_, t, _)| t == name)
                .map(|(r, _, c)| (*r, *c))
                .unwrap_or_else(|| panic!("missing label {name:?} in {:?}", colors.iter().map(|(_, t, _)| t).collect::<Vec<_>>()))
        };
        let (r_ae1, c_ae1) = find_lbl(&colors1, "AE Tracking Sensitivity");
        let (r_sh1, c_sh1) = find_lbl(&colors1, "Shutter Type in Interval");
        let (r_st1, c_st1) = find_lbl(&colors1, "Shooting Start Time");
        assert_ne!(c_ae1, weak1, "ILCE-1M2 AE Tracking Sensitivity must not render weak when Interval Shooting is OFF");
        assert_ne!(c_sh1, weak1, "ILCE-1M2 Shutter Type in Interval must not render weak when Interval Shooting is OFF");
        assert_ne!(c_st1, weak1, "ILCE-1M2 Shooting Start Time must not render weak when Interval Shooting is OFF");

        let combos1 = combo_states_in_band(&out1, r_st1.top(), r_ae1.bottom().max(r_sh1.bottom()) + 40.0);
        assert!(combos1.len() >= 3, "expected Interval Shoot Func. ComboBoxes, got {combos1:?}");
        for (cr, disabled) in &combos1 {
            assert!(!disabled, "ILCE-1M2 Interval Shoot Func. ComboBox at {cr:?} must not be disabled when Interval Shooting is OFF");
        }

        // 2. ILCE-7M5 (fw 2.00) with Interval Shooting = Off and Shoot Mode / Stills blocking Shoot Interval Priority:
        //    Shoot Interval Priority renders dimmed (still editable), while AE Tracking Sensitivity & Shutter Type stay active.
        app.open_sample_by_camera_now("ILCE-7M5", "2.00");
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();
        let iv_master2 = app.schema.settings.iter().find(|s| {
            s.row.as_slice() == ["Interval Shoot Func.", "Interval Shooting"]
        }).cloned().expect("ILCE-7M5 Interval Shooting");
        let off_v2 = iv_master2.values.iter().find(|(_, l)| l.eq_ignore_ascii_case("Off")).unwrap().0;
        let sm = app.schema.settings.iter().find(|s| s.id == 7227).cloned().expect("Shoot Mode / Stills");
        let _ = app.apply(vec![
            Action::Set(0, iv_master2.slot(), off_v2),
            Action::Set(0, sm.slot(), 0), // Stills: Intelligent Auto blocks Shoot Interval Priority
        ]);
        let (out2, colors2, weak2) = open_interval_panel(&mut w, &mut app);
        let (r_ae2, c_ae2) = find_lbl(&colors2, "AE Tracking Sensitivity");
        let (r_sh2, c_sh2) = find_lbl(&colors2, "Shutter Type in Interval");
        let (r_pr2, c_pr2) = find_lbl(&colors2, "Shoot Interval Priority");
        assert_ne!(c_ae2, weak2, "ILCE-7M5 AE Tracking Sensitivity must stay active");
        assert_ne!(c_sh2, weak2, "ILCE-7M5 Shutter Type in Interval must stay active");
        assert_eq!(c_pr2, weak2, "ILCE-7M5 Shoot Interval Priority must dim under its camera inactive_when rule");

        let combos2 = combo_states_in_band(&out2, r_ae2.top() - 80.0, r_pr2.bottom().max(r_sh2.bottom()) + 20.0);
        assert!(combos2.len() >= 3, "expected ILCE-7M5 Interval Shoot Func. ComboBoxes, got {combos2:?}");
        for (cr, disabled) in &combos2 {
            assert!(!disabled, "ILCE-7M5 Interval Shoot Func. ComboBox at {cr:?} must stay editable even when camera-greyed");
        }

        done(&dir, &user);
    }

    #[test]
    fn iso_auto_minimum_clamps_factory_sentinel_to_camera_floor() {
        let (mut app, dir, user) = sample_app("mv_iso_auto_min_floor", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();
        app.set_menu("Still");

        let iso_min = app.schema.settings.iter()
            .find(|s| s.key == "global:0x0dfa")
            .cloned()
            .expect("ISO AUTO Minimum");
        // Sample .DAT stores untouched factory sentinel 3 (ISO 64).
        assert_eq!(app.doc.as_ref().unwrap().value(0, iso_min.slot()), Some(3));
        assert_eq!(app.row_value(&iso_min), "ISO 100");
        assert_eq!(App::describe(&iso_min, Some(3)), "ISO 100");
        assert_eq!(App::describe(&iso_min, Some(5)), "ISO 100");

        // Open ISO AUTO Minimum directly in Flat list mode so its own Detail stepper floor is checked.
        app.set_flat_list(true);
        app.select(Some(View::Tab("Exposure/Color".into())), Some("Exposure".into()), Some((&iso_min.name, &iso_min.key)));
        app.focus = Focus::Detail;
        let mut w = Window::new();
        let out = settle_check_clashes(&mut w, &mut app, egui::vec2(1280.0, 900.0), "ISO AUTO Minimum floor");
        let ClippedShapes { txts, .. } = walk_clipped_shapes(&out.shapes);
        assert!(txts.iter().any(|t| t.text == "ISO 100"), "expected ISO 100 rendered: {:?}", txts.iter().map(|t| &t.text).collect::<Vec<_>>());
        assert!(!txts.iter().any(|t| t.text == "ISO 64"), "factory sentinel ISO 64 must not be displayed: {:?}", txts.iter().map(|t| &t.text).collect::<Vec<_>>());

        let prev_disabled = out.platform_output.accesskit_update.as_ref()
            .and_then(|u| {
                u.nodes.iter().find_map(|(_, n)| {
                    (n.role() == Role::Button && n.label() == Some("ISO AUTO Minimum: previous value"))
                        .then(|| n.is_disabled())
                })
            });
        assert_eq!(prev_disabled, Some(true), "previous-value stepper button must be disabled at ISO 100 floor");

        // Raw .DAT byte stays untouched until the user edits the setting.
        assert_eq!(app.doc.as_ref().unwrap().value(0, iso_min.slot()), Some(3));

        // Also check "As on the camera" ISO with AUTO sub-choice in the right pane (no separate middle-pane ISO AUTO Minimum row).
        app.set_flat_list(false);
        let iso = app.schema.settings.iter()
            .find(|s| s.key == "global:0x0334")
            .cloned()
            .expect("ISO");
        let auto_v = iso.values.iter().find(|(_, l)| l == "AUTO").unwrap().0;
        let _ = app.apply(vec![Action::Set(0, iso.slot(), auto_v)]);
        app.open_in_menu(&iso_min);
        let out2 = settle_check_clashes(&mut w, &mut app, egui::vec2(1280.0, 900.0), "ISO AUTO sub-choice floor");
        let ClippedShapes { txts: txts2, .. } = walk_clipped_shapes(&out2.shapes);
        assert!(txts2.iter().any(|t| t.text.contains("For AUTO: ISO AUTO Minimum")), "expected For AUTO: ISO AUTO Minimum in right pane: {:?}", txts2.iter().map(|t| &t.text).collect::<Vec<_>>());
        assert!(!txts2.iter().any(|t| t.text == "ISO AUTO Minimum"), "ISO AUTO Minimum must not render as a separate middle-pane row");
        assert_eq!(app.doc.as_ref().unwrap().value(0, iso_min.slot()), Some(3));

        done(&dir, &user);
    }

    #[test]
    fn focus_area_and_af_area_registration_align_across_split_grids_and_orientation_tables() {
        let (mut app, dir, user) = sample_app("mv_focus_orientation_align", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();
        app.set_menu("Still");

        // Ensure Switch V/H AF Area and AF Area Registration are active so both split grids and orientation tables render.
        if let Some(sw) = app.schema.settings.iter().find(|s| crate::menu_rows::norm(&s.name) == "switchvhafarea" && kept_in(s, 0)).cloned() {
            if let Some(&(alt_v, _)) = sw.values.iter().find(|(v, l)| sw.offerable(*v) && !l.trim().eq_ignore_ascii_case("off")) {
                let _ = app.apply(vec![Action::Set(0, sw.slot(), alt_v)]);
            }
        }
        let (_, _, focus_rows) = app.tab_groups("Focus").into_iter().find(|(g, _, _)| g == "Focus Area").expect("Focus Area group");
        let lines = app.view_lines("Focus", "Focus Area", &focus_rows);
        let fa_idx = lines.iter().find_map(|l| match l {
            Line::Screen { index, .. } => Some(*index),
            Line::Row { index, .. } if focus_rows[*index][0].row.first().map(String::as_str) == Some("Focus Area") => Some(*index),
            _ => None,
        }).expect("Focus Area row");
        let af_reg_idx = focus_rows.iter().position(|r| r[0].row.as_slice() == ["AF Area Registration"]).expect("AF Area Registration row");
        let fa_s = focus_rows[fa_idx][0].clone();
        let af_reg_s = focus_rows[af_reg_idx][0].clone();
        if let Some(&(on_v, _)) = af_reg_s.values.iter().find(|(_, l)| l == "On") {
            let _ = app.apply(vec![Action::Set(0, af_reg_s.slot(), on_v)]);
        }

        let mut w = Window::new();
        w.ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let tall_size = egui::vec2(2200.0, 2400.0);

        let settle_split = |w: &mut Window, app: &mut App, s: &Setting, label_prefix: &str, val_str: &str| -> egui::Rect {
            app.select(Some(View::Tab("Focus".into())), Some("Focus Area".into()), Some((&s.name, &s.key)));
            app.focus = Focus::Items;
            app.fold_all(false);
            let out = settle_check_clashes(w, app, tall_size, label_prefix);
            let sel_bg = w.ctx.global_style().visuals.selection.bg_fill;
            let ClippedShapes { txts, rects, .. } = walk_clipped_shapes(&out.shapes);
            let r1 = rects.iter().filter(|(_, r, f)| {
                *f == sel_bg && txts.iter().any(|t| t.text.starts_with(label_prefix) && r.contains(t.vis.center()))
            }).map(|(_, r, _)| *r).next().unwrap_or_else(|| panic!("missing Col-1 selection rect for {label_prefix}"));
            let edited_val = format!("{EDIT_MARK} {val_str}");
            let mut r2_cands: Vec<egui::Rect> = rects.iter().filter(|(_, r, f)| {
                *f == sel_bg && r.left() > r1.right() && txts.iter().any(|t| (t.text == val_str || t.text == edited_val) && r.contains(t.vis.center()))
            }).map(|(_, r, _)| *r).collect();
            r2_cands.sort_by(|a, b| a.left().total_cmp(&b.left()));
            let r2 = r2_cands.first().copied().unwrap_or_else(|| panic!("missing Col-2 selection rect for {label_prefix} ({val_str})"));
            assert!((r1.center().y - r2.center().y).abs() <= 2.5, "{label_prefix}: center.y mismatch {r1:?} vs {r2:?}");
            assert!(r2.left() >= r1.right() - 0.5, "{label_prefix}: Col 1/Col 2 horizontal overlap {r1:?} vs {r2:?}");
            r2
        };

        let fa_val = app.row_value(&fa_s);
        let fa_r2 = settle_split(&mut w, &mut app, &fa_s, "Focus Area", &fa_val);
        let reg_val = app.row_value(&af_reg_s);
        let reg_r2 = settle_split(&mut w, &mut app, &af_reg_s, "AF Area Registration", &reg_val);
        assert!(
            (fa_r2.left() - reg_r2.left()).abs() <= 1.5,
            "cross-grid Col-2 X alignment mismatch: Focus Area={fa_r2:?}, AF Area Reg={reg_r2:?}"
        );

        // Verify 3-column orientation matrix ComboBox alignment under Horizontal / Vertical (Grip Up) / Vertical (Grip Down).
        app.select(Some(View::Tab("Focus".into())), Some("Focus Area".into()), Some((&af_reg_s.name, &af_reg_s.key)));
        app.fold_all(false);
        let out = settle_check_clashes(&mut w, &mut app, tall_size, "Focus Area orientation tables");
        let ClippedShapes { txts, .. } = walk_clipped_shapes(&out.shapes);
        let hdr_h: Vec<egui::Rect> = txts.iter().filter(|t| t.text == "Horizontal").map(|t| t.vis).collect();
        let hdr_u: Vec<egui::Rect> = txts.iter().filter(|t| t.text == "Vertical (Grip Up)").map(|t| t.vis).collect();
        let hdr_d: Vec<egui::Rect> = txts.iter().filter(|t| t.text == "Vertical (Grip Down)").map(|t| t.vis).collect();
        let mut triples: Vec<(egui::Rect, egui::Rect, egui::Rect)> = Vec::new();
        for &h in &hdr_h {
            if let (Some(&u), Some(&d)) = (
                hdr_u.iter().find(|u| (u.center().y - h.center().y).abs() <= 1.5 && u.left() > h.right()),
                hdr_d.iter().find(|d| (d.center().y - h.center().y).abs() <= 1.5 && d.left() > h.right()),
            ) {
                if u.right() < d.left() {
                    triples.push((h, u, d));
                }
            }
        }
        assert!(!triples.is_empty(), "expected at least one complete 3-column orientation header: h={hdr_h:?} u={hdr_u:?} d={hdr_d:?}");

        triples.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
        let combos: Vec<egui::Rect> = out.platform_output.accesskit_update.as_ref()
            .map(|u| {
                u.nodes.iter()
                    .filter(|(_, n)| n.role() == Role::ComboBox)
                    .filter_map(|(_, n)| n.bounds())
                    .map(|b| egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)))
                    .collect()
            })
            .unwrap_or_default();
        let mut checked_rows = 0usize;
        for (ti, (h, u, d)) in triples.iter().enumerate() {
            let max_y = triples.iter()
                .filter(|(nh, ..)| (nh.left() - h.left()).abs() <= 200.0 && nh.top() > h.bottom())
                .map(|(nh, ..)| nh.top())
                .fold(f32::INFINITY, f32::min);
            let _ = ti;
            let table_combos: Vec<egui::Rect> = combos.iter().copied()
                .filter(|r| r.top() > h.bottom() && r.bottom() <= max_y && r.left() >= h.left() - 24.0 && r.right() <= d.right() + 180.0)
                .collect();
            let mut by_row: Vec<Vec<egui::Rect>> = Vec::new();
            for c in table_combos {
                if let Some(row) = by_row.iter_mut().find(|r| (r[0].center().y - c.center().y).abs() <= 4.0) {
                    row.push(c);
                } else {
                    by_row.push(vec![c]);
                }
            }
            for mut row in by_row.into_iter().filter(|r| r.len() == 3) {
                row.sort_by(|a, b| a.left().total_cmp(&b.left()));
                let cy = row[0].center().y;
                for (ci, r) in row.iter().enumerate() {
                    assert!((r.center().y - cy).abs() <= 1.0, "orientation row ComboBoxes misaligned vertically: {row:?}");
                    if ci > 0 {
                        assert!(row[ci - 1].right() <= r.left() + 0.5, "orientation ComboBoxes overlap horizontally: {row:?}");
                    }
                }
                assert!((row[0].left() - h.left()).abs() <= 24.0, "col 0 ComboBox {:?} drifted from Horizontal header {h:?}", row[0]);
                assert!((row[1].left() - u.left()).abs() <= 24.0, "col 1 ComboBox {:?} drifted from Grip Up header {u:?}", row[1]);
                assert!((row[2].left() - d.left()).abs() <= 24.0, "col 2 ComboBox {:?} drifted from Grip Down header {d:?}", row[2]);
                checked_rows += 1;
            }
        }
        assert!(checked_rows >= 1, "expected >= 1 aligned 3-column ComboBox orientation row in Focus Area");

        done(&dir, &user);
    }

    #[test]
    fn white_balance_fine_tune_grid_container_and_panel_bounds_stay_stable_across_coordinates() {
        fn mesh_and_card_bounds(shapes: &[egui::epaint::ClippedShape]) -> (egui::Rect, egui::Rect) {
            fn walk_meshes(s: &egui::Shape, clip: egui::Rect, meshes: &mut Vec<egui::Rect>, rects: &mut Vec<egui::Rect>) {
                match s {
                    egui::Shape::Mesh(m) => {
                        let mut b = egui::Rect::NOTHING;
                        for v in &m.vertices {
                            b.extend_with(v.pos);
                        }
                        let b = b.intersect(clip);
                        if (b.width() - 180.0).abs() <= 1.0 && (b.height() - 180.0).abs() <= 1.0 {
                            meshes.push(b);
                        }
                    }
                    egui::Shape::Rect(r) => {
                        let vis = r.rect.intersect(clip);
                        if vis.height() >= 200.0 && vis.width() >= 200.0 {
                            rects.push(vis);
                        }
                    }
                    egui::Shape::Vec(v) => {
                        for child in v {
                            walk_meshes(child, clip, meshes, rects);
                        }
                    }
                    _ => {}
                }
            }
            let (mut meshes, mut rects) = (Vec::new(), Vec::new());
            for cs in shapes {
                walk_meshes(&cs.shape, cs.clip_rect, &mut meshes, &mut rects);
            }
            let mesh_rect = *meshes.first().expect("expected 180x180 WB Fine-Tune Grid mesh");
            let card_rect = rects.into_iter()
                .filter(|r| r.contains(mesh_rect.center()) && r.width() >= mesh_rect.width() && r.height() > mesh_rect.height() + 20.0)
                .min_by(|a, b| a.area().total_cmp(&b.area()))
                .expect("expected enclosing WB Fine-Tune Grid card Frame");
            (mesh_rect, card_rect)
        }

        let (mut app, dir, user) = sample_app("mv_wb_grid_stability", None);
        app.recovered.clear();
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();

        let wb = app.schema.settings.iter()
            .find(|s| s.row.as_slice() == ["White Balance"] && s.under_option.is_none() && s.values.iter().any(|(_, l)| l == "Custom 1"))
            .expect("White Balance")
            .clone();
        app.select(Some(View::Tab("Exposure/Color".into())), Some("White Balance".into()), Some((&wb.name, &wb.key)));

        let mut w = Window::new();
        w.ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let size = egui::vec2(1280.0, 1600.0);

        for (target, opt_name) in [(0usize, "Auto"), (1usize, "Custom 1")] {
            app.target = target;
            app.select(Some(View::Tab("Exposure/Color".into())), Some("White Balance".into()), Some((&wb.name, &wb.key)));
            let opt_val = wb.values.iter().find(|(_, l)| l == opt_name).unwrap().0;
            let _ = app.apply(vec![Action::Set(target, wb.slot(), opt_val)]);
            app.undo.clear();
            let beside = app.beside(&wb);
            let ab_sub = beside.iter().find_map(|(s, o)| {
                (o == opt_name && crate::pages::detail::grid_2d_axis(s) == Some("x")).then(|| s.clone())
            });
            let gm_sub = beside.iter().find_map(|(s, o)| {
                (o == opt_name && crate::pages::detail::grid_2d_axis(s) == Some("y")).then(|| s.clone())
            }).expect("WB G-M sub setting");

            let ab_range = ab_sub.as_ref().and_then(|s| app.edit_range_in(target, s).or(s.range));
            let gm_range = app.edit_range_in(target, &gm_sub).or(gm_sub.range).expect("GM range");
            let mid = |(lo, hi): (i64, i64)| (lo + hi) / 2;
            let probes = [
                (ab_range.map(mid), mid(gm_range)),
                (ab_range.map(|(_, hi)| hi), gm_range.1),
                (ab_range.map(|(lo, _)| lo + ab_sub.as_ref().and_then(|s| s.step).unwrap_or(1)), gm_range.0 + gm_sub.step.unwrap_or(1)),
            ];

            let mut base_panel: Option<egui::Rect> = None;
            let mut base_mesh: Option<egui::Rect> = None;
            let mut base_card: Option<egui::Rect> = None;

            for (ab_v, gm_v) in probes {
                let mut acts = vec![Action::Set(target, gm_sub.slot(), gm_v)];
                if let (Some(ab), Some(v)) = (&ab_sub, ab_v) {
                    acts.push(Action::Set(target, ab.slot(), v));
                }
                let _ = app.apply(acts);
                let out = settle_check_clashes(&mut w, &mut app, size, &format!("WB {opt_name} ({ab_v:?}, {gm_v})"));
                let panel_rect = w.ctx
                    .data_mut(|d| d.get_persisted::<egui::containers::panel::PanelState>(d.get_temp::<egui::Id>(egui::Id::unique("camset_detail_panel_id")).expect("detail_panel_id")))
                    .expect("Detail PanelState")
                    .outer_rect;
                let (mesh_rect, card_rect) = mesh_and_card_bounds(&out.shapes);

                if let (Some(bp), Some(bm), Some(bc)) = (base_panel, base_mesh, base_card) {
                    assert!((panel_rect.width() - bp.width()).abs() <= 0.1, "{opt_name}: Detail panel width shifted: {panel_rect:?} vs {bp:?}");
                    assert!((mesh_rect.min - bm.min).length() <= 0.1 && (mesh_rect.size() - bm.size()).length() <= 0.1, "{opt_name}: WB pad mesh shifted: {mesh_rect:?} vs {bm:?}");
                    assert!((card_rect.width() - bc.width()).abs() <= 0.1 && (card_rect.height() - bc.height()).abs() <= 0.1, "{opt_name}: WB card container resized: {card_rect:?} vs {bc:?}");
                } else {
                    base_panel = Some(panel_rect);
                    base_mesh = Some(mesh_rect);
                    base_card = Some(card_rect);
                }

                // Coordinate readout and "Pos. Reset" button must never collide.
                let ClippedShapes { txts, .. } = walk_clipped_shapes(&out.shapes);
                let title_prefix = format!("For {opt_name}: White Balance");
                let title_y = txts.iter()
                    .find(|t| card_rect.contains(t.vis.center()) && t.text.starts_with(&title_prefix))
                    .expect("WB card title")
                    .vis.bottom();
                let reset_r = txts.iter()
                    .find(|t| t.text == "Pos. Reset" && card_rect.contains(t.vis.center()))
                    .expect("Pos. Reset button text")
                    .vis;
                let coord_r = txts.iter()
                    .find(|t| {
                        card_rect.contains(t.vis.center())
                            && t.vis.top() >= title_y - 2.0
                            && t.vis.bottom() <= mesh_rect.top()
                            && t.text != "Pos. Reset"
                            && t.text != "G"
                            && (t.vis.center().y - reset_r.center().y).abs() <= 8.0
                    })
                    .expect("WB coordinate readout text")
                    .vis;
                assert!(
                    coord_r.right() <= reset_r.left() + 0.5 && !coord_r.shrink(0.5).intersects(reset_r.shrink(0.5)),
                    "{opt_name}: coordinate readout {coord_r:?} overlaps Pos. Reset {reset_r:?}"
                );
            }
        }

        done(&dir, &user);
    }

    #[test]
    fn compare_move_b_to_a_adopts_definition_and_enables_save_as_without_edits() {
        let (mut app, dir, user) = sample_app("mv_move_b_save_as", None);
        assert_eq!(app.schema.model, "ILCE-1M2");

        // Close File A after an unrelated camera was loaded, then open a non-sample ILCE-7M5 disk file as File B.
        app.close_a_now();
        let raw_7m5 = include_bytes!("../../definitions/ILCE-7M5_fw2.00.DAT");
        let mut c7 = app.defs.open(raw_7m5, false).expect("parse 7M5 sample").set;
        let f7 = c7.format().clone();
        let (a, b) = (f7.saved.at.at(c7.header.len()).unwrap(), f7.saved.to.at(c7.header.len()).unwrap());
        let last = (a..b).rev().find(|&k| c7.header[k] != 0).expect("7M5 sample save time");
        c7.header[last] = if c7.header[last].is_ascii_digit() { b'0' + (c7.header[last] - b'0' + 1) % 10 } else { b'0' };
        let b_bytes = c7.to_bytes();
        let p_b = dir.join("B_7M5.DAT");
        std::fs::write(&p_b, &b_bytes).unwrap();
        app.open_compare_now(p_b).unwrap();
        assert_eq!(app.schema.model, "ILCE-7M5", "opening File B with File A closed must adopt File B's definition");
        assert!(!app.can_save_for(Src::B));
        assert!(app.can_save_as_for(Src::B));

        // Move B → A and switch to Edit mode with 0 edits.
        assert!(app.swap_a_b());
        app.mode = Mode::Edit;
        assert_eq!(app.schema.model, "ILCE-7M5");
        assert!(app.editable());
        assert!(!app.is_sample_doc());
        assert!(!app.can_save());
        assert!(app.can_save_as());

        // Toolbar "Save" is disabled at 0 edits, while File > Save As… is enabled and Save As works.
        let mut w = Window::new();
        let run_sized = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> egui::FullOutput {
            let raw = |evs| egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                events: evs,
                ..Default::default()
            };
            let _ = w.ctx.run_ui(raw(events), |ui| app.run_root_ui(ui));
            w.ctx.run_ui(raw(vec![]), |ui| app.run_root_ui(ui))
        };
        let out0 = run_sized(&mut w, &mut app, vec![]);
        let find_btn = |out: &egui::FullOutput, label: &str| {
            let prefix = format!("{label} ");
            out.platform_output.accesskit_update.as_ref().and_then(|u| {
                u.nodes.iter().find(|(_, n)| {
                    n.role() == Role::Button && n.label().is_some_and(|l| l == label || l.starts_with(&prefix))
                }).map(|(id, n)| (*id, n.is_disabled()))
            })
        };
        let (file_btn_id, file_btn_disabled) = find_btn(&out0, "File ⏷").expect("File menu button");
        assert!(!file_btn_disabled);
        let (_, save_btn_disabled) = find_btn(&out0, "Save").expect("toolbar Save button");
        assert!(save_btn_disabled, "toolbar Save must be disabled when clean disk file has 0 edits");

        let _ = run_sized(
            &mut w,
            &mut app,
            vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: file_btn_id, data: None })],
        );
        let _ = run_sized(&mut w, &mut app, vec![]);
        let out_menu = run_sized(&mut w, &mut app, vec![]);
        let save_menu_disabled = out_menu.platform_output.accesskit_update.as_ref()
            .and_then(|u| {
                u.nodes.iter().find(|(_, n)| {
                    n.role() == Role::Button && n.label().is_some_and(|l| l == "Save" || l.starts_with("Save ")) && !n.label().is_some_and(|l| l.starts_with("Save As"))
                })
            })
            .is_some_and(|(_, n)| n.is_disabled());
        let save_as_node = find_btn(&out_menu, "Save As…");
        assert!(save_menu_disabled, "File > Save must remain disabled when 0 edits exist");
        assert_eq!(save_as_node.map(|(_, d)| d), Some(false), "File > Save As… must be enabled even with 0 edits");

        // Close File ⏷ menu, then verify KEY_SAVE_AS triggers Save As… at 0 edits.
        let _ = run_sized(&mut w, &mut app, vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        app.dialog_open = true;
        let _ = run_sized(&mut w, &mut app, vec![egui::Event::Key {
            key: KEY_SAVE_AS.logical_key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: KEY_SAVE_AS.modifiers,
        }]);
        assert_eq!(app.status, "A file dialog is already open", "KEY_SAVE_AS must invoke Save As dialog at 0 edits");
        app.dialog_open = false;

        let copy_path = dir.join("CAMSET02.DAT");
        app.save_to(copy_path.clone());
        assert_eq!(std::fs::read(&copy_path).unwrap(), b_bytes);

        done(&dir, &user);
    }

    #[test]
    fn all_16_definitions_unify_fn_menu_playback_and_render_tabs() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        let samples: Vec<(String, String)> = app.defs.samples().into_iter()
            .map(|(i, _)| {
                let d = &app.defs.list[i];
                (d.model.clone(), d.firmware().to_string())
            })
            .collect();
        assert!(samples.len() >= 16 && samples.len() == app.defs.list.len(), "expected >= 16 shipped samples");

        let mut three_tab_bodies = 0usize;
        let mut two_tab_bodies = 0usize;

        for (model, fw) in &samples {
            app.open_sample_by_camera_now(model, fw);
            app.prefs.expert = false;
            app.sync_expert_state();
            let is_partial_no_draft = app.schema.is_mixed_draft() && !app.schema.has_unverified_draft();

            let found_op = app.tab_groups("Setup").into_iter()
                .find(|(g, fam, _)| !*fam && g == "Operation Customize");
            let Some((_, _, op_rows)) = found_op else {
                assert!(is_partial_no_draft, "{model}: missing Setup > Operation Customize");
                continue;
            };
            let op_lines = app.group_lines(&op_rows);

            let mut fn_grids = Vec::new();
            let mut li = 0usize;
            while li < op_lines.len() {
                if let Line::Heading { .. } = &op_lines[li] {
                    if let Some((end_li, grid)) = crate::pages::customize::fn_menu_grid(&op_lines, &op_rows, li, app.schema.camera.ui.as_ref()) {
                        fn_grids.push(grid);
                        li = end_li;
                        continue;
                    }
                }
                li += 1;
            }
            if is_partial_no_draft && fn_grids.is_empty() {
                continue;
            }
            assert_eq!(fn_grids.len(), 1, "{model}: expected 1 coalesced Fn Menu Settings grid, got {}", fn_grids.len());
            let tabs: Vec<&str> = fn_grids[0].groups.iter().map(|g| g.short_label.as_str()).collect();
            if matches!(model.as_str(), "ILME-FX3" | "ILME-FX3A" | "ILME-FX30") {
                assert_eq!(tabs, vec!["Still", "Movie"], "{model}: Cinema Line bodies lack Playback Fn Menu");
                two_tab_bodies += 1;
            } else {
                assert_eq!(tabs, vec!["Still", "Movie", "Playback"], "{model}: expected Still/Movie/Playback Fn Menu tabs");
                let pb = &fn_grids[0].groups[2];
                assert!(
                    pb.upper.iter().chain(&pb.lower).any(Option::is_some),
                    "{model}: Playback Fn Menu tab has no populated slots"
                );
                three_tab_bodies += 1;
            }

            if matches!(model.as_str(), "ILCE-7M5" | "ILCE-1M2") {
                app.select(Some(View::Tab("Setup".into())), Some("Operation Customize".into()), None);
                app.follow_selection();
                app.fold_all(true);
                let (_, _, view_op_rows) = app.tab_groups("Setup").into_iter()
                    .find(|(g, fam, _)| !*fam && g == "Operation Customize")
                    .expect("Setup > Operation Customize");
                let view_op_lines = app.view_lines("Setup", "Operation Customize", &view_op_rows);
                let fn_fid = view_op_lines.iter().find_map(|l| match l {
                    Line::Heading { label, path, at, .. } if label.starts_with("Fn Menu Settings") => {
                        Some(menu_rows::fold_id(path, at))
                    }
                    _ => None,
                }).expect("Fn Menu Settings heading");
                app.item_head = Some(fn_fid);
                let w = Window::new();
                let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0));
                let _ = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
                let out = w.ctx.run_ui(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| app.run_root_ui(ui));
                let drawn = texts(&out.shapes);
                assert!(drawn.iter().any(|t| t == "Fn Menu Settings"), "{model}: missing unified Fn Menu Settings summary row in {drawn:?}");
                for tab_lbl in ["Fn set:", "Still", "Movie", "Playback"] {
                    assert!(drawn.iter().any(|t| t == tab_lbl), "{model}: missing '{tab_lbl}' in rendered Operation Customize Detail panel");
                }
            }
        }
        assert_eq!(two_tab_bodies, 3);
        assert_eq!(three_tab_bodies, 13);
    }

    #[test]
    fn photographer_formatting_and_context_complete_flat_titles() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        app.prefs.show_raw = false;
        app.show_raw = false;
        app.prefs.show_record_ids = false;

        let ab_s = app.schema.settings.iter()
            .find(|s| crate::pages::detail::grid_2d_axis(s) == Some("x"))
            .expect("WB A-B setting")
            .clone();
        assert_eq!(App::describe(&ab_s, Some(-3500)), "B3.5");
        assert_eq!(App::describe(&ab_s, Some(2500)), "A2.5");
        assert_eq!(App::describe(&ab_s, Some(0)), "0");

        let gm_s = app.schema.settings.iter()
            .find(|s| crate::pages::detail::grid_2d_axis(s) == Some("y"))
            .expect("WB G-M setting")
            .clone();
        assert_eq!(App::describe(&gm_s, Some(-2000)), "M2");
        assert_eq!(App::describe(&gm_s, Some(1500)), "G1.5");

        let iv_s = app.schema.settings.iter()
            .find(|s| s.row.first().map(String::as_str) == Some("Interval Shoot Func.")
                && s.name.contains("Shooting Interval")
                && s.under_option.is_none())
            .expect("Interval Rec Shooting Interval setting")
            .clone();
        assert_eq!(App::describe(&iv_s, Some(90)), "01:30 (90 sec)");
        assert_eq!(App::describe(&iv_s, Some(45)), "45 sec");
        assert_eq!(App::describe(&iv_s, Some(5)), "5 sec");

        let interval_val = app.doc.as_ref().unwrap().value(0, iv_s.slot()).unwrap();
        let shown_pretty = app.row_value(&iv_s);
        assert_eq!(shown_pretty, App::describe(&iv_s, Some(interval_val)));
        app.prefs.show_raw = true;
        app.show_raw = true;
        let shown_raw = app.row_value(&iv_s);
        assert!(shown_raw.contains(&format!("[{interval_val}]")), "expected raw code in {shown_raw}");
        app.prefs.show_raw = false;
        app.show_raw = false;

        assert_eq!(App::humanize_flat_name("ISO (copy)"), "ISO");
        assert_eq!(App::humanize_flat_name("Focus Area (horizontal, copy)"), "Focus Area (horizontal)");

        assert_eq!(app.flat_setting_title(&iv_s.group, &iv_s), "Interval Shoot Func. › Shooting Interval");
        assert_eq!(app.setting_title(&iv_s), iv_s.name);

        let vf_bright = app.schema.settings.iter()
            .find(|s| s.row.as_slice() == ["Viewfinder Bright.", "Brightness Setup"] && s.under_option.is_none())
            .expect("Viewfinder Bright. › Brightness Setup setting");
        assert_eq!(app.flat_setting_title(&vf_bright.group, vf_bright), "Viewfinder Bright. › Brightness Setup");

        let rec_media = app.schema.settings.iter()
            .find(|s| s.row.as_slice() == ["Rec. Media Settings", "Recording Media"] && s.name == "Recording Media")
            .expect("Recording Media setting");
        assert_eq!(app.flat_setting_title(&rec_media.group, rec_media), "Recording Media");
    }

    #[test]
    fn right_detail_expand_collapse_3rd_level_folds_and_all_settings_context_cards() {
        let (mut app, dir, user) = sample_app("mv_detail_all_fold", None);
        app.recovered.clear();
        let mut w = Window::new();

        // 1. Right-pane Expand options / Collapse options + Focus::Detail keyboard fold on nested option_tree (`Focus Area`).
        let fa = app.schema.settings.iter()
            .find(|s| {
                !s.not_on_camera()
                    && s.option_tree().is_some_and(|t| t.iter().filter(|n| n.is_nest()).count() >= 2)
            })
            .expect("setting with nested option_tree branches")
            .clone();
        app.mode = Mode::Edit;
        app.view = View::Tab(fa.tab.clone());
        app.select(Some(View::Tab(fa.tab.clone())), Some(fa.group.clone()), Some((&fa.name, &fa.key)));
        let _ = sized_settle(&mut w, &mut app);

        let cur_val = app.doc.as_ref().and_then(|d| d.value(0, fa.slot())).unwrap_or(0);
        let other_nested_child = fa.option_tree().unwrap()
            .iter()
            .filter(|n| n.is_nest() && !n.values().any(|v| v == cur_val))
            .flat_map(|n| n.options.iter())
            .filter(|(v, _)| fa.offerable(*v) && (fa.established(*v) || app.allow_unobserved))
            .map(|(_, l)| l.clone())
            .find(|l| {
                !fa.option_tree().unwrap().iter()
                    .filter(|n| n.value.is_some() || n.values().any(|v| v == cur_val))
                    .any(|n| n.label == *l || n.options.iter().any(|(_, ol)| ol == l))
            })
            .expect("non-active nested branch option label");
        let has_opt_text = |out: &egui::FullOutput, lbl: &str| {
            let pfx = format!("{lbl} ");
            texts(&out.shapes).iter().any(|t| t == lbl || t.starts_with(&pfx))
        };

        let find_detail_btn = |out: &egui::FullOutput, label: &str| -> NodeId {
            out.platform_output.accesskit_update.as_ref()
                .and_then(|t| {
                    t.nodes.iter().find_map(|(id, n)| {
                        (n.role() == Role::Button && n.label() == Some(label)).then_some(*id)
                    })
                })
                .unwrap_or_else(|| panic!("expected button `{label}`"))
        };

        let out0 = sized_settle(&mut w, &mut app);
        assert!(
            !has_opt_text(&out0, &other_nested_child),
            "inactive nested branch `{other_nested_child}` starts hidden"
        );
        let id_expand = find_detail_btn(&out0, "Expand options");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: id_expand, data: None,
        })]);
        let out_exp = sized_settle(&mut w, &mut app);
        assert!(
            has_opt_text(&out_exp, &other_nested_child),
            "Expand options reveals `{other_nested_child}`"
        );
        let id_collapse = find_detail_btn(&out_exp, "Collapse options");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: id_collapse, data: None,
        })]);
        let out_col = sized_settle(&mut w, &mut app);
        assert!(
            !has_opt_text(&out_col, &other_nested_child),
            "Collapse options hides `{other_nested_child}`"
        );

        app.focus = Focus::Detail;
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::Key {
            key: KEY_EXPAND_ALL.logical_key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: KEY_EXPAND_ALL.modifiers,
        }]);
        let out_key_exp = sized_settle(&mut w, &mut app);
        assert!(
            has_opt_text(&out_key_exp, &other_nested_child),
            "Focus::Detail KEY_EXPAND_ALL expands option_tree"
        );

        // 2. 3rd-level SubHead / SubGroup collapse in View::All and Mode::Compare.
        app.mode = Mode::Edit;
        app.view = View::All;
        let _ = sized_settle(&mut w, &mut app);
        app.fold_all(true);
        assert!(
            app.all_closed.iter().any(|(_, g)| g.contains('\0')),
            "View::All Collapse all must include 3rd-level SubHead keys"
        );
        app.fold_all(false);
        assert!(app.all_closed.is_empty());

        let mut b = app.doc.as_ref().unwrap().original.clone();
        let diff_s = app.schema.settings.iter()
            .find(|s| s.placed() && !s.not_on_camera() && s.row.len() >= 2 && s.values.len() >= 2)
            .expect("setting for Compare diff");
        other_value(&app, &mut b, diff_s);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        app.mode = Mode::Compare;
        app.cmp_mem.compare_records = false;
        let _ = sized_settle(&mut w, &mut app);
        app.fold_all(true);
        assert!(!app.cmp_mem.matrix_closed.is_empty(), "Compare Collapse all closes groups");
        app.fold_all(false);
        assert!(app.cmp_mem.matrix_closed.is_empty());

        // 3. View::All Master-Detail custom panel in Detail + narrow right-pane rendering.
        app.compare = None;
        app.mode = Mode::Edit;
        app.view = View::All;
        app.all_head = None;
        app.prefs.detail_width = None;
        app.set_ai_help_mode(AiHelpMode::Brief);
        let groups = app.all_edit_groups_shared();
        let fn_target = groups.iter().find_map(|g| {
            g.rows.iter().find_map(|r| {
                r[0].name.contains("Upper 1").then(|| (g.group.clone(), r[0].clone()))
            })
        });
        let (fn_grp, fn_s) = fn_target.expect("Fn Menu Upper 1 slot in All settings");
        app.select(Some(View::All), Some(fn_grp), Some((&fn_s.name, &fn_s.key)));
        let out_ctx = sized_settle(&mut w, &mut app);
        let drawn = texts(&out_ctx.shapes);
        assert!(
            drawn.iter().any(|t| t == "Fn Menu Settings"),
            "View::All right Detail pane renders Fn Menu Settings Master-Detail panel: {drawn:?}"
        );

        app.prefs.detail_width = Some(220.0);
        let mut narrow_w = Window::new();
        let out_narrow = sized_settle(&mut narrow_w, &mut app);
        assert!(
            texts(&out_narrow.shapes).iter().any(|t| t == "Fn Menu Settings"),
            "narrow right pane renders Fn Menu Settings cleanly without panic"
        );

        done(&dir, &user);
    }

    #[test]
    fn compare_per_mode_live_toggles_and_unified_presets_have_no_extra_chips() {
        // Every multi-menu shipped definition represents all of its menus inline inside `compare_mode_groups`.
        let defs_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions");
        let mut checked_defs = 0usize;
        for entry in std::fs::read_dir(&defs_dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let schema = camset_editor::schema::Schema::from_file(&path).unwrap();
            let menus = schema.camera.menu_list();
            if menus.len() >= 2 && !schema.camera.section_counts.is_empty() {
                let secs: Vec<usize> = (0..schema.camera.section_counts.len()).collect();
                let (standalone_live, groups) = schema.camera.compare_mode_groups(&secs, menus, true);
                assert!(!standalone_live, "{}: expected inline per-mode Live toggles", path.display());
                let covered_menus: Vec<usize> = groups.iter().filter_map(|g| g.live_menu.as_ref().map(|(i, _)| *i)).collect();
                assert_eq!(covered_menus, (0..menus.len()).collect::<Vec<_>>(), "{}: every menu must map 1-to-1", path.display());
                let labels: Vec<&str> = groups.iter().filter_map(|g| g.label.as_deref()).collect();
                let uniq: std::collections::HashSet<&str> = labels.iter().copied().collect();
                assert_eq!(labels.len(), uniq.len(), "{}: duplicate group labels in {labels:?}", path.display());
            }
            checked_defs += 1;
        }
        assert!(checked_defs > 0);

        let (mut app, dir, user) = sample_app("cmp_per_mode_live", None);
        app.mode = Mode::Compare;
        app.cmp_mem.compare_records = false;
        let mut w = Window::new();
        let (drawn0, said0) = w.settle(&mut app);

        assert!(!drawn0.iter().any(|t| t == "Picker mode:"), "legacy Picker mode ComboBox should be removed: {drawn0:?}");
        assert!(drawn0.iter().any(|t| t == "Live modes (Still · Movie · S&Q)"), "missing Live modes preset: {drawn0:?}");
        assert!(drawn0.iter().any(|t| t == "All modes & memories"), "missing All modes & memories preset: {drawn0:?}");
        assert!(!drawn0.iter().any(|t| t == "All memories"), "legacy All memories preset should be renamed when multiple menus exist");
        assert!(!said0.iter().any(|(_, _, l, _)| l.contains('×')), "unexpected extra × pill at initial state: {said0:?}");
        assert_eq!(buttons(&said0, "A Still Live"), vec![Some(Toggled::True)]);
        assert_eq!(buttons(&said0, "A Movie Live"), vec![Some(Toggled::False)]);
        assert_eq!(buttons(&said0, "A S&Q Live"), vec![Some(Toggled::False)]);

        // Clicking Movie Live upgrades unpinned Live (following active Still menu) into Still · Live + Movie · Live.
        let (_, said1) = w.click(&mut app, &said0, Role::Button, "A Movie Live");
        assert_eq!(
            app.cols,
            vec![Col::with_mode(Src::A, 0, Some(0)), Col::a(1), Col::a(2), Col::a(3), Col::with_mode(Src::A, 0, Some(1))]
        );
        assert_eq!(buttons(&said1, "A Still Live"), vec![Some(Toggled::True)]);
        assert_eq!(buttons(&said1, "A Movie Live"), vec![Some(Toggled::True)]);
        assert!(!said1.iter().any(|(_, _, l, _)| l.contains('×')), "no × pills after upgrading unpinned Live: {said1:?}");

        // Clicking Live modes preset selects all 3 Live modes with zero × pills.
        let (_, said2) = w.click(&mut app, &said1, Role::Button, "Live modes (Still · Movie · S&Q)");
        assert_eq!(
            app.cols,
            vec![Col::with_mode(Src::A, 0, Some(0)), Col::with_mode(Src::A, 0, Some(1)), Col::with_mode(Src::A, 0, Some(2))]
        );
        assert!(!said2.iter().any(|(_, _, l, _)| l.contains('×')), "no × pills under Live modes preset: {said2:?}");

        // Clicking All modes & memories selects every mode's Live plus all 12 memories, all lit inline with zero × pills.
        let (_, said3) = w.click(&mut app, &said2, Role::Button, "All modes & memories");
        assert_eq!(buttons(&said3, "A Still Live"), vec![Some(Toggled::True)]);
        assert_eq!(buttons(&said3, "A Movie Live"), vec![Some(Toggled::True)]);
        assert_eq!(buttons(&said3, "A S&Q Live"), vec![Some(Toggled::True)]);
        assert!(app.cols.contains(&Col::a(1)) && app.cols.contains(&Col::a(12)));
        assert!(!said3.iter().any(|(_, _, l, _)| l.contains('×')), "no × pills under All modes & memories: {said3:?}");

        done(&dir, &user);
    }

    #[test]
    fn interactive_controls_never_overlap_across_screens_and_densities() {
        fn flatten_shapes(shapes: &[egui::epaint::ClippedShape]) -> Vec<(egui::Rect, egui::Rect)> {
            fn walk(clip: egui::Rect, shape: &egui::Shape, out: &mut Vec<(egui::Rect, egui::Rect)>) {
                match shape {
                    egui::Shape::Vec(v) => {
                        for c in v {
                            walk(clip, c, out);
                        }
                    }
                    egui::Shape::Noop => {}
                    _ => {
                        let sb = shape.visual_bounding_rect();
                        if sb.is_finite() && sb.width() > 0.5 && sb.height() > 0.5 {
                            out.push((sb, clip));
                        }
                    }
                }
            }
            let mut out = Vec::new();
            for cs in shapes {
                walk(cs.clip_rect, &cs.shape, &mut out);
            }
            out
        }

        fn visible_control_rect(
            rect: egui::Rect,
            painted: &[(egui::Rect, egui::Rect)],
            min_clip_y: f32,
        ) -> Option<egui::Rect> {
            let expanded = rect.expand(4.0);
            let mut vis: Option<egui::Rect> = None;
            for &(sb, clip) in painted {
                if clip.min.y < min_clip_y {
                    continue;
                }
                if sb.width() <= rect.width() + 12.0
                    && sb.height() <= rect.height() + 12.0
                    && expanded.contains_rect(sb)
                {
                    let clipped = rect.intersect(clip);
                    if clipped.width() > 0.5 && clipped.height() > 0.5 {
                        vis = Some(match vis {
                            Some(v) => v.union(clipped),
                            None => clipped,
                        });
                    }
                }
            }
            vis.filter(|v| v.width() > 1.5 && v.height() > 1.5)
        }

        fn collect_controls(
            out: &egui::FullOutput,
            region: egui::Rect,
            min_clip_y: f32,
            exclude: &std::collections::HashSet<NodeId>,
        ) -> Vec<(Role, String, egui::Rect)> {
            let Some(u) = out.platform_output.accesskit_update.as_ref() else {
                return Vec::new();
            };
            let painted = flatten_shapes(&out.shapes);
            u.nodes
                .iter()
                .filter_map(|(id, n)| {
                    if exclude.contains(id) {
                        return None;
                    }
                    let role = n.role();
                    if !matches!(
                        role,
                        Role::ComboBox | Role::Button | Role::SpinButton | Role::TextInput | Role::CheckBox
                    ) {
                        return None;
                    }
                    let b = n.bounds()?;
                    let rect = egui::Rect::from_min_max(
                        egui::pos2(b.x0 as f32, b.y0 as f32),
                        egui::pos2(b.x1 as f32, b.y1 as f32),
                    );
                    if rect.width() <= 1.0 || rect.height() <= 1.0 {
                        return None;
                    }
                    let vis = visible_control_rect(rect, &painted, min_clip_y)?;
                    if vis.min.x < region.min.x - 0.5
                        || vis.max.x > region.max.x + 0.5
                        || vis.min.y < region.min.y - 0.5
                        || vis.max.y > region.max.y + 0.5
                    {
                        return None;
                    }
                    let label = n.label().or_else(|| n.value()).unwrap_or("").to_string();
                    Some((role, label, vis))
                })
                .collect()
        }

        fn node_ids(out: &egui::FullOutput) -> std::collections::HashSet<NodeId> {
            out.platform_output.accesskit_update.as_ref()
                .map(|u| u.nodes.iter().map(|(id, _)| *id).collect())
                .unwrap_or_default()
        }

        fn assert_no_overlaps(
            out: &egui::FullOutput,
            region: egui::Rect,
            min_clip_y: f32,
            exclude: &std::collections::HashSet<NodeId>,
            screen: &str,
            density: u8,
        ) -> Vec<(Role, String, egui::Rect)> {
            let ctrls = collect_controls(out, region, min_clip_y, exclude);
            for i in 0..ctrls.len() {
                for j in (i + 1)..ctrls.len() {
                    let (ra, la, ba) = &ctrls[i];
                    let (rb, lb, bb) = &ctrls[j];
                    let x_ov = ba.max.x.min(bb.max.x) - ba.min.x.max(bb.min.x);
                    let y_ov = ba.max.y.min(bb.max.y) - ba.min.y.max(bb.min.y);
                    assert!(
                        !(x_ov > 1.0 && y_ov > 1.0),
                        "{screen} (density={density}): controls overlap by ({x_ov:.1}, {y_ov:.1}): \
                         {ra:?} {la:?} {ba:?} vs {rb:?} {lb:?} {bb:?}"
                    );
                }
            }
            ctrls
        }

        fn run_vp(w: &mut Window, app: &mut App, events: Vec<egui::Event>) -> egui::FullOutput {
            w.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                    events: crate::test_support::with_test_modifiers(events),
                    ..Default::default()
                },
                |__root_ui| app.run_root_ui(__root_ui),
            )
        }

        fn settle_vp(w: &mut Window, app: &mut App) -> egui::FullOutput {
            let _ = run_vp(w, app, vec![]);
            let _ = run_vp(w, app, vec![]);
            run_vp(w, app, vec![])
        }

        let (mut app, dir, user) = sample_app("ctrl_no_overlap", None);
        let edits = app.demo_edits();
        app.apply(edits);
        let b = app.doc.as_ref().unwrap().edited.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        let (pp_title, pp_home) = app.schema.camera.families.iter()
            .find(|f| f.prefix == "Picture Profile PP")
            .and_then(|f| Some((f.title.clone(), app.family_home(&f.prefix, app.schema.settings.iter())?.to_string())))
            .expect("Picture Profile family home");

        let full_win = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let empty_excl: std::collections::HashSet<NodeId> = std::collections::HashSet::new();
        for density in [0_u8, 1, 2] {
            app.prefs.density = density;
            app.prefs.expert = false;
            app.allow_raw_edits = false;
            app.show_history = false;
            app.show_settings = false;
            app.sub_view = None;
            app.mode = Mode::Edit;
            let mut w = Window::new();

            // Main page (unscrolled + scrolled past viewport height)
            app.view = View::Main;
            let out_main = settle_vp(&mut w, &mut app);
            let banner_bottom = out_main.platform_output.accesskit_update.as_ref()
                .and_then(|u| u.nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with("⇄ Swap to File B"))))
                .and_then(|(_, n)| n.bounds())
                .map(|b| b.y1 as f32 + 8.0)
                .unwrap_or(110.0);
            let top_region = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1280.0, banner_bottom));
            let central_region = egui::Rect::from_min_max(egui::pos2(0.0, banner_bottom - 1.0), egui::pos2(1280.0, 690.0));
            let min_cy = banner_bottom - 8.0;
            let top_ids: std::collections::HashSet<NodeId> = out_main.platform_output.accesskit_update.as_ref()
                .map(|u| u.nodes.iter().filter_map(|(id, n)| {
                    let b = n.bounds()?;
                    (b.y1 as f32 <= banner_bottom).then_some(*id)
                }).collect())
                .unwrap_or_default();
            assert_no_overlaps(&out_main, top_region, 0.0, &empty_excl, "main top_bar", density);
            let main_ctrls = assert_no_overlaps(&out_main, central_region, min_cy, &top_ids, "main", density);
            assert!(main_ctrls.len() >= 8, "main (density={density}): expected >= 8 visible controls, got {}", main_ctrls.len());

            let wheel = egui::Event::MouseWheel { phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -360.0),
                modifiers: egui::Modifiers::NONE,
            };
            let _ = run_vp(&mut w, &mut app, vec![egui::Event::PointerMoved(egui::pos2(640.0, 400.0)), wheel]);
            let out_main_scrolled = settle_vp(&mut w, &mut app);
            let scrolled_ctrls = assert_no_overlaps(&out_main_scrolled, central_region, min_cy, &top_ids, "main scrolled", density);
            let combos = scrolled_ctrls.iter().filter(|(r, _, _)| *r == Role::ComboBox).count();
            assert!(combos >= 6, "main scrolled (density={density}): expected >= 6 visible ComboBoxes, got {combos}");

            // Shooting > Image Quality/Rec (initial scroll + scrolled back to top) and Movie Settings
            app.select(Some(View::Tab("Shooting".into())), Some("Image Quality/Rec".into()), None);
            let out_iq = settle_vp(&mut w, &mut app);
            let iq_ctrls = assert_no_overlaps(&out_iq, central_region, min_cy, &top_ids, "Shooting > Image Quality/Rec", density);
            assert!(iq_ctrls.len() >= 8, "Shooting > Image Quality/Rec (density={density}): expected >= 8 visible controls, got {}", iq_ctrls.len());
            let wheel_up = egui::Event::MouseWheel { phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, 400.0),
                modifiers: egui::Modifiers::NONE,
            };
            let _ = run_vp(&mut w, &mut app, vec![egui::Event::PointerMoved(egui::pos2(600.0, 400.0)), wheel_up]);
            let out_iq_top = settle_vp(&mut w, &mut app);
            let iq_top_ctrls = assert_no_overlaps(&out_iq_top, central_region, min_cy, &top_ids, "Shooting > Image Quality/Rec (top)", density);
            assert!(iq_top_ctrls.len() >= 8, "Shooting > Image Quality/Rec top (density={density}): expected >= 8 visible controls, got {}", iq_top_ctrls.len());

            app.select(Some(View::Tab("Shooting".into())), Some("Movie Settings".into()), None);
            let out_mv = settle_vp(&mut w, &mut app);
            let mv_ctrls = assert_no_overlaps(&out_mv, central_region, min_cy, &top_ids, "Shooting > Movie Settings", density);
            assert!(mv_ctrls.len() >= 8, "Shooting > Movie Settings (density={density}): expected >= 8 visible controls, got {}", mv_ctrls.len());

            // Exposure/Color > Picture Profile family table
            app.select(Some(View::Tab("Exposure/Color".into())), Some(pp_home.clone()), None);
            app.sub_view = Some(GroupSubView::FamilyTable {
                tab: "Exposure/Color".into(),
                group: pp_home.clone(),
                family_title: pp_title.clone(),
            });
            let out_pp = settle_vp(&mut w, &mut app);
            let pp_ctrls = assert_no_overlaps(&out_pp, central_region, min_cy, &top_ids, "Picture Profile table", density);
            let pp_inputs = pp_ctrls.iter().filter(|(r, _, _)| matches!(r, Role::ComboBox | Role::SpinButton)).count();
            assert!(pp_inputs >= 10, "Picture Profile table (density={density}): expected >= 10 visible inputs, got {pp_inputs}");
            app.sub_view = None;

            // Focus > Focus Area (3-column orientation ComboBoxes)
            app.select(Some(View::Tab("Focus".into())), Some("Focus Area".into()), None);
            let out_fa = settle_vp(&mut w, &mut app);
            let fa_ctrls = assert_no_overlaps(&out_fa, central_region, min_cy, &top_ids, "Focus > Focus Area", density);
            assert!(fa_ctrls.len() >= 8, "Focus > Focus Area (density={density}): expected >= 8 visible controls, got {}", fa_ctrls.len());

            // My Menu, Memories, Changes
            for (name, view) in [("MyMenu", View::MyMenu), ("Memories", View::Memories), ("Changes", View::Changes)] {
                app.view = view;
                let out = settle_vp(&mut w, &mut app);
                let ctrls = assert_no_overlaps(&out, central_region, min_cy, &top_ids, name, density);
                assert!(ctrls.len() >= 8, "{name} (density={density}): expected >= 8 visible controls, got {}", ctrls.len());
            }

            // Unmapped (Expert + raw edits enabled)
            app.prefs.expert = true;
            app.allow_raw_edits = true;
            app.view = View::Unmapped;
            let out_unm = settle_vp(&mut w, &mut app);
            let unm_ctrls = assert_no_overlaps(&out_unm, central_region, min_cy, &top_ids, "Unmapped", density);
            assert!(unm_ctrls.len() >= 8, "Unmapped (density={density}): expected >= 8 visible controls, got {}", unm_ctrls.len());

            // Compare matrix
            app.prefs.expert = false;
            app.allow_raw_edits = false;
            app.mode = Mode::Compare;
            app.cmp_mem.compare_records = false;
            app.cols = vec![Col::a(0), Col::b(0)];
            app.cmp_mem.matrix_only_diff = false;
            let out_cmp = settle_vp(&mut w, &mut app);
            let cmp_ctrls = assert_no_overlaps(&out_cmp, full_win, 0.0, &empty_excl, "Compare matrix", density);
            assert!(cmp_ctrls.len() >= 8, "Compare matrix (density={density}): expected >= 8 visible controls, got {}", cmp_ctrls.len());

            // Modals: Edit history, Settings > Appearance, Settings > Definitions (excluding background panel nodes)
            app.mode = Mode::Edit;
            app.view = View::Main;
            let bg_ids = node_ids(&settle_vp(&mut w, &mut app));

            app.show_history = true;
            let out_hist = settle_vp(&mut w, &mut app);
            let hist_rect = w.ctx.memory(|m| m.area_rect(egui::Id::unique("Edit history"))).expect("Edit history window rect");
            let hist_ctrls = assert_no_overlaps(&out_hist, hist_rect, 0.0, &bg_ids, "Edit history modal", density);
            assert!(hist_ctrls.len() >= 3, "Edit history modal (density={density}): expected >= 3 controls, got {}", hist_ctrls.len());
            app.show_history = false;

            for (sname, stab) in [("Settings > Appearance", SettingsTab::Appearance), ("Settings > Definitions", SettingsTab::Definitions)] {
                app.show_settings = true;
                app.settings_tab = stab;
                let out_set = settle_vp(&mut w, &mut app);
                let set_rect = w.ctx.memory(|m| m.area_rect(settings_window_id())).expect("Settings window rect");
                let set_ctrls = assert_no_overlaps(&out_set, set_rect, 0.0, &bg_ids, sname, density);
                assert!(set_ctrls.len() >= 3, "{sname} (density={density}): expected >= 3 controls, got {}", set_ctrls.len());
                app.show_settings = false;
            }
        }

        done(&dir, &user);
    }

    #[test]
    fn compare_picker_buttons_align_across_different_filename_lengths() {
        let (mut app, dir, user) = sample_app("cmp_picker_align", None);
        let a_path = dir.join("very_long_camera_profile_filename_2026.DAT");
        let b_path = dir.join("b.DAT");
        let base_path = dir.join("short.DAT");
        std::fs::write(&a_path, SAMPLE_BYTES).unwrap();
        std::fs::write(&b_path, SAMPLE_BYTES).unwrap();
        std::fs::write(&base_path, SAMPLE_BYTES).unwrap();
        app.open(a_path);
        app.open_compare(b_path);
        app.open_base(base_path);
        app.mode = Mode::Compare;
        app.cmp_mem.compare_records = false;
        app.cols = vec![Col::base(0), Col::a(0), Col::b(0)];

        let mut w = Window::new();
        let out = settle_check_clashes(&mut w, &mut app, egui::vec2(1280.0, 860.0), "Compare picker alignment");
        let nodes = out
            .platform_output
            .accesskit_update
            .expect("accesskit update")
            .nodes;
        let btn_x = |label: &str| -> f64 {
            nodes
                .iter()
                .find_map(|(_, n)| {
                    if n.role() == Role::Button && n.label() == Some(label) {
                        n.bounds().map(|r| r.x0)
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| panic!("missing button {label:?}"))
        };
        for suffix in ["Still Live", "Still 1", "Still 2", "Still 3"] {
            let x_all = btn_x(&format!("All files {suffix}"));
            let x_base = btn_x(&format!("Base {suffix}"));
            let x_a = btn_x(&format!("A {suffix}"));
            let x_b = btn_x(&format!("B {suffix}"));
            assert!(
                (x_base - x_all).abs() < 0.5 && (x_a - x_all).abs() < 0.5 && (x_b - x_all).abs() < 0.5,
                "{suffix} misaligned: All={x_all}, Base={x_base}, A={x_a}, B={x_b}"
            );
        }
        done(&dir, &user);
    }

    #[test]
    fn compare_two_axis_scopes_order_all_files_solo_clear_and_saved_presets() {
        let (mut app, dir, user) = sample_app("cmp_presets_suite", None);
        let a_path = dir.join("A.DAT");
        let b_path = dir.join("B.DAT");
        let base_path = dir.join("BASE.DAT");
        std::fs::write(&a_path, SAMPLE_BYTES).unwrap();
        std::fs::write(&b_path, SAMPLE_BYTES).unwrap();
        std::fs::write(&base_path, SAMPLE_BYTES).unwrap();
        app.open(a_path);
        app.open_compare(b_path);
        app.open_base(base_path);
        app.mode = Mode::Compare;
        app.cmp_mem.compare_records = false;
        app.cols = vec![Col::base(0), Col::a(0), Col::b(0)];

        let mut w = Window::new();
        let (_, said0) = w.settle(&mut app);

        // Option 1: Files scope + Dial 1–3 with Pair by slot (default) vs Group by file
        let (_, said1) = w.click(&mut app, &said0, Role::Button, "Dial 1–3");
        assert_eq!(
            app.cols,
            vec![
                Col::base(1), Col::a(1), Col::b(1),
                Col::base(2), Col::a(2), Col::b(2),
                Col::base(3), Col::a(3), Col::b(3),
            ],
            "Pair by slot should interleave matching slots across Base, A, B"
        );
        let (_, said2) = w.click(&mut app, &said1, Role::Button, "Group by file");
        assert_eq!(
            app.cols,
            vec![
                Col::base(1), Col::base(2), Col::base(3),
                Col::a(1), Col::a(2), Col::a(3),
                Col::b(1), Col::b(2), Col::b(3),
            ],
            "Group by file should cluster each file's columns together"
        );
        let (_, said3) = w.click(&mut app, &said2, Role::Button, "Pair by slot");
        let (_, said4) = w.click(&mut app, &said3, Role::Button, "A ↔ B");
        assert_eq!(
            app.cols,
            vec![Col::a(1), Col::b(1), Col::a(2), Col::b(2), Col::a(3), Col::b(3)],
            "A ↔ B scope re-projects active slots onto A and B"
        );

        // Option 2: All files row toggles slot 2 across all 3 open files
        let (_, said5) = w.click(&mut app, &said4, Role::Button, "All files Still 2");
        assert!(app.cols.contains(&Col::base(2)) && app.cols.contains(&Col::a(2)) && app.cols.contains(&Col::b(2)));

        // Option 3: Solo latch isolates a single slot across all open files
        let (_, said6) = w.click(&mut app, &said5, Role::Button, "Solo");
        let (_, said7) = w.click(&mut app, &said6, Role::Button, "All files Still 2");
        assert_eq!(app.cols, vec![Col::base(2), Col::a(2), Col::b(2)]);
        let (_, said8) = w.click(&mut app, &said7, Role::Button, "Solo");

        // Option 4: Save custom preset, Clear, recall preset, and delete preset
        let (_, said9) = w.click(&mut app, &said8, Role::Button, "+ Save preset…");
        app.cmp_mem.cmp_preset_name = "Bank 2 All".into();
        let (_, said10) = w.click(&mut app, &said9, Role::Button, "Save");
        assert_eq!(app.prefs.compare_presets.len(), 1);
        assert_eq!(app.prefs.compare_presets[0].name, "Bank 2 All");

        let (_, said11) = w.click(&mut app, &said10, Role::Button, "Clear");
        assert!(app.cols.is_empty());
        let (_, said12) = w.click(&mut app, &said11, Role::Button, "★ Bank 2 All");
        assert_eq!(app.cols, vec![Col::base(2), Col::a(2), Col::b(2)]);

        let _ = w.click(&mut app, &said12, Role::Button, "Delete saved preset Bank 2 All");
        assert!(app.prefs.compare_presets.is_empty());
        done(&dir, &user);
    }

    /// Design 1 help separation: local camera help stays first even when AI Photographer guide is Off,
    /// while sticky Brief / Detailed / Off tabs switch the separated AI box across items.
    #[test]
    fn design_one_camera_help_stays_separate_and_ai_tabs_are_sticky() {
        let (mut app, dir, user) = sample_app("design1_help", None);
        let idx = app.schema.settings.iter()
            .position(|s| {
                s.area == "global"
                    && s.scalar
                    && s.row.len() == 1
                    && !s.expert
                    && !s.not_on_camera()
                    && s.row_tab.is_none()
                    && s.row_group.is_none()
                    && (s.row_menus.is_empty() || s.row_menus.iter().any(|m| m == "Still"))
                    && !app.schema.settings.iter().any(|o| {
                        (o.row_tab.as_deref().unwrap_or(&o.tab), o.row_group.as_deref().unwrap_or(&o.group))
                            == (s.tab.as_str(), s.group.as_str())
                            && o.values.iter().any(|(_, l)| matches!(l.as_str(), "Brief" | "Detailed" | "Off"))
                    })
            })
            .expect("top-level live setting with no Brief/Detailed/Off pill in its group");
        let name = app.schema.settings[idx].name.clone();
        let key = app.schema.settings[idx].key.clone();
        let tab = app.schema.settings[idx].tab.clone();
        let grp = app.schema.settings[idx].group.clone();
        {
            let s = app.schema.settings.iter_mut().find(|x| x.key == key).unwrap();
            s.own_help = "Concise AI summary.".into();
            s.help = "Local camera guide line.".into();
            s.help_from_file = true;
            s.guide = "Extended AI photographer tip.".into();
            s.affects = "RAW & JPEG/HEIF".into();
        }
        assert_eq!(app.schema.settings[idx].camera_help(), Some("Local camera guide line."));
        assert_eq!(app.schema.settings[idx].ai_brief(), "Concise AI summary.");

        app.select(Some(View::Tab(tab)), Some(grp), Some((&name, &key)));
        let mut w = Window::new();

        let has = |ts: &[String], needle: &str| ts.iter().any(|s| s.contains(needle));

        // Default: Brief shows local Camera help once + Affects chip (no duplicated AI brief, no extended tip).
        let (t_brief0, said0) = w.settle(&mut app);
        assert_eq!(buttons(&said0, "Brief"), vec![Some(Toggled::True)]);
        assert_eq!(buttons(&said0, "Detailed"), vec![Some(Toggled::False)]);
        assert!(has(&t_brief0, "Local camera guide line."));
        assert!(!has(&t_brief0, "Concise AI summary."));
        assert!(has(&t_brief0, "Affects: RAW & JPEG/HEIF"));
        assert!(!has(&t_brief0, "Extended AI photographer tip."));

        // Switch to Detailed via sticky tab button: adds extended tip without duplicating AI brief.
        let (t_det, said1) = w.click(&mut app, &said0, Role::Button, "Detailed");
        assert_eq!(app.prefs.clean_ai_help_mode(), AiHelpMode::Detailed);
        assert_eq!(buttons(&said1, "Detailed"), vec![Some(Toggled::True)]);
        assert!(has(&t_det, "Local camera guide line."));
        assert!(!has(&t_det, "Concise AI summary."));
        assert!(has(&t_det, "Affects: RAW & JPEG/HEIF"));
        assert!(has(&t_det, "Extended AI photographer tip."));

        // Switch back to Brief via sticky tab button: hides extended tip again.
        let (t_brief, said2) = w.click(&mut app, &said1, Role::Button, "Brief");
        assert_eq!(app.prefs.clean_ai_help_mode(), AiHelpMode::Brief);
        assert_eq!(buttons(&said2, "Brief"), vec![Some(Toggled::True)]);
        assert!(has(&t_brief, "Local camera guide line."));
        assert!(!has(&t_brief, "Concise AI summary."));
        assert!(has(&t_brief, "Affects: RAW & JPEG/HEIF"));
        assert!(!has(&t_brief, "Extended AI photographer tip."));

        // Switch to Off: hides AI guide and Affects chip while preserving local Camera help.
        let (t_off, said3) = w.click(&mut app, &said2, Role::Button, "Off");
        assert_eq!(app.prefs.clean_ai_help_mode(), AiHelpMode::Off);
        assert_eq!(buttons(&said3, "Off"), vec![Some(Toggled::True)]);
        assert!(has(&t_off, "Local camera guide line."));
        assert!(!has(&t_off, "Concise AI summary."));
        assert!(!has(&t_off, "Extended AI photographer tip."));
        assert!(!has(&t_off, "Affects: RAW & JPEG/HEIF"));
        done(&dir, &user);
    }

    #[test]
    fn settings_window_opens_centered_resizes_tall_persists_and_clamps() {
        let (mut app, dir, user) = sample_app("settings_geom", None);
        app.show_settings = true;
        app.settings_tab = SettingsTab::Appearance;
        let id = settings_window_id();
        let mut w = Window::new();
        let run_sz = |w: &mut Window, app: &mut App, size: egui::Vec2, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            let _ = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
        };

        // 1. Opens centered (not top-left) on a large 1600x1100 viewport.
        let big = egui::vec2(1600.0, 1100.0);
        run_sz(&mut w, &mut app, big, vec![]);
        run_sz(&mut w, &mut app, big, vec![]);
        let r0 = w.ctx.memory(|m| m.area_rect(id)).expect("Settings window rect");
        assert!((r0.center().x - 800.0).abs() < 40.0, "expected horizontally centered Settings window: {r0:?}");
        assert!((r0.center().y - 550.0).abs() < 40.0, "expected vertically centered Settings window: {r0:?}");

        // 2. Drag bottom border down past 700 pt — height expands freely beyond old 460 pt ScrollArea cap.
        let grab = egui::pos2(r0.center().x, r0.bottom());
        let to = egui::pos2(r0.center().x, r0.top() + 820.0);
        run_sz(&mut w, &mut app, big, vec![
            egui::Event::PointerMoved(grab),
            egui::Event::PointerButton { pos: grab, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        ]);
        run_sz(&mut w, &mut app, big, vec![egui::Event::PointerMoved(to)]);
        run_sz(&mut w, &mut app, big, vec![
            egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ]);
        run_sz(&mut w, &mut app, big, vec![]);
        let r1 = w.ctx.memory(|m| m.area_rect(id)).expect("Settings rect after resize");
        assert!(r1.height() > 740.0, "expected Settings window to expand tall on large screen: {r1:?}");
        let saved = app.prefs.sub_windows.get("settings").copied().expect("Settings rect saved in prefs");
        assert!(saved[3] > 740.0, "expected persisted height > 740: {saved:?}");

        // 3. Shrinking viewport to 800x600 clamps Settings back inside the main window.
        let small = egui::vec2(800.0, 600.0);
        run_sz(&mut w, &mut app, small, vec![]);
        run_sz(&mut w, &mut app, small, vec![]);
        let r2 = w.ctx.memory(|m| m.area_rect(id)).expect("Settings rect clamped to small viewport");
        assert!(r2.right() <= 801.0 && r2.bottom() <= 601.0 && r2.left() >= -1.0 && r2.top() >= -1.0, "expected clamped rect: {r2:?}");

        // 4. Reset display & layout defaults clears saved sub-window rects.
        app.apply_reset_display_and_layout(&w.ctx);
        assert!(app.prefs.sub_windows.is_empty());
        done(&dir, &user);
    }

    #[test]
    fn image_quality_heading_and_recording_media_show_option_details() {
        let (mut app, dir, user) = sample_app("iq_rm_detail", None);
        app.set_menu("Still");
        let rm_s = app.schema.settings.iter().find(|s| {
            !App::expert_only(s)
                && s.values.iter().any(|(_, l)| l == "Sort Recording")
                && s.values.iter().any(|(_, l)| l == "Slot 1")
        }).expect("Recording Media setting").clone();
        let (iq_t, iq_g, iq_fids) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                let fids: Vec<Vec<String>> = lines.iter().filter_map(|l| {
                    let Line::Heading { label, path, at, .. } = l else { return None };
                    (label == "Image Quality Settings").then(|| menu_rows::fold_id(path, at))
                }).collect();
                (!fids.is_empty()).then(|| (t.clone(), g, fids))
            })
        }).expect("Image Quality Settings heading");

        app.select(Some(View::Tab(iq_t.clone())), Some(iq_g.clone()), None);
        app.fold_all(true);
        for fid in &iq_fids {
            app.folded.remove(&App::fold_key(&iq_t, &iq_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(iq_fids[0].clone());
        app.item = None;
        app.item_key = None;
        app.item_head = Some(iq_fids[0].clone());

        let mut w = Window::new();
        let has = |ts: &[String], needle: &str| ts.iter().any(|s| s.contains(needle));
        let (t_head, said_head) = w.settle(&mut app);
        assert!(has(&t_head, "Sets still-image file format"), "missing heading brief guide: {t_head:?}");
        assert!(has(&t_head, "Recording Media options"), "missing Recording Media options list: {t_head:?}");
        assert!(has(&t_head, "Records all files to memory card Slot 1 only"), "missing Slot 1 option help: {t_head:?}");
        assert!(has(&t_head, "Records all files to memory card Slot 2 only"), "missing Slot 2 option help: {t_head:?}");
        assert!(has(&t_head, "Writes every shot to both card slots"), "missing Simult. Recording option help: {t_head:?}");
        assert!(has(&t_head, "unlocking separate Slot 1 and Slot 2 columns"), "missing Sort Recording option help: {t_head:?}");
        assert!(!has(&t_head, "Inspect Recording Media"), "old Inspect Recording Media wording must be removed: {t_head:?}");
        assert!(has(&t_head, "Rec. Media Settings ›"), "expected exact Rec. Media Settings › submenu row: {t_head:?}");

        let (t_rm, _said_rm) = w.click(&mut app, &said_head, Role::Button, "Rec. Media Settings ›");
        assert_eq!(app.group.as_deref(), Some("Media"), "clicking Rec. Media Settings › opens Shooting > Media");
        assert!(app.item_head.is_some(), "clicking Rec. Media Settings › selects Rec. Media Settings submenu");
        assert!(has(&t_rm, "Configures dual-slot card selection"), "missing Rec. Media Settings Photographer guide brief: {t_rm:?}");
        assert!(has(&t_rm, "Image Quality Settings ›"), "Rec. Media Settings submenu must list Image Quality Settings ›: {t_rm:?}");
        assert!(!rm_s.key.is_empty());
        done(&dir, &user);
    }

    #[test]
    fn forced_file_number_reset_shows_inside_file_folder_settings() {
        let (mut app, dir, user) = sample_app("forced_fn_reset", None);
        app.set_menu("Still");
        let (fp_t, fp_g, fp_fids) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                let fids: Vec<Vec<String>> = lines.iter().filter_map(|l| {
                    let Line::Heading { label, path, at, .. } = l else { return None };
                    (label == "File/Folder Settings").then(|| menu_rows::fold_id(path, at))
                }).collect();
                (!fids.is_empty()).then(|| (t.clone(), g, fids))
            })
        }).expect("File/Folder Settings heading");

        app.select(Some(View::Tab(fp_t.clone())), Some(fp_g.clone()), None);
        app.fold_all(true);
        for fid in &fp_fids {
            app.folded.remove(&App::fold_key(&fp_t, &fp_g, fid));
        }
        app.item = None;
        app.item_key = None;
        app.item_head = Some(fp_fids[0].clone());
        let mut w = Window::new();
        let (fp_txt, said) = w.settle(&mut app);
        assert!(fp_txt.iter().any(|t| t == "Forced File Number Reset"), "Forced File Number Reset missing in File/Folder Settings: {fp_txt:?}");

        let (detail_txt, _said2) = w.click(&mut app, &said, Role::Button, "Forced File Number Reset");
        assert_eq!(app.item_no_record.as_ref().map(|x| x.0.as_str()), Some("Forced File Number Reset"));
        assert!(
            detail_txt.iter().any(|t| t.contains("resets still-image numbering to 0001")),
            "expected Forced File Number Reset explanation in detail panel: {detail_txt:?}"
        );
        done(&dir, &user);
    }

    #[test]
    fn owner_15_item_audit_regressions() {
        let (mut app, dir, user) = sample_app("owner_15_audit", None);
        app.set_menu("Still");

        // 1. Show hidden toggle enables only expert_hidden_settings without unrelated noisy Expert flags.
        assert!(!app.prefs.expert && !app.expert_hidden_settings());
        app.set_show_hidden_settings(true);
        assert!(app.prefs.expert && app.prefs.expert_hidden_settings && app.expert_hidden_settings());
        assert!(!app.prefs.expert_record_pages && !app.prefs.expert_tech_details);
        app.set_show_hidden_settings(false);
        assert!(!app.expert_hidden_settings());

        // 2. Exposure Std. Adjust ComboBox popup spans full width (right-side pointer scroll & hover work).
        let esa = app.schema.settings.iter().find(|s| s.key == "global:0x0346").expect("Exposure Std. Adjust Multi").clone();
        let (esa_t, esa_g) = (esa.tab.clone(), esa.group.clone());
        app.select(Some(View::Tab(esa_t)), Some(esa_g), Some((&esa.name, &esa.key)));
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        let cb_rect = said.iter().find_map(|(_, _, lbl, _)| (lbl.contains("0") || lbl.contains("EV")).then_some(())).map(|_| {
            // Confirm full_width_combo_menu gives the opened popup child Ui full horizontal width.
            let mut popup_w = 0.0_f32;
            let mut inner_w = 0.0_f32;
            let _ = w.ctx.run_ui(egui::RawInput::default(), |root_ui| { egui::CentralPanel::default().show(root_ui, |ui| {
                    ui.set_min_width(190.0);
                    egui::Frame::NONE.show(ui, |ui| {
                        crate::window::widgets::full_width_combo_menu(ui, |ui| {
                            inner_w = ui.available_width();
                            popup_w = ui.max_rect().width();
                            let _ = ui.selectable_label(false, "0");
                        });
                    });
                });
            });
            (popup_w, inner_w)
        }).expect("combo rect check");
        assert!(cb_rect.1 >= 180.0, "full_width_combo_menu inner width should span combo width: {cb_rect:?}");

        // 3. Metering Mode > Spot exposes Spot Metering Size (Standard / Large) in Normal mode.
        let spot_sz = app.schema.settings.iter().find(|s| s.key == "global:0x04d4").expect("Spot Metering Size");
        assert!(!spot_sz.expert, "Spot Metering Size must be visible in Normal mode");
        assert_eq!(spot_sz.under_option.as_deref(), Some("Spot"));
        assert!(spot_sz.values.iter().any(|(_, l)| l == "Standard") && spot_sz.values.iter().any(|(_, l)| l == "Large"));

        // 4. Picture Profile trailing Copy and Reset actions operate cleanly on scalar PP parameters.
        let pp_rows = app.tab_groups("Exposure/Color").into_iter().find(|(g, _, _)| g == "Color/Tone").unwrap().2;
        let pp_own = pp_rows.iter().find(|r| r[0].key == "global:0x0053").unwrap()[0].clone();
        let pp1_bl = pp_rows.iter().find(|r| r[0].name == "Black Level" && r[0].row.get(1).map(String::as_str) == Some("PP1")).unwrap()[0].clone();
        let pp2_bl = pp_rows.iter().find(|r| r[0].name == "Black Level" && r[0].row.get(1).map(String::as_str) == Some("PP2")).unwrap()[0].clone();
        let orig_pp1 = app.doc.as_ref().unwrap().value(0, pp1_bl.slot()).unwrap();
        let _ = app.apply(vec![Action::Set(0, pp1_bl.slot(), orig_pp1 + 1)]);
        let copy_acts = app.pp_copy_actions(&pp_rows, &pp_own, "PP1", "PP2");
        assert!(copy_acts.iter().any(|a| matches!(a, Action::Set(0, sl, v) if *sl == pp2_bl.slot() && *v == orig_pp1 + 1)));
        let reset_acts = app.pp_reset_actions(&pp_rows, &pp_own, "PP1");
        assert!(reset_acts.is_some());

        // 5. Subject Recognition: Recognition Target order, Animal/Bird > Animal: Detailed Setting, Auto 6 subjects, Recog Trgt Select Set Auto first.
        let rt = app.schema.settings.iter().find(|s| s.key == "global:0x03a7").expect("Recognition Target");
        let rt_labels: Vec<&str> = rt.values.iter().map(|(_, l)| l.as_str()).collect();
        assert_eq!(rt_labels, ["Auto", "Human", "Animal/Bird", "Animal", "Bird", "Insect", "Car/Train", "Airplane"]);
        assert!(app.schema.settings.iter().any(|s| s.also_rows.iter().any(|ar| ar.row.starts_with(&["Recognition Target".into(), "Animal/Bird".into(), "Animal: Detailed Setting".into()]))));
        let auto_toggles: Vec<&str> = app.schema.settings.iter().filter(|s| s.row == ["Recognition Target", "Auto"]).map(|s| s.name.as_str()).collect();
        for subj in ["Human", "Animal", "Bird", "Insect", "Car/Train", "Airplane"] {
            assert!(auto_toggles.iter().any(|n| n.ends_with(subj)), "Auto missing {subj}: {auto_toggles:?}");
        }
        let sr_rows = app.tab_groups("Focus").into_iter().find(|(g, _, _)| g == "Subject Recognition").unwrap().2;
        let sel_lines = app.view_lines("Focus", "Subject Recognition", &sr_rows);
        let first_sel = sel_lines.iter().find_map(|l| match l {
            Line::Row { index, .. } if sr_rows[*index][0].row == ["Recog Trgt Select Set"] => Some(sr_rows[*index][0].name.as_str()),
            _ => None,
        });
        assert_eq!(first_sel, Some("Recog Trgt Select: Auto"));

        // 6. Playback > Edit > Copy 5-row camera form order.
        let copy_order: Vec<&str> = ["Target Group", "Still Images/Movies", "Target Img (Rating)", "Target Movie (S)", "Target Img (Protect)"].to_vec();
        for sub in &copy_order {
            assert!(app.schema.settings.iter().any(|s| s.row == ["Copy", *sub]), "Copy missing row {sub}");
        }

        // 7. Remote Shoot Function includes Pairing.
        assert!(
            app.schema.menu.iter().any(|m| m.tab == "Network" && m.group == "Cnct./Remote Sht." && m.label == "Pairing" && m.path.first().map(String::as_str) == Some("Remote Shoot Function")),
            "Pairing missing from Network > Cnct./Remote Sht. > Remote Shoot Function"
        );

        // 8. Touch Func. in Shooting nests AE under Touch Focus, Touch Tracking, Touch Shutter.
        for opt in ["Touch Focus", "Touch Tracking", "Touch Shutter"] {
            assert!(app.schema.settings.iter().any(|s| s.row.last().map(String::as_str) == Some("Touch Func. in Shooting") && s.under_option.as_deref() == Some(opt)), "Touch AE missing under {opt}");
        }

        // 9. Monitor Brightness & Viewfinder Bright. gate -2..+2 via inactive_when in Sunny Weather / Auto.
        let mon_man = app.schema.settings.iter().find(|s| s.key == "global:0x0052").expect("Monitor Brightness Manual");
        assert!(mon_man.inactive_when.iter().any(|r| r.record == 0x047b && r.values == [2]));
        let vf_man = app.schema.settings.iter().find(|s| s.key == "global:0x0c89").expect("Viewfinder Brightness");
        assert!(vf_man.inactive_when.iter().any(|r| r.record == 0x047c && r.values == [0]));

        done(&dir, &user);
    }

    #[test]
    fn reg_flash_shooting_set_unlocks_and_edits_when_unchecked() {
        let (mut app, dir, user) = sample_app("reg_flash_unlock", None);
        app.set_menu("Still");
        assert!(!app.prefs.expert && !app.expert_unlock_edits());

        let fl_rows = app.tab_groups("Exposure/Color").into_iter().find(|(g, _, _)| g == "Flash").unwrap().2;
        let fl_lines = app.view_lines("Exposure/Color", "Flash", &fl_rows);
        let fid = fl_lines.iter().find_map(|l| match l {
            Line::Heading { label, path, at, .. } if label == "Reg. Flash Shooting Set" => Some(menu_rows::fold_id(path, at)),
            _ => None,
        }).expect("Reg. Flash Shooting Set heading");
        app.select(Some(View::Tab("Exposure/Color".into())), Some("Flash".into()), None);
        app.fold_all(true);
        app.folded.remove(&App::fold_key("Exposure/Color", "Flash", &fid));
        app.item = None;
        app.item_key = None;
        app.item_head = Some(fid.clone());

        // Force both checkboxes unchecked to verify inner dropdowns stay editable even while unticked.
        let ss_tog = app.schema.settings.iter().find(|s| s.key == "global:0x10c7").unwrap().clone();
        let iso_tog = app.schema.settings.iter().find(|s| s.key == "global:0x10c9").unwrap().clone();
        let _ = app.apply(vec![Action::Set(0, ss_tog.slot(), 0), Action::Set(0, iso_tog.slot(), 0)]);

        let mut w = Window::new();
        let (txt, said) = w.settle(&mut app);
        // On ILCE-1M2 fw 4.00 all 5 inner Reg. Flash Shooting Set records are camera-proved:
        // directly unlocked and editable even while both checkboxes are unticked and Expert mode is OFF.
        assert!(
            !txt.iter().any(|t| t.contains("haven't been camera-proved on this body yet")),
            "proved ILCE-1M2 should not show inline unproved note in Reg. Flash Shooting Set: {txt:?}"
        );
        assert_eq!(buttons(&said, "Unlock unverified settings").len(), 0);
        for key in ["global:0x10b9", "global:0x10bb", "global:0x109f", "global:0x10bd", "global:0x10bf"] {
            let s = app.schema.settings.iter().find(|x| x.key == key).unwrap().clone();
            assert!(app.locked_why(&s, 0).is_none(), "{key} should be unlocked on proved ILCE-1M2");
            let offered = app.offered_values(&s, 0);
            assert!(offered.len() >= 32, "{key} should offer full camera-proved option list, got {}", offered.len());
            let cur = app.doc.as_ref().unwrap().value(0, s.slot());
            let next = offered.iter().map(|(v, _)| *v).find(|v| Some(*v) != cur).unwrap();
            assert!(app.apply(vec![Action::Set(0, s.slot(), next)]).is_none(), "{key} edit refused");
            assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), Some(next));
        }

        // Unproved-body fallback: clearing proved on global:0x109f surfaces the inline note and 1-click unlock.
        {
            let s = app.schema.settings.iter_mut().find(|x| x.key == "global:0x109f").unwrap();
            s.proved = None;
            s.unproved_reason = Some(camset_editor::schema::UnprovedReason {
                kind: "skipped".into(),
                why: "simulated unproved body".into(),
            });
        }
        app.schema_gen += 1;
        app.caches.rows_cache.borrow_mut().clear();

        let (txt_u, said_u) = w.settle(&mut app);
        assert!(
            txt_u.iter().any(|t| t.contains("haven't been camera-proved on this body yet")),
            "expected inline unproved note in Reg. Flash Shooting Set: {txt_u:?}"
        );
        assert_eq!(buttons(&said_u, "Unlock unverified settings").len(), 1);

        let _ = w.click(&mut app, &said_u, Role::Button, "Unlock unverified settings");
        let _ = w.settle(&mut app);
        assert!(app.expert_unlock_edits());
        assert!(!app.expert_hidden_settings() && !app.expert_tech_details() && !app.expert_record_pages());

        let s = app.schema.settings.iter().find(|x| x.key == "global:0x109f").unwrap().clone();
        assert!(app.locked_why(&s, 0).is_none(), "global:0x109f should be unlocked after Unlock unproved edits");
        let offered = app.offered_values(&s, 0);
        assert!(offered.len() >= 10, "global:0x109f should offer full option list, got {}", offered.len());
        let cur = app.doc.as_ref().unwrap().value(0, s.slot());
        let next = offered.iter().map(|(v, _)| *v).find(|v| Some(*v) != cur).unwrap();
        assert!(app.apply(vec![Action::Set(0, s.slot(), next)]).is_none(), "global:0x109f edit refused");
        assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), Some(next));
        done(&dir, &user);
    }

    #[test]
    fn show_hidden_preserves_every_custom_panel_across_all_menus() {
        let (mut app, dir, user) = sample_app("show_hidden_panels", None);
        let collect = |app: &mut App| -> std::collections::BTreeSet<(String, String, String, String)> {
            let mut found = std::collections::BTreeSet::new();
            let menus: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
            for m in &menus {
                app.set_menu(m);
                let tabs = app.menu_tabs();
                for tab in &tabs {
                    if tab == app.schema.camera.text.off_menu_name() {
                        continue;
                    }
                    let groups = app.tab_groups(tab);
                    let rec_media_iq = app.cached_rec_media_iq();
                    for (gname, is_fam, rows) in &groups {
                        if *is_fam {
                            continue;
                        }
                        let lines = app.cached_view_lines(tab, gname, rows);
                        let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                        let mut li = 0usize;
                        while li < lines.len() {
                            if let Some(entry) = crate::pages::menu_view::detect_custom_entry(&lines, rows, &def_names, rec_media_iq.as_ref(), li, app.schema.camera.ui.as_ref()) {
                                found.insert((m.clone(), tab.clone(), gname.clone(), entry.label.clone()));
                                li = entry.block.end_li().max(li + 1);
                            } else {
                                li += 1;
                            }
                        }
                    }
                }
            }
            found
        };

        app.set_show_hidden_settings(false);
        let baseline = collect(&mut app);
        assert!(baseline.len() >= 20, "expected >= 20 custom panels across menus, got {}", baseline.len());

        app.set_show_hidden_settings(true);
        let with_hidden = collect(&mut app);
        let lost: Vec<_> = baseline.difference(&with_hidden).cloned().collect();
        assert!(lost.is_empty(), "Show hidden dropped custom panel(s): {lost:#?}");

        // Also check that turning Show hidden back off restores the exact baseline.
        app.set_show_hidden_settings(false);
        assert_eq!(collect(&mut app), baseline);
        done(&dir, &user);
    }

    #[test]
    fn also_rows_selection_never_unfolds_or_locks_earlier_collapsed_branch() {
        let (mut app, dir, user) = sample_app("also_rows_fold_isolation", None);
        app.set_menu("Still");
        let sr_rows = app.tab_groups("Focus").into_iter().find(|(g, _, _)| g == "Subject Recognition").unwrap().2;
        let lines = app.cached_view_lines("Focus", "Subject Recognition", &sr_rows);

        // Locate the Recognition Target > Auto heading fold key and the Animal > Tracking Shift Range setting.
        let auto_fk = lines.iter().find_map(|l| match l {
            Line::Heading { label, path, at, .. } if label == "Auto" && path.first().map(String::as_str) == Some("Recognition Target") => {
                Some(App::fold_key("Focus", "Subject Recognition", &menu_rows::fold_id(path, at)))
            }
            _ => None,
        }).expect("Recognition Target > Auto heading");
        let animal_fk = lines.iter().find_map(|l| match l {
            Line::Heading { label, path, at, .. } if label == "Animal" && path.len() == 2 && path[0] == "Recognition Target" => {
                Some(App::fold_key("Focus", "Subject Recognition", &menu_rows::fold_id(path, at)))
            }
            _ => None,
        }).expect("Recognition Target > Animal heading");
        let rt_fk = lines.iter().enumerate().find_map(|(li, l)| match l {
            Line::Row { index, .. } if sr_rows[*index][0].key == "global:0x03a7" => {
                menu_rows::own_row_fold_id(&lines, &sr_rows, li)
                    .map(|fid| App::fold_key("Focus", "Subject Recognition", &fid))
            }
            Line::Heading { label, path, at, .. } if label == "Recognition Target" => {
                Some(App::fold_key("Focus", "Subject Recognition", &menu_rows::fold_id(path, at)))
            }
            _ => None,
        }).expect("Recognition Target fold key");

        // Ensure Recognition Target and Animal are open, while Auto is collapsed.
        app.folded.remove(&rt_fk);
        app.folded.remove(&animal_fk);
        app.folded.insert(auto_fk.clone());

        let tsr = sr_rows.iter().find(|r| r[0].key == "global:0x103e").expect("Animal Tracking Shift Range");
        app.select(None, Some("Subject Recognition".into()), Some((tsr[0].name.as_str(), tsr[0].key.as_str())));

        // Syncing selection must keep Auto collapsed because Animal > Tracking Shift Range is already visible.
        app.menu_sync_selection(&sr_rows, &lines, "Focus", "Subject Recognition", false);
        assert!(app.folded.contains(&auto_fk), "selecting Animal > Tracking Shift Range must not unfold collapsed Auto branch");

        // Toggling Auto open and collapsing it back must stay collapsed while Animal > Tracking Shift Range stays selected.
        app.folded.remove(&auto_fk);
        app.menu_sync_selection(&sr_rows, &lines, "Focus", "Subject Recognition", false);
        app.folded.insert(auto_fk.clone());
        app.menu_sync_selection(&sr_rows, &lines, "Focus", "Subject Recognition", false);
        assert!(app.folded.contains(&auto_fk), "collapsing Auto must not be reverted while Animal > Tracking Shift Range is visible");
        assert_eq!(app.item_key.as_deref(), Some("global:0x103e"));
        done(&dir, &user);
    }

    #[test]
    fn copy_form_follows_lines_order_and_ilce_1m2_copy_group_is_edit() {
        let (app, dir, user) = sample_app("copy_form_adr30_order", None);
        // 1. All 10 ILCE-1M2 Copy settings must live in group "Edit" so All settings / Compare match As on the camera (ADR 30).
        let copy_settings: Vec<&Setting> = app.schema.settings.iter()
            .filter(|s| s.tab == "Playback" && s.row.first().map(String::as_str) == Some("Copy"))
            .collect();
        assert_eq!(copy_settings.len(), 10);
        for s in &copy_settings {
            assert_eq!(s.group, "Edit", "Copy setting {} has wrong base group {:?}", s.key, s.group);
        }

        // 2. CopyFormBlock on ILCE-1M2 preserves exact lines (`row_at`) order.
        let edit_rows = app.tab_groups("Playback").into_iter().find(|(g, _, _)| g == "Edit").unwrap().2;
        let lines = app.cached_view_lines("Playback", "Edit", &edit_rows);
        let copy_li = lines.iter().position(|l| matches!(l, Line::Heading { label, .. } if label == "Copy")).expect("Copy heading");
        let (end_li, cf) = crate::pages::checklists::copy_form_block(&lines, &edit_rows, copy_li, app.schema.camera.ui.as_ref()).expect("CopyFormBlock");
        let expected_from_lines: Vec<usize> = lines[copy_li + 1..end_li].iter().filter_map(|l| match l {
            Line::Row { index, .. } => Some(*index),
            _ => None,
        }).collect();
        assert_eq!(cf.visible_rows(), expected_from_lines, "CopyFormBlock row order must match lines/row_at verbatim");

        // 3. Synthetic reorder: placing Still Images/Movies before Target Group in `lines` must be preserved verbatim (no hardcoded slot order).
        let mut swapped = lines[copy_li..end_li].to_vec();
        let row_positions: Vec<usize> = swapped.iter().enumerate()
            .filter_map(|(i, l)| matches!(l, Line::Row { .. }).then_some(i))
            .collect();
        swapped.swap(row_positions[0], row_positions[1]);
        let (_, cf_swapped) = crate::pages::checklists::copy_form_block(&swapped, &edit_rows, 0, app.schema.camera.ui.as_ref()).expect("reordered CopyFormBlock");
        let expected_swapped: Vec<usize> = swapped[1..].iter().filter_map(|l| match l {
            Line::Row { index, .. } => Some(*index),
            _ => None,
        }).collect();
        assert_eq!(cf_swapped.visible_rows(), expected_swapped, "CopyFormBlock must follow definition line order, not hardcoded slots");
        done(&dir, &user);
    }

    #[test]
    fn nav_rail_independent_pins_progressive_collapse_inline_push_and_auto_detail_width() {
        let (mut app, dir, user) = sample_app("mv_sony_nav_rail", None);
        app.recovered.clear();
        let tab0 = app.schema.tabs[0].clone();
        let grp0 = app.tab_groups(&tab0)[0].0.clone();
        app.view = View::Tab(tab0.clone());
        app.group = Some(grp0);
        app.focus = Focus::Items;
        let mut w = Window::new();

        let step = |w: &mut Window, app: &mut App, width: f32, time: f64, events: Vec<egui::Event>| -> egui::FullOutput {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.0))),
                time: Some(time),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let detail_w = |w: &mut Window| -> f32 {
            w.ctx.data_mut(|d| d.get_persisted::<egui::containers::panel::PanelState>(d.get_temp::<egui::Id>(egui::Id::unique("camset_detail_panel_id")).expect("detail_panel_id")))
                .expect("Detail PanelState")
                .outer_rect
                .width()
        };

        // 1. Wide desktop (1480px): both Menu (Tabs) and Subgroups (Groups) default to AutoExpand until explicitly pinned.
        let _ = step(&mut w, &mut app, 1480.0, 1.0, vec![]);
        let _ = step(&mut w, &mut app, 1480.0, 1.05, vec![]);
        assert_eq!(app.tabs_rail_mode(&w.ctx), RailMode::AutoExpand, "1480px desktop should default Menu to AutoExpand");
        assert_eq!(app.groups_rail_mode(&w.ctx), RailMode::AutoExpand, "1480px desktop should default Subgroups to AutoExpand");
        assert!(app.tabs_rail_collapsed(&w.ctx) && app.groups_rail_collapsed(&w.ctx));
        // Pin both open explicitly to verify open-header baseline alignment.
        app.set_tabs_rail_mode(&w.ctx, RailMode::PinnedOpen);
        app.set_groups_rail_mode(&w.ctx, RailMode::PinnedOpen);
        let _ = step(&mut w, &mut app, 1480.0, 1.08, vec![]);
        let out_1480 = step(&mut w, &mut app, 1480.0, 1.12, vec![]);
        assert!(!app.tabs_rail_collapsed(&w.ctx));
        assert!(!app.groups_rail_collapsed(&w.ctx));
        let a11y_1480: Vec<(Role, String, egui::Rect)> = out_1480.platform_output.accesskit_update.as_ref()
            .into_iter()
            .flat_map(|u| u.nodes.iter())
            .filter_map(|(_, n)| {
                let lbl = n.label().or(n.value())?.to_string();
                let b = n.bounds()?;
                Some((n.role(), lbl, egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32))))
            })
            .collect();
        let tabs_btn_rc = a11y_1480.iter().find(|(r, l, _)| *r == Role::Button && l.starts_with("Collapse Menu pane")).expect("Menu collapse toggle").2;
        let grp_btn_rc = a11y_1480.iter().find(|(r, l, _)| *r == Role::Button && l.starts_with("Collapse Subgroups pane")).expect("Subgroups collapse toggle").2;
        let tabs_pin_rc = a11y_1480.iter().find(|(r, l, _)| *r == Role::Button && l.starts_with("Unpin Menu pane")).expect("Menu pin toggle").2;
        let grp_pin_rc = a11y_1480.iter().find(|(r, l, _)| *r == Role::Button && l.starts_with("Unpin Subgroups pane")).expect("Subgroups pin toggle").2;
        let menu_hdr_rc = a11y_1480.iter().find(|(_, l, _)| l == "Menu").expect("Menu heading").2;
        assert!((tabs_btn_rc.top() - grp_btn_rc.top()).abs() <= 2.0, "Menu ({tabs_btn_rc:?}) and Subgroups ({grp_btn_rc:?}) collapse toggles must share exact top row baseline");
        assert!((tabs_pin_rc.top() - grp_pin_rc.top()).abs() <= 2.0, "Menu ({tabs_pin_rc:?}) and Subgroups ({grp_pin_rc:?}) pin toggles must share exact top row baseline");
        assert!((tabs_btn_rc.center().y - menu_hdr_rc.center().y).abs() <= 4.0, "Menu collapse toggle ({tabs_btn_rc:?}) and Menu heading ({menu_hdr_rc:?}) share the fixed 24px header row");
        app.prefs.tabs_rail_mode = None;
        app.prefs.groups_rail_mode = None;

        // Unknown old keys are ignored cleanly via `serde(default)` without bespoke aliases (ADR 31).
        let old_prefs: Prefs = serde_json::from_str(r#"{"nav_rail_pinned": false, "tabs_rail_pinned": true, "groups_rail_pinned": false}"#).expect("unknown keys ignored cleanly");
        assert_eq!((old_prefs.tabs_rail_mode, old_prefs.groups_rail_mode), (None, None));

        // 2. Laptop (1280px, 1100..1439px): BOTH Menu and Subgroups default to AutoExpand until pinned.
        let _ = step(&mut w, &mut app, 1280.0, 2.0, vec![]);
        let _ = step(&mut w, &mut app, 1280.0, 2.02, vec![]);
        assert_eq!(app.tabs_rail_mode(&w.ctx), RailMode::AutoExpand, "1280px viewport should default Menu to AutoExpand");
        assert_eq!(app.groups_rail_mode(&w.ctx), RailMode::AutoExpand, "1280px viewport should default Subgroups to AutoExpand");
        app.set_groups_rail_mode(&w.ctx, RailMode::PinnedOpen);
        let _ = step(&mut w, &mut app, 1280.0, 2.04, vec![]);
        let out_1280 = step(&mut w, &mut app, 1280.0, 2.06, vec![]);
        assert_eq!(app.groups_rail_mode(&w.ctx), RailMode::PinnedOpen, "1280px viewport pinned Subgroups open");
        let a11y_1280_rects: Vec<(String, egui::Rect)> = out_1280.platform_output.accesskit_update.as_ref()
            .into_iter()
            .flat_map(|u| u.nodes.iter())
            .filter_map(|(_, n)| {
                if n.role() != Role::Button { return None; }
                let lbl = n.label()?.to_string();
                let b = n.bounds()?;
                Some((lbl, egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32))))
            })
            .collect();
        let tabs_1280_rc = a11y_1280_rects.iter().find(|(l, _)| l.starts_with("Expand & pin Menu pane open")).expect("collapsed Menu toggle").1;
        let grp_1280_rc = a11y_1280_rects.iter().find(|(l, _)| l.starts_with("Collapse Subgroups pane")).expect("open Subgroups toggle").1;
        assert!((tabs_1280_rc.top() - grp_1280_rc.top()).abs() <= 2.0, "Collapsed Menu toggle ({tabs_1280_rc:?}) and open Subgroups toggle ({grp_1280_rc:?}) must align at identical height");
        let w_detail_tabs_collapsed = detail_w(&mut w);

        // Toggling Menu open at 1280px persists PinnedOpen and auto-adjusts Detail width down (since detail_width is None).
        app.toggle_tabs_rail(&w.ctx);
        assert_eq!(app.prefs.tabs_rail_mode, Some(RailMode::PinnedOpen));
        let _ = step(&mut w, &mut app, 1280.0, 2.1, vec![]);
        let _ = step(&mut w, &mut app, 1280.0, 2.15, vec![]);
        let w_detail_both_open = detail_w(&mut w);
        assert!(
            w_detail_tabs_collapsed > w_detail_both_open + 40.0,
            "Detail should widen automatically when Menu collapses: collapsed={w_detail_tabs_collapsed:.1}, open={w_detail_both_open:.1}"
        );

        // A user-dragged Detail width is NEVER overridden when toggling rails.
        app.prefs.detail_width = Some(370.0);
        w.ctx.data_mut(|d| {
            if let Some(did) = d.get_temp::<egui::Id>(egui::Id::unique("camset_detail_panel_id")) { d.remove::<egui::containers::panel::PanelState>(did); }
        });
        let _ = step(&mut w, &mut app, 1280.0, 2.2, vec![]);
        let _ = step(&mut w, &mut app, 1280.0, 2.25, vec![]);
        let w_manual_before = detail_w(&mut w);
        app.toggle_tabs_rail(&w.ctx);
        let _ = step(&mut w, &mut app, 1280.0, 2.3, vec![]);
        let _ = step(&mut w, &mut app, 1280.0, 2.35, vec![]);
        let w_manual_after = detail_w(&mut w);
        assert!(
            (w_manual_after - w_manual_before).abs() <= 2.0,
            "Manual Detail width must be preserved across rail toggles: {w_manual_before:.1} -> {w_manual_after:.1}"
        );
        app.prefs.detail_width = None;
        app.prefs.tabs_rail_mode = None;
        app.prefs.groups_rail_mode = None;

        // 3. Narrow (1024px < 1100px): BOTH Menu and Subgroups default to AutoExpand; explicitly test PinnedCollapsed too.
        let _ = step(&mut w, &mut app, 1024.0, 3.0, vec![]);
        let _ = step(&mut w, &mut app, 1024.0, 3.05, vec![]);
        assert_eq!(app.tabs_rail_mode(&w.ctx), RailMode::AutoExpand, "1024px should default Menu to AutoExpand");
        assert_eq!(app.groups_rail_mode(&w.ctx), RailMode::AutoExpand, "1024px should default Subgroups to AutoExpand");
        assert!(app.tabs_rail_collapsed(&w.ctx) && app.groups_rail_collapsed(&w.ctx));
        app.set_tabs_rail_mode(&w.ctx, RailMode::PinnedCollapsed);
        app.set_groups_rail_mode(&w.ctx, RailMode::PinnedCollapsed);
        let _ = step(&mut w, &mut app, 1024.0, 3.08, vec![]);
        let key_ev = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = step(&mut w, &mut app, 1024.0, 3.1, vec![key_ev(egui::Key::ArrowLeft)]);
        let _ = step(&mut w, &mut app, 1024.0, 3.15, vec![]);
        assert_eq!(app.focus, Focus::Groups);
        assert!(!app.groups_flyout_open(&w.ctx) && !app.tabs_flyout_open(&w.ctx), "PinnedCollapsed must never pop wide on ArrowLeft");
        let _ = step(&mut w, &mut app, 1024.0, 3.2, vec![key_ev(egui::Key::ArrowLeft)]);
        let _ = step(&mut w, &mut app, 1024.0, 3.25, vec![]);
        assert_eq!(app.focus, Focus::Tabs);
        assert!(!app.tabs_flyout_open(&w.ctx), "PinnedCollapsed Menu must never pop wide on ArrowLeft");
        let _ = step(&mut w, &mut app, 1024.0, 3.3, vec![key_ev(egui::Key::Escape)]);
        let _ = step(&mut w, &mut app, 1024.0, 3.35, vec![]);
        let tabs_center_col = app.nav_rail.tabs_rect.expect("tabs_rect").center();
        let outside = egui::pos2(700.0, 400.0);
        let _ = step(&mut w, &mut app, 1024.0, 3.4, vec![egui::Event::PointerMoved(tabs_center_col)]);
        let _ = step(&mut w, &mut app, 1024.0, 3.7, vec![egui::Event::PointerMoved(tabs_center_col)]);
        assert!(!app.tabs_flyout_open(&w.ctx), "PinnedCollapsed must never pop wide on hover");
        let _ = step(&mut w, &mut app, 1024.0, 3.75, vec![egui::Event::PointerMoved(outside)]);

        // 4. AutoExpand ("Expandable flyout"): ArrowLeft and >=200ms hover open zero-shift floating flyout overlays
        //    without shifting Detail width (<= 1.0 px), closing on Escape or >=250ms pointer exit.
        app.set_tabs_rail_mode(&w.ctx, RailMode::AutoExpand);
        app.set_groups_rail_mode(&w.ctx, RailMode::AutoExpand);
        let _ = step(&mut w, &mut app, 1024.0, 4.0, vec![]);
        let w_detail_before_fly = detail_w(&mut w);
        let _ = step(&mut w, &mut app, 1024.0, 4.05, vec![key_ev(egui::Key::ArrowLeft)]);
        let out_grp = step(&mut w, &mut app, 1024.0, 4.10, vec![]);
        assert_eq!(app.focus, Focus::Groups);
        assert!(app.groups_flyout_open(&w.ctx), "AutoExpand ArrowLeft into Groups opens groups_flyout");
        assert!(!app.tabs_flyout_open(&w.ctx), "Tabs stays compact while keyboard-focused in Groups");
        assert!((detail_w(&mut w) - w_detail_before_fly).abs() <= 1.0, "AutoExpand Groups flyout must not shift Detail width");
        let a11y_grp: Vec<String> = out_grp.platform_output.accesskit_update.as_ref()
            .into_iter()
            .flat_map(|u| u.nodes.iter())
            .filter_map(|(_, n)| (n.role() == Role::Button).then(|| n.label().map(str::to_string)).flatten())
            .collect();
        assert!(a11y_grp.iter().any(|l| l.starts_with("Pin Subgroups pane open")), "AutoExpand Groups flyout header exposes Pin toggle: {a11y_grp:?}");

        let _ = step(&mut w, &mut app, 1024.0, 4.15, vec![key_ev(egui::Key::ArrowLeft)]);
        let _ = step(&mut w, &mut app, 1024.0, 4.20, vec![]);
        assert_eq!(app.focus, Focus::Tabs);
        assert!(app.tabs_flyout_open(&w.ctx), "AutoExpand ArrowLeft into Tabs opens tabs_flyout");
        assert!(app.groups_flyout_open(&w.ctx), "AutoExpand Menu holds Subgroups open side-by-side");
        let tf_kbd = app.nav_rail.tabs_flyout_rect.expect("tabs_flyout_rect");
        let gf_kbd = app.nav_rail.groups_flyout_rect.expect("groups_flyout_rect");
        assert!(gf_kbd.left() >= tf_kbd.right() - 1.0, "Subgroups flyout must sit beside Menu, not under it: {tf_kbd:?} vs {gf_kbd:?}");
        assert!((detail_w(&mut w) - w_detail_before_fly).abs() <= 1.0, "AutoExpand Tabs flyout must not shift Detail width");

        let _ = step(&mut w, &mut app, 1024.0, 4.22, vec![key_ev(egui::Key::ArrowRight)]);
        let _ = step(&mut w, &mut app, 1024.0, 4.24, vec![]);
        assert_eq!(app.focus, Focus::Groups);
        assert!(!app.tabs_flyout_open(&w.ctx) && app.groups_flyout_open(&w.ctx), "ArrowRight from Menu to Subgroups steps to Level 2");

        let _ = step(&mut w, &mut app, 1024.0, 4.25, vec![key_ev(egui::Key::Escape)]);
        let _ = step(&mut w, &mut app, 1024.0, 4.30, vec![]);
        assert_eq!(app.focus, Focus::Items);
        assert!(!app.tabs_flyout_open(&w.ctx) && !app.groups_flyout_open(&w.ctx), "Escape closes flyouts and returns to Items");

        // 4b. Hover >= 200 ms on Tabs opens both Menu and Subgroups side-by-side; sliding into Subgroups holds both open; exit >= 250 ms closes both.
        let tabs_center = app.nav_rail.tabs_rect.expect("tabs_rect").center();
        let groups_center = app.nav_rail.groups_rect.expect("groups_rect").center();
        let _ = step(&mut w, &mut app, 1024.0, 5.00, vec![egui::Event::PointerMoved(tabs_center)]);
        let _ = step(&mut w, &mut app, 1024.0, 5.10, vec![egui::Event::PointerMoved(tabs_center)]);
        assert!(!app.tabs_flyout_open(&w.ctx), "hover < 200ms must not open Tabs flyout");
        let _ = step(&mut w, &mut app, 1024.0, 5.25, vec![egui::Event::PointerMoved(tabs_center)]);
        let _ = step(&mut w, &mut app, 1024.0, 5.26, vec![egui::Event::PointerMoved(tabs_center)]);
        assert!(app.tabs_flyout_open(&w.ctx) && app.groups_flyout_open(&w.ctx), "hover >= 200ms on Tabs opens Menu and Subgroups side-by-side");
        let tf_hov = app.nav_rail.tabs_flyout_rect.expect("tabs_flyout_rect");
        let gf_hov = app.nav_rail.groups_flyout_rect.expect("groups_flyout_rect");
        assert!(gf_hov.left() >= tf_hov.right() - 1.0, "Hover Subgroups flyout must sit beside Menu: {tf_hov:?} vs {gf_hov:?}");
        assert!((detail_w(&mut w) - w_detail_before_fly).abs() <= 1.0, "Hover Tabs flyout must not shift Detail width");
        let _ = step(&mut w, &mut app, 1024.0, 5.30, vec![egui::Event::PointerMoved(gf_hov.center())]);
        let _ = step(&mut w, &mut app, 1024.0, 5.65, vec![egui::Event::PointerMoved(gf_hov.center())]);
        assert!(app.tabs_flyout_open(&w.ctx) && app.groups_flyout_open(&w.ctx), "Sliding pointer into Subgroups holds Menu open beside it");
        let _ = step(&mut w, &mut app, 1024.0, 5.70, vec![egui::Event::PointerMoved(outside)]);
        let _ = step(&mut w, &mut app, 1024.0, 6.00, vec![egui::Event::PointerMoved(outside)]);
        let _ = step(&mut w, &mut app, 1024.0, 6.01, vec![egui::Event::PointerMoved(outside)]);
        assert!(!app.tabs_flyout_open(&w.ctx) && !app.groups_flyout_open(&w.ctx), "moving off Tabs/Subgroups >= 250ms closes flyouts");

        let _ = step(&mut w, &mut app, 1024.0, 6.10, vec![egui::Event::PointerMoved(groups_center)]);
        let _ = step(&mut w, &mut app, 1024.0, 6.35, vec![egui::Event::PointerMoved(groups_center)]);
        let _ = step(&mut w, &mut app, 1024.0, 6.36, vec![egui::Event::PointerMoved(groups_center)]);
        assert!(app.groups_flyout_open(&w.ctx), "hover >= 200ms opens Groups flyout");
        assert!(!app.tabs_flyout_open(&w.ctx), "hovering Groups alone leaves Tabs compact");
        let _ = step(&mut w, &mut app, 1024.0, 6.40, vec![egui::Event::PointerMoved(outside)]);
        let _ = step(&mut w, &mut app, 1024.0, 6.70, vec![egui::Event::PointerMoved(outside)]);
        let _ = step(&mut w, &mut app, 1024.0, 6.71, vec![egui::Event::PointerMoved(outside)]);
        assert!(!app.groups_flyout_open(&w.ctx), "moving off Groups >= 250ms closes flyout");

        // 4c. Tabs=AutoExpand + Groups=PinnedOpen projects Subgroups beside Menu flyout without covering it or shifting Detail.
        app.set_tabs_rail_mode(&w.ctx, RailMode::AutoExpand);
        app.set_groups_rail_mode(&w.ctx, RailMode::PinnedOpen);
        let _ = step(&mut w, &mut app, 1024.0, 7.00, vec![]);
        let w_detail_pinned = detail_w(&mut w);
        let tabs_center_pin = app.nav_rail.tabs_rect.expect("tabs_rect").center();
        let _ = step(&mut w, &mut app, 1024.0, 7.05, vec![egui::Event::PointerMoved(tabs_center_pin)]);
        let _ = step(&mut w, &mut app, 1024.0, 7.30, vec![egui::Event::PointerMoved(tabs_center_pin)]);
        let _ = step(&mut w, &mut app, 1024.0, 7.31, vec![egui::Event::PointerMoved(tabs_center_pin)]);
        assert!(app.tabs_flyout_open(&w.ctx));
        let tf_p = app.nav_rail.tabs_flyout_rect.expect("tabs_flyout_rect");
        let gf_p = app.nav_rail.groups_flyout_rect.expect("groups_flyout_rect for pinned Subgroups");
        assert!(gf_p.left() >= tf_p.right() - 1.0, "Pinned Subgroups must project beside Menu flyout: {tf_p:?} vs {gf_p:?}");
        assert!((detail_w(&mut w) - w_detail_pinned).abs() <= 1.0, "Projected pinned Subgroups must not shift Detail width");
        let _ = step(&mut w, &mut app, 1024.0, 7.35, vec![egui::Event::PointerMoved(outside)]);
        let _ = step(&mut w, &mut app, 1024.0, 7.65, vec![egui::Event::PointerMoved(outside)]);
        let _ = step(&mut w, &mut app, 1024.0, 7.66, vec![egui::Event::PointerMoved(outside)]);

        // 5. Independent PinnedOpen on Groups vs Tabs, and reset_display_and_layout restores both to None.
        app.set_tabs_rail_mode(&w.ctx, RailMode::PinnedCollapsed);
        app.set_groups_rail_mode(&w.ctx, RailMode::PinnedOpen);
        assert_eq!((app.prefs.tabs_rail_mode, app.prefs.groups_rail_mode), (Some(RailMode::PinnedCollapsed), Some(RailMode::PinnedOpen)));
        assert!(app.tabs_rail_collapsed(&w.ctx) && !app.groups_rail_collapsed(&w.ctx));
        app.toggle_groups_rail(&w.ctx);
        assert!(app.tabs_rail_collapsed(&w.ctx) && app.groups_rail_collapsed(&w.ctx));
        app.toggle_tabs_rail(&w.ctx);
        assert_eq!(app.prefs.tabs_rail_mode, Some(RailMode::PinnedOpen));
        assert!(!app.tabs_rail_collapsed(&w.ctx) && app.groups_rail_collapsed(&w.ctx), "Menu and Subgroups rail modes stay independent");
        app.prefs.reset_display_and_layout();
        assert_eq!((app.prefs.tabs_rail_mode, app.prefs.groups_rail_mode), (None, None));
        done(&dir, &user);
    }

    #[test]
    fn main_tiles_col_span_pages_and_2d_arrow_navigation() {
        use crate::pages::main_page::{layout_main_tiles, step_main_tile, MainNavDir};
        let (mut app, dir, user) = sample_app("main_col_span_2d", None);
        let sets = app.schema.camera.main_tiles.clone().unwrap().0;

        // 1. Stills layout: Row 0 (4x1), Row 1 (2+2: Format | Image Quality Settings), Row 2 (4x1), Row 3 (4x1), Row 4 (1)
        let stills = &sets[0].tiles;
        let sl = layout_main_tiles(stills);
        assert_eq!(sl.pages.len(), 1);
        assert_eq!(sl.pages[0].name, None);
        assert_eq!(sl.pages[0].rows, vec![vec![0, 1, 2, 3], vec![4, 5], vec![6, 7, 8, 9], vec![10, 11, 12, 13], vec![14]]);
        // Down from ISO (col 3) lands on Image Quality Settings (col 2..4); Up from Format (col 0..2) lands on Shutter Speed (col 0..1)
        assert_eq!(step_main_tile(stills, Some(3), MainNavDir::Down), Some(5));
        assert_eq!(step_main_tile(stills, Some(4), MainNavDir::Down), Some(6));
        assert_eq!(step_main_tile(stills, Some(5), MainNavDir::Down), Some(8));
        assert_eq!(step_main_tile(stills, Some(5), MainNavDir::Left), Some(4));
        assert_eq!(step_main_tile(stills, Some(4), MainNavDir::Left), None);

        // 2. Movie layout: Main1 (5 rows) + Main2 (3 rows), and Down from Main1 Row 4 Audio Rec Level (col 2..4) crosses into Main2 Row 0 Format (col 2..4)
        let movie = &sets[1].tiles;
        let ml = layout_main_tiles(movie);
        assert_eq!(ml.pages.len(), 2);
        assert_eq!(ml.pages[0].name.as_deref(), Some("Main1"));
        assert_eq!(ml.pages[1].name.as_deref(), Some("Main2"));
        assert_eq!(ml.pages[0].rows.len(), 5);
        assert_eq!(ml.pages[1].rows.len(), 3);
        assert_eq!(step_main_tile(movie, Some(12), MainNavDir::Down), Some(15));
        assert_eq!(step_main_tile(movie, Some(15), MainNavDir::Up), Some(12));
        // Down from Main2 Row 0 Format (col 2..4) lands on File Settings (col 1..3, overlap 1) or Shoot Mode (col 3..4, overlap 1); midpoint of [2..4] is 3, closest is File Settings [1..3] (mid 2) vs Shoot Mode [3..4] (mid 3.5 -> dist 1 < dist 2)
        assert_eq!(step_main_tile(movie, Some(15), MainNavDir::Down), Some(18));

        // 3. Desktop Main view renders both Main1 and Main2 headings in Movie and S&Q/Time-lapse buttons in S&Q menu
        app.view = View::Main;
        app.set_menu("Movie");
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        assert!(said.iter().any(|(_, _, l, _)| l == "Main1"), "Movie Main shows Main1 heading");
        assert!(said.iter().any(|(_, _, l, _)| l == "Main2"), "Movie Main shows Main2 heading");

        app.set_menu("S&Q");
        let (at, choices) = app.main_tile_choices();
        assert_eq!(choices, vec![2, 3]);
        assert_eq!(at, 2);
        let (_, said) = w.settle(&mut app);
        assert!(!buttons(&said, "S&Q").is_empty() && !buttons(&said, "Time-lapse").is_empty());
        done(&dir, &user);
    }

    #[test]
    fn shoot_mode_visible_and_drive_mode_limit_camera_ordered_across_all_definitions() {
        use crate::pages::menu_view::CustomBlock;
        let (mut app, dir, user) = sample_app("shoot_mode_and_dml_corpus", None);
        let dml_rank = |lbl: &str| -> usize {
            let low = lbl.trim().to_ascii_lowercase();
            if low.contains("single shooting") || low.contains("1 image shooting") { 0 }
            else if low.contains("hi+") || low.contains("hi plus") { 1 }
            else if low.ends_with(": hi") || low.ends_with(" hi") { 2 }
            else if low.ends_with(": mid") || low.ends_with(" mid") { 3 }
            else if low.ends_with(": lo") || low.ends_with(" lo") { 4 }
            else if low == "continuous shooting" || low == "cont. shooting" { 5 }
            else if low.contains("speed priority") || low.contains("spd priority") { 6 }
            else if (low.contains("self-timer") && low.contains("cont")) || low.contains("cont. self timer") { 9 }
            else if low.contains("self-timer") || low.contains("self timer") { 8 }
            else if low.contains("cont. bracket") { 10 }
            else if low.contains("single bracket") || low.contains("bracket single") { 11 }
            else if low.contains("focus bracket") { 12 }
            else if low.contains("wb bracket") || low.contains("white balance bracket") { 13 }
            else if low.contains("dro") && low.contains("bracket") { 14 }
            else { 99 }
        };

        // 1. Desktop UI renders "Shoot Mode" in Shooting > Shooting Mode across Still, Movie, and S&Q on ILCE-1M2.
        app.select(Some(View::Tab("Shooting".into())), Some("Shooting Mode".into()), None);
        let mut w = Window::new();
        for menu_name in ["Still", "Movie", "S&Q"] {
            app.set_menu(menu_name);
            let (drawn, _) = w.settle(&mut app);
            assert!(
                drawn.iter().any(|t| t == "Shoot Mode" || t.ends_with(" Shoot Mode")),
                "ILCE-1M2 {menu_name}: expected Shoot Mode visible in Shooting > Shooting Mode, got: {drawn:?}"
            );
        }

        // 2. Corpus sweep across all 16 shipped definitions: Shoot Mode is present & non-internal in every camera menu,
        //    and Drive Mode Limit checklist items match the camera's exact top-to-bottom sequence.
        let samples: Vec<(String, String)> = app.defs.samples().into_iter().map(|(i, _)| {
            let d = &app.defs.list[i];
            (d.model.clone(), d.firmware().to_string())
        }).collect();
        assert!(samples.len() >= 16 && samples.len() == app.defs.list.len());
        for (model, fw) in samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(&model, &fw);
            let is_partial_no_draft = app.schema.is_mixed_draft() && !app.schema.has_unverified_draft();
            let menu_names: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
            for m in &menu_names {
                app.set_menu(m);
                let groups = app.tab_groups("Shooting");
                let Some((_, _, sm_rows)) = groups.iter().find(|(n, _, _)| n == "Shooting Mode") else {
                    assert!(is_partial_no_draft && m != "Still", "{tag} ({m}): missing Shooting Mode group");
                    continue;
                };
                let has_any_shoot_mode_setting = app.schema.settings.iter().any(|s| {
                    s.row == ["Shoot Mode"] && (s.row_menus.is_empty() || s.row_menus.iter().any(|rm| rm == m))
                });
                let has_visible_shoot_mode = sm_rows
                    .iter()
                    .any(|r| r[0].row == ["Shoot Mode"] && !app.is_internal_mode_row(&r[0], 0));
                assert!(
                    has_visible_shoot_mode || (is_partial_no_draft && !has_any_shoot_mode_setting),
                    "{tag} ({m}): Shoot Mode missing or marked internal in Shooting > Shooting Mode"
                );
            }

            app.set_menu("Still");
            let groups = app.tab_groups("Shooting");
            if let Some((_, _, dm_rows)) = groups.iter().find(|(n, _, _)| n == "Drive Mode") {
                let lines = app.view_lines("Shooting", "Drive Mode", dm_rows);
                let def_names: Vec<String> = dm_rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                for li in 0..lines.len() {
                    if let Some(entry) = crate::pages::menu_view::detect_custom_entry(&lines, dm_rows, &def_names, None, li, app.schema.camera.ui.as_ref()) {
                        if entry.label == "Drive Mode Limit" {
                            if let CustomBlock::Checklist(_, chk) = entry.block {
                                let labels: Vec<String> = chk.items.iter().map(|it| it.label.clone()).collect();
                                let ranks: Vec<usize> = labels.iter().map(|l| dml_rank(l)).collect();
                                assert!(
                                    ranks.iter().all(|&r| r < 99),
                                    "{tag}: unrecognized Drive Mode Limit item in {labels:?}"
                                );
                                for pair in ranks.windows(2) {
                                    assert!(
                                        pair[0] <= pair[1],
                                        "{tag}: Drive Mode Limit out of camera order: {labels:?} (ranks={ranks:?})"
                                    );
                                }
                                if model == "ILCE-1M2" || model == "ILCE-7M5" {
                                    assert_eq!(ranks, vec![0, 1, 2, 3, 4, 8, 9, 10, 11, 12, 13, 14], "{tag}: {labels:?}");
                                }
                            }
                        }
                    }
                }
            }
        }
        done(&dir, &user);
    }

    #[test]
    fn subject_recognition_expanded_arrow_down_continues_through_animal_without_wrapping_up() {
        // 1. With declarative `camera.ui`, `Recognition Target` is a single Master–Detail row in the middle pane
        //    and renders its multi-target sections in the right Detail pane without leaking `Animal`/`Bird` into Items.
        let (mut md_app, md_dir, md_user) = sample_app("mv_subj_recog_md", None);
        md_app.set_menu("Still");
        md_app.select(Some(View::Tab("Focus".into())), Some("Subject Recognition".into()), None);
        let md_groups = md_app.tab_groups("Focus");
        let (_, _, md_rows) = md_groups.iter().find(|(n, _, _)| n == "Subject Recognition").unwrap();
        let md_lines = md_app.view_lines("Focus", "Subject Recognition", md_rows);
        let rt_fid = md_lines.iter().enumerate().find_map(|(li, l)| {
            menu_rows::own_row_fold_id(&md_lines, md_rows, li)
                .filter(|fid| fid.first().map(String::as_str) == Some("Recognition Target") || matches!(l, Line::Row { index, .. } if md_rows[*index][0].row == ["Recognition Target"]))
        }).expect("Recognition Target fold_id");
        md_app.item = None;
        md_app.item_key = None;
        md_app.item_head = Some(rt_fid);
        md_app.focus = crate::window::keys::Focus::Items;
        let mut md_w = Window::new();
        let md_out = settle_check_clashes(&mut md_w, &mut md_app, egui::vec2(1280.0, 900.0), "Recognition Target right pane");
        let ClippedShapes { txts: md_txts, .. } = walk_clipped_shapes(&md_out.shapes);
        assert!(md_txts.iter().any(|t| t.text == "Tracking Shift Range"), "right Detail pane must render Tracking Shift Range");
        assert!(!md_txts.iter().any(|t| t.text.starts_with("⏷ ") || t.text.starts_with("⏵ ")), "middle pane must have zero inline folding carets: {:?}", md_txts.iter().map(|t| &t.text).collect::<Vec<_>>());
        done(&md_dir, &md_user);

        // 2. Fallback inline tree-folding mode (`camera.ui = None`) preserves monotonic ArrowDown across `also_rows` branches.
        let (mut app, dir, user) = sample_app("mv_subj_recog_also_rows", None);
        app.schema.camera.ui = None;
        app.set_menu("Still");
        app.select(Some(View::Tab("Focus".into())), Some("Subject Recognition".into()), None);
        app.fold_all(false);

        let groups = app.tab_groups("Focus");
        let (_, _, rows) = groups
            .iter()
            .find(|(n, _, _)| n == "Subject Recognition")
            .expect("Subject Recognition group");
        let lines = app.view_lines("Focus", "Subject Recognition", rows);

        let (animal_li, animal_fold_id) = lines
            .iter()
            .enumerate()
            .find_map(|(li, l)| match l {
                Line::Heading { path, at, .. } if path == &["Recognition Target", "Animal"] => {
                    Some((li, menu_rows::fold_id(path, at)))
                }
                _ => None,
            })
            .expect("Recognition Target > Animal heading");
        let (bird_li, bird_fold_id) = lines
            .iter()
            .enumerate()
            .find_map(|(li, l)| match l {
                Line::Heading { path, at, .. } if path == &["Recognition Target", "Bird"] => {
                    Some((li, menu_rows::fold_id(path, at)))
                }
                _ => None,
            })
            .expect("Recognition Target > Bird heading");
        assert!(bird_li > animal_li);

        // Start focused on the `Recognition Target > Animal` heading with all branches expanded.
        app.item = None;
        app.item_key = None;
        app.item_line = None;
        app.item_head = Some(animal_fold_id);
        app.focus = crate::window::keys::Focus::Items;

        let mut w = Window::new();
        let _ = w.settle(&mut app);

        // First ArrowDown enters `Animal > Tracking Shift Range` (line index strictly inside Animal..Bird, not Auto or Animal/Bird).
        w.key(&mut app, egui::Key::ArrowDown, false);
        let (_, said_tsr) = w.settle(&mut app);
        let tsr_li = app.item_line.expect("item_line tracked on Animal > Tracking Shift Range");
        assert_eq!(app.item.as_deref(), Some("Tracking Shift Range"));
        assert!(
            tsr_li > animal_li && tsr_li < bird_li,
            "expected Tracking Shift Range under Animal ({animal_li}..{bird_li}), got line {tsr_li}"
        );
        // Only the active branch's Tracking Shift Range row is marked selected/toggled in the UI.
        let toggled_tsr = said_tsr
            .iter()
            .filter(|(_, r, l, tog)| *r == Role::Button && l == "Tracking Shift Range" && *tog == Some(Toggled::True))
            .count();
        assert_eq!(toggled_tsr, 1, "only one Tracking Shift Range copy should be highlighted as selected");

        // Keep pressing ArrowDown all the way through Animal's items and sub-checklist until we reach `Bird`.
        let mut prev_pos = tsr_li;
        let mut reached_bird = false;
        for step in 0..16 {
            w.key(&mut app, egui::Key::ArrowDown, false);
            let _ = w.settle(&mut app);
            if app.item_head.as_ref() == Some(&bird_fold_id) {
                reached_bird = true;
                break;
            }
            if let Some(li) = app.item_line {
                assert!(
                    li > animal_li && li < bird_li && li > prev_pos,
                    "step {step}: ArrowDown wrapped or jumped out of Animal ({animal_li}..{bird_li}); prev={prev_pos}, now={li}, item={:?}",
                    app.item
                );
                prev_pos = li;
            } else if let Some(ref hid) = app.item_head {
                let h_li = lines
                    .iter()
                    .position(|l| matches!(l, Line::Heading { path, at, .. } if menu_rows::fold_id(path, at) == *hid))
                    .expect("heading line index");
                assert!(
                    h_li > animal_li && h_li < bird_li && h_li > prev_pos,
                    "step {step}: heading wrapped out of Animal ({animal_li}..{bird_li}); prev={prev_pos}, now={h_li}, head={hid:?}"
                );
                prev_pos = h_li;
            } else {
                panic!("step {step}: lost both item_line and item_head");
            }
        }
        assert!(reached_bird, "ArrowDown through Animal must continue directly onto Bird heading");

        // Pressing ArrowUp from Bird steps back onto the last item or Master-Detail summary heading under Animal.
        w.key(&mut app, egui::Key::ArrowUp, false);
        let _ = w.settle(&mut app);
        let back_li = if let Some(li) = app.item_line {
            li
        } else if let Some(ref hid) = app.item_head {
            lines
                .iter()
                .position(|l| matches!(l, Line::Heading { path, at, .. } if menu_rows::fold_id(path, at) == *hid))
                .expect("heading line index")
        } else {
            panic!("ArrowUp from Bird lost both item_line and item_head");
        };
        assert!(
            back_li > animal_li && back_li < bird_li,
            "ArrowUp from Bird must land inside Animal ({animal_li}..{bird_li}), got {back_li}"
        );

        done(&dir, &user);
    }

    #[test]
    fn camera_submenus_render_single_middle_row_and_open_controls_in_right_detail_pane() {
        let (mut app, dir, user) = sample_app("mv_submenu_right_pane", None);
        app.set_menu("Still");
        app.prefs.flat_list = false;
        let mut w = Window::new();

        // Cont. Shooting Speed in Shooting > Drive Mode: single summary row in middle pane, 4 speed rows in right Detail pane.
        app.select(Some(View::Tab("Shooting".into())), Some("Drive Mode".into()), None);
        let dm_groups = app.tab_groups("Shooting");
        let (_, _, dm_rows) = dm_groups.iter().find(|(g, _, _)| g == "Drive Mode").unwrap();
        let dm_lines = app.view_lines("Shooting", "Drive Mode", dm_rows);
        let css_head = dm_lines.iter().find_map(|l| match l {
            Line::Heading { label, path, at, depth: 0 } if label == "Cont. Shooting Speed" => Some(menu_rows::fold_id(path, at)),
            _ => None,
        }).expect("Cont. Shooting Speed heading");
        app.item = None;
        app.item_key = None;
        app.item_head = Some(css_head);
        app.focus = crate::window::keys::Focus::Items;
        let out = settle_check_clashes(&mut w, &mut app, egui::vec2(1280.0, 900.0), "Cont. Shooting Speed right pane");
        let ClippedShapes { txts, .. } = walk_clipped_shapes(&out.shapes);
        assert!(txts.iter().any(|t| t.text.contains("Hi+")), "right Detail pane must render Hi+ speed row");
        assert!(txts.iter().any(|t| t.text.contains("Lo")), "right Detail pane must render Lo speed row");
        assert!(!txts.iter().any(|t| t.text == "Collapse all" || t.text == "Expand all"), "clean camera layout must not need Collapse/Expand all buttons in Drive Mode");

        // DISP (Screen Disp) Set in Setup > Operation Customize: single summary row in middle pane, Monitor & Finder cycles in right Detail pane.
        app.select(Some(View::Tab("Setup".into())), Some("Operation Customize".into()), None);
        let fm_groups = app.tab_groups("Setup");
        let (_, _, fm_rows) = fm_groups.iter().find(|(g, _, _)| g == "Operation Customize").unwrap();
        let fm_lines = app.view_lines("Setup", "Operation Customize", fm_rows);
        let disp_head = fm_lines.iter().find_map(|l| match l {
            Line::Heading { label, path, at, depth: 0 } if label == "DISP (Screen Disp) Set" => Some(menu_rows::fold_id(path, at)),
            _ => None,
        }).expect("DISP (Screen Disp) Set heading");
        app.item = None;
        app.item_key = None;
        app.item_head = Some(disp_head);
        let out_disp = settle_check_clashes(&mut w, &mut app, egui::vec2(1280.0, 900.0), "DISP (Screen Disp) Set right pane");
        let ClippedShapes { txts: disp_txts, .. } = walk_clipped_shapes(&out_disp.shapes);
        assert!(disp_txts.iter().any(|t| t.text == "Monitor"), "right Detail pane must render Monitor section");
        assert!(disp_txts.iter().any(|t| t.text == "Finder"), "right Detail pane must render Finder section");

        done(&dir, &user);
    }

    #[test]
    fn main_shoot_mode_renders_camera_badges_and_mr_recall_across_all_16_cameras() {
        let (mut app, dir, user) = sample_app("mv_main_shoot_mode_mr", None);
        app.view = View::Main;
        app.set_menu("Still");

        // 1. ILCE-1M2 Live Stills (`global:0x10b6 = 4`, `scalar = false, count = 1`) renders `"M"` (never raw `"4"`),
        //    and switching to Still Memory 1 (`target = 1`) renders `"MR1 P"`, plus interactive MR1–MR3 pills on Main.
        let stills_tiles = app.main_active_tiles();
        let sm_tile = stills_tiles.iter().find(|t| t.caption == "Shoot Mode").expect("Stills Shoot Mode tile");
        assert_eq!(app.tile_text(app.doc.as_ref().unwrap(), 0, sm_tile), "M");
        assert_eq!(app.tile_text(app.doc.as_ref().unwrap(), 1, sm_tile), "MR1 P");

        let mut w = Window::new();
        let (drawn_live, said_live) = w.settle(&mut app);
        assert!(drawn_live.iter().any(|t| t == "M"), "Main Stills Live must draw M badge: {drawn_live:?}");
        assert!(
            !drawn_live.iter().any(|t| t.contains("Memory Recall")),
            "All Main settings must render Shoot Mode as a single clean row with no Memory Recall sub-row: {drawn_live:?}"
        );
        assert!(
            drawn_live.iter().any(|t| t == "(on camera's Mode Dial)"),
            "All Main settings must render dial-locked Shoot Mode explanation inline: {drawn_live:?}"
        );
        assert!(
            drawn_live.iter().any(|t| t == "Setup ›") && !drawn_live.iter().any(|t| t == "Memories ›"),
            "All Main settings must render inline Setup › (and no redundant Memories › button) on Shoot Mode: {drawn_live:?}"
        );
        // Click the Shoot Mode tile -> opens its popover, then click Memory 1 -> switches `app.target` to Still Memory 1 (`1`).
        let sm_tile_btn = said_live
            .iter()
            .find_map(|(_, r, l, _)| (*r == Role::Button && l.starts_with("Shoot Mode:")).then(|| l.clone()))
            .expect("Shoot Mode tile button on Main");
        let (_, said_pop) = w.click(&mut app, &said_live, Role::Button, &sm_tile_btn);
        let mr1_label = said_pop
            .iter()
            .find_map(|(_, r, l, _)| (*r == Role::Button && l.starts_with("Memory 1 · ")).then(|| l.clone()))
            .expect("Memory 1 option in Shoot Mode tile popover");
        let (drawn_mr1, _) = w.click(&mut app, &said_pop, Role::Button, &mr1_label);
        assert_eq!(app.target, 1, "clicking Memory 1 in Shoot Mode popover switches Editing target to section 1");
        assert!(drawn_mr1.iter().any(|t| t == "MR1 P"), "Main Stills Memory 1 must draw MR1 P: {drawn_mr1:?}");
        app.target = 0;

        // 2. Dial-MR body (e.g. ILCE-1_fw4.00): when Live dial position is `5` (`MR1`) and Memory 1 holds `2` (`A`),
        //    Live Main `Shoot Mode` renders `"MR1 A"`.
        app.open_sample_by_camera_now("ILCE-1", "4.00");
        app.set_menu("Still");
        let dial_s = app.schema.settings.iter().find(|s| s.key == "global:0x10b7").unwrap().clone();
        let mem_s = app.schema.settings.iter().find(|s| s.key == "set:0x0b8f").unwrap().clone();
        app.doc.as_mut().unwrap().edited.sections[0].get_mut(dial_s.id).unwrap().put(dial_s.index, 5).unwrap();
        app.doc.as_mut().unwrap().edited.sections[1].get_mut(mem_s.id).unwrap().put(mem_s.index, 2).unwrap();
        let a1_tiles = app.main_active_tiles();
        let a1_sm = a1_tiles.iter().find(|t| t.caption == "Shoot Mode").unwrap();
        assert_eq!(app.tile_text(app.doc.as_ref().unwrap(), 0, a1_sm), "MR1 A");

        // 3. Corpus sweep across all 16 camera definitions, all Main tile sets (Stills, Movie, S&Q, Time-lapse),
        //    and all sections (Live + every Memory slot): Shoot Mode never renders a raw integer or wrong-mode label.
        let allowed_badges = [
            "P", "A", "S", "M", "AUTO", "Flex", "SCN",
            "MR1", "MR2", "MR3", "MR M1", "MR M2", "MR M3", "MR M4",
        ];
        let samples: Vec<(String, String)> = app.defs.samples().into_iter().map(|(i, _)| {
            let d = &app.defs.list[i];
            (d.model.clone(), d.firmware().to_string())
        }).collect();
        for (model, fw) in samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(&model, &fw);
            let n_secs = app.n_sections();
            let sets = app.schema.camera.main_tiles.clone().map(|m| m.0).unwrap_or_default();
            for ts in &sets {
                for tile in &ts.tiles {
                    if !crate::pages::main_page::is_shoot_mode_tile(tile) {
                        continue;
                    }
                    for sec in 0..n_secs {
                        let info = app.shoot_mode_tile_info(app.doc.as_ref().unwrap(), sec, Some(&ts.name), tile);
                        let badge = info.tile_badge.as_str();
                        assert!(
                            !badge.chars().all(|c| c.is_ascii_digit()),
                            "{tag} [{}] sec={sec}: Shoot Mode rendered raw number {badge:?}",
                            ts.name
                        );
                        let core = badge.strip_prefix("S&Q ").unwrap_or(badge);
                        let valid = allowed_badges.contains(&core)
                            || (core.starts_with("MR") && core.split_whitespace().nth(1).is_some_and(|m| allowed_badges.contains(&m)));
                        assert!(
                            valid,
                            "{tag} [{}] sec={sec}: unexpected Shoot Mode badge {badge:?} (full={:?})",
                            ts.name,
                            info.full_mode
                        );
                        if ts.name != "Stills" && sec == 0 {
                            assert_ne!(
                                core, "SCN",
                                "{tag} [{}] Live: Movie/S&Q/Time-lapse Shoot Mode must read its own mode record, not Stills SCN",
                                ts.name
                            );
                        }
                    }
                }
            }
        }

        done(&dir, &user);
    }

    #[test]
    fn main_drive_mode_and_compact_tiles_keep_discriminating_suffixes_across_all_16_cameras() {
        let (mut app, dir, user) = sample_app("mv_main_drive_mode_compact", None);
        app.view = View::Main;
        app.set_menu("Still");

        // 1. ILCE-1M2_fw4.00 Stills `Drive Mode` (`global:0x1486`): all 12 modes render concise camera badges
        //    so Lo / Mid / Hi / Hi+, timers, and brackets are never chopped off at "Continuous Sho…".
        let dm_tile = app
            .main_active_tiles()
            .into_iter()
            .find(|t| t.caption == "Drive Mode")
            .expect("ILCE-1M2 Stills Drive Mode tile");
        let dm_s = app.schema.settings.iter().find(|s| s.key == "global:0x1486").unwrap().clone();
        let expected_a1m2 = [
            (0, "Single"),
            (1, "Cont. Hi+"),
            (2, "Cont. Hi"),
            (3, "Cont. Mid"),
            (4, "Cont. Lo"),
            (9, "Focus BRK"),
        ];
        for (code, want) in expected_a1m2 {
            app.doc.as_mut().unwrap().edited.sections[0]
                .get_mut(dm_s.id)
                .unwrap()
                .put(dm_s.index, code)
                .unwrap();
            let got = app.tile_text(app.doc.as_ref().unwrap(), 0, &dm_tile);
            assert_eq!(got, want, "ILCE-1M2 Drive Mode code {code}");
        }
        for (code, prefix) in [(5, "Timer "), (6, "Timer "), (7, "BRK C"), (8, "BRK S"), (10, "WB BRK"), (11, "DRO BRK")] {
            app.doc.as_mut().unwrap().edited.sections[0]
                .get_mut(dm_s.id)
                .unwrap()
                .put(dm_s.index, code)
                .unwrap();
            let got = app.tile_text(app.doc.as_ref().unwrap(), 0, &dm_tile);
            assert!(got.starts_with(prefix), "ILCE-1M2 Drive Mode code {code}: expected {prefix:?}, got {got:?}");
            assert!(got.chars().count() <= 16, "ILCE-1M2 Drive Mode code {code} badge too long: {got:?}");
        }

        // Verify Desktop Window actually draws `"Cont. Hi+"` on the tile while keeping full label in `All Main settings`.
        app.doc.as_mut().unwrap().edited.sections[0]
            .get_mut(dm_s.id)
            .unwrap()
            .put(dm_s.index, 1)
            .unwrap();
        let (_, hover_hi_plus) = app
            .compact_non_shoot_tile_info(app.doc.as_ref().unwrap(), 0, &dm_tile)
            .expect("Drive Mode compact info");
        assert!(
            hover_hi_plus.contains("Continuous Shooting: Hi+"),
            "Drive Mode hover must explain full Continuous Shooting speed: {hover_hi_plus:?}"
        );
        let mut w = Window::new();
        let (drawn, _) = w.settle(&mut app);
        assert!(drawn.iter().any(|t| t == "Cont. Hi+"), "Main tile must draw Cont. Hi+: {drawn:?}");
        assert!(
            drawn.iter().any(|t| t.contains("Continuous Shooting Hi+")),
            "All Main settings row must retain full option name: {drawn:?}"
        );

        // 2. ILCE-7M5_fw2.00 Stills `Drive Mode` uses `global:0x15ce` so Hi+, Hi, Mid, Lo are all distinct.
        app.open_sample_by_camera_now("ILCE-7M5", "2.00");
        app.set_menu("Still");
        let m5_dm = app
            .main_active_tiles()
            .into_iter()
            .find(|t| t.caption == "Drive Mode")
            .expect("ILCE-7M5 Stills Drive Mode tile");
        assert_eq!(m5_dm.keys, vec!["global:0x15ce".to_string()]);
        let m5_s = app.schema.settings.iter().find(|s| s.key == "global:0x15ce").unwrap().clone();
        for (code, want) in [(0, "Single"), (1, "Cont. Hi+"), (2, "Cont. Hi"), (3, "Cont. Mid"), (4, "Cont. Lo")] {
            app.doc.as_mut().unwrap().edited.sections[0]
                .get_mut(m5_s.id)
                .unwrap()
                .put(m5_s.index, code)
                .unwrap();
            assert_eq!(app.tile_text(app.doc.as_ref().unwrap(), 0, &m5_dm), want, "ILCE-7M5 code {code}");
        }

        // 3. ILME-FX3_fw7.02 resolves `Cont. Shooting` speed from companion `global:0x04b7` (`Drive Mode Cont. Shooting`)
        //    and Movie `Exposure Mode` renders camera badge (`P`, `A`, `S`, `M`, `AUTO`).
        app.open_sample_by_camera_now("ILME-FX3", "7.02");
        app.set_menu("Still");
        let fx3_dm = app
            .main_active_tiles()
            .into_iter()
            .find(|t| t.caption == "Drive Mode")
            .expect("FX3 Stills Drive Mode tile");
        let fx3_primary = app.schema.settings.iter().find(|s| s.key == "global:0x02ae").unwrap().clone();
        let fx3_speed = app.schema.settings.iter().find(|s| s.key == "global:0x04b7").unwrap().clone();
        app.doc.as_mut().unwrap().edited.sections[0]
            .get_mut(fx3_primary.id)
            .unwrap()
            .put(fx3_primary.index, 1)
            .unwrap();
        for (spd_code, want) in [(0, "Cont. Hi+"), (1, "Cont. Hi"), (2, "Cont. Mid"), (3, "Cont. Lo")] {
            app.doc.as_mut().unwrap().edited.sections[0]
                .get_mut(fx3_speed.id)
                .unwrap()
                .put(fx3_speed.index, spd_code)
                .unwrap();
            assert_eq!(app.tile_text(app.doc.as_ref().unwrap(), 0, &fx3_dm), want, "FX3 speed {spd_code}");
        }
        app.set_menu("Movie");
        let fx3_em = app
            .main_active_tiles()
            .into_iter()
            .find(|t| t.caption == "Exposure Mode")
            .expect("FX3 Movie Exposure Mode tile");
        let em_txt = app.tile_text(app.doc.as_ref().unwrap(), 0, &fx3_em);
        assert!(["P", "A", "S", "M", "AUTO", "Flex"].contains(&em_txt.as_str()), "FX3 Movie Exposure Mode badge: {em_txt:?}");

        // 4. Declarative `short_labels` checks (`Focus Area`, `RAW File Type`, `White Balance`).
        let ilce1m2 = app.defs.list.iter().find(|d| d.model == "ILCE-1M2").expect("ILCE-1M2 def");
        let short_of = |name: &str, needle: &str| {
            ilce1m2.settings.iter()
                .filter(|s| s.name == name || s.name.contains(name))
                .find_map(|s| {
                    s.values.iter()
                        .find(|(_, l)| l == needle)
                        .and_then(|(v, _)| s.short_label_for(*v))
                })
        };
        assert_eq!(short_of("Focus Area", "Tracking: Spot XS"), Some("Trk Spot XS"));
        assert_eq!(short_of("RAW File Type", "Lossless Comp (S)"), Some("Lossless S"));
        assert_eq!(short_of("White Balance", "Fluor.: Warm White"), Some("Fluor. Warm"));

        // 5. Full 16-camera corpus sweep: every 1-column `Drive Mode`, `Focus Area`, `RAW File Type`, and `White Balance`
        //    tile fits cleanly without truncating discriminating suffixes, and all 4 continuous speeds are distinct.
        let samples: Vec<(String, String)> = app
            .defs
            .samples()
            .into_iter()
            .map(|(i, _)| {
                let d = &app.defs.list[i];
                (d.model.clone(), d.firmware().to_string())
            })
            .collect();
        for (model, fw) in samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(&model, &fw);
            let sets = app.schema.camera.main_tiles.clone().map(|m| m.0).unwrap_or_default();
            for ts in &sets {
                for tile in &ts.tiles {
                    if tile.span() != 1 {
                        continue;
                    }
                    if !matches!(tile.caption.as_str(), "Drive Mode" | "Focus Area" | "RAW File Type" | "White Balance") {
                        continue;
                    }
                    let keys = tile.keys_for(0);
                    if keys.len() != 1 {
                        continue;
                    }
                    let Some(idx) = app.index_of_key(keys[0]) else { continue };
                    let s = app.schema.settings[idx].clone();
                    if s.values.is_empty() {
                        continue;
                    }
                    let has_rec = app.doc.as_ref().unwrap().edited.sections[0].get(s.id).is_some();
                    if !has_rec {
                        continue;
                    }
                    let mut cont_seen = std::collections::BTreeSet::new();
                    for &(code, _) in &s.values {
                        let _ = app.doc.as_mut().unwrap().edited.sections[0]
                            .get_mut(s.id)
                            .unwrap()
                            .put(s.index, code);
                        let badge = app.tile_text(app.doc.as_ref().unwrap(), 0, tile);
                        assert!(
                            badge.chars().count() <= 17,
                            "{tag} [{}] {}: option {code} rendered overly long 1-col badge {badge:?}",
                            ts.name,
                            tile.caption
                        );
                        if tile.caption == "Drive Mode" && badge.starts_with("Cont. ") && badge != "Cont. BRK" && badge != "Cont. Timer" {
                            cont_seen.insert(badge);
                        }
                    }
                    if tile.caption == "Drive Mode" && s.values.iter().any(|(_, l)| l.contains("Hi+")) {
                        let want: std::collections::BTreeSet<String> =
                            ["Cont. Lo", "Cont. Mid", "Cont. Hi", "Cont. Hi+"].into_iter().map(String::from).collect();
                        assert_eq!(cont_seen, want, "{tag} [{}] Drive Mode continuous speed badges must all be distinct", ts.name);
                    }
                }
            }
        }

        done(&dir, &user);
    }

    #[test]
    fn compact_rail_renders_color_tinted_vector_icons_tab_badges_and_breadcrumb() {
        use crate::pages::menu_view::RailIcon;
        let (mut app, dir, user) = sample_app("mv_compact_vector_rail", None);

        // 1. Verify clean-room vector icon mapping + mode-aware Shooting camera icon (Still vs Movie/S&Q) + 6 distinct tab colors.
        app.set_menu("Still");
        assert_eq!(app.tab_rail_icon_and_color(&BarKey::All, "All settings", None).0, RailIcon::Sliders);
        assert_eq!(app.tab_rail_icon_and_color(&BarKey::Main, "Main", None).0, RailIcon::Home);
        assert_eq!(app.tab_rail_icon_and_color(&BarKey::MyMenu, "My Menu", None).0, RailIcon::Star);
        assert_eq!(app.tab_rail_icon_and_color(&BarKey::Tab("Shooting".into()), "Shooting", None).0, RailIcon::CameraStill);
        assert_eq!(app.tab_rail_icon_and_color(&BarKey::Tab("Exposure/Color".into()), "Exposure/Color", None).0, RailIcon::Exposure);
        assert_eq!(app.tab_rail_icon_and_color(&BarKey::Tab("Focus".into()), "Focus", None).0, RailIcon::Focus);
        assert_eq!(app.tab_rail_icon_and_color(&BarKey::Tab("Playback".into()), "Playback", None).0, RailIcon::Playback);
        assert_eq!(app.tab_rail_icon_and_color(&BarKey::Tab("Network".into()), "Network", None).0, RailIcon::Network);
        assert_eq!(app.tab_rail_icon_and_color(&BarKey::Tab("Setup".into()), "Setup", None).0, RailIcon::Setup);

        let distinct_cols: std::collections::HashSet<[u8; 3]> = [
            "Shooting", "Exposure/Color", "Focus", "Playback", "Network", "Setup",
        ]
        .into_iter()
        .map(|t| {
            let c = app.tab_rail_icon_and_color(&BarKey::Tab(t.into()), t, None).1;
            [c.r(), c.g(), c.b()]
        })
        .collect();
        assert_eq!(distinct_cols.len(), 6, "all 6 camera tabs must keep distinct color-tile tints");

        app.set_menu("Movie");
        assert_eq!(
            app.tab_rail_icon_and_color(&BarKey::Tab("Shooting".into()), "Shooting", None).0,
            RailIcon::CameraMovie,
            "Movie menu swaps Shooting rail tile to movie camera icon"
        );
        app.set_menu("Still");

        // 2. Render at 1024px (both Tabs and Groups collapsed) on Focus > Focus Area:
        //    - No legacy 2-letter text abbreviations ("SH", "PB", "NW") drawn
        //    - Accessible icon buttons & numbered subgroup buttons exposed
        //    - Prominent `Focus` › `Focus Area` header breadcrumb rendered in Column 3.
        app.select(Some(View::Tab("Focus".into())), Some("Focus Area".into()), None);
        app.focus = crate::window::keys::Focus::Items;
        let mut w = Window::new();
        let run_1024 = |w: &mut Window, app: &mut App| -> (Vec<String>, Said) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 800.0))),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            let drawn = crate::test_support::texts(&out.shapes);
            let said = out
                .platform_output
                .accesskit_update
                .map(|t| {
                    t.nodes
                        .iter()
                        .filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string(), n.toggled())))
                        .collect()
                })
                .unwrap_or_default();
            (drawn, said)
        };
        let _ = run_1024(&mut w, &mut app);
        let (drawn, said) = run_1024(&mut w, &mut app);
        assert!(app.tabs_rail_collapsed(&w.ctx) && app.groups_rail_collapsed(&w.ctx));
        for legacy in ["SH", "PB", "NW"] {
            assert!(!drawn.iter().any(|t| t == legacy), "legacy text glyph {legacy:?} should be replaced by vector icon");
        }
        assert!(
            said.iter().any(|(_, r, l, _)| *r == Role::Button && l.starts_with("Focus  (")),
            "Focus vector tile button must carry full accessible label: {said:?}"
        );
        assert!(
            said.iter().any(|(_, r, l, _)| *r == Role::Button && l == "2. Focus Area"),
            "Compact Groups rail must expose numbered Focus Area badge button: {said:?}"
        );
        assert!(
            drawn.windows(3).any(|w| w == ["Focus", "›", "Focus Area"]),
            "expected prominent collapsed header breadcrumb Focus › Focus Area: {drawn:?}"
        );

        // 3. Render at 1480px (both Tabs and Groups expanded): expanded panes keep their vector icon tiles and
        //    numbered subgroup badges ("1", "2", ...) beside the full labels.
        let run_1480 = |w: &mut Window, app: &mut App| -> (Vec<String>, Said) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1480.0, 900.0))),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            let drawn = crate::test_support::texts(&out.shapes);
            let said = out
                .platform_output
                .accesskit_update
                .map(|t| {
                    t.nodes
                        .iter()
                        .filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string(), n.toggled())))
                        .collect()
                })
                .unwrap_or_default();
            (drawn, said)
        };
        app.set_tabs_rail_mode(&w.ctx, RailMode::PinnedOpen);
        app.set_groups_rail_mode(&w.ctx, RailMode::PinnedOpen);
        let _ = run_1480(&mut w, &mut app);
        let (drawn_exp, said_exp) = run_1480(&mut w, &mut app);
        assert!(!app.tabs_rail_collapsed(&w.ctx) && !app.groups_rail_collapsed(&w.ctx));
        assert!(
            drawn_exp.iter().any(|t| t == "1") && drawn_exp.iter().any(|t| t == "2"),
            "expanded Groups pane must render numbered subgroup badges 1, 2 beside labels: {drawn_exp:?}"
        );
        assert!(
            said_exp.iter().any(|(_, r, l, _)| *r == Role::Button && l.starts_with("Focus Area  (")),
            "expanded Groups pane keeps full selectable subgroup label: {said_exp:?}"
        );

        done(&dir, &user);
    }

    #[test]
    fn clicking_recording_media_dropdown_in_image_quality_rec_stays_in_place_across_all_dual_slot_cameras() {
        let (mut app, dir, user) = sample_app("iq_rm_stays_in_group", None);
        app.set_menu("Still");
        let rm = app.cached_rec_media_iq().expect("dual-slot sample has Recording Media");
        let slot1_v = rm.values.iter().find_map(|(v, l)| (l == "Slot 1").then_some(*v)).unwrap();
        app.apply(vec![Action::Set(0, rm.slot(), slot1_v)]);
        app.select(Some(View::Tab("Shooting".into())), Some("Image Quality/Rec".into()), None);
        app.fold_all(false);
        let iq_fid = app
            .tab_groups("Shooting")
            .into_iter()
            .find(|(g, _, _)| g == "Image Quality/Rec")
            .and_then(|(_, _, rows)| {
                app.view_lines("Shooting", "Image Quality/Rec", &rows)
                    .into_iter()
                    .find_map(|l| match l {
                        Line::Heading { label, path, at, .. } if label == "Image Quality Settings" => {
                            Some(menu_rows::fold_id(&path, &at))
                        }
                        _ => None,
                    })
            })
            .expect("Image Quality Settings heading");
        app.item = None;
        app.item_key = None;
        app.item_head = Some(iq_fid);
        let mut w = Window::new();
        w.ctx.enable_accesskit();

        let step = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> Vec<(String, Role, egui::Rect)> {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1480.0, 900.0))),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            out.platform_output
                .accesskit_update
                .map(|t| {
                    t.nodes
                        .iter()
                        .filter_map(|(_, n)| {
                            let lbl = n.label().or(n.value())?.to_string();
                            let b = n.bounds()?;
                            let rc = egui::Rect::from_min_max(
                                egui::pos2(b.x0 as f32, b.y0 as f32),
                                egui::pos2(b.x1 as f32, b.y1 as f32),
                            );
                            Some((lbl, n.role(), rc))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let click_at = |w: &mut Window, app: &mut App, pos: egui::Pos2| -> Vec<(String, Role, egui::Rect)> {
            let _ = step(w, app, vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            ]);
            let _ = step(w, app, vec![
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
            ]);
            // Run an extra idle frame so `follow_selection` runs on the settled selection.
            step(w, app, vec![])
        };

        let _ = step(&mut w, &mut app, vec![]);
        let nodes = step(&mut w, &mut app, vec![]);
        let (_, _, rm_lbl_rc) = nodes
            .iter()
            .find(|(l, _, _)| l == "Recording Media:")
            .cloned()
            .expect("Recording Media: label in Shooting > Image Quality/Rec");
        let (_, _, rm_cb_rc) = nodes
            .iter()
            .find(|(_, r, rc)| {
                *r == Role::ComboBox
                    && (rc.center().y - rm_lbl_rc.center().y).abs() <= 16.0
                    && rc.left() >= rm_lbl_rc.right() - 4.0
                    && rc.left() <= rm_lbl_rc.right() + 24.0
            })
            .cloned()
            .unwrap_or_else(|| panic!("Recording Media ComboBox beside {rm_lbl_rc:?}: {nodes:?}"));

        // 1. Clicking the Recording Media dropdown must open the popup in place and keep `Shooting > Image Quality/Rec`.
        let open_nodes = click_at(&mut w, &mut app, rm_cb_rc.center());
        assert_eq!(app.view, View::Tab("Shooting".into()));
        assert_eq!(
            app.group.as_deref(),
            Some("Image Quality/Rec"),
            "clicking Recording Media dropdown must never jump to Shooting > Media"
        );
        assert!(app.item_head.is_some(), "clicking Recording Media dropdown keeps Image Quality Settings open in Detail");

        let (_, _, sort_opt_rc) = open_nodes
            .iter()
            .find(|(l, r, rc)| l == "Sort Recording" && *r == Role::Button && rc.top() >= rm_cb_rc.bottom() - 4.0)
            .cloned()
            .unwrap_or_else(|| panic!("expected open Recording Media popup with Sort Recording option: {open_nodes:?}"));

        // 2. Picking "Sort Recording" from the open dropdown updates Recording Media in place and stays in Image Quality/Rec.
        let after_pick = click_at(&mut w, &mut app, sort_opt_rc.center());
        assert_eq!(app.view, View::Tab("Shooting".into()));
        assert_eq!(
            app.group.as_deref(),
            Some("Image Quality/Rec"),
            "choosing an option from Recording Media dropdown must stay in Shooting > Image Quality/Rec"
        );
        let new_rm_lbl = App::describe(&rm, app.doc.as_ref().and_then(|d| d.value(0, rm.slot())));
        assert_eq!(new_rm_lbl, "Sort Recording");
        assert!(
            after_pick.iter().any(|(l, _, _)| l == "Slot 1") && after_pick.iter().any(|(l, _, _)| l == "Slot 2"),
            "Image Quality Settings grid must switch live to Slot 1 & Slot 2 columns in place"
        );

        // 3. Sweep all 16 shipped definitions: every dual-slot body stays in Image Quality/Rec when Recording Media is picked.
        let samples: Vec<(String, String)> = app
            .defs
            .samples()
            .into_iter()
            .map(|(i, _)| {
                let d = &app.defs.list[i];
                (d.model.clone(), d.firmware().to_string())
            })
            .collect();
        let mut dual_slot_checked = 0usize;
        for (model, fw) in samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(&model, &fw);
            app.show_draft_unlock = false;
            app.show_unchecked = false;
            app.set_menu("Still");
            let Some(rm_cam) = app.cached_rec_media_iq() else { continue };
            let iq_grp = app
                .tab_groups("Shooting")
                .into_iter()
                .map(|(g, _, _)| g)
                .find(|g| g.contains("Image Quality"));
            let Some(iq_grp) = iq_grp else { continue };
            dual_slot_checked += 1;
            app.select(Some(View::Tab("Shooting".into())), Some(iq_grp.clone()), Some((&rm_cam.name, &rm_cam.key)));
            app.follow_selection();
            assert_eq!(
                app.group.as_deref(),
                Some(iq_grp.as_str()),
                "{tag}: inline Recording Media selection redirected away from {iq_grp}"
            );
        }
        assert!(dual_slot_checked >= 10, "expected >= 10 dual-slot definitions checked, got {dual_slot_checked}");

        done(&dir, &user);
    }

    #[test]
    fn custom_panel_inline_controls_stay_in_group_across_all_16_definitions() {
        use crate::pages::menu_view::CustomBlock;
        let (mut app, dir, user) = sample_app("custom_panel_group_anchor_guard", None);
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

        let mut total_panels = 0usize;
        let mut total_picks = 0usize;

        for (model, fw) in &samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(model, fw);
            app.prefs.expert = false;
            app.prefs.flat_list = false;
            app.sync_expert_state();

            let menus: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
            let menu_iter: Vec<Option<String>> = if menus.is_empty() {
                vec![None]
            } else {
                menus.into_iter().map(Some).collect()
            };

            for m_opt in menu_iter {
                if let Some(ref m) = m_opt {
                    app.set_menu(m);
                }
                let tabs = app.menu_tabs();
                for tab in tabs {
                    let groups = app.tab_groups(&tab);
                    for (grp, family, rows) in groups {
                        if family {
                            continue;
                        }
                        let lines = app.cached_view_lines(&tab, &grp, &rows);
                        let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                        let rec_media_iq = app.cached_rec_media_iq();

                        let mut candidate_picks: Vec<(String, String, &'static str)> = Vec::new();
                        let mut li = 0usize;
                        while li < lines.len() {
                            if let Some(entry) = crate::pages::menu_view::detect_custom_entry(&lines, &rows, &def_names, rec_media_iq.as_ref(), li, app.schema.camera.ui.as_ref()) {
                                total_panels += 1;
                                let end_li = entry.block.end_li().max(li + 1);
                                for sub_li in li..end_li {
                                    if let Some(Line::Row { index, .. }) = lines.get(sub_li) {
                                        let s = &rows[*index][0];
                                        candidate_picks.push((s.name.clone(), s.key.clone(), "block_row"));
                                    }
                                }
                                if let CustomBlock::ImageQuality(_, ref iq) = entry.block {
                                    if let Some(ref rm) = iq.rec_media {
                                        candidate_picks.push((rm.name.clone(), rm.key.clone(), "iq_rec_media"));
                                    }
                                    if let Some(jh_idx) = iq.jh_switch_idx {
                                        let s = &rows[jh_idx][0];
                                        candidate_picks.push((s.name.clone(), s.key.clone(), "iq_jpeg_heif"));
                                    }
                                }
                                li = end_li;
                            } else {
                                if let Line::Screen { index, .. } = &lines[li] {
                                    if let Some(row_lbl) = rows[*index][0].row.first().map(String::as_str) {
                                        let orient_keys: Vec<(String, String)> = app
                                            .collect_orientation_rows(row_lbl, 0, false)
                                            .into_iter()
                                            .flat_map(|(_, cols)| cols.into_iter().flatten().map(|x| (x.name.clone(), x.key.clone())).collect::<Vec<_>>())
                                            .collect();
                                        for (oname, okey) in orient_keys {
                                            candidate_picks.push((oname, okey, "orientation_cell"));
                                        }
                                    }
                                }
                                li += 1;
                            }
                        }

                        for (raw_name, raw_key, kind) in candidate_picks {
                            let (rname, rkey) = if rows.iter().any(|r| r[0].key == raw_key && r[0].name == raw_name) {
                                (raw_name, raw_key)
                            } else if let (Some(cur_m), Some(idx)) = (app.menu_shown(), app.index_of_key(&raw_key)) {
                                let shown = app.listed_record(&app.schema.settings[idx], app.target, &cur_m);
                                (shown.name, shown.key)
                            } else {
                                (raw_name, raw_key)
                            };
                            app.select(Some(View::Tab(tab.clone())), Some(grp.clone()), Some((&rname, &rkey)));
                            app.follow_selection();
                            total_picks += 1;
                            assert_eq!(
                                app.view,
                                View::Tab(tab.clone()),
                                "{tag} ({m_opt:?}) {tab} > {grp}: {kind} ({rname} / {rkey}) jumped tab to {:?}",
                                app.view
                            );
                            assert_eq!(
                                app.group.as_deref(),
                                Some(grp.as_str()),
                                "{tag} ({m_opt:?}) {tab} > {grp}: {kind} ({rname} / {rkey}) jumped group to {:?}",
                                app.group
                            );
                        }
                    }
                }
            }
        }
        assert!(total_panels >= 150, "expected >= 150 custom panels swept across corpus, got {total_panels}");
        assert!(total_picks >= 1000, "expected >= 1000 custom-panel control picks verified, got {total_picks}");

        done(&dir, &user);
    }

    #[test]
    fn main_page_dynamically_binds_active_image_quality_and_codec_records_across_all_16_definitions() {
        let (mut app, dir, user) = sample_app("main_dynamic_iq_codec_16_defs", None);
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

        let mut dual_slot_iq_checked = 0usize;
        let mut codec_sets_checked = 0usize;
        let mut all_intra_checked = 0usize;

        let set_val = |app: &mut App, s: &Setting, val: i64| {
            let d = app.doc.as_mut().unwrap();
            let rec = d.edited.sections[0].get_mut(s.id).expect("record in sample section 0");
            rec.put(s.index, val).unwrap();
            d.original = d.edited.clone();
            d.rev += 1;
        };

        for (model, fw) in &samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(model, fw);
            app.prefs.expert = false;
            app.prefs.flat_list = false;
            app.sync_expert_state();

            let main_sets: Vec<(usize, String, Vec<Tile>)> = app
                .schema
                .camera
                .main_tiles
                .as_ref()
                .map(|m| m.0.iter().enumerate().map(|(i, s)| (i, s.name.clone(), s.tiles.clone())).collect())
                .unwrap_or_default();

            // 1. Dual-slot Stills > Main > Image Quality Settings follows Recording Media & File Format (Desktop == Web).
            if let Some((stills_idx, stills_name, stills_tiles)) = main_sets.iter().find(|(_, n, _)| n == "Stills") {
                if let Some(iq_tile) = stills_tiles.iter().find(|t| t.caption == "Image Quality Settings") {
                    if let Some(rm) = app.find_stills_recording_media().cloned() {
                        if let (Some(slot1_v), Some(sort_v)) = (
                            rm.values.iter().find_map(|(v, l)| (l == "Slot 1").then_some(*v)),
                            rm.values.iter().find_map(|(v, l)| (l == "Sort Recording").then_some(*v)),
                        ) {
                            let ff_std = app.schema.settings.iter().find(|s| {
                                !App::expert_only(s)
                                    && s.row.first().map(String::as_str) == Some("Image Quality Settings")
                                    && app.schema.camera.ui.as_ref()
                                        .and_then(|u| u.image_quality.as_ref())
                                        .and_then(|iq| crate::pages::image_quality::iq_row_for_key(iq, &s.key))
                                        .is_some_and(|(r, c)| c == crate::pages::image_quality::IqCol::Standard && r.label.eq_ignore_ascii_case("File Format"))
                            }).cloned();
                            if let Some(ff_std) = ff_std {
                                if let Some(raw_v) = ff_std.values.iter().find_map(|(v, l)| (l == "RAW").then_some(*v)) {
                                    dual_slot_iq_checked += 1;
                                    app.set_menu("Still");
                                    set_val(&mut app, &rm, slot1_v);
                                    set_val(&mut app, &ff_std, raw_v);

                                    let has_raw_std = app.schema.settings.iter().any(|s| {
                                        !App::expert_only(s)
                                            && s.row.first().map(String::as_str) == Some("Image Quality Settings")
                                            && app.schema.camera.ui.as_ref()
                                                .and_then(|u| u.image_quality.as_ref())
                                                .and_then(|iq| crate::pages::image_quality::iq_row_for_key(iq, &s.key))
                                                .is_some_and(|(r, c)| c == crate::pages::image_quality::IqCol::Standard && r.label.eq_ignore_ascii_case("RAW File Type"))
                                    });
                                    let doc = app.doc.as_ref().unwrap();
                                    let (res_s1, _) = app.main_tile_resolved(doc, 0, Some(stills_name), iq_tile);
                                    let lbls_s1: Vec<&str> = res_s1.iter().filter_map(|(_, l)| l.as_deref()).collect();
                                    assert!(lbls_s1.contains(&"Image Quality Settings – File Format"), "{tag}: Slot 1 missing non-Sort File Format: {lbls_s1:?}");
                                    if has_raw_std {
                                        assert!(lbls_s1.contains(&"Image Quality Settings – RAW File Type"), "{tag}: Slot 1 RAW missing RAW File Type: {lbls_s1:?}");
                                    }
                                    assert!(!lbls_s1.iter().any(|l| l.contains("(Slot 1)") || l.contains("(Slot 2)")), "{tag}: Slot 1 must not show Sort labels: {lbls_s1:?}");
                                    assert!(
                                        !lbls_s1.iter().any(|l| {
                                            let p = l.strip_prefix("Image Quality Settings – ").unwrap_or(l).to_ascii_lowercase();
                                            p.contains("quality") || p.contains("image size")
                                        }),
                                        "{tag}: RAW-only must hide Quality/Image Size: {lbls_s1:?}"
                                    );

                                    let w_s1 = crate::web::tests::answer(&mut app, "main", serde_json::json!({ "target": 0, "set": stills_idx, "menu": "Still" }));
                                    let wj_s1: serde_json::Value = serde_json::from_slice(&w_s1.body).unwrap();
                                    let w_keys_s1: Vec<&str> = wj_s1["rows"].as_array().unwrap().iter()
                                        .filter(|r| r["caption"] == "Image Quality Settings")
                                        .filter_map(|r| r["key"].as_str())
                                        .collect();
                                    let d_keys_s1: Vec<&str> = res_s1.iter().map(|(s, _)| s.key.as_str()).collect();
                                    assert_eq!(w_keys_s1, d_keys_s1, "{tag}: Web /api/main mismatch for Slot 1 IQ");

                                    set_val(&mut app, &rm, sort_v);

                                    let doc2 = app.doc.as_ref().unwrap();
                                    let (res_sort, sum_sort) = app.main_tile_resolved(doc2, 0, Some(stills_name), iq_tile);
                                    let lbls_sort: Vec<&str> = res_sort.iter().filter_map(|(_, l)| l.as_deref()).collect();
                                    assert!(lbls_sort.iter().any(|l| l.contains("(Slot 1)")) && lbls_sort.iter().any(|l| l.contains("(Slot 2)")), "{tag}: Sort Recording must include Slot 1 and Slot 2 rows: {lbls_sort:?}");
                                    let badge_sort = sum_sort.as_ref().map(|(b, _)| b.as_str()).unwrap_or("");
                                    assert!(badge_sort.starts_with("1: ") && badge_sort.contains("  ·  2: "), "{tag}: Sort Recording tile badge mismatch: {badge_sort:?}");

                                    let w_sort = crate::web::tests::answer(&mut app, "main", serde_json::json!({ "target": 0, "set": stills_idx, "menu": "Still" }));
                                    let wj_sort: serde_json::Value = serde_json::from_slice(&w_sort.body).unwrap();
                                    let w_tile = wj_sort["tiles"].as_array().unwrap().iter().find(|t| t["caption"] == "Image Quality Settings").unwrap();
                                    assert_eq!(w_tile["text"].as_str(), Some(badge_sort), "{tag}: Web /api/main badge mismatch for Sort Recording");
                                }
                            }
                        }
                    }
                }
            }

            // 2. Movie / S&Q / Time-lapse Main codec & frame-rate tiles track Movie File Format & Rec Frame Rate live.
            let ff_opt = app.schema.settings.iter().find(|s| {
                s.placed()
                    && !App::expert_only(s)
                    && s.row.as_slice() == ["File Format"]
                    && s.values.iter().any(|(_, l)| l.contains("XAVC"))
            }).cloned();
            if let Some(ff) = ff_opt {
                for (set_idx, set_name, set_tiles) in &main_sets {
                    if !matches!(set_name.as_str(), "Movie" | "S&Q" | "Time-lapse") {
                        continue;
                    }
                    let rfr_tile = set_tiles.iter().find(|t| matches!(t.caption.as_str(), "Rec Frame Rate" | "S&Q Frame Rate Settings" | "Frame Rate Settings"));
                    let rs_tile = set_tiles.iter().find(|t| matches!(t.caption.as_str(), "Record Setting" | "S&Q Record Setting"));
                    if rfr_tile.is_none() && rs_tile.is_none() {
                        continue;
                    }
                    let menu_for_set = app.schema.camera.menu_of_mode(set_name).map(|m| m.name.clone()).unwrap_or_else(|| "Movie".into());
                    app.set_menu(&menu_for_set);
                    codec_sets_checked += 1;

                    let offered_codecs: Vec<(i64, String)> = ff.offered(false);
                    for (cv, codec_lbl) in &offered_codecs {
                        set_val(&mut app, &ff, *cv);
                        if let Some(t) = rfr_tile {
                            let d_rfr_match = {
                                let doc = app.doc.as_ref().unwrap();
                                let (res_rfr, _) = app.main_tile_resolved(doc, 0, Some(set_name), t);
                                let d_keys: Vec<String> = res_rfr.iter().map(|(s, _)| s.key.clone()).collect();
                                let rfr_name = res_rfr
                                    .iter()
                                    .find(|(s, _)| s.name.to_ascii_lowercase().starts_with("rec frame rate"))
                                    .map(|(s, _)| s.name.clone());
                                (d_keys, rfr_name)
                            };
                            if let Some(ref rfr_name) = d_rfr_match.1 {
                                if rfr_name.contains("XAVC") {
                                    assert!(
                                        rfr_name.contains(codec_lbl),
                                        "{tag} ({set_name}): Rec Frame Rate bound to {rfr_name:?} while File Format = {codec_lbl}"
                                    );
                                }
                                let w_m = crate::web::tests::answer(&mut app, "main", serde_json::json!({ "target": 0, "set": *set_idx, "menu": &menu_for_set }));
                                let wj_m: serde_json::Value = serde_json::from_slice(&w_m.body).unwrap();
                                let w_rfr_keys: Vec<String> = wj_m["rows"].as_array().unwrap().iter()
                                    .filter(|r| r["caption"] == t.caption.as_str())
                                    .filter_map(|r| r["key"].as_str().map(str::to_string))
                                    .collect();
                                assert_eq!(w_rfr_keys, d_rfr_match.0, "{tag} ({set_name} / {codec_lbl}): Web /api/main mismatch for {}", t.caption);
                            } else {
                                let w_m = crate::web::tests::answer(&mut app, "main", serde_json::json!({ "target": 0, "set": *set_idx, "menu": &menu_for_set }));
                                let wj_m: serde_json::Value = serde_json::from_slice(&w_m.body).unwrap();
                                let w_tile = wj_m["tiles"].as_array().unwrap().iter().find(|x| x["caption"] == t.caption.as_str()).unwrap();
                                assert_eq!(w_tile["text"].as_str(), Some("—"), "{tag} ({set_name} / {codec_lbl}): unavailable Rec Frame Rate must show '—' on Web");
                            }
                        }
                        if let Some(t) = rs_tile {
                            let (res_empty, ov_badge, rs_name) = {
                                let doc = app.doc.as_ref().unwrap();
                                let (res_rs, ov_rs) = app.main_tile_resolved(doc, 0, Some(set_name), t);
                                (
                                    res_rs.is_empty(),
                                    ov_rs.map(|(b, _)| b),
                                    res_rs.first().map(|(s, _)| s.name.clone()),
                                )
                            };
                            if res_empty {
                                all_intra_checked += 1;
                                assert_eq!(
                                    ov_badge.as_deref(),
                                    Some("—"),
                                    "{tag} ({set_name} / {codec_lbl}): expected '—' badge when no Record Setting applies"
                                );
                                let w_m = crate::web::tests::answer(&mut app, "main", serde_json::json!({ "target": 0, "set": *set_idx, "menu": &menu_for_set }));
                                let wj_m: serde_json::Value = serde_json::from_slice(&w_m.body).unwrap();
                                let w_tile = wj_m["tiles"].as_array().unwrap().iter().find(|x| x["caption"] == t.caption.as_str()).unwrap();
                                assert_eq!(w_tile["text"].as_str(), Some("—"), "{tag} ({set_name} / {codec_lbl}): Web tile text mismatch");
                            } else if let Some(rs_name) = rs_name {
                                if rs_name.contains("XAVC") {
                                    assert!(
                                        rs_name.contains(codec_lbl),
                                        "{tag} ({set_name}): Record Setting bound to {rs_name:?} while File Format = {codec_lbl}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        assert!(dual_slot_iq_checked >= 10, "expected >= 10 dual-slot definitions checked, got {dual_slot_iq_checked}");
        assert!(codec_sets_checked >= 15, "expected >= 15 Movie/S&Q/Time-lapse Main sets checked, got {codec_sets_checked}");
        assert!(all_intra_checked >= 1, "expected at least one fixed-bitrate All-Intra codec checked, got {all_intra_checked}");

        done(&dir, &user);
    }

    #[test]
    fn batch2_camera_exact_edit_and_16_definition_invariants() {
        let (mut app, dir, user) = sample_app("batch2_invariants_16_defs", None);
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

        // 1. tile_text_in_set returns "—" (never Live's section 0) for !s.in_sets tiles in memory targets >= 1.
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.prefs.expert = false;
        app.prefs.flat_list = false;
        app.sync_expert_state();
        let movie_set = app.schema.camera.main_tiles.as_ref().unwrap().0.iter()
            .find(|p| p.name == "Movie").expect("ILCE-1M2 Movie page").clone();
        let gda_tile = movie_set.tiles.iter()
            .find(|t| t.caption == "Gamma Display Assist").expect("Gamma Display Assist tile");
        {
            let doc = app.doc.as_ref().unwrap();
            let mem_txt = app.tile_text_in_set(doc, 1, Some("Movie"), gda_tile);
            assert_eq!(mem_txt, "—", "non-memory Main tile must show '—' in memory slots, not Live's value");
        }

        // 2. Setting::effective_shown_as() uses number_format scaling when JSON shown_as is absent.
        let mut wb_ab = app.schema.settings.iter().find(|s| s.range == Some((-7000, 7000))).cloned().expect("WB fine-tune range setting");
        wb_ab.shown_as = None;
        wb_ab.number_format = Some(camset_editor::schema::NumberFormat {
            kind: "directional".into(),
            divide: Some(1000),
            decimals: Some(2),
            negative: Some("B".into()),
            positive: Some("A".into()),
            zero: Some("0".into()),
        });
        let eff_ab = wb_ab.effective_shown_as().expect("WB fine-tune A-B effective_shown_as");
        assert_eq!((eff_ab.divide, eff_ab.decimals), (1000, 2));
        let mut wb_gm = wb_ab.clone();
        wb_gm.number_format = Some(camset_editor::schema::NumberFormat {
            kind: "directional".into(),
            divide: Some(1000),
            decimals: Some(2),
            negative: Some("M".into()),
            positive: Some("G".into()),
            zero: Some("0".into()),
        });
        let eff_gm = wb_gm.effective_shown_as().expect("WB fine-tune G-M effective_shown_as");
        assert_eq!((eff_gm.divide, eff_gm.decimals), (1000, 2));

        // 3. Family::is_absent_cell hides BW Saturation and ST-SE Base Look outside Show hidden.
        let cl_fam = app.schema.camera.families.iter()
            .find(|f| f.prefix.starts_with("Creative Look"))
            .expect("Creative Look family");
        let mut cl_bw_sat = wb_ab.clone();
        cl_bw_sat.group = "Creative Look BW".into();
        cl_bw_sat.name = "Saturation".into();
        cl_bw_sat.index = Some(8);
        assert!(App::hidden_family_cell(Some(cl_fam), &cl_bw_sat));
        let mut cl_st_base = cl_bw_sat.clone();
        cl_st_base.group = "Creative Look ST".into();
        cl_st_base.name = "Base Look".into();
        cl_st_base.index = Some(0);
        assert!(App::hidden_family_cell(Some(cl_fam), &cl_st_base));
        let mut cl_c1_base = cl_st_base.clone();
        cl_c1_base.group = "Creative Look C1".into();
        cl_c1_base.index = Some(10);
        assert!(!App::hidden_family_cell(Some(cl_fam), &cl_c1_base));
        let mut cl_st_sat = cl_st_base.clone();
        cl_st_sat.name = "Saturation".into();
        assert!(!App::hidden_family_cell(Some(cl_fam), &cl_st_sat));

        // 4. ILCE-1M2 Picture Profile PP1 camera order + global:0x048c name fix.
        let pp1_names: Vec<&str> = app.schema.settings.iter()
            .filter(|s| s.group == "Picture Profile PP1" && s.copy_of.is_none())
            .take(5)
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(pp1_names, vec!["Black Level", "Gamma", "Black Gamma Range", "Black Gamma Level", "Knee Mode"]);
        let ch4 = app.schema.settings.iter().find(|s| s.key == "global:0x048c").expect("ILCE-1M2 0x048c");
        assert_eq!(ch4.name, "4ch Audio Monitoring");

        // 5. ILCE-7M5 Shoot Mode 5/0 values and Aperture 41-stop list.
        app.open_sample_by_camera_now("ILCE-7M5", "2.00");
        app.prefs.expert = false;
        app.prefs.flat_list = false;
        app.sync_expert_state();
        for k in ["global:0x1c3c", "global:0x1c3d"] {
            let s = app.schema.settings.iter().find(|x| x.key == k).expect(k);
            assert!(s.values.iter().any(|(v, l)| *v == 5 && l.ends_with("Manual Exposure")), "{k} missing 5=Manual Exposure: {:?}", s.values);
            assert_eq!(s.row_menus, vec!["Movie".to_string()], "{k} should be scoped to Movie");
        }
        let tl_sm = app.schema.settings.iter().find(|x| x.key == "global:0x1c3e").expect("0x1c3e");
        assert!(tl_sm.values.iter().any(|(v, l)| *v == 0 && l.ends_with("Intelligent Auto")), "0x1c3e missing 0=Intelligent Auto: {:?}", tl_sm.values);
        let ap7 = app.schema.settings.iter().find(|x| x.key == "set:0x017c@288").expect("7M5 Aperture");
        assert_eq!(ap7.values.len(), 41);
        assert!(ap7.values.contains(&(0, "—".to_string())));

        // 6. ILCE-7RM5 Aperture dropdown (range stripped) and Movie/S&Q Recording Media tiles.
        app.open_sample_by_camera_now("ILCE-7RM5", "4.00");
        app.prefs.expert = false;
        app.prefs.flat_list = false;
        app.sync_expert_state();
        let ap7r = app.schema.settings.iter().find(|x| x.key == "set:0x0142@288").expect("7RM5 Aperture");
        assert_eq!(ap7r.range, None);
        assert_eq!(ap7r.values.len(), 41);
        for pg_name in ["Movie", "S&Q"] {
            let pg = app.schema.camera.main_tiles.as_ref().unwrap().0.iter()
                .find(|p| p.name == pg_name).expect(pg_name);
            let rm_tile = pg.tiles.iter().find(|t| t.caption == "Recording Media").expect("Recording Media tile");
            assert_eq!(rm_tile.keys, vec!["global:0x0291".to_string()], "7RM5 {pg_name} Recording Media tile");
        }

        // 7. View::All Recording Media anchor stays in Shooting > Image Quality/Rec.
        app.set_menu("Still");
        let rm_iq = app.cached_rec_media_iq().expect("7RM5 dual-slot Recording Media");
        app.select(Some(View::All), Some("Image Quality/Rec".into()), Some((&rm_iq.name, &rm_iq.key)));
        app.follow_selection();
        assert_eq!(app.view, View::All);
        assert_eq!(app.group.as_deref(), Some("Image Quality/Rec"));
        assert_eq!(app.item_key.as_deref(), Some(rm_iq.key.as_str()));

        // 8. 16-definition sweep.
        let copy_models = ["ILCE-7RM5", "ILCE-1", "ILCE-7M4", "ILCE-7SM3", "ILCE-9M3", "ILME-FX2"];
        let mut copy_checked = 0usize;
        for (model, fw) in &samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(model, fw);
            app.prefs.expert = false;
            app.prefs.flat_list = false;
            app.sync_expert_state();

            // Every non-empty Main tile key has a row placement.
            let by_key: std::collections::HashMap<&str, &Setting> = app.schema.settings.iter().map(|s| (s.key.as_str(), s)).collect();
            if let Some(mt) = app.schema.camera.main_tiles.as_ref() {
                for pg in &mt.0 {
                    for t in &pg.tiles {
                        for k in t.keys.iter().chain(t.memory_keys.iter()) {
                            if let Some(s) = by_key.get(k.as_str()) {
                                assert!(s.placed(), "{tag}: Main tile '{}' key {k} ({}) has no row placement", t.caption, s.name);
                            }
                        }
                    }
                }
            }

            // Reg. Custom Shoot Set has <= 3 hold columns outside Expert mode.
            let holds: std::collections::BTreeSet<&str> = app.schema.settings.iter()
                .filter(|s| !App::expert_only(s) && s.row.first().map(String::as_str) == Some("Reg. Custom Shoot Set"))
                .filter_map(|s| s.row.get(1).map(String::as_str))
                .filter(|h| matches!(*h, "Recall Custom hold 1" | "Recall Custom hold 2" | "Recall Custom hold 3" | "Recall Custom hold 4"))
                .collect();
            assert!(holds.len() <= 3, "{tag}: expected <= 3 Recall Custom hold columns outside Expert mode, got {holds:?}");

            // Zero non-expert "Rating Set(Custom Key)" rows inside Playback Filter Condition.
            let bad_pfc: Vec<&str> = app.schema.settings.iter()
                .filter(|s| !App::expert_only(s)
                    && s.row.first().map(String::as_str) == Some("Playback Filter Condition")
                    && s.name.to_ascii_lowercase().starts_with("rating set(custom key)"))
                .map(|s| s.key.as_str())
                .collect();
            assert!(bad_pfc.is_empty(), "{tag}: unexpected Rating Set(Custom Key) inside Playback Filter Condition: {bad_pfc:?}");

            // Playback > Edit > Copy builds CopyFormBlock on the 6 listed bodies.
            if copy_models.contains(&model.as_str()) {
                let edit_groups = app.tab_groups("Playback");
                let found_copy = edit_groups.iter().find_map(|(g, _, rows)| {
                    let lines = app.cached_view_lines("Playback", g, rows);
                    let copy_li = lines.iter().position(|l| matches!(l, Line::Heading { label, .. } if label == "Copy"))?;
                    crate::pages::checklists::copy_form_block(&lines, rows, copy_li, app.schema.camera.ui.as_ref())
                });
                assert!(found_copy.is_some(), "{tag}: Playback > Edit > Copy failed to build CopyFormBlock");
                copy_checked += 1;
            }
        }
        assert_eq!(copy_checked, copy_models.len());

        done(&dir, &user);
    }

    #[test]
    fn batch3_memory_naming_nondial_wording_and_plain_terminology() {
        let (mut app, dir, user) = sample_app("mv_batch3_terms", None);
        let samples: Vec<(String, String)> = app.defs.samples().iter()
            .map(|(i, _)| (app.defs.list[*i].model.clone(), app.defs.list[*i].firmware().to_string()))
            .collect();
        assert!(samples.len() >= 16 && samples.len() == app.defs.list.len(), "expected >= 16 shipped sample definitions");

        let dial_less = ["ILME-FX3", "ILME-FX3A", "ILME-FX30", "ILME-FX2", "ZV-E1", "ZV-E10M2"];
        let mut w = Window::new();
        for (model, fw) in &samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(model, fw);
            app.prefs.expert = false;
            app.sync_expert_state();

            // 1. Reserve M1-M4 strictly for SD-card CAMSET01-04.DAT files.
            for sec in 1..=3usize {
                let sn = app.schema.camera.short_name(sec);
                assert!(!matches!(sn.as_str(), "M1" | "M2" | "M3"), "{tag}: short_name({sec})={sn:?} collides with SD card");
            }

            // 2. Dial-less & dial bodies carry matching metadata and deduplicated Compare presets.
            let multi_bank = app.schema.camera.modes().len() >= 2;
            if dial_less.contains(&model.as_str()) {
                assert!(app.schema.camera.dial().is_empty(), "{tag}: expected empty dial[]");
                let hint = app.schema.camera.text.memory_dial_hint.as_deref().unwrap_or("");
                assert!(!hint.contains("turning the dial"), "{tag}: stale dial hint {hint:?}");
                assert!(!app.memories_intro().contains("mode-dial"), "{tag}: stale intro {}", app.memories_intro());
                app.mode = Mode::Compare;
                let (drawn, _) = w.settle(&mut app);
                assert!(drawn.iter().any(|t| t == "Memories 1–3"), "{tag}: expected 'Memories 1–3' preset: {drawn:?}");
                assert!(!drawn.iter().any(|t| t == "Live vs Dial" || t == "Dial 1–3"), "{tag}: unexpected Dial preset");
                if multi_bank {
                    assert!(drawn.iter().any(|t| t == "Stills all"), "{tag}: expected 'Stills all' preset: {drawn:?}");
                    assert!(!drawn.iter().any(|t| t == "Live vs 1–3"), "{tag}: redundant 'Live vs 1–3' on multi-bank body");
                } else {
                    assert!(drawn.iter().any(|t| t == "Live vs 1–3"), "{tag}: expected 'Live vs 1–3' preset: {drawn:?}");
                    assert!(!drawn.iter().any(|t| t == "Stills all"), "{tag}: unexpected 'Stills all' on single-bank body");
                }
                app.mode = Mode::Edit;
            } else {
                assert!(!app.schema.camera.dial().is_empty(), "{tag}: expected non-empty dial[]");
                app.mode = Mode::Compare;
                if multi_bank {
                    app.set_menu("Still");
                    app.cols = vec![Col::a(0), Col::a(1), Col::a(2), Col::a(3)];
                }
                let (drawn, said) = w.settle(&mut app);
                assert!(drawn.iter().any(|t| t == "Dial 1–3"), "{tag}: expected 'Dial 1–3' preset: {drawn:?}");
                if multi_bank {
                    assert!(drawn.iter().any(|t| t == "Stills all"), "{tag}: expected 'Stills all' preset: {drawn:?}");
                    assert!(!drawn.iter().any(|t| t == "Live vs Dial" || t == "Live vs 1–3"), "{tag}: redundant 'Live vs Dial' on multi-bank body");
                    assert_eq!(buttons(&said, "Stills all"), vec![Some(Toggled::True)], "{tag}: 'Stills all' should highlight on initial unpinned Still [Live, 1, 2, 3]");
                } else {
                    assert!(drawn.iter().any(|t| t == "Live vs Dial"), "{tag}: expected 'Live vs Dial' preset");
                    assert!(!drawn.iter().any(|t| t == "Stills all"), "{tag}: unexpected 'Stills all' on single-bank body");
                }
                app.mode = Mode::Edit;
            }
        }

        // 3. Generic copy-suffix stripping + definition display_name across shipped definitions.
        for (raw, want) in [
            ("ISO (copy)", "ISO"),
            ("Focus Area (horizontal, copy)", "Focus Area (horizontal)"),
        ] {
            assert_eq!(App::humanize_flat_name(raw), want, "humanize_flat_name({raw:?})");
        }
        let mut checked_disp = 0usize;
        for def in &app.defs.list {
            for s in &def.settings {
                let dt = s.display_title();
                assert!(!dt.ends_with(" (box)"), "{}: un-stripped (box) in {dt}", def.model);
                assert!(!dt.contains("grid index)"), "{}: un-stripped grid index in {dt}", def.model);
                assert!(!dt.contains(" (one slot"), "{}: un-humanized (one slot) in {dt}", def.model);
                if s.display_name.is_some() {
                    checked_disp += 1;
                }
            }
        }
        assert!(checked_disp > 0, "expected shipped definitions to emit display_name entries");

        // 4. locked_why uses plain photographer prose without kit/proof jargon.
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.prefs.expert = false;
        app.sync_expert_state();
        let mut unv = app.schema.settings.iter().find(|s| s.scalar && s.area == "global").unwrap().clone();
        unv.proved = None;
        unv.disputed = false;
        unv.unproved_reason = None;
        let (why_plain, _) = app.locked_why(&unv, 0).expect("locked");
        assert!(why_plain.contains("not been verified"), "{why_plain}");
        unv.disputed = true;
        let (why_disp, _) = app.locked_why(&unv, 0).expect("locked disputed");
        assert!(!why_disp.contains("proofs on the camera disagree"), "{why_disp}");
        unv.disputed = false;
        unv.unproved_reason = Some(camset_editor::schema::UnprovedReason { kind: "equipment".into(), why: String::new() });
        let (why_eq, _) = app.locked_why(&unv, 0).expect("locked equipment");
        assert!(why_eq.contains("requires an attached accessory"), "{why_eq}");
        assert!(!why_eq.contains("needs equipment the camera was not proved with"), "{why_eq}");
        unv.unproved_reason = Some(camset_editor::schema::UnprovedReason { kind: "unknown".into(), why: String::new() });
        let (why_unk, _) = app.locked_why(&unv, 0).expect("locked unknown");
        assert!(why_unk.contains("controlled by the camera body"), "{why_unk}");

        done(&dir, &user);
    }

    #[test]
    fn batch4_modal_guards_esc_connect_prompt_revert_all_and_search() {
        let (mut app, dir, user) = sample_app("mv_batch4_shortcuts", None);
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        let mut w = Window::new();

        // 1. Blocking modals report blocking_modal_open() == true and modal_open() == true.
        app.show_draft_unlock = true;
        assert!(app.blocking_modal_open() && app.modal_open());
        app.show_draft_unlock = false;
        app.link_ui.connect_read_ask = true;
        assert!(app.blocking_modal_open() && app.modal_open());

        // 2. Escape cancels connect_read_window without replacing File A.
        let orig_name = app.display_name_for(Src::A);
        let ctx = egui::Context::default();
        let mut esc_in = egui::RawInput::default();
        esc_in.events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let _ = ctx.run_pass(esc_in, |ctx| { app.connect_read_window(ctx); });
        assert!(!app.link_ui.connect_read_ask);
        assert_eq!(app.display_name_for(Src::A), orig_name);

        // 3. Edit mode All edits exposes Revert all edits & clickable links, and Revert all works.
        if let Some(s) = app.schema.settings.iter().find(|s| s.scalar && s.area == "global" && s.values.len() >= 2 && app.locked_why(s, 0).is_none() && s.copies.is_empty() && s.copy_of.is_none()).cloned() {
            let cur = app.doc.as_ref().unwrap().value(0, s.slot()).unwrap();
            let next = s.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != cur).unwrap();
            app.apply(vec![Action::Set(0, s.slot(), next)]);
            assert!(app.unsaved() > 0);
            app.view = View::Changes;
            let (_, said) = w.settle(&mut app);
            let _ = w.click(&mut app, &said, Role::Button, "↩ Revert all edits");
            assert_eq!(app.unsaved(), 0);
        }

        // 4. KEY_FIND works in File-B-only Compare, and Escape clears search and surrenders focus.
        let mut b_doc = app.doc.take().unwrap();
        b_doc.edited = b_doc.original.clone();
        app.compare = Some(b_doc);
        app.mode = Mode::Compare;
        let _ = w.settle(&mut app);
        let mut find_in = egui::RawInput::default();
        find_in.events.push(egui::Event::Key {
            key: egui::Key::F,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        });
        let _ = w.ctx.run_pass(find_in, |ctx| { app.shortcuts(ctx); });
        assert!(w.ctx.memory(|m| m.has_focus(egui::Id::unique(SEARCH_ID))));
        app.search = "ISO".into();
        app.toast = None;
        let mut esc_search = egui::RawInput::default();
        esc_search.events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let _ = w.ctx.run_pass(esc_search, |ctx| { app.shortcuts(ctx); });
        assert!(app.search.is_empty());
        assert!(!w.ctx.memory(|m| m.has_focus(egui::Id::unique(SEARCH_ID))));

        done(&dir, &user);
    }

    #[test]
    fn middle_pane_shooting_media_renders_single_header_row() {
        let (mut app, dir, user) = sample_app("mv_single_hdr", None);
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.recovered.clear();
        app.set_menu("Still");
        app.view = View::Tab("Shooting".into());
        app.group = Some("Media".into());
        app.focus = Focus::Items;
        let mut w = Window::new();

        let count_media_headers = |w: &mut Window, app: &mut App| -> usize {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1480.0, 900.0))),
                ..Default::default()
            };
            let _ = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            let input2 = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1480.0, 900.0))),
                ..Default::default()
            };
            let out = w.ctx.run_ui(input2, |ui| app.run_root_ui(ui));
            let detail_left = w.ctx.data_mut(|d| {
                d.get_persisted::<egui::containers::panel::PanelState>(d.get_temp::<egui::Id>(egui::Id::unique("camset_detail_panel_id")).expect("detail_panel_id"))
                    .map(|p| p.outer_rect.left())
                    .unwrap_or(1100.0)
            });
            let groups_right = app.nav_rail.groups_rect.map(|r| r.right()).unwrap_or(300.0);
            let mut ys: Vec<f32> = Vec::new();
            out.shapes.iter().for_each(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    if t.galley.job.text.trim() == "Media" && t.pos.x > groups_right && t.pos.x < detail_left && t.pos.y < 180.0 {
                        ys.push(t.pos.y);
                    }
                }
            });
            ys.len()
        };

        // Without navigation history: exactly one "Media" header inside the middle pane.
        let n_plain = count_media_headers(&mut w, &mut app);
        assert_eq!(n_plain, 1, "expected a single middle-pane header row for Shooting > Media (no history), got {n_plain}");

        // With navigation history (Back button rendered inline): still a single "Media" header row.
        app.nav_back.push(NavEntry { view: View::Main, menu: Some("Still".into()), group: None, item: None, item_key: None, item_head: None, sub_view: None });
        let n_hist = count_media_headers(&mut w, &mut app);
        assert_eq!(n_hist, 1, "expected a single middle-pane header row for Shooting > Media (with Back history), got {n_hist}");
        done(&dir, &user);
    }

    #[test]
    fn main_keyboard_edits_tiles_and_enters_bottom_rows_with_sony_orange() {
        let (mut app, dir, user) = sample_app("mv_main_kbd_orange", None);
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.recovered.clear();
        app.set_menu("Still");
        app.view = View::Main;
        app.focus = Focus::Items;
        app.main_row_idx = None;
        let mut w = Window::new();
        let sized_settle = |w: &mut Window, app: &mut App| -> egui::FullOutput {
            let mk = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1480.0, 900.0))),
                ..Default::default()
            };
            let _ = w.ctx.run_ui(mk(), |ui| app.run_root_ui(ui));
            w.ctx.run_ui(mk(), |ui| app.run_root_ui(ui))
        };
        let press = |w: &mut Window, app: &mut App, key: egui::Key| -> egui::FullOutput {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1480.0, 900.0))),
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            };
            let _ = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            sized_settle(w, app)
        };

        let tiles = app.main_active_tiles();
        let (at, _) = app.main_tile_choices();
        let tile_set_name = app
            .schema
            .camera
            .main_tiles
            .as_ref()
            .and_then(|t| t.0.get(at).or_else(|| t.0.first()))
            .map(|s| s.name.clone());
        let (target_cap, target_s) = {
            let doc = app.doc.as_ref().unwrap();
            tiles
                .iter()
                .find_map(|t| {
                    let (resolved, _) = app.main_tile_resolved(doc, 0, tile_set_name.as_deref(), t);
                    if resolved.len() == 1 {
                        let s = &resolved[0].0;
                        if app.tile_changes_in_place(s, 0) && app.edit_range(s).is_none() && app.offered_values(s, 0).len() >= 2 {
                            return Some((t.caption.clone(), s.clone()));
                        }
                    }
                    None
                })
                .expect("expected an editable single-choice Main tile")
        };
        app.main_focus = Some(target_cap.clone());
        let out = sized_settle(&mut w, &mut app);
        let want_orange = tone::focus_tile(&w.ctx.global_style().visuals);
        assert_eq!(want_orange, Color32::from_rgb(170, 60, 20));
        let mut saw_orange = false;
        fn find_fill(sh: &egui::Shape, want: Color32, hit: &mut bool) {
            match sh {
                egui::Shape::Rect(r) if r.fill == want && r.rect.width() >= 100.0 => *hit = true,
                egui::Shape::Vec(v) => v.iter().for_each(|c| find_fill(c, want, hit)),
                _ => {}
            }
        }
        out.shapes.iter().for_each(|c| find_fill(&c.shape, want_orange, &mut saw_orange));
        assert!(saw_orange, "focused Main tile must render in Sony orange {want_orange:?}");

        let start_val = app.doc.as_ref().unwrap().value(0, target_s.slot()).unwrap();
        let offered = app.offered_values(&target_s, 0);
        let start_pos = offered.iter().position(|(v, _)| *v == start_val).unwrap_or(0);
        let step_key = if start_pos + 1 < offered.len() { egui::Key::CloseBracket } else { egui::Key::OpenBracket };
        let undo_key = if step_key == egui::Key::CloseBracket { egui::Key::OpenBracket } else { egui::Key::CloseBracket };
        let _ = press(&mut w, &mut app, step_key);
        let stepped_val = app.doc.as_ref().unwrap().value(0, target_s.slot()).unwrap();
        assert_ne!(stepped_val, start_val, "Main tile ]/[ must step its setting value");
        let _ = press(&mut w, &mut app, undo_key);
        assert_eq!(app.doc.as_ref().unwrap().value(0, target_s.slot()).unwrap(), start_val);

        // Enter opens tile popup; Escape cancels without changing value.
        let _ = press(&mut w, &mut app, egui::Key::Enter);
        assert!(app.main_popup_id.get().is_some(), "Enter on editable Main tile must open its popup");
        let _ = press(&mut w, &mut app, egui::Key::Escape);
        assert!(app.main_popup_id.get().is_none(), "Escape must close Main tile popup");
        assert_eq!(app.doc.as_ref().unwrap().value(0, target_s.slot()).unwrap(), start_val);

        // Enter opens tile popup; ArrowDown/ArrowUp + Enter applies a new option and closes.
        let _ = press(&mut w, &mut app, egui::Key::Enter);
        assert!(app.main_popup_id.get().is_some());
        let move_key = if start_pos + 1 < offered.len() { egui::Key::ArrowDown } else { egui::Key::ArrowUp };
        let _ = press(&mut w, &mut app, move_key);
        let _ = press(&mut w, &mut app, egui::Key::Enter);
        assert!(app.main_popup_id.get().is_none(), "Enter in Main tile popup must apply and close");
        assert_ne!(app.doc.as_ref().unwrap().value(0, target_s.slot()).unwrap(), start_val);

        // Stepping down from the bottom visual row of Main tiles enters "All Main settings", and ArrowUp returns.
        let layout = crate::pages::main_page::layout_main_tiles(&tiles);
        let max_row = layout.slots.last().map_or(0, |s| s.visual_row);
        let bottom_tile_idx = layout.slots.iter().find(|s| s.visual_row == max_row).unwrap().index;
        app.main_row_idx = None;
        app.main_focus = Some(tiles[bottom_tile_idx].caption.clone());
        let _ = sized_settle(&mut w, &mut app);
        let _ = press(&mut w, &mut app, egui::Key::ArrowDown);
        assert_eq!(app.main_row_idx, Some(0), "ArrowDown from bottom tile row must enter bottom Main settings");
        let _ = press(&mut w, &mut app, egui::Key::ArrowUp);
        assert_eq!(app.main_row_idx, None, "ArrowUp from bottom row 0 must return to bottom tile row");
        assert_eq!(app.main_focus.as_deref(), Some(tiles[bottom_tile_idx].caption.as_str()));

        // Step directly on a bottom row setting via ]/[.
        let bottom_rows = app.main_bottom_rows(app.doc.as_ref().unwrap(), 0, tile_set_name.as_deref(), &tiles);
        let edit_ri = bottom_rows
            .iter()
            .position(|r| matches!(r, crate::pages::main_page::MainBottomRow::Setting { setting, .. } if app.tile_changes_in_place(setting, 0) && app.edit_range(setting).is_none() && app.offered_values(setting, 0).len() >= 2))
            .expect("expected an editable bottom row setting");
        let crate::pages::main_page::MainBottomRow::Setting { setting: bs, .. } = &bottom_rows[edit_ri] else { unreachable!() };
        let bs = bs.clone();
        app.main_row_idx = Some(edit_ri);
        app.main_focus = Some(bottom_rows[edit_ri].caption().to_string());
        let _ = sized_settle(&mut w, &mut app);
        let b_start = app.doc.as_ref().unwrap().value(0, bs.slot()).unwrap();
        let b_off = app.offered_values(&bs, 0);
        let b_pos = b_off.iter().position(|(v, _)| *v == b_start).unwrap_or(0);
        let b_key = if b_pos + 1 < b_off.len() { egui::Key::CloseBracket } else { egui::Key::OpenBracket };
        let _ = press(&mut w, &mut app, b_key);
        assert_ne!(app.doc.as_ref().unwrap().value(0, bs.slot()).unwrap(), b_start, "]/[ must step focused bottom Main row");

        done(&dir, &user);
    }

    #[test]
    fn all_16_cameras_af_area_registration_and_custom_panels_consistent() {
        let (mut app, dir, user) = sample_app("mv_all16_af_reg", None);
        let mut seen = 0usize;
        let samples: Vec<(String, String)> = app.defs.samples().into_iter().map(|(i, _)| {
            let s = &app.defs.list[i];
            (s.model.clone(), s.firmware().to_string())
        }).collect();
        for (model, fw) in samples {
            app.open_sample_by_camera_now(&model, &fw);
            seen += 1;
            app.target = 0;
            app.prefs.flat_list = false;
            app.prefs.expert = false;
            app.sync_expert_state();
            app.mode = Mode::Edit;
            let is_partial_no_draft = app.schema.is_mixed_draft() && !app.schema.has_unverified_draft();
            let fa_group = app.schema.tabs.iter().find_map(|t| {
                app.tab_groups(t).into_iter().find(|(g, fam, _)| !*fam && g == "Focus Area").map(|(g, _, rows)| (t.clone(), g, rows))
            });
            let Some((tab, grp, rows)) = fa_group else { continue };
            let lines = app.view_lines(&tab, &grp, &rows);
            // Every row with `is_af_registration_stored_data_row` is hidden in clean mode.
            let stored_rows: Vec<&Setting> = rows.iter().map(|r| &r[0]).filter(|s| app.is_af_registration_stored_data_row(s)).collect();
            for s in &stored_rows {
                assert!(app.is_af_registration_stored_data_row(s));
            }
            // Master `AF Area Registration` row must NOT be hidden, and must have non-empty orientation table in Detail
            // (except on a partial camera-only mapping where only the master On/Off row has been mapped so far).
            let master = rows.iter().flat_map(|r| r.iter()).find(|s| {
                s.row.first().map(String::as_str) == Some("AF Area Registration")
                    && s.name.eq_ignore_ascii_case("AF Area Registration")
            });
            if let Some(m) = master {
                assert!(!app.is_af_registration_stored_data_row(m), "{model}: master AF Area Registration must stay visible");
                let orient_rows = app.collect_orientation_rows("AF Area Registration", 0, false);
                assert!(
                    !orient_rows.is_empty() || (is_partial_no_draft && stored_rows.is_empty()),
                    "{model}: expected AF Area Registration orientation table in Detail for {}",
                    m.name
                );
                // If master has a Line::Row with child rows, all clean-mode children must be hidden (no dead disclosure chevron).
                if let Some((li, Line::Row { depth, .. })) = lines.iter().enumerate().find(|(_, l)| {
                    matches!(l, Line::Row { index, .. } if rows[*index][0].key == m.key)
                }) {
                    let any_unhidden_child = lines[(li + 1)..].iter().take_while(|nl| match nl {
                        Line::More | Line::Mode(_) => false,
                        Line::Heading { depth: d, .. } | Line::NoRecord { depth: d, .. } | Line::Row { depth: d, .. } | Line::Screen { depth: d, .. } => *d > *depth,
                    }).any(|nl| match nl {
                        Line::Row { index: ci, .. } => {
                            let cs = &rows[*ci][0];
                            !app.is_af_registration_stored_data_row(cs) && !app.is_internal_mode_row(cs, 0)
                        }
                        Line::Screen { .. } => true,
                        _ => false,
                    });
                    assert!(!any_unhidden_child, "{model}: AF Area Registration should have no unhidden child rows in clean Items pane");
                }
            }
        }
        assert!(seen >= 1, "expected at least one bundled camera sample");

        // Verify pure keyboard entry from AF Area Registration into Detail -> Orientations (ArrowDown past On),
        // Sony-orange focus ring, Enter/Escape popup handling, and clean Escape exit back to Detail -> Items.
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();
        app.target = 0;
        let af_master = app.tab_groups("Focus").into_iter().find(|(g, fam, _)| !*fam && g == "Focus Area")
            .and_then(|(_, _, rows)| rows.into_iter().flat_map(|r| r.into_iter()).find(|s| {
                s.row.first().map(String::as_str) == Some("AF Area Registration")
                    && s.name.eq_ignore_ascii_case("AF Area Registration")
            }))
            .expect("ILCE-1M2 AF Area Registration master row");
        app.select(Some(View::Tab("Focus".to_string())), Some("Focus Area".to_string()), Some((&af_master.name, &af_master.key)));
        app.focus = Focus::Items;
        let mut w = Window::new();
        let mut t = 1.0_f64;
        let mut step = |w: &mut Window, app: &mut App, evs: Vec<egui::Event>| {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0))),
                events: evs,
                time: Some(t),
                ..Default::default()
            };
            input.focused = true;
            t += 0.05;
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let key_ev = |k: egui::Key| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let _ = step(&mut w, &mut app, vec![]);
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::ArrowRight)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.focus, Focus::Detail, "ArrowRight on AF Area Registration enters Detail");
        assert_eq!(app.detail_nav.detail_sub_kind.get(), DetailSubKind::Orientations, "AF Area Registration exposes Orientations sub-pane");
        assert!(!app.detail_nav.detail_pane_sub.get());

        let focus_c = tone::focus(&w.ctx.global_style().visuals);
        let mut last_out = step(&mut w, &mut app, vec![]);
        for _ in 0..4 {
            if app.detail_nav.detail_pane_sub.get() {
                break;
            }
            let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::ArrowDown)]);
            last_out = step(&mut w, &mut app, vec![]);
        }
        assert!(app.detail_nav.detail_pane_sub.get(), "ArrowDown past Off/On must enter Orientations sub-pane");
        let has_orange_ring = last_out.shapes.iter().any(|s| match &s.shape {
            egui::epaint::Shape::Rect(r) => r.stroke.color == focus_c,
            _ => false,
        });
        assert!(has_orange_ring, "Active Orientations control must paint a Sony-orange focus ring");

        let rev_before = app.revision();
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Enter)]);
        let _ = step(&mut w, &mut app, vec![]);
        let opened_popup = egui::Popup::is_any_open(&w.ctx);
        assert!(opened_popup || app.revision() != rev_before, "Enter on active Orientations control must open picker or apply action");
        if opened_popup {
            let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Escape)]);
            let _ = step(&mut w, &mut app, vec![]);
            assert!(app.focus == Focus::Detail && app.detail_nav.detail_pane_sub.get(), "Escape inside open orientation popup keeps Orientations focused");
        }
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Escape)]);
        assert_eq!(app.focus, Focus::Detail);
        assert!(!app.detail_nav.detail_pane_sub.get(), "Escape from Orientations returns to primary Detail options");
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Escape)]);
        assert_eq!(app.focus, Focus::Items, "Second Escape returns focus to Items");

        done(&dir, &user);
    }

    #[test]
    fn keyboard_walk_playback_filter_and_custom_panels_never_loses_orange_or_enters_disabled() {
        let (mut app, dir, user) = sample_app("mv_pfc_kbd_orange", None);
        app.mode = Mode::Edit;
        app.focus = Focus::Items;
        app.prefs.flat_list = false;
        let found = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                lines.iter().enumerate().find_map(|(li, l)| {
                    matches!(l, Line::Heading { .. })
                        .then(|| crate::pages::checklists::playback_filter_block(&lines, &rows, li, app.schema.camera.ui.as_ref()))
                        .flatten()
                        .map(|(_, blk)| (t.clone(), g.clone(), lines.clone(), rows.clone(), blk))
                })
            })
        });
        let Some((tab, grp, _lines, rows, blk)) = found else {
            done(&dir, &user);
            return;
        };
        app.select(Some(View::Tab(tab)), Some(grp), None);
        app.fold_all(false);
        let mut w = Window::new();
        let size = egui::vec2(1280.0, 900.0);
        let mut t = 1.0_f64;
        let mut run = |w: &mut Window, app: &mut App, evs: Vec<egui::Event>| {
            let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), events: evs, ..Default::default() };
            input.time = Some(t);
            t += 0.05;
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let _ = run(&mut w, &mut app, vec![]);
        let _ = run(&mut w, &mut app, vec![]);

        let unchecked_children: std::collections::HashSet<String> = blk.criteria.iter().flat_map(|c| {
            let is_on = c.enable.is_none_or(|(ri, on_v, _)| {
                let s = &rows[ri][0];
                app.doc.as_ref().and_then(|d| d.value(0, s.slot())) == Some(on_v)
            });
            if is_on {
                Vec::new()
            } else {
                c.value_rows.iter().map(|&vi| rows[vi][0].key.clone())
                    .chain(c.star_items.iter().map(|it| rows[it.row_idx][0].key.clone()))
                    .collect()
            }
        }).collect();

        let sel_bg = w.ctx.global_style().visuals.selection.bg_fill;
        let focus_c = tone::focus(&w.ctx.global_style().visuals);
        let mut visited = 0usize;
        for step in 0..20 {
            let out = run(&mut w, &mut app, vec![egui::Event::Key { key: egui::Key::ArrowDown, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
            let _ = run(&mut w, &mut app, vec![]);
            if let Some(ref k) = app.item_key {
                assert!(
                    !unchecked_children.contains(k),
                    "step {step}: ArrowDown stepped into disabled child {k} under unchecked Playback Filter criterion"
                );
            }
            if app.item.is_some() {
                visited += 1;
                let has_orange = out.shapes.iter().any(|s| match &s.shape {
                    egui::epaint::Shape::Rect(r) => r.fill == sel_bg || r.stroke.color == focus_c,
                    _ => false,
                });
                assert!(has_orange, "step {step}: missing Sony-orange highlight while walking Playback Filter Condition");
            }
        }
        assert!(visited >= 1, "expected to visit at least one Playback Filter row");
        done(&dir, &user);
    }

    #[test]
    fn popups_menus_modals_responsive_push_and_top_bar_keyboard_contract() {
        let (mut app, dir, user) = sample_app("mv_popups_push_topbar", None);
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, width: f32, t: f64, evs: Vec<egui::Event>| {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 820.0))),
                events: evs,
                time: Some(t),
                ..Default::default()
            };
            input.focused = true;
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let key_ev = |k: egui::Key| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };

        // 1. F6 enters TopBar Row1 and Escape returns focus cleanly to prior pane.
        app.mode = Mode::Edit;
        app.focus = Focus::Items;
        let _ = step(&mut w, &mut app, 1280.0, 1.0, vec![]);
        let _ = step(&mut w, &mut app, 1280.0, 1.05, vec![key_ev(egui::Key::F6)]);
        assert_eq!(app.top_bar_focus.map(|t| t.row), Some(TopBarRow::Row1), "F6 must enter TopBar Row1");
        let _ = step(&mut w, &mut app, 1280.0, 1.10, vec![key_ev(egui::Key::Escape)]);
        assert!(app.top_bar_focus.is_none(), "Escape must exit TopBar");
        assert_eq!(app.focus, Focus::Items, "Escape must restore prior workspace focus");

        // 2. Responsive Push at >= 1100 pt (1280 pt): AutoExpand Groups expands inline, pushing Items right with zero overlap.
        app.set_tabs_rail_mode(&w.ctx, RailMode::PinnedCollapsed);
        app.set_groups_rail_mode(&w.ctx, RailMode::AutoExpand);
        let _ = step(&mut w, &mut app, 1280.0, 2.0, vec![]);
        let grp_closed_w = app.nav_rail.groups_rect.expect("groups_rect closed").width();
        let _ = step(&mut w, &mut app, 1280.0, 2.05, vec![key_ev(egui::Key::ArrowLeft)]);
        let _ = step(&mut w, &mut app, 1280.0, 2.10, vec![]);
        assert!(app.groups_inline_open(&w.ctx), "At 1280 pt AutoExpand Groups must expand inline");
        let grp_open_rect = app.nav_rail.groups_rect.expect("groups_rect open");
        assert!(grp_open_rect.width() > grp_closed_w + 100.0, "Inline push rail must widen groups panel: {grp_closed_w} -> {}", grp_open_rect.width());

        // 3. Open popup/menu Escape latch: Settings modal stays open when an inner ComboBox closes on Escape.
        app.show_settings = true;
        app.had_popup_open_this_frame = false;
        let _ = step(&mut w, &mut app, 1280.0, 3.0, vec![]);
        let fake_pop = egui::Id::unique("test_inner_settings_combo");
        egui::Popup::open_id(&w.ctx, fake_pop);
        let _ = step(&mut w, &mut app, 1280.0, 3.05, vec![key_ev(egui::Key::Escape)]);
        assert!(app.show_settings, "First Escape with open inner popup must NOT close Settings modal");
        egui::Popup::close_all(&w.ctx);
        let _ = step(&mut w, &mut app, 1280.0, 3.10, vec![]);
        let _ = step(&mut w, &mut app, 1280.0, 3.15, vec![key_ev(egui::Key::Escape)]);
        assert!(!app.show_settings, "Second Escape with no popup open must close Settings modal");

        done(&dir, &user);
    }

    #[test]
    fn master_detail_group_wrap_highlight_modes_and_2px_corners() {
        let (mut app, dir, user) = sample_app("mv_md_wrap_hi_2px", None);
        app.set_menu("Still");
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        let mut w = Window::new();

        // 1. Cross-tab 1..N subgroup wraparound (always on): ArrowDown on last group of Shooting wraps to group 1 of Exposure/Color;
        //    ArrowUp on group 1 of Exposure/Color wraps back to last group of Shooting.
        let shoot_groups: Vec<String> = app.tab_groups("Shooting").into_iter().map(|(n, _, _)| n).collect();
        let exp_groups: Vec<String> = app.tab_groups("Exposure/Color").into_iter().map(|(n, _, _)| n).collect();
        assert!(shoot_groups.len() >= 2 && !exp_groups.is_empty());
        app.select(Some(View::Tab("Shooting".into())), Some(shoot_groups.last().unwrap().clone()), None);
        assert!(app.step_group_in_tab_or_wrap(&w.ctx, "Shooting", 1));
        assert_eq!(app.view, View::Tab("Exposure/Color".into()));
        assert_eq!(app.group.as_deref(), Some(exp_groups[0].as_str()));
        assert_eq!(app.focus, Focus::Groups);
        assert!(app.step_group_in_tab_or_wrap(&w.ctx, "Exposure/Color", -1));
        assert_eq!(app.view, View::Tab("Shooting".into()));
        assert_eq!(app.group.as_deref(), Some(shoot_groups.last().unwrap().as_str()));

        // 2. Full Master-Detail: Focus Area (Line::Screen), Focus Area Limit, and Playback Filter Condition
        //    each render a clean 1-row summary in Items and full interactive controls in Detail when selected.
        let (fa_tab, fa_grp, fa_s) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.view_lines(t, &g, &rows);
                lines.iter().find_map(|l| match l {
                    Line::Screen { index, .. } => Some((t.clone(), g.clone(), rows[*index][0].clone())),
                    _ => None,
                })
            })
        }).expect("Focus Area screen row");
        app.select(Some(View::Tab(fa_tab)), Some(fa_grp), Some((&fa_s.name, &fa_s.key)));
        app.focus = Focus::Items;
        let fa_txt = w.settle(&mut app).0;
        assert!(fa_txt.iter().any(|t| t == "Horizontal") && fa_txt.iter().any(|t| t.contains("Vertical (Grip Up)")),
            "Focus Area orientation table must render in Detail: {fa_txt:?}");

        for want in ["Focus Area Limit", "Playback Filter Condition"] {
            if want == "Playback Filter Condition" {
                app.set_menu("Still");
            }
            let (ht, hg, fid) = app.schema.tabs.iter().find_map(|t| {
                app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                    let lines = app.view_lines(t, &g, &rows);
                    lines.iter().find_map(|l| match l {
                        Line::Heading { label, path, at, .. } if label == want => {
                            Some((t.clone(), g.clone(), menu_rows::fold_id(path, at)))
                        }
                        _ => None,
                    })
                })
            }).unwrap_or_else(|| panic!("missing heading {want}"));
            app.select(Some(View::Tab(ht)), Some(hg), None);
            app.fold_all(false);
            app.item = None;
            app.item_key = None;
            app.item_head = Some(fid);
            let txt = w.settle(&mut app).0;
            assert!(txt.iter().any(|t| t == want), "{want} summary row missing: {txt:?}");
        }

        // 3. HighlightMode variants & crisp 2px Sony-camera CornerRadius across widgets/windows/menus.
        let r2 = egui::CornerRadius::same(2);
        let orange_v = tone::visuals_for_highlight(tone::ThemeId::Dark, tone::HighlightSpec::SonyOrange);
        let theme_v = tone::visuals_for_highlight(tone::ThemeId::Dark, tone::HighlightSpec::FollowTheme);
        let custom_v = tone::visuals_for_highlight(tone::ThemeId::Dark, tone::HighlightSpec::Custom([0x2e, 0xa0, 0x43]));
        assert_ne!(tone::focus(&orange_v), tone::focus(&theme_v), "FollowTheme must differ from SonyOrange");
        assert_ne!(tone::focus(&orange_v), tone::focus(&custom_v), "Custom highlight must differ from SonyOrange");
        for v in [&orange_v, &theme_v, &custom_v] {
            assert_eq!(v.window_corner_radius, r2);
            assert_eq!(v.menu_corner_radius, r2);
            assert_eq!(v.widgets.noninteractive.corner_radius, r2);
            assert_eq!(v.widgets.inactive.corner_radius, r2);
            assert_eq!(v.widgets.hovered.corner_radius, r2);
            assert_eq!(v.widgets.active.corner_radius, r2);
            assert_eq!(v.widgets.open.corner_radius, r2);
        }

        // 4. Unclipped focus rings inside Creative Look / hybrid_detail_panel ScrollArea:
        //    stepping ArrowDown to row 2 col 1 must keep every focus outline strictly inside its clip_rect.
        if let Some((cl_tab, cl_grp, cl_s)) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                rows.iter().find(|r| {
                    (r[0].name == "Creative Look" || !app.drill_pages(&r[0]).is_empty())
                        && !app.drill_pages(&r[0]).is_empty()
                }).map(|r| (t.clone(), g.clone(), r[0].clone()))
            })
        }) {
            app.select(Some(View::Tab(cl_tab)), Some(cl_grp), Some((&cl_s.name, &cl_s.key)));
            app.focus = Focus::Detail;
            app.detail_nav.detail_pane_sub.set(false);
            app.detail_nav.detail_cursor.set(Some(0));
            let _ = sized_settle(&mut w, &mut app);
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
            let out_cl = sized_settle(&mut w, &mut app);
            let focus_col = tone::focus(&w.ctx.global_style().visuals);
            let mut checked = 0usize;
            fn check_unclipped(s: &egui::Shape, clip: egui::Rect, col: Color32, checked: &mut usize) {
                match s {
                    egui::Shape::Rect(r) if r.stroke.color == col && (r.stroke.width - 1.5).abs() < 0.05 => {
                        *checked += 1;
                        assert!(
                            r.rect.min.x >= clip.min.x - 0.1
                                && r.rect.min.y >= clip.min.y - 0.1
                                && r.rect.max.x <= clip.max.x + 0.1
                                && r.rect.max.y <= clip.max.y + 0.1,
                            "focus ring {:?} clipped by {:?}",
                            r.rect,
                            clip
                        );
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|c| check_unclipped(c, clip, col, checked)),
                    _ => {}
                }
            }
            for cs in &out_cl.shapes {
                check_unclipped(&cs.shape, cs.clip_rect, focus_col, &mut checked);
            }
            assert!(checked > 0, "expected at least one painted focus ring in hybrid_detail_panel");
        }

        // 5. Middle-pane (Focus::Items) cross-group and cross-tab wraparound on ArrowUp/ArrowDown.
        let cam_tabs: Vec<String> = app.schema.tabs.iter().filter(|t| !app.tab_groups(t).is_empty()).cloned().collect();
        assert!(cam_tabs.len() >= 2);
        let first_tab = cam_tabs[0].clone();
        let last_tab = cam_tabs.last().unwrap().clone();
        let first_groups: Vec<String> = app.tab_groups(&first_tab).into_iter().map(|(n, _, _)| n).collect();
        let last_groups: Vec<String> = app.tab_groups(&last_tab).into_iter().map(|(n, _, _)| n).collect();
        assert!(first_groups.len() >= 2 && !last_groups.is_empty());

        app.select(Some(View::Tab(first_tab.clone())), Some(first_groups[0].clone()), None);
        app.focus = Focus::Items;
        app.item_strip = None;
        app.item_head = None;
        app.item_no_record = None;
        let _ = sized_settle(&mut w, &mut app);
        let start_sel = (app.item_key.clone(), app.item_head.clone(), app.item_no_record.clone());

        // ArrowUp from (first_tab, first_group, first stop) wraps to (last_tab, last_group, last stop).
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        assert_eq!(app.view, View::Tab(last_tab.clone()));
        assert_eq!(app.group.as_deref(), Some(last_groups.last().unwrap().as_str()));
        assert_eq!(app.focus, Focus::Items);

        // ArrowDown wraps back to (first_tab, first_group, first stop).
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        assert_eq!(app.view, View::Tab(first_tab.clone()));
        assert_eq!(app.group.as_deref(), Some(first_groups[0].as_str()));
        assert_eq!(app.focus, Focus::Items);
        assert_eq!((app.item_key.clone(), app.item_head.clone(), app.item_no_record.clone()), start_sel);

        // Walk ArrowDown until exiting first_group into second_group, then ArrowUp returns to first_group's last stop.
        let mut entered_g2 = false;
        let mut prev_sel = start_sel;
        for _ in 0..80 {
            let cur_sel = (app.item_key.clone(), app.item_head.clone(), app.item_no_record.clone());
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
            if app.group.as_deref() == Some(first_groups[1].as_str()) {
                prev_sel = cur_sel;
                entered_g2 = true;
                break;
            }
        }
        assert!(entered_g2, "ArrowDown past end of first group must enter second group");
        assert_eq!(app.view, View::Tab(first_tab.clone()));
        assert_eq!(app.focus, Focus::Items);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        assert_eq!(app.view, View::Tab(first_tab.clone()));
        assert_eq!(app.group.as_deref(), Some(first_groups[0].as_str()));
        assert_eq!(app.focus, Focus::Items);
        assert_eq!((app.item_key.clone(), app.item_head.clone(), app.item_no_record.clone()), prev_sel);

        // 6. All settings (View::All): Master-Detail summary rows + top/bottom ArrowUp/ArrowDown wraparound.
        app.view = View::All;
        app.focus = Focus::Items;
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.search.clear();
        app.only_changed = false;
        app.all_closed.clear();
        app.all_head = None;
        app.item = None;
        app.item_key = None;
        app.item_head = None;
        app.item_no_record = None;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::Home);
        assert!(app.all_head.as_ref().is_some_and(|(_, g)| g.is_empty()), "Home selects first Tab heading in View::All");
        let top_head = app.all_head.clone();
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        assert_ne!(app.all_head, top_head, "ArrowUp from top of All settings wraps to bottom item");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        assert_eq!(app.all_head, top_head, "ArrowDown from bottom of All settings wraps back to first Tab heading");

        // Verify Image Quality Settings / Playback Filter Condition render as Master-Detail summary rows in View::All.
        app.set_menu("Still");
        app.all_closed.clear();
        let all_groups = app.all_edit_groups_shared();
        if let Some((iq_grp, iq_s)) = all_groups.iter().find_map(|g| {
            g.rows.iter().find(|r| r[0].row.first().map(String::as_str) == Some("Image Quality Settings")).map(|r| (g.group.clone(), r[0].clone()))
        }) {
            app.all_head = None;
            app.select(Some(View::All), Some(iq_grp), Some((&iq_s.name, &iq_s.key)));
            let iq_txt = texts(&sized_settle(&mut w, &mut app).shapes);
            assert!(iq_txt.iter().any(|t| t == "Image Quality Settings"), "Image Quality Settings summary row in View::All: {iq_txt:?}");
        }
        if let Some((pf_grp, pf_s)) = all_groups.iter().find_map(|g| {
            g.rows.iter().find(|r| r[0].row.first().map(String::as_str) == Some("Playback Filter Condition")).map(|r| (g.group.clone(), r[0].clone()))
        }) {
            app.all_head = None;
            app.select(Some(View::All), Some(pf_grp), Some((&pf_s.name, &pf_s.key)));
            let pf_txt = texts(&sized_settle(&mut w, &mut app).shapes);
            assert!(pf_txt.iter().any(|t| t == "Playback Filter Condition"), "Playback Filter Condition summary row in View::All: {pf_txt:?}");
        }

        done(&dir, &user);
    }

    #[test]
    fn rec_media_settings_and_image_quality_settings_have_bidirectional_links_across_all_16_definitions() {
        let (mut app, dir, user) = sample_app("rm_iq_cross_links", None);
        let samples: Vec<(String, String)> = app
            .defs
            .samples()
            .into_iter()
            .map(|(i, _)| {
                let d = &app.defs.list[i];
                (d.model.clone(), d.firmware().to_string())
            })
            .collect();
        let total_samples = samples.len();
        assert!(total_samples >= 16);
        let mut w = Window::new();
        let mut dual_count = 0usize;
        let mut single_count = 0usize;

        for (model, fw) in samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(&model, &fw);
            app.show_draft_unlock = false;
            app.show_unchecked = false;
            app.set_menu("Still");
            let has_iq_rows = app
                .schema
                .settings
                .iter()
                .any(|s| s.row.first().map(String::as_str) == Some("Image Quality Settings"));
            let has_rm_rows = app
                .schema
                .settings
                .iter()
                .any(|s| s.row.first().map(String::as_str) == Some("Rec. Media Settings"));
            assert_eq!(has_iq_rows, has_rm_rows, "{tag}: has_iq_rows != has_rm_rows");
            assert_eq!(
                app.has_rec_media_iq_link(),
                has_iq_rows,
                "{tag}: has_rec_media_iq_link mismatch"
            );

            if has_iq_rows {
                dual_count += 1;
                let rm_fid = app
                    .tab_groups("Shooting")
                    .into_iter()
                    .find(|(n, fam, _)| !*fam && n == "Media")
                    .and_then(|(_, _, rows)| {
                        let lines = app.cached_view_lines("Shooting", "Media", &rows);
                        lines.iter().find_map(|l| match l {
                            Line::Heading { label, path, at, .. } if label == "Rec. Media Settings" => {
                                Some(menu_rows::fold_id(path, at))
                            }
                            _ => None,
                        })
                    })
                    .expect("Rec. Media Settings heading fold id");

                // Selecting a non-Rec. Media item in Media confirms no cross-link button appears in the middle pane.
                app.select(Some(View::Tab("Shooting".into())), Some("Media".into()), None);
                if let Some((nl, nd, na)) = app
                    .tab_groups("Shooting")
                    .into_iter()
                    .find(|(n, fam, _)| !*fam && n == "Media")
                    .and_then(|(_, _, rows)| {
                        let lines = app.cached_view_lines("Shooting", "Media", &rows);
                        lines.iter().find_map(|l| match l {
                            Line::NoRecord { label, depth, at } => Some((label.clone(), *depth, *at)),
                            _ => None,
                        })
                    })
                {
                    app.item = None;
                    app.item_key = None;
                    app.item_head = None;
                    app.item_no_record = Some((nl, nd, na));
                    let (t_other, _) = w.settle(&mut app);
                    assert!(
                        !t_other.iter().any(|t| t.contains("Image Quality Settings ›")),
                        "{tag}: middle pane must not render Image Quality Settings › button: {t_other:?}"
                    );
                }

                // Selecting Rec. Media Settings opens its right-pane submenu with Image Quality Settings › at the bottom.
                app.select(Some(View::Tab("Shooting".into())), Some("Media".into()), None);
                app.item_head = Some(rm_fid.clone());
                let (t_media, said_media) = w.settle(&mut app);
                assert!(
                    t_media.iter().any(|t| t.contains("Image Quality Settings ›")),
                    "{tag}: Media Rec. Media Settings submenu missing Image Quality Settings › button: {t_media:?}"
                );
                assert!(
                    !t_media.iter().any(|t| t.contains("Inspect Recording Media")),
                    "{tag}: old Inspect Recording Media wording must be absent: {t_media:?}"
                );
                let (t_iq, said_iq) = w.click(&mut app, &said_media, Role::Button, "Image Quality Settings ›");
                assert_eq!(app.view, View::Tab("Shooting".into()), "{tag}: jump to IQ view");
                assert_eq!(app.group.as_deref(), Some("Image Quality/Rec"), "{tag}: jump to IQ group");
                assert!(
                    t_iq.iter().any(|t| t.contains("Rec. Media Settings ›")),
                    "{tag}: Image Quality Settings missing Rec. Media Settings › button: {t_iq:?}"
                );
                assert!(
                    !t_iq.iter().any(|t| t.contains("Inspect Recording Media")),
                    "{tag}: Image Quality Settings must not contain Inspect Recording Media: {t_iq:?}"
                );
                let (_t_back_rm, _said_back_rm) = w.click(&mut app, &said_iq, Role::Button, "Rec. Media Settings ›");
                assert_eq!(app.view, View::Tab("Shooting".into()), "{tag}: jump back to Media view");
                assert_eq!(app.group.as_deref(), Some("Media"), "{tag}: jump back to Media group");
                assert!(app.item_head.is_some(), "{tag}: jump back to Media selects Rec. Media Settings submenu");
                assert!(app.nav_go_back(), "{tag}: Back history should return to Image Quality Settings");
                assert_eq!(app.group.as_deref(), Some("Image Quality/Rec"), "{tag}: Back group mismatch");

                if model == "ILCE-1M2" {
                    // Movie menu -> Image Quality Settings switches to Still menu and lands in Image Quality/Rec.
                    app.set_menu("Movie");
                    let rm_fid_m = app
                        .tab_groups("Shooting")
                        .into_iter()
                        .find(|(n, fam, _)| !*fam && n == "Media")
                        .and_then(|(_, _, rows)| {
                            let lines = app.cached_view_lines("Shooting", "Media", &rows);
                            lines.iter().find_map(|l| match l {
                                Line::Heading { label, path, at, .. } if label == "Rec. Media Settings" => {
                                    Some(menu_rows::fold_id(path, at))
                                }
                                _ => None,
                            })
                        })
                        .expect("ILCE-1M2 Movie Rec. Media Settings heading");
                    app.select(Some(View::Tab("Shooting".into())), Some("Media".into()), None);
                    app.item_head = Some(rm_fid_m);
                    let (_tm, said_m) = w.settle(&mut app);
                    let (_tiq_m, _) = w.click(&mut app, &said_m, Role::Button, "Image Quality Settings ›");
                    assert_eq!(app.menu_shown().as_deref(), Some("Still"), "{tag}: Movie jump switches to Still");
                    assert_eq!(app.group.as_deref(), Some("Image Quality/Rec"), "{tag}: Movie jump lands in IQ");

                    // View::All round-trip stays in View::All.
                    app.set_menu("Still");
                    app.all_closed.clear();
                    app.all_head = None;
                    app.select(Some(View::All), Some("Media".into()), None);
                    app.item_head = Some(rm_fid.clone());
                    let (t_all_rm, said_all_rm) = w.settle(&mut app);
                    assert!(
                        t_all_rm.iter().any(|t| t.contains("Image Quality Settings ›")),
                        "{tag}: View::All Rec. Media Settings submenu missing Image Quality Settings ›"
                    );
                    let (_t_all_iq, said_all_iq) = w.click(&mut app, &said_all_rm, Role::Button, "Image Quality Settings ›");
                    assert_eq!(app.view, View::All, "{tag}: View::All jump to IQ stays in View::All");
                    assert_eq!(app.group.as_deref(), Some("Image Quality/Rec"), "{tag}: View::All jump to IQ group");
                    let (_t_all_rm2, _) = w.click(&mut app, &said_all_iq, Role::Button, "Rec. Media Settings ›");
                    assert_eq!(app.view, View::All, "{tag}: View::All jump back stays in View::All");
                    assert_eq!(app.group.as_deref(), Some("Media"), "{tag}: View::All jump back group");
                }
            } else {
                single_count += 1;
                for grp in ["Media", "Image Quality/Rec"] {
                    if app.tab_groups("Shooting").iter().any(|(n, _, _)| n == grp) {
                        app.select(Some(View::Tab("Shooting".into())), Some(grp.into()), None);
                        let (ts, _) = w.settle(&mut app);
                        assert!(
                            !ts.iter().any(|t| t.contains("Image Quality Settings ›") || t.contains("Rec. Media Settings ›")),
                            "{tag} ({grp}): single-slot body must not show dual-slot cross links: {ts:?}"
                        );
                    }
                }
            }
        }

        assert!(dual_count >= 11, "expected >= 11 dual-slot cameras, got {dual_count}");
        assert!(single_count >= 5, "expected >= 5 single-slot cameras, got {single_count}");
        assert_eq!(dual_count + single_count, total_samples);
        done(&dir, &user);
    }

    #[test]
    fn photographer_guide_100_percent_coverage_across_all_16_definitions() {
        let (mut app, dir, user) = sample_app("guide_100pct_all_16", None);
        let samples: Vec<(String, String)> = app
            .defs
            .samples()
            .into_iter()
            .map(|(i, _)| {
                let d = &app.defs.list[i];
                (d.model.clone(), d.firmware().to_string())
            })
            .collect();
        assert!(samples.len() >= 16 && samples.len() == app.defs.list.len(), "expected >= 16 shipped definitions");
        let mut checked_heads = 0usize;
        let mut checked_customs = 0usize;
        let mut checked_norecs = 0usize;
        let mut checked_web_items = 0usize;

        for (model, fw) in samples {
            let tag = format!("{model} fw {fw}");
            app.open_sample_by_camera_now(&model, &fw);
            app.show_draft_unlock = false;
            app.show_unchecked = false;
            app.set_menu("Still");
            let rec_media_iq = app.cached_rec_media_iq();
            let tabs = app.schema.tabs.clone();
            for tab in &tabs {
                for (gname, is_fam, rows) in app.tab_groups(tab) {
                    if is_fam {
                        continue;
                    }
                    let lines = app.cached_view_lines(tab, &gname, &rows);
                    let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                    for (li, l) in lines.iter().enumerate() {
                        if let Some(entry) = crate::pages::menu_view::detect_custom_entry(&lines, &rows, &def_names, rec_media_iq.as_ref(), li, app.schema.camera.ui.as_ref()) {
                            let mut children = Vec::new();
                            let mut seen = std::collections::HashSet::new();
                            for ri in 0..rows.len() {
                                if entry.block.contains_row(ri) {
                                    if let Some(s) = rows.get(ri).and_then(|r| r.first()) {
                                        if seen.insert(s.key.as_str()) {
                                            children.push(s);
                                        }
                                    }
                                }
                            }
                            let g = crate::pages::guides::submenu_photographer_guide(&app.schema.menu_guides, tab, &gname, &entry.label, &children);
                            assert!(!g.affects.trim().is_empty(), "{tag} {tab}>{gname}>{}: empty custom affects", entry.label);
                            assert!(!g.brief.trim().is_empty(), "{tag} {tab}>{gname}>{}: empty custom brief", entry.label);
                            assert!(!g.detailed.trim().is_empty(), "{tag} {tab}>{gname}>{}: empty custom detailed", entry.label);
                            assert_ne!(g.brief.trim(), g.detailed.trim(), "{tag} {tab}>{gname}>{}: custom brief == detailed", entry.label);
                            checked_customs += 1;
                        }
                        match l {
                            Line::Heading { label, depth, .. } => {
                                let mut children = Vec::new();
                                let mut seen = std::collections::HashSet::new();
                                for nl in &lines[(li + 1)..] {
                                    if nl.depth() <= *depth && !matches!(nl, Line::More | Line::Mode(_)) {
                                        break;
                                    }
                                    if let Line::Row { index, .. } | Line::Screen { index, .. } = nl {
                                        if let Some(s) = rows.get(*index).and_then(|r| r.first()) {
                                            if seen.insert(s.key.as_str()) {
                                                children.push(s);
                                            }
                                        }
                                    }
                                }
                                let g = crate::pages::guides::submenu_photographer_guide(&app.schema.menu_guides, tab, &gname, label, &children);
                                assert!(!g.affects.trim().is_empty(), "{tag} {tab}>{gname}>{label}: empty heading affects");
                                assert!(!g.brief.trim().is_empty(), "{tag} {tab}>{gname}>{label}: empty heading brief");
                                assert!(!g.detailed.trim().is_empty(), "{tag} {tab}>{gname}>{label}: empty heading detailed");
                                assert_ne!(g.brief.trim(), g.detailed.trim(), "{tag} {tab}>{gname}>{label}: heading brief == detailed");
                                checked_heads += 1;
                            }
                            Line::NoRecord { label, .. } => {
                                let g = crate::pages::guides::no_record_photographer_guide(&app.schema.menu_guides, tab, &gname, label);
                                assert!(!g.affects.trim().is_empty(), "{tag} {tab}>{gname}>{label}: empty no_record affects");
                                assert!(!g.brief.trim().is_empty(), "{tag} {tab}>{gname}>{label}: empty no_record brief");
                                assert!(!g.detailed.trim().is_empty(), "{tag} {tab}>{gname}>{label}: empty no_record detailed");
                                assert_ne!(g.brief.trim(), g.detailed.trim(), "{tag} {tab}>{gname}>{label}: no_record brief == detailed");
                                checked_norecs += 1;
                            }
                            _ => {}
                        }
                    }
                    if let Some(layout) = app.web_layout_json(tab, &gname, app.target, &rows, &lines) {
                        for item in &layout {
                            if item.get("head").is_some() || item.get("no_record").is_some() {
                                let g = item.get("guide").unwrap_or_else(|| {
                                    panic!("{tag} {tab}>{gname}: missing web guide on {item}")
                                });
                                for field in ["affects", "brief", "detailed"] {
                                    let val = g.get(field).and_then(|v| v.as_str()).unwrap_or("");
                                    assert!(!val.trim().is_empty(), "{tag} {tab}>{gname}: empty web guide.{field} on {item}");
                                }
                                checked_web_items += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(checked_heads > 0 && checked_customs > 0 && checked_norecs > 0 && checked_web_items > 0);
        done(&dir, &user);
    }

    #[test]
    fn fn_menu_settings_right_pane_width_lock_and_responsive_columns() {
        let (mut app, dir, user) = sample_app("fn_menu_width_lock", None);
        app.set_menu("Still");
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.prefs.detail_width = None;
        let w = Window::new();

        let (fn_tab, fn_grp, fn_fid) = app
            .schema
            .tabs
            .iter()
            .find_map(|t| {
                app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                    let lines = app.cached_view_lines(t, &g, &rows);
                    let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                    let rm_iq = app.cached_rec_media_iq();
                    (0..lines.len()).find_map(|li| {
                        crate::pages::menu_view::detect_custom_entry(&lines, &rows, &def_names, rm_iq.as_ref(), li, app.schema.camera.ui.as_ref())
                            .filter(|e| e.label.contains("Fn Menu"))
                            .map(|e| (t.clone(), g.clone(), menu_rows::fold_id(&e.path, &e.at)))
                    })
                })
            })
            .expect("Fn Menu Settings CustomEntry");

        app.select(Some(View::Tab(fn_tab.clone())), Some(fn_grp.clone()), None);
        app.item_head = Some(fn_fid.clone());
        let cols_id = egui::Id::unique(("fn_grid_cols", format!("__detail_md:{fn_tab}"), fn_grp.as_str(), &fn_fid));

        // 1280x820 default auto width: zero ratcheting over 5 frames, 3 columns.
        let mut widths = Vec::new();
        for _ in 0..5 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0))),
                ..Default::default()
            };
            let _ = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            let pw = egui::containers::panel::PanelState::load(&w.ctx, w.ctx.data(|d| d.get_temp::<egui::Id>(egui::Id::unique("camset_detail_panel_id"))).expect("detail_panel_id"))
                .map(|ps| ps.outer_rect.width())
                .unwrap_or(0.0);
            widths.push(pw);
        }
        let w0 = widths[0];
        assert!((340.0..=640.0).contains(&w0), "unexpected default detail width at 1280px: {widths:?}");
        for &pw in &widths[1..] {
            assert!((pw - w0).abs() <= 1.5, "Fn Menu Settings detail width ratcheted across frames: {widths:?}");
        }
        let cols_narrow = w.ctx.data(|d| d.get_temp::<usize>(cols_id));
        assert_eq!(cols_narrow, Some(3), "expected 3 columns at default 1280px right pane width, got {cols_narrow:?} (w={w0})");

        // Widened to 620pt at 1440x900: switches to 6 columns.
        app.prefs.detail_width = Some(620.0);
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))),
                ..Default::default()
            };
            let _ = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
        }
        let cols_wide = w.ctx.data(|d| d.get_temp::<usize>(cols_id));
        assert_eq!(cols_wide, Some(6), "expected 6 columns when right pane is widened to 620pt, got {cols_wide:?}");
        done(&dir, &user);
    }

    #[test]
    fn detail_guide_tabs_do_not_trap_focus_and_custom_hold_keyboard_nav() {
        let (mut app, dir, user) = sample_app("guide_tabs_and_hold_nav", None);
        app.set_menu("Still");
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        let mut w = Window::new();

        let (hold_tab, hold_grp, hold_fid) = app
            .schema
            .tabs
            .iter()
            .find_map(|t| {
                app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                    let lines = app.cached_view_lines(t, &g, &rows);
                    let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                    let rm_iq = app.cached_rec_media_iq();
                    (0..lines.len()).find_map(|li| {
                        crate::pages::menu_view::detect_custom_entry(&lines, &rows, &def_names, rm_iq.as_ref(), li, app.schema.camera.ui.as_ref())
                            .filter(|e| matches!(e.block, crate::pages::menu_view::CustomBlock::Hold(..)))
                            .map(|e| (t.clone(), g.clone(), menu_rows::fold_id(&e.path, &e.at)))
                    })
                })
            })
            .expect("Reg. Custom Shoot Set / Hold CustomEntry");

        app.select(Some(View::Tab(hold_tab)), Some(hold_grp), None);
        app.item_head = Some(hold_fid);
        app.focus = Focus::Items;
        let out = sized_settle(&mut w, &mut app);
        let drawn = crate::test_support::texts(&out.shapes);
        assert!(drawn.iter().any(|t| t.contains("Guide:")), "missing Guide disclosure bar on Custom Hold panel: {drawn:?}");
        assert!(drawn.iter().any(|t| t.contains("Affects:")), "missing Affects chip on Custom Hold panel: {drawn:?}");

        // Guide mini-tabs expose SelectableLabel/Button + Toggled state, switch AiHelpMode on click, and never hold focus.
        let said: Vec<_> = out
            .platform_output
            .accesskit_update
            .map(|t| {
                t.nodes
                    .iter()
                    .filter_map(|(id, n)| n.label().map(|l| (*id, n.role(), l.to_string(), n.toggled())))
                    .collect()
            })
            .unwrap_or_default();
        assert!(said.iter().any(|(_, r, l, _)| *r == Role::Button && l == "Brief"), "missing Brief guide tab: {said:?}");
        assert!(said.iter().any(|(_, r, l, _)| *r == Role::Button && l == "Detailed"), "missing Detailed guide tab: {said:?}");
        assert!(said.iter().any(|(_, r, l, _)| *r == Role::Button && l == "Off"), "missing Off guide tab: {said:?}");
        let (_tb, _sb) = w.click(&mut app, &said, Role::Button, "Brief");
        assert_eq!(app.prefs.clean_ai_help_mode(), AiHelpMode::Brief);
        assert_eq!(w.ctx.memory(|m| m.focused()), None, "Brief mini-tab must not steal keyboard focus");

        // Restore Detailed and enter CustomPanel via ArrowRight from Focus::Items.
        app.set_ai_help_mode(AiHelpMode::Detailed);
        app.focus = Focus::Items;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail, "ArrowRight must enter CustomPanel");
        assert_eq!(app.detail_nav.detail_sub_kind.get(), DetailSubKind::CustomPanel);
        let focused_after_enter = w.ctx.memory(|m| m.focused());
        assert!(focused_after_enter.is_some(), "entering CustomPanel must focus first interactive control");

        // Tab exits CustomPanel cleanly to Focus::Tabs (never trapped on Brief/Detailed/Off).
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_ne!(app.focus, Focus::Detail, "Tab must exit CustomPanel instead of trapping focus");

        // Re-enter and exit with Escape back to Focus::Items.
        app.focus = Focus::Items;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail);
        let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
        assert_eq!(app.focus, Focus::Items, "Escape must return from CustomPanel to Focus::Items");

        // Re-enter and exit with Shift+Tab back to Focus::Items.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail);
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::SHIFT,
        }]);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Items, "Shift+Tab must return from CustomPanel to Focus::Items");

        // Re-enter on column 0 and exit with ArrowLeft back to Focus::Items.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items, "ArrowLeft at left edge of CustomPanel must return to Focus::Items");
        done(&dir, &user);
    }

    #[test]
    fn top_bar_dropdown_and_popup_focus_and_single_accent_dimming() {
        let (mut app, dir, user) = sample_app("topbar_dropdown_focus", None);
        app.set_menu("Still");
        app.prefs.flat_list = false;
        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);
        let start_view = app.view.clone();

        // F6 enters top bar; all 4 workspace panes report unfocused.
        let _ = sized_key(&mut w, &mut app, egui::Key::F6);
        assert!(app.top_bar_focus.is_some(), "F6 must enter top bar focus");
        for pane in [Focus::Tabs, Focus::Groups, Focus::Items, Focus::Detail] {
            assert!(!app.workspace_pane_focused(&w.ctx, pane), "pane {pane:?} must dim while top bar holds focus");
        }

        // Step right to the first menu trigger (`File ⏷`).
        let mut found_trigger = false;
        for _ in 0..8 {
            if let Some(fid) = w.ctx.memory(|m| m.focused()) {
                if crate::window::widgets::is_menu_trigger(&w.ctx, fid) {
                    found_trigger = true;
                    break;
                }
            }
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        }
        assert!(found_trigger, "expected to reach a top-bar menu trigger via ArrowRight");

        // ArrowUp while focused on the top bar must NOT change the background view.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        assert_eq!(app.view, start_view, "ArrowUp in top bar must not move background view");

        // ArrowDown opens the dropdown menu, gives frame-0 focus to a menu item, and dims all 4 workspace panes.
        let trigger_id = w.ctx.memory(|m| m.focused());
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        assert!(app.any_popup_or_menu_open(&w.ctx), "ArrowDown on menu trigger must open the dropdown");
        let _ = sized_step(&mut w, &mut app, vec![]);
        let open_focus = w.ctx.memory(|m| m.focused());
        assert!(open_focus.is_some() && open_focus != trigger_id, "opening dropdown must focus first menu item, got {open_focus:?} (trigger {trigger_id:?})");
        for pane in [Focus::Tabs, Focus::Groups, Focus::Items, Focus::Detail] {
            assert!(!app.workspace_pane_focused(&w.ctx, pane), "pane {pane:?} must dim while dropdown is open");
        }

        // Step ArrowDown all the way through File ⏷ (across disabled Save / Edit history / Revert gaps and past bottom wrap):
        // every step must advance to a valid popup widget on a non-background layer and wrap cleanly back to open_focus!
        let mut seen_popup_ids = vec![open_focus.unwrap()];
        let mut saw_wrap_to_first = false;
        for step_idx in 0..14 {
            let prev_f = w.ctx.memory(|m| m.focused());
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
            let cur_f = w.ctx.memory(|m| m.focused());
            assert!(cur_f.is_some(), "step {step_idx}: dropdown focus disappeared on ArrowDown");
            assert_ne!(cur_f, prev_f, "step {step_idx}: dropdown focus got stuck on {cur_f:?}");
            let on_popup_layer = w.ctx.viewport(|vp| {
                vp.prev_pass
                    .widgets
                    .get(cur_f.unwrap())
                    .is_some_and(|wr| wr.enabled && wr.layer_id.order != egui::Order::Background)
            });
            assert!(on_popup_layer, "step {step_idx}: dropdown focus escaped to background layer ({cur_f:?})");
            if cur_f == open_focus {
                saw_wrap_to_first = true;
            } else if !seen_popup_ids.contains(&cur_f.unwrap()) {
                seen_popup_ids.push(cur_f.unwrap());
            }
        }
        assert!(seen_popup_ids.len() >= 4, "expected at least 4 distinct enabled items in File ⏷, saw {}", seen_popup_ids.len());
        assert!(saw_wrap_to_first, "expected ArrowDown past last File ⏷ item to wrap cleanly to first item");

        // Escape closes the dropdown and restores focus to the trigger.
        let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
        assert!(!app.any_popup_or_menu_open(&w.ctx), "Escape must close top-bar dropdown");
        assert_eq!(w.ctx.memory(|m| m.focused()), trigger_id, "Escape must restore focus to the menu trigger");

        // Even when File ⏷ was opened while a far-away background widget held focus (e.g. mouse-opened with top_bar_focus = None),
        // pressing Escape must keep focus right on File ⏷ rather than jumping back to the stale far-away widget.
        app.exit_top_bar(&w.ctx);
        let stale_far_id = egui::Id::unique(SEARCH_ID);
        w.ctx.memory_mut(|m| m.request_focus(stale_far_id));
        crate::window::widgets::request_open_menu_trigger(&w.ctx, trigger_id.unwrap());
        let _ = sized_settle(&mut w, &mut app);
        assert!(app.any_popup_or_menu_open(&w.ctx), "programmatic/mouse File ⏷ open");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
        assert!(!app.any_popup_or_menu_open(&w.ctx), "Escape closes File ⏷");
        assert_eq!(w.ctx.memory(|m| m.focused()), trigger_id, "Escape must stay on File ⏷ trigger rather than jumping to stale far widget");
        assert_eq!(app.top_bar_focus.and_then(|t| t.active_id), trigger_id, "top_bar_focus must anchor onto File ⏷ after Escape");
        done(&dir, &user);
    }

    #[test]
    fn top_bar_arrow_traversal_does_not_skip_or_flicker_under_hover_frames() {
        let (mut app, dir, user) = sample_app("topbar_hover_no_skip", None);
        app.set_menu("Still");
        app.prefs.flat_list = false;
        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);

        let key_ev = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let hover_pos = egui::pos2(720.0, 420.0);
        let active_id = |ctx: &egui::Context| ctx.data(|d| d.get_temp::<Option<egui::Id>>(egui::Id::unique("camset_active_top_bar_id")).flatten());

        // 1. Enter TopBar Row1 via F6, then step across 5 consecutive slots with ArrowRight interleaved
        //    with pointer-hover frames over CentralPanel (and back-to-back keypresses).
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::PointerMoved(hover_pos)]);
        let _ = sized_key(&mut w, &mut app, egui::Key::F6);
        assert_eq!(app.top_bar_focus.map(|t| (t.row, t.idx)), Some((TopBarRow::Row1, 0)));
        let row1_ids = app.top_row1_ids.borrow().clone();
        assert!(row1_ids.len() >= 5, "expected at least 5 enabled Row1 slots, got {}", row1_ids.len());
        assert_eq!(active_id(&w.ctx), Some(row1_ids[0]));
        let _ = sized_step(&mut w, &mut app, vec![]);
        assert_eq!(w.ctx.memory(|m| m.focused()), Some(row1_ids[0]), "settled Row1 slot 0 must hold egui focus");

        for (expected_idx, expected_id) in row1_ids.iter().copied().enumerate().take(5).skip(1) {
            // Keypress frame: authoritative active slot must advance by exactly 1 immediately.
            let _ = sized_step(&mut w, &mut app, vec![key_ev(egui::Key::ArrowRight)]);
            assert_eq!(
                app.top_bar_focus.map(|t| (t.row, t.idx)),
                Some((TopBarRow::Row1, expected_idx)),
                "ArrowRight must advance strictly to idx {expected_idx}"
            );
            assert_eq!(
                active_id(&w.ctx),
                Some(expected_id),
                "keypress frame active highlight must match idx {expected_idx}"
            );
            // Pointer-hover repaint frame over CentralPanel: highlight must NOT flash to a neighbor widget.
            let _ = sized_step(&mut w, &mut app, vec![egui::Event::PointerMoved(egui::pos2(hover_pos.x + expected_idx as f32 * 4.0, hover_pos.y))]);
            assert_eq!(
                active_id(&w.ctx),
                Some(expected_id),
                "hover repaint frame must keep active highlight on idx {expected_idx}"
            );
            // Second idle settle frame: egui focus itself must match idx (never hijacked to idx+1 by end_pass).
            let _ = sized_step(&mut w, &mut app, vec![]);
            assert_eq!(
                w.ctx.memory(|m| m.focused()),
                Some(expected_id),
                "settled egui focus must match idx {expected_idx}"
            );
        }

        // 2. Exit and re-enter via ArrowUp from the top of Focus::Tabs (the unlocked-arrow entry path).
        let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
        assert!(app.top_bar_focus.is_none());
        app.focus = Focus::Tabs;
        app.nav_rail.menu_bar_focus = false;
        let views = app.edit_sidebar_views();
        if let Some(first_view) = views.first().cloned() {
            app.view = first_view;
        }
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_step(&mut w, &mut app, vec![key_ev(egui::Key::ArrowUp)]);
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::PointerMoved(hover_pos)]);
        let _ = sized_step(&mut w, &mut app, vec![]);
        assert!(app.top_bar_focus.is_none() || !app.nav_rail.menu_bar_focus);
        if app.nav_rail.menu_bar_focus {
            let _ = sized_step(&mut w, &mut app, vec![key_ev(egui::Key::ArrowUp)]);
            let _ = sized_step(&mut w, &mut app, vec![egui::Event::PointerMoved(hover_pos)]);
            let _ = sized_step(&mut w, &mut app, vec![]);
        }
        assert_eq!(app.top_bar_focus.map(|t| t.idx), Some(0), "ArrowUp entry must land on idx 0");
        let entered_ids = match app.top_bar_focus.unwrap().row {
            TopBarRow::Row1 => app.top_row1_ids.borrow().clone(),
            TopBarRow::Row2 => app.top_row2_ids.borrow().clone(),
        };
        assert_eq!(active_id(&w.ctx), Some(entered_ids[0]), "ArrowUp entry highlight must stay on idx 0");
        // Rapid back-to-back ArrowRight without intermediate settle frames must still advance strictly 0->1->2.
        for (expected_idx, expected_id) in entered_ids.iter().copied().enumerate().take(3.min(entered_ids.len())).skip(1) {
            let _ = sized_step(&mut w, &mut app, vec![key_ev(egui::Key::ArrowRight)]);
            assert_eq!(app.top_bar_focus.map(|t| t.idx), Some(expected_idx));
            assert_eq!(active_id(&w.ctx), Some(expected_id));
        }
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::PointerMoved(hover_pos)]);
        let _ = sized_step(&mut w, &mut app, vec![]);
        let final_idx = app.top_bar_focus.unwrap().idx;
        assert_eq!(active_id(&w.ctx), Some(entered_ids[final_idx]));
        assert_eq!(w.ctx.memory(|m| m.focused()), Some(entered_ids[final_idx]));
        done(&dir, &user);
    }

    #[test]
    fn right_pane_keeps_normal_item_above_selectable_options_across_all_16_definitions() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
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
        let mut checked = 0usize;
        let mut clicked_close = 0usize;
        for (model, fw) in &samples {
            app.open_sample_by_camera_now(model, fw);
            app.show_draft_unlock = false;
            app.show_unchecked = false;
            app.mode = Mode::Edit;
            app.prefs.flat_list = false;
            app.prefs.expert = false;
            app.sync_expert_state();
            app.target = 0;
            let mut w = Window::new();
            for menu in ["Still", "Movie"] {
                if !app.menus().iter().any(|m| m.name == menu) {
                    continue;
                }
                app.set_menu(menu);
                let tabs = app.menu_tabs();
                for tab in tabs {
                    for (grp, family, rows) in app.tab_groups_in(0, Some(menu), &tab, "", false) {
                        if family {
                            continue;
                        }
                        let lines = app.view_lines(&tab, &grp, &rows);
                        let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                        let rec_media_iq = app.cached_rec_media_iq();
                        let mut li = 0usize;
                        while li < lines.len() {
                            if let Some(entry) = crate::pages::menu_view::detect_custom_entry(&lines, &rows, &def_names, rec_media_iq.as_ref(), li, app.schema.camera.ui.as_ref()) {
                                let end_li = entry.block.end_li().max(li + 1);
                                let want = entry.label.contains("Custom Key")
                                    || entry.label == "Fn Menu Settings"
                                    || entry.label == "Reg. Custom Shoot Set"
                                    || entry.label == "My Dial Settings"
                                    || entry.label.contains("Dial/Wheel");
                                if want {
                                    let picked_row = (0..rows.len())
                                        .rev()
                                        .find(|&ri| {
                                            let s = &rows[ri][0];
                                            let in_block = (li..end_li).any(|k| matches!(lines.get(k), Some(Line::Row { index, .. }) if *index == ri))
                                                || entry.block.contains_row(ri);
                                            in_block && s.scalar && s.values.len() >= 2
                                        });
                                    if let Some(ri) = picked_row {
                                        let s = &rows[ri][0].clone();
                                        let wl = (li..end_li).find(|&k| matches!(lines.get(k), Some(Line::Row { index, .. }) if *index == ri));
                                        app.select(Some(View::Tab(tab.clone())), Some(grp.clone()), Some((&s.name, &s.key)));
                                        app.item_line = wl;
                                        app.focus = Focus::Detail;
                                        let mut out = sized_settle(&mut w, &mut app);
                                        for _ in 0..2 {
                                            out = sized_step(&mut w, &mut app, vec![]);
                                        }
                                        let ps = egui::containers::panel::PanelState::load(&w.ctx, app.nav_rail.detail_ctx_split_top_id.expect("detail_ctx_split_top_id"))
                                            .unwrap_or_else(|| panic!("{model} {menu} {tab}>{grp}>{} missing detail_ctx_split_top", entry.label));
                                        let top_rect = ps.outer_rect;
                                        let found_head = out.shapes.iter().any(|sh| match &sh.shape {
                                            egui::epaint::Shape::Text(t) => t.galley.job.text == entry.label
                                                && t.pos.y >= top_rect.min.y - 2.0
                                                && t.pos.y <= top_rect.max.y + 2.0,
                                            _ => false,
                                        });
                                        assert!(found_head, "{model} {menu} {}: normal item heading must stay in upper split pane ({top_rect:?})", entry.label);
                                        let said: Said = out.platform_output.accesskit_update.as_ref()
                                            .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().map(|l| (*id, n.role(), l.to_string(), n.toggled()))).collect())
                                            .unwrap_or_default();
                                        assert!(said.iter().any(|(_, r, l, _)| *r == Role::Button && l == "Close options"),
                                            "{model} {menu} {}: missing Close options button", entry.label);
                                        let top_has_header_and_guide = out.shapes.iter().any(|sh| match &sh.shape {
                                            egui::epaint::Shape::Text(t) => t.galley.job.text.contains("Guide:")
                                                && t.pos.x >= top_rect.min.x - 4.0
                                                && t.pos.y < top_rect.min.y,
                                            _ => false,
                                        });
                                        let middle_has_guide = out.shapes.iter().any(|sh| match &sh.shape {
                                            egui::epaint::Shape::Text(t) => t.galley.job.text.contains("Guide:")
                                                && t.pos.x >= top_rect.min.x - 4.0
                                                && t.pos.y >= top_rect.min.y,
                                            _ => false,
                                        });
                                        assert!(top_has_header_and_guide, "{model} {menu} {}: child header & Guide bar must stay pinned above top_rect ({top_rect:?})", entry.label);
                                        assert!(!middle_has_guide, "{model} {menu} {}: Guide bar must never render in the middle below top_rect.min.y ({top_rect:?})", entry.label);
                                        let filter_above = out.shapes.iter().any(|sh| match &sh.shape {
                                            egui::epaint::Shape::Text(t) => t.galley.job.text.contains("Filter options")
                                                && t.pos.x >= top_rect.min.x - 4.0
                                                && t.pos.y < top_rect.max.y - 1.0,
                                            _ => false,
                                        });
                                        let filter_below = out.shapes.iter().any(|sh| match &sh.shape {
                                            egui::epaint::Shape::Text(t) => t.galley.job.text.contains("Filter options")
                                                && t.pos.x >= top_rect.min.x - 4.0
                                                && t.pos.y >= top_rect.max.y - 1.0,
                                            _ => false,
                                        });
                                        assert!(!filter_above, "{model} {menu} {}: options filter must never render above top_rect.max.y ({top_rect:?})", entry.label);
                                        if entry.label.contains("Custom Key") && s.values.len() > 20 {
                                            assert!(filter_below, "{model} {menu} {}: options filter must render strictly below top_rect ({top_rect:?})", entry.label);
                                        }
                                        if entry.label.contains("Custom Key") {
                                            let close_id = said.iter().find(|(_, r, l, _)| *r == Role::Button && l == "Close options").unwrap().0;
                                            let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: close_id, data: None })]);
                                            let _ = sized_settle(&mut w, &mut app);
                                            assert!(app.item_head.is_some() && app.item.is_none(),
                                                "{model} {menu} {}: Close options must return to panel view (head={:?} item={:?} key={:?})", entry.label, app.item_head, app.item, app.item_key);
                                            clicked_close += 1;
                                        }
                                        checked += 1;
                                    }
                                }
                                li = end_li;
                                continue;
                            }
                            li += 1;
                        }
                    }
                }
            }
        }
        assert!(checked >= 16, "expected >= 16 checked custom-panel option views, got {checked}");
        assert!(clicked_close >= 1, "expected at least one Close options round-trip");

        // Expert mode with Sony menu layout (flat_list = false) must still keep the 3-zone top-to-bottom order on Custom Key/Dial Set.
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.prefs.flat_list = false;
        app.prefs.expert = true;
        app.only_changed = false;
        app.sync_expert_state();
        app.set_menu("Still");
        let ck = app.schema.settings.iter()
            .find(|s| s.row.as_slice() == ["Custom Key/Dial Set."] && s.scalar && s.values.len() > 20)
            .unwrap().clone();
        app.select(Some(View::Tab(ck.tab.clone())), Some(ck.group.clone()), Some((&ck.name, &ck.key)));
        app.focus = Focus::Detail;
        let mut w_exp = Window::new();
        let mut out_exp = sized_settle(&mut w_exp, &mut app);
        for _ in 0..2 {
            out_exp = sized_step(&mut w_exp, &mut app, vec![]);
        }
        let top_rect = egui::containers::panel::PanelState::load(&w_exp.ctx, app.nav_rail.detail_ctx_split_top_id.expect("detail_ctx_split_top_id"))
            .expect("Expert Sony-menu mode must preserve detail_ctx_split_top on Custom Key/Dial Set.")
            .outer_rect;
        assert!(
            out_exp.shapes.iter().any(|sh| matches!(&sh.shape, egui::epaint::Shape::Text(t) if t.galley.job.text.contains("Guide:") && t.pos.x >= top_rect.min.x - 4.0 && t.pos.y < top_rect.min.y)),
            "Expert mode: Guide bar must stay pinned above top_rect ({top_rect:?})"
        );
        assert!(
            out_exp.shapes.iter().any(|sh| matches!(&sh.shape, egui::epaint::Shape::Text(t) if t.galley.job.text.contains("Filter options") && t.pos.x >= top_rect.min.x - 4.0 && t.pos.y >= top_rect.max.y - 1.0)),
            "Expert mode: options must stay strictly below top_rect ({top_rect:?})"
        );
    }

    #[test]
    fn unified_tab_and_group_counts_no_edit_all_settings_and_size_to_fit_divider() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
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
        for (model, fw) in &samples {
            app.open_sample_by_camera_now(model, fw);
            app.show_draft_unlock = false;
            app.show_unchecked = false;
            app.mode = Mode::Edit;
            app.prefs.flat_list = false;
            for expert in [false, true] {
                app.prefs.expert = expert;
                app.sync_expert_state();
                let entries = app.edit_entries(0, app.menu_shown().as_deref(), "", false);
                assert!(entries.iter().all(|e| e.key != BarKey::All), "{model} expert={expert}: Edit sidebar must omit All settings");
                for e in entries {
                    let BarKey::Tab(tab) = e.key else { continue };
                    let grp_sum: usize = app
                        .tab_groups_in(0, app.menu_shown().as_deref(), &tab, "", false)
                        .into_iter()
                        .map(|(g, fam, rows)| app.group_visible_row_count_in(0, &tab, &g, fam, &rows, ""))
                        .sum();
                    assert_eq!(e.count, Some(grp_sum), "{model} expert={expert} {tab}: Menu count must equal sum of Group counts");
                }
            }
            // Compare retains All settings.
            app.prefs.expert = false;
            app.sync_expert_state();
            let cmp_keys = app.bar_keys(true, 0, app.menu_shown().as_deref(), "", false);
            assert_eq!(cmp_keys.last(), Some(&BarKey::All), "{model}: Compare must retain All settings");
        }

        // Toolbar omits Show hidden checkbox and group headers omit layout switch pills; double-clicking divider auto-fits.
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();
        app.view = View::Tab("Shooting".into());
        app.prefs.detail_width = Some(520.0);
        let mut w = Window::new();
        let out = sized_settle(&mut w, &mut app);
        let said: Said = out.platform_output.accesskit_update.as_ref()
            .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().map(|l| (*id, n.role(), l.to_string(), n.toggled()))).collect())
            .unwrap_or_default();
        assert!(!said.iter().any(|(_, r, l, _)| *r == Role::CheckBox && l == "Show hidden"), "main toolbar must omit Show hidden");
        assert!(!said.iter().any(|(_, r, l, _)| *r == Role::Button && (l == "As on the camera" || l == "Flat list")), "group header must omit layout pills");
        let widest = app.widest_middle_items_width(&w.ctx).expect("widest_middle_items_width");
        assert!((340.0..=620.0).contains(&widest), "widest_middle_items_width out of bounds: {widest}");
        let (fit_w, _, _) = crate::pages::menu_view::detail_panel_bounds_fit(960.0, None, Some(widest));
        let (saved_w, _, _) = crate::pages::menu_view::detail_panel_bounds_fit(960.0, Some(520.0), Some(widest));
        assert_eq!(saved_w, 520.0);
        assert!((fit_w - (960.0 - widest).clamp(340.0, 640.0)).abs() < 1.0, "fit_w={fit_w} widest={widest}");
        let resize_id = egui::Id::unique("detail").with("__resize");
        if let Some(rr) = w.ctx.read_response(resize_id) {
            let center = rr.rect.center();
            let mut t = 10.0_f64;
            for evs in [
                vec![egui::Event::PointerMoved(center)],
                vec![egui::Event::PointerButton { pos: center, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }],
                vec![egui::Event::PointerButton { pos: center, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }],
                vec![egui::Event::PointerButton { pos: center, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }],
                vec![egui::Event::PointerButton { pos: center, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }],
            ] {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                    events: evs,
                    time: Some(t),
                    ..Default::default()
                };
                t += 0.04;
                let _ = w.ctx.run_ui(input, |ui| app.run_root_ui(ui));
            }
            let _ = sized_settle(&mut w, &mut app);
            assert_eq!(app.prefs.detail_width, None, "double-clicking detail splitter clears manual width to auto-fit");
            assert!(app.nav_rail.detail_fit_to_mid, "double-clicking detail splitter enables camera-wide fit");
        }
    }

    #[test]
    fn main_shoot_mode_space_opens_dial_popover_and_setup_override_unlocks_editing() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        app.set_menu("Still");
        app.view = View::Main;
        app.target = 0;
        app.focus = Focus::Items;
        app.main_row_idx = None;
        app.main_focus = Some("Shoot Mode".into());
        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);

        // Space on physical-dial Stills Live Shoot Mode opens a popover in place (never jumping to bottom rows).
        let out = sized_key(&mut w, &mut app, egui::Key::Space);
        assert_eq!(app.main_row_idx, None, "Space on Shoot Mode must not yank focus to bottom rows");
        assert!(app.main_popup_id.get().is_some(), "Space on Shoot Mode must open dial popover");
        let drawn = texts(&out.shapes);
        assert!(drawn.iter().any(|t| t.contains("physical Mode Dial")), "popover explains physical Mode Dial: {drawn:?}");
        assert!(drawn.iter().any(|t| t == "Open Shooting Mode Dial in Setup ›"), "popover links to Setup: {drawn:?}");

        // Activating the first option ("Open Shooting Mode Dial in Setup ›") jumps straight to Setup.
        let _ = sized_key(&mut w, &mut app, egui::Key::Enter);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.view, View::Tab("Setup".into()));
        assert!(app.item.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("Shooting Mode Dial")));

        // Setting Shooting Mode Dial to "Set with Menu" unlocks Stills Live Shoot Mode editing.
        let dial_s = app
            .schema
            .settings
            .iter()
            .find(|x| x.area == "global" && x.name.eq_ignore_ascii_case("Shooting Mode Dial"))
            .cloned()
            .expect("Shooting Mode Dial");
        let menu_val = dial_s.values.iter().find(|(_, l)| l.eq_ignore_ascii_case("Set with Menu")).unwrap().0;
        app.apply(vec![Action::Set(0, dial_s.slot(), menu_val)]);
        let sm_s = app
            .schema
            .settings
            .iter()
            .find(|x| x.area == "global" && x.name == "Exposure mode (P/A/S/M)")
            .cloned()
            .expect("Stills Shoot Mode");
        assert!(app.effective_scalar_in(&sm_s, 0), "Set with Menu unlocks Stills Live Shoot Mode");
        assert!(app.tile_changes_in_place(&sm_s, 0), "Main Shoot Mode tile becomes directly editable");
    }

    #[test]
    fn all_16_definitions_right_pane_keyboard_entry_traversal_and_exit() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        let samples: Vec<(String, String)> = app.defs.samples().into_iter().map(|(i, _)| {
            let s = &app.defs.list[i];
            (s.model.clone(), s.firmware().to_string())
        }).collect();
        assert!(samples.len() >= 16, "expected >= 16 shipped camera definitions, got {}", samples.len());

        let mut custom_panels_tested = 0usize;
        let mut iq_panels_tested = 0usize;
        let mut row_panes_tested = 0usize;
        let mut norec_panes_tested = 0usize;
        let mut w = Window::new();

        for (model, fw) in &samples {
            for unlocked in [false, true] {
                app.open_sample_by_camera_now(model, fw);
                app.recovered.clear();
                app.show_draft_unlock = false;
                app.show_unchecked = false;
                app.mode = Mode::Edit;
                app.prefs.flat_list = false;
                app.prefs.expert = false;
                if let Some(d) = app.doc.as_mut() {
                    d.draft_ok = unlocked;
                }
                app.allow_unobserved = unlocked;
                app.sync_expert_state();
                if let Some(first_menu) = app.menus().first().map(|m| m.name.clone()) {
                    app.set_menu(&first_menu);
                }

                let mut seen_sigs = std::collections::HashSet::<&'static str>::new();
                let mut seen_norec_ftp = false;
                let mut seen_norec_plain = false;
                for tab in app.menu_tabs() {
                    for (gname, is_fam, rows) in app.tab_groups(&tab) {
                        if is_fam {
                            continue;
                        }
                        let lines = app.view_lines(&tab, &gname, &rows);
                        let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                        let rec_media_iq = app.cached_rec_media_iq();

                        // 1. Test 100% of CustomBlock headings in this group.
                        let mut custom_heads: Vec<(String, Vec<String>)> = Vec::new();
                        for li in 0..lines.len() {
                            if let Some(entry) = crate::pages::menu_view::detect_custom_entry(&lines, &rows, &def_names, rec_media_iq.as_ref(), li, app.schema.camera.ui.as_ref()) {
                                let fid = menu_rows::fold_id(&entry.path, &entry.at);
                                if !custom_heads.iter().any(|(_, p)| p == &fid) {
                                    custom_heads.push((entry.label, fid));
                                }
                            }
                        }
                        for (lbl, fid) in custom_heads {
                            app.select(Some(View::Tab(tab.clone())), Some(gname.clone()), None);
                            app.item_head = Some(fid.clone());
                            app.item_no_record = None;
                            app.focus = Focus::Items;
                            let _ = sized_step(&mut w, &mut app, vec![]);
                            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
                            assert_eq!(
                                app.focus,
                                Focus::Detail,
                                "{model} {fw} (unlocked={unlocked}) {tab} > {gname} > {lbl}: ArrowRight must enter Focus::Detail"
                            );
                            assert!(
                                !typing(&w.ctx),
                                "{model} {fw} (unlocked={unlocked}) {tab} > {gname} > {lbl}: entering CustomPanel must not trap in text input"
                            );
                            let widgets = crate::window::widgets::detail_custom_widgets(&w.ctx);
                            let pr = app.detail_nav.detail_panel_rect.get();
                            let grouped = crate::window::widgets::group_detail_custom_rows(&widgets, pr);
                            if lbl == "Image Quality Settings" {
                                iq_panels_tested += 1;
                                assert!(
                                    !grouped.is_empty(),
                                    "{model} {fw} (unlocked={unlocked}): Image Quality Settings must expose focusable controls in right pane"
                                );
                            }
                            if !grouped.is_empty() {
                                let cur_id = app.detail_nav.detail_custom_cursor.get();
                                assert!(
                                    cur_id.is_some_and(|cid| grouped.iter().flat_map(|r| r.iter()).any(|dw| dw.id == cid)),
                                    "{model} {fw} (unlocked={unlocked}) {tab} > {gname} > {lbl}: focus cursor {cur_id:?} must be a real rendered widget in right pane"
                                );
                                if let Some(foc) = w.ctx.memory(|m| m.focused()) {
                                    assert!(
                                        grouped.iter().flat_map(|r| r.iter()).any(|dw| dw.id == foc),
                                        "{model} {fw} (unlocked={unlocked}) {tab} > {gname} > {lbl}: egui focus {foc:?} must match a registered CustomPanel widget (never a ghost ID or guide mini-tab)"
                                    );
                                }
                                if grouped.len() >= 2 {
                                    let before = cur_id;
                                    let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
                                    assert_eq!(app.focus, Focus::Detail, "{model} {fw} {lbl}: ArrowDown must stay in Focus::Detail");
                                    assert!(!typing(&w.ctx), "{model} {fw} {lbl}: ArrowDown must not trap in text input");
                                    let after = app.detail_nav.detail_custom_cursor.get();
                                    assert_ne!(after, before, "{model} {fw} (unlocked={unlocked}) {lbl}: ArrowDown must advance to next row");
                                    let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
                                }
                            }
                            let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
                            assert_eq!(
                                app.focus,
                                Focus::Items,
                                "{model} {fw} (unlocked={unlocked}) {tab} > {gname} > {lbl}: Escape must return to Focus::Items"
                            );
                            custom_panels_tested += 1;
                        }

                        // 2. Test representative NoRecord rows (all FTP/Server + one plain).
                        for l in &lines {
                            if let Line::NoRecord { label, depth, at, .. } = l {
                                let is_ftp = gname.to_ascii_lowercase().contains("ftp")
                                    || label.to_ascii_lowercase().contains("ftp")
                                    || label.to_ascii_lowercase().contains("server setting");
                                if (is_ftp && !seen_norec_ftp) || (!is_ftp && !seen_norec_plain) {
                                    if is_ftp {
                                        seen_norec_ftp = true;
                                    } else {
                                        seen_norec_plain = true;
                                    }
                                    app.select(Some(View::Tab(tab.clone())), Some(gname.clone()), None);
                                    app.item_head = None;
                                    app.item_no_record = Some((label.clone(), *depth, *at));
                                    app.focus = Focus::Items;
                                    let _ = sized_step(&mut w, &mut app, vec![]);
                                    let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
                                    assert_eq!(app.focus, Focus::Detail, "{model} {fw} {label}: ArrowRight must enter NoRecord detail");
                                    if is_ftp {
                                        assert!(
                                            !crate::window::widgets::detail_custom_widgets(&w.ctx).is_empty(),
                                            "{model} {fw} {label}: FTP NoRecord detail must register Open FTP Settings button"
                                        );
                                    }
                                    let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
                                    assert_eq!(app.focus, Focus::Items, "{model} {fw} {label}: Escape must return to Focus::Items");
                                    norec_panes_tested += 1;
                                }
                            }
                        }

                        // 3. Test every distinct row right-pane signature once per (model, unlocked) + all Image Quality/Rec & Media rows.
                        let in_iq_or_media = gname == "Image Quality/Rec" || gname == "Media";
                        let in_lines: std::collections::HashSet<usize> = menu_rows::order(&lines).into_iter().collect();
                        for (ri, row) in rows.iter().enumerate() {
                            if !in_lines.contains(&ri) {
                                continue;
                            }
                            let s = &row[0];
                            let eff = app.effective_scalar_in(s, app.target);
                            let locked = row.iter().any(|l| app.locked_why(l, app.target).is_some());
                            let sig: &'static str = if !app.drill_pages(s).is_empty() {
                                "hybrid"
                            } else if s.text.is_some() {
                                if locked { "text_locked" } else { "text" }
                            } else if app.edit_range_in(app.target, s).is_some() {
                                if locked { "range_locked" } else { "range" }
                            } else if !eff && s.index.is_none() {
                                "array"
                            } else if s.option_tree().is_some() {
                                "tree"
                            } else if !app.beside(s).is_empty() {
                                "sub_choices"
                            } else if matches!(s.row.first().map(String::as_str), Some("Focus Area" | "AF Area Registration")) {
                                "orientations"
                            } else if s.values.len() >= 2 && locked {
                                "choice_locked"
                            } else if s.values.len() >= 2 {
                                "choice"
                            } else {
                                "single"
                            };
                            if !in_iq_or_media && !seen_sigs.insert(sig) {
                                continue;
                            }
                            app.select(Some(View::Tab(tab.clone())), Some(gname.clone()), Some((&s.name, &s.key)));
                            app.item_head = None;
                            app.item_no_record = None;
                            app.focus = Focus::Items;
                            let _ = sized_step(&mut w, &mut app, vec![]);
                            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
                            if app.focus == Focus::Items {
                                // First ArrowRight unfolds a collapsed own_row_fold_id / Line::Screen; second enters Detail.
                                let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
                            }
                            assert_eq!(
                                app.focus,
                                Focus::Detail,
                                "{model} {fw} (unlocked={unlocked}) {tab} > {gname} > {} ({sig}): ArrowRight must enter Focus::Detail",
                                s.name
                            );
                            assert!(
                                !typing(&w.ctx),
                                "{model} {fw} (unlocked={unlocked}) {} ({sig}): entering right pane must not auto-focus text editor",
                                s.name
                            );
                            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
                            assert_eq!(app.focus, Focus::Detail, "{model} {fw} {} ({sig}): ArrowDown must stay in Focus::Detail", s.name);
                            let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
                            if app.focus == Focus::Detail {
                                // Two-step Escape from a sub-pane or context card returns to Focus::Items on the second press.
                                let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
                            }
                            assert_eq!(
                                app.focus,
                                Focus::Items,
                                "{model} {fw} (unlocked={unlocked}) {} ({sig}): Escape must return to Focus::Items",
                                s.name
                            );
                            row_panes_tested += 1;
                        }
                    }
                }
            }
        }
        assert!(custom_panels_tested >= 100, "expected >= 100 custom panels tested, got {custom_panels_tested}");
        assert!(iq_panels_tested >= 16, "expected Image Quality Settings tested across definitions, got {iq_panels_tested}");
        assert!(row_panes_tested >= 200, "expected >= 200 row right-panes tested, got {row_panes_tested}");
        assert!(norec_panes_tested >= 10, "expected >= 10 NoRecord right-panes tested, got {norec_panes_tested}");
    }

    #[test]
    fn image_quality_settings_right_pane_keyboard_full_interaction() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();
        app.set_menu("Still");

        let (iq_tab, iq_grp, iq_fid) = app.menu_tabs().into_iter().find_map(|tab| {
            app.tab_groups(&tab).into_iter().find_map(|(gname, is_fam, rows)| {
                if is_fam {
                    return None;
                }
                let lines = app.view_lines(&tab, &gname, &rows);
                let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                let rm = app.cached_rec_media_iq();
                (0..lines.len()).find_map(|li| {
                    crate::pages::menu_view::detect_custom_entry(&lines, &rows, &def_names, rm.as_ref(), li, app.schema.camera.ui.as_ref())
                        .filter(|e| e.label == "Image Quality Settings")
                        .map(|e| (tab.clone(), gname.clone(), menu_rows::fold_id(&e.path, &e.at)))
                })
            })
        }).expect("ILCE-1M2 Image Quality Settings CustomEntry");

        let mut w = Window::new();
        app.select(Some(View::Tab(iq_tab)), Some(iq_grp), None);
        app.item_head = Some(iq_fid);
        app.focus = Focus::Items;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail);
        assert_eq!(app.detail_nav.detail_sub_kind.get(), DetailSubKind::CustomPanel);

        let widgets = crate::window::widgets::detail_custom_widgets(&w.ctx);
        let rows = crate::window::widgets::group_detail_custom_rows(&widgets, app.detail_nav.detail_panel_rect.get());
        assert!(rows.len() >= 3, "Image Quality Settings must have multiple navigable widget rows, got {}", rows.len());
        let first_id = rows[0][0].id;
        assert_eq!(app.detail_nav.detail_custom_cursor.get(), Some(first_id));

        // Walk all the way down to the bottom row (Rec. Media Settings ›) and confirm cursor moves every step.
        let mut visited = vec![first_id];
        for _ in 1..rows.len() {
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
            let _ = sized_settle(&mut w, &mut app);
            assert_eq!(app.focus, Focus::Detail);
            let cid = app.detail_nav.detail_custom_cursor.get().expect("active widget after ArrowDown");
            assert!(!visited.contains(&cid), "ArrowDown got stuck revisiting {cid:?}");
            visited.push(cid);
        }

        // Pressing Enter on the final row ("Rec. Media Settings ›") jumps to Rec. Media Settings.
        let _ = sized_key(&mut w, &mut app, egui::Key::Enter);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.group.as_deref(), Some("Media"), "Enter on Rec. Media Settings › must jump to Media group");

        // Re-open Image Quality Settings, enter, and verify ArrowLeft from column 0 exits to Focus::Items.
        app.pending_cross_jump = app.schema.camera.ui.as_ref()
            .and_then(|u| u.image_quality.as_ref())
            .and_then(|q| q.heading.clone())
            .map(PendingCrossJump);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Items);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Items, "ArrowLeft from column 0 of Image Quality Settings must exit to Focus::Items");
    }

    #[test]
    fn custom_panel_to_context_card_enter_picks_option_and_escape_returns_to_panel() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        app.prefs.flat_list = false;
        app.prefs.expert = false;
        app.sync_expert_state();
        app.set_menu("Still");

        let (fn_tab, fn_grp, fn_fid) = app.menu_tabs().into_iter().find_map(|tab| {
            app.tab_groups(&tab).into_iter().find_map(|(gname, is_fam, rows)| {
                if is_fam {
                    return None;
                }
                let lines = app.view_lines(&tab, &gname, &rows);
                let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
                let rm = app.cached_rec_media_iq();
                (0..lines.len()).find_map(|li| {
                    crate::pages::menu_view::detect_custom_entry(&lines, &rows, &def_names, rm.as_ref(), li, app.schema.camera.ui.as_ref())
                        .filter(|e| matches!(e.block, crate::pages::menu_view::CustomBlock::FnGrid(..)))
                        .map(|e| (tab.clone(), gname.clone(), menu_rows::fold_id(&e.path, &e.at)))
                })
            })
        }).expect("ILCE-1M2 Fn Menu Settings CustomEntry");

        let mut w = Window::new();
        app.select(Some(View::Tab(fn_tab)), Some(fn_grp), None);
        app.item_head = Some(fn_fid.clone());
        app.focus = Focus::Items;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail);
        assert_eq!(app.detail_nav.detail_sub_kind.get(), DetailSubKind::CustomPanel);

        // Move down from Fn set pills to the first tile if Fn set strip is present, then press Enter to open child options.
        for _ in 0..3 {
            if app.item.is_some() {
                break;
            }
            let _ = sized_key(&mut w, &mut app, egui::Key::Enter);
            let _ = sized_settle(&mut w, &mut app);
            if app.item.is_none() {
                let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
                let _ = sized_settle(&mut w, &mut app);
            }
        }
        assert!(app.item.is_some(), "Enter on an Fn tile must open child setting options");
        assert_eq!(app.focus, Focus::Detail);
        assert_eq!(
            w.ctx.memory(|m| m.focused()),
            None,
            "transitioning from CustomPanel to DetailContextCard::Custom must release egui focus so Enter/Space work in the option picker"
        );
        // First Escape closes child options back to parent Fn Menu panel in Focus::Detail.
        let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail, "first Escape must return to parent CustomPanel");
        assert_eq!(app.item_head.as_ref(), Some(&fn_fid));
        // Second Escape exits to Focus::Items.
        let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Items, "second Escape must return to Focus::Items");
    }

    #[test]
    fn detail_range_text_array_and_locked_action_keyboard_interaction() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        app.prefs.flat_list = true;
        app.prefs.expert = false;
        app.sync_expert_state();
        let mut w = Window::new();

        // 1. Numeric range: ArrowUp / + increment, Enter starts typing, Escape leaves typing before leaving Focus::Detail.
        let in_non_family_group = |app: &App, s: &Setting| {
            let grp = app.shown_group_of(s);
            app.tab_groups(&s.tab).into_iter().any(|(n, is_fam, rows)| {
                !is_fam && n == grp && rows.iter().any(|r| r.iter().any(|x| x.key == s.key))
            })
        };
        let range_s = app.schema.settings.iter().find(|s| {
            s.placed() && !app.is_family(s) && in_non_family_group(&app, s)
                && app.edit_range_in(0, s).is_some_and(|(lo, hi)| hi > lo)
                && app.locked_why(s, 0).is_none()
                && app.effective_scalar_in(s, 0)
        }).cloned().expect("editable numeric range setting");
        let range_grp = app.shown_group_of(&range_s);
        app.select(Some(View::Tab(range_s.tab.clone())), Some(range_grp), Some((&range_s.name, &range_s.key)));
        app.focus = Focus::Items;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail);
        let _ = sized_key(&mut w, &mut app, egui::Key::Enter);
        let _ = sized_settle(&mut w, &mut app);
        assert!(typing(&w.ctx), "Enter on range setting must focus DragValue for typing");
        let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail, "first Escape from DragValue editing must stay in Focus::Detail");
        let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Items, "second Escape must exit to Focus::Items");

        // 2. Text setting: Enter enters typing mode, Enter commits & exits typing mode.
        let text_s = app.schema.settings.iter().find(|s| {
            s.placed() && !app.is_family(s) && in_non_family_group(&app, s)
                && s.text.is_some() && app.locked_why(s, 0).is_none()
                && app.doc.as_ref().is_some_and(|d| d.edited.sections.first().and_then(|sec| sec.get(s.id)).is_some())
        }).cloned().expect("editable text setting");
        let text_grp = app.shown_group_of(&text_s);
        app.select(Some(View::Tab(text_s.tab.clone())), Some(text_grp), Some((&text_s.name, &text_s.key)));
        app.focus = Focus::Items;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail);
        let _ = sized_key(&mut w, &mut app, egui::Key::Enter);
        let _ = sized_settle(&mut w, &mut app);
        assert!(typing(&w.ctx), "Enter on text setting must focus TextEdit for typing");
        let _ = sized_key(&mut w, &mut app, egui::Key::Enter);
        let _ = sized_settle(&mut w, &mut app);
        assert!(!typing(&w.ctx), "Enter in TextEdit must exit typing mode cleanly");

        // 3. Locked physical Mode Dial Shoot Mode: Enter activates "Open Shooting Mode Dial in Setup ›".
        app.prefs.flat_list = false;
        app.set_menu("Still");
        let sm_s = app.schema.settings.iter().find(|x| x.area == "global" && x.name == "Exposure mode (P/A/S/M)").cloned().expect("Stills Shoot Mode");
        app.select(Some(View::Tab(sm_s.tab.clone())), Some(sm_s.group.clone()), Some((&sm_s.name, &sm_s.key)));
        app.focus = Focus::Items;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Detail);
        assert_eq!(app.detail_nav.detail_sub_kind.get(), DetailSubKind::CustomPanel);
        let _ = sized_key(&mut w, &mut app, egui::Key::Enter);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.view, View::Tab("Setup".into()), "Enter on dial-locked Shoot Mode action button must jump to Setup");
    }

    #[test]
    fn compare_presets_bar_roving_nav_f6_and_less_than_two_cols_entry() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        let b = app.doc.as_ref().unwrap().edited.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        app.mode = Mode::Compare;
        app.cols = vec![Col::a(0), Col::b(0)];
        app.cmp_mem.matrix_only_diff = false;
        let mut w = Window::new();
        let _ = sized_settle(&mut w, &mut app);

        assert!(
            app.cmp_mem.cmp_bar_rows.borrow().iter().any(|v| !v.is_empty()),
            "Compare must register Presets/Columns rows for keyboard roving nav"
        );
        app.focus = Focus::Items;
        app.cmp_mem.cmp_bar_focus = None;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::Home);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        assert!(app.cmp_mem.cmp_bar_focus.is_some(), "ArrowUp from top of Compare matrix must enter Columns/Presets bar");

        let start = app.cmp_mem.cmp_bar_focus.unwrap();
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_ne!(app.cmp_mem.cmp_bar_focus, Some(start), "ArrowRight inside Compare bar moves to next slot");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.cmp_mem.cmp_bar_focus, Some(start), "ArrowLeft inside Compare bar moves back");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        if let Some((r_up, _)) = app.cmp_mem.cmp_bar_focus {
            assert!(r_up < start.0, "ArrowUp moves to previous Compare bar row");
        }
        // Reset to matrix and verify F6 cycle reaches cmp_bar_focus.
        app.focus = Focus::Items;
        app.cmp_mem.cmp_bar_focus = None;
        let _ = sized_settle(&mut w, &mut app);
        let mut hit_bar = false;
        for _ in 0..5 {
            let _ = sized_key(&mut w, &mut app, egui::Key::F6);
            if app.cmp_mem.cmp_bar_focus.is_some() {
                hit_bar = true;
                break;
            }
        }
        assert!(hit_bar, "F6 cycle in Compare must reach Presets/Columns bar");

        // With < 2 columns, ArrowRight from Focus::Tabs lands on Presets row instead of stalling.
        app.cols = vec![Col::a(0)];
        app.focus = Focus::Tabs;
        app.cmp_mem.cmp_bar_focus = None;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items);
        assert_eq!(
            app.cmp_mem.cmp_bar_focus,
            Some((app.cmp_mem.cmp_presets_row_idx.get(), 0)),
            "With < 2 columns, ArrowRight from Menu must land on Presets row"
        );
    }

    #[test]
    fn auto_expand_left_rails_open_while_settings_open_and_ignore_settings_hover() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        app.prefs.flat_list = false;
        app.show_settings = true;
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, t: f64, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
                time: Some(t),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let _ = step(&mut w, &mut app, 1.0, vec![]);
        let _ = step(&mut w, &mut app, 1.05, vec![]);
        assert!(!app.blocking_modal_open() && app.modal_open(), "Settings is floating, not a blocking modal");
        assert_eq!(app.tabs_rail_mode(&w.ctx), RailMode::AutoExpand);

        // Keyboard focus into Tabs still opens the AutoExpand flyout while Settings is open.
        app.focus = Focus::Tabs;
        app.nav_rail.kbd_expand_tabs = true;
        let _ = step(&mut w, &mut app, 1.1, vec![]);
        assert!(app.tabs_flyout_open(&w.ctx), "AutoExpand Tabs flyout must open via keyboard while Settings is open");

        // Hover over unobstructed Tabs rail opens flyout after >= 200 ms even with Settings open.
        app.nav_rail.kbd_expand_tabs = false;
        app.focus = Focus::Items;
        let _ = step(&mut w, &mut app, 1.2, vec![]);
        let tabs_pt = app.nav_rail.tabs_rect.expect("tabs_rect").center();
        let _ = step(&mut w, &mut app, 1.3, vec![egui::Event::PointerMoved(tabs_pt)]);
        let _ = step(&mut w, &mut app, 1.6, vec![egui::Event::PointerMoved(tabs_pt)]);
        assert!(app.tabs_flyout_open(&w.ctx), "Hover on unobstructed Tabs rail must still open AutoExpand flyout while Settings is open");

        // Points inside the floating Settings window are filtered out by pointer_over_floating_window.
        let settings_center = egui::pos2(640.0, 400.0);
        assert!(app.pointer_over_floating_window(&w.ctx, settings_center), "center of floating Settings window must be ignored for rail hover");
    }

    #[test]
    fn connect_read_window_keyboard_navigation_and_cancel() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        let orig_name = app.display_name_for(Src::A);
        let run_key = |ctx: &egui::Context, app: &mut App, key: Option<egui::Key>| {
            let mut inp = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 768.0))),
                ..Default::default()
            };
            if let Some(k) = key {
                inp.events.push(egui::Event::Key {
                    key: k,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = ctx.run_pass(inp, |ctx| app.connect_read_window(ctx));
        };

        // Initial focus lands on card 1; 3x ArrowDown steps card 1 -> 2 -> 3 -> Cancel; Enter cancels safely.
        let ctx = egui::Context::default();
        app.link_ui.connect_read_ask = true;
        run_key(&ctx, &mut app, None);
        run_key(&ctx, &mut app, None);
        let c1 = egui::Id::unique("connect_read_card_1");
        let c2 = egui::Id::unique("connect_read_card_2");
        let c3 = egui::Id::unique("connect_read_card_3");
        assert_eq!(ctx.memory(|m| m.focused()), Some(c1), "connect_read_window focuses card 1 initially");
        run_key(&ctx, &mut app, Some(egui::Key::ArrowDown));
        run_key(&ctx, &mut app, None);
        assert_eq!(ctx.memory(|m| m.focused()), Some(c2));
        run_key(&ctx, &mut app, Some(egui::Key::ArrowDown));
        run_key(&ctx, &mut app, None);
        assert_eq!(ctx.memory(|m| m.focused()), Some(c3));
        run_key(&ctx, &mut app, Some(egui::Key::ArrowDown));
        run_key(&ctx, &mut app, None);
        let cancel_foc = ctx.memory(|m| m.focused());
        assert!(cancel_foc.is_some() && cancel_foc != Some(c1) && cancel_foc != Some(c2) && cancel_foc != Some(c3), "fourth stop must be Cancel button");
        run_key(&ctx, &mut app, Some(egui::Key::Enter));
        assert!(!app.link_ui.connect_read_ask, "Enter on Cancel must close connect_read_window");
        assert_eq!(app.display_name_for(Src::A), orig_name);

        // Re-open and press Enter on card 1 ("Select camera only").
        app.link_ui.connect_read_ask = true;
        run_key(&ctx, &mut app, None);
        run_key(&ctx, &mut app, None);
        run_key(&ctx, &mut app, Some(egui::Key::Enter));
        assert!(!app.link_ui.connect_read_ask, "Enter on card 1 must close connect_read_window");
        assert_eq!(app.display_name_for(Src::A), orig_name);
        assert!(app.status.contains("kept"), "status should note File A was kept: {}", app.status);

        // Re-open and press Escape.
        app.link_ui.connect_read_ask = true;
        run_key(&ctx, &mut app, Some(egui::Key::Escape));
        assert!(!app.link_ui.connect_read_ask);
        assert_eq!(app.display_name_for(Src::A), orig_name);
    }

    #[test]
    fn write_window_inline_skip_read_and_expert_restore_remembered_folds() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");

        // 1. Turning on Expert mode with no remembered folds leaves Sony menus expanded.
        app.prefs.flat_list = false;
        app.prefs.expert = true;
        app.sync_expert_state();
        app.prefs.folded = Default::default();
        app.prefs.folded_known.clear();
        app.folded = app.restore_remembered_folds();
        assert_eq!(app.folded, app.all_expanded_fold_keys(), "restore_remembered_folds must fall back to expanded menus");

        // 2. Inline "Skip read" button inside Write to camera clears the spinning BeforeWrite job and sets skip_pre_read_once.
        app.prefs.expert_skip_pre_write_read = false;
        app.link_ui.skip_pre_read_once = false;
        app.pending = Some((Review::Send, app.write_issues()));
        app.review_rev = app.revision();
        let result = std::sync::Arc::new(std::sync::Mutex::new(None));
        app.link_ui.camera_job = Some(CameraJob {
            kind: JobKind::BeforeWrite,
            started: std::time::Instant::now(),
            result,
            backup: None,
            agreed: None,
            as_b: false,
            timing: app.job_timing(),
            target: app.current_write_target(),
            skip_pre_read: false,
            skip_verify: false,
        });
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        let _ = w.click(&mut app, &said, Role::Button, "Skip read");
        let _ = w.settle(&mut app);
        assert!(app.link_ui.skip_pre_read_once, "Skip read must set skip_pre_read_once");
        assert!(app.link_ui.camera_job.is_none(), "Skip read must clear the spinning BeforeWrite job");
        assert!(app.link_ui.before_write.is_none(), "Skip read must clear any stale before_write snapshot");
    }

    #[test]
    fn clicking_left_pane_collapse_and_hovering_groups_never_deadlocks() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        app.prefs.flat_list = false;
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        app.prefs.groups_rail_mode = Some(RailMode::PinnedOpen);
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, t: f64, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1480.0, 900.0))),
                time: Some(t),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let _ = step(&mut w, &mut app, 1.0, vec![]);
        let out = step(&mut w, &mut app, 1.05, vec![]);
        let find_btn = |out: &egui::FullOutput, prefix: &str| -> egui::Pos2 {
            out.platform_output.accesskit_update.as_ref()
                .into_iter()
                .flat_map(|u| u.nodes.iter())
                .find_map(|(_, n)| {
                    if n.role() != Role::Button { return None; }
                    let lbl = n.label()?;
                    if !lbl.starts_with(prefix) { return None; }
                    let b = n.bounds()?;
                    Some(egui::pos2(((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32))
                })
                .unwrap_or_else(|| panic!("missing button starting with {prefix:?}"))
        };
        let click_at = |w: &mut Window, app: &mut App, t: f64, pos: egui::Pos2| {
            let _ = step(w, app, t, vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            ]);
            let _ = step(w, app, t + 0.02, vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
            ]);
            step(w, app, t + 0.05, vec![egui::Event::PointerMoved(pos)])
        };

        // 1. Click Menu collapse button (previously deadlocked inside ui.input -> pointer_over_floating_window).
        let menu_col = find_btn(&out, "Collapse Menu pane");
        let out2 = click_at(&mut w, &mut app, 1.1, menu_col);
        assert_eq!(app.prefs.tabs_rail_mode, Some(RailMode::PinnedCollapsed));

        // 2. Click Subgroups collapse button and hover Subgroups pane.
        let grp_col = find_btn(&out2, "Collapse Subgroups pane");
        let out3 = click_at(&mut w, &mut app, 1.2, grp_col);
        assert_eq!(app.prefs.groups_rail_mode, Some(RailMode::PinnedCollapsed));
        if let Some(gr) = app.nav_rail.groups_rect {
            let _ = step(&mut w, &mut app, 1.3, vec![egui::Event::PointerMoved(gr.center())]);
        }

        // 3. Re-open Menu & Subgroups with floating Settings open and click inside both panes.
        app.show_settings = true;
        let menu_exp = find_btn(&out3, "Expand & pin Menu pane open");
        let out4 = click_at(&mut w, &mut app, 1.4, menu_exp);
        let grp_exp = find_btn(&out4, "Expand & pin Subgroups pane open");
        let _ = click_at(&mut w, &mut app, 1.5, grp_exp);
        assert_eq!(app.prefs.tabs_rail_mode, Some(RailMode::PinnedOpen));
        assert_eq!(app.prefs.groups_rail_mode, Some(RailMode::PinnedOpen));
    }

    #[test]
    fn fresh_launch_defaults_both_left_panes_to_auto_expand_and_arrows_auto_close_under_stationary_pointer() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        app.prefs.flat_list = false;
        let tab0 = app.schema.tabs[0].clone();
        let grp0 = app.tab_groups(&tab0)[0].0.clone();
        app.view = View::Tab(tab0);
        app.group = Some(grp0);
        app.focus = Focus::Items;
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, width: f32, t: f64, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 860.0))),
                time: Some(t),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let key_ev = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };

        // 1. Fresh launch (None, None) defaults both Menu and Subgroups to AutoExpand across 1480, 1280, and 1024 pt.
        for (i, width) in [1480.0_f32, 1280.0, 1024.0].into_iter().enumerate() {
            let t = 1.0 + i as f64 * 0.1;
            let _ = step(&mut w, &mut app, width, t, vec![]);
            assert_eq!(app.tabs_rail_mode(&w.ctx), RailMode::AutoExpand, "width {width}: Menu must default to AutoExpand");
            assert_eq!(app.groups_rail_mode(&w.ctx), RailMode::AutoExpand, "width {width}: Subgroups must default to AutoExpand");
            assert!(!app.tabs_inline_open(&w.ctx) && !app.groups_inline_open(&w.ctx), "width {width}: both rails start collapsed");
        }

        // 2. Stationary pointer inside the expanded inline rail zone (x = 120, x = 260) must NOT prevent
        //    ArrowRight out of Subgroups/Menu from immediately auto-closing both panes.
        for (idx, (width, park_pt)) in [(1280.0_f32, egui::pos2(120.0, 300.0)), (1480.0_f32, egui::pos2(260.0, 300.0))].into_iter().enumerate() {
            let base = 2.0 + idx as f64 * 3.0;
            app.focus = Focus::Items;
            app.dismiss_rail_flyouts();
            let _ = step(&mut w, &mut app, width, base, vec![egui::Event::PointerMoved(park_pt)]);
            let _ = step(&mut w, &mut app, width, base + 0.05, vec![key_ev(egui::Key::ArrowLeft)]);
            let _ = step(&mut w, &mut app, width, base + 0.10, vec![]);
            assert_eq!(app.focus, Focus::Groups);
            assert!(app.groups_inline_open(&w.ctx), "ArrowLeft opens Subgroups inline at {width}");
            let _ = step(&mut w, &mut app, width, base + 0.15, vec![key_ev(egui::Key::ArrowLeft)]);
            let _ = step(&mut w, &mut app, width, base + 0.20, vec![]);
            assert_eq!(app.focus, Focus::Tabs);
            assert!(app.tabs_inline_open(&w.ctx) && app.groups_inline_open(&w.ctx), "second ArrowLeft opens both rails inline at {width}");

            // Wait 0.5 s with no PointerMoved: stationary pointer must NOT latch hover_expand_*.
            let _ = step(&mut w, &mut app, width, base + 0.75, vec![]);
            assert!(!app.nav_rail.hover_expand_tabs && !app.nav_rail.hover_expand_groups, "stationary pointer at {park_pt:?} must not latch hover_expand");

            // ArrowRight back to Subgroups closes Menu immediately; second ArrowRight to Items closes Subgroups immediately.
            let _ = step(&mut w, &mut app, width, base + 0.80, vec![key_ev(egui::Key::ArrowRight)]);
            let _ = step(&mut w, &mut app, width, base + 0.85, vec![]);
            assert_eq!(app.focus, Focus::Groups);
            assert!(!app.tabs_inline_open(&w.ctx) && app.groups_inline_open(&w.ctx), "ArrowRight to Subgroups closes Menu immediately at {width}");
            let _ = step(&mut w, &mut app, width, base + 0.90, vec![key_ev(egui::Key::ArrowRight)]);
            let _ = step(&mut w, &mut app, width, base + 0.95, vec![]);
            assert_eq!(app.focus, Focus::Items);
            assert!(!app.tabs_inline_open(&w.ctx) && !app.groups_inline_open(&w.ctx), "ArrowRight to Items closes both rails immediately at {width}");
        }

        // 3. Hover-opened Menu does NOT steal Focus::Items; Escape closes both rails immediately and stays closed
        //    under a stationary pointer; a real PointerMoved re-enables hover auto-expand.
        let tabs_pt = app.nav_rail.tabs_rect.expect("tabs_rect").center();
        let _ = step(&mut w, &mut app, 1280.0, 10.0, vec![egui::Event::PointerMoved(tabs_pt)]);
        let _ = step(&mut w, &mut app, 1280.0, 10.30, vec![egui::Event::PointerMoved(tabs_pt)]);
        assert!(app.tabs_inline_open(&w.ctx) && app.groups_inline_open(&w.ctx), "hover >= 200ms opens both rails");
        assert_eq!(app.focus, Focus::Items, "hover must not steal keyboard focus from Items");
        let _ = step(&mut w, &mut app, 1280.0, 10.35, vec![key_ev(egui::Key::Escape)]);
        let _ = step(&mut w, &mut app, 1280.0, 10.40, vec![]);
        assert_eq!(app.focus, Focus::Items);
        assert!(!app.tabs_inline_open(&w.ctx) && !app.groups_inline_open(&w.ctx), "Escape closes both hover-opened rails immediately");
        // Wait 0.4 s with no movement: rails stay closed.
        let _ = step(&mut w, &mut app, 1280.0, 10.90, vec![]);
        assert!(!app.tabs_inline_open(&w.ctx) && !app.groups_inline_open(&w.ctx), "rails stay closed while pointer stays still");
        // A real PointerMoved to a different coordinate re-enables hover auto-expand.
        let moved_pt = egui::pos2(tabs_pt.x + 2.0, tabs_pt.y + 4.0);
        let _ = step(&mut w, &mut app, 1280.0, 11.00, vec![egui::Event::PointerMoved(moved_pt)]);
        let _ = step(&mut w, &mut app, 1280.0, 11.30, vec![egui::Event::PointerMoved(moved_pt)]);
        assert!(app.tabs_inline_open(&w.ctx) && app.groups_inline_open(&w.ctx), "real pointer move re-enables hover auto-expand");
    }

    #[test]
    fn top_bar_shortcuts_tooltips_and_settings_table_completeness() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.link_ui.show_connect = false;
        app.show_settings = false;
        app.mode = Mode::Edit;
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let key_ev = |key: egui::Key, modifiers: egui::Modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let _ = step(&mut w, &mut app, vec![]);
        let _ = step(&mut w, &mut app, vec![]);

        // Mode switches: Cmd+2 -> Compare, Cmd+1 -> Edit, Alt+2 -> Compare, Alt+1 -> Edit
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Num2, egui::Modifiers::COMMAND)]);
        assert!(app.mode == Mode::Compare, "Cmd+2 switches to Compare");
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Num1, egui::Modifiers::COMMAND)]);
        assert!(app.mode == Mode::Edit, "Cmd+1 switches to Edit");
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Num2, egui::Modifiers::ALT)]);
        assert!(app.mode == Mode::Compare, "Alt+2 switches to Compare");
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Num1, egui::Modifiers::ALT)]);
        assert!(app.mode == Mode::Edit, "Alt+1 switches to Edit");

        // Camera Connect: Cmd+K toggles Connect window open and closed
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::K, egui::Modifiers::COMMAND)]);
        assert!(app.link_ui.show_connect, "Cmd+K opens Connect window");
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(!app.link_ui.show_connect, "Escape closes Connect window");

        // Exact modifier matching: Shift+Cmd+W and Alt+Cmd+W must NEVER trigger Close file (Cmd+W)
        assert!(app.doc.is_some());
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::W, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT)]);
        assert!(app.doc.is_some(), "Shift+Cmd+W (Write) must not close file");
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::W, egui::Modifiers::COMMAND | egui::Modifiers::ALT)]);
        assert!(app.doc.is_some(), "Alt+Cmd+W (Write alias) must not close file");

        // F10 enters and exits Top Bar Row 1
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::F10, egui::Modifiers::NONE)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.top_bar_focus.map(|t| t.row), Some(TopBarRow::Row1), "F10 enters TopBar Row1");

        // Cmd+F works even while top_bar_focus is active and stays on SEARCH_ID
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::F, egui::Modifiers::COMMAND)]);
        let _ = step(&mut w, &mut app, vec![]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(w.ctx.memory(|m| m.focused()), Some(egui::Id::unique(SEARCH_ID)), "Cmd+F keeps focus on SEARCH_ID");
        assert_eq!(app.top_bar_focus.map(|t| t.row), Some(TopBarRow::Row2), "Cmd+F anchors top_bar_focus on Row2");
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Escape, egui::Modifiers::NONE)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert!(app.top_bar_focus.is_none(), "Escape from empty SEARCH_ID exits top_bar_focus");

        // Dropdown menu mnemonics open File/View triggers (OS-aware)
        let is_mac = is_mac_os(&w.ctx);
        let mnem_mods = menu_mnemonic_shortcut(is_mac, egui::Key::F).modifiers;
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::F, mnem_mods)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert!(app.any_popup_or_menu_open(&w.ctx), "File menu mnemonic opens dropdown");
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Escape, egui::Modifiers::NONE)]);
        let _ = step(&mut w, &mut app, vec![]);
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Escape, egui::Modifiers::NONE)]);
        let _ = step(&mut w, &mut app, vec![]);

        // Settings > Keyboard shortcuts table lists all new Top Row 1 shortcuts
        app.show_settings = true;
        app.settings_tab = SettingsTab::Appearance;
        let out_top = step(&mut w, &mut app, vec![]);
        let out_settled = step(&mut w, &mut app, vec![]);
        let _ = step(
            &mut w,
            &mut app,
            vec![
                egui::Event::PointerMoved(egui::pos2(720.0, 450.0)),
                egui::Event::MouseWheel { phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -900.0),
                    modifiers: egui::Modifiers::NONE, },
            ],
        );
        let out_scrolled = step(&mut w, &mut app, vec![]);
        let _ = step(
            &mut w,
            &mut app,
            vec![
                egui::Event::PointerMoved(egui::pos2(720.0, 450.0)),
                egui::Event::MouseWheel { phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -900.0),
                    modifiers: egui::Modifiers::NONE, },
            ],
        );
        let out_scrolled2 = step(&mut w, &mut app, vec![]);
        let mut texts = Vec::new();
        fn gather_text(s: &egui::Shape, out: &mut Vec<String>) {
            match s {
                egui::Shape::Text(t) => out.push(t.galley.job.text.clone()),
                egui::Shape::Vec(v) => v.iter().for_each(|c| gather_text(c, out)),
                _ => {}
            }
        }
        for out in [&out_top, &out_settled, &out_scrolled, &out_scrolled2] {
            for cs in &out.shapes {
                gather_text(&cs.shape, &mut texts);
            }
        }
        let joined = texts.join("\n");
        for expected in [
            format_shortcut(&w.ctx, &KEY_MODE_EDIT),
            format_shortcut(&w.ctx, &KEY_MODE_COMPARE),
            format_shortcut(&w.ctx, &KEY_CAMERA),
            format_shortcut(&w.ctx, &KEY_READ),
            format_shortcut(&w.ctx, &KEY_WRITE),
            "F10".to_string(),
            "F6".to_string(),
        ] {
            assert!(joined.contains(&expected), "Settings > Keyboard shortcuts missing '{expected}'");
        }
    }

    #[test]
    fn universal_space_focus_stability_and_mouse_escape_invariants() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.prefs.tabs_rail_mode = Some(RailMode::AutoExpand);
        app.prefs.groups_rail_mode = Some(RailMode::AutoExpand);
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 860.0))),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let key_ev = |key: egui::Key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = step(&mut w, &mut app, vec![]);
        let _ = step(&mut w, &mut app, vec![]);

        // 1. Space on Compare in TopBar Row1 keeps top_bar_focus anchored on Compare (never ejects user!)
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::F6)]);
        let _ = step(&mut w, &mut app, vec![]);
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::ArrowRight)]); // Edit -> Compare
        let _ = step(&mut w, &mut app, vec![]);
        let cmp_id = app.top_bar_focus.and_then(|tb| tb.active_id).expect("Compare button id");
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Space)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert!(app.mode == Mode::Compare, "Space activates Compare");
        assert!(app.top_bar_focus.is_some(), "Space on Compare must NOT eject top_bar_focus");
        assert_eq!(app.top_bar_focus.and_then(|tb| tb.active_id), Some(cmp_id), "focus stays on Compare id");

        // Space back to Edit stays anchored on Edit id
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::ArrowLeft)]);
        let _ = step(&mut w, &mut app, vec![]);
        let edit_id = app.top_bar_focus.and_then(|tb| tb.active_id).expect("Edit button id");
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Space)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert!(app.mode == Mode::Edit, "Space activates Edit");
        assert!(app.top_bar_focus.is_some(), "Space on Edit must NOT eject top_bar_focus");
        assert_eq!(app.top_bar_focus.and_then(|tb| tb.active_id), Some(edit_id), "focus stays on Edit id");

        // 2. Compare cmp_bar_focus Clear clamps immediately and stays in-bounds with valid id
        app.mode = Mode::Compare;
        app.cols = vec![Col::a(0), Col::a(1)];
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Escape)]);
        let _ = step(&mut w, &mut app, vec![]);
        let pr = app.cmp_mem.cmp_presets_row_idx.get();
        let row_len = app.cmp_mem.cmp_bar_rows.borrow().get(pr).map_or(0, Vec::len);
        assert!(row_len >= 2);
        app.focus = Focus::Items;
        app.cmp_mem.cmp_bar_focus = Some((pr, row_len - 1));
        app.cmp_mem.cmp_bar_focus_id = app.cmp_mem.cmp_bar_rows.borrow()[pr].last().copied();
        let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::Space)]); // activates Clear
        let _ = step(&mut w, &mut app, vec![]);
        assert!(app.cols.is_empty(), "Clear empties Compare columns");
        if let Some((r, c)) = app.cmp_mem.cmp_bar_focus {
            let rows = app.cmp_mem.cmp_bar_rows.borrow();
            assert!(r < rows.len() && c < rows[r].len(), "cmp_bar_focus must stay in bounds after Clear: ({r},{c})");
            assert!(app.cmp_mem.cmp_bar_focus_id.is_some(), "cmp_bar_focus_id stays valid after Clear");
        }

        // 3. Settings tab bar traverses all 6 tabs without stalling at index 4
        app.show_settings = true;
        app.settings_tab = SettingsTab::Appearance;
        let _ = step(&mut w, &mut app, vec![]);
        let mut seen_tabs = vec![app.settings_tab];
        for _ in 0..SettingsTab::ALL.len() {
            let focused_tab = SettingsTab::ALL.iter().position(|t| *t == app.settings_tab).unwrap_or(0);
            assert!(focused_tab < SettingsTab::ALL.len());
            app.settings_tab = SettingsTab::ALL[(focused_tab + 1) % SettingsTab::ALL.len()];
            seen_tabs.push(app.settings_tab);
            let _ = step(&mut w, &mut app, vec![]);
        }
        for t in SettingsTab::ALL {
            assert!(seen_tabs.contains(&t), "Settings tab {t:?} must be reachable");
        }
        app.show_settings = false;

        // 4. Memories ArrowDown/ArrowUp in Focus::Items must NOT switch view away from View::Memories
        app.mode = Mode::Edit;
        if app.has_memories() {
            app.view = View::Memories;
            app.focus = Focus::Items;
            let _ = step(&mut w, &mut app, vec![]);
            let _ = step(&mut w, &mut app, vec![key_ev(egui::Key::ArrowDown)]);
            let _ = step(&mut w, &mut app, vec![]);
            assert_eq!(app.view, View::Memories, "ArrowDown in Memories Focus::Items must stay in View::Memories");
        }
    }

    #[test]
    fn multi_viewport_unclipped_focus_rings_and_stationary_pointer_invariants() {
        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.prefs.tabs_rail_mode = Some(RailMode::AutoExpand);
        app.prefs.groups_rail_mode = Some(RailMode::AutoExpand);
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, width: f32, height: f32, t: f64, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))),
                time: Some(t),
                events: crate::test_support::with_test_modifiers(events),
                ..Default::default()
            };
            w.ctx.run_ui(input, |ui| app.run_root_ui(ui))
        };
        let key_ev = |key: egui::Key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        fn check_focus_rings(s: &egui::Shape, clip: egui::Rect, col: Color32, count: &mut usize) {
            match s {
                egui::Shape::Rect(r) if r.stroke.color == col && (r.stroke.width - 1.5).abs() < 0.15 => {
                    *count += 1;
                    assert!(
                        r.rect.min.x >= clip.min.x - 1.0
                            && r.rect.min.y >= clip.min.y - 1.0
                            && r.rect.max.x <= clip.max.x + 1.0
                            && r.rect.max.y <= clip.max.y + 1.0,
                        "focus ring {:?} clipped by {:?}",
                        r.rect,
                        clip
                    );
                }
                egui::Shape::Vec(v) => v.iter().for_each(|c| check_focus_rings(c, clip, col, count)),
                _ => {}
            }
        }
        for (vi, (vw, vh)) in [(1024.0_f32, 720.0_f32), (1280.0, 860.0), (1440.0, 900.0)].into_iter().enumerate() {
            let t0 = 1.0 + vi as f64 * 4.0;
            // Park pointer over left rail area BEFORE startup/F6 and ensure stationary pointer never steals focus.
            app.mode = Mode::Edit;
            app.view = View::Main;
            app.focus = Focus::Items;
            app.top_bar_focus = None;
            let _ = step(&mut w, &mut app, vw, vh, t0, vec![egui::Event::PointerMoved(egui::pos2(70.0, 220.0))]);
            let _ = step(&mut w, &mut app, vw, vh, t0 + 0.05, vec![key_ev(egui::Key::F6)]);
            let out_tb = step(&mut w, &mut app, vw, vh, t0 + 0.50, vec![]);
            assert!(app.top_bar_focus.is_some(), "stationary pointer must not steal top_bar_focus at {vw}x{vh}");
            let focus_col = tone::focus(&w.ctx.global_style().visuals);
            let mut n = 0usize;
            for cs in &out_tb.shapes {
                check_focus_rings(&cs.shape, cs.clip_rect, focus_col, &mut n);
            }
            assert!(n >= 1, "expected visible unclipped TopBar focus ring at {vw}x{vh}");

            // Exit TopBar to Compare matrix and verify focus rings stay inside clip_rect
            app.top_bar_focus = None;
            app.mode = Mode::Compare;
            app.cols = vec![Col::a(0), Col::a(1)];
            app.focus = Focus::Items;
            let out_cmp = step(&mut w, &mut app, vw, vh, t0 + 0.80, vec![key_ev(egui::Key::ArrowDown)]);
            let mut nc = 0usize;
            for cs in &out_cmp.shapes {
                check_focus_rings(&cs.shape, cs.clip_rect, focus_col, &mut nc);
            }
        }
    }

    #[test]
    fn pinned_compact_detail_header_dedup_collapse_and_scroll_invariants() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        assert_eq!(app.prefs.clean_ai_help_mode(), AiHelpMode::Brief, "Fresh default must be Brief");
        // Pick Creative Look (hybrid panel) and a normal setting with many options.
        let cl = app.schema.settings.iter().find(|s| s.row.as_slice() == ["Creative Look"]).unwrap().clone();
        let cl_tab = cl.tab.clone();
        let cl_grp = cl.group.clone();
        app.select(Some(View::Tab(cl_tab.clone())), Some(cl_grp.clone()), Some((&cl.name, &cl.key)));
        app.focus = Focus::Detail;
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, h: f32, events: Vec<egui::Event>| {
            w.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, h))),
                    events: crate::test_support::with_test_modifiers(events),
                    ..Default::default()
                },
                |__root_ui| app.run_root_ui(__root_ui),
            )
        };
        let find_y = |shapes: &[egui::epaint::ClippedShape], needle: &str| -> Option<f32> {
            shapes.iter().find_map(|cs| match &cs.shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text.contains(needle) && t.pos.x > 700.0 => Some(t.pos.y),
                _ => None,
            })
        };
        let out_hi = step(&mut w, &mut app, 760.0, vec![]);
        let g_y1 = find_y(&out_hi.shapes, "Guide:").expect("Creative Look Guide bar");
        let _ = step(&mut w, &mut app, 760.0, vec![egui::Event::MouseWheel { phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -400.0),
            modifiers: egui::Modifiers::NONE, }]);
        let out_scrolled = step(&mut w, &mut app, 760.0, vec![]);
        let g_y2 = find_y(&out_scrolled.shapes, "Guide:").expect("Creative Look Guide bar after scroll");
        assert!((g_y1 - g_y2).abs() <= 1.0, "Pinned Guide bar shifted during scroll: {g_y1} -> {g_y2}");

        // Short viewport height cap check on a normal long-option setting (Focus Area or White Balance).
        let big = app.schema.settings.iter().find(|s| s.values.len() >= 10 && !s.row.is_empty() && s.row.as_slice() != ["Creative Look"]).unwrap().clone();
        app.select(Some(View::Tab(big.tab.clone())), Some(big.group.clone()), Some((&big.name, &big.key)));
        let out_short = step(&mut w, &mut app, 560.0, vec![]);
        let top_y = find_y(&out_short.shapes, "Guide:").expect("normal setting Guide bar");
        let max_opt_y = out_short.shapes.iter().filter_map(|cs| match &cs.shape {
            egui::epaint::Shape::Text(t) if t.pos.x > 750.0 && t.galley.job.text == big.values[0].1 => Some(t.pos.y),
            _ => None,
        }).next();
        if let Some(oy) = max_opt_y {
            assert!(oy > top_y, "options ({oy}) must render below Guide bar ({top_y})");
        }

        // Custom Key/Dial Set. (stills & movies): clicking an option must keep Guide & child summary pinned at the very top above the context panel.
        for menu_name in ["Still", "Movie"] {
            app.set_menu(menu_name);
            let ck_opt = app.schema.settings.iter()
                .find(|s| s.row.as_slice() == ["Custom Key/Dial Set."] && s.scalar && s.values.len() >= 2
                    && (s.camera_help().is_some() || !s.ai_brief().is_empty()))
                .cloned();
            let Some(ck) = ck_opt else { continue };
            let ck_fid = app.tab_groups(&ck.tab).into_iter()
                .find(|(g, _, _)| g == &ck.group)
                .and_then(|(_, _, rows)| {
                    app.view_lines(&ck.tab, &ck.group, &rows).into_iter().find_map(|l| match l {
                        Line::Heading { label, path, at, .. } if label == "Custom Key/Dial Set." => Some(menu_rows::fold_id(&path, &at)),
                        _ => None,
                    })
                });
            let Some(ck_fid) = ck_fid else { continue };
            app.select(Some(View::Tab(ck.tab.clone())), Some(ck.group.clone()), None);
            app.item = None;
            app.item_key = None;
            app.item_head = Some(ck_fid);
            app.focus = Focus::Detail;
            let _ = step(&mut w, &mut app, 760.0, vec![]);
            let out_panel = step(&mut w, &mut app, 760.0, vec![]);
            let y_panel = find_y(&out_panel.shapes, "Guide:").expect("Custom Key/Dial Set. panel Guide bar");

            app.select(Some(View::Tab(ck.tab.clone())), Some(ck.group.clone()), Some((&ck.name, &ck.key)));
            app.focus = Focus::Detail;
            let _ = step(&mut w, &mut app, 760.0, vec![]);
            let _ = step(&mut w, &mut app, 760.0, vec![]);
            let out_opt = step(&mut w, &mut app, 760.0, vec![]);
            let ps = egui::containers::panel::PanelState::load(&w.ctx, app.nav_rail.detail_ctx_split_top_id.expect("detail_ctx_split_top_id"))
                .expect("detail_ctx_split_top must exist for Custom Key/Dial Set. option");
            let top_rect = ps.outer_rect;
            let y_opt = find_y(&out_opt.shapes, "Guide:").expect("Custom Key/Dial Set. option Guide bar");
            assert!((y_opt - y_panel).abs() <= 2.0, "{menu_name}: Guide bar moved from {y_panel} to {y_opt} when selecting Custom Key option");
            assert!(y_opt < top_rect.min.y, "{menu_name}: Guide bar ({y_opt}) must stay strictly above context panel ({top_rect:?})");
            let guide_prefix: String = ck.camera_help().unwrap_or_else(|| ck.ai_brief())
                .split_whitespace().take(3).collect::<Vec<_>>().join(" ");
            assert!(
                out_opt.shapes.iter().any(|cs| match &cs.shape {
                    egui::epaint::Shape::Text(t) => t.pos.x > 700.0 && t.pos.y < top_rect.min.y && t.galley.job.text.contains(&guide_prefix),
                    _ => false,
                }),
                "{menu_name}: child summary '{guide_prefix}' must render above context panel ({top_rect:?})"
            );
            assert!(
                !out_opt.shapes.iter().any(|cs| match &cs.shape {
                    egui::epaint::Shape::Text(t) => t.pos.x >= top_rect.min.x - 4.0 && t.pos.y >= top_rect.min.y && t.galley.job.text.contains("Guide:"),
                    _ => false,
                }),
                "{menu_name}: no Guide bar may render in the middle below top_rect.min.y ({top_rect:?})"
            );
        }

        // Collapse via Guide disclosure button -> switches to Off and remembers Detailed on expand.
        app.set_ai_help_mode(AiHelpMode::Detailed);
        let (_, said_det) = w.settle(&mut app);
        let (_, said_off) = w.click(&mut app, &said_det, Role::Button, "Guide");
        assert_eq!(app.prefs.clean_ai_help_mode(), AiHelpMode::Off, "Guide disclosure must collapse Detailed -> Off");
        let (_, _said_back) = w.click(&mut app, &said_off, Role::Button, "Guide");
        assert_eq!(app.prefs.clean_ai_help_mode(), AiHelpMode::Detailed, "Guide disclosure must restore Detailed");
    }

    #[test]
    fn memories_keyboard_traversal_modes_slots_filters_and_table() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        app.view = View::Memories;
        app.focus = Focus::Tabs;
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| {
            w.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 860.0))),
                    events: crate::test_support::with_test_modifiers(events),
                    ..Default::default()
                },
                |__root_ui| app.run_root_ui(__root_ui),
            )
        };
        let key = |k: egui::Key| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = step(&mut w, &mut app, vec![]);
        let _ = step(&mut w, &mut app, vec![]);

        // ArrowRight from Focus::Tabs enters Memories Band 0 (Shooting Mode bank bar).
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]);
        assert_eq!(app.focus, Focus::Items);
        assert_eq!(app.cmp_mem.mem_bar_focus.map(|(r, _)| r), Some(0), "ArrowRight must land on Shooting Mode bar (row 0)");

        // Step right across Stills' Compare-style pills ([Stills:] [Live] [1] [2] [3]):
        // 1) Toggle Live off (leaving [1, 2, 3]), then toggle 3 off (leaving [1, 2] selected individually).
        assert_eq!(app.active_memory_columns(&[1, 2, 3]), vec![0, 1, 2, 3]);
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]); // col 1: Stills Live
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Space)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.active_memory_columns(&[1, 2, 3]), vec![1, 2, 3], "Space on Live pill toggles Live off");
        for _ in 0..3 {
            let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]); // cols 2, 3, 4: 1, 2, 3
        }
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Space)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.active_memory_columns(&[1, 2, 3]), vec![1, 2], "Space on 3 pill leaves 1 and 2 selected individually");

        // 2) Step right to Movie: (col 5) and press Space: Compare-style multi-mode toggling adds Movie alongside
        //    the currently selected Stills slots ([Stills 1, Stills 2, Movie Live, Movie 1, Movie 2, Movie 3]),
        //    and pressing Space on Movie: a second time toggles Movie back off!
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]);
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Space)]);
        let _ = step(&mut w, &mut app, vec![]);
        let banks_now = app.memory_bank_list();
        let dial_now = app.dial_sets();
        assert_eq!(
            app.active_mem_cols(&banks_now, &dial_now),
            vec![
                crate::pages::memories::MemCol::Slot(1),
                crate::pages::memories::MemCol::Slot(2),
                crate::pages::memories::MemCol::Live("Movie".into()),
                crate::pages::memories::MemCol::Slot(4),
                crate::pages::memories::MemCol::Slot(5),
                crate::pages::memories::MemCol::Slot(6),
            ],
            "Space on Movie: must add Movie columns alongside Stills 1 & 2"
        );
        // Step right to Movie 1 (col 7), toggle Movie: off first, then toggle Movie 1 on and Stills 2 off -> [Stills 1, Movie 1]!
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Space)]); // turn Movie: back off -> [Stills 1, Stills 2]
        let _ = step(&mut w, &mut app, vec![]);
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]); // col 6: Movie Live
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]); // col 7: Movie 1
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Space)]); // add Movie 1 -> [Stills 1, Stills 2, Movie 1]
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(
            app.active_mem_cols(&banks_now, &dial_now),
            vec![
                crate::pages::memories::MemCol::Slot(1),
                crate::pages::memories::MemCol::Slot(2),
                crate::pages::memories::MemCol::Slot(4),
            ],
            "Toggling Movie 1 must select Still Memory 1, Still Memory 2, and Movie Memory 1 together"
        );
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Space)]); // turn Movie 1 off -> [Stills 1, Stills 2]
        let _ = step(&mut w, &mut app, vec![]);

        // Return to Stills: (row 0, col 0) and press Space to select all Stills columns ([Live, 1, 2, 3]).
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Home)]);
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Space)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert!(matches!(app.cmp_mem.mem_bank, crate::pages::memories::MemBank::Dial), "Home+Space must return to Dial (M1–M3)");
        assert_eq!(app.active_memory_columns(&[1, 2, 3]), vec![0, 1, 2, 3], "Activating Stills: selects Live, 1, 2, 3 together");

        // ArrowDown enters slot cards row (row 1 = M1), ArrowRight + Space selects M2, then M3!
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowDown)]);
        assert_eq!(app.cmp_mem.mem_bar_focus, Some((1, 0)), "ArrowDown from Shooting Mode must land on M1 card");
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]);
        let id_m2 = app.cmp_mem.mem_bar_focus_id;
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Space)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.cmp_mem.mem_selected_slot, Some(2), "Space on M2 card must select slot 2");
        assert_eq!(app.cmp_mem.mem_bar_focus_id, id_m2, "Focus must stay anchored on M2 card after Space");
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]);
        let id_m3 = app.cmp_mem.mem_bar_focus_id;
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Space)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.cmp_mem.mem_selected_slot, Some(3), "Space on M3 card must select slot 3");
        assert_eq!(app.cmp_mem.mem_bar_focus_id, id_m3, "Focus must stay anchored on M3 card after Space");

        // Turn off Only-diff so table rows and category chips exist, then walk down through filters -> categories -> table rows.
        app.prefs.memories_only_diff = false;
        let _ = step(&mut w, &mut app, vec![]);
        for _ in 0..8 {
            let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowDown)]);
        }
        assert!(app.cmp_mem.mem_bar_focus.is_none(), "Downward traversal must reach Memories table (focus={:?})", app.cmp_mem.mem_bar_focus);

        // Step down several more stops in the Memories table, arrow Left to Focus::Tabs, and arrow Right back:
        // focus must resume at the exact table row where it left, never resetting to the top Shooting Mode bar or row 0.
        for _ in 0..4 {
            let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowDown)]);
        }
        let cursor_key = egui::Id::unique(("mem_row_cursor", app.active_memory_columns(&[1, 2, 3])));
        let saved_cursor = w.ctx.data(|d| d.get_temp::<usize>(cursor_key)).unwrap_or(0);
        assert!(saved_cursor >= 4, "expected Memories table cursor >= 4, got {saved_cursor}");

        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowLeft)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.focus, Focus::Tabs, "ArrowLeft at col 0 must move focus to Focus::Tabs");

        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.focus, Focus::Items, "ArrowRight from Focus::Tabs must re-enter Memories");
        assert!(
            app.cmp_mem.mem_bar_focus.is_none(),
            "Re-entering Memories after leaving from table must return to the table, not top bars: {:?}",
            app.cmp_mem.mem_bar_focus
        );
        let resumed_cursor = w.ctx.data(|d| d.get_temp::<usize>(cursor_key)).unwrap_or(0);
        assert_eq!(resumed_cursor, saved_cursor, "Memories table row cursor must stay where it left off");

        // Tab -> Focus::Tabs -> Tab -> Focus::Items also preserves the exact table row.
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Tab)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.focus, Focus::Tabs);
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Tab)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.focus, Focus::Items);
        assert!(app.cmp_mem.mem_bar_focus.is_none());
        assert_eq!(w.ctx.data(|d| d.get_temp::<usize>(cursor_key)).unwrap_or(0), saved_cursor);
        assert_eq!(app.view, View::Memories);
    }

    #[test]
    fn unedited_active_submenu_summaries_render_strong_white_not_orange_focus_or_edit() {
        fn collect_text_colors(shape: &egui::Shape, out: &mut Vec<(String, Color32)>) {
            match shape {
                egui::Shape::Text(t) => {
                    let txt = t.galley.job.text.clone();
                    let col = t
                        .override_text_color
                        .or_else(|| t.galley.job.sections.first().map(|s| s.format.color))
                        .unwrap_or(Color32::TRANSPARENT);
                    out.push((txt, col));
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        collect_text_colors(s, out);
                    }
                }
                _ => {}
            }
        }

        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.mode = Mode::Edit;
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App| {
            w.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1380.0, 960.0))),
                    ..Default::default()
                },
                |__root_ui| app.run_root_ui(__root_ui),
            )
        };
        let _ = step(&mut w, &mut app);
        let v = w.ctx.global_style().visuals.clone();
        let focus_orange = tone::focus(&v);
        let edit_orange = tone::edit(&v);
        let strong_white = v.strong_text_color();
        assert_ne!(strong_white, focus_orange);
        assert_ne!(strong_white, edit_orange);

        // Sweep unedited active submenu summary rows across Shooting, Focus, Playback, and Setup:
        // none of their unselected summary values ("...  ›") may render in focus_orange or edit_orange.
        for (tab, grp, row_label) in [
            ("Shooting", "Image Quality/Rec", "Image Quality Settings"),
            ("Shooting", "Media", "Rec. Media Settings"),
            ("Focus", "AF/MF", "Preset Focus/Zoom"),
            ("Playback", "Selection/Memo", "Rating Set(Custom Key)"),
            ("Playback", "Playback Option", "Aspect Marker Disp."),
            ("Setup", "Finder/Monitor", "Viewfinder Bright."),
        ] {
            app.select(Some(View::Tab(tab.to_string())), Some(grp.to_string()), None);
            app.item = None;
            app.item_key = None;
            app.item_head = None;
            app.focus = Focus::Groups;
            let _ = step(&mut w, &mut app);
            let out = step(&mut w, &mut app);
            let mut painted = Vec::new();
            for cs in &out.shapes {
                collect_text_colors(&cs.shape, &mut painted);
            }
            assert!(
                painted.iter().any(|(t, _)| t == row_label),
                "expected row {row_label:?} in {tab} > {grp}"
            );
            for (txt, col) in painted.iter().filter(|(t, _)| t.ends_with("  ›")) {
                assert_ne!(
                    *col, focus_orange,
                    "{tab} > {grp} ({row_label}): unedited summary {txt:?} rendered in focus orange instead of white/grey"
                );
                assert_ne!(
                    *col, edit_orange,
                    "{tab} > {grp} ({row_label}): unedited summary {txt:?} rendered in edit orange"
                );
            }
            if row_label == "Rating Set(Custom Key)" {
                let (_, sum_col) = painted
                    .iter()
                    .find(|(t, _)| t.contains(" active  ›"))
                    .expect("Rating Set(Custom Key) active summary");
                assert_eq!(*sum_col, strong_white, "active unedited submenu summary must use strong_text_color");
            }
        }

        // Once a child inside Rating Set(Custom Key) is actually edited, both the label and summary turn edit_orange.
        let star_s = app
            .schema
            .settings
            .iter()
            .find(|s| s.row.first().map(String::as_str) == Some("Rating Set(Custom Key)"))
            .expect("Rating Set(Custom Key) setting")
            .clone();
        let cur = app.doc.as_ref().and_then(|d| d.value(0, star_s.slot())).unwrap_or(0);
        let next = star_s
            .values
            .iter()
            .map(|&(val, _)| val)
            .find(|&val| val != cur)
            .expect("alternate star toggle value");
        app.apply(vec![Action::Set(0, star_s.slot(), next)]);
        app.select(Some(View::Tab("Playback".to_string())), Some("Selection/Memo".to_string()), None);
        app.item = None;
        app.item_key = None;
        app.item_head = None;
        app.focus = Focus::Groups;
        let _ = step(&mut w, &mut app);
        let out_ed = step(&mut w, &mut app);
        let mut painted_ed = Vec::new();
        for cs in &out_ed.shapes {
            collect_text_colors(&cs.shape, &mut painted_ed);
        }
        let (_, ed_lbl_col) = painted_ed
            .iter()
            .find(|(t, _)| t.contains("Rating Set(Custom Key)"))
            .expect("edited Rating Set(Custom Key) label");
        let (_, ed_sum_col) = painted_ed
            .iter()
            .find(|(t, _)| t.contains(" active  ›"))
            .expect("edited Rating Set(Custom Key) summary");
        assert_eq!(*ed_lbl_col, edit_orange, "edited submenu label must render in edit_orange");
        assert_eq!(*ed_sum_col, edit_orange, "edited submenu summary must render in edit_orange");
    }

    #[test]
    fn memories_shooting_mode_bar_reachable_from_topbar_table_clicks_and_openers() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_by_camera_now("ILCE-1M2", "4.00");
        app.prefs.memories_only_diff = false;
        app.mode = Mode::Edit;
        let mut w = Window::new();
        let step = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| {
            w.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 860.0))),
                    events: crate::test_support::with_test_modifiers(events),
                    ..Default::default()
                },
                |__root_ui| app.run_root_ui(__root_ui),
            )
        };
        let key = |k: egui::Key| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };

        // 1. Entering View::Memories on a fresh frame (before `mem_bar_rows` has rendered once, as compact rail
        //    and "Open Memories 1, 2, 3 ›" do) lands directly on Shooting Mode (row 0, col 0), never the table.
        app.view = View::Main;
        let _ = step(&mut w, &mut app, vec![]);
        assert!(app.cmp_mem.mem_bar_rows.borrow().is_empty());
        app.view = View::Memories;
        app.enter_memories_pane(&w.ctx);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(app.focus, Focus::Items);
        assert_eq!(
            app.cmp_mem.mem_bar_focus,
            Some((0, 0)),
            "First entry into Memories must land on Shooting Mode bar (0, 0)"
        );

        // 2. ArrowUp from Shooting Mode enters TopBar Row2, and ArrowDown right back out of TopBar Row2
        //    returns directly to Shooting Mode (row 0) instead of skipping past it into the bottom table!
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]); // (0, 1)
        assert_eq!(app.cmp_mem.mem_bar_focus, Some((0, 1)));
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowUp)]);
        assert_eq!(app.top_bar_focus.map(|t| t.row), Some(TopBarRow::Row2), "ArrowUp from Shooting Mode enters TopBar Row2");
        let _ = step(&mut w, &mut app, vec![]);
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowDown)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert!(app.top_bar_focus.is_none(), "ArrowDown exits TopBar Row2");
        assert_eq!(
            app.cmp_mem.mem_bar_focus,
            Some((0, 1)),
            "ArrowDown from TopBar Row2 must land back on Shooting Mode (row 0), never skipping to the table"
        );

        // 3. Even when deep inside the Memories table (`mem_bar_focus == None`), pressing F6 -> Row1 -> ArrowDown -> Row2
        //    -> ArrowDown enters Shooting Mode (row 0); and from deep in the table, Home jumps to row 0 of the table
        //    and a second Home jumps straight up to Shooting Mode (0, 0)!
        for _ in 0..8 {
            let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowDown)]);
        }
        assert!(app.cmp_mem.mem_bar_focus.is_none(), "expected table focus");
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowDown)]);
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowDown)]);
        let cursor_key = egui::Id::unique(("mem_row_cursor", app.active_memory_columns(&[1, 2, 3])));
        assert!(w.ctx.data(|d| d.get_temp::<usize>(cursor_key)).unwrap_or(0) >= 2);

        let _ = step(&mut w, &mut app, vec![key(egui::Key::Home)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(w.ctx.data(|d| d.get_temp::<usize>(cursor_key)).unwrap_or(0), 0, "First Home jumps to top of table");
        let _ = step(&mut w, &mut app, vec![key(egui::Key::Home)]);
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(
            app.cmp_mem.mem_bar_focus,
            Some((0, 0)),
            "Second Home at top of table jumps straight to Shooting Mode (0, 0)"
        );

        // 4. Clicking a Shooting Mode pill while focus was in the table (`mem_bar_focus == None`) keeps
        //    `mem_bar_focus` anchored on row 0 so ArrowRight immediately steps to the next Shooting Mode pill!
        for _ in 0..6 {
            let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowDown)]);
        }
        assert!(app.cmp_mem.mem_bar_focus.is_none());
        let movie_btn_id = app.cmp_mem.mem_bar_rows.borrow()[0][5];
        let movie_rect = w.ctx.read_response(movie_btn_id).expect("Movie: button response").rect;
        let click_pos = movie_rect.center();
        let _ = step(
            &mut w,
            &mut app,
            vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = step(&mut w, &mut app, vec![]);
        assert_eq!(
            app.cmp_mem.mem_bar_focus,
            Some((0, 5)),
            "Clicking Movie: in Shooting Mode must anchor mem_bar_focus on (0, 5), not drop back to table"
        );
        let _ = step(&mut w, &mut app, vec![key(egui::Key::ArrowRight)]);
        assert_eq!(
            app.cmp_mem.mem_bar_focus,
            Some((0, 6)),
            "ArrowRight after clicking Movie: must step across Shooting Mode pills"
        );
    }

    #[test]
    fn dropdown_wrap_around_past_bottom_scrolls_view_back_to_top_item() {
        let step = |ctx: &mut egui::Context, t: f64, events: Vec<egui::Event>, is_combo: bool| -> (Option<egui::Id>, egui::Id, egui::Rect, egui::Id, egui::Rect, egui::Rect) {
            let mut focused = None;
            let mut first_id = egui::Id::NULL;
            let mut first_rect = egui::Rect::NOTHING;
            let mut last_id = egui::Id::NULL;
            let mut last_rect = egui::Rect::NOTHING;
            let mut scroll_clip = egui::Rect::NOTHING;
            let _ = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 480.0))),
                    time: Some(t),
                    events: crate::test_support::with_test_modifiers(events),
                    ..Default::default()
                },
                |__root_ui| { let ctx = __root_ui.ctx(); 
                    crate::window::widgets::begin_frame_menu_state(ctx);
                    egui::CentralPanel::default().show(__root_ui, |ui| {
                        let pop_id = egui::Id::unique(if is_combo { "wrap_combo_pop" } else { "wrap_menu_pop" });
                        if !egui::Popup::is_id_open(ui.ctx(), pop_id) {
                            egui::Popup::open_id(ui.ctx(), pop_id);
                        }
                        let anchor = ui.button("Open dropdown");
                        popup_below_widget(ui, pop_id, &anchor, egui::PopupCloseBehavior::IgnoreClicks, |ui| {
                            if is_combo {
                                egui::ScrollArea::vertical()
                                    .id_salt("combo_inner_scroll")
                                    .max_height(120.0)
                                    .show(ui, |ui| {
                                        scroll_clip = ui.clip_rect();
                                        crate::window::widgets::full_width_combo_menu(ui, |ui| {
                                            for idx in 0..20 {
                                                let r = ui.button(format!("Option {idx}"));
                                                if idx == 0 {
                                                    first_id = r.id;
                                                    first_rect = r.rect;
                                                }
                                                if idx == 19 {
                                                    last_id = r.id;
                                                    last_rect = r.rect;
                                                }
                                            }
                                        });
                                    });
                            } else {
                                let menu_id = ui.layer_id().id;
                                crate::window::widgets::popup_menu_scope(ui, menu_id, Some(anchor.id), |ui| {
                                    crate::window::widgets::popup_scroll_area(ui, "menu_inner_scroll", 120.0, |ui| {
                                        scroll_clip = ui.clip_rect();
                                        for idx in 0..20 {
                                            let r = ui.button(format!("Menu item {idx}"));
                                            crate::window::widgets::focus_first_on_open(ui, menu_id, &r);
                                            if idx == 0 {
                                                first_id = r.id;
                                                first_rect = r.rect;
                                            }
                                            if idx == 19 {
                                                last_id = r.id;
                                                last_rect = r.rect;
                                            }
                                        }
                                    });
                                });
                            }
                        });
                        focused = ui.memory(|m| m.focused());
                    });
                },
            );
            (focused, first_id, first_rect, last_id, last_rect, scroll_clip)
        };
        let key = |k: egui::Key| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };

        for is_combo in [true, false] {
            let mut ctx = egui::Context::default();
            let mut t = 1.0;
            let _ = step(&mut ctx, t, vec![], is_combo); t += 0.05;
            let _ = step(&mut ctx, t, vec![], is_combo); t += 0.05;
            for _ in 0..19 {
                let _ = step(&mut ctx, t, vec![key(egui::Key::ArrowDown)], is_combo); t += 0.05;
                let _ = step(&mut ctx, t, vec![], is_combo); t += 0.05;
            }
            let (foc_bot, _, r0_at_bottom, last_id, r19_at_bottom, clip_at_bottom) = step(&mut ctx, t, vec![], is_combo); t += 0.05;
            assert_eq!(foc_bot, Some(last_id), "is_combo={is_combo}: should reach bottom item 19");
            assert!(
                r0_at_bottom.bottom() <= clip_at_bottom.top() + 2.0,
                "is_combo={is_combo}: item 0 should be scrolled off-screen above viewport at bottom ({r0_at_bottom:?} vs {clip_at_bottom:?})"
            );
            assert!(
                r19_at_bottom.top() >= clip_at_bottom.top() - 2.0 && r19_at_bottom.bottom() <= clip_at_bottom.bottom() + 2.0,
                "is_combo={is_combo}: item 19 should be visible at bottom ({r19_at_bottom:?} vs {clip_at_bottom:?})"
            );

            // Press ArrowDown once more past the bottom -> must wrap to item 0 AND scroll viewport right back to top!
            let _ = step(&mut ctx, t, vec![key(egui::Key::ArrowDown)], is_combo); t += 0.05;
            let _ = step(&mut ctx, t, vec![], is_combo); t += 0.05;
            let (foc, first_id, r0_wrapped, last_id, _, clip_wrapped) = step(&mut ctx, t, vec![], is_combo); t += 0.05;
            assert_eq!(foc, Some(first_id), "is_combo={is_combo}: focus must wrap to item 0");
            assert!(
                r0_wrapped.top() >= clip_wrapped.top() - 2.0 && r0_wrapped.bottom() <= clip_wrapped.bottom() + 2.0,
                "is_combo={is_combo}: dropdown viewport must scroll back up to show wrapped item 0 ({r0_wrapped:?} vs {clip_wrapped:?})"
            );

            // Press ArrowUp from item 0 -> must wrap to bottom item 19 AND scroll viewport down to show item 19!
            let _ = step(&mut ctx, t, vec![key(egui::Key::ArrowUp)], is_combo); t += 0.05;
            let _ = step(&mut ctx, t, vec![], is_combo); t += 0.05;
            let (foc_up, _, _, _, r19_wrapped, clip_up) = step(&mut ctx, t, vec![], is_combo);
            assert_eq!(foc_up, Some(last_id), "is_combo={is_combo}: focus must wrap up to item 19");
            assert!(
                r19_wrapped.top() >= clip_up.top() - 2.0 && r19_wrapped.bottom() <= clip_up.bottom() + 2.0,
                "is_combo={is_combo}: dropdown viewport must scroll down to show wrapped item 19 ({r19_wrapped:?} vs {clip_up:?})"
            );
        }
    }
}

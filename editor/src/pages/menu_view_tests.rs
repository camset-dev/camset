use crate::pages::menu_view::{custom_hold_matrix, hold_short_titles, registered_pair};
use crate::*;

/// The camera's menus in the window (the definition's `camera.menus`, stubbed onto the sample's in memory): the
/// selector, the Menu's entries in Edit and in Compare, Compare's rows per menu, the "Editing:" row, the Main page's
/// tiles, the detail panel's name, the jumps and the arrow keys in the Menu; and without menus, the window as before.
#[cfg(test)]
mod menus_window_tests {
    use super::*;
    use crate::test_support::{done, sample_app, strip_menus, stub_menus, stub_menus_and_a_place, texts, SAMPLE_BYTES};
    use eframe::App as _;
    use egui::accesskit::{Action as Ak, ActionRequest, NodeId, Role, Toggled};

    /// What a screen reader is told of each control and label: its node, role, name (a label's words) and pressed
    /// state.
    type Said = Vec<(NodeId, Role, String, Option<Toggled>)>;

    /// The window run frame by frame, as a screen reader is told it.
    struct Window {
        ctx: egui::Context,
        frame: eframe::Frame,
    }

    impl Window {
        fn new() -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            Window { ctx, frame: eframe::Frame::_new_kittest() }
        }

        /// One frame with `events`: the texts it draws and what it tells a screen reader.
        fn run(&mut self, app: &mut App, events: Vec<egui::Event>) -> (Vec<String>, Said) {
            let frame = &mut self.frame;
            let out = self.ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| app.update(ctx, frame));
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
            let _ = self.run(app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: hit[0], data: None })]);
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
        let mut w = Window::new();
        let (drawn, _) = w.settle(&mut app);
        let label = app.schema.camera.text.menus_label().to_string();
        assert!(!drawn.contains(&label), "no selector");
        // the Menu's words as before: Main, My Menu, then each tab with how many settings it lists
        let mut want = vec![app.schema.camera.text.main_title().to_string(), app.mymenu_entry_words().0];
        want.extend(app.menu_tabs().into_iter().filter(|t| app.side_bar_lists(t)).map(|t| format!("{t}  ({})", app.visible_count(Some(&t)))));
        assert!(in_order(&drawn, &want), "{want:?} in {drawn:?}");
        let edit = app.bar_keys(false, 0, None, "", false);
        // Compare: file B with one value changed, two columns
        let rows = app.build_matrix_rows("", None, false);
        let changed = rows.iter().map(|r| r.2[0].clone()).find(|s| s.scalar && s.values.len() >= 2 && app.col_value(Col::a(0), s).is_some()).unwrap();
        let mut b = app.doc.as_ref().unwrap().original.clone();
        other_value(&app, &mut b, &changed);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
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
        let mut want: Vec<String> = app.schema.settings.iter().filter(|s| s.area == "global" && (!App::expert_only(s) || app.is_mymenu_place(s))).map(|s| s.key.clone()).collect();
        want.sort();
        assert_eq!((n, &records), (want.len(), &want), "every live setting once");
        assert_eq!(app.mm_rows.len(), rows.len() + tiles.len());
        let cols = app.cols.clone();
        let entries = app.compare_bar(None, "", &|s| app.row_differs(&cols, s));
        assert_eq!(entries.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), [vec![BarKey::All], edit.clone()].concat(), "Edit's entries, All settings first");
        assert!(drawn.contains(&format!("{ALL_SETTINGS}  ({})", rows.len() + tiles.len())), "{drawn:?}");
        assert!(entries[0].badge >= 1, "the row that differs");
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
        (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
        let mut w = Window::new();
        let (drawn, said) = w.settle(&mut app);
        let cols = app.cols.clone();
        let label = {
            let differs = |s: &Setting| app.row_differs(&cols, s);
            let entries = app.compare_bar(Some(&menu), "", &differs);
            assert_eq!(entries.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), [vec![BarKey::All], edit.clone()].concat(), "Edit's entries, All settings first");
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
        assert!(rows.iter().all(|r| r.0 == *t) && app.mm_rows.len() == rows.len());
        // each menu its own rows: a row of Movie mode's menus only, placed in S&Q's otherwise than in Movie's
        let lists = |m: &str| app.compare_rows(Some(m), &BarKey::All, "").iter().any(|r| r.2.iter().any(|s| s.key == "global:0x02e9"));
        let modes_menus: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
        assert_eq!(modes_menus.iter().map(|m| lists(m)).collect::<Vec<_>>(), [false, true, true], "{modes_menus:?}");
        // an entry the menu shown no longer lists gives way to All settings
        app.compare_entry = BarKey::Tab("A tab of no menu".into());
        let _ = w.settle(&mut app);
        assert_eq!(app.compare_key(), BarKey::All);
        done(&dir, &user);
    }

    /// Two files saved in different modes compare by the mode the open file was saved in (the design of 2026-11-24,
    /// "option a"): a row of a setting the camera keeps a copy of per mode is read, in both columns and in every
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
        // in every menu both columns are read from file A's saved mode's copy: the files agree there, however they
        // were saved
        for m in [&own, &other] {
            let r = row_of(&app, m);
            assert_eq!(r.2[0].key, saved_copy.key, "{m}: the copy of the mode file A was saved in");
            assert!(!app.row_differs(&cols, &r.2[0]), "{m}: the columns agree on {}", r.2[0].name);
        }
        // neither the setting itself nor the other menu's mode's copy is a row there: file B's live record, other
        // than file A's, is not what the columns read
        assert!(!app.compare_rows(Some(&other), &BarKey::All, "").iter().any(|r| r.2[0].key == iso.key || r.2[0].key == copy.key), "the setting itself and the other mode's copy are no rows there");
        // the copy the columns read changed in file B: they differ now, in every menu
        other_value(&app, &mut b, &saved_copy);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        for m in [&own, &other] {
            assert!(app.row_differs(&cols, &row_of(&app, m).2[0]), "{m}: the columns differ on it now");
        }
        // the window draws that menu's rows so: the copy's row, in both columns
        (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, cols, true);
        app.set_menu(&other);
        let mut w = Window::new();
        let _ = w.settle(&mut app);
        assert!(app.matrix_rows().iter().any(|r| r.2[0].key == saved_copy.key));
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
            let at = sets.iter().position(|s| Some(&s.name) == m.main_tiles.as_ref()).unwrap();
            assert_eq!(app.main_tile_set(), (at, false));
            let (_, said) = w.settle(&mut app);
            assert!(buttons(&said, &sets[0].name).is_empty(), "{}: no buttons of the Main page's own: {said:?}", m.name);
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
        (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::a(1)], false);
        app.set_menu(&other);
        // the Compare row, bound under the design of 2026-11-24 to the copy of the mode the sample was saved in
        // (Stills), whichever menu is shown - where the `other` menu's own Edit row shows its own mode's copy
        let row = app.compare_rows(Some(&other), &BarKey::All, "").iter()
            .find(|r| r.2.iter().any(|s| s.key == iso.key || s.copy_of.as_deref() == Some(iso.key.as_str())))
            .cloned().unwrap();
        let bound = row.2[0].clone();
        assert_ne!(bound.key, copy.key, "the file's saved mode's copy, not the menu's own");
        app.open_in_edit_from_compare(&bound, 0);
        assert!(app.mode == Mode::Edit);
        assert_eq!((app.menu_shown().as_deref(), app.item_key.as_deref()), (Some(other.as_str()), Some(copy.key.as_str())));
        assert_eq!(app.from_compare.as_ref().map(|f| f.row.clone()), Some((row.0.clone(), bound.key.clone())));
        let mut w = Window::new();
        let _ = w.settle(&mut app);
        assert!(app.from_compare.is_some(), "Edit shows the setting it was given");
        app.back_to_compare();
        let _ = w.settle(&mut app);
        let at = app.compare_rows(Some(&other), &BarKey::All, "").iter().position(|r| r.2[0].key == bound.key);
        assert!(app.mode == Mode::Compare && app.diff_cursor == at, "back on its row");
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
        // (egui tells a screen reader its link as the label it lays out)
        let _ = w.click(&mut app, &said, Role::Label, &tc.name);
        assert_eq!(app.menu_shown(), Some(to));
        assert!(app.search.is_empty() && matches!(app.view, View::Tab(_)));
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
            let keys = app.bar_keys(false, 0, menu.as_deref(), "", false);
            let off = BarKey::Tab(app.schema.camera.text.off_menu_name().to_string());
            assert!(keys[0] == BarKey::Main && keys[1] == BarKey::MyMenu && keys.last() == Some(&off), "{tag}: {keys:?}");
            let entry = |app: &App| match &app.view {
                View::Main => BarKey::Main,
                View::MyMenu => BarKey::MyMenu,
                View::Tab(t) => BarKey::Tab(t.clone()),
                _ => BarKey::All,
            };
            (app.view, app.focus) = (View::Main, Focus::Tabs);
            let mut w = Window::new();
            let _ = w.settle(&mut app);
            for k in &keys[1..] {
                w.key(&mut app, egui::Key::ArrowDown, false);
                assert_eq!(entry(&app), *k, "{tag}");
            }
            w.key(&mut app, egui::Key::ArrowDown, false);
            assert_eq!(entry(&app), off, "{tag}: the last stays");
            for k in keys[..keys.len() - 1].iter().rev() {
                w.key(&mut app, egui::Key::ArrowUp, false);
                assert_eq!(entry(&app), *k, "{tag}");
            }
            assert!(app.focus == Focus::Tabs);
            // Compare: a click on an entry, then the arrows
            (app.mode, app.cols) = (Mode::Compare, vec![Col::a(0), Col::a(1)]);
            let (_, said) = w.settle(&mut app);
            let ckeys = app.bar_keys(true, 0, menu.as_deref(), "", false);
            let all = format!("{ALL_SETTINGS}  ({})", app.compare_rows(menu.as_deref(), &BarKey::All, "").len());
            let _ = w.click(&mut app, &said, Role::Button, &all);
            assert!(app.compare_key() == BarKey::All && app.focus == Focus::Tabs);
            w.key(&mut app, egui::Key::ArrowDown, false);
            assert_eq!(app.compare_key(), ckeys[1], "{tag}");
            w.key(&mut app, egui::Key::ArrowDown, true);
            assert_eq!(app.compare_key(), ckeys[1], "{tag}: Alt+Down is the next difference");
            w.key(&mut app, egui::Key::ArrowUp, false);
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
        let lines = app.view_lines(rows);
        let start = lines.iter().position(|l| matches!(l, Line::Heading { label, .. } if label == "Reg. Custom Shoot Set"))
            .expect("Reg. Custom Shoot Set heading");
        let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
        let (_, matrix) = custom_hold_matrix(&lines, rows, &def_names, start).expect("3-hold custom matrix");
        assert_eq!(matrix.holds, vec!["Recall Custom hold 1", "Recall Custom hold 2", "Recall Custom hold 3"]);
        assert_eq!(matrix.rows.len(), 13, "all 13 custom hold parameters paired across 3 holds");
        assert!(matrix.rows.iter().all(|r| r.name != "Continuous speed (remembered)"),
            "auxiliary Continuous speed (remembered) is omitted from clean matrix");
        assert_eq!(hold_short_titles(&matrix.holds), vec!["Hold 1", "Hold 2", "Hold 3"]);
        for mr in &matrix.rows {
            for cell in &mr.cells {
                let c = cell.as_ref().expect("every hold has every param");
                let reg = &rows[c.reg_idx][0];
                assert_eq!(registered_pair(reg), Some((0, 1)), "inverted polarity (0 = Registered, 1 = Not registered) for {}", reg.key);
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

        // 1. Standalone family table screen in Flat list offers "As on the camera" and lands on its home group.
        app.view = View::Tab(fam_tab.clone());
        app.group = Some(fam_title.clone());
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, "As on the camera").len(), 1, "family table offers layout switch: {said:?}");
        assert_eq!(buttons(&said, "Flat list").len(), 1);
        let _ = w.click(&mut app, &said, Role::Button, "As on the camera");
        assert!(!app.prefs.flat_list, "clicked back to As on the camera from standalone family table");
        assert_eq!(app.view, View::Tab(fam_tab.clone()));
        assert_eq!(app.group.as_deref(), Some(expected_home.as_str()));

        // 2. Empty tab (`groups.is_empty()`) still renders the layout switch so user can exit Flat list.
        app.prefs.flat_list = true;
        app.only_changed = true;
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, "As on the camera").len(), 1, "empty tab offers layout switch: {said:?}");
        let _ = w.click(&mut app, &said, Role::Button, "As on the camera");
        assert!(!app.prefs.flat_list, "clicked back to As on the camera from empty tab");
        app.only_changed = false;

        // 3. Drilled-in FamilyTable sub-view exposes the layout switch and can toggle back to Flat list.
        app.group = Some(expected_home.clone());
        app.sub_view = Some(GroupSubView::FamilyTable {
            tab: fam_tab.clone(),
            group: expected_home.clone(),
            family_title: fam_title,
        });
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, "As on the camera").len(), 1);
        assert_eq!(buttons(&said, "Flat list").len(), 1);
        let _ = w.click(&mut app, &said, Role::Button, "Flat list");
        assert!(app.prefs.flat_list, "drilled-in family table can switch to Flat list");

        // 4. Narrow viewport wraps the switch below the header cleanly so "As on the camera" never clips.
        app.group = Some(expected_home);
        let run_narrow = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> Said {
            let frame = &mut w.frame;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 600.0))),
                events,
                ..Default::default()
            };
            let out = w.ctx.run(input, |ctx| app.update(ctx, frame));
            out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string(), n.toggled()))).collect())
                .unwrap_or_default()
        };
        let _ = run_narrow(&mut w, &mut app, vec![]);
        let said_narrow = run_narrow(&mut w, &mut app, vec![]);
        let hits: Vec<NodeId> = said_narrow.iter()
            .filter(|(_, r, l, _)| *r == Role::Button && l == "As on the camera")
            .map(|(id, ..)| *id)
            .collect();
        assert_eq!(hits.len(), 1, "narrow viewport still exposes As on the camera: {said_narrow:?}");
        let _ = run_narrow(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: hits[0], data: None })]);
        let _ = run_narrow(&mut w, &mut app, vec![]);
        assert!(!app.prefs.flat_list, "narrow viewport button switches back to As on the camera");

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

        let mut w = Window::new();
        let run_sized = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> (Vec<String>, Said, Option<egui::Rect>) {
            let frame = &mut w.frame;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                events,
                ..Default::default()
            };
            let out = w.ctx.run(input, |ctx| app.update(ctx, frame));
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
        let bar_pos = egui::pos2(r0.center().x, r0.top() - 6.0);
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

        // Selecting Creative Look shows all 8 parameter labels in full without truncation.
        app.sub_view = None;
        let cl = rows.iter().find(|r| r[0].key == "global:0x0371").unwrap()[0].clone();
        app.select(None, Some(group.into()), Some((&cl.name, &cl.key)));
        let _ = run_sized(&mut w, &mut app, vec![]);
        let (drawn_cl, said_cl, _) = run_sized(&mut w, &mut app, vec![]);
        for full_label in ["Clarity", "Contrast", "Fade", "Highlights", "Saturation", "Shadows", "Sharpness", "Sharpness Range"] {
            assert!(drawn_cl.iter().any(|t| t == full_label), "Creative Look label '{full_label}' must appear in full without truncation: {drawn_cl:?}");
        }
        assert!(!drawn_cl.iter().any(|t| (t.contains('…') || t.ends_with("...")) && t != "Open…" && t != "Save As…"), "no truncated inline labels at 1200x800: {drawn_cl:?}");
        assert_eq!(buttons(&said_cl, "Open in center pane").len(), 1);
        assert_eq!(buttons(&said_cl, "Compare all").len(), 1);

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
        for ch in "±·×α–—•…›‹←→↔↩↺⇄−+⏵⏶⏷⏴▲▶▸▾◀●⚙⚠✏✔✖✨➡⬆⬇📂📷🔍🔒🔗★☆".chars() {
            if !ch.is_control() && !ch.is_whitespace() && !matches!(ch, '\u{fe0e}' | '\u{fe0f}') {
                chars.insert(ch);
            }
        }
        let ctx = egui::Context::default();
        configure_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let font_id = egui::FontId::proportional(14.0);
        let missing: Vec<String> = ctx.fonts(|f| {
            chars.iter()
                .filter(|&&c| !f.has_glyph(&font_id, c))
                .map(|&c| format!("{c:?} (U+{:04X})", c as u32))
                .collect()
        });
        assert!(missing.is_empty(), "Proportional font stack is missing glyphs: {missing:?}");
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
            let frame = &mut w.frame;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                ..Default::default()
            };
            let out = w.ctx.run(input, |ctx| app.update(ctx, frame));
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

        let mut w = Window::new();
        type Positioned = Vec<(NodeId, Role, String, Option<egui::Rect>)>;
        let run_sized = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> (Vec<String>, Positioned) {
            let frame = &mut w.frame;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                events,
                ..Default::default()
            };
            let out = w.ctx.run(input, |ctx| app.update(ctx, frame));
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
            let _ = run_sized(w, app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: id, data: None })]);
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
}

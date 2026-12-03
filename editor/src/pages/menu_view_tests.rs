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
        // the Menu's words: All settings, Main, My Menu, then each tab with how many settings it lists
        let all_n: usize = app.menu_tabs().into_iter().filter(|t| app.side_bar_lists(t)).map(|t| app.visible_count(Some(&t))).sum();
        let mut want = vec![format!("{ALL_SETTINGS}  ({all_n})"), app.schema.camera.text.main_title().to_string(), app.mymenu_entry_words().0];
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
        assert_eq!(entries.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), edit, "Compare and Edit share the Menu bar keys, All settings first");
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
            assert_eq!(entries.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), edit, "Compare and Edit share the Menu bar keys, All settings first");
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
            assert!(keys[0] == BarKey::All && keys[1] == BarKey::Main && keys[2] == BarKey::MyMenu && keys.last() == Some(&off), "{tag}: {keys:?}");
            let entry = |app: &App| match &app.view {
                View::All => BarKey::All,
                View::Main => BarKey::Main,
                View::MyMenu => BarKey::MyMenu,
                View::Tab(t) => BarKey::Tab(t.clone()),
                _ => BarKey::All,
            };
            (app.view, app.focus) = (View::All, Focus::Tabs);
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
        let bar_pos = egui::pos2(r0.center().x, r0.top() - 12.0);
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
            let frame = &mut w.frame;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 720.0))),
                ..Default::default()
            };
            let out = w.ctx.run(input, |ctx| app.update(ctx, frame));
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

        // Memories page: lay-person labels + no overflow at 960px
        app.view = View::Memories;
        let _ = step_at(&mut w, &mut app, 960.0);
        let (drawn_mem, nodes_mem) = step_at(&mut w, &mut app, 960.0);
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
        let norm_fam = app.group_families(&app.tab_groups(&noc.tab).into_iter().find(|(_, _, r)| !r.is_empty() && r.iter().flatten().any(|s| app.family_title_of(s) == Some(fam_title.as_str()))).unwrap().2);
        let norm_pp = &norm_fam.iter().find(|(t, _)| t == &fam_title).unwrap().1;
        let noc_col_label = app.family_column(norm_pp, &noc.group);
        let on_cam = norm_pp.iter().find(|s| !s.not_on_camera()).cloned().expect("on-camera family setting");
        let on_cam_col_label = app.family_column(norm_pp, &on_cam.group);

        // Hidden at presentation layer outside Expert mode: web_family, desktop pp_table, search_view
        app.prefs.expert = false;
        let web_norm = app.web_family(0, None, &fam_title, norm_pp);
        let web_profiles: Vec<&str> = web_norm["profiles"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert!(!web_profiles.contains(&noc_col_label.as_str()), "web_family omits not_on_camera profile: {web_profiles:?}");
        assert!(web_profiles.iter().all(|p| !p.is_empty()), "web_family has no blank columns: {web_profiles:?}");
        assert!(web_profiles.contains(&on_cam_col_label.as_str()), "web_family keeps on-camera profile: {web_profiles:?}");

        let fam_group = app.tab_groups(&noc.tab).into_iter().find(|(_, fam, r)| *fam && r.iter().flatten().any(|s| s.key == noc.key)).map(|(g, ..)| g);
        let w = Window::new();
        let mut frame = eframe::Frame::_new_kittest();
        if let Some(fg) = fam_group {
            app.prefs.flat_list = true;
            app.select(Some(View::Tab(noc.tab.clone())), Some(fg), None);
            let _ = w.ctx.run(egui::RawInput::default(), |ctx| app.update(ctx, &mut frame));
            let out = w.ctx.run(egui::RawInput::default(), |ctx| app.update(ctx, &mut frame));
            let drawn = texts(&out.shapes);
            assert!(!drawn.iter().any(|t| t == &noc_col_label), "pp_table hides not_on_camera column outside Expert mode: {drawn:?}");
            assert!(drawn.iter().any(|t| t == &on_cam_col_label), "pp_table shows on-camera column: {drawn:?}");
            app.prefs.flat_list = false;
        }

        // Desktop Search view omits not_on_camera settings outside Expert mode
        app.view = View::Search;
        app.prefs.search_all_tabs = true;
        app.search = noc.group.clone();
        let out_search = w.ctx.run(egui::RawInput::default(), |ctx| app.update(ctx, &mut frame));
        assert!(!texts(&out_search.shapes).iter().any(|t| t == &noc.name), "search_view hides not_on_camera rows outside Expert mode");

        // Shown in Expert mode
        app.prefs.expert = true;
        let web_exp = app.web_family(0, None, &fam_title, norm_pp);
        let exp_profiles: Vec<&str> = web_exp["profiles"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert!(exp_profiles.contains(&noc_col_label.as_str()), "web_family shows not_on_camera profile in Expert mode: {exp_profiles:?}");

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
        let mut w = Window::new();

        // 1. Density presets preserve monotonic spacing and keep standard interactive control minimums.
        let mut spacings = Vec::new();
        for d in [0_u8, 1, 2] {
            app.prefs.density = d;
            let _ = w.settle(&mut app);
            let sp = w.ctx.style().spacing.clone();
            assert!(sp.interact_size.y >= 18.0, "density {d} target height {:.1} < 18.0", sp.interact_size.y);
            spacings.push((sp.item_spacing.y, sp.button_padding.y));
        }
        assert!(spacings[0].0 < spacings[1].0 && spacings[1].0 < spacings[2].0, "item_spacing monotonic: {spacings:?}");
        assert!(spacings[0].1 < spacings[1].1 && spacings[1].1 < spacings[2].1, "button_padding monotonic: {spacings:?}");
        app.prefs.density = 1;

        // 2. Settings > Appearance fits standard (860px) and minimum (660px) widths + 130% zoom without horizontal overflow.
        app.show_settings = true;
        app.settings_tab = SettingsTab::Appearance;
        for (vp_w, zoom) in [(1280.0_f32, 1.0_f32), (860.0, 1.0), (660.0, 1.0), (860.0, 1.3)] {
            app.prefs.zoom = zoom;
            let mut w_case = Window::new();
            let raw = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(vp_w, 900.0))),
                ..Default::default()
            };
            let _ = w_case.ctx.run(raw(), |ctx| app.update(ctx, &mut w_case.frame));
            let out = w_case.ctx.run(raw(), |ctx| app.update(ctx, &mut w_case.frame));
            let logical_w = w_case.ctx.screen_rect().width();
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
        let out_combo = w.ctx.run(egui::RawInput::default(), |ctx| app.update(ctx, &mut w.frame));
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
                assert_eq!(tone::palette_of(&w.ctx.style().visuals).panel, id.palette().panel, "active panel mismatch for {slug}");
            }
            app.show_settings = false;
            (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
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
        (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);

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
            let mut w = Window::new();
            let raw = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 1150.0))),
                ..Default::default()
            };
            let _ = w.ctx.run(raw(), |ctx| app.update(ctx, &mut w.frame));
            let out = w.ctx.run(raw(), |ctx| app.update(ctx, &mut w.frame));

            let style = w.ctx.style();
            let min_btn_h = w.ctx.fonts(|f| f.row_height(&egui::TextStyle::Button.resolve(&style)))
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
                if (bnd.y0 as f32) < 0.0 || (bnd.y1 as f32) > 820.0 {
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
        (app.mode, app.cols, app.matrix_only_diff, app.focus) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false, Focus::Tabs);

        let mut w = Window::new();
        let press = |w: &mut Window, app: &mut App, key: egui::Key, modifiers: egui::Modifiers| -> egui::FullOutput {
            let ev = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
            let raw = |mods, events| egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                modifiers: mods,
                events,
                ..Default::default()
            };
            let _ = w.ctx.run(raw(modifiers, vec![ev]), |ctx| app.update(ctx, &mut w.frame));
            w.ctx.run(raw(egui::Modifiers::NONE, vec![]), |ctx| app.update(ctx, &mut w.frame))
        };
        let step_empty = |w: &mut Window, app: &mut App| -> egui::FullOutput {
            let raw = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                ..Default::default()
            };
            let _ = w.ctx.run(raw(), |ctx| app.update(ctx, &mut w.frame));
            w.ctx.run(raw(), |ctx| app.update(ctx, &mut w.frame))
        };

        let out_menu = step_empty(&mut w, &mut app);
        let accent = w.ctx.style().visuals.selection.stroke.color;
        let menu_bars = accent_bars(&out_menu, accent);
        assert!(menu_bars.iter().any(|r| r.left() < 200.0 && r.width() < 260.0), "sidebar accent bar missing in Menu focus: {menu_bars:?}");
        assert!(!menu_bars.iter().any(|r| r.width() > 400.0), "matrix bar should not be accented while Menu focused: {menu_bars:?}");
        assert!(texts(&out_menu.shapes).iter().any(|t| t.contains("Pane: Menu")), "missing Menu pane status");

        // 1. Right enters Matrix pane on first setting row; pane highlight moves to Matrix.
        let out_mat = press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.focus, Focus::Items);
        assert!(app.diff_cursor.is_some() && app.cmp_head.is_none());
        let mat_bars = accent_bars(&out_mat, accent);
        assert!(mat_bars.iter().any(|r| r.width() > 400.0), "matrix accent bar missing in Matrix focus: {mat_bars:?}");
        assert!(!mat_bars.iter().any(|r| r.left() < 200.0 && r.width() < 260.0), "sidebar bar should be inactive in Matrix focus: {mat_bars:?}");
        assert!(texts(&out_mat.shapes).iter().any(|t| t.contains("Pane: Matrix")));

        // 2. Step Up onto Group heading, then Tab heading; fold/unfold with Left/Right/Enter; Left on folded Tab returns to Menu.
        let first_ri = app.diff_cursor.unwrap();
        press(&mut w, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
        assert!(matches!(app.cmp_head.as_ref(), Some((_, g)) if !g.is_empty()), "expected Group heading, got {:?}", app.cmp_head);
        let grp_key = app.cmp_head.clone().unwrap();
        press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(app.matrix_closed.contains(&grp_key), "Enter folds focused Group heading");
        press(&mut w, &mut app, egui::Key::Space, egui::Modifiers::NONE);
        assert!(!app.matrix_closed.contains(&grp_key), "Space unfolds focused Group heading");

        press(&mut w, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
        let tab_key = app.cmp_head.clone().expect("expected Tab heading above first Group");
        assert!(tab_key.1.is_empty(), "expected Tab heading key: {tab_key:?}");
        press(&mut w, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert!(app.matrix_closed.contains(&tab_key) && app.focus == Focus::Items, "Left folds open Tab heading");
        press(&mut w, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(app.focus, Focus::Tabs, "Left on folded Tab heading returns to Menu pane");
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.focus, Focus::Items);
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert!(!app.matrix_closed.contains(&tab_key), "Right unfolds folded Tab heading");
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.cmp_head.as_ref(), Some(&grp_key), "Right on open Tab steps into first Group");
        press(&mut w, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
        assert!(app.cmp_head.is_none() && app.diff_cursor == Some(first_ri), "Down returns to first row");

        // 3. PageDown/End/Home move vertically, and Left/Right step horizontally across columns.
        press(&mut w, &mut app, egui::Key::End, egui::Modifiers::NONE);
        let last_ri = app.diff_cursor.expect("End selects last row");
        assert!(last_ri > first_ri);
        press(&mut w, &mut app, egui::Key::Home, egui::Modifiers::NONE);
        assert_eq!(app.cmp_head.as_ref(), Some(&tab_key), "Home returns to top Tab heading");
        press(&mut w, &mut app, egui::Key::PageDown, egui::Modifiers::NONE);
        assert!(app.diff_cursor.is_some());

        app.cmp_head = None;
        app.diff_cursor = Some(first_ri);
        app.cmp_col = 0;
        let _ = step_empty(&mut w, &mut app);
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.cmp_col, 1, "Right moves from column 0 to column 1");
        press(&mut w, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(app.cmp_col, 0, "Left moves back to column 0");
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

        (app.cmp_head, app.diff_cursor, app.cmp_col, app.scroll_to_row) = (None, Some(enum_ri), 0, Some(enum_ri));
        let _ = step_empty(&mut w, &mut app);
        let out_pick = press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(app.cmp_picker_id.get().is_some(), "Enter opens Compare value picker on editable cell");
        assert!(texts(&out_pick.shapes).iter().any(|t| t.contains("Pane: Value")));
        press(&mut w, &mut app, enum_step, egui::Modifiers::NONE);
        press(&mut w, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(app.cmp_picker_id.get().is_none(), "Escape closes Compare picker");
        assert_eq!(app.col_value(Col::a(0), &enum_s), before_a, "Escape cancels without committing");

        press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        press(&mut w, &mut app, enum_step, egui::Modifiers::NONE);
        press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(app.cmp_picker_id.get().is_none(), "Enter commits enum option and closes picker");
        assert_ne!(app.col_value(Col::a(0), &enum_s), before_a, "File A value edited via keyboard");

        // Edit File B on the same row after moving to column 1.
        let before_b = app.col_value(Col::b(0), &enum_s);
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(app.cmp_col, 1);
        press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        press(&mut w, &mut app, enum_step, egui::Modifiers::NONE);
        press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        assert_ne!(app.col_value(Col::b(0), &enum_s), before_b, "File B value edited via keyboard");

        // Alt+ArrowDown difference step + Alt+ArrowLeft copy still work seamlessly.
        let _ = step_empty(&mut w, &mut app);
        press(&mut w, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        assert_eq!(app.cmp_col, 0);
        if let Some(num_ri) = rows.iter().position(|r| {
            let s = &r.2[0];
            app.cell_editable(Col::a(0), &r.2) && s.text.is_none() && app.edit_range(s).is_some_and(|(lo, hi)| hi > lo)
        }) {
            let num_s = rows[num_ri].2[0].clone();
            let (lo, hi) = app.edit_range(&num_s).unwrap();
            let cur_n = app.col_value(Col::a(0), &num_s).unwrap();
            let n_key = if cur_n < hi { egui::Key::ArrowUp } else if cur_n > lo { egui::Key::ArrowDown } else { egui::Key::ArrowUp };
            (app.cmp_head, app.diff_cursor, app.cmp_col, app.scroll_to_row) = (None, Some(num_ri), 0, Some(num_ri));
            let _ = step_empty(&mut w, &mut app);
            press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
            assert!(app.cmp_picker_id.get().is_some(), "numeric picker opened");
            press(&mut w, &mut app, n_key, egui::Modifiers::NONE);
            press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
            assert!(app.cmp_picker_id.get().is_none(), "Enter commits numeric picker");
            assert_ne!(app.col_value(Col::a(0), &num_s), Some(cur_n), "numeric range value changed via keyboard");
        }

        if let Some(txt_ri) = rows.iter().position(|r| app.cell_editable(Col::a(0), &r.2) && r.2[0].text.is_some()) {
            (app.cmp_head, app.diff_cursor, app.cmp_col, app.scroll_to_row) = (None, Some(txt_ri), 0, Some(txt_ri));
            let _ = step_empty(&mut w, &mut app);
            press(&mut w, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
            assert!(app.cmp_picker_id.get().is_some(), "text picker opened");
            assert!(crate::window::keys::typing(&w.ctx), "opening text picker focuses its TextEdit");
            press(&mut w, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
            assert!(app.cmp_picker_id.get().is_none(), "Escape closes text picker cleanly");
        }

        // Alt+ArrowDown difference step & Alt+ArrowLeft copy still work without disturbing Focus.
        app.focus = Focus::Items;
        (app.cmp_head, app.diff_cursor, app.cmp_col) = (None, Some(enum_ri), 0);
        let _ = step_empty(&mut w, &mut app);
        press(&mut w, &mut app, egui::Key::ArrowRight, egui::Modifiers::ALT);
        assert_eq!(app.focus, Focus::Items);
        press(&mut w, &mut app, egui::Key::ArrowDown, egui::Modifiers::ALT);
        assert!(app.diff_cursor.is_some() && app.cmp_head.is_none());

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
        (app.mode, app.cols, app.matrix_only_diff, app.focus) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false, Focus::Items);

        let mut w = Window::new();
        let run_view = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> egui::FullOutput {
            let raw = |evs| egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                events: evs,
                ..Default::default()
            };
            let _ = w.ctx.run(raw(events), |ctx| app.update(ctx, &mut w.frame));
            w.ctx.run(raw(vec![]), |ctx| app.update(ctx, &mut w.frame))
        };

        let out0 = run_view(&mut w, &mut app, vec![]);
        let drawn0 = texts(&out0.shapes);
        assert!(!drawn0.iter().any(|t| t.contains("Selected row:")), "bottom Selected row dock must be removed: {drawn0:?}");
        assert!(!drawn0.iter().any(|t| t == "Copy all text" || t == "Copy text"), "bottom copy buttons must be removed");

        // Stepping down with ArrowDown from row 0 onto row 1 still updates diff_cursor cleanly without any bottom dock.
        app.diff_cursor = Some(0);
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
            if app.diff_cursor == Some(1) && app.cmp_head.is_none() {
                break;
            }
        }
        assert_eq!(app.diff_cursor, Some(1));
        assert!(!texts(&out1.shapes).iter().any(|t| t.contains("Selected row:")));

        done(&dir, &user);
    }

    #[test]
    fn compare_column_header_reordering_uses_single_header_menu() {
        let (mut app, dir, user) = sample_app("mv_cmp_hdr_menu", Some(stub_menus));
        app.recovered.clear();
        let b = app.doc.as_ref().unwrap().edited.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.matrix_only_diff, app.focus) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false, Focus::Items);

        let mut w = Window::new();
        let run_view = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> egui::FullOutput {
            let raw = |evs| egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                events: evs,
                ..Default::default()
            };
            let _ = w.ctx.run(raw(events), |ctx| app.update(ctx, &mut w.frame));
            w.ctx.run(raw(vec![]), |ctx| app.update(ctx, &mut w.frame))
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

        let out_menu = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Ak::Click,
            target: chev_btns[1].1,
            data: None,
        })]);
        let drawn_menu = texts(&out_menu.shapes);
        assert!(drawn_menu.iter().any(|t| t == "Make baseline"));
        assert!(drawn_menu.iter().any(|t| t == "Move left"));
        assert!(drawn_menu.iter().any(|t| t == "Remove column"));

        let move_left_id = out_menu.platform_output.accesskit_update.as_ref()
            .and_then(|u| u.nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label() == Some("Move left")))
            .map(|(id, _)| *id)
            .expect("Move left menu button");
        let _ = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Ak::Click,
            target: move_left_id,
            data: None,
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
        let mut w = Window::new();

        let render = |w: &mut Window, app: &mut App| -> egui::FullOutput {
            let raw = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                ..Default::default()
            };
            let _ = w.ctx.run(raw(), |ctx| app.update(ctx, &mut w.frame));
            w.ctx.run(raw(), |ctx| app.update(ctx, &mut w.frame))
        };

        for density in [0_u8, 1, 2] {
            app.prefs.density = density;
            app.mode = Mode::Edit;
            app.view = View::Tab(tab0.clone());
            let mut edit_head_ys: Vec<(f32, f32)> = Vec::new();
            for focus in [Focus::Tabs, Focus::Groups, Focus::Items, Focus::Detail] {
                app.focus = focus;
                let out = render(&mut w, &mut app);
                let accent = w.ctx.style().visuals.selection.stroke.color;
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

            (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
            let mut cmp_head_ys: Vec<(f32, f32)> = Vec::new();
            for focus in [Focus::Tabs, Focus::Items] {
                app.focus = focus;
                let out = render(&mut w, &mut app);
                let accent = w.ctx.style().visuals.selection.stroke.color;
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
            let _ = w.ctx.run(raw(events), |ctx| app.update(ctx, &mut w.frame));
            w.ctx.run(raw(vec![]), |ctx| app.update(ctx, &mut w.frame))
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
        let out_swapped = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: swap_id, data: None })]);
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

        (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::a(1)], false);
        let mut w = Window::new();
        let (drawn_cmp, said_cmp) = w.settle(&mut app);
        for hdr in ["Stills:", "Movie:", "S&Q:", "Time-lapse:"] {
            assert!(drawn_cmp.iter().any(|t| t == hdr), "missing grouped picker label {hdr:?}: {drawn_cmp:?}");
        }
        assert!(!drawn_cmp.iter().any(|t| t == "S4" || t == "S10" || t == "S12"), "legacy S4-S12 picker labels removed: {drawn_cmp:?}");
        for a11y in ["A Still 1", "A Movie 1", "A S&Q 1", "A TL 1"] {
            assert!(said_cmp.iter().any(|(_, _, lbl, _)| lbl == a11y), "missing AccessKit picker label {a11y:?}");
        }

        // Memories page shows clean mode bank labels without repeating M/S prefixes inside ranges.
        (app.mode, app.view) = (Mode::Edit, View::Memories);
        let (drawn_mem, _) = w.settle(&mut app);
        for bank in ["Stills (1–3)", "Movie (1–3)", "S&Q (1–3)", "Time-lapse (1–3)"] {
            assert!(drawn_mem.iter().any(|t| t == bank), "missing bank range label {bank:?}: {drawn_mem:?}");
        }

        // Turning Expert technical details on appends `(section N)` in section tooltips.
        app.prefs.expert = true;
        app.sync_expert_state();
        assert_eq!(app.section_tooltip(4), "Movie Memory 1 (section 4)");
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
        app.matrix_closed.clear();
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
        app.compare_entry = BarKey::Tab(chosen_tab);
        let tab_rows = app.compare_rows_in(app.compare_menu().as_deref(), &app.compare_entry, "", &cols_ab);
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
            let _ = w.ctx.run(raw(events), |ctx| app.update(ctx, &mut w.frame));
            w.ctx.run(raw(vec![]), |ctx| app.update(ctx, &mut w.frame))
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
        let out_diffs = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Ak::Click,
            target: diffs_id,
            data: None,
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
        let out_same = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Ak::Click,
            target: same_id,
            data: None,
        })]);
        assert_eq!(app.diff_filter(), DiffFilter::Same);
        let drawn_same = texts(&out_same.shapes);
        assert!(has_row(&drawn_same, &title_same), "Same filter must show matching row");
        assert!(!has_row(&drawn_same, &title_diff), "Same filter must hide differing row");

        // Select Diffs row 0 (`s_diff`) and click Copy Right → toolbar button to copy A -> B
        app.set_diff_filter(DiffFilter::Diffs);
        app.diff_cursor = Some(0);
        app.cmp_col = 0;
        let out_sel = run_view(&mut w, &mut app, vec![]);
        let cp_right_id = out_sel.platform_output.accesskit_update.as_ref()
            .and_then(|u| u.nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label() == Some("Copy Right →")))
            .map(|(id, _)| *id)
            .expect("Copy Right toolbar button");
        let _ = run_view(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Ak::Click,
            target: cp_right_id,
            data: None,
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
        app.cmp_col = 1;
        assert!(app.move_col(2, 0));
        assert_eq!(app.cols, vec![Col::b(0), Col::a(0), Col::a(1)]);
        assert_eq!(app.cmp_col, 2, "focused column tracks moved slice");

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
        save_app.last_edit = None;
        assert!(save_app.apply(vec![Action::Set(0, pick.slot(), alt_val)]).is_none());
        save_app.last_edit = None;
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
        let frame = &mut w.frame;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
            events,
            ..Default::default()
        };
        w.ctx.run(input, |ctx| app.update(ctx, frame))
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
        assert!(!app.detail_pane_sub.get(), "Detail starts in top pill pane");
        assert_eq!(app.detail_sub_kind.get(), DetailSubKind::HybridParams);
        assert!(
            !texts(&out_top.shapes).iter().any(|t| t.contains("Tab: switch to params") || t.contains("Params focused")),
            "inline Tab/Params hint should not clutter Detail header"
        );
        let accent = w.ctx.style().visuals.selection.stroke.color;
        let (bars_top, _) = collect_test_focus_bars(&out_top.shapes, accent);
        assert_eq!(bars_top.len(), 1, "expected 1 active focus bar on Detail top pane");
        let top_bar = bars_top[0];

        let out_bot = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Detail);
        assert!(app.detail_pane_sub.get(), "Tab moves focus to bottom Parameters box");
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
        assert!(!app.detail_pane_sub.get(), "Esc exits bottom Parameters box");
        let (bars_back, _) = collect_test_focus_bars(&out_esc.shapes, accent);
        assert_eq!(bars_back.len(), 1);
        assert!((bars_back[0].top() - top_bar.top()).abs() < 1.0, "top focus bar restored cleanly");

        app.detail_cursor.set(Some(0));
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items, "ArrowLeft from first pill returns to Items");

        // Linear Tab / Shift+Tab pane navigation (no focus trap inside Detail)
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!((app.focus, app.detail_pane_sub.get()), (Focus::Detail, false));
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!((app.focus, app.detail_pane_sub.get()), (Focus::Detail, true));
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!((app.focus, app.detail_pane_sub.get()), (Focus::Tabs, false), "Tab exits Detail bottom to Tabs");
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Groups);
        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert_eq!(app.focus, Focus::Items);

        let shift_tab = |w: &mut Window, app: &mut App| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                modifiers: egui::Modifiers::SHIFT,
                events: vec![egui::Event::Key {
                    key: egui::Key::Tab,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::SHIFT,
                }],
                ..Default::default()
            };
            let _ = w.ctx.run(input, |ctx| app.update(ctx, &mut w.frame));
            let _ = sized_step(w, app, vec![]);
        };
        shift_tab(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Groups, "Shift+Tab returns from Items to Groups");
        shift_tab(&mut w, &mut app);
        assert_eq!(app.focus, Focus::Tabs, "Shift+Tab returns from Groups to Tabs");
        shift_tab(&mut w, &mut app);
        assert_eq!((app.focus, app.detail_pane_sub.get()), (Focus::Detail, true), "Shift+Tab wraps from Tabs into Detail bottom");
        shift_tab(&mut w, &mut app);
        assert_eq!((app.focus, app.detail_pane_sub.get()), (Focus::Detail, false), "Shift+Tab moves from Detail bottom to Detail top");
        shift_tab(&mut w, &mut app);
        assert_eq!((app.focus, app.detail_pane_sub.get()), (Focus::Items, false), "Shift+Tab exits Detail top to Items");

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
        let out_top = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail);
        assert_eq!(app.detail_sub_kind.get(), DetailSubKind::SubChoices);
        assert!(!app.detail_pane_sub.get());
        let accent = w.ctx.style().visuals.selection.stroke.color;
        let (bars_top, _) = collect_test_focus_bars(&out_top.shapes, accent);
        assert_eq!(bars_top.len(), 1);
        let top_bar = bars_top[0];

        let out_bot = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Detail);
        assert!(app.detail_pane_sub.get(), "Right moves into bottom SubChoices box");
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
        assert!(!app.detail_pane_sub.get(), "ArrowUp from first sub-choice returns to top options");
        assert_eq!(app.focus, Focus::Detail);

        let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
        assert!(app.detail_pane_sub.get(), "Tab re-enters SubChoices box");
        let _ = sized_key(&mut w, &mut app, egui::Key::Escape);
        assert!(!app.detail_pane_sub.get(), "Escape steps back to top options");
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
                let lines = app.view_lines(&rows);
                crate::pages::customize::cross_mode_matrix(&app, &lines, &rows)?;
                lines.iter().enumerate().find_map(|(li, l)| {
                    let Line::Heading { path, at, .. } = l else { return None };
                    let (_, panel) = crate::pages::customize::custom_key_panel(&lines, &rows, li)?;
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
        let accent = w.ctx.style().visuals.selection.stroke.color;

        // Caret Right enters horizontal Surface strip (`All`, then each surface pill) without jumping to Detail.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items);
        assert!(
            matches!(app.item_strip, Some(ItemStrip::CustomKeySurface { idx: 0, .. })),
            "expected CustomKeySurface idx=0, got strip={:?} head={:?} item={:?} has_grid={}",
            app.item_strip, app.item_head, app.item, app.items_has_grid_row.get()
        );

        for want_idx in 1..=ck_surf_count {
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
            assert_eq!(app.focus, Focus::Items, "stepping Surface strip idx={want_idx} stays in Items");
            assert!(matches!(app.item_strip, Some(ItemStrip::CustomKeySurface { idx, .. }) if idx == want_idx));
        }

        // Down enters filtered rows; Up returns to strip; Left past All exits to Groups.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        assert!(app.item_strip.is_none());
        assert!(app.item.is_some());
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        assert!(matches!(app.item_strip, Some(ItemStrip::CustomKeySurface { idx, .. }) if idx == ck_surf_count));

        for _ in 0..ck_surf_count {
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        }
        assert!(matches!(app.item_strip, Some(ItemStrip::CustomKeySurface { idx: 0, .. })));
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Groups, "Left past All exits to Groups");

        // Enter strip again and walk Right past last surface pill into Categorized Detail (`Categories` <-> `Options`).
        app.focus = Focus::Items;
        app.select(None, app.group.clone(), None);
        app.item_head = Some(ck_fold_id);
        let _ = sized_settle(&mut w, &mut app);
        for _ in 0..=(ck_surf_count + 1) {
            let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        }
        assert_eq!(app.focus, Focus::Detail, "Right past last surface enters Detail");
        assert_eq!(app.detail_sub_kind.get(), DetailSubKind::Categorized);
        assert!(!app.detail_pane_sub.get());
        let out_cat = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let (cat_bars, _) = collect_test_focus_bars(&out_cat.shapes, accent);
        assert_eq!(cat_bars.len(), 1);
        let out_opts = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert!(app.detail_pane_sub.get(), "Right moves from Categories column to Options column");
        let (opt_bars, _) = collect_test_focus_bars(&out_opts.shapes, accent);
        assert_eq!(opt_bars.len(), 1);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert!(!app.detail_pane_sub.get(), "Left returns from Options column to Categories column");
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowLeft);
        assert_eq!(app.focus, Focus::Items, "Left from Categories exits back to Items");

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
                let lines = app.view_lines(&rows);
                lines.iter().enumerate().find_map(|(li, l)| {
                    let Line::Heading { path, at, .. } = l else { return None };
                    let (_, grid) = crate::pages::customize::fn_menu_grid(&lines, &rows, li)?;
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

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items);
        assert!(matches!(app.item_strip, Some(ItemStrip::FnMode { idx: 0, .. })));
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items);
        assert!(matches!(app.item_strip, Some(ItemStrip::FnMode { idx: 1, .. })));

        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        assert!(app.item_strip.is_none());
        assert!(app.items_has_grid_row.get(), "Down from Fn set strip lands on FnTile grid");
        let t0 = app.item_key.clone();
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items, "Right inside FnTile moves to adjacent tile");
        assert_ne!(app.item_key, t0);
        let t1 = app.item_key.clone();
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        assert_eq!(app.focus, Focus::Items);
        assert_ne!(app.item_key, t1, "Down inside FnTile moves vertically in grid");

        done(&dir, &user);
    }

    #[test]
    fn detail_panel_responsive_default_width_and_saved_pref() {
        use crate::pages::menu_view::detail_panel_bounds;

        // Pure sizing math across viewport widths and saved values.
        assert_eq!(detail_panel_bounds(594.0, None), (334.0, 300.0, 334.0));
        assert_eq!(detail_panel_bounds(770.0, None), (385.0, 300.0, 510.0));
        assert_eq!(detail_panel_bounds(850.0, None), (425.0, 300.0, 590.0));
        assert_eq!(detail_panel_bounds(1010.0, None), (505.0, 300.0, 750.0));
        assert_eq!(detail_panel_bounds(1300.0, None), (520.0, 300.0, 1040.0));
        assert_eq!(detail_panel_bounds(850.0, Some(f32::NAN)), (425.0, 300.0, 590.0));
        assert_eq!(detail_panel_bounds(850.0, Some(-10.0)), (425.0, 300.0, 590.0));
        assert_eq!(detail_panel_bounds(850.0, Some(999.0)), (590.0, 300.0, 590.0));
        assert_eq!(detail_panel_bounds(850.0, Some(150.0)), (300.0, 300.0, 590.0));

        // Rendering at 1280x900 opens wider than the legacy 330px fixed width.
        let (mut app, dir, user) = sample_app("mv_detail_width_default", None);
        app.recovered.clear();
        let tab0 = app.schema.tabs[0].clone();
        app.view = View::Tab(tab0);
        app.focus = Focus::Detail;
        let mut w = Window::new();
        let out_default = sized_settle(&mut w, &mut app);
        let accent = w.ctx.style().visuals.selection.stroke.color;
        let (bars_default, _) = collect_test_focus_bars(&out_default.shapes, accent);
        assert_eq!(bars_default.len(), 1);
        let default_bar_w = bars_default[0].width();
        assert!(default_bar_w >= 400.0, "1280px window should open Detail wider than legacy 330px (bar_w={default_bar_w})");

        // Saved user splitter preference is respected on startup.
        app.prefs.detail_width = Some(480.0);
        let mut w_saved = Window::new();
        let out_saved = sized_settle(&mut w_saved, &mut app);
        let (bars_saved, _) = collect_test_focus_bars(&out_saved.shapes, accent);
        assert_eq!(bars_saved.len(), 1);
        let saved_bar_w = bars_saved[0].width();
        assert!(
            ((saved_bar_w - default_bar_w) - 55.0).abs() <= 4.0,
            "expected saved Detail width 480px vs default ~425px (+55px): default_bar={default_bar_w}, saved_bar={saved_bar_w}"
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
        app.prefs.detail_width = Some(480.0);

        let mut w = Window::new();
        // Settle once on a tab view so `PanelState` for `detail` is persisted in egui memory at ~480pt.
        let _ = sized_settle(&mut w, &mut app);
        let before_w = w.ctx
            .data_mut(|d| d.get_persisted::<egui::containers::panel::PanelState>(egui::Id::new("detail")))
            .expect("Detail panel state should be persisted after rendering")
            .rect
            .width();
        assert!(before_w >= 475.0, "expected custom Detail panel width ~480pt, got {before_w:.1}");
        // Also seed a persisted split-panel state to verify non-active PanelState entries are wiped.
        let split_id = egui::Id::new("detail_split_top");
        w.ctx.data_mut(|d| d.insert_persisted(split_id, egui::containers::panel::PanelState {
            rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 220.0)),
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
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: id_reset_disp, data: None })]);
        let out = sized_settle(&mut w, &mut app);
        assert_eq!(app.settings_reset_ask, Some(ResetAsk::DisplayLayout));

        let id_cancel = find_btn(&read_said(&out), "Cancel");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: id_cancel, data: None })]);
        let out = sized_settle(&mut w, &mut app);
        assert_eq!(app.settings_reset_ask, None);
        assert_eq!(app.prefs.theme(), "dracula");

        // Confirm display & layout reset: inspect immediately after click frame before next frame's menu_view recreates PanelState
        let id_reset_disp = find_btn(&read_said(&out), "Reset display & layout defaults…");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: id_reset_disp, data: None })]);
        let out = sized_settle(&mut w, &mut app);
        let id_confirm_disp = find_btn(&read_said(&out), "Confirm reset");
        let out_reset = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: id_confirm_disp, data: None })]);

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
            .data_mut(|d| d.get_persisted::<egui::containers::panel::PanelState>(egui::Id::new("detail")))
            .expect("Detail panel state re-populated after settle")
            .rect
            .width();
        assert!(
            after_w <= before_w - 40.0,
            "Detail panel should snap back to responsive default width: before={before_w:.1}, after={after_w:.1}"
        );
        app.prefs.last_a = Some("/tmp/A.DAT".into());
        let id_reset_all = find_btn(&read_said(&out), "Reset all preferences…");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: id_reset_all, data: None })]);
        let out = sized_settle(&mut w, &mut app);
        assert_eq!(app.settings_reset_ask, Some(ResetAsk::AllPrefs));

        let id_confirm_all = find_btn(&read_said(&out), "Reset all preferences");
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: id_confirm_all, data: None })]);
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
        let find_btn = |said: &Said, name: &str| -> NodeId {
            let hits: Vec<NodeId> = said.iter().filter(|(_, r, l, _)| *r == Role::Button && l == name).map(|(id, ..)| *id).collect();
            assert_eq!(hits.len(), 1, "expected unique button `{name}` in {said:?}");
            hits[0]
        };

        let mut w = Window::new();
        let out_start = sized_settle(&mut w, &mut app);
        let said_start = read_said(&out_start);
        let entries = app.edit_entries(0, app.menu_shown().as_deref(), "", false);
        let all_entry = entries.iter().find(|e| e.key == BarKey::All).expect("All settings sidebar entry");
        let tab_sum: usize = entries.iter().filter_map(|e| matches!(e.key, BarKey::Tab(_)).then_some(e.count?)).sum();
        assert_eq!(all_entry.count, Some(tab_sum));
        let all_btn_lbl = format!("{ALL_SETTINGS}  ({tab_sum})");
        let id_all = find_btn(&said_start, &all_btn_lbl);

        // Clicking `All settings` switches into `View::All` and focuses `Focus::Items`.
        let _ = sized_step(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: id_all, data: None })]);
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
        if app.detail_sub_kind.get() != DetailSubKind::None {
            let _ = sized_key(&mut w, &mut app, egui::Key::Tab);
            assert!(app.detail_pane_sub.get(), "Tab reaches Detail bottom sub-pane when split");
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
        if app.detail_sub_kind.get() != DetailSubKind::None {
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
        assert!(entries_after.iter().find(|e| e.key == BarKey::All).unwrap().badge >= 1);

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
        assert_eq!(app.view, View::All, "Down in Menu from View::Changes steps into listed Menu entries");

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

        // Single-content views (Main, Changes) respond to Up/Down immediately, even when focus is on Items.
        app.view = View::Main;
        app.focus = crate::window::keys::Focus::Items;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let _ = sized_settle(&mut w, &mut app);
        assert_ne!(app.view, View::Main, "ArrowDown advances out of Main even when focus was Items");
        assert_eq!(app.focus, crate::window::keys::Focus::Tabs);

        app.view = View::MyMenu;
        app.focus = crate::window::keys::Focus::Items;
        let _ = sized_settle(&mut w, &mut app);
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowDown);
        let _ = sized_settle(&mut w, &mut app);
        assert_ne!(app.view, View::MyMenu, "ArrowDown advances from single-content view even when focus was Items");
        assert_eq!(app.focus, crate::window::keys::Focus::Tabs);

        // Up returns back cleanly.
        let _ = sized_key(&mut w, &mut app, egui::Key::ArrowUp);
        let _ = sized_settle(&mut w, &mut app);
        assert_eq!(app.view, View::MyMenu);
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
            let accent = w.ctx.style().visuals.selection.stroke.color;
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
}

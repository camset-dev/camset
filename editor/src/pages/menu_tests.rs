use super::menu::*;
use crate::*;

/// The camera facts decision 20 moved into the definition (the audit's rows 7 to 23): read from the ILCE-1M2's,
/// with the editor's plain words when a definition leaves them out.
#[cfg(test)]
pub(crate) mod facts_tests {
    use super::*;
    use crate::definitions::definitions_tests::{app_with, scratch};
    use crate::test_support::{done, sample_app, texts};

    /// The camera's own words and the pages: where the modes come from, the Main and My Menu
    /// names, a tile's live text, the family tables, the save name.
    #[test]
    fn page_words_from_the_definition() {
        let (mut app, dir, user) = sample_app("pages", None);
        let t = &app.schema.camera.text;
        assert_eq!((t.main_title(), t.my_menu_name()), ("Main", "My Menu"));
        assert_eq!(app.modes_hover(), "The shooting modes in which this item appears in the camera's menu", "the source in Expert mode only");
        app.prefs.expert = true;
        assert_eq!(app.modes_hover(), "From Sony's Help Guide menu list: the shooting modes in which this menu item appears");
        app.prefs.expert = false;
        let tiles = &app.schema.camera.main_tiles.as_ref().unwrap().0[0].tiles;
        let shutter = tiles.iter().find(|t| t.kind == TileKind::Fraction).unwrap();
        assert_eq!(App::live_text(shutter), "on the camera");
        let pp: Vec<Setting> = app.schema.settings.iter().filter(|s| s.group.starts_with("Picture Profile PP")).cloned().collect();
        assert_eq!((app.family_column(&pp, "Picture Profile PP3"), app.family_note(&pp)), ("PP3".to_string(), "Each column is one profile. ".to_string()));
        let doc = app.doc.as_ref().unwrap();
        assert_eq!(app.suggested_name(doc), "CAMSETE1.DAT");
        // My Menu kept packed: removing closes the gap; a camera that does not pack only empties the slot
        let pages = app.mymenu_pages().unwrap();
        let (code, next) = (pages[0][0], pages[0][1]);
        let empty = app.schema.camera.my_menu.as_ref().unwrap().empty;
        if code != empty && next != empty {
            let (acts, said) = app.mymenu_remove(code).unwrap();
            assert!(said.starts_with("Removed from My Menu page 1") && acts.len() > 1, "{said}");
            app.schema.camera.my_menu.as_mut().unwrap().packed = false;
            let (acts, _) = app.mymenu_remove(code).unwrap();
            assert_eq!(acts.len(), 1, "only the slot emptied");
        }
        done(&dir, &user);
        // without them: the editor's plain words
        let (app, dir, user) = sample_app("pages_bare", Some(|v| {
            let c = v["camera"].as_object_mut().unwrap();
            for k in ["modes_source", "main_title", "my_menu_name"] { c["text"].as_object_mut().unwrap().remove(k); }
            c.remove("save_name");
            for f in c["families"].as_array_mut().unwrap() { f.as_object_mut().unwrap().remove("column_label"); f.as_object_mut().unwrap().remove("note"); }
            for ts in c["main_tiles"].as_array_mut().unwrap() { for t in ts["tiles"].as_array_mut().unwrap() { t.as_object_mut().unwrap().remove("live_text"); } }
        }));
        assert_eq!(app.modes_hover(), "The shooting modes in which this item appears in the camera's menu");
        assert_eq!(app.suggested_name(app.doc.as_ref().unwrap()), "CAMSET01.DAT");
        let pp: Vec<Setting> = app.schema.settings.iter().filter(|s| s.group.starts_with("Picture Profile PP")).cloned().collect();
        assert_eq!((app.family_column(&pp, "Picture Profile PP3"), app.family_note(&pp)), ("Picture Profile PP3".to_string(), String::new()));
        let tiles = &app.schema.camera.main_tiles.as_ref().unwrap().0[0].tiles;
        assert_eq!(App::live_text(tiles.iter().find(|t| t.kind == TileKind::Fraction).unwrap()), crate::main_page::ON_CAMERA);
        done(&dir, &user);
    }

    /// Every setting of the shipped definition the Menu shows (Expert mode's left out) is listed under an entry of
    /// the Menu: its own tab, the My Menu page for My Menu's tab, or Other for a tab the definition does not list; a
    /// jump to it (`shown_view`) opens that page. Without My Menu in the definition, its tab's settings are under
    /// Other and the My Menu page gives way to the first tab.
    #[test]
    fn every_setting_has_a_place_in_the_menu() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample();
        // a tab the definition does not list, as a definition may name one
        let first = app.schema.tabs[0].clone();
        let moved = app.schema.settings.iter().position(|s| s.area == "global" && !s.expert && s.tab == first).unwrap();
        app.schema.settings[moved].tab = "A tab of no list".into();
        for with_my_menu in [true, false] {
            if !with_my_menu {
                app.schema.camera.my_menu = None;
            }
            let name = app.schema.camera.text.my_menu_name().to_string();
            let off = app.schema.camera.text.off_menu_name().to_string();
            for flat in [false, true] {
                app.prefs.flat_list = flat;
                let tabs = app.menu_tabs();
                assert_eq!(tabs.last(), Some(&if flat { OTHER_TAB.to_string() } else { off.clone() }), "the entry for what the menus do not hold last, as on the camera only");
                assert!(!tabs.contains(&name), "My Menu is not a tab of the Menu");
                let on_my_menu: Vec<String> = app.mymenu_groups().into_iter().flat_map(|(_, rows)| rows.into_iter().flatten().map(|s| s.key)).collect();
                assert_eq!(!on_my_menu.is_empty(), with_my_menu, "My Menu's own tab is on its page only with My Menu");
                // the groups of an entry in the camera's menu a jump opens (`jump_place`; none without menus)
                let mut groups: std::collections::HashMap<(Option<String>, String), Vec<String>> = Default::default();
                for s in app.schema.settings.iter().filter(|s| !s.expert) {
                    let target = if s.area == "global" { 0 } else { 1 };
                    match app.view_of(s) {
                        View::MyMenu => assert!(with_my_menu && on_my_menu.contains(&s.key), "{} is not on the My Menu page", s.name),
                        View::Tab(t) => {
                            assert!(tabs.contains(&t) && t == app.entry_of(s), "{}: {t} is not an entry of the Menu", s.name);
                            assert!(app.settings_in(target, Some(&t)).any(|o| o.key == s.key), "{} is not under {t}", s.name);
                            assert_eq!(app.settings_in(target, None).filter(|o| o.key == s.key).count(), 1);
                            let shown = app.shown_group_of(s);
                            let menu = app.jump_place(s, target, app.menu_shown().as_deref()).0;
                            let held = groups.entry((menu.clone(), t.clone())).or_insert_with(|| app.tab_groups_in(target, menu.as_deref(), &t, "", false).into_iter().map(|(g, _, _)| g).collect());
                            assert!(held.contains(&shown) || app.target != target, "{}: {t} has no group {shown} in {menu:?}", s.name);
                        }
                        v => panic!("{}: a jump opens {v:?}", s.name),
                    }
                }
            }
            app.prefs.flat_list = false;
            assert_eq!(app.menu_entry_of("A tab of no list"), OTHER_TAB);
            assert_eq!(app.menu_entry_of(&name) == name, with_my_menu);
            assert!(app.settings_in(0, Some(OTHER_TAB)).any(|s| s.tab == "A tab of no list"));
        }
        assert_eq!(app.shown_view(View::MyMenu), View::Tab(first), "no My Menu page without My Menu");
    }

    /// As on the camera, the settings the camera's menus do not hold are under an entry of their own, after the tabs
    /// (`text.off_menu_name`, "Not in the menus" without it): every one on no camera row whose group has none on one
    /// either, grouped by tab and group; a group with a row keeps its other settings under "More settings in this
    /// group", a family's table and My Menu's own tab stay where they are, and a setting with a row stays on it
    /// whatever its source. The rule rests on the places alone. The flat list moves nothing. Jumps (open in its
    /// menu, Compare's Open in Edit, the search, next edit) and the switch of layout follow it, and the edit counts.
    #[test]
    fn what_the_menus_do_not_hold_has_an_entry_of_its_own() {
        let mut app = App::new(vec![], Prefs::default());
        // as before menus, whatever the shipped definition lists (this test is not about the menus)
        crate::test_support::as_before_menus(&mut app);
        app.open_sample();
        let off = app.schema.camera.text.off_menu_name().to_string();
        assert_eq!(off, "Not in the menus");
        assert!(app.settings_in(0, Some(&off)).next().is_none() && !app.side_bar_lists(&off), "off-menu internal records stay hidden outside Expert mode");
        app.prefs.expert = true;
        assert!(app.camera_layout() && app.menu_tabs().last() == Some(&off));
        let away: Vec<Setting> = app.settings_in(0, Some(&off)).cloned().collect();
        assert!(!away.is_empty());
        let placed = app.placed_groups();
        for s in &away {
            assert!(!s.placed() && app.schema.tabs.contains(&s.tab), "{}", s.name);
            assert!(!placed.get(&s.tab).is_some_and(|g| g.contains(&s.group)), "{}: its group has a camera row", s.name);
            assert!(app.settings_in(0, Some(&s.tab)).all(|o| o.key != s.key), "{} is under its tab too", s.name);
        }
        // a group with a camera row keeps its settings with none; a family's table and My Menu's own tab stay
        let mixed = app.settings_in(0, None).find(|s| !s.placed() && placed.get(&s.tab).is_some_and(|g| g.contains(&s.group))).cloned().unwrap();
        assert!(!app.off_menu(&mixed) && app.entry_of(&mixed) == mixed.tab);
        let fam = |s: &&Setting| app.schema.camera.families.iter().any(|f| !f.prefix.is_empty() && s.group.starts_with(&f.prefix));
        let family = app.settings_in(0, None).filter(fam).find(|s| !s.placed()).or_else(|| app.settings_in(0, None).find(fam)).cloned().unwrap();
        assert!(!app.off_menu(&family));
        let my_menu = app.schema.camera.text.my_menu_name().to_string();
        assert!(app.settings_in(0, Some(&my_menu)).all(|s| !app.off_menu(s)));
        // groups by tab and group, in the Menu's order of tabs; none of them left in its tab's groups column
        let groups = app.tab_groups(&off);
        let tab_at = |g: &str| app.schema.tabs.iter().position(|t| g.starts_with(&format!("{t} > "))).unwrap();
        assert!(groups.iter().all(|(g, family, rows)| !family && rows.iter().flatten().all(|s| *g == App::off_group(s))));
        assert!(groups.windows(2).all(|w| tab_at(&w[0].0) <= tab_at(&w[1].0)));
        let one = away[0].clone();
        assert!(app.tab_groups(&one.tab).iter().all(|(_, _, rows)| rows.iter().flatten().all(|s| s.key != one.key)));
        assert_eq!(app.where_shown(&one), format!("{off} > {} > {}", one.tab, one.group));
        // the rule rests on the places: a setting placed on a camera row brings its whole group back to its tab
        let mut moved = app.schema.settings.iter().find(|s| s.key == one.key).cloned().unwrap();
        moved.row = vec!["A row".into()];
        moved.row_at = vec![1];
        let mut placed_app = App::new(vec![], Prefs::default());
        placed_app.open_sample();
        let at = placed_app.schema.settings.iter().position(|s| s.key == one.key).unwrap();
        placed_app.schema.settings[at] = moved;
        placed_app.schema_gen += 1;
        assert!(placed_app.settings_in(0, None).filter(|s| s.tab == one.tab && s.group == one.group).all(|s| !placed_app.off_menu(s)));
        // jumps: open in its menu, Open in Edit, the search, next edit
        app.open_in_menu(&one);
        assert_eq!((&app.view, app.group.clone(), app.item.as_deref()), (&View::Tab(off.clone()), Some(App::off_group(&one)), Some(one.name.as_str())));
        app.view = View::Main;
        app.open_in_edit_from_compare(&one, 0);
        assert_eq!(app.view, View::Tab(off.clone()));
        let doc = app.doc.as_ref().unwrap();
        let editable = away.iter().find(|s| s.scalar && s.offered(false).len() >= 2 && app.shape_ok_in(s, 0) && app.locked_why(s, 0).is_none() && doc.value(0, s.slot()).is_some()).cloned().unwrap();
        let cur = doc.value(0, editable.slot()).unwrap();
        let other = editable.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != cur).unwrap();
        app.apply(vec![Action::Set(0, editable.slot(), other)]);
        assert_eq!((app.counts(Some(&off)), app.counts(Some(&editable.tab))), (1, 0), "the edit counts where it is shown");
        app.view = View::Main;
        app.step_edit(1);
        assert_eq!((&app.view, app.group.clone(), app.item.as_deref()), (&View::Tab(off.clone()), Some(App::off_group(&editable)), Some(editable.name.as_str())));
        // the flat list: back in its tab, the chosen setting still chosen; the entry gives way to the first tab
        app.item_key = Some(editable.key.clone());
        app.set_flat_list(true);
        assert_eq!((&app.view, app.group.clone()), (&View::Tab(editable.tab.clone()), Some(editable.group.clone())));
        assert!(!app.menu_tabs().contains(&off) && app.settings_in(0, Some(&off)).next().is_none());
        assert!(app.settings_in(0, Some(&one.tab)).any(|s| s.key == one.key) && app.shown_group_of(&one) == one.group);
        assert_eq!(app.shown_view(View::Tab(off.clone())), View::Tab(app.schema.tabs[0].clone()));
        assert_eq!((app.counts(Some(&off)), app.counts(Some(&editable.tab))), (0, 1));
        app.set_flat_list(false);
        assert_eq!((&app.view, app.group.clone()), (&View::Tab(off.clone()), Some(App::off_group(&editable))));
        // the search's link opens it there too
        app.search = editable.name.clone();
        assert!(app.search_hits().iter().any(|s| s.key == editable.key));
        // another name for the entry, from the definition's text
        app.schema.camera.text.off_menu_name = Some("Elsewhere".into());
        assert_eq!(app.entry_of(&one), "Elsewhere");
    }

    /// The rows as on the camera, from the definition's places alone (`row`, `row_at`, `under_option`): Drive Mode
    /// first, the choices of its options no rows (its detail panel shows them beside the option), a submenu as a
    /// heading; two settings of one name in two places
    /// stay two rows, told apart by `item_key`; F3, the search and Compare follow the layout shown, and Flat list is
    /// the definition's order. A definition without places has the flat list only, and no switch.
    #[test]
    fn rows_as_on_the_camera_from_the_definition() {
        let (mut app, dir, user) = sample_app("rows", None);
        assert!(app.places() && app.camera_layout(), "the default, when the definition places its settings");
        let group = |app: &App, g: &str| app.tab_groups("Shooting").into_iter().find(|(n, _, _)| n == g).unwrap().2;
        let rows = group(&app, "Drive Mode");
        let lines = app.group_lines(&rows);
        let drawn: Vec<(&str, usize)> = lines.iter().filter_map(|l| match l { Line::Row { index, depth, .. } => Some((rows[*index][0].name.as_str(), *depth)), _ => None }).collect();
        assert_eq!(drawn[0], ("Drive Mode", 0));
        assert!(!drawn.iter().any(|(n, _)| n.starts_with("Drive memory")), "the choices of its options are beside them, no rows: {drawn:?}");
        assert_eq!(drawn.len() + 15, rows.len(), "the group still holds (and counts) its fifteen choices beside their options: Drive Mode's seven, Bracket Type's four, the two Focus Bracket records, and the two Self-timer Type delays");
        assert!(lines.iter().any(|l| matches!(l, Line::Heading { label, depth: 0, .. } if label == "Cont. Shooting Speed")));
        assert!(!lines.contains(&Line::More), "every Drive Mode setting has its place");
        // the choices of Drive Mode's options, as its detail panel names them
        let own = &rows[menu_rows::order(&lines)[0]][0];
        let options: Vec<String> = menu_rows::sub_choices(own, rows.iter().map(|r| &r[0])).into_iter().map(|(_, o)| o).collect();
        assert_eq!((options.len(), options[0].as_str(), options[6].as_str()), (7, "Continuous Shooting", "DRO Bracket"), "{options:?}");          // the labels as the definition names them
        // one name in two places: two rows, never linked; item_key tells them apart
        let zoom = group(&app, "Zoom");
        let fixed: Vec<usize> = (0..zoom.len()).filter(|&i| zoom[i][0].name == "Fixed Speed REC").collect();
        assert_eq!(fixed.len(), 2, "two places, two settings");
        let name = "Fixed Speed REC".to_string();
        assert_eq!(App::pick_row(&zoom, Some(&name), Some(&zoom[fixed[1]][0].key)), Some(fixed[1]));
        assert_eq!(App::pick_row(&zoom, Some(&name), None), Some(fixed[0]));
        assert_eq!(App::pick_row(&zoom, Some(&name), Some(&"global:0xffff".to_string())), Some(fixed[0]));
        // F3 in the order shown: as on the camera, Drive Mode's choices before Drive Mode Limit; flat, by order
        let find = |app: &App, n: &str| app.schema.settings.iter().find(|s| s.name == n && s.area == "global").unwrap().clone();
        let (speed, limit) = (find(&app, "Drive memory - continuous shooting speed"), find(&app, "Drive Mode Limit: Cont. Bracket"));
        for s in [&speed, &limit] {
            let cur = app.doc.as_ref().unwrap().value(0, s.slot());
            let v = s.values.iter().map(|(v, _)| *v).find(|v| Some(*v) != cur).unwrap();
            app.apply(vec![Action::Set(0, s.slot(), v)]);
        }
        app.view = View::Main;
        app.step_edit(1);
        assert_eq!((app.item.as_deref(), app.item_key.as_deref()), (Some(speed.name.as_str()), Some(speed.key.as_str())));
        let at = |hits: &[Setting], n: &str| hits.iter().position(|s| s.name == n).unwrap();
        app.search = "continuous".into();
        assert!(at(&app.search_hits(), &speed.name) < at(&app.search_hits(), "Drive Mode Limit: Continuous Shooting: Hi"));
        let in_compare = |app: &App, n: &str| app.build_matrix_rows("continuous", Some("Shooting"), false).iter().position(|r| r.2[0].name == n).unwrap();
        assert!(in_compare(&app, &speed.name) < in_compare(&app, "Drive Mode Limit: Continuous Shooting: Hi"));
        app.set_flat_list(true);
        assert!(!app.camera_layout() && app.places(), "the switch stays, set to the flat list");
        assert_eq!(app.group_lines(&rows), (0..rows.len()).map(|index| Line::Row { index, depth: 0 }).collect::<Vec<_>>());
        app.view = View::Main;
        app.step_edit(1);
        assert_eq!(app.item.as_deref(), Some(speed.name.as_str()), "by order: the camera numbering puts Drive Mode's choices before Drive Mode Limit, flat as on the camera");
        assert!(at(&app.search_hits(), &speed.name) < at(&app.search_hits(), "Drive Mode Limit: Continuous Shooting: Hi"));
        assert!(in_compare(&app, &speed.name) < in_compare(&app, "Drive Mode Limit: Continuous Shooting: Hi"));
        // drawn both ways, the detail panel with Drive Mode's choice, a folded row and the named twin too
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        app.search.clear();
        for (flat, group, item, key) in [(false, "Drive Mode", "Drive Mode", None), (true, "Drive Mode", "Drive Mode", None), (false, "Zoom", "Fixed Speed REC", Some(zoom[fixed[1]][0].key.clone()))] {
            app.set_flat_list(flat);
            (app.mode, app.view, app.group, app.item, app.item_key) = (Mode::Edit, View::Tab("Shooting".into()), Some(group.into()), Some(item.into()), key);
            app.folded.insert(App::fold_key("Shooting", "Drive Mode", &["Cont. Shooting Speed".to_string()]));
            let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, &mut frame));
            assert_eq!(app.item.as_deref(), Some(item), "the selection stays");
        }
        // a choice opened from a search (or F3, All edits, Compare, the history) opens Drive Mode, its box marked;
        // in the flat list it is a row of its own and opens as one
        for flat in [false, true] {
            app.set_flat_list(flat);
            app.folded.clear();
            (app.mode, app.view, app.group, app.item, app.item_key, app.sub_focus) = (Mode::Edit, View::Search, None, None, None, None);
            app.open_in_menu(&speed);
            let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, &mut frame));
            if flat {
                assert_eq!((app.item.as_deref(), app.sub_focus.as_deref()), (Some(speed.name.as_str()), None));
            } else {
                assert_eq!((app.item.as_deref(), app.sub_focus.as_deref()), (Some("Drive Mode"), Some(speed.key.as_str())), "its owner's row, its box marked");
                assert!(!app.sub_scroll.get(), "scrolled to once, the frame it was drawn");
            }
        }
        app.set_flat_list(false);
        done(&dir, &user);

        let strip = |v: &mut serde_json::Value| {
            for s in v["settings"].as_array_mut().unwrap() {
                for k in ["row", "row_at", "under_option", "row_group", "row_mode"] {
                    s.as_object_mut().unwrap().remove(k);
                }
            }
        };
        let (app, dir, user) = sample_app("rows_none", Some(strip));
        assert!(!app.places() && !app.camera_layout(), "no places: the flat list, and no switch");
        let rows = group(&app, "Drive Mode");
        assert_eq!(app.group_lines(&rows).len(), rows.len());
        assert_eq!(group(&app, "Zoom").iter().filter(|r| r[0].name == "Fixed Speed REC").count(), 1, "as before places: one row of linked records");
        done(&dir, &user);
    }

    /// Focus Area's options as the camera lays them out, from the definition's `option_tree`: the detail panel draws the
    /// main options and, under Spot, its sizes; choosing Spot from Wide stores its first size, choosing it again keeps
    /// the size, a size is stored as itself; the row, Compare and the search keep the flat label ("Spot: M"). A
    /// definition without the field draws the flat list, as before.
    #[test]
    fn options_nested_as_on_the_camera() {
        let (mut app, dir, user) = sample_app("option_tree", None);
        let fa = app.schema.settings.iter().find(|s| s.key == "global:0x0f46").unwrap().clone();
        assert!(fa.scalar && app.shape_ok_in(&fa, 0), "a setting the sample lets the editor change");
        let tree = fa.option_tree().expect("the shipped definition nests Focus Area").to_vec();
        let (wide, spot) = (&tree[0], tree.iter().find(|n| n.label == "Spot").unwrap());
        let offered: Vec<i64> = fa.offered(true).iter().map(|(v, _)| *v).collect();
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut draw = |app: &mut App| -> Vec<String> {
            (app.mode, app.view, app.group, app.item, app.item_key) = (Mode::Edit, View::Tab(fa.tab.clone()), Some(app.shown_group_of(&fa)), Some(fa.name.clone()), Some(fa.key.clone()));
            let out = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(app, ctx, &mut frame));
            assert_eq!(app.item_key.as_deref(), Some(fa.key.as_str()), "the selection stays");
            texts(&out.shapes)
        };
        app.allow_unobserved = true;
        // on Wide: a plain option; choosing Spot stores its first size
        app.apply(vec![Action::Set(0, fa.slot(), wide.value.unwrap())]);
        let drawn = draw(&mut app);
        assert!(["Wide", "Spot", "Custom", "Tracking"].iter().all(|m| drawn.iter().any(|t| t == m)), "the main options");
        assert!(!drawn.iter().any(|t| t == "XS" || t == "Spot: XS"), "Spot's sizes only under Spot, once chosen");
        let first = spot.pick(Some(wide.value.unwrap()), &offered).unwrap();
        assert_eq!(first, spot.options[0].0);
        app.apply(vec![Action::Set(0, fa.slot(), first)]);
        draw(&mut app);
        // a size of its own; Spot again keeps it
        let m = spot.options.iter().find(|(_, l)| l == "M").unwrap().0;
        app.apply(vec![Action::Set(0, fa.slot(), m)]);
        let drawn = draw(&mut app);
        assert!(["XL", "L", "M", "S", "XS"].iter().all(|z| drawn.iter().any(|t| t == z)), "Spot's sizes under it: {drawn:?}");
        assert_eq!(spot.pick(Some(m), &offered), Some(m));
        let cur = app.doc.as_ref().unwrap().value(0, fa.slot());
        assert_eq!(App::describe(&fa, cur), "Spot: M", "the flat label everywhere else");
        done(&dir, &user);
        // no option_tree in the definition: the flat list
        let strip = |v: &mut serde_json::Value| {
            for s in v["settings"].as_array_mut().unwrap() {
                s.as_object_mut().unwrap().remove("option_tree");
            }
        };
        let (mut app, dir, user) = sample_app("option_tree_none", Some(strip));
        let fa = app.schema.settings.iter().find(|s| s.key == "global:0x0f46").unwrap().clone();
        assert!(fa.option_tree().is_none() && fa.values.len() == 24);
        app.allow_unobserved = true;
        let drawn = draw(&mut app);
        assert!(drawn.iter().any(|t| t == "Spot: XS") && !drawn.iter().any(|t| t == "XS"), "the flat list");
        done(&dir, &user);
    }

    /// As on the camera, a screen the definition keeps as a group of its own sits on its camera row in the camera's
    /// group (Recall Custom hold 1 under Reg. Custom Shoot Set, in Shooting Mode) and leaves the groups column; the
    /// rows only the Movie menu has follow a group's Stills rows under "In Movie mode", and a group only that menu has
    /// (TC/UB) comes where that menu has it. Every jump, F3, the order and the edit counts follow the layout in use;
    /// the flat list is the definition's groups, as before.
    #[test]
    fn sub_screens_and_movie_rows_as_on_the_camera() {
        let (mut app, dir, user) = sample_app("subscreens", Some(crate::test_support::strip_menus));
        let names = |app: &App| app.tab_groups("Shooting").into_iter().map(|(n, _, _)| n).collect::<Vec<_>>();
        let group = |app: &App, g: &str| app.tab_groups("Shooting").into_iter().find(|(n, _, _)| n == g).unwrap().2;
        let hold = app.schema.settings.iter().find(|s| s.group == "Recall Custom hold 1" && s.name == "Shoot Mode" && s.area == "global").unwrap().clone();
        let drive = app.schema.settings.iter().find(|s| s.group == "Drive Mode" && s.name == "Drive Mode" && s.area == "global").unwrap().clone();
        assert_eq!(hold.row_group.as_deref(), Some("Shooting Mode"));
        // as on the camera
        let shown = names(&app);
        assert!(!shown.iter().any(|g| g.starts_with("Recall Custom hold")), "{shown:?}");
        let at = |n: &str| shown.iter().position(|x| x == n).unwrap();
        assert!(at("Shutter/Silent") < at("Audio Recording") && at("Audio Recording") < at("TC/UB") && at("TC/UB") < at("Image Stabilization"), "{shown:?}");
        assert!(at("Shooting Mode") < at("Drive Mode"));
        assert_eq!(app.shown_group_of(&hold), "Shooting Mode");
        let rows = group(&app, "Shooting Mode");
        let lines = app.group_lines(&rows);
        assert!(lines.iter().any(|l| matches!(l, Line::Heading { label, depth: 1, path, .. } if label == "Recall Custom hold 1" && path[0] == "Reg. Custom Shoot Set")), "{lines:?}");
        let tc = group(&app, "TC/UB");
        assert_eq!(app.group_lines(&tc)[0], Line::Mode("Movie".into()), "TC/UB is the Movie menu's only");
        let iq = group(&app, "Image Quality/Rec");
        let lines = app.group_lines(&iq);
        let mode = lines.iter().position(|l| *l == Line::Mode("Movie".into())).expect("the Movie menu's rows of Image Quality/Rec");
        assert!(lines[..mode].iter().all(|l| !matches!(l, Line::Row { index, .. } if iq[*index][0].row_mode.is_some())), "the Stills rows first");
        assert!(lines[mode + 1..].iter().any(|l| matches!(l, Line::Heading { label, .. } if label == "S&Q Settings")));
        // the order across the tab follows the layout: Shooting Mode, with the hold, before Drive Mode
        let rank = app.menu_at();
        assert!(rank(&hold) < rank(&drive));
        // a jump, F3 and the edit counts in the camera's group
        app.open_in_menu(&hold);
        assert_eq!((app.group.as_deref(), app.item.as_deref()), (Some("Shooting Mode"), Some("Shoot Mode")));
        let cur = app.doc.as_ref().unwrap().value(0, hold.slot());
        let v = hold.values.iter().map(|(v, _)| *v).find(|v| Some(*v) != cur).unwrap();
        app.apply(vec![Action::Set(0, hold.slot(), v)]);
        let edited = |app: &App, g: &str| group(app, g).iter().filter(|r| r.iter().any(|s| app.changed(s))).count();
        assert_eq!(edited(&app, "Shooting Mode"), 1);
        app.view = View::Main;
        app.step_edit(1);
        assert_eq!((app.group.as_deref(), app.item_key.as_deref()), (Some("Shooting Mode"), Some(hold.key.as_str())));
        app.open_in_edit_from_compare(&hold, 0);
        assert_eq!(app.group.as_deref(), Some("Shooting Mode"));
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, &mut frame));
        assert_eq!((app.group.as_deref(), app.item_key.as_deref()), (Some("Shooting Mode"), Some(hold.key.as_str())), "the selection stays");
        // the flat list: the setting's own group, chosen still after the switch, in the definition's order
        app.set_flat_list(true);
        assert_eq!((app.group.as_deref(), app.item.as_deref()), (Some("Recall Custom hold 1"), Some("Shoot Mode")));
        assert!(names(&app).contains(&"Recall Custom hold 1".to_string()));
        assert_eq!(edited(&app, "Recall Custom hold 1"), 1);
        assert_eq!(edited(&app, "Shooting Mode"), 0);
        app.open_in_menu(&hold);
        assert_eq!(app.group.as_deref(), Some("Recall Custom hold 1"));
        app.view = View::Main;
        app.step_edit(1);
        assert_eq!(app.group.as_deref(), Some("Recall Custom hold 1"));
        let rank = app.menu_at();
        assert!(rank(&hold) < rank(&drive), "by order: the camera numbering puts Recall Custom hold before Shooting Mode's Drive Mode");
        let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, &mut frame));
        app.set_flat_list(false);
        assert_eq!(app.group.as_deref(), Some("Shooting Mode"));
        done(&dir, &user);
    }

    /// A setting whose row is in another tab (`row_tab`: a Custom Key cell the definition keeps in Shooting, on Setup's
    /// key settings' row) is shown there as on the camera: that tab lists it in the row's group, the jumps, F3 and the
    /// edit counts go there, and the camera's order across the tabs puts it there; the flat list keeps its own tab.
    #[test]
    fn a_row_in_another_tab_as_on_the_camera() {
        let (mut app, dir, user) = sample_app("rowtab", Some(crate::test_support::strip_menus));
        let key = app.schema.settings.iter().find(|s| s.area == "global" && !s.expert && s.row_tab.is_some() && s.row_mode.is_none() && s.tab != "Setup" && s.row_tab.as_deref() == Some("Setup")).unwrap().clone();
        let (own, there) = (key.tab.clone(), "Setup".to_string());
        let group = key.row_group.clone().unwrap();
        let listed = |app: &App, tab: &str, g: &str| app.tab_groups(tab).into_iter().filter(|(n, _, _)| n == g).flat_map(|(_, _, r)| r).flatten().any(|s| s.key == key.key);
        // as on the camera
        assert_eq!(app.layout_tab(&key), there);
        assert!(listed(&app, &there, &group) && !app.tab_groups(&own).into_iter().flat_map(|(_, _, r)| r).flatten().any(|s| s.key == key.key));
        assert!(app.settings_in(0, Some(&there)).any(|s| s.key == key.key) && !app.settings_in(0, Some(&own)).any(|s| s.key == key.key));
        assert_eq!((app.entry_of(&key), app.view_of(&key), app.shown_group_of(&key)), (there.clone(), View::Tab(there.clone()), group.clone()));
        assert_eq!(app.where_shown(&key), format!("{there} > {group}"));
        let rows = app.tab_groups(&there).into_iter().find(|(n, _, _)| *n == group).unwrap().2;
        let lines = app.group_lines(&rows);
        let at = lines.iter().position(|l| matches!(l, Line::Row { index, .. } if rows[*index].iter().any(|s| s.key == key.key))).unwrap();
        assert!(matches!(&lines[at], Line::Row { depth: 1, .. }), "under its row's heading: {lines:?}");
        assert!(menu_rows::place_words(&key).unwrap().starts_with(&format!("On the camera: {there} > {group} > ")));
        app.open_in_menu(&key);
        assert_eq!((&app.view, app.group.as_deref(), app.item.as_deref()), (&View::Tab(there.clone()), Some(group.as_str()), Some(key.name.as_str())));
        let cur = app.doc.as_ref().unwrap().value(0, key.slot());
        let v = key.values.iter().map(|(v, _)| *v).find(|v| Some(*v) != cur).unwrap();
        app.apply(vec![Action::Set(0, key.slot(), v)]);
        assert_eq!((app.counts(Some(&there)), app.counts(Some(&own))), (1, 0), "the edit counts where it is shown");
        app.view = View::Main;
        app.step_edit(1);
        assert_eq!((&app.view, app.group.as_deref(), app.item_key.as_deref()), (&View::Tab(there.clone()), Some(group.as_str()), Some(key.key.as_str())));
        let ranked = app.menu_rank();
        let first_setup = app.schema.settings.iter().filter(|s| menu_rows::camera_tab(s) == there).filter_map(|s| ranked.get(&s.key)).min().copied().unwrap();
        let last_setup = app.schema.settings.iter().filter(|s| menu_rows::camera_tab(s) == there).filter_map(|s| ranked.get(&s.key)).max().copied().unwrap();
        assert!((first_setup..=last_setup).contains(&ranked[&key.key]), "ranked among its row's tab");
        // the flat list: its own tab and group
        app.set_flat_list(true);
        assert_eq!((app.layout_tab(&key), app.entry_of(&key), app.shown_group_of(&key)), (own.as_str(), own.clone(), key.group.clone()));
        assert!(app.settings_in(0, Some(&own)).any(|s| s.key == key.key) && !app.settings_in(0, Some(&there)).any(|s| s.key == key.key));
        assert_eq!((app.counts(Some(&there)), app.counts(Some(&own))), (0, 1));
        app.open_in_menu(&key);
        assert_eq!((&app.view, app.group.as_deref()), (&View::Tab(own.clone()), Some(key.group.as_str())));
        app.set_flat_list(false);
        done(&dir, &user);
    }

    /// A jump names the tab, group and setting (My Menu's links, Compare's Open in Edit, the search, F3): in either
    /// layout it lands on that setting's row, of two rows of one name on the one it opens, on a row a folded row of
    /// the camera hid (which it unfolds) and on one under "More settings in this group"; Compare's way back stays.
    #[test]
    fn jumps_land_on_their_row_in_either_layout() {
        let (mut app, dir, user) = sample_app("jumps", Some(crate::test_support::strip_menus));
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let nth = |app: &App, group: &str, name: &str, n: usize| app.schema.settings.iter().filter(|s| s.group == group && s.name == name && s.area == "global").nth(n).unwrap().clone();
        let hi = nth(&app, "Drive Mode", "Hi(E-Shutter)", 0);
        let fixed = nth(&app, "Zoom", "Fixed Speed REC", 1);
        // a setting of Shooting Mode placed nowhere: one made so where the definition places them all
        let loose = |app: &App| app.schema.settings.iter().find(|s| s.group == "Shooting Mode" && s.area == "global" && !s.placed() && !s.expert).cloned();
        if loose(&app).is_none() {
            let i = app.schema.settings.iter().position(|s| s.group == "Shooting Mode" && s.area == "global" && s.placed() && !s.expert && s.under_option.is_none() && s.copy_of.is_none()).unwrap();
            (app.schema.settings[i].row, app.schema.settings[i].row_at) = (Vec::new(), Vec::new());
            app.schema_gen += 1;
        }
        let unplaced = loose(&app).unwrap();
        // the heading over it, by its fold id (`fold_id`: its label and its place)
        assert_eq!(hi.row.first().map(String::as_str), Some("Cont. Shooting Speed"));
        let speeds = App::fold_key("Shooting", "Drive Mode", &menu_rows::fold_id(&hi.row[..1], &hi.row_at[..1]));
        for flat in [false, true] {
            app.set_flat_list(flat);
            for (s, from_compare) in [(&hi, false), (&fixed, true), (&unplaced, false), (&fixed, false)] {
                app.folded.insert(speeds.clone());
                // from Compare, or from the My Menu page (Edit)
                let mode = if from_compare { Mode::Compare } else { Mode::Edit };
                (app.mode, app.view, app.group, app.item, app.item_key) = (mode, View::Main, None, None, None);
                if from_compare { app.open_in_edit_from_compare(s, 0) } else { app.open_in_menu(s) }
                let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, &mut frame));
                let shown = app.shown_group_of(s);
                assert_eq!((&app.view, app.group.as_deref(), app.item.as_deref()), (&View::Tab(s.tab.clone()), Some(shown.as_str()), Some(s.name.as_str())), "{} (flat {flat})", s.name);
                let rows = app.tab_groups(&s.tab).into_iter().find(|(g, _, _)| *g == shown).unwrap().2;
                let i = App::pick_row(&rows, app.item.as_ref(), app.item_key.as_ref()).unwrap();
                assert!(rows[i].iter().any(|o| o.key == s.key), "{} (flat {flat}): another row of that name is chosen", s.name);
                if s.key == hi.key && !flat {
                    assert!(!app.folded.contains(&speeds), "the jump unfolds the heading holding the setting's row");
                }
                assert_eq!(app.cmp_mem.from_compare.is_some(), from_compare, "{}: ← Back to Compare", s.name);
            }
        }
        app.set_flat_list(false);
        done(&dir, &user);
    }

    /// The interface the window's and the page's views build on, with the camera's menus stubbed onto the sample's
    /// definition (`stub_menus`): the menus in the definition's order, the one shown, the entries and groups of a
    /// menu, the record a row shows, a jump that changes menus, the search across menus; a menu picked changes no
    /// byte of the file. Without menus: none, and the bar as before.
    #[test]
    fn the_menus_interface() {
        use crate::test_support::stub_menus;
        let (mut app, dir, user) = sample_app("menus_iface", Some(stub_menus));
        let names: Vec<&str> = app.menus().iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Still", "Movie", "S&Q"]);
        let first = app.opening_menu(0).unwrap();
        assert_eq!(app.menu_shown(), Some(first.clone()));
        let tabs = |app: &App, m: &str| app.edit_entries(0, Some(m), "", false).into_iter().map(|e| (e.key, e.count)).collect::<Vec<_>>();
        assert!(tabs(&app, "Movie").iter().any(|(k, n)| *k == BarKey::Tab("Shooting".into()) && n.is_some_and(|n| n > 0)));
        assert_ne!(tabs(&app, "Movie"), tabs(&app, "Still"));
        let groups = |app: &App, m: &str| app.tab_groups_in(0, Some(m), "Shooting", "", false).into_iter().map(|(g, _, _)| g).collect::<Vec<_>>();
        assert!(groups(&app, "Movie").contains(&"TC/UB".to_string()) && !groups(&app, "Still").contains(&"TC/UB".to_string()));
        // the ISO row: in the menu of the file's mode the setting itself, in the other its copy for that menu, under its name
        let iso = app.schema.settings.iter().find(|s| s.key == "global:0x0334").unwrap().clone();
        let other = app.menus().iter().map(|m| m.name.clone()).find(|m| *m != first && app.copy_for_menu(&iso, m).is_some()).unwrap();
        let shown = app.listed_record(&iso, 0, &other);
        assert_eq!((shown.name.as_str(), shown.key.as_str()), ("ISO", app.copy_for_menu(&iso, &other).unwrap().key.as_str()));
        assert_eq!(app.listed_record(&iso, 0, &first).key, iso.key);
        assert_eq!(app.full_name(&shown), app.copy_for_menu(&iso, &other).unwrap().name);
        // a menu picked changes no byte of the file
        let before = app.doc.as_ref().unwrap().edited.to_bytes();
        app.set_menu("S&Q");
        assert_eq!(app.menu_shown().as_deref(), Some("S&Q"));
        app.set_menu("Movie");
        assert_eq!(app.doc.as_ref().unwrap().edited.to_bytes(), before);
        // a jump to a row only Movie's menu has, from Still's
        app.set_menu("Still");
        let tc = app.schema.settings.iter().find(|s| s.group == "TC/UB" && s.placed() && s.area == "global" && !s.expert).unwrap().clone();
        app.go_to(&tc);
        assert_eq!(app.menu_shown().as_deref(), Some("Movie"));
        assert_eq!((app.view.clone(), app.group.as_deref()), (View::Tab("Shooting".into()), Some("TC/UB")));
        // the search across menus names the menu a hit opens
        let hits = app.search_hits_in(0, Some("Still"), &tc.name, None);
        assert!(hits.iter().any(|(s, m)| s.key == tc.key && m.as_deref() == Some("Movie")), "{hits:?}");
        assert!(app.where_in(&tc, 0, Some("Still")).starts_with("Movie > Shooting > TC/UB"));
        done(&dir, &user);
        // without menus: none, and Edit's bar with All settings last (near Memories)
        let (app, dir, user) = sample_app("menus_none", Some(crate::test_support::strip_menus));
        assert!(app.menus().is_empty() && app.menu_shown().is_none());
        let keys: Vec<BarKey> = app.edit_entries(0, None, "", false).into_iter().map(|e| e.key).collect();
        let tabs: Vec<BarKey> = app.menu_tabs().into_iter().filter(|t| app.side_bar_lists(t)).map(BarKey::Tab).collect();
        assert_eq!(keys, [vec![BarKey::Main, BarKey::MyMenu], tabs].concat());
        done(&dir, &user);
    }

    /// The stub's menus given other names and modes (`stub_menus`): the menus and each setting's `row_menus`.
    fn menus_as(v: &mut serde_json::Value, menus: serde_json::Value, rename: &[(&str, &[&str])]) {
        crate::test_support::stub_menus(v);
        v["camera"]["menus"] = menus;
        for s in v["settings"].as_array_mut().unwrap() {
            let Some(was) = s["row_menus"].as_array().cloned() else { continue };
            let mut now: Vec<&str> = Vec::new();
            for w in was.iter().filter_map(|w| w.as_str()) {
                for n in rename.iter().find(|(from, _)| *from == w).map_or(&[][..], |(_, to)| *to) {
                    if !now.contains(n) { now.push(n); }
                }
            }
            s["row_menus"] = serde_json::json!(now);
        }
    }

    /// Review finding 11: one trimming of the search, so "iso", "iso " and " ISO " give the same search hits, the same
    /// rows and counts of each entry, in Edit and in Compare, with menus and without.
    #[test]
    fn the_search_is_trimmed_once_for_every_answer() {
        for stub in [crate::test_support::strip_menus as fn(&mut serde_json::Value), crate::test_support::stub_menus] {
            let (app, dir, user) = sample_app("menus_trim", Some(stub));
            let menu = app.menu_shown();
            let menu = menu.as_deref();
            let answers = |q: &str| {
                let hits: Vec<String> = app.search_hits_in(0, menu, q, None).into_iter().map(|(s, _)| s.key).collect();
                let counts: Vec<Option<usize>> = app.edit_entries(0, menu, q, false).into_iter().map(|e| e.count).collect();
                let shown: Vec<String> = app.visible_in(0, menu, None, q, false).into_iter().map(|s| s.key).collect();
                let compare: Vec<usize> = app.bar_keys(true, 0, menu, q, false).iter().map(|k| app.compare_rows(menu, k, q).len()).collect();
                (hits, counts, shown, compare)
            };
            let want = answers("iso");
            assert!(!want.0.is_empty());
            for q in ["iso ", " ISO "] {
                assert!(answers(q) == want, "{q:?}");
            }
            done(&dir, &user);
        }
    }

    /// The search's scope ("Search (c)"): `search_hits_in` given a Menu entry lists the hits of that entry alone -
    /// by the entry's own predicate (`in_entry`, the layout's tab as on the camera, never the definition's own),
    /// in the order the every-tab search has them - and given none, every hit as before. `search_groups_in` groups
    /// consecutive hits of one place under its `where_in` words, in the hits' order: the one grouping the window's
    /// search page and the page's draw (the parity itself is `the_pages_search_is_the_windows`).
    #[test]
    fn the_search_scope_restricts_to_one_entry_and_groups_by_place() {
        for stub in [crate::test_support::strip_menus as fn(&mut serde_json::Value), crate::test_support::stub_menus] {
            let (app, dir, user) = sample_app("menus_search_scope", Some(stub));
            let menu = app.menu_shown();
            let menu = menu.as_deref();
            let names = |v: &[(Setting, Option<String>)]| v.iter().map(|(s, _)| s.name.clone()).collect::<Vec<_>>();
            let all = app.search_hits_in(0, menu, "audio", None);
            let all_names = names(&all);
            assert!(all_names.iter().any(|n| n == "Audio Recording") && all_names.iter().any(|n| n == "Audio Signals Volume"), "{all_names:?}");
            // "This tab": the hits of that entry alone, in the every-tab search's order
            for (tab, has, has_not) in [("Shooting", "Audio Recording", "Audio Signals Volume"), ("Setup", "Audio Signals Volume", "Audio Recording")] {
                let scoped = app.search_hits_in(0, menu, "audio", Some(tab));
                let scoped_names = names(&scoped);
                assert!(scoped_names.iter().any(|n| n == has) && !scoped_names.iter().any(|n| n == has_not), "{tab}: {scoped_names:?}");
                assert!(scoped.len() < all.len(), "{tab}: fewer than every tab");
                let want: Vec<String> = all_names.iter().filter(|n| scoped_names.iter().any(|s| s == *n)).cloned().collect();
                assert_eq!(scoped_names, want, "{tab}: the every-tab search's hits, restricted, in its order");
                assert!(scoped.iter().all(|(s, _)| app.layout_tab(s) == tab), "{tab}: every hit is of the entry");
            }
            // the entry is the layout's, as on the camera: a row the definition keeps in another tab restricts by
            // the tab its row sits in (the shipped definition's "Exposure Ctrl Type", kept in Exposure/Color, in Shooting)
            let moved = app.schema.settings.iter().find(|s| s.placed() && !s.expert && s.area == "global" && app.layout_tab(s) != s.tab).cloned();
            let m = moved.expect("the shipped definition moves rows between tabs");
            let layout = app.layout_tab(&m).to_string();
            let q = m.name.to_lowercase();
            assert!(app.search_hits_in(0, menu, &q, Some(&layout)).iter().any(|(s, _)| s.key == m.key), "in the layout's entry");
            if app.menu_tabs().contains(&m.tab) {
                assert!(!app.search_hits_in(0, menu, &q, Some(&m.tab)).iter().any(|(s, _)| s.key == m.key), "not in the definition's own");
            }
            // the grouping: the same hits in the same order, consecutive ones of a place under its words
            let groups = app.search_groups_in(0, menu, "audio", None);
            let flat: Vec<String> = groups.iter().flat_map(|(_, h)| h.iter().map(|(s, _)| s.name.clone())).collect();
            assert_eq!(flat, all_names, "the same hits, in the same order");
            for (at, hits) in &groups {
                for (s, hm) in hits {
                    assert_eq!(app.where_in(s, 0, hm.as_deref().or(menu)), *at, "each hit under its own place's words");
                }
            }
            let places: Vec<&str> = groups.iter().map(|(g, _)| g.as_str()).collect();
            assert!(places.windows(2).all(|w| w[0] != w[1]), "consecutive hits of one place are one group: {places:?}");
            assert!(groups.iter().any(|(_, h)| h.len() > 1), "a place of several hits is one group of them");
            assert!(groups.len() > 1, "several places, several groups");
            // the scope the grouping follows: only the scoped entry's places
            let scoped_groups = app.search_groups_in(0, menu, "audio", Some("Setup"));
            assert!(!scoped_groups.is_empty());
            assert!(scoped_groups.iter().flat_map(|(_, h)| h.iter()).all(|(s, _)| app.layout_tab(s) == "Setup"));
            done(&dir, &user);
        }
    }

    /// Two menus, Still and Movie, and no menu for S&Q and Time-lapse.
    fn no_sq_menu(v: &mut serde_json::Value) {
        menus_as(v, serde_json::json!([{ "name": "Still", "modes": ["Stills"] }, { "name": "Movie", "modes": ["Movie"] }]),
            &[("Still", &["Still"]), ("Movie", &["Movie"]), ("S&Q", &["Movie"])]);
    }

    /// Review finding 10: a file saved in a mode no menu names (S&Q, with menus for Still and Movie only) and one whose
    /// live mode holds a value the definition does not name behave alike and lose no row: the first menu opens, and in
    /// every menu each row shows the setting itself (no copy bound), which holds the live value; its copies are rows
    /// of none.
    #[test]
    fn a_mode_no_menu_names_shows_the_setting_itself_in_every_menu() {
        for (stub, value, tag) in [(no_sq_menu as fn(&mut serde_json::Value), 2, "menus_no_sq"), (crate::test_support::stub_menus, 9, "menus_odd_mode")] {
            let (mut app, dir, user) = sample_app(tag, Some(stub));
            let lm = app.schema.camera.live_mode.clone().unwrap();
            let rec = setting(&app, &lm.key);
            let mut c = crate::camera::job::test_parse(crate::test_support::SAMPLE_BYTES).unwrap();
            c.sections[0].get_mut(rec.id).unwrap().put(rec.index, value).unwrap();
            let f = dir.join("CAMSET03.DAT");
            std::fs::write(&f, c.to_bytes()).unwrap();
            app.open(f);
            let first = app.menus()[0].name.clone();
            assert_eq!(app.opening_menu(0), Some(first), "{tag}: the first menu");
            let iso = setting(&app, "global:0x0334");
            for m in app.menus().iter().map(|m| m.name.clone()).collect::<Vec<_>>() {
                assert_eq!(app.listed_record(&iso, 0, &m).key, iso.key, "{tag}: {m}: the setting itself");
                let rows = app.settings_in_menu(0, &m, None);
                assert!(rows.iter().any(|s| s.key == iso.key) && !rows.iter().any(|s| iso.copies.contains(&s.key)), "{tag}: {m}: its row, no copy a row");
            }
            done(&dir, &user);
        }
    }

    /// Two menus: "Still", and "Motion" for Movie, S&Q and Time-lapse.
    fn two_menus(v: &mut serde_json::Value) {
        menus_as(v, serde_json::json!([{ "name": "Still", "modes": ["Stills"] }, { "name": "Motion", "modes": ["Movie", "S&Q", "Time-lapse"] }]),
            &[("Still", &["Still"]), ("Movie", &["Motion"]), ("S&Q", &["Motion"])]);
    }

    /// Four menus named otherwise, one per shooting mode.
    fn four_menus(v: &mut serde_json::Value) {
        menus_as(v, serde_json::json!([{ "name": "One", "modes": ["Stills"] }, { "name": "Two", "modes": ["Movie"] }, { "name": "Three", "modes": ["S&Q"] }, { "name": "Four", "modes": ["Time-lapse"] }]),
            &[("Still", &["One"]), ("Movie", &["Two"]), ("S&Q", &["Three", "Four"])]);
    }

    /// Two menus, the first for Stills and Movie, so that both of ISO's copies are for it.
    fn shared_menus(v: &mut serde_json::Value) {
        menus_as(v, serde_json::json!([{ "name": "A", "modes": ["Stills", "Movie"] }, { "name": "B", "modes": ["S&Q", "Time-lapse"] }]),
            &[("Still", &["A"]), ("Movie", &["A"]), ("S&Q", &["B"])]);
    }

    /// One menu: no choice of menu.
    fn one_menu(v: &mut serde_json::Value) {
        menus_as(v, serde_json::json!([{ "name": "Still", "modes": ["Stills", "Movie", "S&Q", "Time-lapse"] }]), &[("Still", &["Still"]), ("Movie", &["Still"]), ("S&Q", &["Still"])]);
    }

    /// One frame of the window.
    fn frame(app: &mut App) {
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(app, ctx, &mut frame));
    }

    fn setting(app: &App, key: &str) -> Setting {
        app.schema.settings.iter().find(|s| s.key == key).unwrap().clone()
    }

    /// A menu shows its own rows (design point 3): no "In Movie mode" heading in any menu, a row of Movie mode's menu in
    /// Movie's and S&Q's alone, each menu's own SteadyShot titled as the camera draws its row with its full name for the
    /// detail; the entry for what the menus do not hold the same in every menu, a group's unplaced settings under "More
    /// settings in this group" where the menu shows the group. Expert mode: every record a row under its own name.
    #[test]
    fn a_menu_shows_its_own_rows_as_the_camera_draws_them() {
        let (mut app, dir, user) = sample_app("menus_rows", Some(crate::test_support::stub_menus));
        for m in ["Still", "Movie", "S&Q"] {
            for tab in app.menu_tabs() {
                for (g, family, rows) in app.tab_groups_in(0, Some(m), &tab, "", false) {
                    assert!(family || !app.group_lines(&rows).iter().any(|l| matches!(l, Line::Mode(_))), "{m} > {tab} > {g}");
                }
            }
        }
        let row = |app: &App, m: &str, key: &str| app.settings_in_menu(0, m, None).into_iter().find(|s| s.key == key);
        assert!(row(&app, "Movie", "global:0x02e9").is_some() && row(&app, "S&Q", "global:0x02e9").is_some() && row(&app, "Still", "global:0x02e9").is_none());
        let movie = row(&app, "Movie", "global:0x02f9").unwrap();
        assert_eq!((movie.name.as_str(), app.full_name(&movie).as_str()), ("SteadyShot", "SteadyShot (Movie)"));
        assert_eq!(row(&app, "Still", "global:0x02f7").unwrap().name, "SteadyShot");
        assert!(row(&app, "Still", "global:0x02f9").is_none() && row(&app, "Movie", "global:0x02f7").is_none());
        // the entry for what the menus do not hold: the same in every menu, as before menus
        let off = app.schema.camera.text.off_menu_name().to_string();
        let keys = |app: &App, m: Option<&str>| app.visible_in(0, m, Some(&off), "", false).into_iter().map(|s| s.key).collect::<Vec<_>>();
        assert!(keys(&app, Some("Still")).is_empty(), "off-menu internal records stay hidden outside Expert mode");
        // a group's settings placed nowhere, under "More settings in this group" in a menu that shows the group: one made
        // so here (a setting of a group of several placed ones), whatever the definition places
        let rows = app.settings_in_menu(0, "Still", Some("Shooting"));
        let loose = rows.iter().find(|s| s.placed() && s.under_option.is_none() && !s.on_page() && rows.iter().filter(|o| o.group == s.group && o.placed()).count() > 2).cloned().unwrap();
        for x in app.schema.settings.iter_mut().filter(|x| x.key == loose.key) {
            (x.row, x.row_at, x.row_menus) = (Vec::new(), Vec::new(), Vec::new());
        }
        app.schema_gen += 1;
        let more = app.tab_groups_in(0, Some("Still"), "Shooting", "", false).into_iter().find(|(_, f, rows)| !f && rows.iter().flatten().any(|s| s.key == loose.key));
        assert!(more.is_some_and(|(_, _, rows)| app.group_lines(&rows).contains(&Line::More)), "{} under More settings in this group", loose.name);
        // Expert mode: every record a row of its own, under its own name, and off-menu records present in every menu
        app.prefs.expert = true;
        assert!(!keys(&app, Some("Still")).is_empty());
        assert!(["Movie", "S&Q"].iter().all(|m| keys(&app, Some(m)) == keys(&app, Some("Still"))));
        assert_eq!(keys(&app, Some("Still")), keys(&app, None).into_iter().filter(|k| keys(&app, Some("Still")).contains(k)).collect::<Vec<_>>());
        let names: Vec<String> = app.settings_in_menu(0, "Movie", None).into_iter().filter(|s| s.row == ["ISO"] && s.under_option.is_none()).map(|s| s.name).collect();
        assert!(["ISO", "ISO (stills)", "ISO (movie)"].iter().all(|n| names.contains(&n.to_string())), "{names:?}");
        assert_eq!(row(&app, "Movie", "global:0x02f9").unwrap().name, "SteadyShot (Movie)");
        done(&dir, &user);
    }

    /// A setting a menu places otherwise (`row_places`): under that place's rows in that menu, as its own place says in
    /// the other; a jump from that menu lands on it there.
    #[test]
    fn a_place_of_its_own_in_one_menu() {
        let (mut app, dir, user) = sample_app("menus_place", Some(crate::test_support::stub_menus_and_a_place));
        let audio = setting(&app, "global:0x02e9");
        let lines = |app: &App, m: &str| {
            let groups = app.tab_groups_in(0, Some(m), "Shooting", "", false);
            let (_, _, rows) = groups.into_iter().find(|(_, _, rows)| rows.iter().flatten().any(|s| s.key == audio.key)).unwrap();
            app.group_lines(&rows).into_iter().map(|l| match l {
                Line::Heading { label, depth, .. } => format!("{label}/{depth}"),
                Line::Row { index, depth } => format!("{}#{depth}", rows[index][0].key),
                _ => String::new(),
            }).collect::<Vec<_>>()
        };
        let sq = lines(&app, "S&Q");
        let at = sq.iter().position(|l| l == "Audio Settings/0").expect("its place's row, a heading in S&Q's menu");
        assert_eq!(sq[at + 1], format!("{}#1", audio.key));
        assert!(lines(&app, "Movie").contains(&format!("{}#0", audio.key)), "its own place in Movie's");
        app.set_menu("S&Q");
        app.go_to(&audio);
        assert_eq!((app.menu_shown().as_deref(), app.item_key.as_deref()), (Some("S&Q"), Some(audio.key.as_str())));
        done(&dir, &user);
    }

    /// Review finding 8: what an edit writes together never depends on `row_menus` or `row_places`. A setting kept in
    /// two records of one name on one row (`twin_of`) whose records the menus name otherwise (one Still's, one Movie's)
    /// writes both, as without menus; and every setting the sample keeps in more than one record (twins, copies) writes
    /// the same records with the stub's menus as without. Inside one menu, rows laid out for two menus are two rows.
    #[test]
    fn what_an_edit_writes_together_does_not_depend_on_the_menus() {
        use crate::test_support::{strip_menus, stub_menus};
        let (mut plain, d1, u1) = sample_app("menus_twins_plain", Some(strip_menus));
        let (mut menus, d2, u2) = sample_app("menus_twins_menus", Some(stub_menus));
        let other = |app: &App, s: &Setting| app.offered_values(s, 0).into_iter().map(|(v, _)| v).find(|v| app.doc.as_ref().unwrap().value(0, s.slot()) != Some(*v));
        let written = |app: &mut App, s: &Setting, v: i64| -> Vec<(usize, u16)> {
            app.apply(vec![Action::Set(0, s.slot(), v)]);
            let out = app.doc.as_ref().unwrap().changes();
            app.undo();
            out
        };
        let editable = |app: &App, s: &Setting| s.area == "global" && s.scalar && !app.locked(s, 0) && app.shape_ok_in(s, 0);
        // two records of one setting that an edit of the first writes both of, without menus
        let pairs: Vec<(Setting, Setting, i64)> = plain.schema.settings.iter().filter(|s| editable(&plain, s))
            .filter_map(|s| Some((s.clone(), plain.schema.settings.iter().find(|o| s.twin_of(o) && o.id != s.id)?.clone(), other(&plain, s)?))).collect();
        let (a, b, v) = pairs.into_iter().find(|(a, b, v)| written(&mut plain, a, *v).contains(&(0, b.id))).expect("two records of one setting written together");
        for s in menus.schema.settings.iter_mut() {
            if s.key == a.key { s.row_menus = vec!["Still".into()]; }
            if s.key == b.key { s.row_menus = vec!["Movie".into()]; }
        }
        menus.schema_gen += 1;
        let both = written(&mut plain, &a, v);
        assert_eq!(written(&mut menus, &a, v), both, "{}: the same records with the menus naming them otherwise", a.name);
        // inside one menu, rows laid out for two menus are two rows; the definition's own records one row
        assert!(a.same_row(&b) && !a.place_in("Still").same_row(&b.place_in("Movie")) && a.place_in("Still").same_row(&b.place_in("Still")));
        // every setting kept in more than one record
        let several: Vec<Setting> = plain.schema.settings.iter().filter(|s| editable(&plain, s) && (s.copy_of.is_some() || !s.copies.is_empty() || plain.schema.settings.iter().any(|o| s.twin_of(o)))).cloned().collect();
        assert!(several.len() > 20, "{}", several.len());
        for s in several {
            let Some(v) = other(&plain, &s) else { continue };
            assert_eq!(written(&mut menus, &s, v), written(&mut plain, &s, v), "{}", s.name);
        }
        done(&d1, &u1);
        done(&d2, &u2);
    }

    /// Page file B9: one search path for the window and the page: the same hits in the same order, each titled as the
    /// window titles it (the definition's name), the consecutive hits of a place under one heading of the same Where
    /// words with the same separator (the window's group heading is the page's group name), for three searches
    /// without menus and in each of the stub's menus. The window's side is what its search page draws.
    #[test]
    fn the_pages_search_is_the_windows() {
        for stub in [crate::test_support::strip_menus as fn(&mut serde_json::Value), crate::test_support::stub_menus] {
            let (mut app, dir, user) = sample_app("menus_search_one", Some(stub));
            let menus: Vec<Option<String>> = if app.menus().is_empty() { vec![None] } else { app.menus().iter().map(|m| Some(m.name.clone())).collect() };
            let mut w = Win::new();
            for menu in &menus {
                if let Some(m) = menu { app.set_menu(m); }
                for q in ["iso", "white balance", "focus area"] {
                    (app.search, app.view) = (q.to_string(), View::Search);
                    let drawn = w.drawn(&mut app);
                    let n: usize = drawn.iter().find_map(|t| t.strip_suffix(" setting(s). Click one to open it in its menu.").and_then(|n| n.parse().ok())).expect("the window's count");
                    let mut body = serde_json::json!({ "target": 0, "q": q });
                    if let Some(m) = menu { body["menu"] = serde_json::json!(m); }
                    let a = crate::web::tests::answer(&mut app, "tab", body);
                    let j: serde_json::Value = serde_json::from_slice(&a.body).unwrap();
                    // a group's name once, then its hits' names: as the window draws the heading once above its rows
                    let page: Vec<String> = j["groups"].as_array().unwrap().iter()
                        .flat_map(|g| std::iter::once(g["name"].as_str().unwrap().to_string())
                            .chain(g["rows"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap().to_string())))
                        .collect();
                    let rows: usize = j["groups"].as_array().unwrap().iter().map(|g| g["rows"].as_array().unwrap().len()).sum();
                    assert_eq!(rows, n, "{menu:?} {q}: as many hits as the window's");
                    let mut at = drawn.iter();
                    for want in &page {
                        assert!(at.any(|t| t == want), "{menu:?} {q}: {want} where the window draws it, in its order");
                    }
                }
            }
            done(&dir, &user);
        }
    }

    /// Integration review finding 4: in a camera menu the page's compare CSV, its column picker and its Editing row are
    /// the window's for that menu: the CSV the window exports for the menu and entry (`csv_text_in`), the picker the
    /// window's (`picker_sets` with the columns shown), and, editing a Movie memory with Still's menu picked, the
    /// Editing row the window draws (`editing_sets`), which keeps that memory.
    #[test]
    fn the_pages_csv_picker_and_editing_row_follow_its_menu() {
        let (mut app, dir, user) = sample_app("menus_page_parity", Some(crate::test_support::stub_menus));
        let movie_set = app.menu_sets(Some("Movie")).into_iter().find(|&s| s != 0).unwrap();
        let still_set = app.menu_sets(Some("Still")).into_iter().find(|&s| s != 0).unwrap();
        let cols = [Col::a(0), Col::a(still_set)];
        for menu in ["Still", "Movie"] {
            let body = serde_json::json!({ "compare": true, "cols": [["a", 0], ["a", still_set]], "diff_filter": "all", "menu": menu, "entry": "tab:Shooting" });
            let r = crate::web::tests::answer(&mut app, "csv", body);
            let want = app.csv_text_in(Some(menu), Some((&cols, false, app.show_raw)), 0, "", &BarKey::Tab("Shooting".into()), false).0;
            assert_eq!(String::from_utf8(r.body).unwrap(), want, "{menu}: the CSV the window exports");
            let a = crate::web::tests::answer(&mut app, "compare", serde_json::json!({ "cols": [["a", 0], ["a", still_set]], "menu": menu, "diff_filter": "all" }));
            let j: serde_json::Value = serde_json::from_slice(&a.body).unwrap();
            let page: Vec<u64> = j["sections"].as_array().unwrap().iter().map(|s| s[0].as_u64().unwrap()).collect();
            assert_eq!(page, app.picker_sets(Some(menu), &cols).into_iter().map(|s| s as u64).collect::<Vec<_>>(), "{menu}: the window's column picker");
        }
        assert_ne!(app.picker_sets(Some("Still"), &cols), app.picker_sets(Some("Movie"), &cols), "the case: the menus' pickers differ");
        // the Editing row: a Movie memory edited, Still's menu picked
        app.target = movie_set;
        app.set_menu("Still");
        let window = app.editing_sets();
        assert!(window.contains(&movie_set));
        let s = crate::web::tests::answer(&mut app, "state", serde_json::json!({ "target": movie_set, "menu": "Still" }));
        let s: serde_json::Value = serde_json::from_slice(&s.body).unwrap();
        let page: Vec<usize> = s["targets"].as_array().unwrap().iter().map(|t| t[0].as_u64().unwrap() as usize).collect();
        assert_eq!(page, window, "the Editing row the window draws");
        done(&dir, &user);
    }

    /// Integration review finding 5: Up/Down in the Menu column move from the first entry where the page shown is not
    /// one of the bar's (Only edited with no edit there): Down opens the bar's first entry.
    #[test]
    fn the_menus_keys_start_from_the_first_entry_where_the_page_is_not_listed() {
        for stub in [crate::test_support::strip_menus as fn(&mut serde_json::Value), crate::test_support::stub_menus] {
            let (mut app, dir, user) = sample_app("menus_keys_unlisted", Some(stub));
            let iso = setting(&app, "global:0x0334");
            let v = app.offered_values(&iso, 0).into_iter().map(|(v, _)| v).find(|v| app.doc.as_ref().unwrap().value(0, iso.slot()) != Some(*v)).unwrap();
            app.apply(vec![Action::Set(0, iso.slot(), v)]);
            app.only_changed = true;
            let keys = app.bar_keys(false, 0, app.menu_shown().as_deref(), "", true);
            let unlisted = app.menu_tabs().into_iter().find(|t| !keys.contains(&BarKey::Tab(t.clone()))).expect("a tab with no edit");
            (app.view, app.focus) = (View::Tab(unlisted), Focus::Tabs);
            let down = egui::RawInput { events: vec![egui::Event::Key { key: egui::Key::ArrowDown, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }], ..Default::default() };
            let _ = egui::Context::default().run(down, |ctx| app.bar_nav(ctx));
            let want = match &keys[0] { BarKey::All => View::All, BarKey::Main => View::Main, BarKey::MyMenu => View::MyMenu, BarKey::Tab(t) => View::Tab(t.clone()) };
            assert_eq!(app.view, want);
            done(&dir, &user);
        }
    }

    /// Second integration review, item 5: in Expert mode a search hit for a place of My Menu says where a click on it
    /// opens (My Menu's page, `entry_here`), with menus and without, as the jump lands.
    #[test]
    fn a_places_search_hit_says_my_menus_page() {
        use crate::test_support::{strip_menus, stub_menus};
        for stub in [strip_menus as fn(&mut serde_json::Value), stub_menus] {
            let (mut app, dir, user) = sample_app("menus_place_where", Some(stub));
            app.prefs.expert = true;
            let place = app.schema.settings.iter().find(|s| app.is_mymenu_place(s)).cloned().unwrap();
            let said = app.where_shown(&place);
            let my = app.schema.camera.text.my_menu_name().to_string();
            let menu = app.menu_shown().map(|m| format!("{m} > ")).unwrap_or_default();
            assert!(said.starts_with(&format!("{menu}{my} > ")), "{said}");
            app.go_to(&place);
            assert_eq!(app.view, View::MyMenu, "the click opens My Menu's page");
            done(&dir, &user);
        }
    }

    /// Integration review finding 3: the rows as before menus (Compare's rows without a menu, the Memories page,
    /// recall, the page's copy lookup) come in one order, whatever menu the window shows and whatever was asked before.
    #[test]
    fn the_rows_as_before_menus_keep_one_order() {
        let keys = |app: &App| app.matrix_rows_for("", None).iter().map(|r| r.2[0].key.clone()).collect::<Vec<_>>();
        let (mut app, dir, user) = sample_app("menus_rows_order", Some(crate::test_support::stub_menus));
        app.set_menu("Still");
        let first = keys(&app);
        app.set_menu("Movie");
        assert_eq!(keys(&app), first, "asked again with Movie's menu shown");
        app.caches.rows_cache.borrow_mut().clear();
        assert_eq!(keys(&app), first, "worked out afresh with Movie's menu shown");
        assert_eq!(app.matrix_rows_for("", None).iter().map(|r| r.2[0].key.clone()).collect::<Vec<_>>(), first);
        done(&dir, &user);
    }

    /// Review finding 6: a row alone on its place keeps its full name where another row under the same heading would
    /// be titled alike (the a1 II's Recording Media and Recording Media (Movie), each alone on its place under Rec.
    /// Media Settings, both in Movie's menu); and a label the definition tells apart from another of the same words by
    /// `#n` (docs/DATA_CONTRACTS.md) is drawn without it, in a row's title and in a heading, and told apart with it.
    #[test]
    fn rows_titled_alike_under_one_heading_keep_their_names() {
        let (mut app, dir, user) = sample_app("menus_titles_clash", Some(crate::test_support::stub_menus));
        let (media, movie, adjust) = (setting(&app, "global:0x0298"), setting(&app, "global:0x029a"), setting(&app, "global:0x02fb"));
        let title = |app: &App, s: &Setting, menu: &str| app.listed_record(s, 0, menu).name;
        assert_eq!((title(&app, &media, "Movie"), title(&app, &movie, "Movie")), ("Recording Media (Still)".to_string(), movie.name.clone()), "in Movie's menu, each its full name");
        assert_eq!(title(&app, &adjust, "Still"), "SteadyShot Adjust.", "a row alone, as the camera draws it");
        // in no menu two rows under one heading titled alike where one is retitled
        for m in ["Still", "Movie", "S&Q"] {
            let rows: Vec<Setting> = app.settings_in_menu(0, m, None).into_iter().filter(|s| s.placed() && s.under_option.is_none()).collect();
            for s in rows.iter().filter(|s| s.name != app.full_name(s)) {
                let head = |x: &Setting| (x.tab.clone(), x.group.clone(), x.row[..x.row.len() - 1].to_vec(), x.row_at[..x.row.len() - 1].to_vec());
                assert!(!rows.iter().any(|x| x.key != s.key && x.name == s.name && head(x) == head(s)), "{m}: {} twice under one heading", s.name);
            }
        }
        // labels told apart by `#n`
        for s in app.schema.settings.iter_mut() {
            match s.key.as_str() {
                "global:0x0298" => s.row = vec!["Rec. Media Settings#1".into(), "Recording Media".into()],
                "global:0x029a" => s.row = vec!["Rec. Media Settings#1".into(), "Recording Media#1".into()],
                "global:0x02fb" => s.row = vec!["SteadyShot Adjust.#1".into()],
                _ => {}
            }
        }
        app.schema_gen += 1;
        assert_eq!((title(&app, &media, "Movie"), title(&app, &movie, "Movie")), ("Recording Media (Still)".to_string(), movie.name.clone()), "drawn alike: each its full name");
        assert_eq!(title(&app, &media, "Still"), "Recording Media (Still)", "alone under its heading in Still's menu");
        assert_eq!(title(&app, &adjust, "Still"), "SteadyShot Adjust.", "drawn without its #1");
        let groups = app.tab_groups_in(0, Some("Still"), &media.tab, "", false);
        let (_, _, rows) = groups.iter().find(|(g, _, _)| *g == media.group).unwrap();
        let lines = menu_rows::lay_out(rows, &[], true);
        assert!(lines.iter().any(|l| matches!(l, Line::Heading { label, path, .. } if label == "Rec. Media Settings" && path == &["Rec. Media Settings#1".to_string()])), "{lines:?}");
        assert_eq!(menu_rows::place_words(&media).map(|_| ()), Some(()));
        let placed = app.schema.settings.iter().find(|s| s.key == movie.key).cloned().unwrap();
        assert_eq!(menu_rows::place_words(&placed).as_deref(), Some("On the camera: Rec. Media Settings > Recording Media (Movie)"));
        done(&dir, &user);
    }

    /// Where the selection is, in the words of a search hit's "Where": the menu, the entry and the group.
    fn where_now(app: &App) -> String {
        let View::Tab(tab) = &app.view else { panic!("{:?}", app.view) };
        format!("{} > {tab} > {}", app.menu_shown().unwrap(), app.group.clone().unwrap())
    }

    /// Review finding 5: a jump to a record opens the menu whose row shows that record (the one shown first, then the
    /// file's mode's, then the first); where no row shows it (the copy for the file's own mode), the menu of that copy's
    /// mode, on the row that shows its setting itself; a jump to the setting itself, the menu of the file's mode. A
    /// search hit's "Where" names the place a click on it opens. A setting the camera keeps once stays in the menu shown.
    #[test]
    fn a_jump_to_a_record_opens_the_menu_whose_row_shows_it() {
        let (mut app, dir, user) = sample_app("menus_jump_record", Some(crate::test_support::stub_menus));
        let (iso, stills, movie) = (setting(&app, "global:0x0334"), setting(&app, "global:0x0df2"), setting(&app, "global:0x0df4"));
        // a setting the camera keeps once, a row of every menu, its search hit itself
        let steady = app.schema.settings.iter().find(|s| s.copies.is_empty() && s.copy_of.is_none() && s.area == "global" && menu_rows::is_own(s) && !App::expert_only(s)
            && app.menus_of(s).len() == 3 && app.search_hits_in(0, None, &s.name, None).iter().any(|(h, _)| h.key == s.key)).cloned().unwrap();
        assert_eq!(app.opening_menu(0).as_deref(), Some("Still"), "a file saved in Stills");
        for (from, s, menu, row) in [
            ("Movie", &stills, "Still", &iso), ("S&Q", &stills, "Still", &iso),
            ("Movie", &iso, "Still", &iso), ("S&Q", &iso, "Still", &iso),
            ("Still", &movie, "Movie", &movie), ("S&Q", &movie, "S&Q", &movie),
            ("Movie", &steady, "Movie", &steady), ("S&Q", &steady, "S&Q", &steady),
        ] {
            app.set_menu(from);
            let said = app.where_shown(s);
            app.go_to(s);
            assert_eq!((app.menu_shown().as_deref(), app.item_key.as_deref()), (Some(menu), Some(row.key.as_str())), "{} from {from}", s.name);
            assert_eq!(said, where_now(&app), "{} from {from}: the hit's Where", s.name);
            // the search hit, with its Where, opens the same place
            let (hit, at) = app.search_hits_in(0, Some(from), &s.name, None).into_iter().find(|(h, _)| h.key == s.key).unwrap();
            assert_eq!((at.as_deref(), app.where_in(&hit, 0, Some(from))), (Some(menu), said.clone()), "{} from {from}", s.name);
        }
        done(&dir, &user);
    }

    /// Review finding 4: Compare's Open in Edit stays in the menu Compare showed where that menu lists the setting's
    /// row, on its row there, whatever record Compare's row showed: a file saved in Movie, Compare in Movie's menu on
    /// the ISO row (the movie copy, as Compare shows each menu's mode), opens Edit in Movie's menu on its ISO row.
    #[test]
    fn open_in_edit_stays_in_the_menu_compare_showed() {
        let (mut app, dir, user) = sample_app("menus_open_in_edit", Some(crate::test_support::stub_menus));
        let lm = app.schema.camera.live_mode.clone().unwrap();
        let rec = setting(&app, &lm.key);
        let mut c = crate::camera::job::test_parse(crate::test_support::SAMPLE_BYTES).unwrap();
        c.sections[0].get_mut(rec.id).unwrap().put(rec.index, 1).unwrap();
        let f = dir.join("CAMSET05.DAT");
        std::fs::write(&f, c.to_bytes()).unwrap();
        app.open(f);
        assert_eq!(app.opening_menu(0).as_deref(), Some("Movie"), "a file saved in Movie");
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::a(1)], false);
        app.set_menu("Movie");
        let iso = setting(&app, "global:0x0334");
        let bound = app.row_record(&iso, "Movie", &Bind::Menu).key.clone();
        assert_eq!(bound, "global:0x0df4", "Compare's row shows Movie's copy");
        let row = app.compare_rows(Some("Movie"), &BarKey::All, "").iter().find(|r| r.2[0].key == bound).cloned().unwrap();
        // the page's link on that row says the same place
        let a = crate::web::tests::answer(&mut app, "compare", serde_json::json!({ "cols": [["a", 0], ["a", 1]], "menu": "Movie", "diff_filter": "all" }));
        let j: serde_json::Value = serde_json::from_slice(&a.body).unwrap();
        let link = j["rows"].as_array().unwrap().iter().find(|r| r["key"] == bound.as_str()).cloned().unwrap();
        app.open_in_edit_from_compare(&row.2[0], 0);
        app.follow_selection();
        assert!(app.mode == Mode::Edit);
        assert_eq!(app.menu_shown().as_deref(), Some("Movie"));
        assert_eq!(app.item_key, Some(app.listed_record(&iso, 0, "Movie").key), "its row in Movie's menu");
        let View::Tab(tab) = app.view.clone() else { panic!() };
        assert_eq!((link["open_menu"].as_str(), link["open_key"].as_str(), link["open_tab"].as_str(), link["open_group"].as_str()), (Some("Movie"), app.item_key.as_deref(), Some(tab.as_str()), app.group.as_deref()), "the page: {link}");
        done(&dir, &user);
    }

    /// Review finding 3: in a camera menu, outside Expert mode, a row's note says in the menu's terms which other
    /// camera menus' value an edit of it changes (exactly those `apply` then changes), why, and how to change this
    /// menu's alone (the switch the definition names in `keeps_apart`, where it names one, and Expert mode); it names
    /// no record the menus do not show, and the page sends the window's words.
    #[test]
    fn a_rows_note_in_a_menu_says_which_other_menus_change_with_it() {
        let (mut app, dir, user) = sample_app("menus_copies_note", Some(crate::test_support::stub_menus));
        let menus = ["Still", "Movie", "S&Q"];
        for (key, switch) in [("global:0x0334", None), ("global:0x0367", Some(("global:0x0187", "Ticked")))] {
            let main = setting(&app, key);
            for menu in menus {
                let row = app.listed_record(&main, 0, menu);
                let (note, _) = app.copy_note(&row, 0).unwrap_or_else(|| panic!("{} in {menu}", main.name));
                // what an edit changes: the other menus whose row shows another value after it
                let shown = |app: &App| menus.map(|m| app.doc.as_ref().unwrap().value(0, app.listed_record(&main, 0, m).slot()));
                let keep = app.doc.as_ref().map(|d| d.edited.clone());
                let before = shown(&app);
                let v = app.offered_values(&row, 0).into_iter().map(|(v, _)| v).find(|v| Some(*v) != before[0]).unwrap();
                app.apply(vec![Action::Set(0, row.slot(), v)]);
                let after = shown(&app);
                if let (Some(d), Some(edited)) = (app.doc.as_mut(), keep) {
                    d.edited = edited;
                }
                let changed: Vec<String> = menus.iter().zip(before.iter().zip(&after)).filter(|(m, (b, a))| **m != menu && b != a).map(|(m, _)| m.to_string()).collect();
                assert_eq!(changed.len(), 2, "{} in {menu}: the sample holds each menu's record at one value", main.name);
                assert!(note.starts_with(&format!("Changing this changes it in the {} menus too", and_list(&changed))), "{} in {menu}: {note}", main.name);
                assert!(note.contains("held the same value when this file was opened or read") && note.contains("shares between shooting modes"), "{note}");
                assert!(note.contains(&format!("To change it in the {menu} menu alone")) && note.contains("Expert mode"), "{note}");
                if let Some((sw, label)) = switch {
                    assert!(note.contains(&format!("{} set to {label}", setting(&app, sw).name)), "the switch: {note}");
                }
                for c in &main.copies {
                    assert!(!note.contains(&setting(&app, c).name), "no record the menus do not show: {note}");
                }
                // the page: the same words for the same row
                let linked = app.web_linked_in(0, Some(menu), &main.key).unwrap();
                assert_eq!(app.web_row_in(0, Some(menu), &linked)["copy_note"].as_str(), Some(note.as_str()), "{} in {menu}", main.name);
            }
        }
        done(&dir, &user);
    }

    /// The window run frame by frame as a screen reader is told it, and clicked as one clicks.
    struct Win {
        ctx: egui::Context,
        frame: eframe::Frame,
    }

    impl Win {
        fn new() -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            Win { ctx, frame: eframe::Frame::_new_kittest() }
        }

        /// One frame with `events`: each control and label a screen reader is told of (node, role, words).
        fn run(&mut self, app: &mut App, events: Vec<egui::Event>) -> Vec<(egui::accesskit::NodeId, egui::accesskit::Role, String)> {
            let frame = &mut self.frame;
            let out = self.ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| eframe::App::update(app, ctx, frame));
            out.platform_output.accesskit_update.map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string()))).collect()).unwrap_or_default()
        }

        /// The window settled (two frames), then a click on the one control of `role` whose words are `name`, then
        /// settled again.
        fn click(&mut self, app: &mut App, role: egui::accesskit::Role, name: &str) {
            self.click_where(app, &[role], |l| l == name, name);
        }

        /// `click` on the one control of one of `roles` whose words `fits` (`what` names it in a failure).
        fn click_where(&mut self, app: &mut App, roles: &[egui::accesskit::Role], fits: impl Fn(&str) -> bool, what: &str) {
            let _ = self.run(app, vec![]);
            let said = self.run(app, vec![]);
            let hit: Vec<egui::accesskit::NodeId> = said.iter().filter(|(_, r, l)| roles.contains(r) && fits(l)).map(|(id, ..)| *id).collect();
            assert_eq!(hit.len(), 1, "{what}: {said:?}");
            let click = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Click, target: hit[0], data: None };
            let _ = self.run(app, vec![egui::Event::AccessKitActionRequest(click)]);
            // a header opening takes a few frames to show what it holds
            for _ in 0..6 {
                let _ = self.run(app, vec![]);
            }
        }

        /// The texts the window draws, settled (two frames), in the order it draws them.
        fn drawn(&mut self, app: &mut App) -> Vec<String> {
            let _ = self.run(app, vec![]);
            let frame = &mut self.frame;
            let out = self.ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(app, ctx, frame));
            crate::test_support::texts(&out.shapes)
        }

        /// A key pressed with `modifiers`, then the window settled.
        fn key_with(&mut self, app: &mut App, key: egui::Key, modifiers: egui::Modifiers) {
            let _ = self.run(app, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
            let _ = self.run(app, vec![]);
            let _ = self.run(app, vec![]);
        }

        /// An arrow key pressed, then the window settled.
        fn key(&mut self, app: &mut App, key: egui::Key) {
            let _ = self.run(app, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
            let _ = self.run(app, vec![]);
            let _ = self.run(app, vec![]);
        }
    }

    /// Item 4: Collapse all and Expand all by Cmd/Ctrl+Shift+↑ / ↓, in Edit (the camera's rows that hold others in the
    /// group shown: Shooting > Drive Mode) and in Compare (its tabs and groups), leave what the buttons leave; the row
    /// chosen under a heading gives way to a row still shown; a text field with the keyboard keeps the keys.
    #[test]
    fn collapse_and_expand_all_by_the_keys_and_the_buttons() {
        use egui::accesskit::Role;
        let (mut app, dir, user) = sample_app("fold_keys", Some(crate::test_support::strip_menus));
        app.schema.camera.ui = None;
        let mut w = Win::new();
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        let (tab, group) = ("Shooting", "Drive Mode");
        let groups = app.tab_groups(tab);
        let (_, _, rows) = groups.iter().find(|(g, _, _)| g == group).cloned().unwrap();
        let lines = app.group_lines(&rows);
        let heads: Vec<String> = lines.iter().filter_map(|l| match l { Line::Heading { path, at, .. } => Some(App::fold_key(tab, group, &menu_rows::fold_id(path, at))), _ => None }).collect();
        assert!(!heads.is_empty(), "the group has rows that hold others");
        // a row under one of them (a heading above it)
        let under = lines.iter().enumerate().find_map(|(at, l)| match l { Line::Row { index, .. } if !menu_rows::headings_above(&lines, &rows, at).is_empty() => Some(rows[*index][0].clone()), _ => None }).unwrap();
        app.select(Some(View::Tab(tab.into())), Some(group.into()), Some((&under.name, &under.key)));
        let _ = w.run(&mut app, vec![]);
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        let by_keys = app.folded.clone();
        assert!(heads.iter().all(|k| by_keys.contains(k)), "Edit: every row that holds others folded");
        assert_ne!(app.item_key.as_deref(), Some(under.key.as_str()), "the row chosen gave way to one still shown");
        assert_eq!(app.group.as_deref(), Some(group), "the group stays");
        w.key_with(&mut app, egui::Key::ArrowDown, cs);
        assert!(heads.iter().all(|k| !app.folded.contains(k)), "Edit: every one shown");
        w.click(&mut app, Role::Button, "Collapse all");
        assert_eq!(app.folded, by_keys, "the button leaves what the keys leave");
        w.click(&mut app, Role::Button, "Expand all");
        assert!(heads.iter().all(|k| !app.folded.contains(k)));
        // a text field with the keyboard keeps the keys for its text
        w.ctx.memory_mut(|m| m.request_focus(egui::Id::new(SEARCH_ID)));
        let _ = w.run(&mut app, vec![]);
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        assert!(heads.iter().all(|k| !app.folded.contains(k)), "the search box had the keyboard");
        w.ctx.memory_mut(|m| m.surrender_focus(egui::Id::new(SEARCH_ID)));
        // Compare: its tabs, by the keys as by the button
        let b = app.doc.as_ref().unwrap().original.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
        let _ = w.run(&mut app, vec![]);
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        let closed = app.cmp_mem.matrix_closed.clone();
        assert!(!closed.is_empty(), "Compare: every tab folded");
        assert!(closed.iter().any(|(t, g)| !t.is_empty() && g.is_empty()), "Compare: tabs folded");
        assert!(closed.iter().any(|(t, g)| !t.is_empty() && !g.is_empty()), "Compare: sub-groups folded too");
        w.key_with(&mut app, egui::Key::ArrowDown, cs);
        assert!(app.cmp_mem.matrix_closed.is_empty());
        w.click(&mut app, Role::Button, "Collapse all");
        assert_eq!(app.cmp_mem.matrix_closed, closed, "the button leaves what the keys leave");
        done(&dir, &user);
    }

    /// The Memories page's groups fold (all open to start with): every one by the keys as by its Collapse all and Expand
    /// all, one by a click on its heading or by Space or Enter with the focus on it.
    #[test]
    fn the_memories_groups_fold_by_the_keys_the_buttons_and_one_heading() {
        use egui::accesskit::Role;
        let (mut app, dir, user) = sample_app("fold_memories", Some(crate::test_support::strip_menus));
        let mut w = Win::new();
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        app.view = View::Memories;
        app.prefs.memories_only_diff = false;
        let groups: std::collections::HashSet<String> = app.matrix_rows_shared("", None).iter().filter(|r| r.2[0].in_sets).map(|(t, g, _)| format!("{t} > {g}")).collect();
        let _ = w.run(&mut app, vec![]);
        assert!(app.cmp_mem.mem_closed.is_empty() && groups.len() > 1, "all open to start with");
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        assert_eq!(app.cmp_mem.mem_closed, groups, "Collapse all by the keys");
        w.key_with(&mut app, egui::Key::ArrowDown, cs);
        assert!(app.cmp_mem.mem_closed.is_empty(), "Expand all by the keys");
        w.click(&mut app, Role::Button, "Collapse all");
        assert_eq!(app.cmp_mem.mem_closed, groups, "the button leaves what the keys leave");
        w.click(&mut app, Role::Button, "Expand all");
        assert!(app.cmp_mem.mem_closed.is_empty());
        // one heading, the first drawn: by a click, then by Space with the focus on it
        let _ = w.run(&mut app, vec![]);
        let said = w.run(&mut app, vec![]);
        let (id, _, label) = said.iter().find(|(_, r, l)| *r == Role::Label && l.starts_with("⏷ ")).cloned().expect("a heading drawn");
        let first = label.trim_start_matches("⏷ ").to_string();
        let click = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Click, target: id, data: None };
        let _ = w.run(&mut app, vec![egui::Event::AccessKitActionRequest(click)]);
        let _ = w.run(&mut app, vec![]);
        assert!(app.cmp_mem.mem_closed.contains(&first) && app.cmp_mem.mem_closed.len() == 1, "a click folds that group alone");
        let _ = w.run(&mut app, vec![]);
        let said = w.run(&mut app, vec![]);
        let (id, ..) = *said.iter().find(|(_, r, l)| *r == Role::Label && *l == format!("⏵ {first}")).expect("the heading, folded");
        let focus = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Focus, target: id, data: None };
        let _ = w.run(&mut app, vec![egui::Event::AccessKitActionRequest(focus)]);
        w.key(&mut app, egui::Key::Space);
        assert!(app.cmp_mem.mem_closed.is_empty(), "Space with the focus on it shows it again");
        done(&dir, &user);
    }

    /// Two headings of one label in one group keep distinct `fold_id`s in camera layout (the a1 II's two
    /// Custom Key/Dial Set. rows and its two Fn Menu Settings): each summary row selects its own heading independently,
    /// `Enter` enters its `Detail` panel, Collapse all folds each by its own key, and a jump to a row under the second
    /// unfolds the second alone.
    #[test]
    fn two_headings_of_one_label_fold_apart() {
        use egui::accesskit::{Action as A11y, ActionRequest, Role};
        let (mut app, dir, user) = sample_app("fold_twins", None);
        let (tab, group) = ("Setup", "Operation Customize");
        let rows = app.tab_groups(tab).into_iter().find(|(g, _, _)| g == group).unwrap().2;
        let lines = app.group_lines(&rows);
        let twins = |label: &str| -> Vec<(usize, Vec<String>)> {
            lines.iter().enumerate().filter_map(|(i, l)| match l { Line::Heading { path, at, depth: 0, .. } if path.last().map(String::as_str) == Some(label) => Some((i, menu_rows::fold_id(path, at))), _ => None }).collect()
        };
        let (keys, fns) = (twins("Custom Key/Dial Set."), twins("Fn Menu Settings"));
        assert!(keys.len() == 2 && fns.len() == 2, "the two pairs on main's definition: {keys:?} {fns:?}");
        assert!(keys[0].1 != keys[1].1 && fns[0].1 != fns[1].1, "four fold ids");
        // the rows under each heading
        let under = |at: usize| -> Vec<usize> { let d = match &lines[at] { Line::Heading { depth, .. } => *depth, _ => 0 }; (at + 1..lines.len()).take_while(|&j| match &lines[j] { Line::Heading { depth, .. } | Line::Row { depth, .. } => *depth > d, _ => false }).collect() };
        // In Master-Detail camera layout, clicking each summary row selects its own fold_id independently.
        let mut w = Win::new();
        app.select(Some(View::Tab(tab.into())), Some(group.into()), None);
        app.fold_all(false);
        let _ = w.run(&mut app, vec![]);
        let said = w.run(&mut app, vec![]);
        let first = said.iter().find(|(_, r, l)| *r == Role::Button && l == "Custom Key/Dial Set. (Still)").map(|(id, ..)| *id).expect("first summary row");
        let _ = w.run(&mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: A11y::Click, target: first, data: None })]);
        let said2 = w.run(&mut app, vec![]);
        assert_eq!(app.item_head.as_ref(), Some(&keys[0].1), "clicking Still selected its own fold_id");
        let second = said2.iter().find(|(_, r, l)| *r == Role::Button && l == "Custom Key/Dial Set. (Movie)").map(|(id, ..)| *id).expect("second summary row");
        let _ = w.run(&mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: A11y::Click, target: second, data: None })]);
        let _ = w.run(&mut app, vec![]);
        assert_eq!(app.item_head.as_ref(), Some(&keys[1].1), "clicking Movie selected its own fold_id");
        // Collapse all: each by its own key
        app.folded.clear();
        app.fold_all(true);
        for (_, id) in keys.iter().chain(&fns) {
            assert!(app.folded.contains(&App::fold_key(tab, group, id)), "{id:?} folded by its own key");
        }
        // a jump to a row under the second Fn Menu Settings unfolds that one alone
        let target = match &lines[under(fns[1].0)[0]] { Line::Row { index, .. } => rows[*index][0].clone(), _ => unreachable!() };
        app.select(Some(View::Tab(tab.into())), Some(group.into()), Some((&target.name, &target.key)));
        let _ = w.run(&mut app, vec![]);
        assert!(!app.folded.contains(&App::fold_key(tab, group, &fns[1].1)) && app.folded.contains(&App::fold_key(tab, group, &fns[0].1)), "the jump unfolded its own heading alone");
        // Enter on a Master-Detail CustomEntry summary row enters its Detail panel.
        app.folded.clear();
        app.select(Some(View::Tab(tab.into())), Some(group.into()), None);
        app.item_head = Some(keys[1].1.clone());
        app.focus = Focus::Items;
        let _ = w.run(&mut app, vec![]);
        w.key(&mut app, egui::Key::Enter);
        assert_eq!(app.focus, Focus::Detail, "Enter on CustomEntry summary row enters Detail");
        assert_eq!(app.item_head.as_ref(), Some(&keys[1].1), "chosen heading stays selected in Detail");
        done(&dir, &user);
    }

    /// Rows the camera tells apart by an icon alone (`row_icons`, stubbed as the next data pass gives them) draw its words
    /// wherever a row level is drawn or said: Edit's headings and a screen reader's name for them, a row's title in a
    /// menu, its place on hover, the page's layout and places, Compare's titles in the window and on the page; a search
    /// finds a heading by its drawn name. What rows are stays on `row` and `row_at`: the headings' paths keep the labels.
    #[test]
    fn rows_told_apart_by_an_icon_draw_its_words_everywhere() {
        use crate::web::tests::answer;
        let (mut app, dir, user) = sample_app("row_icons", Some(crate::test_support::row_icons_stub));
        let (_, _, rows) = app.tab_groups("Setup").into_iter().find(|(g, _, _)| g == "Operation Customize").unwrap();
        let lines = app.group_lines(&rows);
        let heads: Vec<(String, Vec<String>)> = lines.iter().filter_map(|l| match l { Line::Heading { label, depth: 0, path, .. } => Some((label.clone(), path.clone())), _ => None }).collect();
        for (h, label) in [("Custom Key/Dial Set. (Still)", "Custom Key/Dial Set."), ("Custom Key/Dial Set. (Movie)", "Custom Key/Dial Set."), ("Fn Menu Settings (Still)", "Fn Menu Settings"), ("Fn Menu Settings (Playback)", "Fn Menu Settings")] {
            assert!(heads.iter().any(|(x, path)| x == h && path.last().map(String::as_str) == Some(label)), "{h}, its path the label alone, in {heads:?}");
        }
        // the window draws them, and a screen reader names them so
        app.select(Some(View::Tab("Setup".into())), Some("Operation Customize".into()), None);
        // open the group's headings (a definition opens folded, `all_fold_keys`): the window names them with the open caret
        app.fold_all(false);
        let mut w = Win::new();
        let _ = w.run(&mut app, vec![]);
        let said = w.run(&mut app, vec![]);
        assert!(said.iter().any(|(_, _, l)| l == "Custom Key/Dial Set. (Movie)"), "the heading's accessible name");
        // a row alone on its place titled as the camera draws it, its words with it: Shooting > Media's two Recording Media
        let media = app.tab_groups("Shooting").into_iter().find(|(g, _, _)| g == "Media").unwrap().2;
        let titles: Vec<String> = media.iter().map(|r| r[0].name.clone()).filter(|n| n.starts_with("Recording Media")).collect();
        assert!(titles.contains(&"Recording Media (Still)".to_string()) && titles.contains(&"Recording Media (Movie)".to_string()), "{titles:?}");
        // its place on hover
        let cell = rows.iter().flatten().find(|s| s.row_at.first() == Some(&6)).cloned().unwrap();
        assert!(menu_rows::place_words(&cell).unwrap().contains("Custom Key/Dial Set. (Movie)"));
        // a search finds the heading by its drawn name, the Movie one not
        let hits = app.search_hits_in(0, app.menu_shown().as_deref(), "Custom Key Still", None);
        assert!(hits.iter().any(|(s, _)| s.row_at.first() == Some(&5) && s.row.first().map(String::as_str) == Some("Custom Key/Dial Set.")), "the Still heading's settings found");
        assert!(!hits.iter().any(|(s, _)| s.row_at.first() == Some(&6) && s.row.first().map(String::as_str) == Some("Custom Key/Dial Set.")), "not the Movie one's");
        // the page: the layout's headings and a row's place
        let j: serde_json::Value = serde_json::from_slice(&answer(&mut app, "tab", serde_json::json!({ "target": 0, "tab": "Setup" })).body).unwrap();
        let group = j["groups"].as_array().unwrap().iter().find(|g| g["name"] == "Operation Customize").cloned().unwrap();
        assert!(group["layout"].as_array().unwrap().iter().any(|l| l["head"] == "Fn Menu Settings (Playback)"), "the page's heading");
        assert!(group["rows"].as_array().unwrap().iter().any(|r| r["place"].as_str().is_some_and(|p| p.contains("Custom Key/Dial Set. (Still)"))), "the page's place");
        let found: serde_json::Value = serde_json::from_slice(&answer(&mut app, "tab", serde_json::json!({ "target": 0, "q": "Custom Key Still" })).body).unwrap();
        assert!(found["groups"].as_array().is_some_and(|g| !g.is_empty()), "the page's search");
        // Compare: the two Recording Media rows titled with their words, the window's and the page's
        let menu = app.compare_menu();
        let cmp = app.compare_rows(menu.as_deref(), &BarKey::Tab("Shooting".into()), "");
        let titles: Vec<String> = cmp.iter().map(|r| app.compare_title(r)).filter(|n| n.starts_with("Recording Media")).collect();
        assert!(titles.contains(&"Recording Media (Still)".to_string()) && titles.contains(&"Recording Media (Movie)".to_string()), "{titles:?}");
        let mut body = serde_json::json!({ "cols": [["a", 0], ["a", 1]], "diff_filter": "all", "entry": "tab:Shooting" });
        if let Some(m) = &menu { body["menu"] = serde_json::json!(m); }
        let page: serde_json::Value = serde_json::from_slice(&answer(&mut app, "compare", body).body).unwrap();
        assert!(page["rows"].as_array().unwrap().iter().any(|r| r["name"] == "Recording Media (Movie)"), "the page's Compare");
        done(&dir, &user);
    }

    /// The reviewer's mend 3: on the Memories page a new search opens the groups of its hits, as a jump to a row under a
    /// folded heading does in Edit, and a group folded during that search stays folded; a row control with egui's focus
    /// whose group folds gives the focus to that group's heading, never left on a control no longer drawn.
    #[test]
    fn memories_a_search_opens_its_groups_and_a_fold_gives_the_focus_to_the_heading() {
        use egui::accesskit::Role;
        let (mut app, dir, user) = sample_app("mem_search_focus", Some(crate::test_support::strip_menus));
        let mut w = Win::new();
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        (app.view, app.prefs.memories_only_diff) = (View::Memories, false);
        // a setting of the memories made to differ between Memory 1 and Live, so its row has arrows
        let (tab, grp, s) = app.matrix_rows_shared("", None).iter().map(|r| (r.0.clone(), r.1.clone(), r.2[0].clone()))
            .find(|(_, _, s)| s.in_sets && s.area == "global" && s.scalar && s.text.is_none() && s.values.len() >= 2 && s.copies.is_empty() && s.copy_of.is_none() && !app.locked(s, 0) && !app.locked(s, 1)).unwrap();
        let cur = app.doc.as_ref().unwrap().value(1, s.slot()).unwrap();
        let v = s.values.iter().map(|(v, _)| *v).find(|v| *v != cur).unwrap();
        assert!(app.apply(vec![Action::Set(1, s.slot(), v)]).is_none());
        let g = format!("{tab} > {grp}");
        let settle = |w: &mut Win, app: &mut App| for _ in 0..3 { let _ = w.run(app, vec![]); };
        settle(&mut w, &mut app);
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        assert!(app.cmp_mem.mem_closed.contains(&g), "every group folded");
        app.search = s.name.clone();
        settle(&mut w, &mut app);
        assert!(!app.cmp_mem.mem_closed.contains(&g), "the search opened its hit's group");
        app.cmp_mem.mem_closed.insert(g.clone());
        settle(&mut w, &mut app);
        assert!(app.cmp_mem.mem_closed.contains(&g), "folded during the same search, it stays folded");
        // the row's arrow focused, then every group folded by the keys: the heading has the focus
        w.key_with(&mut app, egui::Key::ArrowDown, cs);
        let back = App::arrow_words(&app.col_name(Col::a(1)), &app.col_name(Col::a(0)));
        let _ = w.run(&mut app, vec![]);
        let said = w.run(&mut app, vec![]);
        let (arrow, ..) = *said.iter().find(|(_, r, l)| *r == Role::Button && *l == back).expect("the row's arrow");
        let focus = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Focus, target: arrow, data: None };
        let _ = w.run(&mut app, vec![egui::Event::AccessKitActionRequest(focus)]);
        assert!(w.ctx.memory(|m| m.focused()).is_some_and(|f| f.value() == arrow.0), "the arrow has the focus");
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        settle(&mut w, &mut app);
        let said = w.run(&mut app, vec![]);
        let (head, ..) = *said.iter().find(|(_, r, l)| *r == Role::Label && *l == format!("⏵ {g}")).expect("the folded heading");
        assert!(w.ctx.memory(|m| m.focused()).is_some_and(|f| f.value() == head.0), "the heading has the focus");
        done(&dir, &user);
    }

    /// The reviewer's mend 2: once a control holds egui's focus (as Tab or a screen reader leaves it), the arrows still move
    /// the menu's choice, in the items column and the groups column, and the control keeps the focus; Tab still moves
    /// through the controls; a text field with the caret keeps the arrows for its text.
    #[test]
    fn the_arrows_move_the_choice_with_a_control_focused() {
        use egui::accesskit::Role;
        let (mut app, dir, user) = sample_app("arrows_focus", Some(crate::test_support::strip_menus));
        app.schema.camera.ui = None;
        let mut w = Win::new();
        let (tab, group) = ("Shooting", "Drive Mode");
        let rows = app.tab_groups(tab).into_iter().find(|(g, _, _)| g == group).unwrap().2;
        let first = app.group_lines(&rows).iter().find_map(|l| match l { Line::Row { index, .. } => Some(rows[*index][0].clone()), _ => None }).unwrap();
        app.select(Some(View::Tab(tab.into())), Some(group.into()), Some((&first.name, &first.key)));
        app.focus = Focus::Items;
        let _ = w.run(&mut app, vec![]);
        let said = w.run(&mut app, vec![]);
        let (button, ..) = *said.iter().find(|(_, r, l)| *r == Role::Button && l == "Expand all").expect("a button");
        let focus = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Focus, target: button, data: None };
        let _ = w.run(&mut app, vec![egui::Event::AccessKitActionRequest(focus)]);
        let focused = |w: &Win| w.ctx.memory(|m| m.focused()).map(|f| f.value());
        assert_eq!(focused(&w), Some(button.0), "the button has the focus");
        w.key(&mut app, egui::Key::ArrowDown);
        assert!(app.item_key.as_deref() != Some(first.key.as_str()) || app.item_head.is_some(), "Down moved the choice in the items column");
        assert_eq!(focused(&w), Some(button.0), "and the button kept the focus");
        app.focus = Focus::Groups;
        w.key(&mut app, egui::Key::ArrowDown);
        assert_ne!(app.group.as_deref(), Some(group), "Down moved to the next group");
        assert_eq!(focused(&w), Some(button.0), "the button kept the focus");
        // Tab moves through the controls from the one focused
        w.key(&mut app, egui::Key::Tab);
        assert!(focused(&w).is_some_and(|f| f != button.0), "Tab moved the focus to another control");
        // a text field with the caret keeps the arrows
        let now = app.group.clone();
        w.ctx.memory_mut(|m| m.request_focus(egui::Id::new(SEARCH_ID)));
        let _ = w.run(&mut app, vec![]);
        w.key(&mut app, egui::Key::ArrowDown);
        assert_eq!(app.group, now, "the search box with the caret kept the arrow");
        done(&dir, &user);
    }

    /// The reviewer's mend 1: a Collapse all the view in front does not take acts on no later view. On a family group,
    /// Cmd/Ctrl+Shift+↑ and a plain ↓ in the same frame: the ↓ moves to the next group, the request is dropped after that
    /// frame's panel, and the family's table, back in front, is open as it was.
    #[test]
    fn a_fold_request_not_taken_acts_on_no_later_view() {
        let (mut app, dir, user) = sample_app("fold_stale", Some(crate::test_support::strip_menus));
        let mut w = Win::new();
        // a family's table is the flat list's and Expert mode's (`family_table`): as on the camera its settings
        // are the rows under the row whose option opens them
        app.prefs.flat_list = true;
        let (tab, group) = app.schema.tabs.iter().find_map(|t| app.tab_groups(t).into_iter().find(|(_, family, _)| *family).map(|(g, _, _)| (t.clone(), g))).expect("a family group");
        app.select(Some(View::Tab(tab.clone())), Some(group.clone()), None);
        app.focus = Focus::Groups;
        let open = |w: &mut Win, app: &mut App| {
            for _ in 0..8 {
                let _ = w.run(app, vec![]);
            }
            w.drawn(app).iter().any(|t| t.contains("Only combinations available on the camera are listed."))
        };
        assert!(open(&mut w, &mut app));
        let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let _ = w.run(&mut app, vec![key(egui::Key::ArrowUp, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT), key(egui::Key::ArrowDown, egui::Modifiers::NONE)]);
        assert_ne!(app.group.as_deref(), Some(group.as_str()), "the plain Down moved to the next group");
        assert!(app.head_fold.is_none(), "the request the view in front did not take is gone after the panel");
        let _ = w.run(&mut app, vec![]);
        app.select(Some(View::Tab(tab)), Some(group), None);
        assert!(open(&mut w, &mut app), "the family's table, back in front, is open as it was");
        done(&dir, &user);
    }

    /// The reviewer's inventory, B: the record map (Expert mode) folds and shows its records' bytes by the keys as by its
    /// own Collapse all and Expand all: Expand all the multi-byte records listed, Collapse all every one.
    #[test]
    fn the_record_maps_bytes_fold_by_the_keys_and_the_buttons() {
        use egui::accesskit::Role;
        let (mut app, dir, user) = sample_app("fold_records", Some(crate::test_support::strip_menus));
        let mut w = Win::new();
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        (app.prefs.expert, app.view) = (true, View::Records);
        let open = |w: &mut Win, app: &mut App| {
            let _ = w.run(app, vec![]);
            let _ = w.run(app, vec![]);
            w.ctx.data(|d| d.get_temp::<std::collections::HashSet<u16>>(egui::Id::new("rm_expanded"))).unwrap_or_default()
        };
        let big: std::collections::HashSet<u16> = app.record_rows().iter().filter(|r| r.big).map(|r| r.id).collect();
        assert!(!big.is_empty() && open(&mut w, &mut app).is_empty(), "every record folded to start with");
        w.key_with(&mut app, egui::Key::ArrowDown, cs);
        let shown = open(&mut w, &mut app);
        assert_eq!(shown, big, "Expand all: every multi-byte record listed");
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        assert!(open(&mut w, &mut app).is_empty(), "Collapse all");
        w.click(&mut app, Role::Button, "Expand all");
        assert_eq!(open(&mut w, &mut app), shown, "the button leaves what the keys leave");
        w.click(&mut app, Role::Button, "Collapse all");
        assert!(open(&mut w, &mut app).is_empty());
        done(&dir, &user);
    }

    /// The reviewer's inventory, A: a family group's table (Picture Profiles, Creative Looks) folds and opens by the keys
    /// as by its own Collapse all and Expand all, as on the page.
    #[test]
    fn a_family_groups_table_folds_by_the_keys_and_the_buttons() {
        use egui::accesskit::Role;
        let (mut app, dir, user) = sample_app("fold_family", Some(crate::test_support::strip_menus));
        let mut w = Win::new();
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        // a family's table is the flat list's and Expert mode's (`family_table`): as on the camera its settings
        // are the rows under the row whose option opens them
        app.prefs.flat_list = true;
        let (tab, group) = app.schema.tabs.iter().find_map(|t| app.tab_groups(t).into_iter().find(|(_, family, _)| *family).map(|(g, _, _)| (t.clone(), g))).expect("a family group");
        app.select(Some(View::Tab(tab)), Some(group), None);
        let open = |w: &mut Win, app: &mut App| {
            for _ in 0..8 {
                let _ = w.run(app, vec![]);
            }
            w.drawn(app).iter().any(|t| t.contains("Only combinations available on the camera are listed."))
        };
        assert!(open(&mut w, &mut app), "open to start with");
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        assert!(!open(&mut w, &mut app), "Collapse all by the keys");
        w.key_with(&mut app, egui::Key::ArrowDown, cs);
        assert!(open(&mut w, &mut app), "Expand all by the keys");
        w.click(&mut app, Role::Button, "Collapse all");
        assert!(!open(&mut w, &mut app), "the button leaves what the keys leave");
        w.click(&mut app, Role::Button, "Expand all");
        assert!(open(&mut w, &mut app));
        done(&dir, &user);
    }

    /// The owner's report ("in the edit, when in the pane 3 of 4 I'm not able to collapse or expand"): the keys fold
    /// and open from every pane of Edit (the Menu, the groups, the settings, a control with egui's focus) and of Compare,
    /// and only a text field with the caret in it keeps them.
    #[test]
    fn the_fold_keys_work_from_every_pane() {
        let (mut app, dir, user) = sample_app("fold_panes", Some(crate::test_support::strip_menus));
        app.schema.camera.ui = None;
        let mut w = Win::new();
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        let (tab, group) = ("Shooting", "Drive Mode");
        let rows = app.tab_groups(tab).into_iter().find(|(g, _, _)| g == group).unwrap().2;
        let heads: Vec<String> = app.group_lines(&rows).iter().filter_map(|l| match l { Line::Heading { path, at, .. } => Some(App::fold_key(tab, group, &menu_rows::fold_id(path, at))), _ => None }).collect();
        app.select(Some(View::Tab(tab.into())), Some(group.into()), None);
        let _ = w.run(&mut app, vec![]);
        for pane in [Focus::Tabs, Focus::Groups, Focus::Items] {
            app.focus = pane;
            w.key_with(&mut app, egui::Key::ArrowUp, cs);
            assert!(heads.iter().all(|k| app.folded.contains(k)), "Edit, {pane:?}: Collapse all");
            w.key_with(&mut app, egui::Key::ArrowDown, cs);
            assert!(heads.iter().all(|k| !app.folded.contains(k)), "Edit, {pane:?}: Expand all");
        }
        // a control with egui's focus that is no text field: a persistent toolbar button, focused as a screen reader focuses it
        let tab_to_control = |w: &mut Win, app: &mut App| {
            let _ = w.run(app, vec![]);
            let said = w.run(app, vec![]);
            let (id, ..) = *said.iter().find(|(_, r, l)| *r == egui::accesskit::Role::Button && l == "Collapse all").expect("Collapse all button");
            let focus = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Focus, target: id, data: None };
            let _ = w.run(app, vec![egui::Event::AccessKitActionRequest(focus)]);
            let _ = w.run(app, vec![]);
            assert!(w.ctx.memory(|m| m.focused()).is_some_and(|f| f.value() == id.0), "the button has the focus");
            assert!(!typing(&w.ctx), "and it is no text field");
            id.0
        };
        let held = tab_to_control(&mut w, &mut app);
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        assert!(heads.iter().all(|k| app.folded.contains(k)), "Edit, a control focused: Collapse all");
        assert!(w.ctx.memory(|m| m.focused()).is_some_and(|f| f.value() == held), "the focus is back on the control that had it");
        w.key_with(&mut app, egui::Key::ArrowDown, cs);
        assert!(heads.iter().all(|k| !app.folded.contains(k)));
        w.ctx.memory_mut(|m| m.request_focus(egui::Id::new(SEARCH_ID)));
        let _ = w.run(&mut app, vec![]);
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        assert!(heads.iter().all(|k| !app.folded.contains(k)), "the search box with the caret keeps them");
        w.ctx.memory_mut(|m| m.surrender_focus(egui::Id::new(SEARCH_ID)));
        // Compare: from its Menu and from a control with the focus
        let b = app.doc.as_ref().unwrap().original.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
        let _ = w.run(&mut app, vec![]);
        for pane in [Focus::Tabs, Focus::Items] {
            app.focus = pane;
            w.key_with(&mut app, egui::Key::ArrowUp, cs);
            assert!(!app.cmp_mem.matrix_closed.is_empty(), "Compare, {pane:?}: Collapse all");
            w.key_with(&mut app, egui::Key::ArrowDown, cs);
            assert!(app.cmp_mem.matrix_closed.is_empty(), "Compare, {pane:?}: Expand all");
        }
        tab_to_control(&mut w, &mut app);
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        assert!(!app.cmp_mem.matrix_closed.is_empty(), "Compare, a control focused: Collapse all");
        done(&dir, &user);
    }

    /// The reviewer's finding 4: the window takes the fold keys as the page does: never with Alt held too, and not
    /// while a list, a popup or a right-click menu is open.
    #[test]
    fn the_fold_keys_are_left_alone_with_alt_or_a_menu_open() {
        let (mut app, dir, user) = sample_app("fold_keys_alike", Some(crate::test_support::strip_menus));
        let mut w = Win::new();
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        let (tab, group) = ("Shooting", "Drive Mode");
        let rows = app.tab_groups(tab).into_iter().find(|(g, _, _)| g == group).unwrap().2;
        let lines = app.group_lines(&rows);
        let heads: Vec<String> = lines.iter().filter_map(|l| match l { Line::Heading { path, at, .. } => Some(App::fold_key(tab, group, &menu_rows::fold_id(path, at))), _ => None }).collect();
        let first = lines.iter().find_map(|l| match l { Line::Row { index, .. } => Some(rows[*index][0].clone()), _ => None }).unwrap();
        app.select(Some(View::Tab(tab.into())), Some(group.into()), Some((&first.name, &first.key)));
        let _ = w.run(&mut app, vec![]);
        // start open (a definition opens folded, `all_fold_keys`): the keys below must leave the folds as they are
        app.fold_all(false);
        w.key_with(&mut app, egui::Key::ArrowUp, cs | egui::Modifiers::ALT);
        assert!(heads.iter().all(|k| !app.folded.contains(k)), "Alt held too: nothing folds");
        // a popup open
        w.ctx.memory_mut(|m| m.open_popup(egui::Id::new("a popup")));
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        assert!(heads.iter().all(|k| !app.folded.contains(k)), "a popup open: nothing folds");
        w.ctx.memory_mut(|m| m.close_popup());
        // a right-click menu open, by a right click on the row's name
        let _ = w.run(&mut app, vec![]);
        let frame = &mut w.frame;
        let out = w.ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, frame));
        let tree = out.platform_output.accesskit_update.expect("the window's tree");
        let rect = tree.nodes.iter().find(|(_, n)| n.label() == Some(first.name.as_str())).and_then(|(_, n)| n.bounds()).expect("the row's name");
        let at = egui::pos2(((rect.x0 + rect.x1) / 2.0) as f32, ((rect.y0 + rect.y1) / 2.0) as f32);
        let click = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE };
        let _ = w.run(&mut app, vec![egui::Event::PointerMoved(at)]);
        let _ = w.run(&mut app, vec![click(true)]);
        let _ = w.run(&mut app, vec![click(false)]);
        let _ = w.run(&mut app, vec![]);
        assert!(w.ctx.is_context_menu_open(), "the row's right-click menu is open");
        w.key_with(&mut app, egui::Key::ArrowUp, cs);
        assert!(heads.iter().all(|k| !app.folded.contains(k)), "a right-click menu open: nothing folds");
        done(&dir, &user);
    }

    /// A single row of the camera's menu that holds others folds by the keyboard alone: Up and Down stop on it (column 4
    /// says what it is), Enter or Space folds or shows what it holds, Left folds it and Right shows it, and Down goes on
    /// to the next row.
    #[test]
    fn a_heading_folds_by_the_keyboard() {
        let (mut app, dir, user) = sample_app("fold_head_keys", Some(crate::test_support::strip_menus));
        app.schema.camera.ui = None;
        let mut w = Win::new();
        let (tab, group, lines, rows, h) = app.schema.tabs.iter().find_map(|t| {
            app.tab_groups(t).into_iter().filter(|(_, fam, _)| !*fam).find_map(|(g, _, rows)| {
                let lines = app.group_lines(&rows);
                let h = lines.iter().position(|l| {
                    let Line::Heading { depth: 0, path, at, .. } = l else { return false };
                    let fid = menu_rows::fold_id(path, at);
                    !app.head_is_custom_entry(t, &fid)
                        && lines.iter().skip(1).any(|_| true)
                })?;
                let Line::Heading { depth, .. } = &lines[h] else { return None };
                let has_next = lines[h + 1..].iter().any(|l| matches!(l, Line::Row { depth: d, .. } if *d > *depth));
                has_next.then_some((t.as_str(), g, lines, rows, h))
            })
        }).expect("a plain non-custom collapsible heading with a child row");
        let Line::Heading { path: labels, label, at, .. } = &lines[h] else { unreachable!() };
        let path = &menu_rows::fold_id(labels, at);
        let key = App::fold_key(tab, &group, path);
        let next = lines[h + 1..].iter().find_map(|l| match l { Line::Row { index, .. } => Some(rows[*index][0].clone()), _ => None }).unwrap();
        app.select(Some(View::Tab(tab.into())), Some(group.clone()), Some((&next.name, &next.key)));
        app.focus = Focus::Items;
        let _ = w.run(&mut app, vec![]);
        // Up from the row under it, until the heading is chosen
        for _ in 0..(lines.len()) {
            if app.item_head.as_ref() == Some(path) { break; }
            w.key(&mut app, egui::Key::ArrowUp);
        }
        assert_eq!(app.item_head.as_ref(), Some(path), "Up stops on the heading");
        assert!(app.item.is_none(), "no setting chosen with it");
        assert!(w.drawn(&mut app).iter().any(|t| t.contains("Enter or Space folds or shows them")), "column 4 says what it is");
        w.key(&mut app, egui::Key::Space);
        assert!(app.folded.contains(&key), "Space folds it");
        w.key(&mut app, egui::Key::Enter);
        assert!(!app.folded.contains(&key), "Enter shows it");
        // Default fold_arrow_mode ("camera") moves straight to Groups without folding.
        w.key(&mut app, egui::Key::ArrowLeft);
        assert!(!app.folded.contains(&key) && app.focus == Focus::Groups, "Default Sony camera mode moves straight to Groups without folding");
        w.key(&mut app, egui::Key::ArrowRight);
        assert_eq!(app.focus, Focus::Items);
        // Opt-in "tree" mode folds on first Left while staying in Focus::Items.
        app.prefs.fold_arrow_mode = "tree".into();
        w.key(&mut app, egui::Key::ArrowLeft);
        assert!(app.folded.contains(&key) && app.focus == Focus::Items, "Left folds it, the column stays");
        w.key(&mut app, egui::Key::ArrowRight);
        assert!(!app.folded.contains(&key), "Right shows it");
        app.prefs.fold_arrow_mode.clear();
        assert_eq!(app.item_head.as_ref(), Some(path), "still chosen: {label}");
        w.key(&mut app, egui::Key::ArrowDown);
        assert_eq!(app.item_key.as_deref(), Some(next.key.as_str()), "Down goes on to the row under it");
        assert!(app.item_head.is_none());
        done(&dir, &user);
    }

    /// The exposure page's "What decides" sections fold and open by Cmd/Ctrl+Shift+↑ / ↓ as by its own Collapse all and
    /// Expand all (every foldable group of the view in front), and a text field with the keyboard keeps the keys.
    /// Integration review finding 1: with a row chosen, Up/Down in the groups column move to the next group, with menus
    /// as without ("JPEG/HEIF Switch" chosen, Left, Down: the group after Image Quality/Rec); a row picked on the My Menu
    /// page and then a click on Setup in the Menu opens Setup; and a menu picked with a row chosen keeps that row where
    /// the menu lists it (ISO in Still, then Movie: its ISO row, the movie copy's).
    #[test]
    fn a_row_chosen_never_takes_the_selection_back() {
        use egui::accesskit::Role;
        for menus in [None, Some(crate::test_support::stub_menus as fn(&mut serde_json::Value))] {
            let (mut app, dir, user) = sample_app("menus_select", menus);
            let mut w = Win::new();
            let jpeg = setting(&app, "global:0x01d8");
            app.go_to(&jpeg);
            let View::Tab(tab) = app.view.clone() else { panic!() };
            let groups: Vec<String> = app.tab_groups(&tab).into_iter().map(|(n, _, _)| n).collect();
            let at = groups.iter().position(|g| Some(g) == app.group.as_ref()).unwrap();
            w.key(&mut app, egui::Key::ArrowLeft);
            assert!(app.focus == Focus::Groups);
            w.key(&mut app, egui::Key::ArrowDown);
            assert_eq!((app.view.clone(), app.group.clone()), (View::Tab(tab.clone()), Some(groups[at + 1].clone())), "menus: {}", menus.is_some());
            // the group step alone (`keyboard_nav`, before the pages draw and `follow_selection` acts): the next group,
            // no row, its name and key together (`select`)
            app.go_to(&jpeg);
            app.focus = Focus::Groups;
            let down = egui::RawInput { events: vec![egui::Event::Key { key: egui::Key::ArrowDown, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }], ..Default::default() };
            let _ = egui::Context::default().run(down, |ctx| app.keyboard_nav(ctx));
            assert_eq!((app.group.clone(), app.item.as_deref(), app.item_key.as_deref()), (Some(groups[at + 1].clone()), None, None), "menus: {}", menus.is_some());
            // My Menu's page, a row of its own picked there, then Setup
            let iso = setting(&app, "global:0x0334");
            app.go_to(&iso);
            app.view = View::MyMenu;
            w.click_where(&mut app, &[Role::Button, Role::Link, Role::Label], |l| l == "Display From My Menu", "Display From My Menu");
            assert_eq!(app.item.as_deref(), Some("Display From My Menu"));
            // the pick chose that row by its name and its key (`select`)
            assert_eq!(app.item_key.as_deref(), Some("global:0x01d7"), "menus: {}", menus.is_some());
            w.click_where(&mut app, &[Role::Button], |l| l.starts_with("Setup  ("), "Setup");
            assert_eq!(app.view, View::Tab("Setup".into()), "menus: {}", menus.is_some());
            if menus.is_some() {
                app.set_menu("Still");
                app.go_to(&iso);
                app.set_menu("Movie");
                let _ = w.run(&mut app, vec![]);
                let row = app.listed_record(&iso, 0, "Movie");
                assert_eq!((app.menu_shown().as_deref(), app.item.clone(), app.item_key.clone()), (Some("Movie"), Some(row.name), Some(row.key)), "the row stays chosen in Movie's menu");
            }
            done(&dir, &user);
        }
    }

    /// Review finding 2: the record map's jumps land on the setting clicked and stay there, the
    /// row chosen before (SteadyShot) not taking the selection back; one to a row only Movie's menu has opens Movie's;
    /// and a jump made by hand with only `item` set (no `item_key`) is left alone by `follow_selection`.
    #[test]
    fn the_record_maps_jumps_land() {
        use egui::accesskit::Role;
        let (mut app, dir, user) = sample_app("menus_jumps_land", Some(crate::test_support::stub_menus));
        let (steady, lower, audio) = (setting(&app, "global:0x02f7"), setting(&app, "global:0x0b65"), setting(&app, "global:0x02e9"));
        let choose_steady = |app: &mut App| {
            app.set_menu("Still");
            app.go_to(&steady);
            assert_eq!(app.item_key.as_deref(), Some(steady.key.as_str()));
        };
        let landed = |app: &App, s: &Setting| {
            let shown = app.listed_record(s, 0, &app.menu_shown().unwrap());
            (app.view.clone(), app.group.clone(), app.item.clone(), app.item_key.clone()) == (app.view_of(s), Some(app.shown_group_of(s)), Some(shown.name.clone()), Some(shown.key.clone()))
        };
        let mut w = Win::new();
        // the record map (Expert mode's), filtered to one record by its number
        app.prefs.expert = true;
        for (s, menu) in [(&lower, "Still"), (&audio, "Movie")] {
            choose_steady(&mut app);
            (app.view, app.search) = (View::Records, format!("0x{:04x}", s.id));
            w.click(&mut app, Role::Label, &s.name);
            assert_eq!(app.menu_shown().as_deref(), Some(menu), "{}", s.name);
            assert!(landed(&app, s), "{}: {:?} {:?} {:?} {:?}", s.name, app.view, app.group, app.item, app.item_key);
        }
        app.prefs.expert = false;
        app.search.clear();
        // a jump made by hand that sets `item` alone: the row chosen before does not take the selection back
        choose_steady(&mut app);
        (app.view, app.group, app.item) = (View::Tab("Exposure/Color".into()), Some("Exposure".into()), Some(lower.name.clone()));
        let _ = w.run(&mut app, vec![]);
        assert_eq!((app.group.as_deref(), app.item.as_deref()), (Some("Exposure"), Some(lower.name.as_str())), "left alone");
        done(&dir, &user);
    }

    /// Review finding 1: a copy shown in its setting's row in a menu sits where the setting sits, in its tab and group,
    /// whatever the copy's own tab and group say: White Balance's fine-tune movie copy (global:0x0ec3, moved to Shooting >
    /// Other settings in memory here) in the Movie menu of a file saved in Stills is the choice beside White Balance's
    /// option, in Exposure/Color > White Balance, and no row of a group of its own.
    #[test]
    fn a_copy_in_its_settings_row_sits_in_its_settings_tab_and_group() {
        let (mut app, dir, user) = sample_app("menus_copy_place", Some(crate::test_support::stub_menus));
        let main = setting(&app, "global:0x0c63");
        let copy_key = app.copy_for_menu(&main, "Movie").unwrap().key.clone();
        let moved = app.schema.settings.iter_mut().find(|s| s.key == copy_key).unwrap();
        moved.tab = "Shooting".into();
        moved.group = "Other settings".into();
        app.schema_gen += 1;
        let copy = app.copy_for_menu(&main, "Movie").cloned().unwrap();
        assert!(copy.tab != main.tab || copy.group != main.group, "the case: the copy's own tab and group are other");
        assert_ne!(app.opening_menu(0).as_deref(), Some("Movie"), "a file saved in another mode than Movie's");
        let shown = app.listed_record(&main, 0, "Movie");
        assert_eq!(shown.key, copy.key);
        assert_eq!((shown.tab.as_str(), shown.group.as_str()), (main.tab.as_str(), main.group.as_str()));
        assert_eq!((app.layout_tab(&shown), app.layout_group(&shown)), (app.layout_tab(&main.place_in("Movie")), app.layout_group(&main.place_in("Movie"))));
        // as on the camera, beside White Balance's option, not a row of another group
        let wb = app.settings_in_menu(0, "Movie", None).into_iter().find(|s| menu_rows::is_own(s) && s.row == ["White Balance"]).unwrap();
        assert!(app.beside_in(0, Some("Movie"), &wb).iter().any(|(x, _)| x.key == copy.key), "the fine-tune choice beside White Balance's option");
        assert!(app.tab_groups_in(0, Some("Movie"), &copy.tab, "", false).iter().all(|(_, _, rows)| rows.iter().flatten().all(|s| s.key != copy.key || s.tab == main.tab)));
        done(&dir, &user);
    }

    /// Design point 4: in a menu other than the one of the mode the file was saved in, the ISO row shows its copy for
    /// that menu, under the setting's name, and an edit goes to that copy's record (what follows it is `apply`'s rule,
    /// as before menus); the copies are no rows of their own there; in the file's own menu the row is the setting.
    #[test]
    fn the_iso_row_in_another_modes_menu_shows_and_edits_its_copy() {
        let (mut app, dir, user) = sample_app("menus_iso", Some(crate::test_support::stub_menus));
        let own = app.opening_menu(0).unwrap();
        let iso = setting(&app, "global:0x0334");
        let other = app.menus().iter().map(|m| m.name.clone()).find(|m| *m != own && app.copy_for_menu(&iso, m).is_some()).unwrap();
        let copy = app.copy_for_menu(&iso, &other).unwrap().clone();
        let groups = app.tab_groups_in(0, Some(&other), "Exposure/Color", "", false);
        let rows: Vec<Vec<Setting>> = groups.into_iter().filter(|(g, _, _)| g == "Exposure").flat_map(|(_, _, r)| r).collect();
        let named: Vec<&Vec<Setting>> = rows.iter().filter(|r| r[0].row == ["ISO"] && r[0].under_option.is_none() && app.full_name(&r[0]).starts_with("ISO (")).collect();
        assert_eq!(named.len(), 1, "one ISO row");
        let row = named[0][0].clone();
        assert_eq!((row.name.as_str(), row.key.as_str()), ("ISO", copy.key.as_str()));
        assert!(!rows.iter().any(|r| r[0].name.starts_with("ISO (")), "no copy a row of its own");
        let doc = app.doc.as_ref().unwrap();
        assert_eq!(app.row_value(&row), App::describe(&copy, doc.value(0, copy.slot())));
        let cur = doc.value(0, copy.slot()).unwrap();
        let v = copy.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != cur).unwrap();
        assert_eq!(app.apply(vec![Action::Set(0, row.slot(), v)]), None);
        assert_eq!(app.doc.as_ref().unwrap().value(0, copy.slot()), Some(v), "the copy's record takes it");
        assert_eq!(app.listed_record(&iso, 0, &own).key, iso.key, "in the file's own menu, the setting");
        // Compare's rows always show the copy for the menu
        assert_eq!(app.row_record(&iso, &own, &Bind::Menu).key, app.copy_for_menu(&iso, &own).unwrap().key);
        done(&dir, &user);
    }

    /// Two menus, four named otherwise, a menu two of a setting's copies are for (its rows as before menus), and one
    /// menu (no choice: every listing as before menus).
    #[test]
    fn two_four_and_one_menu() {
        let movie_copy = "global:0x0df4";
        let (app, dir, user) = sample_app("menus_two", Some(two_menus));
        assert_eq!(app.menus().iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Still", "Motion"]);
        let iso = setting(&app, "global:0x0334");
        assert_eq!(app.copy_for_menu(&iso, "Motion").map(|c| c.key.as_str()), Some(movie_copy));
        assert_eq!(app.menu_sets(Some("Motion")), [0, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        assert_eq!(app.menu_sets(Some("Still")), [0, 1, 2, 3]);
        done(&dir, &user);
        let (app, dir, user) = sample_app("menus_four", Some(four_menus));
        assert_eq!(app.menus().iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["One", "Two", "Three", "Four"]);
        assert_eq!((app.menu_sets(Some("Four")), app.opening_menu(10), app.opening_menu(7)), (vec![0, 10, 11, 12], Some("Four".into()), Some("Three".into())));
        assert!(app.tab_groups_in(0, Some("Two"), "Shooting", "", false).iter().any(|(g, _, _)| g == "TC/UB"));
        assert!(!app.tab_groups_in(0, Some("One"), "Shooting", "", false).iter().any(|(g, _, _)| g == "TC/UB"));
        assert_eq!(app.copy_for_menu(&iso, "Four").map(|c| c.key.as_str()), Some(movie_copy));
        done(&dir, &user);
        let (app, dir, user) = sample_app("menus_shared", Some(shared_menus));
        assert!(app.copy_for_menu(&iso, "A").is_none(), "two copies are for A");
        let names: Vec<String> = app.settings_in_menu(0, "A", None).into_iter().filter(|s| s.row == ["ISO"] && s.under_option.is_none()).map(|s| s.name).collect();
        assert!(["ISO (stills)", "ISO (movie)"].iter().all(|n| names.contains(&n.to_string())), "the rows as before menus: {names:?}");
        done(&dir, &user);
        let (one, dir, user) = sample_app("menus_one", Some(one_menu));
        let (plain, dir2, user2) = sample_app("menus_plain", Some(crate::test_support::strip_menus));
        assert!(one.menus().is_empty() && one.menu_shown().is_none());
        let shape = |app: &App, tab: &str| app.tab_groups(tab).into_iter().map(|(g, f, rows)| (g, f, rows.iter().map(|r| r[0].key.clone()).collect::<Vec<_>>())).collect::<Vec<_>>();
        for tab in plain.menu_tabs() {
            assert_eq!(shape(&one, &tab), shape(&plain, &tab), "{tab}");
        }
        done(&dir, &user);
        done(&dir2, &user2);
    }

    /// Design point 2 and 5: each set opens on its mode's menu; the viewer's pick holds until another set is edited;
    /// the file saved in another mode opens on that mode's menu, whose button says so; the "Editing:" row's sets are
    /// the menu's; no menu picked, nor any frame drawn with it, changes a byte of the file.
    #[test]
    fn a_menu_opens_on_the_sets_mode_and_changes_no_byte() {
        let (mut app, dir, user) = sample_app("menus_open", Some(crate::test_support::stub_menus));
        assert_eq!([1, 4, 7, 10].map(|t| app.opening_menu(t)), [Some("Still".into()), Some("Movie".into()), Some("S&Q".into()), Some("S&Q".into())]);
        let before = app.doc.as_ref().unwrap().edited.to_bytes();
        let own = app.opening_menu(0).unwrap();
        app.view = View::Tab("Shooting".into());
        frame(&mut app);
        assert_eq!(app.menu_shown(), Some(own.clone()));
        app.set_menu("S&Q");
        frame(&mut app);
        assert_eq!(app.menu_shown().as_deref(), Some("S&Q"), "the pick holds");
        app.target = 4;
        frame(&mut app);
        assert_eq!(app.menu_shown().as_deref(), Some("Movie"), "another set: its own menu");
        app.target = 0;
        frame(&mut app);
        assert_eq!(app.menu_shown(), Some(own.clone()));
        for m in ["Still", "Movie", "S&Q"] {
            app.set_menu(m);
            frame(&mut app);
            assert_eq!(app.doc.as_ref().unwrap().edited.to_bytes(), before, "{m}");
        }
        assert_eq!(app.shown_sections(), (0..13).collect::<Vec<_>>(), "every menu's sets can be edited");
        assert_eq!(app.menu_sets(Some("Movie")), [0, 4, 5, 6]);
        // saved in Movie mode: Movie's menu, and its button says so
        let lm = app.schema.camera.live_mode.clone().unwrap();
        let mode = setting(&app, &lm.key);
        let movie = lm.modes.iter().find(|(_, m)| *m == "Movie").map(|(v, _)| v.parse::<i64>().unwrap()).unwrap();
        app.allow_unobserved = true;
        app.apply(vec![Action::Set(0, mode.slot(), movie)]);
        app.menu = None;
        assert_eq!(app.menu_shown().as_deref(), Some("Movie"));
        assert!(app.menu_hover("Movie").ends_with("This file was saved in Movie mode."), "{}", app.menu_hover("Movie"));
        assert_eq!(app.menu_hover("S&Q"), "Slow and quick motion, and time-lapse");
        done(&dir, &user);
    }

    /// Design point 7: the next edit (F3) goes from a row of Still's menu to one only Movie's has, showing Movie's
    /// menu, and back; a jump a view makes by hand (the setting's key chosen) shows the menu that shows the row from
    /// the next frame; a jump to a copy opens its setting's row where that row shows it.
    #[test]
    fn jumps_and_the_next_edit_change_menus() {
        let (mut app, dir, user) = sample_app("menus_jump", Some(crate::test_support::stub_menus));
        let (still, audio) = (setting(&app, "global:0x02f7"), setting(&app, "global:0x02e9"));
        for s in [&still, &audio] {
            let cur = app.doc.as_ref().unwrap().value(0, s.slot());
            let v = s.values.iter().map(|(v, _)| *v).find(|v| Some(*v) != cur).unwrap();
            assert_eq!(app.apply(vec![Action::Set(0, s.slot(), v)]), None);
        }
        app.set_menu("Still");
        app.view = View::Main;
        app.step_edit(1);
        assert_eq!((app.menu_shown().as_deref(), app.item_key.as_deref()), (Some("Still"), Some(still.key.as_str())));
        app.step_edit(1);
        assert_eq!((app.menu_shown().as_deref(), app.item_key.as_deref(), app.group.as_deref()), (Some("Movie"), Some(audio.key.as_str()), Some("Audio Recording")));
        app.step_edit(1);
        assert_eq!((app.menu_shown().as_deref(), app.item_key.as_deref()), (Some("Still"), Some(still.key.as_str())));
        // a jump made by hand
        (app.view, app.group, app.item, app.item_key) = (View::Tab("Shooting".into()), Some("Audio Recording".into()), Some(audio.name.clone()), Some(audio.key.clone()));
        frame(&mut app);
        assert_eq!((app.menu_shown().as_deref(), app.item.as_deref()), (Some("Movie"), Some("Audio Recording")));
        // a copy: its setting's row, in the menu where that row shows it
        let iso = setting(&app, "global:0x0334");
        let own = app.opening_menu(0).unwrap();
        let (m, copy) = app.menus().iter().map(|m| m.name.clone()).filter(|m| *m != own).find_map(|m| app.copy_for_menu(&iso, &m).cloned().map(|c| (m, c))).unwrap();
        app.set_menu(&own);
        app.go_to(&copy);
        assert_eq!((app.menu_shown(), app.item.as_deref(), app.item_key.as_deref()), (Some(m), Some("ISO"), Some(copy.key.as_str())));
        done(&dir, &user);
    }

    /// Design point 9's keys, as the frame takes them (`bar_nav`, then `keyboard_nav`): Up and Down in the Menu's column
    /// step through the bar's own entries, Main and My Menu above the tabs and the entry for what the camera's menus do
    /// not hold below them; Left from Main's page takes the Menu's column; in a menu, only the tabs it holds. (Compare's
    /// bar and Alt with the arrows: menu_view's `up_and_down_step_through_the_bars_own_entries`.)
    #[test]
    fn the_menus_column_by_the_keys_in_edit() {
        let press = |app: &mut App, key: egui::Key| {
            let ctx = egui::Context::default();
            let input = egui::RawInput { events: vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }], ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                app.bar_nav(ctx);
                app.keyboard_nav(ctx);
            });
        };
        let (mut app, dir, user) = sample_app("menus_keys", None);
        let first = app.menu_tabs()[0].clone();
        (app.mode, app.view, app.focus) = (Mode::Edit, View::Tab(first), Focus::Tabs);
        press(&mut app, egui::Key::ArrowUp);
        assert_eq!(app.view, View::MyMenu);
        press(&mut app, egui::Key::ArrowUp);
        assert_eq!(app.view, View::Main);
        press(&mut app, egui::Key::ArrowUp);
        assert_eq!(app.view, View::Main, "ArrowUp above Main focuses Camera menu switcher without leaving Main");
        for _ in 0..25 {
            press(&mut app, egui::Key::ArrowDown);
        }
        let off = app.schema.camera.text.off_menu_name().to_string();
        assert_eq!(app.view, View::Ftp, "steps all the way down through Memories, All edits, and FTP Settings");
        let last_tab = app.schema.tabs.last().unwrap().clone();
        app.prefs.expert = true;
        app.view = View::Tab(last_tab);
        press(&mut app, egui::Key::ArrowDown);
        assert_eq!(app.view, View::Tab(off.clone()), "in Expert mode, the entry for what the menus do not hold follows the camera tabs");
        app.prefs.expert = false;
        // from Main's page, Left takes the Menu's column
        (app.view, app.focus) = (View::Main, Focus::Items);
        press(&mut app, egui::Key::ArrowLeft);
        press(&mut app, egui::Key::ArrowDown);
        assert_eq!((app.focus, app.view.clone()), (Focus::Tabs, View::MyMenu));
        done(&dir, &user);
        let (mut app, dir, user) = sample_app("menus_keys_menu", Some(crate::test_support::stub_menus));
        let listed: Vec<BarKey> = app.bar_keys(false, 0, Some("Movie"), "", false);
        let all: Vec<BarKey> = app.bar_keys(false, 0, Some("Still"), "", false);
        assert!(listed.len() <= all.len() && listed.contains(&BarKey::Tab("Shooting".into())));
        app.set_menu("Movie");
        (app.mode, app.view, app.focus) = (Mode::Edit, View::Main, Focus::Tabs);
        let mut seen = Vec::new();
        for _ in 0..listed.len() - 1 {
            press(&mut app, egui::Key::ArrowDown);
            seen.push(app.view.clone());
        }
        let want: Vec<View> = listed[1..].iter().map(|k| match k { BarKey::All => View::All, BarKey::Main => View::Main, BarKey::MyMenu => View::MyMenu, BarKey::Tab(t) => View::Tab(t.clone()) }).collect();
        assert_eq!(seen[..want.len()], want[..]);
        done(&dir, &user);
    }

    /// The samples are files beside their definitions: shipped Verified ones first followed by Draft ones,
    /// read with shipped definitions, and not offered at all when no definition names one.
    #[test]
    fn the_sample_is_beside_its_definition() {
        let (dir, user) = (scratch("sample_ship"), scratch("sample_user"));
        let mut app = app_with(&user);
        let samples = app.defs.samples();
        assert!(!samples.is_empty());
        assert!(samples[0].1.ends_with("ILCE-1M2_fw4.00.DAT"));
        assert!(!app.defs.list[samples[0].0].is_unverified_draft(), "verified shipped sample comes first");
        assert_eq!(app.defs.list[samples[0].0].camera.sample.as_deref(), Some("ILCE-1M2_fw4.00.DAT"));
        // Every shipped sample matches its definition's `camera.sample` and opens cleanly; Verified always precedes Draft.
        let mut saw_draft = false;
        for &(idx, ref sp) in &samples {
            let s = &app.defs.list[idx];
            assert!(sp.ends_with(s.camera.sample.as_deref().unwrap()));
            if s.is_unverified_draft() {
                saw_draft = true;
            } else {
                assert!(!saw_draft, "verified sample must sort before draft sample");
            }
        }
        assert!(saw_draft, "shipped draft samples are included alongside verified");
        app.open_sample();
        assert!(app.doc.as_ref().is_some_and(|d| d.source == Source::Sample) && app.schema.origin.is_shipped());
        assert!(!app.show_draft_unlock && !app.show_unchecked, "verified sample opens cleanly without unlock modal");
        // Opening ILCE-7M5 Verified sample switches to ILCE-7M5, is not marked Draft, and blocks camera write.
        app.open_sample_by_camera_now("ILCE-7M5", "2.00");
        assert_eq!(app.schema.model, "ILCE-7M5");
        assert!(!app.schema.is_unverified_draft());
        assert!(!app.show_draft_unlock && !app.show_unchecked);
        assert!(app.doc.as_ref().is_some_and(|d| d.source == Source::Sample));
        assert!(app.send_blocked().is_some());
        // Opening a Draft sample directly switches to its schema, marks it view-only draft, auto-opens the unlock modal, and blocks camera write.
        let draft_idx = samples.iter().find(|(i, _)| app.defs.list[*i].is_unverified_draft()).unwrap().0;
        let (dm, dfw) = (app.defs.list[draft_idx].model.clone(), app.defs.list[draft_idx].firmware().to_string());
        app.open_sample_by_camera_now(&dm, &dfw);
        assert_eq!(app.schema.model, dm);
        assert!(app.schema.is_unverified_draft());
        assert!(app.doc.as_ref().is_some_and(|d| d.source == Source::Sample && !d.draft_ok));
        assert!(app.offers_edit_draft(app.doc.as_ref().unwrap()));
        assert!(app.show_draft_unlock && app.draft_unlock_src == Src::A, "draft sample auto-opens Draft unlock modal");
        assert!(app.send_blocked().is_some());
        // a shipped folder holding the definition without its sample: no sample to offer
        std::fs::copy(crate::definitions::definitions_tests::shipped().join("ILCE-1M2_fw4.00.json"), dir.join("ILCE-1M2_fw4.00.json")).unwrap();
        let mut app = App::new(vec![], Prefs::default());
        app.defs = Definitions::load(Some(dir.clone()), vec![dir.clone()], user.clone(), &[]);
        assert!(app.defs.samples().is_empty());
        app.open_sample();
        assert!(app.doc.is_none() && app.status.starts_with("There is no sample to explore"), "{}", app.status);
        // and no definition at all
        app.defs = Definitions::load(None, vec![dir.join("missing")], user.clone(), &[]);
        app.open_sample();
        assert!(app.doc.is_none() && app.status.contains("No camera definition was found"), "{}", app.status);
        done(&dir, &user);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page shown is kept by its name and comes back by it at the next start; a page for mapping work only in
    /// Expert mode, a tab only while the definition has it.
    #[test]
    fn a_page_comes_back_by_its_name() {
        let tabs = vec!["Shooting".to_string()];
        for v in [View::All, View::Main, View::Changes, View::Memories, View::MyMenu, View::Unmapped, View::Records, View::Tab("Shooting".into())] {
            assert_eq!(View::from_key(v.key(), true, &tabs), Some(v.clone()), "{v:?}");
        }
        assert_eq!(View::from_key("Exposure", true, &tabs), None);
        assert_eq!(View::Search.key(), "Main", "a search is not kept");
        assert_eq!(View::from_key("Records", false, &tabs), None);
        assert_eq!(View::from_key("Unmapped", false, &tabs), None);
        assert_eq!(View::from_key("Gone", true, &tabs), None, "a tab the definition no longer has");
    }

    /// The shipped ILCE-1M2 definition's default Menu (the live settings, Expert mode's left out, the rows as on the
    /// camera, the camera's menu rows no setting's row claims among them as no-record lines, as the default view
    /// draws them), as the kit's definition viewer must lay it out too: each entry the side bar lists, its groups as
    /// `tab_groups` orders them, a family's table by its records' keys, and every other group's lines as the camera
    /// layout draws them (a row by the keys of its linked records). kit/camkit/menu_rows.py, the kit's copy of this
    /// layout, is compared with the same file by kit/tests/test_menu_rows.py, so either side changed alone fails a
    /// test. After a change to the definition or to the layout, write the file again with
    /// `CAMSET_BLESS=1 cargo test the_default_menu_is_the_golden_one`, and look at its diff.
    #[test]
    fn the_default_menu_is_the_golden_one() {
        use crate::test_support::{done, sample_app};
        let (app, dir, user) = sample_app("menu_golden", None);
        let (got, text) = golden_menu(&app, "ILCE-1M2_fw4.00");
        done(&dir, &user);
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join("menu_ILCE-1M2_fw4.00.json");
        if std::env::var("CAMSET_BLESS").is_ok_and(|v| v == "1") {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            return;
        }
        let want: serde_json::Value = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| panic!("{} is missing or unreadable: write it with CAMSET_BLESS=1 cargo test the_default_menu_is_the_golden_one", path.display()));
        assert!(got == want, "the default Menu is not {}: if the definition or the layout changed on purpose, write it again with CAMSET_BLESS=1 cargo test the_default_menu_is_the_golden_one, look at its diff, and make kit/camkit/menu_rows.py lay it out the same (kit/tests/test_menu_rows.py)", path.display());
    }

    /// The golden Menu of `app`'s definition (`definition` its name), the value and the file's text, one group a line
    /// so that a change reads as a diff of the groups it touched. Without the camera's menus: `{"definition", "entries"}`.
    /// With them: `{"definition", "menus": [{"menu", "mode", "entries"}]}`, each menu laid out for the live settings,
    /// `mode` the shooting mode the sample was saved in (by which a row picks its record: `Bind::Set`), and a row the
    /// menu titles otherwise than the definition names its setting with that title last.
    pub(crate) fn golden_menu(app: &App, definition: &str) -> (serde_json::Value, String) {
        let def = serde_json::to_string(definition).unwrap();
        let block = |entries: &[(String, Vec<String>)], pad: &str| -> String {
            entries.iter().enumerate().map(|(n, (tab, groups))| format!("{pad}{{\"entry\": {}, \"groups\": [\n{pad} {}\n{pad}]}}{}\n", serde_json::to_string(tab).unwrap(),
                groups.join(&format!(",\n{pad} ")), if n + 1 < entries.len() { "," } else { "" })).collect()
        };
        let parse = |entries: &[(String, Vec<String>)]| -> Vec<serde_json::Value> {
            entries.iter().map(|(tab, groups)| serde_json::json!({ "entry": tab, "groups": groups.iter().map(|g| serde_json::from_str::<serde_json::Value>(g).unwrap()).collect::<Vec<_>>() })).collect()
        };
        if app.menus().is_empty() {
            let entries = golden_entries(app, None);
            let text = format!("{{\"definition\": {def}, \"entries\": [\n{}]}}\n", block(&entries, " "));
            return (serde_json::json!({ "definition": definition, "entries": parse(&entries) }), text);
        }
        let mode = app.set_mode(0);
        let menus: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
        let mut text = format!("{{\"definition\": {def}, \"menus\": [\n");
        let mut got = Vec::new();
        for (n, m) in menus.iter().enumerate() {
            let entries = golden_entries(app, Some(m));
            text += &format!(" {{\"menu\": {}, \"mode\": {}, \"entries\": [\n{} ]}}{}\n", serde_json::to_string(m).unwrap(), serde_json::to_string(&mode).unwrap(),
                block(&entries, "  "), if n + 1 < menus.len() { "," } else { "" });
            got.push(serde_json::json!({ "menu": m, "mode": mode, "entries": parse(&entries) }));
        }
        text += "]}\n";
        (serde_json::json!({ "definition": definition, "menus": got }), text)
    }

    /// The golden Menu's entries in menu `menu` (None: without menus), each with its groups as JSON text: each entry the
    /// side bar lists, its groups, a family's table by its records' keys, every other group's lines (a row by the keys
    /// of its linked records, and in a menu its title where it is not its setting's name), and the camera's menu rows
    /// no placed setting of the group claims as `no_record` lines, in the camera's order (`view_lines` with the
    /// no-record preference's default on).
    fn golden_entries(app: &App, menu: Option<&str>) -> Vec<(String, Vec<String>)> {
        let mut out = Vec::new();
        for tab in app.menu_tabs() {
            if !app.side_bar_lists_in(0, menu, &tab, "", false) {
                continue;
            }
            let mut groups = Vec::new();
            for (name, family, rows) in app.tab_groups_in(0, menu, &tab, "", false) {
                let keys = |i: usize| rows[i].iter().map(|s| s.key.clone()).collect::<Vec<_>>();
                let group = if family {
                    serde_json::json!({ "group": name, "family": true, "keys": keys(0) })
                } else {
                    // the golden captures the default Menu: the camera layout with the definition's menu rows and
                    // the no-record lines on (the default of "Show rows the file does not hold"), as `view_lines`
                    // draws them, so the kit's twin (kit/tests/test_menu_rows.py's golden_shape) and the proof
                    // viewer's default tree regenerate the same lines (decision 28)
                    let laid = if app.camera_layout() {
                        if tab == app.schema.camera.text.off_menu_name() || (!rows.is_empty() && rows.iter().all(|r| !r[0].placed())) {
                            // the off-menu entry: its unplaced settings flat
                            (0..rows.len()).map(|index| Line::Row { index, depth: 0 }).collect()
                        } else {
                            let full = menu_rows::lay_out(&rows, &app.group_menu_for(&tab, &name, &rows), true);
                            // the golden captures the group's resting flush level (every opener folded), as the window
                            // opens it; the window draws the whole tree and folds it inline (`view_lines`)
                            menu_rows::page_lines(&full, &rows, &[])
                        }
                    } else {
                        app.group_lines(&rows)
                    };
                    let lines: Vec<serde_json::Value> = laid.into_iter().map(|l| match l {
                        Line::Heading { label, depth, .. } => serde_json::json!(["heading", label, depth]),
                        Line::Row { index, depth } if menu.is_some() && rows[index][0].name != app.full_name(&rows[index][0]) => serde_json::json!(["row", keys(index), depth, rows[index][0].name]),
                        Line::Row { index, depth } => serde_json::json!(["row", keys(index), depth]),
                        Line::Mode(m) => serde_json::json!(["mode", m]),
                        Line::Screen { index, depth } => serde_json::json!(["screen", index, depth]),
                        Line::More => serde_json::json!(["more"]),
                        // a camera row a settings file does not hold: the golden holds its label and depth, not its
                        // `at` (the menu row's order lives in the definition's array; the viewer's node carries
                        // neither, kit/tests/test_proof_viewer.py's NODE_MAY)
                        Line::NoRecord { label, depth, .. } => serde_json::json!(["no_record", label, depth]),
                    }).collect();
                    serde_json::json!({ "group": name, "family": false, "lines": lines })
                };
                groups.push(serde_json::to_string(&group).unwrap());
            }
            out.push((tab, groups));
        }
        out
    }

    /// Bodies without `main_tiles` (such as ILCE-7M5) hide `Main` from `bar_keys` and redirect `View::Main` away
    /// from an empty dead-end page; Cinema Line / 3-memory bodies with one shared dial bank keep M1–M3 offered in
    /// `Movie` and `S&Q` menus.
    #[test]
    fn missing_main_tiles_redirects_and_single_bank_memories_stay_offered_in_every_mode() {
        use crate::definitions::definitions_tests::{app_with, scratch};
        use crate::test_support::{done, sample_app};

        let (app, dir, user) = sample_app("no_main_tiles", Some(|v| {
            v["camera"].as_object_mut().unwrap().remove("main_tiles");
        }));
        assert!(!app.has_main_page());
        assert!(!app.bar_keys(false, 0, None, "", false).contains(&BarKey::Main));
        assert_eq!(app.shown_view(View::Main), View::Tab(app.schema.tabs[0].clone()));
        done(&dir, &user);

        let user = scratch("fx3_menu_sets_user");
        let mut fx3 = app_with(&user);
        fx3.open_sample_by_camera_now("ILME-FX3", "7.02");
        assert_eq!(fx3.menu_sets(Some("Still")), vec![0, 1, 2, 3]);
        assert_eq!(fx3.menu_sets(Some("Movie")), vec![0, 1, 2, 3]);
        assert_eq!(fx3.menu_sets(Some("S&Q")), vec![0, 1, 2, 3]);
        let _ = std::fs::remove_dir_all(&user);

        let user = scratch("m5_main_tiles_user");
        let mut m5 = app_with(&user);
        m5.open_sample_by_camera_now("ILCE-7M5", "2.00");
        assert!(m5.has_main_page());
        assert!(m5.bar_keys(false, 0, None, "", false).contains(&BarKey::Main));
        assert_eq!(m5.shown_view(View::Main), View::Main);
        let _ = std::fs::remove_dir_all(&user);
    }

    /// All 16 shipped camera definitions keep the two-pane `Focus Area` screen in every camera menu (`Still`, `Movie`,
    /// `S&Q`, etc.), including when `row_record` swaps to a mode copy.
    #[test]
    fn all_shipped_cameras_keep_two_pane_focus_area_in_every_menu() {
        use crate::definitions::definitions_tests::{app_with, scratch};

        let user = scratch("all_16_focus_area_screens");
        let mut app = app_with(&user);
        let cameras: Vec<(String, String)> = app.defs.list.iter().map(|s| (s.model.clone(), s.firmware().to_string())).collect();
        assert!(cameras.len() >= 16, "expected >= 16 shipped definitions, got {}", cameras.len());
        for (model, fw) in cameras {
            app.open_sample_by_camera_now(&model, &fw);
            let is_partial_no_draft = app.schema.is_mixed_draft() && !app.schema.has_unverified_draft();
            let menu_names: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
            assert!(menu_names.len() >= 2, "{model} fw {fw}: expected >= 2 camera menus");
            for menu_name in menu_names {
                let groups = app.tab_groups_in(0, Some(&menu_name), "Focus", "", false);
                let found_grp = groups.into_iter().find(|(gname, fam, _)| !*fam && gname == "Focus Area");
                let Some((_, _, rows)) = found_grp else {
                    assert!(
                        is_partial_no_draft && menu_name != "Still",
                        "{model} fw {fw} ({menu_name}): missing Focus > Focus Area group"
                    );
                    continue;
                };
                let lines = app.view_lines("Focus", "Focus Area", &rows);
                assert!(
                    lines.iter().any(|l| matches!(l, Line::Screen { index, .. } if rows[*index][0].row.last().map(String::as_str) == Some("Focus Area"))),
                    "{model} fw {fw} ({menu_name}): expected two-pane Line::Screen for Focus Area",
                );
            }
        }
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn menu_layout_caches_reuse_rc_and_invalidate_on_state_changes() {
        use crate::definitions::definitions_tests::{app_with, scratch};

        let user = scratch("menu_layout_caches");
        let mut app = app_with(&user);
        app.open_sample();
        app.recovered.clear();
        let tab = app.menu_tabs()[0].clone();
        let menu = app.menu_shown();

        let entries = app.edit_entries(0, menu.as_deref(), "", false);
        for e in &entries {
            if let BarKey::Tab(t) = &e.key {
                assert_eq!(e.count, Some(app.visible_count_in(0, menu.as_deref(), Some(t), "", false)));
                assert_eq!(e.badge, app.counts_in(0, menu.as_deref(), Some(t)));
            }
        }

        let g1 = app.tab_groups_shared(&tab);
        let g2 = app.tab_groups_shared(&tab);
        assert!(std::rc::Rc::ptr_eq(&g1, &g2), "consecutive tab_groups_shared calls must reuse cached Rc");
        let (gname, _, rows) = g1.iter().find(|(_, fam, _)| !*fam).expect("regular group");
        let l1 = app.cached_view_lines(&tab, gname, rows);
        let l2 = app.cached_view_lines(&tab, gname, rows);
        assert!(std::rc::Rc::ptr_eq(&l1, &l2), "consecutive cached_view_lines calls must reuse cached Rc");

        let a1 = app.all_edit_groups_shared();
        let a2 = app.all_edit_groups_shared();
        assert!(std::rc::Rc::ptr_eq(&a1, &a2), "consecutive all_edit_groups_shared calls must reuse cached Rc");

        // Search change invalidates tab_groups_shared and cached_view_lines without serving stale hits.
        app.search = "ISO".into();
        let g_search = app.tab_groups_shared(&tab);
        assert!(!std::rc::Rc::ptr_eq(&g1, &g_search));
        let a_search = app.all_edit_groups_shared();
        assert!(!std::rc::Rc::ptr_eq(&a1, &a_search));
        app.search.clear();

        // Layout preference flip invalidates cached_view_lines.
        let prev_flat = app.prefs.flat_list;
        app.prefs.flat_list = !prev_flat;
        let g_flat = app.tab_groups_shared(&tab);
        assert!(!std::rc::Rc::ptr_eq(&g1, &g_flat));
        if let Some((_, _, frows)) = g_flat.iter().find(|(n, fam, _)| !*fam && n == gname) {
            let l_flat = app.cached_view_lines(&tab, gname, frows);
            assert!(!std::rc::Rc::ptr_eq(&l1, &l_flat));
        }
        app.prefs.flat_list = prev_flat;

        // Target / doc edit changes invalidate caches appropriately.
        if app.n_sections() > 1 {
            app.target = 1;
            let g_mem = app.tab_groups_shared(&tab);
            assert!(!std::rc::Rc::ptr_eq(&g1, &g_mem));
            app.target = 0;
        }
        let doc = app.doc.as_ref().unwrap();
        let editable = app.schema.settings.iter()
            .find(|s| s.area == "global" && s.scalar && s.offered(false).len() >= 2 && app.shape_ok_in(s, 0) && app.locked_why(s, 0).is_none() && doc.value(0, s.slot()).is_some())
            .cloned()
            .expect("editable enum setting");
        let cur = doc.value(0, editable.slot()).unwrap();
        let next = editable.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != cur).unwrap();
        app.apply(vec![Action::Set(0, editable.slot(), next)]);
        let a_edited = app.all_edit_groups_shared();
        assert!(!std::rc::Rc::ptr_eq(&a1, &a_edited), "editing doc must invalidate all_edit_groups_shared");
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn view_menu_and_per_camera_expert_open_fold_policy() {
        let (mut app, dir, user) = crate::test_support::sample_app("view_menu_open_policy", None);
        let all_closed = app.all_fold_keys();
        let all_open = app.all_expanded_fold_keys();
        assert!(!all_closed.is_empty(), "shipped sample should expose foldable headings");
        assert!(all_open.is_disjoint(&all_closed), "expanded screen keys and collapsed heading keys are disjoint");

        // Switch from Sample to a Disk doc so camera-scoped matching activates.
        let model = app.schema.model.clone();
        let fw = app.schema.firmware().to_string();
        let def_id = format!("{model}_fw{fw}");
        let cam_a = KnownCamera {
            name: "Body A".into(),
            model: model.clone(),
            serial: "1234567".into(),
            mac: "02:00:00:00:00:01".into(),
            macs: vec!["02:00:00:00:00:01".into()],
            ip: "192.0.2.10".into(),
            link: "network".into(),
            last_seen: "20261222_120000".into(),
        };
        let cam_b = KnownCamera {
            name: "Body B".into(),
            model: model.clone(),
            serial: "7654321".into(),
            mac: String::new(),
            macs: vec![],
            ip: String::new(),
            link: "usb".into(),
            last_seen: "20261222_120100".into(),
        };
        app.prefs.cameras = vec![cam_a.clone(), cam_b.clone()];
        app.prefs.link = "network".into();
        app.prefs.camera_mac = "02:00:00:00:00:01".into();
        if let Some(d) = &mut app.doc {
            d.source = Source::Camera {
                link: "network".into(),
                read_at: "20261222_120000".into(),
                camera_name: "Body A".into(),
                serial: "1234567".into(),
            };
        }
        assert_eq!(app.active_camera_scope_key().as_deref(), Some(cam_a.scope_key().as_str()));

        // Remember mode preserves an explicitly saved empty/all-expanded fold set via folded_known.
        app.prefs.expert = false;
        app.prefs.expert_menu_open = "collapsed".into();
        app.prefs.set_camera_menu_open_override(&cam_a.scope_key(), "expanded");
        assert_eq!(app.effective_menu_open_mode(), MenuOpenMode::Remember, "policy stays inactive when Expert mode is off");

        app.fold_entire_file(false);
        assert_eq!(app.folded, all_open);
        assert!(app.all_closed.is_empty());
        assert!(app.cmp_mem.matrix_closed.is_empty());
        assert!(app.cmp_mem.mem_closed.is_empty());
        let saved_scope = app.fold_scope_id().unwrap();
        assert!(app.prefs.folded_known.contains(&saved_scope), "explicitly saved fold state marks scope known");
        app.folded.clear();
        app.remember_folds();
        let back: Prefs = serde_json::from_str(&serde_json::to_string(&app.prefs).unwrap()).unwrap();
        app.prefs = back;
        app.apply_open_fold_policy();
        assert!(app.folded.is_empty(), "empty saved fold set must stay expanded instead of snapping back to all_fold_keys");

        // Enabling Expert applies Body A's per-camera Expanded override over the global Collapsed default,
        // without overwriting Body A's remembered folds.
        app.prefs.expert = true;
        assert_eq!(app.effective_menu_open_mode(), MenuOpenMode::Expanded);
        app.apply_open_fold_policy();
        assert_eq!(app.folded, all_open);

        // Switching to Body B falls back to the global Collapsed default.
        if let Some(d) = &mut app.doc {
            d.source = Source::Camera {
                link: "usb".into(),
                read_at: "20261222_120100".into(),
                camera_name: "Body B".into(),
                serial: "7654321".into(),
            };
        }
        assert_eq!(app.effective_menu_open_mode(), MenuOpenMode::Collapsed);
        app.apply_open_fold_policy();
        let expert_closed = app.all_fold_keys();
        assert!(!expert_closed.is_empty());
        assert_eq!(app.folded, expert_closed);
        assert_ne!(expert_closed, all_closed, "Expert mode exposes a different set of foldable headings than clean mode");
        assert!(!app.all_closed.is_empty());
        assert!(!app.cmp_mem.mem_closed.is_empty());

        // Switching back to Body A and turning Expert off restores Body A's remembered empty fold set.
        if let Some(d) = &mut app.doc {
            d.source = Source::Camera {
                link: "network".into(),
                read_at: "20261222_120200".into(),
                camera_name: "Body A".into(),
                serial: "1234567".into(),
            };
        }
        app.prefs.expert = false;
        app.sync_expert_state();
        assert_eq!(app.effective_menu_open_mode(), MenuOpenMode::Remember);
        assert!(app.folded.is_empty(), "turning Expert off restores Body A's remembered state");

        // Sample docs never bind to a physical camera's override.
        if let Some(d) = &mut app.doc {
            d.source = Source::Sample;
        }
        assert_eq!(app.active_known_camera_for(None), None);
        assert_eq!(app.fold_scope_id().as_deref(), Some(def_id.as_str()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn menu_order_matches_camera_for_a1ii_and_a7m5() {
        let (a1, d1, u1) = crate::test_support::sample_app("order_a1ii", Some(crate::test_support::stub_menus));
        let shoot = a1.tab_groups_in(0, Some("Still"), "Shooting", "", false);
        let (_, _, iq_rows) = shoot.iter().find(|(g, _, _)| g == "Image Quality/Rec").expect("Image Quality/Rec group");
        let lines = a1.group_lines_for(Some("Still"), "Shooting", "Image Quality/Rec", iq_rows);
        let tops: Vec<String> = lines.iter().filter_map(|l| match l {
            Line::Row { index, depth: 0 } | Line::Screen { index, depth: 0 } => iq_rows[*index][0].row.first().cloned(),
            Line::Heading { label, depth: 0, .. } | Line::NoRecord { label, depth: 0, .. } => Some(label.clone()),
            _ => None,
        }).collect();
        assert_eq!(tops.first().map(String::as_str), Some("JPEG/HEIF Switch"), "{tops:?}");
        assert_eq!(tops.get(1).map(String::as_str), Some("Image Quality Settings"), "{tops:?}");
        crate::test_support::done(&d1, &u1);

        let user_m5 = crate::definitions::definitions_tests::scratch("order_a7m5_user");
        let mut m5 = crate::definitions::definitions_tests::app_with(&user_m5);
        m5.open_sample_by_camera_now("ILCE-7M5", "2.00");
        m5.prefs.expert = false;
        let setup = m5.tab_groups_in(0, Some("Still"), "Setup", "", false);
        assert_eq!(setup.first().map(|(g, _, _)| g.as_str()), Some("Area/Date"), "{:?}", setup.iter().map(|(g, _, _)| g).collect::<Vec<_>>());
        assert!(!setup.iter().any(|(g, _, _)| g.starts_with('*')), "no OCR-prefixed duplicate group");
        let _ = std::fs::remove_dir_all(&user_m5);
    }
}

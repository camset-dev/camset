use super::*;

/// A family's table beside an option of a camera row, and an option that opens a page of its own.
#[cfg(test)]
mod family_tests {
    use super::*;

    use crate::test_support::sample_app;

    /// A family's settings (both page-based profiles and sub-choice looks) stay inside their hosting group
    /// in camera layout, drilling down cleanly from their picker row via `drill_pages`, `option_page_rows`,
    /// and `option_page_lines`; standalone `family: true` sidebar tables appear only in the flat list.
    #[test]
    fn a_family_table_keeps_the_settings_beside_an_option() {
        let (mut app, dir, user) = sample_app("family_beside", None);
        assert!(app.camera_layout());
        let fam = app.schema.camera.families.iter().find(|f| f.title == "Creative Looks").expect("the Creative Looks family").clone();
        let params: Vec<Setting> = app.settings_in(0, None).filter(|s| s.group.starts_with(&fam.prefix) && s.under_option.is_some()).cloned().collect();
        assert!(params.len() >= 100, "{} look parameters placed beside a look", params.len());
        let tab = params[0].tab.clone();
        let home = menu_rows::camera_group(&params[0]).to_string();          // the group of the row that offers them
        for (flat, expert) in [(false, false), (false, true), (true, false), (true, true)] {
            (app.prefs.flat_list, app.prefs.expert) = (flat, expert);
            let groups = app.tab_groups(&tab);
            let table = groups.iter().find(|(n, is_fam, _)| *is_fam && *n == fam.title);
            assert_eq!(table.is_some(), app.family_table(), "the table is the flat list's alone (flat list {flat}, Expert {expert})");
            assert_eq!(app.family_table(), flat);
            if let Some(t) = table {
                let keys: std::collections::HashSet<&str> = t.2[0].iter().map(|s| s.key.as_str()).collect();
                assert!(params.iter().all(|p| keys.contains(p.key.as_str())), "flat list {flat}: a look parameter left the table");
            }
            // each setting once across the tab's groups (both normal and Expert in camera layout), and in flat list
            // both in the family table and its definition group
            let mut seen: std::collections::HashMap<&str, Vec<(String, bool)>> = Default::default();
            for (name, is_fam, rows) in &groups {
                for s in rows.iter().flatten() {
                    seen.entry(s.key.as_str()).or_default().push((name.clone(), *is_fam));
                }
            }
            for (key, at) in &seen {
                let s = app.schema.settings.iter().find(|s| s.key == *key).unwrap();
                if at.len() > 1 {
                    let shown = app.shown_group_of(s);
                    assert!(app.family_table() && at.len() == 2 && at.iter().any(|(_, f)| *f)
                        && at.contains(&(shown, false)), "flat list {flat}, Expert {expert}: {} listed in {at:?}", s.name);
                }
            }
            let grp_sum: usize = groups.iter().map(|(n, f, r)| app.group_visible_row_count_in(0, &tab, n, *f, r, "")).sum();
            assert_eq!(app.visible_count(Some(&tab)), grp_sum, "the Menu counts each visible menu row once");
            let want = if flat { fam.title.clone() } else { home.clone() };
            assert!(params.iter().all(|p| app.shown_group_of(p) == want), "flat list {flat}, Expert {expert}: not in {want}");
        }
        (app.prefs.flat_list, app.prefs.expert) = (false, false);
        let own = menu_rows::owner(app.settings_in(0, Some(&tab)), &params[0]).cloned().expect("the Creative Look row's own setting");
        let now = app.doc.as_ref().unwrap().value(0, own.slot()).and_then(|v| own.label_for(v)).expect("a named look in the sample").to_string();
        let color = app.tab_groups(&tab).into_iter().find(|(n, _, _)| *n == home).expect("the row's camera group").2;
        assert!(color.iter().any(|r| r.iter().any(|s| s.key == own.key)), "the row that offers them is one of the group's");
        assert!(params.iter().all(|p| color.iter().any(|r| r.iter().any(|s| s.key == p.key))), "the parameters belong to that group");
        // In camera layout, look parameters do not appear in the resting group lines and drill down uniformly via `drill_pages`.
        let resting: std::collections::HashSet<usize> = menu_rows::order(&app.view_lines(&tab, &home, &color)).into_iter().collect();
        assert!(!resting.iter().any(|&i| color[i].iter().any(|s| params.iter().any(|p| p.key == s.key))), "no look param in resting lines");
        let drill = app.drill_pages(&own);
        assert!(drill.len() >= 10 && drill.iter().any(|d| d.option == now && d.count >= 7), "drill_pages covers every look: {drill:?}");
        let sub_rows = app.option_page_rows(&color, &own, &now);
        assert!(sub_rows.len() >= 7 && app.option_page_lines(&sub_rows).iter().all(|l| matches!(l, Line::Row { depth: 0, .. })));
        // Web row exposes `pages` with `drill: true` in camera layout and no redundant `subs` boxes; flat list keeps `subs` with `family: true`.
        let row = app.web_row(0, std::slice::from_ref(&own));
        assert!(row["subs"].is_null(), "no redundant stacked subs box for family look in camera layout");
        assert!(row["pages"].as_array().is_some_and(|p| p.iter().any(|x| x["drill"] == true && x["option"] == now.as_str())));
        (app.prefs.expert, app.prefs.flat_list) = (false, true);
        let in_flat = app.web_row(0, std::slice::from_ref(&own))["subs"]["rows"].as_array().expect("flat list subs").iter()
            .filter(|r| params.iter().any(|p| p.key == r["key"].as_str().unwrap()))
            .map(|r| r["family"].as_bool().unwrap_or(false)).collect::<Vec<_>>();
        assert!(!in_flat.is_empty() && in_flat.iter().all(|f| *f), "the flat list's table counts them, not the row");
        let _ = (std::fs::remove_dir_all(dir), std::fs::remove_dir_all(user));
    }

    /// Unified camera-style drill-down for Picture Profiles & Creative Looks:
    /// resting Color/Tone shows only the camera's flush rows (no inline PP1 tree, no empty More),
    /// both Expert and normal mode show only the camera's groups in Exposure/Color, and both
    /// `drill_pages` + `open_drill` + `go_to` land in `GroupSubView::OptionPage` / `FamilyTable`.
    #[test]
    fn an_option_opens_its_page() {
        let (mut app, dir, user) = sample_app("page", Some(crate::test_support::strip_menus));
        let Some(own) = app.settings_in(0, None).find(|s| !app.drill_pages(s).is_empty() && app.settings_in(0, None).any(|x| x.page_of(s))).cloned() else {
            assert!(!app.schema.settings.iter().any(Setting::on_page), "settings on a page and no option opening it");
            let _ = (std::fs::remove_dir_all(dir), std::fs::remove_dir_all(user));
            return;
        };
        let drill = app.drill_pages(&own);
        let d = drill[0].clone();
        assert!(d.count > 10 && own.values.iter().any(|(_, l)| *l == d.option), "{d:?}");
        let on = app.schema.settings.iter().find(|s| s.key == d.first_key).cloned().unwrap();
        let tab = app.layout_tab(&on).to_string();
        let home = menu_rows::camera_group(&own).to_string();
        for expert in [false, true] {
            app.prefs.expert = expert;
            let groups = app.tab_groups(&tab);
            let names: Vec<&str> = groups.iter().map(|(n, _, _)| n.as_str()).collect();
            assert!(!groups.iter().any(|(_, is_fam, _)| *is_fam), "no standalone family tables in camera layout (Expert {expert}): {names:?}");
            assert!(names.iter().all(|n| !n.starts_with(&on.group)), "no group per profile (Expert {expert}): {names:?}");
        }
        app.prefs.expert = false;
        let groups = app.tab_groups(&tab);
        let (_, _, rows) = groups.iter().find(|(n, _, _)| *n == home).unwrap_or_else(|| panic!("no group {home}"));
        // Resting view_lines excludes inline PP1 tree and empty More stub.
        let resting_lines = app.view_lines(&tab, &home, rows);
        assert!(!resting_lines.iter().any(|l| matches!(l, Line::Heading { label, .. } if *label == d.option)), "resting Color/Tone must not inline {}", d.option);
        assert!(!resting_lines.iter().any(|l| matches!(l, Line::More)), "resting Color/Tone must not leave an empty More divider");
        // Group hosts the family tables via `group_families` ("Compare in table").
        let fams = app.group_families(rows);
        assert!(fams.iter().any(|(t, _)| t == &d.family_title), "group_families exposes {}: {fams:?}", d.family_title);
        // Drilled OptionPage lays out PP1's sub-headings at depth 0 without a redundant PP1 heading.
        let sub_rows = app.option_page_rows(rows, &own, &d.option);
        let sub_lines = app.option_page_lines(&sub_rows);
        assert!(!sub_lines.iter().any(|l| matches!(l, Line::Heading { label, .. } if *label == d.option)), "no redundant option heading inside drill-down");
        assert!(sub_lines.iter().any(|l| matches!(l, Line::Heading { depth: 0, .. })), "camera sub-headings preserved at depth 0: {sub_lines:?}");
        let drawn: Vec<(String, usize)> = sub_lines.iter().filter_map(|l| match l { Line::Row { index, depth } => Some((sub_rows[*index][0].name.clone(), *depth)), _ => None }).collect();
        assert!(drawn.windows(2).any(|w| w[1].0 == format!("{} (stills)", w[0].0) && w[0].1 == w[1].1) || drawn.windows(2).any(|w| w[0].0 == format!("{} (stills)", w[1].0) && w[0].1 == w[1].1), "{drawn:?}");
        // Queuing `open_drill` enters `GroupSubView::OptionPage` on the next frame.
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        (app.view, app.group, app.item, app.item_key) = (View::Tab(tab.clone()), Some(home.clone()), Some(own.name.clone()), Some(own.key.clone()));
        *app.open_drill.borrow_mut() = Some((own.key.clone(), own.name.clone(), d.option.clone()));
        let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, &mut frame));
        assert_eq!(app.sub_view, Some(GroupSubView::OptionPage {
            tab: tab.clone(),
            group: home.clone(),
            owner_key: own.key.clone(),
            owner_name: own.name.clone(),
            option: d.option.clone(),
        }));
        assert!(app.item.as_ref().is_some_and(|i| sub_rows.iter().any(|r| &r[0].name == i)), "first parameter auto-selected inside drill-down");
        // Jumping (`open_in_menu` / `go_to`) to a placed PP setting opens OptionPage; jumping to an unplaced PP7 setting opens FamilyTable.
        app.open_in_menu(&on);
        assert!(matches!(&app.sub_view, Some(GroupSubView::OptionPage { option, group, .. }) if option == &d.option && group == &home));
        let unplaced = app.settings_in(0, None)
            .find(|s| !s.placed() && app.family_title_of(s) == Some(d.family_title.as_str()) && s.tab == tab)
            .cloned();
        if let Some(unplaced) = unplaced {
            app.open_in_menu(&unplaced);
            assert!(matches!(&app.sub_view, Some(GroupSubView::FamilyTable { family_title, group, .. }) if family_title == &d.family_title && group == &home));
        }
        // Switching to Flat list clears `sub_view` and restores standalone family tables.
        app.set_flat_list(true);
        assert!(app.sub_view.is_none());
        let fam_title = d.family_title.clone();
        assert!(app.tab_groups(&tab).iter().any(|(n, f, _)| *f && *n == fam_title), "the flat list keeps the table");
        assert_eq!(app.shown_group_of(&on), fam_title, "and shows the page's settings in it");
        app.set_flat_list(false);
        assert_eq!(app.shown_group_of(&on), home, "as on the camera, in the group of the row that opens it");
        let _ = (std::fs::remove_dir_all(dir), std::fs::remove_dir_all(user));
    }
}

/// The greys the camera measured that the definition could not say before (`grey_in`, `inactive_if`), stubbed as the
/// next data pass gives them (`test_support::grey_stub`).
#[cfg(test)]
mod grey_tests {
    use super::*;

    use crate::test_support::{done, grey_stub, sample_app};

    /// The live-mode record (`camera.live_mode`).
    const LIVE_MODE: u16 = 0x13bf;

    fn by(app: &App, key: &str) -> Setting {
        app.schema.settings.iter().find(|s| s.key == key).cloned().unwrap()
    }

    fn put(app: &mut App, section: usize, id: u16, v: i64) {
        app.doc.as_mut().unwrap().edited.sections[section].get_mut(id).unwrap().put(None, v).unwrap();
        app.schema_gen += 1;
    }

    /// A view of one menu stands for the edited set's mode (`set_mode`) where it is one of the menu's, else for every
    /// mode of the menu: the S&Q menu for S&Q and Time-lapse, for S&Q alone with the live settings saved in S&Q or an S&Q
    /// memory edited, for Time-lapse alone with a Time-lapse memory.
    #[test]
    fn a_view_stands_for_its_sets_mode_or_all_of_its_menus() {
        let (mut app, dir, user) = sample_app("grey_view", Some(grey_stub));
        put(&mut app, 0, LIVE_MODE, 0);
        assert_eq!(app.view_modes(0, Some("Still")), vec!["Stills".to_string()]);
        assert_eq!(app.view_modes(0, Some("S&Q")), vec!["S&Q".to_string(), "Time-lapse".into()]);
        assert_eq!(app.view_modes(7, Some("S&Q")), vec!["S&Q".to_string()], "an S&Q memory edited");
        assert_eq!(app.view_modes(10, Some("S&Q")), vec!["Time-lapse".to_string()], "a Time-lapse memory edited");
        put(&mut app, 0, LIVE_MODE, 2);
        assert_eq!(app.view_modes(0, Some("S&Q")), vec!["S&Q".to_string()], "the live settings saved in S&Q");
        done(&dir, &user);
    }

    /// `grey_in`: dimmed where it covers every mode the view stands for, as usual with "grey in S&Q" where it covers
    /// some, as usual where none; the detail says it for every user, with no Activate, and the row stays editable. A mode
    /// the definition does not name: as usual, said nowhere.
    #[test]
    fn grey_in_dims_where_it_covers_the_view_and_says_where_it_covers_some() {
        let (mut app, dir, user) = sample_app("grey_in", Some(grey_stub));
        put(&mut app, 0, LIVE_MODE, 0);
        let (audio, tc) = (by(&app, "global:0x02e9"), by(&app, "global:0x02f4"));
        let g = app.grey(&audio, 0, Some("Movie"));
        assert!(!g.dim && g.note.is_none(), "the Movie menu: as usual");
        assert!(app.grey(&audio, 0, Some("S&Q")).dim, "grey in both of the S&Q menu's modes: dimmed");
        let g = app.grey(&tc, 0, Some("S&Q"));
        assert!(!g.dim && g.note.as_deref() == Some("grey in S&Q"), "grey in one of them: a note");
        put(&mut app, 0, LIVE_MODE, 2);
        assert!(app.grey(&tc, 0, Some("S&Q")).dim, "the view standing for S&Q alone");
        assert!(app.grey(&audio, 10, Some("S&Q")).dim, "a Time-lapse memory edited");
        let lines = app.grey_lines(&audio, 0, Some("S&Q"));
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["The camera greys this out in S&Q and Time-lapse."]);
        assert!(lines[0].activate.is_none());
        assert!(app.locked_why(&audio, 0).is_none() && app.cell_editable(Col::a(0), std::slice::from_ref(&audio)), "never view only");
        let slow = by(&app, "global:0x0332");
        let g = app.grey(&slow, 0, Some("S&Q"));
        assert!(!g.dim && g.note.is_none() && app.grey_lines(&slow, 0, Some("S&Q")).is_empty(), "an unknown mode: as usual");
        done(&dir, &user);
    }

    /// `inactive_if` with `family`: where the record's rule holds by the file, dimmed where its modes cover every mode
    /// the view stands for, as usual with the reason and "in S&Q" where they cover some, as usual where none; the detail
    /// says it with Activate; nothing where the rule does not hold.
    #[test]
    fn a_rule_of_some_modes_dims_only_where_they_cover_the_view() {
        let (mut app, dir, user) = sample_app("grey_family", Some(grey_stub));
        put(&mut app, 0, LIVE_MODE, 0);
        let zoom = by(&app, "global:0x02ff");
        put(&mut app, 0, 584, 4);
        let g = app.grey(&zoom, 0, Some("S&Q"));
        assert!(!g.dim && g.note.is_none() && app.grey_lines(&zoom, 0, Some("S&Q")).is_empty(), "60fps: the rule does not hold");
        put(&mut app, 0, 584, 2);
        let g = app.grey(&zoom, 0, Some("S&Q"));
        assert!(!g.dim && g.note.as_deref() == Some("greyed while S&Q Frame Rate = 120fps, in S&Q"), "{:?}", g.note);
        let g = app.grey(&zoom, 0, Some("Still"));
        assert!(!g.dim && g.note.is_none(), "the Still menu: as usual");
        put(&mut app, 7, 584, 2);
        assert!(app.grey(&zoom, 7, Some("S&Q")).dim, "an S&Q memory edited: dimmed");
        let lines = app.grey_lines(&zoom, 0, Some("S&Q"));
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Greyed out on the camera while S&Q Frame Rate = 120fps, in S&Q only."]);
        assert_eq!(lines[0].activate.as_ref().map(|a| (a.0, a.1, a.2)), Some((0, (584, None), 4)));
        assert!(app.cell_editable(Col::a(0), std::slice::from_ref(&zoom)), "still editable");
        done(&dir, &user);
    }

    /// `inactive_if` with `hdmi_device`: never dimmed, in any view; where the rule holds the row says it is greyed with an
    /// HDMI device connected, and the detail says when, with Activate and that the cable is the owner's.
    #[test]
    fn an_hdmi_device_rule_never_dims_and_says_so() {
        let (mut app, dir, user) = sample_app("grey_hdmi", Some(grey_stub));
        let touch = by(&app, "global:0x0476");
        put(&mut app, 0, 1180, 0);
        for m in ["Still", "Movie", "S&Q"] {
            let g = app.grey(&touch, 0, Some(m));
            assert!(!g.dim && g.note.as_deref() == Some("greyed with an HDMI device connected"), "{m}");
        }
        let lines = app.grey_lines(&touch, 0, Some("Still"));
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Greyed out on the camera while HDMI Info. Display = On and a device is connected to the HDMI socket."]);
        assert!(lines[0].activate.as_ref().is_some_and(|a| a.0 == 0 && a.1 == (1180, None) && a.2 == 1) && lines[0].cable.is_some());
        put(&mut app, 0, 1180, 1);
        assert!(app.grey(&touch, 0, Some("Still")).note.is_none() && app.grey_lines(&touch, 0, Some("Still")).is_empty(), "HDMI Info. Display Off");
        done(&dir, &user);
    }

    /// The reviewer's finding: a setting with both rules where only `inactive_if`'s holds: the window's Activate, the
    /// page's button and the page's request all set `inactive_if`'s record, never `inactive_when`'s; where
    /// `inactive_when`'s holds, its own; with neither holding the request is refused in plain words. Where the rule's
    /// modes are none of the view's (the Still menu, for a rule of S&Q only), the line stays and no Activate is offered:
    /// the window says why, the page's row too, and the page's request is refused.
    #[test]
    fn activate_sets_the_rule_that_holds_and_none_where_it_changes_nothing() {
        use crate::web::tests::answer;
        let (mut app, dir, user) = sample_app("grey_activate", Some(grey_stub));
        for s in app.schema.settings.iter_mut().filter(|s| s.key == "global:0x02ff") {
            s.inactive_when = serde_json::from_value(serde_json::json!({ "record": 1180, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off" })).unwrap();
        }
        app.schema_gen += 1;
        put(&mut app, 0, LIVE_MODE, 0);
        put(&mut app, 0, 1180, 1);
        put(&mut app, 0, 584, 2);
        let zoom = by(&app, "global:0x02ff");
        let value = |app: &App, id: u16| app.doc.as_ref().unwrap().value(0, (id, None));
        let row = |app: &mut App, menu: &str| -> serde_json::Value {
            let j: serde_json::Value = serde_json::from_slice(&answer(app, "tab", serde_json::json!({ "target": 0, "tab": "Shooting", "menu": menu })).body).unwrap();
            j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().iter()).find(|r| r["key"] == "global:0x02ff").cloned().unwrap()
        };
        let press = |app: &mut App, menu: &str| answer(app, "activate", serde_json::json!({ "target": 0, "key": "global:0x02ff", "menu": menu }));
        // only inactive_if's rule holds (S&Q Frame Rate 120fps, HDMI Info. Display Off)
        assert_eq!(app.activate_rule(&zoom, 0, Some("S&Q")).map(|a| (a.0, a.1, a.2)), Some((0, (584, None), 4)), "the window's switch");
        assert_eq!(row(&mut app, "S&Q")["inactive"]["unlock"], "Activate (set S&Q Frame Rate to 60fps)", "the page's button");
        assert_eq!(press(&mut app, "S&Q").status, 200);
        assert_eq!((value(&app, 584), value(&app, 1180)), (Some(4), Some(1)), "S&Q Frame Rate set, HDMI Info. Display left");
        let refused = press(&mut app, "S&Q");
        assert!(refused.status == 409 && String::from_utf8_lossy(&refused.body).contains("Nothing to activate here"), "neither holds now: refused");
        // inactive_when's holds: its own switch
        put(&mut app, 0, 1180, 0);
        assert_eq!(app.activate_rule(&zoom, 0, Some("S&Q")).map(|a| (a.0, a.1, a.2)), Some((0, (1180, None), 1)));
        put(&mut app, 0, 1180, 1);
        // the Still menu, the rule of S&Q only holding: the line stays, no Activate, and why
        put(&mut app, 0, 584, 2);
        let lines = app.grey_lines(&zoom, 0, Some("Still"));
        assert!(lines.iter().any(|l| l.text.ends_with("in S&Q only.") && l.activate.is_none() && l.muted.as_deref().is_some_and(|m| m.starts_with("Nothing to activate in this menu"))));
        assert!(app.activate_rule(&zoom, 0, Some("Still")).is_none());
        let r = row(&mut app, "Still");
        assert!(r["inactive"]["unlock"].is_null() && r["inactive"]["muted"].as_str().is_some(), "{}", r["inactive"]);
        assert_eq!(press(&mut app, "Still").status, 409);
        assert_eq!(value(&app, 584), Some(2), "nothing changed");
        done(&dir, &user);
    }

    /// The page says what the window says: a row's dim and note, the detail's words and Activate (which the page's
    /// activate takes for `inactive_if`); the window's third column and its search list draw the note.
    #[test]
    fn the_page_the_menu_and_the_search_list_say_the_same() {
        use crate::web::tests::answer;
        let (mut app, dir, user) = sample_app("grey_page", Some(grey_stub));
        put(&mut app, 0, LIVE_MODE, 0);
        put(&mut app, 0, 584, 2);
        put(&mut app, 0, 1180, 0);
        let j: serde_json::Value = serde_json::from_slice(&answer(&mut app, "tab", serde_json::json!({ "target": 0, "tab": "Shooting", "menu": "S&Q" })).body).unwrap();
        let row = |k: &str| j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().iter()).find(|r| r["key"] == k).cloned().unwrap_or_else(|| panic!("{k}"));
        let (tc, audio, zoom) = (row("global:0x02f4"), row("global:0x02e9"), row("global:0x02ff"));
        assert_eq!((tc["dim"].as_bool(), tc["grey_note"].as_str()), (Some(false), Some("grey in S&Q")));
        assert_eq!(audio["dim"], true);
        assert_eq!(audio["grey_in"], "The camera greys this out in S&Q and Time-lapse.");
        assert_eq!(zoom["inactive"]["text"], "Greyed out on the camera while S&Q Frame Rate = 120fps, in S&Q only.");
        assert!(zoom["inactive"]["unlock"].as_str().is_some() && zoom["editable"] == true);
        let k: serde_json::Value = serde_json::from_slice(&answer(&mut app, "tab", serde_json::json!({ "target": 0, "tab": "Setup", "menu": "Still" })).body).unwrap();
        let touch = k["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().iter()).find(|r| r["key"] == "global:0x0476").cloned().unwrap();
        assert_eq!((touch["dim"].as_bool(), touch["grey_note"].as_str()), (Some(false), Some("greyed with an HDMI device connected")));
        assert!(touch["inactive"]["cable"].as_str().is_some_and(|c| c.contains("HDMI")));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 0, "key": "global:0x02ff", "menu": "S&Q" })).status, 200);
        assert_eq!(app.doc.as_ref().unwrap().value(0, (584, None)), Some(4), "the page's Activate set S&Q Frame Rate to 60fps");
        // the window: the third column and the search list draw the note
        app.set_menu("S&Q");
        app.select(Some(View::Tab("Shooting".into())), Some("TC/UB".into()), None);
        let texts = |app: &mut App| {
            let ctx = egui::Context::default();
            let mut frame = eframe::Frame::_new_kittest();
            let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(app, ctx, &mut frame));
            let out = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(app, ctx, &mut frame));
            crate::test_support::texts(&out.shapes)
        };
        assert!(texts(&mut app).iter().any(|t| t == "grey in S&Q"), "the third column");
        (app.view, app.search) = (View::Search, "Time Code Run".into());
        assert!(texts(&mut app).iter().any(|t| t == "grey in S&Q"), "the search list");
        done(&dir, &user);
    }

    /// Memory sets (`target != 0`) evaluate live-only blockers (`0x0470` Touch Operation, `0x049c` HDMI Info. Display)
    /// against section `0` and memory exposure mode (`0x10b6` -> `0x0b8d`) against section `target`, routing Activate
    /// to the resolved section.
    #[test]
    fn global_and_memory_blockers_work_in_memory_sets_too() {
        use crate::web::tests::answer;
        let (mut app, dir, user) = sample_app("grey_mem", Some(grey_stub));
        let framing = by(&app, "global:0x116a");
        let iso_min = by(&app, "global:0x0336");
        // Add an HDMI inactive_if rule on Aspect Marker Level (an in_sets: true setting)
        for s in app.schema.settings.iter_mut().filter(|s| s.key == "global:0x1476") {
            s.inactive_rules.clear();
            s.inactive_if = serde_json::from_value(serde_json::json!({
                "record": 0x049c, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off", "hdmi_device": true
            })).unwrap();
        }
        app.schema_gen += 1;
        let aspect = by(&app, "global:0x1476");
        let val = |app: &App, sec: usize, id: u16| app.doc.as_ref().unwrap().value(sec, (id, None));

        // 1. Live-only blocker Touch Operation (0x0470) in section 0 greys Framing Stabilizer (0x116a) in Memory 1
        put(&mut app, 0, 0x0470, 2);
        assert!(app.grey(&framing, 1, Some("Movie")).dim);
        assert_eq!(app.activate_rule(&framing, 1, Some("Movie")).map(|a| (a.0, a.1, a.2)), Some((0, (0x0470, None), 0)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 1, "key": framing.key, "menu": "Movie" })).status, 200);
        assert_eq!(val(&app, 0, 0x0470), Some(0));

        // 2. Exposure mode maps 0x10b6 -> 0x0b8d in Memory 1 (M=4 in set 1 while P=1 in section 0)
        put(&mut app, 0, 0x10b6, 1);
        put(&mut app, 1, 0x0b8d, 4);
        assert!(app.grey(&iso_min, 1, Some("Still")).dim);
        assert_eq!(app.activate_rule(&iso_min, 1, Some("Still")).map(|a| (a.0, a.1, a.2)), Some((1, (0x0b8d, None), 1)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 1, "key": iso_min.key, "menu": "Still" })).status, 200);
        assert_eq!((val(&app, 1, 0x0b8d), val(&app, 0, 0x10b6)), (Some(1), Some(1)));

        // 3. Live-only HDMI inactive_if on in_sets: true Aspect Marker Level (0x1476) works in Memory 1
        put(&mut app, 0, 0x049c, 0);
        assert_eq!(app.grey(&aspect, 1, Some("Still")).note.as_deref(), Some("greyed with an HDMI device connected"));
        assert_eq!(app.activate_rule(&aspect, 1, Some("Still")).map(|a| (a.0, a.1, a.2)), Some((0, (0x049c, None), 1)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 1, "key": aspect.key, "menu": "Still" })).status, 200);
        assert_eq!(val(&app, 0, 0x049c), Some(1));
        done(&dir, &user);
    }

    #[test]
    fn indexed_compound_and_option_inactive_work_in_desktop_and_web() {
        use crate::document::Action;
        use crate::web::tests::answer;
        let (mut app, dir, user) = sample_app("grey_ext", Some(grey_stub));
        let arr = app.schema.settings.iter().find(|s| {
            s.index == Some(1) && !s.expert && !s.disputed && s.values.len() >= 2
                && app.doc.as_ref().unwrap().value(0, (s.id, Some(0))).is_some()
                && app.doc.as_ref().unwrap().value(0, (s.id, Some(1))).is_some()
        }).expect("an editable array setting in sample").clone();
        let (v0, v1) = (arr.values[0].0, arr.values[1].0);
        let l0 = arr.values[0].1.clone();
        let zoom_vals: Vec<i64> = by(&app, "global:0x02ff").values.iter().map(|(v, _)| *v).collect();
        let (zv0, zv1) = (zoom_vals[0], zoom_vals[1]);

        for s in app.schema.settings.iter_mut() {
            if s.key == "global:0x02ff" {
                s.inactive_if = None;
                s.inactive_rules.clear();
                s.inactive_when = Some(serde_json::from_value(serde_json::json!({
                    "record": arr.id, "index": 1, "name": arr.name, "values": [v1], "unlock": v0, "unlock_label": l0
                })).unwrap());
                s.option_inactive = vec![serde_json::from_value(serde_json::json!({
                    "option_values": [zv1],
                    "all": [{ "record": 1180, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off" }],
                    "family": ["Movie"]
                })).unwrap()];
            } else if s.key == "global:0x0332" {
                s.grey_in.clear();
                s.inactive_rules = vec![
                    serde_json::from_value(serde_json::json!({
                        "all": [
                            { "record": 584, "name": "S&Q Frame Rate", "values": [2], "unlock": 4, "unlock_label": "60fps" },
                            { "record": 1180, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off" }
                        ],
                        "family": ["Movie", "S&Q"]
                    })).unwrap(),
                    serde_json::from_value(serde_json::json!({
                        "all": [{ "record": 0x0470, "name": "Touch Operation", "values": [2], "unlock": 0, "unlock_label": "Off" }],
                        "family": ["S&Q"]
                    })).unwrap(),
                ];
            }
        }
        app.schema_gen += 1;

        let zoom = by(&app, "global:0x02ff");
        let slow = by(&app, "global:0x0332");
        let slot_val = |app: &App, id: u16, idx: Option<u16>| app.doc.as_ref().unwrap().value(0, (id, idx));

        // 1. Array index isolation: slot 0 holding v1 does NOT trigger rule bound to index 1
        assert_eq!(app.apply(vec![Action::Set(0, (arr.id, Some(0)), v1), Action::Set(0, (arr.id, Some(1)), v0)]), None);
        assert!(!app.grey(&zoom, 0, Some("Still")).dim);
        assert!(app.activate_rule(&zoom, 0, Some("Still")).is_none());

        // Putting v1 in slot 1 triggers inactive_when and Activate targets (arr.id, Some(1)) leaving slot 0 alone
        assert_eq!(app.apply(vec![Action::Set(0, (arr.id, Some(1)), v1)]), None);
        assert!(app.grey(&zoom, 0, Some("Still")).dim);
        assert_eq!(app.activate_rule(&zoom, 0, Some("Still")).map(|a| (a.0, a.1, a.2)), Some((0, (arr.id, Some(1)), v0)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 0, "key": zoom.key, "menu": "Still" })).status, 200);
        assert_eq!((slot_val(&app, arr.id, Some(0)), slot_val(&app, arr.id, Some(1))), (Some(v1), Some(v0)));

        // 2. Option-level greying in Movie (dim = true because family Movie covers Movie view; note present even when zoom holds zv0)
        put(&mut app, 0, LIVE_MODE, 0);
        put(&mut app, 0, 1180, 0);
        assert!(app.option_grey(&zoom, zv0, 0, Some("Movie")).is_none());
        let og = app.option_grey(&zoom, zv1, 0, Some("Movie")).expect("option zv1 greyed in Movie");
        assert!(og.1 && og.0.contains("HDMI Info. Display"));
        assert!(app.apply(vec![Action::Set(0, zoom.slot(), zv1)]).is_none());
        assert!(app.grey_lines(&zoom, 0, Some("Movie")).iter().any(|l| l.is_rule && l.text.contains("Option \"")));

        // 3. Compound AND/OR inactive_rules: partial AND does not trigger; two active clauses show two lines & clause 1 Activate
        put(&mut app, 0, 584, 2);
        put(&mut app, 0, 1180, 1);
        put(&mut app, 0, 0x0470, 0);
        assert!(app.grey_lines(&slow, 0, Some("S&Q")).is_empty(), "only one conjunct of clause 0 holds");

        put(&mut app, 0, 1180, 0);
        put(&mut app, 0, 0x0470, 2);
        let lines: Vec<_> = app.grey_lines(&slow, 0, Some("S&Q")).into_iter().filter(|l| l.is_rule).collect();
        assert_eq!(lines.len(), 2, "both OR clauses hold");
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 0, "key": slow.key, "menu": "S&Q", "clause": 1 })).status, 200);
        assert_eq!((slot_val(&app, 0x0470, None), slot_val(&app, 584, None), slot_val(&app, 1180, None)), (Some(0), Some(2), Some(0)));
        done(&dir, &user);
    }

    #[test]
    fn describe_record_elements_and_blocker_target_subset_labels() {
        let (mut app, dir, user) = sample_app("w3_detail", None);
        let mut s = by(&app, "global:0x02ff");
        s.scalar = false;
        s.index = None;
        s.text = None;
        s.values = vec![(0, "Off".into()), (1, "On".into())].into();
        let rec = camset_editor::camset::Record { id: 1, elem_size: 2, count: 3, value: vec![0, 0, 1, 0, 0, 0].into() };
        assert_eq!(App::describe_record_elements(&s, &rec).as_deref(), Some("[Off, On, Off]"));

        // Verify subset-label agreement in `blocker_target_in_for_codes` (master 0x0053 -> copies 0x0e12 Stills / 0x0e14 Movie)
        for st in app.schema.settings.iter_mut() {
            if st.key == "global:0x0053" || st.key == "global:0x0e12" || st.key == "global:0x0e14" {
                st.values = vec![(0, "Off".into()), (1, "Off".into()), (2, "PP1".into()), (3, "PP2".into())].into();
            }
        }
        app.schema_gen += 1;
        put(&mut app, 0, 0x014a, 1); // Keeps Picture Profile apart for Stills vs Movie
        put(&mut app, 0, 0x0053, 3);
        put(&mut app, 0, 0x0e12, 3); // Stills copy matches live while live_mode is Stills
        put(&mut app, 0, 0x0e14, 1); // Movie copy holds code 1 ("Off")
        // Movie menu while live_mode is Stills routes to Movie copy 0x0e14; Still menu stays on live 0x0053
        assert_eq!(app.blocker_target_in_for_codes(Src::A, 0, 0x0053, None, Some("Movie"), &[0]), (0, (0x0e14, None)));
        assert_eq!(app.blocker_target_in_for_codes(Src::A, 0, 0x0053, None, Some("Still"), &[0]), (0, (0x0053, None)));
        done(&dir, &user);
    }
}

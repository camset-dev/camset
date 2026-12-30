use super::*;

#[test]
    fn fn_menu_grid_and_custom_key_panel_detect_operation_customize_structurally() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();

        let rows = app.tab_groups("Setup").into_iter().find(|(g, _, _)| g == "Operation Customize").unwrap().2;
        let lines = app.group_lines(&rows);

        let mut fn_grids = Vec::new();
        let mut key_panels = Vec::new();
        let mut li = 0usize;
        while li < lines.len() {
            if let Line::Heading { label, .. } = &lines[li] {
                if let Some((end_li, grid)) = fn_menu_grid(&lines, &rows, li, app.schema.camera.ui.as_ref()) {
                    fn_grids.push((label.clone(), grid));
                    li = end_li;
                    continue;
                } else if let Some((end_li, panel)) = custom_key_panel(&lines, &rows, li, app.schema.camera.ui.as_ref()) {
                    key_panels.push((label.clone(), panel));
                    li = end_li;
                    continue;
                }
            }
            li += 1;
        }
        assert_eq!(fn_grids.len(), 1, "Coalesced Fn Menu Settings grid spans Still, Movie, and Playback");
        let unified = &fn_grids[0].1;
        assert_eq!(unified.display_label.as_deref(), Some("Fn Menu Settings"));
        assert_eq!(unified.groups.len(), 3, "Still + Movie + Playback mode tabs inside Fn Menu Settings");
        let tabs: Vec<&str> = unified.groups.iter().map(|g| g.short_label.as_str()).collect();
        assert_eq!(tabs, vec!["Still", "Movie", "Playback"]);
        assert!(unified.groups.iter().all(|g| g.upper.iter().all(Option::is_some) && g.lower.iter().all(Option::is_some)));

        let key_panels: Vec<_> = key_panels;
        assert_eq!(key_panels.len(), 3, "Still, Movie, and Playback Custom Key sections");
        let still_keys = key_panels.iter().find(|(lbl, _)| lbl.contains("Still")).unwrap();
        assert_eq!(still_keys.1.controls.len(), 14);
        assert!(still_keys.1.controls.iter().any(|c| c.surface == Surface::Top));
        assert!(still_keys.1.controls.iter().any(|c| c.surface == Surface::Rear));
        assert!(still_keys.1.controls.iter().any(|c| c.surface == Surface::DPad));
        assert!(still_keys.1.controls.iter().any(|c| c.surface == Surface::Front));
        assert!(still_keys.1.controls.iter().any(|c| c.surface == Surface::Lens));

        let pb_keys = key_panels.iter().find(|(lbl, _)| lbl.contains("Setting")).unwrap();
        let pb_shorts: Vec<&str> = pb_keys.1.controls.iter().map(|c| c.short.as_str()).collect();
        assert_eq!(pb_shorts, ["AEL", "AF-ON", "MOVIE", "C3", "Fn", "C4", "C1", "C2", "C5"], "Playback Custom Key Setting matches camera Rear/Top/Front order");

        // Dial Customize holds 4x2 Still/Movie DialWheelPanel (with Separate M mode toggle) + 4x3 MyDialGrid
        let dial_rows = app.tab_groups("Setup").into_iter().find(|(g, _, _)| g == "Dial Customize").unwrap().2;
        let dial_lines = app.group_lines(&dial_rows);
        let mut dial_panels = Vec::new();
        let mut my_dial = None;
        for (li, l) in dial_lines.iter().enumerate() {
            if let Line::Heading { label, .. } = l {
                if let Some((_, dw)) = dial_wheel_panel(&dial_lines, &dial_rows, li, app.schema.camera.ui.as_ref()) {
                    dial_panels.push((label.clone(), dw));
                } else if let Some((_, md)) = my_dial_grid(&dial_lines, &dial_rows, li, app.schema.camera.ui.as_ref()) {
                    my_dial = Some(md);
                }
            }
        }
        assert_eq!(dial_panels.len(), 2, "Still and Movie Dial/Wheel sections in Dial Customize");
        assert!(dial_panels.iter().all(|(_, p)| p.rows.len() == 4 && p.separate_toggle.is_some() && p.has_other_col));
        let md = my_dial.expect("My Dial Settings 4x3 grid");
        assert_eq!(md.rows.len(), 4);
        let dial_cross = cross_mode_matrix(&app, &dial_lines, &dial_rows).expect("Dial Customize cross-mode matrix");
        assert_eq!(dial_cross.modes, vec!["Still", "Movie"]);
        assert_eq!(dial_cross.rows.len(), 8, "Still & Movie dials align 1-to-1 without My Dial pollution");

        // Categorized function picker covers Custom Button and Fn Menu options cleanly
        let custom5 = &rows[still_keys.1.controls[0].row_index][0];
        let offered = app.offered_values(custom5, 0);
        assert!(App::is_categorized_picker(custom5, offered.len()));
        let cats = app.option_categories_for(custom5, &offered);
        assert!(cats.len() >= 5, "custom button options span multiple camera tabs: {cats:?}");
        let other_count = cats.iter().find(|(c, _)| c == "Other").map_or(0, |(_, v)| v.len());
        assert!(other_count * 5 < offered.len(), "at least 80% categorized into tabs ({other_count}/{})", offered.len());

        // Cross-mode button matrix aligns controls across Still / Movie / Playback sections
        let matrix = cross_mode_matrix(&app, &lines, &rows).expect("cross-mode custom key matrix");
        assert_eq!(matrix.modes.len(), 3, "expected 3 modes: {:?}", matrix.modes);
        assert!(matrix.rows.len() >= 14, "aligned controls across modes");
        assert!(matrix.diff_count >= 1, "at least one control differs across modes");
    }

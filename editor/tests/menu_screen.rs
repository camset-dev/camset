//! The Focus Area master-detail screen (decision 0028, rule 2), at the lib's seams: the two new optional
//! definition fields on `Setting` ("screen" on a two-pane master record, whose `option_tree` is the camera's
//! left rail; "pane" on each right-pane member, naming the rail entry whose pane shows it), the split-view
//! line of `menu_rows` (`Line::Screen`, `screen_panes`, `also_kept`), and the collapse caret of an own row
//! with sub-rows (AF Area Registration; folding applied to `Line::Heading` alone before). The fields are
//! written by kit/definition_update.py and pinned on that side by kit/tests/test_menu_screen.py; the views that
//! draw them (pages/menu_view.rs, the proof viewer) are the binary crate's, past this file's reach.
//!
//! Fixtures are made up (no owner value reaches a tracked file, decision 0016): a "Focus Area" screen row in
//! the shape the a1 II's definition holds it -- the master record not the row's own setting (every record of
//! the row bears another name, so today the row lays out as a heading with each record under it) -- an AF
//! Area Registration own row with two of the records it stores, and a row alone.
//!
//! Golden regeneration expectations (documented, never done from this file): the shipped definition gains
//! screen/pane only through `kit/definition_update.py --write` on the mapper's computer. Once it has them, the
//! golden menu file (editor/tests/data/menu_ILCE-1M2_fw4.00.json) changes shape -- the Focus Area row's
//! heading and its records' lines becoming one ["screen", keys, depth] line -- written by
//! `CAMSET_BLESS=1 cargo test the_default_menu_is_the_golden_one` (editor/src/pages/menu.rs), and
//! kit/tests/test_menu_rows.py's golden comparison must then agree with the regenerated file. Until that
//! bless, both goldens stay green: the shipped definition carries neither field, so old definitions lay out
//! exactly as before (`a_definition_without_the_fields_lays_out_as_before` below pins the same at the lib).

use camset_editor::menu_rows::{also_kept, fold_id, hidden, lay_out, order, own_row_fold_id, screen_panes, Line};
use camset_editor::schema::Setting;
use serde_json::json;

/// A setting of the fixture: the base fields every definition holds, plus what a case gives.
fn set(v: serde_json::Value) -> Setting {
    let mut base = json!({"area": "global", "id": 1, "tab": "Focus", "group": "Focus Area", "order": 46,
                          "in_sets": false, "scalar": true, "values": []});
    for (k, x) in v.as_object().unwrap() {
        base[k] = x.clone();
    }
    serde_json::from_value(base).unwrap()
}

/// The Focus Area group as the a1 II's definition holds it (made up): the screen's master record with its
/// rail (`option_tree`: Wide, Zone, Spot with its sizes -- "Spot" a rail entry, never a value label), a pane
/// member each for Zone and Spot, a sibling no pane claims, the AF Area Registration own row with two of the
/// records it stores under it, and a row alone. With `with_fields`, the master says "screen": true and the
/// members their "pane"; without, it is an old definition.
fn screen_rows(with_fields: bool) -> Vec<Vec<Setting>> {
    let mut master = json!({"key": "fa", "name": "Focus Area memory (horizontal)", "row": ["Focus Area"], "row_at": [14],
        "values": [[0, "Wide"], [1, "Zone"], [2, "Spot: S"], [3, "Spot: M"]],
        "option_tree": [{"label": "Wide", "value": 0}, {"label": "Zone", "value": 1},
                        {"label": "Spot", "options": [[2, "S"], [3, "M"]]}]});
    let mut zone = json!({"key": "zp", "name": "Zone position memory (grid index)", "row": ["Focus Area"], "row_at": [14]});
    let mut spot = json!({"key": "sp", "name": "Spot size memory (horizontal)", "row": ["Focus Area"], "row_at": [14]});
    if with_fields {
        master["screen"] = json!(true);
        zone["pane"] = json!("Zone");
        spot["pane"] = json!("Spot");
    }
    let kept = json!({"key": "rk", "name": "Focus Area remembered (horizontal)", "row": ["Focus Area"], "row_at": [14]});
    let reg = json!({"key": "ar", "name": "AF Area Registration", "row": ["AF Area Registration"], "row_at": [18],
                     "values": [[0, "Set 1"], [1, "Set 2"], [2, "Set 3"]]});
    let sub1 = json!({"key": "r1", "name": "Registered AF area: kind (horizontal)", "row": ["AF Area Registration"], "row_at": [18]});
    let sub2 = json!({"key": "r2", "name": "Registered AF area: area (horizontal)", "row": ["AF Area Registration"], "row_at": [18]});
    let other = json!({"key": "tr", "name": "Tracking", "row": ["Tracking"], "row_at": [20]});
    [master, zone, spot, kept, reg, sub1, sub2, other].into_iter().map(|v| vec![set(v)]).collect()
}

/// The two new optional fields deserialize with serde defaults: absent, no screen and no pane (every old
/// definition, and every setting of the shipped one until kit/definition_update.py --write writes them);
/// present, the flag and the rail entry's label. A wrong type is refused: "screen" is a flag, "pane" a
/// label, and an editor of an older crate shows neither rather than a false one.
#[test]
fn screen_and_pane_deserialize_with_defaults() {
    let base = json!({"area": "global", "id": 1, "tab": "Focus", "group": "Focus Area", "order": 46,
                      "in_sets": false, "scalar": true, "values": [],
                      "key": "fa", "name": "Focus Area", "row": ["Focus Area"], "row_at": [14]});
    let full = |extra: serde_json::Value| {
        let mut v = base.clone();
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    let plain: Setting = serde_json::from_value(full(json!({}))).unwrap();
    assert!(!plain.screen && plain.pane.is_none(), "absent: no screen, no pane");
    let s: Setting = serde_json::from_value(full(json!({"screen": true, "pane": "Spot"}))).unwrap();
    assert!(s.screen && s.pane.as_deref() == Some("Spot"));
    for bad in [json!({"screen": "yes"}), json!({"screen": null}), json!({"screen": 1}),
                json!({"pane": 3}), json!({"pane": true}), json!({"pane": null})] {
        assert!(serde_json::from_value::<Setting>(full(bad.clone())).is_err(), "{bad}: a wrong type is refused");
    }
}

/// The screen's row is one `Line::Screen` -- the master record's row, at the place the heading and the
/// records' lines had -- and the split view's two sections come from the row's settings: `screen_panes`,
/// one pane per rail entry of the master's `option_tree()` in the rail's order (empty panes included: the
/// rail is the tree's own), each holding the indexes of the rows whose first setting's pane names it; and
/// `also_kept`, the rows on the screen's camera row that no pane claims (the "Also kept on this screen (n)"
/// section), the master's own row left out -- the screen line is that row. `order` keeps the screen line
/// reachable, as it keeps every row. A pane label no rail entry bears is never lost: `also_kept` holds it.
/// A master whose `option_tree` does not fit its values has no rail to draw: the row lays out as today, and
/// the flag alone makes no screen (an old definition's Drive Mode has an `option_tree` too).
#[test]
fn a_screen_row_lays_out_as_one_split_view_line() {
    let rows = screen_rows(true);
    let lines = lay_out(&rows, &[], true);
    assert_eq!(lines, vec![
        Line::Screen { index: 0, depth: 0 },
        Line::Row { index: 4, depth: 0 }, Line::Row { index: 5, depth: 1 }, Line::Row { index: 6, depth: 1 },
        Line::Row { index: 7, depth: 0 },
    ]);
    assert_eq!(order(&lines), vec![0, 4, 5, 6, 7], "the screen line stays reachable");
    let panes = screen_panes(&rows[0][0], &rows);
    let named: Vec<(&str, Vec<usize>)> = panes.iter().map(|p| (p.label.as_str(), p.rows.clone())).collect();
    assert_eq!(named, vec![("Wide", vec![]), ("Zone", vec![1]), ("Spot", vec![2])]);
    assert_eq!(also_kept(&rows[0][0], &rows), vec![3]);
    // a pane label no rail entry bears: no pane holds it, the also-kept section does
    let mut stray = screen_rows(true);
    stray[3][0].pane = Some("Nowhere".to_string());
    assert_eq!(also_kept(&stray[0][0], &stray), vec![3]);
    assert_eq!(screen_panes(&stray[0][0], &stray).iter().map(|p| p.rows.len()).sum::<usize>(), 2);
    // no tree that fits the values, no rail: today's heading layout, no split view
    let mut no_tree = screen_rows(true);
    no_tree[0][0].option_tree = Vec::new();
    let lines = lay_out(&no_tree, &[], true);
    assert!(lines.iter().all(|l| !matches!(l, Line::Screen { .. })));
    assert_eq!(lines[0], Line::Heading { label: "Focus Area".into(), depth: 0, path: vec!["Focus Area".into()], at: vec![14] });
    assert!(screen_panes(&no_tree[0][0], &no_tree).is_empty() && also_kept(&no_tree[0][0], &no_tree).is_empty());
    // the flag alone makes no screen: without it, no split view whatever the tree
    let no_flag = screen_rows(false);
    assert!(lay_out(&no_flag, &[], true).iter().all(|l| !matches!(l, Line::Screen { .. })));
    assert!(screen_panes(&no_flag[0][0], &no_flag).is_empty() && also_kept(&no_flag[0][0], &no_flag).is_empty());
}

/// AF Area Registration (an own row with the records it stores under it) folds: `hidden` -- which folded a
/// `Line::Heading` alone before -- hides the deeper lines under an own `Line::Row` whose fold id is folded,
/// the id the row's own (`fold_id` of its labels and places), and `own_row_fold_id` says which lines a caret
/// folds: None for a screen line (its also-kept section is the view's own, folded by default), a sub-row,
/// and an own row alone.
#[test]
fn an_own_row_with_sub_rows_folds() {
    let rows = screen_rows(true);
    let lines = lay_out(&rows, &[], true);
    let caret = fold_id(&["AF Area Registration".into()], &[18]);
    assert_eq!(caret, vec!["AF Area Registration@18".to_string()]);
    assert_eq!(own_row_fold_id(&lines, &rows, 1).as_deref(), Some(caret.as_slice()));
    assert_eq!(own_row_fold_id(&lines, &rows, 0), None, "a screen line has no caret of its own");
    assert_eq!(own_row_fold_id(&lines, &rows, 2), None, "a sub-row is not the own row");
    assert_eq!(own_row_fold_id(&lines, &rows, 4), None, "an own row alone has nothing to fold");
    assert_eq!(hidden(&lines, &rows, |id| id == caret.as_slice()), vec![false, false, true, true, false]);
    assert_eq!(hidden(&lines, &rows, |_| false), vec![false; 5]);
}

/// In a mode's menu, an own row folds apart from the Stills row of the same labels: its fold id is led by
/// the mode's name, as a heading's is (`fold_id`'s rule).
#[test]
fn an_own_row_in_a_modes_menu_folds_apart_from_the_stills_row_of_the_same_label() {
    let mut rows = screen_rows(true);
    for i in [4, 5, 6] {
        rows[i][0].row_mode = Some("Movie".to_string());
    }
    let lines = lay_out(&rows, &[], true);
    let at = lines.iter().position(|l| matches!(l, Line::Row { index: 4, .. })).expect("the movie own row");
    assert!(matches!(lines[at - 1], Line::Mode(_)), "the mode's heading leads its rows");
    let id = own_row_fold_id(&lines, &rows, at).expect("the movie own row folds");
    assert_eq!(id, vec!["Movie".to_string(), "AF Area Registration@18".into()]);
    let stills = screen_rows(true);
    let stills_id = own_row_fold_id(&lay_out(&stills, &[], true), &stills, 1).unwrap();
    assert_ne!(id, stills_id, "two rows of one label fold apart");
    assert_eq!(hidden(&lines, &rows, |p| p == id.as_slice()), vec![false, false, false, false, true, true]);
}

/// The flat list, Search, Compare and the CSV export walk a group's rows and the definition's settings, not
/// the laid-out lines (pages/ and document/, the binary crate: their own tests hold them), so the split view
/// must lose no record to them: every row of the group stays reachable -- as a line (a screen line among
/// them, `order`), in a pane, or in the also-kept section -- and the new fields move none of the place and
/// row helpers those views read.
#[test]
fn the_split_view_loses_no_record_the_other_views_walk() {
    let rows = screen_rows(true);
    let lines = lay_out(&rows, &[], true);
    let mut reached: std::collections::BTreeSet<usize> = order(&lines).into_iter().collect();
    for p in screen_panes(&rows[0][0], &rows) {
        reached.extend(p.rows);
    }
    reached.extend(also_kept(&rows[0][0], &rows));
    assert_eq!(reached, (0..rows.len()).collect::<std::collections::BTreeSet<_>>(), "every row stays reachable");
    let zone = &rows[1][0];
    assert_eq!(camset_editor::menu_rows::camera_group(zone), "Focus Area");
    assert_eq!(camset_editor::menu_rows::camera_tab(zone), "Focus");
    assert_eq!(camset_editor::menu_rows::place_words(zone).as_deref(), Some("On the camera: Focus Area"));
    assert!(!camset_editor::menu_rows::is_own(zone));
    assert_eq!(camset_editor::menu_rows::drawn_row(&rows[4][0]), "AF Area Registration");
    // the settings themselves keep their unique internal keys and names (the flat list's and the exports')
    let keys: Vec<&str> = rows.iter().map(|r| r[0].key.as_str()).collect();
    assert_eq!(keys, vec!["fa", "zp", "sp", "rk", "ar", "r1", "r2", "tr"]);
}

/// The golden guard: a definition without the fields (every old definition, and the shipped a1 II one until
/// kit/definition_update.py --write writes them and the goldens are blessed) lays out exactly as today -- the
/// screen's row a heading with every record under it, the own row and its sub-rows as they were -- and
/// `hidden` folds headings there as it always did.
#[test]
fn a_definition_without_the_fields_lays_out_as_before() {
    let rows = screen_rows(false);
    let lines = lay_out(&rows, &[], true);
    assert_eq!(lines, vec![
        Line::Heading { label: "Focus Area".into(), depth: 0, path: vec!["Focus Area".into()], at: vec![14] },
        Line::Row { index: 0, depth: 1 }, Line::Row { index: 1, depth: 1 },
        Line::Row { index: 2, depth: 1 }, Line::Row { index: 3, depth: 1 },
        Line::Row { index: 4, depth: 0 }, Line::Row { index: 5, depth: 1 },
        Line::Row { index: 6, depth: 1 }, Line::Row { index: 7, depth: 0 },
    ]);
    assert_eq!(order(&lines), vec![0, 1, 2, 3, 4, 5, 6, 7]);
    let head = fold_id(&["Focus Area".into()], &[14]);
    assert_eq!(hidden(&lines, &rows, |id| id == head.as_slice()),
               vec![false, true, true, true, true, false, false, false, false]);
    let caret = fold_id(&["AF Area Registration".into()], &[18]);
    assert_eq!(hidden(&lines, &rows, |id| id == caret.as_slice()),
               vec![false, false, false, false, false, false, true, true, false]);
    assert_eq!(own_row_fold_id(&lines, &rows, 5).as_deref(), Some(caret.as_slice()));
}

//! The camera's menu rows a settings file does not hold (owner-approved design 2026-11-24, "show every camera
//! menu row, mark the non-file ones"), at the lib's seams:
//!
//! - `schema`: the definition's top-level "menu" array (schemas/definition.schema.json: the camera's top rows,
//!   {tab, group, label, order}, written by kit/writer/fromdata.py's menu_list) becomes read - a `MenuRow` per
//!   entry, `Schema.menu`, empty by serde default where a definition has none (every old one; the shipped a1 II
//!   definition has held the array all along, and the editor dropped it: "The editor does not read it.").
//! - `menu_rows`: in the camera layout, a menu row of the group no placed setting claims (none whose `row[0]` is
//!   its label) becomes a `Line::NoRecord { label, depth, at }` - the camera's own label (decision 0028), at the
//!   depth the row sits (0: the array holds top rows), `at` the menu row's `order`, which names the line uniquely.
//!   The line holds no row index: there is no setting behind it, so no value cell, no Compare arrows and no proof
//!   cell can attach to it, and `order` skips it - the views (the binary crate's pages/menu_view.rs, past this
//!   file's reach) draw it dimmed and static, with a "Camera only" chip and a hover, never editable, and never
//!   with the taken "View only" words (document/edits.rs: a record exists there that the editor will not
//!   change; here no record exists at all).
//! - the preference "Show rows the file does not hold" (on by default) toggles the lines: off - or a definition
//!   without the array - the group lays out exactly as before the design.
//!
//! Fixtures are made up (no owner value reaches a tracked file, decision 0016), in the shape of the a1 II's
//! Playback tab: Selection/Memo, where the rows the file does not hold (Protect, Rating, Clip Flag - the recon
//! found 63 unclaimed of the shipped definition's 262 menu rows) interleave the ones it does, and Edit, where
//! "Rotate" is claimed by a setting under it (a heading, not a row of its own). The twin of this file pins the
//! same layout in the kit's copy (kit/tests/test_no_record_rows.py, kit/camkit/menu_rows.py; decision 0028's
//! parity), which the proof viewer draws its menu with.
//!
//! Golden regeneration expectations (documented, never done from this file): once the Menu view passes the
//! definition's menu rows into the layout, the shipped a1 II definition - which holds 262 of them, 63 unclaimed -
//! renders no-record lines, and the golden menu file (editor/tests/data/menu_ILCE-1M2_fw4.00.json) changes shape,
//! written by `CAMSET_BLESS=1 cargo test the_default_menu_is_the_golden_one` (editor/src/pages/menu.rs);
//! kit/tests/test_menu_rows.py's golden comparison must then agree, so its golden_shape must pass the same menu
//! rows. Until the views do, both goldens stay green: `lay_out` without menu rows is exactly what it was
//! (`a_definition_without_a_menu_lays_out_exactly_as_before` below pins it at the lib).
//!
//! Run: CARGO_TARGET_DIR=<shared cache> cargo test --manifest-path editor/Cargo.toml --test no_record_rows

use camset_editor::menu_rows::{camera_group, camera_tab, lay_out, order, Line};
use camset_editor::schema::{MenuRow, Schema, Setting};
use serde_json::json;

/// A setting of the fixture: the base fields every definition holds, plus what a case gives.
fn set(v: serde_json::Value) -> Setting {
    let mut base = json!({"area": "global", "id": 1, "tab": "Playback", "group": "Selection/Memo", "order": 46,
                          "in_sets": false, "scalar": true, "values": []});
    for (k, x) in v.as_object().unwrap() {
        base[k] = x.clone();
    }
    serde_json::from_value(base).unwrap()
}

/// Selection/Memo as the fixture holds it: three rows the file holds - "Rating Set(Custom Key)" (its own
/// setting), "Voice Memo", "Voice Memo Play Vol." - one setting the definition places nowhere (under `More`),
/// and, in Edit, a setting under the "Rotate" top row (the row lays out as a heading). The `row_at` keys are
/// group positions with no numeric tie to the menu rows' global `order`: the merge is by the label sequence,
/// never by comparing the two numbers.
fn fixture_rows() -> Vec<Vec<Setting>> {
    [json!({"key": "rs", "name": "Rating Set(Custom Key)", "row": ["Rating Set(Custom Key)"], "row_at": [3]}),
     json!({"key": "vm", "name": "Voice Memo", "row": ["Voice Memo"], "row_at": [5]}),
     json!({"key": "vp", "name": "Voice Memo Play Vol.", "row": ["Voice Memo Play Vol."], "row_at": [6]}),
     json!({"key": "ml", "name": "Memo Length", "row": [], "row_at": []})]
        .into_iter().map(|v| vec![set(v)]).collect()
}

/// The group's menu rows as the definition's "menu" array holds them (made up, in the shipped array's shape and
/// with the a1 II's own labels and orders for the tab).
fn fixture_menu() -> Vec<MenuRow> {
    [json!({"tab": "Playback", "group": "Selection/Memo", "label": "Protect", "order": 151}),
     json!({"tab": "Playback", "group": "Selection/Memo", "label": "Rating", "order": 152}),
     json!({"tab": "Playback", "group": "Selection/Memo", "label": "Rating Set(Custom Key)", "order": 153}),
     json!({"tab": "Playback", "group": "Selection/Memo", "label": "Clip Flag", "order": 154}),
     json!({"tab": "Playback", "group": "Selection/Memo", "label": "Voice Memo", "order": 155}),
     json!({"tab": "Playback", "group": "Selection/Memo", "label": "Voice Memo Play Vol.", "order": 156})]
        .into_iter().map(|v| serde_json::from_value(v).unwrap()).collect()
}

/// A minimal definition JSON (a format-2 one, `DEFINITION_FORMAT`), with the "menu" array where `menu` is Some.
fn schema_json(menu: Option<serde_json::Value>) -> serde_json::Value {
    let mut v = json!({
        "definition_format": 2, "model": "ILCE-TEST", "tabs": ["Playback"],
        "layouts": [{"signature": "sig", "model": "ILCE-TEST", "firmware": "1.00"}],
        "settings": [{"key": "vm", "area": "global", "id": 1, "name": "Voice Memo", "tab": "Playback",
                      "group": "Selection/Memo", "order": 46, "in_sets": false, "scalar": true, "values": []}],
    });
    if let Some(m) = menu {
        v["menu"] = m;
    }
    v
}

/// `Schema` reads the definition's "menu" array: a `MenuRow` per entry, its four fields required (the JSON
/// schema's `required`), absent - every old definition, and `Schema::default()` - an empty list, so old
/// definitions deserialize unchanged. A row missing a field, or an `order` no number, is refused: a menu row
/// half read would draw a row the camera does not have.
#[test]
fn schema_reads_the_menu_array_and_defaults_to_none() {
    let with: Schema = serde_json::from_value(schema_json(Some(json!([
        {"tab": "Playback", "group": "Selection/Memo", "label": "Protect", "order": 151},
        {"tab": "Playback", "group": "Selection/Memo", "label": "Voice Memo", "order": 155},
    ])))).unwrap();
    assert_eq!(with.menu.len(), 2);
    assert_eq!((with.menu[0].tab.as_str(), with.menu[0].group.as_str(),
                with.menu[0].label.as_str(), with.menu[0].order),
               ("Playback", "Selection/Memo", "Protect", 151));
    assert_eq!(with.menu[1].label, "Voice Memo");

    let without: Schema = serde_json::from_value(schema_json(None)).unwrap();
    assert!(without.menu.is_empty(), "a definition without the array: no menu rows, nothing else changed");
    assert_eq!(without.settings.len(), 1);
    assert!(Schema::default().menu.is_empty());

    for bad in [json!([{"tab": "Playback", "group": "Selection/Memo", "order": 151}]),          // no label
                json!([{"tab": "Playback", "group": "Selection/Memo", "label": "Protect", "order": "151"}]),
                json!([{"group": "Selection/Memo", "label": "Protect", "order": 151}]),
                json!({"tab": "Playback"})] {
        assert!(serde_json::from_value::<Schema>(schema_json(Some(bad.clone()))).is_err(),
                "{bad}: a menu row that does not hold the four fields is refused");
    }
}

/// The group's menu rows no placed setting claims (none whose `row[0]` is the label) lay out as
/// `Line::NoRecord` - the camera's own label, depth 0 (the array holds top rows), `at` the menu row's `order` -
/// in the camera's order, interleaved with the rows the file holds, which stay exactly where they were. The
/// line holds no row index: `order` skips it, so no value, no Compare arrows and no proof attach to it, and the
/// views that walk rows by index (Compare, the exports, the flat list) never reach it.
#[test]
fn unclaimed_menu_rows_lay_out_as_no_record_lines() {
    let rows = fixture_rows();
    let lines = lay_out(&rows, &fixture_menu(), true);
    let nr = |label: &str, at: i64| Line::NoRecord { label: label.to_string(), depth: 0, at };
    assert_eq!(lines, vec![
        nr("Protect", 151),
        nr("Rating", 152),
        Line::Row { index: 0, depth: 0 },          // Rating Set(Custom Key): the file holds it
        nr("Clip Flag", 154),
        Line::Row { index: 1, depth: 0 },          // Voice Memo
        Line::Row { index: 2, depth: 0 },          // Voice Memo Play Vol.
        Line::More, Line::Row { index: 3, depth: 0 },
    ]);
    assert_eq!(order(&lines), vec![0, 1, 2, 3], "a no-record line holds no row index");
}

/// A menu row is claimed by any placed setting whose `row[0]` is its label - one under it too, where the row
/// lays out as a heading with its settings below (Edit's "Rotate", claimed by "Rotate Angle" on
/// ["Rotate", "Angle"]): no no-record line for it, its heading and rows unchanged, and its unclaimed
/// neighbours (Crop, Copy) around them.
#[test]
fn a_menu_row_claimed_by_a_heading_is_no_no_record_line() {
    let rows = vec![vec![set(json!({"key": "ra", "name": "Rotate Angle", "tab": "Playback", "group": "Edit",
                                    "row": ["Rotate", "Angle"], "row_at": [2, 0]}))]];
    let menu: Vec<MenuRow> = [json!({"tab": "Playback", "group": "Edit", "label": "Crop", "order": 162}),
                              json!({"tab": "Playback", "group": "Edit", "label": "Rotate", "order": 163}),
                              json!({"tab": "Playback", "group": "Edit", "label": "Copy", "order": 164})]
        .into_iter().map(|v| serde_json::from_value(v).unwrap()).collect();
    assert_eq!(lay_out(&rows, &menu, true), vec![
        Line::NoRecord { label: "Crop".into(), depth: 0, at: 162 },
        Line::Heading { label: "Rotate".into(), depth: 0, path: vec!["Rotate".into()], at: vec![2] },
        Line::Row { index: 0, depth: 1 },
        Line::NoRecord { label: "Copy".into(), depth: 0, at: 164 },
    ]);
}

/// The preference "Show rows the file does not hold" off: the group lays out exactly as before the design - no
/// `Line::NoRecord` anywhere, every other line as it was. (The preference itself lives in the binary crate's
/// `Prefs`, past this file's reach; the lib's seam is the flag.)
#[test]
fn the_preference_off_hides_the_no_record_lines() {
    let rows = fixture_rows();
    let before = vec![
        Line::Row { index: 0, depth: 0 }, Line::Row { index: 1, depth: 0 }, Line::Row { index: 2, depth: 0 },
        Line::More, Line::Row { index: 3, depth: 0 },
    ];
    assert_eq!(lay_out(&rows, &fixture_menu(), false), before);
}

/// The golden guard: no menu rows - an empty slice (a definition without the "menu" array: every old one, and
/// every caller today) - and `lay_out` is exactly what it was before the design: the same lines, no
/// `Line::NoRecord`, and the shipped a1 II Menu golden needs no bless until the views pass menu rows.
#[test]
fn a_definition_without_a_menu_lays_out_exactly_as_before() {
    let rows = fixture_rows();
    assert_eq!(lay_out(&rows, &[], true), vec![
        Line::Row { index: 0, depth: 0 }, Line::Row { index: 1, depth: 0 }, Line::Row { index: 2, depth: 0 },
        Line::More, Line::Row { index: 3, depth: 0 },
    ]);
    assert_eq!(lay_out(&rows, &[], false), lay_out(&rows, &[], true));
    assert!(lay_out(&rows, &[], true).iter().all(|l| !matches!(l, Line::NoRecord { .. })));
}

/// Grounded on the shipped definition (editor/definitions/ILCE-1M2_fw4.00.json, read whole through
/// `Schema::from_file`): its "menu" array parses - every row's tab one of the definition's - and it holds rows
/// no setting claims (the recon found 63 of the 262: Format, Voice Memo, Protect, Rating, Delete, Crop, the
/// network-identity rows...), so the feature has work to do on the one definition the editor ships. The oracle
/// is the definition's own data - each placed setting's `row[0]` under its camera tab and group
/// (`menu_rows::camera_tab`, `camera_group`) - not the layout's internals.
#[test]
fn the_shipped_definition_holds_rows_the_file_does_not() {
    let path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/definitions/ILCE-1M2_fw4.00.json"));
    let sc = Schema::from_file(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(!sc.menu.is_empty(), "the shipped definition lists the camera's menu rows");
    assert!(sc.menu.iter().all(|m| sc.tabs.contains(&m.tab)), "every menu row is in a tab of the definition");
    let mut tops = std::collections::HashSet::new();
    for s in sc.settings.iter().filter(|s| s.placed()) {
        tops.insert((camera_tab(s).to_string(), camera_group(s).to_string(), s.row[0].clone()));
    }
    let unclaimed: Vec<&MenuRow> = sc.menu.iter()
        .filter(|m| !tops.contains(&(m.tab.clone(), m.group.clone(), m.label.clone())))
        .collect();
    assert!(!unclaimed.is_empty(), "the camera's menu has rows a settings file does not hold");
    assert!(unclaimed.iter().any(|m| m.tab == "Playback"), "Playback holds some (Voice Memo, Protect, ...)");
}

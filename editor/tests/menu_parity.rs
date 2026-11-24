//! Menu-parity acceptance tests: the leaf labels of the camera-layout tree (fix E).
//!
//! In the camera-layout view a leaf that is a row of the camera's menu must be titled as the camera
//! draws it - the row's last label with its icon words (`menu_rows::with_words`), "Tracking Shift Range"
//! for the row the definition names "Subject Recognition Person Tracking Subject Shift Range" - while
//! the flat list, Search, Compare and the exports keep the unique internal `Setting.name`. The seam is
//! `menu_rows::leaf_label`: one label helper every consumer of the layout (the window's Menu, the web
//! page, the kit's copy in camkit/menu_rows.py) draws its leaves from, so the leaf label is worked out
//! once, beside `lay_out`, and not in each view. A leaf that is no row of the camera's own (a sub-choice
//! nested under its owner's option, a setting the definition does not place) keeps the internal name:
//! the camera's row[-1] there is the owner's row, not the leaf's label.
//!
//! Run: CARGO_TARGET_DIR=<shared cache> cargo test --manifest-path editor/Cargo.toml --test menu_parity

use camset_editor::{menu_rows, schema::Setting};

/// A setting as the editor's own tests make one (editor/src/menu_rows.rs, `s`).
fn s(key: &str, name: &str, row: &[&str], at: &[i64], under: Option<&str>, values: &[&str]) -> Setting {
    let mut v = serde_json::json!({
        "area": "global", "id": 1, "tab": "Shooting", "group": "Drive Mode", "order": 46,
        "in_sets": false, "scalar": true,
        "values": values.iter().enumerate().map(|(i, l)| serde_json::json!([i, l])).collect::<Vec<_>>(),
    });
    for (k, x) in [("key", serde_json::json!(key)), ("name", serde_json::json!(name)),
                   ("row", serde_json::json!(row)), ("row_at", serde_json::json!(at)),
                   ("under_option", serde_json::json!(under))] {
        v[k] = x;
    }
    serde_json::from_value(v).unwrap()
}

/// The leaf of a row the camera lists alone is the camera's own label for it, not the internal name:
/// "Tracking Shift Range" for the Focus row the definition keeps as "Subject Recognition Person
/// Tracking Subject Shift Range", with its icon words where the camera tells such rows apart by an
/// icon alone ("Custom Key/Dial Set. (Still)").
#[test]
fn a_leaf_alone_on_a_row_of_the_camera_is_titled_as_the_camera_draws_it() {
    let tracking = s("global:0x103a", "Subject Recognition Person Tracking Subject Shift Range",
                     &["Recognition Target", "Auto", "Human", "Tracking Shift Range"], &[27, 0, 0, 0], None, &[]);
    assert_eq!(menu_rows::leaf_label(&tracking), "Tracking Shift Range");

    let mut key = s("global:0x040f", "Custom Key (Still): Custom Button 1", &["Custom Key/Dial Set."], &[5], None, &[]);
    key.row_icons = vec![Some("Still".into())];
    assert_eq!(menu_rows::leaf_label(&key), "Custom Key/Dial Set. (Still)");
}

/// A leaf that is no row of the camera's own keeps the internal name: a sub-choice the tree nests under
/// its owner's option (the camera's row[-1] is the owner's row, "Drive Mode", not the leaf's label), and
/// a setting the definition places nowhere (no row to draw).
#[test]
fn a_leaf_that_is_no_row_of_the_camera_keeps_the_internal_name() {
    let sub = s("c", "Speed", &["Drive Mode"], &[26], Some("Continuous Shooting"), &["Hi", "Lo"]);
    assert_eq!(menu_rows::leaf_label(&sub), "Speed");
    let unplaced = s("a", "Unplaced", &[], &[], None, &[]);
    assert_eq!(menu_rows::leaf_label(&unplaced), "Unplaced");
}

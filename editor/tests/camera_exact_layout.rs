//! The "As on the camera" view shows each group as the camera lists it: a FLUSH list of the group's top-level
//! items, and a row that opens a submenu is ONE navigable row whose settings live on a separate page - not
//! inline-nested (indented) under it. Owner-approved full camera-exact redesign (2026-11-25), after the visual
//! check found Color/Tone holding 364 lines (every Picture Profile parameter nested inline) where the camera
//! shows four rows, and AF/MF showing Preset Focus/Zoom expanded into nine indented rows where the camera shows
//! one. These tests pin the camera's own per-group rows (the gap the earlier tests missed), grounded on the
//! golden Menu the editor writes (editor/tests/data/menu_ILCE-1M2_fw4.00.json) and the Help Guide oracle.

use serde_json::Value;

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn golden() -> Value {
    let path = root().join("tests").join("data").join("menu_ILCE-1M2_fw4.00.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The groups of one camera menu's tab entry in the golden: (name, family?, lines).
fn groups(menu: &str, tab: &str) -> Vec<(String, bool, Value)> {
    let g = golden();
    let block = g["menus"].as_array().unwrap().iter().find(|m| m["menu"] == menu)
        .unwrap_or_else(|| panic!("no menu {menu:?}"));
    let entry = block["entries"].as_array().unwrap().iter().find(|e| e["entry"] == tab)
        .unwrap_or_else(|| panic!("{menu} has no {tab} entry"));
    entry["groups"].as_array().unwrap().iter()
        .map(|x| (x["group"].as_str().unwrap().to_string(), x["family"].as_bool().unwrap_or(false), x.clone()))
        .collect()
}

/// Every record key a group's row lines hold (linked copies included). Headings/screens carry no key here.
fn row_keys(group: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for l in group["lines"].as_array().unwrap() {
        if l[0] == "row" {
            out.extend(l[1].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_string()));
        }
    }
    out
}

/// The labels of a group's top-level (depth 0) lines, in order - what the camera lists flush in that group.
fn top_labels(group: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for l in group["lines"].as_array().unwrap() {
        let depth = match l[0].as_str().unwrap() {
            "heading" => l[2].as_i64().unwrap(),
            "row" | "screen" => l[2].as_i64().unwrap(),
            "no_record" => l[2].as_i64().unwrap(),
            _ => continue,
        };
        if depth != 0 { continue; }
        let label = match l[0].as_str().unwrap() {
            "heading" | "no_record" => l[1].as_str().unwrap().to_string(),
            // a row's drawn label is its first record's row[0]; the golden row holds keys, so use the heading
            // label only - rows are checked by key elsewhere
            _ => continue,
        };
        out.push(label);
    }
    out
}

/// Color/Tone in the Stills menu is the camera's four flush rows - D-Range Optimizer, Creative Look, Picture
/// Profile, Soft Skin Effect - and NONE of the Picture Profile / Creative Look parameters: those live on the
/// page the picker row opens, not inline in Color/Tone.
#[test]
#[ignore = "pending the camera-exact drill-down redesign: the camera view must show one flush level per group, submenu openers drilling to a separate page (owner-approved 2026-11-25)"]
fn color_tone_is_the_cameras_four_rows_not_the_profile_parameters() {
    let gs = groups("Still", "Exposure/Color");
    let ct = gs.iter().find(|(n, f, _)| n == "Color/Tone" && !f).expect("Color/Tone group");
    let keys = row_keys(&ct.2);
    for picker in ["global:0x036f", "global:0x0371", "global:0x0053", "global:0x0375"] {
        assert!(keys.iter().any(|k| k == picker), "Color/Tone holds the picker row {picker}");
    }
    // no Picture Profile parameter (Black Level 0x04e9, Black Gamma 0x056d, Knee 0x05f1, Detail 0x098d, ...) is a
    // line of Color/Tone - they are on the Picture Profile page
    for param in ["global:0x04e9[0]", "global:0x056d[0]", "global:0x05f1[0]", "global:0x098d[0]", "global:0x04e9[1]"] {
        assert!(!keys.iter().any(|k| k == param), "Color/Tone must not inline the profile parameter {param}");
    }
    // the unplaced family records (Base Look copies) are not dumped into Color/Tone either
    assert!(!keys.iter().any(|k| k.starts_with("global:0x0cbe")), "Color/Tone must not dump the Base Look copies");
    // exactly the four picker rows, no more (movie adds Select LUT / Manage User LUTs, checked separately)
    assert_eq!(keys.len(), 4, "Color/Tone (Stills) is exactly the camera's four rows, got {keys:?}");
}

/// AF/MF lists Preset Focus/Zoom as ONE navigable row; its nine settings are on its page, not inline lines of
/// AF/MF (the "1 space" indents the owner saw).
#[test]
#[ignore = "pending the camera-exact drill-down redesign: Preset Focus/Zoom is one navigable row, its settings on its page (owner-approved 2026-11-25)"]
fn af_mf_preset_focus_zoom_is_one_row_not_nine_inline() {
    let gs = groups("Still", "Focus");
    let af = gs.iter().find(|(n, f, _)| n == "AF/MF" && !f).expect("AF/MF group");
    let keys = row_keys(&af.2);
    for child in ["global:0x167c", "global:0x16a1", "global:0x1682", "global:0x1688", "global:0x168e"] {
        assert!(!keys.iter().any(|k| k == child), "AF/MF must not inline the Preset Focus/Zoom setting {child}");
    }
    // Focus Mode (0x037b) and Aperture Drive in AF (0x0389) are flush rows of AF/MF
    assert!(keys.iter().any(|k| k == "global:0x037b"), "AF/MF holds Focus Mode");
    assert!(keys.iter().any(|k| k == "global:0x0389"), "AF/MF holds Aperture Drive in AF");
}

/// No camera-view group inline-nests a submenu's rows: every group's row lines are its top-level items only.
/// Concretely the Picture Profile pages (PP1..PP11) are not groups of the Exposure/Color tab, and no family table
/// is hoisted into it.
#[test]
fn exposure_color_has_no_profile_page_groups_or_family_table() {
    let gs = groups("Still", "Exposure/Color");
    let names: Vec<&str> = gs.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(names, ["Exposure", "Exposure Comp.", "Metering", "Flash", "White Balance", "Color/Tone", "Zebra Display"],
        "the camera's seven groups, no family table and no group per profile");
    assert!(!gs.iter().any(|(_, f, _)| *f), "no family table hoisted into the camera view");
}
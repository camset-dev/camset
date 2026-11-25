//! The Exposure/Color tab as the camera draws it (owner-approved 2026-11-24: "the camera's 7 groups, no
//! duplication of the Picture Profile / Creative Look families").
//!
//! The camera's own menu (data/ILCE-1M2_fw4.00/help_guide_menu_ILCE-1M2_fw4.00.jsonl, read off the body's
//! Help Guide) gives the tab seven groups - Exposure, Exposure Comp., Metering, Flash, White Balance,
//! Color/Tone, Zebra Display - and Color/Tone the rows D-Range Optimizer, Creative Look, Picture Profile,
//! Select LUT, Manage User LUTs and Soft Skin Effect. A profile's or look's parameters are reached by
//! OPENING the Picture Profile or Creative Look row, not by a group of the tab: they are no groups of the
//! camera's own, so the Menu shows none for them.
//!
//! Before this design the camera layout showed each of them three times over: the family's side-by-side
//! table (`camera.families`, `App::pp_table`) pinned above the camera's groups, the picker's row under
//! Color/Tone, and one hoisted group per profile the definition places ("Picture Profile PP1" ... "PP11"),
//! because `App::groups_of` kept a family group that holds settings on a page an option opens
//! (`Setting::on_page`) as a group of its own. Now the camera layout holds the camera's groups alone:
//!
//! - a family's settings the definition places sit in the group of the row whose option opens them
//!   (`App::layout_group`, `menu_rows::opener_group`: Color/Tone for a profile's and a look's parameters),
//!   and `menu_rows::lay_out` nests them under that row as foldable headings - the mechanism an own row of
//!   the camera's menu with the records under it already uses (AF Area Registration,
//!   `menu_rows::own_row_fold_id`), which is what a profile's page is: rows under the row that opens them.
//!   A look's parameters stay the choices beside their row's option (`menu_rows::sub_choices`), as the
//!   camera draws them, and are no rows of their own (`menu_rows::beside_owner`).
//! - a family's settings the definition places on no row of the camera (PP7-PP9, which the a1 II's menu does not
//!   offer, and the copies a camera keeps of a look's Base Look beside the record in use) join the same group,
//!   under "More settings in this group" (`App::family_home`), so that no record of a family leaves the Menu's
//!   reach and the entry for what the camera's menus do not hold stays the same in every menu.
//! - the family's table stays where a table is the only way to read it: the flat list, and Expert mode
//!   (`App::family_table`). As on the camera it would show every parameter a second time.
//!
//! The seams past this file's reach (the bin's `App::tab_groups`, its Expert mode and its flat list) are
//! pinned where they live: editor/src/pages/detail.rs's `family_tests` (the table in the flat list and in
//! Expert mode, the parameters beside their option, a jump to one of them) and the golden Menu
//! (editor/tests/data/menu_ILCE-1M2_fw4.00.json), which this file reads and holds to the camera's own menu.
//!
//! Run: CARGO_TARGET_DIR=<shared cache> cargo test --manifest-path editor/Cargo.toml --test exposure_color_layout

use camset_editor::menu_rows::{beside_owner, camera_group, is_own, lay_out, opener_group, row_of, sub_choices, Line};
use camset_editor::schema::{Schema, Setting};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The tab this design is about, and the group its picker rows are in.
const TAB: &str = "Exposure/Color";
const PICKER_GROUP: &str = "Color/Tone";

/// The camera's own words for its three menus' modes (the definition's `camera.menus[].hover` names them:
/// "still image shooting", "movie shooting", "slow & quick motion"), as the Help Guide's `modes` spells them.
const MODE_WORDS: [(&str, &str); 3] = [("Still", "still image"), ("Movie", "movie"), ("S&Q", "slow&quick motion")];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// The definition the editor ships (editor/definitions/ILCE-1M2_fw4.00.json), read whole.
fn definition() -> Schema {
    let path = root().join("definitions").join("ILCE-1M2_fw4.00.json");
    Schema::from_file(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The golden Menu the editor's own test writes (editor/src/pages/menu.rs, `golden_entries`), one block per
/// camera menu: {"definition", "menus": [{"menu", "mode", "entries": [{"entry", "groups": [...]}]}]}.
fn golden() -> serde_json::Value {
    let path = root().join("tests").join("data").join("menu_ILCE-1M2_fw4.00.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The camera's own groups of the tab, in its order, from the Help Guide the kit read off the body
/// (data/ILCE-1M2_fw4.00/help_guide_menu_ILCE-1M2_fw4.00.jsonl: {tab, group, item, modes}), for the modes
/// of the camera menu `menu`. The oracle this design is held to: not the layout's own output.
fn oracle_groups(menu: &str) -> Vec<String> {
    let word = MODE_WORDS.iter().find(|(m, _)| *m == menu).map(|(_, w)| *w)
        .unwrap_or_else(|| panic!("no Help Guide modes for the camera menu {menu:?}"));
    let path = root().join("..").join("data").join("ILCE-1M2_fw4.00").join("help_guide_menu_ILCE-1M2_fw4.00.jsonl");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut out: Vec<String> = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let modes = v["modes"].as_str().unwrap_or_default();
        if v["tab"] == TAB && modes.split(',').map(str::trim).any(|m| m == word) {
            let g = v["group"].as_str().unwrap().to_string();
            if !out.contains(&g) {
                out.push(g);
            }
        }
    }
    out
}

/// The tab's groups of one camera menu's golden block, and whether each is a family's table.
fn golden_groups(menu: &str) -> Vec<(String, bool, serde_json::Value)> {
    let g = golden();
    let block = g["menus"].as_array().unwrap().iter().find(|m| m["menu"] == menu)
        .unwrap_or_else(|| panic!("the golden holds no menu {menu:?}"));
    let entry = block["entries"].as_array().unwrap().iter().find(|e| e["entry"] == TAB)
        .unwrap_or_else(|| panic!("the golden's {menu} menu holds no {TAB} entry"));
    entry["groups"].as_array().unwrap().iter()
        .map(|x| (x["group"].as_str().unwrap().to_string(), x["family"].as_bool().unwrap(), x.clone()))
        .collect()
}

/// The keys of every row a group's lines hold (a row's linked records, and a family's table's cells).
fn keys_of(group: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    if group["family"].as_bool().unwrap_or(false) {
        out.extend(group["keys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_string()));
        return out;
    }
    for l in group["lines"].as_array().unwrap() {
        if l[0] == "row" {
            out.extend(l[1].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_string()));
        }
    }
    out
}

/// One row per setting of the definition's `groups`, the copies the camera keeps per shooting mode left out
/// (which record a menu shows is `App::listed`'s, past this file's reach): what a group's rows are, so that
/// `lay_out` can be held to the definition's own places.
fn rows_of(sc: &Schema, groups: &[&str]) -> Vec<Vec<Setting>> {
    sc.settings.iter()
        .filter(|s| s.tab == TAB && groups.contains(&s.group.as_str()))
        .filter(|s| s.copy_of.is_none() && s.row_mode.is_none())
        .map(|s| vec![s.clone()]).collect()
}

/// The camera layout of the tab is the camera's own menu: for every camera menu the definition lists, its
/// groups are exactly the ones the Help Guide gives that menu (seven for Still, six for Movie and S&Q, which
/// have no Flash), in the camera's order - no family's table among them and no group per profile or look.
#[test]
fn the_camera_view_holds_exactly_the_groups_the_camera_has() {
    let oracle = oracle_groups("Still");
    assert_eq!(oracle, ["Exposure", "Exposure Comp.", "Metering", "Flash", "White Balance", "Color/Tone", "Zebra Display"],
        "the Help Guide's own groups of the tab, which this test is the guard for");
    for (menu, _) in MODE_WORDS {
        let groups = golden_groups(menu);
        assert!(groups.iter().all(|(_, family, _)| !family), "{menu}: a family's table is no group of the camera's menu");
        assert!(groups.iter().all(|(n, _, _)| !n.starts_with("Picture Profile") && !n.starts_with("Creative Look")),
            "{menu}: a profile's or look's parameters are no group of their own: {:?}", groups.iter().map(|(n, _, _)| n).collect::<Vec<_>>());
        assert_eq!(groups.iter().map(|(n, _, _)| n.as_str()).collect::<Vec<_>>(), oracle_groups(menu),
            "{menu}: the tab's groups are the camera's own, in its order");
    }
}

/// Color/Tone holds the camera's own rows - among them the Picture Profile and Creative Look rows, which
/// open the profiles' and looks' parameters - and no picker row is listed twice for the family's sake.
#[test]
fn color_tone_holds_the_rows_that_open_the_parameters() {
    let sc = definition();
    // the camera's own rows of the group: placed, named as the row, no option above them (`menu_rows::is_own`)
    let pickers: Vec<&Setting> = sc.settings.iter().filter(|s| s.tab == TAB && s.group == PICKER_GROUP && is_own(s)).collect();
    let names: Vec<&str> = pickers.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"Picture Profile") && names.contains(&"Creative Look") && names.contains(&"Soft Skin Effect"),
        "the definition places the rows the parameters are reached by: {names:?}");
    for (menu, _) in MODE_WORDS {
        let groups = golden_groups(menu);
        let (_, _, color) = groups.iter().find(|(n, _, _)| n == PICKER_GROUP).unwrap_or_else(|| panic!("{menu}: no {PICKER_GROUP}"));
        let lines = color["lines"].as_array().unwrap();
        // the places of the group's top rows as that menu drew them: a row the camera keeps a copy of per
        // shooting mode shows that menu's copy, so the place names the row, never the record
        let top: Vec<Vec<i64>> = lines.iter().filter(|l| l[0] == "row" && l[2] == 0)
            .map(|l| l[1].as_array().unwrap().iter()
                .filter_map(|k| sc.settings.iter().find(|s| s.key == k.as_str().unwrap()))
                .flat_map(|s| s.row_at.clone()).collect())
            .collect();
        for p in pickers.iter().filter(|s| s.row_mode.is_none() || menu != "Still") {
            assert!(top.contains(&p.row_at),
                "{menu}: the camera's row {} is no top row of {PICKER_GROUP}: {top:?}", p.name);
        }
    }
}

/// A profile's parameters stay reachable where the camera puts them: under the Picture Profile row, their
/// profile's option as the heading over them (`lay_out` nesting the page under the row that opens it). Every
/// record of PP1 is a row of Color/Tone, and none of them is listed a second time anywhere in the tab.
#[test]
fn the_parameters_are_reachable_under_the_row_that_opens_them() {
    let sc = definition();
    let picker = sc.settings.iter()
        .find(|s| s.name == "Picture Profile" && s.group == PICKER_GROUP && s.copy_of.is_none())
        .expect("the row whose option opens a profile's page");
    let pp1: Vec<&Setting> = sc.settings.iter().filter(|s| s.group == "Picture Profile PP1").collect();
    assert!(pp1.len() >= 25 && pp1.iter().all(|s| s.placed()), "the definition places every parameter of PP1");
    // the parameters, not the records: one the camera keeps a copy of per shooting mode is one row, whichever
    // record the menu shows (`menu_rows::row_of`)
    let params: HashSet<String> = pp1.iter().map(|s| row_of(s)).collect();
    assert_eq!(params.len(), 25, "PP1's parameters: {params:?}");
    let groups = golden_groups("Still");
    let (_, _, color) = groups.iter().find(|(n, _, _)| n == PICKER_GROUP).expect("Color/Tone");
    let lines = color["lines"].as_array().unwrap();
    let at = lines.iter().position(|l| l[0] == "row" && l[2] == 0 && l[1].as_array().unwrap().iter()
            .any(|k| sc.settings.iter().any(|s| s.key == k.as_str().unwrap() && s.row_at == picker.row_at)))
        .unwrap_or_else(|| panic!("the Picture Profile row is no top row of Color/Tone: {lines:?}"));
    // the lines under that row, up to the group's next top row: the profiles' pages
    let under: Vec<&serde_json::Value> = lines[at + 1..].iter().take_while(|l| !(l[0] == "row" && l[2] == 0)).collect();
    assert!(under.first().is_some_and(|l| l[0] == "heading" && l[1] == "PP1" && l[2] == 1),
        "PP1's page is under the row that opens it: {:?}", under.first());
    // every parameter of PP1 is a row under it, deeper than the group's own rows
    let drawn: HashSet<String> = under.iter().filter(|l| l[0] == "row" && l[2].as_u64().unwrap_or(0) >= 2)
        .flat_map(|l| l[1].as_array().unwrap().iter())
        .filter_map(|k| sc.settings.iter().find(|s| s.key == k.as_str().unwrap()))
        .map(row_of).collect();
    assert!(params.is_subset(&drawn), "PP1's parameters are rows under its row: {} of {}", drawn.len(), params.len());
    // a profile's page keeps its own sub-headings, under the profile's
    let heads: Vec<(String, u64)> = under.iter().filter(|l| l[0] == "heading")
        .map(|l| (l[1].as_str().unwrap().to_string(), l[2].as_u64().unwrap())).collect();
    for want in ["Black Gamma", "Knee", "Color Depth", "Detail"] {
        assert!(heads.iter().any(|(h, d)| h == want && *d == 2), "PP1's page keeps its {want} heading: {heads:?}");
    }
    // nothing in the tab is listed twice, in any menu: the family's table beside a group per profile is what
    // doubled them
    for (menu, _) in MODE_WORDS {
        let mut seen: HashSet<String> = HashSet::new();
        for (name, _, g) in golden_groups(menu) {
            for k in keys_of(&g) {
                assert!(seen.insert(k), "{menu}: {name} lists a record twice");
            }
        }
    }
}

/// A look's parameters are the choices beside the Creative Look row's option, as the camera draws them: no
/// rows of their own in the group, and the row's own sub-choices, which its detail panel lists beside it.
#[test]
fn a_looks_parameters_stay_beside_its_rows_option() {
    let sc = definition();
    let rows = rows_of(&sc, &[PICKER_GROUP, "Creative Look ST"]);
    let firsts: Vec<&Setting> = rows.iter().map(|r| &r[0]).collect();
    let own = firsts.iter().find(|s| s.name == "Creative Look").expect("the Creative Look row");
    let params: Vec<&Setting> = sc.settings.iter()
        .filter(|s| s.group == "Creative Look ST" && s.placed() && s.copy_of.is_none()).collect();
    assert!(params.len() >= 7, "the definition places the parameters of a look");
    assert!(params.iter().all(|p| beside_owner(firsts.iter().copied(), p).is_some_and(|o| o.key == own.key)),
        "a look's parameter is no row of its own: its row's option holds it");
    let beside: Vec<String> = sub_choices(own, firsts.iter().copied()).into_iter().map(|(s, o)| { assert_eq!(o, "ST(Standard)"); s.key.clone() }).collect();
    assert!(params.iter().all(|p| beside.contains(&p.key)), "the row offers every parameter of the look beside its option");
    let lines = lay_out(&rows, &[], true);
    let drawn: HashSet<usize> = lines.iter().filter_map(|l| match l { Line::Row { index, .. } => Some(*index), _ => None }).collect();
    let at = |k: &str| rows.iter().position(|r| r[0].key == k).unwrap_or(usize::MAX);
    assert!(params.iter().all(|p| !drawn.contains(&at(&p.key))), "a parameter is no line of the group: {lines:?}");
    assert!(drawn.contains(&at(&own.key)), "the row that offers them is a line of it: {lines:?}");
}

/// The mechanism at the lib's seam, on the definition's own places: a page an option opens nests under its
/// owner's row where the group holds that row (Picture Profile's parameters, Zebra Level's Custom boxes),
/// and a group that is the page alone still lays the page's rows out flat, as it did before this design.
#[test]
fn a_page_nests_under_its_owners_row_and_stays_flat_alone() {
    let sc = definition();
    let rows = rows_of(&sc, &[PICKER_GROUP, "Picture Profile PP1"]);
    let lines = lay_out(&rows, &[], true);
    let head = |l: &Line| matches!(l, Line::Heading { label, .. } if label == "PP1");
    let at = lines.iter().position(|l| matches!(l, Line::Row { index, depth: 0 } if rows[*index][0].name == "Picture Profile"))
        .expect("the row that opens the page");
    assert!(lines[at + 1..].iter().take_while(|l| !matches!(l, Line::Row { depth: 0, .. })).any(head),
        "the page's option is a heading under its owner's row: {lines:?}");
    let depth_of = |want: &str| lines.iter().find_map(|l| match l {
        Line::Heading { label, depth, .. } if label == want => Some(*depth), _ => None });
    assert_eq!(depth_of("PP1"), Some(1), "under the row that opens it");
    assert_eq!(depth_of("Black Gamma"), Some(2), "the page's own heading under the profile's");
    // the page alone, as a group that is only the page an option opens: its rows flat, no "PP1" of its own
    let alone = rows_of(&sc, &["Picture Profile PP1"]);
    let flat = lay_out(&alone, &[], true);
    assert!(!flat.iter().any(head), "a group that is the page alone has no heading for its option: {flat:?}");
    assert!(flat.iter().all(|l| !matches!(l, Line::Row { depth, .. } if *depth > 2)), "the page's own depths: {flat:?}");
    // the same for the boxes of Zebra Level's Custom 1: a page an option of a row of the camera's own group
    // opens, in a group that holds that row (today the boxes sit beside it, at the group's own depth)
    let zebra = rows_of(&sc, &["Zebra Display"]);
    let zl = lay_out(&zebra, &[], true);
    let level = zl.iter().position(|l| matches!(l, Line::Row { index, depth: 0 } if zebra[*index][0].name == "Zebra Level"))
        .expect("the Zebra Level row");
    assert!(matches!(zl.get(level + 1), Some(Line::Heading { label, depth: 1, .. }) if label == "Custom 1"),
        "the boxes of its Custom 1 page are under the Zebra Level row: {zl:?}");
}

/// `menu_rows::opener_group`: the camera group of the row whose option opens a page, which is where a
/// family's settings sit as on the camera; none for a setting on no page (a look's parameter, which the
/// definition places on the look's row itself, carries its group as `row_group`).
#[test]
fn the_group_that_opens_a_page_is_its_rows_own() {
    let sc = definition();
    let all = || sc.settings.iter();
    let pp = sc.settings.iter().find(|s| s.group == "Picture Profile PP1" && s.placed()).expect("a parameter of PP1");
    assert_eq!(opener_group(pp, all()), Some(PICKER_GROUP), "the Picture Profile row's group opens the page");
    let picker = sc.settings.iter().find(|s| s.name == "Picture Profile" && s.group == PICKER_GROUP).expect("the row");
    assert_eq!(opener_group(picker, all()), None, "a row of the camera's own is on no page");
    assert_eq!(camera_group(picker), PICKER_GROUP);
    let look = sc.settings.iter().find(|s| s.group == "Creative Look ST" && s.placed()).expect("a look's parameter");
    assert_eq!(opener_group(look, all()), None, "a choice beside an option is on no page");
    assert_eq!(camera_group(look), PICKER_GROUP, "the definition places it on the look's row, in Color/Tone");
    let off = sc.settings.iter().find(|s| s.group == "Picture Profile PP7").expect("a profile the menu does not offer");
    assert_eq!(opener_group(off, all()), None, "a setting on no row of the camera is on no page");
    assert!(!off.placed(), "the definition places no row for it: the camera's menu does not offer PP7");
}

/// The fix is a layout fix: the definition keeps the families its table is built from, and every family
/// setting keeps the group name the table's columns are titled by (`Family::column_title`, its `index` the
/// column). Nothing here renames a group or drops a family, so the flat list's table and Expert mode's are
/// the same table they were.
#[test]
fn the_definition_keeps_the_families_its_table_needs() {
    let sc = definition();
    let families: Vec<&str> = sc.camera.families.iter().map(|f| f.title.as_str()).collect();
    assert!(families.contains(&"Picture Profiles (PP1–PP11)") && families.contains(&"Creative Looks"), "{families:?}");
    let prefixed = |s: &Setting| sc.camera.families.iter().any(|f| !f.prefix.is_empty() && s.group.starts_with(&f.prefix));
    let fam: Vec<&Setting> = sc.settings.iter().filter(|s| prefixed(s)).collect();
    assert!(fam.len() > 1000, "{} family settings, each in a group of its own", fam.len());
    assert!(fam.iter().all(|s| s.index.is_some()), "a family's setting is a column of its table by its index");
    assert!(fam.iter().filter(|s| s.placed()).all(|s| s.tab == TAB), "the placed ones are rows of this tab");
    // the profiles the camera's menu does not offer are the ones the definition places on no row: they join their
    // family's group under "More settings in this group" (`App::family_home`), never a group of their own
    let offered: HashSet<&str> = sc.settings.iter()
        .find(|s| s.name == "Picture Profile" && s.group == PICKER_GROUP).map(|p| p.values.iter().map(|(_, l)| l.as_str()).collect()).unwrap_or_default();
    let unplaced_groups: HashSet<&str> = fam.iter().filter(|s| !s.placed()).map(|s| s.group.as_str()).collect();
    assert!(unplaced_groups.iter().all(|g| g.starts_with("Picture Profile PP") || g.starts_with("Creative Look ")), "{unplaced_groups:?}");
    assert!(unplaced_groups.iter().filter(|g| g.starts_with("Picture Profile PP"))
        .all(|g| !offered.contains(&g["Picture Profile ".len()..])), "no profile the menu offers is unplaced");
}

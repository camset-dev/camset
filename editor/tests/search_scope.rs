//! The search's scope and grouping ("Search (c)", owner-approved 2026-11-24): the hits can be restricted to the
//! Menu entry the window or the page shows ("This tab", the preference `search_all_tabs` off), and the window
//! groups them under their places as the page already does (consecutive hits of one `where_in` under one heading).
//!
//! The behavior itself is the binary crate's - `App::search_hits_in`'s entry parameter and `App::search_groups_in`
//! (editor/src/pages/menu.rs), the search page and its scope switch (editor/src/pages/menu_view.rs), the preference
//! (editor/src/window/prefs.rs), `web_search` (editor/src/web/mod.rs) and the page (editor/web/app.js) - past an
//! integration test's reach (the lib, editor/src/lib.rs, exports `camset`, `menu_rows`, `schema` and `stops` only,
//! and this feature's allowlist adds no lib seam). Those pins are the binary crate's own kittests, which do not
//! COMPILE at a HEAD before the feature, and that is their failure (the mode editor/tests/fold_persistence.rs
//! documents):
//!
//! - (a) the scope restricts: `the_search_scope_restricts_to_one_entry_and_groups_by_place`
//!   (editor/src/pages/menu.rs) - "This tab" lists the hits of that entry alone, in their every-tab order.
//! - (b) the window groups: `the_search_groups_its_hits_and_scopes_to_the_tab_shown`
//!   (editor/src/pages/menu_view.rs) - a place's words drawn once as its group's heading, no Where column, and the
//!   scope switch's two state labels ("All tabs", "This tab") with the current one marked.
//! - (c) the preference: `search_scope_pref_defaults_to_all_tabs_and_round_trips` (editor/src/window/prefs.rs).
//! - (d) the page's JSON: `the_pages_search_honors_the_tab_scope` (editor/src/web/mod.rs), and the window/page
//!   parity test `the_pages_search_is_the_windows` (editor/src/pages/menu.rs), whose page side names each group
//!   once, as the window now draws it.
//!
//! What THIS file pins is the oracle those tests stand on, read from the shipped definition
//! (editor/definitions/ILCE-1M2_fw4.00.json) through the lib's seams alone: the entry a scoped search restricts by
//! is the layout's tab (`menu_rows::camera_tab`, which the camera layout moves - 70 of the shipped settings sit in
//! another tab than the definition's own `tab` says), never the definition's `tab` field; and the shipped data
//! gives both the scope and the grouping something to do, so the pins above are never vacuous.
//!
//! Run: CARGO_TARGET_DIR=<shared cache> cargo test --manifest-path editor/Cargo.toml --test search_scope

use camset_editor::menu_rows::{camera_group, camera_tab};
use camset_editor::schema::{Schema, Setting};
use std::collections::BTreeSet;

/// The shipped definition, read whole.
fn shipped() -> Schema {
    let path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/definitions/ILCE-1M2_fw4.00.json"));
    Schema::from_file(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The settings a search for `q` finds by their name (a subset of what the editor's `matches_query` finds, which
/// also looks at groups, value labels and the drawn rows): the global, non-Expert ones, as the search lists them.
fn named<'a>(sc: &'a Schema, q: &str) -> Vec<&'a Setting> {
    sc.settings.iter().filter(|s| s.area == "global" && !s.expert && s.name.to_lowercase().contains(q)).collect()
}

/// The scope's oracle: the entry a "This tab" search restricts by is the layout's tab (`camera_tab`), which the
/// camera layout moves for a placed setting (the definition keeps its own `tab`), never that own field. The case:
/// "Exposure Ctrl Type" the definition keeps in Exposure/Color while its row sits in Shooting, and the Recall
/// Custom hold rows the definition keeps in Setup while their rows sit in Shooting. A search restricted to
/// "Shooting" holds them; one restricted to their definition tab does not.
#[test]
fn the_scope_restricts_by_the_layout_tab_not_the_definitions_own() {
    let sc = shipped();
    let moved: Vec<&Setting> = sc.settings.iter().filter(|s| s.placed() && camera_tab(s) != s.tab).collect();
    assert!(moved.len() > 50, "the shipped definition moves rows between tabs: {}", moved.len());

    let ctrl = named(&sc, "exposure ctrl type");
    assert!(!ctrl.is_empty(), "the case: a setting the layout moves");
    let ctrl = ctrl[0];
    assert_ne!(ctrl.tab, camera_tab(ctrl), "the definition's own tab is not the layout's");
    assert_eq!(camera_tab(ctrl), "Shooting");

    // a search word whose hits span several layout tabs, so "All tabs" and "This tab" differ on the shipped data
    let hits = named(&sc, "audio");
    let tabs: BTreeSet<&str> = hits.iter().map(|s| camera_tab(s)).collect();
    assert!(tabs.contains("Shooting") && tabs.contains("Setup"), "{tabs:?}");
    let in_setup: Vec<&&Setting> = hits.iter().filter(|s| camera_tab(s) == "Setup").collect();
    assert!(!in_setup.is_empty() && in_setup.len() < hits.len(), "restricting to one entry is a strict, non-empty subset");
    assert!(in_setup.iter().all(|s| camera_tab(s) == "Setup"), "every restricted hit is of the entry");
}

/// The grouping's oracle: the shipped data gives a search word whose hits share a place (layout tab and group) -
/// a group of several hits under one heading - and several places, so the window's grouped search has both the
/// multi-hit group and the several headings to draw.
#[test]
fn the_shipped_data_gives_the_grouped_search_its_case() {
    let sc = shipped();
    let hits = named(&sc, "audio");
    let mut places: BTreeSet<(&str, &str)> = BTreeSet::new();
    let mut counts: std::collections::BTreeMap<(&str, &str), usize> = Default::default();
    for s in &hits {
        places.insert((camera_tab(s), camera_group(s)));
        *counts.entry((camera_tab(s), camera_group(s))).or_default() += 1;
    }
    assert!(places.len() >= 3, "{places:?}");
    assert!(counts.values().any(|n| *n >= 2), "a place with several hits: {counts:?}");
    // the same for a word of one place alone: one heading, every hit under it
    let zebra = named(&sc, "zebra");
    assert!(zebra.len() >= 2);
    let zplaces: BTreeSet<(&str, &str)> = zebra.iter().map(|s| (camera_tab(s), camera_group(s))).collect();
    assert_eq!(zplaces.len(), 1, "{zplaces:?}");
}

//! Remembering the Menu's folded groups across a restart (backlog: "remember the menu's folded groups across a
//! restart"), pinned at the lib's seam.
//!
//! The gap this file fails on (verified at HEAD): the camera-layout folds live in `App::folded`, a
//! `HashSet<String>` of fold keys built by `App::fold_key(tab, group, labels)` (editor/src/main.rs:237-238,
//! initialized empty in `App::new` at editor/src/main.rs:410, keys made at editor/src/pages/menu.rs:643-646).
//! `Prefs` (editor/src/window/prefs.rs:19) - the preferences and session kept in prefs.json between runs
//! (`read_from` :171, `load` :180, `save` :293) - has NO folded field, so every restart brings the groups
//! unfolded. The toggles that fill `folded` (the click at editor/src/pages/menu_view.rs:754-779, the keys at
//! editor/src/window/keys.rs:75-80, Collapse/Expand all at editor/src/pages/menu_view.rs:846-849, a jump's
//! unfold at editor/src/pages/menu_view.rs:396-403) never reach prefs.
//!
//! The seam is absent, so THIS FILE DOES NOT COMPILE AT HEAD, and that is the failure: it imports
//! `menu_rows::fold_key` and `menu_rows::Folds`, which do not exist yet (the lib, editor/src/lib.rs, exports
//! `camset`, `menu_rows`, `schema`, `stops` only - `Prefs`, `App` and `App::fold_key` are the binary crate's,
//! past an integration test's reach). Until the seam lands, a bare `cargo test` (which compiles every test
//! target) fails on this file; run the targets by name.
//!
//! What the implementer must expose in the lib (`menu_rows`, where `fold_id`, `hidden` and the layout already
//! live), the exact shape this file pins:
//!
//! ```ignore
//! /// The fold key `App::fold_key` makes today (editor/src/pages/menu.rs:644-646), moved to the lib so the
//! /// persisted string and the string the view folds by are one function; the bin delegates to it.
//! pub fn fold_key(tab: &str, group: &str, path: &[String]) -> String;
//!
//! /// The fold state prefs.json keeps: the fold keys per definition id, forgiving to read (every inner field
//! /// `#[serde(default)]`, so `{}` parses - a value that fails to parse would rename the WHOLE prefs.json to
//! /// prefs.json.bad, `read_from` at editor/src/window/prefs.rs:171-177, losing the known cameras and the
//! /// recent files with it).
//! #[derive(Clone, Default, Serialize, Deserialize)]
//! pub struct Folds { /* definition id -> that definition's fold keys */ }
//! impl Folds {
//!     /// Store `keys` as `def`'s whole fold state, REPLACING what was stored for `def`: the App writes its
//!     /// current `folded` set wholesale, so keys of rows the definition no longer has are pruned on the next
//!     /// save rather than accumulating in prefs.json.
//!     pub fn remember(&mut self, def: &str, keys: impl IntoIterator<Item = String>);
//!     /// The keys stored for `def` (empty for a definition never folded in): what the App puts into
//!     /// `folded` when that definition loads.
//!     pub fn restore(&self, def: &str) -> std::collections::HashSet<String>;
//! }
//! ```
//!
//! The bin-side wiring this file cannot reach (the implementer's, with a kittest of its own - see below):
//! - `Prefs` gains `#[serde(default)] folded: Folds` (editor/src/window/prefs.rs:19; empty from a prefs file
//!   that lacks it, as every field there).
//! - RESTORE: `use_definition` (editor/src/camera/definitions.rs:76), where a definition loads, sets
//!   `self.folded = self.prefs.folded.restore(&def_id)` - the definition id being
//!   `format!("{}_fw{}", schema.model, schema.firmware())`, the definition file's own name
//!   (editor/definitions/ILCE-1M2_fw4.00.json). One helper should make that id on both the save and the
//!   restore side, so the two never drift.
//! - SAVE: after each toggle site listed above, `prefs.folded.remember(&def_id, self.folded.clone())` and
//!   `prefs.save()` (which already writes only on a change, editor/src/window/prefs.rs:293-303), and once
//!   more when the definition changes or the window closes, so the outgoing definition's folds are kept.
//! - A bin-crate kittest (editor/src/pages/menu.rs's tests, the `sample_app` convention at
//!   editor/src/test_support.rs:8) must pin the App half this integration test cannot reach: fold a heading
//!   (through the keys or the click path), round-trip `app.prefs` through `serde_json` (NOT `Prefs::save`:
//!   its test path, editor/src/window/prefs.rs:161-167, is one folder per test PROCESS, shared by every
//!   kittest), build `App::new(vec![], round_tripped_prefs)`, open the same file, and assert the heading's
//!   key is in `app.folded` and `menu_rows::hidden` hides its rows again.
//!
//! Two design notes the tests below take sides on:
//! - STALE KEYS: fold keys carry the tab, the group and the labels with their places (`fold_id`'s "label@at",
//!   editor/src/menu_rows.rs:133), so a key of another definition matches no heading of this one and is inert
//!   - but keeping the state PER DEFINITION ID makes that explicit, stops prefs.json accumulating dead keys
//!     of every definition ever opened, and stops a second body's folds of same-named rows leaking into this
//!     one. `stale_keys_of_another_definition_fold_nothing` pins both halves.
//! - The screen's also-kept section is the one inversion of `folded` (a key present = OPEN,
//!   editor/src/pages/menu_view.rs:305-306 and :647-649); persisting the set persists that too, which is
//!   consistent ("as the person left it") and needs no special case. Out of this file's scope: the sibling
//!   in-memory fold states `matrix_closed` (Compare) and `mem_closed` (Memories), editor/src/main.rs:195-198
//!   - the same `Folds` seam can carry them later if asked.
//!
//! Fixtures are made up (no owner value reaches a tracked file, decision 0016): a "Drive Mode" heading with
//! two records under it and a row alone, in the shape editor/tests/menu_screen.rs builds its fixtures.
//!
//! Run: CARGO_TARGET_DIR=<shared cache> cargo test --manifest-path editor/Cargo.toml --test fold_persistence

use camset_editor::menu_rows::{fold_id, fold_key, hidden, lay_out, Folds, Line};
use camset_editor::schema::Setting;
use serde_json::json;
use std::collections::HashSet;

/// The fixture's definition id, as the restore and save sides must make it: the definition file's own name
/// (`<model>_fw<fw>`), made up like the fixture models the sibling integration tests use.
const DEF: &str = "ILCE-TEST_fw1.00";
const TAB: &str = "Shooting";
const GROUP: &str = "Drive Mode";

/// A setting of the fixture: the base fields every definition holds, plus what a case gives (the shape
/// editor/tests/menu_screen.rs uses).
fn set(v: serde_json::Value) -> Setting {
    let mut base = json!({"area": "global", "id": 1, "tab": TAB, "group": GROUP, "order": 46,
                          "in_sets": false, "scalar": true, "values": []});
    for (k, x) in v.as_object().unwrap() {
        base[k] = x.clone();
    }
    serde_json::from_value(base).unwrap()
}

/// The group as the fixture holds it: two records on the camera's "Drive Mode" row (the row lays out as a
/// heading with both under it) and a row alone.
fn fixture_rows() -> Vec<Vec<Setting>> {
    [json!({"key": "dm", "name": "Drive Mode memory", "row": ["Drive Mode"], "row_at": [3],
            "values": [[0, "Single"], [1, "Continuous"]]}),
     json!({"key": "ds", "name": "Drive Speed", "row": ["Drive Mode"], "row_at": [3]}),
     json!({"key": "ec", "name": "Exposure Comp.", "row": ["Exposure Comp."], "row_at": [9]})]
        .into_iter().map(|v| vec![set(v)]).collect()
}

/// The fixture laid out, and the fold key of its heading - the key the view folds by
/// (`Self::fold_key(tab, group, &menu_rows::fold_id(path, at))`, editor/src/pages/menu_view.rs:367 and
/// editor/src/pages/menu.rs:1978) and so the string that must survive the restart.
fn laid_out() -> (Vec<Vec<Setting>>, Vec<Line>, String) {
    let rows = fixture_rows();
    let lines = lay_out(&rows, &[], true);
    let head = lines.iter().find_map(|l| match l {
        Line::Heading { path, at, .. } => Some(fold_key(TAB, GROUP, &fold_id(path, at))),
        _ => None,
    }).expect("the fixture's heading");
    (rows, lines, head)
}

/// The persisted key is the key the view folds by, in the format `App::fold_key` makes today
/// (editor/src/pages/menu.rs:644-646: tab, group and labels joined by the unit separator). The format is now
/// a contract with the person's prefs.json: changing it silently drops every saved fold, so a change must
/// migrate the file, not just the code.
#[test]
fn the_persisted_fold_key_is_the_key_the_view_folds_by() {
    assert_eq!(fold_key(TAB, GROUP, &["Cont. Shooting Speed".to_string()]),
               "Shooting\u{1f}Drive Mode\u{1f}Cont. Shooting Speed");
    let (_, lines, key) = laid_out();
    assert_eq!(key, "Shooting\u{1f}Drive Mode\u{1f}Drive Mode@3".to_string(),
               "the heading's key: its labels with their places, as fold_id makes them");
    assert!(matches!(lines[0], Line::Heading { .. }));
}

/// The acceptance test: a group folded in one session is still folded after a restart. Session one ends
/// where the App's save does - the whole current fold set remembered for the definition, serialized as
/// prefs.json carries it; the restart reads that text back (what `Prefs::read_from` does at the next launch,
/// editor/src/window/prefs.rs:171) and restores the definition's keys (what `use_definition` must put into
/// `app.folded`, editor/src/camera/definitions.rs:76). The restored set hides the heading's rows through
/// the very call the view makes (`menu_rows::hidden(&lines, rows, |p| folded.contains(&fold_key(..)))`,
/// editor/src/pages/menu_view.rs:379 and :409) - the rows come back folded, not merely the string present.
/// Remembering REPLACES the definition's entry, so a later session's smaller set prunes the earlier one's
/// dead keys instead of accumulating them.
#[test]
fn folded_groups_survive_a_restart() {
    let (rows, lines, key) = laid_out();
    let open = vec![false; lines.len()];

    // session one: the heading folded, the fold state saved as prefs.json carries it
    let mut folds = Folds::default();
    folds.remember(DEF, [key.clone()]);
    let saved = serde_json::to_string(&folds).expect("the fold state serializes into prefs.json");

    // the restart: the saved text read back, the definition's keys restored into the new App's `folded`
    let back: Folds = serde_json::from_str(&saved).expect("the next launch reads what the last one saved");
    let restored: HashSet<String> = back.restore(DEF);
    assert!(restored.contains(&key), "the folded group's key survived the restart");
    let hidden_after = hidden(&lines, &rows, |p| restored.contains(&fold_key(TAB, GROUP, p)));
    assert_eq!(hidden_after, vec![false, true, true, false],
               "the heading's rows are hidden again after the restart, the row alone stays shown");
    assert_ne!(hidden_after, hidden(&lines, &rows, |_| false), "and that is not the unfolded layout");
    assert_eq!(hidden(&lines, &rows, |_| false), open);

    // a later session with the heading shown again replaces the stored set: the key is gone, not kept beside
    folds.remember(DEF, []);
    let saved2 = serde_json::to_string(&folds).unwrap();
    let back2: Folds = serde_json::from_str(&saved2).unwrap();
    assert!(!back2.restore(DEF).contains(&key), "remembering replaces: an unfolded session saves unfolded");
}

/// The stale-key guard: fold keys are definition-specific (tab, group, labels and their places), so the
/// state is kept per definition id. Another definition's keys are never restored for this one - a second
/// body's folds of same-named rows do not leak in - and a key that matches no heading of the layout in
/// front is inert: `hidden` folds nothing, so even a stale key inside one definition's own entry (a row the
/// next firmware renamed or moved) can only lose its fold, never mis-fold another row.
#[test]
fn stale_keys_of_another_definition_fold_nothing() {
    let (rows, lines, key) = laid_out();
    let open = vec![false; lines.len()];

    let mut folds = Folds::default();
    folds.remember("ILCE-OTHER_fw9.99", [key.clone()]);
    let back: Folds = serde_json::from_str(&serde_json::to_string(&folds).unwrap()).unwrap();
    let restored = back.restore(DEF);
    assert!(restored.is_empty(), "another definition's fold state is not restored for this one");
    assert_eq!(hidden(&lines, &rows, |p| restored.contains(&fold_key(TAB, GROUP, p))), open);

    // a key of this definition that matches no heading it lays out: inert, nothing folds
    let mut own = Folds::default();
    own.remember(DEF, [key.clone(), fold_key(TAB, GROUP, &["Renamed Row@7".to_string()])]);
    let back: Folds = serde_json::from_str(&serde_json::to_string(&own).unwrap()).unwrap();
    let restored = back.restore(DEF);
    assert_eq!(restored.len(), 2, "both keys come back as stored");
    assert_eq!(hidden(&lines, &rows, |p| restored.contains(&fold_key(TAB, GROUP, p))),
               vec![false, true, true, false],
               "the matching heading folds; the key no heading bears does nothing");
}

/// The fold state reads back forgivingly: an empty object parses (every inner field `#[serde(default)]`, as
/// every `Prefs` field is, editor/src/window/prefs.rs:19-121 - prefs_tests pin `from_str("{}")` for Prefs
/// itself), and the default state restores nothing. A field of prefs.json that FAILS to parse is not a small
/// loss: `read_from` renames the whole file to prefs.json.bad (editor/src/window/prefs.rs:171-177), and the
/// known cameras and recent files go with it - so the new field must never be the reason that happens.
#[test]
fn a_fold_state_reads_back_forgivingly() {
    let empty: Folds = serde_json::from_str("{}").expect("an empty object parses");
    assert!(empty.restore(DEF).is_empty());
    let default_round: Folds =
        serde_json::from_str(&serde_json::to_string(&Folds::default()).unwrap()).unwrap();
    assert!(default_round.restore(DEF).is_empty() && default_round.restore("anything").is_empty());
}

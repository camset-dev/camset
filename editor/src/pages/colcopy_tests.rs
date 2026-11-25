//! Compare's column shows the copy of the mode the file was saved in, and says which mode's that is - the
//! owner-approved design of 2026-11-24 ("option a"), pinned here as acceptance tests that fail on the code as it
//! stands, each failure the genuine gap the design closes.
//!
//! The camera keeps a setting like ISO once per shooting mode: one live record ("ISO") and a copy per mode
//! (`copy_of` / `copy_for`: "ISO (stills)" for ["Stills"], "ISO (movie)" for ["Movie", "S&Q", "Time-lapse"]).
//! Compare today binds each menu's rows to the copy for the menu's own mode - `Bind::Menu` in `App::row_record`
//! (pages/menu.rs:1090) through `App::copy_for_menu` (pages/menu.rs:1082), bound for Compare's rows in
//! `entry_rows_in` / `listed_in` (pages/menu.rs:1412,1427,1433) - so what a column shows follows the menu viewed,
//! never the file: a file saved in Movie shows the stills copy in the Still menu, and a file whose mode is not
//! known shows each menu's copy, which the camera need not have kept in step. Edit binds otherwise (`Bind::Set`,
//! by the set's shooting mode - `App::set_mode`, pages/menu.rs:976, which for the live settings reads the file's
//! live-mode record `camera.live_mode` through `Doc::section_mode`, document/edits.rs:294).
//!
//! The design: a Compare column shows the setting's copy of the mode the file was saved in - the one copy whose
//! `copy_for` names the mode its live-mode record says - falling back to the live record where the mode is not
//! known (no `camera.live_mode`, or its record holds a value no mode names), and LABELS which mode's copy is
//! shown. These tests pin the label as a row field `"mode"` of the page's compare JSON (`web_compare`,
//! web/mod.rs:2068, whose rows' `"key"` is the bound record): the field's name is these tests' proposal, the one
//! thing here the implementer may rename in one place. The window's own label has no seam to call today, so it is
//! not pinned; the page's field is the acceptance surface.
//!
//! Fixtures are made up (decision 0016): the shipped scrubbed sample (`test_support::SAMPLE_BYTES`) with the
//! live-mode record set to the case's mode and ISO's three records set to three distinct values, so a cell's
//! value says which record its column read. File B holds A's bytes, the columns are [A live, B live], and the
//! tests walk every camera menu: under the design the binding follows the file, never the menu viewed.
//!
//! Consequences for existing pins (the implementer's to move, never this file's):
//! `a_compare_rows_note_names_the_menus_compare_shows` (pages/compare.rs) pins today's binding of a file whose
//! mode is not known - the movie copy in the Movie menu, its note "Changing this changes it in the S&Q menu too" -
//! which under the design is the live record in every menu. And the kit's twin (`row_record`,
//! kit/camkit/menu_rows.py:560) carries the Edit-style binding for the proof viewer; whether option (a) reaches
//! it is decision 0028's parity question for the implementer.
//!
//! Run: CARGO_TARGET_DIR=<shared cache> cargo test --manifest-path editor/Cargo.toml --bin camset_editor colcopy

use crate::test_support::{done, sample_app, stub_menus, SAMPLE_BYTES};
use crate::*;

/// ISO as the definition keeps it: the live record and its two per-mode copies, each holding a value of its own
/// in the fixture, so a cell's value says which record its column read.
struct Iso {
    live: Setting,
    stills: Setting,
    movie: Setting,
    v_live: i64,
    v_stills: i64,
    v_movie: i64,
}

/// ISO's family out of the definition in use: the setting named "ISO" the camera keeps copies of, and its one
/// copy for each of the two modes the live-mode record names for the sample's camera ("Stills", "Movie"), by
/// their `copy_for` - never by a hardcoded record key.
fn iso_family(app: &App) -> Iso {
    let live = app.schema.settings.iter()
        .find(|s| s.name == "ISO" && s.copy_of.is_none() && !s.copies.is_empty())
        .cloned().expect("the definition keeps ISO with per-mode copies");
    let copy = |mode: &str| app.schema.settings.iter()
        .find(|s| live.copies.contains(&s.key) && s.copy_for.iter().any(|m| m == mode))
        .cloned().unwrap_or_else(|| panic!("ISO's copy for {mode}"));
    let (stills, movie) = (copy("Stills"), copy("Movie"));
    // three values apart, each a value its own record names
    let pick = |s: &Setting, not: &[i64]| s.values.iter().map(|(v, _)| *v).find(|v| !not.contains(v)).expect("a value apart");
    let v_live = pick(&live, &[]);
    let v_stills = pick(&stills, &[v_live]);
    let v_movie = pick(&movie, &[v_live, v_stills]);
    Iso { live, stills, movie, v_live, v_stills, v_movie }
}

/// A Compare app over made-up files: file A saved in `mode` - the value the definition's `camera.live_mode`
/// gives that name, or with `None` a value no mode names (a file whose mode is not known) - its ISO records
/// holding `iso_family`'s three values, file B holding A's bytes, the columns [A live, B live].
fn saved_in(tag: &str, mode: Option<&str>) -> (App, PathBuf, PathBuf, Iso) {
    let (mut app, dir, user) = sample_app(tag, Some(stub_menus));
    let iso = iso_family(&app);
    let lm = app.schema.camera.live_mode.clone().expect("the definition names the live-mode record");
    let rec = app.schema.settings.iter().find(|s| s.key == lm.key).cloned().expect("the definition holds the live-mode record");
    let mode_val = match mode {
        Some(name) => lm.modes.iter().find(|(_, n)| n.as_str() == name).map(|(v, _)| v.clone()).expect("the definition names the mode"),
        None => (0..16).map(|v| v.to_string()).find(|v| !lm.modes.contains_key(v)).expect("a value no mode names"),
    }.parse::<i64>().unwrap();
    let mut c = test_parse(SAMPLE_BYTES).unwrap();
    c.sections[0].get_mut(rec.id).unwrap().put(rec.index, mode_val).unwrap();
    for (s, v) in [(&iso.live, iso.v_live), (&iso.stills, iso.v_stills), (&iso.movie, iso.v_movie)] {
        c.sections[0].get_mut(s.id).unwrap().put(s.index, v).unwrap();
    }
    let f = dir.join("CAMSET04.DAT");
    std::fs::write(&f, c.to_bytes()).unwrap();
    app.open(f);
    app.compare = Some((PathBuf::from("B.DAT"), c));
    (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
    (app, dir, user, iso)
}

/// One pin of the design: in `menu`'s Compare, ISO's row shows the record `want`, holding `want_val` - in the
/// window's seam (the bound record of the row `compare_rows` gives) and on the page (the row's `"key"`, and both
/// columns' cell values, A and B holding one another's bytes) - and the row LABELS it `label` (the page's row
/// field `"mode"`, which the design asks for and no code writes today).
fn assert_column(app: &mut App, menu: &str, iso: &Iso, want: &Setting, want_val: i64, label: &str) {
    let is_iso = |s: &Setting| s.key == iso.live.key || s.key == iso.stills.key || s.key == iso.movie.key;
    // the window's seam: the menu's Compare rows bind ISO's row to one record
    let rows: Vec<Row> = app.compare_rows(Some(menu), &BarKey::All, "").iter()
        .filter(|r| r.2.iter().any(is_iso)).cloned().collect();
    assert_eq!(rows.len(), 1, "{menu}: one Compare row shows ISO");
    assert_eq!(rows[0].2[0].key, want.key, "{menu}: the column shows the {label} copy of ISO, whichever menu is viewed");
    // the page: the same row, its key, both columns' values and the label
    let a = crate::web::tests::answer(app, "compare", serde_json::json!({ "cols": [["a", 0], ["b", 0]], "menu": menu, "only_diff": false }));
    assert_eq!(a.status, 200, "{}", String::from_utf8_lossy(&a.body));
    let j: serde_json::Value = serde_json::from_slice(&a.body).unwrap();
    let hits: Vec<&serde_json::Value> = j["rows"].as_array().unwrap().iter()
        .filter(|r| r["key"].as_str().is_some_and(|k| [&iso.live.key, &iso.stills.key, &iso.movie.key].iter().any(|x| x.as_str() == k)))
        .collect();
    assert_eq!(hits.len(), 1, "{menu}: the page lists one ISO row");
    let r = hits[0];
    assert_eq!(r["key"].as_str(), Some(want.key.as_str()), "{menu}: the page's row binds the {label} copy");
    assert_eq!(r["cells"][0]["value"].as_i64(), Some(want_val), "{menu}: column A reads that record");
    assert_eq!(r["cells"][1]["value"].as_i64(), Some(want_val), "{menu}: column B reads it too");
    assert_eq!(r["mode"].as_str(), Some(label), "{menu}: the row labels which mode's copy it shows (the design's label; no code writes the field today)");
}

/// A file saved in Movie: every Compare column shows ISO's movie copy - the copy whose `copy_for` names the
/// mode the file's live-mode record says - in every menu, and labels it "Movie". Today's gap: the Still menu
/// binds the stills copy (`Bind::Menu` binds by the menu viewed, not by the file), and no menu labels the row.
#[test]
fn a_file_saved_in_movie_compares_the_movie_copy_in_every_menu_and_labels_it_movie() {
    let (mut app, dir, user, iso) = saved_in("colcopy_movie", Some("Movie"));
    for menu in ["Still", "Movie", "S&Q"] {
        assert_column(&mut app, menu, &iso, &iso.movie, iso.v_movie, "Movie");
    }
    done(&dir, &user);
}

/// A file saved in Stills: every Compare column shows ISO's stills copy, in every menu, and labels it "Stills".
/// Today's gap: the Movie and S&Q menus bind the movie copy (their own mode's), and no menu labels the row.
#[test]
fn a_file_saved_in_stills_compares_the_stills_copy_in_every_menu_and_labels_it_stills() {
    let (mut app, dir, user, iso) = saved_in("colcopy_stills", Some("Stills"));
    for menu in ["Still", "Movie", "S&Q"] {
        assert_column(&mut app, menu, &iso, &iso.stills, iso.v_stills, "Stills");
    }
    done(&dir, &user);
}

/// A file whose mode is not known (its live-mode record holds a value no mode names): every Compare column
/// falls back to the live record - the one holding whatever the camera wrote last, which no per-menu copy is
/// known to mirror - and labels it as the fallback ("Live": the wording is these tests' proposal, the design
/// says only that the column labels which copy is shown). Today's gap: every menu binds its own mode's copy
/// instead, and nothing labels the row. Edit already shows the live record here (`Bind::Set(None)`), so the
/// design brings Compare onto Edit's record in this case.
#[test]
fn a_file_whose_mode_is_unknown_compares_the_live_copy_and_labels_it() {
    let (mut app, dir, user, iso) = saved_in("colcopy_unknown", None);
    for menu in ["Still", "Movie", "S&Q"] {
        assert_column(&mut app, menu, &iso, &iso.live, iso.v_live, "Live");
    }
    done(&dir, &user);
}

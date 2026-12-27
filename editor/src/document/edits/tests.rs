use super::*;

/// A value the camera keeps in several records (`copies`, `copy_of`), and the settings that are view only outside Expert
/// mode (`locked_why`), whichever view edits or reverts them: the detail panel, the page, Compare's copy, the Memories
/// page, the Main tiles, My Menu, Undo, Revert, the history.
#[cfg(test)]
pub(crate) mod copies_tests {
    use super::*;

    use crate::web::tests::answer;
    use egui::accesskit::Role;
    use serde_json::json;

    /// What the window and the page say beside a setting no menu of the camera writes (`App::locked_why`), outside
    /// Expert mode, word for word: the definition's own reason is its hover.
    const NOT_ON_CAMERA_LOCK: &str = "View only: this setting is not offered on this camera's menus, and the camera may refuse a file where it was changed. Expert mode (⚙ Settings > Editing & Compare) can change it.";

    /// A Picture Profile parameter in use (PP1's Black Level) and its stills and movie copies, the records the
    /// definition's copies are made of here (`copies`, `copy_of`), as the kit writes them.
    pub(crate) const MAIN: &str = "global:0x04e9[0]";
    pub(crate) const STILLS: &str = "global:0x04ff[0]";
    pub(crate) const MOVIE: &str = "global:0x0515[0]";

    pub(crate) fn setting(app: &App, key: &str) -> Setting {
        app.schema.settings.iter().find(|s| s.key == key).cloned().unwrap_or_else(|| panic!("{key}"))
    }

    /// What the editor answered the page, as JSON.
    macro_rules! body {
        ($r:expr) => {
            serde_json::from_slice::<serde_json::Value>(&$r.body).unwrap()
        };
    }

    /// The file as opened changed by `f`: what it held when opened (`original`), as edited and as the baseline the
    /// edits are judged against and copies follow from (`baseline`), as though the camera had written it so.
    pub(crate) fn as_opened(app: &mut App, f: impl Fn(&mut CamSet)) {
        let d = app.doc.as_mut().unwrap();
        f(&mut d.original);
        d.edited = d.original.clone();
        d.baseline = d.original.clone();
    }

    /// The sample open with the copies made here, the three records holding `v`, `stills` and `movie` in every set as
    /// the file was opened; no copy says whose mode it is (`copy_for`), so the copies in step go with the setting.
    pub(crate) fn with_copies(v: i64, stills: i64, movie: i64) -> (App, [Setting; 3]) {
        let mut app = App::new(vec![], Prefs::default());
        // as before menus, whatever the shipped definition lists (the copies rule is not about the menus)
        crate::test_support::as_before_menus(&mut app);
        app.open_sample_now();
        for s in app.schema.settings.iter_mut() {
            if s.key == MAIN { s.copies = vec![STILLS.into(), MOVIE.into()]; }
            if s.key == STILLS || s.key == MOVIE { s.copy_of = Some(MAIN.into()); }
            if [MAIN, STILLS, MOVIE].contains(&s.key.as_str()) { (s.scalar, s.copy_for) = (true, Vec::new()); }
            s.keeps_apart.retain(|k| k.setting != MAIN);
        }
        app.schema.camera.live_mode = None;
        app.schema_gen += 1;
        let three = [setting(&app, MAIN), setting(&app, STILLS), setting(&app, MOVIE)];
        let n = app.doc.as_ref().unwrap().edited.sections.len();
        as_opened(&mut app, |c| for section in c.sections.iter_mut().take(n) {
            for (s, x) in three.iter().zip([v, stills, movie]) {
                section.get_mut(s.id).unwrap().put(s.index, x).unwrap();
            }
        });
        (app, three)
    }

    /// The shooting modes as a definition says them (`camera.live_mode`, `copy_for`), made here: a live record of the
    /// sample the memories do not keep says the mode the file was saved in, its first value the first mode
    /// `camera.memory_sets.modes` lists and its second the second (a third it does not name); the stills copy is the
    /// first mode's, the movie copy every other mode's. The live settings are saved in the first mode (`first`) or the
    /// second; returns the modes' names, the first two.
    pub(crate) fn with_modes(app: &mut App, first: bool) -> (String, String) {
        let modes: Vec<String> = app.schema.camera.modes().iter().map(|(m, _)| m.to_string()).collect();
        let mode = app.schema.settings.iter().find(|s| s.area == "global" && s.scalar && s.text.is_none() && s.copies.is_empty() && s.copy_of.is_none() && s.values.len() >= 3 && s.range.is_none() && s.index.is_none() && !s.in_sets).cloned().unwrap();
        let (a, b) = (mode.values[0].0, mode.values[1].0);
        app.schema.camera.live_mode = Some(camset_editor::schema::LiveMode { key: mode.key.clone(), modes: [(a.to_string(), modes[0].clone()), (b.to_string(), modes[1].clone())].into() });
        for s in app.schema.settings.iter_mut() {
            if s.key == STILLS { s.copy_for = vec![modes[0].clone()]; }
            if s.key == MOVIE { s.copy_for = modes[1..].to_vec(); }
        }
        app.schema_gen += 1;
        as_opened(app, |c| c.sections[0].get_mut(mode.id).unwrap().put(mode.index, if first { a } else { b }).unwrap());
        (modes[0].clone(), modes[1].clone())
    }

    pub(crate) fn held(app: &App, three: &[Setting; 3], si: usize) -> [Option<i64>; 3] {
        let d = app.doc.as_ref().unwrap();
        [d.value(si, three[0].slot()), d.value(si, three[1].slot()), d.value(si, three[2].slot())]
    }

    /// An edit of the setting takes the copies that held its value in the file as opened, in the same undoable step, in
    /// the set edited only; Revert and the history's revert take them back the same way.
    #[test]
    fn an_edit_takes_the_copies_that_followed_in_the_file_as_opened() {
        let (mut app, three) = with_copies(0, 0, 0);
        app.apply(vec![Action::Set(0, three[0].slot(), 3)]);
        assert_eq!(held(&app, &three, 0), [Some(3); 3]);
        assert_eq!(held(&app, &three, 1), [Some(0); 3], "Memory 1 keeps its own");
        assert_eq!(app.undo.len(), 1, "one step");
        app.undo();
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
        app.redo();
        assert_eq!(held(&app, &three, 0), [Some(3); 3]);
        app.apply(vec![Action::Revert(0, three[0].slot())]);
        assert_eq!(held(&app, &three, 0), [Some(0); 3], "Revert takes the copies back with it");
        // the history's revert puts the record back whole; the copies follow it too
        app.apply(vec![Action::Set(0, three[0].slot(), 5)]);
        let before = app.undo.last().unwrap().snapshot.sections[0].get(three[0].id).unwrap().clone();
        app.apply(vec![Action::SetRecord(0, before)]);
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
        // in a memory set, the same in that set alone
        app.apply(vec![Action::Set(1, three[0].slot(), -2)]);
        assert_eq!((held(&app, &three, 1), held(&app, &three, 0)), ([Some(-2); 3], [Some(0); 3]));
        // a copy that held another value in the file as opened is left as it was
        let (mut app, three) = with_copies(0, 4, 0);
        app.apply(vec![Action::Set(0, three[0].slot(), 2)]);
        assert_eq!(held(&app, &three, 0), [Some(2), Some(4), Some(2)]);
        assert!(app.acceptance_issues().iter().all(|i| i.kind != IssueKind::Copy), "the movie copy holds the value: as a camera writes it");
    }

    /// Which copies follow is decided from the file as opened, never from the values the setting passes through: a
    /// drag (one undo step) or + and − steps (several) through a value a copy happens to hold do not take that copy.
    #[test]
    fn a_copy_that_differed_in_the_file_as_opened_never_follows() {
        // the setting 0, the stills copy 0, the movie copy 2: stepped 0, 1, 2, 3 as one drag
        let (mut app, three) = with_copies(0, 0, 2);
        for v in 1..=3 {
            app.apply(vec![Action::Set(0, three[0].slot(), v)]);
        }
        assert_eq!(app.undo.len(), 1, "a drag is one step");
        assert_eq!(held(&app, &three, 0), [Some(3), Some(3), Some(2)], "the movie copy did not follow through 2");
        // the same in separate steps, the setting stopping on 2 on the way
        let (mut app, three) = with_copies(0, 0, 2);
        app.apply(vec![Action::Set(0, three[0].slot(), 2)]);
        app.copy_txn.last_edit = None;
        app.apply(vec![Action::Set(0, three[0].slot(), 3)]);
        assert_eq!(app.undo.len(), 2);
        assert_eq!(held(&app, &three, 0), [Some(3), Some(3), Some(2)]);
        assert!(app.acceptance_issues().iter().all(|i| i.kind != IssueKind::Copy), "the stills copy holds the value");
    }

    /// Where no mode is known, a copy in step with its setting (the three equal as the file was opened) may be changed,
    /// and changing it changes the setting and the other copy in step, in one undo step, as its row says beforehand:
    /// from the window's row, the page, Compare's picker and arrow, and in a memory set. Its Revert is its setting's: it
    /// never goes back alone (the reviewer's case: all three changed through the stills copy, then the stills copy
    /// reverted). A copy of several rows at once keeps each row's own value. In Expert mode the copy changes alone.
    #[test]
    fn a_copy_in_step_changed_changes_its_setting_and_the_copies_in_step() {
        let (mut app, three) = with_copies(0, 0, 0);
        assert!(app.locked_why(&three[1], 0).is_none() && !app.locked(&three[1], 0), "a copy is not view only");
        let (note, hover) = app.copy_note(&three[1], 0).expect("the row says what changes");
        // its hover names the records from the definition's settings, never a camera's (decision 20)
        assert!(hover.starts_with(&format!("The camera stores {} alongside {} and {} as well", three[0].name, three[1].name, three[2].name)), "{hover}");
        assert!(note.starts_with(&format!("Changing this changes {} and {} too", three[0].name, three[2].name)) && note.contains("Expert mode"), "{note}");
        assert!(app.copy_note(&three[0], 0).is_none(), "the setting itself needs no note");
        // the window's row
        app.apply(vec![Action::Set(0, three[1].slot(), 4)]);
        assert_eq!(held(&app, &three, 0), [Some(4); 3]);
        assert_eq!(app.undo.len(), 1, "one step");
        app.undo();
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
        app.redo();
        // Revert of the copy is its setting's Revert: all three go back, never the copy alone
        app.apply(vec![Action::Revert(0, three[1].slot())]);
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
        // the page: the copy's row is editable and carries the note; a change of it takes the setting and the other
        // copy, whose rows come with the reply; its Revert takes them back
        let row = app.web_row(0, std::slice::from_ref(&three[1]));
        assert_eq!((row["editable"].clone(), row["locked"].is_null(), row["copy_note"].as_str()), (json!(true), true, Some(note.as_str())));
        let r = answer(&mut app, "set", json!({ "target": 0, "key": STILLS, "value": 3 }));
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        assert_eq!(held(&app, &three, 0), [Some(3); 3]);
        let keys: Vec<String> = body!(r)["rows"].as_array().unwrap().iter().map(|x| x["key"].as_str().unwrap_or("").to_string()).collect();
        assert!(keys.contains(&MAIN.to_string()) && keys.contains(&MOVIE.to_string()), "the rows that moved come with the reply: {keys:?}");
        assert_eq!(answer(&mut app, "revert", json!({ "target": 0, "key": STILLS })).status, 200);
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
        // a memory set: the same in that set alone
        app.apply(vec![Action::Set(1, three[2].slot(), -2)]);
        assert_eq!((held(&app, &three, 1), held(&app, &three, 0)), ([Some(-2); 3], [Some(0); 3]));
        app.undo();
        // Compare: the copy's cell takes a value in place, and an arrow brings it in, as an edit of it
        assert!(app.cell_editable(Col::a(0), std::slice::from_ref(&three[1])));
        let mut b = app.doc.as_ref().unwrap().original.clone();
        b.sections[0].get_mut(three[1].id).unwrap().put(three[1].index, 5).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        assert_eq!(app.arrows_between(Col::b(0), Col::a(0), &three[1]), (true, true));
        let acts = app.copy_row(std::slice::from_ref(&three[1]), Col::b(0), Col::a(0));
        app.apply(acts);
        assert_eq!(held(&app, &three, 0), [Some(5); 3], "one row copied is an edit of the copy");
        app.undo();
        // every row at once keeps each row's own value: file A then holds what B holds (the stills copy apart)
        let mut acts: Vec<Action> = three.iter().flat_map(|s| app.copy_row(std::slice::from_ref(s), Col::b(0), Col::a(0))).collect();
        app.pin_families(None, 0, &mut acts);
        app.apply(acts);
        assert_eq!(held(&app, &three, 0), [Some(0), Some(5), Some(0)]);
        app.undo();
        let r = answer(&mut app, "copy_rows", json!({ "from": ["b", 0], "to": ["a", 0], "keys": [MAIN, STILLS, MOVIE] }));
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        assert_eq!(held(&app, &three, 0), [Some(0), Some(5), Some(0)], "the page's Copy all shown rows");
        app.undo();
        // Expert mode: the copy changes alone, and its row says so
        app.prefs.expert = true;
        assert!(app.copy_note(&three[1], 0).unwrap().0.contains("in Expert mode changing it changes it alone"));
        app.apply(vec![Action::Set(0, three[1].slot(), 9)]);
        assert_eq!(held(&app, &three, 0), [Some(0), Some(9), Some(0)]);
    }

    /// A Main page tile keyed to a copy (the shipped definition keys the movie Main page's tiles to the movie copies) is
    /// editable, says what a change takes along, and a change from the window's tile or the page's takes the setting
    /// and the copies in step with it, in one step.
    #[test]
    fn a_tile_keyed_to_a_copy_changes_its_setting_too() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let pages = app.schema.camera.main_tiles.clone().expect("the a1 II's Main page");
        let (page, copy) = pages.0.iter().enumerate().find_map(|(i, p)| p.tiles.iter().filter(|t| t.keys_for(0).len() == 1)
            .filter_map(|t| app.schema.settings.iter().find(|s| s.key == t.keys_for(0)[0] && s.copy_of.is_some() && s.scalar && s.values.len() >= 3).cloned())
            .find(|s| app.main_of(s).is_some_and(|m| m.scalar)).map(|s| (i, s))).expect("a tile keyed to a copy");
        let main = app.main_of(&copy).cloned().unwrap();
        let offered = app.offered_values(&copy, 0);
        let (v0, v1) = (offered[0].0, offered[1].0);
        // the setting and every copy of it holding one value as the file was opened: all in step
        let all: Vec<Setting> = std::iter::once(main.clone()).chain(main.copies.iter().map(|k| setting(&app, k))).collect();
        as_opened(&mut app, |c| for s in &all { c.sections[0].get_mut(s.id).unwrap().put(s.index, v0).unwrap(); });
        assert!(app.tile_changes_in_place(&copy, 0), "the window's tile changes in place");
        let (note, _) = app.copy_note(&copy, 0).expect("the tile says what changes");
        assert!(note.starts_with(&format!("Changing this changes {}", main.name)), "{note}");
        let m = body!(answer(&mut app, "main", json!({ "target": 0, "set": page })));
        let tile = m["tiles"].as_array().unwrap().iter().find(|t| t["edit"]["key"] == json!(copy.key)).expect("the page's tile changes in place").clone();
        assert_eq!(tile["edit"]["copy_note"], json!(note));
        assert!(tile["why"].as_str().unwrap_or("").contains(&note), "its hover says it too");
        // the window's tile asks for the copy's value, as its popup does
        app.apply(vec![Action::Set(0, copy.slot(), v1)]);
        let d = app.doc.as_ref().unwrap();
        assert!(all.iter().all(|s| d.value(0, s.slot()) == Some(v1)), "the setting and every copy in step took it");
        assert_eq!(app.undo.len(), 1);
        app.undo();
        assert_eq!(answer(&mut app, "set", json!({ "target": 0, "key": copy.key, "value": v1 })).status, 200);
        let d = app.doc.as_ref().unwrap();
        assert!(all.iter().all(|s| d.value(0, s.slot()) == Some(v1)), "the page's tile the same");
    }

    /// A copy that held another value than its setting as the file was opened changes alone, says so, and goes back
    /// alone.
    #[test]
    fn a_copy_apart_changes_alone() {
        let (mut app, three) = with_copies(0, 4, 0);
        let (note, _) = app.copy_note(&three[1], 0).unwrap();
        assert!(note.contains("it changes alone") && note.contains("held another value"), "{note}");
        app.apply(vec![Action::Set(0, three[1].slot(), 6)]);
        assert_eq!(held(&app, &three, 0), [Some(0), Some(6), Some(0)]);
        app.apply(vec![Action::Revert(0, three[1].slot())]);
        assert_eq!(held(&app, &three, 0), [Some(0), Some(4), Some(0)]);
        assert_eq!(answer(&mut app, "set", json!({ "target": 0, "key": STILLS, "value": 2 })).status, 200);
        assert_eq!(held(&app, &three, 0), [Some(0), Some(2), Some(0)]);
    }

    /// Outside Expert mode an edit that would leave the setting held by none of its copies is refused, with why and
    /// what to do, and nothing changes; one that puts things back as the file was opened, or leaves a file opened so no
    /// worse, is not. In Expert mode it is made.
    #[test]
    fn an_edit_that_leaves_a_setting_held_by_no_copy_is_refused() {
        // opened so (no camera wrote it): edits no worse are made, one that mends it is made, and then one that breaks it
        // again is refused; the copy's Revert puts it back as opened
        let (mut app, three) = with_copies(1, 2, 3);
        assert!(app.apply(vec![Action::Set(0, three[0].slot(), 4)]).is_none());
        assert_eq!(held(&app, &three, 0), [Some(4), Some(2), Some(3)]);
        app.undo();
        assert!(app.apply(vec![Action::Set(0, three[1].slot(), 1)]).is_none(), "mended");
        let steps = app.undo.len();
        let why = app.apply(vec![Action::Set(0, three[1].slot(), 5)]).expect("refused");
        assert_eq!(held(&app, &three, 0), [Some(1), Some(1), Some(3)], "nothing changed");
        assert_eq!((app.undo.len(), app.status.as_str()), (steps, why.as_str()));
        assert!(why.starts_with("Not changed") && why.contains(&format!("Set {} to a value one of them holds", three[0].name)) && why.contains("Expert mode"), "{why}");
        let r = answer(&mut app, "set", json!({ "target": 0, "key": STILLS, "value": 5 }));
        assert_eq!((r.status, body!(r)["error"].clone()), (409, json!(why)), "the page says the same");
        assert!(app.apply(vec![Action::Revert(0, three[1].slot())]).is_none());
        assert_eq!(held(&app, &three, 0), [Some(1), Some(2), Some(3)], "back as opened");
        // the copies in step moved apart in Expert mode, the setting held by the copy apart alone: changing that copy is
        // refused, and the words say to change the setting, which the copies in step follow
        let (mut app, three) = with_copies(0, 4, 0);
        app.prefs.expert = true;
        app.apply(vec![Action::Set(0, three[0].slot(), 4)]);
        app.apply(vec![Action::Set(0, three[2].slot(), 9)]);
        assert_eq!(held(&app, &three, 0), [Some(4), Some(4), Some(9)]);
        app.prefs.expert = false;
        let why = app.apply(vec![Action::Set(0, three[1].slot(), 5)]).expect("refused");
        assert!(why.contains(&format!("Change {} instead", three[0].name)), "{why}");
        assert_eq!(held(&app, &three, 0), [Some(4), Some(4), Some(9)]);
        // Expert mode makes it, and the windows list it
        app.prefs.expert = true;
        assert!(app.apply(vec![Action::Set(0, three[1].slot(), 5)]).is_none());
        assert!(app.acceptance_issues().iter().any(|i| i.kind == IssueKind::Copy && i.slot == three[0].slot() && i.section == 0));
    }

    /// Where a set's shooting mode is known (`camera.live_mode`, `copy_for`), it is checked, never used to decide what
    /// follows (whether the camera moves the other modes' copies too is a setting of its own no proof has read): the
    /// copies in step follow as where it is not known, the other mode's among them, and a copy in step is reverted only
    /// with its setting. An edit or a Revert that would part the setting from its mode's copy is refused outside Expert
    /// mode, with why, though another copy holds the value (the weaker rule would pass it), in a memory set by its own
    /// mode; in Expert mode it is made, listed, and put back by the windows' fix.
    #[test]
    fn with_the_mode_known_the_copy_for_it_is_checked() {
        let (mut app, _) = with_copies(0, 0, 0);
        let (first, second) = with_modes(&mut app, true);
        let three = [setting(&app, MAIN), setting(&app, STILLS), setting(&app, MOVIE)];
        let (note, _) = app.copy_note(&three[1], 0).unwrap();
        assert!(note.contains("they held the same value when this file was opened or read, so the editor keeps them together") && note.contains("Expert mode"), "{note}");
        assert!(app.copy_note(&three[2], 0).unwrap().0.starts_with("Changing this changes"), "the other mode's copy in step follows too");
        // what follows: the copies in step, the other mode's among them, in one step
        app.apply(vec![Action::Set(0, three[0].slot(), 6)]);
        assert_eq!(held(&app, &three, 0), [Some(6); 3]);
        assert_eq!(app.undo.len(), 1);
        // the stills copy's record put back by itself would part the setting from its mode's copy: refused, though the
        // movie copy holds the value; the page says the same
        let steps = app.undo.len();
        let why = app.apply(vec![Action::Revert(0, (three[1].id, None))]).expect("refused");
        assert!(why.starts_with("Not changed") && why.contains(&format!("this file was saved in {first} mode, and in {first} mode the camera always holds")), "{why}");
        assert!(why.contains("Change or revert"), "what to do: {why}");
        assert_eq!((held(&app, &three, 0), app.undo.len()), ([Some(6); 3], steps));
        assert_eq!(answer(&mut app, "revert_record", json!({ "section": 0, "id": three[1].id })).status, 409);
        // the movie copy's record put back by itself is as a camera writes it
        assert!(app.apply(vec![Action::Revert(0, (three[2].id, None))]).is_none());
        assert_eq!(held(&app, &three, 0), [Some(6), Some(6), Some(0)]);
        app.undo();
        // the Revert of a copy in step is its setting's, the mode known or not
        app.apply(vec![Action::Set(0, three[1].slot(), 5)]);
        assert_eq!(held(&app, &three, 0), [Some(5); 3]);
        app.apply(vec![Action::Revert(0, three[1].slot())]);
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
        app.undo();
        app.undo();
        assert_eq!(held(&app, &three, 0), [Some(6); 3]);
        // a memory set of the second mode: its movie copy is the one checked
        let m = app.schema.camera.modes()[1].1[0];
        app.apply(vec![Action::Set(m, three[0].slot(), 2)]);
        assert_eq!(held(&app, &three, m), [Some(2); 3]);
        assert!(app.apply(vec![Action::Revert(m, (three[1].id, None))]).is_none(), "the stills copy apart in a {second} memory set");
        let why = app.apply(vec![Action::Revert(m, (three[2].id, None))]).expect("refused");
        assert!(why.contains(&format!("is a {second} memory set")), "{why}");
        assert_eq!(held(&app, &three, m), [Some(2), Some(0), Some(2)]);
        // Expert mode: made, then listed in the windows with a way back
        app.prefs.expert = true;
        app.apply(vec![Action::Set(0, three[1].slot(), 9)]);
        assert_eq!(held(&app, &three, 0), [Some(6), Some(9), Some(6)]);
        app.prefs.expert = false;
        for issues in [app.acceptance_issues(), app.write_issues()] {
            let one = issues.iter().find(|i| i.kind == IssueKind::Copy && i.section == 0).expect("listed");
            assert!(one.slot == three[0].slot() && one.reason.contains(&format!("in {first} mode the camera keeps this value in {}", three[1].name)), "{}", one.reason);
        }
        let issues = app.write_issues();
        let one = issues.iter().find(|i| i.kind == IssueKind::Copy && i.section == 0).unwrap();
        let (words, fix) = app.issue_fix(one).expect("a way back");
        assert_eq!(words, COPIES_BACK_IN_STEP);
        app.apply(fix);
        assert_eq!(held(&app, &three, 0), [Some(6); 3]);
        assert!(app.write_issues().iter().all(|i| !(i.kind == IssueKind::Copy && i.section == 0)));
        // with no mode known, the stills copy's record put back by itself is made: the movie copy holds the value
        app.schema.camera.live_mode = None;
        app.schema_gen += 1;
        assert!(app.apply(vec![Action::Revert(0, (three[1].id, None))]).is_none());
        assert_eq!(held(&app, &three, 0), [Some(6), Some(0), Some(6)]);
    }

    /// A file whose setting differs from the copy for its mode is listed in the save and write windows, edited or not,
    /// though another copy holds its value (the rule where no mode is known would pass it), its rows say it is out of
    /// step, and the windows' fix sets that copy to the setting's value; the same values in a file saved in the other
    /// mode are as a camera writes them.
    #[test]
    fn a_file_out_of_step_with_its_mode_is_listed() {
        let (mut app, _) = with_copies(0, 4, 0);
        assert!(app.acceptance_issues().iter().all(|i| i.kind != IssueKind::Copy), "no mode known: the movie copy holds it");
        let (first, _) = with_modes(&mut app, true);
        let three = [setting(&app, MAIN), setting(&app, STILLS), setting(&app, MOVIE)];
        for issues in [app.acceptance_issues(), app.write_issues()] {
            let one = issues.iter().find(|i| i.kind == IssueKind::Copy && i.section == 0).expect("listed though nothing was edited");
            assert!(one.slot == three[0].slot() && one.reason.contains("it was so when the file was opened"), "{}", one.reason);
        }
        let (note, _) = app.copy_note(&three[0], 0).unwrap();
        assert!(note.starts_with(&format!("Out of step: this file was saved in {first} mode")), "{note}");
        assert_eq!(app.web_row(0, std::slice::from_ref(&three[0]))["copy_note"], json!(note));
        // the memory sets of the second mode hold the setting at its movie copy's value: not listed
        let m = app.schema.camera.modes()[1].1[0];
        assert!(app.acceptance_issues().iter().all(|i| i.section != m));
        // the fix: the stills copy at the setting's value
        let issues = app.acceptance_issues();
        let one = issues.iter().find(|i| i.kind == IssueKind::Copy && i.section == 0).unwrap();
        let (_, fix) = app.issue_fix(one).expect("a way back");
        assert!(app.apply(fix).is_none());
        assert_eq!(held(&app, &three, 0), [Some(0), Some(0), Some(0)]);
        assert!(app.acceptance_issues().iter().all(|i| !(i.kind == IssueKind::Copy && i.section == 0)));
        // saved in the second mode: the movie copy is the one, and it holds the value
        let (mut app, _) = with_copies(0, 4, 0);
        with_modes(&mut app, false);
        assert!(app.acceptance_issues().iter().all(|i| !(i.kind == IssueKind::Copy && i.section == 0)));
    }

    /// A live record holding a value the definition's modes do not name leaves the live settings' mode unknown: the
    /// weaker check stands there (the setting equal to at least one copy), and a copy in step is reverted only with its
    /// setting, as everywhere.
    #[test]
    fn a_mode_not_named_falls_back_to_the_weaker_check() {
        let (mut app, _) = with_copies(0, 4, 0);
        with_modes(&mut app, true);
        assert!(app.acceptance_issues().iter().any(|i| i.kind == IssueKind::Copy && i.section == 0), "named: listed");
        let lm = app.schema.camera.live_mode.clone().unwrap();
        let s = setting(&app, &lm.key);
        let unnamed = s.values.iter().map(|(v, _)| *v).find(|v| !lm.modes.contains_key(&v.to_string())).expect("a value no mode names");
        as_opened(&mut app, |c| c.sections[0].get_mut(s.id).unwrap().put(s.index, unnamed).unwrap());
        assert!(app.section_mode(&app.doc.as_ref().unwrap().edited, 0).is_none());
        assert!(app.acceptance_issues().iter().all(|i| !(i.kind == IssueKind::Copy && i.section == 0)), "not named: the movie copy holds the value");
        let (mut app, three) = with_copies(0, 0, 0);
        with_modes(&mut app, true);
        as_opened(&mut app, |c| c.sections[0].get_mut(s.id).unwrap().put(s.index, unnamed).unwrap());
        app.apply(vec![Action::Set(0, three[1].slot(), 5)]);
        assert_eq!(held(&app, &three, 0), [Some(5); 3]);
        app.apply(vec![Action::Revert(0, three[1].slot())]);
        assert_eq!(held(&app, &three, 0), [Some(0); 3], "the copy's Revert is the setting's");
    }

    /// The live record that says the shooting mode, changed, changes which copy every setting there is checked against:
    /// a change of it that leaves a setting apart from the new mode's copy is refused outside Expert mode, with why.
    #[test]
    fn changing_the_mode_record_is_checked() {
        let (mut app, _) = with_copies(0, 0, 4);
        let (_, second) = with_modes(&mut app, true);
        let three = [setting(&app, MAIN), setting(&app, STILLS), setting(&app, MOVIE)];
        let lm = app.schema.camera.live_mode.clone().unwrap();
        let mode = mode_record_proved(&mut app);
        assert!(!app.locked(&mode, 0));
        let movie = lm.modes.iter().find(|(_, m)| **m == second).map(|(v, _)| v.parse::<i64>().unwrap()).unwrap();
        let why = app.apply(vec![Action::Set(0, mode.slot(), movie)]).expect("refused");
        assert!(why.contains(&format!("this file was saved in {second} mode")), "{why}");
        assert_eq!(held(&app, &three, 0), [Some(0), Some(0), Some(4)]);
        // with the movie copy at the setting's value it is made
        let (mut app, _) = with_copies(0, 0, 0);
        with_modes(&mut app, true);
        mode_record_proved(&mut app);
        assert!(app.apply(vec![Action::Set(0, mode.slot(), movie)]).is_none());
    }

    /// The mode record proved, so that only the copies' check stands in the way of changing or copying it.
    fn mode_record_proved(app: &mut App) -> Setting {
        let lm = app.schema.camera.live_mode.clone().unwrap();
        let proof = app.schema.settings.iter().find_map(|s| s.proved.clone()).unwrap();
        for s in app.schema.settings.iter_mut().filter(|s| s.key == lm.key) {
            (s.proved, s.disputed, s.unproved_reason, s.unproved_sets) = (Some(proof.clone()), false, None, None);
        }
        app.schema_gen += 1;
        setting(app, &lm.key)
    }

    /// Several rows copied at once (Copy all shown rows, a memory's recall), the window's and the page's: each place of a
    /// setting kept in more than one record takes what the other file holds, a copy equal in both files included, which
    /// then never follows its setting (the reviewer's case: A saved in the first mode at (0, 0, 0), B at (3, 3, 0): A ends
    /// at B's (3, 3, 0), not (3, 3, 3)). A copy that would leave the setting apart from its mode's copy (B saved in the
    /// second mode, its shooting-mode row left out) is refused, saying to copy that row too or to use Expert mode, and is
    /// made with the row.
    #[test]
    fn a_copy_of_rows_keeps_each_place_as_the_other_file_holds_it() {
        let (mut app, _) = with_copies(0, 0, 0);
        let (_, second) = with_modes(&mut app, true);
        let mode = mode_record_proved(&mut app);
        let three = [setting(&app, MAIN), setting(&app, STILLS), setting(&app, MOVIE)];
        let put = |c: &mut CamSet, si: usize, vals: [i64; 3]| for (s, x) in three.iter().zip(vals) { c.sections[si].get_mut(s.id).unwrap().put(s.index, x).unwrap(); };
        let mut b = app.doc.as_ref().unwrap().original.clone();
        put(&mut b, 0, [3, 3, 0]);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b.clone()));
        // the window's Copy all shown rows
        let mut acts: Vec<Action> = three.iter().flat_map(|s| app.copy_row(std::slice::from_ref(s), Col::b(0), Col::a(0))).collect();
        app.pin_families(None, 0, &mut acts);
        assert!(app.apply(acts).is_none());
        assert_eq!(held(&app, &three, 0), [Some(3), Some(3), Some(0)]);
        app.undo();
        // the page's
        let r = answer(&mut app, "copy_rows", json!({ "from": ["b", 0], "to": ["a", 0], "keys": [MAIN, STILLS, MOVIE] }));
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        assert_eq!(held(&app, &three, 0), [Some(3), Some(3), Some(0)]);
        app.undo();
        // a memory of the first mode holding (3, 3, 0) recalled into the live settings, in the window and on the page
        let m = app.dial_sets()[0];
        let filled = app.schema.settings.iter().find(|s| s.in_sets && s.area == "set" && s.values.iter().any(|(_, l)| l == "Empty") && s.values.iter().any(|(_, l)| l.starts_with("Registered"))).cloned().unwrap();
        let reg = filled.values.iter().find_map(|(v, l)| l.starts_with("Registered").then_some(*v)).unwrap();
        as_opened(&mut app, |c| {
            c.sections[m].get_mut(filled.id).unwrap().put(filled.index, reg).unwrap();
            put(c, m, [3, 3, 0]);
        });
        let mut acts: Vec<Action> = app.memory_rows().iter().flat_map(|r| app.copy_row(&r.2, Col::a(m), Col::a(0))).collect();
        app.pin_families(Some(m), 0, &mut acts);
        assert!(app.apply(acts).is_none());
        assert_eq!(held(&app, &three, 0), [Some(3), Some(3), Some(0)]);
        app.undo();
        let r = answer(&mut app, "recall", json!({ "memory": m }));
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        assert_eq!(held(&app, &three, 0), [Some(3), Some(3), Some(0)]);
        app.undo();
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
        // B saved in the second mode at (3, 0, 3): its rows without its shooting-mode row would leave A's setting apart
        // from the first mode's copy; refused, in the window and on the page, and nothing changed
        let lm = app.schema.camera.live_mode.clone().unwrap();
        let movie = lm.modes.iter().find(|(_, x)| **x == second).map(|(v, _)| v.parse::<i64>().unwrap()).unwrap();
        put(&mut b, 0, [3, 0, 3]);
        b.sections[0].get_mut(mode.id).unwrap().put(mode.index, movie).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        let mut acts: Vec<Action> = three.iter().flat_map(|s| app.copy_row(std::slice::from_ref(s), Col::b(0), Col::a(0))).collect();
        app.pin_families(None, 0, &mut acts);
        let why = app.apply(acts).expect("refused");
        assert!(why.starts_with("Not copied") && why.contains(&format!("Copy the {} row too", mode.name)) && why.contains("Expert mode"), "{why}");
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
        let r = answer(&mut app, "copy_rows", json!({ "from": ["b", 0], "to": ["a", 0], "keys": [MAIN, STILLS, MOVIE] }));
        assert_eq!((r.status, body!(r)["error"].clone()), (409, json!(why)));
        // with the shooting-mode row, the file is in B's mode and holds B's values
        let r = answer(&mut app, "copy_rows", json!({ "from": ["b", 0], "to": ["a", 0], "keys": [MAIN, STILLS, MOVIE, mode.key] }));
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        assert_eq!(held(&app, &three, 0), [Some(3), Some(0), Some(3)]);
        assert_eq!(app.section_mode(&app.doc.as_ref().unwrap().edited, 0), Some(second));
    }

    /// A Set that leaves its own record as it is changes nothing: outside a copy of several rows it does not pass the
    /// lock guard for a view-only copy, and it never takes the copy's setting and the copies in step along (the
    /// reviewer's case: a view-only copy changed alone to 2 in Expert mode, the setting and the other copy at 0, then
    /// set to 2 again outside it, which once made all three 2 and an undo step).
    #[test]
    fn a_set_that_changes_nothing_spreads_nothing() {
        let (mut app, three) = with_copies(0, 0, 0);
        for s in app.schema.settings.iter_mut().filter(|s| s.key == MOVIE) {
            s.proved = None;
        }
        app.schema_gen += 1;
        app.prefs.expert = true;
        app.apply(vec![Action::Set(0, three[2].slot(), 2)]);
        app.prefs.expert = false;
        assert_eq!(held(&app, &three, 0), [Some(0), Some(0), Some(2)]);
        let steps = app.undo.len();
        let why = app.apply(vec![Action::Set(0, three[2].slot(), 2)]).expect("view only");
        assert!(why.starts_with("View only"), "{why}");
        assert_eq!((held(&app, &three, 0), app.undo.len()), ([Some(0), Some(0), Some(2)], steps));
        // the copy free to change: the same Set still changes nothing anywhere
        let (mut app, three) = with_copies(0, 0, 0);
        app.prefs.expert = true;
        app.apply(vec![Action::Set(0, three[1].slot(), 2)]);
        app.prefs.expert = false;
        let steps = app.undo.len();
        assert!(app.apply(vec![Action::Set(0, three[1].slot(), 2)]).is_none());
        assert_eq!((held(&app, &three, 0), app.undo.len()), ([Some(0), Some(2), Some(0)], steps));
    }

    /// A whole memory recalled into, or the live settings registered into, a memory of another shooting mode than the
    /// file was saved in, which would leave a file no camera writes, is refused in words true of the Memories page (it
    /// has no shooting-mode row to copy): the memory's mode, the file's, that the camera recalls or registers a mode's
    /// memories only in that mode, and that Expert mode copies it all the same; in the window and on the page.
    #[test]
    fn a_recall_or_register_across_modes_says_why() {
        let (mut app, _) = with_copies(0, 0, 0);
        let (first, second) = with_modes(&mut app, false);
        let three = [setting(&app, MAIN), setting(&app, STILLS), setting(&app, MOVIE)];
        let put = |c: &mut CamSet, si: usize, vals: [i64; 3]| for (s, x) in three.iter().zip(vals) { c.sections[si].get_mut(s.id).unwrap().put(s.index, x).unwrap(); };
        let m = app.dial_sets()[0];
        assert_eq!(app.schema.camera.memory_mode(m), Some(first.as_str()));
        let name = app.schema.camera.target_name(m);
        let filled = app.schema.settings.iter().find(|s| s.in_sets && s.area == "set" && s.values.iter().any(|(_, l)| l == "Empty") && s.values.iter().any(|(_, l)| l.starts_with("Registered"))).cloned().unwrap();
        let reg = filled.values.iter().find_map(|(v, l)| l.starts_with("Registered").then_some(*v)).unwrap();
        // recalled: the first mode's memory into a file saved in the second
        as_opened(&mut app, |c| {
            c.sections[m].get_mut(filled.id).unwrap().put(filled.index, reg).unwrap();
            put(c, m, [3, 3, 0]);
        });
        let mut acts: Vec<Action> = app.memory_rows().iter().flat_map(|r| app.copy_row(&r.2, Col::a(m), Col::a(0))).collect();
        app.pin_families(Some(m), 0, &mut acts);
        let why = app.apply(acts).expect("refused");
        assert_eq!(why, format!("Not recalled: {name} is a {first} memory and this file was saved in {second} mode; the camera recalls a mode's memories only in that mode, so these values would leave a file no camera writes. Expert mode (⚙ Settings > Editing & Compare) copies it all the same."));
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
        let r = answer(&mut app, "recall", json!({ "memory": m }));
        assert_eq!((r.status, body!(r)["error"].clone()), (409, json!(why)));
        // registered: the live settings, as the second mode keeps them, into the first mode's memory
        as_opened(&mut app, |c| { put(c, 0, [3, 0, 3]); put(c, m, [0, 0, 0]); });
        let mut acts: Vec<Action> = app.memory_rows().iter().flat_map(|r| app.copy_row(&r.2, Col::a(0), Col::a(m))).collect();
        app.pin_families(Some(0), m, &mut acts);
        let why = app.apply(acts).expect("refused");
        assert!(why.starts_with(&format!("Not registered: {name} is a {first} memory and this file was saved in {second} mode; the camera registers a mode's memories only in that mode")) && why.contains("Expert mode") && !why.contains("row too"), "{why}");
        assert_eq!(held(&app, &three, m), [Some(0); 3]);
        let r = answer(&mut app, "register", json!({ "memory": m }));
        assert_eq!((r.status, body!(r)["error"].clone()), (409, json!(why)));
    }

    /// The page's "activate" (a greyed-out setting's switch) says a refusal as the other handlers do: 409 with the reason,
    /// the status keeping it, nothing changed.
    #[test]
    fn the_pages_activate_says_a_refusal() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        // a greyed-out setting whose switch is a record a setting of its own holds whole, made view only
        let (grey, rule) = app.schema.settings.iter().filter(|s| kept_in(s, 0)).find_map(|s| {
            let r = s.inactive_when.clone()?;
            app.schema.settings.iter().any(|o| o.slot() == (r.record, None) && o.area == "global").then(|| (s.clone(), r))
        }).expect("a greyed-out setting");
        for o in app.schema.settings.iter_mut().filter(|o| o.slot() == (rule.record, None)) {
            o.proved = None;
        }
        app.schema_gen += 1;
        // the switch at a value that greys the setting out, as the file was opened, so the change is a real one
        let switch = app.schema.settings.iter().find(|o| o.slot() == (rule.record, None)).cloned().unwrap();
        let off = switch.values.iter().map(|(v, _)| *v).find(|v| rule.unlock != Some(*v) && rule.inactive(Some(*v))).unwrap();
        as_opened(&mut app, |c| c.sections[0].get_mut(rule.record).unwrap().put(None, off).unwrap());
        let before = app.doc.as_ref().unwrap().value(0, (rule.record, None));
        let r = answer(&mut app, "activate", json!({ "target": 0, "key": grey.key }));
        let error = body!(r)["error"].as_str().unwrap_or("").to_string();
        assert_eq!(r.status, 409, "{}", String::from_utf8_lossy(&r.body));
        assert!(error.starts_with("View only") && app.status == error, "{error} / {}", app.status);
        assert_eq!(app.doc.as_ref().unwrap().value(0, (rule.record, None)), before);
    }

    #[test]
    fn slot_locked_why_flags_unverified_blocker_outside_expert_mode() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let (slot, proven) = app.schema.settings.iter()
            .find(|s| kept_in(s, 0) && !app.locked(s, 0))
            .map(|s| (s.slot(), s.proved.clone()))
            .expect("a camera-proved setting");
        assert!(app.slot_locked_why(0, slot).is_none());
        for s in app.schema.settings.iter_mut().filter(|s| s.slot() == slot) {
            if let Some(p) = &mut s.proved {
                p.evidence_tier = Some("unverified".into());
            } else {
                s.proved = proven.clone();
            }
        }
        app.schema_gen += 1;
        assert!(app.slot_locked_why(0, slot).is_some_and(|w| w.starts_with("View only")));
        app.prefs.expert = true;
        assert!(app.slot_locked_why(0, slot).is_none());
    }

    /// The Expert-mode dead end: a copy changed by itself, its setting left as the file held it, the other copy still
    /// holding the setting's value: a normal difference, never listed. Outside Expert mode its Revert is its setting's,
    /// which puts all three back; after a save, the copy is put back in step with its setting, in words that say so.
    #[test]
    fn a_copy_changed_alone_in_expert_mode() {
        let (mut app, three) = with_copies(0, 0, 0);
        app.prefs.expert = true;
        app.apply(vec![Action::Set(0, three[1].slot(), 5)]);
        app.prefs.expert = false;
        assert!(app.write_issues().iter().all(|i| i.kind != IssueKind::Copy), "the movie copy holds the setting's value");
        let r = answer(&mut app, "revert", json!({ "target": 0, "key": STILLS }));
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
        // the setting changed, then the copy apart from it in Expert mode, and the file saved so: Revert changes nothing,
        // and what puts the copy back is "Back in step with" its setting, its hover true to that
        app.apply(vec![Action::Set(0, three[0].slot(), 7)]);
        app.prefs.expert = true;
        app.apply(vec![Action::Set(0, three[1].slot(), -1)]);
        app.prefs.expert = false;
        let d = app.doc.as_mut().unwrap();
        d.original = d.edited.clone();
        let (words, fix) = app.put_back_choice(std::slice::from_ref(&three[1]), 0).expect("offered");
        assert_eq!(words, format!("Back in step with {}", three[0].name));
        let hover = App::put_back_hover(&words);
        assert!(hover.starts_with(&format!("Sets this copy to the value {} holds now", three[0].name)) && !hover.contains("what the camera wrote"), "{hover}");
        let row = app.web_row(0, std::slice::from_ref(&three[1]));
        assert_eq!((row["put_back"].clone(), row["put_back_why"].clone()), (json!(words), json!(hover)));
        app.apply(fix);
        assert_eq!(held(&app, &three, 0), [Some(7); 3]);
        assert!(App::put_back_hover(REVERT_TO_CAMERA).contains("what the camera wrote"));
    }

    /// A copy whose setting the definition does not name says so in words, never by the key it names, outside Expert
    /// mode; it is view only, as the editor cannot keep the two in step.
    #[test]
    fn a_copy_of_a_setting_not_named_says_so_in_words() {
        let (mut app, _) = with_copies(0, 0, 0);
        for s in app.schema.settings.iter_mut().filter(|s| s.key == STILLS) {
            s.copy_of = Some("global:0x7ffe".into());
        }
        app.schema_gen += 1;
        let s = setting(&app, STILLS);
        let (why, _) = app.locked_why(&s, 0).expect("view only");
        assert!(why.starts_with("View only: linked to another camera setting") && !why.contains("0x7ffe") && !why.contains("global:"), "{why}");
        assert!(app.locked(&s, 0));
    }

    /// A file no camera wrote that way (the setting holding none of its copies' values): listed in the save and write
    /// windows whenever the file holds it, edited or not, with what to do, and its rows say so; a normal difference
    /// between the copies is not listed. One made so in Expert mode is put back by putting its copies back in step.
    #[test]
    fn a_setting_none_of_its_copies_holds_is_listed() {
        let (mut app, three) = with_copies(1, 2, 3);
        for issues in [app.acceptance_issues(), app.write_issues()] {
            let main = issues.iter().find(|i| i.kind == IssueKind::Copy && i.section == 0).expect("listed though nothing was edited");
            assert_eq!(main.slot, three[0].slot());
            assert!(main.reason.contains("none of them holds it") && main.reason.contains("it was so when the file was opened"), "{}", main.reason);
            assert!(app.issue_fix(main).is_none(), "no copy was in step with it to put back");
            assert!(issues.iter().any(|i| i.kind == IssueKind::Copy && i.section == 1), "the memory sets too");
        }
        for s in &three {
            let (note, _) = app.copy_note(s, 0).unwrap();
            assert!(note.starts_with("Out of step"), "{note}");
        }
        assert!(app.web_row(0, std::slice::from_ref(&three[0]))["copy_note"].as_str().unwrap().starts_with("Out of step"));
        app.apply(vec![Action::Set(0, three[0].slot(), 4)]);
        assert!(app.acceptance_issues().iter().any(|i| i.kind == IssueKind::Copy && i.slot == three[0].slot() && i.section == 0));
        // a normal difference: the stills copy apart
        let (app, _) = with_copies(0, 4, 0);
        assert!(app.acceptance_issues().iter().all(|i| i.kind != IssueKind::Copy));
        // made so in Expert mode: listed with its fix, which puts the copies in step back at its value
        let (mut app, three) = with_copies(0, 0, 0);
        app.prefs.expert = true;
        app.apply(vec![Action::Set(0, three[1].slot(), -1), Action::Set(0, three[2].slot(), -2)]);
        app.prefs.expert = false;
        let issues = app.acceptance_issues();
        let main = issues.iter().find(|i| i.kind == IssueKind::Copy && i.section == 0).expect("listed");
        assert!(main.reason.contains("put its copies back in step"), "{}", main.reason);
        let (words, fix) = app.issue_fix(main).expect("a fix");
        assert_eq!(words, COPIES_BACK_IN_STEP);
        app.apply(fix);
        assert_eq!(held(&app, &three, 0), [Some(0); 3]);
    }

    /// A copy whose record has another shape than it was mapped in takes no value, whichever way one comes (its setting
    /// changed, the copy changed and taking others along, a put-back), and the status says so.
    #[test]
    fn a_copy_of_another_shape_is_left_and_said() {
        let (mut app, three) = with_copies(0, 0, 0);
        for s in app.schema.settings.iter_mut().filter(|s| s.key == MOVIE) {
            s.count += 1;
        }
        app.schema_gen += 1;
        let said = "was not changed with it, as its format in this firmware differs from what this definition expects";
        app.apply(vec![Action::Set(0, three[0].slot(), 2)]);
        assert_eq!(held(&app, &three, 0), [Some(2), Some(2), Some(0)]);
        assert!(app.status.contains(said), "{}", app.status);
        app.undo();
        app.apply(vec![Action::Set(0, three[1].slot(), 3)]);
        assert_eq!(held(&app, &three, 0), [Some(3), Some(3), Some(0)]);
        assert!(app.status.contains(said), "{}", app.status);
        // a put-back aimed at it: left, and said; the detail panel and the page offer none for it alone
        app.status.clear();
        app.apply(vec![Action::Set(0, three[2].slot(), 3)]);
        assert_eq!(held(&app, &three, 0), [Some(3), Some(3), Some(0)]);
        assert!(app.status.contains(said), "{}", app.status);
        let d = app.doc.as_mut().unwrap();
        d.original = d.edited.clone();
        assert!(app.put_back_choice(&[setting(&app, MOVIE)], 0).is_none());
        let r = answer(&mut app, "restore", json!({ "target": 0, "key": MOVIE }));
        assert_eq!(r.status, 409);
        assert!(String::from_utf8_lossy(&r.body).contains("format in this firmware differs from what this definition expects"), "{}", String::from_utf8_lossy(&r.body));
        // the fix for a setting out of step leaves it out too
        assert!(app.back_in_step(&three[0], 0).iter().all(|a| !matches!(a, Action::Set(_, slot, _) if *slot == three[2].slot())));
    }

    /// A copy that shares its setting's name and place (ISO AUTO Max and its stills copy, in the shipped definition) is
    /// never linked with it into one row: the setting's row is its own, the copy has a row of its own, which says it
    /// takes the other row along; nothing drags the copy along by label, in Expert mode either.
    #[test]
    fn a_copy_with_its_settings_name_is_a_row_of_its_own() {
        let (mut app, three) = with_copies(0, 0, 0);
        let main = three[0].clone();
        for s in app.schema.settings.iter_mut().filter(|s| s.key == STILLS) {
            (s.name, s.row, s.row_at, s.under_option, s.row_mode, s.group, s.tab) = (main.name.clone(), main.row.clone(), main.row_at.clone(), main.under_option.clone(), main.row_mode.clone(), main.group.clone(), main.tab.clone());
        }
        app.schema_gen += 1;
        let copy = setting(&app, STILLS);
        assert!(copy.same_place(&main) && copy.name == main.name && !copy.links_with(&main) && !main.links_with(&copy));
        let linked = app.web_linked(0, MAIN).unwrap();
        assert_eq!(linked.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), vec![MAIN], "the setting's row holds it alone");
        assert_eq!(app.web_linked(0, STILLS).unwrap().iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), vec![STILLS]);
        assert!(app.web_row(0, &linked)["locked"].is_null() && app.web_row(0, &linked)["editable"] == json!(true));
        let (note, _) = app.copy_note(&copy, 0).unwrap();
        assert!(note.starts_with(&format!("Changing this changes the other {} row", main.name)), "{note}");
        // the window's rows: the setting and its copy in rows of their own
        let rows: Vec<Vec<String>> = app.tab_groups(&main.tab).into_iter().filter(|(_, family, _)| !family).flat_map(|(_, _, r)| r).filter(|r| r.iter().any(|s| s.key == MAIN || s.key == STILLS))
            .map(|r| r.into_iter().map(|s| s.key).collect()).collect();
        assert!(rows.iter().all(|r| r.len() == 1), "{rows:?}");
        // the page's set changes the setting, and the copy follows it as a copy, not as a linked row
        assert_eq!(answer(&mut app, "set", json!({ "target": 0, "key": MAIN, "value": 5 })).status, 200);
        assert_eq!(held(&app, &three, 0), [Some(5); 3]);
        // Expert mode: a copy that differed in the file as opened is not dragged along by the setting's label
        let (mut app, three) = with_copies(0, 1, 0);
        for s in app.schema.settings.iter_mut().filter(|s| s.key == STILLS) {
            (s.name, s.row, s.row_at, s.under_option, s.row_mode, s.group, s.tab) = (main.name.clone(), main.row.clone(), main.row_at.clone(), main.under_option.clone(), main.row_mode.clone(), main.group.clone(), main.tab.clone());
        }
        app.schema_gen += 1;
        app.prefs.expert = true;
        let linked = app.web_linked(0, MAIN).unwrap();
        app.apply(vec![Action::Set(0, linked[0].slot(), 6)]);
        assert_eq!(held(&app, &three, 0), [Some(6), Some(1), Some(6)]);
    }

    /// A setting no menu of the camera writes (`unproved_reason.kind` "not_on_camera", marked here on a setting the
    /// sample can change) is view only outside Expert mode with its reason, in the window, the page and Compare's copy;
    /// Expert mode changes it, and the write window lists the change as not checked on the camera. The shipped
    /// definition's PP7 to PP9 parameters are such settings.
    #[test]
    fn a_setting_no_menu_writes_is_view_only_outside_expert_mode() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let (s, v) = crate::write::safety_tests::changeable(&app);
        let why = "No menu of this body writes it (made here).";
        for x in app.schema.settings.iter_mut().filter(|x| x.key == s.key) {
            x.proved = None;
            x.unproved_reason = Some(camset_editor::schema::UnprovedReason { kind: "not_on_camera".into(), why: why.into() });
        }
        app.schema_gen += 1;
        let s = setting(&app, &s.key);
        let cur = app.doc.as_ref().unwrap().value(0, s.slot());
        assert_eq!(app.locked_why(&s, 0), Some((NOT_ON_CAMERA_LOCK.to_string(), why.to_string())));
        assert!(app.locked(&s, 0) && app.locked(&s, 1), "the lists' quick check says the same, in every set");
        app.apply(vec![Action::Set(0, s.slot(), v)]);
        assert_eq!((app.doc.as_ref().unwrap().value(0, s.slot()), app.status.as_str()), (cur, NOT_ON_CAMERA_LOCK));
        let row = app.web_row(0, std::slice::from_ref(&s));
        assert_eq!((row["editable"].clone(), row["locked"].as_str(), row["locked_why"].as_str()), (json!(false), Some(NOT_ON_CAMERA_LOCK), Some(why)));
        assert_eq!(answer(&mut app, "set", json!({ "target": 0, "key": s.key, "value": v })).status, 409);
        assert!(!app.cell_editable(Col::a(0), std::slice::from_ref(&s)));
        let mut b = app.doc.as_ref().unwrap().original.clone();
        b.sections[0].get_mut(s.id).unwrap().put(s.index, v).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        assert!(app.copy_row(std::slice::from_ref(&s), Col::b(0), Col::a(0)).is_empty());
        assert_eq!(app.copy_txn.copy_skipped.get().locked, 1, "counted, and said");
        app.apply(Vec::new());
        assert!(app.status.contains("it is view-only because it has not been verified on a camera body yet") && app.status.contains("Unlock via View ▸ Unlock unverified settings or Expert mode to copy it"), "what to do: {}", app.status);
        // the page's Compare hides unedited off-camera rows outside Expert mode
        let j = body!(answer(&mut app, "compare", json!({ "cols": [["b", 0], ["a", 0]], "q": s.name, "diff_filter": "all" })));
        assert!(j["rows"].as_array().unwrap().iter().all(|r| r["key"] != s.key.as_str()), "off-camera row hidden outside Expert mode: {j}");
        // Expert mode changes it, and the write window lists it as not checked on the camera
        app.prefs.expert = true;
        assert!(app.locked_why(&s, 0).is_none() && app.cell_editable(Col::a(0), std::slice::from_ref(&s)));
        app.apply(vec![Action::Set(0, s.slot(), v)]);
        assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), Some(v));
        assert!(app.acceptance_issues().iter().any(|i| i.slot == s.slot() && i.kind == IssueKind::NotChecked));
        // the shipped definition: the parameters of the profiles no menu of the a1 II offers
        app.prefs.expert = false;
        app.open_sample_now();
        let none: Vec<&Setting> = app.schema.settings.iter().filter(|x| x.scalar && x.not_on_camera_in(0).is_some()).collect();
        assert!(none.len() >= 150 && none.iter().all(|x| app.locked_why(x, 0).is_some()), "{}", none.len());
    }

    /// Outside Expert mode a setting is changed only where a proof on the camera stands for it: one with no proof is
    /// view only, saying why in its reason's words, or, with no reason, that it has not been checked on a camera yet.
    /// In the shipped definition this locks, beyond the settings no menu writes and the copies, only the
    /// equipment-gated and by-hand network settings the definition gives reasons for, and no text and no My Menu place.
    #[test]
    fn a_setting_no_proof_stands_for_is_view_only_outside_expert_mode() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let (s, _) = crate::write::safety_tests::changeable(&app);
        for x in app.schema.settings.iter_mut().filter(|x| x.key == s.key) {
            x.proved = None;
            x.unproved_reason = None;
        }
        app.schema_gen += 1;
        let s = setting(&app, &s.key);
        let (why, hover) = app.locked_why(&s, 0).expect("view only");
        assert!(why.starts_with("View only: this setting has not been verified on a camera yet") && why.ends_with("Expert mode (⚙ Settings > Editing & Compare) can change it."), "{why}");
        assert_eq!(hover, "Not yet verified on a camera body (view-only unless unlocked).");
        for (kind, words) in [("equipment", "requires an attached accessory"), ("unknown", "controlled by the camera body"), ("state", "managed internally by the camera body"), ("camera_only", "camera body itself writes"), ("network", "directly on the camera body")] {
            for x in app.schema.settings.iter_mut().filter(|x| x.key == s.key) {
                x.unproved_reason = Some(camset_editor::schema::UnprovedReason { kind: kind.into(), why: format!("The {kind} reason.") });
            }
            let (why, hover) = app.locked_why(&setting(&app, &s.key), 0).unwrap();
            assert!(why.contains(words) && hover == format!("The {kind} reason."), "{kind}: {why}");
        }
        // unverified proof tier is also locked outside Expert mode, unlocked in Expert mode, and flagged as NotChecked
        for x in app.schema.settings.iter_mut().filter(|x| x.key == s.key) {
            x.unproved_reason = None;
            x.proved = Some(camset_editor::schema::Proved {
                values: vec![0, 1],
                shared: false,
                sampled: None,
                evidence_tier: Some("unverified".into()),
            });
        }
        let s_unverified = setting(&app, &s.key);
        let (why_unverified, hover_unverified) = app.locked_why(&s_unverified, 0).expect("unverified is view only outside Expert mode");
        assert!(why_unverified.contains("verified on a camera yet") && hover_unverified.contains("Not yet verified"));
        assert!(app.locked(&s_unverified, 0));
        app.prefs.expert = true;
        assert!(app.locked_why(&setting(&app, &s.key), 0).is_none());
        app.prefs.expert = false;
        // the shipped definition: what this locks that a person could change before, beyond the settings no menu writes
        // and the copies; never a text or a My Menu place
        app.open_sample_now();
        let mm = app.schema.camera.my_menu.as_ref().map(|m| m.records.clone()).unwrap_or_default();
        let newly: Vec<&Setting> = app.schema.settings.iter()
            .filter(|x| !x.expert && x.copy_of.is_none() && x.not_on_camera_in(0).is_none() && x.proved.is_none())
            .filter(|x| x.text.is_some() || (x.scalar && (x.range.is_some() || x.values.len() >= 2)))
            .collect();
        assert!(newly.iter().all(|x| app.locked_why(x, 0).is_some() && x.text.is_none() && !mm.contains(&x.id)), "{:?}", newly.iter().map(|x| &x.name).collect::<Vec<_>>());
        assert!(newly.iter().all(|x| x.unproved_reason.as_ref().is_some_and(|u| matches!(u.kind.as_str(), "equipment" | "network" | "skipped"))), "{:?}", newly.iter().map(|x| (&x.name, &x.unproved_reason)).collect::<Vec<_>>());
        assert!(newly.len() <= 11, "{:?}", newly.iter().map(|x| &x.name).collect::<Vec<_>>());
        assert!(app.schema.settings.iter().filter(|x| x.text.is_some() || mm.contains(&x.id)).all(|x| app.locked_why(x, 0).is_none()), "texts and My Menu places stay editable");
    }

    /// `video_system_values`, made here on a setting of the sample with the names its block gives the video systems:
    /// in the live settings a value of the other system than the file's is not offered (window and page), is refused by
    /// the page's set, is not copied by Compare (which says why), and a file holding one already is listed in the write
    /// window, with nothing to revert. In a memory set, which the camera's own files fill with either system's values,
    /// nothing is held back, refused or listed on that ground. A file whose block names no video system offers every
    /// value.
    #[test]
    fn another_video_systems_values_are_held_back_in_the_live_settings() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let sys = app.file_system().expect("the sample's block names its video system");
        let block = crate::test_block();
        let other = block.video_system.as_ref().unwrap().names.values().find(|n| **n != sys).expect("a second system").clone();
        let s = app.schema.settings.iter()
            .filter(|s| s.area == "global" && s.in_sets && s.scalar && s.text.is_none() && s.range.is_none() && s.copies.is_empty() && app.shape_ok_in(s, 0) && app.shape_ok_in(s, 1) && app.locked_why(s, 0).is_none())
            .find(|s| { let cur = app.col_value(Col::a(0), s); cur.is_some() && s.offered(false).len() >= 3 && s.offered(false).iter().any(|(v, _)| Some(*v) == cur) })
            .cloned().expect("a setting of three values or more, kept in the memories");
        let cur = app.col_value(Col::a(0), &s).unwrap();
        let mut others = s.offered(false).into_iter().map(|(v, _)| v).filter(|v| *v != cur);
        let (mine, theirs) = (others.next().unwrap(), others.next().unwrap());
        for x in app.schema.settings.iter_mut().filter(|x| x.key == s.key) {
            x.video_system_values = Some([(sys.clone(), vec![cur, mine]), (other.clone(), vec![theirs])].into_iter().collect());
        }
        app.schema_gen += 1;
        let s = setting(&app, &s.key);
        let offered: Vec<i64> = app.offered_values(&s, 0).into_iter().map(|(v, _)| v).collect();
        assert!(offered.contains(&mine) && offered.contains(&cur) && !offered.contains(&theirs), "{offered:?}");
        assert!(app.offered_values(&s, 1).iter().any(|(v, _)| *v == theirs), "a memory set offers every value");
        let row = app.web_row(0, std::slice::from_ref(&s));
        assert!(row["options"].as_array().unwrap().iter().all(|o| o[0] != json!(theirs)));
        assert!(app.web_row(1, std::slice::from_ref(&s))["options"].as_array().unwrap().iter().any(|o| o[0] == json!(theirs)));
        let r = answer(&mut app, "set", json!({ "target": 0, "key": s.key, "value": theirs }));
        let said = body!(r)["error"].as_str().unwrap_or("").to_string();
        assert_eq!(r.status, 400);
        assert!(said.starts_with("Not changed:") && said.contains(&format!("offered only with the camera set to {other}, and this file was saved with it set to {sys}")), "{said}");
        assert_eq!(answer(&mut app, "set", json!({ "target": 0, "key": s.key, "value": mine })).status, 200);
        assert_eq!(answer(&mut app, "set", json!({ "target": 1, "key": s.key, "value": theirs })).status, 200, "a memory set takes it");
        assert!(app.acceptance_issues().iter().all(|i| i.kind != IssueKind::OtherSystem), "nor is it listed there");
        // Compare: file B holds the other system's value in its live settings; it is not copied, and the status says why
        let mut b = app.doc.as_ref().unwrap().original.clone();
        b.sections[0].get_mut(s.id).unwrap().put(s.index, theirs).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        assert!(app.copy_row(std::slice::from_ref(&s), Col::b(0), Col::a(0)).is_empty());
        assert_eq!(app.copy_txn.copy_skipped.get().other_system, 1);
        app.apply(Vec::new());
        assert!(app.status.contains("another video system than file A was saved with"), "{}", app.status);
        // a file holding one already in its live settings: listed, unchanged, with nothing to revert
        as_opened(&mut app, |c| c.sections[0].get_mut(s.id).unwrap().put(s.index, theirs).unwrap());
        let issues = app.acceptance_issues();
        let one = issues.iter().find(|i| i.kind == IssueKind::OtherSystem).expect("listed");
        assert!(app.issue_fix(one).is_none() && one.slot == s.slot() && one.section == 0);
        // a block that says nothing of the video system: every value, as before
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions").join("ILCE-1M2_fw4.00.json");
        let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        v["camera"]["file"].as_object_mut().unwrap().remove("video_system");
        let without: std::sync::Arc<camset::FileFormat> = std::sync::Arc::new(serde_json::from_value(v["camera"]["file"].clone()).unwrap());
        let c = CamSet::parse(crate::test_support::SAMPLE_BYTES, &without).unwrap();
        as_opened(&mut app, |x| *x = c.clone());
        assert!(app.file_system().is_none());
        assert!(app.offered_values(&s, 0).iter().any(|(v, _)| *v == theirs), "the video system unknown: every value");
    }

    /// What the window draws, as a screen reader is told it: each control's name, role and whether it is off.
    fn drawn(app: &mut App) -> Vec<(String, Role, bool)> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let mut out = Vec::new();
        for _ in 0..2 {
            let o = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(app, ctx, &mut frame));
            out = o.platform_output.accesskit_update.map(|t| t.nodes.iter().filter_map(|(_, n)| n.label().map(|l| (l.to_string(), n.role(), n.is_disabled()))).collect()).unwrap_or_default();
        }
        out
    }

    /// The window's own controls for a view-only setting are off, and say why: the detail panel's options, the Main
    /// page's tile and its row, the My Menu page's box, the Memories page's arrows; the page's rows, tiles, My Menu rows
    /// and Memories cells say the same. A setting that may be changed keeps its controls on.
    #[test]
    fn the_views_hold_a_view_only_setting() {
        let mut app = App::new(vec![], Prefs::default());
        // as before menus, whatever the shipped definition lists (this test is not about the menus)
        crate::test_support::as_before_menus(&mut app);
        app.open_sample_now();
        // a setting of the Main page's first tiles, kept in the memories, with named radio options inline, which the sample lets change
        let pages = app.schema.camera.main_tiles.clone().expect("the a1 II's Main page");
        let s = pages.0[0].tiles.iter().filter(|t| t.keys_for(0).len() == 1).filter_map(|t| app.schema.settings.iter().find(|s| s.key == t.keys_for(0)[0]))
            .find(|s| s.in_sets && s.values.len() >= 2 && s.range.is_none() && s.option_tree().is_none() && !crate::pages::detail::is_ordered_scale(s) && app.tile_changes_in_place(s, 0)).cloned().expect("a tile of one setting");
        // its options but the one held now, whose words other controls show too (the row's value)
        let now = app.col_value(Col::a(0), &s);
        let options: Vec<String> = app.offered_values(&s, 0).into_iter().filter(|(v, _)| Some(*v) != now).map(|(_, l)| l).collect();
        let show = |app: &mut App| { (app.mode, app.view, app.group, app.item, app.item_key) = (Mode::Edit, View::Tab(app.layout_tab(&s).to_string()), Some(app.shown_group_of(&s)), Some(s.name.clone()), Some(s.key.clone())); };
        let off = |said: &[(String, Role, bool)], names: &[String]| -> Vec<bool> {
            said.iter().filter(|(l, r, _)| names.contains(l) && !matches!(r, Role::Label | Role::Unknown)).map(|(_, _, d)| *d).collect()
        };
        show(&mut app);
        let free = off(&drawn(&mut app), &options);
        assert!(!free.is_empty() && free.iter().all(|d| !d), "the options of a setting that may be changed are on: {free:?}");
        // the same setting with no proof: view only outside Expert mode
        for x in app.schema.settings.iter_mut().filter(|x| x.key == s.key) {
            x.proved = None;
        }
        app.schema_gen += 1;
        let s = setting(&app, &s.key);
        show(&mut app);
        let said = drawn(&mut app);
        let locked = off(&said, &options);
        assert!(!locked.is_empty() && locked.iter().all(|d| *d), "the detail panel's options are off: {:?}", said.iter().filter(|(l, r, d)| options.contains(l) && !matches!(r, Role::Label | Role::Unknown) && !d).collect::<Vec<_>>());
        // the Main page: the tile does not change in place, on the page either
        assert!(!app.tile_changes_in_place(&s, 0));
        let m = body!(answer(&mut app, "main", json!({ "target": 0, "set": 0 })));
        assert!(m["tiles"].as_array().unwrap().iter().all(|t| t["edit"]["key"] != json!(s.key)), "no tile of the page changes it");
        assert!(m["rows"].as_array().unwrap().iter().filter(|r| r["key"] == json!(s.key)).all(|r| r["editable"] == json!(false) && r["locked"].is_string()));
        app.view = View::Main;
        let said = drawn(&mut app);
        assert!(said.iter().filter(|(l, r, _)| *l == s.name && *r == Role::ComboBox).all(|(_, _, d)| *d), "the Main page's row box is off");
        // the Memories page: no arrow into the live settings or a memory, in the window and on the page
        let m1 = app.dial_sets()[0];
        let filled = app.schema.settings.iter().find(|s| s.in_sets && s.area == "set" && s.values.iter().any(|(_, l)| l == "Empty") && s.values.iter().any(|(_, l)| l.starts_with("Registered"))).cloned().unwrap();
        let reg = filled.values.iter().find_map(|(v, l)| l.starts_with("Registered").then_some(*v)).unwrap();
        as_opened(&mut app, |c| {
            c.sections[m1].get_mut(filled.id).unwrap().put(filled.index, reg).unwrap();
            let other = s.values.iter().map(|(v, _)| *v).find(|v| c.sections[0].get(s.id).and_then(|r| r.get(s.index)) != Some(*v)).unwrap();
            c.sections[m1].get_mut(s.id).unwrap().put(s.index, other).unwrap();
        });
        let page = body!(answer(&mut app, "memories", json!({ "q": s.name, "only_diff": true })));
        let cell = page["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).find(|r| r["key"] == json!(s.key)).expect("the row")["cells"][0].clone();
        assert_eq!(cell["takes"], json!([false, false]), "{cell}");
        (app.view, app.search) = (View::Memories, s.name.clone());
        let arrows = |said: &[(String, Role, bool)]| said.iter().filter(|(l, _, _)| l.starts_with("Recall") || l.contains(" into ") || l.contains("➡") || l.contains("⬅")).count();
        let locked_arrows = arrows(&drawn(&mut app));
        app.prefs.expert = true;
        let expert_arrows = arrows(&drawn(&mut app));
        assert!(expert_arrows > locked_arrows, "the window draws arrows for the row only where it may change: {locked_arrows} then {expert_arrows}");
        app.prefs.expert = false;
        // My Menu's own tab on its page, in the window and on the page
        if app.has_mymenu_page() {
            let name = app.schema.camera.text.my_menu_name().to_string();
            let own = app.settings_in(0, Some(&name)).find(|x| x.scalar && x.values.len() >= 2 && app.shape_ok_in(x, 0)).cloned();
            if let Some(own) = own {
                for x in app.schema.settings.iter_mut().filter(|x| x.key == own.key) {
                    x.proved = None;
                }
                app.schema_gen += 1;
                let j = body!(answer(&mut app, "mymenu_page", json!({ "target": 0 })));
                let mut found = Vec::new();
                fn walk(v: &serde_json::Value, key: &str, out: &mut Vec<serde_json::Value>) {
                    match v {
                        serde_json::Value::Object(m) => { if m.get("key").and_then(|k| k.as_str()) == Some(key) && m.contains_key("editable") { out.push(v.clone()); } m.values().for_each(|x| walk(x, key, out)); }
                        serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, key, out)),
                        _ => {}
                    }
                }
                walk(&j, &own.key, &mut found);
                assert!(!found.is_empty() && found.iter().all(|r| r["editable"] == json!(false) && r["locked"].is_string()), "{found:?}");
                (app.view, app.search) = (View::MyMenu, String::new());
                let said = drawn(&mut app);
                let boxes: Vec<bool> = said.iter().filter(|(l, r, _)| *l == own.name && *r == Role::ComboBox).map(|(_, _, d)| *d).collect();
                assert!(!boxes.is_empty() && boxes.iter().all(|d| *d), "My Menu's box for it is off: {boxes:?}");
            }
        }
    }
}

/// One setting the camera keeps in several records, shown as one row (`Setting::twin_of`): whichever view changes or
/// reverts it, `apply` takes its other records along by the value of the same name, and a value one of them has no
/// name for is made where it was asked, said, and listed before a save or a write.
#[cfg(test)]
mod linked_tests {
    use super::*;

    use super::copies_tests::setting;
    use crate::web::tests::answer;
    use serde_json::json;

    /// Drive Mode as the shipped definition keeps it: the drive mode alone (0x02b5, the row's control) and the drive
    /// mode with the continuous shooting speed (0x1486, the Main page's tile).
    const DRIVE: &str = "global:0x02b5";
    const DRIVE_SPEED: &str = "global:0x1486";
    /// Focus Mode, kept in four records; the Main page's tile is keyed to the first.
    const FOCUS: [&str; 4] = ["global:0x037b", "global:0x0df6", "global:0x0df8", "global:0x13d5"];

    fn code(s: &Setting, label: &str) -> i64 {
        s.values.iter().find(|(_, l)| l == label).unwrap_or_else(|| panic!("{} has no {label}", s.key)).0
    }

    fn value(app: &App, s: &Setting) -> Option<i64> {
        app.doc.as_ref().unwrap().value(0, s.slot())
    }

    /// The window's Main page tile and its "All Main settings" row ask for one record (`Action::Set` of the tile's
    /// key), its Revert for one record too: the other records of the row follow, by the value of the same name, in one
    /// step. The page's tile is keyed to the same record, and the value it sends is that record's own number.
    #[test]
    fn a_main_tile_changes_every_record_of_its_setting() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let (drive, speed) = (setting(&app, DRIVE), setting(&app, DRIVE_SPEED));
        assert!(drive.links_with(&speed) && drive.tab == speed.tab && drive.group == speed.group, "one row of linked records");
        let tiles = app.schema.camera.main_tiles.clone().expect("the a1 II's Main page");
        assert!(tiles.0[0].tiles.iter().any(|t| t.keys_for(0) == vec![DRIVE_SPEED.to_string()]), "the Drive Mode tile is keyed to the record with the speeds");
        let (d0, s0) = (value(&app, &drive), value(&app, &speed));
        let label = speed.values.iter().map(|(_, l)| l.clone()).find(|l| drive.values.iter().any(|(_, x)| x == l) && Some(code(&speed, l)) != s0).expect("a value both records name");
        // the window's tile (and its row under "All Main settings", which asks the same)
        assert!(app.apply(vec![Action::Set(0, speed.slot(), code(&speed, &label))]).is_none());
        assert_eq!((value(&app, &speed), value(&app, &drive)), (Some(code(&speed, &label)), Some(code(&drive, &label))), "the other record follows by name");
        assert_eq!(app.undo.len(), 1, "one step");
        assert!(app.acceptance_issues().is_empty(), "as a camera writes it: nothing to list");
        // its Revert
        assert!(app.apply(vec![Action::Revert(0, speed.slot())]).is_none());
        assert_eq!((value(&app, &drive), value(&app, &speed)), (d0, s0), "Revert puts both back");
        // the page's tile sends the tile's record's own number: Cont. Bracket is 7 there and 8 in the other record
        let (bracket_speed, bracket) = (code(&speed, "Cont. Bracket"), code(&drive, "Cont. Bracket"));
        assert_ne!(bracket_speed, bracket);
        let r = answer(&mut app, "set", json!({ "target": 0, "key": DRIVE_SPEED, "value": bracket_speed }));
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        assert_eq!((value(&app, &speed), value(&app, &drive)), (Some(bracket_speed), Some(bracket)), "the page's tile sets the value chosen in both");
        assert_eq!(answer(&mut app, "revert", json!({ "target": 0, "key": DRIVE_SPEED })).status, 200);
        assert_eq!((value(&app, &drive), value(&app, &speed)), (d0, s0));
        // Focus Mode's tile: the three other records follow
        let four: Vec<Setting> = FOCUS.iter().map(|k| setting(&app, k)).collect();
        let now = value(&app, &four[0]);
        let (v, label) = four[0].values.iter().find(|(v, _)| Some(*v) != now).cloned().unwrap();
        assert!(app.apply(vec![Action::Set(0, four[0].slot(), v)]).is_none());
        for s in &four {
            assert_eq!(value(&app, s), Some(code(s, &label)), "{} follows", s.key);
        }
        app.apply(vec![Action::Revert(0, four[0].slot())]);
        assert!(four.iter().all(|s| value(&app, s) == app.doc.as_ref().unwrap().original_value(0, s.slot())));
        // two settings of one name in different groups (PP7's and PP8's Black Level, neither on a camera row) are
        // not one setting: changing one leaves the other
        let (pp7, pp8) = (setting(&app, "global:0x04e9[6]"), setting(&app, "global:0x04e9[7]"));
        assert!(pp7.links_with(&pp8) && !pp7.twin_of(&pp8));
    }

    /// A value one record of the setting has no name for (Drive Mode's Continuous Shooting, which the record with the
    /// speeds names only with a speed): the editor does not guess that record's value. The edit is made where it was
    /// asked, the status says the other record was left as it was, and the save and write windows list the setting (no
    /// all-clear); their Revert puts both back. The page says it in its answer. A value both name makes them one again.
    #[test]
    fn a_value_another_record_has_no_name_for_is_listed() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let (drive, speed) = (setting(&app, DRIVE), setting(&app, DRIVE_SPEED));
        let cont = code(&drive, "Continuous Shooting");
        assert!(!speed.values.iter().any(|(_, l)| l == "Continuous Shooting"));
        let (d0, s0) = (value(&app, &drive), value(&app, &speed));
        assert_ne!(d0, Some(cont), "the sample is not on Continuous Shooting");
        assert!(app.apply(vec![Action::Set(0, drive.slot(), cont)]).is_none(), "made, not refused");
        assert_eq!((value(&app, &drive), value(&app, &speed)), (Some(cont), s0), "the other record is left as it was");
        assert!(app.status.starts_with("Drive Mode: the camera keeps this setting in 2 places") && app.status.contains("no \u{201c}Continuous Shooting\u{201d}, so it was left at"), "{}", app.status);
        let issues = app.acceptance_issues();
        let one = issues.iter().find(|i| i.kind == IssueKind::Apart).unwrap_or_else(|| panic!("listed: {:?}", issues.iter().map(|i| &i.name).collect::<Vec<_>>()));
        assert!(one.name.starts_with("Drive Mode") && one.value.starts_with("Continuous Shooting / "), "{} {}", one.name, one.value);
        let (words, fix) = app.issue_fix(one).expect("a Revert");
        assert_eq!(words, "Revert");
        app.apply(fix);
        assert_eq!((value(&app, &drive), value(&app, &speed)), (d0, s0));
        assert!(app.acceptance_issues().is_empty());
        // the page: made, and said in its answer
        let r = answer(&mut app, "set", json!({ "target": 0, "key": DRIVE, "value": cont }));
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        let j: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
        assert!(j["message"].as_str().is_some_and(|m| m.contains("Continuous Shooting") && m.contains("left at")), "{j}");
        assert_eq!((value(&app, &drive), value(&app, &speed)), (Some(cont), s0));
        assert!(app.acceptance_issues().iter().any(|i| i.kind == IssueKind::Apart));
        // a value both name: one setting again, nothing listed
        app.apply(vec![Action::Set(0, speed.slot(), code(&speed, "Self-timer(Single)"))]);
        assert_eq!(value(&app, &drive), Some(code(&drive, "Self-timer(Single)")));
        assert!(app.acceptance_issues().iter().all(|i| i.kind != IssueKind::Apart));
        // the speed chosen on the tile while the other record holds Continuous Shooting: the camera may well keep the two
        // so, but the editor cannot tell, so it is listed rather than passed
        app.apply(vec![Action::Set(0, drive.slot(), cont)]);
        app.apply(vec![Action::Set(0, speed.slot(), code(&speed, "Continuous Shooting Lo"))]);
        assert_eq!(value(&app, &drive), Some(cont));
        assert!(app.acceptance_issues().iter().any(|i| i.kind == IssueKind::Apart));
    }

    #[test]
    fn apply_rolls_back_whole_batch_when_put_or_set_text_fails() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        app.prefs.expert = true;
        let s1 = app.schema.settings.iter()
            .find(|s| s.area == "global" && s.scalar && s.size == 1 && s.text.is_none()
                && s.copies.is_empty() && s.copy_of.is_none() && s.at_most.is_none() && s.at_least.is_none()
                && !app.locked(s, 0) && app.shape_ok_in(s, 0) && s.offered(false).len() >= 2)
            .cloned().unwrap();
        let s2 = app.schema.settings.iter()
            .find(|s| s.area == "global" && s.scalar && s.size == 1 && s.text.is_none()
                && s.id != s1.id && !s.twin_of(&s1)
                && s.copies.is_empty() && s.copy_of.is_none() && s.at_most.is_none() && s.at_least.is_none()
                && !app.locked(s, 0) && app.shape_ok_in(s, 0))
            .cloned().unwrap();
        let st = app.schema.settings.iter()
            .find(|s| s.text.is_some() && !app.locked(s, 0) && app.shape_ok_in(s, 0) && s.copies.is_empty() && s.copy_of.is_none())
            .cloned().unwrap();

        let v1_orig = value(&app, &s1).unwrap();
        let v1_new = s1.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != v1_orig).unwrap();

        // Failing Action::Set (`r.put`) rolls back earlier valid Action::Set in the batch
        let err = app.apply(vec![Action::Set(0, s1.slot(), v1_new), Action::Set(0, s2.slot(), 999_999)]);
        assert!(err.is_some(), "expected r.put error");
        assert_eq!(value(&app, &s1), Some(v1_orig));
        assert!(app.undo.is_empty());

        // Failing Action::SetText (`r.set_text`) rolls back earlier valid Action::Set in the batch
        let err_txt = app.apply(vec![Action::Set(0, s1.slot(), v1_new), Action::SetText(0, st.id, "\x01".repeat(200))]);
        assert!(err_txt.is_some(), "expected r.set_text error");
        assert_eq!(value(&app, &s1), Some(v1_orig));
        assert!(app.undo.is_empty());
    }

    #[test]
    fn unverified_draft_unlock_flow_and_compare_guards() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        app.prefs.expert = false;
        assert!(!app.schema.is_unverified_draft(), "shipped definition is proved, not a draft");

        // Pick three live proved settings to represent normal draft, disputed, and unproved_reason cases.
        let (s_norm, next_val) = crate::write::safety_tests::changeable(&app);
        let s_disp = app.schema.settings.iter()
            .find(|s| s.key != s_norm.key && s.area == "global" && s.scalar && s.proved.is_some() && !app.locked(s, 0))
            .cloned().unwrap();
        let s_unp = app.schema.settings.iter()
            .find(|s| s.key != s_norm.key && s.key != s_disp.key && s.area == "global" && s.scalar && s.proved.is_some() && !app.locked(s, 0))
            .cloned().unwrap();

        // Turn the loaded schema into a synthetic unverified draft definition.
        app.schema.provenance = Some(camset_editor::schema::Provenance {
            evidence_tier: "unverified".into(),
            ..Default::default()
        });
        for x in &mut app.schema.settings {
            if let Some(p) = &mut x.proved {
                p.evidence_tier = Some("unverified".into());
            }
            if x.key == s_disp.key {
                x.disputed = true;
            }
            if x.key == s_unp.key {
                x.unproved_reason = Some(camset_editor::schema::UnprovedReason { kind: "unknown".into(), why: "Synthetic unknown".into() });
            }
        }
        app.schema_gen += 1;

        assert!(app.schema.is_unverified_draft());
        assert!(app.offers_edit_draft(app.doc.as_ref().unwrap()));
        let s_norm_d = setting(&app, &s_norm.key);
        let s_disp_d = setting(&app, &s_disp.key);
        let s_unp_d = setting(&app, &s_unp.key);
        let orig_val = value(&app, &s_norm_d).unwrap();
        let (why_draft, _) = app.locked_why(&s_norm_d, 0).expect("draft locked before unlock");
        assert!(why_draft.contains("Edit draft anyway…"), "{why_draft}");
        assert!(app.locked(&s_norm_d, 0));
        app.apply(vec![Action::Set(0, s_norm_d.slot(), next_val)]);
        assert_eq!(value(&app, &s_norm_d), Some(orig_val), "locked draft refuses edits");

        // Unlock draft settings via `draft_ok = true` (outside Expert mode).
        app.doc.as_mut().unwrap().draft_ok = true;
        assert!(!app.offers_edit_draft(app.doc.as_ref().unwrap()));
        assert!(!app.locked(&s_norm_d, 0) && app.locked_why(&s_norm_d, 0).is_none());
        assert!(app.locked(&s_disp_d, 0), "disputed setting remains locked even with draft_ok");
        assert!(app.locked(&s_unp_d, 0), "unproved_reason setting remains locked even with draft_ok");
        app.apply(vec![Action::Set(0, s_norm_d.slot(), next_val)]);
        assert_eq!(value(&app, &s_norm_d), Some(next_val), "unlocked draft applies edit");
        assert!(
            app.acceptance_issues().iter().any(|i| i.slot == s_norm_d.slot() && i.kind == IssueKind::NotChecked),
            "edited draft value must be flagged as NotChecked before saving/writing"
        );

        // Compare per-side behavior: A unlocked (`draft_ok = true`), B still locked (`draft_ok = false`).
        let mut b_cam = app.doc.as_ref().unwrap().original.clone();
        b_cam.sections[0].get_mut(s_norm_d.id).unwrap().put(s_norm_d.index, next_val).unwrap();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b_cam));
        app.cols = vec![Col::a(0), Col::b(0)];
        assert!(!app.locked_for(Src::A, &s_norm_d, 0) && app.locked_for(Src::B, &s_norm_d, 0));
        assert!(app.cell_editable(Col::a(0), std::slice::from_ref(&s_norm_d)));
        assert!(!app.cell_editable(Col::b(0), std::slice::from_ref(&s_norm_d)));
        app.apply(vec![Action::Set(0, s_norm_d.slot(), orig_val)]);
        assert!(app.copy_row(std::slice::from_ref(&s_norm_d), Col::a(0), Col::b(0)).is_empty(), "locked B blocks copy");
        assert!(app.swap_a_b(), "swap A and B");
        assert!(app.locked_for(Src::A, &s_norm_d, 0) && !app.locked_for(Src::B, &s_norm_d, 0));

        // Recovery journal Meta preserves `edit_draft`.
        let meta = crate::recovery::Meta { source: "test.DAT".into(), edit_draft: true, ..Default::default() };
        let round: crate::recovery::Meta = serde_json::from_str(&serde_json::to_string(&meta).unwrap()).unwrap();
        assert!(round.edit_draft);

        // When draft definition JSON + sample `.DAT` files sit locally beside `editor/definitions/` (untracked in CI),
        // verify opening each real example allows unlocking & changing a setting outside Expert mode.
        let defs_dir = std::path::Path::new("definitions");
        if let Ok(rd) = std::fs::read_dir(defs_dir) {
            let mut jsons: Vec<PathBuf> = rd.flatten().map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")))
                .collect();
            jsons.sort();
            for jp in jsons {
                let Ok(schema) = camset_editor::schema::Schema::from_file(&jp) else { continue };
                if !schema.is_unverified_draft() { continue; }
                let Some(sample_name) = schema.camera.sample.as_deref() else { continue };
                let dat = jp.parent().unwrap().join(sample_name);
                if !dat.is_file() { continue; }
                let mut tmp = std::env::temp_dir().join(format!("draft_smoke_{}_{}.DAT", schema.model, std::process::id()));
                let _ = std::fs::copy(&dat, &tmp);
                let mut local = App::new(vec![], Prefs::default());
                local.defs = camset_editor::schema::Definitions::load(
                    Some(defs_dir.to_path_buf()),
                    vec![],
                    std::env::temp_dir().join(format!("camset_none_dir_{}", std::process::id())),
                    &[],
                );
                local.prefs.expert = false;
                local.open_now(tmp.clone()).unwrap();
                let _ = std::fs::remove_file(&tmp);
                tmp.clear();
                assert!(local.schema.is_unverified_draft(), "{}", jp.display());
                assert!(local.offers_edit_draft(local.doc.as_ref().unwrap()), "{}", jp.display());
                assert!(local.show_draft_unlock && local.draft_unlock_src == Src::A, "draft disk file auto-opens unlock modal: {}", jp.display());
                assert!(local.status.contains("unverified draft"), "{}", local.status);
                let sys = local.system_in(0);
                let cand = local.schema.settings.iter().find(|s| {
                    s.area == "global"
                        && s.scalar
                        && s.text.is_none()
                        && s.copies.is_empty()
                        && s.copy_of.is_none()
                        && local.shape_ok_in(s, 0)
                        && local.is_draft_unlockable(s, 0)
                        && local.edit_range(s).is_none()
                        && s.offered(false).len() >= 2
                        && local.doc.as_ref().and_then(|d| d.value(0, s.slot())).is_some()
                }).cloned().unwrap_or_else(|| panic!("no editable candidate in {}", jp.display()));
                let cur = local.doc.as_ref().unwrap().value(0, cand.slot()).unwrap();
                let alt = cand.offered(false).into_iter().map(|(v, _)| v)
                    .find(|&v| v != cur && cand.other_system(v, sys.as_deref()).is_none())
                    .expect("alternate value");
                assert!(local.locked(&cand, 0));
                local.doc.as_mut().unwrap().draft_ok = true;
                assert!(!local.locked(&cand, 0));
                local.apply(vec![Action::Set(0, cand.slot(), alt)]);
                assert_eq!(local.doc.as_ref().unwrap().value(0, cand.slot()), Some(alt), "{}", jp.display());
                assert!(local.acceptance_issues().iter().any(|i| i.slot == cand.slot() && i.kind == IssueKind::NotChecked));
            }
        }
    }

    #[test]
    fn file_b_parity_other_system_put_back_shape_guard_setrecord_and_override() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample();
        // Open PAL File B alongside NTSC File A.
        let pal_bytes = crate::write::safety_tests::with_video_system(1).to_bytes();
        let dir = std::env::temp_dir().join(format!("camset_edits_wave1_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path_b = dir.join("PAL_B.DAT");
        std::fs::write(&path_b, &pal_bytes).unwrap();
        app.open_compare(path_b);
        app.prefs.expert = false;

        // 1. Finding 1: PAL File B rejects NTSC-only value in both helper and apply_one.
        let ntsc_only_s = setting(&app, "global:0x0202");
        let ntsc_v = ntsc_only_s.offered(false).into_iter().map(|(v, _)| v)
            .find(|&v| ntsc_only_s.other_system(v, Some("PAL")).is_some())
            .expect("NTSC-only value");
        assert!(app.other_system_words_for(Src::B, &ntsc_only_s, ntsc_v, 0).is_some());
        let why_b = app.apply(vec![Action::For(Src::B, Box::new(Action::Set(0, ntsc_only_s.slot(), ntsc_v)))]);
        assert!(why_b.is_some(), "apply_one must refuse cross-system value on File B");
        app.prefs.expert = true;

        // 2. Finding 4: put_back_value_for(Src::B, ...) tracks File B's in-step main value, not File A's.
        let copy_s = app.schema.settings.iter().find(|s| {
            s.area == "global" && s.scalar && s.text.is_none()
                && s.copy_of.is_some()
                && app.main_of(s).is_some_and(|m| m.area == "global" && m.scalar && !app.locked(m, 0) && m.offered(false).len() >= 2 && app.doc.as_ref().unwrap().value(0, s.slot()) == app.doc.as_ref().unwrap().value(0, m.slot()))
                && app.col_value(Col::b(0), s).is_some()
        }).cloned().expect("in-step scalar global copy");
        let main_s = app.main_of(&copy_s).unwrap().clone();
        let main_b_cur = app.doc_for(Src::B).unwrap().value(0, main_s.slot()).unwrap();
        let alt_copy_v = copy_s.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != main_b_cur).unwrap();
        assert!(app.apply(vec![Action::For(Src::B, Box::new(Action::Set(0, copy_s.slot(), alt_copy_v)))]).is_none());
        let pb_b = app.put_back_value_for(Src::B, &copy_s, 0);
        assert_eq!(pb_b, Some(main_b_cur));

        // 3. Finding 9: apply_one rejects primary Set and SetText when shape_ok_for is false, and SetRecord keeps copies.
        let txt_s = app.schema.settings.iter().find(|s| s.text.is_some() && s.copies.is_empty() && s.copy_of.is_none()).unwrap().clone();
        app.doc.as_mut().unwrap().edited.sections[0].get_mut(txt_s.id).unwrap().elem_size = 250;
        let undo_before = app.undo.len();
        assert!(app.apply(vec![Action::SetText(0, txt_s.id, "X".into())]).is_some());
        assert_eq!(app.undo.len(), undo_before);

        // SetRecord on an in-step copy also updates r.main.slot when present on baseline.
        app.prefs.expert = false;
        let mut copy_rec = app.doc.as_ref().unwrap().edited.sections[0].get(copy_s.id).unwrap().clone();
        let alt_main = main_s.offered(false).into_iter().map(|(v, _)| v)
            .find(|&v| Some(v) != app.doc.as_ref().unwrap().value(0, main_s.slot())).unwrap();
        copy_rec.put(copy_s.index, alt_main).unwrap();
        assert!(app.apply(vec![Action::SetRecord(0, copy_rec)]).is_none());
        assert_eq!(app.doc.as_ref().unwrap().value(0, main_s.slot()), Some(alt_main));
        app.prefs.expert = true;

        // 4. Finding 2: cross-model unchecked_ok File B stays non-editable, and override_definition resets File B once clean.
        let other = crate::write::safety_tests::other_model();
        let mut foreign_doc = Doc::for_compare(dir.join("OTHER.DAT"), other);
        foreign_doc.unchecked_ok = true;
        assert!(!app.doc_editable(&foreign_doc));

        let cur_origin = app.schema.origin.clone();
        app.override_definition(Some(cur_origin.clone()));
        assert!(app.status.contains("would strand unsaved edits"));
        while !app.undo.is_empty() {
            app.undo();
        }
        app.doc_for_mut(Src::B).unwrap().unchecked_ok = true;
        app.doc_for_mut(Src::B).unwrap().draft_ok = true;
        app.override_definition(Some(cur_origin));
        let b_after = app.doc_for(Src::B).unwrap();
        assert!(!b_after.unchecked_ok && !b_after.draft_ok);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

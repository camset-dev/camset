use super::*;
use super::server::*;
use camset_editor::schema::{UNMAPPED_PAGE_WORDS, UNMAPPED_WORDS};

fn page_script() -> String {
    SCRIPTS.iter().map(|(_, s)| *s).collect::<Vec<_>>().join("\n")
}

/// What the page asks the editor (`api` in app.js), answered as a request from the page is,
/// whatever the answer's status: for a request that should be refused.
pub(crate) fn answer(app: &mut App, name: &str, body: Value) -> WebReply {
    let (reply, _rx) = mpsc::channel();
    let r = WebRequest::test_req(name, body.to_string().into_bytes(), "", false, reply);
    app.web_answer(&r)
}

/// What the page asks the editor, answered as a request from the page is; the answer must be a 200.
fn ask(app: &mut App, name: &str, body: Value) -> Value {
    let a = answer(app, name, body);
    assert_eq!(a.status, 200, "{name}: {}", String::from_utf8_lossy(&a.body));
    serde_json::from_slice(&a.body).unwrap()
}

/// About's Changes on the page: the changelog built in, as the window's Changes reads it, with or without a file open.
#[test]
fn the_page_reads_the_changelog() {
    let mut app = App::new(vec![], Prefs::default());
    let blocks = |v: &Value| serde_json::from_value::<Vec<(u8, String)>>(v["blocks"].clone()).unwrap();
    assert_eq!(blocks(&ask(&mut app, "changelog", json!({}))), changelog_blocks(CHANGELOG));
    app.open_sample_now();
    assert_eq!(blocks(&ask(&mut app, "changelog", json!({}))), changelog_blocks(CHANGELOG));
}

fn answer_upload(app: &mut App, name: &str, bytes: &[u8], file_name: &str, discard: bool) -> WebReply {
    let (reply, _rx) = mpsc::channel();
    let r = WebRequest::test_req(name, bytes.to_vec(), file_name, discard, reply);
    app.web_answer(&r)
}

/// A file the page sends up (`api(name, {}, file)` in app.js): its bytes as the body, its name as
/// the page sends it (percent-encoded); the answer must be a 200.
fn ask_upload(app: &mut App, name: &str, bytes: &[u8], file_name: &str) -> Value {
    let a = answer_upload(app, name, bytes, file_name, false);
    assert_eq!(a.status, 200, "{name}: {}", String::from_utf8_lossy(&a.body));
    serde_json::from_slice(&a.body).unwrap()
}

/// A file sent up from the page is kept in the editor's own folder and opened there; a request
/// that needs a file is refused until one is open, and one the editor does not have is refused.
#[test]
fn a_file_sent_up_from_the_page() {
    let mut app = App::new(vec![], Prefs::default());
    assert_eq!(answer(&mut app, "tab", json!({ "target": 0 })).status, 409);
    assert_eq!(ask_upload(&mut app, "open", include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT"), "My%20CAMSET01.DAT")["ok"], true);
    let path = app.doc.as_ref().map(|d| d.path.clone()).unwrap();
    assert!(path.starts_with(App::camera_dir().join("web")), "kept at {}", path.display());
    // W-17: under its own name, in a folder named by the time it came, so a download is named as the file was
    assert_eq!(path.file_name().unwrap(), "My_CAMSET01.DAT", "kept as {}", path.display());
    assert_eq!(path.parent().and_then(Path::parent), Some(App::camera_dir().join("web").as_path()));
    assert_eq!(ask(&mut app, "state", json!({}))["file"]["name"], "My_CAMSET01.DAT");
    let offered = app.suggested_name(app.doc.as_ref().unwrap());
    assert!(offered.to_uppercase().starts_with("MY_") && !offered.contains("2026"), "no time stamp in the name offered: {offered}");
    assert_eq!(answer(&mut app, "no_such_request", json!({})).status, 404);
}

/// What the page's Compare and Memories requests build on: a column named as the page names it,
/// checked against the files open and the sets shown, and the compare matrix's rows for a search
/// and a tab of the page's own, as the window's search and tab filter give them.
#[test]
fn columns_and_rows_for_the_page() {
    let mut app = App::new(vec![], Prefs::default());
    // as before menus, whatever the shipped definition lists (this test is not about the menus)
    crate::test_support::as_before_menus(&mut app);
    app.open_sample();
    assert_eq!(app.col_from_json(&json!(["a", 0])), Some(Col::a(0)));
    for bad in [json!(["b", 0]), json!(["base", 0]), json!(["a", 99]), json!(["a", -1]), json!(["c", 0]), json!(["a"]), json!("a"), Value::Null] {
        assert_eq!(app.col_from_json(&bad), None, "{bad}");
    }
    let sample = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
    app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), sample));
    assert_eq!(app.col_from_json(&json!(["b", 0])), Some(Col::b(0)));
    if let Some(&m) = app.dial_sets().first() {
        assert_eq!(app.col_from_json(&json!(["b", m])), Some(Col::b(m)));
    }
    let names = |rows: Vec<(String, String, Vec<Setting>)>| rows.into_iter().map(|(t, g, l)| (t, g, l.iter().map(|s| s.key.clone()).collect::<Vec<_>>())).collect::<Vec<_>>();
    // Compare's All: the rows as before menus and the records a Main tile shows that those leave out
    let rows = (*app.compare_rows(None, &BarKey::All, "")).clone();
    let (tab, word) = (rows[0].0.clone(), rows[0].2[0].name.split(' ').next().unwrap().to_uppercase());
    let all = names(rows);
    assert_eq!(names(app.matrix_rows()), all, "the window's rows with no search and every tab");
    (app.search, app.cmp_mem.compare_entry) = (word.clone(), BarKey::Tab(tab.clone()));
    let some = names(app.matrix_rows_for(&word, Some(&tab)));
    assert!(!some.is_empty() && some.len() < all.len());
    assert!(some.iter().all(|(t, _, _)| *t == tab));
    assert_eq!(names(app.matrix_rows()), some, "the window's rows for its search and tab");
}

/// A file the page sends up, answered whatever the answer's status: for an upload that should be refused.
pub(crate) fn upload(app: &mut App, name: &str, bytes: &[u8], file_name: &str) -> WebReply {
    let (reply, _rx) = mpsc::channel();
    let r = WebRequest::test_req(name, bytes.to_vec(), file_name, false, reply);
    app.web_answer(&r)
}

/// The built-in sample with one live value changed, as a file B: a setting kept in the
/// memories too, that heads a row of the compare and offers at least three values; the bytes,
/// the setting and its value in them.
fn changed_sample(app: &App) -> (Vec<u8>, Setting, i64) {
    let (s, other) = app.matrix_rows_for("", None).into_iter().map(|r| r.2[0].clone())
        .filter(|s| s.in_sets && s.scalar && s.text.is_none() && s.range.is_none() && s.offered(false).len() >= 3)
        .filter(|s| app.shape_ok_in(s, 0) && app.locked_why(s, 0).is_none() && s.id != 0x018c && s.id != 0x0180)
        .find_map(|s| {
            let cur = app.col_value(Col::a(0), &s)?;
            let other = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != cur)?;
            Some((s, other))
        })
        .expect("a setting of the sample with three values");
    let mut c = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
    c.sections[0].get_mut(s.id).unwrap().put(s.index, other).unwrap();
    (c.to_bytes(), s, other)
}

/// A file saved with the camera on PAL: the page's badge says it after the firmware, checked, as the window's
/// does; with a file B saved on NTSC, the compare state carries the window's line saying which is which.
#[test]
fn a_pal_file_says_so_on_the_page() {
    use crate::write::safety_tests::with_video_system;
    let mut app = App::new(vec![], Prefs::default());
    ask_upload(&mut app, "open", &with_video_system(1).to_bytes(), "wsa_pal_A.DAT");
    let s = ask(&mut app, "state", json!({}));
    assert_eq!((s["file"]["badge"]["kind"].as_str(), s["file"]["badge"]["text"].as_str()), (Some("ok"), Some("✔ firmware 4.00 · PAL")));
    assert!(s["file"]["badge"]["tip"].as_str().unwrap().contains("Saved with the camera set to PAL."), "{}", s["file"]["badge"]);
    assert!(s["file"]["editable"].as_bool().unwrap());
    assert!(s["compare"]["video_note"].is_null());
    ask_upload(&mut app, "open_b", &with_video_system(0).to_bytes(), "wsa_ntsc_B.DAT");
    let t = ask(&mut app, "state", json!({}));
    assert_eq!(t["compare"]["b"]["badge"]["text"].as_str(), Some("✔ firmware 4.00 · NTSC"));
    assert_eq!(t["compare"]["video_note"].as_str(), app.video_systems_note().as_deref());
    assert!(t["compare"]["video_note"].as_str().unwrap().contains("(A on PAL, B on NTSC)"));
}

/// File B and the base come up from the page and open as the window's B: Open… and Base:
/// Open… open them: B needs a file A, the base needs B, and the state says which are open.
#[test]
fn file_b_and_base_from_the_page() {
    let mut app = App::new(vec![], Prefs::default());
    let sample: &[u8] = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
    assert_eq!(upload(&mut app, "open_b", sample, "wsa_first_B.DAT").status, 409, "no file A yet");
    ask_upload(&mut app, "open", sample, "wsa_first_A.DAT");
    let s = ask(&mut app, "state", json!({}));
    assert!(s["compare"]["b"].is_null() && s["compare"]["base"].is_null());
    assert_eq!(upload(&mut app, "open_base", sample, "wsa_first_Base.DAT").status, 409, "the base before file B");
    assert_eq!(upload(&mut app, "open_b", b"not a settings file", "wsa_bad.DAT").status, 400);
    let (b, _, _) = changed_sample(&app);
    ask_upload(&mut app, "open_b", &b, "wsa_first_B.DAT");
    assert!(app.compare.is_some());
    assert!(app.mode == Mode::Compare, "the window compares too, as when it opens file B");
    let t = ask(&mut app, "state", json!({}));
    assert_ne!(t["rev"], s["rev"], "the page would not notice file B");
    let path = app.compare.as_ref().map(|d| d.path.clone()).unwrap();
    assert!(path.starts_with(App::camera_dir().join("web")), "kept at {}", path.display());
    assert_eq!(t["compare"]["b"]["name"], "wsa_first_B.DAT");
    assert!(path.parent().unwrap().file_name().unwrap().to_string_lossy().contains("_B"), "{}", path.display());
    assert_eq!(t["compare"]["b"]["badge"]["kind"], "ok");
    assert_eq!(t["compare"]["cols"], json!([["a", 0], ["b", 0]]), "this file against the other, as the window opens B");
    assert_eq!(t["compare"]["only_diff_default"], app.prefs.matrix_only_diff);
    ask_upload(&mut app, "open_base", sample, "wsa_first_Base.DAT");
    let u = ask(&mut app, "state", json!({}));
    assert_ne!(u["rev"], t["rev"]);
    assert_eq!(u["compare"]["base"]["name"], "wsa_first_Base.DAT");
    assert_eq!(u["compare"]["cols"][0], json!(["base", 0]), "the base is the baseline");
    ask(&mut app, "close_base", json!({}));
    let v = ask(&mut app, "state", json!({}));
    assert!(v["compare"]["base"].is_null());
    assert_eq!(v["compare"]["cols"], json!([["a", 0], ["b", 0]]));
    assert_eq!(answer(&mut app, "close_base", json!({})).status, 409);
}

/// The compare page's rows are the window's: the rows that differ, the baseline's counts, the
/// arrows into file A, and the search and the Menu column's entries (`entry_rows`, as the window's Compare bar has
/// them: `compare_bar`); columns of files not open are refused.
#[test]
fn compare_rows_as_the_window_has_them() {
    let mut app = App::new(vec![], Prefs::default());
    // as before menus, whatever the shipped definition lists (this test is not about the menus)
    crate::test_support::as_before_menus(&mut app);
    app.open_sample();
    let (b, s, other) = changed_sample(&app);
    ask_upload(&mut app, "open_b", &b, "wsa_rows_B.DAT");
    let cols = json!([["a", 0], ["b", 0]]);
    let j = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "diff" }));
    assert_eq!((j["cols"][0]["name"].as_str(), j["cols"][1]["name"].as_str()), (Some("A · Live"), Some("B · Live")));
    assert_eq!((&j["cols"][0]["editable"], &j["cols"][1]["editable"]), (&json!(true), &json!(true)));
    assert!(j["three"].is_null(), "no base, no three-way");
    let rows = j["rows"].as_array().unwrap();
    let record = format!("0x{:04x}", s.id);
    assert!(!rows.is_empty());
    for r in rows {
        assert_eq!(r["record"], record.as_str(), "{} differs, but only {} was changed", r["name"], s.name);
        assert_eq!((&r["differs"], &r["cells"][0]["differs"], &r["cells"][1]["differs"]), (&json!(true), &json!(false), &json!(true)));
    }
    let row = rows.iter().find(|r| r["key"] == s.key.as_str()).unwrap();
    assert_eq!(row["cells"][1]["value"], other);
    assert_eq!(row["cells"][1]["text"], App::describe(&s, Some(other)).as_str());
    assert_eq!(row["arrows"], json!([[true, true]]), "arrows point into both A and B");
    assert_eq!(row["mark"], "differs");
    assert_eq!((j["counts"][1].as_u64(), j["diffs"].as_u64()), (Some(rows.len() as u64), Some(rows.len() as u64)));
    let raw = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "diff", "raw": true }));
    let r = raw["rows"].as_array().unwrap().iter().find(|r| r["key"] == s.key.as_str()).unwrap();
    assert_eq!(r["cells"][1]["text"], format!("{}  [{other}]", App::describe(&s, Some(other))).as_str(), "Show raw values works outside Expert mode");
    app.prefs.expert = true;
    let raw = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "diff", "raw": true }));
    let r = raw["rows"].as_array().unwrap().iter().find(|r| r["key"] == s.key.as_str()).unwrap();
    assert_eq!(r["cells"][1]["text"], format!("{}  [{other}]", App::describe(&s, Some(other))).as_str());
    // every row (All settings, the entry shown when the page names none), then an entry of the Menu and a search, each
    // the rows the window's Compare shows with the same columns, entry and search (`matrix_rows`)
    let keys = |j: &Value| j["rows"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let window = |app: &mut App, entry: BarKey, q: &str| {
        (app.mode, app.cols, app.cmp_mem.compare_entry, app.search) = (Mode::Compare, vec![Col::a(0), Col::b(0)], entry, q.to_string());
        app.matrix_rows().iter().map(|r| r.2[0].key.clone()).collect::<Vec<_>>()
    };
    let all = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "all" }));
    assert_eq!((all["entry"].as_str(), keys(&all)), (Some("all"), window(&mut app, BarKey::All, "")));
    assert_eq!(all["total"], app.compare_rows(None, &BarKey::All, "").len(), "without menus, the rows Compare always had and the records a Main tile shows that those leave out");
    assert_eq!(all["shown"], all["total"]);
    let tab = app.layout_tab(&s).to_string();
    let t = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "all", "entry": format!("tab:{tab}") }));
    assert_eq!((t["entry"].as_str(), keys(&t)), (Some(format!("tab:{tab}").as_str()), window(&mut app, BarKey::Tab(tab.clone()), "")));
    assert!(t["rows"].as_array().unwrap().iter().all(|r| r["tab"] == tab.as_str()));
    let word = s.name.split(' ').next().unwrap().to_uppercase();
    let q = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "all", "q": word }));
    assert_eq!(keys(&q), window(&mut app, BarKey::All, &word));
    assert!(q["rows"].as_array().unwrap().iter().any(|r| r["key"] == s.key.as_str()));
    // an entry the Menu column does not list shows All settings, and says so
    assert_eq!(ask(&mut app, "compare", json!({ "cols": cols, "entry": "tab:No such tab" }))["entry"], "all");
    // the Menu column is the window's Compare bar with the same columns (`compare_side_bar` calls `compare_bar` with
    // the window's menu and search), and the window draws each entry as "Label  (rows)"
    window(&mut app, BarKey::All, "");
    app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
    let drawn = crate::test_support::texts(&egui::Context::default().run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, &mut eframe::Frame::_new_kittest())).shapes);
    let wcols = app.cols.clone();
    let bar = app.compare_bar(app.compare_menu().as_deref(), &app.search, &|x| app.row_differs(&wcols, x));
    let want: Vec<Value> = bar.iter().map(|e| json!([App::web_entry_key(&e.key), e.label, e.count, e.badge])).collect();
    let got: Vec<Value> = all["entries"].as_array().unwrap().iter().map(|e| json!([e["key"], e["name"], e["count"], e["differ"]])).collect();
    assert_eq!(got, want);
    for e in &bar {
        assert!(drawn.contains(&format!("{}  ({})", e.label, e.count.unwrap())), "the window draws {} so", e.label);
    }
    assert!(got.iter().any(|e| e[0] == "all" && e[3].as_u64() >= Some(1)), "the change counted under All settings: {got:?}");
    assert!(all.get("menus").is_none(), "no camera menus in this definition");
    // the window's own columns when the page names none; a file not open, a set not shown
    assert_eq!(ask(&mut app, "compare", json!({}))["cols"].as_array().unwrap().len(), app.cols.len());
    for bad in [json!([["a", 0], ["base", 0]]), json!([["a", 0], ["b", 99]]), json!("a")] {
        assert_eq!(answer(&mut app, "compare", json!({ "cols": bad })).status, 400, "{bad}");
    }
    // one column: the window asks for two, and shows no rows
    assert!(ask(&mut app, "compare", json!({ "cols": [["a", 0]] }))["rows"].as_array().unwrap().is_empty());
}

/// The page's compare changes values of BOTH file A and file B in place (while Base stays read-only):
/// editable cells of A and B say so (`editable`), `compare_cell` serves A or B (`src`), and `"set"` /
/// `"revert"` / `"undo"` / `"redo"` work on either side; Base rejects edits.
#[test]
fn the_page_changes_a_value_of_file_a_in_compare() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let (b, s, other) = changed_sample(&app);
    ask_upload(&mut app, "open_b", &b, "wsa_pick_B.DAT");
    let cols = json!([["a", 0], ["b", 0]]);
    let row_of = |j: &Value, key: &str| j["rows"].as_array().unwrap().iter().find(|r| r["key"] == key).cloned();
    let j = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "diff" }));
    let r = row_of(&j, &s.key).unwrap();
    assert_eq!((&r["cells"][0]["editable"], &r["cells"][1]["editable"]), (&json!(true), &json!(true)), "both A and B take values");
    // the picker: the setting as the page's rows draw it, in the cell's set (for A and for B)
    let pick = ask(&mut app, "compare_cell", json!({ "target": 0, "key": s.key }));
    let linked = app.web_linked(0, &s.key).unwrap();
    assert_eq!(pick["row"], app.web_row(0, &linked));
    assert_eq!((pick["row"]["kind"].as_str(), &pick["row"]["editable"]), (Some("choice"), &json!(true)));
    let pick_b = ask(&mut app, "compare_cell", json!({ "target": 0, "key": s.key, "src": "b" }));
    assert_eq!((pick_b["row"]["kind"].as_str(), &pick_b["row"]["editable"]), (Some("choice"), &json!(true)));
    assert_eq!(answer(&mut app, "compare_cell", json!({ "target": 0, "key": s.key, "src": "base" })).status, 409);
    assert_eq!(answer(&mut app, "compare_cell", json!({ "target": 99, "key": s.key })).status, 400);
    assert_eq!(answer(&mut app, "compare_cell", json!({ "target": 0, "key": "no such key" })).status, 404);
    let was = app.doc.as_ref().unwrap().value(0, s.slot());
    assert_eq!(answer(&mut app, "set", json!({ "target": 0, "key": s.key, "value": other, "col": ["a", 99] })).status, 400);
    assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), was);
    // Edit B directly via col: ["b", 0], verify linked records in B, undo, redo, then revert
    let set_b = ask(&mut app, "set", json!({ "target": 0, "key": s.key, "value": was.unwrap(), "col": ["b", 0] }));
    assert_eq!(set_b["row"]["changed"], true);
    assert_eq!(app.col_value(Col::b(0), &s), was);
    assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), was, "file A untouched");
    ask(&mut app, "undo", json!({}));
    assert_eq!(app.col_value(Col::b(0), &s), Some(other));
    ask(&mut app, "redo", json!({}));
    assert_eq!(app.col_value(Col::b(0), &s), was);
    ask(&mut app, "revert", json!({ "target": 0, "key": s.key, "src": "b" }));
    assert_eq!(app.col_value(Col::b(0), &s), Some(other));
    // B's value into A, from the compare: an edit of every linked record, as from Edit
    let set = ask(&mut app, "set", json!({ "target": 0, "key": s.key, "value": other, "col": ["a", 0] }));
    assert_eq!(set["row"]["changed"], true);
    for l in &linked {
        if let Some(v) = linked[0].twin_value(other, l) { assert_eq!(app.doc.as_ref().unwrap().value(0, l.slot()), Some(v)); }
    }
    assert_eq!(app.col_value(Col::b(0), &s), Some(other), "file B unchanged");
    // the row no longer differs: session-edited rows stay visible in Diffs until undone or reverted
    let kept = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "diff", "keep": s.key }));
    let r = row_of(&kept, &s.key).expect("kept shown");
    assert_eq!((&r["cells"][0]["edited"], &r["cells"][0]["was"], &r["mark"]), (&json!(true), &json!(App::describe(&s, was)), &json!("edited")));
    let diff_only = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "diff" }));
    let rd = row_of(&diff_only, &s.key).expect("session-edited row remains visible in Diffs");
    assert_eq!(rd["mark"], json!("edited"));
    // undone, redone, then reverted as from Edit; once reverted A differs from B again as an unedited diff
    ask(&mut app, "undo", json!({}));
    assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), was);
    ask(&mut app, "redo", json!({}));
    assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), Some(other));
    ask(&mut app, "revert", json!({ "target": 0, "key": s.key }));
    assert!(linked.iter().all(|l| { let d = app.doc.as_ref().unwrap(); d.value(0, l.slot()) == d.original_value(0, l.slot()) }));
    let after_rev = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "diff" }));
    let rr = row_of(&after_rev, &s.key).expect("reverted row differs from B again");
    assert_ne!(rr["mark"], json!("edited"));
    // the script: a cell of A or B that can change opens the picker, and its change carries the cell's column
    assert!(page_script().contains("c.editable ? \" take\"") && page_script().contains("api(\"compare_cell\"") && page_script().contains("col: r.col"));
}

/// A number a setting has no name for says why wherever the page shows it (a compare cell, a row of a tab, the
/// Memories page), as the window's hover does; the compare's setting names carry the window's hover, the record
/// number in Expert mode only.
#[test]
fn the_page_says_why_a_number_has_no_name() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let (b, s, _) = changed_sample(&app);
    let v = (0..100).find(|v| s.label_for(*v).is_none()).unwrap();
    app.apply(vec![Action::Set(0, s.slot(), v)]);
    assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), Some(v));
    ask_upload(&mut app, "open_b", &b, "wsa_unnamed_B.DAT");
    let j = ask(&mut app, "compare", json!({ "cols": [["a", 0], ["b", 0]], "diff_filter": "all" }));
    let row = j["rows"].as_array().unwrap().iter().find(|r| r["key"] == s.key.as_str()).unwrap().clone();
    assert_eq!(row["cells"][0]["text"], format!("{v} (no name yet)").as_str());
    assert_eq!(row["cells"][0]["why"], format!("The camera holds {v} here, a value Camset has no name for yet.").as_str());
    assert!(row["cells"][1]["why"].is_null(), "B's value has a name");
    assert_eq!(row["where"], app.where_kept(&s).as_str());
    assert!(!row["where"].as_str().unwrap().contains("0x"));
    let rows = |j: &Value| -> Vec<Value> { j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).collect() };
    let t = ask(&mut app, "tab", json!({ "target": 0, "tab": s.tab }));
    let r = rows(&t).into_iter().find(|r| r["key"] == s.key.as_str()).unwrap();
    assert_eq!(r["unnamed"], app.unnamed_why(&s, Some(v)).unwrap().as_str());
    let m = ask(&mut app, "memories", json!({ "only_diff": false }));
    if let Some(r) = rows(&m).into_iter().find(|r| r["key"] == s.key.as_str()) {
        assert!(r["live"]["why"].as_str().unwrap().contains("a value Camset has no name for yet"));
    }
    app.prefs.expert = true;
    let j = ask(&mut app, "compare", json!({ "cols": [["a", 0], ["b", 0]], "diff_filter": "all" }));
    let row = j["rows"].as_array().unwrap().iter().find(|r| r["key"] == s.key.as_str()).unwrap().clone();
    assert!(row["where"].as_str().unwrap().contains(&format!("record 0x{:04x}", s.id)));
}

/// Bidirectional copy and merge from the page work on both file A and file B (never Base), as one undo step each,
/// and closing A keeps B open in Compare.
#[test]
fn copy_and_merge() {
    let mut app = App::new(vec![], Prefs::default());
    // as before menus, whatever the shipped definition lists (this test is not about the menus)
    crate::test_support::as_before_menus(&mut app);
    let sample: &[u8] = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
    ask_upload(&mut app, "open", sample, "wsa_copy_A.DAT");
    let (b, s, other) = changed_sample(&app);
    let was = app.col_value(Col::a(0), &s);
    ask_upload(&mut app, "open_b", &b, "wsa_copy_B.DAT");
    let cols = json!([["a", 0], ["b", 0]]);
    // Bidirectional copy: A -> B works as one edit on B, undo reverts it cleanly
    assert_eq!(ask(&mut app, "copy", json!({ "from": ["a", 0], "to": ["b", 0], "key": s.key }))["n"], 1);
    assert_eq!(app.col_value(Col::b(0), &s), was);
    assert_eq!(app.undo.len(), 1);
    ask(&mut app, "undo", json!({}));
    assert_eq!(app.col_value(Col::b(0), &s), Some(other));
    assert_eq!(answer(&mut app, "copy", json!({ "from": ["b", 0], "to": ["a", 0], "key": "no_such_setting" })).status, 404);
    assert_eq!(ask(&mut app, "copy", json!({ "from": ["b", 0], "to": ["a", 0], "key": s.key }))["n"], 1);
    assert_eq!(app.col_value(Col::a(0), &s), Some(other));
    assert_eq!(app.undo.len(), 1);
    let after_copy = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "diff" }));
    let after_rows = after_copy["rows"].as_array().unwrap();
    assert_eq!(after_rows.len(), 1, "{after_copy}");
    assert_eq!((after_rows[0]["key"].as_str(), after_rows[0]["mark"].as_str()), (Some(s.key.as_str()), Some("edited")));
    assert_eq!(ask(&mut app, "state", json!({}))["edits"], 1);
    ask(&mut app, "undo", json!({}));
    assert_eq!(app.col_value(Col::a(0), &s), was);
    // a cell's "All of A" and "All of B": into every column of A or B shown, as one edit
    if let Some(&m) = app.dial_sets().first() {
        let j = ask(&mut app, "copy", json!({ "from": ["b", 0], "to": [["a", 0], ["a", m]], "key": s.key }));
        assert!(j["n"].as_u64().unwrap() >= 1);
        assert_eq!((app.col_value(Col::a(0), &s), app.col_value(Col::a(m), &s)), (Some(other), Some(other)));
        assert_eq!(app.undo.len(), 1, "All of A is one edit");
        ask(&mut app, "undo", json!({}));
        // Mixed copy into both A and B also works when valid (one undo step per modified file)
        assert_eq!(answer(&mut app, "copy", json!({ "from": ["b", 0], "to": [["a", 0], ["b", m]], "key": s.key })).status, 200);
        let steps = app.undo.len();
        for _ in 0..steps { ask(&mut app, "undo", json!({})); }
    }
    // "Copy all shown rows" from B into A: the rows that differ
    let keys: Vec<Value> = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "diff" }))["rows"].as_array().unwrap().iter().map(|r| r["key"].clone()).collect();
    assert_eq!(ask(&mut app, "copy_rows", json!({ "from": ["b", 0], "to": ["a", 0], "keys": keys }))["n"], keys.len());
    assert_eq!(app.col_value(Col::a(0), &s), Some(other));
    ask(&mut app, "undo", json!({}));
    // three-way: base and A are the sample, B changed one setting; Base is strictly read-only
    ask_upload(&mut app, "open_base", sample, "wsa_copy_Base.DAT");
    assert_eq!(answer(&mut app, "copy", json!({ "from": ["a", 0], "to": ["base", 0], "key": s.key })).status, 400, "Base is read-only");
    let three = json!([["base", 0], ["a", 0], ["b", 0]]);
    let j = ask(&mut app, "compare", json!({ "cols": three, "diff_filter": "all" }));
    let n = j["three"]["b"].as_u64().unwrap();
    assert!(n >= 1);
    assert_eq!((&j["three"]["a"], &j["three"]["both"], &j["three"]["conflict"]), (&json!(0), &json!(0), &json!(0)));
    assert_eq!(j["three"]["cols"], three);
    assert_eq!(j["rows"].as_array().unwrap().iter().find(|r| r["key"] == s.key.as_str()).unwrap()["three"], "b");
    assert_eq!(ask(&mut app, "compare", json!({ "cols": three, "diff_filter": "all", "three": "b" }))["shown"], n);
    let merge = |kind: &str| json!({ "base": ["base", 0], "a": ["a", 0], "b": ["b", 0], "kind": kind });
    assert_eq!(answer(&mut app, "merge", json!({ "base": ["a", 0], "a": ["a", 0], "b": ["b", 0], "kind": "b_into_a" })).status, 400);
    assert_eq!(answer(&mut app, "merge", merge("everything")).status, 400);
    assert_eq!(ask(&mut app, "merge", merge("b_into_a"))["n"], n);
    assert_eq!(app.col_value(Col::a(0), &s), Some(other));
    assert_eq!(app.undo.len(), 1, "a merge is one edit");
    let j = ask(&mut app, "compare", json!({ "cols": three }));
    assert_eq!((&j["three"]["b"], j["three"]["both"].as_u64()), (&json!(0), Some(n)), "A and B now made the same change");
    ask(&mut app, "undo", json!({}));
    // a conflict: A takes a third value; settle conflicts into A OR into B
    let third = s.offered(false).into_iter().map(|(v, _)| v).find(|v| Some(*v) != was && *v != other).unwrap();
    ask(&mut app, "set", json!({ "target": 0, "key": s.key, "value": third }));
    let j = ask(&mut app, "compare", json!({ "cols": three, "three": "conflicts" }));
    assert!(j["three"]["conflict"].as_u64().unwrap() >= 1);
    let row = j["rows"].as_array().unwrap().iter().find(|r| r["key"] == s.key.as_str()).unwrap();
    assert_eq!((&row["three"], &row["mark"], &row["cells"][1]["edited"]), (&json!("conflict"), &json!("edited"), &json!(true)));
    ask(&mut app, "merge", merge("conflicts_a_to_b"));
    assert_eq!(app.col_value(Col::b(0), &s), Some(third), "conflict resolved in B with A's value");
    ask(&mut app, "undo", json!({}));
    ask(&mut app, "merge", merge("conflicts_b"));
    assert_eq!(app.col_value(Col::a(0), &s), Some(other));
    ask(&mut app, "merge", merge("conflicts_base"));
    assert_eq!(app.col_value(Col::a(0), &s), Some(other), "no conflict left");
    ask(&mut app, "undo", json!({}));
    ask(&mut app, "merge", merge("conflicts_base"));
    assert_eq!(app.col_value(Col::a(0), &s), was);
    ask(&mut app, "undo", json!({}));
    ask(&mut app, "undo", json!({}));
    // download B and close A while keeping B open in Compare
    let file_b = answer(&mut app, "file", json!({ "src": "b" }));
    assert_eq!(file_b.status, 200);
    app.open_sample();
    assert_eq!(answer(&mut app, "close_a", json!({})).status, 200);
    let st = ask(&mut app, "state", json!({}));
    assert!(st["file"].is_null() && st["compare"]["b"].is_object(), "Compare stays alive with B open when A closes");
    assert_eq!(answer(&mut app, "close_all", json!({})).status, 200);
    assert!(app.primary_doc().is_none());
}

/// The compare's record map: each record at its offset in the file (the live settings' first
/// at 0x40), and with "Only rows that differ" the one record file B changed.
#[test]
fn compare_records_offsets() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let (b, s, _) = changed_sample(&app);
    ask_upload(&mut app, "open_b", &b, "wsa_records_B.DAT");
    let cols = json!([["a", 0], ["b", 0]]);
    let j = ask(&mut app, "compare_records", json!({ "cols": cols, "diff_filter": "all" }));
    let rows = j["rows"].as_array().unwrap();
    let live = app.doc.as_ref().unwrap().edited.sections[0].clone();
    assert_eq!((rows.len(), j["total"].as_u64()), (live.records().len(), Some(live.records().len() as u64)));
    assert_eq!(rows[0]["offset"], "000040");
    assert_eq!(rows[1]["offset"], format!("{:06x}", 0x40 + 8 + live.records()[0].value.len()).as_str());
    assert_eq!(rows[0]["shape"], format!("{}×{}", live.records()[0].elem_size, live.records()[0].count).as_str());
    let d = ask(&mut app, "compare_records", json!({ "cols": cols, "diff_filter": "diff" }));
    let id = format!("0x{:04x}", s.id);
    assert_eq!(d["rows"].as_array().unwrap().len(), 1);
    assert_eq!((&d["rows"][0]["id"], &d["rows"][0]["cells"][1]["differs"]), (&json!(id), &json!(true)));
    assert!(d["rows"][0]["setting"]["key"].is_string());
    let q = ask(&mut app, "compare_records", json!({ "cols": cols, "diff_filter": "all", "q": id }));
    assert!(q["rows"].as_array().unwrap().iter().any(|r| r["id"] == id.as_str()));
    // a memory as the baseline: its records start after the live settings'
    if let Some(&m) = app.dial_sets().first() {
        let want = 0x3c + 4 + live.records().iter().map(|r| 8 + r.value.len()).sum::<usize>() + 4;
        let j = ask(&mut app, "compare_records", json!({ "cols": [["a", m]], "diff_filter": "all" }));
        assert_eq!(j["rows"][0]["offset"], format!("{want:06x}").as_str());
    }
    assert!(ask(&mut app, "compare_records", json!({ "cols": [] }))["rows"].as_array().unwrap().is_empty());
}

/// The state holds what the page draws the window's frame with: the menu's tabs with their
/// colours, settings and edits, the Main page's sets, the definition, the firmware badge.
#[test]
fn state_for_the_frame() {
    let mut app = App::new(vec![], Prefs::default());
    // as before menus, whatever the shipped definition lists (this test is not about the menus)
    crate::test_support::as_before_menus(&mut app);
    let s = ask(&mut app, "state", json!({}));
    assert!(s["file"].is_null());
    assert_eq!(s["edits"], 0);
    app.open_sample();
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    assert_eq!(s["target"], 0);
    assert_eq!(s["known"], app.schema.settings.len());
    assert_eq!(s["definition"], "ILCE-1M2_fw4.00.json");
    // the definition in use, named where the file is
    let def = &s["file"]["definition"];
    assert_eq!((def["text"].as_str(), def["model"].as_str(), def["firmware"].as_str(), def["source"].as_str(), def["chosen"].as_bool()),
        (Some("ILCE-1M2 firmware 4.00, built-in"), Some("ILCE-1M2"), Some("4.00"), Some("built-in"), Some(false)));
    assert!(def["tip"].as_str().unwrap().starts_with("Read with the ILCE-1M2 firmware 4.00 definition (ILCE-1M2_fw4.00.json)."), "{def}");
    assert_eq!(s["file"]["badge"]["kind"], "ok", "the sample's firmware is a checked one");
    let fw = s["file"]["firmware"].as_str().unwrap();
    // the video system after the firmware, as the window's badge says it (the sample's block says where it is)
    let video = video_badge(&app.doc.as_ref().unwrap().edited).0;
    assert!(video.starts_with(" · ") && video.len() > 3, "{video:?}");
    assert_eq!(s["file"]["badge"]["text"], format!("✔ firmware {fw}{video}").as_str());
    assert_eq!(s["targets"][0], json!([0, app.schema.camera.target_name(0), true]));
    let names: Vec<&str> = app.schema.camera.main_tiles.as_ref().map(|m| m.0.iter().map(|t| t.name.as_str()).collect()).unwrap_or_default();
    assert_eq!(s["main_sets"], json!(names));
    let tabs = s["tabs"].as_array().unwrap();
    let info = s["tab_info"].as_array().unwrap();
    assert_eq!(info.len(), tabs.len());
    for (t, name) in info.iter().zip(tabs) {
        let n = name.as_str().unwrap();
        assert_eq!(t["name"], n);
        assert_eq!(t["count"], app.visible_count_in(0, None, Some(n), "", false));
        assert_eq!(t["edited"], 0);
        // the definition's colour, grey for a tab it gives none
        let want = app.schema.camera.tab_colors.get(n).map_or("#a0a0a0".to_string(), |[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}"));
        assert_eq!(t["color"], want.as_str());
    }
    // an edit counts in the file and in its tab
    let doc = app.doc.as_ref().unwrap();
    let st = app.settings_in(0, None)
        .find(|x| x.scalar && x.range.is_none() && x.offered(false).len() >= 2 && app.shape_ok_in(x, 0) && doc.value(0, x.slot()).is_some())
        .cloned().unwrap();
    let cur = doc.value(0, st.slot()).unwrap();
    let other = st.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != cur).unwrap();
    ask(&mut app, "set", json!({ "target": 0, "key": st.key, "value": other }));
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    assert!(s["edits"].as_u64().unwrap() >= 1);
    let t = s["tab_info"].as_array().unwrap().iter().find(|t| t["name"] == st.tab.as_str()).unwrap();
    assert!(t["edited"].as_u64().unwrap() >= 1, "{} edited, but not counted in {}", st.name, st.tab);
    // a set the page cannot show is counted as the live settings
    assert_eq!(ask(&mut app, "state", json!({ "target": 99 }))["target"], 0);
    if let Some(&m) = app.dial_sets().first() {
        let s = ask(&mut app, "state", json!({ "target": m }));
        assert_eq!(s["target"], m);
        assert_eq!(s["targets"].as_array().unwrap().iter().find(|t| t[0] == m).unwrap()[2], true);
    }
}

/// The Main page as the window draws it: each page's tiles with their values, the tiles that
/// can be changed in place, and the settings under them as rows.
#[test]
fn main_page_as_the_window_has_it() {
    let mut app = App::new(vec![], Prefs::default());
    // as before menus, whatever the shipped definition lists (this test is not about the menus)
    crate::test_support::as_before_menus(&mut app);
    app.open_sample();
    let Some(pages) = app.schema.camera.main_tiles.clone() else { return };
    for (i, page) in pages.0.iter().enumerate() {
        let m = ask(&mut app, "main", json!({ "target": 0, "set": i }));
        assert_eq!(m["set"], i);
        let tiles = m["tiles"].as_array().unwrap();
        assert_eq!(tiles.len(), page.tiles.len());
        let mut rows = 0;
        for (t, tile) in tiles.iter().zip(&page.tiles) {
            assert_eq!(t["caption"], tile.caption.as_str());
            assert!(!t["text"].as_str().unwrap().is_empty());
            let keys: Vec<&str> = tile.keys_for(0).into_iter().filter(|k| app.schema.settings.iter().any(|s| s.key == *k)).collect();
            rows += keys.len();
            if let Some(e) = t.get("edit") {
                assert_eq!(keys, [e["key"].as_str().unwrap()], "{}: only a tile with one setting is changed in place", tile.caption);
                assert_eq!(e["editable"], true);
                assert!(matches!(e["kind"].as_str(), Some("choice" | "range")));
            }
        }
        assert_eq!(m["rows"].as_array().unwrap().len(), rows);
    }
    assert_eq!(ask(&mut app, "main", json!({ "target": 0, "set": 99 }))["set"], 0);
    // a change made on a tile shows on it, as edited
    let m = ask(&mut app, "main", json!({ "target": 0, "set": 0 }));
    let Some(t) = m["tiles"].as_array().unwrap().iter().find(|t| t["edit"]["kind"] == "choice").cloned() else { return };
    let e = &t["edit"];
    assert_eq!(t["changed"], false);
    let other = e["options"].as_array().unwrap().iter().map(|o| o[0].clone()).find(|v| *v != e["value"]).unwrap();
    ask(&mut app, "set", json!({ "target": 0, "key": e["key"], "value": other }));
    let m = ask(&mut app, "main", json!({ "target": 0, "set": 0 }));
    let t = m["tiles"].as_array().unwrap().iter().find(|x| x["caption"] == t["caption"]).unwrap();
    assert_eq!(t["changed"], true);
    assert_eq!(t["edit"]["value"], other);
    let row = m["rows"].as_array().unwrap().iter().find(|r| r["key"] == e["key"]).unwrap();
    assert_eq!((&row["changed"], &row["caption"]), (&json!(true), &t["caption"]));
}

/// The Memories page as the window's: the dial's memories beside the live settings, the rows the
/// memories keep in the window's order, and recall, register and the row arrows changing the
/// open file through the editor's own edits (one step to undo each).
#[test]
fn memories_page_and_recall() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let dial = app.dial_sets();
    if dial.is_empty() {
        return;
    }
    // U-30: by default only the rows where a memory differs from the live settings, as the window's page
    let d = ask(&mut app, "memories", json!({}));
    assert_eq!(d["only_diff"], true);
    let rows = |j: &Value| -> Vec<Value> { j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).collect() };
    assert!(rows(&d).iter().all(|r| r["cells"].as_array().unwrap().iter().any(|c| c["differs"] == true)));
    let j = ask(&mut app, "memories", json!({ "only_diff": false }));
    assert!(rows(&j).len() > rows(&d).len());
    assert_eq!(j["title"], app.memories_title().as_str());
    let names: Vec<Value> = dial.iter().map(|&m| json!([m, app.schema.camera.target_name(m)])).collect();
    assert_eq!(j["dial"], json!(names));
    assert_eq!((&j["cols"], &j["all"], &j["editable"]), (&json!(names), &json!(false), &json!(true)), "the dial's memories only, by default");
    let keys: Vec<String> = rows(&j).iter().map(|r| r["key"].as_str().unwrap().to_string()).collect();
    let want: Vec<String> = app.web_memory_rows("").iter().map(|r| r.2[0].key.clone()).collect();
    assert!(!keys.is_empty());
    assert_eq!(keys, want, "the window's rows, in its order");
    assert!(keys.iter().all(|k| app.schema.settings.iter().any(|s| s.key == *k && s.in_sets)));
    assert!(j["buttons"].as_array().unwrap().iter().all(|b| b["recall"].as_str().unwrap().starts_with("Recall ") && !b["recall_tip"].as_str().unwrap().is_empty()));
    // U-37: the window's words for the whole sets, on Memories and in Compare alike
    let (label, hover, _) = app.recall_words(dial[0], "", "");
    assert_eq!((&j["buttons"][0]["recall"], &j["buttons"][0]["recall_tip"]), (&json!(label), &json!(hover)));
    let frame = app.web_compare_frame(&[Col::a(0), Col::a(dial[0])], None);
    assert_eq!(frame["whole_sets"][0]["recall"], json!(label));
    assert_eq!(frame["whole_sets"][0]["register"], j["buttons"][0]["register"]);
    // a setting kept in the memories, made to differ in the first memory
    let m = dial[0];
    let s = app.web_memory_rows("").into_iter().map(|r| r.2[0].clone())
        .find(|s| s.scalar && s.range.is_none() && s.text.is_none() && s.offered(false).len() >= 2 && app.shape_ok_in(s, m) && app.col_value(Col::a(0), s).is_some() && app.col_value(Col::a(m), s).is_some())
        .unwrap();
    let live = app.col_value(Col::a(0), &s).unwrap();
    let other = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != live).unwrap();
    ask(&mut app, "set", json!({ "target": m, "key": s.key, "value": other }));
    let j = ask(&mut app, "memories", json!({}));
    let row = rows(&j).into_iter().find(|r| r["key"] == s.key.as_str()).expect("a row that differs is shown");
    assert_eq!(row["live"]["value"], live);
    assert_eq!(row["live"]["text"], App::describe(&s, Some(live)).as_str());
    let cell = row["cells"].as_array().unwrap().iter().find(|c| c["section"] == m).unwrap().clone();
    assert_eq!((&cell["value"], &cell["differs"]), (&json!(other), &json!(true)));
    assert_eq!(cell["text"], App::describe(&s, Some(other)).as_str());
    // the memory's value is an edit (orange on the page), the live one is not: a difference alone is a pale fill
    assert_eq!((&cell["edited"], &row["live"]["edited"]), (&json!(true), &json!(false)));
    assert_eq!(j["intro"], app.memories_lead().as_str(), "the window's words under the heading");
    // the row's ⬅: the memory's value into the live settings, one step to undo
    let undo = app.undo.len();
    assert_eq!(ask(&mut app, "memory_copy", json!({ "key": s.key, "from": m, "to": 0 }))["ok"], true);
    assert_eq!(app.col_value(Col::a(0), &s), Some(other));
    assert_eq!(app.undo.len(), undo + 1);
    assert!(app.status.ends_with("from the web page"), "{}", app.status);
    // the row's ➡ the other way, after the memory changes again
    ask(&mut app, "set", json!({ "target": m, "key": s.key, "value": live }));
    ask(&mut app, "memory_copy", json!({ "key": s.key, "from": 0, "to": m }));
    assert_eq!(app.col_value(Col::a(m), &s), Some(other));
    // between two memories, a set the file does not hold, a setting the memories do not keep: refused
    assert_eq!(answer(&mut app, "memory_copy", json!({ "key": s.key, "from": 1, "to": 2 })).status, 400);
    assert_eq!(answer(&mut app, "memory_copy", json!({ "key": s.key, "from": 0, "to": 99 })).status, 400);
    assert_eq!(answer(&mut app, "memory_copy", json!({ "key": s.key, "from": 0, "to": 0 })).status, 400);
    assert_eq!(answer(&mut app, "memory_copy", json!({ "key": "no-such-key", "from": 0, "to": m })).status, 404);
    // agree: every stored value of the memory equals the live one, for every row the memories keep
    let same = |app: &App, m: usize| app.web_memory_rows("").iter().flat_map(|r| r.2.clone()).all(|l| match (app.col_value(Col::a(0), &l), app.col_value(Col::a(m), &l)) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    });
    // register: the live settings into the memory, in one step
    ask(&mut app, "set", json!({ "target": 0, "key": s.key, "value": live }));
    assert!(!same(&app, m));
    let undo = app.undo.len();
    let n = ask(&mut app, "register", json!({ "memory": m }))["n"].as_u64().unwrap();
    assert!(n >= 1);
    assert!(same(&app, m), "the memory holds the live settings after Register");
    assert_eq!(app.undo.len(), undo + 1);
    assert!(app.status.starts_with("Live settings registered into"), "{}", app.status);
    // recall: a memory into the live settings, in one step
    let last = *dial.last().unwrap();
    ask(&mut app, "set", json!({ "target": last, "key": s.key, "value": other }));
    assert!(!same(&app, last));
    ask(&mut app, "recall", json!({ "memory": last }));
    assert!(same(&app, last), "the live settings hold the memory after Recall");
    assert_eq!(app.col_value(Col::a(0), &s), Some(other));
    assert!(app.status.contains("recalled into the live settings"), "{}", app.status);
    // undo takes the whole recall back
    ask(&mut app, "undo", json!({}));
    assert_eq!(app.col_value(Col::a(0), &s), Some(live));
    for bad in [json!({ "memory": 0 }), json!({ "memory": 99 }), json!({})] {
        assert_eq!(answer(&mut app, "recall", bad.clone()).status, 400, "{bad}");
        assert_eq!(answer(&mut app, "register", bad.clone()).status, 400, "{bad}");
    }
    // the page's own search narrows the rows, as the window's does
    let word = s.name.split(' ').next().unwrap().to_lowercase();
    let found = rows(&ask(&mut app, "memories", json!({ "q": word })));
    assert!(!found.is_empty() && found.len() <= keys.len());
    assert!(found.iter().any(|r| r["key"] == s.key.as_str()));
    // the file's other memory sets as columns too, when asked for
    let others: Vec<usize> = (1..app.n_sections()).filter(|x| !dial.contains(x)).collect();
    let j = ask(&mut app, "memories", json!({ "all": true }));
    assert_eq!(j["all"], !others.is_empty());
    let cols = dial.len() + others.len();
    assert_eq!(j["cols"].as_array().unwrap().len(), cols);
    assert!(rows(&j).iter().all(|r| r["cells"].as_array().unwrap().len() == cols));
    if let Some(&o) = others.first() {
        ask(&mut app, "memory_copy", json!({ "key": s.key, "from": 0, "to": o }));
        assert_eq!(app.col_value(Col::a(o), &s), app.col_value(Col::a(0), &s));
        assert_eq!(answer(&mut app, "recall", json!({ "memory": o })).status, 400, "recall stays with the dial's memories");
    }
    // view only: nothing changes
    if let Some(d) = app.doc.as_mut() {
        (d.signature, d.unchecked_ok) = ("not-a-checked-layout".into(), false);
    }
    assert_eq!(ask(&mut app, "memories", json!({}))["editable"], false);
    assert_eq!(answer(&mut app, "recall", json!({ "memory": m })).status, 409);
    assert_eq!(answer(&mut app, "register", json!({ "memory": m })).status, 409);
    assert_eq!(answer(&mut app, "memory_copy", json!({ "key": s.key, "from": m, "to": 0 })).status, 409);
}

/// The Exposure page as the window's: a column for the live settings and each dial memory, the
/// three sides with who sets them, the stop scales with a tick per whole stop, the EV only when you
/// set all three, and the settings that decide each side, their proof only while it is shown.
#[test]
fn exposure_page_as_the_window_has_it() {
    let mut app = App::new(vec![], Prefs { show_proof: true, expert: true, ..Prefs::default() });
    app.open_sample();
    let first = app.schema.tabs[0].clone();
    let rows = |j: &Value| -> Vec<Value> {
        j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).collect()
    };
    let rev_on = ask(&mut app, "state", json!({ "target": 0 }))["rev"].clone();
    let on = rows(&ask(&mut app, "tab", json!({ "target": 0, "tab": first })));
    assert!(!on.is_empty());
    for r in &on {
        assert!(r["proof"].as_str().is_some_and(|p| !p.is_empty()), "{}: no proof line", r["name"]);
        assert!(r.get("proof_kind").is_some() && r.get("proof_why").is_some());
    }
    app.prefs.show_proof = false;
    assert_ne!(ask(&mut app, "state", json!({ "target": 0 }))["rev"], rev_on, "the page would not notice the switch");
    let off = rows(&ask(&mut app, "tab", json!({ "target": 0, "tab": first })));
    assert_eq!(off.len(), on.len());
    for r in &off {
        assert!(r.get("proof").is_none() && r.get("proof_kind").is_none() && r.get("proof_why").is_none(), "{}: proof line shown while off", r["name"]);
    }
}

/// Each group of a tab, and of a search across the tabs, comes with its tab and that tab's colour.
#[test]
fn groups_in_their_tab_colour() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let first = app.schema.tabs[0].clone();
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": first }));
    let groups = j["groups"].as_array().unwrap();
    assert!(!groups.is_empty());
    let color = css_color(tab_color(&app.schema.camera, &first));
    assert!(groups.iter().all(|g| g["tab"] == first.as_str() && g["color"] == color.as_str()));
    let word = app.schema.settings[0].name.split(' ').next().unwrap().to_string();
    let j = ask(&mut app, "tab", json!({ "target": 0, "q": word }));
    for g in j["groups"].as_array().unwrap() {
        let tab = g["tab"].as_str().unwrap();
        // a search's groups are headed with the window's words for the place, ">" between them (page file, B9)
        assert!(g["name"].as_str().unwrap().contains(" > ") && !g["name"].as_str().unwrap().contains('›'), "{}", g["name"]);
        assert_eq!(g["color"], css_color(tab_color(&app.schema.camera, tab)).as_str());
    }
}

/// The rows of one tab, the family tables' cells among them.
fn tab_rows(app: &mut App, tab: &str) -> Vec<Value> {
    let j = ask(app, "tab", json!({ "target": 0, "tab": tab }));
    j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).collect()
}

/// A setting of the live settings that can be set to another value from its list: (setting, value, another).
fn changeable(app: &App) -> (Setting, i64, i64) {
    let doc = app.doc.as_ref().unwrap();
    let s = app.settings_in(0, None)
        .find(|x| x.scalar && x.range.is_none() && x.offered(false).len() >= 2 && app.shape_ok_in(x, 0) && app.locked_why(x, 0).is_none() && doc.value(0, x.slot()).is_some())
        .cloned().unwrap();
    let cur = doc.value(0, s.slot()).unwrap();
    let other = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != cur).unwrap();
    (s, cur, other)
}

/// Expert mode and its options are unlocked for authenticated browser sessions; theme/font/zoom/density stay per-browser.
#[test]
fn expert_pages_follow_the_pref() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let s = ask(&mut app, "state", json!({}));
    assert_eq!(s["prefs"]["expert"], false);
    for name in ["theme", "light", "font", "zoom", "density"] {
        assert_eq!(answer(&mut app, "prefs", json!({ "name": name, "value": true })).status, 400, "{name} stays per-browser");
        assert!(s["prefs"]["desktop"].as_array().unwrap().contains(&json!(name)), "{name} listed in desktop");
    }
    assert!(!app.prefs.expert && !app.allow_raw_edits && !app.allow_unobserved && app.prefs.backup_on_save);
    for page in ["unmapped", "records"] {
        assert_eq!(answer(&mut app, page, json!({ "target": 0 })).status, 409, "{page} outside Expert mode");
    }
    // Authenticated browser toggles Expert mode on and sees every section immediately.
    assert_eq!(ask(&mut app, "prefs", json!({ "name": "expert", "value": true }))["ok"], true);
    let on = ask(&mut app, "state", json!({}));
    assert_ne!(on["rev"], s["rev"], "the page notices the switch");
    assert_eq!(on["targets"].as_array().unwrap().len(), app.n_sections());
    for page in ["unmapped", "records"] {
        ask(&mut app, page, json!({ "target": 0 }));
    }
    assert_eq!(ask(&mut app, "prefs", json!({ "name": "expert", "value": false }))["ok"], true);
    assert!(!app.prefs.expert);
    for name in WEB_EDITABLE_PREFS {
        let val = if name == "fold_arrow_mode" { json!("tree") } else { json!(true) };
        assert_eq!(answer(&mut app, "prefs", json!({ "name": name, "value": val })).status, 200, "{name}");
    }
}

/// The Unmapped records page: every record no setting names, changed as a number only while Allow raw edits
/// is on, with the search and Only edited; a mapped record is changed as its setting.
#[test]
fn unmapped_and_raw_edits() {
    let mut app = App::new(vec![], Prefs { expert: true, ..Prefs::default() });
    app.open_sample();
    let j = ask(&mut app, "unmapped", json!({ "target": 0 }));
    let doc = app.doc.as_ref().unwrap();
    let want: Vec<u64> = doc.edited.sections[0].records().iter().filter(|r| app.schema.find(false, r.id).is_none()).map(|r| u64::from(r.id)).collect();
    let rows = j["rows"].as_array().unwrap();
    assert_eq!(rows.iter().map(|r| r["id"].as_u64().unwrap()).collect::<Vec<_>>(), want);
    assert_eq!((&j["allow_raw_edits"], &j["editable"]), (&json!(false), &json!(false)));
    let row = rows.iter().find(|r| r["int"].is_i64()).cloned().expect("an unmapped record holding one number");
    let id = row["id"].as_u64().unwrap() as u16;
    let new = if row["int"] == 0 { 1 } else { 0 };
    assert_eq!(answer(&mut app, "raw_set", json!({ "target": 0, "id": id, "value": new })).status, 409);
    assert_eq!(ask(&mut app, "prefs", json!({ "name": "allow_raw_edits", "value": true }))["ok"], true);
    assert_eq!(ask(&mut app, "unmapped", json!({ "target": 0 }))["editable"], true);
    ask(&mut app, "raw_set", json!({ "target": 0, "id": id, "value": new }));
    assert_eq!(app.doc.as_ref().unwrap().value(0, (id, None)), Some(new));
    assert_eq!(app.undo.len(), 1);
    let only = ask(&mut app, "unmapped", json!({ "target": 0, "only": true }));
    assert_eq!(only["rows"].as_array().unwrap().iter().map(|r| r["id"].as_u64().unwrap()).collect::<Vec<_>>(), [u64::from(id)]);
    let hex = format!("0x{id:04x}");
    let found = ask(&mut app, "unmapped", json!({ "target": 0, "q": hex }));
    assert!(found["rows"].as_array().unwrap().iter().all(|r| r["hex"].as_str().unwrap().contains(&hex)));
    let doc = app.doc.as_ref().unwrap();
    let mapped = app.schema.settings.iter().find(|s| s.area == "global" && s.index.is_none() && doc.value(0, s.slot()).is_some()).unwrap().id;
    assert_eq!(answer(&mut app, "raw_set", json!({ "target": 0, "id": mapped, "value": 0 })).status, 400);
    assert_eq!(answer(&mut app, "raw_set", json!({ "target": 0, "id": 0xffff, "value": 0 })).status, 404);
}

/// What "unmapped" means (docs/decisions/0027), as the window says it: the page's Unmapped records page carries
/// the editor's words at its head, its record map and Compare's carry them for an unmapped record's hover, the same
/// words for every such record, and the page shows them where the window does.
#[test]
fn unmapped_says_what_it_means_on_every_page_that_lists_one() {
    let mut app = App::new(vec![], Prefs { expert: true, ..Prefs::default() });
    app.open_sample();
    assert_eq!(ask(&mut app, "unmapped", json!({ "target": 0 }))["about"], json!(UNMAPPED_PAGE_WORDS));
    assert_eq!(ask(&mut app, "records", json!({ "target": 0 }))["unmapped_words"], json!(UNMAPPED_WORDS));
    assert_eq!(ask(&mut app, "compare_records", json!({ "cols": [["a", 0]], "diff_filter": "all" }))["unmapped_words"], json!(UNMAPPED_WORDS));
    assert!(page_script().contains(r#"el("span", { class: "um-warn" }, j.about)"#));
    assert_eq!(page_script().matches("title: j.unmapped_words }, \"— unmapped —\"").count(), 2, "the record map and Compare's");
    assert!(!page_script().contains("Raw values have unknown meaning"), "the page's old words, gone with the window's");
}

/// The record map: every record in file order from the first after the header (0x3c, then the set's count),
/// each offset the one before plus the record's head and value, the bytes of a long record (all, or those asked
/// for), and the filters.
#[test]
fn record_map_offsets_and_dump() {
    let mut app = App::new(vec![], Prefs { expert: true, ..Prefs::default() });
    app.open_sample();
    let j = ask(&mut app, "records", json!({ "target": 0 }));
    assert_eq!(j["name"], app.schema.camera.target_name(0).as_str());
    let rows = j["rows"].as_array().unwrap();
    assert_eq!(rows[0]["offset"], "000040");
    let recs = app.doc.as_ref().unwrap().edited.sections[0].records().to_vec();
    assert_eq!(rows.iter().map(|r| r["id"].as_u64().unwrap()).collect::<Vec<_>>(), recs.iter().map(|r| u64::from(r.id)).collect::<Vec<_>>());
    let at = |r: &Value| usize::from_str_radix(r["offset"].as_str().unwrap(), 16).unwrap();
    for (w, r) in rows.windows(2).zip(&recs) {
        assert_eq!(at(&w[1]) - at(&w[0]), 8 + r.value.len());
    }
    let big = rows.iter().find(|r| r["big"] == true).expect("a record of more than 8 bytes").clone();
    let dump = big["bytes"]["dump"].as_str().unwrap();
    let first = dump.lines().next().unwrap();
    assert!(first.starts_with("0000  ") && first.len() <= 6 + 47 + 2 + 16, "{first}");
    let id = big["id"].as_u64().unwrap();
    let some = ask(&mut app, "records", json!({ "target": 0, "open": [id] }));
    assert!(some["rows"].as_array().unwrap().iter().all(|r| r["bytes"].is_null() == (r["id"] != id)));
    let one = ask(&mut app, "records", json!({ "target": 0, "q": big["hex"] }));
    assert_eq!(one["rows"].as_array().unwrap().len(), 1);
    let unmapped = ask(&mut app, "records", json!({ "target": 0, "only_unmapped": true }));
    let unmapped = unmapped["rows"].as_array().unwrap();
    assert!(!unmapped.is_empty() && unmapped.iter().all(|r| r["setting"].is_null()));
    assert_eq!(unmapped.len(), recs.iter().filter(|r| app.schema.find(false, r.id).is_none()).count());
    assert!(ask(&mut app, "records", json!({ "target": 0, "only_edited": true }))["rows"].as_array().unwrap().is_empty());
    let mapped = rows.iter().find(|r| !r["setting"].is_null()).unwrap();
    let s = app.schema.find(false, mapped["id"].as_u64().unwrap() as u16).unwrap();
    assert_eq!((&mapped["setting"]["key"], &mapped["setting"]["tab"]), (&json!(s.key), &json!(s.tab)));
}

/// Each row carries what the window's detail panel shows: help, the modes it applies in, where it is kept, and
/// (as Settings asks) the record id, the raw value and, in Expert mode, how it was mapped; each switch changes
/// the state's `rev`, and the switches that shape the window or the page itself are the desktop app's.
#[test]
fn rows_carry_the_detail_panel() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let tab = app.schema.tabs[0].clone();
    let rows = tab_rows(&mut app, &tab);
    assert!(!rows.is_empty());
    for r in &rows {
        let s = app.schema.settings.iter().find(|s| s.key == r["key"]).unwrap();
        assert_eq!((&r["help"], &r["modes"]), (&json!(s.help), &json!(s.modes)));
        let stored = if s.in_sets { json!("sets") } else if s.area == "global" { json!("live") } else { Value::Null };
        assert_eq!(r["stored"], stored, "{}", s.name);
        assert!(r.get("records").is_none(), "the records line is for Expert mode");
        assert!(r.get("record_id").is_none() && r.get("raw").is_none() && r.get("record").is_none());
    }
    let mut rev = ask(&mut app, "state", json!({}))["rev"].clone();
    for name in ["expert", "show_record_ids", "show_raw"] {
        if name == "expert" {
            app.prefs.expert = true;   // set in the desktop app
        } else {
            ask(&mut app, "prefs", json!({ "name": name, "value": true }));
        }
        let now = ask(&mut app, "state", json!({}))["rev"].clone();
        assert_ne!(now, rev, "{name}: the page would not notice");
        rev = now;
    }
    assert!(app.prefs.show_raw && app.show_raw);
    let doc_value = |app: &App, s: &Setting| app.doc.as_ref().unwrap().value(0, s.slot());
    for r in tab_rows(&mut app, &tab) {
        let s = app.schema.settings.iter().find(|s| s.key == r["key"]).unwrap();
        assert_eq!(r["record_id"], s.record_id_hex().as_str());
        assert_eq!(r["record"], format!("record 0x{:04x}", s.id).as_str());
        assert!(r["records"].as_str().unwrap().contains(&format!("0x{:04x}", s.id)));
        if s.text.is_none() {
            assert_eq!(r["raw"], json!(doc_value(&app, s)));
        }
        if r["kind"] == "choice" {
            for o in r["options"].as_array().unwrap() {
                assert!(o[1].as_str().unwrap().ends_with(&format!("  [{}]", o[0])), "{o}");
            }
        }
    }
    for name in ["probe_path", "definitions_dir", "theme", "light", "zoom", "density", "web_port", "web_code", "no_such"] {
        assert_eq!(answer(&mut app, "prefs", json!({ "name": name, "value": true })).status, 400, "{name}");
    }
    assert_eq!(answer(&mut app, "prefs", json!({ "name": "show_raw", "value": "yes" })).status, 400);
}

/// Each row says whose words its help is (`help_from_file`), and the hovers sent with the rows say it as the
/// window's does (`help_hover`): the camera's own help, named in Expert mode, or Camset's own description.
#[test]
fn rows_say_whose_help_they_show() {
    let mut app = App::new(vec![], Prefs::default());
    // as before menus, whatever the shipped definition lists (this test is not about the menus)
    crate::test_support::as_before_menus(&mut app);
    app.open_sample();
    let tab = app.schema.tabs[0].clone();
    let keys: Vec<String> = tab_rows(&mut app, &tab).iter().take(2).map(|r| r["key"].as_str().unwrap().to_string()).collect();
    for (i, k) in keys.iter().enumerate() {
        let s = app.schema.settings.iter_mut().find(|s| &s.key == k).unwrap();
        s.help = format!("Help {i}.");
        s.help_from_file = i == 0;
    }
    let rows = tab_rows(&mut app, &tab);
    for (i, k) in keys.iter().enumerate() {
        let r = rows.iter().find(|r| r["key"] == k.as_str()).unwrap();
        assert_eq!((&r["help"], &r["help_from_file"]), (&json!(format!("Help {i}.")), &json!(i == 0)));
    }
    let hovers = ask(&mut app, "state", json!({}))["row_hovers"].clone();
    assert_eq!((hovers["help"].as_str(), hovers["help_own"].as_str()), (Some("From the camera's own help"), Some("Camset's own description (not the camera's own help)")));
    app.prefs.expert = true;   // set in the desktop app
    let hovers = ask(&mut app, "state", json!({}))["row_hovers"].clone();
    assert_eq!(hovers["help"], format!("From the camera's own help ({})", app.schema.help_file_name()).as_str());
    assert!(hovers["help_own"].as_str().unwrap().starts_with("Camset's own description, from the definition"), "{}", hovers["help_own"]);
}

/// The owner's rule in the window and on the page ("a new user with a different camera shouldn't get the a1 II
/// help"): a made-up second camera's definition, chosen in Expert mode to read the file with, shows none of the
/// ILCE-1M2's help, even with a copy of the ILCE-1M2's help file renamed for it, which is refused and named in what
/// the page's Settings and Expert line show. Back on the ILCE-1M2's own definition the camera's help is shown, and
/// each option's hover says whose words it is, value by value.
#[test]
fn another_cameras_definition_shows_none_of_the_a1s_help() {
    use crate::definitions::definitions_tests::{a1_with, app_with, scratch, shipped};
    let (dir, user, help) = (scratch("web_help_file"), scratch("web_help_user"), scratch("web_help_dir"));
    std::fs::write(user.join("ILCE-0X0_fw4.00.json"), a1_with(|v| {
        v["model"] = "ILCE-0X0".into(); v["layouts"][0]["model"] = "ILCE-0X0".into(); v["camera"]["model"] = "ILCE-0X0".into();
        for s in v["settings"].as_array_mut().unwrap() {
            let o = s.as_object_mut().unwrap();
            o.remove("help");
            o.remove("option_help");
        }
    })).unwrap();
    let mut app = app_with(&user);
    let all: serde_json::Map<String, Value> = app.defs.shipped("ILCE-1M2", "4.00").unwrap().settings.iter()
        .map(|s| (s.key.clone(), json!({"help": "The a1 II's words.", "option_help": [[0, "An a1 II option."]]}))).collect();
    let a1s = json!({"model": "ILCE-1M2", "firmware": "4.00", "source": "a test", "settings": all}).to_string();
    std::fs::write(help.join("help_ILCE-1M2_fw4.00.json"), &a1s).unwrap();
    std::fs::write(help.join("help_ILCE-0X0_fw4.00.json"), &a1s).unwrap();
    app.defs = Definitions::load(Some(shipped()), vec![shipped()], user.clone(), std::slice::from_ref(&help));
    app.prefs.expert = true;   // set in the desktop app
    let f = dir.join("CAMSET01.DAT");
    std::fs::write(&f, include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
    app.open(f);
    let other = app.defs.find("ILCE-0X0", "4.00").unwrap().origin.clone();
    app.override_definition(Some(other));
    assert_eq!(app.schema.model, "ILCE-0X0");
    // the window's state: no help at all, and the refused file with why
    assert!(app.schema.settings.iter().all(|s| s.help.is_empty() && s.option_help.is_empty() && !s.help_from_file && s.option_help_from_file.is_empty()));
    let why = "Help file not used: help_ILCE-0X0_fw4.00.json: it is for the ILCE-1M2 firmware 4.00, not the ILCE-0X0 firmware 4.00. The help shown is Camset's own, from the definition, where it has some.";
    assert_eq!(app.schema.help_refusals(), vec![why.to_string()]);
    // the page's rows: no help, and no option's hover holds any
    for tab in app.schema.tabs.clone() {
        for r in tab_rows(&mut app, &tab) {
            assert_eq!((&r["help"], &r["help_from_file"]), (&json!(""), &json!(false)), "{}", r["key"]);
            for o in r["options"].as_array().into_iter().flatten() {
                assert!(o[3].is_null() || o[3] == json!(UNPROVED_HOVER), "{}: {}", r["key"], o[3]);
            }
        }
    }
    // what the page's Settings and Expert line show: the file by its name, never its folder
    let st = ask(&mut app, "state", json!({}));
    assert_eq!(st["help_src"], "");
    assert_eq!(st["help_refused"], json!([{ "file": "help_ILCE-0X0_fw4.00.json", "text": why }]));
    let listed = st["schemas"].as_array().unwrap().iter().find(|d| d["model"] == "ILCE-0X0").unwrap();
    assert_eq!(listed["help_refused"], json!([why]));
    assert!(!st.to_string().contains(&help.to_string_lossy().to_string()), "no folder on the page");
    // the ILCE-1M2's own definition: the camera's help, and each option's hover says whose it is
    app.override_definition(None);
    assert_eq!(app.schema.model, "ILCE-1M2");
    assert!(app.schema.settings.iter().all(|s| s.help == "The a1 II's words." && s.help_from_file) && app.schema.help_refused.is_empty());
    let tab = app.schema.tabs[0].clone();
    let rows = tab_rows(&mut app, &tab);
    assert!(rows.iter().all(|r| r["help"] == "The a1 II's words." && r["help_from_file"] == true));
    let opts: Vec<(i64, String)> = rows.iter().flat_map(|r| r["options"].as_array().cloned().unwrap_or_default())
        .filter_map(|o| Some((o[0].as_i64()?, o[3].as_str()?.to_string()))).collect();
    let camera = "From the camera's own help (help_ILCE-1M2_fw4.00.json)";
    assert!(opts.iter().any(|(v, h)| *v == 0 && h.starts_with(&format!("An a1 II option.\n\n{camera}"))), "{opts:?}");
    assert!(opts.iter().filter(|(v, _)| *v == 0).all(|(_, h)| h.contains(camera)));
    assert!(opts.iter().filter(|(v, _)| *v != 0).all(|(_, h)| !h.contains(camera)), "the definition's own words for the other values");
    let own: Vec<&String> = opts.iter().filter(|(v, h)| *v != 0 && h.as_str() != UNPROVED_HOVER).map(|(_, h)| h).collect();
    assert!(own.iter().all(|h| h.contains("\n\nCamset's own description, from the definition ILCE-1M2_fw4.00.json (not the camera's own help)")), "{own:?}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&user);
    let _ = std::fs::remove_dir_all(&help);
}

/// The page draws Focus Area's options as the window's detail panel does, from the definition's `option_tree`: the
/// row carries the main options, Spot with its sizes ([value, label under Spot, seen, help]) beside the flat list
/// the other controls use; a size is set as any value is, and the row's label stays the flat one ("Spot: M"). A
/// setting the camera lists flat, or a definition without the field, carries no tree.
#[test]
fn options_nested_as_on_the_camera() {
    let mut app = App::new(vec![], Prefs::default());
    // as before menus, whatever the shipped definition lists (this test is not about the menus)
    crate::test_support::as_before_menus(&mut app);
    app.open_sample();
    app.allow_unobserved = true;
    let fa = app.schema.settings.iter().find(|s| s.key == "global:0x0f46").unwrap().clone();
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": fa.tab }));
    let rows: Vec<Value> = j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).collect();
    let row = rows.iter().find(|r| r["key"] == fa.key).expect("Focus Area's row").clone();
    let tree = row["tree"].as_array().expect("the option tree");
    let mains: Vec<&str> = tree.iter().map(|n| n["label"].as_str().unwrap()).collect();
    assert_eq!(mains, ["Wide", "Zone", "Center Fix", "Spot", "Expand Spot", "Custom", "Tracking"]);
    let spot = tree.iter().find(|n| n["label"] == "Spot").unwrap();
    let sizes: Vec<&str> = spot["options"].as_array().unwrap().iter().map(|o| o[1].as_str().unwrap()).collect();
    assert_eq!(sizes, ["XL", "L", "M", "S", "XS"]);
    assert_eq!(row["options"].as_array().unwrap().len(), 24, "the flat list stays");
    let m = spot["options"].as_array().unwrap().iter().find(|o| o[1] == "M").unwrap()[0].as_i64().unwrap();
    let j = ask(&mut app, "set", json!({ "target": 0, "key": fa.key, "value": m }));
    assert_eq!((j["row"]["value"].as_i64(), j["row"]["label"].as_str()), (Some(m), Some("Spot: M")));
    assert!(j["row"]["tree"].is_array());
    let wb = app.schema.settings.iter().find(|s| s.key == "global:0x0367").unwrap().clone();
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": wb.tab }));
    let flat = j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).find(|r| r["key"] == wb.key).unwrap();
    assert!(flat.get("tree").is_none() && flat["kind"] == "choice", "White Balance: the camera's list, flat");
    for s in app.schema.settings.iter_mut() {
        s.option_tree.clear();
    }
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": fa.tab }));
    let row = j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).find(|r| r["key"] == fa.key).unwrap();
    assert!(row.get("tree").is_none(), "no option_tree: the flat list only");
}

/// A number shown other than as stored (`shown_as`) carries how with its row; a disputed setting is sent in Expert
/// mode only, as the window shows it. Nothing of how a proof was made reaches a row: no name sources, no proof of
/// the memories keeping it (the lean definition holds none, docs/decisions/0016).
#[test]
fn shown_as_and_disputed_in_the_row() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let doc = app.doc.as_ref().unwrap();
    let ranged = app.schema.settings.iter().position(|s| s.range.is_some() && s.text.is_none() && s.area == "global" && s.scalar && !App::expert_only(s) && doc.value(0, s.slot()).is_some()).unwrap();
    let choice = app.schema.settings.iter().position(|s| s.values.len() >= 3 && s.range.is_none() && s.text.is_none() && s.area == "global" && !App::expert_only(s) && doc.value(0, s.slot()).is_some()).unwrap();
    {
        let s = &mut app.schema.settings[ranged];
        s.shown_as = Some(camset_editor::schema::ShownAs { divide: 100, decimals: 0 });
    }
    app.schema.settings[choice].disputed = true;
    let (rk, ck) = (app.schema.settings[ranged].key.clone(), app.schema.settings[choice].key.clone());
    let row_of = |app: &mut App, key: &str| {
        let linked = app.web_linked(0, key).unwrap();
        app.web_row(0, &linked)
    };
    let r = row_of(&mut app, &rk);
    assert_eq!(r["shown_as"], json!({ "divide": 100, "decimals": 0 }));
    let c = row_of(&mut app, &ck);
    assert!(c.get("disputed").is_none(), "nothing of it outside Expert mode");
    app.prefs.expert = true;
    let c = row_of(&mut app, &ck);
    assert_eq!(c["disputed"], json!(DISPUTED));
    for k in ["names", "stored_proof", "evidence", "blocked"] {
        assert!(c.get(k).is_none(), "{k}");
    }
    assert!(page_script().contains("r.disputed && expert"));
    for gone in ["r.names", "r.stored_proof", "r.evidence", "r.blocked"] {
        assert!(!page_script().contains(gone), "the page still reads {gone}");
    }
}

/// The page lays a tab out as the window does: as on the camera (`layout`: Drive Mode's row, the choices of its
/// options under it, the camera's submenus as headings), with the switch the page offers ("places", "flat"), and
/// the flat list once it asks for it (the editor keeps the choice). Drive Mode's row carries the choice of the
/// option chosen now, and a change to that choice answers Drive Mode's row too.
#[test]
fn rows_as_on_the_camera() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": "Shooting" }));
    assert_eq!((j["places"].as_bool(), j["flat"].as_bool()), (Some(true), Some(false)));
    let drive = j["groups"].as_array().unwrap().iter().find(|g| g["name"] == "Drive Mode").unwrap().clone();
    let (layout, rows) = (drive["layout"].as_array().unwrap(), drive["rows"].as_array().unwrap());
    let keys: Vec<&Value> = layout.iter().filter_map(|l| l.get("key")).collect();
    assert_eq!(keys, rows.iter().map(|r| &r["key"]).collect::<Vec<_>>(), "the rows in the order the layout draws them");
    assert_eq!(rows[0]["name"], "Drive Mode");
    assert_eq!(layout[0]["depth"].as_u64(), Some(0));
    assert!(layout.iter().any(|l| l["head"] == "Cont. Shooting Speed" && l["depth"] == 0));
    // the choices of Drive Mode's options are no rows here, only beside them in its details; the group counts them
    assert!(!rows.iter().any(|r| r["name"].as_str().unwrap().starts_with("Drive memory")), "no sub-choice rows as on the camera");
    assert_eq!(drive["beside"], json!(true));
    let subs = rows[0]["subs"]["rows"].as_array().unwrap();
    assert_eq!(subs.len(), 7);
    assert!(subs[0]["place"].as_str().unwrap().starts_with("On the camera: Drive Mode, the choice for its option "));
    assert!(subs.iter().all(|r| r.get("beside").is_none()), "no link to its owner inside its owner");
    // the options with a choice of their own; set to Continuous Shooting, Drive Mode's row shows the speed
    let options: Vec<&str> = rows[0]["subs"]["options"].as_array().unwrap().iter().map(|o| o.as_str().unwrap()).collect();
    assert!(options.contains(&"Continuous Shooting") && options.contains(&"DRO Bracket"), "{options:?}");
    let drive_s = app.schema.settings.iter().find(|s| s.key == rows[0]["key"]).unwrap().clone();
    let cont = drive_s.values.iter().find(|(_, l)| l == "Continuous Shooting").unwrap().0;
    let j = ask(&mut app, "set", json!({ "target": 0, "key": drive_s.key, "value": cont }));
    let now = j["row"]["subs"]["now"].clone();
    assert_eq!(now, json!("Continuous Shooting"));
    let shown: Vec<Value> = j["row"]["subs"]["rows"].as_array().unwrap().iter().filter(|r| r["option"] == now).cloned().collect();
    assert_eq!(shown.len(), 1);
    assert_eq!((&shown[0]["option"], &shown[0]["name"]), (&json!("Continuous Shooting"), &json!("Drive memory - continuous shooting speed")));
    let other = shown[0]["options"].as_array().unwrap().iter().map(|o| o[0].as_i64().unwrap()).find(|v| Some(*v) != shown[0]["value"].as_i64()).unwrap();
    let j = ask(&mut app, "set", json!({ "target": 0, "key": shown[0]["key"], "value": other }));
    let back: Vec<&Value> = j["rows"].as_array().unwrap().iter().map(|r| &r["key"]).collect();
    assert!(back.contains(&&json!(drive_s.key)), "Drive Mode's row comes back with its choice: {back:?}");
    let back = j["rows"].as_array().unwrap().iter().find(|r| r["key"] == drive_s.key.as_str()).unwrap()["subs"].clone();
    assert_eq!(back["rows"].as_array().unwrap().iter().find(|r| r["key"] == shown[0]["key"]).unwrap()["value"], other);
    assert_eq!(back["edited"], json!(1), "an edited choice, for Only edited and the group's badge");
    // a search lists a choice as a row, with the way to its owner's row; the flat list (below) has no such link
    let hit = ask(&mut app, "tab", json!({ "target": 0, "tab": "Shooting", "q": "continuous shooting speed" }));
    let hit = hit["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).find(|r| r["key"] == shown[0]["key"]).unwrap();
    assert_eq!((&hit["beside"]["owner"], &hit["beside"]["option"]), (&json!(drive_s.key), &json!("Continuous Shooting")));
    assert!(hit["beside"]["open_group"].is_string());
    // the flat list: no layout, and the page notices
    let rev = ask(&mut app, "state", json!({}))["rev"].clone();
    ask(&mut app, "prefs", json!({ "name": "flat_list", "value": true }));
    assert!(app.prefs.flat_list);
    assert_ne!(ask(&mut app, "state", json!({}))["rev"], rev, "the page would not notice");
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": "Shooting" }));
    assert!(j["groups"].as_array().unwrap().iter().all(|g| g.get("layout").is_none() && g.get("beside").is_none()));
    let flat = j["groups"].as_array().unwrap().iter().find(|g| g["name"] == "Drive Mode").unwrap()["rows"].as_array().unwrap().clone();
    let speed = flat.iter().find(|r| r["key"] == shown[0]["key"]).expect("the flat list keeps the choice as a row");
    assert!(speed.get("beside").is_none());
    assert_eq!((j["places"].as_bool(), j["flat"].as_bool()), (Some(true), Some(true)));
    assert_eq!(ask(&mut app, "state", json!({}))["prefs"]["flat_list"], true);
    app.set_flat_list(false);
}

/// The page follows the layout in use as the window does: as on the camera, Recall Custom hold 1's settings are in
/// Shooting Mode under Reg. Custom Shoot Set (the hold's own group gone from the tab), TC/UB opens with "In Movie
/// mode" and comes where the Movie menu has it, and every link to a setting (the record map, Compare, My Menu)
/// names the group that shows it now ("open_group"); in the flat list, the setting's own group, as before. Without
/// the camera's menus Compare's rows are the ones it always had, each in its setting's own group (in a menu they are
/// grouped as Edit groups them there: `compare_has_edits_entries_with_the_rows_that_differ`).
#[test]
fn the_page_follows_the_layout_in_its_groups_and_links() {
    let mut app = App::new(vec![], Prefs { expert: true, ..Prefs::default() });
    // as before menus, whatever the shipped definition lists (this test is not about the menus)
    crate::test_support::as_before_menus(&mut app);
    app.open_sample();
    let hold = app.schema.settings.iter().find(|s| s.group == "Recall Custom hold 1" && s.name == "Shoot Mode" && s.area == "global").unwrap().clone();
    let fn1 = app.schema.settings.iter().find(|s| s.group == "Fn Menu" && s.area == "global" && s.row_group.is_some()).unwrap().clone();
    let names = |j: &Value| j["groups"].as_array().unwrap().iter().map(|g| g["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let link = |app: &mut App| {
        let rec = ask(app, "records", json!({ "target": 0, "q": format!("0x{:04x}", fn1.id) }));
        let rec = rec["rows"].as_array().unwrap().iter().find(|r| r["setting"]["key"] == fn1.key.as_str()).unwrap()["setting"]["open_group"].clone();
        let cmp = ask(app, "compare", json!({ "cols": [["a", 0], ["a", 1]], "diff_filter": "all", "q": fn1.name }));
        let cmp = cmp["rows"].as_array().unwrap().iter().find(|r| r["key"] == fn1.key.as_str()).map(|r| (r["group"].clone(), r["open_group"].clone()));
        (rec, cmp)
    };
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": "Shooting" }));
    let shown = names(&j);
    assert!(!shown.iter().any(|g| g.starts_with("Recall Custom hold")), "{shown:?}");
    let at = |n: &str| shown.iter().position(|x| x == n).unwrap();
    assert!(at("Audio Recording") < at("TC/UB") && at("TC/UB") < at("Image Stabilization"), "{shown:?}");
    let groups = j["groups"].as_array().unwrap();
    let mode = groups.iter().find(|g| g["name"] == "Shooting Mode").unwrap();
    assert!(mode["rows"].as_array().unwrap().iter().any(|r| r["key"] == hold.key.as_str()));
    assert!(mode["layout"].as_array().unwrap().iter().any(|l| l["head"] == "Recall Custom hold 1" && l["path"][0] == "Reg. Custom Shoot Set"));
    let tc = groups.iter().find(|g| g["name"] == "TC/UB").unwrap();
    assert_eq!((&tc["layout"][0]["mode"], &tc["layout"][0]["name"]), (&json!("In Movie mode"), &json!("Movie")));
    let (rec, cmp) = link(&mut app);
    assert_eq!(rec, "Operation Customize");
    let (group, open) = cmp.expect("an Fn Menu setting in Compare");
    assert_eq!((group.as_str(), open.as_str()), (Some("Fn Menu"), Some("Operation Customize")), "Compare keeps the setting's group, and opens it where Edit shows it");
    // the flat list: the hold's own group, in the tab and in the links
    ask(&mut app, "prefs", json!({ "name": "flat_list", "value": true }));
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": "Shooting" }));
    assert!(names(&j).contains(&"Recall Custom hold 1".to_string()));
    let (rec, cmp) = link(&mut app);
    assert_eq!((rec, cmp), (json!("Fn Menu"), Some((json!("Fn Menu"), json!("Fn Menu")))), "the flat list: its own group in Compare too");
    app.set_flat_list(false);
}

/// A setting whose row is in another tab (`row_tab`) is on that tab's page as on the camera, in the row's group
/// under its row, and every link to it opens that tab ("open_tab") and group, as the window's; the flat list keeps
/// it in its own tab and group.
#[test]
fn the_page_shows_a_row_in_another_tab_there() {
    let mut app = App::new(vec![], Prefs { expert: true, ..Prefs::default() });          // the record map's links
    app.open_sample();
    let key = app.schema.settings.iter().find(|s| s.area == "global" && !s.expert && s.row_mode.is_none() && s.row_tab.as_deref() == Some("Setup") && s.tab != "Setup").unwrap().clone();
    let group = key.row_group.clone().unwrap();
    let on_page = |app: &mut App, tab: &str| -> Option<(String, Value)> {
        let j = ask(app, "tab", json!({ "target": 0, "tab": tab }));
        j["groups"].as_array().unwrap().iter().find(|g| g["rows"].as_array().unwrap().iter().any(|r| r["key"] == key.key.as_str()))
            .map(|g| (g["name"].as_str().unwrap().to_string(), g["layout"].clone()))
    };
    let link = |app: &mut App| {
        let rec = ask(app, "records", json!({ "target": 0, "q": format!("0x{:04x}", key.id) }));
        let s = rec["rows"].as_array().unwrap().iter().find(|r| r["setting"]["key"] == key.key.as_str()).unwrap()["setting"].clone();
        (s["open_tab"].as_str().unwrap().to_string(), s["open_group"].as_str().unwrap().to_string())
    };
    let (g, layout) = on_page(&mut app, "Setup").expect("on Setup's page as on the camera");
    assert_eq!(g, group);
    let at = layout.as_array().unwrap().iter().position(|l| l["key"] == key.key.as_str()).unwrap();
    assert_eq!((&layout[at]["depth"], &layout[at - 1]["head"]), (&json!(1), &json!("Custom Key/Dial Set. (Movie)")), "under its row");
    assert!(on_page(&mut app, &key.tab).is_none(), "not on its own tab's page too");
    assert_eq!(link(&mut app), ("Setup".to_string(), group));
    ask(&mut app, "prefs", json!({ "name": "flat_list", "value": true }));
    assert_eq!(on_page(&mut app, &key.tab).map(|x| x.0), Some(key.group.clone()));
    assert!(on_page(&mut app, "Setup").is_none());
    assert_eq!(link(&mut app), (key.tab.clone(), key.group.clone()));
    app.set_flat_list(false);
}

/// The sample from the welcome page, the Edit history with a Revert per record, the Backups window's copies
/// (opened only from its list) and the recent files.
#[test]
fn backups_history_sample_recent() {
    let mut app = App::new(vec![], Prefs::default());
    assert_eq!(answer(&mut app, "history", json!({})).status, 409);
    ask(&mut app, "sample", json!({}));
    assert_eq!(ask(&mut app, "state", json!({}))["file"]["source"], "sample");
    let (st, cur, other) = changeable(&app);
    ask(&mut app, "set", json!({ "target": 0, "key": st.key, "value": other }));
    assert_eq!(ask(&mut app, "state", json!({}))["history"], 1);
    let h = ask(&mut app, "history", json!({}));
    let samples = ask(&mut app, "state", json!({}))["samples"].as_array().unwrap().clone();
    assert!(samples.len() > 1 && samples.iter().any(|x| x["draft"] == false) && samples.iter().any(|x| x["draft"] == true), "{samples:?}");
    let mut draft_app = App::new(vec![], Prefs::default());
    assert_eq!(answer(&mut draft_app, "sample", json!({ "model": "ILCE-0X0", "firmware": "1.00" })).status, 404);
    ask(&mut draft_app, "sample", json!({ "model": "ILCE-7M4", "firmware": "6.02" }));
    let draft_state = ask(&mut draft_app, "state", json!({}));
    assert_eq!(draft_state["file"]["source"], "sample");
    assert_eq!(draft_state["file"]["model"], "ILCE-7M4");
    assert_eq!(draft_state["file"]["edit_draft"], true);
    assert_eq!(draft_state["file"]["unlock"]["kind"], "draft");
    let steps = h["steps"].as_array().unwrap();
    assert!(!steps.is_empty() && steps.iter().all(|x| x["step"] == 0 && x["before"] != x["after"]));
    let mine = steps.iter().find(|x| x["id"] == st.id && x["section"] == 0).expect("the edit's setting");
    assert_eq!((&mine["after"], &mine["key"]), (&json!(st.label_for(other).unwrap()), &json!(st.key)));
    assert_eq!(answer(&mut app, "revert_history", json!({ "step": 9, "section": 0, "id": st.id, "key": st.key })).status, 400);
    assert_eq!(answer(&mut app, "revert_history", json!({ "step": 0, "section": 0, "id": st.id, "key": "no such key" })).status, 400);
    ask(&mut app, "revert_history", json!({ "step": 0, "section": 0, "id": st.id, "key": st.key }));
    assert_eq!(app.doc.as_ref().unwrap().value(0, st.slot()), Some(cur));
    assert_eq!(app.undo.len(), 2, "a revert is an edit of its own");
    // a file on disk (a recent one), opened: the editor keeps a copy of it as first opened, which the Backups
    // window lists and opens; a path the list does not hold is refused
    let dir = std::env::temp_dir().join(format!("camset_web_test_files_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
    let free = c.sections[0].records().iter().find(|r| r.elem_size == 1 && r.count == 1 && app.schema.find(false, r.id).is_none()).unwrap().id;
    c.sections[0].get_mut(free).unwrap().put(None, 77).unwrap();
    let file = dir.join("WEBTEST1.DAT");
    std::fs::write(&file, c.to_bytes()).unwrap();
    app.prefs.recent = vec![file.display().to_string()];
    assert_eq!(answer(&mut app, "open_recent", json!({ "index": 99 })).status, 400);
    ask(&mut app, "open_recent", json!({ "index": 0 }));
    assert_eq!(app.doc.as_ref().unwrap().path, file);
    let b = ask(&mut app, "backups", json!({}));
    assert_eq!(b["dirs"]["originals"], shown_path(&App::originals_dir()).as_str());
    let list = b["list"].as_array().unwrap();
    let kinds = ["Original, as first opened", "Camera, just before a write", "Camera, read back after a write", "Written to the camera", "Camera, read"];
    assert!(list.iter().all(|x| kinds.contains(&x["kind"].as_str().unwrap())));
    let kept = list.iter().find(|x| x["name"].as_str().unwrap().starts_with("WEBTEST1_")).expect("the copy kept on opening").clone();
    assert_eq!((&kept["kind"], &kept["folder"]), (&json!("Original, as first opened"), &json!("originals")));
    assert!(list.iter().all(|x| x.get("path").is_none() && ["originals", "camera"].contains(&x["folder"].as_str().unwrap())), "no folder of this computer in the list");
    let name = kept["name"].as_str().unwrap();
    for bad in [json!({ "path": file.to_str().unwrap() }), json!({}), json!({ "index": 9999 }), json!({ "folder": "originals" }),
        json!({ "folder": "originals", "name": 7 }), json!({ "folder": "originals", "name": "WEBTEST1.DAT" }), json!({ "folder": "camera", "name": name }),
        json!({ "folder": "..", "name": name }), json!({ "folder": "originals", "name": format!("../originals/{name}") })] {
        assert_eq!(answer(&mut app, "open_backup", bad.clone()).status, 400, "{bad}");
    }
    // a page older than the editor (a place in the list and a name, no folder) is asked to reload
    let old = answer(&mut app, "open_backup", json!({ "index": 0, "name": name }));
    assert!(old.status == 400 && String::from_utf8_lossy(&old.body).contains("reload the page"), "{}", String::from_utf8_lossy(&old.body));
    // since the list was shown, a copy of the same name kept in the camera folder (by a read, or by another test of
    // this run: the editor's folders are the whole run's), newer, so at the top: the copy shown moved down and its
    // name is in the list twice. Each opens from the folder named, never the other folder's
    /// A file this test put in the editor's folders, removed however the test ends.
    struct RemovedAtEnd(PathBuf);
    impl Drop for RemovedAtEnd {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    std::fs::create_dir_all(App::camera_dir()).unwrap();
    let twin = App::camera_dir().join(name);
    std::fs::write(&twin, c.to_bytes()).unwrap();
    let _twin = RemovedAtEnd(twin.clone());
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(3600);
    std::fs::File::options().write(true).open(&twin).unwrap().set_modified(later).unwrap();
    let now = App::list_backups();
    let at = |folder: &str| now.iter().position(|b| b.folder == folder && b.path.file_name().is_some_and(|f| f.to_string_lossy() == name));
    assert!(at("camera").is_some_and(|t| at("originals").is_some_and(|k| t < k)), "the twin above the copy: {:?} {:?}", at("camera"), at("originals"));
    ask(&mut app, "open_backup", json!({ "folder": "camera", "name": name }));
    assert_eq!(app.doc.as_ref().unwrap().path, twin);
    ask(&mut app, "open_backup", json!({ "folder": kept["folder"], "name": name }));
    assert_eq!(app.doc.as_ref().unwrap().path, App::originals_dir().join(name));
    let s = ask(&mut app, "state", json!({}));
    assert_eq!(s["file"]["name"], kept["name"]);
    assert_eq!(s["recent"][0]["name"], kept["name"], "the copy opened is now the latest recent file");
    // the state names files, never the folders they are in
    assert!(s["file"].get("path").is_none() && s["recent"][0]["path"] == kept["name"]);
    ask(&mut app, "clear_recent", json!({}));
    assert!(app.prefs.recent.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The copy the page names (its folder and its name) out of the list as it is now: found wherever it moved, the copy
/// of that name in the other folder never taken for it; a page older than the editor (no folder) asked to reload; no
/// name, or a name or folder the list does not hold, refused; two names in one folder that read the same as text
/// refused rather than either opened.
#[test]
fn a_copy_named_from_the_page_is_found_where_it_is_now() {
    let (o, c) = ("originals", "camera");
    let list = |names: &[(&'static str, &str)]| names.iter().map(|&(d, n)| Backup { when: String::new(), kind: "", folder: d, path: Path::new(d).join(n) }).collect::<Vec<_>>();
    let pick = |l: Vec<Backup>, folder: Option<&str>, name: Option<&str>| App::listed_backup(l, folder, name).map(|b| b.path).map_err(|e| e.status);
    let (ob, cb) = (Path::new(o).join("B.DAT"), Path::new(c).join("B.DAT"));
    // shown as B (originals), A, B (camera): each B from its own folder
    let shown = [(o, "B.DAT"), (o, "A.DAT"), (c, "B.DAT")];
    assert_eq!(pick(list(&shown), Some(o), Some("B.DAT")), Ok(ob.clone()));
    assert_eq!(pick(list(&shown), Some(c), Some("B.DAT")), Ok(cb.clone()));
    // since, a read put N at the top and the camera's B is gone: the page's first row is the second now, and the only
    // B left is the other folder's, which is not the one asked for
    let now = [(c, "N.DAT"), (o, "B.DAT"), (o, "A.DAT")];
    assert_eq!(pick(list(&now), Some(o), Some("B.DAT")), Ok(ob.clone()));
    assert_eq!(pick(list(&now), Some(c), Some("B.DAT")), Err(400), "the camera's B is gone");
    // a B kept in the camera folder since, at the top: the originals' B moved down, still the one asked for
    let twin = [(c, "B.DAT"), (o, "B.DAT"), (o, "A.DAT")];
    assert_eq!(pick(list(&twin), Some(o), Some("B.DAT")), Ok(ob.clone()));
    assert_eq!(pick(list(&twin), Some(c), Some("B.DAT")), Ok(cb.clone()));
    for (folder, name) in [(Some(o), None), (None, None), (Some("elsewhere"), Some("A.DAT")), (Some(c), Some("A.DAT")), (Some(o), Some("Z.DAT")), (Some(o), Some("originals/A.DAT"))] {
        assert_eq!(pick(list(&now), folder, name), Err(400), "{folder:?} {name:?}");
    }
    let old = App::listed_backup(list(&now), None, Some("A.DAT")).err().unwrap();
    assert!(old.status == 400 && String::from_utf8_lossy(&old.body).contains("reload the page"), "a page older than the editor names no folder");
    // names that are not valid Unicode read alike as text: one alone opens, two are refused
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let odd_name = |b: &[u8]| Path::new(o).join(std::ffi::OsStr::from_bytes(b));
        let odd = |b: &[u8]| Backup { when: String::new(), kind: "", folder: o, path: odd_name(b) };
        assert_eq!(pick(vec![odd(b"B\xff.DAT")], Some(o), Some("B\u{fffd}.DAT")), Ok(odd_name(b"B\xff.DAT")));
        assert_eq!(pick(vec![odd(b"B\xff.DAT"), odd(b"B\xfe.DAT")], Some(o), Some("B\u{fffd}.DAT")), Err(409));
    }
}

/// Export CSV as a download: Edit mode's set, one line per setting shown (the page's search and Only edited
/// apply), or the columns of a comparison; Export layout; Edit anyway only for a file that needs it.
#[test]
fn csv_and_layout_downloads() {
    let mut app = App::new(vec![], Prefs::default());
    // as before menus, whatever the shipped definition lists (this test is not about the menus)
    crate::test_support::as_before_menus(&mut app);
    app.open_sample();
    let a = answer(&mut app, "csv", json!({ "target": 0 }));
    assert_eq!((a.status, a.content_type), (200, "text/csv"));
    assert!(a.download.as_deref().unwrap().ends_with("_live_settings.csv"));
    let text = String::from_utf8(a.body).unwrap();
    assert!(text.starts_with("\u{feff}Tab,Group,Setting,Value,Original\n"), "no record numbers or notes outside Expert mode");
    let (want, n) = app.csv_text(None, 0, "", &BarKey::All, false);
    assert_eq!(text, want);
    let shown: Vec<&Setting> = app.settings_in(0, None).collect();
    assert_eq!(n, shown.iter().enumerate().filter(|(i, s)| !shown[..*i].iter().any(|o| o.twin_of(s))).count(), "one line per setting shown");
    assert_eq!(text.matches("\n\"").count(), n);
    let word = app.schema.settings[0].name.split(' ').next().unwrap().to_string();
    let some = String::from_utf8(answer(&mut app, "csv", json!({ "target": 0, "q": word })).body).unwrap();
    assert!(some.matches("\n\"").count() < n);
    let edited = String::from_utf8(answer(&mut app, "csv", json!({ "target": 0, "only": true })).body).unwrap();
    assert_eq!(edited.matches("\n\"").count(), 0, "nothing edited yet");
    // a comparison: the columns given, each open and shown
    assert_eq!(answer(&mut app, "csv", json!({ "compare": true, "cols": [["a", 0]] })).status, 400);
    assert_eq!(answer(&mut app, "csv", json!({ "compare": true, "cols": [["a", 0], ["b", 0]] })).status, 400);
    if let Some(&m) = app.dial_sets().first() {
        let c = answer(&mut app, "csv", json!({ "compare": true, "cols": [["a", 0], ["a", m]], "diff_filter": "all" }));
        assert!(c.download.as_deref().unwrap().ends_with("_compare.csv"));
        let t = String::from_utf8(c.body).unwrap();
        assert_eq!(t, app.csv_text(Some((&[Col::a(0), Col::a(m)], false, app.show_raw)), 0, "", &BarKey::All, false).0);
        assert_eq!(t.matches("\n\"").count(), app.compare_rows(None, &BarKey::All, "").len(), "Compare's All, the tiles' memory records too");
    }
    let l = answer(&mut app, "layout", json!({}));
    assert_eq!(l.status, 200);
    let j: Value = serde_json::from_slice(&l.body).unwrap();
    assert_eq!(j["signature"], app.doc.as_ref().unwrap().signature.as_str());
    assert_eq!(answer(&mut app, "layout", json!({ "src": "b" })).status, 409);
    // Edit anyway / Edit draft unlock directly from the web UI (or desktop) with modal summary payload.
    assert_eq!(answer(&mut app, "edit_anyway", json!({})).status, 409, "not offered when layout is already checked");
    app.doc.as_mut().unwrap().signature = "unchecked".into();
    let f = ask(&mut app, "state", json!({}))["file"].clone();
    assert_eq!((&f["editable"], &f["edit_anyway"], &f["unlock"]["kind"]), (&json!(false), &json!(true), &json!("unchecked")));
    assert!(!app.doc.as_ref().unwrap().unchecked_ok && !app.editable(), "still view only");
    assert_eq!(answer(&mut app, "edit_anyway", json!({})).status, 200);
    let f = ask(&mut app, "state", json!({}))["file"].clone();
    assert_eq!((&f["editable"], &f["edit_anyway"], &f["unlock"]), (&json!(true), &json!(false), &Value::Null));
}

/// One record put back from the page's record map: a record of the file, as it was opened. A number past the
/// record numbers, or a request that names no set or no record, is refused, never taken for another record.
#[test]
fn revert_record_from_the_page() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let (s, v) = crate::write::safety_tests::changeable(&app);
    app.apply(vec![Action::Set(0, s.slot(), v)]);
    assert_eq!(app.unsaved(), 1);
    let wrapped = u64::from(s.id) + 65536;
    assert_eq!(answer(&mut app, "revert_record", json!({ "section": 0, "id": wrapped })).status, 400, "0x{wrapped:x} is no record");
    assert_eq!(answer(&mut app, "revert_record", json!({ "id": s.id })).status, 400, "no set named");
    assert_eq!(answer(&mut app, "revert_record", json!({ "section": 0 })).status, 400, "no record named");
    assert_eq!(answer(&mut app, "revert_record", json!({ "section": 99, "id": s.id })).status, 400, "a set the file does not hold");
    assert_eq!(app.unsaved(), 1, "nothing put back by a refused request");
    assert_eq!(answer(&mut app, "revert_record", json!({ "section": 0, "id": s.id })).status, 200);
    assert_eq!(app.unsaved(), 0);
}

/// All edits and the Edit history as the window lists them: each value in its words, with the number it is stored
/// as only while the raw numbers are shown (Settings), and the setting's key, which the page's Revert names.
#[test]
fn all_edits_with_their_numbers() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let (st, cur, other) = changeable(&app);
    ask(&mut app, "set", json!({ "target": 0, "key": st.key, "value": other }));
    let (l0, l1) = (st.label_for(cur).unwrap(), st.label_for(other).unwrap());
    let row = |app: &mut App| ask(app, "changes", json!({}))["changes"].as_array().unwrap().iter().find(|x| x["id"] == st.id && x["section"] == 0).unwrap().clone();
    let step = |app: &mut App| ask(app, "history", json!({}))["steps"].as_array().unwrap().iter().find(|x| x["id"] == st.id && x["section"] == 0).unwrap().clone();
    let (r, h) = (row(&mut app), step(&mut app));
    assert_eq!((&r["was"], &r["now"], &r["key"]), (&json!(l0), &json!(l1), &json!(st.key)));
    assert_eq!((&h["before"], &h["after"], &h["key"]), (&json!(l0), &json!(l1), &json!(st.key)));
    app.show_raw = true;
    let (r, h) = (row(&mut app), step(&mut app));
    assert_eq!((&r["was"], &r["now"]), (&json!(format!("{l0} [{cur}]")), &json!(format!("{l1} [{other}]"))));
    assert_eq!((&h["before"], &h["after"]), (&json!(format!("{l0} [{cur}]")), &json!(format!("{l1} [{other}]"))));
    // a record no setting names, changed: named in plain words outside Expert mode, as the window names it
    // (`unnamed`), its number in Expert mode only, and reverted by its record
    let free = app.doc.as_ref().unwrap().edited.sections[0].records().iter().find(|r| r.elem_size == 1 && r.count == 1 && app.schema.find(false, r.id).is_none()).unwrap().id;
    let was = app.doc.as_ref().unwrap().edited.sections[0].get(free).unwrap().get(None).unwrap();
    app.doc.as_mut().unwrap().edited.sections[0].get_mut(free).unwrap().put(None, (was + 1) % 100).unwrap();
    let unnamed = |app: &mut App| ask(app, "changes", json!({}))["changes"].as_array().unwrap().iter().find(|x| x["id"] == free).unwrap().clone();
    let u = unnamed(&mut app);
    assert_eq!((&u["name"], &u["key"]), (&json!(app.unnamed(free)), &Value::Null));
    assert!(!u["name"].as_str().unwrap().contains("0x"), "{u}");
    app.prefs.expert = true;
    assert_eq!(unnamed(&mut app)["name"], json!(format!("record 0x{free:04x}")));
}

/// My Menu from a row: added to the first page with room, shown on the row, removed again; a setting the
/// camera's My Menu cannot hold is refused.
#[test]
fn mymenu_from_the_page() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    if app.mymenu_pages().is_none() {
        return;
    }
    // make room when the sample's My Menu is full
    let held = app.schema.settings.iter().find(|s| s.area == "global" && s.menu_code.is_some_and(|c| app.mymenu_find(c).is_some())).cloned();
    if let Some(h) = held {
        ask(&mut app, "mymenu", json!({ "key": h.key, "add": false }));
        assert!(app.mymenu_find(h.menu_code.unwrap()).is_none());
    }
    let s = app.schema.settings.iter().find(|s| s.area == "global" && s.menu_code.is_some_and(|c| app.mymenu_find(c).is_none())).cloned().unwrap();
    let code = s.menu_code.unwrap();
    let r = ask(&mut app, "mymenu", json!({ "key": s.key, "add": true }));
    assert!(r["message"].as_str().unwrap().starts_with("Added to My Menu"));
    let (page, item) = app.mymenu_find(code).unwrap();
    let row = tab_rows(&mut app, &s.tab).into_iter().find(|r| r["key"] == s.key.as_str()).unwrap();
    assert_eq!((&row["mymenu_on"], &row["menu_code"]), (&json!(true), &json!(true)));
    assert_eq!(row["mymenu"], json!({ "page": page + 1, "item": item + 1 }));
    assert_eq!(answer(&mut app, "mymenu", json!({ "key": s.key, "add": true })).status, 400, "already there");
    ask(&mut app, "mymenu", json!({ "key": s.key, "add": false }));
    assert!(app.mymenu_find(code).is_none());
    if let Some(none) = app.schema.settings.iter().find(|s| s.area == "global" && s.menu_code.is_none()).cloned() {
        assert_eq!(answer(&mut app, "mymenu", json!({ "key": none.key, "add": true })).status, 400);
        let row = tab_rows(&mut app, &none.tab).into_iter().find(|r| r["key"] == none.key.as_str());
        assert!(row.is_none_or(|r| r["mymenu_why"].as_str().is_some_and(|w| !w.is_empty())));
    }
    assert_eq!(answer(&mut app, "mymenu", json!({ "key": "no_such_key", "add": true })).status, 404);
}

/// The My Menu page as the window's: its entry under Main with the places that hold an item, each page's places
/// with the item's name and the setting it opens; an item moved and taken out from its place (refused for a place
/// the page showed holding another item); the settings of My Menu's own tab as rows of the live settings, with a
/// note, while a memory is edited. Every setting the page's Menu shows is reachable from an entry of it, and
/// without My Menu in the definition its tab's settings are under Other.
#[test]
fn mymenu_page_as_the_window_has_it() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let mm = app.schema.camera.my_menu.clone().unwrap();
    let name = app.schema.camera.text.my_menu_name().to_string();
    // two items at the top of the first page (added when the sample holds fewer), taken as the file opened
    while app.mymenu_pages().unwrap()[0].iter().filter(|&&c| c != mm.empty).count() < 2 {
        let code = app.schema.settings.iter().filter_map(|s| s.menu_code).find(|&c| app.mymenu_find(c).is_none()).unwrap();
        let (acts, _) = app.mymenu_add(code).unwrap();
        app.apply(acts);
    }
    let doc = app.doc.as_mut().unwrap();
    doc.original = doc.edited.clone();
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    let (label, _) = app.mymenu_entry_words();
    assert_eq!((&s["my_menu"]["name"], &s["my_menu"]["label"]), (&json!(name), &json!(label)));
    assert_eq!(s["routes"][&name], json!({ "page": "mymenu" }));
    assert!(!s["tabs"].as_array().unwrap().contains(&json!(name)));
    let j = ask(&mut app, "mymenu_page", json!({ "target": 0 }));
    assert!(j["memory"].is_null() && j["lead"].as_str().unwrap().contains(&format!("choose Add to {name}")));
    let pages = j["pages"].as_array().unwrap();
    assert_eq!(pages.len(), mm.records.len());
    assert_eq!(pages[0]["name"], format!("{name} 1").as_str());
    let places = app.mymenu_places().unwrap();
    for (pg, ours) in pages.iter().zip(&places) {
        let shown = pg["places"].as_array().unwrap();
        assert_eq!(shown.len(), ours.len());
        for (x, o) in shown.iter().zip(ours) {
            assert_eq!((&x["code"], &x["name"], &x["empty"]), (&json!(o.code), &json!(o.name), &json!(o.empty)));
            match o.settings.first() {
                Some(set) => assert_eq!((&x["opens"]["key"], &x["opens"]["tab"]), (&json!(set.key), &json!(set.tab))),
                None => assert!(x["opens"].is_null()),
            }
            assert_eq!(x["more"].as_array().unwrap().len(), o.settings.len().saturating_sub(1));
        }
    }
    // the first item moved down, then taken out; a place the page showed holding another item is refused
    let (a, b) = (places[0][0].code, places[0][1].code);
    assert_eq!(pages[0]["places"][0]["up"], false);
    let r = ask(&mut app, "mymenu_slot", json!({ "page": 0, "item": 0, "code": a, "do": "down" }));
    assert!(r["message"].as_str().unwrap().starts_with(&format!("Moved to {name} page 1, item 2")));
    assert_eq!(&app.mymenu_pages().unwrap()[0][..2], &[b, a]);
    let x = &ask(&mut app, "mymenu_page", json!({}))["pages"][0]["places"][0];
    assert_eq!((&x["code"], &x["edited"], &x["was"]), (&json!(b), &json!(true), &json!(places[0][0].name)));
    assert_eq!(answer(&mut app, "mymenu_slot", json!({ "page": 0, "item": 0, "code": a, "do": "remove" })).status, 409, "the page showed another item there");
    assert_eq!(answer(&mut app, "mymenu_slot", json!({ "page": 0, "item": 0, "code": b, "do": "up" })).status, 400, "the first item does not move up");
    assert_eq!(answer(&mut app, "mymenu_slot", json!({ "page": 99, "item": 0, "code": b, "do": "remove" })).status, 409);
    ask(&mut app, "mymenu_slot", json!({ "page": 0, "item": 1, "code": a, "do": "remove" }));
    assert!(app.mymenu_find(a).is_none());
    // My Menu's own tab: rows of the live settings, also while a memory is edited, with the note
    let own = app.settings_in(0, Some(&name)).next().cloned().unwrap();
    let j = ask(&mut app, "mymenu_page", json!({ "target": 1 }));
    assert!(j["memory"].as_str().unwrap().starts_with(&format!("{name} is part of the live settings")));
    let rows: Vec<&Value> = j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap()).collect();
    let row = rows.iter().find(|r| r["key"] == own.key.as_str()).unwrap();
    assert_eq!(row["target"], 0);
    // every setting the Menu shows has an entry that lists it: a tab of `tabs`, a route to one, or the My Menu page
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    let tabs: Vec<&str> = s["tabs"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    let keys: Vec<&str> = rows.iter().map(|r| r["key"].as_str().unwrap()).collect();
    for x in app.settings_in(0, None) {
        // the entry that shows it (`entry_of`: the one for what the menus do not hold, as on the camera, else its tab's)
        let e = app.entry_of(x);
        match tabs.iter().find(|t| **t == e).copied().or_else(|| s["routes"][&e]["tab"].as_str()) {
            Some(t) => assert!(tabs.contains(&t) && app.settings_in(0, Some(t)).any(|o| o.key == x.key), "{} is under no tab", x.name),
            None => assert!(s["routes"][&e]["page"] == "mymenu" && keys.contains(&x.key.as_str()), "{} is on no page", x.name),
        }
    }
    // a definition without My Menu: no entry, no page, its tab's settings under Other
    app.schema.camera.my_menu = None;
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    assert!(s["my_menu"].is_null());
    assert_eq!(s["routes"][&name], json!({ "page": "tab", "tab": OTHER_TAB }));
    assert!(s["tabs"].as_array().unwrap().contains(&json!(OTHER_TAB)));
    assert!(tab_rows(&mut app, OTHER_TAB).iter().any(|r| r["key"] == own.key.as_str()));
    assert_eq!(answer(&mut app, "mymenu_page", json!({})).status, 409);
}

/// The page's My Menu places take any item, as the window's pickers: the page lists every item a place can hold
/// (with the tab of a setting that carries it and where it is in My Menu), which places have the picker (an item's,
/// and on a packed page the first empty one), and "set" puts an item in a place by `mymenu_set`'s rules, refused
/// and said as there; the places are Expert-only, so the page reads them from the records, and their edits count
/// on My Menu's entry, not on a tab's.
#[test]
fn mymenu_places_take_any_item_from_the_page() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let mm = app.schema.camera.my_menu.clone().unwrap();
    let name = app.schema.camera.text.my_menu_name().to_string();
    let empty_page: Vec<Action> = (0..7u16).map(|i| Action::Set(0, (mm.records[0], Some(i)), mm.empty)).collect();
    app.apply(empty_page);
    let doc = app.doc.as_mut().unwrap();
    doc.original = doc.edited.clone();
    let j = ask(&mut app, "mymenu_page", json!({ "target": 0 }));
    let items = j["items"].as_array().unwrap();
    assert_eq!(items.len(), app.mymenu_items().len());
    assert!(items.iter().all(|x| x["code"] != mm.empty && x["name"].as_str().is_some_and(|n| !n.is_empty())));
    assert_eq!(j["excluded"], json!(app.mymenu_excluded_words()));
    let picks: Vec<bool> = j["pages"][0]["places"].as_array().unwrap().iter().map(|x| x["pick"].as_bool().unwrap()).collect();
    assert_eq!(picks, [true, false, false, false, false, false, false], "an empty packed page: its first place only");
    let carried: std::collections::HashSet<i64> = app.schema.settings.iter().filter_map(|s| s.menu_code).collect();
    let free = items.iter().find(|x| !carried.contains(&x["code"].as_i64().unwrap()) && x["in"].is_null()).unwrap();
    let code = free["code"].as_i64().unwrap();
    assert!(free["tab"].is_null());
    // an item no setting carries, into the page's first place: shown by its name, with no setting to open
    let r = ask(&mut app, "mymenu_slot", json!({ "page": 0, "item": 0, "code": mm.empty, "do": "set", "to": code }));
    assert!(r["message"].as_str().unwrap().starts_with(&format!("Added {} to {name} page 1, item 1", free["name"].as_str().unwrap())));
    let j = ask(&mut app, "mymenu_page", json!({}));
    let x = &j["pages"][0]["places"][0];
    assert_eq!((&x["code"], &x["name"], &x["edited"], &x["opens"], &x["pick"]), (&json!(code), &free["name"], &json!(true), &Value::Null, &json!(true)));
    assert_eq!(j["pages"][0]["places"][1]["pick"], true, "the next empty place takes the next item");
    assert!(j["items"].as_array().unwrap().iter().any(|x| x["code"] == code && x["in"] == json!({ "page": 1, "item": 1 })));
    // refused, and said: already there, a place the page showed holding another item, no item named
    assert_eq!(answer(&mut app, "mymenu_slot", json!({ "page": 0, "item": 1, "code": mm.empty, "do": "set", "to": code })).status, 400);
    assert_eq!(answer(&mut app, "mymenu_slot", json!({ "page": 0, "item": 0, "code": mm.empty, "do": "set", "to": code })).status, 409);
    assert_eq!(answer(&mut app, "mymenu_slot", json!({ "page": 0, "item": 0, "code": code, "do": "set" })).status, 400);
    // replaced where it stands
    let other = items.iter().map(|x| x["code"].as_i64().unwrap()).find(|&c| c != code && carried.contains(&c)).unwrap();
    ask(&mut app, "mymenu_slot", json!({ "page": 0, "item": 0, "code": code, "do": "set", "to": other }));
    assert_eq!(&app.mymenu_pages().unwrap()[0][..2], &[other, mm.empty]);
    // its edits count on My Menu's entry, not on the tab of its places
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    assert_eq!(s["my_menu"]["edited"], 1);
    let slot_tab = app.schema.settings.iter().find(|s| s.area == "global" && s.id == mm.records[0]).unwrap().tab.clone();
    assert!(s["tab_info"].as_array().unwrap().iter().all(|t| t["edited"] == 0), "{slot_tab} counts no place");
    // the page's picker asks for it so, and draws the places the editor gives the picker
    assert!(page_script().contains(r#"do: "set", to: code"#) && page_script().contains("x.pick ?") && page_script().contains("j.items.filter"));
}

/// The entry for the settings the camera's menus do not hold, on the page as in the window: listed after the tabs
/// as on the camera, with its hover, its groups named by tab and group, every setting reachable through the
/// `open_tab` a link carries; the flat list has no such entry, and a page left on it goes to the first tab.
#[test]
fn off_menu_entry_on_the_page() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let off = app.schema.camera.text.off_menu_name().to_string();
    let default_s = ask(&mut app, "state", json!({ "target": 0 }));
    assert!(!default_s["tabs"].as_array().unwrap().contains(&json!(off)), "off-menu entry stays hidden outside Expert mode");
    app.prefs.expert = true;
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    let tabs: Vec<&str> = s["tabs"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    assert_eq!(tabs.last(), Some(&off.as_str()));
    let info = s["tab_info"].as_array().unwrap().iter().find(|t| t["name"] == off.as_str()).unwrap();
    assert_eq!(info["title"], App::off_menu_hover());
    let away: Vec<Setting> = app.settings_in(0, Some(&off)).cloned().collect();
    assert!(!away.is_empty() && away.iter().all(|s| app.off_menu(s) && !s.placed()));
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": off }));
    let groups = j["groups"].as_array().unwrap();
    for g in groups {
        let first = away.iter().find(|s| g["rows"][0]["key"] == s.key.as_str()).unwrap();
        assert_eq!((&g["name"], &g["tab"]), (&json!(App::off_group(first)), &json!(first.tab)));
    }
    // a link to one opens that entry, in its group
    let one = away[0].clone();
    let j = ask(&mut app, "records", json!({ "target": 0, "q": format!("0x{:04x}", one.id) }));
    let link = j["rows"].as_array().unwrap().iter().find_map(|r| (r["setting"]["key"] == one.key.as_str()).then(|| r["setting"].clone())).unwrap();
    assert_eq!((&link["open_tab"], &link["open_group"]), (&json!(off), &json!(App::off_group(&one))));
    // the flat list: no such entry, every setting in its tab, and a route to the first tab
    app.prefs.flat_list = true;
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    assert!(!s["tabs"].as_array().unwrap().contains(&json!(off)));
    assert_eq!(s["routes"][&off], json!({ "page": "tab", "tab": app.schema.tabs[0] }));
    assert!(tab_rows(&mut app, &one.tab).iter().any(|r| r["key"] == one.key.as_str()));
    assert_eq!(app.entry_of(&one), one.tab);
    // the page's links go by `open_tab`, and the entry's hover is drawn
    assert!(page_script().contains("menuPlace(s.open_tab || s.tab)") && page_script().contains("t.title || undefined"));
}

/// Unified camera-style drill-down for family options (Picture Profiles & Creative Looks): resting Color/Tone
/// shows only the camera's top rows (with `group_families` for the "Compare in table" bar, no inline PP1 tree,
/// no empty `More`), zero standalone family tables in the sidebar even in Expert mode, `pages` with `drill: true`
/// on both Picture Profile and Creative Look, `option_page` / `family_table` endpoints, and `open_sub` on `web_place`.
#[test]
fn an_option_opens_its_page_on_the_page() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let Some(pp_own) = app.settings_in(0, None).find(|s| !app.drill_pages(s).is_empty() && app.settings_in(0, None).any(|x| x.page_of(s))).cloned() else { return };
    let look_own = app.settings_in(0, None).find(|s| !app.drill_pages(s).is_empty() && s.key != pp_own.key).cloned().expect("Creative Look picker also uses drill_pages");
    let dp = app.drill_pages(&pp_own)[0].clone();
    let row = app.web_row(0, std::slice::from_ref(&pp_own));
    let first = &row["pages"][0];
    assert_eq!((&first["option"], &first["owner_key"], &first["drill"]), (&json!(dp.option), &json!(pp_own.key), &json!(true)));
    assert_eq!(first["words"], json!(format!("Edit {} parameters ›", dp.option)));
    let look_row = app.web_row(0, std::slice::from_ref(&look_own));
    assert!(look_row["subs"].is_null(), "no duplicate stacked subs on family look row in camera layout");
    assert!(look_row["pages"].as_array().is_some_and(|p| p.iter().all(|x| x["drill"] == true)), "Creative Look shares the exact same drill structure");
    let on = app.schema.settings.iter().find(|s| s.key == dp.first_key).cloned().unwrap();
    let tab = app.layout_tab(&on).to_string();
    let home = menu_rows::camera_group(&pp_own).to_string();
    for expert in [false, true] {
        app.prefs.expert = expert;
        let j = ask(&mut app, "tab", json!({ "target": 0, "tab": tab }));
        let groups = j["groups"].as_array().unwrap();
        assert!(groups.iter().all(|g| g["page"].is_null()), "no group of the camera's own is a page group");
        assert!(groups.iter().all(|g| g["family"] != true), "no duplicate family table beside Color/Tone (Expert {expert})");
        let g = groups.iter().find(|g| g["name"] == home.as_str()).expect("hosting group");
        assert!(!g["rows"].as_array().unwrap().iter().any(|r| r["key"] == json!(dp.first_key)), "no inline PP parameters in resting group");
        assert!(g["layout"].as_array().into_iter().flatten().all(|l| l["more"].is_null() && l["head"] != json!(dp.option)), "no empty more or PP1 heading in resting layout");
        assert!(g["group_families"].as_array().is_some_and(|fs| fs.len() == 2), "Compare in table metadata present (Expert {expert})");
    }
    app.prefs.expert = false;
    let sub = ask(&mut app, "option_page", json!({ "target": 0, "tab": tab, "group": home, "owner_key": pp_own.key, "owner_name": pp_own.name, "option": dp.option }));
    assert_eq!((&sub["sub_kind"], &sub["option"], &sub["owner_key"]), (&json!("option"), &json!(dp.option), &json!(pp_own.key)));
    let layout = sub["layout"].as_array().expect("option_page layout");
    assert!(layout.iter().all(|l| l["head"] != json!(dp.option)), "no redundant option heading inside option_page");
    assert!(layout.iter().any(|l| l["head"].is_string() && l["depth"] == 0), "PP sub-headings at depth 0 inside option_page");
    assert!(sub["rows"].as_array().unwrap().iter().any(|r| r["key"] == json!(dp.first_key)), "option_page rows hold PP parameters");
    let look_dp = app.drill_pages(&look_own)[0].clone();
    let look_sub = ask(&mut app, "option_page", json!({ "target": 0, "tab": tab, "group": home, "owner_key": look_own.key, "owner_name": look_own.name, "option": look_dp.option }));
    assert_eq!((&look_sub["sub_kind"], &look_sub["option"]), (&json!("option"), &json!(look_dp.option)));
    assert!(look_sub["rows"].as_array().unwrap().len() >= 7);
    let tbl = ask(&mut app, "family_table", json!({ "target": 0, "tab": tab, "group": home, "title": dp.family_title }));
    assert_eq!((&tbl["sub_kind"], &tbl["title"], &tbl["family"]["family"]), (&json!("table"), &json!(dp.family_title), &json!(true)));
    let place = app.web_place(&on, 0, Some("Still"));
    assert_eq!(place["open_sub"]["kind"], json!("option"));
    assert_eq!(place["open_sub"]["option"], json!(dp.option));
    if let Some(unplaced) = app.settings_in(0, None).find(|s| !s.placed() && app.is_family(s) && s.tab == tab).cloned() {
        let unplaced_place = app.web_place(&unplaced, 0, Some("Still"));
        assert_eq!(unplaced_place["open_sub"]["kind"], json!("table"));
    }
    assert!(page_script().contains("function pageLinks(r)") && page_script().contains("function drawSubOption(j)") && page_script().contains("function drawSubTable(j)"));
}

/// Picture Profiles and Creative Looks as tables: standalone `family: true` sidebar groups appear in Flat list
/// only (`family_table`); in camera layout, every family hosted by a group is opened via `"family_table"` from inside it.
#[test]
fn families_as_tables() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let Some(f) = app.schema.camera.families.iter().find(|f| !f.prefix.is_empty()).cloned() else { return };
    let Some(tab) = app.settings_in(0, None).find(|s| s.group.starts_with(&f.prefix)).map(|s| s.tab.clone()) else { return };
    for expert in [false, true] {
        app.prefs.expert = expert;
        let groups = ask(&mut app, "tab", json!({ "target": 0, "tab": tab }))["groups"].as_array().unwrap().clone();
        assert!(app.camera_layout() && groups.iter().all(|g| g["family"] != true), "no standalone table in camera layout (Expert {expert})");
    }
    app.prefs.expert = false;
    app.prefs.flat_list = true;
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": tab }));
    let groups = j["groups"].as_array().unwrap();
    assert_eq!(groups[0]["family"], true, "the families come first, as in the window");
    // no group of a family's own beside its table
    assert!(groups.iter().all(|g| g["family"] == true || !g["name"].as_str().unwrap().starts_with(&f.prefix)), "no group of a family on its own");
    let fam = groups.iter().find(|g| g["name"] == f.title.as_str()).expect("the family as one group").clone();
    let (params, profiles, cells, rows) = (fam["params"].as_array().unwrap(), fam["profiles"].as_array().unwrap(), fam["cells"].as_array().unwrap(), fam["rows"].as_array().unwrap());
    assert_eq!(cells.len(), params.len());
    assert!(!profiles.is_empty() && cells.iter().all(|c| c.as_array().unwrap().len() == profiles.len()));
    let keys: Vec<&Value> = cells.iter().flat_map(|c| c.as_array().unwrap()).filter(|k| !k.is_null()).collect();
    assert_eq!(keys.len(), rows.len(), "each row is one cell");
    for (p, line) in params.iter().zip(cells) {
        for k in line.as_array().unwrap().iter().filter(|k| !k.is_null()) {
            assert_eq!(rows.iter().find(|r| r["key"] == *k).unwrap()["name"], *p);
        }
    }
    let Some(cell) = rows.iter().find(|r| r["editable"] == true && r["kind"] == "choice" && r["options"].as_array().unwrap().len() >= 2).cloned() else { return };
    let other = cell["options"].as_array().unwrap().iter().map(|o| o[0].clone()).find(|v| *v != cell["value"]).unwrap();
    ask(&mut app, "set", json!({ "target": 0, "key": cell["key"], "value": other }));
    let j = ask(&mut app, "tab", json!({ "target": 0, "tab": tab }));
    let fam = j["groups"].as_array().unwrap().iter().find(|g| g["name"] == f.title.as_str()).unwrap().clone();
    let changed: Vec<&Value> = fam["rows"].as_array().unwrap().iter().filter(|r| r["changed"] == true).collect();
    assert!(changed.iter().any(|r| r["key"] == cell["key"]));
    // with it, only the copies the camera keeps of it (`copies`), which follow it
    let copies = app.schema.settings.iter().find(|s| s.key == cell["key"].as_str().unwrap()).map(|s| s.copies.clone()).unwrap_or_default();
    assert!(changed.iter().all(|r| r["key"] == cell["key"] || copies.iter().any(|k| r["key"] == k.as_str())), "{changed:?}");
}

/// The camera cards on the page, without a camera: the link and the address, the setup steps with their ticks
/// and their fold, the 📷 button, and the requests refused for a camera the editor does not know, and a login, which
/// the page cannot send. (Nothing here searches or reads: those reach the camera helper.)
#[test]
fn camera_cards_from_the_page() {
    let mut app = App::new(vec![], Prefs::default());
    let c = ask(&mut app, "state", json!({}))["camera"].clone();
    assert_eq!((&c["link"], &c["button"]["text"]), (&json!(""), &json!("📷 Not set up")), "no camera link program");
    // a program there, never run here: a file of the test's own, as every system has one (Windows has no /bin/sh)
    let dir = crate::definitions::definitions_tests::scratch("web_camera_cards");
    let stand_in = dir.join("not_a_program");
    std::fs::write(&stand_in, "").unwrap();
    app.prefs.probe_path = Some(stand_in.display().to_string());
    app.caches.helper_seen.set(None);
    let c = ask(&mut app, "state", json!({}))["camera"].clone();
    assert_eq!((&c["link"], &c["button"]["text"]), (&json!(""), &json!("📷 Set up the camera…")), "the window's words");
    let c = ask(&mut app, "camera_cards", json!({}))["camera"].clone();
    assert_eq!(c["checks"].as_array().unwrap().len(), c["steps"].as_array().unwrap().len());
    assert_eq!(c["steps_open"], true, "no camera known and none found");
    // a known camera (made up) at an address: the page may choose that address, not a new one
    app.prefs.cameras.push(KnownCamera { model: "ILCE-1M2".into(), mac: "02:00:00:00:00:01".into(), ip: "192.0.2.10".into(), serial: "TEST0001".into(),
        link: "network".into(), last_seen: "20260101_120000".into(), ..Default::default() });
    let r = ask(&mut app, "camera_link", json!({ "link": "network", "ip": "192.0.2.10" }));
    assert_eq!((app.prefs.link.as_str(), app.prefs.camera_ip.as_str()), ("network", "192.0.2.10"));
    assert_eq!(r["camera"]["button"]["text"], "📷 Network 192.0.2.10", "every camera request answers with the cards");
    // Typing a new address is allowed from an authenticated session (still rejecting malformed characters).
    let typed = ask(&mut app, "camera_link", json!({ "link": "network", "ip": "192.0.2.99" }));
    assert_eq!(typed["camera"]["ip"], "192.0.2.99");
    assert_eq!(app.prefs.camera_ip, "192.0.2.99");
    ask(&mut app, "camera_link", json!({ "link": "network", "ip": "192.0.2.10" }));
    assert_eq!(app.prefs.camera_ip, "192.0.2.10");
    // the state, asked every few seconds, names no address, serial number or MAC address; the cards do
    let s = ask(&mut app, "state", json!({}));
    assert_eq!(s["camera"]["button"]["text"], "📷 Network");
    assert_eq!(s["link"]["text"], "Network");
    for secret in ["192.0.2.10", "02:00:00:00:00:01", "TEST0001"] {
        assert!(!s.to_string().contains(secret), "the state carries {secret}");
    }
    // nor this computer's home folder (which names its user): the editor's own (%USERPROFILE% on Windows, where
    // $HOME is seldom set), as the state's JSON writes it (each "\" of a Windows path doubled)
    let home = home_folder().display().to_string();
    let written = serde_json::to_string(&home).unwrap();
    let written = written.trim_matches('"');
    assert!(home.len() < 2 || !s.to_string().contains(written), "the state names {home}");
    let c = ask(&mut app, "camera_cards", json!({}))["camera"].clone();
    assert_eq!((&c["ip"], &c["known"][0]["serial"]), (&json!("192.0.2.10"), &json!("TEST0001")));
    assert_eq!(c["steps"], json!(app.setup_steps().0));
    // whether a login is saved, in words; never where
    let note = c["credentials_note"].as_str().unwrap();
    assert!(!note.contains(".config") && !note.contains("network.json"), "{note}");
    assert!(c["login_saved"].is_boolean());
    assert_eq!(ask(&mut app, "camera_check", json!({ "index": 0, "value": true }))["camera"]["checks"][0], true);
    assert_eq!(answer(&mut app, "camera_check", json!({ "index": 99, "value": true })).status, 400);
    assert_eq!(ask(&mut app, "camera_steps", json!({ "open": false }))["camera"]["steps_open"], false);
    ask(&mut app, "camera_link", json!({ "link": "usb" }));
    assert!(app.link_ui.connect_checks.is_empty(), "another link: its own steps, none ticked");
    assert_eq!(answer(&mut app, "camera_link", json!({ "link": "pigeon" })).status, 400);
    assert_eq!(answer(&mut app, "camera_link", json!({ "link": "network", "ip": "192.0.2.1; x" })).status, 400);
    // named and taken off the list from the page (its login and the trust in it stay: the desktop app's Forget)
    app.prefs.cameras[0].link = "usb".into();
    ask(&mut app, "camera_name", json!({ "known": 0, "name": "Test body" }));
    assert_eq!(app.prefs.cameras[0].name, "Test body");
    assert_eq!(ask(&mut app, "camera_cards", json!({}))["camera"]["known"][0]["name"], "Test body");
    assert_eq!(ask(&mut app, "state", json!({}))["read_sub"], "Test body over USB. Usually about 5 seconds.");
    // once this computer has timed reads over the link: their median, in the card, the Read button's hover and
    // the Write window's line, as the window says it
    for s in [8.3, 9.4, 9.8] { app.prefs.note_read("usb", s); }
    let s = ask(&mut app, "state", json!({}));
    assert_eq!((s["read_sub"].as_str(), s["read_time"].as_str()), (Some("Test body over USB. Usually about 9 seconds."), Some("9 seconds")));
    assert_eq!(s["read_tip"], "Read the camera's current settings over USB or the network (usually about 9 seconds)");
    app.prefs.read_times.clear();
    // the search's hover says what its progress line says
    assert_eq!(ask(&mut app, "camera_cards", json!({}))["camera"]["search_tip"], search_tip());
    assert!(search_tip().ends_with(&format!("(about {SEARCH_TIME})")));
    // Write-only camera login works on loopback/test peer and never echoes user or password.
    let saved_login = ask(&mut app, "camera_login", json!({ "user": "alice", "password": "secret-password" }));
    assert_eq!(saved_login["ok"], json!(true));
    assert!(!saved_login.to_string().contains("alice") && !saved_login.to_string().contains("secret-password"));
    assert!(app.link_ui.net_user.is_empty() && app.link_ui.net_pass.is_empty());
    assert_eq!(saved_login["camera"]["login_saved"], json!(true));
    assert_eq!(answer(&mut app, "camera_login", json!({ "user": "", "password": "p" })).status, 400);
    assert_eq!(answer(&mut app, "camera_login", json!({ "user": "u", "password": "" })).status, 400);
    // Verify Target summary line was dropped and camera_use_known switches active camera cleanly.
    assert!(c.get("target_line").is_none() && c.get("target_ready").is_none());
    app.prefs.link = "network".into();
    let switched = ask(&mut app, "camera_use_known", json!({ "index": 0 }));
    assert_eq!(switched["camera"]["link"], "usb");
    assert_eq!(answer(&mut app, "camera_use_known", json!({ "index": 99 })).status, 400);
    // Forget removes the camera, its credentials, and its host-key trust (same as Desktop Forget).
    ask(&mut app, "camera_forget", json!({ "index": 0 }));
    assert!(app.prefs.cameras.is_empty());
    assert!(app.prefs.camera_ip.is_empty(), "forgetting the active camera clears its stale IP");
    assert!(app.status.contains("forgotten") || app.status.contains("removed") || app.status.contains("Forgot"), "{}", app.status);
    assert_eq!(ask(&mut app, "state", json!({}))["read_sub"], "Over USB or the network. Usually about 5 seconds.");
    for (name, body) in [("camera_use", json!({ "index": 0 })), ("camera_forget", json!({ "index": 0 })), ("camera_name", json!({ "found": 0, "name": "x" })),
                         ("camera_name", json!({ "name": "x" }))] {
        assert_eq!(answer(&mut app, name, body).status, 400, "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The report window as the window has it: the camera link's own words only in Expert mode and only on request
/// (else a line saying where they are), and the ways on it offers; what only the desktop app does (the login,
/// forgetting a camera so it is trusted again) in a line of its own, with no button.
#[test]
fn report_as_the_window_has_it() {
    let mut app = App::new(vec![], Prefs::default());
    app.link_ui.camera_report = Some(CameraReport { title: "✖ Test".into(), ok: false, lines: vec![("A line.".into(), true)],
        probe: "cause: credentials_rejected\nmac: 02:00:00:00:00:01\n".into(), retry: None, offer_usb: true, put_back: false });
    let r = ask(&mut app, "state", json!({}))["report"].clone();
    assert_eq!((r.get("probe"), &r["note"], &r["has_probe"]), (None, &json!(EXPERT_LINK_NOTE), &json!(false)));
    assert_eq!((&r["offer_usb"], &r["in_desktop"]), (&json!(true), &json!(WEB_LOGIN_IN_DESKTOP)));
    assert_eq!(r["lines"][1][0], WEB_LOGIN_IN_DESKTOP);
    assert_eq!(answer(&mut app, "camera_report", json!({})).status, 409, "the link's words are Expert mode's");
    app.prefs.expert = true;   // set in the desktop app
    let s = ask(&mut app, "state", json!({}));
    assert_eq!((s["report"].get("probe"), &s["report"]["has_probe"]), (None, &json!(true)));
    assert!(!s.to_string().contains("02:00:00:00:00:01"), "the state carries the link's words");
    assert_eq!(ask(&mut app, "camera_report", json!({}))["probe"], "cause: credentials_rejected\nmac: 02:00:00:00:00:01");
    app.link_ui.camera_report.as_mut().unwrap().probe = "cause: camera_changed\n".into();
    assert_eq!(ask(&mut app, "state", json!({}))["report"]["in_desktop"], WEB_FORGET_IN_DESKTOP);
    ask(&mut app, "dismiss", json!({}));
    assert!(app.link_ui.camera_report.is_none());
}

/// The files sent up from the page are kept for the latest twenty; one open now stays whatever its age.
#[test]
fn uploads_kept_for_the_latest() {
    let dir = std::env::temp_dir().join(format!("camset_uploads_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sample = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
    let files: Vec<PathBuf> = (0..WEB_UPLOADS_KEPT + 5).map(|i| {
        let p = dir.join(format!("20260101_0000{i:02}_T.DAT"));
        std::fs::write(&p, sample).unwrap();
        p
    }).collect();
    let mut app = App::new(vec![], Prefs::default());
    app.open(files[1].clone());
    app.prune_uploads(&dir, files.last().unwrap());
    let left: Vec<PathBuf> = files.iter().filter(|p| p.exists()).cloned().collect();
    assert_eq!(left.len(), WEB_UPLOADS_KEPT + 1, "the latest, and the one open");
    assert!(files[1].exists() && !files[0].exists() && files.last().unwrap().exists());
    // W-17: each upload in a folder of its own; a folder holding a file open stays, the older ones go whole
    let folders: Vec<PathBuf> = (0..WEB_UPLOADS_KEPT + 3).map(|i| {
        let d = dir.join(format!("2026-01-02_00-00-{i:02}"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("CAMSET01.DAT"), sample).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        d
    }).collect();
    app.open(folders[0].join("CAMSET01.DAT"));
    app.prune_uploads(&dir, &folders.last().unwrap().join("CAMSET01.DAT"));
    assert!(folders[0].join("CAMSET01.DAT").exists(), "open now");
    assert!(!folders[1].exists() && folders.last().unwrap().join("CAMSET01.DAT").exists());
    let left = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(left, WEB_UPLOADS_KEPT + 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Values the camera's menus never offer (`not_offered`): the page offers none of them, even while it offers the
/// values no proof established, and refuses one sent as a change; it lists the one the file holds now, saying
/// why on its hover. A held factory value stays non-offerable unless currently held in the file. The row carries
/// the window's lines (`not_offered_lines`: the menu on the hover), which the page shows under the setting and in
/// Compare's in-place choice, as the window does.
#[test]
fn values_the_menus_never_offer_are_left_out_and_said() {
    use camset_editor::schema::NotOffered;
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let (st, cur, other) = changeable(&app);
    let held = st.values.iter().map(|(v, _)| *v).find(|v| *v != cur && *v != other).expect("a third value");
    let mark = |value, label: &str, why: &str, held| NotOffered { value, label: label.into(), why: why.into(), menu: "Some Menu".into(), held };
    for s in app.schema.settings.iter_mut().filter(|s| s.key == st.key) {
        s.not_offered = vec![mark(other, "Other", "Not on its list.", false), mark(held, "Held", "The factory value.", true)];
    }
    app.allow_unobserved = true;
    let row = |app: &mut App| { let linked = app.web_linked(0, &st.key).unwrap(); app.web_row(0, &linked) };
    let r = row(&mut app);
    let offered: Vec<i64> = r["options"].as_array().unwrap().iter().map(|o| o[0].as_i64().unwrap()).collect();
    assert!(!offered.contains(&other), "never offered, though every value no file has held is asked for: {offered:?}");
    assert!(!offered.contains(&held) && offered.contains(&cur), "held factory value hidden until held in file: {offered:?}");
    assert_eq!(r["not_offered"], json!([{ "text": "Not on the camera's list: Other. Not on its list.", "title": "In Some Menu" },
                                        { "text": "Held: The factory value.", "title": "In Some Menu" }]));
    let refused = answer(&mut app, "set", json!({ "target": 0, "key": st.key, "value": other }));
    assert_eq!((refused.status, &body(&refused)["error"]), (400, &json!("Not a value this setting offers.")));
    // the file holds it now (an edit made elsewhere): listed as the value held now, with no "not checked" beside it
    // (null: the window draws no mark either), why on its hover
    let linked = app.web_linked(0, &st.key).unwrap();
    app.apply(vec![Action::Set(0, linked[0].slot(), other)]);
    let r = row(&mut app);
    let o = r["options"].as_array().unwrap().iter().find(|o| o[0] == json!(other)).expect("the value held now is listed").clone();
    assert_eq!(o[2], Value::Null, "neither established nor not: the menus never offer it");
    assert!(o[3].as_str().unwrap().contains("The camera's menus never offer this value: Not on its list."), "{o}");
    assert!(!o[3].as_str().unwrap().contains(UNPROVED_HOVER), "its hover gives the menus' reason, not the gate's: {o}");
    assert!(page_script().contains("optionWords(r, v, label, seen === false && v !== r.value, help)")
        && page_script().contains("seen === false && v !== e.value ? `${label} (not checked)` : label"),
        "the page marks only a value not checked on the camera that is not the value held now, so a null (never offered) gets no mark");
    app.prefs.expert = true;
    assert_eq!(row(&mut app)["not_offered"][0]["title"], json!("In Some Menu"), "what showed it is the mapping's evidence, in no definition");
    assert!(page_script().contains("r.not_offered || []") && page_script().contains("j.row.not_offered || []"), "the page shows them in the detail and in Compare's choice");
}

/// The page's gate outside Expert mode is the window's (`Setting::established`, read from the proofs): on every list
/// setting of the sample, the page offers what the window offers (`offered`), each option's flag says whether a
/// proof established it, its hover says the camera may refuse a file holding one that is not, and the hidden count
/// is the window's; "Offer values…" brings the rest back on both. The shipped definition holds back values no
/// proof established in proved settings (the Fn Menu's functions no slot proved), and nothing in unproved ones.
#[test]
fn the_page_offers_what_a_proof_established_as_the_window_does() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let keys: Vec<String> = app.settings_in(0, None).filter(|s| s.range.is_none() && s.values.len() >= 2).map(|s| s.key.clone()).collect();
    let (mut held_back, mut unproved_rows) = (0, 0);
    for all in [false, true] {
        app.allow_unobserved = all;
        for key in &keys {
            let Some(linked) = app.web_linked(0, key) else { continue };
            let s = linked[0].clone();
            let r = app.web_row(0, &linked);
            if r["kind"] != "choice" {
                continue;
            }
            let cur = r["value"].as_i64();
            let page: Vec<i64> = r["options"].as_array().unwrap().iter().filter_map(|o| o[0].as_i64()).filter(|v| Some(*v) != cur).collect();
            // the window offers `offered_values`: the proofs' gate, less another video system's values than the file's
            let window: Vec<i64> = app.offered_values(&s, 0).into_iter().map(|(v, _)| v).filter(|v| Some(*v) != cur).collect();
            assert_eq!(page, window, "{key}: the page offers what the window offers");
            assert_eq!(r["hidden"], json!(s.hidden_unproved(all)), "{key}");
            let words = if s.hidden_unproved(all) > 0 { json!(hidden_words(s.hidden_unproved(all))) } else { Value::Null };
            assert_eq!(r["hidden_words"], words, "{key}: the window's line for the values held back");
            for o in r["options"].as_array().unwrap() {
                let v = o[0].as_i64().unwrap();
                if s.never_offered(v).is_none() {
                    assert_eq!(o[2], json!(s.established(v)), "{key} {v}");
                    assert_eq!(o[2] == json!(false), o[3].as_str().is_some_and(|h| h.ends_with(UNPROVED_HOVER)), "{key} {v}: {}", o[3]);
                }
            }
            if !all {
                held_back += s.hidden_unproved(false);
                unproved_rows += usize::from(s.proved.is_none());
                assert!(s.proved.is_some() || s.hidden_unproved(false) == 0, "{key}: no proof, nothing held back");
            }
        }
    }
    assert!(held_back > 0 && unproved_rows > 0, "the sample has both kinds ({held_back} held back)");
    assert!(page_script().contains("out.push(el(\"div\", { class: \"weak\" }, r.hidden_words))") && page_script().contains("j.row.hidden_words"),
        "the page draws the window's line under the setting and in Compare's in-place choice");
}

/// A change answers the rows it changes, the new rev and the edit counts, so the page patches them in place; a
/// refused one answers 4xx with the reason and the row as it still is, so the page puts its control back.
#[test]
fn set_answers_rows_or_the_row_as_it_is() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let (st, cur, other) = changeable(&app);
    let r = ask(&mut app, "set", json!({ "target": 0, "key": st.key, "value": other }));
    assert_eq!((&r["row"]["value"], &r["rows"][0]["key"], &r["edits"], &r["can_undo"]), (&json!(other), &json!(st.key), &json!(app.doc.as_ref().unwrap().changes().len()), &json!(true)));
    assert_eq!(r["rev"], ask(&mut app, "state", json!({}))["rev"], "the rev the state now has");
    let refused = answer(&mut app, "set", json!({ "target": 0, "key": st.key, "value": 999_999 }));
    let b = body(&refused);
    assert_eq!((refused.status, &b["error"], &b["value"], &b["row"]["value"]), (400, &json!("Not a value this setting offers."), &json!(other), &json!(other)));
    // a setting that greys others out: those rows come with the change
    let rule_row = app.settings_in(0, None).find_map(|s| {
        let rule = s.inactive_when.clone()?;
        let unlock = rule.unlock?;
        let owner = app.settings_in(0, None).find(|o| o.id == rule.record && o.index.is_none() && o.scalar)?.clone();
        Some((rule, unlock, owner))
    });
    if let Some((rule, unlock, owner)) = rule_row {
        let r = answer(&mut app, "set", json!({ "target": 0, "key": owner.key, "value": unlock }));
        if r.status == 200 {
            let greyed = app.settings_in(0, None).filter(|s| s.inactive_when.as_ref().is_some_and(|w| w.record == rule.record) && s.name != owner.name).count();
            assert!(body(&r)["rows"].as_array().unwrap().len() > usize::from(greyed > 0), "the greyed rows of {}", owner.name);
        }
    }
    ask(&mut app, "set", json!({ "target": 0, "key": st.key, "value": cur }));
}

/// Changing an `inactive_if` blocker via `"set"` returns dependent rows in `"rows"`, and search results carry their
/// evaluated menu in `row["inactive"]["menu"]` so Activate succeeds even when another sidebar menu is selected.
#[test]
fn set_refreshes_inactive_if_dependents_and_search_carries_activate_menu() {
    let (mut app, dir, user) = crate::test_support::sample_app("web_inactive_if", Some(crate::test_support::grey_stub));
    let set_val = |app: &mut App, id: u16, v: i64| {
        app.doc.as_mut().unwrap().edited.sections[0].get_mut(id).unwrap().put(None, v).unwrap();
        app.schema_gen += 1;
    };
    set_val(&mut app, 0x13bf, 0);
    set_val(&mut app, 0x0248, 2); // S&Q Frame Rate = 120fps (greys Zoom Range in S&Q)
    set_val(&mut app, 0x049c, 0); // HDMI Info. Display = On
    for s in app.schema.settings.iter_mut().filter(|s| s.key == "global:0x02ff") {
        s.row_menus = vec!["S&Q".into()];
    }
    app.schema_gen += 1;

    // 1. web_set on S&Q Frame Rate (0x0248) refreshes Zoom Range (0x02ff)
    let r_sq = ask(&mut app, "set", json!({ "target": 0, "key": "global:0x0248", "value": 4, "menu": "S&Q" }));
    assert!(r_sq["rows"].as_array().unwrap().iter().any(|r| r["key"] == "global:0x02ff"));
    // web_set on HDMI Info. Display (0x049c) refreshes Touch Func. in Shooting (0x0476)
    let r_hdmi = ask(&mut app, "set", json!({ "target": 0, "key": "global:0x049c", "value": 1, "menu": "Still" }));
    assert!(r_hdmi["rows"].as_array().unwrap().iter().any(|r| r["key"] == "global:0x0476"));

    // 2. Search while sidebar menu is "Still": Zoom Range evaluates under "S&Q" and emits inactive.menu = "S&Q"
    ask(&mut app, "set", json!({ "target": 0, "key": "global:0x0248", "value": 2, "menu": "S&Q" }));
    let found = ask(&mut app, "tab", json!({ "target": 0, "q": "Zoom Range", "menu": "Still" }));
    let zoom_row = found["groups"].as_array().unwrap().iter()
        .flat_map(|g| g["rows"].as_array().unwrap().iter())
        .find(|r| r["key"] == "global:0x02ff").cloned().expect("Zoom Range search hit");
    assert_eq!(zoom_row["inactive"]["menu"], json!("S&Q"));
    assert!(zoom_row["inactive"]["unlock"].as_str().is_some());
    assert_eq!(answer(&mut app, "activate", json!({ "target": 0, "key": "global:0x02ff", "menu": "Still" })).status, 409);
    let act_res = answer(&mut app, "activate", json!({
        "target": 0, "key": "global:0x02ff", "menu": zoom_row["inactive"]["menu"].as_str().unwrap()
    }));
    assert_eq!(act_res.status, 200);
    crate::test_support::done(&dir, &user);
}

#[test]
fn set_refreshes_compound_and_option_inactive_dependents() {
    use crate::document::Action;
    let (mut app, dir, user) = crate::test_support::sample_app("web_compound_opt", Some(crate::test_support::grey_stub));
    let zoom_vals: Vec<i64> = app.schema.settings.iter().find(|s| s.key == "global:0x02ff").unwrap().values.iter().map(|(v, _)| *v).collect();
    let other_val = zoom_vals[1];
    for s in app.schema.settings.iter_mut().filter(|s| s.key == "global:0x02ff") {
        s.inactive_if = None;
        s.inactive_rules = vec![
            serde_json::from_value(json!({
                "all": [
                    { "record": 584, "name": "S&Q Frame Rate", "values": [2], "unlock": 4, "unlock_label": "60fps" },
                    { "record": 1180, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off" }
                ],
                "family": ["S&Q"]
            })).unwrap(),
            serde_json::from_value(json!({
                "all": [{ "record": 0x0470, "name": "Touch Operation", "values": [2], "unlock": 0, "unlock_label": "Off" }],
                "family": ["S&Q"]
            })).unwrap(),
        ];
        s.option_inactive = vec![serde_json::from_value(json!({
            "option_values": [other_val],
            "all": [{ "record": 1180, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off" }],
            "family": ["S&Q"]
        })).unwrap()];
    }
    app.schema_gen += 1;
    assert_eq!(app.apply(vec![
        Action::Set(0, (584, None), 2),
        Action::Set(0, (1180, None), 0),
        Action::Set(0, (0x0470, None), 2),
    ]), None);

    let tab: Value = serde_json::from_slice(&answer(&mut app, "tab", json!({ "target": 0, "tab": "Shooting", "menu": "S&Q" })).body).unwrap();
    let z = tab["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().iter()).find(|r| r["key"] == "global:0x02ff").unwrap().clone();
    assert!(z["option_grey"][other_val.to_string()]["text"].as_str().is_some());
    assert!(z["inactive"]["text"].as_str().is_some());
    assert_eq!(z["inactive_extra"][0]["clause"], 1);

    assert_eq!(answer(&mut app, "activate", json!({ "target": 0, "key": "global:0x02ff", "menu": "S&Q", "clause": 1 })).status, 200);
    assert_eq!(app.doc.as_ref().unwrap().value(0, (0x0470, None)), Some(0));

    let set_res: Value = serde_json::from_slice(&answer(&mut app, "set", json!({
        "target": 0, "key": "global:0x049c", "value": 1, "menu": "S&Q"
    })).body).unwrap();
    let refreshed = set_res["rows"].as_array().unwrap().iter().find(|r| r["key"] == "global:0x02ff").expect("zoom refreshed in rows");
    assert!(refreshed["option_grey"].is_null(), "HDMI Off lifts option_grey: {}", refreshed);
    assert!(refreshed["inactive"].is_null(), "HDMI Off lifts clause 0 and clause 1 was already cleared");
    crate::test_support::done(&dir, &user);
}

#[test]
fn web_activate_disabled_when_blocker_is_unverified_outside_expert_mode() {
    let (mut app, dir, user) = crate::test_support::sample_app("web_activate_locked", Some(crate::test_support::grey_stub));
    let set_val = |app: &mut App, id: u16, v: i64| {
        app.doc.as_mut().unwrap().edited.sections[0].get_mut(id).unwrap().put(None, v).unwrap();
    };
    set_val(&mut app, 0x13bf, 0);
    set_val(&mut app, 0x0248, 2); // S&Q Frame Rate = 120fps (greys Zoom Range in S&Q)
    let fallback_proved = app.schema.settings.iter().find_map(|s| s.proved.clone());
    for s in app.schema.settings.iter_mut().filter(|s| s.slot() == (0x0248, None)) {
        if s.proved.is_none() {
            s.proved = fallback_proved.clone();
        }
        if let Some(p) = &mut s.proved {
            p.evidence_tier = Some("unverified".into());
        }
    }
    app.schema_gen += 1;

    let find_zoom = |app: &mut App| {
        let tab: Value = serde_json::from_slice(&answer(app, "tab", json!({ "target": 0, "tab": "Shooting", "menu": "S&Q" })).body).unwrap();
        tab["groups"].as_array().unwrap().iter()
            .flat_map(|g| g["rows"].as_array().unwrap().iter())
            .find(|r| r["key"] == "global:0x02ff").cloned().expect("Zoom Range row")
    };

    let row = find_zoom(&mut app);
    assert!(row["inactive"]["unlock"].as_str().is_some());
    assert!(row["inactive"]["unlock_why"].as_str().is_some_and(|w| w.starts_with("View only")), "got {row}");
    assert_eq!(answer(&mut app, "activate", json!({ "target": 0, "key": "global:0x02ff", "menu": "S&Q" })).status, 409);

    app.prefs.expert = true;
    let row_exp = find_zoom(&mut app);
    assert!(row_exp["inactive"]["unlock"].as_str().is_some());
    assert!(row_exp["inactive"]["unlock_why"].is_null(), "expert mode unlocks blocker: {row_exp}");
    assert_eq!(answer(&mut app, "activate", json!({ "target": 0, "key": "global:0x02ff", "menu": "S&Q" })).status, 200);
    crate::test_support::done(&dir, &user);
}

/// The page's status line names no folder of this computer and no address, whatever the window's says.
#[test]
fn the_page_status_names_no_folder_or_address() {
    assert_eq!(without_addresses("Read from Studio over LAN 192.168.1.50 at 17:44:02."), "Read from Studio over LAN (its address) at 17:44:02.");
    assert_eq!(without_addresses("at http://192.168.1.20:8642 now"), "at http://(its address) now");
    assert_eq!(without_addresses("MAC 00:11:22:33:44:55, or 00-11-22-33-44-55"), "MAC (its MAC address), or (its MAC address)");
    assert_eq!(without_addresses("firmware 4.00, 2026-11-05, 1.2.3, CAMSET01.DAT"), "firmware 4.00, 2026-11-05, 1.2.3, CAMSET01.DAT");
    let mut app = App::new(vec![], Prefs::default());
    let dir = home_folder().join("Cards").join("CAMSET");
    app.status = format!("Saved as CAMSET02.DAT in {} over LAN 192.168.1.50", dir.display());
    let shown = app.page_status();
    assert!(!shown.contains(&home_folder().display().to_string()) && !shown.contains("192.168"), "{shown}");
    assert!(shown.contains("CAMSET02.DAT") && shown.contains("~"), "{shown}");
    assert_eq!(ask(&mut app, "state", json!({}))["status"], shown.as_str());
    // the page's own address: shown in the desktop app's Settings, and the page's status line says so
    app.status = format!("{WEB_ON} http://192.168.1.20:8642");
    assert_eq!(app.page_status(), WEB_ON_FOR_PAGE);
    assert!(!app.page_status().contains("http"));
}

/// The welcome page and Settings > About say what the window's do, word for word: About's lines, links and copied
/// details come with the state, and the page draws them from there. About is Settings' last tab on the page as in
/// the window, the same tabs in the same order, and the status bar's version opens Settings on it; there is no
/// About window of its own, and Settings' foot has no way into About.
#[test]
fn the_page_has_the_windows_words() {
    let mut app = App::new(vec![], Prefs::default());
    let st = ask(&mut app, "state", json!({}));
    assert_eq!(st["open_sub"], app.open_hint().as_str());
    assert_eq!(st["not_sony"], NOT_SONY);
    assert!(NOT_SONY.contains("not affiliated with or endorsed by Sony"));
    assert_eq!(st["about"]["details"], app.about_details().as_str());
    assert_eq!(st["about"]["licence"], licence_words().as_str());
    assert_eq!(st["about"]["links"][2]["url"], ISSUES_URL);
    assert!(page_script().contains("const a = s.about || {};") && page_script().contains("(a.links || []).map") && page_script().contains("copyText(a.details)"));
    assert!(page_script().contains("rel: \"noopener noreferrer\""), "the project's pages open in a new tab, told nothing of the page");
    // the tabs the page draws, in the window's order, About the last; the page's SETTINGS_ABOUT is its place (read
    // with LF line ends, as git checks the script out with CRLF on Windows)
    let script = page_script().replace("\r\n", "\n");
    let tabs: Vec<(String, String)> = serde_json::from_value(st["settings_tabs"].clone()).unwrap();
    assert_eq!(tabs, SettingsTab::ALL.iter().map(|t| (t.label().to_string(), t.subtitle().to_string())).collect::<Vec<_>>());
    let about = SettingsTab::ALL.iter().position(|t| *t == SettingsTab::About).unwrap();
    assert_eq!(about, SettingsTab::ALL.len() - 1, "About is the last tab");
    assert!(script.contains(&format!("\nconst SETTINGS_ABOUT = {about};\n")), "the page's About tab is the window's");
    assert!(script.contains("[settingsAppearance, () => cameraCards(\"settings\"), settingsEditing, settingsFiles, settingsDefinitions, settingsAbout][tab]"));
    // the one way in from outside Settings: the status bar's version
    assert_eq!(script.matches("openSettings(SETTINGS_ABOUT)").count(), 1);
    assert!(script.contains("$(\"foot-version\").addEventListener(\"click\", (e) => {\n  e.stopPropagation();\n  openSettings(SETTINGS_ABOUT);\n});"));
    for gone in ["openWindow(\"about\")", "drawAbout", "About Camset Editor…", "about: false"] {
        assert!(!script.contains(gone), "no About window or button on the page: {gone}");
    }
}

/// A note reaches the page in Expert mode only, as in the window; no evidence goes with it (the lean definition
/// holds none: the runs and the days that prove a note stay with whoever mapped the camera).
#[test]
fn a_note_in_expert_mode_only() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let s = app.schema.settings.iter().find(|s| !s.note.is_empty() && !s.expert && s.area == "global").cloned().expect("a note");
    assert!(!s.note.contains("runs/"));
    let row = app.web_row(0, std::slice::from_ref(&s));
    assert_eq!((row.get("note"), row.get("evidence")), (None, None));
    app.prefs.expert = true;
    let row = app.web_row(0, std::slice::from_ref(&s));
    assert_eq!((&row["note"], row.get("evidence")), (&json!(s.note), None));
    assert_eq!(s.note_shown(true), s.note);
    assert_eq!(s.note_shown(false), "");
}

/// Record IDs and proof lines need Expert mode, while `show_raw` works independently.
#[test]
fn page_display_prefs_need_expert_mode() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    assert!(!app.prefs.expert);
    for name in ["show_record_ids", "show_proof", "show_raw"] {
        assert_eq!(answer(&mut app, "prefs", json!({ "name": name, "value": true })).status, 200, "{name}");
    }
    assert!(app.prefs.show_raw && app.prefs.show_record_ids && app.prefs.show_proof);
    assert!(app.show_raw && !app.shows_proof() && !app.shows_record_ids(), "show_raw works without Expert mode");
    let s = app.schema.settings.iter().find(|s| !s.expert && s.area == "global" && s.text.is_none() && !app.web_row(0, std::slice::from_ref(*s)).is_null()).cloned().unwrap();
    let row = app.web_row(0, std::slice::from_ref(&s));
    assert!(row.get("raw").is_some(), "raw sent even with Expert mode off");
    for f in ["record_id", "proof", "proof_kind"] {
        assert!(row.get(f).is_none(), "{f} sent outside Expert mode");
    }
    app.prefs.expert = true;   // set in the desktop app, which brings record IDs and proofs back
    let row = app.web_row(0, std::slice::from_ref(&s));
    for f in ["raw", "record_id", "proof"] {
        assert!(row.get(f).is_some(), "{f} missing in Expert mode");
    }
}

/// The mapping team's lines (the note, the records a setting lives in, what the camera writes with it) reach the
/// page in Expert mode only, for every row of the shipped definition; a setting the camera's menu does not show
/// says so in plain words while the proof line is off.
#[test]
fn mapping_lines_in_expert_mode_only() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    assert!(!app.prefs.expert && !app.prefs.show_proof);
    let settings: Vec<Setting> = app.schema.settings.iter().filter(|s| !s.expert && s.area == "global").cloned().collect();
    assert!(settings.iter().any(|s| !s.note.is_empty()));
    let mut seen = 0;
    for s in &settings {
        let row = app.web_row(0, std::slice::from_ref(s));
        if row.is_null() {
            continue;
        }
        seen += 1;
        for f in ["note", "records", "evidence", "record"] {
            assert!(row.get(f).is_none(), "{}: {f} sent outside Expert mode", s.key);
        }
        assert_eq!(row.get("not_on_camera").is_some(), s.not_on_camera(), "{}", s.key);
    }
    assert!(seen > 100, "{seen} rows");
    app.prefs.expert = true;
    for s in &settings {
        let row = app.web_row(0, std::slice::from_ref(s));
        if row.is_null() {
            continue;
        }
        for f in ["note", "records"] {
            assert!(row.get(f).is_some(), "{}: {f} missing in Expert mode", s.key);
        }
    }
    // the plain line stands in for the proof line, so it goes when the proof line is on
    app.prefs.show_proof = true;
    let s = settings.iter().find(|s| s.not_on_camera()).expect("a setting not on the camera's menu");
    assert!(app.web_row(0, std::slice::from_ref(s)).get("not_on_camera").is_none());
}

/// The setting a link object of the page names: an owner's row (`owner`), else its own `key`.
fn link_key(v: &Value) -> Option<String> {
    v.get("owner").or_else(|| v.get("key")).and_then(Value::as_str).map(str::to_string)
}

/// Every link object (one with `open_tab`) in `v`, at any depth: its setting (`key_of`), `open_menu`, `open_tab`,
/// `open_group`.
fn links_in(v: &Value, key_of: &dyn Fn(&Value) -> Option<String>, out: &mut Vec<(String, Option<String>, String, String)>) {
    match v {
        Value::Object(o) => {
            if let (Some(k), Some(t), Some(g)) = (o.get("open_tab").and(key_of(v)), o.get("open_tab").and_then(Value::as_str), o.get("open_group").and_then(Value::as_str)) {
                out.push((k, o.get("open_menu").and_then(Value::as_str).map(str::to_string), t.to_string(), g.to_string()));
            }
            o.values().for_each(|x| links_in(x, key_of, out));
        }
        Value::Array(a) => a.iter().for_each(|x| links_in(x, key_of, out)),
        _ => {}
    }
}

/// Every link in `v` lands where the window's own jump to its setting lands (`go_to`) for set 0 while the window
/// shows menu `m`: the menu it then shows, the page (a tab's, or the page a tab without an entry goes to: `routes`)
/// and the group. The window is put back on `m` after each. Answers how many links it checked.
fn links_as_the_windows_jumps(app: &mut App, v: &Value, m: &str) -> usize {
    let mut links = Vec::new();
    links_in(v, &link_key, &mut links);
    for (key, menu, tab, group) in &links {
        let s = app.schema.settings.iter().find(|s| s.key == *key).cloned().expect("a setting of the definition");
        app.target = 0;
        app.set_menu(m);
        app.go_to(&s);
        assert_eq!((app.menu_shown(), &app.view, app.group.as_deref()), (menu.clone(), &app.shown_view(View::Tab(tab.clone())), Some(group.as_str())), "the link to {key} from {m}");
    }
    app.set_menu(m);
    links.len()
}

/// The page in each of the camera's menus matches the desktop window for the same set and menu:
/// menu: the state names the menus in the definition's order with their hovers, the one shown (without one named,
/// the one the set edited opens on) and the selector's words; the Menu column's entries, counts and edits are the
/// window's side bar's (`side_bar` calls `edit_entries` with the window's set, menu, search and Only edited) and it
/// draws each tab as "Shooting  (n)"; the Editing row is the window's (`editing_sets`); each entry's groups and rows
/// are those the window's menu view lists (`tab_groups`, laid out by `group_lines`), each row titled as the camera
/// draws it there with the full name for its details; Main shows the window's tile set and offers buttons where the
/// window does (`main_tile_set`); every link lands where the window's own jump lands (`go_to`). A setting placed
/// otherwise in one menu (`row_places`) is under its row there; a row of a setting the camera keeps a copy of per mode
/// shows, and changes, the record for the menu.
#[test]
fn the_page_lists_each_camera_menu_as_the_window() {
    use crate::test_support::{done, sample_app, stub_menus_and_a_place};
    let (mut app, dir, user) = sample_app("web_menus", Some(stub_menus_and_a_place));
    let names: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
    assert_eq!(names.len(), 3, "the stub's three menus");
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    assert_eq!(s["menu"].as_str(), app.menu_shown().as_deref(), "the menu the window opens the live settings on");
    assert_eq!(s["menus"], json!(names.iter().map(|n| json!({ "name": n, "title": app.menu_hover(n) })).collect::<Vec<_>>()));
    assert!(names.iter().any(|n| app.menu_hover(n).contains("This file was saved in")), "the file's own menu says so");
    assert_eq!((s["menus_label"].as_str(), s["menus_hover"].as_str()), (Some(app.schema.camera.text.menus_label()), Some(app.schema.camera.text.menus_hover())));
    assert!(s["opened"].is_string());
    assert_eq!(s["column_sets"], json!(app.shown_sections()), "Compare's columns may show every menu's sets");
    let ctx = egui::Context::default();
    let mut frame = eframe::Frame::_new_kittest();
    let mut rows_seen = 0;
    let mut links = 0;
    for m in &names {
        // the window on the live settings in this menu, on its first tab
        (app.target, app.mode) = (0, Mode::Edit);
        app.set_menu(m);
        let s = ask(&mut app, "state", json!({ "target": 0, "menu": m }));
        assert_eq!(s["menu"], m.as_str());
        app.view = View::Tab(s["tabs"][0].as_str().unwrap().to_string());
        app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
        let drawn = crate::test_support::texts(&ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, &mut frame)).shapes);
        assert_eq!(app.menu_shown().as_deref(), Some(m.as_str()));
        // the Menu column: the window's side bar's entries, their counts and edits, and its words for each tab
        let side = app.edit_entries(app.target, app.menu_shown().as_deref(), &app.search, app.only_changed);
        let want: Vec<Value> = side.iter().filter_map(|e| match &e.key { BarKey::Tab(t) => Some(json!([t, e.count, e.badge, e.hover])), _ => None }).collect();
        let got: Vec<Value> = s["tab_info"].as_array().unwrap().iter().map(|t| json!([t["name"], t["count"], t["edited"], t["title"]])).collect();
        assert_eq!(got, want, "{m}");
        assert_eq!(s["tabs"], json!(want.iter().map(|w| w[0].clone()).collect::<Vec<_>>()));
        for t in s["tab_info"].as_array().unwrap() {
            assert!(drawn.contains(&format!("{}  ({})", t["name"].as_str().unwrap(), t["count"])), "{m}: the window draws {} so: {drawn:?}", t["name"]);
        }
        // the Editing row: the window's
        let sets: Vec<usize> = s["targets"].as_array().unwrap().iter().map(|t| t[0].as_u64().unwrap() as usize).collect();
        assert_eq!(sets, app.editing_sets(), "{m}");
        assert!(s["targets"].as_array().unwrap().iter().all(|t| t[2] == true));
        // each entry's groups and rows, as the window's menu view lists them in this menu
        for t in s["tabs"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()) {
            let j = ask(&mut app, "tab", json!({ "target": 0, "menu": m, "tab": t }));
            let window = app.tab_groups(&t);
            let groups = j["groups"].as_array().unwrap();
            assert_eq!(groups.iter().map(|g| g["name"].as_str().unwrap()).collect::<Vec<_>>(), window.iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), "{m} > {t}");
            for (g, (name, family, rows)) in groups.iter().zip(&window) {
                if *family {
                    assert_eq!(g["family"], true, "{name}");
                    continue;
                }
                let lines = app.view_lines(&t, name, rows);
                // the rows the window walks: the laid-out order, and a screen's pane and also-kept rows with it
                // (no lines of their own, `web_row_order`), which the page lists under the screen's split view
                let order: Vec<&Setting> = App::web_row_order(rows, &lines).into_iter().map(|i| &rows[i][0]).collect();
                let page: Vec<&Value> = g["rows"].as_array().unwrap().iter().collect();
                assert_eq!(page.iter().map(|r| r["key"].as_str().unwrap()).collect::<Vec<_>>(), order.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), "{m} > {t} > {name}");
                for (r, s) in page.iter().zip(&order) {
                    assert_eq!(r["name"], s.name.as_str(), "titled as the camera draws it in {m}");
                    let full = app.full_name(s);
                    assert_eq!(r.get("full_name").and_then(Value::as_str), (full != s.name).then_some(full.as_str()), "{}", s.key);
                }
                rows_seen += page.len();
            }
            links += links_as_the_windows_jumps(&mut app, &j, m);
        }
        // Main: the window's tile set in this menu, and its own buttons where the window offers them
        let (at, buttons) = app.main_tile_set();
        let set = app.main_set;
        let main = ask(&mut app, "main", json!({ "target": 0, "menu": m, "set": set }));
        assert_eq!((main["set"].as_u64(), !main["sets"].as_array().unwrap().is_empty()), (Some(at as u64), buttons), "{m}");
        links += links_as_the_windows_jumps(&mut app, &main, m);
        // the other answers' links: My Menu's items
        let mm = ask(&mut app, "mymenu_page", json!({ "target": 0, "menu": m }));
        links += links_as_the_windows_jumps(&mut app, &mm, m);
    }
    assert!(rows_seen > 500 && links > 50, "{rows_seen} rows, {links} links");
    // a menu not in the definition: the state answers in the one the set opens on (it is how the page learns them)
    assert_eq!(ask(&mut app, "state", json!({ "target": 0, "menu": "No such menu" }))["menu"].as_str(), app.opening_menu(0).as_deref());
    // the record map's links (Expert mode) land where the window's jump does from each menu
    app.prefs.expert = true;
    for m in &names {
        let rec = ask(&mut app, "records", json!({ "target": 0, "menu": m, "q": "0x02" }));
        assert!(links_as_the_windows_jumps(&mut app, &rec, m) > 10);
    }
    app.prefs.expert = false;
    // placed otherwise in one menu (`row_places`): Audio Recording under its row "Audio Settings" in S&Q's, alone there
    let audio = app.schema.settings.iter().find(|s| s.key == "global:0x02e9").cloned().unwrap();
    let sq = names.iter().find(|n| audio.row_places.contains_key(n.as_str())).unwrap().clone();
    let tab = app.layout_tab(&app.listed_record(&audio, 0, &sq)).to_string();
    let j = ask(&mut app, "tab", json!({ "target": 0, "menu": sq, "tab": tab }));
    let g = j["groups"].as_array().unwrap().iter().find(|g| g["rows"].as_array().unwrap().iter().any(|r| r["key"] == audio.key.as_str())).unwrap();
    let layout = g["layout"].as_array().unwrap();
    let at = layout.iter().position(|l| l["key"] == audio.key.as_str()).unwrap();
    assert_eq!((&layout[at]["depth"], &layout[at - 1]["head"]), (&json!(1), &json!("Audio Settings")), "under its row in {sq}");
    assert_eq!(g["rows"].as_array().unwrap().iter().find(|r| r["key"] == audio.key.as_str()).unwrap()["name"], "Audio Recording");
    // a setting the camera keeps a copy of per shooting mode: in a menu of another mode than the file's, its row
    // shows the copy's record (`row_record`), and a change there changes that record
    let file_menu = app.opening_menu(0).unwrap();
    let (other, main, copy) = names.iter().filter(|n| **n != file_menu).find_map(|n| {
        app.schema.settings.iter().filter(|s| s.copy_of.is_none() && s.area == "global" && !s.expert && app.menus_of(s).contains(n))
            .find_map(|s| app.copy_for_menu(s, n).filter(|c| app.locked_why(c, 0).is_none() && c.scalar && c.range.is_none() && c.offered(false).len() >= 2)
                .map(|c| (n.clone(), s.clone(), c.clone())))
    }).expect("a setting with a copy for another menu than the file's");
    let shown = app.listed_record(&main, 0, &other);
    assert_eq!(shown.key, copy.key, "the row in {other} shows the copy for it");
    let tab = app.layout_tab(&shown).to_string();
    let j = ask(&mut app, "tab", json!({ "target": 0, "menu": other, "tab": tab }));
    let row = j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).find(|r| r["key"] == copy.key.as_str()).expect("the copy's row");
    assert_eq!((row["name"].as_str(), row["full_name"].as_str()), (Some(shown.name.as_str()), (app.full_name(&shown) != shown.name).then(|| app.full_name(&shown)).as_deref()));
    let cur = row["value"].as_i64().unwrap();
    let want = row["options"].as_array().unwrap().iter().map(|o| o[0].as_i64().unwrap()).find(|v| *v != cur).unwrap();
    let r = ask(&mut app, "set", json!({ "target": 0, "menu": other, "key": copy.key, "value": want }));
    assert_eq!((r["row"]["key"].as_str(), r["row"]["value"].as_i64(), r["row"]["name"].as_str()), (Some(copy.key.as_str()), Some(want), Some(shown.name.as_str())),
        "the copy changed, its row as {other} shows it");
    assert_eq!(app.doc.as_ref().unwrap().value(0, copy.slot()), Some(want));
    let _ = main;
    done(&dir, &user);
}

/// A hit of the page's search where the definition lists the camera's menus names the menu it opens in: each row
/// once, under its menu's name, in the menu `search_hits_in` gives it, with the way there (`open`: `where_in`'s
/// words and `jump_place`'s entry and group). This compares nothing with the window's search view: that the page's
/// hits are the window's is another test's (one search path for both).
#[test]
fn a_search_hit_on_the_page_names_the_camera_menu_it_opens_in() {
    use crate::test_support::{done, sample_app, stub_menus};
    let (mut app, dir, user) = sample_app("web_menus_search", Some(stub_menus));
    let now = app.opening_menu(0).unwrap();
    for q in ["iso", "audio", "white balance"] {
        let j = ask(&mut app, "tab", json!({ "target": 0, "q": q }));
        let hits = app.search_hits_in(0, Some(&now), q, None);
        let rows: Vec<(String, Value)> = j["groups"].as_array().unwrap().iter()
            .flat_map(|g| g["rows"].as_array().unwrap().iter().map(|r| (g["menu"].as_str().unwrap().to_string(), r.clone())).collect::<Vec<_>>()).collect();
        assert!(!rows.is_empty(), "{q}");
        for g in j["groups"].as_array().unwrap() {
            // the window's words for the place, ">" between them (page file, B9)
            assert!(g["name"].as_str().unwrap().starts_with(&format!("{} > ", g["menu"].as_str().unwrap())), "{}", g["name"]);
        }
        for (m, r) in &rows {
            let open = &r["open"];
            let (s, hm) = hits.iter().find(|(s, _)| open["key"] == s.key.as_str()).expect("each row a hit");
            assert_eq!((hm.as_deref(), open["open_menu"].as_str()), (Some(m.as_str()), Some(m.as_str())), "{q}: {}", s.key);
            assert_eq!(open["where"], app.where_in(s, 0, Some(&now)).as_str());
            let (_, tab, group) = app.jump_place(s, 0, Some(&now));
            assert_eq!((open["open_tab"].as_str(), open["open_group"].as_str()), (Some(tab.as_str()), Some(group.as_str())));
        }
        // one row per hit, as the window's search page lists them (page file, B9)
        assert_eq!(rows.len(), hits.len(), "{q}: one row per hit");
    }
    done(&dir, &user);
}

/// The page's search honors the scope the window keeps ("Search (c)"): the entry the page shows, sent with the
/// search, restricts the hits to it alone while the preference says "This tab" - the window's own filter
/// (`search_hits_in` with the entry), in its order - and the answer says the scope it drew ("all_tabs",
/// "scope_tab"). The switch is the page's to set (`WEB_DISPLAY_PREFS`), and the page notices it changed
/// (`web_rev`). A search that names no entry falls back to every tab, as a window with no tab context.
#[test]
fn the_pages_search_honors_the_tab_scope() {
    use crate::test_support::{done, sample_app, strip_menus};
    let (mut app, dir, user) = sample_app("web_search_scope", Some(strip_menus));
    let rows = |j: &Value| j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().clone()).collect::<Vec<_>>();
    let keys = |j: &Value| rows(j).iter().map(|r| r["open"]["key"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let all = ask(&mut app, "tab", json!({ "target": 0, "tab": "Exposure/Color", "q": "white balance" }));
    assert_eq!(all["all_tabs"], json!(true), "the default scope, said to the page");
    assert!(all["scope_tab"].is_null(), "every tab: no scope, though the page named its entry");
    let want_all: Vec<String> = app.search_hits_in(0, None, "white balance", None).into_iter().map(|(s, _)| s.key).collect();
    assert_eq!(keys(&all), want_all, "the window's hits, in their order");
    // the page's switch changes the scope, and the page would notice
    let rev = ask(&mut app, "state", json!({}))["rev"].clone();
    assert_eq!(ask(&mut app, "prefs", json!({ "name": "search_all_tabs", "value": false }))["ok"], true);
    assert!(!app.prefs.search_all_tabs);
    assert_eq!(ask(&mut app, "state", json!({}))["prefs"]["search_all_tabs"], false);
    assert_ne!(ask(&mut app, "state", json!({}))["rev"], rev, "the page would not notice the switch");
    // "This tab": the entry's hits alone
    let scoped = ask(&mut app, "tab", json!({ "target": 0, "tab": "Exposure/Color", "q": "white balance" }));
    assert_eq!(scoped["all_tabs"], json!(false));
    assert_eq!(scoped["scope_tab"], json!("Exposure/Color"));
    let want: Vec<String> = app.search_hits_in(0, None, "white balance", Some("Exposure/Color")).into_iter().map(|(s, _)| s.key).collect();
    assert_eq!(keys(&scoped), want, "the window's scoped hits, in their order");
    assert!(!want.is_empty() && want.len() < want_all.len(), "the case: the scope leaves hits out");
    for g in scoped["groups"].as_array().unwrap() {
        assert!(g["name"].as_str().unwrap().starts_with("Exposure/Color > "), "{}", g["name"]);
    }
    // a search that names no entry falls back to every tab
    let none = ask(&mut app, "tab", json!({ "target": 0, "q": "white balance" }));
    assert!(none["scope_tab"].is_null());
    assert_eq!(keys(&none), want_all);
    ask(&mut app, "prefs", json!({ "name": "search_all_tabs", "value": true }));
    assert!(app.prefs.search_all_tabs);
    done(&dir, &user);
}

/// A search in Edit on live settings (`target == 0`) that matches `area == "set"` settings explains why they are
/// omitted via `memory_note`; searching a memory (`target == 1`) returns those settings and omits `memory_note`.
#[test]
fn search_live_shows_memory_only_note_and_memory_target_searches_memory_settings() {
    use crate::test_support::{done, sample_app, strip_menus, stub_menus};
    for (name, setup) in [("menus", stub_menus as fn(&mut Value)), ("flat", strip_menus as fn(&mut Value))] {
        let (mut app, dir, user) = sample_app(&format!("web_mem_search_{name}"), Some(setup));
        let mem_only = app.schema.settings.iter().find(|s| s.area == "set" && !App::expert_only(s)).unwrap().clone();
        assert!(app.edit_memory_note(&mem_only.name, 0).is_some_and(|w| w.contains("kept only in the memories")));
        assert!(app.edit_memory_note(&mem_only.name, 1).is_none());
        let live = ask(&mut app, "tab", json!({ "target": 0, "q": mem_only.name }));
        assert!(live["memory_note"].as_str().is_some_and(|w| w.contains("kept only in the memories")), "{name}: {live}");
        let in_mem = ask(&mut app, "tab", json!({ "target": 1, "q": mem_only.name }));
        assert!(in_mem["memory_note"].is_null(), "{name}: {in_mem}");
        assert!(in_mem["groups"].as_array().unwrap().iter()
            .flat_map(|g| g["rows"].as_array().unwrap().iter())
            .any(|r| r["key"] == mem_only.key.as_str() || r["name"] == mem_only.name.as_str()), "{name}: {in_mem}");
        done(&dir, &user);
    }
}

/// Compare on the page in each of the camera's menus is what the window draws, the two built by the same functions:
/// the Menu column is the window's Compare bar in that menu (`compare_bar`: All settings, Main, My Menu, the tabs,
/// each with how many rows it lists and how many differ, drawn as "Label  (rows)"), the rows the window's
/// (`compare_rows`: that menu's in the camera's layout, each holding the record for the menu), the selector's counts
/// the window's (`menu_differences`), and every row's link lands where the window's jump does from that menu.
#[test]
fn the_pages_compare_in_each_camera_menu() {
    use crate::test_support::{done, sample_app, stub_menus};
    let (mut app, dir, user) = sample_app("web_menus_compare", Some(stub_menus));
    let names: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
    let (b, _, _) = changed_sample(&app);
    ask_upload(&mut app, "open_b", &b, "wsa_menus_B.DAT");
    let cols = json!([["a", 0], ["b", 0]]);
    // the window in Compare with the same columns, in each menu in turn
    (app.mode, app.cols, app.cmp_mem.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
    app.prefs.tabs_rail_mode = Some(RailMode::PinnedOpen);
    let ctx = egui::Context::default();
    let mut frame = eframe::Frame::_new_kittest();
    for m in &names {
        app.set_menu(m);
        let drawn = crate::test_support::texts(&ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, &mut frame)).shapes);
        let wcols = app.cols.clone();
        let j = ask(&mut app, "compare", json!({ "cols": cols, "menu": m, "diff_filter": "all" }));
        let bar = app.compare_bar(app.compare_menu().as_deref(), &app.search, &|x| app.row_differs(&wcols, x));
        let want: Vec<Value> = bar.iter().map(|e| json!([App::web_entry_key(&e.key), e.label, e.count, e.badge])).collect();
        let got: Vec<Value> = j["entries"].as_array().unwrap().iter().map(|e| json!([e["key"], e["name"], e["count"], e["differ"]])).collect();
        assert_eq!(got, want, "{m}");
        for e in &bar {
            assert!(drawn.contains(&format!("{}  ({})", e.label, e.count.unwrap())), "{m}: the window draws {} so: {drawn:?}", e.label);
        }
        let keys: Vec<&str> = j["rows"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect();
        let window = app.matrix_rows();
        assert_eq!(keys, window.iter().map(|r| r.2[0].key.as_str()).collect::<Vec<_>>(), "{m}: the window's rows");
        let counts = app.menu_differences(&app.search, &|x| app.row_differs(&wcols, x));
        assert_eq!(j["menus"], json!(names.iter().zip(&counts).map(|(n, c)| json!({ "name": n, "differ": c })).collect::<Vec<_>>()));
        // (the columns' first of file A is the live settings: a row opens there)
        for r in j["rows"].as_array().unwrap().iter().take(300) {
            let s = app.schema.settings.iter().find(|s| r["key"] == s.key.as_str()).unwrap();
            let (menu, tab, group) = app.jump_place(s, 0, Some(m));
            assert_eq!((r["open_menu"].as_str(), r["open_tab"].as_str(), r["open_group"].as_str()), (menu.as_deref(), Some(tab.as_str()), Some(group.as_str())), "{}", s.key);
        }
        // an entry of the Menu column: its rows only
        let tab = got.iter().find_map(|e| e[0].as_str().filter(|k| k.starts_with("tab:")).map(str::to_string)).unwrap();
        let t = ask(&mut app, "compare", json!({ "cols": cols, "menu": m, "entry": tab, "diff_filter": "all" }));
        let entry = App::web_entry(&json!({ "entry": tab }));
        assert_eq!(t["rows"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect::<Vec<_>>(),
            app.compare_rows(Some(m), &entry, "").iter().map(|r| r.2[0].key.as_str()).collect::<Vec<_>>());
    }
    // a row of a setting the camera keeps a copy of per mode holds the copy for each menu (two files saved in
    // different modes compared like for like)
    let (m, main, copy) = names.iter().find_map(|n| app.schema.settings.iter().filter(|s| s.copy_of.is_none() && s.area == "global" && !s.expert && app.menus_of(s).contains(n))
        .find_map(|s| app.copy_for_menu(s, n).map(|c| (n.clone(), s.clone(), c.clone())))).expect("a setting with a copy for a menu");
    let j = ask(&mut app, "compare", json!({ "cols": cols, "menu": m, "diff_filter": "all" }));
    let keys: Vec<&str> = j["rows"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect();
    assert!(keys.contains(&copy.key.as_str()) && !keys.contains(&main.key.as_str()), "{m}: {} shows {}", main.key, copy.key);
    done(&dir, &user);
}

/// Without the camera's menus in the definition (or with them and the flat list) the page's answers carry none of
/// the selector's keys and no menu in a link or a row, a request with no menu named lists what one naming none
/// does, and one naming a menu the definition does not have is refused in plain words. The state names the opening
/// of the file in any case (`opened`, new at each opening and in each run of the editor), so the page lets go of a
/// menu picked for another file also while no menu is shown. (That the page's answers without menus are the ones
/// main gave is a one-time check of the dump, not this test.)
#[test]
fn without_camera_menus_the_page_names_no_menu_and_refuses_one_named() {
    use crate::test_support::{done, sample_app, strip_menus, stub_menus};
    let (mut app, dir0, user0) = sample_app("web_menus_none", Some(strip_menus));
    assert!(app.menus().is_empty());
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    for k in ["menus", "menu", "menus_label", "menus_hover", "column_sets"] {
        assert!(s.get(k).is_none(), "{k}");
    }
    let opened = s["opened"].clone();
    assert!(opened.is_string(), "the file's opening, without menus too: {opened}");
    let text = |v: &Value| v.to_string();
    let tab = app.schema.tabs[0].clone();
    for (name, body) in [("tab", json!({ "target": 0, "tab": tab })), ("tab", json!({ "target": 0, "q": "iso" })), ("main", json!({ "target": 0, "set": 1 })),
        ("mymenu_page", json!({ "target": 0 }))] {
        let plain = ask(&mut app, name, body.clone());
        let mut none = body.clone();
        none["menu"] = Value::Null;
        assert_eq!(text(&ask(&mut app, name, none)), text(&plain), "{name}: no menu named, as none sent");
        for k in ["\"open_menu\"", "\"full_name\"", "\"open_key\""] {
            assert!(!text(&plain).contains(k), "{name}: {k}");
        }
        let mut named = body.clone();
        named["menu"] = json!("Movie");
        let refused = answer(&mut app, name, named);
        assert_eq!(refused.status, 400, "{name}: a menu the definition does not have");
        assert!(String::from_utf8_lossy(&refused.body).contains("no camera menu named \\\"Movie\\\""), "{name}: {}", String::from_utf8_lossy(&refused.body));
    }
    // the state is how the page learns the menus: it never refuses one, it answers without it
    assert_eq!(ask(&mut app, "state", json!({ "target": 0, "menu": "Movie" }))["opened"], opened);
    // another file opened: another opening
    let (b, _, _) = changed_sample(&app);
    ask_upload(&mut app, "open", &b, "wsa_opened_again.DAT");
    assert_ne!(ask(&mut app, "state", json!({}))["opened"], opened);
    done(&dir0, &user0);
    // the definition's menus with the flat list: none shown, a menu the definition has is no refusal
    let (mut app, dir, user) = sample_app("web_menus_flat", Some(stub_menus));
    app.prefs.flat_list = true;
    let s = ask(&mut app, "state", json!({ "target": 0, "menu": "Movie" }));
    assert!(s.get("menus").is_none() && s.get("menu").is_none() && s["opened"].is_string());
    let first = app.schema.tabs[0].clone();
    assert_eq!(answer(&mut app, "tab", json!({ "target": 0, "tab": first, "menu": "Movie" })).status, 200);
    done(&dir, &user);
}

/// The set of the open file the stub's menus open on (the first memory set of `menu`'s first mode), and that menu.
fn a_set_of(app: &App, mode: &str) -> (usize, String) {
    let set = (1..app.n_sections()).find(|&s| app.schema.camera.memory_mode(s) == Some(mode)).expect("a memory set of the mode");
    (set, app.opening_menu(set).expect("its menu"))
}

/// Picking a camera menu that does not hold the memory set edited keeps that set on the Editing row, as the window's
/// row keeps it (`editing_sets`, in the same state), so the page's `keepViewValid` keeps editing it.
#[test]
fn picking_another_camera_menu_keeps_the_set_edited_as_the_window() {
    use crate::test_support::{done, sample_app, stub_menus};
    let (mut app, dir, user) = sample_app("web_menus_sets", Some(stub_menus));
    let (set, movie) = a_set_of(&app, "Movie");
    let other = app.menus().iter().map(|m| m.name.clone()).find(|n| *n != movie && !app.menu_sets(Some(n.as_str())).contains(&set)).unwrap();
    // the window editing that set, the other menu shown
    app.target = set;
    app.set_menu(&other);
    assert_eq!(app.menu_shown().as_deref(), Some(other.as_str()));
    let window = app.editing_sets();
    assert!(window.contains(&set), "the window keeps the set edited: {window:?}");
    let s = ask(&mut app, "state", json!({ "target": set, "menu": other }));
    let page: Vec<usize> = s["targets"].as_array().unwrap().iter().map(|t| t[0].as_u64().unwrap() as usize).collect();
    assert_eq!((page, s["target"].as_u64()), (window, Some(set as u64)), "the page's Editing row in {other}, as the window's");
    done(&dir, &user);
}

/// A change made in a camera menu says what it left, and the status names the setting, as in the flat list: the
/// definition's own setting is what the warnings are worked out for (`twins_left`), not the row as the menu laid it
/// out (the review's case: Drive Mode set to Continuous Shooting, the camera keeping it in two places). And every
/// row a menu shows says what the same records say as the definition's own (its value, list, locks, notes and
/// put-backs): only its title, place and the menu's sub-choices and links are the menu's.
#[test]
fn a_change_in_a_camera_menu_says_what_it_left_as_the_flat_list() {
    use crate::test_support::{done, sample_app, stub_menus};
    let (mut app, dir, user) = sample_app("web_menus_twins", Some(stub_menus));
    let drive = app.schema.settings.iter().find(|s| s.key == "global:0x02b5").cloned().unwrap();
    let cur = app.doc.as_ref().unwrap().value(0, drive.slot());
    let v = app.offered_values(&drive, 0).into_iter().map(|(v, _)| v).find(|v| Some(*v) != cur && app.twins_left(&drive, *v, 0).is_some())
        .expect("a value one of its records has no name for");
    app.prefs.flat_list = true;
    let flat = ask(&mut app, "set", json!({ "target": 0, "key": drive.key, "value": v }));
    let (words, status) = (flat["message"].clone(), app.status.clone());
    assert!(words.as_str().is_some_and(|w| w.contains("places in this file")), "{words}");
    ask(&mut app, "undo", json!({}));
    app.prefs.flat_list = false;
    let m = app.menus_of(&drive)[0].clone();
    let laid = ask(&mut app, "set", json!({ "target": 0, "menu": m, "key": drive.key, "value": v }));
    assert_eq!((&laid["message"], &app.status), (&words, &status), "in {m} as in the flat list");
    ask(&mut app, "undo", json!({}));
    // every row of every menu: what the records say is the definition's (a copy's note words the row by its title, as
    // the window's detail panel does, so it is left out here)
    let same = ["value", "label", "original", "changed", "kind", "options", "editable", "locked", "put_back", "unnamed", "warn", "inactive", "proof", "help", "stored"];
    let mut rows = 0;
    let mut retitled = None;
    for m in app.menus().iter().map(|m| m.name.clone()).collect::<Vec<_>>() {
        let s = ask(&mut app, "state", json!({ "target": 0, "menu": m }));
        for t in s["tabs"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()) {
            let j = ask(&mut app, "tab", json!({ "target": 0, "menu": m, "tab": t }));
            for r in j["groups"].as_array().unwrap().iter().filter(|g| g["family"] != true).flat_map(|g| g["rows"].as_array().unwrap().clone()) {
                let own = app.web_linked(0, r["key"].as_str().unwrap()).expect("the definition's records");
                let want = app.web_row_in(0, Some(&m), &own);
                for f in same {
                    assert_eq!(r.get(f), want.get(f), "{m} > {t}: {} {f}", r["key"]);
                }
                // a row the menu titles otherwise than the setting's own name, that a change can be made on
                if retitled.is_none() && r["full_name"].is_string() && r["editable"] == true && r["kind"] == "choice" && r["options"].as_array().is_some_and(|o| o.len() >= 2) {
                    retitled = Some((m.clone(), r.clone()));
                }
                rows += 1;
            }
        }
    }
    assert!(rows > 500, "{rows} rows");
    // a change on such a row: the status names the setting by its own name, as the window's, not by the row's title
    let (m, r) = retitled.expect("a row titled as the camera draws it, otherwise than its setting's name");
    let v = r["options"].as_array().unwrap().iter().map(|o| o[0].as_i64().unwrap()).find(|v| Some(*v) != r["value"].as_i64()).unwrap();
    ask(&mut app, "set", json!({ "target": 0, "menu": m, "key": r["key"], "value": v }));
    let full = r["full_name"].as_str().unwrap();
    assert!(app.status.starts_with(&format!("{full} set to ")), "{m}: {} ({} is the row's title)", app.status, r["name"]);
    done(&dir, &user);
}

/// The stub's menus, the last of them naming no tiles of its own: a definition that mixes menus with and without.
fn stub_menus_some_tiles(v: &mut Value) {
    crate::test_support::stub_menus(v);
    v["camera"]["menus"][2].as_object_mut().unwrap().remove("main_tiles");
}

/// Main in a definition that mixes camera menus with tiles of their own and one without: in a menu that names its
/// tiles, those and no buttons; in one that names none, the Main page's own buttons and the tile set last picked
/// with them, as the window shows it there (`main_tile_set`, in the same state).
#[test]
fn main_in_menus_with_and_without_tiles_of_their_own_as_the_window() {
    use crate::test_support::{done, sample_app};
    let (mut app, dir, user) = sample_app("web_menus_tiles", Some(stub_menus_some_tiles));
    app.main_set = 1;
    for m in app.menus().iter().map(|m| m.name.clone()).collect::<Vec<_>>() {
        app.set_menu(&m);
        let (at, buttons) = app.main_tile_set();
        let set = app.main_set;
        let j = ask(&mut app, "main", json!({ "target": 0, "menu": m, "set": set }));
        assert_eq!((j["set"].as_u64(), !j["sets"].as_array().unwrap().is_empty()), (Some(at as u64), buttons), "{m}");
    }
    assert!(app.menus().iter().any(|m| app.menu_tile_set(&m.name).is_none()) && app.menus().iter().any(|m| app.menu_tile_set(&m.name).is_some()));
    done(&dir, &user);
}

/// Each entry of Compare's Menu column counts the rows the page lists under it, each once: without menus and in
/// each of the camera's menus, the count beside an entry is the number of rows its page shows, none listed twice.
#[test]
fn compares_entry_counts_are_the_rows_it_lists_once_each() {
    use crate::test_support::{done, sample_app, stub_menus};
    let check = |app: &mut App, menu: Option<&str>| {
        let mut body = json!({ "cols": [["a", 0], ["a", 1]], "diff_filter": "all" });
        if let Some(m) = menu { body["menu"] = json!(m); }
        let all = ask(app, "compare", body.clone());
        for e in all["entries"].as_array().unwrap() {
            body["entry"] = e["key"].clone();
            let j = ask(app, "compare", body.clone());
            let keys: Vec<&str> = j["rows"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect();
            let unique: std::collections::HashSet<&&str> = keys.iter().collect();
            assert_eq!((e["count"].as_u64(), unique.len()), (Some(keys.len() as u64), keys.len()), "{menu:?} > {}: counted as listed, each once", e["key"]);
        }
    };
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    check(&mut app, None);
    let (mut app, dir, user) = sample_app("web_menus_counts", Some(stub_menus));
    for m in app.menus().iter().map(|m| m.name.clone()).collect::<Vec<_>>() {
        check(&mut app, Some(&m));
    }
    done(&dir, &user);
}

/// Recall or Register of "only the rows shown" from the page's Compare copies the rows the page showed: those of the
/// camera menu the request names, never a menu the editor works out for itself (the review's scenario: editing a
/// Movie memory, no menu picked, Compare on a tab, Recall the first dial memory, only the rows shown: Movie's rows
/// the memories keep are recalled, and a setting that only another menu's rows hold is left as it was). A request
/// that names its rows by a filter (recall and register of the rows shown, a merge, a copy, the comparison's
/// export) without a menu, where the definition lists them, is refused and changes nothing; so is any request that
/// names a menu the definition does not have.
#[test]
fn a_copy_of_the_rows_shown_takes_the_rows_of_the_menu_the_page_names() {
    use crate::test_support::{done, sample_app, stub_menus};
    let (mut app, dir, user) = sample_app("web_menus_recall", Some(stub_menus));
    let (set, movie) = a_set_of(&app, "Movie");
    let live = app.opening_menu(0).unwrap();
    assert_ne!(movie, live, "the live settings open on another menu than the set edited");
    let dial = app.dial_sets()[0];
    // a tab both menus list, whose rows the memories keep differ between the menus
    let tabs = |app: &App, m: &str| app.bar_keys(true, 0, Some(m), "", false).into_iter().filter_map(|k| match k { BarKey::Tab(t) => Some(t), _ => None }).collect::<Vec<_>>();
    let slots = |app: &App, m: &str, t: &str| app.compare_rows(Some(m), &BarKey::Tab(t.to_string()), "").iter().filter(|r| r.2[0].in_sets)
        .flat_map(|r| r.2.iter().map(|s| s.slot())).collect::<std::collections::HashSet<Slot>>();
    // a tab both menus list, with rows only the live settings' menu shows
    let tab = tabs(&app, &movie).into_iter().filter(|t| tabs(&app, &live).contains(t))
        .find(|t| slots(&app, &live, t).iter().any(|s| !slots(&app, &movie, t).contains(s))).expect("a tab whose rows differ between the menus");
    let mine = slots(&app, &movie, &tab);
    // file A with the first dial memory holding other values than the live settings, in one record of the rows
    // shown in the Movie menu and one only the other menu's rows hold
    // a plain record (no copies, kept by no copy rule, alone in its place), the first in the records' order, so the
    // recall copies it as it is and the test picks the same one in every run
    let changeable = |slot: &Slot| app.schema.settings.iter().filter(|x| x.slot() == *slot).count() == 1 && app.schema.settings.iter()
        .find(|x| x.slot() == *slot && x.scalar && x.text.is_none() && x.range.is_none() && x.values.len() >= 2 && x.copies.is_empty() && x.copy_of.is_none()
            && x.area == "global" && x.in_sets && !x.expert && !app.locked(x, 0) && app.shape_ok_in(x, 0)).is_some();
    let sorted = |set: std::collections::HashSet<Slot>| { let mut v: Vec<Slot> = set.into_iter().collect(); v.sort(); v };
    let of = |slot: Slot| app.schema.settings.iter().find(|x| x.slot() == slot).cloned().unwrap();
    let theirs = of(sorted(slots(&app, &live, &tab)).into_iter().filter(|s| !mine.contains(s)).find(changeable).expect("a record of the other menu's rows alone"));
    let ours = of(sorted(mine.clone()).into_iter().find(changeable).expect("a record of the Movie menu's rows"));
    let mut c = test_parse(crate::test_support::SAMPLE_BYTES).unwrap();
    crate::test_support::mark_memory_registered(&app, &mut c, dial);
    for x in [&theirs, &ours] {
        let v = c.sections[dial].get(x.id).and_then(|r| r.get(x.index)).unwrap();
        let other = x.values.iter().map(|(o, _)| *o).find(|o| *o != v).unwrap();
        c.sections[dial].get_mut(x.id).unwrap().put(x.index, other).unwrap();
    }
    ask_upload(&mut app, "open", &c.to_bytes(), "wsa_menus_recall_A.DAT");
    let differs = |app: &App, slot: Slot| { let d = app.doc.as_ref().unwrap(); d.value(dial, slot) != d.value(0, slot) };
    assert!(differs(&app, theirs.slot()) && differs(&app, ours.slot()));
    let other = [theirs.slot()];
    let body = json!({ "memory": dial, "shown": true, "q": "", "entry": format!("tab:{tab}"), "menu": movie, "target": set });
    // without the menu, where the definition lists them: refused, nothing changed
    let mut none = body.clone();
    none.as_object_mut().unwrap().remove("menu");
    let before = app.doc.as_ref().unwrap().changes().len();
    for (name, b) in [("recall", none.clone()), ("register", none.clone()),
        ("copy_rows", json!({ "from": ["a", dial], "to": ["a", 0], "keys": [], "entry": format!("tab:{tab}"), "target": set })),
        ("merge", json!({ "base": ["a", 0], "a": ["a", 0], "b": ["a", 0], "kind": "b_into_a", "entry": format!("tab:{tab}"), "target": set })),
        ("csv", json!({ "compare": true, "cols": [["a", 0], ["a", dial]], "entry": format!("tab:{tab}"), "target": 0 }))] {
        let r = answer(&mut app, name, b);
        assert_eq!(r.status, 400, "{name}: {}", String::from_utf8_lossy(&r.body));
        assert!(String::from_utf8_lossy(&r.body).contains("camera menu"), "{name}: says why: {}", String::from_utf8_lossy(&r.body));
    }
    assert_eq!(app.doc.as_ref().unwrap().changes().len(), before, "nothing changed");
    // with it: the menu's rows, and no other
    ask(&mut app, "recall", body);
    let d = app.doc.as_ref().unwrap();
    assert!(mine.iter().all(|s| d.value(0, *s) == d.value(dial, *s) || app.schema.settings.iter().any(|x| x.slot() == *s && (app.locked(x, 0) || !app.shape_ok_in(x, 0)))),
        "every record of the rows shown in {movie} recalled");
    assert!(!other.is_empty() && other.iter().all(|s| d.value(0, *s) != d.value(dial, *s)), "no record of {live}'s rows alone");
    // a menu the definition does not have
    let r = answer(&mut app, "recall", json!({ "memory": dial, "shown": true, "entry": "all", "menu": "No such menu", "target": set }));
    assert_eq!(r.status, 400);
    done(&dir, &user);
}

/// The page counts Color/Tone identically to Desktop's sidebar (`rows.iter().filter(|r| r[0].placed()).count()`):
/// the 4 resting camera rows + all placed drilled family rows (`drill_count`), with zero standalone family
/// table groups prepended in Exposure/Color (both normal and Expert mode), and `group_families` exposes 2 tables
/// in normal mode and 3 in Expert mode (+ factory defaults).
#[test]
fn the_page_counts_a_familys_group_as_the_window_does() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let tab = "Exposure/Color";
    let want = ["Exposure", "Exposure Comp.", "Metering", "Flash", "White Balance", "Color/Tone", "Zebra Display"];
    for expert in [false, true] {
        app.prefs.expert = expert;
        let groups = app.tab_groups_in(0, Some("Still"), tab, "", false);
        assert!(!groups.iter().any(|(_, fam, _)| *fam), "no standalone family table group in camera layout (Expert {expert})");
        let (_, _, rows) = groups.iter().find(|(n, _, _)| n == "Color/Tone").expect("Color/Tone");
        let j = ask(&mut app, "tab", json!({ "target": 0, "menu": "Still", "tab": tab }));
        let gs = j["groups"].as_array().unwrap();
        let names: Vec<&str> = gs.iter().map(|g| g["name"].as_str().unwrap()).collect();
        assert_eq!(names, want, "the camera's exact 7 groups alone (Expert {expert})");
        assert_eq!(gs.iter().filter(|g| g["family"] == true).count(), 0, "zero family tables in sidebar even in Expert mode");
        let g = gs.iter().find(|g| g["name"] == "Color/Tone").unwrap();
        assert_eq!(g["group_families"].as_array().unwrap().len(), 2, "Compare in table offers the 2 populated families (Expert {expert})");
        let drawn = g["rows"].as_array().unwrap();
        let want_drawn = if expert { 6 } else { 4 };
        assert_eq!(drawn.len(), want_drawn, "Color/Tone resting rows in Stills (Expert {expert}): 4 camera rows + 2 Expert-only copy_of rows");
        let subs: usize = drawn.iter()
            .map(|r| r["subs"]["rows"].as_array().map(|v| v.iter().filter(|x| x["family"].is_null()).count()).unwrap_or(0)).sum();
        let drill_count = g["drill_count"].as_u64().unwrap() as usize;
        assert!(drill_count > 100, "{drill_count} drilled family parameters in Color/Tone");
        let placed_count = rows.iter().filter(|r| r[0].placed()).count();
        assert_eq!(drawn.len() + subs + drill_count, placed_count, "page count matches Desktop sidebar count (Expert {expert})");
    }
}

/// Upgraded Memories panel API: mode banks, Stills vs Movie comparison with paired transfer,
/// summary cards, category tabs, cell editability flags, `memory_register_menu` opener in menu
/// layout, and Wi-Fi / LAN network health checks.
#[test]
fn upgraded_memories_opener_and_net_check_api() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    {
        let mut c = app.doc.as_ref().unwrap().original.clone();
        crate::test_support::mark_memory_registered(&app, &mut c, 4);
        let d = app.doc.as_mut().unwrap();
        d.original = c.clone();
        d.edited = c.clone();
        d.baseline = c;
    }

    // 1. memory_register_menu opens Memories directly from Shooting Mode layout
    let reg_lbl = app.schema.camera.text.memory_register_menu.clone().unwrap();
    assert!(app.is_memory_register_label(&reg_lbl));
    let shoot = ask(&mut app, "tab", json!({ "target": 0, "tab": "Shooting" }));
    let has_open_memories = shoot["groups"].as_array().unwrap().iter()
        .filter_map(|g| g["layout"].as_array())
        .flatten()
        .any(|l| l["open_memories"] == true);
    assert!(has_open_memories, "Shooting layout marks memory_register_menu as open_memories");

    // 2. Upgraded web_memories: mode bank + live_summary + selected + diff_count + compare mode backward compat
    let movie = ask(&mut app, "memories", json!({ "bank": "mode:Movie", "selected": 4, "only_diff": false }));
    assert_eq!(movie["mode"], "bank");
    assert_eq!(movie["bank"], "mode:Movie");
    assert_eq!(movie["selected"], 4);
    assert_eq!(movie["live_summary"]["section"], 0);
    assert!(movie["summary"][0]["diff_count"].is_u64());
    assert!(movie["banks"].as_array().unwrap().len() >= 2);
    assert!(!movie["summary"].as_array().unwrap().is_empty());
    assert!(!movie["tabs"].as_array().unwrap().is_empty());
    let first_tab = movie["tabs"][0]["name"].as_str().unwrap().to_string();
    let tab_only = ask(&mut app, "memories", json!({ "bank": "dial", "tab": first_tab, "only_diff": false }));
    assert!(tab_only["groups"].as_array().unwrap().iter().all(|g| g["tab"] == first_tab));
    assert_eq!(ask(&mut app, "recall", json!({ "memory": 4, "slot_any": true }))["ok"], true, "non-dial recall works with slot_any");

    // Web row emits categories for high-option flat choices (e.g. Custom Key / Fn Menu) and omits them for short enums/trees/scales
    let setup = ask(&mut app, "tab", json!({ "target": 0, "tab": "Setup" }));
    let op_grp = setup["groups"].as_array().unwrap().iter().find(|g| g["name"] == "Operation Customize").unwrap();
    let custom_btn = op_grp["rows"].as_array().unwrap().iter().find(|r| r["options"].as_array().is_some_and(|o| o.len() >= 25)).unwrap();
    assert!(custom_btn["categories"].as_array().is_some_and(|c| c.len() >= 4));
    let small_row = op_grp["rows"].as_array().unwrap().iter().find(|r| r["options"].as_array().is_some_and(|o| o.len() < 10)).unwrap();
    assert!(small_row["categories"].is_null());

    // Pair copy transfers Stills slot 1 -> Movie slot 1 while keeping non-pair 1->2 rejected (400)
    let copyable = app.web_memory_rows("").into_iter().map(|r| r.2[0].clone())
        .find(|s| s.scalar && s.range.is_none() && s.text.is_none() && s.offered(false).len() >= 2 && app.shape_ok_in(s, 1) && app.shape_ok_in(s, 4) && !app.locked(s, 4) && app.col_present(&[Col::a(1), Col::a(4)], Col::a(1), s) && app.col_present(&[Col::a(1), Col::a(4)], Col::a(4), s))
        .unwrap();
    let v1 = app.col_value(Col::a(1), &copyable).unwrap();
    let other = copyable.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != v1).unwrap();
    ask(&mut app, "set", json!({ "target": 1, "key": copyable.key, "value": other }));
    assert_eq!(answer(&mut app, "memory_copy", json!({ "key": copyable.key, "from": 1, "to": 2 })).status, 400);
    assert_eq!(ask(&mut app, "memory_copy", json!({ "key": copyable.key, "from": 1, "to": 4, "pair": true }))["ok"], true);
    assert_eq!(app.col_value(Col::a(4), &copyable), Some(other));

    // 3. camera_net_check validation & net_health serialization in web_camera
    app.prefs.link = "usb".into();
    assert_eq!(answer(&mut app, "camera_net_check", json!({})).status, 400);
    app.prefs.link = "network".into();
    app.prefs.camera_ip = "192.168.1.50".into();
    app.link_ui.net_health = Some(crate::camera::grade_net_health("192.168.1.50", 3, 2, Some(140.0), false));
    let cards = ask(&mut app, "camera_cards", json!({}));
    assert_eq!(cards["camera"]["net_health"]["grade"], "weak");
}

#[test]
fn granular_expert_web_prefs_and_guards() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let st = ask(&mut app, "state", json!({}));
    for k in ["expert_mode_copies", "expert_all_memories", "expert_hidden_settings", "expert_record_pages", "expert_tech_details", "expert_unlock_edits"] {
        assert_eq!(st["prefs"][k], json!(true), "{k}");
    }
    let page_sets = st["prefs"]["page_sets"].as_array().unwrap();
    assert!(page_sets.contains(&json!("expert_mode_copies")) && page_sets.contains(&json!("expert_tech_details")) && page_sets.contains(&json!("expert_unlock_edits")));
    assert!(page_sets.contains(&json!("fold_arrow_mode")));
    for name in ["expert_mode_copies", "expert_tech_details", "expert_unlock_edits"] {
        assert_eq!(answer(&mut app, "prefs", json!({ "name": name, "value": false })).status, 200, "{name} editable from authenticated web");
        assert_eq!(answer(&mut app, "prefs", json!({ "name": name, "value": true })).status, 200, "{name} restore");
    }
    assert_eq!(answer(&mut app, "prefs", json!({ "name": "fold_arrow_mode", "value": "bogus" })).status, 400);
    assert_eq!(answer(&mut app, "prefs", json!({ "name": "fold_arrow_mode", "value": "tree" })).status, 200);
    assert_eq!(app.prefs.fold_arrow_mode, "tree");
    assert_eq!(answer(&mut app, "prefs", json!({ "name": "fold_arrow_mode", "value": "camera" })).status, 200);
    assert_eq!(app.prefs.fold_arrow_mode, "");

    app.prefs.expert = true;
    app.prefs.show_proof = true;
    app.prefs.show_record_ids = true;
    assert_eq!(answer(&mut app, "unmapped", json!({ "target": 0 })).status, 200);
    assert_eq!(answer(&mut app, "records", json!({ "target": 0 })).status, 200);

    // Turn off record pages from web: master expert stays on, unmapped & records become 409
    assert_eq!(answer(&mut app, "prefs", json!({ "name": "expert_record_pages", "value": false })).status, 200);
    assert!(app.prefs.expert && !app.expert_record_pages());
    for page in ["unmapped", "records"] {
        assert_eq!(answer(&mut app, page, json!({ "target": 0 })).status, 409, "{page} blocked when expert_record_pages is false");
    }

    // Turn off tech details from web: note & records drop from row JSON while proof & record_id stay active
    let rev_before = ask(&mut app, "state", json!({}))["rev"].clone();
    assert_eq!(ask(&mut app, "prefs", json!({ "name": "expert_tech_details", "value": false }))["ok"], json!(true));
    let rev_after = ask(&mut app, "state", json!({}))["rev"].clone();
    assert_ne!(rev_before, rev_after);

    let s = app.schema.settings.iter().find(|s| !s.note.is_empty() && !s.expert && s.area == "global").cloned().unwrap();
    let row = app.web_row(0, std::slice::from_ref(&s));
    assert!(row.get("note").is_none() && row.get("records").is_none() && row.get("record").is_none());
    assert!(row.get("proof").is_some() && row.get("record_id").is_some());

    // Display switches expert_all_memories and expert_hidden_settings work and update rev
    for name in ["expert_all_memories", "expert_hidden_settings"] {
        let prev = ask(&mut app, "state", json!({}))["rev"].clone();
        assert_eq!(answer(&mut app, "prefs", json!({ "name": name, "value": false })).status, 200);
        assert_ne!(ask(&mut app, "state", json!({}))["rev"], prev, "{name}");
    }
}

#[test]
fn compare_copy_rows_all_api() {
    use crate::test_support::{done, sample_app, stub_menus};
    let (mut app, dir, user) = sample_app("web_copy_rows_all", Some(stub_menus));
    let b = app.doc.as_ref().unwrap().edited.clone();
    app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));

    // copy_rows with all: true succeeds across files even without explicit keys array
    let s = app.schema.settings.iter()
        .find(|s| s.area == "global" && s.scalar && s.range.is_none() && s.text.is_none() && s.copies.is_empty() && s.copy_of.is_none() && !s.expert && s.offered(false).len() >= 2 && !app.locked(s, 0) && app.shape_ok_in(s, 0))
        .cloned().unwrap();
    let va = app.col_value(Col::a(0), &s).unwrap();
    let vb = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != va).unwrap();
    app.compare.as_mut().unwrap().edited.sections[0].get_mut(s.id).unwrap().put(s.index, vb).unwrap();
    let menu = app.opening_menu(0).unwrap();
    let r = answer(&mut app, "copy_rows", json!({ "from": ["b", 0], "to": ["a", 0], "all": true, "menu": menu }));
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    assert_eq!(app.col_value(Col::a(0), &s), Some(vb));
    app.undo();
    assert_eq!(app.col_value(Col::a(0), &s), Some(va));
    done(&dir, &user);
}

#[test]
fn web_set_col_validation_upload_dot_fallback_and_clean_mode_banner() {
    use crate::test_support::{done, sample_app, stub_menus};
    const SAMPLE: &[u8] = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
    let (mut app, dir, user) = sample_app("web_wave2a", Some(stub_menus));

    // Open File B and Base so `col` checks against unswapped columns and works even when File A is closed
    let b_bytes = app.doc.as_ref().unwrap().edited.clone();
    app.base = Some((dir.join("BASE.DAT"), b_bytes.clone()));
    app.compare = Some(Doc::for_compare(dir.join("B.DAT"), b_bytes));

    let s = app.schema.settings.iter()
        .find(|s| s.area == "global" && s.scalar && s.range.is_none() && s.text.is_none()
            && s.copies.is_empty() && s.copy_of.is_none() && !s.expert
            && s.offered(false).len() >= 2 && !app.locked(s, 0) && app.shape_ok_in(s, 0))
        .cloned().unwrap();
    let va = app.col_value(Col::b(0), &s).unwrap();
    let vb = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != va).unwrap();

    // Both File A and File B open: valid B col -> 200, mismatched col -> 400, Base col -> 409
    assert_eq!(answer(&mut app, "set", json!({ "src": "b", "target": 0, "key": s.key, "value": vb, "col": ["b", 0] })).status, 200);
    assert_eq!(app.col_value(Col::b(0), &s), Some(vb));
    assert_eq!(answer(&mut app, "set", json!({ "src": "b", "target": 0, "key": s.key, "value": va, "col": ["a", 0] })).status, 400);
    assert_eq!(answer(&mut app, "set", json!({ "src": "b", "target": 0, "key": s.key, "value": va, "col": ["base", 0] })).status, 409);

    // Close File A: File B `col` check still validates against File B before swapping and writes cleanly
    app.doc = None;
    let ok_no_a = answer(&mut app, "set", json!({ "src": "b", "target": 0, "key": s.key, "value": va, "col": ["b", 0] }));
    assert_eq!(ok_no_a.status, 200, "{}", String::from_utf8_lossy(&ok_no_a.body));
    assert_eq!(app.col_value(Col::b(0), &s), Some(va));
    assert_eq!(answer(&mut app, "set", json!({ "src": "b", "target": 0, "key": s.key, "value": vb, "col": ["a", 0] })).status, 400);

    // Dot-only upload filenames fall back cleanly to upload.DAT
    ask_upload(&mut app, "open", SAMPLE, "..");
    let up_dotdot = app.doc.as_ref().unwrap().path.clone();
    assert_eq!(up_dotdot.file_name().and_then(|n| n.to_str()), Some("upload.DAT"));
    ask_upload(&mut app, "open", SAMPLE, ".");
    let up_dot = app.doc.as_ref().unwrap().path.clone();
    assert_eq!(up_dot.file_name().and_then(|n| n.to_str()), Some("upload.DAT"));

    // Reopen with sample_app-style state cleanly and check clean_mode + memories_banner on Shooting tab
    app.open(dir.join("CAMSET01.DAT"));
    let tab = ask(&mut app, "tab", json!({ "target": 0, "tab": "Shooting" }));
    let groups = tab["groups"].as_array().unwrap();
    let banner_grp = groups.iter().find(|g| g.get("memories_banner").is_some()).expect("group with memories_banner");
    assert_eq!(banner_grp["clean_mode"], json!(true));
    assert!(banner_grp["memories_banner"]["text"].as_str().is_some_and(|t| t.contains("settings per slot")));
    assert!(banner_grp["memories_banner"]["button"].is_string());
    assert!(banner_grp["memories_banner"]["hover"].is_string());

    // Show hidden keeps clean_mode (photographer-friendly camera layout) intact; flat_list disables it
    app.set_show_hidden_settings(true);
    let tab_hidden = ask(&mut app, "tab", json!({ "target": 0, "tab": "Shooting" }));
    let banner_hidden = tab_hidden["groups"].as_array().unwrap().iter().find(|g| g.get("memories_banner").is_some()).expect("banner with show hidden");
    assert_eq!(banner_hidden["clean_mode"], json!(true));
    app.set_flat_list(true);
    let tab_flat = ask(&mut app, "tab", json!({ "target": 0, "tab": "Shooting" }));
    assert!(tab_flat["groups"].as_array().unwrap().iter().all(|g| g.get("clean_mode").is_none()));
    app.set_flat_list(false);
    app.set_show_hidden_settings(false);

    if let Some(p) = up_dotdot.parent() { let _ = std::fs::remove_dir_all(p); }
    if let Some(p) = up_dot.parent() { let _ = std::fs::remove_dir_all(p); }
    done(&dir, &user);
}

/// Safety from the page: the window's rules for writing to the camera, for replacing unsaved edits and for copying
/// whole memories, answered as the page's requests are.
#[cfg(test)]
mod safety_tests {
    use crate::web::server::*;
    use crate::web::*;
    use crate::write::safety_tests::{changeable, other_firmware, other_model};
    use crate::test_support::camera_file;

    const SAMPLE: &[u8] = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");

    /// A request from the page: JSON, or a file sent up (`upload`: its bytes, and whether the page says to discard
    /// unsaved edits, as the X-Camset-Discard header does).
    fn request(app: &mut App, name: &str, body: Value, upload: Option<(&[u8], bool)>) -> WebReply {
        let (reply, _rx) = mpsc::channel();
        let (body, file_name, discard) = match upload {
            Some((bytes, discard)) => (bytes.to_vec(), "CAMSET09.DAT".to_string(), discard),
            None => (body.to_string().into_bytes(), String::new(), false),
        };
        let r = WebRequest::test_req(name, body, &file_name, discard, reply);
        app.web_answer(&r)
    }

    fn json_of(r: &WebReply) -> Value {
        serde_json::from_slice(&r.body).unwrap()
    }

    fn said(r: &WebReply) -> String {
        json_of(r)["error"].as_str().unwrap_or("").to_string()
    }

    /// E-01, the review's test 1: the page's Write refuses what the window's Write button would, and a file that
    /// changed after the Write window checked it.
    #[test]
    fn the_page_writes_only_what_the_window_would() {
        let mut app = App::new(vec![], Prefs::default());
        // a firmware not checked yet: view only, so never written
        assert_eq!(request(&mut app, "open", json!({}), Some((&other_firmware().to_bytes(), false))).status, 200);
        let r = request(&mut app, "send_check", json!({}), None);
        assert!(r.status == 409 && said(&r).contains("view only"), "{}", said(&r));
        let rev = app.write_rev();
        let r = request(&mut app, "send", json!({ "rev": rev }), None);
        assert_eq!(r.status, 409);
        assert!(app.link_ui.sent.is_none());
        // another model, even with "Edit anyway" forced on
        assert_eq!(request(&mut app, "open", json!({}), Some((&other_model().to_bytes(), false))).status, 200);
        app.doc.as_mut().unwrap().unchecked_ok = true;
        let rev = app.write_rev();
        let r = request(&mut app, "send", json!({ "rev": rev }), None);
        assert!(r.status == 409 && said(&r).contains("ILCE-0TEST"), "{}", said(&r));
        assert!(app.link_ui.sent.is_none());
        // the sample sent up from the page: a file on the editor's computer, which it can edit but never writes
        assert_eq!(request(&mut app, "open", json!({}), Some((SAMPLE, false))).status, 200);
        assert!(app.editable());
        let r = request(&mut app, "send_check", json!({}), None);
        assert!(r.status == 409 && said(&r) == SAMPLE_NOT_WRITTEN, "{}", said(&r));
        let rev = app.write_rev();
        assert_eq!(request(&mut app, "send", json!({ "rev": rev }), None).status, 409);
        assert!(app.link_ui.sent.is_none());
        // a checked file: the camera is read first (below), and the file is written only as the Write window saw it
        assert_eq!(request(&mut app, "open", json!({}), Some((&camera_file(), false))).status, 200);
        let dir = std::env::temp_dir().join(format!("camset_web_write_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let copy = dir.join("before_write_page.DAT");
        std::fs::write(&copy, SAMPLE).unwrap();
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::BeforeWrite, Ok((copy.clone(), "Camera: USB\n".into())), None));
        app.poll_camera_job();
        app.web_write = Some(WebWrite::Read);
        let check = json_of(&request(&mut app, "send_check", json!({}), None));
        let rev = check["rev"].as_str().unwrap().to_string();
        // the window's line on how long to leave the camera on: its restart, then the usual read
        assert_eq!(check["leave_on"], format!("{}.", check_words(&app.job_timing())));
        let (s, v) = changeable(&app);
        app.apply(vec![Action::Set(0, s.slot(), v)]);
        let r = request(&mut app, "send", json!({ "rev": rev }), None);
        assert!(r.status == 409 && said(&r).contains("changed"), "{}", said(&r));
        assert!(app.link_ui.sent.is_none(), "nothing written");
        assert_eq!(request(&mut app, "send", json!({}), None).status, 409, "no Write window, no write");
        let rev = json_of(&request(&mut app, "send_check", json!({}), None))["rev"].as_str().unwrap().to_string();
        assert_eq!(request(&mut app, "send", json!({ "rev": rev }), None).status, 200);
        assert!(app.link_ui.sent.is_some(), "the file the window checked goes to the camera");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// U-14 on the page: Write reads the camera first (`send_check` with `read`), the page waits while the editor is
    /// busy with the camera, then the window lists what the write changes against the camera now, and Write keeps
    /// that read as the copy from just before. A read that fails ends the write with the plain report; one job at a
    /// time, and no write without a read.
    #[test]
    fn the_page_reads_the_camera_before_it_writes() {
        let dir = std::env::temp_dir().join(format!("camset_web_read_first_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::new(vec![], Prefs::default());
        assert_eq!(request(&mut app, "open", json!({}), Some((&camera_file(), false))).status, 200);
        // without the camera link program nothing starts: the report's words say why
        let r = request(&mut app, "send_check", json!({ "read": true }), None);
        assert!(r.status == 409 && app.link_ui.camera_job.is_none() && app.web_write.is_none(), "{}", said(&r));
        app.link_ui.camera_report = None;
        // a stand-in for the camera link program that cannot run: the jobs below talk to no camera
        let stand_in = dir.join("not_a_program");
        std::fs::write(&stand_in, "").unwrap();
        app.prefs.probe_path = Some(stand_in.display().to_string());
        app.prefs.link = "usb".into();
        // no read yet: nothing to list and nothing written
        let r = request(&mut app, "send_check", json!({}), None);
        assert!(r.status == 409 && said(&r).contains("reads the camera first"), "{}", said(&r));
        let (s, v) = changeable(&app);
        app.apply(vec![Action::Set(0, s.slot(), v)]);
        let rev = app.write_rev();
        let r = request(&mut app, "send", json!({ "rev": rev }), None);
        assert!(r.status == 409 && app.link_ui.sent.is_none(), "no write without the read: {}", said(&r));
        // Write: the read starts, and the state says the editor is busy with the camera until it is done
        assert_eq!(json_of(&request(&mut app, "send_check", json!({ "read": true }), None))["reading"], true);
        assert_eq!(app.link_ui.camera_job.as_ref().map(|j| j.kind), Some(JobKind::BeforeWrite));
        assert!(!app.web_state(0)["job"].is_null(), "busy");
        assert_eq!(json_of(&request(&mut app, "send_check", json!({}), None))["reading"], true, "still reading");
        assert_eq!(request(&mut app, "send_check", json!({ "read": true }), None).status, 409, "one job at a time");
        assert_eq!(request(&mut app, "send", json!({ "rev": rev }), None).status, 409, "no write while it reads");
        // the read comes back: the window lists what the write changes against the camera now
        let copy = dir.join("before_write_page.DAT");
        std::fs::write(&copy, SAMPLE).unwrap();
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::BeforeWrite, Ok((copy.clone(), "Camera: USB\n".into())), None));
        app.poll_camera_job();
        assert!(app.web_state(0)["job"].is_null() && app.link_ui.camera_report.is_none());
        assert!(app.pending.is_none(), "the desktop's Write window stays closed");
        let j = json_of(&request(&mut app, "send_check", json!({}), None));
        let first = j["summary"][0][0].as_str().unwrap();
        assert!(first.starts_with("Compared with the camera now, this changes 1 setting:"), "{j}");
        assert!(j["summary"].as_array().unwrap().iter().any(|l| l[0].as_str().unwrap().contains(&s.name)), "{j}");
        // Write to camera: that read is the copy from just before, and the write does not read again
        let rev = j["rev"].as_str().unwrap().to_string();
        assert_eq!(request(&mut app, "send", json!({ "rev": rev }), None).status, 200);
        let job = app.link_ui.camera_job.as_ref().unwrap();
        assert_eq!((job.kind, job.backup.clone()), (JobKind::Send, Some(copy.clone())));
        assert!(app.link_ui.sent.is_some() && app.link_ui.before_write.is_none() && app.web_write.is_none());
        // a read that fails: the write ends there, with the report in plain words, and nothing is written
        (app.link_ui.camera_job, app.link_ui.sent) = (None, None);
        assert_eq!(json_of(&request(&mut app, "send_check", json!({ "read": true }), None))["reading"], true);
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::BeforeWrite, Err("cause: no_usb_camera\n".into()), None));
        app.poll_camera_job();
        let r = request(&mut app, "send_check", json!({}), None);
        assert!(r.status == 409 && said(&r).contains("could not be read first"), "{}", said(&r));
        let report = app.web_state(0)["report"].clone();
        assert_eq!(report["title"], "✖ Nothing written");
        assert!(report["lines"].as_array().unwrap().iter().any(|l| l[0].as_str().unwrap().contains("No camera was found on USB")), "{report}");
        assert_eq!(report["retry"], false, "Try again is Write again");
        assert!(app.link_ui.sent.is_none() && app.web_write.is_none());
        // Cancel while the camera is read: the read goes on, and its end is only said in the status line
        app.link_ui.camera_report = None;
        assert_eq!(json_of(&request(&mut app, "send_check", json!({ "read": true }), None))["reading"], true);
        assert_eq!(request(&mut app, "send_cancel", json!({}), None).status, 200);
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::BeforeWrite, Err("cause: no_usb_camera\n".into()), None));
        app.poll_camera_job();
        assert!(app.link_ui.camera_report.is_none() && app.status.contains("nothing was written"), "{}", app.status);
        assert!(app.link_ui.sent.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn web_instant_send_with_expert_fast_write_toggles() {
        let dir = std::env::temp_dir().join(format!("camset_web_fast_write_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("CAMSET01.DAT");
        let stand_in = dir.join("probe_stub");
        std::fs::write(&file, camera_file()).unwrap();
        std::fs::write(&stand_in, "").unwrap();

        let mut app = App::new(vec![], Prefs::default());
        app.open(file);
        app.prefs.link = "usb".into();
        app.prefs.probe_path = Some(stand_in.display().to_string());
        app.prefs.expert = true;
        app.prefs.expert_skip_pre_write_read = true;
        app.prefs.expert_skip_post_write_verify = true;
        app.sync_expert_state();

        let (s, v) = changeable(&app);
        app.apply(vec![Action::Set(0, s.slot(), v)]);

        // send_check with read: true returns the immediate review JSON without starting BeforeWrite
        let j = json_of(&request(&mut app, "send_check", json!({ "read": true, "src": "a" }), None));
        assert!(j.get("reading").is_none(), "expected immediate review payload: {j}");
        assert!(app.link_ui.camera_job.is_none());
        assert!(j["summary"].as_array().unwrap().iter().any(|l| l[0].as_str().unwrap().contains("Pre-write camera read is turned off")), "{j}");
        assert!(j["leave_on"].as_str().unwrap().contains("read-back verification is turned off"), "{j}");

        // Follow-up send_check (e.g. after Revert all flagged) succeeds without before_write
        let rev = j["rev"].as_str().unwrap().to_string();
        let again = json_of(&request(&mut app, "send_check", json!({ "src": "a" }), None));
        assert_eq!(again["rev"].as_str(), Some(rev.as_str()));

        // send launches JobKind::Send with skip_pre_read and skip_verify set and no backup
        assert_eq!(request(&mut app, "send", json!({ "rev": rev, "src": "a" }), None).status, 200);
        let job = app.link_ui.camera_job.as_ref().unwrap();
        assert_eq!((job.kind, job.skip_pre_read, job.skip_verify, job.backup.is_none()), (JobKind::Send, true, true, true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn web_send_check_includes_structured_review_and_marks_safety_seen() {
        let dir = std::env::temp_dir().join(format!("camset_web_review_model_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("CAMSET01.DAT");
        let stand_in = dir.join("probe_stub");
        let copy = dir.join("before_write_review.DAT");
        std::fs::write(&file, camera_file()).unwrap();
        std::fs::write(&stand_in, "").unwrap();
        std::fs::write(&copy, camera_file()).unwrap();

        let mut app = App::new(vec![], Prefs::default());
        app.open(file);
        app.prefs.link = "usb".into();
        app.prefs.probe_path = Some(stand_in.display().to_string());
        app.prefs.expert = true;
        app.prefs.expert_skip_post_write_verify = true;
        app.sync_expert_state();

        let (s, v) = changeable(&app);
        app.apply(vec![Action::Set(0, s.slot(), v)]);

        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::BeforeWrite, Ok((copy, "Camera: USB\n".into())), None));
        app.poll_camera_job();
        app.web_write = Some(WebWrite::Read);

        let j = json_of(&request(&mut app, "send_check", json!({ "src": "a" }), None));
        let rv = &j["review"];
        assert_eq!(rv["chips"].as_array().unwrap().len(), 1, "{rv}");
        assert_eq!(rv["chips"][0]["label"], "⚡ Post-write check skipped");
        assert_eq!(rv["changes"]["kind"], "diff", "{rv}");
        assert_eq!(rv["changes"]["rows"].as_array().unwrap().len(), 1, "{rv}");
        assert_eq!(rv["safety_seen"], false, "{rv}");
        assert_eq!(rv["safety_bullets"].as_array().unwrap().len(), 3, "{rv}");
        assert!(rv["footer"].as_str().unwrap().contains("Replaces all camera settings and restarts"), "{rv}");

        // Confirming send marks write_safety_seen true.
        let rev = j["rev"].as_str().unwrap().to_string();
        assert_eq!(request(&mut app, "send", json!({ "rev": rev, "src": "a" }), None).status, 200);
        assert!(app.prefs.write_safety_seen);
        app.link_ui.camera_job = None;

        // Toggling via prefs API works cleanly in both directions.
        assert_eq!(request(&mut app, "prefs", json!({ "name": "write_safety_seen", "value": false }), None).status, 200);
        assert!(!app.prefs.write_safety_seen);
        assert_eq!(request(&mut app, "prefs", json!({ "name": "write_safety_seen", "value": true }), None).status, 200);
        assert!(app.prefs.write_safety_seen);
        let copy2 = dir.join("before_write_review_2.DAT");
        std::fs::write(&copy2, camera_file()).unwrap();
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::BeforeWrite, Ok((copy2, "Camera: USB\n".into())), None));
        app.poll_camera_job();
        app.web_write = Some(WebWrite::Read);
        let after = json_of(&request(&mut app, "send_check", json!({ "src": "a" }), None));
        assert_eq!(after["review"]["safety_seen"], true, "{after}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Wave 1 Item 4: changing connection/address/camera or forgetting invalidates `before_write`, and `"send"` rejects
    /// writing a file source different from what `"send_check"` reviewed.
    #[test]
    fn before_write_invalidates_on_target_change_and_send_matches_reviewed_src() {
        let dir = std::env::temp_dir().join(format!("camset_web_target_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let copy = dir.join("before_write_target.DAT");
        std::fs::write(&copy, SAMPLE).unwrap();

        let mut app = App::new(vec![], Prefs { link: "usb".into(), camera_ip: "192.0.2.10".into(), camera_mac: "02:00:00:00:00:01".into(), ..Prefs::default() });
        assert_eq!(request(&mut app, "open", json!({}), Some((&camera_file(), false))).status, 200);
        assert_eq!(request(&mut app, "open_b", json!({}), Some((&camera_file(), false))).status, 200);
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::BeforeWrite, Ok((copy.clone(), "Camera: USB\n".into())), None));
        app.poll_camera_job();
        assert!(app.fresh_before_write().is_some());

        app.prefs.link = "network".into();
        assert!(app.fresh_before_write().is_none());
        app.prefs.link = "usb".into();
        app.prefs.camera_ip = "192.0.2.99".into();
        assert!(app.fresh_before_write().is_none());
        app.prefs.camera_ip = "192.0.2.10".into();
        app.prefs.camera_mac = "AA:BB:CC:DD:EE:FF".into();
        assert!(app.fresh_before_write().is_none());
        app.prefs.camera_mac = "02:00:00:00:00:01".into();
        assert!(app.fresh_before_write().is_some());

        app.web_write = Some(WebWrite::Read);
        let check = json_of(&request(&mut app, "send_check", json!({ "src": "a" }), None));
        let rev = check["rev"].as_str().unwrap().to_string();
        let mismatch = request(&mut app, "send", json!({ "rev": rev, "src": "b" }), None);
        assert_eq!(mismatch.status, 409);
        assert!(app.link_ui.camera_job.is_none());

        assert_eq!(request(&mut app, "camera_link", json!({ "link": "network" }), None).status, 200);
        assert!(app.link_ui.before_write.is_none());
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::BeforeWrite, Ok((copy.clone(), "Camera: Network\n".into())), None));
        app.poll_camera_job();
        assert!(app.link_ui.before_write.is_some());
        assert_eq!(request(&mut app, "switch_usb", json!({}), None).status, 200);
        assert!(app.link_ui.before_write.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// E-06: what replaces file A from the page is refused while it has unsaved edits, unless the page says the
    /// person agreed to discard them.
    #[test]
    fn the_page_keeps_unsaved_edits() {
        let mut app = App::new(vec![], Prefs::default());
        assert_eq!(request(&mut app, "sample", json!({}), None).status, 200, "nothing to lose yet");
        let (s, v) = changeable(&app);
        app.apply(vec![Action::Set(0, s.slot(), v)]);
        let dir = std::env::temp_dir().join(format!("camset_web_unsaved_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let kept = dir.join("KEPT.DAT");
        std::fs::write(&kept, SAMPLE).unwrap();
        app.prefs.recent = vec![kept.display().to_string()];
        // an original: no test removes one, where a copy a test put in the camera folder may be gone when it is asked for
        let backup = App::list_backups().into_iter().find(|b| b.folder == "originals")
            .map(|b| json!({ "folder": b.folder, "name": b.path.file_name().unwrap_or_default().to_string_lossy() }));
        let link = app.prefs.link.clone();
        let mut refused = vec![
            ("sample", request(&mut app, "sample", json!({}), None)),
            ("read", request(&mut app, "read", json!({}), None)),
            ("switch_usb", request(&mut app, "switch_usb", json!({}), None)),
            ("open", request(&mut app, "open", json!({}), Some((SAMPLE, false)))),
            ("open_recent", request(&mut app, "open_recent", json!({ "index": 0 }), None)),
        ];
        if let Some(b) = &backup {
            refused.push(("open_backup", request(&mut app, "open_backup", b.clone(), None)));
        }
        for (name, r) in refused {
            assert!(r.status == 409 && said(&r).contains("unsaved edits"), "{name}: {} {}", r.status, said(&r));
        }
        assert_eq!(app.unsaved(), 1, "the edit is still there");
        assert!(app.link_ui.camera_job.is_none() && app.prefs.link == link, "no read started, the link left as it was");
        // the person agreed on the page
        assert_eq!(request(&mut app, "open_recent", json!({ "index": 0, "discard": true }), None).status, 200);
        assert_eq!(app.doc.as_ref().unwrap().path, kept);
        app.apply(vec![Action::Set(0, s.slot(), v)]);
        assert_eq!(request(&mut app, "open", json!({}), Some((SAMPLE, true))).status, 200);
        assert_eq!(app.unsaved(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// E-17: a file sent up that is not a settings file is refused in plain words; the parser's own in Expert mode.
    #[test]
    fn the_page_refuses_a_damaged_file_in_plain_words() {
        let mut app = App::new(vec![], Prefs::default());
        let mut damaged = SAMPLE.to_vec();
        damaged[0x100] ^= 0xff;
        let r = request(&mut app, "open", json!({}), Some((&damaged, false)));
        assert!(r.status == 400 && said(&r).contains("damaged") && !said(&r).contains("0x"), "{}", said(&r));
        app.prefs.expert = true;
        let r = request(&mut app, "open", json!({}), Some((&damaged, false)));
        assert!(said(&r).contains("checksum"), "{}", said(&r));
        assert!(app.doc.is_none());
    }

    /// E-08: the page's Recall and Register copy the whole memory whatever its search and tab, unless it asks for
    /// the rows shown.
    #[test]
    fn the_page_recalls_the_whole_memory() {
        let mut app = App::new(vec![], Prefs::default());
        // as before menus, whatever the shipped definition lists (this test is not about the menus)
        crate::test_support::as_before_menus(&mut app);
        app.open_sample();
        let m = app.dial_sets()[0];
        {
            let mut c = app.doc.as_ref().unwrap().original.clone();
            crate::test_support::mark_memory_registered(&app, &mut c, m);
            let d = app.doc.as_mut().unwrap();
            d.original = c.clone();
            d.edited = c.clone();
            d.baseline = c;
        }
        let differ = |app: &App| app.memory_rows().iter().flat_map(|r| r.2.clone())
            .filter(|l| app.shape_ok_in(l, 0) && app.shape_ok_in(l, m) && app.locked_why(l, 0).is_none() && app.col_value(Col::a(0), l) != app.col_value(Col::a(m), l)).count();
        assert!(differ(&app) > 0, "Memory 1 differs from the live settings in the sample");
        let r = json_of(&request(&mut app, "recall", json!({ "memory": m, "shown": true, "q": "no such setting anywhere" }), None));
        assert_eq!(r["n"], 0, "asked for the rows shown, and none are");
        let r = json_of(&request(&mut app, "recall", json!({ "memory": m, "q": "no such setting anywhere" }), None));
        assert!(r["n"].as_u64().unwrap() > 0);
        assert_eq!(differ(&app), 0, "the whole memory recalled");
    }

    /// E-02 from the page: copying B's rows and recalling a memory under "Edit anyway" leave a record of another
    /// shape as it was, and say how many settings they left.
    #[test]
    fn the_page_leaves_other_shapes_alone() {
        let mut app = App::new(vec![], Prefs::default());
        // as before menus, whatever the shipped definition lists (this test is not about the menus)
        crate::test_support::as_before_menus(&mut app);
        let mut older = other_firmware();
        for b in older.sections[1].get_mut(0x0cde).unwrap().value.iter_mut() { *b = b.wrapping_add(1); }
        assert_eq!(request(&mut app, "open", json!({}), Some((&older.to_bytes(), false))).status, 200);
        {
            let m = app.dial_sets()[0];
            let mut c = app.doc.as_ref().unwrap().original.clone();
            crate::test_support::mark_memory_registered(&app, &mut c, m);
            let d = app.doc.as_mut().unwrap();
            d.original = c.clone();
            d.edited = c.clone();
            d.baseline = c;
        }
        app.doc.as_mut().unwrap().unchecked_ok = true;   // Edit anyway, in the desktop app (the page may not turn it on)
        // file B: a checked firmware whose live Creative Look differs from A's
        let mut b = test_parse(SAMPLE).unwrap();
        for x in b.sections[0].get_mut(0x0cde).unwrap().value.iter_mut() { *x = x.wrapping_add(1); }
        assert_eq!(request(&mut app, "open_b", json!({}), Some((&b.to_bytes(), false))).status, 200);
        let look = |app: &App| app.doc.as_ref().unwrap().edited.sections[0].get(0x0cde).unwrap().value.clone();
        let before = look(&app);
        let keys: Vec<String> = app.matrix_rows_for("", None).iter().map(|r| r.2[0].key.clone()).collect();
        let r = json_of(&request(&mut app, "copy_rows", json!({ "from": ["b", 0], "to": ["a", 0], "keys": keys }), None));
        assert!(r["left"].as_u64().unwrap() > 0 && r["message"].as_str().unwrap().contains("left alone"), "{r}");
        assert!(app.status.contains("left alone"), "{}", app.status);
        assert_eq!(look(&app), before);
        let m = app.dial_sets()[0];
        let r = json_of(&request(&mut app, "recall", json!({ "memory": m }), None));
        assert!(r["left"].as_u64().unwrap() > 0, "{r}");
        assert_eq!(look(&app), before);
    }

    /// The page says what the window says of a list proved partly on another setting (`proved.shared`, docs/decisions/
    /// 0025): its proof line and hover (`proof_badge`, `proved_hover`), and once a value of it is changed the Write
    /// window's all-clear (`all_clear`), never "checked on the camera"; an unmarked proved setting keeps its words.
    #[test]
    fn the_page_says_what_the_window_says_of_a_list_proved_partly_elsewhere() {
        let mut app = App::new(vec![], Prefs { show_proof: true, expert: true, ..Prefs::default() });
        assert_eq!(request(&mut app, "open", json!({}), Some((&camera_file(), false))).status, 200);
        let doc = app.doc.as_ref().unwrap();
        let (s, other) = app.settings_in(0, None)
            .filter(|x| x.proved.is_some() && !x.list_shared() && x.scalar && x.range.is_none() && x.copies.is_empty() && x.copy_of.is_none()
                && app.shape_ok_in(x, 0) && app.locked_why(x, 0).is_none())
            .find_map(|x| { let cur = doc.value(0, x.slot())?; x.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != cur && x.acceptance(*v).is_none()).map(|v| (x.clone(), v)) })
            .expect("a proved setting with another listed value");
        let plain = app.settings_in(0, None).find(|x| x.proved.is_some() && !x.list_shared() && x.key != s.key && x.tab == s.tab).cloned();
        for x in app.schema.settings.iter_mut().filter(|x| x.key == s.key) {
            x.proved.as_mut().unwrap().shared = true;
        }
        let rows: Vec<Value> = json_of(&request(&mut app, "tab", json!({ "target": 0, "tab": s.tab }), None))["groups"].as_array().unwrap().iter()
            .flat_map(|g| g["rows"].as_array().unwrap().clone()).collect();
        let row = |k: &str| rows.iter().find(|r| r["key"] == json!(k)).cloned();
        let marked = row(&s.key).expect("the marked setting's row");
        assert!(marked["proof"].as_str().unwrap().contains(camset_editor::schema::SHARED_LIST_WORDS) && marked["proof_why"] == json!(SHARED_HOVER), "{marked}");
        if let Some(r) = plain.and_then(|p| row(&p.key)).filter(|r| r["proof_kind"] == json!("ok")) {
            assert_eq!(r["proof_why"], json!(PROVED_HOVER), "an unmarked proved setting keeps its words");
        }
        // the Write window, the camera read first
        let dir = std::env::temp_dir().join(format!("camset_web_lent_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let copy = dir.join("before_write_lent.DAT");
        std::fs::write(&copy, camera_file()).unwrap();
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::BeforeWrite, Ok((copy.clone(), "Camera: USB\n".into())), None));
        app.poll_camera_job();
        app.web_write = Some(WebWrite::Read);
        app.apply(vec![Action::Set(0, s.slot(), other)]);
        let check = json_of(&request(&mut app, "send_check", json!({}), None));
        assert!(check["issues"].as_array().unwrap().is_empty(), "{check}");
        assert_eq!(check["words"]["all_clear"], json!(ALL_CLEAR_SHARED));
        assert!(!ALL_CLEAR_SHARED.contains("checked on the camera"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Neither `apply`/`undo`/`redo` nor the Web revert/undo/redo/read endpoints modify a view-only file or bypass an
    /// active unsaved-edits dialog.
    #[test]
    fn view_only_blocks_apply_undo_redo_and_web_reverts() {
        let dir = std::env::temp_dir().join(format!("camset_web_ro_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("CAMSET01.DAT");
        std::fs::write(&p, camera_file()).unwrap();
        let mut app = App::new(vec![], Prefs::default());
        app.open_now(p).unwrap();
        let (s, v) = changeable(&app);
        let orig = app.doc.as_ref().unwrap().value(0, s.slot());
        assert!(app.apply(vec![Action::Set(0, s.slot(), v)]).is_none());
        assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), Some(v));

        // turn editing off via unchecked other-firmware signature (as Edit anyway off)
        app.doc.as_mut().unwrap().signature = "deadbeef".into();
        assert!(!app.editable());
        let why = app.apply(vec![Action::Set(0, s.slot(), orig.unwrap())]);
        assert!(why.is_some() && app.doc.as_ref().unwrap().value(0, s.slot()) == Some(v), "{why:?}");
        app.undo();
        assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), Some(v), "undo blocked when view-only");
        app.redo();
        assert_eq!(app.undo.len(), 1);

        for (ep, body) in [
            ("revert", json!({ "target": 0, "key": s.key })),
            ("revert_record", json!({ "section": 0, "id": s.id })),
            ("revert_flagged", json!({})),
            ("undo", json!({})),
            ("redo", json!({})),
        ] {
            let r = request(&mut app, ep, body, None);
            assert_eq!(r.status, 409, "{ep}: {}", String::from_utf8_lossy(&r.body));
        }
        assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), Some(v), "value untouched");

        // desktop unsaved_ask blocks file-replacing web requests (even with discard)
        app.unsaved_ask = Some(Replace::Close);
        let r = request(&mut app, "read", json!({}), None);
        assert_eq!(r.status, 409);
        assert!(said(&r).contains("unsaved-edits prompt"), "{}", said(&r));
        let r_sample = app.web_answer(&WebRequest::test_req("sample", b"{}".to_vec(), "", true, mpsc::channel().0));
        assert_eq!(r_sample.status, 409);
        assert!(said(&r_sample).contains("unsaved-edits prompt"), "{}", said(&r_sample));

        // web retry preserves synchronous errors/reports and propagates Err
        app.unsaved_ask = None;
        app.open_sample_now();
        app.prefs.probe_path = None;
        app.prefs.link = "network".into();
        app.prefs.camera_ip.clear();
        app.link_ui.camera_report = Some(CameraReport { title: "✖ Nothing read".into(), ok: false, lines: vec![], probe: String::new(), retry: Some((JobKind::Read, None)), offer_usb: false, put_back: false });
        let r_retry = request(&mut app, "retry", json!({}), None);
        assert_eq!(r_retry.status, 200);
        assert!(app.link_ui.camera_report.as_ref().is_some_and(|c| c.title == "✖ No camera address" || c.title == "✖ Camera link program not found"), "synchronous report preserved: {:?}", app.link_ui.camera_report.as_ref().map(|c| &c.title));
        app.link_ui.camera_report = Some(CameraReport { title: "✖ Write failed".into(), ok: false, lines: vec![], probe: String::new(), retry: Some((JobKind::Send, Some(dir.join("missing.DAT")))), offer_usb: false, put_back: false });
        let r_err = request(&mut app, "retry", json!({}), None);
        assert_eq!(r_err.status, 409);
        assert!(app.link_ui.camera_report.as_ref().is_some_and(|c| c.title == "✖ Write failed"), "previous report restored on Err");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Odd files a camera never writes, but a damaged card or a hand-made file can hold, open without a panic, and every
/// page of the window and of the web page draws them.
#[cfg(test)]
mod odd_file_tests {
    use crate::web::server::*;
    use crate::web::*;
    use eframe::App as _;

    const SAMPLE: &[u8] = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");

    /// The sample changed by `f`, written back whole (the checksums worked out again, as a hand-made file would have).
    fn made(f: impl FnOnce(&mut CamSet)) -> Vec<u8> {
        let mut c = crate::test_parse(SAMPLE).unwrap();
        f(&mut c);
        c.to_bytes()
    }

    /// How much `draw_everything` draws: every page in and out of Expert mode, every page in Expert mode, or the pages
    /// edits and a file B change most (Main, All edits, Memories, the Record map, Compare) for the live settings.
    #[derive(Clone, Copy, PartialEq)]
    enum Depth { Both, Expert, Light }

    /// Every page of the window, Edit and Compare, and what the page asks for, for the live settings, the first and
    /// last memory and a set the file does not hold (as much as `depth` says); `what` names the file when something
    /// panics.
    fn draw_everything(app: &mut App, what: &str, depth: Depth) {
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut views = vec![View::All, View::Main, View::Changes, View::Memories, View::MyMenu, View::Records];
        if depth != Depth::Light {
            views.extend([View::Unmapped, View::Search]);
            views.extend(app.schema.tabs.iter().cloned().map(View::Tab));
        }
        let mut frame_of = |app: &mut App, how: &str| {
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let _ = ctx.run(egui::RawInput::default(), |ctx| app.update(ctx, &mut frame)); }));
            assert!(ok.is_ok(), "{what}: the window panicked on {how}");
        };
        let n = app.n_sections();
        let mut targets = if depth == Depth::Light { vec![0] } else { vec![0, 1, n - 1, n] };
        targets.dedup();
        for expert in if depth == Depth::Both { vec![false, true] } else { vec![true] } {
            app.prefs.expert = expert;
            for v in &views {
                (app.mode, app.view, app.search) = (Mode::Edit, v.clone(), if *v == View::Search { "a".into() } else { String::new() });
                frame_of(app, &format!("{v:?} (Expert {expert})"));
            }
            app.mode = Mode::Compare;
            for records in [false, true] {
                app.cmp_mem.compare_records = records;
                frame_of(app, &format!("Compare (records {records}, Expert {expert})"));
            }
            (app.cmp_mem.compare_records, app.mode) = (false, Mode::Edit);
            for &target in &targets {
                app.target = target;
                for (name, body) in [
                    ("state", json!({ "target": target })),
                    ("all_settings", json!({ "target": target })),
                    ("main", json!({ "target": target, "set": 0 })),
                    ("main", json!({ "target": target, "set": 1 })),
                    ("memories", json!({})),
                    ("mymenu_page", json!({ "target": target })),
                    ("changes", json!({})),
                    ("unmapped", json!({ "target": target })),
                    ("records", json!({ "target": target })),
                    ("history", json!({})),
                    ("layout", json!({})),
                ] {
                    let (reply, _rx) = mpsc::channel();
                    let r = WebRequest::test_req(name, body.to_string().into_bytes(), "", false, reply);
                    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let _ = app.web_answer(&r); }));
                    assert!(ok.is_ok(), "{what}: the page's {name} panicked (section {target})");
                }
                for tab in app.schema.tabs.clone() {
                    let (reply, _rx) = mpsc::channel();
                    let body = json!({ "target": target, "tab": tab }).to_string().into_bytes();
                    let r = WebRequest::test_req("tab", body, "", false, reply);
                    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let _ = app.web_answer(&r); }));
                    assert!(ok.is_ok(), "{what}: the page's tab {tab} panicked (section {target})");
                }
            }
        }
        app.prefs.expert = false;
    }

    /// Each file opened, drawn, edited and drawn, then compared with the sample and drawn (`tag`: a folder of its own).
    fn open_and_draw(tag: &str, files: Vec<(&str, Vec<u8>)>) {
        let dir = std::env::temp_dir().join(format!("camset_odd_files_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (what, bytes) in files {
            let p = dir.join("CAMSET01.DAT");
            std::fs::write(&p, &bytes).unwrap();
            let mut app = App::new(vec![], Prefs::default());
            let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.open_now(p.clone())));
            assert!(opened.is_ok(), "{what}: opening panicked");
            assert!(app.doc.is_some(), "{what}: it opens ({})", app.status);
            draw_everything(&mut app, what, if what == "no sections at all" { Depth::Both } else { Depth::Expert });
            // with editing forced on, as Edit anyway… does for a firmware not checked, and a few edits made
            app.doc.as_mut().unwrap().unchecked_ok = true;
            let edits = app.demo_edits();
            app.apply(edits);
            draw_everything(&mut app, &format!("{what}, edited"), Depth::Light);
            // and compared with the sample
            let sample = dir.join("CAMSET02.DAT");
            std::fs::write(&sample, SAMPLE).unwrap();
            app.open_compare(sample);
            draw_everything(&mut app, &format!("{what}, beside the sample"), Depth::Light);
            app.end_session();
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Fewer sections than the definition names, none at all, or more.
    #[test]
    fn odd_sections_open_and_every_page_draws() {
        open_and_draw("sections", vec![
            ("no sections at all", made(|c| c.sections.clear())),
            ("one section with no records", made(|c| c.sections = vec![camset::Section::new(Vec::new())])),
            ("the live settings only", made(|c| c.sections.truncate(1))),
            ("one memory more", made(|c| { let last = c.sections.last().unwrap().clone(); c.sections.push(last); })),
        ]);
    }

    /// A header naming another firmware or model, with odd bytes, or failing its checksum.
    #[test]
    fn odd_headers_open_and_every_page_draws() {
        open_and_draw("headers", vec![
            ("firmware 255.255, a video system the definition names nothing for", made(|c| c.header[0x36..0x39].fill(0xff))),
            ("another model, and a name of odd bytes", made(|c| { c.header[5..0x15].fill(0xfe); c.header[0x15..0x35].fill(0x80); })),
            ("a damaged header checksum", { let mut d = SAMPLE.to_vec(); d[0x39] ^= 0xff; d }),
        ]);
    }

    /// Records of other shapes than the definition knows, left out or doubled.
    #[test]
    fn odd_records_open_and_every_page_draws() {
        let mut rng = 0x1234_5678_u64;
        let mut next = move || { rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17; rng };
        open_and_draw("records", vec![
            ("records reshaped", made(|c| {
                // one record in twenty of each section a different shape (its size and count), still framed whole
                for s in &mut c.sections {
                    let mut recs = s.records().to_vec();
                    for r in recs.iter_mut().step_by(20) {
                        let (size, count) = [(1, 1), (2, 1), (4, 1), (8, 1), (1, 3), (2, 7), (3, 1), (0, 0), (2, 0), (16, 2)][(next() % 10) as usize];
                        (r.elem_size, r.count) = (size, count);
                        r.value = (0..size as usize * count as usize).map(|_| next() as u8).collect::<Vec<u8>>().into();
                    }
                    *s = camset::Section::new(recs);
                }
            })),
            ("records left out and doubled", made(|c| {
                let mut recs = c.sections[0].records().to_vec();
                recs.retain(|r| r.id % 3 != 0);
                let first = recs[0].clone();
                recs.push(first);
                c.sections[0] = camset::Section::new(recs);
            })),
        ]);
    }
}

/// End-to-end Editor + Web integration across PAL frame rates, @272/@274 mirror sync, memory-set Custom WB & AF Area
/// Reg. settings, and Recall Custom hold rows.
#[test]
fn newly_probed_pal_mirror_set_only_and_holds_work_in_app_and_web() {
    use crate::write::safety_tests::with_video_system;
    let mut app = App::new(vec![], Prefs::default());
    let mut pal = with_video_system(1);
    for (id, v) in [(0x0200u16, 5), (0x0202u16, 3), (0x023e, 1), (0x1135, 1), (0x0494, 3)] {
        pal.sections[0].get_mut(id).unwrap().put(None, v).unwrap();
    }
    ask_upload(&mut app, "open", &pal.to_bytes(), "pal_new.DAT");
    ask_upload(&mut app, "open_b", include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT"), "ntsc_ref.DAT");

    let st = ask(&mut app, "state", json!({}));
    assert!(st["compare"]["video_note"].as_str().is_some_and(|w| w.contains("(A on PAL, B on NTSC)")), "{st}");
    let cmp = ask(&mut app, "compare", json!({ "cols": [["a", 0], ["b", 0]], "diff_filter": "all" }));
    let cmp_rows = cmp["rows"].as_array().unwrap();
    for (k, want) in [
        ("global:0x0202", "25p"),
        ("global:0x0494", "25p 10bit"),
    ] {
        let row = cmp_rows.iter().find(|r| r["key"] == k).unwrap_or_else(|| panic!("missing compare row {k}"));
        assert_eq!(row["cells"][0]["text"].as_str(), Some(want), "{k}");
    }

    // Movie raw stops (@272/@274) stay locked in Stills set 1 (unproved_sets) and sync live copies in Movie set 4.
    app.prefs.expert = true;
    app.prefs.expert_unlock_edits = false;
    app.sync_expert_state();

    let rec_map = ask(&mut app, "compare_records", json!({ "cols": [["a", 0], ["b", 0]], "diff_filter": "all" }));
    let rec_rows = rec_map["rows"].as_array().unwrap();
    for (rid, want) in [
        ("0x0202", "25p"),
        ("0x023e", "50p"),
        ("0x1135", "50p"),
        ("0x0494", "25p 10bit"),
    ] {
        let row = rec_rows.iter().find(|r| r["id"] == rid).unwrap_or_else(|| panic!("missing record map row {rid}"));
        assert_eq!(row["cells"][0]["text"].as_str(), Some(want), "{rid}");
    }
    let setting = |app: &App, k: &str| app.schema.settings.iter().find(|s| s.key == k).unwrap().clone();
    let s272 = setting(&app, "set:0x0180@272");
    let s274 = setting(&app, "set:0x0180@274");
    let g1232 = setting(&app, "global:0x018c@1232");
    let g1234 = setting(&app, "global:0x018c@1234");
    assert!(app.locked_why(&s272, 1).is_some() && app.locked_why(&s274, 1).is_some());
    assert!(app.locked_why(&s272, 4).is_none() && app.locked_why(&s274, 4).is_none());
    assert_eq!(answer(&mut app, "set", json!({ "target": 1, "key": "set:0x0180@274", "value": 7424 })).status, 409);

    assert_eq!(answer(&mut app, "set", json!({ "target": 4, "key": "set:0x0180@272", "value": 5546 })).status, 200);
    assert_eq!(answer(&mut app, "set", json!({ "target": 4, "key": "set:0x0180@274", "value": 7424 })).status, 200);
    let doc = app.doc.as_ref().unwrap();
    assert_eq!(doc.value(4, s272.slot()), Some(5546));
    assert_eq!(doc.value(0, g1232.slot()), Some(5546));
    assert_eq!(doc.value(4, s274.slot()), Some(7424));
    assert_eq!(doc.value(0, g1234.slot()), Some(7424));

    // Memory-set Custom WB, AF Area Reg., and Recall Custom holds surface across Compare (memory cols), Memories, and Edit.
    let mem = ask(&mut app, "memories", json!({ "all": true, "only_diff": false }));
    assert_eq!(mem["cols"].as_array().map(Vec::len), Some(12), "all 12 memory slots in Memories");
    assert!(!mem["groups"].as_array().unwrap().is_empty());

    let cmp_mem = ask(&mut app, "compare", json!({ "cols": [["a", 1], ["a", 4]], "diff_filter": "all" }));
    let cmp_mem_keys: Vec<&str> = cmp_mem["rows"].as_array().unwrap().iter()
        .filter_map(|r| r["key"].as_str()).collect();
    for k in ["set:0x01ca", "set:0x1498", "set:0x0180@274"] {
        assert!(cmp_mem_keys.contains(&k), "missing {k} in memory compare rows");
    }
    assert!(cmp_mem_keys.contains(&"set:0x0c65") || cmp_mem_keys.contains(&"set:0x0ec5"), "{cmp_mem_keys:?}");

    let cmp_mv = ask(&mut app, "compare", json!({ "cols": [["a", 1], ["a", 4]], "menu": "Movie", "diff_filter": "all" }));
    let cmp_mv_keys: Vec<&str> = cmp_mv["rows"].as_array().unwrap().iter()
        .filter_map(|r| r["key"].as_str()).collect();
    assert!(cmp_mv_keys.contains(&"set:0x0c65") || cmp_mv_keys.contains(&"set:0x0ec7"), "{cmp_mv_keys:?}");

    let collect_tab_keys = |j: &Value| -> Vec<String> {
        j["groups"].as_array().unwrap().iter()
            .flat_map(|g| g["rows"].as_array().unwrap().iter())
            .filter_map(|r| r["open"]["key"].as_str().or_else(|| r["key"].as_str()).map(str::to_string)).collect()
    };
    let wb_hit = collect_tab_keys(&ask(&mut app, "tab", json!({ "target": 1, "q": "WB fine-tune A-B (Custom 1)" })));
    assert!(wb_hit.contains(&"set:0x0c65".to_string()), "{wb_hit:?}");
    let af_hit = collect_tab_keys(&ask(&mut app, "tab", json!({ "target": 1, "q": "AF Area Reg." })));
    assert!(af_hit.contains(&"set:0x01ca".to_string()) && af_hit.contains(&"set:0x1498".to_string()), "{af_hit:?}");

    let holds = collect_tab_keys(&ask(&mut app, "tab", json!({ "target": 0, "q": "Recall Custom hold:" })));
    for k in ["global:0x0c05", "global:0x0c09", "global:0x0c15", "global:0x0e88", "global:0x0e8c", "global:0x0e90"] {
        assert!(holds.contains(&k.to_string()), "missing {k} in {holds:?}");
    }
}

#[test]
fn unified_compare_web_api_mode_tuples_and_extra_memory_edits() {
    let mut app = App::new(vec![], Prefs::default());
    ask_upload(&mut app, "open", include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT"), "CAMSET01.DAT");
    assert!(!app.prefs.expert);

    let still_idx = app.mode_index("Still").expect("Still menu");
    assert_eq!(app.col_from_json(&json!(["a", 0, "Still"])), Some(Col::with_mode(Src::A, 0, Some(still_idx))));
    assert_eq!(app.col_from_json(&json!(["a", 4])), Some(Col::a(4)));
    assert_eq!(app.col_from_json(&json!(["a", 0, "NoSuchMode"])), None);

    let cmp = ask(&mut app, "compare", json!({ "cols": [["a", 0, "Still"], ["a", 0, "Movie"], ["a", 4]], "diff_filter": "all" }));
    assert_eq!(cmp["cols"].as_array().map(Vec::len), Some(3));
    assert!(cmp["all_sections"].as_array().unwrap().iter().any(|s| s[0] == 4));
    assert!(cmp["modes"].as_array().unwrap().len() >= 2);
    assert!(!cmp["rows"].as_array().unwrap().is_empty());

    let s = app.schema.settings.iter().find(|s| {
        s.in_sets && s.area == "global" && s.scalar && !App::expert_only(s) && s.range.is_none()
            && s.offered(false).len() >= 2
            && app.locked_why(s, 4).is_none() && app.compare_why(s).is_none() && app.fraction_of(s).is_none()
            && app.shape_ok_in(s, 0) && app.shape_ok_in(s, 4)
            && app.col_value(Col::a(4), s).is_some()
            && app.col_value(Col::a(0), s).is_some()
            && (app.menus_of(s).is_empty() || app.menus_of(s).iter().any(|m| m == "Movie"))
    }).unwrap().clone();
    let orig4 = app.col_value(Col::a(4), &s).unwrap();
    let other = s.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != orig4).unwrap();

    let cell = ask(&mut app, "compare_cell", json!({ "target": 4, "key": s.key }));
    assert_eq!(cell["row"]["key"], s.key);
    assert_eq!(answer(&mut app, "set", json!({ "target": 4, "key": s.key, "value": other, "col": ["a", 4] })).status, 200);
    assert_eq!(app.doc.as_ref().unwrap().value(4, s.slot()), Some(other));
    assert_eq!(answer(&mut app, "revert", json!({ "target": 4, "key": s.key })).status, 200);
    assert_eq!(app.doc.as_ref().unwrap().value(4, s.slot()), Some(orig4));

    assert_eq!(answer(&mut app, "set", json!({ "target": 0, "key": s.key, "value": other, "col": ["a", 0] })).status, 200);
    assert_eq!(answer(&mut app, "copy", json!({ "from": ["a", 0, "Still"], "to": ["a", 4], "key": s.key, "menu": "Still" })).status, 200);
    assert_eq!(app.doc.as_ref().unwrap().value(4, s.slot()), Some(other));
}

/// Encrypted Sony CASE FTP containers unlock over the Web API into memory-only state without touching open CAMSET
/// files, edit/revert server fields, re-encrypt under a new password on download, and wipe state on close.
#[test]
fn ftp_web_api_unlock_edit_and_download() {
    use camset_editor::camset::{Record, Section};
    use camset_editor::ftpset::{decrypt_case, encrypt_case};

    let mut app = App::new(vec![], Prefs::default());
    let mut ftp_set = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
    let format = ftp_set.format().clone();
    let mut name_bytes = vec![0u8; 17 * 9];
    name_bytes[..7].copy_from_slice(b"Studio1");
    let mut host_bytes = vec![0u8; 257 * 9];
    host_bytes[..11].copy_from_slice(b"192.0.2.10\0");
    let mut port_bytes = vec![0u8; 4 * 9];
    port_bytes[0..4].copy_from_slice(&21u32.to_le_bytes());
    ftp_set.sections = vec![Section::new(vec![
        Record { id: 0x0b98, elem_size: 17, count: 9, value: name_bytes.into() },
        Record { id: 0x0ba1, elem_size: 257, count: 9, value: host_bytes.into() },
        Record { id: 0x0baa, elem_size: 4, count: 9, value: port_bytes.into() },
        Record { id: 0x0e38, elem_size: 1, count: 9, value: vec![1; 9].into() },
        Record { id: 0x03e2, elem_size: 1, count: 1, value: vec![0].into() },
    ])];
    let enc = encrypt_case(&ftp_set.to_bytes(), "secret-pw").unwrap();

    let locked = ask_upload(&mut app, "open", &enc, "FTPSET.DAT");
    assert_eq!(locked["ftp_locked"], true);
    assert_eq!(locked["name"], "FTPSET.DAT");
    assert!(app.doc.is_none());

    assert_eq!(answer(&mut app, "ftp_unlock", json!({ "password": "wrong" })).status, 400);
    let unlocked = ask(&mut app, "ftp_unlock", json!({ "password": "secret-pw" }));
    assert_eq!(unlocked["ok"], true);
    assert_eq!(unlocked["ftp"]["open"], true);
    assert_eq!(unlocked["ftp"]["servers"].as_array().map(Vec::len), Some(9));

    let state = app.web_state(0);
    assert_eq!(state["ftp"]["servers"], 9);
    assert_eq!(state["ftp"]["edits"], 0);

    let set1 = ask(&mut app, "ftp_set", json!({ "server": 1, "record": 0x0b98, "slot": 1, "text": "Studio2" }));
    assert_eq!(set1["ftp"]["edits"], 1);
    let set2 = ask(&mut app, "ftp_set", json!({ "server": 1, "record": 0x0baa, "slot": 1, "uint": 2121 }));
    assert_eq!(set2["ftp"]["edits"], 2);

    let rev = ask(&mut app, "ftp_revert", json!({ "server": 1, "record": 0x0b98, "slot": 1 }));
    assert_eq!(rev["ftp"]["edits"], 1);

    let dl = answer(&mut app, "ftp_download", json!({ "password": "new-pw-2" }));
    assert_eq!(dl.status, 200);
    assert_eq!(dl.content_type, "application/octet-stream");
    assert_eq!(dl.download.as_deref(), Some("FTPSET.DAT"));
    assert!(decrypt_case(&dl.body, "secret-pw").is_err());
    let plain = decrypt_case(&dl.body, "new-pw-2").unwrap();
    let parsed = CamSet::parse(&plain, &format).unwrap();
    assert_eq!(parsed.sections[0].get(0x0baa).unwrap().value[4..8], 2121u32.to_le_bytes());
    assert_eq!(&parsed.sections[0].get(0x0b98).unwrap().value[17..34], &[0u8; 17]);

    ask(&mut app, "ftp_close", json!({}));
    assert!(app.ftp.ftp_doc.is_none());
    assert!(app.web_state(0)["ftp"].is_null());
}

#[test]
fn ftp_live_servers_web_api_edits_reverts_validates_and_never_leaks_password() {
    use camset_editor::camset::{Record, Section};
    use camset_editor::ftpset::{FtpSource, LiveFtpServer};

    let mut app = App::new(vec![], Prefs::default());
    let mut ftp_set = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
    ftp_set.sections = vec![Section::new(vec![
        Record { id: 0x0b98, elem_size: 17, count: 2, value: vec![0; 34].into() },
        Record { id: 0x0ba1, elem_size: 257, count: 2, value: vec![0xaa; 514].into() },
        Record { id: 0x16f9, elem_size: 257, count: 1, value: vec![0xbb; 257].into() },
        Record { id: 0x03e2, elem_size: 1, count: 1, value: vec![0].into() },
    ])];

    // Disk backup view exposes camera-encrypted records as kind "encrypted" without leaking hex bytes.
    app.open_ftp_plain_bytes(PathBuf::from("FTPSET.DAT"), &ftp_set.to_bytes(), FtpSource::Disk)
        .unwrap();
    let disk_state = ask(&mut app, "ftp_state", json!({ "server": 0 }));
    assert_eq!(disk_state["live_servers"], false);
    let enc_field = disk_state["server_fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["record_id"] == 0x0ba1)
        .expect("encrypted server field");
    assert_eq!(enc_field["kind"], "encrypted");
    assert_eq!(enc_field["populated"], true);
    assert_eq!(enc_field["raw_hex"], "");

    // Live camera servers mode attaches live server profiles and uses ftp_set_server / ftp_revert_server.
    let servers = vec![
        LiveFtpServer {
            server_id: 1,
            service_type: 1,
            display_name: "Lab".into(),
            host_name: "192.0.2.50".into(),
            port: 21,
            user_name: "cam".into(),
            password_exists: true,
            password: String::new(),
            passive_mode: 2,
            destination_dir: "/incoming".into(),
            secure_protocol: 1,
            directory_hierarchy: 1,
            overwrite: 1,
            root_cert_error: 2,
        },
        LiveFtpServer {
            server_id: 2,
            service_type: 1,
            display_name: String::new(),
            host_name: String::new(),
            port: 21,
            user_name: String::new(),
            password_exists: false,
            password: String::new(),
            passive_mode: 2,
            destination_dir: String::new(),
            secure_protocol: 1,
            directory_hierarchy: 1,
            overwrite: 1,
            root_cert_error: 2,
        },
    ];
    app.open_ftp_plain_bytes_with_servers(
        PathBuf::from("FTPSET.DAT"),
        &ftp_set.to_bytes(),
        FtpSource::Disk,
        servers,
    )
    .unwrap();

    let init = ask(&mut app, "ftp_state", json!({ "server": 0 }));
    assert_eq!(init["live_servers"], true);
    assert_eq!(init["server_fields"].as_array().map(Vec::len), Some(0));
    assert_eq!(init["live_server"]["server_id"], 1);
    assert_eq!(init["live_server"]["host_name"], "192.0.2.50");
    assert_eq!(init["live_server"]["password_exists"], true);
    assert_eq!(init["live_server"]["password_entered"], false);
    assert_eq!(answer(&mut app, "ftp_write", json!({})).status, 400);

    // Editing host without password fails write_error and ftp_write returns 400.
    let edited = ask(
        &mut app,
        "ftp_set_server",
        json!({ "slot": 0, "field": "host_name", "text": "ftp.example.test" }),
    );
    assert_eq!(edited["ftp"]["edits"], 1);
    assert!(
        edited["ftp"]["write_error"].as_str().unwrap_or("").contains("Use Password"),
        "{}",
        edited["ftp"]
    );
    assert_eq!(answer(&mut app, "ftp_write", json!({})).status, 400);

    // Entering password clears write_error without ever leaking the raw password into JSON.
    let secret = "s3cr3t-live-ftp-pw";
    let with_pw = ask(
        &mut app,
        "ftp_set_server",
        json!({ "slot": 0, "field": "password", "text": secret }),
    );
    assert!(with_pw["ftp"]["write_error"].is_null());
    assert_eq!(with_pw["ftp"]["live_server"]["password_entered"], true);
    assert_eq!(with_pw["ftp"]["live_server"]["password_len"], secret.len());
    let serialized = serde_json::to_string(&with_pw).unwrap();
    assert!(!serialized.contains(secret), "raw server password must never appear in Web JSON");
    assert!(with_pw["ftp"]["live_server"].get("password").is_none());

    // Choice + bool updates and partial vs full slot reverts.
    let toggled = ask(
        &mut app,
        "ftp_set_server",
        json!({ "slot": 0, "field": "passive_mode", "uint": 1 }),
    );
    assert_eq!(toggled["ftp"]["live_server"]["passive_mode"], 1);
    let rev_one = ask(
        &mut app,
        "ftp_revert_server",
        json!({ "slot": 0, "field": "passive_mode" }),
    );
    assert_eq!(rev_one["ftp"]["live_server"]["passive_mode"], 2);
    assert_eq!(rev_one["ftp"]["edits"], 2);
    let rev_slot = ask(&mut app, "ftp_revert_server", json!({ "slot": 0 }));
    assert_eq!(rev_slot["ftp"]["edits"], 0);
}

#[test]
fn quiet_link_web_pref_and_open_last_report() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    app.prefs.expert = true;
    app.sync_expert_state();

    assert_eq!(answer(&mut app, "open_last_report", json!({})).status, 409);
    assert_eq!(answer(&mut app, "prefs", json!({ "name": "expert_quiet_link", "value": "yes" })).status, 400);
    assert_eq!(answer(&mut app, "prefs", json!({ "name": "expert_quiet_link", "value": true })).status, 200);
    assert!(app.expert_quiet_link());
    assert_eq!(answer(&mut app, "prefs", json!({ "name": "expert_skip_pre_write_read", "value": true })).status, 200);
    assert_eq!(answer(&mut app, "prefs", json!({ "name": "expert_skip_post_write_verify", "value": true })).status, 200);
    assert!(app.expert_skip_pre_write_read() && app.expert_skip_post_write_verify());

    app.status = "Camera: nothing read (see the Camera link window)".into();
    app.link_ui.link_state = LinkState::Down { why: "not reached".into() };
    app.set_camera_report(CameraReport {
        title: "✖ Nothing was read from the camera".into(),
        ok: false,
        lines: vec![("No camera found on USB.".into(), true)],
        probe: String::new(),
        retry: Some((JobKind::Read, None)),
        offer_usb: false,
        put_back: false,
    });

    let st = ask(&mut app, "state", json!({}));
    assert!(st["report"].is_null(), "popup suppressed in web state");
    assert_eq!(st["has_last_report"], json!(true));
    assert_eq!(st["status_tone"], json!("bad"));
    assert_eq!(st["link"]["up"], json!(false));

    assert_eq!(answer(&mut app, "open_last_report", json!({})).status, 200);
    let after = ask(&mut app, "state", json!({}));
    assert_eq!(after["report"]["title"], json!("✖ Nothing was read from the camera"));
}

#[test]
fn swap_ab_web_endpoint_preserves_edits_and_guards_missing_slot() {
    use crate::test_support::{done, sample_app, stub_menus};
    let (mut app, dir, user) = sample_app("web_swap_ab", Some(stub_menus));
    let dir_a = dir.join("dir_a");
    let dir_b = dir.join("dir_b");
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::create_dir_all(&dir_b).unwrap();
    let sample = app.doc.as_ref().unwrap().edited.clone();
    let p_a = dir_a.join("A.DAT");
    let p_b = dir_b.join("B.DAT");
    std::fs::write(&p_a, sample.to_bytes()).unwrap();
    std::fs::write(&p_b, sample.to_bytes()).unwrap();
    app.open_now(p_a).unwrap();

    // Only one file open -> 409
    assert_eq!(answer(&mut app, "swap_ab", json!({})).status, 409);

    app.open_compare_now(p_b).unwrap();
    let s = app.schema.settings.iter()
        .find(|x| x.area == "global" && x.scalar && x.range.is_none() && x.text.is_none()
            && x.copies.is_empty() && x.copy_of.is_none() && !x.expert
            && x.offered(false).len() >= 2 && !app.locked(x, 0) && app.shape_ok_in(x, 0))
        .cloned().unwrap();
    let va = app.col_value(Col::a(0), &s).unwrap();
    let vb = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != va).unwrap();
    assert_eq!(answer(&mut app, "set", json!({ "src": "a", "target": 0, "key": s.key, "value": vb })).status, 200);
    let st_before = ask(&mut app, "state", json!({}));
    assert_eq!((&st_before["file"]["name"], &st_before["file"]["changes"]), (&json!("A.DAT"), &json!(1)));
    assert_eq!((&st_before["compare"]["b"]["name"], &st_before["compare"]["b"]["changes"]), (&json!("B.DAT"), &json!(0)));

    assert_eq!(answer(&mut app, "swap_ab", json!({})).status, 200);
    let st_after = ask(&mut app, "state", json!({}));
    assert_eq!((&st_after["file"]["name"], &st_after["file"]["changes"]), (&json!("B.DAT"), &json!(0)));
    assert_eq!((&st_after["compare"]["b"]["name"], &st_after["compare"]["b"]["changes"]), (&json!("A.DAT"), &json!(1)));

    assert_eq!(answer(&mut app, "undo", json!({})).status, 200);
    let st_undone = ask(&mut app, "state", json!({}));
    assert_eq!(st_undone["compare"]["b"]["changes"], json!(0));

    app.close_b_now();
    assert_eq!(answer(&mut app, "swap_ab", json!({})).status, 409);
    done(&dir, &user);
}

#[test]
fn web_move_b_to_a_adopts_definition_and_save_as_allows_clean_file() {
    use crate::write::safety_tests::other_firmware;
    let mut app = App::new(vec![], Prefs::default());

    // Open ILCE-7M5 into File A and File B, then close File A leaving only File B in Compare.
    ask_upload(&mut app, "open", include_bytes!("../../definitions/ILCE-7M5_fw2.00.DAT"), "A_7M5.DAT");
    let st_a = ask(&mut app, "state", json!({}));
    assert_eq!(st_a["file"]["can_save"], json!(false));
    assert_eq!(st_a["file"]["can_save_as"], json!(true));

    ask_upload(&mut app, "open_b", include_bytes!("../../definitions/ILCE-7M5_fw2.00.DAT"), "B_7M5.DAT");
    assert_eq!(answer(&mut app, "close_a", json!({})).status, 200);
    let st_b = ask(&mut app, "state", json!({}));
    assert!(st_b["file"].is_null());
    assert_eq!(st_b["compare"]["b"]["model"], json!("ILCE-7M5"));
    assert_eq!(st_b["compare"]["b"]["editable"], json!(true));
    assert_eq!(st_b["compare"]["b"]["can_save"], json!(false));
    assert_eq!(st_b["compare"]["b"]["can_save_as"], json!(true));

    assert_eq!(answer(&mut app, "swap_ab", json!({})).status, 200);
    let st_moved = ask(&mut app, "state", json!({}));
    assert_eq!(st_moved["file"]["model"], json!("ILCE-7M5"));
    assert_eq!(st_moved["file"]["editable"], json!(true));
    assert_eq!(st_moved["file"]["can_save"], json!(false));
    assert_eq!(st_moved["file"]["can_save_as"], json!(true));
    assert!(st_moved["compare"]["b"].is_null());
    assert_eq!(answer(&mut app, "file", json!({})).status, 200);

    // View-only unchecked firmware file cannot be downloaded via "file" until unlocked.
    ask_upload(&mut app, "open", &other_firmware().to_bytes(), "OLD.DAT");
    let st_old = ask(&mut app, "state", json!({}));
    assert_eq!(st_old["file"]["can_save"], json!(false));
    assert_eq!(st_old["file"]["can_save_as"], json!(false));
    let dl_old = answer(&mut app, "file", json!({}));
    assert_eq!(dl_old.status, 409);
    let dl_err: Value = serde_json::from_slice(&dl_old.body).unwrap();
    assert!(dl_err["error"].as_str().unwrap_or("").contains("view only"));
}

#[test]
fn web_memory_modes_and_compare_section_groups() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let st = ask(&mut app, "state", json!({}));
    assert_eq!(
        st["memory_modes"],
        json!([
            ["Stills", [1, 2, 3]],
            ["Movie", [4, 5, 6]],
            ["S&Q", [7, 8, 9]],
            ["Time-lapse", [10, 11, 12]]
        ])
    );

    let cmp = ask(&mut app, "compare", json!({ "cols": [["a", 0], ["a", 1]] }));
    assert_eq!(cmp["standalone_live"], json!(false));
    assert_eq!(
        cmp["section_groups"],
        json!([
            { "mode": "Stills", "live_menu": "Still", "sections": [[1, "1"], [2, "2"], [3, "3"]] },
            { "mode": "Movie", "live_menu": "Movie", "sections": [[4, "1"], [5, "2"], [6, "3"]] },
            { "mode": "S&Q", "live_menu": "S&Q", "sections": [[7, "1"], [8, "2"], [9, "3"]] },
            { "mode": "Time-lapse", "live_menu": null, "sections": [[10, "1"], [11, "2"], [12, "3"]] }
        ])
    );
    let secs = cmp["all_sections"].as_array().unwrap();
    assert_eq!(secs[1], json!([1, "Still 1", "Still Memory 1"]));
    assert_eq!(secs[4], json!([4, "Movie 1", "Movie Memory 1"]));
    assert_eq!(secs[7], json!([7, "S&Q 1", "S&Q Memory 1"]));
    assert_eq!(secs[10], json!([10, "TL 1", "Time-lapse Memory 1"]));
}

#[test]
fn web_compare_and_csv_support_all_diffs_same_filter() {
    use crate::test_support::{done, sample_app, SAMPLE_BYTES};
    let (mut app, dir, user) = sample_app("web_cmp_diff_filter", None);
    app.recovered.clear();
    let p_b = dir.join("B.DAT");
    std::fs::write(&p_b, SAMPLE_BYTES).unwrap();
    app.open_compare_now(p_b).unwrap();
    let s = app.schema.settings.iter()
        .find(|x| x.area == "global" && x.scalar && x.range.is_none() && x.text.is_none()
            && x.copies.is_empty() && x.copy_of.is_none() && !x.expert
            && x.offered(false).len() >= 2 && app.shape_ok_in(x, 0) && app.locked_why(x, 0).is_none())
        .cloned().unwrap();
    let v0 = app.col_value(Col::a(0), &s).unwrap();
    let v1 = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != v0).unwrap();
    assert!(app.apply(vec![Action::Set(0, s.slot(), v1)]).is_none());

    let cols = json!([["a", 0], ["b", 0]]);
    let all = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "all" }));
    let diff = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "diff" }));
    let same = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "same" }));
    let total = all["shown"].as_u64().unwrap();
    let n_diff = diff["shown"].as_u64().unwrap();
    let n_same = same["shown"].as_u64().unwrap();
    assert!(n_diff >= 1 && n_same >= 1);
    assert_eq!(n_diff + n_same, total);
    assert!(diff["rows"].as_array().unwrap().iter().all(|r| r["differs"] == json!(true)));
    assert!(same["rows"].as_array().unwrap().iter().all(|r| r["differs"] == json!(false)));

    let rec_diff = ask(&mut app, "compare_records", json!({ "cols": cols, "diff_filter": "diff" }));
    let rec_same = ask(&mut app, "compare_records", json!({ "cols": cols, "diff_filter": "same" }));
    assert!(!rec_diff["rows"].as_array().unwrap().is_empty());
    assert!(!rec_same["rows"].as_array().unwrap().is_empty());
    assert!(rec_same["rows"].as_array().unwrap().iter().all(|r| r["cells"].as_array().unwrap().iter().all(|c| c["differs"] == json!(false))));

    let mut csv_req = |f: &str| {
        let mut b = json!({ "compare": true, "cols": cols, "diff_filter": f });
        if let Some(m) = app.compare_menu() {
            b["menu"] = json!(m);
        }
        let rep = answer(&mut app, "csv", b);
        assert_eq!(rep.status, 200, "csv {f}: {}", String::from_utf8_lossy(&rep.body));
        String::from_utf8(rep.body).unwrap()
    };
    let csv_all = csv_req("all");
    let csv_diff = csv_req("diff");
    let csv_same = csv_req("same");
    assert_eq!(csv_all.lines().count(), 1 + total as usize);
    assert_eq!(csv_diff.lines().count(), 1 + n_diff as usize);
    assert_eq!(csv_same.lines().count(), 1 + n_same as usize);
    let needle = format!(",\"{}\",", app.full_name(&s).replace('"', "\"\""));
    assert!(csv_diff.contains(&needle) && !csv_same.contains(&needle));

    done(&dir, &user);
}

#[test]
fn web_state_reports_sq_timelapse_display_label() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let st = ask(&mut app, "state", json!({}));
    let menus = st["menus"].as_array().expect("state.menus array");
    let sq = menus.iter().find(|m| m["name"] == "S&Q").expect("S&Q entry in state.menus");
    assert_eq!(sq["label"], json!("S&Q / Time-lapse"));
    assert_eq!(answer(&mut app, "tab", json!({ "target": 0, "menu": "S&Q", "tab": "Shooting" })).status, 200);
    assert_eq!(answer(&mut app, "tab", json!({ "target": 0, "menu": "S&Q / Time-lapse", "tab": "Shooting" })).status, 400);
}

#[test]
fn web_reset_display_prefs_resets_only_web_allowed_switches() {
    let mut app = App::new(vec![], Prefs::default());
    assert!(app.doc.is_none(), "must work without an open file");

    // Mutate every Web-editable display pref to a non-default value.
    app.prefs.show_record_ids = true;
    app.prefs.show_proof = true;
    app.prefs.show_raw = true;
    app.show_raw = true;
    app.prefs.flat_list = true;
    app.prefs.show_no_record = false;
    app.prefs.search_all_tabs = false;
    app.prefs.matrix_only_diff = false;
    app.cmp_mem.matrix_only_diff = false;
    app.cmp_mem.matrix_only_same = true;
    app.prefs.all_memory_cols = true;
    app.prefs.expert_all_memories = false;
    app.prefs.expert_hidden_settings = false;
    app.prefs.expert_record_pages = false;
    app.prefs.expert_quiet_link = true;

    // Also mutate desktop-only, session, camera, and web server settings.
    app.prefs.expert = true;
    app.prefs.expert_mode_copies = false;
    app.prefs.expert_tech_details = false;
    app.prefs.expert_unlock_edits = false;
    app.prefs.allow_unobserved = true;
    app.prefs.allow_raw_edits = true;
    app.prefs.backup_on_save = false;
    app.prefs.reopen_last = true;
    app.prefs.theme = "dracula".into();
    app.prefs.zoom = 1.3;
    app.prefs.density = 2;
    app.prefs.detail_width = Some(470.0);
    app.prefs.recent = vec!["/tmp/A.DAT".into()];
    app.prefs.camera_ip = "192.0.2.10".into();
    app.prefs.web_port = Some(9123);

    let r = ask(&mut app, "reset_display_prefs", json!({}));
    assert_eq!(r["ok"], json!(true));

    let d = Prefs::default();
    assert_eq!(app.prefs.show_record_ids, d.show_record_ids);
    assert_eq!(app.prefs.show_proof, d.show_proof);
    assert_eq!((app.prefs.show_raw, app.show_raw), (d.show_raw, d.show_raw));
    assert_eq!(app.prefs.flat_list, d.flat_list);
    assert_eq!(app.prefs.show_no_record, d.show_no_record);
    assert_eq!(app.prefs.search_all_tabs, d.search_all_tabs);
    assert_eq!((app.prefs.matrix_only_diff, app.cmp_mem.matrix_only_diff, app.cmp_mem.matrix_only_same), (d.matrix_only_diff, d.matrix_only_diff, false));
    assert_eq!(app.prefs.all_memory_cols, d.all_memory_cols);
    assert_eq!(app.prefs.expert_all_memories, d.expert_all_memories);
    assert_eq!(app.prefs.expert_hidden_settings, d.expert_hidden_settings);
    assert_eq!(app.prefs.expert_record_pages, d.expert_record_pages);
    assert_eq!(app.prefs.expert_quiet_link, d.expert_quiet_link);

    for name in [
        "show_record_ids", "show_proof", "show_raw", "flat_list", "show_no_record", "matrix_only_diff",
        "all_memory_cols", "search_all_tabs", "expert_all_memories", "expert_hidden_settings",
        "expert_record_pages", "expert_quiet_link",
    ] {
        let def_val = matches!(
            name,
            "show_no_record" | "search_all_tabs" | "matrix_only_diff"
                | "expert_all_memories" | "expert_hidden_settings" | "expert_record_pages"
        );
        assert_eq!(r["prefs"][name], json!(def_val), "response prefs[{name}]");
    }

    // Desktop-only & non-display preferences must stay untouched.
    assert!(app.prefs.expert);
    assert!(!app.prefs.expert_mode_copies);
    assert!(!app.prefs.expert_tech_details);
    assert!(!app.prefs.expert_unlock_edits);
    assert!(app.prefs.allow_unobserved && app.prefs.allow_raw_edits);
    assert!(!app.prefs.backup_on_save && app.prefs.reopen_last);
    assert_eq!(app.prefs.theme, "dracula");
    assert_eq!(app.prefs.zoom, 1.3);
    assert_eq!(app.prefs.density, 2);
    assert_eq!(app.prefs.detail_width, Some(470.0));
    assert_eq!(app.prefs.recent, vec!["/tmp/A.DAT"]);
    assert_eq!(app.prefs.camera_ip, "192.0.2.10");
    assert_eq!(app.prefs.web_port, Some(9123));
}

#[test]
fn web_all_settings_lists_all_tabs_and_matches_state_counts() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    let s = ask(&mut app, "state", json!({ "target": 0 }));
    let sum_count: u64 = s["tab_info"].as_array().unwrap().iter().filter_map(|t| t["count"].as_u64()).sum();
    let sum_edited: u64 = s["tab_info"].as_array().unwrap().iter().filter_map(|t| t["edited"].as_u64()).sum();
    assert_eq!(s["all_settings"]["count"].as_u64(), Some(sum_count));
    assert_eq!(s["all_settings"]["edited"].as_u64(), Some(sum_edited));

    let j = ask(&mut app, "all_settings", json!({ "target": 0 }));
    let groups = j["groups"].as_array().expect("all_settings returns groups array");
    assert!(!groups.is_empty());
    let tabs_seen: std::collections::BTreeSet<&str> = groups
        .iter()
        .filter_map(|g| g["menu_tab"].as_str())
        .collect();
    assert!(tabs_seen.len() >= 2, "all_settings spans multiple tabs: {tabs_seen:?}");
    for g in groups {
        assert!(g["tab_color"].is_string(), "group carries tab_color: {g}");
        assert!(g["rows"].as_array().is_some_and(|r| !r.is_empty()), "non-empty rows in {g}");
    }
}

#[test]
fn web_draft_definition_status_and_rev() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample_by_camera_now("ILCE-1M2", "4.00");
    app.prefs.expert = false;
    let (s, _) = crate::write::safety_tests::changeable(&app);
    app.schema.provenance = Some(camset_editor::schema::Provenance {
        evidence_tier: "unverified".into(),
        ..Default::default()
    });
    for x in &mut app.schema.settings {
        if let Some(p) = &mut x.proved {
            p.evidence_tier = Some("unverified".into());
        }
    }
    app.schema_gen += 1;

    let rev_locked = app.web_rev();
    let f0 = ask(&mut app, "state", json!({}))["file"].clone();
    assert_eq!((&f0["edit_draft"], &f0["draft_editing"], &f0["unlock"]["kind"], &f0["badge"]["kind"]), (&json!(true), &json!(false), &json!("draft"), &json!("warn")));
    assert!(f0["badge"]["text"].as_str().is_some_and(|t| t.contains("draft firmware")), "{}", f0["badge"]);

    assert_eq!(answer(&mut app, "edit_draft", json!({})).status, 200);
    assert_ne!(app.web_rev(), rev_locked, "toggling draft_ok must bump web_rev");
    let f1 = ask(&mut app, "state", json!({}))["file"].clone();
    assert_eq!((&f1["edit_draft"], &f1["draft_editing"], &f1["unlock"]), (&json!(false), &json!(true), &Value::Null));

    // Compare Web JSON exposes locked state per side (A unlocked, B locked), and `edit_draft` can unlock B.
    let b = app.doc.as_ref().unwrap().original.clone();
    app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
    let j = ask(&mut app, "compare", json!({ "cols": [["a", 0], ["b", 0]], "q": s.name, "diff_filter": "all" }));
    let row = j["rows"].as_array().unwrap().iter().find(|r| r["key"] == s.key.as_str()).expect("row");
    assert_ne!(row["cells"][0]["locked"], json!(true), "A cell unlocked when draft_ok = true: {row}");
    assert_eq!(row["cells"][1]["locked"], json!(true), "B cell stays locked when B.draft_ok = false: {row}");
    assert_eq!(answer(&mut app, "edit_draft", json!({ "src": "b" })).status, 200);
    let j2 = ask(&mut app, "compare", json!({ "cols": [["a", 0], ["b", 0]], "q": s.name, "diff_filter": "all" }));
    let row2 = j2["rows"].as_array().unwrap().iter().find(|r| r["key"] == s.key.as_str()).expect("row");
    assert_ne!(row2["cells"][1]["locked"], json!(true), "B cell unlocked after Web edit_draft for b: {row2}");
}

#[test]
fn web_activate_targets_compare_file_b_and_view_only_preserves_status() {
    let (mut app, dir, user) = crate::test_support::sample_app("web_cmp_b_act", Some(crate::test_support::grey_stub));
    let put_a = |app: &mut App, id: u16, v: i64| {
        app.doc.as_mut().unwrap().edited.sections[0].get_mut(id).unwrap().put(None, v).unwrap();
    };
    put_a(&mut app, 0x13bf, 0);
    put_a(&mut app, 584, 2);
    let mut b = app.doc.as_ref().unwrap().original.clone();
    b.sections[0].get_mut(0x13bf).unwrap().put(None, 0).unwrap();
    b.sections[0].get_mut(584).unwrap().put(None, 2).unwrap();
    app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));

    assert_eq!(answer(&mut app, "activate", json!({
        "target": 0, "key": "global:0x02ff", "menu": "S&Q", "src": "base", "col": ["base", 0, null]
    })).status, 409);

    let res_b = answer(&mut app, "activate", json!({
        "target": 0, "key": "global:0x02ff", "menu": "S&Q", "src": "b", "col": ["b", 0, null]
    }));
    assert_eq!(res_b.status, 200, "{}", String::from_utf8_lossy(&res_b.body));
    assert_eq!(app.compare.as_ref().unwrap().value(0, (584, None)), Some(4));
    assert_eq!(app.doc.as_ref().unwrap().value(0, (584, None)), Some(2));

    app.schema.provenance = Some(camset_editor::schema::Provenance {
        evidence_tier: "unverified".into(),
        ..Default::default()
    });
    for x in &mut app.schema.settings {
        if let Some(p) = &mut x.proved {
            p.evidence_tier = Some("unverified".into());
        }
    }
    app.schema_gen += 1;
    app.status = "Prior status".into();
    let ro = answer(&mut app, "activate", json!({ "target": 0, "key": "global:0x02ff", "menu": "S&Q" }));
    assert_eq!(ro.status, 409);
    let err = body(&ro)["error"].as_str().unwrap_or("").to_string();
    assert!(err.starts_with("View only"), "unexpected error: {err}");
    assert_eq!(app.status, err);
    crate::test_support::done(&dir, &user);
}

#[test]
fn movie_menu_per_mode_copies_evaluate_and_activate_movie_copy_blocker() {
    let (mut app, dir, user) = crate::test_support::sample_app("web_mode_copy_grey", None);
    crate::copies_tests::as_opened(&mut app, |c| {
        c.sections[0].get_mut(0x13bf).unwrap().put(None, 0).unwrap();
        c.sections[0].get_mut(0x052b).unwrap().put(Some(0), 1).unwrap();
        c.sections[0].get_mut(0x0557).unwrap().put(Some(0), 11).unwrap();
    });

    let linked_movie = app.web_linked_in(0, Some("Movie"), "global:0x05af[0]").unwrap();
    let row_movie = app.web_row_in(0, Some("Movie"), &linked_movie);
    assert!(row_movie["inactive"]["text"].as_str().is_some_and(|t| t.contains("Gamma")), "movie row should inherit grey: {row_movie}");

    let linked_still = app.web_linked_in(0, Some("Still"), "global:0x05af[0]").unwrap();
    let row_still = app.web_row_in(0, Some("Still"), &linked_still);
    assert!(row_still["inactive"].is_null(), "still menu sees Stills Gamma (not grey): {row_still}");

    let act = answer(&mut app, "activate", json!({
        "target": 0, "key": row_movie["key"].as_str().unwrap(), "menu": "Movie"
    }));
    assert_eq!(act.status, 200, "{}", String::from_utf8_lossy(&act.body));
    assert_eq!(app.doc.as_ref().unwrap().value(0, (0x0557, Some(0))), Some(0));
    assert_eq!(app.doc.as_ref().unwrap().value(0, (0x052b, Some(0))), Some(1));

    let set_res = ask(&mut app, "set", json!({
        "target": 0, "key": "global:0x0557[0]", "value": 11, "menu": "Movie"
    }));
    let refreshed = set_res["rows"].as_array().unwrap().iter()
        .find(|r| r["key"] == row_movie["key"])
        .expect("Black Gamma Level (movie) refreshed when Gamma (movie) changes");
    assert!(refreshed["inactive"]["text"].as_str().is_some_and(|t| t.contains("Gamma")));
    crate::test_support::done(&dir, &user);
}

#[test]
fn activate_blocked_why_and_best_conjunct_selection() {
    let mut app = App::new(vec![], Prefs::default());
    ask_upload(&mut app, "open", &crate::write::safety_tests::with_video_system(0).to_bytes(), "ntsc_act.DAT");
    for s in app.schema.settings.iter_mut().filter(|s| s.key == "global:0x02ff") {
        s.inactive_when = None;
        s.inactive_if = None;
        s.option_inactive.clear();
        s.inactive_rules = vec![
            serde_json::from_value(json!({
                "all": [
                    { "record": 584, "name": "S&Q Frame Rate", "values": [2], "unlock": 5, "unlock_label": "50fps" },
                    { "record": 1180, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off" }
                ],
                "family": ["S&Q"]
            })).unwrap(),
            serde_json::from_value(json!({
                "all": [
                    { "record": 584, "name": "S&Q Frame Rate", "values": [2], "unlock": 5, "unlock_label": "50fps" }
                ],
                "family": ["S&Q"]
            })).unwrap(),
        ];
    }
    app.schema_gen += 1;
    crate::copies_tests::as_opened(&mut app, |c| {
        c.sections[0].get_mut(0x13bf).unwrap().put(None, 0).unwrap();
        c.sections[0].get_mut(584).unwrap().put(None, 2).unwrap();
        c.sections[0].get_mut(1180).unwrap().put(None, 0).unwrap();
    });

    let tab = ask(&mut app, "tab", json!({ "target": 0, "tab": "Shooting", "menu": "S&Q" }));
    let z = tab["groups"].as_array().unwrap().iter()
        .flat_map(|g| g["rows"].as_array().unwrap().iter())
        .find(|r| r["key"] == "global:0x02ff").cloned().unwrap();
    assert_eq!(z["inactive"]["unlock"], "Activate (set HDMI Info. Display to Off)");
    assert!(z["inactive"]["unlock_why"].is_null());
    assert!(z["inactive_extra"][0]["unlock_why"].as_str().is_some_and(|w| w.contains("PAL")), "{}", z["inactive_extra"]);

    let res = answer(&mut app, "activate", json!({ "target": 0, "key": "global:0x02ff", "menu": "S&Q", "clause": 1 }));
    assert_eq!(res.status, 409);
    assert!(body(&res)["error"].as_str().unwrap_or("").contains("PAL"));
}

#[test]
fn web_activate_stale_clause_does_not_fall_back_to_clause_zero() {
    let (mut app, dir, user) = crate::test_support::sample_app("web_stale_clause", Some(crate::test_support::grey_stub));
    for s in app.schema.settings.iter_mut().filter(|s| s.key == "global:0x02ff") {
        s.inactive_when = serde_json::from_value(json!({
            "record": 1180, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off"
        })).unwrap();
    }
    app.schema_gen += 1;
    crate::copies_tests::as_opened(&mut app, |c| {
        c.sections[0].get_mut(0x13bf).unwrap().put(None, 0).unwrap();
        c.sections[0].get_mut(1180).unwrap().put(None, 0).unwrap();
        c.sections[0].get_mut(584).unwrap().put(None, 4).unwrap();
    });

    let stale = answer(&mut app, "activate", json!({ "target": 0, "key": "global:0x02ff", "menu": "S&Q", "clause": 1 }));
    assert_eq!(stale.status, 409);
    assert_eq!(app.doc.as_ref().unwrap().value(0, (1180, None)), Some(0));
    crate::test_support::done(&dir, &user);
}

#[test]
fn web_wave1_compare_mode_cell_set_memories_and_primary_guards() {
    use camset_editor::camset::{Record, Section};
    use camset_editor::ftpset::FtpSource;

    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    app.prefs.expert = true;

    // 1. Memories API includes area == "set" (e.g. set:0x0b8d).
    let mem = ask(&mut app, "memories", json!({ "only_diff": false }));
    let has_set_area = mem["groups"].as_array().unwrap().iter()
        .flat_map(|g| g["rows"].as_array().unwrap())
        .any(|r| r["key"] == "set:0x0b8d");
    assert!(has_set_area, "expected set:0x0b8d in web memories");

    // 2. compare_cell and web_set respect col[2] mode copy on File B (outside Expert mode_copies), and File B cells carry copy_note.
    app.prefs.expert = false;
    let (b_bytes, _, _) = changed_sample(&app);
    ask_upload(&mut app, "open_b", &b_bytes, "wave1_B.DAT");
    let b_mode = app.set_mode_in(Src::B, 0);
    let (copy_key, mode_name) = app.schema.settings.iter().find_map(|s| {
        if !(s.area == "global" && s.scalar && s.text.is_none() && !s.copies.is_empty() && s.offered(false).len() >= 2 && !app.locked(s, 0)) {
            return None;
        }
        let m = app.menus().iter().find(|m| {
            !b_mode.as_ref().is_some_and(|bm| m.modes.contains(bm))
                && app.copy_for_menu(s, &m.name).is_some_and(|c| c.key != s.key && !app.locked(c, 0) && c.offered(false).len() >= 2)
        })?;
        Some((s.key.clone(), m.name.clone()))
    }).expect("setting with unlocked distinct non-saved per-menu copy");
    let mode_cell = ask(&mut app, "compare_cell", json!({ "target": 0, "key": copy_key, "src": "b", "mode": mode_name }));
    let mode_row_key = mode_cell["row"]["key"].as_str().unwrap().to_string();
    assert_ne!(mode_row_key, copy_key, "compare_cell resolves mode copy");
    let mode_cur = mode_cell["row"]["value"].as_i64().unwrap();
    let mode_alt = mode_cell["row"]["options"].as_array().unwrap().iter()
        .filter_map(|o| o[0].as_i64())
        .find(|&v| v != mode_cur).unwrap();
    let set_mode_b = ask(&mut app, "set", json!({ "target": 0, "key": mode_row_key, "value": mode_alt, "col": ["b", 0, mode_name] }));
    assert_eq!(set_mode_b["row"]["value"], json!(mode_alt));
    app.prefs.expert = true;

    // File B cell in compare JSON includes copy_note in `why` when a copy rule applies.
    let cmp_b = ask(&mut app, "compare", json!({ "cols": [["a", 0], ["b", 0]], "diff_filter": "all" }));
    let mode_s = app.schema.settings.iter().find(|s| s.key == mode_row_key).unwrap().clone();
    let expected_note = app.copy_note_bound_for(Src::B, &mode_s, 0, &Bind::Menu).expect("File B copy_note_bound_for").0;
    let b_why = cmp_b["rows"].as_array().unwrap().iter()
        .find(|r| r["key"] == mode_row_key)
        .and_then(|r| r["cells"][1]["why"].as_str())
        .expect("File B cell exposes copy_note in why");
    assert!(b_why.contains(&expected_note), "{b_why:?} missing {expected_note:?}");

    // 3. raw_set pre-check refuses out-of-range without leaving an undo entry.
    app.allow_raw_edits = true;
    app.undo.clear();
    let unm_id = app.doc.as_ref().unwrap().edited.sections[0].records().iter()
        .find(|r| r.elem_size == 1 && r.count == 1 && app.schema.find(false, r.id).is_none())
        .unwrap().id;
    assert_eq!(answer(&mut app, "raw_set", json!({ "target": 0, "id": unm_id, "value": 999_999 })).status, 400);
    assert!(app.undo.is_empty());

    // 4. ftp_set returns 409 on read-only EncryptedBlob record.
    let mut ftp_set = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
    ftp_set.sections = vec![Section::new(vec![
        Record { id: 0x0b98, elem_size: 17, count: 1, value: vec![0; 17].into() },
        Record { id: 0x0ba1, elem_size: 257, count: 1, value: vec![0xaa; 257].into() },
        Record { id: 0x16f9, elem_size: 257, count: 1, value: vec![0xbb; 257].into() },
    ])];
    app.open_ftp_plain_bytes(PathBuf::from("FTPSET.DAT"), &ftp_set.to_bytes(), FtpSource::Disk).unwrap();
    assert_eq!(answer(&mut app, "ftp_set", json!({ "server": 0, "record": 0x0ba1, "slot": 0, "text": "x" })).status, 409);

    // 5. activate routes through web_untick_apply and returns {"ask": ...} when activating unticks a keeps_apart switch.
    let mut act_app = App::new(vec![], Prefs::default());
    act_app.open_sample();
    let (sw, apart_v, untick_v, fam_key) = act_app.schema.settings.iter().find_map(|s| {
        if !(s.area == "global" && s.scalar && !act_app.locked(s, 0)) { return None; }
        let k = s.keeps_apart.iter().find(|k| k.untick_sets.is_some() && !k.apart.is_empty())?;
        Some((s.clone(), k.apart[0], k.untick_sets.unwrap(), k.setting.clone()))
    }).expect("keeps_apart switch with untick_sets");
    let fam_s = act_app.schema.settings.iter().find(|s| s.key == fam_key).unwrap().clone();
    let fam_diff = fam_s.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != untick_v).unwrap();
    crate::copies_tests::as_opened(&mut act_app, |c| {
        c.sections[0].get_mut(sw.id).unwrap().put(sw.index, apart_v).unwrap();
        c.sections[0].get_mut(fam_s.id).unwrap().put(fam_s.index, fam_diff).unwrap();
    });
    let blocked_key = act_app.schema.settings.iter().find(|s| {
        s.area == "global" && s.scalar && s.key != sw.key && !act_app.locked(s, 0)
            && act_app.schema.settings.iter().all(|x| !x.copy_of.as_deref().is_some_and(|k| k == s.key))
    }).unwrap().key.clone();
    for s in act_app.schema.settings.iter_mut().filter(|s| s.key == blocked_key) {
        s.inactive_when = serde_json::from_value(json!({
            "record": sw.id, "index": sw.index, "name": sw.name, "values": [apart_v], "unlock": untick_v, "unlock_label": "Off"
        })).unwrap();
    }
    act_app.schema_gen += 1;
    let rep = ask(&mut act_app, "activate", json!({ "target": 0, "key": blocked_key }));
    assert!(rep.get("ask").is_some(), "activate on keeps_apart switch must prompt with untick ask: {rep}");
}

#[test]
fn web_wave2_ftp_peer_gate_throttling_col_cap_and_stale_request_skip() {
    use camset_editor::ftpset::encrypt_case;

    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();

    // Simulate LAN web listener active (`everyone: true`).
    let server = crate::web::server::WebServer::start_with(
        0,
        crate::web::server::WebBind::Addr(std::net::IpAddr::from([0, 0, 0, 0])),
        "ABCD-EFGH",
        egui::Context::default(),
    )
    .unwrap();
    app.web = Some(server);

    let dat = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
    let enc = encrypt_case(dat, "right_pw").unwrap();
    let mut remote_open = WebRequest {
        name: "open".into(),
        file_name: "FTPSET.DAT".into(),
        discard: false,
        body: enc.clone(),
        temp_upload: None,
        peer: "192.168.1.50".into(),
        reply: std::sync::mpsc::channel().0,
        deadline: std::time::Instant::now() + std::time::Duration::from_secs(5),
        abandoned: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    let remote_reply = app.web_try_ftp_open(&remote_open).unwrap();
    assert_eq!(remote_reply.status, 403);
    assert_eq!(app.web_answer_ftp("ftp_state", "192.168.1.50", &json!({}), "test").status, 403);

    // A2: plain-HTTP non-loopback client cannot self-enable `web_allow_ftp` or submit `camera_login`.
    assert_eq!(app.web_set_pref("web_allow_ftp", &json!(true), "192.0.2.50").unwrap_err().0, 403);
    let remote_login_req = WebRequest {
        name: "camera_login".into(),
        file_name: String::new(),
        discard: false,
        body: json!({ "user": "remote_u", "password": "remote_p" }).to_string().into_bytes(),
        temp_upload: None,
        peer: "192.0.2.50".into(),
        reply: std::sync::mpsc::channel().0,
        deadline: std::time::Instant::now() + std::time::Duration::from_secs(5),
        abandoned: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    let remote_login_reply = app.web_answer(&remote_login_req);
    assert_eq!(remote_login_reply.status, 403);
    assert!(app.link_ui.net_user.is_empty() && app.link_ui.net_pass.is_empty());

    // State reports per-peer FTP availability cleanly so the Web UI can grey out FTP items without firing 403s.
    let remote_state_req = WebRequest {
        name: "state".into(),
        file_name: String::new(),
        discard: false,
        body: vec![],
        temp_upload: None,
        peer: "192.0.2.50".into(),
        reply: std::sync::mpsc::channel().0,
        deadline: std::time::Instant::now() + std::time::Duration::from_secs(5),
        abandoned: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    let remote_state_reply = app.web_answer(&remote_state_req);
    assert_eq!(remote_state_reply.status, 200);
    let remote_state: Value = serde_json::from_slice(&remote_state_reply.body).unwrap();
    assert_eq!(remote_state["ftp_allowed"], json!(false));
    assert_eq!(remote_state["ftp_disabled_why"].as_str(), Some(crate::web::ftp::WEB_FTP_IN_DESKTOP));
    assert!(remote_state["ftp"].is_null());

    // Explicit desktop opt-in allows non-loopback peers on a trusted LAN.
    app.prefs.web_allow_ftp = true;
    let opted_in_state: Value = serde_json::from_slice(&app.web_answer(&remote_state_req).body).unwrap();
    assert_eq!(opted_in_state["ftp_allowed"], json!(true));
    assert!(opted_in_state["ftp_disabled_why"].is_null());
    assert_eq!(app.web_try_ftp_open(&remote_open).unwrap().status, 200);
    assert_eq!(app.web_answer_ftp("ftp_state", "192.0.2.50", &json!({}), "test").status, 200);
    app.prefs.web_allow_ftp = false;

    // HTTPS (TLS) automatically allows FTP over non-loopback connections even when `web_allow_ftp` is false.
    let tls_srv = crate::web::server::WebServer::start_with_options(
        0,
        crate::web::server::WebBind::Addr(std::net::IpAddr::from([0, 0, 0, 0])),
        crate::web::WebTlsMode::SelfSigned,
        false,
        "ABCD-EFGH",
        egui::Context::default(),
    )
    .unwrap();
    let plain_srv = app.web.replace(tls_srv);
    let tls_state: Value = serde_json::from_slice(&app.web_answer(&remote_state_req).body).unwrap();
    assert_eq!(tls_state["ftp_allowed"], json!(true));
    assert_eq!(app.web_answer_ftp("ftp_state", "192.0.2.50", &json!({}), "test").status, 200);
    app.web = plain_srv;

    // Loopback peer is allowed even when `everyone` is true.
    let local_state_req = WebRequest {
        name: "state".into(),
        file_name: String::new(),
        discard: false,
        body: vec![],
        temp_upload: None,
        peer: "127.0.0.1".into(),
        reply: std::sync::mpsc::channel().0,
        deadline: std::time::Instant::now() + std::time::Duration::from_secs(5),
        abandoned: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    let local_state_reply = app.web_answer(&local_state_req);
    assert_eq!(local_state_reply.status, 200);
    let local_state: Value = serde_json::from_slice(&local_state_reply.body).unwrap();
    assert_eq!(local_state["ftp_allowed"], json!(true));
    assert!(local_state["ftp_disabled_why"].is_null());

    remote_open.peer = "127.0.0.1".into();
    let local_reply = app.web_try_ftp_open(&remote_open).unwrap();
    assert_eq!(local_reply.status, 200);

    // 5 wrong unlock attempts trigger 429 cooldown.
    for _ in 0..5 {
        assert_eq!(app.web_answer_ftp("ftp_unlock", "127.0.0.1", &json!({ "password": "wrong" }), "test").status, 400);
    }
    assert_eq!(app.web_answer_ftp("ftp_unlock", "127.0.0.1", &json!({ "password": "wrong" }), "test").status, 429);

    // `compare` rejects excessive column lists with 400 and deduplicates valid column specs.
    let too_many_cols: Vec<Value> = (0..100).map(|i| json!(["a", i])).collect();
    let cmp_err = answer(&mut app, "compare", json!({ "cols": too_many_cols, "diff_filter": "all" }));
    assert_eq!(cmp_err.status, 400);
    let dup_cols: Vec<Value> = (0..64).map(|_| json!(["a", 0])).collect();
    let cmp = ask(&mut app, "compare", json!({ "cols": dup_cols, "diff_filter": "all" }));
    assert_eq!(cmp["cols"].as_array().unwrap().len(), 1);

    // Stale WebRequest is skipped by web_poll without panicking.
    let (rtx, rrx) = std::sync::mpsc::channel();
    let stale_req = WebRequest {
        name: "state".into(),
        file_name: String::new(),
        discard: false,
        body: vec![],
        temp_upload: None,
        peer: "127.0.0.1".into(),
        reply: rtx,
        deadline: std::time::Instant::now() - std::time::Duration::from_secs(1),
        abandoned: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    assert!(stale_req.is_stale());
    let (tx, rx) = std::sync::mpsc::sync_channel(4);
    if let Some(w) = app.web.as_mut() {
        w.requests = rx;
    }
    tx.send(stale_req).unwrap();
    app.web_poll(&egui::Context::default());
    assert!(rrx.try_recv().is_err(), "stale request should be dropped without answering");
}

#[test]
fn web_wave3_three_tier_samples_describe_support_and_mixed_unlock() {
    let mut app = App::new(vec![], Prefs::default());
    let (verified, mixed, draft) = app.sample_groups_by_tier();
    // Keep the fleet size check while allowing a camera to gain proofs.
    let counts = (verified.len(), mixed.len(), draft.len());
    assert_eq!(counts, app.defs.support_tier_counts());
    assert!(app.defs.list.len() >= 16);
    assert_eq!(counts.0 + counts.1 + counts.2, app.defs.list.len());
    let draft_sample = draft.first().expect("a draft sample");

    // Verified definition: describe_support is false
    app.open_sample_by_camera_now("ILCE-1M2", "4.00");
    let st_v = ask(&mut app, "state", json!({}));
    assert_eq!(st_v["file"]["badge"]["describe_support"], json!(false));

    // Partly verified (mixed) definition with Draft rows: describe_support is false and web_unlock_info sets mixed = true
    app.open_sample_by_camera_now("ILCE-7RM5", "4.00");
    let mixed_prov = app.schema.provenance.clone();
    let st_m = ask(&mut app, "state", json!({}));
    assert_eq!(st_m["file"]["badge"]["describe_support"], json!(false));
    let info_m = app.web_unlock_info(app.doc.as_ref().unwrap()).expect("mixed unlock info present");
    assert_eq!(info_m["mixed"], json!(true));

    // Partial camera-only definition (`evidence_tier = "mixed"`, 0 unverified Draft rows):
    // badge says `partly verified` without offering `"Edit draft anyway…"` (`web_unlock_info == None`).
    app.open_sample_by_camera_now("ILCE-1M2", "4.00");
    app.schema.provenance = mixed_prov;
    assert!(app.schema.is_mixed_draft() && !app.schema.has_unverified_draft());
    assert!(app.web_unlock_info(app.doc.as_ref().unwrap()).is_none(), "partial no-Draft definition has no unverified rows to unlock");
    let st_p = ask(&mut app, "state", json!({}));
    assert!(st_p["file"]["badge"]["text"].as_str().unwrap().contains("partly verified"));
    assert!(!st_p["file"]["badge"]["tip"].as_str().unwrap().contains("Edit draft anyway"));

    // Unverified Draft definition: describe_support is false (known layout) and web_unlock_info sets mixed = false
    app.open_sample_by_camera_now(&draft_sample.model, &draft_sample.firmware);
    let st_d = ask(&mut app, "state", json!({}));
    assert_eq!(st_d["file"]["badge"]["describe_support"], json!(false));
    let info_d = app.web_unlock_info(app.doc.as_ref().unwrap()).expect("draft unlock info present");
    assert_eq!(info_d["mixed"], json!(false));

    // Foreign/unrecognized layout: describe_support is true
    let mut foreign = crate::camera::job::test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
    let name = b"ILCE-0X0";
    foreign.header[5..0x15].fill(0);
    foreign.header[5..5 + name.len()].copy_from_slice(name);
    let tmp_f = std::env::temp_dir().join(format!("w3_web_foreign_{}.DAT", std::process::id()));
    std::fs::write(&tmp_f, foreign.to_bytes()).unwrap();
    app.open(tmp_f.clone());
    let st_f = ask(&mut app, "state", json!({}));
    assert_eq!(st_f["file"]["badge"]["describe_support"], json!(true));
    let _ = std::fs::remove_file(&tmp_f);
}

#[test]
fn web_wave4_contract_fixes() {
    let mut app = App::new(vec![], Prefs::default());

    // 1. `state.file` exposes `can_save` and `send_blocked`; `camera_cards.known` exposes `ip`;
    //    `compare.b` exposes `issues` and sample-derived `sample_words` even from a saved disk file.
    app.prefs.cameras.push(crate::KnownCamera {
        name: "Studio".into(),
        model: "ILCE-1M2".into(),
        serial: String::new(),
        mac: "00:00:5e:00:53:11".into(),
        macs: Vec::new(),
        link: "network".into(),
        ip: "192.0.2.50".into(),
        last_seen: "20261213_100000".into(),
    });
    app.open_sample_by_camera_now("ILCE-1M2", "4.00");
    let st_a = ask(&mut app, "state", json!({}));
    assert_eq!(st_a["file"]["can_save"], json!(false));
    assert!(st_a["file"]["send_blocked"].as_str().is_some_and(|w| !w.is_empty()));
    let edit_s = app.schema.settings.iter().find(|s| {
        s.area == "global" && s.scalar && s.text.is_none() && s.copies.is_empty() && !app.locked(s, 0) && s.offered(false).len() >= 2
            && app.shape_ok_in(s, 0)
    }).unwrap().clone();
    let cur_v = app.doc.as_ref().unwrap().value(0, edit_s.slot()).unwrap();
    let alt_v = edit_s.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != cur_v).unwrap();
    ask(&mut app, "set", json!({ "target": 0, "key": edit_s.key, "value": alt_v }));
    let st_a_edited = ask(&mut app, "state", json!({}));
    assert_eq!(st_a_edited["file"]["can_save"], json!(true));
    let cards = ask(&mut app, "camera_cards", json!({}));
    assert_eq!(cards["camera"]["known"][0]["ip"], json!("192.0.2.50"));

    // Open sample bytes via `open_b` as if from disk -> `defs.is_sample` still flags `sample_words`, and `issues` is present.
    ask_upload(&mut app, "open_b", include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT"), "reopened_sample.DAT");
    let st_ab = ask(&mut app, "state", json!({}));
    assert_eq!(st_ab["compare"]["b"]["issues"], json!(0));
    assert_eq!(st_ab["compare"]["b"]["sample_words"], json!(SAMPLE_NOT_FOR_A_CAMERA));

    // Close A while B stays open -> `web_compare` `dial` reflects B's sections.
    ask(&mut app, "close_a", json!({ "discard": true }));
    let cmp_b_only = ask(&mut app, "compare", json!({ "cols": [["b", 0], ["b", 1]], "diff_filter": "all" }));
    assert!(!cmp_b_only["dial"].as_array().unwrap().is_empty());

    // 2. Dial-less camera with Memory Presets keeps primary targets `true` in flat-list and Expert modes.
    app.open_sample_by_camera_now("ILME-FX3", "7.02");
    app.prefs.flat_list = true;
    app.prefs.expert = true;
    app.prefs.expert_all_memories = true;
    let st_fx3 = ask(&mut app, "state", json!({}));
    let targets = st_fx3["targets"].as_array().unwrap();
    let mem1 = targets.iter().find(|t| t[0] == json!(1)).expect("Memory 1 target");
    assert_eq!(mem1[2], json!(true), "dial-less Memory Preset stays primary button: {targets:?}");

    // 3. `compare` `share_switch` includes `separate_val` and `shared_val`.
    app.prefs.flat_list = false;
    app.open_sample_by_camera_now("ILCE-1M2", "4.00");
    let modes: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
    if modes.len() >= 2 {
        let cols: Vec<Value> = modes.iter().map(|m| json!(["a", 0, m])).collect();
        let lm = ask(&mut app, "compare", json!({ "cols": cols, "diff_filter": "all" }));
        let sw_row = lm["rows"].as_array().unwrap().iter().find(|r| !r["share_switch"].is_null());
        if let Some(r) = sw_row {
            let sw = &r["share_switch"];
            assert!(sw.get("separate_val").is_some() && sw.get("shared_val").is_some(), "{sw}");
        }
    }

    // 4. `compare_cell` and `set` for a mode-pinned column use `mode_record_in` (`Bind::Set(saved_mode)`),
    //    so when section 0 is saved in Movie mode, the Movie column resolves to the main record instead of Stills' Movie copy.
    app.prefs.expert = false;
    app.prefs.expert_mode_copies = false;
    let (main_s, movie_copy, movie_menu) = app.schema.settings.iter().find_map(|s| {
        if !(s.area == "global" && s.scalar && s.text.is_none() && !s.copies.is_empty() && !app.locked(s, 0) && s.offered(false).len() >= 2) {
            return None;
        }
        let m = app.menus().iter().find(|m| {
            m.modes.iter().any(|x| x == "Movie")
                && app.copy_for_menu(s, &m.name).is_some_and(|c| c.key != s.key && !app.locked(c, 0))
        })?;
        let c = app.copy_for_menu(s, &m.name)?;
        Some((s.clone(), c.clone(), m.name.clone()))
    }).expect("main setting with Movie copy");
    if let Some((rec_s, mv_val)) = app.schema.camera.live_mode.as_ref().and_then(|lm| {
        let s = app.schema.settings.iter().find(|s| s.key == lm.key)?.clone();
        let mv = lm.modes.iter().find(|(_, label)| **label == "Movie").and_then(|(v, _)| v.parse::<i64>().ok())?;
        Some((s, mv))
    }) {
        crate::copies_tests::as_opened(&mut app, |c| {
            c.sections[0].get_mut(rec_s.id).unwrap().put(rec_s.index, mv_val).unwrap();
        });
        assert_eq!(app.set_mode_in(Src::A, 0).as_deref(), Some("Movie"));
        let cell = ask(&mut app, "compare_cell", json!({ "target": 0, "key": main_s.key, "mode": movie_menu }));
        assert_eq!(cell["row"]["key"], json!(main_s.key), "Movie saved file shows main key in Movie column, not {}", movie_copy.key);
        let cur = cell["row"]["value"].as_i64().unwrap();
        let alt = main_s.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != cur).unwrap();
        let edited = ask(&mut app, "set", json!({ "target": 0, "key": main_s.key, "value": alt, "col": ["a", 0, movie_menu] }));
        assert_eq!(edited["row"]["key"], json!(main_s.key));
        assert_eq!(edited["row"]["value"], json!(alt));
    }
}

#[test]
fn web_group3_revert_close_reload_ftp_lifecycle_and_camera_guards() {
    use camset_editor::camset::{Record, Section};
    use camset_editor::ftpset::{decrypt_case, encrypt_case};

    let mut app = App::new(vec![], Prefs::default());

    // 1. reload_schemas returns ok and loaded definition count.
    let reloaded = ask(&mut app, "reload_schemas", json!({}));
    assert_eq!(reloaded["ok"], json!(true));
    assert!(app.defs.list.len() >= 16);
    assert_eq!(reloaded["n"], json!(app.defs.list.len()));

    // 2. revert_all on closed A/B returns 409; view-only foreign file returns 409; unlocked A and B reset edits to 0.
    assert_eq!(answer(&mut app, "revert_all", json!({ "src": "a" })).status, 409);
    assert_eq!(answer(&mut app, "revert_all", json!({ "src": "b" })).status, 409);
    let mut foreign = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
    foreign.header[5..0x15].fill(0);
    foreign.header[5..5 + b"ILCE-0X0".len()].copy_from_slice(b"ILCE-0X0");
    ask_upload(&mut app, "open", &foreign.to_bytes(), "FOREIGN.DAT");
    assert_eq!(answer(&mut app, "revert_all", json!({ "src": "a" })).status, 409);

    app.open_sample_by_camera_now("ILCE-1M2", "4.00");
    let edit_s = app.schema.settings.iter().find(|s| {
        s.area == "global" && s.scalar && s.text.is_none() && s.copies.is_empty() && !app.locked(s, 0) && s.offered(false).len() >= 2
            && app.shape_ok_in(s, 0)
    }).unwrap().clone();
    let cur_a = app.doc.as_ref().unwrap().value(0, edit_s.slot()).unwrap();
    let alt_a = edit_s.offered(false).into_iter().map(|(v, _)| v).find(|&v| v != cur_a).unwrap();
    ask(&mut app, "set", json!({ "target": 0, "key": edit_s.key, "value": alt_a }));
    assert!(ask(&mut app, "state", json!({}))["edits"].as_u64().unwrap() > 0);
    ask(&mut app, "revert_all", json!({ "src": "a" }));
    assert_eq!(ask(&mut app, "state", json!({}))["edits"], json!(0));

    // File B edit -> close_b without discard refuses (409) -> revert_all b resets edits -> close_b with discard succeeds.
    ask_upload(&mut app, "open_b", include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT"), "CMP_B.DAT");
    ask(&mut app, "set", json!({ "src": "b", "target": 0, "key": edit_s.key, "value": alt_a }));
    assert_eq!(answer(&mut app, "close_b", json!({})).status, 409);
    ask(&mut app, "revert_all", json!({ "src": "b" }));
    assert_eq!(ask(&mut app, "state", json!({}))["compare"]["b"]["changes"], json!(0));
    ask(&mut app, "set", json!({ "src": "b", "target": 0, "key": edit_s.key, "value": alt_a }));
    assert_eq!(ask(&mut app, "close_b", json!({ "discard": true }))["ok"], json!(true));
    assert!(ask(&mut app, "state", json!({}))["compare"]["b"].is_null());

    // 3. Full encrypted CASE lifecycle: open -> ftp_unlock_cancel (clears pending) -> re-open -> ftp_unlock ->
    //    ftp_set -> ftp_revert_all -> ftp_download (decrypts cleanly) -> ftp_close.
    let mut ftp_set = test_parse(include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
    ftp_set.sections = vec![Section::new(vec![
        Record { id: 0x0b98, elem_size: 17, count: 2, value: vec![0; 34].into() },
        Record { id: 0x0ba1, elem_size: 257, count: 2, value: vec![0xaa; 514].into() },
    ])];
    let enc_case = encrypt_case(&ftp_set.to_bytes(), "InitialPass!").unwrap();

    let locked_reply = ask_upload(&mut app, "open", &enc_case, "FTPSET.DAT");
    assert_eq!(locked_reply["ftp_locked"], json!(true));
    assert_eq!(locked_reply["name"], json!("FTPSET.DAT"));
    ask(&mut app, "ftp_unlock_cancel", json!({}));
    assert!(app.ftp.web_ftp_pending.is_none());
    assert_eq!(answer(&mut app, "ftp_unlock", json!({ "password": "InitialPass!" })).status, 409);

    ask_upload(&mut app, "open", &enc_case, "FTPSET.DAT");
    let unlocked = ask(&mut app, "ftp_unlock", json!({ "password": "InitialPass!" }));
    assert_eq!(unlocked["ok"], json!(true));
    assert_eq!(unlocked["ftp"]["edits"], json!(0));

    let after_set = ask(&mut app, "ftp_set", json!({ "server": 0, "record": 0x0b98, "slot": 1, "text": "Studio2" }));
    assert_eq!(after_set["ftp"]["edits"], json!(1));
    let after_revert = ask(&mut app, "ftp_revert_all", json!({}));
    assert_eq!(after_revert["ftp"]["edits"], json!(0));

    ask(&mut app, "ftp_set", json!({ "server": 0, "record": 0x0b98, "slot": 1, "text": "EditedFTP" }));
    let dl = answer(&mut app, "ftp_download", json!({ "password": "ExportPass#2" }));
    assert_eq!(dl.status, 200);
    assert_eq!(dl.download.as_deref(), Some("FTPSET.DAT"));
    let dec = decrypt_case(&dl.body, "ExportPass#2").unwrap();
    let reparsed = test_parse(&dec).unwrap();
    assert!(reparsed.sections[0].get(0x0b98).unwrap().value[17..].starts_with(b"EditedFTP\0"));

    ask(&mut app, "ftp_close", json!({}));
    assert!(app.ftp.ftp_doc.is_none());
    assert_eq!(answer(&mut app, "ftp_close", json!({})).status, 409);

    // 4. Camera actions without helper return clean errors/reports without leaving read_as_b stuck.
    assert!(app.probe_path().is_none());
    assert_eq!(answer(&mut app, "ftp_read", json!({})).status, 409);

    assert_eq!(ask(&mut app, "read_b", json!({}))["ok"], json!(true));
    assert!(app.link_ui.camera_job.is_none());
    assert!(!app.link_ui.read_as_b, "read_as_b must reset when run_job aborts early");
    assert!(app.link_ui.camera_report.as_ref().is_some_and(|r| r.title.contains("not found")));

    let search = ask(&mut app, "camera_search", json!({}));
    assert_eq!(search["ok"], json!(true));
    assert!(app.link_ui.camera_job.is_none());
    assert!(app.link_ui.camera_report.as_ref().is_some_and(|r| r.title.contains("not found")));
}

#[test]
fn multi_slot_arrays_preset_focus_zoom_orientations_and_video_system() {
    use camset_editor::camset::Record;

    let mut multi_str = Record { id: 0x167c, elem_size: 16, count: 6, value: vec![0; 96].into() };
    multi_str.value[..11].copy_from_slice(b"FE 50mm GM\0");
    multi_str.value[16..26].copy_from_slice(b"FE 85mm\0\0\0");
    assert_eq!(multi_str.slot_text(0).as_deref(), Some("FE 50mm GM"));
    assert_eq!(multi_str.slot_text(1).as_deref(), Some("FE 85mm"));
    assert_eq!(multi_str.slot_text(2), None);
    assert_eq!(multi_str.display_value(), "FE 50mm GM, FE 85mm");

    let mut app = App::new(vec![], Prefs::default());
    app.open_sample_by_camera_now("ILCE-1M2", "4.00");
    app.prefs.expert = false;

    let by_key = |a: &App, k: &str| a.schema.settings.iter().find(|s| s.key == k).unwrap().clone();

    // 1. web_state exposes file.video_system
    let st = ask(&mut app, "state", json!({}));
    assert!(st["file"]["video_system"].is_string(), "state.file.video_system expected: {st}");

    // 2. Recall Custom hold array exposes kind=slots (3 non-expert slots) and supports indexed set
    let hold_s = by_key(&app, "global:0x0c05");
    let linked_hold = app.web_linked(0, &hold_s.key).unwrap();
    let r_hold = app.web_row(0, &linked_hold);
    assert_eq!(r_hold["kind"], json!("slots"), "{r_hold}");
    assert_eq!(r_hold["slots"].as_array().map(Vec::len), Some(3));
    assert_eq!(r_hold["editable"], json!(true));
    let cur0 = r_hold["slots"][1]["value"].as_i64().unwrap();
    let alt = r_hold["options"].as_array().unwrap().iter()
        .filter_map(|o| o[0].as_i64())
        .find(|&v| v != cur0)
        .expect("alternate ISO value");
    let after = ask(&mut app, "set", json!({ "target": 0, "key": hold_s.key, "index": 1, "value": alt }));
    assert_eq!(after["row"]["slots"][1]["value"], json!(alt));
    assert_eq!(after["row"]["slots"][1]["changed"], json!(true));
    assert_eq!(after["row"]["changed"], json!(true));

    // Slot index 3 (registration working copy) stays hidden & rejected outside Expert mode
    assert_eq!(answer(&mut app, "set", json!({ "target": 0, "key": hold_s.key, "index": 3, "value": alt })).status, 409);

    // 3. Preset Focus/Zoom exposes 6 preset_slots
    let pfz_s = by_key(&app, "global:0x167c");
    let r_pfz = app.web_row(0, &app.web_linked(0, &pfz_s.key).unwrap());
    assert_eq!(r_pfz["preset_slots"].as_array().map(Vec::len), Some(6), "{r_pfz}");

    // 4. Focus Area exposes 3-column orientations table
    let fa_s = by_key(&app, "global:0x0f46");
    let r_fa = app.web_row(0, &app.web_linked(0, &fa_s.key).unwrap());
    let orients = r_fa["orientations"].as_array().expect("Focus Area orientations");
    assert!(!orients.is_empty(), "{r_fa}");
    assert!(orients.iter().any(|o| o["h"].is_string() && o["up"].is_string() && o["down"].is_string()));

    // 5. Reset-only sentinel ISO 64 is hidden when not held and clamped to camera floor ISO 100 in web_row
    let iso_min = by_key(&app, "global:0x0dfa");
    let offered = iso_min.offered(true);
    let held_only = iso_min.not_offered.iter().filter(|n| n.held && iso_min.label_for(n.value) != Some("(empty)")).map(|n| n.value).collect::<Vec<_>>();
    assert!(!held_only.is_empty());
    for v in held_only {
        assert!(!offered.iter().any(|(ov, _)| *ov == v), "held-only sentinel {v} must not be offered");
    }
    let r_iso_min = app.web_row(0, &app.web_linked(0, "global:0x0dfa").unwrap());
    assert_eq!(r_iso_min["label"], json!("ISO 100"), "{r_iso_min}");
    assert_eq!(r_iso_min["value"], json!(5), "{r_iso_min}");
    assert!(
        !r_iso_min["options"].as_array().unwrap().iter().any(|o| o[0] == json!(3)),
        "ISO 64 sentinel must not appear in options: {r_iso_min}"
    );

    // 6. Monochrome theme palette also keeps WCAG AA+ contrast on differs_ink
    let dark_ink = crate::window::tone::differs_ink(&egui::Visuals::dark());
    let light_ink = crate::window::tone::differs_ink(&egui::Visuals::light());
    assert!(dark_ink != egui::Color32::TRANSPARENT && light_ink != dark_ink);
}

#[test]
fn all_16_definitions_web_panels_and_memories_parity() {
    let mut app = App::new(vec![], Prefs::default());
    let samples: Vec<(String, String)> = app.defs.samples().into_iter()
        .map(|(i, _)| {
            let d = &app.defs.list[i];
            (d.model.clone(), d.firmware().to_string())
        })
        .collect();
    assert!(samples.len() >= 16 && samples.len() == app.defs.list.len(), "expected >= 16 shipped samples, got {}", samples.len());

    for (model, fw) in &samples {
        app.open_sample_by_camera_now(model, fw);
        app.prefs.expert = false;
        app.sync_expert_state();

        let st = ask(&mut app, "state", json!({}));
        assert!(st["memories"].is_string(), "{model}: expected state.memories: {st}");

        let mem = ask(&mut app, "memories", json!({}));
        assert!(!mem["summary"].as_array().is_some_and(Vec::is_empty), "{model}: empty web memories summary");
        assert!(!mem["cols"].as_array().is_some_and(Vec::is_empty), "{model}: empty web memories cols");

        let tab_data = ask(&mut app, "tab", json!({ "tab": "Shooting", "target": 0 }));
        let sm_group = tab_data["groups"].as_array().unwrap().iter()
            .find(|g| g["name"] == "Shooting Mode");
        if let Some(grp) = sm_group {
            if let Some(layout) = grp["layout"].as_array() {
                let d1_dups = layout.iter()
                    .filter(|l| l["open_memories"] == json!(true) && l["depth"].as_u64().unwrap_or(0) >= 1)
                    .count();
                assert_eq!(d1_dups, 0, "{model}: duplicate depth>=1 open_memories entries in Shooting Mode layout");
                let has_opener = layout.iter().any(|l| l["open_memories"] == json!(true));
                assert!(has_opener, "{model}: expected at least one depth-0 open_memories opener in Shooting Mode");
            }
        }

        if app.schema.provenance.as_ref().is_some_and(|p| p.evidence_tier == "verified") {
            assert_eq!(app.target, 0);
            if let Some(af_s) = app.schema.settings.iter().find(|s| s.frame.is_some() && app.resolve_af_frame_pair(app.doc.as_ref().unwrap(), 1, s).is_some()) {
                let linked = app.web_linked(1, &af_s.key).unwrap();
                let row = app.web_row(1, &linked);
                assert_eq!(row["af_frame"]["editable"], json!(true), "{model}: target=1 af_frame must be editable even when app.target==0");
            }
        }

        let sampled_s = app.schema.settings.iter()
            .find(|s| s.proved.as_ref().is_some_and(|p| p.sampled.is_some()) && app.web_linked(if s.area == "set" { 1 } else { 0 }, &s.key).is_some())
            .cloned();
        if let Some(ss) = sampled_s {
            let sec = if ss.area == "set" { 1 } else { 0 };
            let linked = app.web_linked(sec, &ss.key).unwrap();
            let row = app.web_row(sec, &linked);
            assert_eq!(row["sampled"], json!(true), "{model}: expected sampled=true on {}", ss.key);
        }
    }
}

#[test]
fn web_override_definition_requires_expert_and_guards_unsaved() {
    let mut app = App::new(vec![], Prefs::default());
    assert_eq!(answer(&mut app, "override_definition", json!({ "index": 0 })).status, 409, "no file A open");
    ask_upload(&mut app, "open", include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT"), "ovr_A.DAT");
    // Find a second definition sharing the same container block (or any other definition if present).
    let cur_origin = app.schema.origin.clone();
    let other_i = app.defs.list.iter().position(|s| s.origin != cur_origin && s.camera.file == app.schema.camera.file)
        .or_else(|| app.defs.list.iter().position(|s| s.origin != cur_origin))
        .expect("at least two bundled definitions");
    assert_eq!(answer(&mut app, "override_definition", json!({ "index": other_i })).status, 403, "needs expert_tech_details");

    app.prefs.expert = true;
    app.prefs.expert_tech_details = true;
    let st = ask(&mut app, "state", json!({}));
    assert!(st["schemas"][other_i]["origin"].is_string() && st["schemas"][other_i]["overridden"].is_boolean());
    assert_eq!(answer(&mut app, "override_definition", json!({ "index": 9999 })).status, 400);

    // Unsaved edit blocks switching by hand.
    let (_, setting, other_val) = changed_sample(&app);
    ask(&mut app, "set", json!({ "target": 0, "key": setting.key, "value": other_val }));
    assert_eq!(answer(&mut app, "override_definition", json!({ "index": other_i })).status, 409);
    ask(&mut app, "revert_all", json!({ "src": "a" }));

    let ok = answer(&mut app, "override_definition", json!({ "index": other_i }));
    assert_eq!(ok.status, 200, "{}", String::from_utf8_lossy(&ok.body));
    assert_eq!(app.doc.as_ref().unwrap().override_def.as_ref(), Some(&app.defs.list[other_i].origin));
    assert_eq!(ask(&mut app, "state", json!({}))["file"]["definition"]["chosen"], true);

    assert_eq!(answer(&mut app, "override_definition", json!({ "index": Value::Null })).status, 200);
    assert!(app.doc.as_ref().unwrap().override_def.is_none());
    assert_eq!(ask(&mut app, "state", json!({}))["file"]["definition"]["chosen"], false);
}

fn start_web_on_ephemeral_port(app: &mut App, ctx: &egui::Context) -> u16 {
    app.prefs.web_port = Some(0);
    app.web_switch(true, true, ctx);
    let port = app.web.as_ref().expect("web server started on ephemeral port").bind_addr.port();
    app.prefs.web_port = Some(port);
    port
}

fn restart_web_settings_with_retry(
    ctx: &egui::Context,
    app: &mut App,
    pick_new_port: bool,
    avoid_port: Option<u16>,
) -> u16 {
    for attempt in 0..5 {
        let target_port = if pick_new_port || attempt > 0 {
            let mut p = free_loopback_port();
            while Some(p) == avoid_port {
                p = free_loopback_port();
            }
            app.prefs.web_port = Some(p);
            p
        } else {
            app.prefs.web_port.expect("expected active web_port before restart")
        };
        if attempt == 0 && pick_new_port {
            let texts = render_web_settings_texts(ctx, app);
            assert!(texts.iter().any(|(t, _)| t.contains("Web page settings changed")), "expected needs_restart warning: {texts:?}");
        }
        click_web_settings_text(ctx, app, "Restart web page");
        if let Some(w) = app.web.as_ref() {
            return w.bind_addr.port();
        }
        if !app.web_error.contains("another program is using port") {
            panic!("web restart failed unexpectedly on port {target_port}: {}", app.web_error);
        }
    }
    panic!("web restart exhausted retries due to port contention: {}", app.web_error);
}

#[test]
fn web_settings_toggle_https_shows_restart_and_restarts_server() {
    let prefs = Prefs {
        web_local_only: true,
        web_tls: false,
        ..Default::default()
    };
    let mut app = App::new(vec![], prefs);
    let ctx = egui::Context::default();
    let _start_port = start_web_on_ephemeral_port(&mut app, &ctx);
    assert!(app.web.as_ref().is_some_and(|w| !w.tls && w.url.starts_with("http://")));

    // Toggle HTTPS preference while server is running and verify warning + restart button appear.
    app.prefs.web_tls = true;
    let texts = render_web_settings_texts(&ctx, &mut app);
    assert!(texts.iter().any(|(t, _)| t.contains("Web page settings changed")), "expected needs_restart warning text in web_settings");
    assert!(texts.iter().any(|(t, _)| t.contains("Restart web page") && !t.contains("changed")), "expected Restart web page button rect");

    // Click Restart web page and confirm the server restarts over HTTPS.
    let restarted_port = restart_web_settings_with_retry(&ctx, &mut app, false, None);
    let w = app.web.as_ref().expect("web server should be running after restart");
    assert!(w.tls && w.url.starts_with("https://"), "expected HTTPS after restart, got {}", w.url);
    assert_eq!(w.bind_addr.port(), restarted_port);
}

fn free_loopback_port() -> u16 {
    let probe = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    probe.local_addr().unwrap().port()
}

fn web_settings_input() -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 640.0))),
        ..Default::default()
    }
}

fn render_web_settings_texts(ctx: &egui::Context, app: &mut App) -> Vec<(String, egui::Pos2)> {
    let out = ctx.run(web_settings_input(), |c| {
        egui::CentralPanel::default().show(c, |ui| {
            let _ = app.web_settings(ui);
        });
    });
    out.shapes
        .iter()
        .filter_map(|clipped| {
            if let egui::Shape::Text(t) = &clipped.shape {
                Some((t.galley.job.text.clone(), t.visual_bounding_rect().center()))
            } else {
                None
            }
        })
        .collect()
}

fn click_web_settings_text(ctx: &egui::Context, app: &mut App, needle: &str) {
    let texts = render_web_settings_texts(ctx, app);
    let pos = texts
        .iter()
        .find(|(txt, _)| txt.contains(needle) && !(needle == "Restart web page" && txt.contains("changed")))
        .map(|(_, p)| *p)
        .unwrap_or_else(|| panic!("expected {needle:?} button in web_settings; saw {texts:?}"));
    let mut down = web_settings_input();
    down.events = vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
    ];
    let _ = ctx.run(down, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            let _ = app.web_settings(ui);
        });
    });
    let mut up = web_settings_input();
    up.events = vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
    ];
    let _ = ctx.run(up, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            let _ = app.web_settings(ui);
        });
    });
}

#[test]
fn web_cli_https_new_code_and_allow_ftp_keep_gui_in_sync() {
    let ctx = egui::Context::default();
    let mut app = App::new_with_cli(
        CliOptions { web: true, web_port: Some(0), web_tls: true, ..Default::default() },
        Prefs::default(),
    );
    app.web_poll(&ctx);
    let (old_code, old_port) = {
        let w = app.web.as_ref().expect("CLI HTTPS server should start");
        assert!(w.tls && w.url.starts_with("https://127.0.0.1:"), "{}", w.url);
        (w.code.clone(), w.bind_addr.port())
    };
    assert!(app.web_ftp_allowed_for_peer("192.0.2.50"), "HTTPS allows FTP automatically");

    let texts = render_web_settings_texts(&ctx, &mut app);
    assert!(!texts.iter().any(|(t, _)| t.contains("Web page settings changed")), "CLI HTTPS start should not report needs_restart: {texts:?}");
    assert!(!texts.iter().any(|(t, _)| t.contains("Turned on as the editor started")), "CLI start should not show web_at_start hint: {texts:?}");

    click_web_settings_text(&ctx, &mut app, "New code");
    let w_after = app.web.as_ref().expect("server should remain running after New code");
    assert!(w_after.tls, "New code should preserve HTTPS");
    assert_eq!(w_after.bind_addr.port(), old_port, "New code should preserve active port");
    assert_ne!(w_after.code, old_code, "New code should rotate the access code");

    let texts_after = render_web_settings_texts(&ctx, &mut app);
    assert!(!texts_after.iter().any(|(t, _)| t.contains("Web page settings changed")), "New code should keep needs_restart false: {texts_after:?}");
    drop(app);

    let mut lan_default = App::new_with_cli(
        CliOptions {
            web: true,
            web_bind: Some("0.0.0.0".parse().unwrap()),
            web_port: Some(0),
            web_allow_ftp: false,
            ..Default::default()
        },
        Prefs::default(),
    );
    lan_default.web_poll(&ctx);
    assert!(!lan_default.web_ftp_allowed_for_peer("192.0.2.50"));
    assert!(lan_default.web_ftp_allowed_for_peer("127.0.0.1"));
    drop(lan_default);

    let mut lan_allowed = App::new_with_cli(
        CliOptions {
            web: true,
            web_bind: Some("0.0.0.0".parse().unwrap()),
            web_port: Some(0),
            web_allow_ftp: true,
            ..Default::default()
        },
        Prefs::default(),
    );
    lan_allowed.web_poll(&ctx);
    assert!(lan_allowed.web_ftp_allowed_for_peer("192.0.2.50"));
}

#[test]
fn web_settings_custom_pem_clear_regenerate_and_port_restart() {
    let dir = std::env::temp_dir().join(format!("camset_web_settings_tls_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let ctx = egui::Context::default();
    let mut app = App::new(
        vec![],
        Prefs { web_local_only: true, ..Default::default() },
    );
    let port1 = start_web_on_ephemeral_port(&mut app, &ctx);
    assert!(app.web.as_ref().is_some_and(|w| !w.tls && w.bind_addr.port() == port1));

    // Missing custom cert & key paths: warning appears, Restart refuses startup with descriptive error.
    app.prefs.web_tls = true;
    app.prefs.web_tls_custom = true;
    let texts = render_web_settings_texts(&ctx, &mut app);
    assert!(texts.iter().any(|(t, _)| t.contains("Web page settings changed")));
    click_web_settings_text(&ctx, &mut app, "Restart web page");
    assert!(app.web.is_none());
    assert!(app.web_error.contains("choose both a PEM certificate file and a private key file"), "{}", app.web_error);

    // Valid custom cert + key starts with WebTlsMode::Custom.
    let generated = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into(), "localhost".into()]).unwrap();
    let cert_path = dir.join("cert.pem");
    let key_path = dir.join("key.pem");
    std::fs::write(&cert_path, generated.cert.pem()).unwrap();
    std::fs::write(&key_path, generated.signing_key.serialize_pem()).unwrap();
    app.prefs.web_tls_cert = Some(cert_path.display().to_string());
    app.prefs.web_tls_key = Some(key_path.display().to_string());
    let _custom_port = start_web_on_ephemeral_port(&mut app, &ctx);
    assert!(app.web_error.is_empty(), "{}", app.web_error);
    assert!(matches!(app.web.as_ref().unwrap().tls_mode, WebTlsMode::Custom { .. }));

    // Clear removes at least one path and flags needs_restart.
    click_web_settings_text(&ctx, &mut app, "Clear");
    assert!(app.prefs.web_tls_cert.is_none() || app.prefs.web_tls_key.is_none());
    let after_clear = render_web_settings_texts(&ctx, &mut app);
    assert!(after_clear.iter().any(|(t, _)| t.contains("Web page settings changed")));

    // Switch to automatic self-signed, restart, and regenerate while running.
    app.prefs.web_tls_custom = false;
    let _self_port = restart_web_settings_with_retry(&ctx, &mut app, false, None);
    assert!(matches!(app.web.as_ref().unwrap().tls_mode, WebTlsMode::SelfSigned));
    let sum1 = app.web.as_ref().unwrap().tls_summary.clone().unwrap();

    click_web_settings_text(&ctx, &mut app, "Regenerate self-signed certificate");
    assert!(matches!(app.web.as_ref().unwrap().tls_mode, WebTlsMode::SelfSigned));
    let sum2 = app.web.as_ref().unwrap().tls_summary.clone().unwrap();
    assert_ne!(sum2, sum1, "regenerating self-signed cert while running should rotate fingerprint");

    // Regenerate while stopped updates status with a new fingerprint.
    app.web_switch(false, true, &ctx);
    assert!(app.web.is_none());
    click_web_settings_text(&ctx, &mut app, "Regenerate self-signed certificate");
    assert!(app.status.starts_with("Generated new self-signed ECDSA P-256"), "{}", app.status);
    assert_ne!(app.status, format!("Generated new {sum2}"));

    // Changing port while running + Restart web page moves to the new port.
    let active_port = start_web_on_ephemeral_port(&mut app, &ctx);
    assert_eq!(app.web.as_ref().unwrap().bind_addr.port(), active_port);
    let port2 = restart_web_settings_with_retry(&ctx, &mut app, true, Some(active_port));
    assert_ne!(port2, active_port);
    assert_eq!(app.web.as_ref().unwrap().bind_addr.port(), port2);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn web_option3_reset_all_add_definition_server_control_and_sdk_upload() {
    let dir = std::env::temp_dir().join(format!("camset_web_opt3_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut app = App::new(vec![], Prefs { expert: true, allow_raw_edits: true, reopen_last: true, ..Default::default() });
    app.defs.user_dir = dir.join("user_defs");

    // 1. reset_all_prefs restores preferences to default.
    let reset_res = ask(&mut app, "reset_all_prefs", json!({}));
    assert_eq!(reset_res["ok"], json!(true));
    assert!(!app.prefs.expert && !app.prefs.allow_raw_edits && !app.prefs.reopen_last);

    // 2. add_definition validates JSON, accepts valid definitions, and asks confirm_replace on changed overwrite.
    assert_eq!(answer_upload(&mut app, "add_definition", b"{bad json", "bad.json", false).status, 400);
    let sample_def = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
    assert_eq!(answer_upload(&mut app, "add_definition", sample_def, "not_def.json", false).status, 400);
    let def_json = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions/ILCE-1M2_fw4.00.json")).unwrap();
    let added = answer_upload(&mut app, "add_definition", def_json.as_bytes(), "ILCE-1M2_fw4.00.json", false);
    assert_eq!(added.status, 200, "{}", String::from_utf8_lossy(&added.body));
    let added_v: Value = serde_json::from_slice(&added.body).unwrap();
    assert_eq!(added_v["ok"], json!(true));
    let modified = def_json.replacen("\n", "\r\n", 1);
    let confirm = answer_upload(&mut app, "add_definition", modified.as_bytes(), "ILCE-1M2_fw4.00.json", false);
    assert_eq!(confirm.status, 200);
    assert_eq!(serde_json::from_slice::<Value>(&confirm.body).unwrap()["confirm_replace"], json!(true));
    let replaced = answer_upload(&mut app, "add_definition", modified.as_bytes(), "ILCE-1M2_fw4.00.json", true);
    assert_eq!(replaced.status, 200);
    assert_eq!(serde_json::from_slice::<Value>(&replaced.body).unwrap()["ok"], json!(true));

    // 3. web_server config, validation, restart scheduling, and new_code rotation.
    assert_eq!(answer(&mut app, "web_server", json!({ "op": "config", "port": 80 })).status, 400);
    assert_eq!(answer(&mut app, "web_server", json!({ "op": "config", "tls_custom": true })).status, 400);
    let cfg = ask(&mut app, "web_server", json!({ "op": "config", "port": 9443, "local_only": true, "tls": true }));
    assert_eq!(cfg["prefs"]["web_port"], json!(9443));
    assert_eq!(cfg["prefs"]["web_tls"], json!(true));
    let rst = ask(&mut app, "web_server", json!({ "op": "restart" }));
    assert_eq!(rst["restarting"], json!(true));
    assert_eq!(rst["scheme"], json!("https"));
    assert_eq!(rst["port"], json!(9443));
    assert!(app.pending_web_action.is_some());
    let rot = ask(&mut app, "web_server", json!({ "op": "new_code" }));
    assert!(rot["new_code"].as_str().is_some_and(|s| s.len() == 9 && s.contains('-')));
    app.pending_web_action = None;

    // 4. sdk_status + sdk_upload rejects non-ZIP archives with 400 and cleans up the temp file.
    let st = ask(&mut app, "sdk_status", json!({}));
    assert_eq!(st["sdk"]["max_upload_bytes"], json!(MAX_SDK_UPLOAD_BODY));
    let bad_zip = dir.join("fake_sdk.zip");
    std::fs::write(&bad_zip, b"not a zip file").unwrap();
    let (tx, _rx) = std::sync::mpsc::channel();
    let mut up_req = WebRequest::test_req("sdk_upload", vec![], "fake_sdk.zip", false, tx);
    up_req.temp_upload = Some(TempUpload::new(bad_zip.clone()));
    let up_rep = app.web_answer(&up_req);
    assert_eq!(up_rep.status, 400, "{}", String::from_utf8_lossy(&up_rep.body));
    assert!(!bad_zip.exists(), "invalid uploaded SDK zip must be deleted immediately");

    // 5. HTTPS peer is allowed to toggle web_allow_ftp and submit write-only camera_login.
    let tls_srv = crate::web::server::WebServer::start_with_options(
        0,
        crate::web::server::WebBind::Addr(std::net::IpAddr::from([0, 0, 0, 0])),
        crate::web::WebTlsMode::SelfSigned,
        false,
        "ABCD-EFGH",
        egui::Context::default(),
    )
    .unwrap();
    app.web = Some(tls_srv);
    assert!(app.web_set_pref("web_allow_ftp", &json!(true), "192.0.2.50").is_ok());
    let tls_login_req = WebRequest {
        name: "camera_login".into(),
        file_name: String::new(),
        discard: false,
        body: json!({ "user": "camuser", "password": "campassword" }).to_string().into_bytes(),
        temp_upload: None,
        peer: "192.0.2.50".into(),
        reply: std::sync::mpsc::channel().0,
        deadline: std::time::Instant::now() + std::time::Duration::from_secs(5),
        abandoned: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    let tls_login_rep = app.web_answer(&tls_login_req);
    assert_eq!(tls_login_rep.status, 200, "{}", String::from_utf8_lossy(&tls_login_rep.body));
    let tls_body = String::from_utf8_lossy(&tls_login_rep.body);
    assert!(!tls_body.contains("camuser") && !tls_body.contains("campassword"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn web_menu_open_policy_and_fold_entire_file_privacy() {
    let mut app = App::new(vec![], Prefs { expert: true, ..Default::default() });
    app.open_sample_now();
    let model = app.schema.model.clone();
    let cam = KnownCamera {
        name: "Studio Body".into(),
        model,
        serial: "2345678".into(),
        mac: "00:11:22:33:44:55".into(),
        macs: vec!["00:11:22:33:44:55".into()],
        ip: "192.0.2.42".into(),
        link: "network".into(),
        last_seen: "20261222_120000".into(),
    };
    app.prefs.cameras = vec![cam.clone()];

    // web_prefs exposes opaque hashed camera ids and never leaks raw IP, MAC, or serial.
    let prefs_v = app.web_prefs();
    let raw_prefs = prefs_v.to_string();
    assert!(!raw_prefs.contains("2345678"), "serial leaked in web_prefs");
    assert!(!raw_prefs.contains("00:11:22:33:44:55"), "MAC leaked in web_prefs");
    assert!(!raw_prefs.contains("192.0.2.42"), "IP leaked in web_prefs");
    let cam_list = prefs_v["camera_menu_open"].as_array().expect("camera_menu_open list");
    let opaque_id = cam.web_scope_id();
    assert!(opaque_id.starts_with("cam:") && opaque_id.len() == 20);
    assert!(cam_list.iter().any(|c| c["id"] == json!(opaque_id) && c["label"] == json!("Studio Body (Network)")));

    // menu_open rejects invalid modes and updates both global and per-camera overrides.
    assert_eq!(answer(&mut app, "menu_open", json!({ "mode": "bogus" })).status, 400);
    assert_eq!(answer(&mut app, "menu_open", json!({ "camera": "cam:0000000000000000", "mode": "expanded" })).status, 404);
    let g = ask(&mut app, "menu_open", json!({ "mode": "collapsed" }));
    assert_eq!(g["prefs"]["expert_menu_open"], json!("collapsed"));
    assert_eq!(g["effective_menu_open"], json!("collapsed"));

    let p = ask(&mut app, "menu_open", json!({ "camera": opaque_id, "mode": "expanded" }));
    assert_eq!(app.prefs.camera_menu_open_override(&cam.scope_key()), Some(MenuOpenMode::Expanded));
    assert!(p["prefs"]["camera_menu_open"].as_array().unwrap().iter().any(|c| c["id"] == json!(opaque_id) && c["mode"] == json!("expanded")));

    // fold_entire_file expands and collapses the whole document cleanly.
    let exp = ask(&mut app, "fold_entire_file", json!({ "collapse": false }));
    assert_eq!(exp["ok"], json!(true));
    assert_eq!(app.folded, app.all_expanded_fold_keys());
    let col = ask(&mut app, "fold_entire_file", json!({ "collapse": true }));
    assert_eq!(col["ok"], json!(true));
    assert_eq!(app.folded, app.all_fold_keys());

    // /api/state exposes opaque fold_scope and effective_menu_open without leaking identifiers.
    let st = ask(&mut app, "state", json!({}));
    let st_raw = st.to_string();
    assert!(!st_raw.contains("2345678") && !st_raw.contains("00:11:22:33:44:55") && !st_raw.contains("192.0.2.42"));
    assert!(st["fold_scope"].as_str().is_some_and(|s| s.starts_with("def:")));
    assert_eq!(st["effective_menu_open"], json!("collapsed"));
}

#[test]
fn web_compare_preset_save_update_delete_and_validation() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();

    // Validation errors
    assert_eq!(answer(&mut app, "compare_preset", json!({ "op": "bogus" })).status, 400);
    assert_eq!(answer(&mut app, "compare_preset", json!({ "op": "save", "name": "", "cols": [["a", 0], ["a", 1]] })).status, 400);
    assert_eq!(answer(&mut app, "compare_preset", json!({ "op": "save", "name": "TooFew", "cols": [["a", 0]] })).status, 400);
    assert_eq!(answer(&mut app, "compare_preset", json!({ "op": "save", "name": "BadSrc", "cols": [["z", 0], ["a", 1]] })).status, 400);
    assert_eq!(answer(&mut app, "compare_preset", json!({ "op": "delete", "name": "Missing" })).status, 404);

    // Save tuple columns and overwrite case-insensitively with object columns
    let r1 = ask(&mut app, "compare_preset", json!({
        "op": "save",
        "name": "My Dial",
        "cols": [["a", 0, "Still"], ["b", 1]],
    }));
    assert_eq!(r1["ok"], json!(true));
    assert_eq!(r1["saved_presets"].as_array().unwrap().len(), 1);
    assert_eq!(app.prefs.compare_presets[0].cols[0].mode.as_deref(), Some("Still"));

    let r2 = ask(&mut app, "compare_preset", json!({
        "op": "save",
        "name": "my dial",
        "cols": [{ "src": "base", "section": 2 }, { "src": "a", "section": 2 }, { "src": "b", "section": 2 }],
    }));
    assert_eq!(r2["saved_presets"].as_array().unwrap().len(), 1);
    assert_eq!(r2["saved_presets"][0]["cols"].as_array().unwrap().len(), 3);

    // /api/compare includes saved_presets
    let cmp = ask(&mut app, "compare", json!({ "cols": [["a", 0], ["a", 1]] }));
    assert_eq!(cmp["saved_presets"], r2["saved_presets"]);

    // Delete removes it
    let del = ask(&mut app, "compare_preset", json!({ "op": "delete", "name": "MY DIAL" }));
    assert_eq!(del["ok"], json!(true));
    assert!(del["saved_presets"].as_array().unwrap().is_empty());
}

#[test]
fn web_ai_help_mode_and_design_one_fields() {
    let mut app = App::new(vec![], Prefs::default());
    crate::test_support::as_before_menus(&mut app);
    app.open_sample();
    let tab = app.schema.tabs[0].clone();
    let key = tab_rows(&mut app, &tab)[0]["key"].as_str().unwrap().to_string();
    {
        let s = app.schema.settings.iter_mut().find(|x| x.key == key).unwrap();
        s.own_help = "Concise AI summary.".into();
        s.help = "Camera guide text.".into();
        s.help_from_file = true;
        s.guide = "Detailed shooting advice.".into();
        s.affects = "RAW & JPEG/HEIF".into();
    }
    let rows = tab_rows(&mut app, &tab);
    let r = rows.iter().find(|x| x["key"] == key.as_str()).unwrap();
    assert_eq!(r["help"], json!("Camera guide text."));
    assert_eq!(r["help_from_file"], json!(true));
    assert_eq!(r["ai_brief"], json!("Concise AI summary."));
    assert_eq!(r["guide"], json!("Detailed shooting advice."));
    assert_eq!(r["affects"], json!("RAW & JPEG/HEIF"));

    assert_eq!(ask(&mut app, "state", json!({}))["ai_help_mode"], json!("brief"));
    assert_eq!(answer(&mut app, "ai_help_mode", json!({ "mode": "bogus" })).status, 400);
    let det = ask(&mut app, "ai_help_mode", json!({ "mode": "detailed" }));
    assert_eq!(det["ai_help_mode"], json!("detailed"));
    assert_eq!(det["prefs"]["ai_help_mode"], json!("detailed"));
    assert_eq!(ask(&mut app, "state", json!({}))["ai_help_mode"], json!("detailed"));

    let off = ask(&mut app, "ai_help_mode", json!({ "mode": "off" }));
    assert_eq!(off["ai_help_mode"], json!("off"));

    let reset = ask(&mut app, "reset_display_prefs", json!({}));
    assert_eq!(reset["prefs"]["ai_help_mode"], json!("brief"));
}

#[test]
fn web_ui_sony_collapsible_nav_rail_contract() {
    let html = include_str!("../../web/index.html");
    let frame_js = include_str!("../../web/js/frame.js");
    // CSS contract: 4-pane (Tabs | Groups | Items | Detail), 3-pane, and 2-pane compact rails with zero-shift overflow flyouts (`ΔX = 0`) and top-bar Camera menu switcher.
    assert!(html.contains("#app.rail-compact:not(.nofile):not(.has-groups):not(.has-detail) { grid-template-columns: 52px minmax(0, 1fr); }"));
    assert!(html.contains("#app.has-groups.has-detail:not(.nofile) { grid-template-columns: var(--side-w, 13.6rem) var(--groups-w, 14.5rem) minmax(0, 1fr) clamp(16rem, var(--detail-w, 27rem), 46vw); }"));
    assert!(html.contains("id=\"groups\"") && html.contains("id=\"detail\""));
    assert!(html.contains("id=\"edit-menus\"") && html.contains("id=\"cmp-menus\""));
    assert!(html.contains("#app.rail-compact.rail-flyout-open #side") && html.contains("#app.groups-compact.groups-flyout-open #groups"));
    assert!(html.contains("svg.rail-svg") && html.contains("--tile-c") && html.contains("--tab-c") && html.contains(".head-tab-crumb"));
    // JS contract: 3-mode rails (`open` | `auto` | `collapsed`), top-bar menus, clean-room SVG vector icons + color tiles, keyboard + 200ms hover-intent flyout (250ms exit), Cmd/Ctrl+\ and Cmd/Ctrl+Shift+\ toggles.
    assert!(frame_js.contains("camset_web_rail_mode") && frame_js.contains("camset_web_groups_rail_mode"));
    assert!(frame_js.contains("function drawTopMenus()"));
    assert!(frame_js.contains("function webSetRailMode(") && frame_js.contains("function webSetGroupsMode("));
    assert!(frame_js.contains("function openRailModeMenu("));
    assert!(frame_js.contains("function webRailIsCompact()"));
    assert!(frame_js.contains("function webRailSetHoverOpen("));
    assert!(frame_js.contains("function webRailToggle()"));
    assert!(frame_js.contains("function initWebRail()"));
    assert!(frame_js.contains("webRailLastInputKbd"));
    assert!(frame_js.contains("function webRailIconKind(") && frame_js.contains("function webRailIconNode(") && frame_js.contains("function webRailTileColors("));
    assert!(frame_js.contains("e.key === \"\\\\\""));
    assert!(frame_js.contains("200);") && frame_js.contains("250);"));
}

#[test]
fn web_main_emits_col_span_pages_and_sq_timelapse_switcher() {
    let mut app = App::new(vec![], Prefs::default());
    app.open_sample();
    // Stills: single page, Row 2 Format + Image Quality Settings both col_span 2, no switcher buttons
    let stills = ask(&mut app, "main", json!({ "target": 0, "menu": "Still", "set": 0 }));
    assert!(stills["sets"].as_array().unwrap().is_empty());
    let stiles = stills["tiles"].as_array().unwrap();
    assert_eq!(stiles.len(), 15);
    assert_eq!(stiles[4]["caption"], json!("Format"));
    assert_eq!(stiles[4]["col_span"], json!(2));
    assert_eq!(stiles[5]["caption"], json!("Image Quality Settings"));
    assert_eq!(stiles[5]["col_span"], json!(2));
    assert!(stiles[0].get("page").is_none());

    // Movie: Main1 (13 tiles) + Main2 (10 tiles), Rec Frame Rate & Audio Rec Level & File Settings col_span 2
    let movie = ask(&mut app, "main", json!({ "target": 0, "menu": "Movie", "set": 0 }));
    assert!(movie["sets"].as_array().unwrap().is_empty());
    let mtiles = movie["tiles"].as_array().unwrap();
    assert_eq!(mtiles.len(), 23);
    assert_eq!(mtiles[0]["page"], json!("Main1"));
    assert_eq!(mtiles[0]["col_span"], json!(2));
    assert_eq!(mtiles[12]["caption"], json!("Audio Rec Level"));
    assert_eq!(mtiles[12]["col_span"], json!(2));
    assert_eq!(mtiles[13]["page"], json!("Main2"));
    assert_eq!(mtiles[15]["caption"], json!("Format"));
    assert_eq!(mtiles[15]["col_span"], json!(2));
    assert_eq!(mtiles[17]["caption"], json!("File Settings"));
    assert_eq!(mtiles[17]["col_span"], json!(2));

    // S&Q menu shares S&Q (2) and Time-lapse (3) Main sets -> switcher offers both with canonical global indices
    let sq = ask(&mut app, "main", json!({ "target": 0, "menu": "S&Q", "set": 0 }));
    assert_eq!(sq["sets"], json!(["S&Q", "Time-lapse"]));
    assert_eq!(sq["set_ids"], json!([2, 3]));
    assert_eq!(sq["set"], json!(2));
    assert_eq!(sq["tiles"][0]["caption"], json!("S&Q Frame Rate Settings"));
    assert_eq!(sq["tiles"][0]["col_span"], json!(2));
    let tl = ask(&mut app, "main", json!({ "target": 0, "menu": "S&Q", "set": 3 }));
    assert_eq!(tl["sets"], json!(["S&Q", "Time-lapse"]));
    assert_eq!(tl["set_ids"], json!([2, 3]));
    assert_eq!(tl["set"], json!(3));
    assert_eq!(tl["tiles"][0]["caption"], json!("Frame Rate Settings"));
    assert_eq!(tl["tiles"][0]["col_span"], json!(2));

    // Shoot Mode badges and MR1–MR3 details across Stills, Movie, S&Q, Time-lapse, and Memory slots
    let stills_sm = stiles.iter().find(|t| t["caption"] == "Shoot Mode").unwrap();
    assert_eq!(stills_sm["text"], json!("M"));
    assert!(stills_sm["why"].as_str().unwrap().contains("Camera Memory Recall (Stills MR1–MR3):"));
    let stills_sm_row = stills["rows"].as_array().unwrap().iter().find(|r| r["caption"] == "Shoot Mode").unwrap();
    assert_eq!(stills_sm_row["mr_recall"]["bank"], json!("Stills"));
    assert_eq!(stills_sm_row["mr_recall"]["slots"].as_array().unwrap().len(), 3);

    let stills_mem1 = ask(&mut app, "main", json!({ "target": 1, "menu": "Still", "set": 0 }));
    let stills_mem1_sm = stills_mem1["tiles"].as_array().unwrap().iter().find(|t| t["caption"] == "Shoot Mode").unwrap();
    assert_eq!(stills_mem1_sm["text"], json!("MR1 P"));

    let movie_sm = mtiles.iter().find(|t| t["caption"] == "Shoot Mode").unwrap();
    assert_eq!(movie_sm["text"], json!("AUTO"));
    let sq_sm = sq["tiles"].as_array().unwrap().iter().find(|t| t["caption"] == "S&Q Shoot Mode").unwrap();
    assert_eq!(sq_sm["text"], json!("S&Q AUTO"));
    let tl_sm = tl["tiles"].as_array().unwrap().iter().find(|t| t["caption"] == "Shoot Mode").unwrap();
    assert_eq!(tl_sm["text"], json!("AUTO"));

    // Drive Mode & compact 1-column badges on Web Main preserve discriminating speed/size suffixes and full hover + options
    ask(&mut app, "set", json!({ "target": 0, "key": "global:0x1486", "value": 1 }));
    let stills_hi = ask(&mut app, "main", json!({ "target": 0, "menu": "Still", "set": 0 }));
    let dm_tile = stills_hi["tiles"].as_array().unwrap().iter().find(|t| t["caption"] == "Drive Mode").unwrap();
    assert_eq!(dm_tile["text"], json!("Cont. Hi+"));
    assert!(dm_tile["why"].as_str().unwrap().contains("Continuous Shooting: Hi+"));
    let dm_opts = dm_tile["edit"]["options"].as_array().unwrap();
    assert!(dm_opts.iter().any(|o| o[0] == 1 && o[1].as_str().unwrap().contains("Continuous Shooting")));
    let dm_row = stills_hi["rows"].as_array().unwrap().iter().find(|r| r["caption"] == "Drive Mode").unwrap();
    assert!(dm_row["label"].as_str().unwrap().contains("Continuous Shooting"));
}

#[test]
fn web_rec_media_and_image_quality_links_across_all_16_definitions() {
    let mut app = App::new(vec![], Prefs::default());
    let samples: Vec<(String, String)> = app
        .defs
        .samples()
        .into_iter()
        .map(|(i, _)| {
            let d = &app.defs.list[i];
            (d.model.clone(), d.firmware().to_string())
        })
        .collect();
    let total_samples = samples.len();
    assert!(total_samples >= 16);
    let mut dual_count = 0usize;
    let mut single_count = 0usize;
    for (model, fw) in samples {
        let tag = format!("{model} fw {fw}");
        app.open_sample_by_camera_now(&model, &fw);
        let has_iq = app
            .schema
            .settings
            .iter()
            .any(|s| s.row.first().map(String::as_str) == Some("Image Quality Settings"));
        let has_rm = app
            .schema
            .settings
            .iter()
            .any(|s| s.row.first().map(String::as_str) == Some("Rec. Media Settings"));
        assert_eq!(has_iq, has_rm, "{tag}: has_iq != has_rm");
        let still = app.web_entry_groups(0, Some("Still"), "Shooting");
        let movie = app.web_entry_groups(0, Some("Movie"), "Shooting");
        let s_groups = still["groups"].as_array().unwrap();
        let m_groups = movie["groups"].as_array().unwrap();
        if has_iq {
            dual_count += 1;
            let s_media = s_groups.iter().find(|g| g["name"] == "Media").expect("Still Media group");
            assert_eq!(s_media["image_quality_link"]["md_head"], json!("Image Quality Settings"), "{tag}: Still Media link");
            let s_iq = s_groups.iter().find(|g| g["name"] == "Image Quality/Rec").expect("Still IQ group");
            assert_eq!(s_iq["rec_media_link"]["open_group"], json!("Media"), "{tag}: Still IQ link");
            let m_media = m_groups.iter().find(|g| g["name"] == "Media").expect("Movie Media group");
            assert_eq!(m_media["image_quality_link"]["open_menu"], json!("Still"), "{tag}: Movie Media link switches to Still");
        } else {
            single_count += 1;
            for g in s_groups.iter().chain(m_groups.iter()) {
                assert!(g.get("image_quality_link").is_none(), "{tag}: unexpected image_quality_link on {}", g["name"]);
                assert!(g.get("rec_media_link").is_none(), "{tag}: unexpected rec_media_link on {}", g["name"]);
            }
        }
    }
    assert!(dual_count >= 11, "expected >= 11 dual-slot definitions, got {dual_count}");
    assert!(single_count >= 5, "expected >= 5 single-slot definitions, got {single_count}");
    assert_eq!(dual_count + single_count, total_samples);
}

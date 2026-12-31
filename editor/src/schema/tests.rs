use super::*;
use crate::camset::{CamSet, CamSetError};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The shipped definitions' folder in this checkout.
fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions")
}

/// The ILCE-1M2 firmware 4.00 definition's text, as shipped.
fn a1_text() -> String {
    std::fs::read_to_string(shipped().join("ILCE-1M2_fw4.00.json")).expect("the shipped ILCE-1M2 definition")
}

fn embedded() -> Schema {
    Schema::from_text(&a1_text()).expect("the shipped definition is valid")
}

/// A fresh folder for one test.
fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camset_defs_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The shipped definition's text with `f` applied to it.
fn a1_with(f: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut v: serde_json::Value = serde_json::from_str(&a1_text()).unwrap();
    f(&mut v);
    v.to_string()
}

/// A definition written while the kit still wrote `written_with` (how a camera was set when its proofs were made:
/// evidence, decision 16, which the editor builds no row from) still loads, the field ignored.
#[test]
fn a_definition_carrying_written_with_loads_and_ignores_it() {
    let text = a1_with(|v| for s in v["settings"].as_array_mut().unwrap() { s["written_with"] = serde_json::json!(["global:0x0001"]); });
    let schema = Schema::from_text(&text).expect("it loads");
    assert_eq!(schema.settings.len(), embedded().settings.len());
    let one: Setting = serde_json::from_value(serde_json::json!({
        "key": "global:0x0001", "area": "global", "id": 1, "name": "A", "source": "Menu", "tab": "T", "group": "G",
        "order": 1, "in_sets": false, "scalar": true, "values": [[0, "Off"], [1, "On"]], "written_with": ["global:0x0002"]})).unwrap();
    assert_eq!((one.key.as_str(), one.values.len()), ("global:0x0001", 2));
}

/// A newer format is refused with what to do, and so is format 1, the definition before it was lean (it carried
/// the mapping's evidence and named its checked values another way): in plain words for someone given only the
/// file (ask whoever made it for a new one) and for the mapper (the kit writes it again).
#[test]
fn a_newer_format_is_refused_with_what_to_do() {
    let e = Schema::from_text(&a1_with(|v| v["definition_format"] = 3.into())).unwrap_err();
    assert_eq!(e, "needs a newer Camset Editor (definition format 3; this one reads up to 2)");
    let e = Schema::from_text(&a1_with(|v| v["definition_format"] = 1.into())).unwrap_err();
    assert_eq!(e, "it was made by an older mapping kit (definition format 1), and this editor needs the newer form (format 2). Ask whoever made it for a new one (if you mapped the camera yourself: run kit/definition_update.py --write)");
    let e = Schema::from_text(&a1_with(|v| { v.as_object_mut().unwrap().remove("definition_format"); })).unwrap_err();
    assert!(e.contains("no definition_format"), "{e}");
    let e = Schema::from_text(&a1_with(|v| v["definition_format"] = "one".into())).unwrap_err();
    assert_eq!(e, "its definition_format is \"one\", which is not a format this editor knows (it reads format 2)");
    let e = Schema::from_text(&a1_with(|v| v["definition_format"] = 0.into())).unwrap_err();
    assert_eq!(e, "its definition_format is 0, which is not a format this editor knows (it reads format 2)");
    assert_eq!(embedded().definition_format, DEFINITION_FORMAT);
}

/// The editor's folder: $XDG_CONFIG_HOME, else %APPDATA%, else ~/.config, each only when it is a whole path, so an
/// empty or relative value never puts the folder wherever the editor was started.
#[test]
fn the_editors_folder_from_the_environment() {
    let root = std::env::temp_dir();
    let env = |pairs: Vec<(&'static str, std::ffi::OsString)>| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
    let home = root.join("home_of_user");
    let xdg = root.join("xdg");
    assert_eq!(config_dir_from(&env(vec![("XDG_CONFIG_HOME", xdg.clone().into()), ("HOME", home.clone().into())])), xdg.join("camset_editor"));
    assert_eq!(config_dir_from(&env(vec![("XDG_CONFIG_HOME", "".into()), ("HOME", home.clone().into())])), home.join(".config").join("camset_editor"));
    assert_eq!(config_dir_from(&env(vec![("XDG_CONFIG_HOME", "relative/dir".into()), ("HOME", home.clone().into())])), home.join(".config").join("camset_editor"));
    assert_eq!(config_dir_from(&env(vec![])), PathBuf::from(".").join("camset_editor"));
}

/// A definition holds exactly one layout, of its own model; a broken file is refused with where it broke.
#[test]
fn a_definition_is_checked_as_it_loads() {
    let two = a1_with(|v| { let l = v["layouts"][0].clone(); v["layouts"].as_array_mut().unwrap().push(l); });
    assert!(Schema::from_text(&two).unwrap_err().contains("exactly one layout"));
    let other = a1_with(|v| v["layouts"][0]["model"] = "ILCE-0X0".into());
    assert!(Schema::from_text(&other).unwrap_err().contains("ILCE-0X0"));
    let typed = a1_with(|v| v["settings"][0]["id"] = "not a number".into());
    let e = Schema::from_text(&typed).unwrap_err();
    assert!(e.starts_with("does not read as a camera definition") && e.contains("line"), "{e}");
    assert!(Schema::from_text("{ not json").unwrap_err().starts_with("not a readable JSON file"));
    assert!(Schema::from_text("{\"model\": \"X\"}").unwrap_err().contains("no settings list"));
}

/// A setting made here from its definition text, with `extra` keys added.
fn made(extra: serde_json::Value) -> Setting {
    let mut v = serde_json::json!({
        "key": "global:0x0001", "area": "global", "id": 1, "name": "Rate", "tab": "Movie", "group": "Rate",
        "order": 1, "in_sets": true, "scalar": true, "values": [[0, "60p"], [1, "50p"], [2, "30p"], [3, "25p"], [4, "24p"]]
    });
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    serde_json::from_value(v).unwrap()
}

/// `video_system_values`: a value listed under one video system belongs to it, one listed under none to both; the
/// file's system decides, and with it unknown nothing is held back. Without the field, no value belongs to one.
#[test]
fn a_value_belongs_to_the_video_system_that_lists_it() {
    let s = made(serde_json::json!({ "video_system_values": { "NTSC": [0, 2], "PAL": [1, 3] } }));
    assert_eq!(s.other_system(1, Some("NTSC")), Some("PAL"));
    assert_eq!(s.other_system(0, Some("PAL")), Some("NTSC"));
    assert_eq!((s.other_system(0, Some("NTSC")), s.other_system(3, Some("PAL"))), (None, None), "its own system's");
    assert_eq!(s.other_system(4, Some("NTSC")), None, "listed under neither: both");
    assert_eq!(s.other_system(1, None), None, "the file's system unknown: every value");
    assert_eq!(s.other_system(1, Some("a system the definition does not list")), Some("PAL"), "a value of a listed system is that system's only");
    assert_eq!(made(serde_json::json!({})).other_system(1, Some("NTSC")), None);
}

/// `keeps_apart`, as the kit writes it on a switch: each entry's family, the values that keep it apart and, where
/// proved, the untick value; an entry without one reads as none. Without the field, a setting is no switch.
#[test]
fn a_switch_names_what_it_keeps_apart() {
    let s = made(serde_json::json!({ "keeps_apart": [{ "setting": "global:0x0010", "apart": [1], "untick_sets": 0 }, { "setting": "global:0x0020", "apart": [1, 2] }] }));
    assert_eq!(s.keeps_apart, vec![
        KeepsApart { setting: "global:0x0010".into(), apart: vec![1], untick_sets: Some(0) },
        KeepsApart { setting: "global:0x0020".into(), apart: vec![1, 2], untick_sets: None },
    ]);
    assert!(made(serde_json::json!({})).keeps_apart.is_empty());
}

/// `at_most` and `at_least`, as the kit writes them on two limits the camera keeps in order: the other limit, and
/// `moves_it` where a proof showed the camera move it (false without it). Without the fields, a setting is no limit.
#[test]
fn two_limits_name_each_other() {
    let lower = made(serde_json::json!({ "at_most": { "setting": "global:0x0002", "moves_it": true } }));
    let upper = made(serde_json::json!({ "key": "global:0x0002", "at_least": { "setting": "global:0x0001" } }));
    assert_eq!(lower.at_most, Some(OtherLimit { setting: "global:0x0002".into(), moves_it: true }));
    assert_eq!(upper.at_least, Some(OtherLimit { setting: "global:0x0001".into(), moves_it: false }));
    assert!(lower.at_least.is_none() && upper.at_most.is_none());
    let plain = made(serde_json::json!({}));
    assert!(plain.at_most.is_none() && plain.at_least.is_none());
}

/// The a1 II's definition carries how far each focus frame travels, as the kit writes it: the spot's places with
/// their limits by area and Aspect Ratio (Spot M's X from 80 to 560 at 3:2 and 16:9, 50 to 590 at 4:3), each Custom
/// box's places with the bounds the box stays inside, its size setting and each ratio's picture with the sizes the
/// rule was tried at, the in-use box with every Custom area; each coordinate names its other one and Aspect Ratio. Every place carries it, the grip-up copies among them (the spot's four places, each box's
/// four and the box in use), and no other setting does. Without the field, a setting holds no frame.
#[test]
fn the_a1_ii_definition_says_how_far_each_focus_frame_travels() {
    let s = embedded();
    let by = |k: &str| s.settings.iter().find(|x| x.key == k).unwrap_or_else(|| panic!("{k}"));
    let spot = by("set:0x01be").frame.as_ref().expect("the spot's level X");
    assert_eq!((spot.axis.as_str(), spot.with.as_str(), spot.by.as_deref()), ("x", "set:0x01c4", Some("global:0x01fe")));
    // Spot M across: the same at 3:2 and 16:9, wider at 4:3 and 1:1 (Aspect Ratio's codes 0 3:2, 1 4:3, 2 16:9, 3 1:1)
    let m = |f: &Frame, code: i64| f.limits.iter().find(|l| l.areas.iter().any(|a| a == "Spot: M") && l.when.contains(&code)).unwrap().range;
    assert_eq!([0, 1, 2, 3].map(|c| m(spot, c)), [Some((80, 560)), Some((50, 590)), Some((80, 560)), Some((51, 589))]);
    let y = by("set:0x01c4").frame.as_ref().unwrap();
    assert_eq!((y.axis.as_str(), y.with.as_str()), ("y", "set:0x01be"));
    assert_eq!([0, 1, 2, 3].map(|c| m(y, c)), [Some((72, 408)), Some((72, 408)), Some((41, 439)), Some((72, 408))]);
    assert!(spot.limits.iter().all(|l| l.areas.contains(&"Spot: M".to_string()) == l.areas.contains(&"Tracking: Spot M".to_string())));
    let boxed = by("set:0x1333").frame.as_ref().expect("Custom 1's level X");
    // at 3:2 the rule proved across every width, at the other ratios at the default sizes only
    let pic = |when: Vec<i64>, fraction: (i64, i64)| FramePicture { when, fraction, sizes_tried: vec![168, 402], sizes_range: None };
    let across = FramePicture { when: vec![0], fraction: (1, 1), sizes_tried: vec![], sizes_range: Some((28, 548)) };
    assert_eq!(boxed.limits, vec![FrameLimit { areas: vec!["Custom 1".into(), "Tracking: Custom 1".into()], when: vec![], range: None,
        inside: Some((46.25, 593.75)), size: Some("set:0x14b6".into()), sizes_tried: vec![], grid: Some(640),
        pictures: vec![across, pic(vec![1], (8, 9)), pic(vec![2], (1, 1)), pic(vec![3], (2, 3))] }]);
    // the size records: each box's width 28 to 548 and height 32 to 396
    assert_eq!([by("set:0x14b6").range, by("set:0x14b4").range, by("set:0x148a").range], [Some((28, 548)), Some((32, 396)), Some((28, 548))]);
    let in_use = by("set:0x1329").frame.as_ref().expect("the box in use's Y");
    assert_eq!((in_use.axis.as_str(), in_use.limits[0].size.as_deref(), in_use.limits[0].areas.len()), ("y", Some("set:0x1488"), 6));
    assert_eq!(in_use.limits[0].pictures.iter().map(|p| (p.when.clone(), p.fraction)).collect::<Vec<_>>(), vec![(vec![0], (1, 1)), (vec![1, 3], (1, 1)), (vec![2], (27, 32))]);
    let up = by("set:0x01c2").frame.as_ref().expect("the spot's grip-up X");
    assert_eq!((up.with.as_str(), m(up, 0)), ("set:0x01c8", Some((80, 560))));
    let up_box = by("set:0x133d").frame.as_ref().expect("Custom 1's grip-up Y");
    assert_eq!((up_box.with.as_str(), up_box.limits[0].inside, up_box.limits[0].size.as_deref()), ("set:0x1337", Some((41.875, 438.125)), Some("set:0x14b4")));
    assert_eq!(s.settings.iter().filter(|x| x.frame.is_some()).count(), 34);
    assert!(made(serde_json::json!({})).frame.is_none());
    // how a section's shooting mode picks the limits: a memory set's mode is the one camera.memory_sets.modes lists
    // it under; the spots and the box in use take 16:9's in Movie (measured) and in S&Q (inferred), whatever Aspect
    // Ratio the set holds, Custom 1-3's own places have limits in Stills only, and Time-lapse has none
    assert_eq!([1, 4, 7, 10].map(|n| s.camera.memory_mode(n)), [Some("Stills"), Some("Movie"), Some("S&Q"), Some("Time-lapse")]);
    let modes = |f: &Frame| f.in_modes.iter().map(|m| (m.modes.join(","), m.as_value, m.inferred)).collect::<Vec<_>>();
    let all = vec![("Stills".to_string(), None, false), ("Movie".to_string(), Some(2), false), ("S&Q".to_string(), Some(2), true)];
    assert_eq!((modes(spot), modes(y), modes(up), modes(in_use)), (all.clone(), all.clone(), all.clone(), all));
    assert_eq!((modes(boxed), modes(up_box)), (vec![("Stills".to_string(), None, false)], vec![("Stills".to_string(), None, false)]));
    assert_eq!(s.settings.iter().filter(|x| x.frame.as_ref().is_some_and(|f| f.in_modes.iter().any(|m| m.modes == ["Movie"]))).count(), 10);
    assert_eq!([spot.picks(Some("Stills"), Some(1)), spot.picks(Some("Movie"), Some(0)), spot.picks(Some("S&Q"), Some(3)),
        spot.picks(Some("Time-lapse"), Some(0)), spot.picks(None, Some(0)), spot.picks(Some("Stills"), None)],
        [Some((Some(1), false)), Some((Some(2), false)), Some((Some(2), true)), None, None, None]);
    assert_eq!([boxed.picks(Some("Stills"), Some(2)), boxed.picks(Some("Movie"), Some(2)), boxed.picks(Some("S&Q"), Some(2))], [Some((Some(2), false)), None, None]);
    assert_eq!(in_use.picks(Some("Movie"), Some(3)), Some((Some(2), false)));
    // without in_modes every section reads by; without by the limits hold whatever the settings
    let plain = Frame { in_modes: vec![], ..spot.clone() };
    assert_eq!((plain.picks(None, Some(3)), plain.picks(Some("Movie"), None)), (Some((Some(3), false)), None));
    assert_eq!(Frame { by: None, ..plain }.picks(Some("Movie"), None), Some((None, false)));
}

/// A focus frame's coordinate that does not hold together refuses the whole definition, saying why: an axis not x
/// or y, another coordinate the definition lacks or that does not name it back, a limit that is neither a range
/// within the setting's own nor a box's bounds with its size, a size setting the definition lacks, shooting modes
/// that are not the camera's or not as its other coordinate's. The a1 II's, as the kit writes it, is taken.
#[test]
fn a_frame_that_does_not_hold_together_refuses_the_definition() {
    let with = |key: &'static str, f: serde_json::Value| a1_with(move |v| {
        for s in v["settings"].as_array_mut().unwrap() {
            if s["key"] == key { s["frame"] = f.clone(); }
        }
    });
    let spot = |limits: serde_json::Value| serde_json::json!({ "axis": "x", "with": "set:0x01c4", "limits": limits });
    let m = serde_json::json!([{ "areas": ["Spot: M"], "range": [80, 560] }]);
    let by_modes = |in_modes: serde_json::Value| serde_json::json!({ "axis": "x", "with": "set:0x01c4", "by": "global:0x01fe", "in_modes": in_modes,
        "limits": [{ "areas": ["Spot: M"], "when": [0, 1, 2, 3], "range": [80, 560] }] });
    assert!(Schema::from_text(&a1_text()).is_ok());
    for (key, f, words) in [
        ("set:0x01be", serde_json::json!({ "axis": "z", "with": "set:0x01c4", "limits": m }), "not x or y"),
        ("set:0x01be", serde_json::json!({ "axis": "x", "with": "set:0x7ffe", "limits": m }), "holds no set:0x7ffe"),
        ("set:0x01be", serde_json::json!({ "axis": "x", "with": "set:0x01c6", "limits": m }), "is not its other coordinate"),
        ("set:0x01be", spot(serde_json::json!([{ "areas": ["Spot: M"], "range": [80, 900] }])), "neither a range within its own"),
        ("set:0x01be", spot(serde_json::json!([{ "areas": ["Spot: M"], "range": [560, 80] }])), "neither a range within its own"),
        ("set:0x01be", spot(serde_json::json!([{ "areas": ["Spot: M"], "range": [80, 560], "inside": [46, 594], "size": "set:0x14b6" }])), "neither a range"),
        ("set:0x1333", serde_json::json!({ "axis": "x", "with": "set:0x1339", "limits": [{ "areas": ["Custom 1", "Tracking: Custom 1"], "inside": [46, 594] }] }), "neither a range"),
        ("set:0x1333", serde_json::json!({ "axis": "x", "with": "set:0x1339", "limits": [{ "areas": ["Custom 1", "Tracking: Custom 1"], "inside": [46, 594], "size": "set:0x7ffe" }] }), "holds no set:0x7ffe, its box's size"),
        ("set:0x1333", serde_json::json!({ "axis": "x", "with": "set:0x1339", "limits": [{ "areas": [], "inside": [46, 594], "size": "set:0x14b6" }] }), "names no area"),
        ("set:0x01be", serde_json::json!({ "axis": "x", "with": "set:0x01c4", "by": "global:0x01fe", "limits": m }), "does not name values of global:0x01fe"),
        ("set:0x01be", serde_json::json!({ "axis": "x", "with": "set:0x01c4", "by": "global:0x01fe", "limits": [{ "areas": ["Spot: M"], "when": [9], "range": [80, 560] }] }), "does not name values of global:0x01fe"),
        ("set:0x01be", serde_json::json!({ "axis": "x", "with": "set:0x01c4", "by": "global:0x7ffe", "limits": m }), "holds no global:0x7ffe, the setting its limits depend on"),
        ("set:0x1333", serde_json::json!({ "axis": "x", "with": "set:0x1339", "by": "global:0x01fe", "limits": [{ "areas": ["Custom 1", "Tracking: Custom 1"], "inside": [46.25, 593.75], "size": "set:0x14b6" }] }), "do not fit its grid"),
        ("set:0x1333", serde_json::json!({ "axis": "x", "with": "set:0x1339", "by": "global:0x01fe", "limits": [{ "areas": ["Custom 1", "Tracking: Custom 1"], "inside": [46.25, 700], "size": "set:0x14b6", "grid": 640, "pictures": [{ "when": [0], "fraction": [1, 1] }] }] }), "do not fit its grid"),
        ("set:0x1333", serde_json::json!({ "axis": "x", "with": "set:0x1339", "by": "global:0x01fe", "limits": [{ "areas": ["Custom 1", "Tracking: Custom 1"], "inside": [46.25, 593.75], "size": "set:0x14b6", "grid": 640, "pictures": [{ "when": [0], "fraction": [3, 2] }] }] }), "do not fit its grid"),
        ("set:0x1333", serde_json::json!({ "axis": "x", "with": "set:0x1339", "limits": [{ "areas": ["Custom 1", "Tracking: Custom 1"], "inside": [46.25, 593.75], "size": "set:0x14b6" }] }), "by the same setting"),
        // shooting modes: the camera's, each in one entry, each as a value of by and inferred only beside one, the
        // other coordinate's the same
        ("set:0x01be", by_modes(serde_json::json!([{ "modes": ["Cinema"] }])), "shooting modes Cinema are not the camera's"),
        ("set:0x01be", by_modes(serde_json::json!([{ "modes": ["Movie"], "as": 9 }])), "shooting modes Movie are not the camera's"),
        ("set:0x01be", by_modes(serde_json::json!([{ "modes": ["Movie"], "inferred": true }])), "shooting modes Movie are not the camera's"),
        ("set:0x01be", by_modes(serde_json::json!([{ "modes": ["Stills"] }, { "modes": ["Stills"], "as": 2 }])), "shooting modes Stills are not the camera's"),
        ("set:0x01be", by_modes(serde_json::json!([{ "modes": ["Stills"] }])), "by the same setting and modes"),
    ] {
        let e = Schema::from_text(&with(key, f.clone())).unwrap_err();
        assert!(e.contains("holds a focus frame's coordinate, but") && e.contains(words), "{f}: {e}");
    }
}

/// A proof as the lean definition says it: the values it checked, or a scale sampled and whether on one line; the
/// badge counts the values checked, or says "sampled". The evidence a format-1 proof carried (its run, day, menu
/// rows, name sources, the count of samples) is no field of the editor's, and the shipped definition holds none.
#[test]
fn a_lean_proof_says_which_values_it_checked() {
    let s = made(serde_json::json!({ "values": [[0, "Alpha"], [1, "Bravo"], [2, "Charlie"], [3, "Delta"]],
        "proved": { "values": [0, 1, 3] } }));
    assert_eq!(s.proof_badge().0, "Proved on the camera (3/4)");
    assert!(s.established(3) && !s.established(2));
    let picker = made(serde_json::json!({ "values": [[0, "Alpha"], [1, "Bravo"]], "proved": { "values": [0, 1], "sampled": { "linear": null } } }));
    assert_eq!(picker.proof_badge().0, "Proved on the camera (sampled)");
    assert!(picker.established(1));
    let range = made(serde_json::json!({ "values": [], "range": [0, 10], "proved": { "sampled": { "linear": true } } }));
    assert!(range.established(7) && range.proof_badge().0 == "Proved on the camera (sampled)");
    let v: serde_json::Value = serde_json::from_str(&a1_text()).unwrap();
    for x in v["settings"].as_array().unwrap() {
        for k in ["source", "note_evidence", "in_sets_proved", "menu_blocked"] {
            assert!(x.get(k).is_none(), "{} carries {k}", x["key"]);
        }
        if let Some(p) = x.get("proved") {
            assert!(p.as_object().unwrap().keys().all(|k| k == "values" || k == "shared" || k == "sampled"), "{} proved: {p}", x["key"]);
            assert!(p.get("shared").is_none_or(|m| m == &serde_json::json!(true)), "{} proved: {p}", x["key"]);
        }
    }
}

/// A list proved partly on another setting (`proved.shared`, docs/decisions/0025): its listed values are offered
/// and pass the write check as any proved value, but the setting says the list was proved partly elsewhere and
/// never which values (`maybe_lent` holds for every listed value, none outside the list). A definition without the
/// field, written before it, reads as before; the field is a setting's, never a value's.
#[test]
fn a_list_proved_partly_on_another_setting_says_so_and_never_which_values() {
    let lent = made(serde_json::json!({ "values": [[0, "Alpha"], [1, "Bravo"], [2, "Charlie"], [3, "Delta"]],
        "proved": { "values": [0, 1, 2], "shared": true } }));
    assert!(lent.list_shared() && lent.established(2) && lent.checked_on_camera(2, 0) && lent.offered(false).len() == 3);
    assert!(lent.maybe_lent(0) && lent.maybe_lent(2) && !lent.maybe_lent(3), "every listed value, none outside the list");
    assert_eq!(lent.proof_badge().0, format!("Proved on the camera (3/4, {SHARED_LIST_WORDS})"));
    let sample = made(serde_json::json!({ "values": [[0, "Alpha"], [1, "Bravo"]],
        "proved": { "values": [0, 1], "shared": true, "sampled": { "linear": null } } }));
    assert_eq!(sample.proof_badge().0, format!("Proved on the camera (sampled, {SHARED_LIST_WORDS})"));
    let older = made(serde_json::json!({ "values": [[0, "Alpha"], [1, "Bravo"]], "proved": { "values": [0, 1] } }));
    assert!(!older.list_shared() && !older.maybe_lent(0) && older.proof_badge().0 == "Proved on the camera (2/2)");
    assert!(!made(serde_json::json!({ "values": [[0, "Alpha"]] })).maybe_lent(0), "no proof, no list");
}

/// What "unmapped" means, in the words the window and the page show (docs/decisions/0027): no menu row found that
/// changes the record, so what it holds is not known, and a change is unproved and at the user's own risk; true of
/// every record no setting names, so neither says whether one ever changed, nor counts or names any, nor which files.
#[test]
fn unmapped_says_what_it_means_and_nothing_of_one_record() {
    for words in [UNMAPPED_WORDS, UNMAPPED_PAGE_WORDS] {
        for said in ["the mapping found no menu row that changes", "does not know what", "not proved on the camera", "your own risk"] {
            assert!(words.contains(said), "{said}: {words}");
        }
        assert!(!words.chars().any(|c| c.is_ascii_digit()), "no count: {words}");
        for unsaid in ["never seen", "never changed", "settings file", "download"] {
            assert!(!words.to_lowercase().contains(unsaid), "{unsaid}: {words}");
        }
    }
    assert!(UNMAPPED_PAGE_WORDS.contains("test an edited") && UNMAPPED_PAGE_WORDS.contains("one change at a time"));
}

/// What the write window judges by (`checked_on_camera`): a value a proof established, in a set the proof reaches,
/// of a setting not disputed; a setting with no proof checks nothing, though it offers every value (`established`).
/// And where no menu writes a setting (`not_on_camera_in`): everywhere, or in the memory sets `unproved_sets` names.
#[test]
fn checked_on_the_camera_is_what_a_proof_established() {
    let proved = made(serde_json::json!({ "proved": { "values": [0, 1] },
        "unproved_sets": { "sets": [4, 5], "kind": "not_on_camera", "why": "Only the stills memories write it." } }));
    assert!(proved.checked_on_camera(0, 0) && proved.checked_on_camera(1, 1));
    assert!(!proved.checked_on_camera(2, 0), "a value its proof did not establish");
    assert!(!proved.checked_on_camera(0, 4), "a memory set no proof reaches");
    assert_eq!((proved.not_on_camera_in(4), proved.not_on_camera_in(0)), (Some("Only the stills memories write it."), None));
    let unproved = made(serde_json::json!({}));
    assert!(unproved.established(2) && !unproved.checked_on_camera(2, 0), "offered, but not checked");
    let mut disputed = proved.clone();
    disputed.disputed = true;
    assert!(!disputed.checked_on_camera(0, 0));
    let unverified = made(serde_json::json!({ "values": [[0, "Alpha"], [1, "Bravo"]], "proved": { "values": [0, 1], "evidence_tier": "unverified" } }));
    assert!(unverified.established(1), "unverified values are still offered");
    assert!(!unverified.checked_on_camera(0, 0), "unverified never passes checked_on_camera");
    assert_eq!(unverified.proof_badge(), ("Not yet proved on camera".into(), "no"));
    let nowhere = made(serde_json::json!({ "unproved_reason": { "kind": "not_on_camera", "why": "PP7 is not on this body's menu." } }));
    assert_eq!((nowhere.not_on_camera_in(0), nowhere.not_on_camera_in(3)), (Some("PP7 is not on this body's menu."), Some("PP7 is not on this body's menu.")));
    let other = made(serde_json::json!({ "unproved_reason": { "kind": "state", "why": "A flag." } }));
    assert_eq!(other.not_on_camera_in(0), None, "another kind of reason locks nothing");
    // copies, as the kit writes them
    let main = made(serde_json::json!({ "copies": ["global:0x0002", "global:0x0003"] }));
    let copy = made(serde_json::json!({ "copy_of": "global:0x0001" }));
    assert_eq!((main.copies.len(), copy.copy_of.as_deref()), (2, Some("global:0x0001")));
    assert!(made(serde_json::json!({})).copies.is_empty() && made(serde_json::json!({})).copy_of.is_none());
}

/// The sample is known by its header (`Definitions::is_sample`): the model and save time of the sample beside a
/// definition, read with that definition's block. A file with another save time, or of another model, is not it;
/// a definition beside which no sample lies names none.
#[test]
fn the_sample_is_known_by_its_header() {
    let (ship, user) = (scratch("sample_marks"), scratch("sample_marks_user"));
    std::fs::write(ship.join("ILCE-1M2_fw4.00.json"), a1_text()).unwrap();
    let d = Definitions::load(Some(ship.clone()), vec![], user.clone(), &[]);
    assert!(d.sample_marks.is_empty(), "no sample beside the definition");
    std::fs::write(ship.join("ILCE-1M2_fw4.00.DAT"), sample_bytes()).unwrap();
    let d = Definitions::load(Some(ship.clone()), vec![], user.clone(), &[]);
    assert_eq!(d.sample_marks.len(), 1);
    let block = Arc::new(embedded().camera.file.unwrap());
    let sample = CamSet::parse(&sample_bytes(), &block).unwrap();
    assert!(d.is_sample(&sample));
    let mut later = sample.clone();
    let at = block.saved.at.at(later.header.len()).unwrap();
    later.header[at] = later.header[at].wrapping_add(1);
    assert!(!d.is_sample(&later), "another save time: a camera's own file");
    assert!(!d.is_sample(&CamSet::parse(&retitled(&sample_bytes(), b"ILCE-0X0", [4, 0, 0]), &block).unwrap()), "another model");
    let _ = (std::fs::remove_dir_all(ship), std::fs::remove_dir_all(user));
}

/// The camera's menus (`camera.menus`): which hold a setting's row, the setting as a menu lays it out field by field
/// (`place_in`, a null `under_option` too), records of one name on one row, and one menu or none: no choice.
#[test]
fn a_setting_in_the_cameras_menus() {
    let s = |more: serde_json::Value| -> Setting {
        let mut v = serde_json::json!({ "key": "global:0x0001", "area": "global", "id": 1, "name": "Audio", "tab": "Shooting", "group": "Audio",
            "order": 1, "in_sets": false, "scalar": true, "values": [], "row": ["Audio"], "row_at": [5] });
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        serde_json::from_value(v).unwrap()
    };
    let menus = serde_json::json!([{ "name": "Still", "modes": ["Stills"] }, { "name": "Movie", "modes": ["Movie"] }, { "name": "S&Q", "modes": ["S&Q", "Time-lapse"] }]);
    let cam: Camera = serde_json::from_value(serde_json::json!({ "menus": menus })).unwrap();
    assert_eq!(cam.menu_list().len(), 3);
    assert_eq!(cam.menu_of_mode("Time-lapse").map(|m| m.name.as_str()), Some("S&Q"));
    // the menus that hold its row: its row_menus; without them row_mode's menu, else the first; and its row_places'
    let named = s(serde_json::json!({ "row_menus": ["Movie", "S&Q", "Gone"] }));
    assert_eq!(cam.menus_of(&named), ["Movie", "S&Q"], "a name of no menu left out");
    let audio = s(serde_json::json!({ "row_mode": "Movie", "row_places": { "S&Q": { "row": ["Audio Settings", "Audio"], "row_at": [3, 0], "row_group": "Sound" } } }));
    assert_eq!(cam.menus_of(&audio), ["Movie", "S&Q"]);
    assert_eq!(cam.menus_of(&s(serde_json::json!({}))), ["Still"]);
    assert!(cam.menus_of(&s(serde_json::json!({ "row": [], "row_at": [] }))).is_empty(), "placed nowhere");
    // as a menu lays it out: its place there field by field, no other mode's menu named, that menu alone
    let p = audio.place_in("S&Q");
    assert_eq!((p.row.clone(), p.row_at.clone(), p.row_group.as_deref(), p.row_tab.as_deref(), p.row_mode.as_deref()), (vec!["Audio Settings".to_string(), "Audio".into()], vec![3, 0], Some("Sound"), None, None));
    assert_eq!((p.row_menus.clone(), p.shown_in.as_deref(), p.name.as_str(), p.key.as_str()), (vec!["S&Q".to_string()], Some("S&Q"), "Audio", "global:0x0001"));
    assert_eq!(p.place_in("S&Q").row, p.row, "laid out once");
    let q = audio.place_in("Movie");
    assert_eq!((q.row.clone(), q.row_mode.as_deref()), (vec!["Audio".to_string()], None));
    // a menu's place with no option above it (`"under_option": null`) where its own place is under one; a field left
    // out keeps the top-level one (page file, finding C1)
    let pp = s(serde_json::json!({ "under_option": "PP2", "row_places": { "S&Q": { "row": ["Black Level"], "row_at": [7], "under_option": null }, "Movie": { "row": ["Black Level"], "row_at": [7] } } }));
    assert_eq!((pp.place_in("S&Q").under_option, pp.place_in("Movie").under_option.as_deref(), pp.place_in("Still").under_option.as_deref()), (None, Some("PP2"), Some("PP2")));
    // two records of one name on one row are one row, whichever menus name them (what an edit writes together does
    // not depend on the menus); laid out for two menus, two rows
    let (a, b) = (s(serde_json::json!({ "row_menus": ["Still"] })), s(serde_json::json!({ "key": "global:0x0002", "id": 2, "row_menus": ["Movie"] })));
    assert!(a.same_row(&b) && a.links_with(&b));
    assert!(!a.place_in("Still").same_row(&b.place_in("Movie")) && a.place_in("Still").same_row(&b.place_in("Still")));
    // one menu, or none: no choice of menu
    let one: Camera = serde_json::from_value(serde_json::json!({ "menus": [{ "name": "Still", "modes": ["Stills"] }] })).unwrap();
    assert!(one.menu_list().is_empty() && one.menus_of(&a).is_empty() && Camera::default().menu_list().is_empty());
    assert_eq!((one.text.menus_label(), one.text.menus_hover().ends_with("This changes nothing in the file.")), ("Camera menu:", true));
}

/// `not_offered`: a value the camera's menus never offer is left out of the choice whatever "Offer values…" says,
/// is not counted among the values Expert mode would bring back, and its acceptance says why; a held one (a
/// factory value the camera writes itself) stays offered. The shipped definition marks the stills dials' surplus functions
/// and ISO AUTO Minimum's factory ISO 64, held.
#[test]
fn a_value_the_menus_never_offer_is_left_out_unless_held() {
    let s: Setting = serde_json::from_value(serde_json::json!({
        "key": "global:0x0001", "area": "global", "id": 1, "name": "Dial", "tab": "Setup", "group": "Dial",
        "order": 1, "in_sets": false, "scalar": true, "values": [[0, "A"], [1, "B"], [2, "C"], [3, "D"]],
        "proved": { "values": [0, 3] },
        "not_offered": [{ "value": 1, "label": "B", "why": "Not on its list." },
                        { "value": 3, "label": "D", "why": "The factory value.", "held": true }]
    })).unwrap();
    let vals = |all| s.offered(all).into_iter().map(|(v, _)| v).collect::<Vec<_>>();
    assert_eq!(vals(false), vec![0], "only truly offerable proved values");
    assert_eq!(vals(true), vec![0, 2], "B and held factory D are never offered, Expert mode's \"Offer values…\" or not");
    assert_eq!((s.hidden_unproved(false), s.hidden_unproved(true)), (1, 0), "only C waits for \"Offer values…\"");
    assert_eq!(s.never_offered(1).map(|n| n.why.as_str()), Some("Not on its list."));
    assert!(s.never_offered(3).is_none() && !s.offerable(3), "a held factory value is accepted by the camera, never offered as a choice");
    assert_eq!(s.acceptance(1).as_deref(), Some("the camera's menus never offer this value; the camera may refuse a file holding it"));
    assert!(s.acceptance(3).is_none(), "the factory value, which the camera writes itself");
    let shipped = embedded();
    let dial = shipped.settings.iter().find(|x| x.key == "global:0x0407").expect("Front dial (M mode)");
    for all in [false, true] {
        assert!(!dial.offered(all).iter().any(|(v, _)| [198, 861].contains(v)), "Audio Rec Level and Follow Custom are on no stills dial's list");
    }
    let min = shipped.settings.iter().find(|x| x.key == "global:0x0dfa").expect("ISO AUTO Minimum");
    assert!(min.not_offered.iter().any(|n| n.value == 3 && n.held) && !min.offerable(3));
    assert!(min.never_offered(2).is_some() && min.never_offered(4).is_some(), "ISO 50 and 80 are not on its list");
}

/// The gate outside Expert mode reads the proofs (`established`): a setting with no proof offers every value; in a
/// proved one a value is established when its proof lists it (`proved.values`: the kit lists there what a proof
/// chose and what it named from the camera's own word), or by a scale sampled on a line, which establishes every
/// value and every number of a range; a value the proof does not list is not established, and the hidden count and
/// the acceptance say so in the gate's words. A format-1 proof's evidence (`names`, `inferred`, `run`, `date`) and an
/// old `observed` list are no fields of the editor's: a name source establishes nothing any more.
#[test]
fn a_value_is_established_by_its_proof_not_by_a_list_of_held_values() {
    let mut values: Vec<serde_json::Value> = (0..=21).map(|v| serde_json::json!([v, format!("V{v}")])).collect();
    values.retain(|v| v[0].as_i64().is_some_and(|n| n == 1 || (10..=16).contains(&n) || n >= 20));
    let setting = |proved: serde_json::Value| -> Setting { serde_json::from_value(serde_json::json!({
        "key": "global:0x0001", "area": "global", "id": 1, "name": "Dial", "tab": "Setup", "group": "Dial",
        "order": 1, "in_sets": false, "scalar": true, "values": values, "observed": [21], "proved": proved
    })).unwrap() };
    let s = setting(serde_json::json!({ "values": [1, 10, 11, 12, 13, 14, 15], "names": { "16": "two readers" } }));
    for v in [1, 10, 11, 12, 13, 14, 15] {
        assert!(s.established(v), "{v} is listed");
    }
    assert!(!s.established(16), "a name source of an old definition establishes nothing");
    assert!(!s.established(20) && !s.established(21), "a value the proof does not list (the old observed list is ignored)");
    assert_eq!(s.proof_badge().0, format!("Proved on the camera (7/{})", values.len()));
    assert_eq!((s.hidden_unproved(false), s.hidden_unproved(true)), (3, 0));
    assert_eq!(s.offered(false).len(), values.len() - 3);
    assert_eq!(s.acceptance(21).as_deref(), Some("not checked on the camera yet; the camera may refuse a file holding it"));
    assert!(s.acceptance(10).is_none() && s.acceptance(1).is_none());
    let line = setting(serde_json::json!({ "sampled": { "linear": true } }));
    assert!(line.established(21) && line.hidden_unproved(false) == 0, "a scale sampled on a line establishes every value");
    let bent = setting(serde_json::json!({ "sampled": { "linear": false } }));
    assert!(!bent.established(21) && bent.hidden_unproved(false) == values.len(), "samples off a line establish none of the values between");
    let unproved: Setting = serde_json::from_value(serde_json::json!({
        "key": "global:0x0002", "area": "global", "id": 2, "name": "Knob", "tab": "Setup", "group": "Dial",
        "order": 2, "in_sets": false, "scalar": true, "values": [[0, "A"], [1, "B"]], "observed": [0]
    })).unwrap();
    assert!(unproved.established(1) && unproved.hidden_unproved(false) == 0 && unproved.acceptance(1).is_none(),
        "no proof: nothing is known, and every value is offered");
    let mut range = setting(serde_json::json!({ "sampled": { "linear": true } }));
    range.range = Some((0, 639));
    range.values.clear();
    assert!(range.established(321), "a range sampled on a line: every number in it");
    // the shipped definition: every My Menu place lists "(empty)", its code named by a hand table; no proof chose it
    // on any place, so it is offered outside Expert mode exactly where a held not-offered mark says the camera holds
    // it from the factory, never on the hand table's name alone (docs/decisions/0025); and each place's list, the Add
    // Item proofs' codes named in all 42, was proved partly on another place, which the place says
    let shipped = embedded();
    let mm = shipped.camera.my_menu.as_ref().expect("the a1 II's My Menu");
    let places: Vec<&Setting> = shipped.settings.iter().filter(|x| x.area == "global" && mm.records.contains(&x.id) && x.index.is_some()).collect();
    assert_eq!(places.len(), 42);
    assert!(places.iter().all(|x| x.label_for(mm.empty) == Some("(empty)") && x.offered(true).iter().any(|(v, _)| *v == mm.empty)
        && x.established(mm.empty) == x.not_offered.iter().any(|n| n.value == mm.empty && n.held)),
        "every My Menu place lists \"(empty)\", offered outside Expert mode only where a held mark says the camera holds it");
    assert!(places.iter().all(|x| x.list_shared()), "every My Menu place's list proved partly on another place");
    // every Fn Menu place offers the functions its picker lists on the camera, the codes its group's walks proved
    // (72, 72 and 33), and no code a spelling fix alone once named (a Custom Key's "Regist. Face Priority", 1008)
    // and every playback Custom Key the 38 functions its picker lists, lent from the AEL key's full walk
    let keys: Vec<&Setting> = shipped.settings.iter().filter(|x| ["global:0x0441", "global:0x043a", "global:0x043b", "global:0x043c", "global:0x043d", "global:0x043e", "global:0x0442", "global:0x1244"].contains(&x.key.as_str())).collect();
    let walked: std::collections::BTreeSet<i64> = keys.iter().filter_map(|x| x.proved.as_ref()).flat_map(|p| p.values.iter().copied()).collect();
    assert_eq!((keys.len(), walked.len()), (8, 38));
    for x in &keys {
        assert_eq!(x.offered(false).into_iter().map(|(v, _)| v).collect::<std::collections::BTreeSet<i64>>(), walked, "{}", x.key);
    }
    for (rec, n) in [(0x0445u16, 72usize), (0x0451, 72), (0x12e7, 33)] {
        let fn_places: Vec<&Setting> = shipped.settings.iter().filter(|x| x.area == "global" && x.id == rec && x.index.is_some()).collect();
        let walked: std::collections::BTreeSet<i64> = fn_places.iter().filter_map(|x| x.proved.as_ref()).flat_map(|p| p.values.iter().copied()).collect();
        assert_eq!((fn_places.len(), walked.len()), (12, n), "0x{rec:04x}");
        for x in &fn_places {
            let offered: std::collections::BTreeSet<i64> = x.offered(false).into_iter().map(|(v, _)| v).collect();
            assert_eq!(offered, walked, "{}", x.key);
            assert!(x.offered(false).iter().filter(|(_, l)| l == "Regist. Face Priority").count() <= 1, "{}", x.key);
        }
    }
}

/// The shipped set and the user's folder: the user's definition of the same model and firmware is used in place
/// of the shipped one, a file that is not a definition is listed as not used, and a second file of the same
/// model and firmware in one folder is not used either.
#[test]
fn the_users_folder_overrides_the_shipped_set() {
    let (ship, user) = (scratch("ship"), scratch("user"));
    std::fs::copy(shipped().join("ILCE-1M2_fw4.00.json"), ship.join("ILCE-1M2_fw4.00.json")).unwrap();
    let d = Definitions::load(Some(ship.clone()), vec![ship.clone()], user.clone(), &[]);
    assert_eq!(d.list.len(), 1);
    assert!(d.find("ILCE-1M2", "4.00").unwrap().origin.is_shipped());
    assert!(d.rejected.is_empty() && d.misnamed.is_empty());
    assert_eq!(d.works_with(), vec!["ILCE-1M2 · α1 II (firmware 4.00)".to_string()], "a built-in one by its model and firmware");
    assert_eq!(d.magic_len(), 5, "a file's first bytes read to tell a settings file: SONY1 at 0x00");
    // the user's copy, one setting renamed
    let name = embedded().settings[0].name.clone();
    let mine = a1_with(|v| v["settings"][0]["name"] = "Renamed by me".into());
    std::fs::write(user.join("ILCE-1M2_fw4.00.json"), &mine).unwrap();
    std::fs::write(user.join("notes.json"), "{\"a\": 1}").unwrap();
    std::fs::write(user.join("newer.json"), a1_with(|v| v["definition_format"] = 9.into())).unwrap();
    std::fs::write(user.join("zz_copy.json"), &mine).unwrap();
    let d = Definitions::load(Some(ship.clone()), vec![], user.clone(), &[]);
    let used = d.find("ILCE-1M2", "4.00").unwrap();
    assert_eq!(used.origin, Origin::User(user.join("ILCE-1M2_fw4.00.json")));
    assert!(used.overrides && used.settings[0].name == "Renamed by me");
    let built_in = d.shipped("ILCE-1M2", "4.00").unwrap();
    assert!(built_in.overridden && built_in.settings[0].name == name, "the shipped one stays as it was, for the sample");
    assert_eq!(d.in_use().count(), 1);
    assert_eq!(d.works_with(), vec!["ILCE-1M2 · α1 II (firmware 4.00, yours, in place of the built-in one)".to_string()], "the model code with the name photographers know (camera.display_name); the user's own in Settings' words");
    assert_eq!((d.model_words("ILCE-1M2"), d.model_words("ILCE-0000")), ("ILCE-1M2 · α1 II".to_string(), "ILCE-0000".to_string()));
    let why = |f: &str| d.rejected.iter().find(|(p, _)| p.ends_with(f)).map(|(_, w)| w.clone()).unwrap_or_default();
    assert!(why("notes.json").contains("no settings list"));
    assert!(why("newer.json").contains("needs a newer Camset Editor"));
    assert!(why("zz_copy.json").contains("defined already by ILCE-1M2_fw4.00.json"), "{}", why("zz_copy.json"));
    // no shipped folder at all: only the user's
    let d = Definitions::load(None, vec![ship.join("missing")], user.clone(), &[]);
    assert_eq!(d.list.len(), 1);
    assert!(!d.list[0].overrides);
    assert_eq!(d.works_with(), vec!["ILCE-1M2 · α1 II (firmware 4.00, added by you)".to_string()], "the user's own, with no built-in one");
    // a definition under another name is used, and the name it should have is said
    std::fs::remove_file(user.join("ILCE-1M2_fw4.00.json")).unwrap();
    let d = Definitions::load(None, vec![], user.clone(), &[]);
    assert_eq!(d.misnamed, vec![(user.join("zz_copy.json"), "ILCE-1M2_fw4.00.json".to_string())]);
    let _ = std::fs::remove_dir_all(&ship);
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn a_set_setting_says_where_no_proof_reaches_it() {
    let s = embedded();
    let raw_ap = s.settings.iter().find(|x| x.key == "set:0x0180@260").unwrap();
    assert!(raw_ap.unproved_in(4).is_none());
    let raw = s.settings.iter().find(|x| x.key == "set:0x0180@262").unwrap();
    assert_eq!(raw.proof_badge_in(4).0, "Not on this camera in this memory set");
    assert_eq!(raw.proof_badge_in(1).0, raw.proof_badge().0);
    assert!(raw.unproved_in(0).is_none());
}

/// Every kind of reason the definition schema allows (`unproved_reason.kind`) has words of its own, for the live
/// settings and for a memory set, none of them the words of a kind this editor does not know; the shipped
/// definition's settings with a reason show those words, its why on hover.
#[test]
fn each_reason_kind_has_its_own_words() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("schemas").join("definition.schema.json");
    let schema: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let setting = &schema["$defs"]["setting"]["properties"];
    let kinds: Vec<&str> = setting["unproved_reason"]["properties"]["kind"]["enum"].as_array().unwrap()
        .iter().map(|k| k.as_str().unwrap()).collect();
    assert_eq!(setting["unproved_sets"]["properties"]["kind"]["enum"], setting["unproved_reason"]["properties"]["kind"]["enum"]);
    assert!(kinds.len() >= 7, "{kinds:?}");
    for in_set in [false, true] {
        let words: std::collections::BTreeSet<String> = kinds.iter().map(|k| unproved_words(k, in_set)).collect();
        assert_eq!(words.len(), kinds.len(), "one wording per kind: {words:?}");
        assert!(!words.contains(&unproved_words("a kind from a newer definition", in_set)));
        assert!(words.iter().all(|w| w.contains("this memory set") == in_set), "{words:?}");
    }
    let s = embedded();
    let shown: std::collections::BTreeSet<&str> = s.settings.iter().filter(|x| x.proved.is_none())
        .filter_map(|x| x.unproved_reason.as_ref()).map(|u| u.kind.as_str()).collect();
    for kind in ["not_on_camera", "state", "equipment", "network"] {
        assert!(shown.contains(kind), "the shipped definition has a reason of kind {kind}: {shown:?}");
        let x = s.settings.iter().find(|x| x.proved.is_none() && x.unproved_reason.as_ref().is_some_and(|u| u.kind == kind)).unwrap();
        assert_eq!(x.proof_badge(), (unproved_words(kind, false), "na"));
        assert!(!x.unproved_reason.as_ref().unwrap().why.is_empty(), "{} says why", x.key);
    }
}

/// Focus Area as the camera lays it out (`option_tree`): its main options, Spot with its sizes in the camera's
/// order, the flat labels kept in `values`; choosing an option keeps the choice held when it is one of its own,
/// else takes its first; a tree that does not fit the values is not used, and the flat list is shown.
#[test]
fn focus_area_is_nested_as_on_the_camera() {
    let s = embedded();
    let fa = s.settings.iter().find(|x| x.key == "global:0x0f46").unwrap();
    let tree = fa.option_tree().expect("the shipped definition nests Focus Area");
    let mains: Vec<&str> = tree.iter().map(|n| n.label.as_str()).collect();
    assert_eq!(mains, ["Wide", "Zone", "Center Fix", "Spot", "Expand Spot", "Custom", "Tracking"]);
    let spot = &tree[3];
    assert_eq!(spot.options.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>(), ["XL", "L", "M", "S", "XS"]);
    let m = spot.options[2].0;
    assert_eq!(fa.label_for(m), Some("Spot: M"), "the flat label stays the value's own");
    let all: Vec<i64> = fa.values.iter().map(|(v, _)| *v).collect();
    assert_eq!(spot.pick(Some(m), &all), Some(m), "already on Spot: its size stays");
    let wide = tree[0].value.unwrap();
    assert_eq!(spot.pick(Some(wide), &all), Some(spot.options[0].0), "from Wide: the first size");
    assert_eq!(spot.pick(Some(wide), &[m]), Some(m), "the first size the editor offers");
    assert_eq!(tree[0].pick(Some(m), &all), Some(wide));
    assert!(fa.nests_option("Spot") && fa.nests_option("Spot: M") && !fa.nests_option("Wide"));
    // a tree that does not fit: a value twice, a value missing, no option with choices
    let mut bad = fa.clone();
    bad.option_tree[0].value = bad.option_tree[3].options.first().map(|(v, _)| *v);
    assert!(bad.option_tree().is_none());
    let mut bad = fa.clone();
    bad.option_tree.remove(0);
    assert!(bad.option_tree().is_none());
    let mut bad = fa.clone();
    bad.option_tree.retain(|n| !n.is_nest());
    assert!(bad.option_tree().is_none());
    // a setting the camera lists flat has none
    let wb = s.settings.iter().find(|x| x.key == "global:0x0367").unwrap();
    assert!(wb.option_tree.is_empty() && wb.option_tree().is_none() && !wb.nests_option("Fluor.: Warm White"));
}

#[test]
fn a_help_file_replaces_the_schemas_help() {
    let mut s = embedded();
    let key = s.settings[0].key.clone();
    let dir = std::env::temp_dir().join(format!("camset_help_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = serde_json::json!({"model": s.model, "firmware": s.layouts[0].firmware, "source": "a test",
        "settings": {key.clone(): {"help": "From the help file.", "option_help": [[1, "One."]]}}});
    std::fs::write(dir.join(s.help_file_name()), file.to_string()).unwrap();
    s.apply_help(&[dir.join("missing"), dir.clone()]);
    let set = s.settings.iter().find(|x| x.key == key).unwrap();
    assert_eq!(set.help, "From the help file.");
    assert!(set.help_from_file);
    assert_eq!(set.option_help(1), Some("One."));
    assert!(s.help_src.ends_with("(a test)"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_help_file_keeps_the_definitions_own_words_where_it_has_none() {
    // text by text: the file's help is the camera's, and where the file holds none the definition's own words stay
    let mut s = embedded();
    for (i, set) in s.settings.iter_mut().take(3).enumerate() {
        set.help = format!("Own words {i}.");
        set.option_help = vec![(0, format!("Own option {i}."))];
    }
    let keys: Vec<String> = s.settings.iter().take(3).map(|x| x.key.clone()).collect();
    let dir = std::env::temp_dir().join(format!("camset_help_own_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = serde_json::json!({"model": s.model, "firmware": s.layouts[0].firmware, "source": "a test",
        "settings": {keys[0].clone(): {"help": "The camera's words."}, keys[1].clone(): {"option_help": [[0, "The camera's option."]]}}});
    std::fs::write(dir.join(s.help_file_name()), file.to_string()).unwrap();
    s.apply_help(std::slice::from_ref(&dir));
    let get = |k: &str| s.settings.iter().find(|x| x.key == k).unwrap();
    assert_eq!((get(&keys[0]).help.as_str(), get(&keys[0]).help_from_file, get(&keys[0]).option_help(0)), ("The camera's words.", true, Some("Own option 0.")));
    assert_eq!((get(&keys[1]).help.as_str(), get(&keys[1]).help_from_file, get(&keys[1]).option_help(0)), ("Own words 1.", false, Some("The camera's option.")));
    assert_eq!((get(&keys[2]).help.as_str(), get(&keys[2]).help_from_file), ("Own words 2.", false));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Option help goes value by value: the file's text for a value where it has one, else the definition's own; a
/// value only the file has is added; and each says whose (`option_help_from_file`).
#[test]
fn option_help_is_replaced_value_by_value() {
    let mut s = embedded();
    s.settings[0].option_help = vec![(0, "Own zero.".into()), (1, "Own one.".into())];
    let key = s.settings[0].key.clone();
    let dir = scratch("help_by_value");
    let file = serde_json::json!({"model": s.model, "firmware": s.layouts[0].firmware, "source": "a test",
        "settings": {key: {"option_help": [[1, "The camera's one."], [2, "The camera's two."], [0, ""]]}}});
    std::fs::write(dir.join(s.help_file_name()), file.to_string()).unwrap();
    s.apply_help(std::slice::from_ref(&dir));
    let set = &s.settings[0];
    assert_eq!((set.option_help(0), set.option_help(1), set.option_help(2)), (Some("Own zero."), Some("The camera's one."), Some("The camera's two.")));
    assert_eq!(set.option_help_from_file, vec![1, 2], "an empty text is not the camera's");
    assert!(!set.help_from_file, "no help for the setting itself in the file");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A help file is used only for the camera it says it is for: one named for this definition that carries another
/// model, or another firmware of the same model, or names neither, or is not a help file, is not used and says
/// why, and the definition's own words stay; a fitting file in a later folder is used.
#[test]
fn a_help_file_is_used_only_for_the_camera_it_says_it_is_for() {
    let mut base = embedded();
    base.settings[0].help = "Own words.".into();
    base.settings[0].option_help = vec![(0, "Own option.".into())];
    let key = base.settings[0].key.clone();
    let (dir, good) = (scratch("help_refused"), scratch("help_fitting"));
    let name = base.help_file_name();
    let body = |model: Option<&str>, fw: Option<&str>| {
        let mut v = serde_json::json!({"source": "a test",
            "settings": {key.clone(): {"help": "Another camera's words.", "option_help": [[0, "Another camera's option."]]}}});
        if let Some(m) = model { v["model"] = m.into(); }
        if let Some(f) = fw { v["firmware"] = f.into(); }
        v.to_string()
    };
    let neither = "it does not say which camera it is for (its model and firmware)";
    for (text, why) in [
        (body(Some("ILCE-0X0"), Some("4.00")), "it is for the ILCE-0X0 firmware 4.00, not the ILCE-1M2 firmware 4.00"),
        (body(Some("ILCE-1M2"), Some("3.00")), "it is for the ILCE-1M2 firmware 3.00, not the ILCE-1M2 firmware 4.00"),
        (body(None, None), neither),
        (body(Some("ILCE-1M2"), None), neither),
        ("{ not json".to_string(), "it does not read as a help file"),
    ] {
        let mut s = base.clone();
        std::fs::write(dir.join(&name), text).unwrap();
        s.apply_help(std::slice::from_ref(&dir));
        let set = &s.settings[0];
        assert_eq!((set.help.as_str(), set.option_help(0)), ("Own words.", Some("Own option.")), "{why}");
        assert!(s.settings.iter().all(|x| !x.help_from_file && x.option_help_from_file.is_empty()), "{why}");
        assert!(s.help_src.is_empty(), "{why}");
        assert_eq!(s.help_refused, vec![(dir.join(&name), why.to_string())]);
        assert_eq!(s.help_refusals(), vec![format!("Help file not used: {name}: {why}. The help shown is Camset's own, from the definition, where it has some.")]);
    }
    // the refused file first, a fitting one in the next folder: that one is used, and the refused one still named
    std::fs::write(good.join(&name), serde_json::json!({"model": "ILCE-1M2", "firmware": "4.00", "source": "a test",
        "settings": {key.clone(): {"help": "This camera's words."}}}).to_string()).unwrap();
    let mut s = base.clone();
    s.apply_help(&[dir.clone(), good.clone()]);
    assert_eq!((s.settings[0].help.as_str(), s.settings[0].help_from_file), ("This camera's words.", true));
    assert_eq!(s.help_refused.len(), 1);
    assert!(s.help_refusals()[0].ends_with("which is for this camera, is used instead."), "{:?}", s.help_refusals());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&good);
}

/// The owner's rule ("a new user with a different camera shouldn't get the a1 II help"): a made-up second
/// camera's definition beside the shipped ILCE-1M2 one gets none of the ILCE-1M2's help file, which is not named
/// for it, nor of a copy renamed for it, which says inside whose it is; nor does another firmware of the ILCE-1M2.
/// The ILCE-1M2's own definition still gets it.
#[test]
fn another_cameras_definition_gets_none_of_the_a1s_help() {
    let (user, help) = (scratch("help_other_user"), scratch("help_other_help"));
    let bare = |model: &str, fw: &str| a1_with(|v| {
        v["model"] = model.into(); v["layouts"][0]["model"] = model.into(); v["layouts"][0]["firmware"] = fw.into();
        v["camera"]["model"] = model.into();
        for s in v["settings"].as_array_mut().unwrap() {
            let o = s.as_object_mut().unwrap();
            o.remove("help");
            o.remove("option_help");
        }
    });
    std::fs::write(user.join("ILCE-0X0_fw4.00.json"), bare("ILCE-0X0", "4.00")).unwrap();
    std::fs::write(user.join("ILCE-1M2_fw3.00.json"), bare("ILCE-1M2", "3.00")).unwrap();
    let all: serde_json::Map<String, serde_json::Value> = embedded().settings.iter()
        .map(|s| (s.key.clone(), serde_json::json!({"help": "The a1 II's words.", "option_help": [[0, "An a1 II option."]]}))).collect();
    let a1s = serde_json::json!({"model": "ILCE-1M2", "firmware": "4.00", "source": "a test", "settings": all}).to_string();
    std::fs::write(help.join("help_ILCE-1M2_fw4.00.json"), &a1s).unwrap();
    let none_of_it = |s: &Schema| s.settings.iter().all(|x| x.help.is_empty() && x.option_help.is_empty() && !x.help_from_file && x.option_help_from_file.is_empty());
    let d = Definitions::load(Some(shipped()), vec![shipped()], user.clone(), std::slice::from_ref(&help));
    let a1 = d.find("ILCE-1M2", "4.00").unwrap();
    assert!(a1.settings.iter().all(|x| x.help == "The a1 II's words." && x.help_from_file && x.option_help_from_file.contains(&0)));
    for (model, fw) in [("ILCE-0X0", "4.00"), ("ILCE-1M2", "3.00")] {
        let other = d.find(model, fw).unwrap();
        assert!(none_of_it(other) && other.help_src.is_empty() && other.help_refused.is_empty(), "{model} {fw}");
    }
    // the a1 II's file copied under the other two's names: refused for what it says inside
    std::fs::write(help.join("help_ILCE-0X0_fw4.00.json"), &a1s).unwrap();
    std::fs::write(help.join("help_ILCE-1M2_fw3.00.json"), &a1s).unwrap();
    let d = Definitions::load(Some(shipped()), vec![shipped()], user.clone(), std::slice::from_ref(&help));
    for (model, fw) in [("ILCE-0X0", "4.00"), ("ILCE-1M2", "3.00")] {
        let other = d.find(model, fw).unwrap();
        assert!(none_of_it(other) && other.help_src.is_empty(), "{model} {fw}");
        assert_eq!(other.help_refused, vec![(help.join(other.help_file_name()), format!("it is for the ILCE-1M2 firmware 4.00, not the {model} firmware {fw}"))]);
    }
    assert!(d.find("ILCE-1M2", "4.00").unwrap().help_refused.is_empty());
    let _ = std::fs::remove_dir_all(&user);
    let _ = std::fs::remove_dir_all(&help);
}

#[test]
fn schema_without_camera_loads_and_hides_features() {
    let s = Schema::from_text(&a1_with(|v| { v.as_object_mut().unwrap().remove("camera"); })).expect("a schema without \"camera\" must load");
    let c = &s.camera;
    assert!(c.model.is_none() && c.section_counts.is_empty() && c.file.is_none());
    assert!(c.main_tiles.is_none() && c.my_menu.is_none() && c.memory_sets.is_none());
    assert!(c.dial().is_empty() && !c.is_dial(1));
    assert!(c.link_warnings("network", |_| Some(1)).is_empty());
    assert!(c.link_warnings("usb", |_| Some(1)).is_empty());
    assert!(c.volatile_records.is_empty() && c.tab_colors.is_empty() && c.families.is_empty());
    assert!(c.text.save_load_path.is_none() && c.text.max_settings_files_on_card.is_none());
    assert!(c.text.connect_usb_steps.is_empty() && c.text.connect_network_steps.is_empty() && c.text.address_hint.is_none());
    assert_eq!(c.target_name(0), "Live settings");
    assert_eq!(c.target_name(2), "Set 2");
    assert!(c.exposure.is_none());
}

#[test]
fn exposure_page_names_real_records() {
    let s = embedded();
    let Some(ex) = &s.camera.exposure else { return };
    let get = |k: &str| s.settings.iter().find(|x| x.key == k);
    let sides = [(&ex.aperture, crate::stops::Side::Aperture), (&ex.shutter, crate::stops::Side::Shutter), (&ex.iso, crate::stops::Side::Iso)];
    let mut keys = vec![ex.mode_key.as_str(), ex.memory_mode_key.as_str(), ex.comp_key.as_str(), ex.step_key.as_str()];
    for (side, kind) in sides {
        keys.extend([side.key.as_str(), side.memory_key.as_str(), side.memory_numerator_key.as_str(), side.memory_denominator_key.as_str(), side.scale_key.as_str()]);
        for l in &side.limits {
            keys.extend([l.min_key.as_str(), l.max_key.as_str(), l.key.as_str()]);
            assert!(["always", "camera", "camera_iso_auto"].contains(&l.applies.as_str()), "{}: applies {:?}", l.name, l.applies);
        }
        // the scale spans at least a few stops of the record's own labels
        let sc = get(&side.scale_key).unwrap_or_else(|| panic!("scale key {:?}", side.scale_key));
        let st: Vec<f64> = sc.values.iter().filter_map(|(_, l)| crate::stops::stops(kind, l)).collect();
        assert!(st.len() >= 5, "{:?}: {} labels read as stops", side.scale_key, st.len());
    }
    for k in keys.into_iter().filter(|k| !k.is_empty()) {
        assert!(get(k).is_some(), "exposure key {k} is not in the schema");
    }
    // every exposure mode the mode records can hold says who sets what
    for k in [&ex.mode_key, &ex.memory_mode_key] {
        for (_, label) in &get(k).unwrap().values {
            let c = ex.control.get(label).unwrap_or_else(|| panic!("mode {label:?} has no control entry"));
            for w in [&c.aperture, &c.shutter] {
                assert!(w == "you" || w == "camera", "{label}: {w:?}");
            }
        }
    }
}

#[test]
fn camera_definition_drives_names_and_warnings() {
    let s = embedded();
    let c = &s.camera;
    let Some(m) = &c.memory_sets else { return }; // a definition without memories names nothing
    for &d in &m.dial {
        assert!(c.is_dial(d));
        let want = m.short_names.get(&d.to_string()).cloned().unwrap_or_else(|| d.to_string());
        assert_eq!(c.short_name(d), want);
    }
    // every tile key names a setting in the schema
    if let Some(t) = &c.main_tiles {
        for tile in t.0.iter().flat_map(|set| set.tiles.iter()) {
            for k in tile.keys.iter().chain(&tile.memory_keys).chain(&tile.numerator_key).chain(&tile.denominator_key) {
                assert!(s.settings.iter().any(|x| &x.key == k), "tile {} key {k} is not in the schema", tile.caption);
            }
        }
    }
    // a grouped record warns only when every record of its group fails
    let net: Vec<&LinkRecord> = c.link_records.iter().filter(|r| r.link == "network").collect();
    if let Some(g) = net.iter().find_map(|r| r.group.clone()) {
        let members: Vec<u16> = net.iter().filter(|r| r.group.as_ref() == Some(&g)).map(|r| r.record).collect();
        let all_ok = |id: u16| net.iter().find(|r| r.record == id).and_then(|r| r.ok_values.first().copied());
        let bad = |id: u16| net.iter().find(|r| r.record == id).map(|r| (0..100).find(|v| !r.ok_values.contains(v)).unwrap());
        assert!(c.link_warnings("network", all_ok).is_empty());
        let first = members[0];
        assert!(c.link_warnings("network", |id| if id == first { bad(id) } else { all_ok(id) }).is_empty() || members.len() == 1);
        assert!(!c.link_warnings("network", |id| if members.contains(&id) { bad(id) } else { all_ok(id) }).is_empty());
    }
}

#[test]
fn camera_definition_knows_the_sample_files() {
    let s = embedded();
    if s.camera.model.is_none() { return; }
    // the files in private/ (when it is there) whose headers name this definition's model and firmware, chosen by
    // what their headers say, never by their names; the built-in sample always
    let mut files = crate::camset::tests::private_files(crate::camset::tests::of_the_definition);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    files.push(root.join("editor").join("definitions").join("ILCE-1M2_fw4.00.DAT"));
    for f in files.iter().map(|p| p.display().to_string()) {
        let Ok(d) = std::fs::read(&f) else { continue };
        let c = CamSet::parse(&d, &Arc::new(s.camera.file.clone().unwrap())).unwrap();
        assert!(s.camera.knows(&c), "{f}");
        let other = Camera { model: Some("another body".into()), ..s.camera.clone() };
        assert!(!other.knows(&c));
    }
}

/// The editor's built-in sample.
fn sample_bytes() -> Vec<u8> {
    std::fs::read(shipped().join("ILCE-1M2_fw4.00.DAT")).unwrap()
}

/// `d` with its model, firmware and video system bytes changed (the firmware's two, then the video system's: the
/// ILCE-1M2's block reads them at 0x36-0x38), both checksums worked out again under the ILCE-1M2's block.
fn retitled(d: &[u8], model: &[u8], fw: [u8; 3]) -> Vec<u8> {
    let mut c = CamSet::parse(d, &Arc::new(embedded().camera.file.unwrap())).unwrap();
    c.header[5..0x15].fill(0);
    c.header[5..5 + model.len()].copy_from_slice(model);
    c.header[0x36..0x39].copy_from_slice(&fw);
    c.to_bytes()
}

/// A file picks its definition by trial (docs/decisions/0019, 0020): its model and firmware, else the nearest
/// firmware of its model, else none; two definitions sharing one container pick by model; a file no block holds
/// is refused; a damaged one too.
#[test]
fn a_file_picks_its_definition() {
    let (ship, user) = (scratch("pick_ship"), scratch("pick_user"));
    std::fs::write(ship.join("ILCE-1M2_fw4.00.json"), a1_text()).unwrap();
    // the same body at firmware 3.00, and another model (made up) sharing the container
    std::fs::write(ship.join("ILCE-1M2_fw3.00.json"), a1_with(|v| v["layouts"][0]["firmware"] = "3.00".into())).unwrap();
    std::fs::write(ship.join("ILCE-0X0_fw1.00.json"), a1_with(|v| {
        v["model"] = "ILCE-0X0".into(); v["layouts"][0]["model"] = "ILCE-0X0".into(); v["layouts"][0]["firmware"] = "1.00".into();
        v["camera"]["model"] = "ILCE-0X0".into(); v["settings"][0]["name"] = "The other body's".into();
    })).unwrap();
    let d = Definitions::load(Some(ship.clone()), vec![], user.clone(), &[]);
    assert_eq!(d.list.len(), 3, "{:?}", d.rejected);
    let name = |o: &Opened| o.def.map(|i| (d.list[i].model.clone(), d.list[i].firmware().to_string()));
    let sample = sample_bytes();
    let o = d.open(&sample, false).unwrap();
    assert_eq!((name(&o), &o.how), (Some(("ILCE-1M2".into(), "4.00".into())), &Match::Exact));
    // firmware 4.00 saved with the camera on PAL: the same firmware, its own definition
    let o = d.open(&retitled(&sample, b"ILCE-1M2", [4, 0, 1]), false).unwrap();
    assert_eq!((name(&o), &o.how, o.set.firmware().as_str()), (Some(("ILCE-1M2".into(), "4.00".into())), &Match::Exact, "4.00"));
    assert_eq!(o.set.video_system(), Some((1, Some("PAL".into()))));
    // firmware 3.00 on PAL (03 00 01, which the old reading took for 3.01): its own definition too
    let o = d.open(&retitled(&sample, b"ILCE-1M2", [3, 0, 1]), false).unwrap();
    assert_eq!((name(&o), &o.how), (Some(("ILCE-1M2".into(), "3.00".into())), &Match::Exact));
    // firmware 3.01: the nearest is 3.00
    let o = d.open(&retitled(&sample, b"ILCE-1M2", [3, 1, 0]), false).unwrap();
    assert_eq!((name(&o), &o.how), (Some(("ILCE-1M2".into(), "3.00".into())), &Match::Near { file_fw: "3.01".into() }));
    // 3.50: as near to 3.00 as to 4.00, so the newer
    let o = d.open(&retitled(&sample, b"ILCE-1M2", [3, 50, 0]), false).unwrap();
    assert_eq!(name(&o), Some(("ILCE-1M2".into(), "4.00".into())));
    // another model sharing the container: its own definition
    let o = d.open(&retitled(&sample, b"ILCE-0X0", [1, 0, 0]), false).unwrap();
    assert_eq!((name(&o), &o.how), (Some(("ILCE-0X0".into(), "1.00".into())), &Match::Exact));
    // a model no definition covers: read with the container's framing, nothing named
    let o = d.open(&retitled(&sample, b"ILCE-9Z9", [4, 0, 0]), false).unwrap();
    assert_eq!((o.def, &o.how, o.set.model().as_str()), (None, &Match::None, "ILCE-9Z9"));
    assert_eq!(o.set.layout(), CamSet::read(&sample, &Arc::new(embedded().camera.file.unwrap())).unwrap().layout());
    // first bytes no block holds, a damaged file, and no definition at all
    let mut other = sample.clone();
    other[..5].copy_from_slice(b"SONY2");
    assert_eq!(d.open(&other, false).unwrap_err(), CamSetError::NotCamSet);
    let mut older = b"SON?!".to_vec();
    older.resize(9216, 0);
    assert_eq!(d.open(&older, false).unwrap_err(), CamSetError::OlderFormat);
    assert!(!d.is_settings_file(&other) && d.is_settings_file(&sample));
    let mut damaged = sample.clone();
    damaged[0x100] ^= 0xff;
    assert!(matches!(d.open(&damaged, false), Err(CamSetError::BadChecksum { .. } | CamSetError::BadMarker(_))));
    let none = Definitions::load(None, vec![], user.clone(), &[]);
    assert_eq!(none.open(&sample, false).unwrap_err(), CamSetError::NotCamSet, "with no definition loaded, no file opens");
    // a definition without a file block describes no file
    std::fs::write(user.join("ILCE-1M2_fw4.00.json"), a1_with(|v| { v["camera"].as_object_mut().unwrap().remove("file"); })).unwrap();
    let d = Definitions::load(Some(ship.clone()), vec![], user.clone(), &[]);
    let o = d.open(&sample, false).unwrap();
    assert_eq!(name(&o), Some(("ILCE-1M2".into(), "3.00".into())), "the user's 4.00 describes no file: the nearest that does");
    let o = d.open(&sample, true).unwrap();
    assert_eq!((name(&o), &o.how), (Some(("ILCE-1M2".into(), "4.00".into())), &Match::Exact), "shipped only, as the sample is read");
    let _ = std::fs::remove_dir_all(&ship);
    let _ = std::fs::remove_dir_all(&user);
}

/// The settings shown in Expert mode only are the definition's `expert` ones: exactly those the editor once
/// picked by their names (derived copies, flags, alternate numberings), the rule moved and the set not, and My
/// Menu's places (the live settings of the records `camera.my_menu` names), which the My Menu page edits.
#[test]
fn expert_settings_are_the_definitions() {
    let s = embedded();
    let places = s.camera.my_menu.as_ref().map(|m| m.records.clone()).unwrap_or_default();
    let by_name = |x: &Setting| (x.area == "global" && places.contains(&x.id))
        || (x.name.to_lowercase().contains("(copy") && x.copy_of.is_none());
    // the definition's flags are the truth (the kit's rule may flag more); the old name rule's set stays inside them
    let flagged: Vec<&str> = s.settings.iter().filter(|x| x.expert).map(|x| x.key.as_str()).collect();
    let named: Vec<&str> = s.settings.iter().filter(|x| by_name(x)).map(|x| x.key.as_str()).collect();
    let missing: Vec<&&str> = named.iter().filter(|k| !flagged.contains(k)).collect();
    assert!(missing.is_empty(), "named as Expert but not flagged: {missing:?}");
    assert!(!flagged.is_empty() && flagged.len() < s.settings.len());
}

/// Memory-set wording and columns come from the definition; without them, the editor's own plain fallbacks.
#[test]
fn memory_sets_words_and_columns() {
    let c = embedded().camera;
    assert_eq!((c.short_name(0), c.short_name(2), c.short_name(5)), ("Live".to_string(), "Still 2".to_string(), "Movie 2".to_string()));
    assert_eq!((c.short_name(8), c.short_name(12)), ("S&Q 2".to_string(), "TL 3".to_string()));
    assert_eq!((c.target_name(1), c.target_name(4), c.target_name(7), c.target_name(10)),
        ("Still Memory 1".to_string(), "Movie Memory 1".to_string(), "S&Q Memory 1".to_string(), "Time-lapse Memory 1".to_string()));
    assert_eq!(c.modes().iter().map(|(m, _)| *m).collect::<Vec<_>>(), ["Stills", "Movie", "S&Q", "Time-lapse"], "ordered by their first set");
    let (has_live, groups) = c.grouped_sections(&(0..=12).collect::<Vec<_>>());
    assert!(has_live && groups.len() == 4);
    assert_eq!((groups[0].0, groups[0].1.as_slice()), (Some("Stills"), &[1, 2, 3][..]));
    assert_eq!((groups[3].0, groups[3].1.as_slice()), (Some("Time-lapse"), &[10, 11, 12][..]));
    assert_eq!((c.slot_in_mode_label("Stills", 1), c.slot_in_mode_label("Time-lapse", 12)), ("1".to_string(), "3".to_string()));
    assert_eq!((c.bank_range_label("Stills", &[1, 2, 3]), c.bank_range_label("Time-lapse", &[10, 11, 12])),
        ("Stills (1–3)".to_string(), "Time-lapse (1–3)".to_string()));
    assert_eq!(c.start_columns(false), [0, 1, 2, 3]);
    assert_eq!(c.start_columns(true), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
    assert_eq!(c.more_columns_modes(), Some(("Stills".into(), "Movie".into())));
    assert_eq!(c.text.memories_title.as_deref(), Some("Memories {list}"));
    // a definition that names short labels of its own, and none of the rest
    let m = MemorySets { dial: vec![1], short_names: [("1".to_string(), "MR1".to_string())].into(), ..Default::default() };
    let other = Camera { memory_sets: Some(m), ..Default::default() };
    assert_eq!((other.short_name(1), other.short_name(2)), ("MR1".to_string(), "S2".to_string()));
    assert_eq!(other.bank_range_label("Custom", &[1, 2]), "Custom (MR1–S2)");
    assert_eq!(other.start_columns(true), [0, 1], "no modes: the live settings and the dial");
    assert!(other.more_columns_modes().is_none());
    assert!(Camera::default().mirrors.is_empty());
}

/// A switch's `keeps_apart` that does not hold together refuses the whole definition, saying why: values the switch
/// does not list or every one of them, a family the definition does not hold or without copies, an untick value a
/// record of the family does not hold. One as the kit writes it is taken.
#[test]
fn a_keeps_apart_that_does_not_hold_together_refuses_the_definition() {
    let with = |entry: serde_json::Value| a1_with(move |v| {
        for s in v["settings"].as_array_mut().unwrap() {
            if s["key"] == "global:0x0187" { s["keeps_apart"] = serde_json::json!([entry.clone()]); }
        }
    });
    let good = serde_json::json!({ "setting": "global:0x0367", "apart": [1], "untick_sets": 0 });
    assert!(Schema::from_text(&with(good)).is_ok());
    for (entry, words) in [
        (serde_json::json!({ "setting": "global:0x0367", "apart": [7] }), "are not some of"),
        (serde_json::json!({ "setting": "global:0x0367", "apart": [0, 1] }), "are not some of"),
        (serde_json::json!({ "setting": "global:0x7ffe", "apart": [1] }), "the definition holds no such setting"),
        (serde_json::json!({ "setting": "global:0x0182", "apart": [1] }), "lists no copies the definition holds"),
        (serde_json::json!({ "setting": "global:0x0367", "apart": [1], "untick_sets": 100000 }), "100000, is not one of"),
    ] {
        let e = Schema::from_text(&with(entry.clone())).unwrap_err();
        assert!(e.contains("keeps global:") && e.contains(words), "{entry}: {e}");
    }
    // a range: a number on its step is held, one off it is not
    let ranged = |code: i64| a1_with(move |v| {
        for s in v["settings"].as_array_mut().unwrap() {
            if s["key"] == "global:0x0187" { s["keeps_apart"] = serde_json::json!([{ "setting": "global:0x04e9[0]", "apart": [1], "untick_sets": code }]); }
        }
    });
    assert!(Schema::from_text(&ranged(0)).is_ok());
    assert!(Schema::from_text(&ranged(16)).unwrap_err().contains("16, is not one of"));
    // every shipped definition holds together, whatever keeps_apart the kit wrote into it
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions");
    for p in std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")) {
        assert!(Schema::from_file(&p).is_ok(), "{}: {:?}", p.display(), Schema::from_file(&p).err());
    }
}

/// Two limits kept in order that do not hold together refuse the whole definition, saying why: a limit the
/// definition does not hold, or that does not name this one back, two that list other values, or are kept in other
/// sets. Two as the kit writes them are taken (the a1 II's ISO Range Limit ends, by their keys here).
#[test]
fn two_limits_that_do_not_hold_together_refuse_the_definition() {
    let (lower, upper) = ("global:0x0b65", "global:0x0b63");
    let with = |f: &dyn Fn(&mut serde_json::Value)| a1_with(|v| {
        for s in v["settings"].as_array_mut().unwrap() {
            if s["key"] == lower { s["at_most"] = serde_json::json!({ "setting": upper, "moves_it": true }); }
            if s["key"] == upper { s["at_least"] = serde_json::json!({ "setting": lower }); }
            f(s);
        }
    });
    let schema = Schema::from_text(&with(&|_| {})).unwrap();
    let s = schema.settings.iter().find(|s| s.key == lower).unwrap();
    assert_eq!(s.at_most.as_ref().map(|l| (l.setting.as_str(), l.moves_it)), Some((upper, true)));
    type Change<'a> = &'a dyn Fn(&mut serde_json::Value);
    let refused: [(Change, &str); 5] = [
        (&|s| if s["key"] == lower { s["at_most"]["setting"] = "global:0x7ffe".into(); }, "the definition holds no such setting"),
        (&|s| if s["key"] == upper { s.as_object_mut().unwrap().remove("at_least"); }, "does not name it back"),
        (&|s| if s["key"] == lower { s["at_most"]["setting"] = s["key"].clone(); }, "that is the setting itself"),
        (&|s| if s["key"] == upper { s["values"].as_array_mut().unwrap().pop(); }, "the two do not list the same values"),
        (&|s| if s["key"] == upper { s["in_sets"] = (!s["in_sets"].as_bool().unwrap_or(false)).into(); }, "the two are not kept in the same sets"),
    ];
    for (f, words) in refused {
        let e = Schema::from_text(&with(f)).unwrap_err();
        assert!(e.contains("is kept at or") && e.contains(words), "{words}: {e}");
    }
}

/// An unknown kind in the file block refuses the whole definition, by name.
#[test]
fn an_unknown_file_kind_refuses_the_definition() {
    let e = Schema::from_text(&a1_with(|v| v["camera"]["file"]["header_checksum"]["kind"] = "crc32".into())).unwrap_err();
    assert!(e.contains("unknown variant `crc32`"), "{e}");
    let e = Schema::from_text(&a1_with(|v| v["camera"]["file"]["sections_start"] = "end-4".into())).unwrap_err();
    assert!(e.contains("file block does not hold together"), "{e}");
}

#[test]
fn schema_integrity_and_no_overlaps() {
    let schema = embedded();
    assert_eq!(schema.find(true, 0x0b8d).unwrap().key, "set:0x0b8d");
    assert_eq!(schema.find(false, 0x0b8d).unwrap().key, "global:0x0b8d");

    let mut seen = std::collections::HashMap::new();
    for s in &schema.settings {
        let key = (&s.area, s.id);
        let indices = seen.entry(key).or_insert_with(Vec::new);
        for prev in indices.iter() {
            match (prev, &s.index) {
                (None, None) => panic!("duplicate unindexed setting for {:?}", key),
                (None, Some(_)) | (Some(_), None) => panic!("colliding index (None vs Some) for {:?}", key),
                (Some(a), Some(b)) if a == b => panic!("duplicate index Some({}) for {:?}", a, key),
                _ => {}
            }
        }
        indices.push(s.index);
    }

    for s in &schema.settings {
        if matches!(s.size, 1 | 2 | 4) {
            let limit = 1i64 << (8 * s.size - 1);
            let bounds = -limit..=limit - 1;
            for (v, _) in &s.values {
                assert!(bounds.contains(v), "setting {} value {} out of bounds {:?}", s.key, v, bounds);
            }
            if let Some((min, max)) = s.range {
                assert!(bounds.contains(&min), "setting {} range min {} out of bounds {:?}", s.key, min, bounds);
                assert!(bounds.contains(&max), "setting {} range max {} out of bounds {:?}", s.key, max, bounds);
            }
            for v in &s.refused {
                assert!(bounds.contains(v), "setting {} refused {} out of bounds {:?}", s.key, v, bounds);
            }
        }
    }
}

/// A damaged file through the definitions (`Definitions::open`: magic, model and firmware peeked, a definition
/// picked, the records framed with its container block) never panics, and neither does what the editor asks of
/// what opens: the sample cut short, one header byte damaged (with the checksums worked out again, so another
/// model or firmware reads, or a time or name with odd bytes), random bytes behind the header, a file of no
/// sections at all.
#[test]
fn damaged_files_through_the_definitions_never_panic() {
    use crate::camset::tests::{resealed, use_all, Rng, DAMAGE};
    let ship = shipped();
    let defs = Definitions::load(Some(ship.clone()), vec![ship], scratch("hostile_user"), &[]);
    let block = embedded().camera.file.unwrap();
    let sample = sample_bytes();
    let start = 0x3c;
    let open = |what: &str, d: &[u8]| -> bool {
        let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut any = false;
            for shipped_only in [false, true] {
                if let Ok(o) = defs.open(d, shipped_only) {
                    use_all(&o.set);
                    if let Some(s) = o.def.and_then(|i| defs.list.get(i)) {
                        let _ = (s.layout(&o.set.layout_signature()), s.camera.knows(&o.set), s.model_words());
                    }
                    any = true;
                }
            }
            any
        }));
        opened.unwrap_or_else(|_| panic!("opening panicked on {what}"))
    };
    assert!(open("the sample", &sample));
    let mut lengths: Vec<usize> = (0..start + 256).collect();
    lengths.extend((start + 256..sample.len()).step_by(4999));
    for n in lengths {
        assert!(!open(&format!("the sample cut to {n} bytes"), &sample[..n]), "cut to {n} bytes: refused");
    }
    for at in 0..start {
        for damage in DAMAGE {
            let mut d = sample.clone();
            d[at] = damage(d[at]);
            let _ = open(&format!("header byte 0x{at:02x} damaged"), &d);
            let _ = open(&format!("header byte 0x{at:02x} damaged, resealed"), &resealed(&block, d));
        }
    }
    let mut rng = Rng(0x5eed);
    for i in 0..300 {
        let mut d = sample[..start].to_vec();
        let n = rng.below(2000);
        d.extend(rng.bytes(n));
        let _ = open(&format!("random bytes behind the header #{i}"), &resealed(&block, d));
    }
    // the header and the trailer's checksum, no sections: it opens, and holds nothing
    let empty = resealed(&block, [&sample[..start], &[0u8; 4][..]].concat());
    assert!(open("a file of no sections", &empty));
    assert!(defs.open(&empty, false).unwrap().set.sections.is_empty());
}

#[test]
fn minimal_setting_null_rewritten_hex_and_mirror_checks() {
    let s: Setting = serde_json::from_str(r#"{
        "key":"global:0x01d8","area":"global","id":472,"name":"Test","tab":"Shooting","group":"Exposure",
        "rewritten":null,
        "inactive_when":{"record":1,"values":[0]},
        "text":{}
    }"#).unwrap();
    assert_eq!(s.order, 0);
    assert!(s.values.is_empty() && !s.in_sets && !s.scalar && s.rewritten.is_empty());
    assert_eq!(s.record_id_hex(), "0x01d8");
    let arr: Setting = serde_json::from_str(r#"{"key":"global:0x05db[2]","area":"global","id":1499,"name":"Arr","tab":"S","group":"G","index":2}"#).unwrap();
    assert_eq!(arr.record_id_hex(), "0x05db[2]");
    let fld: Setting = serde_json::from_str(&format!(r#"{{"key":"global:0x0180@288","area":"global","id":384,"name":"Fld","tab":"S","group":"G","index":{}}}"#, crate::camset::FIELD | 288)).unwrap();
    assert_eq!(fld.record_id_hex(), "0x0180@288");

    let ship = shipped();
    let defs = Definitions::load(Some(ship.clone()), vec![ship], scratch("mirror_checks"), &[]);
    let mut valid_cam = defs.open(&sample_bytes(), false).unwrap().set;
    valid_cam.sections = (0..=4).map(|si| {
        let mut recs = Vec::new();
        if si == 0 {
            recs.push(crate::camset::Record { id: 10, elem_size: 4, count: 1, value: vec![0; 8].into() });
        } else if [1, 2, 3].contains(&si) {
            recs.push(crate::camset::Record { id: 20, elem_size: 4, count: 1, value: vec![0; 4].into() });
        }
        crate::camset::Section::new(recs)
    }).collect();
    assert_eq!(Mirror { first_section: 0, sections: vec![1, 2], live_record: 10, set_record: 20, element_bytes: Some(4), what: String::new() }.stride_in(&valid_cam), None);
    assert_eq!(Mirror { first_section: 1, sections: vec![1, 2], live_record: 10, set_record: 20, element_bytes: Some(usize::MAX), what: String::new() }.stride_in(&valid_cam), None);
    assert_eq!(Mirror { first_section: 1, sections: vec![1, 1], live_record: 10, set_record: 20, element_bytes: Some(4), what: String::new() }.stride_in(&valid_cam), None);
    assert_eq!(Mirror { first_section: 1, sections: vec![1, 3], live_record: 10, set_record: 20, element_bytes: Some(4), what: String::new() }.stride_in(&valid_cam), None);
    assert_eq!(Mirror { first_section: 1, sections: vec![1, 2], live_record: 10, set_record: 20, element_bytes: Some(4), what: String::new() }.stride_in(&valid_cam), Some(4));
}

#[test]
fn newly_probed_pal_memreg_wb_afreg_and_hold_settings() {
    let s = embedded();
    let by = |k: &str| s.settings.iter().find(|x| x.key == k).unwrap_or_else(|| panic!("missing {k}"));

    // 1. PAL records, labels, and NTSC/PAL classification (0x0494 allows PAL values in NTSC files too).
    assert_eq!(by("global:0x0202").label_for(3), Some("25p"));
    assert_eq!(by("global:0x0202").other_system(3, Some("NTSC")), Some("PAL"));
    assert_eq!(by("global:0x0202").other_system(2, Some("PAL")), Some("NTSC"));
    for k in [
        "global:0x023e", "global:0x0242", "global:0x0244", "global:0x0246",
        "global:0x1135", "global:0x1139", "global:0x113b", "global:0x113d",
    ] {
        let rec = by(k);
        assert_eq!(rec.label_for(1), Some("50p"), "{k}");
        assert_eq!(rec.other_system(1, Some("NTSC")), Some("PAL"), "{k}");
    }
    assert_eq!(by("global:0x190c").label_for(2), Some("50p"));
    assert_eq!(by("global:0x190c").label_for(4), Some("25p"));
    assert_eq!(by("global:0x190c").other_system(2, Some("NTSC")), Some("PAL"));
    assert_eq!(by("global:0x0494").values, vec![
        (0, "60p 10bit".into()), (1, "50p 10bit".into()), (2, "30p 10bit".into()),
        (3, "25p 10bit".into()), (4, "24p 10bit".into()),
    ]);
    assert_eq!(by("global:0x0494").other_system(1, Some("NTSC")), None);

    // 2. Movie raw stops (@272/@274) and all 12 memory-set live mirror copies (0x018c@272..@3794).
    for (k, off) in [("set:0x0180@272", 272u16), ("set:0x0180@274", 274u16)] {
        let rec = by(k);
        assert!(rec.expert && rec.scalar && rec.area == "set", "{k}");
        assert_eq!(rec.index, Some(crate::camset::FIELD | off), "{k}");
        assert_eq!(rec.range, Some((0, 32767)), "{k}");
        for m in 1..=3 { assert!(rec.unproved_in(m).is_some(), "{k} set {m}"); }
        for m in 4..=12 { assert!(rec.unproved_in(m).is_none(), "{k} set {m}"); }
    }
    for m in 1..=12u16 {
        for base in [272u16, 274u16] {
            let off = (m - 1) * 320 + base;
            let live = by(&format!("global:0x018c@{off}"));
            assert!(live.expert && live.index == Some(crate::camset::FIELD | off));
            if m <= 3 {
                assert!(live.unproved_reason.as_ref().is_some_and(|u| u.kind == "not_on_camera"));
            } else {
                assert!(live.proved.is_some() && live.unproved_reason.is_none(), "set {m} @ {off}");
            }
        }
    }

    // 3. Recall Custom holds (0x0c05, 0x0c09, 0x0c15, 0x0e88, 0x0e8c, 0x0e90).
    for k in ["global:0x0c05", "global:0x0c09"] {
        let iso = by(k);
        assert_eq!(iso.values.len(), 31, "{k}");
        assert_eq!(iso.label_for(4), Some("ISO 100"), "{k}");
        assert_eq!(iso.label_for(22), Some("ISO 6400"), "{k}");
        assert_eq!(iso.label_for(25), Some("ISO 12800"), "{k}");
        assert_eq!(iso.label_for(29), Some("ISO 32000"), "{k}");
    }
    assert_eq!(by("global:0x04e5").proved.as_ref().unwrap().values, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(by("global:0x0c05").proved.as_ref().unwrap().values, (4..=34).collect::<Vec<_>>());
    assert_eq!(by("global:0x0c09").proved.as_ref().unwrap().values, (4..=34).collect::<Vec<_>>());
    assert_eq!(by("global:0x0c15").values, vec![(0, "Standard".into()), (1, "Large".into())]);
    assert_eq!(by("global:0x0e88").values, vec![(0, "Hi".into()), (1, "Lo".into())]);
    assert_eq!(by("global:0x0e8c").values, vec![(0, "Hi".into()), (1, "Lo".into())]);
    assert_eq!(by("global:0x0e90").values, vec![(0, "0→-→+".into()), (1, "-→0→+".into())]);
    for k in ["global:0x0c15", "global:0x0e88", "global:0x0e8c", "global:0x0e90"] {
        assert!(by(k).proved.as_ref().is_some_and(|p| p.shared), "{k}");
    }
    let usb_res = by("global:0x02b3");
    assert_eq!(usb_res.values.len(), 10);
    assert_eq!(usb_res.proved.as_ref().unwrap().values, (0..=9).collect::<Vec<_>>());
    for k in [
        "global:0x12c4", "global:0x12c5", "global:0x12c6", "global:0x12c7",
        "global:0x1299", "global:0x129a", "global:0x129b", "global:0x129c",
        "global:0x129d", "global:0x129e",
        "global:0x03d4", "global:0x03d5", "global:0x03d6", "global:0x1014",
    ] {
        let s = by(k);
        assert!(!s.expert && s.proved.is_some(), "{k}");
    }

    // 4. Custom WB 1-3 set: records (linearized across -7000..7000) and AF Area Registration set: records.
    for (head, stills, movie) in [
        ("set:0x0c65", "set:0x0ec5", "set:0x0ec7"),
        ("set:0x0c67", "set:0x0ec9", "set:0x0ecb"),
        ("set:0x0c69", "set:0x0ecd", "set:0x0ecf"),
        ("set:0x0c83", "set:0x0efd", "set:0x0eff"),
        ("set:0x0c85", "set:0x0f01", "set:0x0f03"),
        ("set:0x0c87", "set:0x0f05", "set:0x0f07"),
    ] {
        let h = by(head);
        assert_eq!((h.area.as_str(), h.scalar, h.range, h.copy_of.as_deref()), ("set", true, Some((-7000, 7000)), None));
        let hp = h.proved.as_ref().unwrap();
        assert!(hp.values.is_empty(), "{head}");
        assert_eq!(hp.sampled.as_ref().and_then(|x| x.linear), Some(true), "{head}");
        for cp in [stills, movie] {
            let c = by(cp);
            assert_eq!((c.area.as_str(), c.copy_of.as_deref()), ("set", Some(head)), "{cp}");
            let cp_p = c.proved.as_ref().unwrap();
            assert!(cp_p.values.is_empty(), "{cp}");
            assert_eq!(cp_p.sampled.as_ref().and_then(|x| x.linear), Some(true), "{cp}");
        }
    }
    for k in ["set:0x0f3e", "set:0x0f40", "set:0x0f42"] {
        let z = by(k);
        assert_eq!((z.area.as_str(), z.values.len()), ("set", 9), "{k}");
        assert_eq!(z.proved.as_ref().unwrap().values, (0..=8).collect::<Vec<_>>(), "{k}");
    }
    for (k, hi) in [
        ("set:0x01ca", 639), ("set:0x01cc", 639), ("set:0x01ce", 639),
        ("set:0x01d0", 479), ("set:0x01d2", 479), ("set:0x01d4", 479),
    ] {
        let p = by(k);
        assert_eq!((p.area.as_str(), p.unit.as_str(), p.range), ("set", "px", Some((0, hi))), "{k}");
    }
    for k in [
        "set:0x1363", "set:0x1365", "set:0x1367", "set:0x1369", "set:0x136b", "set:0x136d",
        "set:0x136f", "set:0x1371", "set:0x1373", "set:0x1375", "set:0x1377", "set:0x1379",
        "set:0x137b", "set:0x137d", "set:0x137f", "set:0x1381", "set:0x1383", "set:0x1385",
    ] {
        assert_eq!((by(k).area.as_str(), by(k).scalar), ("set", true), "{k}");
    }
    for (k, r) in [
        ("set:0x1498", (32, 396)), ("set:0x149a", (28, 548)),
        ("set:0x149c", (32, 396)), ("set:0x149e", (28, 548)),
        ("set:0x14a0", (32, 396)), ("set:0x14a2", (28, 548)),
    ] {
        assert_eq!((by(k).area.as_str(), by(k).range), ("set", Some(r)), "{k}");
    }
    for k in ["set:0x14a4", "set:0x14a6", "set:0x14a8", "set:0x14aa", "set:0x14ac", "set:0x14ae"] {
        assert!(by(k).expert && by(k).area == "set" && by(k).range == Some((0, 4095000)), "{k}");
    }
}

#[test]
fn prefers_named_values_only_for_named_option_ranges() {
    let schema = embedded();
    let by = |key: &str| schema.settings.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("missing {key}"));
    // Named option ranges should prefer option pickers rather than raw numeric boxes
    assert!(by("global:0x0e99").prefers_named_values(), "WB A-B fine-tune (B7..A7)");
    assert!(by("global:0x0ed5").prefers_named_values(), "WB G-M fine-tune (M7..G7)");
    assert!(by("global:0x0a53[0]").prefers_named_values(), "PP Detail Adjust BW Balance (Type1..Type5)");
    assert!(by("global:0x0de4").prefers_named_values(), "Zebra Custom 1 Range (±1..±10)");
    assert!(by("global:0x0de0").prefers_named_values(), "Zebra Custom 1 Lower Limit (50+..109+)");
    // Pure numeric ranges must remain numeric controls
    assert!(!by("global:0x0de2").prefers_named_values(), "Zebra Custom 1 Standard (0..109)");
    assert!(!by("global:0x0c3f").prefers_named_values(), "Interval Rec Shots (1..9999)");
    assert!(!by("global:0x04e9[0]").prefers_named_values(), "PP Black Level (-15..15)");
}

#[test]
fn support_summary_and_entries_split_verified_and_draft_definitions() {
    let (ship, user) = (scratch("sup_ship"), scratch("sup_user"));
    std::fs::copy(shipped().join("ILCE-1M2_fw4.00.json"), ship.join("ILCE-1M2_fw4.00.json")).unwrap();
    let d1 = Definitions::load(Some(ship.clone()), vec![ship.clone()], user.clone(), &[]);
    assert_eq!(d1.support_counts(), (1, 0));
    assert_eq!(d1.support_summary(), "1 verified");
    let e1 = d1.supported_entries();
    assert_eq!(e1.len(), 1);
    assert_eq!(e1[0].1, "4.00");
    assert!(!e1[0].2);
    assert!(e1[0].3.is_empty());

    let draft_json = a1_with(|v| {
        v["layouts"][0]["firmware"] = "9.99".into();
        v["provenance"] = serde_json::json!({ "evidence_tier": "unverified" });
    });
    std::fs::write(user.join("ILCE-1M2_fw9.99.json"), draft_json).unwrap();
    let d2 = Definitions::load(Some(ship.clone()), vec![ship.clone()], user.clone(), &[]);
    assert_eq!(d2.support_counts(), (1, 1));
    assert_eq!(d2.support_summary(), "1 verified, 1 draft");
    let e2 = d2.supported_entries();
    assert_eq!(e2.len(), 2);
    let draft_entry = e2.iter().find(|e| e.1 == "9.99").expect("draft entry present");
    assert!(draft_entry.2);
    assert_eq!(draft_entry.3, "added by you");

    let _ = std::fs::remove_dir_all(&ship);
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn extreme_i64_ranges_and_apply_help_traversal_do_not_panic_or_escape() {
    let schema = embedded();
    let mut s = schema.settings.iter().find(|s| s.key == "global:0x0de4").unwrap().clone();
    s.range = Some((i64::MIN, i64::MAX));
    assert!(!s.prefers_named_values());

    let extreme = a1_with(|v| {
        for item in v["settings"].as_array_mut().unwrap() {
            if item["key"] == "global:0x04e9[0]" {
                item["range"] = serde_json::json!([i64::MIN, i64::MAX]);
            }
            if item["key"] == "global:0x0187" {
                item["keeps_apart"] = serde_json::json!([{ "setting": "global:0x04e9[0]", "apart": [1], "untick_sets": 0 }]);
            }
        }
    });
    // i64::MIN..=i64::MAX range must not overflow `(v - lo) % step`; off-grid 0 vs i64::MIN is rejected without panic
    let res = Schema::from_text(&extreme);
    assert!(res.is_ok() || res.unwrap_err().contains("keeps"));

    let outside = scratch("help_escape");
    let dir = outside.join("nested");
    std::fs::create_dir_all(&dir).unwrap();
    let evil = serde_json::json!({"model": "..", "firmware": "x", "source": "t", "settings": {}}).to_string();
    std::fs::write(outside.join("help_.._fwx.json"), evil).unwrap();

    let mut bad = schema.clone();
    bad.model = "..".into();
    if let Some(l) = bad.layouts.first_mut() {
        l.firmware = "x".into();
    }
    bad.apply_help(std::slice::from_ref(&dir));
    assert!(bad.help_refused.is_empty());
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn mixed_tier_definition_classification_and_setting_acceptance() {
    let mixed_json = a1_with(|v| {
        v["provenance"] = serde_json::json!({ "evidence_tier": "mixed" });
        let mut flipped = 0usize;
        for item in v["settings"].as_array_mut().unwrap() {
            if let Some(p) = item.get_mut("proved").and_then(|p| p.as_object_mut()) {
                if flipped < 10 {
                    p.insert("evidence_tier".into(), serde_json::json!("unverified"));
                    flipped += 1;
                }
            }
        }
        assert_eq!(flipped, 10);
    });
    let schema = Schema::from_text(&mixed_json).expect("mixed definition parses");
    assert!(schema.is_mixed_draft());
    assert!(!schema.is_unverified_draft());
    assert!(schema.has_unverified_draft());
    assert_eq!(schema.unverified_count(), 10);
    assert_eq!(schema.proved(), embedded().proved() - 10);

    let unv = schema.settings.iter().find(|s| s.proved.as_ref().is_some_and(|p| p.is_unverified())).unwrap();
    let v0 = unv.offered(false).first().map(|(v, _)| *v).unwrap_or(0);
    assert!(unv.established(v0), "unverified option remains offered");
    assert!(unv.acceptance(v0).is_some(), "unverified option emits acceptance caution");

    let (ship, user) = (scratch("tier_ship"), scratch("tier_user"));
    std::fs::copy(shipped().join("ILCE-1M2_fw4.00.json"), ship.join("ILCE-1M2_fw4.00.json")).unwrap();
    let mixed_user = a1_with(|v| {
        v["layouts"][0]["firmware"] = serde_json::json!("9.98");
        v["provenance"] = serde_json::json!({ "evidence_tier": "mixed" });
    });
    let draft_user = a1_with(|v| {
        v["layouts"][0]["firmware"] = serde_json::json!("9.99");
        v["provenance"] = serde_json::json!({ "evidence_tier": "unverified" });
    });
    std::fs::write(user.join("ILCE-1M2_fw9.98.json"), mixed_user).unwrap();
    std::fs::write(user.join("ILCE-1M2_fw9.99.json"), draft_user).unwrap();
    let defs = Definitions::load(Some(ship.clone()), vec![ship.clone()], user.clone(), &[]);
    assert_eq!(defs.support_tier_counts(), (1, 1, 1));
    assert_eq!(defs.support_summary(), "1 verified, 1 partly verified, 1 draft");
    let _ = std::fs::remove_dir_all(&ship);
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn rejects_inverted_ranges_non_positive_step_oversized_reads_and_windows_reserved_stems() {
    let inv = a1_with(|v| {
        if let Some(s) = v["settings"].as_array_mut().unwrap().iter_mut().find(|x| x["range"].is_array()) {
            s["range"] = serde_json::json!([10, 5]);
        }
    });
    assert!(Schema::from_text(&inv).unwrap_err().contains("inverted range"));

    let bad_step = a1_with(|v| {
        if let Some(s) = v["settings"].as_array_mut().unwrap().iter_mut().find(|x| x["range"].is_array()) {
            s["step"] = serde_json::json!(0);
        }
    });
    assert!(Schema::from_text(&bad_step).unwrap_err().contains("not a positive number"));

    let dir = scratch("bounded_read_test");
    let big = dir.join("big.dat");
    std::fs::write(&big, vec![0u8; 64]).unwrap();
    assert_eq!(read_bytes_bounded(&big, 64).unwrap().len(), 64);
    assert!(read_bytes_bounded(&big, 63).is_err());
    let _ = std::fs::remove_dir_all(&dir);

    for bad in ["CON", "con.json", "aux.DAT", "NUL", "COM1.txt", "LPT9"] {
        assert!(is_windows_reserved_stem(bad), "{bad}");
        assert!(!safe_file_part(bad), "{bad}");
    }
    assert!(safe_file_part("ILCE-1M2"));
}

#[test]
fn shipped_samples_prefer_verified_over_an_earlier_mixed_model() {
    let user = scratch("sample_tiers");
    let defs = Definitions::load(Some(shipped()), vec![shipped()], user.clone(), &[]);
    let samples = defs.samples();
    let mut verified = defs.list[samples[0].0].clone();
    assert!(!verified.has_unverified_draft());
    let mut mixed = verified.clone();
    verified.model = "Z".into();
    mixed.model = "A".into();
    mixed.provenance = Some(load::Provenance { evidence_tier: "mixed".into(), ..Default::default() });
    assert!(mixed.is_mixed_draft());
    let sorted = Definitions::collect_samples(&[mixed, verified]);
    assert_eq!(sorted[0].0, 1);
    let _ = std::fs::remove_dir_all(user);
}

#[test]
fn mirror_stride_in_accepts_trailing_spare_slots_and_checks_all_shipped_samples() {
    let user = scratch("w3_mirrors");
    let defs = Definitions::load(Some(shipped()), vec![shipped()], user.clone(), &[]);
    assert!(defs.rejected.is_empty(), "rejected definitions: {:?}", defs.rejected);
    assert!(defs.misnamed.is_empty(), "misnamed definitions: {:?}", defs.misnamed);
    let samples = defs.samples();
    assert!(samples.len() >= 16 && samples.len() == defs.list.len());

    let mut checked_trailing = false;
    for (idx, sample_path) in samples {
        let schema = &defs.list[idx];
        let bytes = std::fs::read(&sample_path).expect("sample .DAT readable");
        let fmt = Arc::new(schema.camera.file.clone().expect("sample definition has file format"));
        let cs = CamSet::parse(&bytes, &fmt).expect("sample .DAT parses");

        for m in &schema.camera.mirrors {
            let stride = m.stride_in(&cs).expect("mirror stride valid for shipped sample");
            if let Some(live) = cs.sections.first().and_then(|sec| sec.get(m.live_record)) {
                if let Some(max_sec) = m.sections.iter().copied().max() {
                    let span = max_sec - m.first_section + 1;
                    if live.value.len() > span * stride {
                        checked_trailing = true;
                    }
                }
            }
            let mut empty_secs = m.clone();
            empty_secs.sections.clear();
            assert_eq!(empty_secs.stride_in(&cs), None);

            let mut zero_first = m.clone();
            zero_first.first_section = 0;
            assert_eq!(zero_first.stride_in(&cs), None);
        }
    }
    assert!(checked_trailing, "at least one shipped sample exercises trailing spare mirror slots");
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn parallel_load_shares_identical_value_tables_across_settings_and_definitions() {
    let user = scratch("w1_arc_values");
    let defs = Definitions::load(Some(shipped()), vec![shipped()], user.clone(), &[]);
    assert!(defs.list.len() >= 16, "rejected={:?}", defs.rejected);
    assert!(defs.rejected.is_empty());
    assert!(defs.misnamed.is_empty());

    let mut total_non_empty = 0usize;
    let mut unique_ptrs = std::collections::HashSet::new();
    let mut ptr_by_values: std::collections::HashMap<&[(i64, String)], &crate::schema::Values> = std::collections::HashMap::new();
    for s in &defs.list {
        for setting in &s.settings {
            if setting.values.is_empty() {
                continue;
            }
            total_non_empty += 1;
            unique_ptrs.insert(Arc::as_ptr(setting.values.arc()) as *const () as usize);
            if let Some(prev) = ptr_by_values.get(setting.values.as_ref()) {
                assert!(prev.ptr_eq(&setting.values), "identical value slice should share Arc pointer ({})", setting.key);
            } else {
                ptr_by_values.insert(setting.values.as_ref(), &setting.values);
            }
        }
    }
    assert!(total_non_empty > 1000 && unique_ptrs.len() < total_non_empty / 2,
        "expected major Arc deduplication (unique={} of total={})", unique_ptrs.len(), total_non_empty);

    let cloned = defs.list[0].clone();
    let orig_first = defs.list[0].settings.iter().find(|x| !x.values.is_empty()).unwrap();
    let clone_first = cloned.settings.iter().find(|x| x.key == orig_first.key).unwrap();
    assert!(orig_first.values.ptr_eq(&clone_first.values));
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn all_shipped_definitions_satisfy_row_menus_tab_and_verified_scalar_invariants() {
    let dir = shipped();
    let mut checked = 0usize;
    let mut verified = 0usize;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let schema = Schema::from_file(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let has_menus = !schema.camera.menu_list().is_empty();
        let is_verified = !schema.is_unverified_draft() && !schema.is_mixed_draft();
        for s in &schema.settings {
            assert!(!s.tab.is_empty(), "{}: {} ({}) has empty tab", path.display(), s.key, s.name);
            if has_menus {
                let want = s.placed() && s.copy_of.is_none();
                assert_eq!(
                    !s.row_menus.is_empty(),
                    want,
                    "{}: {} ({}) row_menus={:?} placed={} copy_of={:?}",
                    path.display(),
                    s.key,
                    s.name,
                    s.row_menus,
                    s.placed(),
                    s.copy_of
                );
            }
            if is_verified && s.scalar && !s.expert && s.text.is_none() && s.placed() && s.frame.is_none() {
                let is_unbounded_reg_coord = s.group == "Focus Area"
                    && s.name.contains("box (AF Area Reg.)")
                    && s.proved
                        .as_ref()
                        .and_then(|p| p.sampled.as_ref())
                        .is_some_and(|sp| sp.linear.is_none());
                if !is_unbounded_reg_coord {
                    assert!(
                        !s.values.is_empty() || s.range.is_some(),
                        "{}: verified non-expert scalar {} ({}) lacks both values and range",
                        path.display(),
                        s.key,
                        s.name
                    );
                }
            }
        }
        if is_verified {
            verified += 1;
        }
        checked += 1;
    }
    assert!(checked >= 16);
    assert!(verified >= 2);
}

#[test]
fn all_shipped_definitions_main_tiles_span_and_page_invariants() {
    let dir = shipped();
    let mut checked = 0usize;
    let mut saw_a1m2 = false;
    let mut saw_a7m5 = false;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let s = Schema::from_file(&path).unwrap();
        let Some(mt) = &s.camera.main_tiles else { continue };
        for set in &mt.0 {
            let mut captions = std::collections::HashSet::new();
            let mut cur_page: Option<&str> = None;
            let mut col = 0usize;
            for tile in &set.tiles {
                assert!(
                    captions.insert(tile.caption.as_str()),
                    "{} {}: duplicate Main tile caption {:?}",
                    path.display(),
                    set.name,
                    tile.caption
                );
                if let Some(raw_span) = tile.col_span {
                    assert!(
                        (1..=4).contains(&raw_span),
                        "{} {} {}: col_span {} out of 1..=4",
                        path.display(),
                        set.name,
                        tile.caption,
                        raw_span
                    );
                }
                let p = tile.page.as_deref().filter(|x| !x.is_empty());
                if cur_page != p {
                    cur_page = p;
                    col = 0;
                }
                let span = tile.span();
                assert!(
                    col == 0 || col + span <= 4,
                    "{} {} {}: tile with col_span {span} overflows 4-column row starting at col {col}",
                    path.display(),
                    set.name,
                    tile.caption
                );
                col += span;
                if col == 4 {
                    col = 0;
                }
                for k in tile.keys.iter().chain(&tile.memory_keys).chain(&tile.numerator_key).chain(&tile.denominator_key) {
                    assert!(
                        s.settings.iter().any(|x| &x.key == k),
                        "{} {} {}: unknown key {k}",
                        path.display(),
                        set.name,
                        tile.caption
                    );
                }
            }
        }
        let movie_set = mt.0.iter().find(|set| set.name == "Movie").expect("every shipped camera defines Movie main_tiles");
        assert!(
            movie_set.tiles.iter().any(|t| t.page.as_deref() == Some("Main1"))
                && movie_set.tiles.iter().any(|t| t.page.as_deref() == Some("Main2")),
            "{}: Movie main_tiles must contain both Main1 and Main2 pages",
            path.display()
        );
        if s.camera.model.as_deref() == Some("ILCE-1M2") {
            saw_a1m2 = true;
            let names: Vec<&str> = mt.0.iter().map(|t| t.name.as_str()).collect();
            assert_eq!(names, vec!["Stills", "Movie", "S&Q", "Time-lapse"]);
            assert_eq!(mt.0[0].tiles.len(), 15, "ILCE-1M2 Stills Main has 15 camera-verified tiles");
            for set in &mt.0[1..=3] {
                assert_eq!(set.tiles.len(), 23, "ILCE-1M2 {} Main1+Main2 has 23 tiles", set.name);
                let m1 = set.tiles.iter().filter(|t| t.page.as_deref() == Some("Main1")).count();
                let m2 = set.tiles.iter().filter(|t| t.page.as_deref() == Some("Main2")).count();
                assert_eq!((m1, m2), (13, 10), "ILCE-1M2 {} split is 13 Main1 + 10 Main2", set.name);
            }
        }
        if s.camera.model.as_deref() == Some("ILCE-7M5") {
            saw_a7m5 = true;
            let names: Vec<&str> = mt.0.iter().map(|t| t.name.as_str()).collect();
            assert_eq!(names, vec!["Stills", "Movie", "S&Q", "Time-lapse"]);
            assert_eq!(mt.0[0].tiles.len(), 16, "ILCE-7M5 Stills Main has 16 camera-verified tiles");
            for set in &mt.0[1..=3] {
                assert_eq!(set.tiles.len(), 28, "ILCE-7M5 {} Main1+Main2 has 28 tiles", set.name);
                let m1 = set.tiles.iter().filter(|t| t.page.as_deref() == Some("Main1")).count();
                let m2 = set.tiles.iter().filter(|t| t.page.as_deref() == Some("Main2")).count();
                assert_eq!((m1, m2), (13, 15), "ILCE-7M5 {} split is 13 Main1 + 15 Main2", set.name);
            }
        }
        checked += 1;
    }
    assert!(checked >= 16);
    assert!(saw_a1m2);
    assert!(saw_a7m5);
}

#[test]
fn partial_camera_only_mixed_definition_is_partly_verified_without_draft_unlock() {
    let user = scratch("partial_no_draft_tier");
    let defs = Definitions::load(Some(shipped()), vec![shipped()], user.clone(), &[]);
    let mut partial = defs.list.iter().find(|s| s.model == "ILCE-1M2").unwrap().clone();
    partial.model = "DSC-RX1RM3".into();
    partial.camera.main_tiles = None;
    partial.provenance = Some(load::Provenance {
        evidence_tier: "mixed".into(),
        ..Default::default()
    });
    assert!(partial.is_mixed_draft(), "partial camera-only definition reports Partly verified (mixed)");
    assert!(!partial.is_unverified_draft(), "partial camera-only definition is not an unverified Draft");
    assert_eq!(partial.unverified_count(), 0);
    assert!(
        !partial.has_unverified_draft(),
        "partial camera-only definition with 0 Draft rows must not advertise unverified Draft unlock"
    );
    let _ = std::fs::remove_dir_all(user);
}

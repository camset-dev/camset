//! Cross-language differential binary parity tests between Rust (`camset_editor::camset`) and Python (`kit/camkit/camset.py`).

use camset_editor::camset::{CamSet, FIELD};
use camset_editor::schema::{Definitions, Schema};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn find_python(root: &Path) -> Option<PathBuf> {
    let candidates = [
        root.join(".venv").join("bin").join("python"),
        root.join(".venv").join("Scripts").join("python.exe"),
    ];
    for c in &candidates {
        if c.is_file() {
            return Some(c.clone());
        }
    }
    for exe in ["python3", "python"] {
        if Command::new(exe).arg("--version").output().is_ok_and(|o| o.status.success()) {
            return Some(PathBuf::from(exe));
        }
    }
    None
}

#[test]
fn differential_rust_and_python_agree_on_all_shipped_samples_and_edits() {
    let root = repo_root();
    let Some(python) = find_python(&root) else {
        panic!("differential_dat requires python3 or .venv Python in PATH");
    };
    let defs_dir = root.join("editor").join("definitions");
    let user_dir = std::env::temp_dir().join(format!("camset_diff_user_{}", std::process::id()));
    let work_dir = std::env::temp_dir().join(format!("camset_diff_work_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user_dir);
    let _ = std::fs::remove_dir_all(&work_dir);
    std::fs::create_dir_all(&work_dir).unwrap();

    let defs = Definitions::load(Some(defs_dir.clone()), vec![defs_dir], user_dir.clone(), &[]);
    let samples = defs.samples();
    assert_eq!(samples.len(), 16, "expected 16 shipped samples");

    let mut cases = Vec::new();
    for (idx, sample_path) in samples {
        let schema: &Schema = &defs.list[idx];
        let cam_key = format!("{}_fw{}", schema.model, schema.firmware());
        let fmt = Arc::new(schema.camera.file.clone().expect("sample definition has file format"));
        let orig_bytes = std::fs::read(&sample_path).unwrap();
        let mut cs = CamSet::parse(&orig_bytes, &fmt).unwrap();

        // Pick one 1- or 2-byte scalar and mutate it deterministically via put().
        let scalar_rec = schema.settings.iter().find_map(|s| {
            if s.area != "global" || !s.scalar || s.index.is_some() || s.text.is_some() {
                return None;
            }
            let r = cs.sections.first()?.get(s.id)?;
            (r.count == 1 && matches!(r.elem_size, 1 | 2)).then_some(s.id)
        }).expect("at least one scalar global setting");

        let pos = cs.sections[0].records.iter().position(|r| r.id == scalar_rec).unwrap();
        let old_s = cs.sections[0].records[pos].as_int().unwrap();
        let new_s = if old_s == 0 { 1 } else { 0 };
        cs.sections[0].records[pos].put(None, new_s).unwrap();

        // Also mutate a FIELD setting when present on this camera.
        let mut mutated_field = None;
        if let Some((rid, idx_val)) = schema.settings.iter().find_map(|s| {
            let ix = s.index?;
            if s.area != "global" || (ix & FIELD) == 0 {
                return None;
            }
            let r = cs.sections.first()?.get(s.id)?;
            (r.value.len() >= ((ix & !FIELD) as usize + 2)).then_some((s.id, ix))
        }) {
            let rpos = cs.sections[0].records.iter().position(|r| r.id == rid).unwrap();
            let old_f = cs.sections[0].records[rpos].get(Some(idx_val)).unwrap();
            let new_f = if old_f == 0 { 1 } else { 0 };
            cs.sections[0].records[rpos].put(Some(idx_val), new_f).unwrap();
            mutated_field = Some((rid, (idx_val & !FIELD) as usize, new_f));
        }

        // Also mutate section 1 mirror target if mirror exists.
        let mut mirror_check = None;
        if let Some(m) = schema.camera.mirrors.first() {
            let sec1 = m.sections[0];
            if let Some(s1_pos) = cs.sections[sec1].records.iter().position(|r| r.id == m.set_record) {
                let first_byte = cs.sections[sec1].records[s1_pos].value[0];
                let flipped = first_byte ^ 0x01;
                cs.sections[sec1].records[s1_pos].value[0] = flipped;
                mirror_check = Some((sec1, m.set_record, flipped));
            }
        }

        let edited_bytes = cs.to_bytes();
        let out_dat = work_dir.join(format!("{cam_key}_rust_edited.DAT"));
        let py_out_dat = work_dir.join(format!("{cam_key}_py_edited.DAT"));
        std::fs::write(&out_dat, &edited_bytes).unwrap();

        cases.push(serde_json::json!({
            "key": cam_key,
            "rust_dat": out_dat,
            "py_dat": py_out_dat,
            "signature": cs.layout_signature(),
            "scalar_id": scalar_rec,
            "scalar_bytes": cs.sections[0].records[pos].value,
            "field": mutated_field.map(|(rid, off, _)| serde_json::json!({"id": rid, "offset": off, "bytes": cs.sections[0].get(rid).unwrap().value[off..off + 2].to_vec()})),
            "mirror": mirror_check.map(|(sec, rid, b)| serde_json::json!({"sec": sec, "id": rid, "b0": b})),
        }));
    }

    let manifest = work_dir.join("manifest.json");
    std::fs::write(&manifest, serde_json::to_string_pretty(&cases).unwrap()).unwrap();

    let py_script = r#"
import json, sys
from pathlib import Path
root = Path(sys.argv[1])
manifest = json.loads(Path(sys.argv[2]).read_text(encoding="utf-8"))
sys.path.insert(0, str(root / "kit"))
from camkit import camset

for case in manifest:
    key = case["key"]
    blk = camset.block_of(key)
    raw = Path(case["rust_dat"]).read_bytes()
    cs = camset.parse(raw, check=True, block=blk, name=key)
    assert cs.checksums_ok and cs.header_ok and cs.trailer_ok, key
    assert cs.signature() == case["signature"], (key, cs.signature(), case["signature"])
    rec = cs.get(0, case["scalar_id"])
    assert list(rec.raw) == case["scalar_bytes"], (key, list(rec.raw), case["scalar_bytes"])
    if case["field"]:
        f = case["field"]
        frec = cs.get(0, f["id"])
        assert list(frec.raw[f["offset"]:f["offset"] + 2]) == f["bytes"], (key, f)
    if case["mirror"]:
        m = case["mirror"]
        mrec = cs.get(m["sec"], m["id"])
        assert mrec.raw[0] == m["b0"], (key, m)
    # Write a byte back in Python and let Rust verify it parses and matches.
    alt = bytearray(rec.raw)
    alt[0] ^= 0x02
    py_bytes = camset.with_values(cs, {(0, case["scalar_id"]): bytes(alt)})
    Path(case["py_dat"]).write_bytes(py_bytes)
print(f"Python verified {len(manifest)} mutated DAT files cleanly")
"#;

    let status = Command::new(&python)
        .arg("-c")
        .arg(py_script)
        .arg(&root)
        .arg(&manifest)
        .env("PYTHONUTF8", "1")
        .output()
        .expect("run python differential verifier");
    assert!(
        status.status.success(),
        "Python differential check failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&status.stdout),
        String::from_utf8_lossy(&status.stderr)
    );

    // Re-open Python's edited files in Rust and assert checksum + byte agreement.
    for case in &cases {
        let key = case["key"].as_str().unwrap();
        let py_path = Path::new(case["py_dat"].as_str().unwrap());
        let py_bytes = std::fs::read(py_path).unwrap();
        let schema = defs.list.iter().find(|s| format!("{}_fw{}", s.model, s.firmware()) == key).unwrap();
        let fmt = Arc::new(schema.camera.file.clone().unwrap());
        let cs = CamSet::parse(&py_bytes, &fmt).unwrap();
        assert!(cs.checksums_ok(), "{key}: Python-edited file failed Rust checksums_ok");
        assert_eq!(cs.layout_signature(), case["signature"].as_str().unwrap());
        let rid = case["scalar_id"].as_u64().unwrap() as u16;
        let expected_b0 = (case["scalar_bytes"][0].as_u64().unwrap() as u8) ^ 0x02;
        assert_eq!(cs.sections[0].get(rid).unwrap().value[0], expected_b0);
    }

    let _ = std::fs::remove_dir_all(&user_dir);
    let _ = std::fs::remove_dir_all(&work_dir);
}

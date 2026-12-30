use super::*;

struct UploadCleanup(PathBuf);
impl Drop for UploadCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl SdkSetupState {
    pub(crate) fn is_busy(&self) -> bool {
        self.checking_tools.is_some() || self.building.is_some()
    }
}

pub(super) fn push_log(prog: &Arc<Mutex<SdkBuildProgress>>, stage: Option<&str>, line: &str) {
    if let Ok(mut p) = prog.lock() {
        if let Some(s) = stage {
            p.stage = s.to_string();
        }
        if !line.is_empty() {
            if !p.log.is_empty() && !p.log.ends_with('\n') {
                p.log.push('\n');
            }
            p.log.push_str(line);
        }
    }
}

pub(super) fn cancelled_err(cancel: &std::sync::atomic::AtomicBool) -> Result<(), String> {
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        Err("Setup cancelled by user.".into())
    } else {
        Ok(())
    }
}

pub(super) fn zip_u16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
pub(super) fn zip_u32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}
pub(super) fn zip_u64(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// Validate every entry of a ZIP archive from its Central Directory & Local File Headers before invoking
/// `cmake -E tar xf`, blocking symlink zip-slip, non-ZIP formats disguised as `.zip`, zip bombs, and special files.
pub(crate) fn inspect_zip_archive(
    zip: &Path,
    max_file_bytes: u64,
    max_entries: usize,
    max_total_uncompressed: u64,
) -> Result<Vec<String>, String> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let mut f = std::fs::File::open(zip).map_err(|e| format!("Could not open {}: {e}", zip.display()))?;
    let meta = f.metadata().map_err(|e| format!("Could not stat {}: {e}", zip.display()))?;
    if !meta.is_file() {
        return Err(format!("Refused {}: not a regular file", zip.display()));
    }
    let file_len = meta.len();
    if file_len < 22 {
        return Err(format!("Could not read {}: file is too small to be a ZIP archive", zip.display()));
    }
    if file_len > max_file_bytes {
        return Err(format!(
            "Refused {}: archive file ({} MiB) exceeds {} MiB limit",
            zip.display(),
            file_len >> 20,
            max_file_bytes >> 20
        ));
    }
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).map_err(|e| format!("Could not read {}: {e}", zip.display()))?;
    if &magic != b"PK\x03\x04" && &magic != b"PK\x05\x06" {
        return Err(format!("Refused {}: not a ZIP archive", zip.display()));
    }

    let tail_len = file_len.min(65_557) as usize;
    let tail_start = file_len - tail_len as u64;
    f.seek(SeekFrom::Start(tail_start)).map_err(|e| format!("Could not seek {}: {e}", zip.display()))?;
    let mut tail = vec![0u8; tail_len];
    f.read_exact(&mut tail).map_err(|e| format!("Could not read end of {}: {e}", zip.display()))?;

    let mut eocd_rel = None;
    if tail_len >= 22 {
        for i in (0..=tail_len - 22).rev() {
            if &tail[i..i + 4] == b"PK\x05\x06" {
                let c_len = zip_u16(&tail[i + 20..i + 22]) as u64;
                if tail_start + i as u64 + 22 + c_len == file_len {
                    eocd_rel = Some(i);
                    break;
                }
            }
        }
    }
    let eocd_i = eocd_rel.ok_or_else(|| format!("Refused {}: invalid ZIP End of Central Directory", zip.display()))?;
    let eocd = &tail[eocd_i..eocd_i + 22];
    if zip_u16(&eocd[4..6]) != 0 || zip_u16(&eocd[6..8]) != 0 {
        return Err(format!("Refused {}: multi-disk ZIP archives are not supported", zip.display()));
    }
    let mut entries_total = zip_u16(&eocd[10..12]) as u64;
    let mut cd_size = zip_u32(&eocd[12..16]) as u64;
    let mut cd_offset = zip_u32(&eocd[16..20]) as u64;

    let zip64_u16 = u16::MAX as u64;
    let zip64_u32 = u32::MAX as u64;
    if entries_total == zip64_u16 || cd_size == zip64_u32 || cd_offset == zip64_u32 {
        if eocd_i < 20 || &tail[eocd_i - 20..eocd_i - 16] != b"PK\x06\x07" {
            return Err(format!("Refused {}: missing ZIP64 locator", zip.display()));
        }
        let z64_off = zip_u64(&tail[eocd_i - 12..eocd_i - 4]);
        if z64_off + 56 > file_len {
            return Err(format!("Refused {}: invalid ZIP64 offset", zip.display()));
        }
        f.seek(SeekFrom::Start(z64_off)).map_err(|e| format!("Could not seek ZIP64 header in {}: {e}", zip.display()))?;
        let mut z64 = [0u8; 56];
        f.read_exact(&mut z64).map_err(|e| format!("Could not read ZIP64 header in {}: {e}", zip.display()))?;
        if &z64[0..4] != b"PK\x06\x06" || zip_u32(&z64[16..20]) != 0 || zip_u32(&z64[20..24]) != 0 {
            return Err(format!("Refused {}: unsupported ZIP64 End of Central Directory", zip.display()));
        }
        entries_total = zip_u64(&z64[32..40]);
        cd_size = zip_u64(&z64[40..48]);
        cd_offset = zip_u64(&z64[48..56]);
    }

    if entries_total > max_entries as u64 {
        return Err(format!(
            "Refused {}: archive contains {entries_total} entries (limit {max_entries})",
            zip.display()
        ));
    }
    let cd_end = cd_offset
        .checked_add(cd_size)
        .filter(|&e| e <= file_len && cd_size <= 64 << 20)
        .ok_or_else(|| format!("Refused {}: invalid ZIP Central Directory bounds", zip.display()))?;

    f.seek(SeekFrom::Start(cd_offset)).map_err(|e| format!("Could not seek Central Directory in {}: {e}", zip.display()))?;
    let mut cd = vec![0u8; cd_size as usize];
    f.read_exact(&mut cd).map_err(|e| format!("Could not read Central Directory in {}: {e}", zip.display()))?;

    let mut pos: usize = 0;
    let mut entries = Vec::with_capacity(entries_total as usize);
    let mut symlink_prefixes: Vec<String> = Vec::new();
    let mut total_uncompressed: u64 = 0;

    for _ in 0..entries_total {
        if pos + 46 > cd.len() || &cd[pos..pos + 4] != b"PK\x01\x02" {
            return Err(format!("Refused {}: malformed ZIP Central Directory header", zip.display()));
        }
        let ver_made = zip_u16(&cd[pos + 4..pos + 6]);
        let gp_flag = zip_u16(&cd[pos + 8..pos + 10]);
        let method = zip_u16(&cd[pos + 10..pos + 12]);
        let mut comp_size = zip_u32(&cd[pos + 20..pos + 24]) as u64;
        let mut uncomp_size = zip_u32(&cd[pos + 24..pos + 28]) as u64;
        let name_len = zip_u16(&cd[pos + 28..pos + 30]) as usize;
        let extra_len = zip_u16(&cd[pos + 30..pos + 32]) as usize;
        let comment_len = zip_u16(&cd[pos + 32..pos + 34]) as usize;
        let ext_attr = zip_u32(&cd[pos + 38..pos + 42]);
        let mut lfh_offset = zip_u32(&cd[pos + 42..pos + 46]) as u64;

        let next_pos = pos
            .checked_add(46)
            .and_then(|v| v.checked_add(name_len))
            .and_then(|v| v.checked_add(extra_len))
            .and_then(|v| v.checked_add(comment_len))
            .filter(|&v| v <= cd.len())
            .ok_or_else(|| format!("Refused {}: truncated ZIP Central Directory entry", zip.display()))?;

        if (gp_flag & 1) != 0 {
            return Err(format!("Refused {}: encrypted ZIP entries are not supported", zip.display()));
        }

        let raw_name = &cd[pos + 46..pos + 46 + name_len];
        let extra = &cd[pos + 46 + name_len..pos + 46 + name_len + extra_len];

        if uncomp_size == zip64_u32 || comp_size == zip64_u32 || lfh_offset == zip64_u32 {
            let mut ep = 0;
            while ep + 4 <= extra.len() {
                let tag = zip_u16(&extra[ep..ep + 2]);
                let elen = zip_u16(&extra[ep + 2..ep + 4]) as usize;
                let data = extra.get(ep + 4..ep + 4 + elen).unwrap_or(&[]);
                if tag == 1 {
                    let mut dp = 0;
                    if uncomp_size == zip64_u32 && dp + 8 <= data.len() {
                        uncomp_size = zip_u64(&data[dp..dp + 8]);
                        dp += 8;
                    }
                    if comp_size == zip64_u32 && dp + 8 <= data.len() {
                        comp_size = zip_u64(&data[dp..dp + 8]);
                        dp += 8;
                    }
                    if lfh_offset == zip64_u32 && dp + 8 <= data.len() {
                        lfh_offset = zip_u64(&data[dp..dp + 8]);
                    }
                    break;
                }
                ep = ep.saturating_add(4 + elen);
            }
        }

        let name = std::str::from_utf8(raw_name)
            .map_err(|_| format!("Refused {}: non-UTF8 ZIP entry name", zip.display()))?
            .to_string();
        if is_unsafe_archive_entry(&name) {
            return Err(format!("Refused {}: unsafe archive entry {name:?}", zip.display()));
        }
        if uncomp_size > MAX_ZIP_ENTRY_BYTES {
            return Err(format!(
                "Refused {}: entry {name:?} exceeds {} MiB limit",
                zip.display(),
                MAX_ZIP_ENTRY_BYTES >> 20
            ));
        }
        total_uncompressed = total_uncompressed
            .checked_add(uncomp_size)
            .filter(|&tot| tot <= max_total_uncompressed)
            .ok_or_else(|| {
                format!(
                    "Refused {}: archive uncompressed size exceeds {} MiB limit",
                    zip.display(),
                    max_total_uncompressed >> 20
                )
            })?;

        if lfh_offset + 30 > cd_end {
            return Err(format!("Refused {}: invalid local header offset for {name:?}", zip.display()));
        }
        f.seek(SeekFrom::Start(lfh_offset)).map_err(|e| format!("Could not seek {}: {e}", zip.display()))?;
        let mut lfh = [0u8; 30];
        f.read_exact(&mut lfh).map_err(|e| format!("Could not read local header in {}: {e}", zip.display()))?;
        if &lfh[0..4] != b"PK\x03\x04" {
            return Err(format!("Refused {}: invalid local file header for {name:?}", zip.display()));
        }
        let l_name_len = zip_u16(&lfh[26..28]) as usize;
        let l_extra_len = zip_u16(&lfh[28..30]) as usize;
        if l_name_len != name_len {
            return Err(format!("Refused {}: ZIP header mismatch for {name:?}", zip.display()));
        }
        let mut l_name = vec![0u8; l_name_len];
        f.read_exact(&mut l_name).map_err(|e| format!("Could not read local entry name in {}: {e}", zip.display()))?;
        if l_name.as_slice() != raw_name {
            return Err(format!("Refused {}: ZIP local/central header filename mismatch for {name:?}", zip.display()));
        }

        if (ver_made >> 8) == 3 {
            let ftype = (ext_attr >> 16) & 0o170000;
            match ftype {
                0 | 0o100000 | 0o040000 => {}
                0o120000 => {
                    if method != 0 || comp_size != uncomp_size || uncomp_size == 0 || uncomp_size > 255 {
                        return Err(format!("Refused {}: unsafe or compressed symbolic link {name:?}", zip.display()));
                    }
                    f.seek(SeekFrom::Current(l_extra_len as i64))
                        .map_err(|e| format!("Could not seek symlink data in {}: {e}", zip.display()))?;
                    let mut target_bytes = vec![0u8; uncomp_size as usize];
                    f.read_exact(&mut target_bytes)
                        .map_err(|e| format!("Could not read symlink target for {name:?}: {e}"))?;
                    let target_str = std::str::from_utf8(&target_bytes)
                        .map_err(|_| format!("Refused {}: non-UTF8 symlink target for {name:?}", zip.display()))?;
                    check_sibling_symlink(Path::new(&name), Path::new(target_str))?;
                    let norm_sym = name.replace('\\', "/").trim_end_matches('/').to_string();
                    symlink_prefixes.push(norm_sym);
                }
                _ => {
                    return Err(format!("Refused {}: unsupported special file entry {name:?}", zip.display()));
                }
            }
        }

        entries.push(name);
        pos = next_pos;
    }

    if !symlink_prefixes.is_empty() {
        for e in &entries {
            let norm = e.replace('\\', "/");
            if symlink_prefixes.iter().any(|sym| norm.starts_with(sym) && norm[sym.len()..].starts_with('/')) {
                return Err(format!("Refused {}: archive extracts through symlink directory {norm:?}", zip.display()));
            }
        }
    }

    Ok(entries)
}

pub(super) fn check_extracted_size(root: &Path, max_bytes: u64) -> Result<(), String> {
    let mut total: u64 = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.file_type().is_dir() {
                stack.push(p);
            } else if meta.file_type().is_file() {
                total = total
                    .checked_add(meta.len())
                    .filter(|&t| t <= max_bytes)
                    .ok_or_else(|| format!("Extracted archive exceeded {} MiB safety limit", max_bytes >> 20))?;
            }
        }
    }
    Ok(())
}

pub(super) fn list_zip_entries(_cmake: &Path, _path_env: &OsStr, zip: &Path, max_file_bytes: u64) -> Result<Vec<String>, String> {
    inspect_zip_archive(zip, max_file_bytes, MAX_ZIP_ENTRIES, MAX_ZIP_UNCOMPRESSED_BYTES)
}

pub(super) fn extract_zip_all(
    cmake: &Path,
    path_env: &OsStr,
    zip: &Path,
    dest: &Path,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    cancelled_err(cancel)?;
    let zip_abs = std::fs::canonicalize(zip).map_err(|e| format!("Could not resolve {}: {e}", zip.display()))?;
    std::fs::create_dir_all(dest).map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
    let mut cmd = std::process::Command::new(cmake);
    cmd.args(["-E", "tar", "xf"]).arg(&zip_abs).current_dir(dest).env("PATH", path_env);
    let (code, out) = run_helper_cancellable(&mut cmd, None, Duration::from_secs(120), Some(cancel))
        .map_err(|e| format!("Could not extract {}: {e}", zip.display()))?;
    cancelled_err(cancel)?;
    if code != Some(0) {
        return Err(format!("Failed to unpack {}:\n{}", zip.display(), out.trim()));
    }
    validate_safe_tree(dest)?;
    normalize_tree_permissions(dest);
    check_extracted_size(dest, MAX_ZIP_UNCOMPRESSED_BYTES)
}

pub(super) fn extract_zip_entry(
    cmake: &Path,
    path_env: &OsStr,
    zip: &Path,
    entry: &str,
    dest: &Path,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<PathBuf, String> {
    cancelled_err(cancel)?;
    if is_unsafe_archive_entry(entry) {
        return Err(format!("Refused {}: unsafe archive entry {entry:?}", zip.display()));
    }
    let zip_abs = std::fs::canonicalize(zip).map_err(|e| format!("Could not resolve {}: {e}", zip.display()))?;
    std::fs::create_dir_all(dest).map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
    let mut cmd = std::process::Command::new(cmake);
    cmd.args(["-E", "tar", "xf"]).arg(&zip_abs).arg("--").arg(entry).current_dir(dest).env("PATH", path_env);
    let (code, out) = run_helper_cancellable(&mut cmd, None, Duration::from_secs(120), Some(cancel))
        .map_err(|e| format!("Could not extract {entry} from {}: {e}", zip.display()))?;
    cancelled_err(cancel)?;
    if code != Some(0) {
        return Err(format!("Failed to unpack {entry} from {}:\n{}", zip.display(), out.trim()));
    }
    validate_safe_tree(dest)?;
    normalize_tree_permissions(dest);
    check_extracted_size(dest, MAX_INNER_ZIP_BYTES)?;
    let extracted = entry
        .trim_end_matches('/')
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .fold(dest.to_path_buf(), |acc, s| acc.join(s));
    if !extracted.is_file() {
        return Err(format!("Extracted archive did not produce {}", extracted.display()));
    }
    Ok(extracted)
}

pub(super) fn install_simplecli_from_staged(staged_root: &Path, sdk_dir: &Path) -> Result<(), String> {
    validate_safe_tree(staged_root)?;
    validate_simplecli(staged_root)?;
    let new_dir = sdk_dir.join(".new");
    let target = sdk_dir.join("SimpleCli");
    let _ = remove_dir_all_force(&new_dir);
    std::fs::create_dir_all(&new_dir).map_err(|e| format!("Could not create {}: {e}", new_dir.display()))?;
    copy_dir_safe(&staged_root.join("app"), &new_dir.join("app"))?;
    copy_dir_safe(&staged_root.join("external").join("crsdk"), &new_dir.join("external").join("crsdk"))?;
    normalize_tree_permissions(&new_dir);
    validate_simplecli(&new_dir)?;
    if target.exists() || target.symlink_metadata().is_ok() {
        remove_dir_all_force(&target).map_err(|e| format!("Could not replace existing SDK at {}: {e}", target.display()))?;
    }
    std::fs::rename(&new_dir, &target).map_err(|e| format!("Could not finalize SDK at {}: {e}", target.display()))?;
    Ok(())
}

pub(super) fn stage_sdk_zip(
    cmake: &Path,
    path_env: &OsStr,
    zip: &Path,
    sdk_dir: &Path,
    prog: &Arc<Mutex<SdkBuildProgress>>,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    cancelled_err(cancel)?;
    push_log(prog, Some("Inspecting Sony SDK archive…"), &format!("Inspecting {}", zip.display()));
    let entries = list_zip_entries(cmake, path_env, zip, MAX_ZIP_FILE_BYTES)?;
    let stage = sdk_dir.join(".stage");
    let _ = remove_dir_all_force(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| format!("Could not create {}: {e}", stage.display()))?;

    let res = (|| -> Result<(), String> {
        let inner_dir = stage.join("inner");
        match classify_archive_entries(&entries) {
            ArchiveKind::OuterWithSimpleCli(entry) => {
                push_log(prog, Some("Unpacking SimpleCli.zip from Sony SDK…"), &format!("Extracting {entry}…"));
                let outer_dir = stage.join("outer");
                let inner_zip = extract_zip_entry(cmake, path_env, zip, &entry, &outer_dir, cancel)?;
                let _ = list_zip_entries(cmake, path_env, &inner_zip, MAX_INNER_ZIP_BYTES)?;
                push_log(prog, Some("Unpacking Sony SDK headers & libraries…"), "Extracting SimpleCli/app and external/crsdk…");
                extract_zip_all(cmake, path_env, &inner_zip, &inner_dir, cancel)?;
            }
            ArchiveKind::DirectSimpleCli => {
                push_log(prog, Some("Unpacking Sony SDK headers & libraries…"), &format!("Extracting {}…", zip.display()));
                extract_zip_all(cmake, path_env, zip, &inner_dir, cancel)?;
            }
            ArchiveKind::ApiReferenceOnly => {
                return Err(format!(
                    "{} is Sony's API Reference documentation zip only. Select Sony's Camera Remote SDK download (CrSDK_v..._{}.zip) or SimpleCli.zip inside it.",
                    zip.file_name().unwrap_or_default().to_string_lossy(),
                    host_sdk_os().unwrap_or("OS")
                ));
            }
            ArchiveKind::Unknown => {
                return Err(format!(
                    "{} does not look like Sony's Camera Remote SDK download (no SimpleCli.zip or app/CRSDK/CameraRemote_SDK.h found).",
                    zip.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
        }
        cancelled_err(cancel)?;
        let simple_root = locate_simplecli_root(&inner_dir)
            .ok_or_else(|| "Unpacked SDK archive did not contain SimpleCli/app/CRSDK/CameraRemote_SDK.h and external/crsdk.".to_string())?;
        install_simplecli_from_staged(&simple_root, sdk_dir)
    })();

    let _ = remove_dir_all_force(&stage);
    let _ = remove_dir_all_force(&sdk_dir.join(".new"));
    res
}

pub(super) fn is_zip_filename(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

pub(crate) fn find_folder_archive(folder: &Path) -> Option<PathBuf> {
    let direct_simple = folder.join("SimpleCli.zip");
    if direct_simple.is_file() {
        return Some(direct_simple);
    }
    let mut sdk_zips = Vec::new();
    let mut sdk_subdirs = Vec::new();
    let mut other_zips = Vec::new();
    let mut other_subdirs = Vec::new();
    if let Ok(rd) = std::fs::read_dir(folder) {
        for entry in rd.flatten() {
            let p = entry.path();
            if std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
                continue;
            }
            if p.is_file() {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                let lower = name.to_ascii_lowercase();
                if is_zip_filename(&name) && !lower.starts_with("crsdk_api_reference") {
                    if lower.starts_with("crsdk_") {
                        sdk_zips.push(p);
                    } else {
                        other_zips.push(p);
                    }
                }
            } else if p.is_dir() {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
                let sub = p.join("SimpleCli.zip");
                if sub.is_file() {
                    if name.starts_with("crsdk_") {
                        sdk_subdirs.push(sub);
                    } else {
                        other_subdirs.push(sub);
                    }
                }
            }
        }
    }
    if sdk_zips.len() == 1 {
        return sdk_zips.pop();
    }
    if sdk_subdirs.len() == 1 {
        return sdk_subdirs.pop();
    }
    if sdk_zips.is_empty() && sdk_subdirs.is_empty() {
        if other_zips.len() == 1 {
            return other_zips.pop();
        }
        if other_subdirs.len() == 1 {
            return other_subdirs.pop();
        }
    }
    None
}

pub(super) fn stage_sdk_folder(
    cmake: &Path,
    path_env: &OsStr,
    folder: &Path,
    sdk_dir: &Path,
    prog: &Arc<Mutex<SdkBuildProgress>>,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    cancelled_err(cancel)?;
    if !folder.is_dir() {
        return Err(format!("Selected folder does not exist: {}", folder.display()));
    }
    if let Some(simple_root) = locate_simplecli_root(folder) {
        push_log(prog, Some("Checking & copying unpacked Sony SDK…"), &format!("Using SDK folder {}", simple_root.display()));
        let res = install_simplecli_from_staged(&simple_root, sdk_dir);
        let _ = remove_dir_all_force(&sdk_dir.join(".new"));
        return res;
    }
    if let Some(zip) = find_folder_archive(folder) {
        return stage_sdk_zip(cmake, path_env, &zip, sdk_dir, prog, cancel);
    }
    Err(format!(
        "Could not find SimpleCli.zip or an unpacked SimpleCli folder (app/CRSDK/CameraRemote_SDK.h + external/crsdk) inside {}.",
        folder.display()
    ))
}

pub(super) fn write_embedded_sources(base: &Path) -> Result<(), String> {
    for (rel, content) in EMBEDDED_PROBE_SOURCES {
        let path = rel.split('/').fold(base.to_path_buf(), |acc, s| acc.join(s));
        if let Some(parent) = path.parent() {
            private_dir(parent).map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
        }
        std::fs::write(&path, content).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    }
    Ok(())
}

pub(super) fn stale_cmake_cache(build_dir: &Path, probe_src: &Path) -> bool {
    let cache = build_dir.join("CMakeCache.txt");
    let Ok(text) = std::fs::read_to_string(&cache) else { return false };
    let want = probe_src.to_string_lossy().replace('\\', "/");
    !text.lines().any(|l| {
        l.starts_with("CMAKE_HOME_DIRECTORY:") && l.replace('\\', "/").ends_with(&want)
    })
}

pub(super) fn locate_built_probe_in(build_dir: &Path) -> Option<PathBuf> {
    let exe = probe_exe_filename();
    let tries = if cfg!(windows) {
        vec![build_dir.join("Release").join(&exe), build_dir.join(&exe)]
    } else {
        vec![build_dir.join(&exe)]
    };
    newest_existing_file(tries)
}

#[cfg(any(target_os = "linux", test))]
pub(super) fn sha256_hex_file(path: &Path) -> Result<String, String> {
    use std::io::Read as _;
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let compress = |st: &mut [u32; 8], block: &[u8]| {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[i * 4], block[i * 4 + 1], block[i * 4 + 2], block[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *st;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in st.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    };
    let mut f = std::fs::File::open(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    let mut total: u64 = 0;
    let mut buf = Vec::with_capacity(65_536);
    let mut chunk = [0u8; 8192];
    loop {
        let n = f.read(&mut chunk).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > 64 << 20 {
            return Err("Downloaded libxml2 tarball exceeded 64 MiB limit".into());
        }
        buf.extend_from_slice(&chunk[..n]);
        let full = (buf.len() / 64) * 64;
        let mut off = 0;
        while off < full {
            compress(&mut h, &buf[off..off + 64]);
            off += 64;
        }
        buf.drain(..full);
    }
    buf.push(0x80);
    while buf.len() % 64 != 56 {
        buf.push(0);
    }
    buf.extend_from_slice(&(total * 8).to_be_bytes());
    let mut off = 0;
    while off + 64 <= buf.len() {
        compress(&mut h, &buf[off..off + 64]);
        off += 64;
    }
    Ok(h.iter().map(|v| format!("{v:08x}")).collect())
}

#[cfg(target_os = "linux")]
pub(super) fn linux_system_has_libxml2(dirs: &[PathBuf], path_env: &OsStr) -> bool {
    let sys_dirs = [
        "/lib/x86_64-linux-gnu",
        "/usr/lib/x86_64-linux-gnu",
        "/lib/aarch64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
        "/usr/lib64",
        "/usr/lib",
        "/lib",
    ];
    if sys_dirs.iter().any(|d| Path::new(d).join("libxml2.so.2").exists()) {
        return true;
    }
    let ldconfig = find_executable_in(dirs, "ldconfig")
        .or_else(|| [PathBuf::from("/sbin/ldconfig"), PathBuf::from("/usr/sbin/ldconfig")].into_iter().find(|p| p.is_file()));
    if let Some(ld) = ldconfig {
        if let Ok((Some(0), out)) = run_checked(&ld, &["-p"], Some(path_env), Duration::from_secs(10)) {
            if ldconfig_has_libxml2(&out, std::env::consts::ARCH) {
                return true;
            }
        }
    }
    false
}

/// On Linux distributions lacking system `libxml2.so.2`, build minimal SHA-256-verified `libxml2-2.13.9` into `crsdk_dir`.
#[cfg(target_os = "linux")]
pub(super) fn linux_ensure_libxml2(
    base: &Path,
    crsdk_dir: &Path,
    dirs: &[PathBuf],
    path_env: &OsStr,
    prog: &Arc<Mutex<SdkBuildProgress>>,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    if crsdk_dir.join("libxml2.so.2").exists() || linux_system_has_libxml2(dirs, path_env) {
        return Ok(());
    }
    let Some(curl) = find_executable_in(dirs, "curl") else { return Ok(()); };
    let Some(tar) = find_executable_in(dirs, "tar") else { return Ok(()); };
    let Some(make) = find_executable_in(dirs, "make") else { return Ok(()); };
    if ["cc", "gcc", "clang"].iter().all(|c| find_executable_in(dirs, c).is_none()) {
        return Ok(());
    }
    cancelled_err(cancel)?;
    push_log(prog, Some("Fetching & building libxml2.so.2…"), &format!("System libxml2.so.2 is absent; fetching {LIBXML2_URL}"));
    let tmp = base.join(".libxml2-build");
    let _ = remove_dir_all_force(&tmp);
    private_dir(&tmp).map_err(|e| format!("Could not create {}: {e}", tmp.display()))?;

    let res = (|| -> Result<(), String> {
        let tgz = tmp.join("libxml2-2.13.9.tar.xz");
        let mut dl = std::process::Command::new(&curl);
        dl.args(["-fsSL", "--proto", "=https", "--tlsv1.2", "-o"]).arg(&tgz).arg(LIBXML2_URL).env("PATH", path_env);
        let (code, out) = run_helper_cancellable(&mut dl, None, Duration::from_secs(120), Some(cancel))
            .map_err(|e| format!("Could not run curl: {e}"))?;
        cancelled_err(cancel)?;
        if code != Some(0) {
            return Err(format!("Failed downloading libxml2:\n{}", out.trim()));
        }
        let got_sha = sha256_hex_file(&tgz)?;
        if got_sha != LIBXML2_SHA256 {
            return Err(format!("libxml2 SHA-256 mismatch: expected {LIBXML2_SHA256}, got {got_sha}"));
        }
        let mut list = std::process::Command::new(&tar);
        list.args(["-tf"]).arg(&tgz).env("PATH", path_env);
        let (lcode, lout) = run_helper_cancellable(&mut list, None, Duration::from_secs(30), Some(cancel))
            .map_err(|e| format!("Could not inspect {}: {e}", tgz.display()))?;
        if lcode != Some(0) {
            return Err(format!("Could not list libxml2 archive:\n{}", lout.trim()));
        }
        if lout.lines().any(is_unsafe_archive_entry) {
            return Err("Refused unsafe path inside libxml2 archive".into());
        }
        let mut ext = std::process::Command::new(&tar);
        ext.args(["-xf"]).arg(&tgz).current_dir(&tmp).env("PATH", path_env);
        let (ecode, eout) = run_helper_cancellable(&mut ext, None, Duration::from_secs(60), Some(cancel))
            .map_err(|e| format!("Could not extract libxml2: {e}"))?;
        if ecode != Some(0) {
            return Err(format!("Failed extracting libxml2:\n{}", eout.trim()));
        }
        let src_dir = tmp.join("libxml2-2.13.9");
        validate_safe_tree(&src_dir)?;
        let prefix = tmp.join("prefix");
        let mut cfg = std::process::Command::new(src_dir.join("configure"));
        cfg.current_dir(&src_dir)
            .env("PATH", path_env)
            .arg(format!("--prefix={}", prefix.display()))
            .args([
                "--without-python",
                "--without-lzma",
                "--without-zlib",
                "--without-iconv",
                "--without-http",
                "--without-ftp",
                "--disable-static",
            ]);
        let (ccode, cout) = run_helper_cancellable(&mut cfg, None, Duration::from_secs(180), Some(cancel))
            .map_err(|e| format!("Could not run libxml2 configure: {e}"))?;
        if ccode != Some(0) {
            return Err(format!("libxml2 configure failed:\n{}", cout.trim()));
        }
        let mut mk = std::process::Command::new(&make);
        mk.current_dir(&src_dir).env("PATH", path_env).args(["-j2", "install"]);
        let (mcode, mout) = run_helper_cancellable(&mut mk, None, Duration::from_secs(240), Some(cancel))
            .map_err(|e| format!("Could not build libxml2: {e}"))?;
        if mcode != Some(0) {
            return Err(format!("libxml2 build failed:\n{}", mout.trim()));
        }
        let built_lib = prefix.join("lib").join("libxml2.so.2.13.9");
        if !built_lib.is_file() {
            return Err(format!("libxml2 build did not produce {}", built_lib.display()));
        }
        let dst_real = crsdk_dir.join("libxml2.so.2.13.9");
        std::fs::copy(&built_lib, &dst_real).map_err(|e| format!("Could not copy {}: {e}", dst_real.display()))?;
        let dst_link = crsdk_dir.join("libxml2.so.2");
        let _ = std::fs::remove_file(&dst_link);
        std::os::unix::fs::symlink("libxml2.so.2.13.9", &dst_link)
            .map_err(|e| format!("Could not symlink {}: {e}", dst_link.display()))?;
        normalize_tree_permissions(crsdk_dir);
        push_log(prog, None, "Built libxml2.so.2 locally into external/crsdk/.");
        Ok(())
    })();

    let _ = remove_dir_all_force(&tmp);
    res
}

pub(super) fn post_build_note() -> Option<String> {
    if cfg!(target_os = "linux") && !Path::new("/etc/udev/rules.d/60-sony-camera.rules").exists() {
        Some("For USB connections on Linux, ensure your user has Sony USB permissions (udev rule 054c).".into())
    } else if cfg!(windows) {
        Some("For USB connections on Windows, install Sony's Driver.exe (from the Sony SDK download) if Windows does not recognize the camera when set to remote control over USB.".into())
    } else {
        None
    }
}

/// Run the full SDK unpack, CMake configure, CMake build, and `camset_probe` smoke-test pipeline.
pub(crate) fn run_sdk_build_sync(config_dir: &Path, source: SdkSource, prog: &Arc<Mutex<SdkBuildProgress>>) -> SdkBuildOutcome {
    let dirs = augmented_path_dirs(std::env::var_os("PATH").as_deref());
    let path_env = std::env::join_paths(&dirs).unwrap_or_else(|_| std::env::var_os("PATH").unwrap_or_default());
    run_sdk_build_sync_with_tools(config_dir, source, prog, &dirs, &path_env)
}

pub(super) fn run_sdk_build_sync_with_tools(
    config_dir: &Path,
    source: SdkSource,
    prog: &Arc<Mutex<SdkBuildProgress>>,
    dirs: &[PathBuf],
    path_env: &OsStr,
) -> SdkBuildOutcome {
    let _uploaded_cleanup = match &source {
        SdkSource::UploadedZip(p) => Some(UploadCleanup(p.clone())),
        _ => None,
    };

    let cancel = prog
        .lock()
        .map(|p| p.cancel.clone())
        .unwrap_or_else(|_| Arc::new(std::sync::atomic::AtomicBool::new(false)));

    let Some(cmake) = find_executable_in(dirs, "cmake") else {
        return SdkBuildOutcome::Err("CMake was not found. Install CMake and click Re-check before building.".into());
    };

    let base = managed_camera_link_dir(config_dir);
    let sdk_dir = base.join("sdk");
    let probe_src = base.join("probe");
    let build_dir = probe_src.join("build");

    if let Err(e) = private_dir(&base).and_then(|()| private_dir(&sdk_dir)) {
        return SdkBuildOutcome::Err(format!("Could not create {}: {e}", sdk_dir.display()));
    }

    let sdk_res = match &source {
        SdkSource::Zip(zip) | SdkSource::UploadedZip(zip) => stage_sdk_zip(&cmake, path_env, zip, &sdk_dir, prog, &cancel),
        SdkSource::Folder(dir) => stage_sdk_folder(&cmake, path_env, dir, &sdk_dir, prog, &cancel),
        SdkSource::ExistingSdk => {
            push_log(prog, Some("Checking installed Sony SDK…"), &format!("Validating {}", sdk_dir.join("SimpleCli").display()));
            validate_simplecli(&sdk_dir.join("SimpleCli"))
        }
    };
    if let Err(msg) = sdk_res {
        push_log(prog, Some("Failed"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    #[cfg(target_os = "linux")]
    if let Err(msg) = linux_ensure_libxml2(
        &base,
        &sdk_dir.join("SimpleCli").join("external").join("crsdk"),
        dirs,
        path_env,
        prog,
        &cancel,
    ) {
        push_log(prog, Some("Warning"), &format!("Continuing without bundled libxml2.so.2 build ({msg})"));
    }

    if let Err(msg) = cancelled_err(&cancel) {
        push_log(prog, Some("Cancelled"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    push_log(prog, Some("Preparing probe C++ source files…"), &format!("Writing camset_probe sources into {}", base.display()));
    if let Err(msg) = write_embedded_sources(&base) {
        push_log(prog, Some("Failed"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    if stale_cmake_cache(&build_dir, &probe_src) {
        push_log(prog, None, "Clearing stale CMake cache…");
        let _ = remove_dir_all_force(&build_dir);
    }

    push_log(prog, Some("Configuring build with CMake…"), "Running cmake -S probe -B probe/build…");
    let mut cfg = std::process::Command::new(&cmake);
    cfg.arg("-S").arg(&probe_src).arg("-B").arg(&build_dir).env("PATH", path_env);
    if cfg!(windows) {
        cfg.env("VSLANG", "1033");
        if find_executable_in(dirs, "cl").is_none() {
            cfg.env_remove("CMAKE_GENERATOR")
                .env_remove("CMAKE_GENERATOR_PLATFORM")
                .env_remove("CMAKE_GENERATOR_TOOLSET");
            if let Some(vs_gen) = windows_vs_cmake_generator() {
                cfg.args(["-G", vs_gen]);
            }
            cfg.args(["-A", "x64"]);
        }
    } else if cfg!(target_os = "macos") {
        let mac_arch = if std::env::consts::ARCH == "aarch64" { "arm64" } else { "x86_64" };
        cfg.arg(format!("-DCMAKE_OSX_ARCHITECTURES={mac_arch}"));
    }
    match run_helper_cancellable(&mut cfg, None, Duration::from_secs(300), Some(&cancel)) {
        Ok((Some(0), out)) => push_log(prog, None, &out),
        Ok((code, out)) => {
            let _ = remove_dir_all_force(&build_dir);
            push_log(prog, Some("Configure failed"), &out);
            return SdkBuildOutcome::Err(format!(
                "CMake configuration failed (exit {code:?}). Check the build log below for missing compiler or SDK details."
            ));
        }
        Err(e) => {
            let _ = remove_dir_all_force(&build_dir);
            let msg = format!("Could not start CMake configure: {e}");
            push_log(prog, Some("Configure failed"), &msg);
            return SdkBuildOutcome::Err(msg);
        }
    }

    if let Err(msg) = cancelled_err(&cancel) {
        push_log(prog, Some("Cancelled"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    push_log(prog, Some("Compiling camset_probe (usually 1–3 minutes)…"), "Running cmake --build probe/build --config Release --clean-first…");
    let mut build = std::process::Command::new(&cmake);
    build.args(["--build"]).arg(&build_dir).args(["--config", "Release", "--clean-first"]).env("PATH", path_env);
    if cfg!(windows) {
        build.env("VSLANG", "1033");
    }
    match run_helper_cancellable(&mut build, None, Duration::from_secs(600), Some(&cancel)) {
        Ok((Some(0), out)) => push_log(prog, None, &out),
        Ok((code, out)) => {
            let crsdk_hint = shown_path(&sdk_dir.join("SimpleCli").join("external").join("crsdk"));
            let hint = if cfg!(target_os = "linux") && out.contains("libxml2.so.2") {
                format!(" Missing libxml2.so.2 — install libxml2 or place libxml2.so.2 inside {crsdk_hint}.")
            } else {
                String::new()
            };
            push_log(prog, Some("Build failed"), &out);
            return SdkBuildOutcome::Err(format!(
                "Building camset_probe failed (exit {code:?}).{hint} Check the build log below for compiler or linker errors."
            ));
        }
        Err(e) => {
            let msg = format!("Could not start CMake build: {e}");
            push_log(prog, Some("Build failed"), &msg);
            return SdkBuildOutcome::Err(msg);
        }
    }

    let Some(built_exe) = locate_built_probe_in(&build_dir) else {
        let msg = format!("Build succeeded cleanly, but no executable was found inside {}", build_dir.display());
        push_log(prog, Some("Verification failed"), &msg);
        return SdkBuildOutcome::Err(msg);
    };

    let sdk_os = host_sdk_os().unwrap_or("");
    let cr_core = cr_core_name_for(sdk_os).unwrap_or("");
    if !cr_core.is_empty() && !built_exe.parent().is_some_and(|d| d.join(cr_core).is_file()) {
        let msg = format!("Built {}, but Sony SDK library {cr_core} was not copied beside it.", built_exe.display());
        push_log(prog, Some("Verification failed"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    push_log(prog, Some("Verifying built executable…"), &format!("Running {} smoke test…", built_exe.display()));
    let mut smoke = std::process::Command::new(&built_exe);
    if let Some(dir) = built_exe.parent() {
        smoke.current_dir(dir);
    }
    match run_helper_cancellable(&mut smoke, None, Duration::from_secs(15), Some(&cancel)) {
        Ok((Some(2), out)) if out.contains("camset_probe") => {
            push_log(prog, Some("Done"), &format!("Smoke test OK:\n{}", out.trim()));
            SdkBuildOutcome::Ok { probe_path: built_exe, note: post_build_note() }
        }
        Ok((code, out)) => {
            let crsdk_hint = shown_path(&sdk_dir.join("SimpleCli").join("external").join("crsdk"));
            let hint = if cfg!(target_os = "linux") && out.contains("libxml2.so.2") {
                format!(" Missing libxml2.so.2 on this system — install libxml2 or place libxml2.so.2 in {crsdk_hint}.")
            } else {
                String::new()
            };
            push_log(prog, Some("Smoke test failed"), &out);
            SdkBuildOutcome::Err(format!(
                "Built {}, but running it failed its verification check (exit {code:?}).{hint} See build log below.",
                built_exe.display()
            ))
        }
        Err(e) => {
            let msg = format!("Built {}, but could not start it: {e}", built_exe.display());
            push_log(prog, Some("Smoke test failed"), &msg);
            SdkBuildOutcome::Err(msg)
        }
    }
}


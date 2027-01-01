use super::camera::Camera;
use super::setting::{Frame, Layout, MenuRow, Setting, Values};
use crate::camset::{firmware_number, CamSet, CamSetError, FileFormat};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Optional provenance metadata describing whether a definition came from on-camera proofs or an unverified draft.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Provenance {
    pub evidence_tier: String,
    pub source_schema_version: Option<String>,
    pub generator_name: Option<String>,
    pub generator_version: Option<String>,
    pub bundle_sha256: Option<String>,
    pub bundle_sri: Option<String>,
}

/// A camera definition (editor/definitions/<model>_fw<firmware>.json): what every record of one model and firmware's
/// settings file means. `Schema::default()` is no definition at all: no tabs, no settings, nothing named.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Schema {
    /// The layout of the definition file itself (`DEFINITION_FORMAT`).
    pub definition_format: u32,
    pub model: String,
    pub tabs: Vec<String>,
    /// The one record layout the definition was checked on (exactly one: `Schema::check`).
    pub layouts: Vec<Layout>,
    pub settings: Vec<Setting>,
    /// The camera's top menu rows in the camera's order (`MenuRow`): what the Menu shows of the camera's rows a
    /// settings file does not hold (`Line::NoRecord`). A definition without the array (an older one) has none.
    #[serde(default)]
    pub menu: Vec<MenuRow>,
    /// Everything the editor knows about this camera body beyond its settings. A missing part
    /// hides the feature it drives.
    #[serde(default)]
    pub camera: Camera,
    /// Optional provenance metadata (evidence tier and source bundle digest).
    #[serde(default)]
    pub provenance: Option<Provenance>,
    /// Optional photographer guide entries for submenu headings and camera-only rows.
    #[serde(default)]
    pub menu_guides: MenuGuides,
    /// The help file whose text replaced the schema's, and who wrote it; empty = the schema's own.
    #[serde(skip)]
    pub help_src: String,
    /// Help files found under this definition's help file name but not used, and why in plain words: another
    /// camera's (their own model and firmware decide, not their name), or not a help file (`Schema::apply_help`).
    #[serde(skip)]
    pub help_refused: Vec<(PathBuf, String)>,
    /// Where the definition was read from.
    #[serde(skip)]
    pub origin: Origin,
    /// A definition of the user's that is used in place of a shipped one of the same model and firmware, or the
    /// shipped one so replaced.
    #[serde(skip)]
    pub overrides: bool,
    #[serde(skip)]
    pub overridden: bool,
    #[serde(skip)]
    pub proved_count: usize,
    #[serde(skip)]
    pub unverified_count: usize,
}

/// The definition layout this editor reads. A definition of a newer format is refused with a clear message instead
/// of being misread (docs/decisions/0019). 2: the lean definition (its proofs say which values they checked, never
/// how, when or from which state; the evidence stays with whoever mapped the camera, docs/decisions/0016).
pub const DEFINITION_FORMAT: u32 = 2;

/// The oldest definition layout this editor reads: a format-1 definition carries the mapping's evidence and names its
/// checked values another way, so it is refused with what to do (write it again with the kit).
pub const OLDEST_DEFINITION_FORMAT: u32 = 2;

/// How `Schema::from_text` begins a refusal whose cause is the JSON reader's own text (a syntax error), which follows
/// in brackets: a caller words it plainly and keeps that text for Expert mode.
pub const NOT_JSON: &str = "not a readable JSON file";

/// How `Schema::from_text` begins a refusal whose cause is the typed reader's own text (a field missing or of the
/// wrong kind, with its line and column), which follows after ": ".
pub const NOT_A_DEFINITION: &str = "does not read as a camera definition";

/// Where a definition was found: among the ones shipped with the editor (read-only), or in the user's own folder,
/// `definitions/` beside the preferences (the only folder the editor writes).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Origin {
    #[default]
    None,
    Shipped(PathBuf),
    User(PathBuf),
}

impl Origin {
    pub fn path(&self) -> Option<&Path> {
        match self {
            Origin::None => None,
            Origin::Shipped(p) | Origin::User(p) => Some(p),
        }
    }

    /// How Settings names it: "built-in" or "yours".
    pub fn word(&self) -> &'static str {
        match self {
            Origin::None => "none",
            Origin::Shipped(_) => "built-in",
            Origin::User(_) => "yours",
        }
    }

    pub fn is_shipped(&self) -> bool {
        matches!(self, Origin::Shipped(_))
    }
}

/// A help text file (schemas/help-file.schema.json): each setting's help by key, for one model and
/// firmware. The published schema carries the project's own words; a help file found on this computer
/// (the camera's own In-Camera Guide text, which is Sony's and kept privately) is shown in their place, only when
/// its own `model` and `firmware` are the definition's (`Schema::help_refusal`): setting keys can be the same on two
/// Sony bodies, so another camera's text would attach to the wrong settings.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct HelpFile {
    /// The model and firmware the file says it is for; empty = it does not say, and it is not used.
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub firmware: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub settings: std::collections::HashMap<String, HelpText>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct HelpText {
    #[serde(default)]
    pub help: String,
    #[serde(default)]
    pub option_help: Vec<(i64, String)>,
}

/// Photographer guide entry for a submenu heading or camera-only row (`menu_guides`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MenuGuideDef {
    pub help: String,
    pub guide: String,
    pub affects: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MenuGuides {
    pub submenus: std::collections::BTreeMap<String, MenuGuideDef>,
    pub no_record: std::collections::BTreeMap<String, MenuGuideDef>,
}

/// Maximum settings file size loaded locally (matches the web server limit).
pub const MAX_DAT_BYTES: usize = 4 << 20;

/// Maximum JSON definition or help file size loaded locally.
pub const MAX_JSON_BYTES: usize = 32 << 20;

/// Read a regular file into memory up to `max_bytes`; refuses directories, special files, and oversized inputs.
pub fn read_bytes_bounded(path: &Path, max_bytes: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    let mut f = std::fs::File::open(path)?;
    let meta = f.metadata()?;
    if !meta.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a regular file"));
    }
    let limit = (max_bytes as u64).saturating_add(1);
    let mut buf = Vec::with_capacity((meta.len() as usize).min(max_bytes));
    f.by_ref().take(limit).read_to_end(&mut buf)?;
    if buf.len() > max_bytes {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("file exceeds {max_bytes} byte limit"),
        ));
    }
    Ok(buf)
}

/// Read a UTF-8 regular file into memory up to `max_bytes`.
pub fn read_string_bounded(path: &Path, max_bytes: usize) -> std::io::Result<String> {
    let bytes = read_bytes_bounded(path, max_bytes)?;
    String::from_utf8(bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// Resolve the user's home folder from `var`, preferring `%USERPROFILE%` on Windows and `$HOME` elsewhere,
/// ignoring empty or relative paths.
pub fn home_dir_from(var: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    let names = if cfg!(windows) { ["USERPROFILE", "HOME"] } else { ["HOME", "USERPROFILE"] };
    names
        .into_iter()
        .filter_map(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .find(|p| p.is_absolute())
}

/// Resolve the user's home folder from the process environment, rejecting empty or relative paths.
pub fn home_dir() -> Option<PathBuf> {
    home_dir_from(&|k| std::env::var_os(k))
}

/// The editor's own folder (preferences, help files): camset_editor in $XDG_CONFIG_HOME, %APPDATA%
/// or ~/.config.
pub fn config_dir() -> PathBuf {
    config_dir_from(&|k| std::env::var_os(k))
}

/// `config_dir` with the environment as `var` gives it. An empty or relative value is not taken (as the XDG rules
/// say): it would put the editor's folder wherever the editor happens to be started.
pub(super) fn config_dir_from(var: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    let abs = |k: &str| var(k).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = abs("XDG_CONFIG_HOME")
        .or_else(|| abs("APPDATA"))
        .or_else(|| home_dir_from(var).map(|h| h.join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("camset_editor")
}

/// Where the definitions shipped with the editor are looked for, in order: $CAMSET_DEFINITIONS_DIR; `definitions/`
/// beside the program (the Windows zip, the Linux tarball and install); the app's Resources/definitions (macOS); and,
/// running from a checkout, editor/definitions, the program being editor/target/<profile>/camset_editor. Only
/// places found from the program itself: a `definitions/` folder wherever the editor happens to be started is not
/// taken for the shipped set.
pub fn shipped_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("CAMSET_DEFINITIONS_DIR").map(PathBuf::from).into_iter().collect();
    // the program as it was started, and with links followed (a link in ~/.local/bin, say; macOS keeps the link)
    let exe = std::env::current_exe().ok();
    let real = exe.as_deref().and_then(|e| std::fs::canonicalize(e).ok());
    for dir in [real.as_deref(), exe.as_deref()].into_iter().flatten().filter_map(Path::parent) {
        for d in [dir.join("definitions"), dir.join("../Resources/definitions"), dir.join("../../definitions")] {
            if !v.contains(&d) {
                v.push(d);
            }
        }
    }
    v
}

/// The first of `shipped_dirs` that is a folder.
pub fn shipped_dir() -> Option<PathBuf> {
    shipped_dirs().into_iter().find(|d| d.is_dir())
}

/// Every definition the editor found: the shipped ones first, then the user's, which replace a shipped one of the
/// same model and firmware; and the files it could not use, with why.
#[derive(Clone, Debug, Default)]
pub struct Definitions {
    pub list: Vec<Schema>,
    /// Files that are not used, and why in plain words (format too new, not a definition, a duplicate…).
    pub rejected: Vec<(PathBuf, String)>,
    /// Files used but named otherwise than `<model>_fw<firmware>.json`: the name to give them.
    pub misnamed: Vec<(PathBuf, String)>,
    /// The shipped set's folder (None: not found) and where it was looked for.
    pub shipped_dir: Option<PathBuf>,
    pub looked_in: Vec<PathBuf>,
    /// The user's folder: the only one the editor writes.
    pub user_dir: PathBuf,
    /// The model and the save time each sample beside a definition names in its header (`camera.sample`, read with
    /// that definition's container block): how the sample, and any file made from it, is known however it is opened
    /// (`is_sample`). The editor never changes a header, so a file saved from the sample keeps both.
    pub sample_marks: Vec<(String, String)>,
    /// Sorted sample entries `(list_index, file_path)` precomputed once on `reload` so per-frame UI checks avoid disk stats.
    cached_samples: Vec<(usize, PathBuf)>,
}

impl Definitions {
    /// Read the shipped folder (when there is one) and the user's, applying the help files found in `help_dirs`.
    pub fn load(shipped_dir: Option<PathBuf>, looked_in: Vec<PathBuf>, user_dir: PathBuf, help_dirs: &[PathBuf]) -> Definitions {
        let mut d = Definitions { shipped_dir, looked_in, user_dir, ..Default::default() };
        d.reload(help_dirs);
        d
    }

    /// Reuse an already-loaded shipped-only `Definitions`, reading only `user_dir` and applying `help_dirs` when needed.
    pub fn clone_with_user_dir(&self, user_dir: PathBuf, help_dirs: &[PathBuf]) -> Definitions {
        let mut list = self.list.clone();
        let mut rejected = self.rejected.clone();
        let mut misnamed = self.misnamed.clone();
        let shipped = list.len();
        let has_user = std::fs::read_dir(&user_dir).is_ok_and(|mut it| {
            it.any(|e| e.ok().is_some_and(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))))
        });
        let has_help = !help_dirs.is_empty() && help_dirs.iter().any(|d| d.is_dir());
        if !has_user && !has_help {
            return Definitions {
                list,
                rejected,
                misnamed,
                shipped_dir: self.shipped_dir.clone(),
                looked_in: self.looked_in.clone(),
                user_dir,
                sample_marks: self.sample_marks.clone(),
                cached_samples: self.cached_samples.clone(),
            };
        }
        if has_user {
            Self::read_folder(&user_dir, false, &mut list, &mut rejected, &mut misnamed);
            for i in shipped..list.len() {
                let key = (list[i].model.clone(), list[i].firmware().to_string());
                for j in 0..shipped {
                    if (list[j].model.as_str(), list[j].firmware()) == (key.0.as_str(), key.1.as_str()) {
                        list[j].overridden = true;
                        list[i].overrides = true;
                    }
                }
            }
        }
        if has_help {
            for s in &mut list {
                s.apply_help(help_dirs);
            }
        }
        if has_user {
            Self::intern_value_tables(&mut list);
        }
        let cached_samples = if has_user { Self::collect_samples(&list) } else { self.cached_samples.clone() };
        let mut out = Definitions {
            list,
            rejected,
            misnamed,
            shipped_dir: self.shipped_dir.clone(),
            looked_in: self.looked_in.clone(),
            user_dir,
            sample_marks: self.sample_marks.clone(),
            cached_samples,
        };
        if has_user {
            out.sample_marks = out.read_sample_marks();
        }
        out
    }

    /// Read both folders again (a definition may have been changed, added or removed).
    pub fn reload(&mut self, help_dirs: &[PathBuf]) {
        let (mut list, mut rejected, mut misnamed) = (Vec::new(), Vec::new(), Vec::new());
        if let Some(dir) = &self.shipped_dir {
            Self::read_folder(dir, true, &mut list, &mut rejected, &mut misnamed);
        }
        let shipped = list.len();
        Self::read_folder(&self.user_dir, false, &mut list, &mut rejected, &mut misnamed);
        // a user definition replaces the shipped one of the same model and firmware
        for i in shipped..list.len() {
            let key = (list[i].model.clone(), list[i].firmware().to_string());
            for j in 0..shipped {
                if (list[j].model.as_str(), list[j].firmware()) == (key.0.as_str(), key.1.as_str()) {
                    list[j].overridden = true;
                    list[i].overrides = true;
                }
            }
        }
        for s in &mut list {
            s.apply_help(help_dirs);
        }
        Self::intern_value_tables(&mut list);
        (self.list, self.rejected, self.misnamed) = (list, rejected, misnamed);
        self.cached_samples = Self::collect_samples(&self.list);
        self.populate_missing_memory_signatures();
        self.sample_marks = self.read_sample_marks();
    }

    /// Populate `camera.ui.card_presets.memory_signature` from the definition's sample `.DAT` when a user-added
    /// definition omits it.
    fn populate_missing_memory_signatures(&mut self) {
        let samples = self.samples();
        for (i, p) in samples {
            let needs = self.list[i]
                .camera
                .ui
                .as_ref()
                .and_then(|u| u.card_presets.as_ref())
                .is_some_and(|cp| cp.memory_signature.is_none());
            if !needs {
                continue;
            }
            let Some(block) = self.list[i].camera.file.clone() else { continue };
            let Ok(bytes) = std::fs::read(&p) else { continue };
            let Ok(cs) = CamSet::read(&bytes, &Arc::new(block)) else { continue };
            if let Some(sig) = cs.section_layout_signature(1) {
                if let Some(cp) = self.list[i].camera.ui.as_mut().and_then(|u| u.card_presets.as_mut()) {
                    cp.memory_signature = Some(sig);
                }
            }
        }
    }

    /// Candidate relative folder patterns on a mounted memory card across active definitions.
    pub fn card_folders(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in self.in_use() {
            if let Some(ui) = &s.camera.ui {
                for f in &ui.card_folders {
                    if !f.is_empty() && !out.contains(f) {
                        out.push(f.clone());
                    }
                }
            }
            if let Some(f) = s.camera.text.card_folder.as_ref().filter(|f| !f.is_empty()) {
                if !out.contains(f) {
                    out.push(f.clone());
                }
            }
        }
        out
    }

    /// Intern identical non-empty option lists across all loaded schemas into shared `Arc` allocations.
    fn intern_value_tables(list: &mut [Schema]) {
        let mut pool: std::collections::HashSet<Arc<[(i64, String)]>> = std::collections::HashSet::new();
        for schema in list {
            for setting in &mut schema.settings {
                if setting.values.is_empty() {
                    continue;
                }
                if let Some(existing) = pool.get(setting.values.arc()) {
                    setting.values = Values::from_arc(Arc::clone(existing));
                } else {
                    pool.insert(Arc::clone(setting.values.arc()));
                }
            }
        }
    }

    /// The model and save time in each sample's header (`sample_marks`), read with its own definition's block; a
    /// sample that cannot be read, or that the block does not describe, names none.
    fn read_sample_marks(&self) -> Vec<(String, String)> {
        use std::io::Read;
        let mut out: Vec<(String, String)> = Vec::new();
        for (i, p) in self.samples() {
            let Some(block) = self.list[i].camera.file.as_ref() else { continue };
            let Ok(f) = std::fs::File::open(&p) else { continue };
            let mut d = Vec::with_capacity(256);
            if f.take(256).read_to_end(&mut d).is_err() {
                continue;
            }
            if !block.magic_matches(&d) {
                continue;
            }
            if let (Some(model), Some(saved)) = (block.peek_model(&d), block.peek_saved(&d)) {
                if !out.contains(&(model.clone(), saved.clone())) {
                    out.push((model, saved));
                }
            }
        }
        out
    }

    /// Whether `c` is a sample beside a definition, or a file made from one: its header names the model and the save
    /// time one of them names (`sample_marks`). Such a file is never written to a camera: the sample is the camera's
    /// file with its personal text taken out and a save time of its own put in, so no camera wrote it as it is.
    pub fn is_sample(&self, c: &CamSet) -> bool {
        let (model, saved) = (c.model(), c.timestamp());
        self.sample_marks.iter().any(|(m, s)| *m == model && *s == saved)
    }

    /// The *.json files of one folder, sorted by name, read as definitions. A second file of the same model and
    /// firmware in the folder is not used.
    fn read_folder(dir: &Path, shipped: bool, list: &mut Vec<Schema>, rejected: &mut Vec<(PathBuf, String)>, misnamed: &mut Vec<(PathBuf, String)>) {
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|it| it.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")) && p.is_file()).collect())
            .unwrap_or_default();
        files.sort();
        let parsed: Vec<(PathBuf, Result<Schema, String>)> = if files.len() <= 1 {
            files.into_iter().map(|p| { let res = Schema::from_file(&p); (p, res) }).collect()
        } else {
            let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(files.len()).max(1);
            let mut slots: Vec<Option<(PathBuf, Result<Schema, String>)>> = (0..files.len()).map(|_| None).collect();
            std::thread::scope(|scope| {
                let mut rem = slots.as_mut_slice();
                let mut start = 0;
                for w in 0..workers {
                    let count = (files.len() - start) / (workers - w);
                    let (chunk, rest) = rem.split_at_mut(count);
                    rem = rest;
                    let slice = &files[start..start + count];
                    scope.spawn(move || {
                        for (slot, p) in chunk.iter_mut().zip(slice.iter()) {
                            *slot = Some((p.clone(), Schema::from_file(p)));
                        }
                    });
                    start += count;
                }
            });
            slots.into_iter().map(Option::unwrap).collect()
        };
        let first = list.len();
        for (p, res) in parsed {
            match res {
                Ok(mut s) => {
                    if let Some(other) = list[first..].iter().find(|o| o.model == s.model && o.firmware() == s.firmware()) {
                        let name = other.origin.path().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
                        rejected.push((p, format!("{} firmware {} is defined already by {name} in the same folder", s.model, s.firmware())));
                        continue;
                    }
                    if p.file_name().and_then(|n| n.to_str()) != Some(s.file_name().as_str()) {
                        misnamed.push((p.clone(), s.file_name()));
                    }
                    s.origin = if shipped { Origin::Shipped(p) } else { Origin::User(p) };
                    list.push(s);
                }
                Err(e) => rejected.push((p, e)),
            }
        }
    }

    /// The definitions in use: every one but a shipped one the user's replaces.
    pub fn in_use(&self) -> impl Iterator<Item = &Schema> {
        self.list.iter().filter(|s| !s.overridden)
    }

    /// The definition in use for a model and firmware.
    pub fn find(&self, model: &str, firmware: &str) -> Option<&Schema> {
        self.in_use().find(|s| s.model == model && s.firmware() == firmware)
    }

    /// The shipped definition of a model and firmware, whether or not the user's replaces it.
    pub fn shipped(&self, model: &str, firmware: &str) -> Option<&Schema> {
        self.list.iter().find(|s| s.origin.is_shipped() && s.model == model && s.firmware() == firmware)
    }

    pub(super) fn collect_samples(list: &[Schema]) -> Vec<(usize, PathBuf)> {
        let mut out: Vec<(usize, PathBuf)> = list.iter().enumerate().filter_map(|(i, s)| {
            let name = s.camera.sample.as_deref().filter(|n| safe_file_part(n))?;
            let p = s.origin.path()?.parent()?.join(name);
            p.is_file().then_some((i, p))
        }).collect();
        out.sort_by_key(|(i, _)| {
            let s = &list[*i];
            (!s.origin.is_shipped(), s.is_unverified_draft(), s.is_mixed_draft(), s.model.clone(), s.firmware().to_string())
        });
        out
    }

    /// The samples the definitions name (`camera.sample`, a file beside the definition) that are there: each
    /// definition's place in `list` and the file. The shipped ones first, Verified before mixed before Draft, then by model and
    /// firmware. Precomputed on `reload` so UI frames incur zero filesystem stat calls.
    pub fn samples(&self) -> Vec<(usize, PathBuf)> {
        self.cached_samples.clone()
    }

    /// "ILCE-1M2 (firmware 4.00)" for each definition in use: what the editor works with. One from the user's folder
    /// says so, as Settings' list of definitions does: "(firmware 4.00, added by you)", or, used in place of a
    /// built-in one of the same model and firmware, "(firmware 4.00, yours, in place of the built-in one)".
    pub fn works_with(&self) -> Vec<String> {
        self.in_use().map(|s| {
            let yours = match (&s.origin, s.overrides) {
                (Origin::User(_), true) => ", yours, in place of the built-in one",
                (Origin::User(_), false) => ", added by you",
                _ => "",
            };
            format!("{} (firmware {}{yours})", s.model_words(), s.firmware())
        }).collect()
    }

    /// Counts of active definitions split into `(verified, mixed, draft)`.
    pub fn support_tier_counts(&self) -> (usize, usize, usize) {
        self.in_use().fold((0, 0, 0), |(v, m, d), s| {
            if s.is_unverified_draft() {
                (v, m, d + 1)
            } else if s.is_mixed_draft() {
                (v, m + 1, d)
            } else {
                (v + 1, m, d)
            }
        })
    }

    /// Counts of active definitions split into `(verified_or_mixed, draft)`.
    pub fn support_counts(&self) -> (usize, usize) {
        let (v, m, d) = self.support_tier_counts();
        (v + m, d)
    }

    /// Compact summary of supported cameras in use (e.g. `"2 verified, 1 partly verified, 13 draft"`).
    pub fn support_summary(&self) -> String {
        let (v, m, d) = self.support_tier_counts();
        let mut parts = Vec::new();
        if v > 0 { parts.push(format!("{v} verified")); }
        if m > 0 { parts.push(format!("{m} partly verified")); }
        if d > 0 { parts.push(format!("{d} draft")); }
        if parts.is_empty() { "none".into() } else { parts.join(", ") }
    }

    /// Structured per-camera support entries `(model_words, firmware, is_draft, source_note)` for UI lists.
    pub fn supported_entries(&self) -> Vec<(String, String, bool, String)> {
        self.in_use().map(|s| {
            let note = match (&s.origin, s.overrides) {
                (Origin::User(_), true) => "yours, in place of the built-in one".to_string(),
                (Origin::User(_), false) => "added by you".to_string(),
                _ => String::new(),
            };
            (s.model_words(), s.firmware().to_string(), s.is_unverified_draft(), note)
        }).collect()
    }

    /// A model code as the window names that camera: with the name a definition of it gives ("ILCE-1M2 · α1 II"),
    /// else the code as it is.
    pub fn model_words(&self, model: &str) -> String {
        self.in_use().find(|s| s.model == model).map(|s| s.model_words()).unwrap_or_else(|| model.to_string())
    }

    /// The distinct container blocks of the definitions `pool` lets through, in order: definitions of one container
    /// share its block, so a file is read once per distinct block.
    fn blocks(&self, pool: impl Fn(&Schema) -> bool) -> Vec<&FileFormat> {
        let mut out: Vec<&FileFormat> = Vec::new();
        for f in self.list.iter().filter(|s| pool(s)).filter_map(|s| s.camera.file.as_ref()) {
            if !out.contains(&f) {
                out.push(f);
            }
        }
        out
    }

    /// How many first bytes of a file `is_settings_file` looks at: as far as the furthest container's magic ends.
    pub fn magic_len(&self) -> usize {
        self.blocks(|_| true).iter().filter_map(|f| f.magic_end()).max().unwrap_or(0)
    }

    /// Whether `d` starts as some definition's container does (a settings file, as far as its first bytes say).
    pub fn is_settings_file(&self, d: &[u8]) -> bool {
        self.blocks(|_| true).iter().any(|f| f.magic_matches(d))
    }

    /// Read a settings file by trial (docs/decisions/0019, 0020): for each distinct block of the definitions in use
    /// (with `shipped_only`, of the shipped ones, as the sample is read), its magic first; then the file framed with
    /// it, which its trailer checksum must confirm; then its model text against the definitions sharing the block;
    /// then its firmware, that firmware's definition, else the nearest of that model. A file of a model no definition
    /// covers is read with the first block whose magic matched and that frames it, and matches none.
    pub fn open(&self, d: &[u8], shipped_only: bool) -> Result<Opened, CamSetError> {
        let pool = |s: &Schema| if shipped_only { s.origin.is_shipped() } else { !s.overridden };
        let mut err = if crate::camset::is_older_son_format(d) { CamSetError::OlderFormat } else { CamSetError::NotCamSet };
        // framed with `block`, its trailer checksum holding; else why not, kept for the end
        let mut frame = |block: &FileFormat| match CamSet::read(d, &Arc::new(block.clone())) {
            Ok(s) if s.trailer_checksum_ok() => Some(s),
            Ok(_) => {
                err = CamSet::parse(d, &Arc::new(block.clone())).err().unwrap_or(CamSetError::NotCamSet);
                None
            }
            Err(e) => {
                err = e;
                None
            }
        };
        // before a definition is picked, only the magic, the model and the firmware are read
        let mut others: Vec<&FileFormat> = Vec::new();
        for block in self.blocks(pool) {
            let (Some(model), Some(fw)) = (block.peek_model(d), block.peek_firmware(d)) else { continue };
            if !block.magic_matches(d) {
                continue;
            }
            match self.pick(block, &model, &fw, shipped_only) {
                (Some(i), how) => {
                    if let Some(set) = frame(block) {
                        return Ok(Opened { set, def: Some(i), how });
                    }
                }
                (None, _) => others.push(block),
            }
        }
        // no definition of its model: the first container that frames it
        for block in others {
            if let Some(set) = frame(block) {
                return Ok(Opened { set, def: None, how: Match::None });
            }
        }
        Err(err)
    }

    /// The definition for a file read with `block` that names `model` and firmware `fw`: of the definitions sharing
    /// the block (in use, or shipped only), that model's at that firmware, else the nearest firmware of that model (a
    /// tie going to the newer), else none. Its place in `list`.
    pub fn pick(&self, block: &FileFormat, model: &str, fw: &str, shipped_only: bool) -> (Option<usize>, Match) {
        let pool = |s: &Schema| if shipped_only { s.origin.is_shipped() } else { !s.overridden };
        let of_model: Vec<usize> = (0..self.list.len())
            .filter(|&i| pool(&self.list[i]) && self.list[i].camera.file.as_ref() == Some(block) && self.list[i].model == model)
            .collect();
        if let Some(&i) = of_model.iter().find(|&&i| self.list[i].firmware() == fw) {
            return (Some(i), Match::Exact);
        }
        let near = |i: usize| {
            let (a, b) = (firmware_number(fw), firmware_number(self.list[i].firmware()));
            // nearest first; of two as near, the newer
            (a.zip(b).map_or(u32::MAX, |(a, b)| a.abs_diff(b)), std::cmp::Reverse(b))
        };
        match of_model.iter().min_by_key(|&&i| near(i)) {
            Some(&i) => (Some(i), Match::Near { file_fw: fw.to_string() }),
            None => (None, Match::None),
        }
    }
}

/// How a settings file found its definition.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Match {
    /// The definition of the file's model and firmware.
    Exact,
    /// No definition of the file's own firmware: the nearest one of its model. `file_fw` is the file's firmware.
    Near { file_fw: String },
    /// No definition of the file's model: the file is read with the framing of a container that fits it, and
    /// nothing is named.
    #[default]
    None,
}

/// A file read by trial (`Definitions::open`): the file, the definition picked (its place in `Definitions::list`)
/// and how it matched.
#[derive(Debug)]
pub struct Opened {
    pub set: CamSet,
    pub def: Option<usize>,
    pub how: Match,
}


/// The definition formats this editor reads, in words: "format 2", or "formats 2 to 3".
fn formats_read() -> String {
    if OLDEST_DEFINITION_FORMAT == DEFINITION_FORMAT {
        format!("format {DEFINITION_FORMAT}")
    } else {
        format!("formats {OLDEST_DEFINITION_FORMAT} to {DEFINITION_FORMAT}")
    }
}

impl Schema {
    /// A definition read from its text, checked: the format first (a newer one is refused with what to do), then
    /// the typed reading (its message names the line and column), then `check`.
    pub fn from_text(text: &str) -> Result<Schema, String> {
        #[derive(serde::Deserialize)]
        struct RawHeader {
            definition_format: Option<serde_json::Value>,
            settings: Option<serde::de::IgnoredAny>,
        }
        let header: RawHeader = match serde_json::from_str(text) {
            Ok(h) => h,
            Err(e) => {
                // Distinguish non-object JSON (e.g. `[]`, `"x"`) from syntax errors without double-parsing valid files.
                return match serde_json::from_str::<serde_json::Value>(text) {
                    Ok(v) if !v.is_object() => Err("not a camera definition (it has no settings list)".into()),
                    Ok(_) => Err(format!("{NOT_A_DEFINITION}: {e}")),
                    Err(je) => Err(format!("{NOT_JSON} ({je})")),
                };
            }
        };
        if header.settings.is_none() {
            return Err("not a camera definition (it has no settings list)".into());
        }
        match header.definition_format {
            None => return Err("no definition_format: written for an older Camset Editor, or not by the kit".into()),
            Some(f) => match f.as_u64() {
                Some(n) if n > DEFINITION_FORMAT as u64 => {
                    return Err(format!("needs a newer Camset Editor (definition format {n}; this one reads up to {DEFINITION_FORMAT})"));
                }
                Some(n) if n >= 1 && n < OLDEST_DEFINITION_FORMAT as u64 => {
                    return Err(format!("it was made by an older mapping kit (definition format {n}), and this editor needs the newer form ({}). Ask whoever made it for a new one (if you mapped the camera yourself: run kit/definition_update.py --write)", formats_read()));
                }
                Some(n) if n >= 1 => {}
                _ => return Err(format!("its definition_format is {f}, which is not a format this editor knows (it reads {})", formats_read())),
            },
        }
        let mut s: Schema = serde_json::from_str(text).map_err(|e| format!("{NOT_A_DEFINITION}: {e}"))?;
        if s.provenance.as_ref().is_some_and(|p| p.evidence_tier == "unverified") {
            for st in &mut s.settings {
                if let Some(p) = &mut st.proved {
                    if p.evidence_tier.is_none() {
                        p.evidence_tier = Some("unverified".into());
                    }
                }
            }
        }
        s.check()?;
        s.expand_card_preset_unproved_sets();
        s.refresh_counts();
        Ok(s)
    }

    /// Extend per-mode-bank `unproved_sets` onto matching logical card-preset sections (`M1`–`M4`) so proof badges
    /// and edit guards behave identically on card presets and in-body memories of the same shooting mode.
    fn expand_card_preset_unproved_sets(&mut self) {
        let base = self.camera.body_section_count();
        let total = self.camera.total_card_preset_slots();
        if base == 0 || total == 0 {
            return;
        }
        let mappings: Vec<(usize, usize)> = (base..(base + total))
            .map(|si| (si, self.camera.representative_body_section(si)))
            .collect();
        for st in &mut self.settings {
            if let Some(u) = &mut st.unproved_sets {
                for &(card_si, rep_body_si) in &mappings {
                    if u.sets.contains(&rep_body_si) && !u.sets.contains(&card_si) {
                        u.sets.push(card_si);
                    }
                }
            }
        }
    }

    /// A definition file read and checked (`from_text`); Err says why it cannot be used, in plain words.
    pub fn from_file(p: &Path) -> Result<Schema, String> {
        let text = read_string_bounded(p, MAX_JSON_BYTES).map_err(|e| format!("could not be read ({e})"))?;
        Self::from_text(&text)
    }

    /// What the typed reading does not check: one layout, of the definition's own model.
    pub fn check(&self) -> Result<(), String> {
        if self.model.trim().is_empty() {
            return Err("it names no model".into());
        }
        if self.layouts.len() != 1 {
            return Err(format!("a definition holds exactly one layout (one model and firmware); this one holds {}", self.layouts.len()));
        }
        let l = &self.layouts[0];
        if l.model != self.model {
            return Err(format!("its layout is for the {} but the definition is for the {}", l.model, self.model));
        }
        if l.firmware.trim().is_empty() {
            return Err("its layout names no firmware".into());
        }
        if let Some(m) = self.camera.model.as_ref().filter(|m| **m != self.model) {
            return Err(format!("its camera section is for the {m} but the definition is for the {}", self.model));
        }
        if let Some(f) = &self.camera.file {
            f.check().map_err(|e| format!("its file block does not hold together: {e}"))?;
        }
        self.check_ranges()?;
        self.check_keeps_apart()?;
        self.check_limits()?;
        self.check_frames()
    }

    /// Reject inverted `range` bounds (`lo > hi`) and non-positive `step`.
    fn check_ranges(&self) -> Result<(), String> {
        for s in &self.settings {
            if let Some(step) = s.step {
                if step <= 0 {
                    return Err(format!("{} has a step of {step}, not a positive number", s.name));
                }
            }
            if let Some((lo, hi)) = s.range {
                if lo > hi {
                    return Err(format!("{} has an inverted range ({lo} to {hi})", s.name));
                }
            }
        }
        Ok(())
    }

    /// A focus frame's coordinate (`frame`) as the kit writes it: an axis, x or y; the other one a setting of the
    /// definition whose frame is the other axis, names this one back and has limits for the same areas; each limit
    /// for some areas, either a range (lowest not above highest, within the setting's own range where it has one) or
    /// the bounds a box stays inside with the setting of its size, which the definition holds, and never both; where
    /// the limits change with a setting (`by`), one the definition holds, every range naming some of its values
    /// (`when`) and every box giving pictures for some of them, each a part of the grid's span and the bounds within the
    /// grid, and without `by` neither; its shooting modes (`in_modes`) the camera's, each in one entry, each `as` a value
    /// of `by` and `inferred` only beside one, the other coordinate's the same. A definition that says otherwise is
    /// refused, saying which, so the editor never places a frame from it.
    fn check_frames(&self) -> Result<(), String> {
        let by_key: std::collections::HashMap<&str, &Setting> = self.settings.iter().map(|s| (s.key.as_str(), s)).collect();
        fn areas(f: &Frame) -> Vec<&str> {
            let mut a: Vec<&str> = f.limits.iter().flat_map(|l| l.areas.iter().map(String::as_str)).collect();
            a.sort_unstable();
            a.dedup();
            a
        }
        // the shooting modes the camera names, its memory sets' and its live settings' (none named: any, as no section
        // then has a mode and Frame::picks gives such a frame no limits)
        let known: std::collections::BTreeSet<&str> = self.camera.memory_sets.iter().flat_map(|m| m.modes.keys().map(String::as_str))
            .chain(self.camera.live_mode.iter().flat_map(|l| l.modes.values().map(String::as_str))).collect();
        for s in &self.settings {
            let Some(f) = &s.frame else { continue };
            let why = |w: String| Err(format!("{} holds a focus frame's coordinate, but {w}", s.name));
            let other_axis = match f.axis.as_str() { "x" => "y", "y" => "x", a => return why(format!("its axis is {a:?}, not x or y")) };
            if f.limits.is_empty() {
                return why("it gives no limits".into());
            }
            let codes: Option<Vec<i64>> = match &f.by {
                Some(k) => match by_key.get(k.as_str()) {
                    Some(b) => Some(b.values.iter().map(|(v, _)| *v).collect()),
                    None => return why(format!("the definition holds no {k}, the setting its limits depend on")),
                },
                None => None,
            };
            let named = |when: &[i64]| match &codes {
                Some(c) => !when.is_empty() && when.iter().all(|v| c.contains(v)),
                None => when.is_empty(),
            };
            let mut seen_modes = std::collections::BTreeSet::new();
            for m in &f.in_modes {
                let fits = !m.modes.is_empty() && m.modes.iter().all(|x| (known.is_empty() || known.contains(x.as_str())) && seen_modes.insert(x.clone()))
                    && match (m.as_value, &codes) { (Some(v), Some(c)) => c.contains(&v), (Some(_), None) => false, (None, _) => !m.inferred };
                if !fits {
                    return why(format!("its shooting modes {} are not the camera's, each once, taking a value of {}", m.modes.join(", "), f.by.as_deref().unwrap_or("no setting")));
                }
            }
            for l in &f.limits {
                if l.areas.is_empty() || l.areas.iter().any(|a| a.trim().is_empty()) {
                    return why("a limit names no area".into());
                }
                match (l.range, l.inside, &l.size) {
                    (Some((lo, hi)), None, None) if lo <= hi && l.sizes_tried.is_empty() && l.grid.is_none() && l.pictures.is_empty()
                        && s.range.is_none_or(|(a, b)| a <= lo && hi <= b) => {}
                    (None, Some((lo, hi)), Some(k)) if lo <= hi && l.when.is_empty() => {
                        if !by_key.contains_key(k.as_str()) {
                            return why(format!("the definition holds no {k}, its box's size"));
                        }
                    }
                    _ => return why(format!("its limit for {} is neither a range within its own nor a box's bounds with its size", l.areas.join(", "))),
                }
                if l.range.is_some() && !named(&l.when) {
                    return why(format!("its limit for {} does not name values of {} as its frame says", l.areas.join(", "), f.by.as_deref().unwrap_or("no setting")));
                }
                if let Some((lo, hi)) = l.inside {
                    let pictures_fit = match (&codes, l.grid) {
                        (Some(_), Some(g)) => g > 0 && !l.pictures.is_empty() && l.sizes_tried.is_empty() && 0.0 <= lo && hi <= g as f64
                            && l.pictures.iter().all(|p| named(&p.when) && 0 < p.fraction.0 && p.fraction.0 <= p.fraction.1
                                && p.sizes_range.is_none_or(|(a, b)| a <= b && p.sizes_tried.is_empty())),
                        (None, None) => l.pictures.is_empty(),
                        _ => false,
                    };
                    if !pictures_fit {
                        return why(format!("its box's pictures for {} do not fit its grid and the values of {}", l.areas.join(", "), f.by.as_deref().unwrap_or("no setting")));
                    }
                }
            }
            let Some(o) = by_key.get(f.with.as_str()) else { return why(format!("the definition holds no {}", f.with)) };
            match &o.frame {
                Some(of) if of.axis == other_axis && of.with == s.key && of.by == f.by && of.in_modes == f.in_modes && areas(of) == areas(f) => {}
                _ => return why(format!("{} is not its other coordinate, with limits for the same areas by the same setting and modes", o.name)),
            }
        }
        Ok(())
    }

    /// A switch that keeps copies apart (`keeps_apart`) as the kit writes it: some of the switch's own values, not all
    /// of them, keeping apart a setting the definition holds that lists copies it holds, and a value the camera sets
    /// them to that each of them holds (one of its named values, or a number of its range on its step). A definition
    /// that says otherwise is refused, saying which, so the editor never asks a question or writes a value from it.
    fn check_keeps_apart(&self) -> Result<(), String> {
        let by_key: std::collections::HashMap<&str, &Setting> = self.settings.iter().map(|s| (s.key.as_str(), s)).collect();
        let holds = |s: &Setting, v: i64| s.values.iter().any(|(x, _)| *x == v)
            || s.range.is_some_and(|(lo, hi)| (lo..=hi).contains(&v) && (v as i128 - lo as i128) % (s.step.unwrap_or(1).max(1) as i128) == 0);
        for sw in self.settings.iter().filter(|s| !s.keeps_apart.is_empty()) {
            for k in &sw.keeps_apart {
                let why = |w: String| Err(format!("{} keeps {} apart, but {w}", sw.name, k.setting));
                if k.apart.is_empty() || k.apart.iter().any(|v| !sw.values.iter().any(|(x, _)| x == v)) || sw.values.iter().all(|(x, _)| k.apart.contains(x)) {
                    return why(format!("the values it keeps it apart with are not some of {}'s own values", sw.name));
                }
                let Some(fam) = by_key.get(k.setting.as_str()) else { return why("the definition holds no such setting".into()) };
                let copies: Option<Vec<&&Setting>> = fam.copies.iter().map(|c| by_key.get(c.as_str())).collect();
                let Some(copies) = copies.filter(|c| !c.is_empty()) else { return why(format!("{} lists no copies the definition holds", fam.name)) };
                if let Some(code) = k.untick_sets {
                    if let Some(p) = std::iter::once(fam).chain(copies).find(|p| !holds(p, code)) {
                        return why(format!("the value it says the camera sets them to, {code}, is not one of {}'s values", p.name));
                    }
                }
            }
        }
        Ok(())
    }

    /// Two limits the camera keeps in order (`at_most`, `at_least`) as the kit writes them: each names another setting of
    /// the definition whose own field names it back, the two read as one number by the same named values in the same
    /// order (the order is their places) and kept in the same sets. A definition that says otherwise is refused, saying
    /// which, so the editor never moves a value by it.
    fn check_limits(&self) -> Result<(), String> {
        let by_key: std::collections::HashMap<&str, &Setting> = self.settings.iter().map(|s| (s.key.as_str(), s)).collect();
        for s in &self.settings {
            for (other, lower) in [(&s.at_most, true), (&s.at_least, false)] {
                let Some(l) = other else { continue };
                let why = |w: String| Err(format!("{} is kept {} {}, but {w}", s.name, if lower { "at or below" } else { "at or above" }, l.setting));
                let Some(o) = by_key.get(l.setting.as_str()) else { return why("the definition holds no such setting".into()) };
                if o.key == s.key {
                    return why("that is the setting itself".into());
                }
                let back = if lower { &o.at_least } else { &o.at_most };
                if back.as_ref().is_none_or(|b| b.setting != s.key) {
                    return why(format!("{} does not name it back", o.name));
                }
                if !s.scalar || !o.scalar || s.values.len() < 2 || s.values != o.values {
                    return why("the two do not list the same values".into());
                }
                if s.area != o.area || s.in_sets != o.in_sets {
                    return why("the two are not kept in the same sets".into());
                }
            }
        }
        Ok(())
    }

    /// The camera as the window names it: the model code with the name photographers know it by, when the definition
    /// gives one ("ILCE-1M2 · α1 II"), else the code.
    pub fn model_words(&self) -> String {
        match self.camera.display_name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            Some(n) => format!("{} · {n}", self.model),
            None => self.model.clone(),
        }
    }

    /// The firmware the definition was checked on ("4.00"); empty for no definition.
    pub fn firmware(&self) -> &str {
        self.layouts.first().map_or("", |l| l.firmware.as_str())
    }

    /// The file name the definition goes by: `<model>_fw<firmware>.json`.
    pub fn file_name(&self) -> String {
        format!("{}_fw{}.json", self.model, self.firmware())
    }

    /// Recompute cached `proved_count` and `unverified_count` after loading or mutating `settings`.
    pub fn refresh_counts(&mut self) {
        let mut proved = 0usize;
        let mut unverified = 0usize;
        for s in &self.settings {
            if let Some(p) = &s.proved {
                if p.is_unverified() {
                    unverified += 1;
                } else {
                    proved += 1;
                }
            }
        }
        self.proved_count = proved;
        self.unverified_count = unverified;
    }

    /// How many settings were proved on the camera (excluding unverified draft entries).
    pub fn proved(&self) -> usize {
        self.proved_count
    }

    /// How many settings have unverified draft entries (`evidence_tier: "unverified"`).
    pub fn unverified_count(&self) -> usize {
        self.unverified_count
    }

    /// Where help files are looked for, in order: $CAMSET_HELP_DIR; private/help in the working folder
    /// and in the folders above the program (a checkout with its private folder); help/ beside the
    /// program or in the app's Resources (an internal build, packaging/build_macos_app.sh); help/ in the
    /// editor's own folder.
    pub fn help_dirs() -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::env::var_os("CAMSET_HELP_DIR").map(PathBuf::from).into_iter().collect();
        v.push(PathBuf::from("private/help"));
        v.push(PathBuf::from("../private/help"));
        if let Ok(exe) = std::env::current_exe() {
            v.extend(exe.ancestors().skip(1).take(5).map(|a| a.join("private/help")));
            if let Some(dir) = exe.parent() {
                v.push(dir.join("help"));
                v.push(dir.join("../Resources/help"));
            }
        }
        v.push(config_dir().join("help"));
        v
    }

    /// The help file's name for this schema: help_<model>_fw<firmware>.json.
    pub fn help_file_name(&self) -> String {
        format!("help_{}_fw{}.json", self.model, self.firmware())
    }

    /// The first help file found in `dirs` that is for this definition's camera replaces the help of each setting it
    /// names, text by text: a setting's help, and each option's by its value. Where the file has none, the
    /// definition's own words stay, and `help_from_file` and `option_help_from_file` say whose each text is. A file
    /// of the help file's name that is another camera's (`help_refusal`) or not a help file is not used: it goes into
    /// `help_refused`, with why, and the next folder is looked in.
    pub fn apply_help(&mut self, dirs: &[PathBuf]) {
        self.help_refused.clear();
        if !safe_file_part(&self.model) || !safe_file_part(self.firmware()) {
            return;
        }
        for d in dirs {
            let p = d.join(self.help_file_name());
            let Ok(text) = read_string_bounded(&p, MAX_JSON_BYTES) else { continue };
            let h = match serde_json::from_str::<HelpFile>(&text) {
                Ok(h) => h,
                Err(_) => {
                    self.help_refused.push((p, "it does not read as a help file".into()));
                    continue;
                }
            };
            if let Some(why) = self.help_refusal(&h) {
                self.help_refused.push((p, why));
                continue;
            }
            for s in &mut self.settings {
                if let Some(t) = h.settings.get(&s.key) {
                    if !t.help.is_empty() {
                        if !s.help_from_file {
                            s.own_help = s.help.clone();
                        }
                        s.help = t.help.clone();
                        s.help_from_file = true;
                    }
                    for (v, text) in t.option_help.iter().filter(|(_, text)| !text.is_empty()) {
                        match s.option_help.iter_mut().find(|(x, _)| x == v) {
                            Some(own) => own.1 = text.clone(),
                            None => s.option_help.push((*v, text.clone())),
                        }
                        s.option_help_from_file.push(*v);
                    }
                }
            }
            self.help_src = format!("{} ({})", p.display(), h.source);
            return;
        }
    }

    /// Why a help file is not for this definition's camera, in plain words; None when the model and firmware it
    /// says it is for are the definition's. Only what the file says counts, never its name: a file copied or
    /// renamed for another camera, one of another firmware of the same model, or one that names neither, is not used.
    pub fn help_refusal(&self, h: &HelpFile) -> Option<String> {
        if h.model.is_empty() || h.firmware.is_empty() {
            return Some("it does not say which camera it is for (its model and firmware)".into());
        }
        (h.model != self.model || h.firmware != self.firmware())
            .then(|| format!("it is for the {} firmware {}, not the {} firmware {}", h.model, h.firmware, self.model, self.firmware()))
    }

    /// Each help file not used, in a sentence for Settings > Camera support & web page: its file name (never its
    /// folder), why, and whose help is shown instead.
    pub fn help_refusals(&self) -> Vec<String> {
        let instead = if self.help_src.is_empty() {
            "The help shown is Camset's own, from the definition, where it has some."
        } else {
            "A file of the same name in another folder, which is for this camera, is used instead."
        };
        self.help_refused.iter().map(|(p, why)| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            format!("Help file not used: {name}: {why}. {instead}")
        }).collect()
    }

    /// The firmware this definition was checked on, for messages ("unverified" with no definition).
    pub fn firmwares(&self) -> String {
        let v: Vec<&str> = self.layouts.iter().map(|l| l.firmware.as_str()).collect();
        if v.is_empty() { "unverified".into() } else { v.join(", ") }
    }

    /// Whether this definition is a pure unverified draft rather than having any empirical on-camera proofs.
    pub fn is_unverified_draft(&self) -> bool {
        if self.provenance.as_ref().is_some_and(|p| p.evidence_tier == "unverified") {
            return true;
        }
        self.proved() == 0 && self.unverified_count() > 0
    }

    /// Whether this definition is partly verified (either mixing camera proofs with unverified Draft settings,
    /// or a partial camera-only mapping whose remaining camera menus are not yet mapped).
    pub fn is_mixed_draft(&self) -> bool {
        self.provenance.as_ref().is_some_and(|p| p.evidence_tier == "mixed")
    }

    /// Whether this definition contains any unverified draft settings unlockable via `"Edit draft anyway…"`.
    pub fn has_unverified_draft(&self) -> bool {
        self.is_unverified_draft() || self.unverified_count() > 0
    }

    pub fn layout(&self, signature: &str) -> Option<&Layout> {
        self.layouts.iter().find(|l| l.signature == signature)
    }

    pub fn preset_layout(&self, signature: &str) -> Option<&Layout> {
        let mem_sig = self.camera.card_presets()?.memory_signature.as_deref()?;
        (mem_sig == signature).then(|| self.layouts.first()).flatten()
    }

    /// Match `c` and `signature` against either the full-file layout or the 1-section card-preset layout.
    pub fn checked_layout(&self, c: &CamSet, signature: &str) -> Option<&Layout> {
        if self.camera.knows(c) {
            if let Some(l) = self.layout(signature) {
                return Some(l);
            }
        }
        if self.camera.knows_preset(c) {
            return self.preset_layout(signature);
        }
        None
    }

    pub fn find(&self, area_is_set: bool, id: u16) -> Option<&Setting> {
        if area_is_set {
            self.settings
                .iter()
                .find(|s| s.area == "set" && s.id == id)
                .or_else(|| self.settings.iter().find(|s| s.in_sets && s.id == id))
        } else {
            self.settings.iter().find(|s| s.area == "global" && s.id == id)
        }
    }
}

/// True if the filename stem (before the first `.`, trimmed of trailing spaces/dots) is a Windows reserved DOS device name.
pub fn is_windows_reserved_stem(s: &str) -> bool {
    let trimmed = s.trim_end_matches(['.', ' ']);
    let stem = trimmed.split('.').next().unwrap_or("");
    let upper = stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    if let Some(rest) = upper.strip_prefix("COM").or_else(|| upper.strip_prefix("LPT")) {
        return matches!(rest, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "\u{00b9}" | "\u{00b2}" | "\u{00b3}");
    }
    false
}

/// Safe single path component for camera model / firmware definition, sample, and help filenames.
pub fn safe_file_part(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('.')
        && !s.ends_with(['.', ' '])
        && !s.contains("..")
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !is_windows_reserved_stem(s)
}

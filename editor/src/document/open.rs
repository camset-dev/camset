//! The open file (file A): opening it, from disk, the sample or the camera, the one question before unsaved edits
//! would be lost (`guard`), Save As, and closing it.

use crate::*;

/// Where the open file came from: disk, or a read from the camera at a given time.
#[derive(Clone, PartialEq)]
pub(crate) enum Source {
    Disk,
    Sample,
    Camera { link: String, read_at: String, camera_name: String, serial: String },
}

pub(crate) type ChangesCache = std::cell::RefCell<Option<(u64, std::rc::Rc<[(usize, u16)]>)>>;

/// Physical file metadata for an attached sibling memory-card preset (`M1`–`M4`) loaded alongside an open `CAMSET`.
#[derive(Clone, Debug)]
pub(crate) struct AttachedPreset {
    pub(crate) slot: u8,
    pub(crate) path: PathBuf,
    pub(crate) header: Vec<u8>,
    pub(crate) tail: Vec<u8>,
}

pub(crate) struct Doc {
    pub(crate) path: PathBuf,
    pub(crate) original: CamSet,
    pub(crate) edited: CamSet,
    /// The file as first opened, or as last read from the camera, in this session: what the camera wrote, which Save As
    /// does not move (it moves `original`). The write and save windows judge the edits against it (`acceptance_issues`),
    /// and a copy the camera keeps of a setting's value follows that setting when the two agreed in it (`apply`).
    pub(crate) baseline: CamSet,
    /// Layout fingerprint of the opened file (see CamSet::layout_signature).
    pub(crate) signature: String,
    /// Disk, or read from the camera (with the link and the time of the read).
    pub(crate) source: Source,
    /// Editing turned on for a file of this model from a firmware the schema was not checked on
    /// (only settings it holds in the mapped shape; see unchecked_window).
    pub(crate) unchecked_ok: bool,
    /// Editing turned on for settings covered by an unverified draft definition (see draft_unlock_window).
    pub(crate) draft_ok: bool,
    /// How the file found its definition: its own firmware's, the nearest of its model, or none.
    pub(crate) how: Match,
    /// Expert mode: the definition chosen by hand to read the file with (where it was found), in place of the one
    /// its header picks (`App::override_definition`).
    pub(crate) override_def: Option<Origin>,
    /// Which opening of a file this is (`next_open`): what a field typed into but not applied yet belongs to.
    pub(crate) opened: u64,
    /// Which state of the file this is: a new number (`next_open`) at each opening and each change of `edited` or
    /// `original` (an edit, Undo, Redo, a save), so what is worked out from them (the Expert pages' rows, the count of
    /// values the camera may refuse, the page's revision) is kept until it changes.
    pub(crate) rev: u64,
    /// `path` is a file this editor saved (Save As), not the file it opened: saving to it again is allowed.
    pub(crate) saved: bool,
    /// Edits recovered from a journal that kept no copy of the file as opened (`open_recovered`): how many it held.
    /// `original` is then the recovered file itself, so no record shows them as edits, yet they are saved nowhere: they
    /// count as unsaved (`unsaved`) until the file is saved or the camera's read-back takes its place. 0 otherwise.
    pub(crate) recovered: usize,
    /// Cached changed `(section, id)` pairs keyed by `self.rev` so per-frame UI bars never rescan ~10k records.
    pub(crate) changes_cache: ChangesCache,
    /// Attached sibling card-preset files (`M1`–`M4`) keyed by logical section index (`>= camera.body_section_count()`).
    pub(crate) presets: std::collections::BTreeMap<usize, AttachedPreset>,
}

/// A number for each file opened, never the same twice in a run.
pub(crate) fn next_open() -> u64 {
    static OPENS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    OPENS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Why a settings file could not be read: the disk, or its contents.
#[derive(Debug)]
pub(crate) enum LoadError {
    Io(std::io::Error),
    Parse(camset::CamSetError),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Io(e) => write!(f, "{e}"),
            LoadError::Parse(e) => write!(f, "{e}"),
        }
    }
}

/// What replaces file A, file B, or closes files/window, once unsaved edits are dealt with (`guard`).
pub(crate) enum Replace {
    /// Open a file as file A.
    Open(PathBuf),
    /// Open a file as file B in Compare.
    OpenB(PathBuf),
    /// Open the built-in sample as file A.
    Sample,
    /// Open a specific sample definition `(model, firmware)` as file A.
    SampleAt(String, String),
    /// Read the camera; the download then opens as file A.
    Read,
    /// Read the camera; the download then opens as file B in Compare.
    ReadB,
    /// A read is done: open its download as file A (edits were made while it ran).
    ReadDone { path: PathBuf, text: String, name: String, serial: String, at: String },
    /// A read is done: open its download as file B (edits were made in B while it ran).
    ReadDoneB { path: PathBuf, text: String, name: String, serial: String, at: String },
    /// Close all open files (File > Close file / Compare > Close all files).
    Close,
    /// Close file A alone.
    CloseA,
    /// Close file B alone.
    CloseB,
    /// Close encrypted FTP Settings (`ftp_doc`).
    CloseFtp,
    /// Open an encrypted `CASE` FTP settings file, replacing `ftp_doc` once unlocked.
    OpenFtp(PathBuf),
    /// Read encrypted FTP transfer settings from the connected camera, replacing `ftp_doc`.
    ReadFtp,
    /// Close the window.
    Quit,
    /// Open the edits an earlier session left unsaved (its journal, by name: `recovery`).
    Recover(String),
}

impl Replace {
    pub(crate) fn closes_all(&self) -> bool {
        matches!(self, Replace::Close | Replace::Quit)
    }
    pub(crate) fn affects_ftp(&self) -> bool {
        matches!(self, Replace::Close | Replace::Quit | Replace::CloseFtp | Replace::OpenFtp(_) | Replace::ReadFtp)
    }
    pub(crate) fn target_src(&self) -> Src {
        match self {
            Replace::OpenB(_) | Replace::ReadB | Replace::ReadDoneB { .. } | Replace::CloseB => Src::B,
            _ => Src::A,
        }
    }
}

impl Doc {
    /// Wrap a `CamSet` loaded for Compare (file B) into a full `Doc`.
    pub(crate) fn for_compare(path: PathBuf, c: CamSet) -> Self {
        let signature = c.layout_signature();
        Self {
            path,
            original: c.clone(),
            baseline: c.clone(),
            edited: c,
            signature,
            source: Source::Disk,
            unchecked_ok: false,
            draft_ok: false,
            how: Match::None,
            override_def: None,
            opened: next_open(),
            rev: next_open(),
            saved: false,
            recovered: 0,
            changes_cache: Default::default(),
            presets: Default::default(),
        }
    }

    pub(crate) fn is_standalone_preset(&self) -> bool {
        self.edited.is_standalone_preset()
    }

    pub(crate) fn body_section_limit(&self) -> usize {
        match self.edited.backing() {
            camset::CamSetBacking::WithAttachedPresets { body_sections } => *body_sections,
            camset::CamSetBacking::StandalonePreset { .. } => 0,
            camset::CamSetBacking::Raw => self.edited.sections.len(),
        }
    }

    pub(crate) fn has_body_changes(&self) -> bool {
        if self.is_standalone_preset() {
            return self.changes_len() > 0;
        }
        let lim = self.body_section_limit();
        self.changes_rc().iter().any(|&(si, _)| si < lim)
    }

    pub(crate) fn dirty_preset_sections(&self) -> Vec<usize> {
        self.presets
            .keys()
            .copied()
            .filter(|&si| {
                self.original
                    .sections
                    .get(si)
                    .zip(self.edited.sections.get(si))
                    .is_some_and(|(a, b)| a.records() != b.records())
            })
            .collect()
    }
    pub(crate) fn value(&self, section: usize, slot: Slot) -> Option<i64> {
        self.edited.sections.get(section)?.get(slot.0)?.get(slot.1)
    }
    pub(crate) fn original_value(&self, section: usize, slot: Slot) -> Option<i64> {
        self.original.sections.get(section)?.get(slot.0)?.get(slot.1)
    }
    /// The value in the file as first opened or read in this session (`baseline`): what the camera wrote.
    pub(crate) fn baseline_value(&self, section: usize, slot: Slot) -> Option<i64> {
        self.baseline.sections.get(section)?.get(slot.0)?.get(slot.1)
    }
    /// Shared slice of all `(section, id)` whose bytes differ from the opened file, cached per `self.rev`.
    pub(crate) fn changes_rc(&self) -> std::rc::Rc<[(usize, u16)]> {
        if let Some((rev, ref cached)) = *self.changes_cache.borrow() {
            if rev == self.rev {
                return std::rc::Rc::clone(cached);
            }
        }
        let mut out = Vec::new();
        for (si, (a, b)) in self.original.sections.iter().zip(&self.edited.sections).enumerate() {
            for (r, q) in a.records().iter().zip(b.records()) {
                if r.value != q.value {
                    out.push((si, r.id));
                }
            }
        }
        let rc: std::rc::Rc<[(usize, u16)]> = std::rc::Rc::from(out);
        *self.changes_cache.borrow_mut() = Some((self.rev, std::rc::Rc::clone(&rc)));
        rc
    }
    /// Count of changed records from `original`, cached per `self.rev`.
    pub(crate) fn changes_len(&self) -> usize {
        self.changes_rc().len()
    }
    /// All (section, id) whose bytes differ from the opened file.
    pub(crate) fn changes(&self) -> Vec<(usize, u16)> {
        self.changes_rc().to_vec()
    }
    /// Edits not saved: the records that differ from `original`, and the recovered edits no record shows (`recovered`).
    pub(crate) fn unsaved(&self) -> usize {
        self.changes_len() + self.recovered
    }
}

impl App {
    pub(crate) fn remember_session(&mut self) {
        self.session_reset_at = None;
        self.prefs.last_a = self.doc.as_ref().filter(|d| d.source != Source::Sample).map(|d| d.path.display().to_string());
        self.prefs.last_b = self.compare.as_ref().filter(|d| d.source != Source::Sample).map(|d| d.path.display().to_string());
        self.prefs.last_base = self.base.as_ref().map(|(p, _)| p.display().to_string());
        self.prefs.compare_mode = self.mode == Mode::Compare;
        self.prefs.target = self.target;
        self.prefs.view = Some(self.view.key().to_string());
        self.prefs.save();
    }

    /// A settings file read from disk; when it cannot be, why in plain words (the technical details in Expert mode).
    pub(crate) fn load(&self, path: &Path) -> Result<CamSet, String> {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string());
        self.read_file(path).map_err(|e| {
            let said = match &e { LoadError::Io(io) => read_problem(io), LoadError::Parse(p) => file_problem(p) };
            let none = if matches!(e, LoadError::Parse(camset::CamSetError::NotCamSet)) { self.no_definitions_note() } else { String::new() };
            let detail = details(self.expert_tech_details(), format_args!("{}: {e}", path.display()));
            format!("{name}: {said}{none}{detail}")
        })
    }

    /// A settings file read through the definitions' container blocks (`Definitions::open`), with what went wrong
    /// kept apart (`load_words` says it).
    pub(crate) fn read_file(&self, path: &Path) -> Result<CamSet, LoadError> {
        let bytes = camset_editor::schema::read_bytes_bounded(path, camset_editor::schema::MAX_DAT_BYTES).map_err(LoadError::Io)?;
        self.defs.open(&bytes, false).map(|o| o.set).map_err(LoadError::Parse)
    }

    /// When no definition is loaded at all, a sentence saying so and where they were looked for; else nothing.
    fn no_definitions_note(&self) -> String {
        if !self.defs.list.is_empty() {
            return String::new();
        }
        // the folders looked in are for Expert mode (Settings > Camera support lists them on hover too)
        let expert = self.expert_tech_details();
        let looked: Vec<String> = self.defs.looked_in.iter().chain(std::iter::once(&self.defs.user_dir)).map(|d| d.display().to_string()).collect();
        let details = if expert { format!(" (Looked in {}.)", looked.join(", ")) } else { String::new() };
        format!(" No camera definition was found to read it with: reinstall the editor, or add a definition in ⚙ Settings > Camera support & web page.{details}")
    }

    /// Why a file could not be read, in plain words; the technical details follow in Expert mode only.
    pub(crate) fn load_words(&self, path: &Path, e: &LoadError) -> String {
        let said = match e {
            LoadError::Io(io) => io_words(io, false).to_string(),
            LoadError::Parse(camset::CamSetError::NotCamSet) => format!("no camera definition describes this file.{}", self.no_definitions_note()),
            LoadError::Parse(camset::CamSetError::OlderFormat) => "this settings file uses Sony's older unnumbered format (SON?!), which Camset does not support.".to_string(),
            LoadError::Parse(_) => "the file is damaged, or it was not saved by a camera.".to_string(),
        };
        if self.expert_tech_details() { format!("{said} (Details: {}: {e})", path.display()) } else { said }
    }

    /// Open a file as file A, after asking when that would throw away unsaved edits (`guard`).
    pub(crate) fn open(&mut self, path: PathBuf) {
        self.guard(Replace::Open(path));
    }

    /// Open a file as file A now, whatever edits are open (the guard asked first). Err: why not, for Expert mode;
    /// the status says it in plain words.
    pub(crate) fn open_now(&mut self, path: PathBuf) -> Result<(), String> {
        let bytes = match camset_editor::schema::read_bytes_bounded(&path, camset_editor::schema::MAX_DAT_BYTES) {
            Ok(b) => b,
            Err(e) => {
                let load_err = LoadError::Io(e);
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let saved = self.schema.camera.text.save_load_path.as_deref().filter(|p| !p.is_empty()).map(|p| format!(" ({p})")).unwrap_or_default();
                self.status = format!("Could not open {name}: {} Choose a settings file the camera saved{saved}, or read it from the camera.", self.load_words(&path, &load_err));
                return Err(format!("{}: {load_err}", path.display()));
            }
        };
        if camset_editor::ftpset::is_case_file(&bytes) {
            if self.ftp_unsaved() > 0 {
                self.unsaved_ask = Some(Replace::OpenFtp(path));
                return Ok(());
            }
            self.open_ftp_bytes(path, bytes);
            return Ok(());
        }
        let read = self.defs.open(&bytes, false).map(|o| (bytes, o)).map_err(LoadError::Parse);
        match read {
            Ok((bytes, o)) => {
                Self::keep_original(&path, &bytes);
                self.adopt(o.def);
                let (c, presets) = self.prepare_opened_camset(&path, o.set, true);
                let signature = c.layout_signature();
                self.drop_history_for(Src::A);
                self.clear_doc_transients(Src::A);
                self.clear_nav_transients();
                self.prefs.remember(&path);
                self.status = self.opened_words(&path.display().to_string(), &c, &signature, &o.how);
                if !presets.is_empty() {
                    self.status += &format!(" ({} card preset{} attached)", presets.len(), if presets.len() == 1 { "" } else { "s" });
                }
                let note = self.mirror_note(&c);
                self.status += &note;
                self.target = c.clamp_target(self.target);
                let n_secs = c.sections.len();
                self.doc = Some(Doc { path, original: c.clone(), baseline: c.clone(), edited: c, signature, source: Source::Disk, unchecked_ok: false, draft_ok: false, how: o.how, override_def: None, opened: next_open(), rev: next_open(), saved: false, recovered: 0, changes_cache: Default::default(), presets });
                self.fit_cols(n_secs);
                self.apply_open_fold_policy();
                *self.caches.menus_cache.borrow_mut() = Default::default();
                self.close_unlike_compare();
                self.remember_session();
                self.prompt_unlock_if_needed(Src::A);
                Ok(())
            }
            Err(e) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let saved = self.schema.camera.text.save_load_path.as_deref().filter(|p| !p.is_empty()).map(|p| format!(" ({p})")).unwrap_or_default();
                self.status = format!("Could not open {name}: {} Choose a settings file the camera saved{saved}, or read it from the camera.", self.load_words(&path, &e));
                Err(format!("{}: {e}", path.display()))
            }
        }
    }

    /// Open the first sample a definition names, after asking when that would throw away unsaved edits.
    pub(crate) fn open_sample(&mut self) {
        self.guard(Replace::Sample);
    }

    /// Open a specific sample by model and firmware, after asking when that would throw away unsaved edits.
    pub(crate) fn open_sample_camera(&mut self, model: &str, fw: &str) {
        self.guard(Replace::SampleAt(model.to_string(), fw.to_string()));
    }

    /// Open the first sample a definition names (`camera.sample`, a file beside it; shipped Verified ones first).
    pub(crate) fn open_sample_now(&mut self) {
        let Some((i, path)) = self.defs.samples().into_iter().next() else {
            self.status = format!("There is no sample to explore: no camera definition found names one.{}", self.no_definitions_note());
            return;
        };
        self.open_sample_entry(i, path);
    }

    /// Open the sample matching `model` and `fw` immediately without an unsaved-edits prompt.
    pub(crate) fn open_sample_by_camera_now(&mut self, model: &str, fw: &str) {
        let Some((i, path)) = self.defs.samples().into_iter().find(|(idx, _)| {
            let s = &self.defs.list[*idx];
            s.model == model && s.firmware() == fw
        }) else {
            self.status = format!("There is no sample found for {model} firmware {fw}.{}", self.no_definitions_note());
            return;
        };
        self.open_sample_entry(i, path);
    }

    /// Load and adopt the sample file `path` owned by definition index `i`.
    fn open_sample_entry(&mut self, i: usize, path: PathBuf) {
        let shipped = self.defs.list[i].origin.is_shipped();
        let read = std::fs::read(&path).map_err(LoadError::Io).and_then(|b| self.defs.open(&b, shipped).map_err(LoadError::Parse));
        match read {
            Ok(o) => {
                let c = o.set;
                let signature = c.layout_signature();
                let label = format!("Sample: {} (fw {})", self.defs.list[i].model_words(), self.defs.list[i].firmware());
                self.adopt(o.def);
                self.drop_history_for(Src::A);
                self.clear_doc_transients(Src::A);
                self.clear_nav_transients();
                self.status = if self.schema.is_unverified_draft() {
                    "Draft sample opened (view-only by default): use \"Edit draft anyway…\" to try editing; it is not your camera, so it cannot be written to one.".into()
                } else if self.schema.is_mixed_draft() {
                    format!("Partly verified sample opened ({} of {} settings proved): unverified settings stay view-only until unlocked with \"Edit draft anyway…\"; it is not your camera, so it cannot be written to one.", self.schema.proved(), self.schema.settings.len())
                } else {
                    "Sample camera opened: explore and edit freely; it is not your camera, so it cannot be written to one.".into()
                };
                self.target = c.clamp_target(self.target);
                self.fit_cols(c.sections.len());
                self.doc = Some(Doc { path: PathBuf::from(label), original: c.clone(), baseline: c.clone(), edited: c, signature, unchecked_ok: false, draft_ok: false, how: o.how, override_def: None, source: Source::Sample, opened: next_open(), rev: next_open(), saved: false, recovered: 0, changes_cache: Default::default(), presets: Default::default() });
                self.apply_open_fold_policy();
                *self.caches.menus_cache.borrow_mut() = Default::default();
                self.close_unlike_compare();
                self.remember_session();
                self.prompt_unlock_if_needed(Src::A);
            }
            Err(e) => self.status = format!("The sample could not be read: {}", self.load_words(&path, &e)),
        }
    }

    /// Open the Near-firmware or unverified Draft confirmation dialog when loading a file that requires explicit
    /// user unlock before editing.
    pub(crate) fn prompt_unlock_if_needed(&mut self, src: Src) {
        if self.show_unchecked && self.unchecked_src == src {
            self.show_unchecked = false;
        }
        if self.show_draft_unlock && self.draft_unlock_src == src {
            self.show_draft_unlock = false;
        }
        let choice = self.with_active_src(src, |app| {
            let Some(d) = &app.doc else { return None };
            if app.offers_edit_anyway(d) {
                Some(false)
            } else if app.offers_edit_draft(d) && app.schema.is_unverified_draft() {
                Some(true)
            } else {
                None
            }
        });
        match choice {
            Some(false) => {
                self.unchecked_src = src;
                self.show_unchecked = true;
            }
            Some(true) => {
                self.draft_unlock_src = src;
                self.show_draft_unlock = true;
            }
            None => {}
        }
    }

    /// Edits not saved: the records of file A that differ from the file as opened (or as last saved), and recovered
    /// edits whose file as opened was not kept (`Doc::recovered`). What every question before they would be lost reads.
    pub(crate) fn unsaved(&self) -> usize {
        self.unsaved_for(Src::A)
    }

    /// The unsaved edits as they stand now (a hash of the edited file); None when there are none.
    pub(crate) fn edits_hash(&self) -> Option<u64> {
        self.edits_hash_for(Src::A)
    }

    pub(crate) fn edits_hash_for(&self, src: Src) -> Option<u64> {
        let d = self.doc_for(src)?;
        (d.unsaved() > 0).then(|| fnv1a(&d.edited.to_bytes()))
    }

    /// This file's edits are the ones the camera confirmed holding (`on_camera`): not saved to the file, but not lost
    /// from the camera either. A further edit, an undo, a save or another write ends it.
    pub(crate) fn edits_on_camera(&self) -> bool {
        self.edits_on_camera_for(Src::A)
    }

    pub(crate) fn edits_on_camera_for(&self, src: Src) -> bool {
        match (&self.link_ui.on_camera, self.doc_for(src), &self.link_ui.sent) {
            (Some((on_src, opened, rev, sent)), Some(d), Some((p, _))) if *on_src == src => d.opened == *opened && d.rev == *rev && p == sent && !d.changes().is_empty(),
            _ => false,
        }
    }

    /// The edit counter's words for `n` edits in file A.
    pub(crate) fn unsaved_words(&self, n: usize) -> String {
        self.unsaved_words_for(Src::A, n)
    }

    pub(crate) fn unsaved_words_for(&self, src: Src, n: usize) -> String {
        match self.doc_for(src).filter(|_| self.edits_on_camera_for(src)) {
            Some(d) => format!("{n} edit(s) on the camera, not saved to {}", d.path.file_name().unwrap_or_default().to_string_lossy()),
            None if src == Src::B => format!("B: {n} unsaved edit(s)"),
            None => format!("{n} unsaved edit(s)"),
        }
    }

    /// The question before edits on the camera would be lost (`edits_on_camera`) starts with this, in place of
    /// "You have N edits that are not saved."
    pub(crate) fn on_camera_words(n: usize) -> String {
        if n == 1 { "Your edit is written to the camera but not saved to a file.".into() } else { format!("Your {n} edits are written to the camera but not saved to a file.") }
    }

    /// Unsaved field edits in an open encrypted FTP settings file.
    pub(crate) fn ftp_unsaved(&self) -> usize {
        self.ftp.ftp_doc.as_ref().map_or(0, |f| f.changed_count())
    }

    /// A write to the camera, or the read-back check after it, is running.
    pub(crate) fn writing(&self) -> bool {
        self.link_ui.camera_job.as_ref().is_some_and(|j| matches!(j.kind, JobKind::Send | JobKind::Verify))
    }

    /// The one guard before file A or file B is replaced, closed, or the window closes: go ahead when nothing would
    /// be lost, else ask first (`unsaved_window`).
    pub(crate) fn guard(&mut self, then: Replace) {
        let ftp_only = matches!(then, Replace::CloseFtp | Replace::OpenFtp(_) | Replace::ReadFtp);
        let unsaved = if then.closes_all() {
            self.total_unsaved() + self.ftp_unsaved()
        } else if ftp_only {
            self.ftp_unsaved()
        } else {
            self.unsaved_for(then.target_src())
        };
        if unsaved == 0 && !(matches!(then, Replace::Quit) && self.writing()) {
            self.go(then);
        } else {
            self.unsaved_ask = Some(then);
        }
    }

    /// Do what the guard held back: the person agreed, or nothing would be lost.
    pub(crate) fn go(&mut self, then: Replace) {
        match then {
            Replace::Open(p) => { let _ = self.open_now(p); }
            Replace::OpenB(p) => { let _ = self.open_compare_now(p); }
            Replace::Sample => self.open_sample_now(),
            Replace::SampleAt(model, fw) => self.open_sample_by_camera_now(&model, &fw),
            Replace::Read => {
                // the edits stay until the read is done; it replaces them only if they are still these
                let agreed = self.edits_hash();
                self.link_ui.read_as_b = false;
                self.run_job(JobKind::Read, None, agreed, None);
            }
            Replace::ReadB => {
                let agreed = self.edits_hash_for(Src::B);
                self.link_ui.read_as_b = true;
                self.run_job(JobKind::Read, None, agreed, None);
            }
            Replace::ReadDone { path, text, name, serial, at } => self.finish_read(path, text, name, serial, at),
            Replace::ReadDoneB { path, text, name, serial, at } => self.finish_read_b(path, text, name, serial, at),
            Replace::Close => self.close_file_now(),
            Replace::CloseA => self.close_a_now(),
            Replace::CloseB => self.close_b_now(),
            Replace::CloseFtp => self.close_ftp(),
            Replace::OpenFtp(p) => self.open_ftp_file_now(&p),
            Replace::ReadFtp => self.run_job(JobKind::ReadFtp, None, None, None),
            Replace::Quit => self.close_ok = true,
            Replace::Recover(base) => { let _ = self.open_recovered(&base); }
        }
    }

    /// A camera read opened beside the edits: file A keeps them, the read is file B in Compare (and what the camera
    /// holds now, for the Write window).
    pub(crate) fn compare_with_read(&mut self, path: PathBuf, name: String, serial: String, at: String) {
        if let Ok(c) = self.read_file(&path) { self.link_ui.last_camera = Some((at.clone(), c)); }
        let link = self.prefs.link.clone();
        let src = Source::Camera { link, read_at: at, camera_name: name, serial };
        if self.unsaved_for(Src::B) == 0 {
            let _ = self.open_compare_with_source(path, src);
        } else {
            self.open_compare(path);
        }
        if self.compare.is_some() && self.unsaved_ask.is_none() {
            self.status = "Your edits stay open as file A; file B is what the camera holds.".into();
        }
    }

    /// The guard's question was answered with Cancel: nothing is replaced.
    pub(crate) fn keep(&mut self, then: Replace) {
        match then {
            Replace::ReadDone { path, at, .. } => {
                // the camera's settings were read all the same: kept under Backups, and what the Write window compares with
                if let Ok(c) = self.read_file(&path) { self.link_ui.last_camera = Some((at, c)); }
                self.status = "Your edits stay open. The camera's settings just read are kept under 📂 Backups.".into();
            }
            Replace::ReadDoneB { path, at, .. } => {
                if let Ok(c) = self.read_file(&path) { self.link_ui.last_camera = Some((at, c)); }
                self.status = "Your edits to file B stay open. The camera's settings just read are kept under 📂 Backups.".into();
            }
            Replace::Quit => self.status = "The editor stays open.".into(),
            Replace::Close => self.status = "The files stay open with your edits.".into(),
            Replace::CloseA | Replace::Open(_) | Replace::Sample | Replace::SampleAt(_, _) | Replace::Read | Replace::Recover(_) => self.status = "Nothing was opened: your edits to file A stay open.".into(),
            Replace::CloseB | Replace::OpenB(_) | Replace::ReadB => self.status = "File B stays open with your edits.".into(),
            Replace::CloseFtp | Replace::OpenFtp(_) | Replace::ReadFtp => self.status = "FTP Settings stays open with your edits.".into(),
        }
    }

    /// The guard's question: "You have N edits that are not saved." Save As… (then carry on), Discard edits, or
    /// Cancel. Before closing while the camera is being written, also that closing skips the check that it took
    /// the file.
    pub(crate) fn unsaved_window(&mut self, ctx: &egui::Context) {
        let Some(then) = &self.unsaved_ask else {
            clear_modal_open_marker(ctx, "unsaved");
            return;
        };
        let quit = matches!(then, Replace::Quit);
        let closes_all = then.closes_all();
        let ftp_only = then.affects_ftp() && !closes_all;
        let show_all_or_ftp = closes_all || ftp_only;
        let target = then.target_src();
        let (na, nb) = if ftp_only { (0, 0) } else { (self.unsaved_for(Src::A), self.unsaved_for(Src::B)) };
        let nf = if show_all_or_ftp { self.ftp_unsaved() } else { 0 };
        let n = (if closes_all { na + nb } else if ftp_only { 0 } else { self.unsaved_for(target) }) + nf;
        let writing = quit && self.writing();
        if n == 0 && !quit {
            // saved or undone meanwhile: nothing would be lost any more
            if let Some(then) = self.unsaved_ask.take() { self.go(then); }
            return;
        }
        let what = match then {
            Replace::Open(p) => format!("Opening {} as file A replaces them.", p.file_name().unwrap_or_default().to_string_lossy()),
            Replace::OpenB(p) => format!("Opening {} as file B replaces them.", p.file_name().unwrap_or_default().to_string_lossy()),
            Replace::Sample | Replace::SampleAt(_, _) => "Opening the sample replaces them.".into(),
            Replace::Read => "Reading the camera replaces them with the camera's settings.".into(),
            Replace::ReadB => "Reading the camera into file B replaces them with the camera's settings.".into(),
            Replace::ReadDone { .. } | Replace::ReadDoneB { .. } => "The camera's settings have been read: opening them replaces your edits.".into(),
            Replace::Close => "Closing the files throws them away.".into(),
            Replace::CloseA => "Closing file A throws them away.".into(),
            Replace::CloseB => "Closing file B throws them away.".into(),
            Replace::CloseFtp => "Closing FTP Settings throws them away.".into(),
            Replace::OpenFtp(p) => format!("Opening {} replaces your FTP edits.", p.file_name().unwrap_or_default().to_string_lossy()),
            Replace::ReadFtp => "Reading FTP settings from the camera replaces your FTP edits.".into(),
            Replace::Quit => "Closing the editor throws them away.".into(),
            Replace::Recover(_) => "Opening the recovered edits replaces them.".into(),
        };
        let have = if show_all_or_ftp {
            let ftp_note = if nf > 0 { format!(", and {nf} in FTP Settings") } else { String::new() };
            match (na, nb) {
                (0, 0) if nf > 0 => format!("You have {nf} unsaved {} in FTP Settings.", if nf == 1 { "edit" } else { "edits" }),
                (a, 0) if self.edits_on_camera_for(Src::A) && nf == 0 => Self::on_camera_words(a),
                (a, 0) if nf == 0 => format!("You have {a} {} not saved.", if a == 1 { "edit that is" } else { "edits that are" }),
                (a, 0) => format!("You have {a} unsaved edit(s) in file A{ftp_note}."),
                (0, b) if self.edits_on_camera_for(Src::B) && nf == 0 => Self::on_camera_words(b),
                (0, b) if nf == 0 => format!("You have {b} {} in file B that {} not saved.", if b == 1 { "edit" } else { "edits" }, if b == 1 { "is" } else { "are" }),
                (0, b) => format!("You have {b} unsaved edit(s) in file B{ftp_note}."),
                (a, b) => format!("You have {a} unsaved edit(s) in file A and {b} in file B{ftp_note}."),
            }
        } else if self.edits_on_camera_for(target) {
            Self::on_camera_words(n)
        } else if target == Src::B {
            format!("You have {n} {} in file B that {} not saved.", if n == 1 { "edit" } else { "edits" }, if n == 1 { "is" } else { "are" })
        } else {
            format!("You have {n} {} not saved.", if n == 1 { "edit that is" } else { "edits that are" })
        };
        // a camera read replacing A can sit beside the edits instead: as file B in Compare
        let read = matches!(then, Replace::Read | Replace::ReadDone { .. }) && na > 0;
        let (mut save_src, mut save_all, mut save_ftp, mut discard, mut cancel) = (None, false, false, false, ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)));
        let mut compare = false;
        let quick_a = self.can_quick_save_for(Src::A);
        let quick_b = self.can_quick_save_for(Src::B);
        egui::Window::new(if quit { "Close the editor?" } else { "Unsaved edits" })
            .collapsible(false).resizable(false).default_width(480.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                modal_window_scope(ui, "unsaved", None, |ui| {
                if writing {
                    ui.label(RichText::new("The camera is being written. Closing now skips the check that it took the file.").color(tone::caution(ui.visuals())));
                }
                if n > 0 {
                    ui.label(format!("{have} {what}"));
                } else if !writing {
                    ui.label("The camera write is done and nothing is left unsaved: see its report, or close the editor.");
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if show_all_or_ftp {
                        if na > 0 && nb > 0 && ui.button("Save All").on_hover_text("Save both file A and file B first (prompts Save As where a file has not been saved yet)").clicked() {
                            save_all = true;
                        }
                        if na > 0 {
                            let lbl = match (quick_a, nb > 0) {
                                (true, true) => "Save A",
                                (true, false) => "Save",
                                (false, true) => "Save A As…",
                                (false, false) => "Save As…",
                            };
                            let tip = if quick_a { "Save file A's edits first" } else { "Save file A's edits as a new file first" };
                            if ui.button(lbl).on_hover_text(tip).clicked() { save_src = Some(Src::A); }
                        }
                        if nb > 0 {
                            let lbl = if quick_b { "Save B" } else { "Save B As…" };
                            let tip = if quick_b { "Save file B's edits first" } else { "Save file B's edits as a new file first" };
                            if ui.button(lbl).on_hover_text(tip).clicked() { save_src = Some(Src::B); }
                        }
                        if nf > 0 && ui.button("Save FTP…").on_hover_text("Open FTP Settings to encrypt and save your FTP changes before closing").clicked() {
                            save_ftp = true;
                        }
                    } else if n > 0 {
                        let quick = self.can_quick_save_for(target);
                        let lbl = match (quick, target == Src::B) {
                            (true, true) => "Save B",
                            (true, false) => "Save",
                            (false, true) => "Save B As…",
                            (false, false) => "Save As…",
                        };
                        if ui.button(lbl).on_hover_text("Save the edits first, then carry on").clicked() { save_src = Some(target); }
                    }
                    if read && ui.button("Compare with what the camera holds").on_hover_text("Keep your edits open as file A and open the camera's settings as file B beside them, in Compare").clicked() { compare = true; }
                    let label = match (n > 0, quit, writing) { (true, true, _) => "Discard edits and close", (true, false, _) => "Discard edits", (false, _, true) => "Close anyway", _ => "Close" };
                    if ui.button(label).clicked() { discard = true; }
                    if ui.button("Cancel").clicked() { cancel = true; }
                });
                });
            });
        if compare {
            match self.unsaved_ask.take() {
                Some(Replace::ReadDone { path, name, serial, at, .. }) => self.compare_with_read(path, name, serial, at),
                Some(_) => {
                    self.link_ui.read_as_b = true;
                    self.run_job(JobKind::Read, None, None, None);
                    self.link_ui.read_as_b = false;
                }
                None => {}
            }
        } else if save_ftp {
            self.unsaved_ask = None;
            self.mode = Mode::Edit;
            self.view = View::Ftp;
            self.open_ftp_save_prompt();
        } else if save_all {
            if self.dialog_open || self.pending.is_some() {
                self.status = "A save or review window is already open".into();
            } else {
                self.after_save = self.unsaved_ask.take();
                self.save_all(ctx);
            }
        } else if let Some(src) = save_src {
            if self.dialog_open || self.pending.is_some() {
                self.status = "A save or review window is already open".into();
            } else {
                self.after_save = self.unsaved_ask.take();
                self.save_for(src, ctx);
            }
        } else if discard {
            if let Some(then) = self.unsaved_ask.take() { self.go(then); }
        } else if cancel {
            if let Some(then) = self.unsaved_ask.take() { self.keep(then); }
        }
    }

    /// Whether `src` can be quick-saved in place (`doc.saved == true`, standalone card preset, or attached card-preset-only
    /// edits, editable working copy with unsaved edits, not in the editor's private backups/camera folders).
    pub(crate) fn can_quick_save_for(&self, src: Src) -> bool {
        self.doc_for(src).is_some_and(|d| {
            let preset_in_place = matches!(d.source, Source::Disk)
                && (d.is_standalone_preset() || (!d.has_body_changes() && !d.dirty_preset_sections().is_empty()));
            (d.saved || preset_in_place)
                && self.doc_editable(d)
                && d.unsaved() > 0
                && !d.path.parent().is_some_and(Self::is_own_folder)
        })
    }

    /// Whether Save (in-place or first-save prompt) is offered for file A (`unsaved > 0`, or an unsaved camera read).
    pub(crate) fn can_save(&self) -> bool {
        self.can_save_for(Src::A)
    }

    pub(crate) fn can_save_for(&self, src: Src) -> bool {
        self.doc_for(src).is_some_and(|d| {
            (self.doc_editable(d) && d.unsaved() > 0)
                || (matches!(d.source, Source::Camera { .. }) && d.edited.checksums_ok())
        })
    }

    /// Whether Save As… is offered for file A (any editable open file, even with 0 edits, or a valid camera read).
    pub(crate) fn can_save_as(&self) -> bool {
        self.can_save_as_for(Src::A)
    }

    pub(crate) fn can_save_as_for(&self, src: Src) -> bool {
        self.doc_for(src).is_some_and(|d| {
            self.doc_editable(d)
                || (matches!(d.source, Source::Camera { .. }) && d.edited.checksums_ok())
        })
    }

    /// Quick Save for `src`: saves in place if `src` already targets a saved working file, otherwise opens Save As
    /// so the original opened/camera file is never silently overwritten.
    pub(crate) fn save_for(&mut self, src: Src, ctx: &egui::Context) {
        if src == Src::Base || !self.can_save_for(src) {
            return;
        }
        if !self.can_quick_save_for(src) {
            self.save_as_for(src, ctx);
            return;
        }
        self.review_src = src;
        let path_to_save = self.with_active_src(src, |app| {
            let Some(doc) = &app.doc else { return None };
            let issues = app.acceptance_issues();
            if !issues.is_empty() || app.override_line().is_some() || app.is_sample_doc() {
                app.review_in_place = true;
                app.pending = Some((Review::Save, issues));
                return None;
            }
            Some(doc.path.clone())
        });
        if let Some(p) = path_to_save {
            self.review_in_place = false;
            self.save_to_for(src, p);
        }
    }

    /// Queue Save across all open edited files (`A` then `B`) and execute sequentially.
    pub(crate) fn save_all(&mut self, ctx: &egui::Context) {
        self.save_queue.clear();
        let dirty: Vec<Src> = [Src::A, Src::B].into_iter()
            .filter(|&s| self.unsaved_for(s) > 0 && self.can_save_for(s))
            .collect();
        let targets = if dirty.is_empty() {
            [Src::A, Src::B].into_iter().filter(|&s| self.can_save_for(s)).collect()
        } else {
            dirty
        };
        for s in targets {
            self.save_queue.push_back(s);
        }
        self.continue_save_queue(ctx);
    }

    /// Process the next queued file save whenever no dialog or acceptance review window is blocking.
    pub(crate) fn continue_save_queue(&mut self, ctx: &egui::Context) {
        while !self.dialog_open && self.pending.is_none() {
            let Some(src) = self.save_queue.pop_front() else { break };
            if self.can_save_for(src) {
                self.save_for(src, ctx);
            }
        }
    }

    /// Save As for file A, after the acceptance check: issues go to a window first.
    pub(crate) fn save_as(&mut self, ctx: &egui::Context) {
        self.save_as_for(Src::A, ctx);
    }

    pub(crate) fn save_as_for(&mut self, src: Src, ctx: &egui::Context) {
        if src == Src::Base || !self.can_save_as_for(src) { return; }
        self.review_src = src;
        self.review_in_place = false;
        let show_review = self.with_active_src(src, |app| {
            let Some(doc) = &app.doc else { return false };
            if matches!(doc.source, Source::Camera { .. }) && doc.unsaved() == 0 && app.override_line().is_none() && !app.is_sample_doc() {
                app.save_file_dialog(ctx);
                return false;
            }
            let issues = app.acceptance_issues();
            if !issues.is_empty() || app.override_line().is_some() || app.is_sample_doc() {
                app.pending = Some((Review::Save, issues));
                return true;
            }
            app.save_file_dialog(ctx);
            false
        });
        let _ = show_review;
    }

    /// The name offered when saving the edited file.
    /// Standalone card presets keep their exact preset filename (`CAMPR01N.DAT` etc.), since the camera only recalls
    /// fixed card-preset filenames; full settings files use `save_name` when configured.
    pub(crate) fn suggested_name(&self, doc: &Doc) -> String {
        if doc.is_standalone_preset() {
            if let Some(cp) = self.schema.camera.card_presets() {
                if let Some(slot) = doc.edited.standalone_preset_slot() {
                    return cp.file_name(slot, doc.edited.video_system().map(|(b, _)| b));
                }
            }
            if let Some(f) = doc.path.file_name().map(|f| f.to_string_lossy().to_string()).filter(|f| f.to_ascii_uppercase().ends_with(".DAT")) {
                return f;
            }
        }
        let stem = doc.path.file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "SETTINGS".into());
        match self.schema.camera.save_name.as_ref().filter(|n| n.stem_chars > 0) {
            Some(n) => format!("{}{}", stem.chars().take(n.stem_chars).collect::<String>().to_uppercase(), n.suffix),
            None => doc.path.file_name().map(|f| f.to_string_lossy().to_string()).filter(|f| f.to_ascii_uppercase().ends_with(".DAT")).unwrap_or_else(|| format!("{stem}.DAT")),
        }
    }

    /// Ask where to save the active file (`self.undo_src`: A or B); `save_to_for` writes it.
    pub(crate) fn save_file_dialog(&mut self, ctx: &egui::Context) {
        let Some(doc) = &self.doc else { return };
        let is_preset = doc.is_standalone_preset();
        let from = doc.path.clone();
        let kind = DialogKind::SaveAs(self.undo_src, from);
        let dir = self.start_dir(&kind);
        let suggested = if is_preset {
            self.suggested_name(doc)
        } else {
            dir.as_deref().and_then(|d| self.free_card_name(d)).unwrap_or_else(|| self.suggested_name(doc))
        };
        let held = if is_preset { 0 } else { dir.as_deref().map_or(0, |d| settings_files_in(d, &self.defs)) };
        let folder = self.card_folder();
        let prefix = if self.undo_src == Src::B { "Save B As" } else { "Save As" };
        let limit_opt = if is_preset { None } else { self.schema.camera.text.max_settings_files_on_card };
        let (note, title) = match limit_opt {
            Some(limit) if held >= limit => (
                format!("⚠ The camera lists at most {limit} settings files in {folder}, and the folder offered holds {held} already: a new one there would not show in the camera's list. Remove one from the card first, or save it elsewhere."),
                format!("{prefix}: that folder holds {held} settings files; the camera lists {limit}"),
            ),
            Some(limit) => (
                format!("{prefix}: the camera lists up to {limit} settings files in {folder}; the folder offered holds {held}."),
                format!("{prefix} (the camera lists up to {limit} settings files; this folder holds {held})"),
            ),
            None => (format!("{prefix}: choose where to save the edited file."), prefix.to_string()),
        };
        self.status = note;
        self.ask_titled(ctx, kind, Some(suggested), Some(title));
    }

    /// The first name the camera gives its settings files (CAMSET01.DAT, CAMSET02.DAT…) that is free in `dir`.
    pub(crate) fn free_card_name(&self, dir: &Path) -> Option<String> {
        let taken: std::collections::HashSet<String> = std::fs::read_dir(dir).ok()?.flatten()
            .map(|e| e.file_name().to_string_lossy().to_uppercase()).collect();
        (1..=99).map(|n| self.card_file_name(n)).find(|name| !taken.contains(&name.to_uppercase()))
    }

    /// Save file A as `p`, the name the Save As dialog gave.
    #[cfg(test)]
    pub(crate) fn save_to(&mut self, p: PathBuf) {
        self.save_to_for(Src::A, p);
    }

    pub(crate) fn save_to_for(&mut self, src: Src, p: PathBuf) {
        let (saved_ok, then) = self.with_active_src(src, |app| app.save_to_inner(p));
        if !saved_ok {
            self.save_queue.clear();
            self.after_save = None;
            return;
        }
        self.remember_session();
        if let Some(then) = then {
            if !self.save_queue.is_empty() {
                self.after_save = Some(then);
            } else if then.closes_all() {
                self.guard(then);
            } else {
                self.go(then);
            }
        }
    }

    fn save_to_inner(&mut self, p: PathBuf) -> (bool, Option<Replace>) {
        // what was to follow a save (the guard's Save As…) follows only this one, and only if it succeeds
        let then = self.after_save.take();
        let Some(doc) = &self.doc else { return (false, None) };
        // the rules Save and Save As are offered by (`can_save` / `can_save_as`), checked here too
        let camera_copy = matches!(doc.source, Source::Camera { .. }) && doc.unsaved() == 0 && doc.edited.checksums_ok();
        if !self.editable() && !camera_copy {
            self.status = format!("Not saved: this file is view only, as {}", self.view_only_cause(false));
            return (false, None);
        }
        // When only attached sibling card presets changed (the main CAMSET file has 0 body changes and is saving to
        // its own path), write only the dirty attached preset files without overwriting the untouched CAMSET file.
        if same_file(&p, &doc.path) && !doc.is_standalone_preset() && !doc.has_body_changes() && !doc.dirty_preset_sections().is_empty() {
            match self.write_dirty_attached_presets(None) {
                Ok(count) => {
                    self.status = format!("Saved {count} card preset {}", if count == 1 { "file" } else { "files" });
                    return (true, then);
                }
                Err(err) => {
                    self.status = err;
                    return (false, None);
                }
            }
        }
        // the file the edits came from, however the dialog names it, is never written over (a file Save As made or a
        // standalone card preset whose original is already backed up in originals_dir is)
        if same_file(&p, &doc.path) && !doc.saved && !doc.is_standalone_preset() {
            self.status = "Refusing to overwrite the opened file; choose a new name".into();
            return (false, None);
        }
        if p.parent().is_some_and(Self::is_own_folder) {
            self.status = "Those folders hold the editor's backups; save to another folder".into();
            return (false, None);
        }
        // a file this save replaces is kept first, as every opened file is
        if self.prefs.backup_on_save && doc.path.is_file() {
            if let Ok(existing) = std::fs::read(&doc.path) {
                let _ = keep_copy(&Self::originals_dir(), &doc.path, &existing);
            }
        }
        if self.prefs.backup_on_save && p.is_file() {
            if let Ok(existing) = std::fs::read(&p) {
                let _ = keep_copy(&Self::originals_dir(), &p, &existing);
            }
        } else if let Ok(old) = std::fs::read(&p) {
            if self.defs.is_settings_file(&old) { Self::keep_original(&p, &old); }
        }
        let bytes = doc.edited.to_bytes();
        // Verify what we are about to write parses back cleanly.
        match CamSet::parse(&bytes, doc.edited.format()) {
            Ok(written) => match write_atomic(&p, &bytes) {
                Ok(_) => {
                    let is_preset = self.doc.as_ref().is_some_and(Doc::is_standalone_preset);
                    let preset_saved = if !is_preset && self.doc.as_ref().is_some_and(|d| !d.dirty_preset_sections().is_empty()) {
                        match self.write_dirty_attached_presets(Some(&p)) {
                            Ok(n) => Some(Ok(n)),
                            Err(e) => Some(Err(e)),
                        }
                    } else {
                        None
                    };
                    // the window works on the saved file now: its edits are saved, and Undo still steps back through them
                    if let Some(d) = &mut self.doc {
                        d.path = p.clone();
                        if is_preset {
                            let slot = d.edited.standalone_preset_slot();
                            let sec = d.edited.standalone_preset_section().unwrap_or(1);
                            d.original = written.into_standalone_preset(sec, slot);
                        } else {
                            let body_lim = d.body_section_limit();
                            for (si, sec) in written.sections.into_iter().enumerate() {
                                if si < body_lim && si < d.original.sections.len() {
                                    d.original.sections[si] = sec;
                                }
                            }
                            d.original.header = d.edited.header.clone();
                        }
                        d.rev = next_open();
                        d.saved = true;
                        d.recovered = 0;
                        if d.source != Source::Sample { d.source = Source::Disk; }   // the sample stays one: never written to a camera
                    }
                    self.prefs.remember(&p);
                    let folder = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
                    let label = if self.undo_src == Src::B { "Saved B as" } else { "Saved as" };
                    self.status = format!("{label} {} in {folder}", p.file_name().unwrap_or_default().to_string_lossy());
                    match preset_saved {
                        Some(Ok(n)) if n > 0 => {
                            self.status += &format!(" (plus {n} card preset {})", if n == 1 { "file" } else { "files" });
                        }
                        Some(Err(err)) => {
                            self.status += &format!(" (card preset save error: {err})");
                        }
                        _ => {}
                    }
                    if self.is_sample_doc() { self.status += &format!(". {SAMPLE_NOT_FOR_A_CAMERA}"); }
                    if !is_preset {
                        // The camera's Load list shows a limited number of settings files; extra ones are silently hidden.
                        let limit = self.schema.camera.text.max_settings_files_on_card;
                        let n = p.parent().map_or(0, |d| settings_files_in(d, &self.defs));
                        if let Some(limit) = limit.filter(|l| n > *l) {
                            self.status += &format!(" (warning: {n} settings files in that folder; the camera lists only {limit})");
                        }
                    }
                    (true, then)
                }
                Err(e) => {
                    let details = details(self.expert_tech_details(), format_args!("{}: {e}", p.display()));
                    self.status = format!("Not saved: {}{details}", io_words(&e, true));
                    (false, None)
                }
            },
            Err(e) => {
                let details = details(self.expert_tech_details(), &e);
                self.status = format!("Not saved: the edited file did not read back as a settings file. Undo the last edit, then save again.{details}");
                (false, None)
            }
        }
    }

    /// The folder on the card that holds the settings files ("CAMSET" unless the camera definition names another).
    pub(crate) fn card_folder(&self) -> String {
        self.schema
            .camera
            .text
            .card_folder
            .clone()
            .filter(|f| !f.is_empty())
            .or_else(|| self.schema.camera.ui.as_ref().and_then(|u| u.card_folders.first().cloned()))
            .unwrap_or_else(|| "CAMSET".into())
    }

    /// Ordered card folder search patterns (`*` wildcard segments supported), falling back across all loaded definitions
    /// when no file is open yet.
    pub(crate) fn card_folder_patterns(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(f) = self.schema.camera.text.card_folder.as_ref().filter(|f| !f.is_empty()) {
            out.push(f.clone());
        }
        if let Some(ui) = &self.schema.camera.ui {
            for f in &ui.card_folders {
                if !f.is_empty() && !out.contains(f) {
                    out.push(f.clone());
                }
            }
        }
        for f in self.defs.card_folders() {
            if !out.contains(&f) {
                out.push(f);
            }
        }
        if out.is_empty() {
            out.push("CAMSET".into());
        }
        out
    }

    /// Resolve the sibling card-preset folder (e.g. `../` from `.../CAMSET/CAMSET01.DAT`) for `doc_path`.
    pub(crate) fn preset_dir_for_doc_path(&self, doc_path: &Path) -> Option<PathBuf> {
        let dir = doc_path.parent()?;
        self.preset_dir_for_card_dir(dir)
    }

    pub(crate) fn preset_dir_for_card_dir(&self, dir: &Path) -> Option<PathBuf> {
        let rel = self.schema.camera.card_presets().map(|cp| cp.relative_dir.as_str()).unwrap_or("..");
        if rel == ".." {
            let leaf_name = self.card_folder().rsplit('/').next().unwrap_or("").to_ascii_uppercase();
            if !leaf_name.is_empty()
                && dir.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&leaf_name))
            {
                return dir.parent().map(Path::to_path_buf);
            }
            return Some(dir.to_path_buf());
        }
        Some(dir.join(rel))
    }

    /// Prepare an opened `CamSet` against `self.schema`: promote standalone 1-section preset files to their logical
    /// card-preset section, or auto-attach sibling `M1`–`M4` card presets alongside a full disk `CAMSET` file.
    pub(crate) fn prepare_opened_camset(
        &self,
        path: &Path,
        mut c: CamSet,
        attach_siblings: bool,
    ) -> (CamSet, std::collections::BTreeMap<usize, AttachedPreset>) {
        if self.schema.camera.knows_preset(&c) && c.sections.len() == 1 {
            let fname = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let parsed_slot = self.schema.camera.card_presets().and_then(|cp| cp.parse_file_name(&fname)).map(|(s, _)| s);
            let logical_si = parsed_slot
                .and_then(|s| self.schema.camera.card_preset_section(s))
                .unwrap_or_else(|| self.schema.camera.body_section_count().max(1));
            return (c.into_standalone_preset(logical_si, parsed_slot), Default::default());
        }
        let mut presets = std::collections::BTreeMap::new();
        if attach_siblings
            && self.schema.camera.knows(&c)
            && !path.parent().is_some_and(Self::is_own_folder)
        {
            if let Some(parent) = path.parent() {
                let mut candidate_dirs = Vec::new();
                if let Some(d) = self.preset_dir_for_card_dir(parent).filter(|d| d.is_dir() && !Self::is_own_folder(d)) {
                    candidate_dirs.push(d);
                }
                if parent.is_dir() && !candidate_dirs.iter().any(|d| d == parent) {
                    candidate_dirs.push(parent.to_path_buf());
                }
                for dir in candidate_dirs {
                    self.collect_card_presets_in_dir(&dir, &mut c, &mut presets);
                    if !presets.is_empty() {
                        break;
                    }
                }
            }
        }
        (c, presets)
    }

    fn collect_card_presets_in_dir(
        &self,
        dir: &Path,
        c: &mut CamSet,
        presets: &mut std::collections::BTreeMap<usize, AttachedPreset>,
    ) -> usize {
        collect_presets_with_schema(&self.schema, dir, c, presets)
    }

    /// Attach card-preset files from `dir` (searching `dir` directly, `dir/..`, and any card folder patterns under `dir`)
    /// into the open document on `src`.
    pub(crate) fn attach_card_presets_from_dir(&mut self, src: Src, dir: &Path) -> usize {
        let mut candidate_dirs = vec![dir.to_path_buf()];
        for pat in self.card_folder_patterns() {
            if let Some((parent_pat, _)) = pat.rsplit_once('/') {
                for v in [dir.to_path_buf()] {
                    let segs: Vec<&str> = parent_pat.split('/').filter(|s| !s.is_empty()).collect();
                    let mut cur = vec![v];
                    for seg in segs {
                        let mut next = Vec::new();
                        for d in cur {
                            if seg == "*" {
                                if let Ok(rd) = std::fs::read_dir(&d) {
                                    let mut ch: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
                                    ch.sort();
                                    next.extend(ch);
                                }
                            } else {
                                let cand = d.join(seg);
                                if cand.is_dir() {
                                    next.push(cand);
                                }
                            }
                        }
                        cur = next;
                    }
                    for hit in cur {
                        if !candidate_dirs.contains(&hit) {
                            candidate_dirs.push(hit);
                        }
                    }
                }
            }
        }
        if let Some(p) = dir.parent().filter(|p| p.is_dir() && !Self::is_own_folder(p)) {
            let pb = p.to_path_buf();
            if !candidate_dirs.contains(&pb) {
                candidate_dirs.push(pb);
            }
        }
        let schema = self.schema.clone();
        let Some(doc) = self.doc_for_mut(src) else { return 0 };
        if doc.is_standalone_preset() {
            return 0;
        }
        let mut tmp_c = doc.edited.clone();
        let mut new_map = std::collections::BTreeMap::new();
        let mut total_loaded = 0usize;
        for cand in candidate_dirs {
            let before = new_map.len();
            // Collect using temporary cloned CamSet, then apply to original/baseline/edited for newly attached slots
            let _ = (&schema, before);
            let added = {
                let mut helper_presets = new_map.clone();
                let count = collect_presets_with_schema(&schema, &cand, &mut tmp_c, &mut helper_presets);
                new_map = helper_presets;
                count
            };
            total_loaded += added;
            if total_loaded > 0 {
                break;
            }
        }
        if total_loaded > 0 {
            let body = schema.camera.body_section_count();
            let cap = body + schema.camera.total_card_preset_slots();
            if let Some(doc) = self.doc_for_mut(src) {
                doc.original.ensure_preset_capacity(body, cap);
                doc.baseline.ensure_preset_capacity(body, cap);
                doc.edited.ensure_preset_capacity(body, cap);
                for (si, ap) in new_map {
                    let sec = tmp_c.sections[si].clone();
                    doc.original.sections[si] = sec.clone();
                    doc.baseline.sections[si] = sec.clone();
                    doc.edited.sections[si] = sec;
                    doc.presets.insert(si, ap);
                }
                doc.rev = next_open();
            }
            *self.caches.menus_cache.borrow_mut() = Default::default();
        }
        total_loaded
    }

    fn write_dirty_attached_presets(&mut self, main_save_dest: Option<&Path>) -> Result<usize, String> {
        let Some(doc) = &self.doc else { return Ok(0) };
        let dirty = doc.dirty_preset_sections();
        if dirty.is_empty() {
            return Ok(0);
        }
        let override_dir = main_save_dest.and_then(|p| self.preset_dir_for_doc_path(p));
        let mut writes: Vec<(usize, PathBuf, Vec<u8>)> = Vec::new();
        for si in dirty {
            let Some(ap) = doc.presets.get(&si) else { continue };
            let dest = match &override_dir {
                Some(d) if d.is_dir() && !Self::is_own_folder(d) => {
                    let fname = ap.path.file_name().map(|n| n.to_os_string()).unwrap_or_else(|| "PRESET.DAT".into());
                    d.join(fname)
                }
                _ => ap.path.clone(),
            };
            if dest.parent().is_some_and(Self::is_own_folder) {
                return Err("Those folders hold the editor's backups; save card presets to another folder".into());
            }
            let bytes = doc
                .edited
                .single_section_bytes(&ap.header, si, &ap.tail)
                .ok_or_else(|| format!("Not saved: card preset slot {} has no records.", ap.slot))?;
            CamSet::parse(&bytes, doc.edited.format())
                .map_err(|e| format!("Not saved: edited card preset did not validate ({e})."))?;
            writes.push((si, dest, bytes));
        }
        let count = writes.len();
        for (si, dest, bytes) in writes {
            if self.prefs.backup_on_save && dest.is_file() {
                if let Ok(existing) = std::fs::read(&dest) {
                    let _ = keep_copy(&Self::originals_dir(), &dest, &existing);
                }
            }
            write_atomic(&dest, &bytes).map_err(|e| format!("Not saved ({}): {}", dest.display(), io_words(&e, true)))?;
            if let Some(d) = &mut self.doc {
                if let Some(sec) = d.edited.sections.get(si).cloned() {
                    if si < d.original.sections.len() {
                        d.original.sections[si] = sec;
                    }
                }
                if let Some(ap) = d.presets.get_mut(&si) {
                    ap.path = dest;
                }
                d.rev = next_open();
            }
        }
        Ok(count)
    }

    /// Build the 1-section standalone card-preset bytes, canonical filename, slot display label, and section/framing
    /// components from `from_section` (`0` = Live or `>= 1` = memory/card slot) of `src` for card preset `slot`.
    #[allow(clippy::type_complexity)]
    pub(crate) fn build_card_preset_bytes(
        &self,
        src: Src,
        from_section: usize,
        slot: u8,
    ) -> Result<(Vec<u8>, String, String, usize, camset::Section, Vec<u8>, Vec<u8>), String> {
        let cp = self
            .schema
            .camera
            .card_presets()
            .ok_or_else(|| "This camera definition does not configure memory-card presets.".to_string())?;
        let Some(target_si) = self.schema.camera.card_preset_section(slot) else {
            return Err("Invalid card preset slot for this camera.".into());
        };
        let rep_body_si = self.schema.camera.representative_body_section(target_si);
        let doc = self.doc_for(src).ok_or_else(|| "No file is open.".to_string())?;
        if !doc.edited.has_section(from_section) {
            return Err("The chosen source slot is not present in this file.".into());
        }
        let same_mode = from_section >= 1
            && doc.edited.has_section(from_section)
            && self.schema.camera.memory_mode(from_section) == self.schema.camera.memory_mode(target_si);
        let base_sec_idx = if same_mode {
            from_section
        } else if doc.edited.has_section(rep_body_si) {
            rep_body_si
        } else if from_section >= 1 && doc.edited.has_section(from_section) {
            from_section
        } else {
            doc.edited
                .sections
                .iter()
                .enumerate()
                .skip(1)
                .find(|(_, s)| !s.records().is_empty())
                .map(|(i, _)| i)
                .ok_or_else(|| "This file holds no memory section template to export.".to_string())?
        };
        let mut built_sec = doc.edited.sections[base_sec_idx].clone();
        if !same_mode && doc.edited.has_section(from_section) {
            let src_sec = &doc.edited.sections[from_section];
            for st in &self.schema.settings {
                if st.in_sets && st.area == "global" {
                    if let Some(v) = src_sec.get(st.id).and_then(|r| r.get(st.index)) {
                        if let Some(dst_r) = built_sec.get_mut(st.id) {
                            let _ = dst_r.put(st.index, v);
                        }
                    }
                }
            }
        }
        // Mark the exported card preset slot as Registered (`memory_filled.filled_values[0]`) so the camera recalls it.
        if let Some(mf) = self.schema.camera.ui.as_ref().and_then(|u| u.memory_filled.as_ref()) {
            if let (Some(mf_key), Some(&reg_val)) = (mf.key.as_deref(), mf.filled_values.first()) {
                if let Some(st) = self.index_of_key(mf_key).map(|i| &self.schema.settings[i]) {
                    if let Some(dst_r) = built_sec.get_mut(st.id) {
                        let _ = dst_r.put(st.index, reg_val);
                    }
                }
            }
        }
        let header = doc.edited.header.clone();
        let tail = doc.edited.tail_bytes().to_vec();
        let fmt = doc.edited.format().clone();
        let vsys = doc.edited.video_system().map(|(b, _)| b);
        let file_name = cp.file_name(slot, vsys);
        let slot_label = self.schema.camera.target_name(target_si);

        let mut tmp = doc.edited.clone();
        let body = self.schema.camera.body_section_count();
        let cap = body + self.schema.camera.total_card_preset_slots();
        tmp.ensure_preset_capacity(body, cap);
        tmp.sections[target_si] = built_sec.clone();
        let bytes = tmp
            .single_section_bytes(&header, target_si, &tail)
            .ok_or_else(|| "Could not build card preset bytes.".to_string())?;
        CamSet::parse(&bytes, &fmt).map_err(|e| format!("Exported card preset failed checksum validation: {e}"))?;
        Ok((bytes, file_name, slot_label, target_si, built_sec, header, tail))
    }

    /// Export `from_section` (`0` = Live or `>= 1` = memory/card slot) of `src` into a standalone 1-section card-preset
    /// file at `dest`, and attach it into `src` if `src` is a full `CAMSET` document.
    pub(crate) fn export_section_as_card_preset(
        &mut self,
        src: Src,
        from_section: usize,
        slot: u8,
        dest: &Path,
    ) -> Result<String, String> {
        if dest.parent().is_some_and(Self::is_own_folder) {
            return Err("Those folders hold the editor's backups; export to another folder.".into());
        }
        let (bytes, _file_name, slot_label, target_si, built_sec, header, tail) =
            self.build_card_preset_bytes(src, from_section, slot)?;
        if self.prefs.backup_on_save && dest.is_file() {
            if let Ok(existing) = std::fs::read(dest) {
                let _ = keep_copy(&Self::originals_dir(), dest, &existing);
            }
        }
        write_atomic(dest, &bytes).map_err(|e| format!("Could not write {}: {}", dest.display(), io_words(&e, true)))?;

        // Attach into the open full `CAMSET` document so Memories and Compare immediately show it!
        let body = self.schema.camera.body_section_count();
        let cap = body + self.schema.camera.total_card_preset_slots();
        if let Some(doc) = self.doc_for_mut(src) {
            if !doc.is_standalone_preset() {
                doc.original.ensure_preset_capacity(body, cap);
                doc.baseline.ensure_preset_capacity(body, cap);
                doc.edited.ensure_preset_capacity(body, cap);
                doc.original.sections[target_si] = built_sec.clone();
                doc.baseline.sections[target_si] = built_sec.clone();
                doc.edited.sections[target_si] = built_sec;
                doc.presets.insert(target_si, AttachedPreset {
                    slot,
                    path: dest.to_path_buf(),
                    header,
                    tail,
                });
                doc.rev = next_open();
            }
        }
        *self.caches.menus_cache.borrow_mut() = Default::default();
        Ok(format!("Exported {slot_label} to {}", dest.display()))
    }

    /// The camera's name for its settings file number `n` ("CAMSETnn.DAT" unless the camera definition names
    /// another pattern).
    fn card_file_name(&self, n: u32) -> String {
        let pattern = self.schema.camera.text.settings_file_name.clone().filter(|p| p.contains("nn")).unwrap_or_else(|| "CAMSETnn.DAT".into());
        pattern.replacen("nn", &format!("{n:02}"), 1)
    }

    /// Where a settings file is and how the camera saves one, for the welcome page's Open card.
    pub(crate) fn open_hint(&self) -> String {
        let save = self.schema.camera.text.save_load_path.as_deref().filter(|p| !p.is_empty()).map(|p| format!(" ({p})")).unwrap_or_default();
        format!("A settings file the camera saved: on the card it is {}/{}{save}.", self.card_folder(), self.card_file_name(1))
    }

    /// Whether `dir` is one of the editor's own folders of copies (the originals, the camera's files) or inside one,
    /// however the path reaches it (a link to the folder, say): they hold copies, never a file to save into or to
    /// keep a copy of again.
    pub(crate) fn is_own_folder(dir: &Path) -> bool {
        let real = |d: &Path| std::fs::canonicalize(d).unwrap_or_else(|_| d.to_path_buf());
        let here = real(dir);
        [Self::originals_dir(), Self::camera_dir()].iter().any(|own| dir.starts_with(own) || here.starts_with(real(own)))
    }

    /// Where every settings file opened is kept once, as it was, so an edit can always go back to it.
    pub(crate) fn originals_dir() -> PathBuf {
        Prefs::path().parent().map(|p| p.join("originals")).unwrap_or_else(|| PathBuf::from("originals"))
    }

    /// Keep a copy of a settings file as opened, once per content. Files in the editor's own
    /// folders are copies already.
    pub(crate) fn keep_original(path: &Path, bytes: &[u8]) {
        if path.parent().is_some_and(Self::is_own_folder) { return; }
        let _ = keep_copy(&Self::originals_dir(), path, bytes);
    }

    /// Close all open files (File > Close file / Compare > Close all files, Cmd/Ctrl+W). Never throws edits away.
    pub(crate) fn close_file(&mut self) {
        if self.doc.is_none() && self.compare.is_none() && self.base.is_none() && self.ftp.ftp_doc.is_none() { return; }
        if self.link_ui.camera_job.is_some() {
            self.status = "Not closed while the camera is being read or written.".into();
            return;
        }
        self.guard(Replace::Close);
    }

    pub(crate) fn close_a(&mut self) {
        if self.doc.is_none() { return; }
        if self.link_ui.camera_job.is_some() {
            self.status = "Not closed while the camera is being read or written.".into();
            return;
        }
        self.guard(Replace::CloseA);
    }

    pub(crate) fn close_b(&mut self) {
        if self.compare.is_none() { return; }
        if self.link_ui.camera_job.is_some() {
            self.status = "Not closed while the camera is being read or written.".into();
            return;
        }
        self.guard(Replace::CloseB);
    }

    /// Clear modal, write-guard, and cross-view transient hooks belonging to `src` when opening or closing a file.
    pub(crate) fn clear_doc_transients(&mut self, src: Src) {
        if self.link_ui.on_camera.as_ref().is_some_and(|(s, ..)| *s == src) {
            self.link_ui.on_camera = None;
        }
        self.copy_txn.untick_more.retain(|p| p.src != src);
        if self.copy_txn.untick_pending.as_ref().is_some_and(|p| p.src == src) {
            self.copy_txn.untick_pending = (!self.copy_txn.untick_more.is_empty()).then(|| self.copy_txn.untick_more.remove(0));
        }
        if self.review_src == src {
            self.pending = None;
        }
        if self.unchecked_src == src {
            self.show_unchecked = false;
        }
        if self.draft_unlock_src == src {
            self.show_draft_unlock = false;
        }
        self.save_queue.retain(|s| *s != src);
        if matches!(
            (src, self.after_save.as_ref()),
            (Src::A, Some(Replace::Open(_) | Replace::Read | Replace::ReadDone { .. } | Replace::CloseA))
                | (Src::B, Some(Replace::OpenB(_) | Replace::ReadB | Replace::ReadDoneB { .. } | Replace::CloseB))
        ) {
            self.after_save = None;
        }
        if src == Src::A {
            self.link_ui.before_write = None;
        }
        self.cmp_mem.from_compare = None;
    }

    /// Clear edit navigation history, drill-down sub-views, and stale row selections across file/model changes.
    pub(crate) fn clear_nav_transients(&mut self) {
        self.nav_back.clear();
        self.nav_forward.clear();
        self.sub_view = None;
        self.inspect_opt.borrow_mut().clear();
        *self.open_page.borrow_mut() = None;
        *self.open_drill.borrow_mut() = None;
        *self.open_table.borrow_mut() = None;
        self.item_line = None;
        self.item_head = None;
        self.item_no_record = None;
        self.sub_focus = None;
        self.item_strip = None;
        self.main_set = 0;
        self.cmp_mem.diff_cursor = None;
        self.cmp_mem.cmp_head = None;
        self.cmp_mem.cmp_kept = None;
    }

    /// Close all open files now (the guard asked first).
    pub(crate) fn close_file_now(&mut self) {
        let mut names: Vec<String> = [Src::A, Src::B].into_iter().filter(|s| self.doc_for(*s).is_some()).map(|s| self.file_name_of(s)).collect();
        if self.ftp.ftp_doc.is_some() {
            names.push("FTP Settings".into());
            self.close_ftp();
        }
        self.doc = None;
        self.compare = None;
        self.base = None;
        self.cmp_mem.three_filter = ThreeFilter::All;
        self.prune_cols();
        self.undo.clear();
        self.redo.clear();
        self.copy_txn.last_edit = None;
        self.pending = None;
        self.link_ui.on_camera = None;
        self.link_ui.before_write = None;
        self.save_queue.clear();
        self.after_save = None;
        self.copy_txn.untick_pending = None;
        self.copy_txn.untick_more.clear();
        self.show_history = false;
        self.show_unchecked = false;
        self.show_draft_unlock = false;
        self.clear_nav_transients();
        self.cmp_mem.from_compare = None;
        self.remember_session();
        self.status = if names.is_empty() { "Closed".into() } else { format!("Closed {}", names.join(" and ")) };
    }

    pub(crate) fn close_a_now(&mut self) {
        let Some(d) = &self.doc else { return };
        let name = d.path.file_name().unwrap_or_default().to_string_lossy().to_string();
        self.doc = None;
        self.drop_history_for(Src::A);
        self.clear_doc_transients(Src::A);
        self.clear_nav_transients();
        self.prune_cols();
        if self.compare.is_none() { self.show_history = false; }
        self.remember_session();
        self.status = format!("Closed file A ({name})");
    }

    pub(crate) fn close_b_now(&mut self) {
        let Some(d) = &self.compare else { return };
        let name = d.path.file_name().unwrap_or_default().to_string_lossy().to_string();
        self.compare = None;
        self.drop_history_for(Src::B);
        self.clear_doc_transients(Src::B);
        self.prune_cols();
        if self.doc.is_none() { self.show_history = false; }
        self.remember_session();
        self.status = format!("Closed file B ({name})");
    }
}

fn collect_presets_with_schema(
    schema: &Schema,
    dir: &Path,
    c: &mut CamSet,
    presets: &mut std::collections::BTreeMap<usize, AttachedPreset>,
) -> usize {
    let Some(cp) = schema.camera.card_presets() else { return 0 };
    let total = schema.camera.total_card_preset_slots();
    let body = schema.camera.body_section_count();
    if total == 0 || body == 0 {
        return 0;
    }
    let vsys = c.video_system().map(|(b, _)| b);
    let preferred_tag = cp.video_tag(vsys);
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    let mut entries: Vec<(u8, String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let name = p.file_name()?.to_string_lossy().to_string();
            let (slot, tag_opt) = cp.parse_file_name(&name)?;
            if (slot as usize) > total {
                return None;
            }
            Some((slot, tag_opt.unwrap_or_default(), p))
        })
        .collect();
    entries.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| (b.1 == preferred_tag).cmp(&(a.1 == preferred_tag)))
            .then_with(|| a.2.cmp(&b.2))
    });
    let mut added = 0usize;
    for (slot, _tag, p_path) in entries {
        let Some(si) = schema.camera.card_preset_section(slot) else { continue };
        if presets.contains_key(&si) {
            continue;
        }
        let Ok(p_bytes) = camset_editor::schema::read_bytes_bounded(&p_path, camset_editor::schema::MAX_DAT_BYTES) else {
            continue;
        };
        let Ok(mut p_cs) = CamSet::read(&p_bytes, c.format()) else { continue };
        if !p_cs.checksums_ok() || p_cs.sections.len() != 1 || p_cs.model() != c.model() {
            continue;
        }
        if schema.checked_layout(&p_cs, &p_cs.layout_signature()).is_none() {
            continue;
        }
        App::keep_original(&p_path, &p_bytes);
        c.ensure_preset_capacity(body, body + total);
        c.sections[si] = p_cs.sections.remove(0);
        let tail = p_cs.tail_bytes().to_vec();
        presets.insert(si, AttachedPreset {
            slot,
            path: p_path,
            header: p_cs.header,
            tail,
        });
        added += 1;
    }
    added
}

#[cfg(test)]
pub(crate) mod file_menu_tests {
    use super::*;

    fn sample_on_disk(app: &mut App, tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("file_menu_{tag}_{}.DAT", std::process::id()));
        std::fs::write(&p, include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
        app.open(p.clone());
        p
    }

    /// A file read directly from the camera can be saved as a .DAT file right away without editing anything first, and
    /// saving refuses to overwrite the kept camera file itself.
    #[test]
    fn save_as_after_camera_read() {
        let mut app = App::new(vec![], Prefs::default());
        let cam_copy = std::env::temp_dir().join(format!("cam_read_orig_{}.DAT", std::process::id()));
        std::fs::write(&cam_copy, include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();
        app.open(cam_copy.clone());
        let doc = app.doc.as_mut().unwrap();
        doc.source = Source::Camera { link: "USB".into(), read_at: "20260101_000000".into(), camera_name: String::new(), serial: String::new() };
        assert_eq!(app.unsaved(), 0);
        assert!(app.can_save() && app.can_save_as(), "camera read should be savable without edits");
        app.save_to(cam_copy.clone());
        assert!(app.status.starts_with("Refusing to overwrite the opened file"), "{}", app.status);
        let out = std::env::temp_dir().join(format!("cam_read_saved_{}.DAT", std::process::id()));
        let _ = std::fs::remove_file(&out);
        app.save_to(out.clone());
        assert!(out.is_file(), "saved new .DAT: {}", app.status);
        assert!(!app.can_save(), "once saved as a disk file with no edits, Save is off");
        assert!(app.can_save_as(), "Save As remains available to save another copy");
        let _ = std::fs::remove_file(&cam_copy);
        let _ = std::fs::remove_file(&out);
    }

    /// Save As never writes over the file the edits came from, also when the dialog names it another way: through a
    /// link to it, or (on a disk that does not tell case apart, as macOS's and Windows' do by default) in other case.
    #[test]
    fn save_as_never_writes_over_the_opened_file() {
        let mut app = App::new(vec![], Prefs::default());
        let p = sample_on_disk(&mut app, "overwrite");
        let before = std::fs::read(&p).unwrap();
        app.apply(app.demo_edits());
        assert!(app.unsaved() > 0);
        let refused = |app: &mut App, to: PathBuf| {
            app.save_to(to.clone());
            assert!(app.status.starts_with("Refusing to overwrite the opened file"), "{}: {}", to.display(), app.status);
            assert_eq!(std::fs::read(&p).unwrap(), before, "{} left as it was", to.display());
        };
        refused(&mut app, p.clone());
        #[cfg(unix)]
        {
            let link = p.with_file_name(format!("link_{}", p.file_name().unwrap().to_string_lossy()));
            let _ = std::fs::remove_file(&link);
            std::os::unix::fs::symlink(&p, &link).unwrap();
            refused(&mut app, link.clone());
            let _ = std::fs::remove_file(&link);
        }
        let lower = p.with_file_name(p.file_name().unwrap().to_string_lossy().to_lowercase());
        if lower != p && lower.exists() {
            refused(&mut app, lower);
        }
        let _ = std::fs::remove_file(&p);
    }

    /// The editor's own folders of copies are known however a path reaches them: Save As never saves into them, and
    /// a file opened from them is not kept again.
    #[test]
    fn the_editors_own_folders_through_a_link() {
        let own = App::originals_dir();
        std::fs::create_dir_all(&own).unwrap();
        assert!(App::is_own_folder(&own) && App::is_own_folder(&own.join("sub")) && App::is_own_folder(&App::camera_dir()));
        assert!(!App::is_own_folder(&std::env::temp_dir()));
        #[cfg(unix)]
        {
            let link = std::env::temp_dir().join(format!("camset_own_link_{}", std::process::id()));
            let _ = std::fs::remove_file(&link);
            std::os::unix::fs::symlink(&own, &link).unwrap();
            assert!(App::is_own_folder(&link), "a link to the folder");
            let mut app = App::new(vec![], Prefs::default());
            let p = sample_on_disk(&mut app, "own_link");
            app.apply(app.demo_edits());
            app.save_to(link.join("CAMSET01.DAT"));
            assert!(app.status.starts_with("Those folders hold the editor's backups"), "{}", app.status);
            let _ = std::fs::remove_file(&link);
            let _ = std::fs::remove_file(&p);
        }
    }

    /// Close never throws edits away: with an edit it stays open and says why; without, it closes.
    #[test]
    fn close_keeps_unsaved_edits() {
        let mut app = App::new(vec![], Prefs::default());
        let p = sample_on_disk(&mut app, "close");
        let edits = app.demo_edits();
        assert!(!edits.is_empty());
        app.apply(edits);
        app.close_file();
        assert!(app.doc.is_some() && matches!(app.unsaved_ask, Some(Replace::Close)), "it asks first, as opening does");
        let then = app.unsaved_ask.take().unwrap();
        app.keep(then);   // Cancel
        assert!(app.doc.is_some(), "{}", app.status);
        while !app.undo.is_empty() { app.undo(); }
        app.close_file();
        assert!(app.doc.is_none(), "{}", app.status);
        let _ = std::fs::remove_file(&p);
    }

    /// F3 in Edit mode goes to each edited setting of the set in turn, in menu order, and round again.
    #[test]
    fn next_edit_steps_through_the_edits() {
        let mut app = App::new(vec![], Prefs::default());
        let p = sample_on_disk(&mut app, "next");
        let edits = app.demo_edits();
        let live = edits.iter().filter(|a| matches!(a, Action::Set(0, _, _))).count();
        app.apply(edits);
        let mut seen = Vec::new();
        for _ in 0..live {
            app.step_edit(1);
            assert!(matches!(app.view, View::Tab(_)));
            seen.push(app.item.clone().unwrap());
        }
        app.step_edit(1);
        assert_eq!(app.item.as_ref(), seen.first(), "round again");
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), live, "each edit once");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn quick_save_protects_original_then_saves_in_place_and_close_guard_saves_all() {
        use egui::accesskit::{Action as Ak, ActionRequest, Role};

        let dir = std::env::temp_dir().join(format!("camset_quick_save_guard_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cam_bytes = crate::test_support::camera_file();
        let orig_a = dir.join("CAMSET01.DAT");
        let orig_b = dir.join("CAMSET02.DAT");
        std::fs::write(&orig_a, &cam_bytes).unwrap();
        std::fs::write(&orig_b, &cam_bytes).unwrap();

        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        app.open_now(orig_a.clone()).unwrap();

        let ctx = egui::Context::default();
        ctx.enable_accesskit();

        // First edit on an opened original disk file: quick save refuses silent overwrite and routes to Save As dialog.
        let edit_live_a = app.demo_edits();
        assert!(!edit_live_a.is_empty());
        assert!(app.apply(edit_live_a).is_none());
        assert!(!app.can_quick_save_for(Src::A));
        app.dialog_open = true;
        app.save_for(Src::A, &ctx);
        assert_eq!(app.status, "A file dialog is already open", "first save on opened original file must open Save As dialog");
        assert_eq!(std::fs::read(&orig_a).unwrap(), cam_bytes, "original file untouched");
        app.dialog_open = false;

        // After Save As to a working copy, subsequent edits quick-save in place with no dialog.
        let saved_a = dir.join("CAMSET11.DAT");
        app.save_to_for(Src::A, saved_a.clone());
        assert_eq!(app.unsaved_for(Src::A), 0);
        let s = app.schema.settings.iter()
            .find(|x| x.area == "global" && x.scalar && x.range.is_none() && x.text.is_none()
                && x.copies.is_empty() && x.copy_of.is_none() && x.proved.is_some()
                && x.offered(false).len() >= 2 && app.shape_ok_in(x, 0) && app.locked_why(x, 0).is_none())
            .cloned().unwrap();
        let v0 = app.col_value(Col::a(0), &s).unwrap();
        let v1 = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != v0).unwrap();
        app.copy_txn.last_edit = None;
        assert!(app.apply(vec![Action::Set(0, s.slot(), v1)]).is_none());
        assert!(app.can_quick_save_for(Src::A));
        app.save_for(Src::A, &ctx);
        assert!(!app.dialog_open, "already-saved working copy quick-saves in place without dialog");
        assert_eq!(app.unsaved_for(Src::A), 0);
        assert_eq!(std::fs::read(&orig_a).unwrap(), cam_bytes);

        // Open File B, edit & Save As to a working copy, then test pending_window Save in place for File B.
        app.open_compare_now(orig_b.clone()).unwrap();
        let vb0 = app.col_value(Col::b(0), &s).unwrap();
        let vb1 = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != vb0).unwrap();
        app.copy_txn.last_edit = None;
        assert!(app.apply(vec![Action::For(Src::B, Box::new(Action::Set(0, s.slot(), vb1)))]).is_none());
        let saved_b = dir.join("CAMSET12.DAT");
        app.save_to_for(Src::B, saved_b.clone());
        assert_eq!(app.unsaved_for(Src::B), 0);

        // Make A and B both dirty again; verify Review::Save in_place for Src::B writes B (not A!).
        app.copy_txn.last_edit = None;
        assert!(app.apply(vec![Action::Set(0, s.slot(), v0)]).is_none());
        app.copy_txn.last_edit = None;
        assert!(app.apply(vec![Action::For(Src::B, Box::new(Action::Set(0, s.slot(), vb0)))]).is_none());
        assert!(app.unsaved_for(Src::A) > 0 && app.unsaved_for(Src::B) > 0);
        app.review_src = Src::B;
        app.review_in_place = true;
        app.pending = Some((crate::write::Review::Save, Vec::new()));
        let _ = ctx.run_pass(egui::RawInput::default(), |ctx| app.pending_window(ctx));
        let out_rev = ctx.run_pass(egui::RawInput::default(), |ctx| app.pending_window(ctx));
        let save_id = out_rev.platform_output.accesskit_update.as_ref()
            .and_then(|u| u.nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label() == Some("Save")))
            .map(|(id, _)| *id)
            .expect("Save button in Before saving file B");
        let _ = ctx.run_pass(egui::RawInput {
            events: vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: save_id, data: None })],
            ..Default::default()
        }, |ctx| app.pending_window(ctx));
        assert_eq!(app.unsaved_for(Src::B), 0, "Review::Save for B must save File B");
        assert!(app.unsaved_for(Src::A) > 0, "File A must stay dirty");

        // Re-dirty File B, trigger close guard (Replace::Quit), and run Save All before closing.
        app.copy_txn.last_edit = None;
        assert!(app.apply(vec![Action::For(Src::B, Box::new(Action::Set(0, s.slot(), vb1)))]).is_none());
        app.close_ok = false;
        app.guard(Replace::Quit);
        assert!(!app.close_ok && matches!(app.unsaved_ask, Some(Replace::Quit)));
        app.after_save = app.unsaved_ask.take();
        app.save_all(&ctx);
        assert_eq!(app.unsaved_for(Src::A), 0);
        assert_eq!(app.unsaved_for(Src::B), 0);
        assert!(app.close_ok, "Save All on quit guard must finish saving both files and allow closing");

        // Unsaved encrypted FTP changes also block quitting without confirmation.
        app.close_ok = false;
        let mut ftp = camset_editor::ftpset::FtpDoc::from_camset(
            dir.join("FTPSET01.DAT"),
            camset_editor::ftpset::FtpSource::Disk,
            crate::test_parse(&cam_bytes).unwrap(),
        );
        let ftp_rid = ftp.records().iter().find(|r| r.elem_size == 1 && r.count >= 1).map(|r| (r.id, r.value[0])).unwrap();
        ftp.set_uint(ftp_rid.0, 0, u64::from(ftp_rid.1 ^ 1)).unwrap();
        app.ftp.ftp_doc = Some(ftp);
        assert!(app.ftp_unsaved() > 0);
        app.guard(Replace::Quit);
        assert!(!app.close_ok && matches!(app.unsaved_ask, Some(Replace::Quit)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lifecycle_resets_clear_stale_modals_nav_and_mode_pins() {
        let (mut app, dir, user) = crate::test_support::sample_app("wave1_lifecycle_resets", None);
        app.pending = Some((crate::Review::Save, vec![]));
        app.review_src = Src::A;
        app.cmp_mem.from_compare = Some(crate::FromCompare { view: View::All, group: Some("g".into()), item: Some("k".into()), target: 0, row: ("t".into(), "k".into()) });
        app.nav_back.push(crate::NavEntry { view: View::All, group: Some("g".into()), item_key: Some("k".into()), item: Some("n".into()), item_head: None, sub_view: None, menu: None });
        app.sub_view = Some(crate::GroupSubView::OptionPage { tab: "t".into(), group: "g".into(), owner_key: "k".into(), owner_name: "n".into(), option: "o".into() });
        app.cols = vec![Col::with_mode(Src::A, 0, Some(99)), Col::a(1)];
        app.fit_cols(app.n_sections());
        assert_eq!(app.cols, vec![Col::a(0), Col::a(1)], "out-of-range mode pin must be cleared and deduped");

        app.cmp_mem.compare_entry = BarKey::Tab("NonexistentTab".into());
        app.cmp_mem.mem_bank = crate::pages::memories::MemBank::Mode("NonexistentMode".into());
        app.cmp_mem.mem_tab_filters = Some(vec!["NonexistentTab".into()]);
        let same_schema = app.schema.clone();
        app.use_definition(same_schema);
        assert_eq!(app.cmp_mem.compare_entry, BarKey::All);
        assert!(matches!(app.cmp_mem.mem_bank, crate::pages::memories::MemBank::Dial));
        assert!(app.cmp_mem.mem_tab_filters.is_none());

        app.cmp_mem.three_filter = ThreeFilter::Conflicts;
        app.close_file_now();
        assert!(app.pending.is_none());
        assert!(app.cmp_mem.from_compare.is_none());
        assert!(app.nav_back.is_empty());
        assert!(app.sub_view.is_none());
        assert!(matches!(app.cmp_mem.three_filter, ThreeFilter::All));

        crate::test_support::done(&dir, &user);
    }

    #[test]
    fn fleet_17_definitions_support_standalone_and_attached_card_presets() {
        let dir = std::env::temp_dir().join(format!("camset_fleet_card_presets_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        let samples = app.defs.samples();
        assert!(samples.len() >= 17, "expected at least 17 shipped samples, found {}", samples.len());

        for (def_idx, sample_path) in samples {
            let schema = app.defs.list[def_idx].clone();
            let model_tag = format!("{}_fw{}", schema.model, schema.firmware());
            let cp = schema
                .camera
                .card_presets()
                .unwrap_or_else(|| panic!("{model_tag}: missing camera.ui.card_presets"))
                .clone();
            let mem_sig = cp
                .memory_signature
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| panic!("{model_tag}: missing card_presets.memory_signature"));

            let raw_bytes = std::fs::read(&sample_path).unwrap();
            let opened = app.defs.open(&raw_bytes, true).unwrap_or_else(|e| panic!("{model_tag}: {e}"));
            let cs = opened.set;
            assert!(cs.sections.len() >= 2, "{model_tag}: sample needs at least 1 memory section");
            assert_eq!(
                cs.section_layout_signature(1).as_deref(),
                Some(mem_sig),
                "{model_tag}: section_layout_signature(1) must match card_presets.memory_signature"
            );
            let expected_slots = schema.camera.memory_bank_count() * cp.slots_per_mode.max(1);
            assert_eq!(schema.camera.total_card_preset_slots(), expected_slots, "{model_tag}");
            assert!(expected_slots >= 4, "{model_tag}");

            // Build a standalone 1-section preset file (`CAMPR01N.DAT` or `CAMPR01P.DAT`) from section 1.
            let vsys = cs.video_system().map(|(b, _)| b);
            let fname = cp.file_name(1, vsys);
            let preset_bytes = cs
                .single_section_bytes(&cs.header, 1, cs.tail_bytes())
                .unwrap_or_else(|| panic!("{model_tag}: single_section_bytes(1)"));
            let model_dir = dir.join(&model_tag);
            std::fs::create_dir_all(&model_dir).unwrap();
            let preset_path = model_dir.join(&fname);
            std::fs::write(&preset_path, &preset_bytes).unwrap();

            app.open_now(preset_path.clone())
                .unwrap_or_else(|e| panic!("{model_tag} ({fname}): {e}"));
            let doc = app.doc.as_ref().unwrap();
            assert!(doc.is_standalone_preset(), "{model_tag}");
            assert!(!doc.edited.has_live(), "{model_tag}: standalone preset has no Live section 0");
            let expected_si = schema.camera.body_section_count();
            assert_eq!(app.target, expected_si, "{model_tag}: target should land on logical preset section");
            assert!(!app.has_memories(), "{model_tag}: standalone 1-slot preset hides Memories overview");
            assert!(app.send_blocked_for(Src::A).is_some(), "{model_tag}: direct camera upload must be blocked");
            assert_eq!(app.suggested_name(doc), fname, "{model_tag}: save name must preserve preset filename");
            let round_trip = doc.edited.to_bytes();
            assert_eq!(round_trip, preset_bytes, "{model_tag}: standalone preset to_bytes() must round-trip identically");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sdcard_hierarchy_auto_discovers_m1_to_m4_per_mode_saves_in_place_exports_and_compares() {
        use crate::web::tests::answer;
        use serde_json::{json, Value};

        let dir = std::env::temp_dir().join(format!("camset_sdcard_presets_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let setting_dir = dir.join("SONY").join("SETTING").join("1M2");
        let camset_dir = setting_dir.join("CAMSET");
        std::fs::create_dir_all(&camset_dir).unwrap();

        let sample_bytes = crate::test_support::camera_file();
        let camset01 = camset_dir.join("CAMSET01.DAT");
        std::fs::write(&camset01, &sample_bytes).unwrap();

        let mut app = App::new(vec![], Prefs::default());
        app.recovered.clear();
        let parsed = app.defs.open(&sample_bytes, false).unwrap().set;
        let vsys = parsed.video_system().map(|(b, _)| b);
        let campr01 = setting_dir.join(if vsys == Some(1) { "CAMPR01P.DAT" } else { "CAMPR01N.DAT" });
        let campr05 = setting_dir.join(if vsys == Some(1) { "CAMPR05P.DAT" } else { "CAMPR05N.DAT" });
        let bytes_stills_m1 = parsed.single_section_bytes(&parsed.header, 1, parsed.tail_bytes()).unwrap();
        let bytes_movie_m1 = parsed.single_section_bytes(&parsed.header, 4, parsed.tail_bytes()).unwrap();
        std::fs::write(&campr01, &bytes_stills_m1).unwrap();
        std::fs::write(&campr05, &bytes_movie_m1).unwrap();

        // Opening `SONY/SETTING/1M2/CAMSET/CAMSET01.DAT` auto-discovers `../CAMPR01N.DAT` (section 13, Stills M1)
        // and `../CAMPR05N.DAT` (section 17, Movie M1).
        app.open_now(camset01.clone()).unwrap();
        assert_eq!(app.doc.as_ref().unwrap().presets.len(), 2);
        assert!(app.doc_has_section(13) && !app.doc_has_section(14) && app.doc_has_section(17));
        assert_eq!(app.schema.camera.memory_mode(13), Some("Stills"));
        assert_eq!(app.schema.camera.memory_mode(17), Some("Movie"));

        let banks = app.memory_bank_list();
        let stills_bank = banks.iter().find(|b| b.0 == "Stills").expect("Stills bank");
        let movie_bank = banks.iter().find(|b| b.0 == "Movie").expect("Movie bank");
        assert_eq!(stills_bank.1, vec![1, 2, 3, 13], "Stills bank includes 1..3 + attached Stills M1 (13)");
        assert_eq!(movie_bank.1, vec![4, 5, 6, 17], "Movie bank includes 4..6 + attached Movie M1 (17)");

        // Web Memories API includes card preset slots per mode and 16 export targets.
        let mem_rep = answer(&mut app, "memories", json!({}));
        assert_eq!(mem_rep.status, 200);
        let mem_json: Value = serde_json::from_slice(&mem_rep.body).unwrap();
        assert_eq!(mem_json["card_preset_targets"].as_array().map(Vec::len), Some(16));

        // Edit a setting inside attached `Stills · Card M1` (section 13) ONLY; quick-save writes `CAMPR01N.DAT`
        // in place without touching `CAMSET01.DAT`!
        let s = app
            .schema
            .settings
            .iter()
            .find(|x| {
                x.in_sets
                    && x.area == "global"
                    && x.scalar
                    && x.range.is_none()
                    && x.text.is_none()
                    && x.copies.is_empty()
                    && x.copy_of.is_none()
                    && x.proved.is_some()
                    && x.offered(false).len() >= 2
                    && app.shape_ok_in(x, 13)
                    && app.locked_why(x, 13).is_none()
            })
            .cloned()
            .expect("editable memory setting");
        let v0 = app.col_value(Col::a(13), &s).unwrap();
        let v1 = s.offered(false).into_iter().map(|(v, _)| v).find(|v| *v != v0).unwrap();
        app.copy_txn.last_edit = None;
        assert!(app.apply(vec![Action::Set(13, s.slot(), v1)]).is_none());
        assert!(!app.doc.as_ref().unwrap().has_body_changes());
        assert_eq!(app.doc.as_ref().unwrap().dirty_preset_sections(), vec![13]);
        assert!(app.can_quick_save_for(Src::A), "attached preset-only edits allow direct quick-save");

        let ctx = egui::Context::default();
        app.save_for(Src::A, &ctx);
        assert_eq!(app.unsaved_for(Src::A), 0, "status: {}", app.status);
        assert_eq!(std::fs::read(&camset01).unwrap(), sample_bytes, "untouched CAMSET01.DAT must not be overwritten");
        let saved_campr01 = std::fs::read(&campr01).unwrap();
        assert_ne!(saved_campr01, bytes_stills_m1, "CAMPR01N.DAT updated on disk");
        let reparsed_p1 = app.defs.open(&saved_campr01, false).unwrap().set;
        assert!(reparsed_p1.checksums_ok() && reparsed_p1.sections.len() == 1);
        assert_eq!(reparsed_p1.sections[0].get(s.id).and_then(|r| r.get(s.index)), Some(v1));

        // Export Live (0) to `Stills · Card M2` (`slot = 2`, section 14 -> `CAMPR02N.DAT`) and verify immediate attach.
        let campr02 = setting_dir.join(if vsys == Some(1) { "CAMPR02P.DAT" } else { "CAMPR02N.DAT" });
        let msg = app.export_section_as_card_preset(Src::A, 0, 2, &campr02).unwrap();
        assert!(msg.contains("Card M2") && campr02.is_file(), "{msg}");
        assert_eq!(app.doc.as_ref().unwrap().presets.len(), 3);
        assert!(app.doc_has_section(14));
        assert!(!app.section_memory_empty(Src::A, 14), "exported card preset is marked registered");

        // Web `export_card_preset` downloads a valid 1-section Movie card preset (`slot = 6` -> `CAMPR06N.DAT`).
        let exp_rep = answer(&mut app, "export_card_preset", json!({ "from": 0, "slot": 6 }));
        assert_eq!(exp_rep.status, 200);
        let expected_dl = if vsys == Some(1) { "CAMPR06P.DAT" } else { "CAMPR06N.DAT" };
        assert_eq!(exp_rep.download.as_deref(), Some(expected_dl));
        let dl_cs = app.defs.open(&exp_rep.body, false).unwrap().set;
        assert!(dl_cs.checksums_ok() && dl_cs.sections.len() == 1);

        // Open standalone `CAMPR01N.DAT` as File B in Compare, compare against File A's Still Memory 1 (`Col::a(1)`),
        // copy a row from A into B (`Col::b(13)`), and quick-save File B in place!
        app.open_compare_now(campr01.clone()).unwrap();
        assert!(app.compare.as_ref().unwrap().is_standalone_preset());
        assert!(app.src_has_section(Src::B, 13) && !app.src_has_section(Src::B, 0));
        let cmp_rep = answer(
            &mut app,
            "compare",
            json!({
                "cols": [["a", 1], ["b", 13]],
                "diff_filter": "all"
            }),
        );
        assert_eq!(cmp_rep.status, 200);
        let va1 = app.col_value(Col::a(1), &s).unwrap();
        assert_ne!(va1, v1);
        app.copy_txn.last_edit = None;
        let copy_acts = app.copy_row(std::slice::from_ref(&s), Col::a(1), Col::b(13));
        assert!(!copy_acts.is_empty());
        assert!(app.apply(copy_acts).is_none());
        assert!(app.can_quick_save_for(Src::B));
        app.save_for(Src::B, &ctx);
        assert_eq!(app.unsaved_for(Src::B), 0);
        let reparsed_b = app.defs.open(&std::fs::read(&campr01).unwrap(), false).unwrap().set;
        assert_eq!(reparsed_b.sections[0].get(s.id).and_then(|r| r.get(s.index)), Some(va1));

        // Non-`CAMSET` subfolders must NOT pull unrelated `../CAMPR*.DAT` files from their parent folder,
        // while camera write verification on a document WITH attached presets compares only physical CAMSET sections.
        let plain_sub = setting_dir.join("arbitrary_folder");
        std::fs::create_dir_all(&plain_sub).unwrap();
        let plain_camset = plain_sub.join("CAMSET01.DAT");
        std::fs::write(&plain_camset, &sample_bytes).unwrap();
        let mut plain_app = App::new(vec![], Prefs::default());
        plain_app.recovered.clear();
        plain_app.open_now(plain_camset).unwrap();
        assert!(
            plain_app.doc.as_ref().unwrap().presets.is_empty(),
            "non-CAMSET subfolder must not auto-attach parent ../CAMPR*.DAT files"
        );

        let attached_cs = &app.doc.as_ref().unwrap().edited;
        assert!(attached_cs.sections.len() > 13, "attached presets extend logical sections past 13");
        let physical_back = app.defs.open(&attached_cs.to_bytes(), false).unwrap().set;
        assert_eq!(physical_back.sections.len(), 13);
        assert!(App::same_records(attached_cs, &physical_back));
        assert!(app.record_diff(attached_cs, &physical_back).is_empty());

        // Optional local verification on a temporary copy of git-ignored `private/camsets/camset_sdcard` if present.
        let priv_camset = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("private/camsets/camset_sdcard/SONY/SETTING/1M2/CAMSET/CAMSET01.DAT");
        if priv_camset.is_file() {
            let mut priv_app = App::new(vec![], Prefs::default());
            priv_app.recovered.clear();
            priv_app.open_now(priv_camset).unwrap();
            assert_eq!(priv_app.doc.as_ref().unwrap().presets.len(), 16);
            let pbanks = priv_app.memory_bank_list();
            assert_eq!(pbanks.len(), 4);
            for (_, secs, _) in &pbanks {
                assert_eq!(secs.len(), 7, "3 in-body + 4 card M1..M4 slots per shooting mode");
            }
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}

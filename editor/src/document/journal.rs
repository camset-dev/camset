//! The window's side of crash recovery (`recovery`): the journal of the open file's unsaved edits kept up to date,
//! and the edits an earlier session left offered at start.

use crate::*;

#[cfg(test)]
thread_local! {
    static TEST_RECOVERY_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
static NEXT_TEST_RECOVERY_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[cfg(test)]
static TEST_RECOVERY_ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

#[cfg(test)]
const STALE_TEST_RECOVERY_SECS: u64 = 2 * 60 * 60;

#[cfg(test)]
fn clean_stale_recovery_dirs(base: &Path, now: std::time::SystemTime) {
    for legacy in ["recovery_isolated", "recovery_scope"] {
        let _ = std::fs::remove_dir_all(base.join(legacy));
    }
    let test_root = base.join("recovery_test");
    if let Ok(entries) = std::fs::read_dir(&test_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|mtime| now.duration_since(mtime).ok())
                .is_some_and(|age| age.as_secs() > STALE_TEST_RECOVERY_SECS);
            if old {
                let _ = std::fs::remove_dir_all(&path);
            }
        }
    }
}

#[cfg(test)]
fn test_recovery_root() -> &'static Path {
    TEST_RECOVERY_ROOT.get_or_init(|| {
        let base = Prefs::path().parent().map_or_else(std::env::temp_dir, Path::to_path_buf);
        clean_stale_recovery_dirs(&base, std::time::SystemTime::now());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        base.join("recovery_test").join(format!("{}_{}", std::process::id(), nanos))
    })
}

#[cfg(test)]
pub(crate) struct TestRecoveryScope(PathBuf);

#[cfg(test)]
impl Drop for TestRecoveryScope {
    fn drop(&mut self) {
        TEST_RECOVERY_DIR.with(|slot| {
            *slot.borrow_mut() = None;
        });
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl App {
    /// Pin `App::recovery_dir()` on the current test thread so multi-session recovery tests share a private directory
    /// without leaking journals into unrelated parallel tests.
    #[cfg(test)]
    pub(crate) fn test_recovery_scope() -> TestRecoveryScope {
        let seq = NEXT_TEST_RECOVERY_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = test_recovery_root().join("scope").join(seq.to_string());
        let _ = std::fs::remove_dir_all(&dir);
        TEST_RECOVERY_DIR.with(|slot| {
            *slot.borrow_mut() = Some(dir.clone());
        });
        TestRecoveryScope(dir)
    }

    /// Where the journals of unsaved edits are kept (`recovery`): `recovery/` beside the preferences.
    /// Under test, unscoped apps get an isolated per-app folder under a process-unique root so parallel runs and
    /// persistent CI runners never see each other's journals.
    #[cfg(test)]
    pub(crate) fn recovery_dir() -> PathBuf {
        if let Some(dir) = TEST_RECOVERY_DIR.with(|slot| slot.borrow().clone()) {
            return dir;
        }
        let seq = NEXT_TEST_RECOVERY_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = test_recovery_root().join("isolated").join(seq.to_string());
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// Where the journals of unsaved edits are kept (`recovery`): `recovery/` beside the preferences.
    #[cfg(not(test))]
    pub(crate) fn recovery_dir() -> PathBuf {
        Prefs::path().parent().map_or_else(|| PathBuf::from("recovery"), |d| d.join("recovery"))
    }

    /// After each frame: the journal of the open file's unsaved edits kept up to date (`recovery`), a frame asked for
    /// when the next write is due.
    pub(crate) fn journal_tick(&mut self, ctx: &egui::Context) {
        if let Some(wait) = self.journal_at(std::time::Instant::now()) {
            ctx.request_repaint_after(wait);
        }
    }

    /// `journal_tick` at `now`: how long until the next write, while one waits (covers both File A and File B).
    pub(crate) fn journal_at(&mut self, now: std::time::Instant) -> Option<std::time::Duration> {
        let wait_a = Self::step_doc_journal(&mut self.journal, self.doc.as_ref(), &self.schema, "", now);
        let wait_b = Self::step_doc_journal(&mut self.journal_b, self.compare.as_ref(), &self.schema, "b", now);
        match (wait_a, wait_b) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    fn step_doc_journal(
        journal: &mut recovery::Journal,
        doc: Option<&Doc>,
        schema: &Schema,
        slot: &str,
        now: std::time::Instant,
    ) -> Option<std::time::Duration> {
        let key = doc.map(|d| (d.opened, d.rev));
        // whether the file has edits, worked out once per state of it
        let edits = match (key, journal.seen) {
            (None, _) => false,
            (Some(k), Some((seen, e))) if k == seen => e,
            (Some(k), _) => {
                let e = doc.is_some_and(|d| d.unsaved() > 0);
                journal.seen = Some((k, e));
                e
            }
        };
        match journal.step(now, key.filter(|_| edits)) {
            recovery::Step::Idle => None,
            recovery::Step::Wait(left) => Some(left),
            recovery::Step::Write => {
                let d = doc?;
                let (kind, link, read_at, camera_name, serial) = match &d.source {
                    Source::Disk => ("disk", "", "", "", ""),
                    Source::Sample => ("sample", "", "", "", ""),
                    Source::Camera { link, read_at, camera_name, serial } => ("camera", link.as_str(), read_at.as_str(), camera_name.as_str(), serial.as_str()),
                };
                let meta = recovery::Meta {
                    source: d.path.display().to_string(),
                    kind: kind.into(),
                    link: link.into(),
                    read_at: read_at.into(),
                    camera_name: camera_name.into(),
                    serial: serial.into(),
                    saved: d.saved,
                    edit_anyway: d.unchecked_ok,
                    edit_draft: d.draft_ok,
                    definition: if schema.model.is_empty() { String::new() } else { format!("{} firmware {}", schema.model, schema.firmware()) },
                    definition_file: schema.origin.path().map(|p| p.display().to_string()).unwrap_or_default(),
                    time: local_stamp(),
                    edits: d.unsaved(),
                    slot: slot.into(),
                    pid: std::process::id(),
                };
                // recovered edits whose file as opened was not kept: no copy of it either, so the next start knows that too;
                // the file as first opened or read beside it, when a Save As came between (what the edits are judged against)
                let original = (d.recovered == 0).then(|| d.original.to_bytes());
                let first = (d.recovered == 0 && !Self::same_records(&d.baseline, &d.original)).then(|| d.baseline.to_bytes());
                let (rev, path, edited) = (d.rev, d.path.clone(), d.edited.to_bytes());
                let stamp = if slot.is_empty() { file_stamp() } else { format!("{}_{}", file_stamp(), slot.to_ascii_uppercase()) };
                journal.write(rev, &path, &stamp, edited, original.as_deref().map(|o| (o, first.as_deref())), meta);
                None
            }
        }
    }

    /// The editor quits as it should: its journals go (they stay when the editor stopped on an error).
    pub(crate) fn end_session(&mut self) {
        if recovery::CRASHED.load(std::sync::atomic::Ordering::SeqCst) {
            self.journal.finish();
            self.journal_b.finish();
        } else {
            self.journal.close();
            self.journal_b.close();
        }
    }

    /// Open the edits an earlier session left unsaved (the journal `base`) as File A (or File B when `slot == "b"`
    /// and File A of that model is already open): the file as it was opened, with those edits on it, not saved yet,
    /// under the name it had. This session's journal takes them over. Err: why not, for Expert mode; the status says it in plain words.
    pub(crate) fn open_recovered(&mut self, base: &str) -> Result<(), String> {
        let [dat, orig, json] = recovery::paths(&self.journal.dir, base);
        let meta: recovery::Meta = std::fs::read_to_string(&json).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let shipped = meta.kind == "sample" && self.defs.samples().into_iter().any(|(i, _)| self.defs.list[i].origin.is_shipped());
        let read = std::fs::read(&dat).map_err(LoadError::Io).and_then(|b| self.defs.open(&b, shipped).map_err(LoadError::Parse));
        let o = match read {
            Ok(o) => o,
            Err(e) => {
                self.status = format!("The recovered edits could not be opened: {} They are kept; open them again from the next start, or discard them then.", self.load_words(&dat, &e));
                return Err(format!("{}: {e}", dat.display()));
            }
        };
        // the file as it was opened, so the edits show as edits; without it, the recovered file stands for both, and its
        // edits count as unsaved all the same (`Doc::recovered`), so nothing lets them go without a question
        let original = std::fs::read(&orig).ok().and_then(|b| self.defs.open(&b, shipped).ok()).map(|x| x.set)
            .filter(|c| c.sections.len() == o.set.sections.len() && c.model() == o.set.model());
        let kept_original = original.is_some();
        let original = original.unwrap_or_else(|| o.set.clone());
        // the file as first opened or read in that session, when a Save As came between: what its edits were judged against
        let baseline = std::fs::read(recovery::baseline_path(&self.journal.dir, base)).ok().and_then(|b| self.defs.open(&b, shipped).ok()).map(|x| x.set)
            .filter(|c| kept_original && c.sections.len() == o.set.sections.len() && c.model() == o.set.model())
            .unwrap_or_else(|| original.clone());
        let signature = original.layout_signature();
        let source = match meta.kind.as_str() {
            "sample" => Source::Sample,
            "camera" => Source::Camera {
                link: meta.link.clone(),
                read_at: meta.read_at.clone(),
                camera_name: meta.camera_name.clone(),
                serial: meta.serial.clone(),
            },
            _ => Source::Disk,
        };
        let path = if meta.source.is_empty() { dat.clone() } else { PathBuf::from(&meta.source) };
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string());
        let into_b = meta.slot == "b"
            && self.doc.as_ref().is_some_and(|a| a.edited.model() == o.set.model() && **a.edited.format() == **o.set.format());
        let opened = next_open();
        let recovered = if kept_original { 0 } else { meta.edits.max(1) };
        let new_doc = Doc { path, baseline, original, edited: o.set, signature, source, unchecked_ok: meta.edit_anyway, draft_ok: meta.edit_draft, how: o.how, override_def: None, opened, rev: next_open(), saved: meta.saved, recovered, changes_cache: Default::default(), presets: Default::default() };
        let n = new_doc.unsaved();
        let mut closed = String::new();
        if into_b {
            self.drop_history_for(Src::B);
            self.clear_doc_transients(Src::B);
            self.compare = Some(new_doc);
            if let Some(b) = &self.compare {
                let cols_n = b.edited.sections.len();
                self.fit_cols(cols_n);
            }
            self.remember_session();
            self.journal_b.adopt(base.to_string(), opened);
        } else {
            self.adopt(o.def);
            self.drop_history_for(Src::A);
            self.clear_doc_transients(Src::A);
            self.clear_nav_transients();
            self.target = new_doc.edited.clamp_target(self.target);
            self.fit_cols(new_doc.edited.sections.len());
            self.doc = Some(new_doc);
            // file B and the base, where they are not like this file (said by the status below only when one closes)
            let was = std::mem::take(&mut self.status);
            self.close_unlike_compare();
            closed = std::mem::replace(&mut self.status, was);
            self.remember_session();
            self.journal.adopt(base.to_string(), opened);
        }
        self.recovered.retain(|f| f.base != base);
        let side = if into_b { " to file B" } else { "" };
        self.status = if kept_original {
            format!("Recovered {n} unsaved {}{side} to {name}. Save them with Save As….", if n == 1 { "edit" } else { "edits" })
        } else {
            format!("Recovered the edits{side} to {name}. The file as it was opened was not kept with them, so they do not show as edits; save them with Save As….")
        };
        if !closed.is_empty() {
            self.status = format!("{} {closed}", self.status);
        }
        Ok(())
    }

    /// The answer to the offer of recovered edits (the first in `recovered`): open them (after asking when that
    /// replaces edits open now), or throw them away.
    fn answer_recovered(&mut self, open: bool) {
        if self.recovered.is_empty() { return; }
        if open {
            let base = self.recovered[0].base.clone();
            self.guard(Replace::Recover(base));
        } else {
            let f = self.recovered.remove(0);
            recovery::remove(&self.journal.dir, &f.base);
            self.status = format!("The recovered edits to {} were thrown away.", f.name());
        }
    }

    /// At start, edits an earlier session left unsaved (`recovered`, the newest first), one at a time: "The editor
    /// closed with N unsaved edits to CAMSET01.DAT." Open the recovered edits, or Discard.
    pub(crate) fn recovery_window(&mut self, ctx: &egui::Context) {
        if self.recovered.is_empty() {
            self.recovery_dismissed = false;
            return;
        }
        if self.unsaved_ask.is_some() || self.recovery_dismissed { return; }
        let Some(f) = self.recovered.first() else { return };
        let n = f.meta.edits;
        let when = when_words(&f.meta.time);
        let when = if when.contains(" at ") { format!("on {when}") } else { format!("at {when}") };
        let detail = self.expert_tech_details().then(|| {
            let def = if f.meta.definition.is_empty() { "no definition".to_string() } else { format!("the {} definition", f.meta.definition) };
            format!("Made to {}, read with {def}. Kept in {}.", f.meta.source, recovery::paths(&self.journal.dir, &f.base)[0].display())
        });
        let (mut open, mut discard) = (false, false);
        let dismiss = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        egui::Window::new("Recovered edits").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            modal_window_scope(ui, "recovered", None, |ui| {
            ui.label(format!("The editor closed with {n} unsaved {} to {}.", if n == 1 { "edit" } else { "edits" }, f.name()));
            ui.label(RichText::new(format!("They were kept {when}. Opening them shows the file with the edits, not saved yet.")).color(tone::weak(ui.visuals())));
            if let Some(d) = &detail {
                ui.label(RichText::new(d).color(tone::weak(ui.visuals())).small());
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Open the recovered edits").on_hover_text("Open the file with these edits on it, not saved yet: save them with Save As…").clicked() { open = true; }
                if ui.button("Discard").on_hover_text("Throw these edits away. The file they were made to is not changed.").clicked() { discard = true; }
            });
            });
        });
        if open || discard || dismiss {
            clear_modal_open_marker(ctx, "recovered");
        }
        if open || discard {
            self.answer_recovered(open);
        } else if dismiss {
            // Dismiss for this session without deleting the recovery files on disk.
            self.recovery_dismissed = true;
        }
    }
}

#[cfg(test)]
pub(crate) mod recovery_tests {
    use super::*;

    /// The journal as it stands once the wait after the last edit is over, the helper thread done.
    fn journal_written(app: &mut App) {
        let now = std::time::Instant::now();
        app.journal_at(now);
        app.journal_at(now + recovery::WAIT);
        app.journal.finish();
    }

    /// An edit is kept in a journal a moment after it is made; a start after a session that ended without saving it
    /// offers it; opening it brings back the file under the name it had, with the edit as an edit; Discard throws one
    /// away; saving, closing or a clean quit removes the journal.
    #[test]
    fn start_up_offers_the_recovered_edits() {
        let _rec = App::test_recovery_scope();
        let sample = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
        let dir = std::env::temp_dir().join(format!("camset_recovery_start_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("CAMSET07.DAT");
        std::fs::write(&src, sample).unwrap();
        // a session that edits the file and stops before saving it
        let mut first = App::new(vec![src.display().to_string()], Prefs::default());
        let (s, v) = crate::write::safety_tests::changeable(&first);
        first.apply(vec![Action::Set(0, s.slot(), v)]);
        let now = std::time::Instant::now();
        assert!(first.journal_at(now).is_some(), "written a moment later");
        assert!(first.journal_at(now + recovery::WAIT).is_none());
        first.journal.finish();
        let base = first.journal.base().expect("a journal").to_string();
        assert!(base.starts_with("CAMSET07_"));
        let files = recovery::paths(&App::recovery_dir(), &base);
        assert!(files.iter().all(|p| p.is_file()));
        drop(first);   // no clean quit: the journal stays

        // the next start offers it (the journal was this process's, which counts as not running)
        let mut next = App::new(vec![], Prefs::default());
        let at = next.recovered.iter().position(|f| f.base == base).expect("offered");
        assert_eq!((next.recovered[at].meta.edits, next.recovered[at].name().as_str()), (1, "CAMSET07.DAT"));
        next.recovered.swap(0, at);
        next.answer_recovered(true);
        let d = next.doc.as_ref().expect("opened");
        assert_eq!((d.path.as_path(), d.source == Source::Disk, d.saved), (src.as_path(), true, false));
        assert_eq!(next.unsaved(), 1, "the edit shows as an edit");
        assert_eq!(next.doc.as_ref().unwrap().value(0, s.slot()), Some(v));
        assert!(next.status.contains("Recovered 1 unsaved edit to CAMSET07.DAT"), "{}", next.status);
        // this session takes the journal over, under the same name; saving removes it
        assert_eq!(next.journal.base(), Some(base.as_str()));
        assert!(next.journal_at(std::time::Instant::now()).is_none(), "written again at once");
        next.journal.finish();
        let saved = dir.join("CAMSET08.DAT");
        next.save_to(saved.clone());
        assert!(saved.is_file() && next.unsaved() == 0);
        next.journal_at(std::time::Instant::now());
        next.journal.finish();
        assert!(files.iter().all(|p| !p.exists()), "removed once saved");

        // another session's edits: offered, then thrown away
        let u = crate::write::safety_tests::changeable(&next).1;
        next.apply(vec![Action::Set(0, s.slot(), u)]);
        journal_written(&mut next);
        let other = next.journal.base().expect("a journal").to_string();
        assert!(other.starts_with("CAMSET08_"));
        let mut third = App::new(vec![], Prefs::default());
        let at = third.recovered.iter().position(|f| f.base == other).expect("offered");
        third.recovered.swap(0, at);
        third.answer_recovered(false);
        assert!(third.doc.is_none() && recovery::paths(&App::recovery_dir(), &other).iter().all(|p| !p.exists()));
        assert!(third.status.contains("thrown away"));

        // closing the file removes its journal, and so does a clean quit
        // (undone and made again: a new state of the file, written again)
        next.apply(vec![Action::Revert(0, (s.slot().0, None))]);
        journal_written(&mut next);
        assert!(next.journal.base().is_none(), "no edits, no journal");
        next.apply(vec![Action::Set(0, s.slot(), u)]);
        journal_written(&mut next);
        let again = next.journal.base().expect("written again").to_string();
        assert!(recovery::paths(&App::recovery_dir(), &again)[0].is_file());
        next.close_file_now();
        next.journal_at(std::time::Instant::now());
        next.journal.finish();
        assert!(recovery::paths(&App::recovery_dir(), &again).iter().all(|p| !p.exists()), "removed on close");
        next.open(saved.clone());
        next.apply(vec![Action::Set(0, s.slot(), crate::write::safety_tests::changeable(&next).1)]);
        let now = std::time::Instant::now();
        next.journal_at(now);
        next.journal_at(now + recovery::WAIT);
        let last = next.journal.base().expect("a journal").to_string();
        next.end_session();
        assert!(recovery::paths(&App::recovery_dir(), &last).iter().all(|p| !p.exists()), "removed on a clean quit");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Recovered edits whose journal kept no copy of the file as opened (`Doc::recovered`): no record shows them as
    /// edits, yet they count as unsaved, as many as the journal held. Close asks first, as quitting does, and Save As is
    /// offered; the journal stays, still without a copy of the file as opened, so a start after
    /// another crash counts them again; a save ends it, and Close then closes without asking.
    #[test]
    fn recovered_edits_without_their_original_are_unsaved_work() {
        let _rec = App::test_recovery_scope();
        let sample = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
        let dir = std::env::temp_dir().join(format!("camset_recovery_no_original_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("CAMSET31.DAT");
        std::fs::write(&src, sample).unwrap();
        // a session that edits the file and stops before saving it; its copy of the file as opened is then lost
        let mut first = App::new(vec![src.display().to_string()], Prefs::default());
        first.apply(first.demo_edits());
        let n = first.unsaved();
        assert!(n > 1, "{n} edits");
        journal_written(&mut first);
        let base = first.journal.base().expect("a journal").to_string();
        let [_, orig, json] = recovery::paths(&App::recovery_dir(), &base);
        std::fs::remove_file(&orig).unwrap();
        drop(first);   // no clean quit: the journal stays
        let open = |base: &str| {
            let mut app = App::new(vec![], Prefs::default());
            let at = app.recovered.iter().position(|f| f.base == base).expect("offered");
            app.recovered.swap(0, at);
            app.answer_recovered(true);
            app
        };
        // the next start: no record shows an edit, but the edits the journal held count as unsaved
        let mut app = open(&base);
        let d = app.doc.as_ref().expect("opened");
        assert!(d.changes().is_empty() && d.recovered == n && d.unsaved() == n, "{} {}", d.changes().len(), d.recovered);
        assert_eq!(app.unsaved(), n);
        assert!(app.status.contains("was not kept with them"), "{}", app.status);
        assert!(app.edits_hash().is_some(), "a read agreed to replace them names them");
        assert!(app.can_save() && app.can_save_as(), "Save and Save As are offered");
        // Close asks first, and so does closing the editor
        app.close_file();
        assert!(app.doc.is_some() && matches!(app.unsaved_ask, Some(Replace::Close)), "Close asks");
        app.unsaved_ask = None;
        app.guard(Replace::Quit);
        assert!(!app.close_ok && matches!(app.unsaved_ask, Some(Replace::Quit)), "closing the editor asks");
        app.unsaved_ask = None;
        // the journal stays, the count in it, and still no copy of the file as opened
        journal_written(&mut app);
        assert_eq!(app.journal.base(), Some(base.as_str()), "kept");
        assert!(!orig.exists(), "no copy of the file as opened written from the recovered file");
        let meta: recovery::Meta = serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
        assert_eq!(meta.edits, n);
        drop(app);   // another crash
        let mut app = open(&base);
        assert_eq!((app.unsaved(), app.doc.as_ref().unwrap().recovered), (n, n), "counted again after another crash");
        // a save ends it: nothing is unsaved, Close closes without asking, and the journal goes
        let saved = dir.join("CAMSET32.DAT");
        app.save_to(saved.clone());
        assert!(saved.is_file() && app.unsaved() == 0 && app.doc.as_ref().unwrap().recovered == 0, "{}", app.status);
        assert!(!app.can_save(), "nothing left to save");
        assert!(app.can_save_as(), "Save As remains available to save another copy");
        app.close_file();
        assert!(app.doc.is_none() && app.unsaved_ask.is_none(), "closed without asking");
        app.journal_at(std::time::Instant::now());
        app.journal.finish();
        assert!(recovery::paths(&App::recovery_dir(), &base).iter().all(|p| !p.exists()), "the journal goes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The journal keeps the file as first opened beside the file as last saved, when a Save As came between: recovered,
    /// the edits are judged against the file first opened as before, so an edit saved before the crash is still listed,
    /// and the window offers to put it back to what the camera wrote. Without a Save As no such copy is kept.
    #[test]
    fn a_recovered_session_keeps_the_file_first_opened() {
        let _rec = App::test_recovery_scope();
        let dir = std::env::temp_dir().join(format!("camset_recovery_baseline_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("CAMSET41.DAT");
        std::fs::write(&src, crate::test_support::camera_file()).unwrap();
        let mut first = App::new(vec![src.display().to_string()], Prefs::default());
        first.prefs.expert = true;
        let (u, w) = first.schema.settings.iter().filter(|s| s.area == "global" && s.scalar && s.text.is_none() && s.copies.is_empty() && s.copy_of.is_none() && s.proved.is_none() && s.values.len() >= 2 && first.shape_ok_in(s, 0))
            .find_map(|s| { let cur = first.col_value(Col::a(0), s)?; s.values.iter().map(|(x, _)| *x).find(|x| *x != cur).map(|x| (s.clone(), x)) })
            .expect("a setting with no proof");
        first.apply(vec![Action::Set(0, u.slot(), w)]);
        journal_written(&mut first);
        let base = first.journal.base().expect("a journal").to_string();
        assert!(!recovery::baseline_path(&App::recovery_dir(), &base).exists(), "no Save As yet: the file as opened is the file first opened");
        first.save_to(dir.join("CAMSET42.DAT"));
        let (s, v) = crate::write::safety_tests::changeable(&first);
        first.copy_txn.last_edit = None;
        first.apply(vec![Action::Set(0, s.slot(), v)]);
        journal_written(&mut first);
        let base = first.journal.base().expect("a journal").to_string();
        assert!(recovery::baseline_path(&App::recovery_dir(), &base).is_file(), "the file first opened, kept beside the file as saved");
        drop(first);   // no clean quit: the journal stays
        let mut app = App::new(vec![], Prefs::default());
        let at = app.recovered.iter().position(|f| f.base == base).expect("offered");
        app.recovered.swap(0, at);
        app.answer_recovered(true);
        let issues = app.acceptance_issues();
        let one = issues.iter().find(|i| i.slot == u.slot()).expect("the edit saved before the crash is still judged");
        assert_eq!(app.issue_fix(one).map(|(w, _)| w).as_deref(), Some(crate::write::REVERT_TO_CAMERA));
        app.journal.close();
        assert!(!recovery::baseline_path(&App::recovery_dir(), &base).exists(), "removed with the journal");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Recovered edits to a file read from the camera, whose journal kept no copy of it as read: once the camera's
    /// read-back confirms a write of them, file A starts from what the camera holds, nothing is left unsaved, Close
    /// closes without asking, and the journal goes.
    #[test]
    fn a_confirmed_write_of_recovered_edits_leaves_none_unsaved() {
        let _rec = App::test_recovery_scope();
        let sample = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
        let dir = std::env::temp_dir().join(format!("camset_recovery_written_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("CAMSET33.DAT");
        std::fs::write(&src, sample).unwrap();
        let mut first = App::new(vec![src.display().to_string()], Prefs::default());
        first.apply(first.demo_edits());
        let n = first.unsaved();
        journal_written(&mut first);
        let base = first.journal.base().expect("a journal").to_string();
        std::fs::remove_file(&recovery::paths(&App::recovery_dir(), &base)[1]).unwrap();
        drop(first);   // no clean quit: the journal stays
        let mut app = App::new(vec![], Prefs::default());
        let at = app.recovered.iter().position(|f| f.base == base).expect("offered");
        app.recovered.swap(0, at);
        app.answer_recovered(true);
        assert_eq!((app.unsaved(), app.doc.as_ref().unwrap().recovered), (n, n));
        // as a file read from the camera, written to it, and read back holding exactly that
        let d = app.doc.as_mut().unwrap();
        d.source = Source::Camera { link: "USB".into(), read_at: "20260101_000000".into(), camera_name: String::new(), serial: String::new() };
        let edited = d.edited.clone();
        let sent = dir.join("SEND.DAT");
        std::fs::write(&sent, edited.to_bytes()).unwrap();
        app.link_ui.sent = Some((sent, edited.clone()));
        let back = dir.join("verify_recovered.DAT");
        std::fs::write(&back, edited.to_bytes()).unwrap();
        app.link_ui.camera_job = Some(CameraJob::finished(JobKind::Verify, Ok((back.clone(), String::new())), None));
        app.poll_camera_job();
        assert_eq!(app.link_ui.camera_report.as_ref().map(|r| r.title.as_str()), Some("✔ Camera confirmed"));
        let d = app.doc.as_ref().unwrap();
        assert_eq!((d.path.as_path(), d.recovered, app.unsaved()), (back.as_path(), 0, 0), "file A is what the camera holds");
        assert!(app.can_save_as(), "camera read can be saved to a .DAT file");
        app.close_file();
        assert!(app.doc.is_none() && app.unsaved_ask.is_none(), "closed without asking");
        app.journal_at(std::time::Instant::now());
        app.journal.finish();
        assert!(recovery::paths(&App::recovery_dir(), &base).iter().all(|p| !p.exists()), "the journal goes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Answering Open on a recovered journal when unsaved edits are already open does not drop the recovered offer if
    /// the unsaved-edits confirmation is cancelled, and recovering a user-definition sample loads user definitions.
    #[test]
    fn answer_recovered_keeps_entry_until_open_and_recovers_user_sample() {
        let _rec = App::test_recovery_scope();
        let dir = std::env::temp_dir().join(format!("camset_recovery_keep_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("CAMSET99.DAT");
        let sample = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
        std::fs::write(&src, sample).unwrap();
        let mut first = App::new(vec![src.display().to_string()], Prefs::default());
        first.apply(first.demo_edits());
        journal_written(&mut first);
        let base = first.journal.base().expect("a journal").to_string();
        drop(first);

        let mut app = App::new(vec![src.display().to_string()], Prefs::default());
        let at = app.recovered.iter().position(|f| f.base == base).expect("offered");
        app.recovered.swap(0, at);
        app.apply(app.demo_edits());
        app.answer_recovered(true);
        assert!(matches!(app.unsaved_ask, Some(Replace::Recover(_))));
        assert!(app.recovered.iter().any(|f| f.base == base), "kept while confirmation is pending");
        let pending = app.unsaved_ask.take().unwrap();
        app.keep(pending);
        assert!(app.recovered.iter().any(|f| f.base == base), "still offered after Cancel");
        // once opened, it is removed from recovered
        app.open_recovered(&base).unwrap();
        assert!(!app.recovered.iter().any(|f| f.base == base), "removed after opening");
        app.journal.close();

        // a recovered user-definition sample opens with user definitions when no shipped sample owns it
        let user = dir.join("user_defs");
        std::fs::create_dir_all(&user).unwrap();
        let custom_sample = user.join("MY_SAMPLE.DAT");
        let mut c = crate::test_parse(sample).unwrap();
        let name = b"MY-CAM";
        c.header[5..0x15].fill(0);
        c.header[5..5 + name.len()].copy_from_slice(name);
        std::fs::write(&custom_sample, c.to_bytes()).unwrap();
        let mut def: serde_json::Value = serde_json::from_str(include_str!("../../definitions/ILCE-1M2_fw4.00.json")).unwrap();
        def["model"] = "MY-CAM".into();
        def["camera"]["model"] = "MY-CAM".into();
        def["camera"]["sample"] = "MY_SAMPLE.DAT".into();
        def["layouts"][0]["model"] = "MY-CAM".into();
        def["layouts"][0]["signature"] = c.layout_signature().into();
        std::fs::write(user.join("MY-CAM_fw4.00.json"), def.to_string()).unwrap();

        let mut user_app = App::new(vec![], Prefs::default());
        user_app.defs = Definitions::load(None, vec![], user.clone(), &[]);
        user_app.open_sample_now();
        assert_eq!(user_app.schema.model, "MY-CAM");
        user_app.apply(user_app.demo_edits());
        journal_written(&mut user_app);
        let ubase = user_app.journal.base().expect("a user sample journal").to_string();
        drop(user_app);

        let mut reopen = App::new(vec![], Prefs::default());
        reopen.defs = Definitions::load(None, vec![], user.clone(), &[]);
        reopen.open_recovered(&ubase).unwrap();
        assert_eq!(reopen.schema.model, "MY-CAM");
        assert!(reopen.doc.as_ref().is_some_and(|d| d.source == Source::Sample));
        reopen.journal.close();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recovery_meta_handles_legacy_and_camera_identity_fields() {
        let legacy = r#"{"source":"/x/CAMSET01.DAT","kind":"camera","link":"USB","read_at":"20260101_000000","saved":false,"edit_anyway":false,"definition":"","definition_file":"","time":"20260101_000000","edits":1,"pid":1}"#;
        let m: recovery::Meta = serde_json::from_str(legacy).expect("legacy journal without camera_name/serial deserializes");
        assert!(m.camera_name.is_empty() && m.serial.is_empty());

        let with_id = recovery::Meta {
            source: "/x/CAMSET01.DAT".into(),
            kind: "camera".into(),
            link: "USB".into(),
            read_at: "20261203_100000".into(),
            camera_name: "Studio Body".into(),
            serial: "SN-999".into(),
            ..recovery::Meta::default()
        };
        let encoded = serde_json::to_string(&with_id).unwrap();
        let decoded: recovery::Meta = serde_json::from_str(&encoded).unwrap();
        assert_eq!((decoded.camera_name.as_str(), decoded.serial.as_str()), ("Studio Body", "SN-999"));
    }

    #[test]
    fn journal_b_recovers_file_b_and_swap_and_close_preserve_on_camera() {
        let _rec = App::test_recovery_scope();
        let dir = std::env::temp_dir().join(format!("camset_rec_b_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src_a = dir.join("CAMSET01.DAT");
        let src_b = dir.join("CAMSET02.DAT");
        let sample = include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT");
        std::fs::write(&src_a, sample).unwrap();
        std::fs::write(&src_b, sample).unwrap();

        let mut app = App::new(vec![src_a.display().to_string()], Prefs::default());
        app.open_compare(src_b.clone());
        let (s, v) = crate::write::safety_tests::changeable(&app);
        app.apply(vec![Action::For(Src::B, Box::new(Action::Set(0, s.slot(), v)))]);
        let b_opened = app.doc_for(Src::B).unwrap().opened;
        let b_rev = app.doc_for(Src::B).unwrap().rev;
        app.link_ui.on_camera = Some((Src::B, b_opened, b_rev, src_b.clone()));
        journal_written(&mut app);
        app.journal_b.finish();
        let base_b = app.journal_b.base().expect("file B journal written").to_string();

        // swap_a_b flips on_camera from B -> A and back; close_a_now keeps B's on_camera intact.
        assert!(app.swap_a_b());
        assert_eq!(app.link_ui.on_camera.as_ref().map(|x| x.0), Some(Src::A));
        assert!(app.swap_a_b());
        assert_eq!(app.link_ui.on_camera.as_ref().map(|x| x.0), Some(Src::B));

        // undo() pops File B behind a view-only File A on the undo stack.
        let (s2, v2) = crate::write::safety_tests::changeable(&app);
        app.copy_txn.last_edit = None;
        app.apply(vec![Action::Set(0, s2.slot(), v2)]);
        assert!(app.doc_for(Src::B).unwrap().value(0, s.slot()) == Some(v));
        app.doc.as_mut().unwrap().edited.sections.truncate(1); // breaks knows() so File A becomes view-only while File B remains editable
        app.undo();
        assert_eq!(app.doc_for(Src::B).unwrap().value(0, s.slot()), Some(app.doc_for(Src::B).unwrap().original_value(0, s.slot()).unwrap()));

        app.close_a_now();
        assert_eq!(app.link_ui.on_camera.as_ref().map(|x| x.0), Some(Src::B));
        drop(app);

        // Fresh session sees recovered Meta with slot == "b" and opens it directly into File B when File A is open.
        let mut app2 = App::new(vec![src_a.display().to_string()], Prefs::default());
        assert!(app2.recovered.iter().any(|f| f.base == base_b && f.meta.slot == "b"));
        app2.open_recovered(&base_b).unwrap();
        assert_eq!(app2.doc_for(Src::B).and_then(|d| d.value(0, s.slot())), Some(v));
        app2.journal_b.close();
        app2.journal.close();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unscoped_test_apps_do_not_leak_recovered_journals_across_tests() {
        let dir = std::env::temp_dir().join(format!("camset_rec_iso_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("CAMSET01.DAT");
        std::fs::write(&src, include_bytes!("../../definitions/ILCE-1M2_fw4.00.DAT")).unwrap();

        // An unscoped app writes a journal and drops without end_session().
        let mut first = App::new(vec![src.display().to_string()], Prefs::default());
        let first_dir = first.journal.dir.clone();
        assert_eq!(first.journal_b.dir, first_dir);
        let (s, v) = crate::write::safety_tests::changeable(&first);
        first.apply(vec![Action::Set(0, s.slot(), v)]);
        journal_written(&mut first);
        let base = first.journal.base().expect("unscoped journal written").to_string();
        assert!(recovery::paths(&first_dir, &base).iter().all(|p| p.is_file()));
        drop(first);

        // Concurrently, a scoped test on another thread writes its own journal without closing it.
        let src_t = src.clone();
        let scoped_dir = std::thread::spawn(move || {
            let _rec = App::test_recovery_scope();
            let mut scoped = App::new(vec![src_t.display().to_string()], Prefs::default());
            let (s, v) = crate::write::safety_tests::changeable(&scoped);
            scoped.apply(vec![Action::Set(0, s.slot(), v)]);
            journal_written(&mut scoped);
            let sbase = scoped.journal.base().expect("scoped journal written").to_string();
            assert!(recovery::paths(&scoped.journal.dir, &sbase).iter().all(|p| p.is_file()));
            // Another App on the same scoped thread sees the journal.
            let same_thread = App::new(vec![], Prefs::default());
            assert!(same_thread.recovered.iter().any(|f| f.base == sbase));
            scoped.journal.dir.clone()
        }).join().unwrap();
        assert!(!scoped_dir.exists(), "TestRecoveryScope drop removes scoped directory");

        // A freshly created unscoped App never sees either unclosed journal.
        let fresh = App::new(vec![], Prefs::default());
        assert_ne!(fresh.journal.dir, first_dir);
        assert!(fresh.recovered.is_empty(), "expected no leaked journals, got {:?}", fresh.recovered);
        let _ = std::fs::remove_dir_all(&first_dir);
        let _ = std::fs::remove_dir_all(&fresh.journal.dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_recovery_root_isolates_by_process_and_cleans_legacy_dirs() {
        let rec_dir = App::recovery_dir();
        let pid_prefix = format!("{}_", std::process::id());
        let proc_dir = rec_dir.parent().and_then(Path::parent).expect("recovery_test/<pid>_<nanos>");
        let root_name = proc_dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        assert!(root_name.starts_with(&pid_prefix), "expected process-unique root under recovery_test, got {rec_dir:?}");
        assert_eq!(proc_dir.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()), Some("recovery_test"));

        let tmp = std::env::temp_dir().join(format!("camset_rec_clean_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let legacy_iso = tmp.join("recovery_isolated").join("1");
        let legacy_scope = tmp.join("recovery_scope").join("2");
        let old_run = tmp.join("recovery_test").join("old_run");
        let fresh_run = tmp.join("recovery_test").join("fresh_run");
        for d in [&legacy_iso, &legacy_scope, &old_run, &fresh_run] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("stale.json"), "{}").unwrap();
        }
        let now = std::time::SystemTime::now();
        clean_stale_recovery_dirs(&tmp, now);
        assert!(!tmp.join("recovery_isolated").exists(), "legacy recovery_isolated removed");
        assert!(!tmp.join("recovery_scope").exists(), "legacy recovery_scope removed");
        assert!(fresh_run.exists(), "recent recovery_test directory kept");

        let future = now + std::time::Duration::from_secs(STALE_TEST_RECOVERY_SECS + 60);
        clean_stale_recovery_dirs(&tmp, future);
        assert!(!old_run.exists(), "stale recovery_test directory removed");
        assert!(!fresh_run.exists(), "expired recovery_test directory removed");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

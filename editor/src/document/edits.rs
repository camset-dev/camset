//! An edit of file A: what may be edited, the edit applied (with the copies the definition's mirrors keep in step),
//! and Undo and Redo.

use crate::*;

/// The record of setting `s` in set `section` of file `c` has the shape the setting was mapped in (a setting of
/// unknown size is taken as it is).
pub(crate) fn shape_ok_for(c: &CamSet, section: usize, s: &Setting) -> bool {
    s.size == 0 || c.sections.get(section).and_then(|sec| sec.get(s.id)).is_some_and(|r| r.elem_size == s.size && r.count == s.count)
}

/// Whether setting `s` lives in set `section` of a file: the live settings hold the global ones, a memory set the ones
/// the memories keep.
pub(crate) fn kept_in(s: &Setting, section: usize) -> bool {
    if section == 0 { s.area == "global" } else { s.in_sets }
}

/// Category of a compact copy/share status badge shown in the UI (`copy_badge`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CopyBadgeKind {
    Shared,
    Separate,
    SplitOnCamera,
    OutOfStep,
    Limit,
}

impl CopyBadgeKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::Separate => "separate",
            Self::SplitOnCamera => "split_on_camera",
            Self::OutOfStep => "out_of_step",
            Self::Limit => "limit",
        }
    }
}

/// Compact pill summary + full expandable/hover explanation for `copy_note`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CopyBadge {
    pub(crate) kind: CopyBadgeKind,
    pub(crate) short: String,
    pub(crate) full: String,
    pub(crate) hover: String,
}

/// A setting the camera keeps in other records too (`Setting::copies`), as `apply` keeps them in step: the setting (its
/// index among the definition's settings) and its place, the sets it lives in (global, kept in the memories) and its
/// record's shape, and each copy's.
struct CopyRule {
    setting: usize,
    main: CopyPlace,
    copies: Vec<CopyPlace>,
}

/// Where one setting of a `CopyRule` lives: its index among the definition's settings, its place, its sets, the
/// record shape it was mapped in (element size, element count; 0 = unknown), and for a copy the shooting modes whose
/// value it is (`Setting::copy_for`).
struct CopyPlace {
    setting: usize,
    slot: Slot,
    kept: (bool, bool),
    shape: (u16, u16),
    copy_for: Vec<String>,
}

impl CopyPlace {
    /// Whether this place is in set `section`.
    fn kept_in(&self, section: usize) -> bool {
        if section == 0 { self.kept.0 } else { self.kept.1 }
    }

    /// Its value in set `section` of file `c`, when the file holds its record in the shape it was mapped in.
    fn value(&self, c: &CamSet, section: usize) -> Option<i64> {
        let r = c.sections.get(section)?.get(self.slot.0)?;
        if self.shape.0 != 0 && (r.elem_size != self.shape.0 || r.count != self.shape.1) {
            return None;
        }
        r.get(self.slot.1)
    }

    /// What its place holds in set `section` of file `c`, whatever the record's shape: to tell a copy in step that the
    /// file holds in another shape, which is then left as it was, and said (`App::apply`).
    fn held(&self, c: &CamSet, section: usize) -> Option<i64> {
        c.sections.get(section)?.get(self.slot.0)?.get(self.slot.1)
    }
}

impl CopyRule {
    /// The one rule every file a camera writes keeps (docs/DATA_CONTRACTS.md, `copies`): whether file `c` holds the
    /// setting, in set `section`, at the value of at least one of its copies there. None when the set holds no copy of
    /// it, or not the setting, in the shape mapped: there is nothing to keep there.
    fn holds(&self, c: &CamSet, section: usize) -> Option<bool> {
        if !self.main.kept_in(section) {
            return None;
        }
        let v = self.main.value(c, section)?;
        let mut any = false;
        for cv in self.copies.iter().filter(|p| p.kept_in(section)).filter_map(|p| p.value(c, section)) {
            if cv == v {
                return Some(true);
            }
            any = true;
        }
        any.then_some(false)
    }

    /// The values the setting and its copies hold in set `section` of file `c`.
    fn values(&self, c: &CamSet, section: usize) -> Vec<Option<i64>> {
        std::iter::once(&self.main).chain(&self.copies).map(|p| p.value(c, section)).collect()
    }

    /// The copies in step with the setting in set `section` (`App::follows`): those that held its value in the file as
    /// first opened or read (`Doc::baseline`).
    fn in_step<'a>(&'a self, baseline: &'a CamSet, section: usize) -> impl Iterator<Item = &'a CopyPlace> + 'a {
        let then = self.main.value(baseline, section);
        self.copies.iter().filter(move |p| p.kept_in(section) && then.is_some() && p.held(baseline, section) == then)
    }

    /// The copy for the shooting mode set `section` is in (`mode`, `App::section_mode`), where that mode is known and a
    /// copy of this setting says it is that mode's (`copy_for`): every file a camera writes holds the setting at that
    /// copy's value there. It is checked (`keeps`), never used to decide what follows an edit: whether the camera moves
    /// the other modes' copies too is a setting of the camera's own that no proof has read yet, so what follows is the
    /// copies in step (`in_step`).
    fn for_mode(&self, mode: Option<&str>, section: usize) -> Option<&CopyPlace> {
        let m = mode?;
        self.copies.iter().find(|p| p.kept_in(section) && p.copy_for.iter().any(|x| x == m))
    }

    /// Whether file `c` keeps what the camera keeps in set `section`: where the set's mode is known (`for_mode`), the
    /// setting equals the copy for that mode; else it equals at least one of its copies (`holds`). None where there is
    /// nothing to keep there.
    fn keeps(&self, c: &CamSet, section: usize, mode: Option<&str>) -> Option<bool> {
        match self.for_mode(mode, section) {
            Some(p) => Some(self.main.value(c, section)? == p.value(c, section)?),
            None => self.holds(c, section),
        }
    }
}

/// A setting file A holds, in a set, other than the camera keeps it (`App::out_of_step`, `CopyRule::keeps`): the set,
/// the setting's index among the definition's settings, the copies it is judged against (the copy for the set's mode,
/// or every copy the set holds), whether it was so in the file as first opened or read, and the set's mode where that
/// decides it.
pub(crate) struct OutOfStep {
    pub(crate) section: usize,
    pub(crate) setting: usize,
    pub(crate) copies: Vec<usize>,
    pub(crate) as_opened: bool,
    pub(crate) mode: Option<String>,
}

/// What tells each set's shooting mode (`App::section_mode`), taken from the definition: the live record that says the
/// mode the file was saved in and the mode each of its values means (`camera.live_mode`), and each memory set's mode
/// (`camera.memory_sets.modes`).
pub(crate) struct Modes {
    live: Option<(Slot, std::collections::BTreeMap<String, String>)>,
    sets: std::collections::BTreeMap<usize, String>,
}

impl Modes {
    /// The mode set `section` of file `c` is in, where the definition says it.
    pub(crate) fn of(&self, c: &CamSet, section: usize) -> Option<String> {
        if section != 0 {
            return self.sets.get(&section).cloned();
        }
        let (slot, modes) = self.live.as_ref()?;
        let v = c.sections.first()?.get(slot.0)?.get(slot.1)?;
        modes.get(&v.to_string()).cloned()
    }
}

/// A change a view asks for on this frame: `apply` makes them all, as one undo step.
#[derive(Clone)]
pub(crate) enum Action {
    Set(usize, Slot, i64),
    SetText(usize, u16, String),
    /// Revert a record (index None) or one element of an array record.
    Revert(usize, Slot),
    /// Open the record map on this record.
    ShowInMap(u16),
    /// Replace a whole record (undo history: put back the record as it was before one edit).
    SetRecord(usize, camset_editor::camset::Record),
    /// Target file A or file B explicitly (used by Compare and Edit history).
    For(Src, Box<Action>),
}

impl App {
    pub(crate) fn undo(&mut self) {
        let Some(pos) = self.undo.iter().rposition(|e| self.editable_src(e.src)) else {
            if let Some(src) = self.undo.last().map(|e| e.src) {
                self.status = self.with_active_src(src, |app| app.view_only_why(false));
            }
            return;
        };
        let entry = self.undo.remove(pos);
        if let Some(doc) = self.doc_for_mut(entry.src) {
            let prev = std::mem::replace(&mut doc.edited, entry.snapshot);
            doc.rev = next_open();
            self.redo.push(UndoEntry { src: entry.src, snapshot: prev });
            self.status = if entry.src == Src::B {
                format!("Undo in file B ({} left)", self.undo.len())
            } else {
                format!("Undo ({} left)", self.undo.len())
            };
        } else {
            self.undo.insert(pos, entry);
        }
    }

    pub(crate) fn redo(&mut self) {
        let Some(pos) = self.redo.iter().rposition(|e| self.editable_src(e.src)) else {
            if let Some(src) = self.redo.last().map(|e| e.src) {
                self.status = self.with_active_src(src, |app| app.view_only_why(false));
            }
            return;
        };
        let entry = self.redo.remove(pos);
        if let Some(doc) = self.doc_for_mut(entry.src) {
            let cur = std::mem::replace(&mut doc.edited, entry.snapshot);
            doc.rev = next_open();
            self.undo.push(UndoEntry { src: entry.src, snapshot: cur });
            self.status = if entry.src == Src::B {
                format!("Redo in file B ({} left)", self.redo.len())
            } else {
                format!("Redo ({} left)", self.redo.len())
            };
        } else {
            self.redo.insert(pos, entry);
        }
    }

    /// Put all records in `src` back to `original`, recording the step in `undo` so it can be undone.
    pub(crate) fn revert_all_for(&mut self, src: Src) -> bool {
        if src == Src::Base || self.doc_for(src).is_none() { return false; }
        if !self.editable_src(src) {
            self.status = self.with_active_src(src, |app| app.view_only_why(false));
            return false;
        }
        let changed = self.doc_for(src).is_some_and(|d| {
            d.edited.sections.iter().zip(&d.original.sections).any(|(a, b)| a.records() != b.records())
        });
        if let Some(d) = self.doc_for_mut(src) {
            if changed {
                let before = std::mem::replace(&mut d.edited, d.original.clone());
                d.rev = next_open();
                if self.undo.len() >= UNDO_LIMIT { self.undo.remove(0); }
                self.undo.push(UndoEntry { src, snapshot: before });
                self.redo.clear();
                self.copy_txn.last_edit = None;
                self.caches.history_cache.borrow_mut().clear();
                self.status = format!("Reverted all edits in {}", src.label());
                return true;
            }
        }
        false
    }

    /// Editing is allowed only for files whose record layout matches a firmware the
    /// mapping was verified on; any other layout could put values in the wrong place.
    /// A file whose checksums do not both hold under its definition's block is never edited (docs/decisions/0020).
    pub(crate) fn editable(&self) -> bool {
        self.doc.as_ref().is_some_and(|d| self.doc_editable(d))
    }

    /// The open file's record layout is one the schema was checked on, and both its checksums held under the block.
    pub(crate) fn layout_checked(&self, d: &Doc) -> bool {
        d.edited.checksums_ok() && self.schema.checked_layout(&d.edited, &d.signature).is_some()
    }

    /// "Edit anyway…" is offered for a file of the definition's model that is not checked, never for one whose
    /// checksums fail: the one way to edit unchecked does not override the container.
    pub(crate) fn offers_edit_anyway(&self, d: &Doc) -> bool {
        !d.unchecked_ok && !self.layout_checked(d) && d.edited.model() == self.schema.model && d.edited.checksums_ok()
    }

    pub(crate) fn draft_unlocked_for_doc(&self, d: &Doc) -> bool {
        self.schema.has_unverified_draft() && d.draft_ok
    }

    pub(crate) fn draft_unlocked_for(&self, src: Src) -> bool {
        self.doc_for(src).is_some_and(|d| self.draft_unlocked_for_doc(d))
    }

    pub(crate) fn draft_unlocked(&self) -> bool {
        self.doc.as_ref().is_some_and(|d| self.draft_unlocked_for_doc(d))
    }

    /// Whether "Edit draft anyway…" is offered for `d`: an editable file loaded under a draft or partly verified
    /// definition that has not yet been unlocked for editing outside Expert mode.
    pub(crate) fn offers_edit_draft(&self, d: &Doc) -> bool {
        !self.expert_unlock_edits() && self.schema.has_unverified_draft() && !d.draft_ok && self.doc_editable(d)
    }

    /// Whether `s` in `section` can be unlocked via `"Edit draft anyway…"` (i.e. locked solely because its
    /// setting uses `evidence_tier: "unverified"` rather than being disputed, unproved, or an unknown copy).
    pub(crate) fn is_draft_unlockable(&self, s: &Setting, section: usize) -> bool {
        self.schema.has_unverified_draft()
            && s.proved.as_ref().is_some_and(|p| p.is_unverified())
            && !s.disputed
            && s.unproved_in(section).is_none()
            && s.unproved_reason.is_none()
            && !(s.copy_of.is_some() && self.main_of(s).is_none())
    }

    /// Whether `s` in `section` is locked solely because it is unproved (not an unnamed copy or draft-unlockable)
    /// and can be edited via the 1-click `Unlock unproved edits` toggle.
    pub(crate) fn is_unproved_unlockable(&self, s: &Setting, section: usize) -> bool {
        !self.expert_unlock_edits()
            && !self.is_draft_unlockable(s, section)
            && !(s.copy_of.is_some() && self.main_of(s).is_none())
            && self.locked_why(s, section).is_some()
    }

    /// Why file A cannot be edited (`editable` false), in plain words, the cause and then what the person can do: what
    /// the window and the page say wherever editing is off, and what refuses an edit. A file whose header checksum fails
    /// is never edited and never offered "Edit anyway…"; a firmware not checked is, where `offers_edit_anyway` says so.
    pub(crate) fn view_only_why(&self, _page: bool) -> String {
        match self.foreign_a() {
            Some(model) => self.foreign_words(&model),
            None => format!("View only: {}", self.view_only_cause(false)),
        }
    }

    /// The cause in `view_only_why`, to follow "View only: " or "this file is view only, as ": what is wrong, then
    /// what the person can do.
    pub(crate) fn view_only_cause(&self, _page: bool) -> String {
        self.view_only_cause_for(Src::A, _page)
    }

    pub(crate) fn view_only_cause_for(&self, src: Src, _page: bool) -> String {
        let Some(d) = self.doc_for(src) else { return "no file is open. Read the camera or open a settings file first.".into() };
        if let Some(model) = self.foreign_model(&d.edited) {
            return format!("no camera definition describes its camera ({model}), so its settings cannot be named and nothing can be changed. \"Describe for support…\" saves how its file is laid out, without its values.");
        }
        if !d.edited.checksums_ok() {
            return if self.expert_tech_details() {
                format!("this file's {} does not match, so the file may be damaged (or its camera definition may not describe it), and the editor never changes such a file. Read the camera again, or open another copy of this file: the one the camera saved on its card, or one from Backups.", Self::header_checksum_name(&d.edited))
            } else {
                "this settings file appears corrupted or incomplete (its integrity check does not match), so it is open as view-only. Read the camera again, or open another copy from the card or Backups.".to_string()
            };
        }
        if !self.schema.model.is_empty() && d.edited.model() != self.schema.model {
            return format!("this file is from a {}, and the camera definition in use is for the {}, so editing is off. Open it with a definition for the {}.", d.edited.model(), self.schema.model, d.edited.model());
        }
        if self.schema.is_unverified_draft() && !d.draft_ok && !self.expert_unlock_edits() {
            return "this camera uses an unverified draft definition, so editing is off by default. \"Edit draft anyway…\" next to the file name turns it on.".into();
        }
        let anyway = if self.offers_edit_anyway(d) { " \"Edit anyway…\" next to the file name turns it on." } else { "" };
        format!("this camera's firmware has not been checked yet, so editing is off.{anyway}")
    }

    /// Why setting `s` is view only in set `section` outside Expert mode: what the window and the page say beside it,
    /// in plain words (the cause, then what to do), and its hover. None when it may be changed there, and always in
    /// Expert mode. Outside it, a setting is changed only where a proof on the camera stands for it: a setting no proof
    /// reaches in that set (none at all, its `unproved_reason`, the memory sets of its `unproved_sets`, or proofs that
    /// disagree) holds only what the camera put in it, so a file with it changed is one the camera may refuse. A copy the
    /// camera keeps of another setting (`copy_of`) is changed as any setting is, taking that setting along where it is in
    /// step with it (`copy_note`, `apply`); only a copy of a setting the definition does not name is view only, as the
    /// editor cannot keep the two in step.
    pub(crate) fn locked_why(&self, s: &Setting, section: usize) -> Option<(String, String)> {
        self.locked_why_with(s, section, self.draft_unlocked())
    }

    pub(crate) fn locked_why_for(&self, src: Src, s: &Setting, section: usize) -> Option<(String, String)> {
        self.locked_why_with(s, section, self.draft_unlocked_for(src))
    }

    // View only outside Expert mode (`locked_why`), or when a linked setting is not in this definition
    pub(crate) fn locked_why_with(&self, s: &Setting, section: usize, draft_ok: bool) -> Option<(String, String)> {
        if self.expert_unlock_edits() {
            return None;
        }
        // a copy whose setting the definition does not name says so in words, never by the key it names
        if s.copy_of.is_some() && self.main_of(s).is_none() {
            return Some(("View only: linked to another camera setting not yet covered by this camera definition, so the editor keeps it locked. Expert mode (⚙ Settings > Editing & Compare) can change it.".into(),
                "Linked to another camera setting that is not in this camera's definition.".into()));
        }
        if self.is_draft_unlockable(s, section) {
            if draft_ok {
                return None;
            }
            let why = if self.schema.is_mixed_draft() {
                "View only: this setting has not been verified on a camera yet, so it is view-only unless unlocked with \"Edit draft anyway…\" next to the file name."
            } else {
                "View only: this draft definition has not been verified on a camera yet, so settings are view-only unless unlocked with \"Edit draft anyway…\" next to the file name."
            };
            return Some((
                why.into(),
                "Not yet verified on a camera. Use \"Edit draft anyway…\" beside the file name to edit, or switch on Expert mode.".into(),
            ));
        }
        let unproved = s.unproved_in(section).map(|u| (u.kind.as_str(), u.why.as_str()))
            .or_else(|| s.unproved_reason.as_ref().map(|u| (u.kind.as_str(), u.why.as_str())));
        let unverified = s.proved.as_ref().is_some_and(|p| p.is_unverified());
        if s.proved.is_some() && !unverified && !s.disputed && s.unproved_in(section).is_none() {
            return None;
        }
        let cause = match unproved.map(|(k, _)| k) {
            _ if s.disputed => "camera verification results for this setting are under review",
            Some("not_on_camera") => "this setting is not offered on this camera's menus",
            Some("state") => "this value is managed internally by the camera body rather than a menu choice",
            Some("camera_only") => "only the camera body itself writes this value when saving",
            Some("equipment") => "this setting requires an attached accessory (such as an HDMI recorder, flash, or power-zoom lens) that has not been verified yet — unlock via View ▸ Unlock unverified settings to edit",
            Some("network") => "this setting can only be changed directly on the camera body",
            Some("unknown") => "this value is controlled by the camera body rather than a standard menu choice",
            Some(_) => "this setting has not been verified on a camera yet",
            None if unverified => "this setting has not been verified on a camera yet",
            None => "this setting has not been verified on a camera yet",
        };
        let hover = unproved.map(|(_, w)| w.trim()).filter(|w| !w.is_empty()).unwrap_or(
            "Not yet verified on a camera body (view-only unless unlocked)."
        ).to_string();
        Some((format!("View only: {cause}, and the camera may refuse a file where it was changed. Expert mode (⚙ Settings > Editing & Compare) can change it."), hover))
    }

    /// Whether `s` is view only in set `section` outside Expert mode (`locked_why`), without its words: for the lists
    /// that ask it of every row.
    pub(crate) fn locked(&self, s: &Setting, section: usize) -> bool {
        self.locked_with(s, section, self.draft_unlocked())
    }

    pub(crate) fn locked_for(&self, src: Src, s: &Setting, section: usize) -> bool {
        self.locked_with(s, section, self.draft_unlocked_for(src))
    }

    pub(crate) fn locked_with(&self, s: &Setting, section: usize, draft_ok: bool) -> bool {
        !self.expert_unlock_edits() && (
            s.proved.as_ref().is_none_or(|p| p.is_unverified() && !(draft_ok && self.is_draft_unlockable(s, section)))
                || s.disputed
                || s.unproved_in(section).is_some()
                || (s.copy_of.is_some() && self.main_of(s).is_none())
        )
    }

    /// The setting copy `s` copies (`copy_of`), when the definition names it.
    pub(crate) fn main_of(&self, s: &Setting) -> Option<&Setting> {
        self.index_of_key(s.copy_of.as_deref()?).map(|i| &self.schema.settings[i])
    }

    /// The index among the definition's settings of the one keyed `key`, from an index made once per definition (its
    /// generation, `schema_gen`), made again if the settings changed under it.
    pub(crate) fn index_of_key(&self, key: &str) -> Option<usize> {
        let found = |c: &Option<(u64, std::collections::HashMap<String, usize>)>| c.as_ref().filter(|(g, _)| *g == self.schema_gen)
            .map(|(_, m)| m.get(key).copied().filter(|&i| self.schema.settings.get(i).is_some_and(|s| s.key == key)));
        if let Some(Some(i)) = found(&self.caches.key_index.borrow()) {
            return Some(i);
        }
        let index = self.schema.settings.iter().enumerate().map(|(i, s)| (s.key.clone(), i)).collect();
        *self.caches.key_index.borrow_mut() = Some((self.schema_gen, index));
        found(&self.caches.key_index.borrow()).flatten()
    }

    /// Shared slot -> setting-index map backed by `self.caches.slot_index` (`Rc`), rebuilt only when schema changes.
    pub(crate) fn slot_map_rc(&self) -> std::rc::Rc<std::collections::HashMap<Slot, Vec<usize>>> {
        let sig = (self.schema_gen, self.schema.settings.len());
        if let Some((cached_sig, ref map)) = *self.caches.slot_index.borrow() {
            if cached_sig == sig {
                return std::rc::Rc::clone(map);
            }
        }
        let mut built: std::collections::HashMap<Slot, Vec<usize>> = Default::default();
        for (i, s) in self.schema.settings.iter().enumerate() {
            built.entry(s.slot()).or_default().push(i);
        }
        let rc = std::rc::Rc::new(built);
        *self.caches.slot_index.borrow_mut() = Some((sig, std::rc::Rc::clone(&rc)));
        rc
    }

    /// Indices into `schema.settings` matching `slot`, backed by an O(1) index keyed on
    /// `(schema_gen, settings.len())` with spot-checks against in-place setting mutations in tests.
    pub(crate) fn setting_indices_at_slot(&self, slot: Slot) -> Vec<usize> {
        let sig = (self.schema_gen, self.schema.settings.len());
        let valid_hit = |map: &std::collections::HashMap<Slot, Vec<usize>>| -> Option<Vec<usize>> {
            let idxs = match map.get(&slot) {
                Some(v) => v,
                None => return Some(Vec::new()),
            };
            if idxs.iter().all(|&i| self.schema.settings.get(i).is_some_and(|s| s.slot() == slot)) {
                Some(idxs.clone())
            } else {
                None
            }
        };
        if let Some((cached_sig, ref map)) = *self.caches.slot_index.borrow() {
            if cached_sig == sig {
                if let Some(hit) = valid_hit(map) {
                    return hit;
                }
            }
        }
        let mut built: std::collections::HashMap<Slot, Vec<usize>> = Default::default();
        for (i, s) in self.schema.settings.iter().enumerate() {
            built.entry(s.slot()).or_default().push(i);
        }
        let out = built.get(&slot).cloned().unwrap_or_default();
        *self.caches.slot_index.borrow_mut() = Some((sig, std::rc::Rc::new(built)));
        out
    }

    /// The shooting mode set `section` of file `c` is in: for the live settings the mode its `camera.live_mode` record
    /// says, for a memory set the mode `camera.memory_sets.modes` lists it under (`Camera::memory_mode`). None where the
    /// definition does not say, or the record holds a value it does not name.
    pub(crate) fn section_mode(&self, c: &CamSet, section: usize) -> Option<String> {
        self.modes().of(c, section)
    }

    /// `section_mode` for every set of file `c`.
    fn section_modes(&self, c: &CamSet) -> Vec<Option<String>> {
        let modes = self.modes();
        (0..c.sections.len()).map(|si| modes.of(c, si)).collect()
    }

    /// What tells each set's shooting mode (`Modes`), from the definition.
    pub(crate) fn modes(&self) -> Modes {
        let cam = &self.schema.camera;
        let live = cam.live_mode.as_ref().and_then(|lm| self.index_of_key(&lm.key).map(|i| (self.schema.settings[i].slot(), lm.modes.clone())));
        let mut sets: std::collections::BTreeMap<usize, String> = cam.memory_sets.as_ref().map(|m| m.modes.iter().flat_map(|(mode, sets)| sets.iter().map(move |&s| (s, mode.clone()))).collect()).unwrap_or_default();
        let base = cam.body_section_count();
        let total_card = cam.total_card_preset_slots();
        for si in base..(base + total_card) {
            if let Some(m) = cam.memory_mode(si) {
                sets.insert(si, m.to_string());
            }
        }
        Modes { live, sets }
    }

    /// The rule setting `s` belongs to (`CopyRule`; for a copy, its setting's), when the definition names it.
    fn rule_of(&self, s: &Setting) -> Option<CopyRule> {
        let main = if s.copies.is_empty() { self.main_of(s)? } else { s };
        Some(self.copy_rule(self.index_of_key(&main.key)?))
    }

    /// Whether copy `c` is in step with `main` in set `section` (`CopyRule::in_step`): it held main's value in the file
    /// as first opened or read (`Doc::baseline`), decided once for the session, whatever values the two pass through
    /// meanwhile. A copy in step changes with its setting, and outside Expert mode takes it along when changed or
    /// reverted itself (`apply`); one apart changes alone.
    pub(crate) fn follows(&self, c: &Setting, main: &Setting, section: usize) -> bool {
        self.follows_for(Src::A, c, main, section)
    }

    pub(crate) fn follows_for(&self, src: Src, c: &Setting, main: &Setting, section: usize) -> bool {
        self.doc_for(src).is_some_and(|d| {
            let held = d.baseline_value(section, c.slot());
            held.is_some() && held == d.baseline_value(section, main.slot())
        })
    }

    /// Where set `section`'s shooting mode comes from, for the notes: "this file was saved in Stills mode", "Memory 1
    /// is a Stills memory set", the mode named as the definition names it.
    fn mode_where(&self, section: usize, mode: &str) -> String {
        if section == 0 {
            format!("this file was saved in {mode} mode")
        } else {
            format!("{} is a {mode} memory set", self.schema.camera.target_name(section))
        }
    }

    /// What a row or tile says beside a setting the camera keeps in more than one record (`copies`, `copy_of`) in set
    /// `section`, and its hover: what the copies rule says (`copies_note`), then, while a switch of the camera's own
    /// keeps the family apart there (`keeps_apart`), what the camera does then and that the editor does not follow it
    /// (`apart_note`); and beside a limit of two the camera keeps in order (`at_most`, `at_least`), what a value past
    /// the other does, or that the file holds them out of order (`limit_note`). None for any other setting. A row of a
    /// camera's menu (`Setting::shown_in`) is told of by the definition's own setting (`def_of`), and outside Expert
    /// mode the copies rule's part is said in that menu's terms (`menu_copies_note`).
    /// Compact pill summary for `copy_note(s, section)`, replacing the inline 150-word paragraph
    /// while preserving `copy_note`'s full wording for `ⓘ` tooltip/expand and all safety warnings.
    pub(crate) fn copy_badge(&self, s: &Setting, section: usize) -> Option<CopyBadge> {
        let (full, hover) = self.copy_note(s, section)?;
        if full.starts_with("Out of step:") {
            return Some(CopyBadge {
                kind: CopyBadgeKind::OutOfStep,
                short: "⚠ Out of step".into(),
                full,
                hover,
            });
        }
        let d = self.doc.as_ref()?;
        let menu = s.shown_in.clone().filter(|_| !self.expert_mode_copies());
        let def = self.def_of(s);
        let apart_active = self.apart_note(def, section).is_some();

        if let Some(rule) = self.rule_of(def).filter(|r| r.main.kept_in(section)) {
            let main = &self.schema.settings[rule.setting];
            let linked_names: Vec<String> = if let Some(ref m_now) = menu {
                let bind = self.bind_for(section);
                let changes: Vec<&str> = if def.copy_of.is_some() && !self.follows(def, main, section) {
                    vec![def.key.as_str()]
                } else {
                    std::iter::once(main.key.as_str())
                        .chain(rule.in_step(&d.baseline, section).filter(|p| p.value(&d.edited, section).is_some()).map(|p| self.schema.settings[p.setting].key.as_str()))
                        .collect()
                };
                self.menus().iter().filter(|m| m.name != *m_now).filter_map(|m| {
                    let listed = self.listed(&m.name, &bind);
                    listed.by_key.get(&main.key).map(|&i| &listed.rows[i])
                        .filter(|r| kept_in(r, section) && changes.contains(&r.key.as_str()))
                        .map(|_| m.name.clone())
                }).collect()
            } else if def.copy_of.is_some() && !self.expert_mode_copies() && self.follows(def, main, section) {
                std::iter::once(main.name.clone())
                    .chain(rule.in_step(&d.baseline, section)
                        .filter(|p| self.schema.settings[p.setting].key != def.key && p.value(&d.edited, section).is_some())
                        .map(|p| self.schema.settings[p.setting].name.clone()))
                    .collect()
            } else if apart_active && def.copy_of.is_none() {
                rule.in_step(&d.baseline, section)
                    .filter(|p| p.value(&d.edited, section).is_some())
                    .map(|p| self.schema.settings[p.setting].name.clone())
                    .collect()
            } else {
                Vec::new()
            };

            let (kind, short) = if apart_active {
                if !linked_names.is_empty() {
                    let list = match &menu {
                        Some(m_now) => std::iter::once(m_now.clone()).chain(linked_names).collect::<Vec<_>>().join(" · "),
                        None => linked_names.join(", "),
                    };
                    (CopyBadgeKind::SplitOnCamera, format!("🔗 Linked here ({list}) · Split on camera"))
                } else {
                    (CopyBadgeKind::Separate, "• Changes alone · Split on camera".into())
                }
            } else if !linked_names.is_empty() {
                let list = match &menu {
                    Some(m_now) => std::iter::once(m_now.clone()).chain(linked_names).collect::<Vec<_>>().join(" · "),
                    None => linked_names.join(", "),
                };
                (CopyBadgeKind::Shared, format!("🔗 Shared across {list}"))
            } else if menu.is_some() {
                (CopyBadgeKind::Separate, "• Changes in this menu alone".into())
            } else {
                (CopyBadgeKind::Separate, "• Changes alone".into())
            };

            return Some(CopyBadge { kind, short, full, hover });
        }

        Some(CopyBadge {
            kind: CopyBadgeKind::Limit,
            short: full.clone(),
            full,
            hover,
        })
    }

    pub(crate) fn copy_note(&self, s: &Setting, section: usize) -> Option<(String, String)> {
        self.copy_note_bound(s, section, &self.bind_for(section))
    }

    /// `copy_note` for a row shown where rows pick their records as `bind` says: Edit's (`bind_for`), or Compare's
    /// (`Bind::Menu`, each menu its own mode's copy), so a menu row's note names the other menus whose rows there change.
    pub(crate) fn copy_note_bound(&self, s: &Setting, section: usize, bind: &Bind) -> Option<(String, String)> {
        self.copy_note_bound_for(Src::A, s, section, bind)
    }

    pub(crate) fn copy_note_bound_for(&self, src: Src, s: &Setting, section: usize, bind: &Bind) -> Option<(String, String)> {
        let menu = s.shown_in.clone().filter(|_| !self.expert_mode_copies());
        let s = self.def_of(s);
        let copies = match menu {
            Some(menu) => self.menu_copies_note_for(src, s, &menu, section, bind),
            None => self.copies_note_for(src, s, section),
        };
        let note = match (copies, self.apart_note_for(src, s, section)) {
            (Some((words, hover)), Some(apart)) => Some((format!("{words} {apart}"), hover)),
            (None, Some(apart)) => Some((apart, "A camera setting controls whether each shooting mode keeps its own separate value here.".into())),
            (note, None) => note,
        };
        match (note, self.limit_note_for(src, s, section)) {
            (Some((words, hover)), Some((limit, why))) => Some((format!("{words} {limit}"), format!("{hover} {why}"))),
            (None, limit) => limit,
            (note, None) => note,
        }
    }

    /// The copies rule's part of `copy_note`. Where file `src` does not keep what the camera keeps there (`CopyRule::keeps`:
    /// the setting apart from the copy for the set's shooting mode, or where that is not known held by none of its
    /// copies): that it is out of step, and what to do. Else, beside a copy, what changing it changes (`apply`): one in
    /// step with its setting (`follows`) takes the setting and the copies in step with it along, and its Revert is
    /// theirs; one apart changes alone; in Expert mode a copy changes alone. The words hold whatever the camera does
    /// with the other modes' copies, which `apart_note` says where a proof showed it. None for any other setting, and
    /// for the setting itself in step.
    fn copies_note_for(&self, src: Src, s: &Setting, section: usize) -> Option<(String, String)> {
        let d = self.doc_for(src)?;
        let rule = self.rule_of(s)?;
        if !rule.main.kept_in(section) {
            return None;
        }
        let main = &self.schema.settings[rule.setting];
        let mode = self.section_mode(&d.edited, section);
        let own = rule.for_mode(mode.as_deref(), section);
        let name = |o: &Setting| if o.name == s.name && o.key != s.key { format!("the other {} row", o.name) } else { o.name.clone() };
        let hover = self.copies_hover_for(src, &rule, section);
        if rule.keeps(&d.edited, section, mode.as_deref()) == Some(false) {
            let as_opened = rule.keeps(&d.baseline, section, self.section_mode(&d.baseline, section).as_deref()) == Some(false);
            let words = match (own, &mode) {
                (Some(p), Some(m)) => {
                    let copy = &self.schema.settings[p.setting].name;
                    let todo = if as_opened {
                        format!("It was so when this file was opened or read: set {copy} to the value of {}, or read the camera again.", main.name)
                    } else {
                        "Revert what was changed here.".to_string()
                    };
                    format!("Out of step: {}, and in {m} mode the camera always holds {} at the value of {copy}, but here the two differ, so the camera may refuse this file. {todo}", self.mode_where(section, m), main.name)
                }
                _ => {
                    let held: Vec<String> = rule.copies.iter().filter(|p| p.kept_in(section) && p.value(&d.edited, section).is_some()).map(|p| self.schema.settings[p.setting].name.clone()).collect();
                    let todo = if as_opened {
                        format!("It was so when this file was opened or read: set {} to a value one of them holds, or read the camera again.", main.name)
                    } else {
                        format!("Revert what was changed here, or set {} again, which takes the copies in step with it along.", main.name)
                    };
                    format!("Out of step: the camera keeps the value of {} in {} too, and none of them holds it here, so the camera may refuse this file. {todo}", main.name, and_list(&held))
                }
            };
            return Some((words, hover));
        }
        s.copy_of.as_ref()?;
        let m = name(main);
        if !self.follows_for(src, s, main, section) {
            return Some((format!("A copy the camera keeps of {m}, which held another value than {m} when this file was opened or read: it changes alone, and stays as it is when {m} changes."), hover));
        }
        if self.expert_mode_copies() {
            return Some((format!("A copy the camera keeps of {m}, in step with it when this file was opened or read: in Expert mode changing it changes it alone, and it still changes when {m} does."), hover));
        }
        let along: Vec<String> = std::iter::once(m).chain(rule.in_step(&d.baseline, section)
            .filter(|p| self.schema.settings[p.setting].key != s.key && p.value(&d.edited, section).is_some())
            .map(|p| name(&self.schema.settings[p.setting]))).collect();
        Some((format!("Changing this changes {} too, and reverting it reverts them: they held the same value when this file was opened or read, so the editor keeps them together. Expert mode (⚙ Settings > Editing & Compare) changes this one alone.", and_list(&along)), hover))
    }

    /// The hover of the copies rule's note on setting `rule`'s rows in set `section`, naming the records from the
    /// definition's own settings, never a camera's.
    fn copies_hover_for(&self, src: Src, rule: &CopyRule, section: usize) -> String {
        let main = &self.schema.settings[rule.setting];
        let mode = self.doc_for(src).and_then(|d| self.section_mode(&d.edited, section));
        let copies: Vec<String> = rule.copies.iter().filter(|p| p.kept_in(section)).map(|p| self.schema.settings[p.setting].name.clone()).collect();
        let mut hover = format!("The camera stores {} alongside {} as well. Modes that shared the same value when this file was opened stay linked when edited here; modes with separate values edit independently.", main.name, and_list(&copies));
        if let (Some(p), Some(m)) = (rule.for_mode(mode.as_deref(), section), &mode) {
            hover.push_str(&format!(" In {m} mode the camera always holds {} at the value of {}.", main.name, self.schema.settings[p.setting].name));
        }
        hover
    }

    /// The copies rule's part of `copy_note` on a row of camera menu `menu` (`s` the definition's setting it shows),
    /// in that menu's terms: which other camera menus' rows show a record an edit of it changes (`apply`: the setting
    /// and the copies in step with it, or a copy apart alone), so that their value changes with this one, and why;
    /// and how this menu's alone is changed (on the camera the switch `keeps_apart` names, where one does; here Expert
    /// mode). That this menu's changes alone where other menus show the setting and none of them changes with it.
    /// Where the set does not keep what the camera keeps, the words of `copies_note`. None where no other menu shows it.
    fn menu_copies_note_for(&self, src: Src, s: &Setting, menu: &str, section: usize, bind: &Bind) -> Option<(String, String)> {
        let d = self.doc_for(src)?;
        let rule = self.rule_of(s)?;
        if !rule.main.kept_in(section) {
            return None;
        }
        if rule.keeps(&d.edited, section, self.section_mode(&d.edited, section).as_deref()) == Some(false) {
            return self.copies_note_for(src, s, section);
        }
        let main = &self.schema.settings[rule.setting];
        let changes: Vec<&str> = if s.copy_of.is_some() && !self.follows_for(src, s, main, section) {
            vec![s.key.as_str()]
        } else {
            std::iter::once(main.key.as_str()).chain(rule.in_step(&d.baseline, section).filter(|p| p.value(&d.edited, section).is_some()).map(|p| self.schema.settings[p.setting].key.as_str())).collect()
        };
        // the record each other menu's row of the setting shows in this set
        let shows: Vec<(String, String)> = self.menus().iter().filter(|m| m.name != menu).filter_map(|m| {
            let listed = self.listed(&m.name, bind);
            listed.by_key.get(&main.key).map(|&i| &listed.rows[i]).filter(|r| kept_in(r, section)).map(|r| (m.name.clone(), r.key.clone()))
        }).collect();
        if shows.is_empty() {
            return None;
        }
        let hover = self.copies_hover_for(src, &rule, section);
        let others: Vec<String> = shows.into_iter().filter(|(_, k)| changes.contains(&k.as_str())).map(|(m, _)| m).collect();
        if others.is_empty() {
            return Some((format!("Changing this changes it in the {menu} menu alone: the other menus held other values when this file was opened or read."), hover));
        }
        let how = "Expert mode (⚙ Settings > Editing & Compare) lists each shooting mode's copy as a row of its own, and a copy changed there changes alone.";
        let how = match self.switch_of(s) {
            Some((sw, k, ..)) => {
                let at: Vec<String> = k.apart.iter().map(|&v| Self::describe(sw, Some(v)).trim().to_string()).collect();
                format!("on the camera, {} set to {} keeps each shooting mode's value apart; here, {how}", sw.name, or_list(&at))
            }
            None => how.to_string(),
        };
        Some((format!("Changing this changes it in the {} {} too, and reverting it reverts it there: the menus held the same value when this file was opened or read, which is how the camera keeps a setting it shares between shooting modes, so the editor keeps them together. To change it in the {menu} menu alone: {how}", and_list(&others), if others.len() == 1 { "menu" } else { "menus" }), hover))
    }

    /// Every setting the camera keeps in other records too (`copies`) that file A holds, in a set, other than the camera
    /// keeps it (`CopyRule::keeps`), which no camera writes: what the save and write windows list (`judge`), edited or
    /// not.
    pub(crate) fn out_of_step(&self) -> Vec<OutOfStep> {
        let Some(d) = &self.doc else { return Vec::new() };
        let (now, then) = (self.section_modes(&d.edited), self.section_modes(&d.baseline));
        let mut out = Vec::new();
        for r in self.copy_rules() {
            for (si, mode) in now.iter().enumerate() {
                let mode = mode.as_deref();
                if r.keeps(&d.edited, si, mode) != Some(false) {
                    continue;
                }
                let copies = match r.for_mode(mode, si) {
                    Some(p) => vec![p.setting],
                    None => r.copies.iter().filter(|p| p.kept_in(si) && p.value(&d.edited, si).is_some()).map(|p| p.setting).collect(),
                };
                let as_opened = r.keeps(&d.baseline, si, then.get(si).cloned().flatten().as_deref()) == Some(false);
                out.push(OutOfStep { section: si, setting: r.setting, copies, as_opened, mode: r.for_mode(mode, si).and(mode.map(str::to_string)) });
            }
        }
        out
    }

    /// The actions that put setting `main`'s copies back at its value in set `section`, where they hold another and
    /// their records have the shape mapped: the copy for the set's shooting mode where that is known (`CopyRule::keeps`),
    /// else the copies in step with it (`follows`). The Write window's fix for a setting out of step with its copies
    /// (`issue_fix`); empty when none is to be put back.
    pub(crate) fn back_in_step(&self, main: &Setting, section: usize) -> Vec<Action> {
        let (Some(d), Some(rule)) = (self.doc.as_ref(), self.rule_of(main)) else { return Vec::new() };
        let Some(v) = rule.main.value(&d.edited, section) else { return Vec::new() };
        let mode = self.section_mode(&d.edited, section);
        match rule.for_mode(mode.as_deref(), section) {
            // the copy for the set's shooting mode, which the file must hold at the setting's value
            Some(p) => p.value(&d.edited, section).filter(|cv| *cv != v).map(|_| Action::Set(section, p.slot, v)).into_iter().collect(),
            None => rule.in_step(&d.baseline, section).filter(|p| p.value(&d.edited, section).is_some_and(|cv| cv != v)).map(|p| Action::Set(section, p.slot, v)).collect(),
        }
    }

    /// After a copy of several rows at once into set `to` (`copy_row` for each, `actions` what they asked), from set
    /// `from` of file A (a memory recalled into the live settings, the live settings registered into one) or from another
    /// file (None): every
    /// place of a setting the camera keeps in more than one record (the setting and each of its copies, `copies`) that
    /// this copy leaves as it is while another place of that setting takes a value, set to the value it holds. Each place
    /// then keeps exactly what it held, the rows copied take the other file's values (`apply` changes a place this step
    /// sets by itself, never by its setting), and file A holds what the other column holds, row by row; the check after
    /// the step refuses a copy that would leave a setting other than the camera keeps it, and says what to do. A copy of
    /// one row is an edit of it, and takes its setting along where it is in step (`copy_note`).
    pub(crate) fn pin_families(&self, from: Option<usize>, to: usize, actions: &mut Vec<Action>) {
        self.pin_families_for(from, Col::a(to), actions);
    }

    pub(crate) fn pin_families_for(&self, from: Option<usize>, dst: Col, actions: &mut Vec<Action>) {
        self.copy_txn.rows_copied.set(Some(from));
        let Some(d) = self.doc_for(dst.src) else { return };
        let to = dst.section;
        let unwrap_set = |a: &Action| -> Option<(Slot, i64)> {
            match a {
                Action::Set(si, slot, v) if dst.src == Src::A && *si == to => Some((*slot, *v)),
                Action::For(s, inner) if *s == dst.src => match inner.as_ref() {
                    Action::Set(si, slot, v) if *si == to => Some((*slot, *v)),
                    _ => None,
                },
                _ => None,
            }
        };
        let mut set_vals: std::collections::HashMap<Slot, i64> = Default::default();
        for a in actions.iter() {
            if let Some((slot, v)) = unwrap_set(a) {
                set_vals.insert(slot, v);
            }
        }
        let modes = self.modes();
        let target_mode = if to == 0 {
            modes.live.as_ref().and_then(|(slot, map)| {
                set_vals.get(slot).and_then(|v| map.get(&v.to_string()).cloned()).or_else(|| modes.of(&d.edited, 0))
            })
        } else {
            modes.of(&d.edited, to)
        };
        let mut pins = Vec::new();
        for r in self.copy_rules().iter().filter(|r| r.main.kept_in(to)) {
            let places: Vec<&CopyPlace> = std::iter::once(&r.main).chain(&r.copies).filter(|p| p.kept_in(to)).collect();
            if !places.iter().any(|p| set_vals.contains_key(&p.slot)) {
                continue;
            }
            for p in places.into_iter().filter(|p| !set_vals.contains_key(&p.slot)) {
                let pin_val = if dst.mode.is_some() && p.slot == r.main.slot {
                    let active_val = r.for_mode(target_mode.as_deref(), to).and_then(|c| set_vals.get(&c.slot).copied());
                    active_val.or_else(|| {
                        if target_mode.is_none() {
                            if let Some(old_m) = r.main.value(&d.edited, to) {
                                let matching: Vec<&CopyPlace> = r.copies.iter().filter(|c| c.kept_in(to) && c.value(&d.edited, to) == Some(old_m)).collect();
                                if !matching.is_empty() && matching.iter().all(|c| set_vals.contains_key(&c.slot)) {
                                    let first_new = set_vals.get(&matching[0].slot).copied();
                                    if matching.iter().all(|c| set_vals.get(&c.slot).copied() == first_new) {
                                        return first_new;
                                    }
                                }
                            }
                        }
                        None
                    }).or_else(|| p.value(&d.edited, to))
                } else if dst.mode.is_some()
                    && r.for_mode(target_mode.as_deref(), to).is_some_and(|c| c.slot == p.slot)
                {
                    set_vals.get(&r.main.slot).copied().or_else(|| p.value(&d.edited, to))
                } else {
                    p.value(&d.edited, to)
                };
                if let Some(v) = pin_val {
                    let act = Action::Set(to, p.slot, v);
                    pins.push(if dst.src == Src::B { Action::For(Src::B, Box::new(act)) } else { act });
                }
            }
        }
        actions.extend(pins);
    }

    /// The value that puts `s` back where the camera keeps it in set `section`, when it is not there now: a copy that
    /// goes with its setting (`follows`) takes that setting's value as it is now, so it is in step with it again;
    /// anything else what the file held when first opened or read (`Doc::baseline`), which is what the camera wrote.
    /// None when it holds that already. Outside Expert mode this is the one change a view-only setting takes (`apply`),
    /// as it only ever restores what the camera keeps, and a copy so put back changes alone.
    pub(crate) fn put_back_value(&self, s: &Setting, section: usize) -> Option<i64> {
        self.put_back_value_for(Src::A, s, section)
    }

    pub(crate) fn put_back_value_for(&self, src: Src, s: &Setting, section: usize) -> Option<i64> {
        let d = self.doc_for(src)?;
        let target = match self.main_of(s) {
            Some(m) if self.follows_for(src, s, m, section) => d.value(section, m.slot())?,
            _ => d.baseline_value(section, s.slot())?,
        };
        (d.value(section, s.slot()) != Some(target)).then_some(target)
    }

    /// What puts a row of linked records (`linked`) back where the camera keeps them in set `section`, where the plain
    /// Revert (back to the file as last opened or saved) changes nothing, and its words.
    pub(crate) fn put_back_choice(&self, linked: &[Setting], section: usize) -> Option<(String, Vec<Action>)> {
        self.put_back_choice_for(linked, Col::a(section))
    }

    pub(crate) fn put_back_choice_for(&self, linked: &[Setting], col: Col) -> Option<(String, Vec<Action>)> {
        let d = self.doc_for(col.src)?;
        let section = col.section;
        if linked.iter().any(|l| d.value(section, l.slot()) != d.original_value(section, l.slot())) {
            return None;
        }
        let acts: Vec<(Slot, i64, bool)> = linked.iter().filter_map(|l| self.put_back_value_for(col.src, l, section).map(|v| (l.slot(), v, shape_ok_for(&d.edited, section, l)))).collect();
        let &(slot, v, _) = acts.iter().find(|a| a.2)?;
        let words = if Some(v) == d.baseline_value(section, slot) {
            REVERT_TO_CAMERA.to_string()
        } else {
            let main = linked.iter().find_map(|l| self.main_of(l));
            format!("Back in step with {}", main.map_or("its setting", |m| m.name.as_str()))
        };
        Some((words, acts.into_iter().map(|(slot, v, _)| {
            let a = Action::Set(section, slot, v);
            if col.src == Src::B { Action::For(Src::B, Box::new(a)) } else { a }
        }).collect()))
    }

    /// What a put-back (`put_back_choice`, `issue_fix`) does, by its words: the hover the detail panel and the page give
    /// its button.
    pub(crate) fn put_back_hover(words: &str) -> String {
        match words.strip_prefix("Back in step with ") {
            Some(main) => format!("Sets this copy to the value {main} holds now: the camera keeps the two as one value, and they held the same value when the file was opened or read."),
            None if words == "Revert" => "Puts back what the file held when it was last opened or saved.".into(),
            None => "Puts back what the camera wrote here, as the file was first opened or read.".into(),
        }
    }

    /// Resolve settings registered for `slot`, falling back to `(id, None)` for per-element edits on un-indexed arrays.
    fn at_for<'a>(at: &'a std::collections::HashMap<Slot, Vec<usize>>, slot: &Slot) -> Option<&'a Vec<usize>> {
        at.get(slot).or_else(|| slot.1.and_then(|_| at.get(&(slot.0, None))))
    }

    /// The first lock (`locked_why`) of a setting living in `slot` of set `section`, `at` holding each slot's settings.
    fn lock_at(&self, section: usize, slot: Slot, at: &std::collections::HashMap<Slot, Vec<usize>>) -> Option<String> {
        let s = Self::at_for(at, &slot)?.iter().map(|&i| &self.schema.settings[i]).find(|s| kept_in(s, section) && self.locked(s, section))?;
        self.locked_why(s, section).map(|(w, _)| w)
    }

    /// The first lock (`locked_why`) of a setting living in `slot` of set `section` (single-slot UI lookup).
    #[cfg(test)]
    pub(crate) fn slot_locked_why(&self, section: usize, slot: Slot) -> Option<String> {
        let s = self.schema.settings.iter().find(|s| s.slot() == slot && kept_in(s, section) && self.locked(s, section))?;
        self.locked_why(s, section).map(|(w, _)| w)
    }

    /// Whether `Activate` setting `slot` in set `section` to `unlock` would be refused (in UI or dispatch), and why.
    pub(crate) fn activate_blocked_why(&self, section: usize, slot: Slot, unlock: i64) -> Option<String> {
        if !self.editable() {
            return Some(self.view_only_why(true));
        }
        let doc = self.doc.as_ref()?;
        let unlock_edits = self.expert_unlock_edits();
        let mode_copies = self.expert_mode_copies();
        let tech_details = self.expert_tech_details();
        let flags = (unlock_edits as u8) | ((mode_copies as u8) << 1) | ((tech_details as u8) << 2) | ((self.allow_raw_edits as u8) << 3);
        let cache_key: crate::ActivateCacheKey = (self.schema_gen, self.schema.settings.len(), doc.opened, doc.rev, flags);
        if let Some((ref k, ref map)) = *self.caches.activate_cache.borrow() {
            if *k == cache_key {
                if let Some(hit) = map.get(&(section, slot, unlock)) {
                    return hit.clone();
                }
            }
        }
        let out = self.activate_blocked_why_uncached(doc, section, slot, unlock);
        let mut cache = self.caches.activate_cache.borrow_mut();
        if cache.as_ref().is_none_or(|(k, _)| *k != cache_key) {
            *cache = Some((cache_key, Default::default()));
        }
        if let Some((_, map)) = cache.as_mut() {
            map.insert((section, slot, unlock), out.clone());
        }
        out
    }

    fn activate_blocked_why_uncached(
        &self,
        doc: &Doc,
        section: usize,
        slot: Slot,
        unlock: i64,
    ) -> Option<String> {
        let unlock_edits = self.expert_unlock_edits();
        let mode_copies = self.expert_mode_copies();
        let tech_details = self.expert_tech_details();
        let at_rc = self.slot_map_rc();
        let at = &*at_rc;
        let at_slot: Vec<&Setting> = at.get(&slot).into_iter().flatten().map(|&i| &self.schema.settings[i]).filter(|s| kept_in(s, section)).collect();
        if at_slot.is_empty() {
            if !unlock_edits {
                return Some("View only outside Expert mode: this blocker record is not mapped here.".to_string());
            }
            if doc.value(section, slot).is_none() {
                return Some("This record is not present in this set.".to_string());
            }
            return None;
        }
        if at_slot.iter().any(|s| !self.shape_ok_in(s, section)) {
            return Some("Its record in this file does not have the shape it was mapped with, so the editor cannot change it.".to_string());
        }
        let cur = doc.value(section, slot);
        if cur != Some(unlock) {
            for s in &at_slot {
                if let Some(why) = self.other_system_words(s, unlock, section) {
                    return Some(format!("Not changed: {why} Choose one of the values offered."));
                }
            }
        }
        let ok = cur.is_some() && at_slot.iter().any(|s| {
            s.text.is_none() && s.scalar && match self.edit_range_in(section, s) {
                Some((lo, hi)) => (lo..=hi).contains(&unlock) && (unlock as i128 - lo as i128).rem_euclid(s.step.unwrap_or(1).max(1) as i128) == 0,
                None => self.offered_values(s, section).iter().any(|(o, _)| *o == unlock) || cur == Some(unlock),
            }
        });
        if !ok {
            return Some("Not a value the blocker setting offers here.".to_string());
        }
        if !unlock_edits && !self.puts_back(section, slot, unlock, at) {
            if let Some(why) = self.lock_at(section, slot, at) {
                return Some(why);
            }
        }
        let rules = self.copy_rules();
        let mut actions = vec![Action::Set(section, slot, unlock)];
        let _left = self.with_twins(&mut actions, at);
        let mut odd_copies = std::collections::HashSet::new();
        let mut why: Option<String> = None;
        if !mode_copies {
            let direct: std::collections::HashSet<(usize, Slot)> = [(section, slot)].into_iter().collect();
            actions = self.expand_copy_actions(actions, doc, CopyExpandCtx { rules: &rules, at, direct: &direct, check_puts_back: true }, &mut odd_copies, &mut why);
            if actions.is_empty() {
                return why;
            }
        }
        let moves = self.limit_moves(&actions);
        if !moves.is_empty() {
            let asked = actions.len();
            actions.extend(moves.iter().map(|m| Action::Set(m.section, self.schema.settings[m.moved].slot(), m.value)));
            let _ = self.with_twins(&mut actions, at);
            if !mode_copies {
                let tail = actions.split_off(asked);
                let direct: std::collections::HashSet<(usize, Slot)> = actions.iter().filter_map(|a| match a {
                    Action::Set(si, sl, _) => Some((*si, *sl)),
                    _ => None,
                }).collect();
                actions.extend(self.expand_copy_actions(tail, doc, CopyExpandCtx { rules: &rules, at, direct: &direct, check_puts_back: false }, &mut odd_copies, &mut why));
                if why.is_some() {
                    return why;
                }
            }
            if let Some((name, lock_why)) = actions[asked..].iter().find_map(|a| {
                let Action::Set(si, sl, _) = a else { return None };
                let s = at.get(sl)?.iter().map(|&i| &self.schema.settings[i]).find(|s| kept_in(s, *si))?;
                let w = if !shape_ok_for(&doc.edited, *si, s) {
                    Some("Its record in this file does not have the shape it was mapped with, so the editor cannot change it.".to_string())
                } else if !unlock_edits {
                    self.lock_at(*si, *sl, at)
                } else {
                    None
                };
                w.map(|w| (s.name.clone(), w))
            }) {
                let m = moves.iter().find(|m| self.schema.settings[m.moved].name == name).unwrap_or(&moves[0]);
                let (moved_s, chosen_s) = (&self.schema.settings[m.moved], &self.schema.settings[m.chosen]);
                let (lower, upper) = if moved_s.at_least.is_some() { (chosen_s, moved_s) } else { (moved_s, chosen_s) };
                return Some(format!("Not changed: the camera keeps {} at or below {}, so {} would have to move to {} too, and {name} cannot be changed here. {lock_why}", lower.name, upper.name, moved_s.name, Self::describe(moved_s, Some(m.value))));
            }
        }
        let direct: std::collections::HashSet<(usize, Slot)> = actions.iter().filter_map(|a| match a {
            Action::Set(si, sl, _) => Some((*si, *sl)),
            _ => None,
        }).collect();
        let modes = self.modes();
        let mut sim = doc.edited.clone();
        let mirrors = self.mirrors_for(&sim);
        let mut watched: Vec<(usize, usize, Option<bool>)> = Vec::new();
        if !mode_copies {
            for a in &actions {
                if let Action::Set(si, (id, _), _) = a {
                    let mode_record = *si == 0 && modes.live.as_ref().is_some_and(|(sl, _)| sl.0 == *id);
                    for (k, r) in rules.iter().enumerate() {
                        let touches = (mode_record && r.main.kept_in(0)) || std::iter::once(&r.main).chain(&r.copies).any(|p| p.slot.0 == *id && p.kept_in(*si));
                        if touches && !watched.iter().any(|w| w.0 == k && w.1 == *si) {
                            watched.push((k, *si, r.keeps(&sim, *si, modes.of(&sim, *si).as_deref())));
                        }
                    }
                }
            }
        }
        for a in actions {
            if let Action::Set(si, (id, index), v) = a {
                let mains: Vec<(usize, usize, Option<i64>)> = rules.iter().enumerate()
                    .filter(|(_, r)| r.main.slot.0 == id && r.main.kept_in(si))
                    .map(|(k, r)| (si, k, sim.sections.get(si).and_then(|s| s.get(r.main.slot.0)).and_then(|r2| r2.get(r.main.slot.1))))
                    .collect();
                if let Some(r) = sim.sections.get_mut(si).and_then(|s| s.get_mut(id)) {
                    if let Err(e) = r.put(index, v) {
                        let details = details(tech_details, &e);
                        return Some(format!("That value does not fit this setting. Pick one of the offered values instead.{details}"));
                    }
                    Self::sync_mirror(&mirrors, &mut sim, si, id, index);
                }
                for (msi, k, old) in mains {
                    let r = &rules[k];
                    let new = sim.sections.get(msi).and_then(|s| s.get(r.main.slot.0)).and_then(|r2| r2.get(r.main.slot.1));
                    let (Some(old), Some(new)) = (old, new) else { continue };
                    if old == new {
                        continue;
                    }
                    let follow: Vec<(Slot, (u16, u16))> = r.in_step(&doc.baseline, msi).filter(|p| !direct.contains(&(msi, p.slot))).map(|p| (p.slot, p.shape)).collect();
                    for (fslot, (size, count)) in follow {
                        let Some(rec) = sim.sections.get_mut(msi).and_then(|s| s.get_mut(fslot.0)) else { continue };
                        if size != 0 && (rec.elem_size != size || rec.count != count) {
                            continue;
                        }
                        if rec.get(fslot.1) != Some(new) && rec.put(fslot.1, new).is_ok() {
                            Self::sync_mirror(&mirrors, &mut sim, msi, fslot.0, fslot.1);
                        }
                    }
                }
            }
        }
        let broken = watched.iter().find(|&&(k, si, before)| {
            let r = &rules[k];
            before == Some(true) && r.keeps(&sim, si, modes.of(&sim, si).as_deref()) == Some(false) && (r.values(&sim, si), modes.of(&sim, si)) != (r.values(&doc.baseline, si), modes.of(&doc.baseline, si))
        });
        if let Some(&(k, si, _)) = broken {
            let mode = modes.of(&sim, si);
            let r = &rules[k];
            let own = r.for_mode(mode.as_deref(), si).map(|p| p.setting);
            let held: Vec<String> = r.copies.iter().filter(|p| p.kept_in(si) && p.value(&sim, si).is_some()).map(|p| self.schema.settings[p.setting].name.clone()).collect();
            let in_step = r.in_step(&doc.baseline, si).any(|p| p.value(&sim, si).is_some());
            let main = &self.schema.settings[r.setting].name;
            let words = match (own, &mode) {
                (Some(c), Some(m)) => {
                    let copy = &self.schema.settings[c].name;
                    let own_in_step = r.in_step(&doc.baseline, si).any(|p| p.setting == c);
                    let todo = if own_in_step {
                        format!("Change or revert {main} or {copy} instead: the two change together.")
                    } else {
                        format!("Expert mode (⚙ Settings > Editing & Compare) changes {main} and {copy} one at a time: give both the same value there.")
                    };
                    format!("Not changed: {}, and in {m} mode the camera always holds {main} at the value of {copy}, so a file where they differ is one no camera writes. {todo}", self.mode_where(si, m))
                }
                _ => {
                    let todo = if in_step { format!("Change {main} instead: the copies in step with it change with it.") } else { format!("Set {main} to a value one of them holds.") };
                    format!("Not changed: {main} would then hold a value none of its copies here holds ({}), and no camera writes a file like that. {todo} Expert mode (⚙ Settings > Editing & Compare) changes them apart.", and_list(&held))
                }
            };
            return Some(words);
        }
        None
    }

    /// Whether setting `v` in `slot` of set `section` only puts a setting living there back where the camera keeps it
    /// (`put_back_value`).
    fn puts_back(&self, section: usize, slot: Slot, v: i64, at: &std::collections::HashMap<Slot, Vec<usize>>) -> bool {
        Self::at_for(at, &slot).into_iter().flatten().map(|&i| &self.schema.settings[i]).any(|s| kept_in(s, section) && self.put_back_value(s, section) == Some(v))
    }

    /// The rule of the setting at index `i` among the definition's settings (`CopyRule`), with the places of the copies
    /// it names.
    fn copy_rule(&self, i: usize) -> CopyRule {
        let place = |i: usize| {
            let s = &self.schema.settings[i];
            CopyPlace { setting: i, slot: s.slot(), kept: (s.area == "global", s.in_sets), shape: (s.size, s.count), copy_for: s.copy_for.clone() }
        };
        let copies = self.schema.settings[i].copies.iter().filter_map(|k| self.index_of_key(k)).map(place).collect();
        CopyRule { setting: i, main: place(i), copies }
    }

    /// The definition's copies (`Setting::copies`): each setting that has some, with the places of those it names.
    fn copy_rules(&self) -> Vec<CopyRule> {
        (0..self.schema.settings.len()).filter(|&i| !self.schema.settings[i].copies.is_empty()).map(|i| self.copy_rule(i)).collect()
    }

    /// The record still has the shape it had when the setting was mapped.
    pub(crate) fn shape_ok(&self, s: &Setting) -> bool {
        self.shape_ok_in(s, self.target)
    }

    pub(crate) fn shape_ok_in(&self, s: &Setting, target: usize) -> bool {
        if s.size == 0 {
            return true;
        }
        let Some(doc) = &self.doc else { return false };
        shape_ok_for(&doc.edited, target, s)
    }

    /// After a write to record `id` of section `sec` (a 16-bit field at a byte offset, or the whole record with
    /// `index` None): the same in the copies the definition's mirrors name (`camera.mirrors`), those this file holds
    /// in the shape they need (`Mirror::stride_in`).
    fn sync_mirror(mirrors: &[(camset_editor::schema::Mirror, usize)], edited: &mut CamSet, sec: usize, id: u16, index: Option<u16>) {
        for (m, stride) in mirrors {
            match index {
                Some(i) if i & camset::FIELD != 0 => m.sync_bytes(edited, sec, id, (i & !camset::FIELD) as usize, 2, *stride),
                Some(i) => {
                    if let Some(es) = edited.sections.get(sec).and_then(|s| s.get(id)).map(|r| r.elem_size as usize).filter(|&es| es > 0) {
                        m.sync_bytes(edited, sec, id, (i as usize) * es, es, *stride);
                    }
                }
                None => m.sync_record(edited, sec, id, *stride),
            }
        }
    }

    /// The definition's mirrors that `c` holds in the shape they need, with their element size.
    fn mirrors_for(&self, c: &CamSet) -> Vec<(camset_editor::schema::Mirror, usize)> {
        self.schema.camera.mirrors.iter().filter_map(|m| m.stride_in(c).map(|s| (m.clone(), s))).collect()
    }

    /// What the status line adds when a file does not hold a mirror's records as the definition says: those copies
    /// are not kept in step for it.
    pub(crate) fn mirror_note(&self, c: &CamSet) -> String {
        self.schema.camera.mirrors.iter().filter(|m| m.stride_in(c).is_none())
            .map(|m| format!(" {} is not kept in step with its copy for this file: its records are not shaped as the definition says.",
                if m.what.is_empty() { format!("Record 0x{:04x}", m.live_record) } else { m.what.clone() }))
            .collect()
    }

    /// The settings named `name`, by index among the definition's settings: where to look for a setting's twins
    /// (`Setting::twin_of`, which share its name).
    fn by_name(&self) -> std::collections::HashMap<&str, Vec<usize>> {
        let mut m: std::collections::HashMap<&str, Vec<usize>> = Default::default();
        for (i, s) in self.schema.settings.iter().enumerate() {
            m.entry(s.name.as_str()).or_default().push(i);
        }
        m
    }

    /// `actions`, with the same change made to every other record of a setting kept in several records
    /// (`Setting::twin_of`) that the step does not change by its own action: for a Set the value of the same name
    /// (`Setting::twin_value`), for a Revert its Revert. A Set that leaves its record as it is changes nothing anywhere,
    /// and a record of another shape than mapped takes nothing. `at` holds each slot's settings. Returns what the status
    /// says of the records left as they were for having no value of that name (`twins_left_words`).
    fn with_twins(&self, actions: &mut Vec<Action>, at: &std::collections::HashMap<Slot, Vec<usize>>) -> Vec<String> {
        let Some(d) = &self.doc else { return Vec::new() };
        let st = &self.schema.settings;
        let by_name = self.by_name();
        let mut direct: std::collections::HashSet<(usize, Slot)> = actions.iter().filter_map(|a| match a {
            Action::Set(si, slot, _) | Action::Revert(si, slot) => Some((*si, *slot)),
            _ => None,
        }).collect();
        let (mut more, mut left) = (Vec::new(), Vec::new());
        for a in actions.iter() {
            let (si, slot, v) = match a {
                Action::Set(si, slot, v) if d.value(*si, *slot) != Some(*v) => (*si, *slot, Some(*v)),
                Action::Revert(si, slot) => (*si, *slot, None),
                _ => continue,
            };
            for s in at.get(&slot).into_iter().flatten().map(|&i| &st[i]).filter(|s| kept_in(s, si)) {
                let twins: Vec<&Setting> = by_name.get(s.name.as_str()).into_iter().flatten().map(|&j| &st[j]).filter(|t| kept_in(t, si) && s.twin_of(t)).collect();
                let mut lacking = Vec::new();
                for t in &twins {
                    // a record this step changes by its own action, or for another of the row, keeps that change
                    if !direct.insert((si, t.slot())) || !shape_ok_for(&d.edited, si, t) {
                        continue;
                    }
                    match v {
                        None => more.push(Action::Revert(si, t.slot())),
                        Some(v) => match s.twin_value(v, t) {
                            Some(tv) => more.push(Action::Set(si, t.slot(), tv)),
                            None => lacking.push(*t),
                        },
                    }
                }
                if let (Some(v), false) = (v, lacking.is_empty()) {
                    left.push(self.twins_left_words(s, v, &lacking, twins.len() + 1, si));
                }
            }
        }
        actions.extend(more);
        left
    }

    /// What the status line and the page say when setting `s` to `v` in set `section` leaves `left`, other records of
    /// its setting (`Setting::twin_of`; `n` records in all), as they were, having no value of that name
    /// (`Setting::twin_value`): the editor does not guess theirs, and the save and write windows list it.
    pub(crate) fn twins_left_words(&self, s: &Setting, v: i64, left: &[&Setting], n: usize, section: usize) -> String {
        let label = Self::describe(s, Some(v));
        let held = |t: &Setting| Self::describe(t, self.doc.as_ref().and_then(|d| d.value(section, t.slot())));
        let which = match left {
            [t] if n == 2 => format!("the other has no \u{201c}{label}\u{201d}, so it was left at {}", held(t)),
            [t] => format!("one of the others has no \u{201c}{label}\u{201d}, so it was left at {}", held(t)),
            _ => format!("{} of the others have no \u{201c}{label}\u{201d}, so they were left as they were", left.len()),
        };
        format!("{}: the camera keeps this setting in {n} places in this file, and {which}. No camera was seen to write them apart like this, so the Before saving and Write windows list it; Revert puts them back together.", s.name)
    }

    /// `twins_left_words` for setting `s` set to `v` in set `section`, when another record of it (`Setting::twin_of`)
    /// has no value of that name; None when every one has.
    pub(crate) fn twins_left(&self, s: &Setting, v: i64, section: usize) -> Option<String> {
        let twins: Vec<&Setting> = self.schema.settings.iter().filter(|t| kept_in(t, section) && s.twin_of(t)).collect();
        let left: Vec<&Setting> = twins.iter().copied().filter(|t| s.twin_value(v, t).is_none()).collect();
        (!left.is_empty()).then(|| self.twins_left_words(s, v, &left, twins.len() + 1, section))
    }

    /// Every setting kept in several records (`Setting::twin_of`) whose records file A holds, in a set, at values that
    /// differ from the file as first opened or read (`Doc::baseline`) and do not name one value (`Setting::twin_value`,
    /// from its first record): an edit changed one and left another that had no value of that name (`with_twins`). What
    /// the save and write windows list (`judge`): the set, and the records by index among the definition's settings,
    /// in the definition's order (the row's control first).
    pub(crate) fn linked_apart(&self) -> Vec<(usize, Vec<usize>)> {
        let Some(d) = &self.doc else { return Vec::new() };
        let st = &self.schema.settings;
        let by_name = self.by_name();
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for (i, s) in st.iter().enumerate() {
            if seen.contains(&i) {
                continue;
            }
            let row: Vec<usize> = std::iter::once(i).chain(by_name.get(s.name.as_str()).into_iter().flatten().copied().filter(|&j| s.twin_of(&st[j]))).collect();
            if row.len() < 2 {
                continue;
            }
            seen.extend(row.iter().copied());
            for si in 0..d.edited.sections.len() {
                let here: Vec<(usize, i64)> = row.iter().copied().filter(|&j| kept_in(&st[j], si) && shape_ok_for(&d.edited, si, &st[j]))
                    .filter_map(|j| d.value(si, st[j].slot()).map(|v| (j, v))).collect();
                let Some(&(lead, lv)) = here.first() else { continue };
                let edited = here.iter().any(|&(j, v)| d.baseline_value(si, st[j].slot()) != Some(v));
                if edited && here[1..].iter().any(|&(j, v)| st[lead].twin_value(lv, &st[j]) != Some(v)) {
                    out.push((si, here.iter().map(|&(j, _)| j).collect()));
                }
            }
        }
        out
    }

    /// Make the changes the views asked for on this frame, as one undo step, keeping the copies the camera keeps of a
    /// value (`Setting::copies`), two limits it keeps in order (`limit_moves`) and the definition's mirrors as the
    /// camera keeps them. Returns why nothing was changed, when the changes were refused (the status line says it too):
    /// outside Expert mode, a value for a view-only setting (`locked_why`), or a step that would leave a setting at a
    /// value none of its copies holds (`CopyRule::holds`); a step that would move a limit that cannot be changed.
    pub(crate) fn apply(&mut self, mut actions: Vec<Action>) -> Option<String> {
        self.copy_txn.limits_moved = Default::default();
        if let Some(pos) = actions.iter().position(|a| matches!(a, Action::ShowInMap(_))) {
            if let Action::ShowInMap(id) = actions.remove(pos) {
                self.view = View::Records;
                self.search = format!("0x{id:04x}");
                self.mode = Mode::Edit;
            }
        }
        if !actions.iter().any(|a| matches!(a, Action::For(_, _))) {
            return self.apply_one(actions);
        }
        let skipped = self.copy_txn.copy_skipped.replace(Left::default());
        let shown = self.copy_txn.copy_shown.take();
        self.copy_txn.mymenu_staged.take();
        let copied = self.copy_txn.rows_copied.replace(None);
        let rows_set = self.copy_txn.rows_set.take();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for act in actions {
            match act {
                Action::For(Src::A, inner) => a.push(*inner),
                Action::For(Src::B, inner) => b.push(*inner),
                Action::For(Src::Base, _) => {}
                other => match self.undo_src {
                    Src::B => b.push(other),
                    _ => a.push(other),
                },
            }
        }
        let restore_batch = |app: &mut App, s: Left, cp: Option<Option<usize>>, rs: &[(usize, Slot)]| {
            app.copy_txn.copy_skipped.set(s);
            *app.copy_txn.copy_shown.borrow_mut() = shown.clone();
            app.copy_txn.rows_copied.set(cp);
            *app.copy_txn.rows_set.borrow_mut() = rs.to_vec();
        };
        let mut err = None;
        let a_empty = a.is_empty();
        if !a_empty {
            restore_batch(self, skipped, copied, &rows_set);
            err = self.apply_one(a);
        }
        if !b.is_empty() {
            let skipped_b = if a_empty { skipped } else { Left::default() };
            restore_batch(self, skipped_b, copied, &rows_set);
            let err_b = self.with_active_src(Src::B, |app| app.apply_one(b));
            if err.is_none() { err = err_b; }
        }
        if err.is_none() && self.status.is_empty() && skipped.total() > 0 {
            self.status = self.with_left(&self.status, skipped);
        }
        err
    }

}

struct CopyExpandCtx<'a> {
    rules: &'a [CopyRule],
    at: &'a std::collections::HashMap<Slot, Vec<usize>>,
    direct: &'a std::collections::HashSet<(usize, Slot)>,
    check_puts_back: bool,
}


mod apply;
pub(crate) use apply::*;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::copies_tests;

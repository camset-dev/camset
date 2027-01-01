//! Compare: files A, B and a three-way base, their columns, and how a row stands between them; copying values into
//! file A. The view itself is in `compare_view`.

use crate::*;

/// Which file a compare column comes from: A, B, or the immutable three-way base.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Src {
    A,
    B,
    Base,
}

impl Src {
    pub(crate) fn letter(self) -> &'static str {
        match self { Src::A => "A", Src::B => "B", Src::Base => "Base" }
    }
    pub(crate) fn label(self) -> &'static str {
        match self { Src::A => "file A", Src::B => "file B", Src::Base => "the base file" }
    }
    /// The file's colour in the window, for the theme in use: file A in the strongest text colour.
    pub(crate) fn tone(self, v: &egui::Visuals) -> Color32 {
        match self { Src::A => v.strong_text_color(), Src::B => tone::file_b(v), Src::Base => tone::file_base(v) }
    }
}

/// A column in the compare view: a section (0 = live, 1.. = memory sets) of one of the files, optionally pinned
/// to a camera menu / shooting mode (`mode: Some(menu_idx)`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Col {
    pub(crate) src: Src,
    pub(crate) section: usize,
    pub(crate) mode: Option<usize>,
}

impl Col {
    pub(crate) fn a(section: usize) -> Col { Col { src: Src::A, section, mode: None } }
    pub(crate) fn b(section: usize) -> Col { Col { src: Src::B, section, mode: None } }
    pub(crate) fn base(section: usize) -> Col { Col { src: Src::Base, section, mode: None } }
    pub(crate) fn with_mode(src: Src, section: usize, mode: Option<usize>) -> Col { Col { src, section, mode } }
    /// Whether this column can be edited (A or B; Base is read-only).
    pub(crate) fn editable(self) -> bool { matches!(self.src, Src::A | Src::B) }
}

/// Compare's "Open in Edit": where it put Edit (the page, group and setting shown, and the set edited) and the
/// Compare row it came from (the Menu entry or tab it is under, setting key). Edit offers "← Back to Compare" while it
/// still shows that setting.
pub(crate) struct FromCompare {
    pub(crate) view: View,
    pub(crate) group: Option<String>,
    pub(crate) item: Option<String>,
    pub(crate) target: usize,
    pub(crate) row: (String, String),
}

/// How a row stands in a three-way compare (Base against A and B).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Three {
    Same,
    AOnly,
    BOnly,
    Both,
    Conflict,
}

impl Three {
    /// The tag in the 3-way column and its hover (its colour: `tone`).
    pub(crate) fn tag(self) -> (&'static str, &'static str) {
        match self {
            Three::Same => ("", "Same in all three"),
            Three::AOnly => ("A", "Changed in A only (B still has the base value)"),
            Three::BOnly => ("B", "Changed in B only (A still has the base value): mergeable into A"),
            Three::Both => ("A=B", "A and B made the same change"),
            Three::Conflict => ("!", "Conflict: A and B changed it differently"),
        }
    }
    /// The tag's colour in the window, for the theme in use.
    pub(crate) fn tone(self, v: &egui::Visuals) -> Color32 {
        match self {
            Three::Same => Color32::TRANSPARENT,
            Three::AOnly => v.strong_text_color(),
            Three::BOnly => tone::file_b(v),
            Three::Both => tone::ok(v),
            Three::Conflict => tone::bad(v),
        }
    }
}

/// Three-way row filter.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThreeFilter {
    All,
    AOnly,
    BOnly,
    Both,
    Conflicts,
}

impl ThreeFilter {
    pub(crate) fn label(self) -> &'static str {
        match self { ThreeFilter::All => "All rows", ThreeFilter::AOnly => "Changed in A", ThreeFilter::BOnly => "Changed in B", ThreeFilter::Both => "Same change", ThreeFilter::Conflicts => "Conflicts" }
    }
    pub(crate) fn keeps(self, c: Three) -> bool {
        match self {
            ThreeFilter::All => true,
            ThreeFilter::AOnly => c == Three::AOnly,
            ThreeFilter::BOnly => c == Three::BOnly,
            ThreeFilter::Both => c == Three::Both,
            ThreeFilter::Conflicts => c == Three::Conflict,
        }
    }
}

/// Compare row filter: show all rows, only differing rows, or only matching rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DiffFilter {
    All,
    Diffs,
    Same,
}

impl DiffFilter {
    pub(crate) fn keeps(self, differs: bool) -> bool {
        match self {
            DiffFilter::All => true,
            DiffFilter::Diffs => differs,
            DiffFilter::Same => !differs,
        }
    }

    pub(crate) fn parse(s: &str) -> Option<Self> {
        match s {
            "all" => Some(DiffFilter::All),
            "diff" | "diffs" => Some(DiffFilter::Diffs),
            "same" => Some(DiffFilter::Same),
            _ => None,
        }
    }
}

/// What the minimap shows for one row of the compare matrix.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RowMark {
    Same,
    Differs,
    Edited,
    Conflict,
}

/// One compare row in each column shown (`App::row_info`): its value, whether the column stores the setting at
/// all, whether it is your edit; and the row's standing.
#[derive(Clone)]
pub(crate) struct RowInfo {
    pub(crate) vals: Vec<Option<i64>>,
    pub(crate) stored: Vec<bool>,
    pub(crate) edited: Vec<bool>,
    pub(crate) col_differs: Vec<bool>,
    /// The row's baseline: the first column that keeps its setting (the first column, but for a setting only the
    /// memories keep with the live settings first, which hold none of it). None where no column keeps it.
    pub(crate) base: Option<usize>,
    /// A column after the baseline that keeps the setting holds another value than the baseline.
    pub(crate) differs: bool,
    pub(crate) class: Option<Three>,
    pub(crate) mark: RowMark,
}

impl RowInfo {
    /// Whether column `i` keeps the setting and holds another value than the row's baseline (`base`).
    pub(crate) fn differs_at(&self, i: usize) -> bool {
        self.stored[i] && self.base.is_some_and(|b| b != i) && self.col_differs[i]
    }
}

/// A row of the compare matrix: (the Menu entry or tab it is under, group, the linked settings that store it).
pub(crate) type Row = (String, String, Vec<Setting>);

/// What a list of compare rows was worked out from: the camera definition (its generation), the search in
/// lower case, the camera's menu (None: as before menus), the Menu entry, Expert mode, whether the rows are laid out as
/// on the camera (which records a row holds, `same_row`), and whether they hold the records a Main tile shows that the
/// live settings' rows leave out (`tile_records`: Compare's do, `matrix_rows_for`'s do not), and under a search what
/// they depend on in the files (`rows_files_key`), and whether they hold the settings only the memories keep
/// (`lists_memory_settings`), the shooting mode the open file was saved in (`compare_saved_mode`), and optional
/// unified mode-union spec (`mode_cols, all_mem, has_mem`).
pub(crate) type RowsKey = (
    u64,
    String,
    Option<String>,
    BarKey,
    (bool, bool),
    bool,
    bool,
    Vec<i64>,
    bool,
    Option<String>,
    Option<(Vec<String>, bool, bool)>,
    u64,
);

/// How many lists of compare rows are kept: every entry of the Menu in the menu shown, each menu's whole list for its
/// button's count, and a few the web page asks for.
const ROWS_KEPT: usize = 48;

impl App {
    /// Columns kept to the present sections a file holds and valid menu indices, without doubles.
    pub(crate) fn fit_cols(&mut self, n: usize) {
        let n_menus = self.schema.camera.menu_list().len();
        let mut old_cols = std::mem::take(&mut self.cols);
        for col in &mut old_cols {
            if let Some(cs) = self.set_for(col.src) {
                col.section = cs.clamp_target(col.section);
            } else {
                col.section = col.section.min(n.saturating_sub(1));
            }
            if let Some(mi) = col.mode {
                if n_menus < 2 || mi >= n_menus {
                    col.mode = None;
                }
            }
        }
        let mut seen: Vec<Col> = Vec::new();
        old_cols.retain(|c| if seen.contains(c) { false } else { seen.push(*c); true });
        self.cols = old_cols;
    }

    /// Why file `c` cannot be compared with file A (or B, if only B is open), as file B or as the base (`what` names
    /// it): Compare reads it with the open definition, record by record, and transfers values between files of the
    /// same camera model. One of another firmware of that model is compared, with a line saying what that means
    /// (`firmware_note`). What it is and why, in plain words; None when it may be compared, or no file is open.
    pub(crate) fn compare_refusal(&self, c: &CamSet, what: &str) -> Option<String> {
        let (other, other_name) = if let Some(d) = &self.doc {
            (&d.edited, "file A")
        } else if let Some(d) = &self.compare {
            (&d.edited, "file B")
        } else if let Some((_, b)) = &self.base {
            (b, "the base file")
        } else {
            return None;
        };
        (c.model() != other.model()).then(|| format!("Not compared: {what} is from a {} (firmware {}) and {other_name} from a {}. The editor compares files of one camera model only: it reads both with file A's camera definition, and another model keeps other settings in the same places.", c.model(), c.firmware(), other.model()))
    }

    /// The line Compare shows, window and page, while file B or the base is from the same camera as file A but keeps
    /// its settings as another firmware does (another `CamSet::layout_signature`): which firmware, and what that means,
    /// in the words the Edit anyway window uses (a firmware update can move settings; the settings that sit where the
    /// editor expects them). It is compared, and copies take only those settings (`copy_row` leaves the others alone).
    /// None when every file open is laid out as file A.
    pub(crate) fn firmware_note(&self) -> Option<String> {
        let d = self.doc.as_ref()?;
        let a = &d.edited;
        let mut who = Vec::new();
        for (src, name) in [(Src::B, "File B"), (Src::Base, "The base file")] {
            let Some(c) = self.set_for(src).filter(|c| c.model() == a.model() && c.layout_signature() != d.signature) else { continue };
            who.push(if c.firmware() != a.firmware() {
                format!("{name} is from firmware {} of this camera, file A from firmware {}.", c.firmware(), a.firmware())
            } else {
                format!("{name} keeps its settings in other places than file A, though both say firmware {}.", a.firmware())
            });
        }
        (!who.is_empty()).then(|| format!("{} A firmware update can move settings: the editor reads both files the way file A's firmware keeps them, so a setting the other firmware keeps elsewhere can show a wrong value here, and only the settings that sit where the editor expects them in both files are copied across.", who.join(" ")))
    }

    /// After file A changed (another file opened or read, the sample, a recovery): file B and the base close where they
    /// are of another model (`compare_refusal`), and the status says why; one of another firmware stays, and the status
    /// says what that means (`firmware_note`), as Compare's line does.
    pub(crate) fn close_unlike_compare(&mut self) {
        if let Some(why) = self.compare.as_ref().and_then(|d| self.compare_refusal(&d.edited, "file B")) {
            self.compare = None;
            self.drop_history_for(Src::B);
            self.clear_doc_transients(Src::B);
            self.status = format!("{} {why}", self.status).trim_start().to_string();
        }
        if let Some(why) = self.base.as_ref().and_then(|(_, c)| self.compare_refusal(c, "the base file")) {
            self.base = None;
            self.cmp_mem.three_filter = ThreeFilter::All;
            self.cmp_mem.diff_cursor = None;
            self.cmp_mem.cmp_col = 0;
            self.cmp_mem.cmp_head = None;
            self.cmp_mem.cmp_kept = None;
            self.status = format!("{} {why}", self.status).trim_start().to_string();
        }
        if let Some(note) = self.firmware_note() {
            self.status = format!("{} {note}", self.status).trim_start().to_string();
        }
        self.prune_cols();
    }

    /// Run `f` with `src` mapped to `self.doc` and `self.undo_src = src`. Do not call `remember_session` or
    /// `close_unlike_compare` inside `f`, since A and B are swapped for its duration.
    pub(crate) fn with_active_src<R>(&mut self, src: Src, f: impl FnOnce(&mut Self) -> R) -> R {
        if src != Src::B {
            let prev = std::mem::replace(&mut self.undo_src, src);
            let out = f(self);
            self.undo_src = prev;
            return out;
        }
        std::mem::swap(&mut self.doc, &mut self.compare);
        let prev = std::mem::replace(&mut self.undo_src, Src::B);
        let out = f(self);
        self.undo_src = prev;
        std::mem::swap(&mut self.doc, &mut self.compare);
        out
    }

    pub(crate) fn doc_for(&self, src: Src) -> Option<&Doc> {
        match src {
            Src::A => self.doc.as_ref(),
            Src::B => self.compare.as_ref(),
            Src::Base => None,
        }
    }

    pub(crate) fn doc_for_mut(&mut self, src: Src) -> Option<&mut Doc> {
        match src {
            Src::A => self.doc.as_mut(),
            Src::B => self.compare.as_mut(),
            Src::Base => None,
        }
    }

    pub(crate) fn primary_doc(&self) -> Option<&Doc> {
        self.doc.as_ref().or(self.compare.as_ref())
    }

    pub(crate) fn doc_editable(&self, d: &Doc) -> bool {
        d.edited.checksums_ok() && ((d.unchecked_ok && d.edited.model() == self.schema.model) || self.layout_checked(d))
    }

    pub(crate) fn editable_src(&self, src: Src) -> bool {
        self.doc_for(src).is_some_and(|d| self.doc_editable(d))
    }

    pub(crate) fn n_sections_for(&self, src: Src) -> usize {
        self.set_for(src).map_or(1, |c| c.sections.len().max(1))
    }

    pub(crate) fn shape_ok_for_src(&self, s: &Setting, section: usize, src: Src) -> bool {
        self.set_for(src).is_some_and(|c| shape_ok_for(c, section, s))
    }

    pub(crate) fn unsaved_for(&self, src: Src) -> usize {
        self.doc_for(src).map_or(0, Doc::unsaved)
    }

    pub(crate) fn total_unsaved(&self) -> usize {
        self.unsaved_for(Src::A) + self.unsaved_for(Src::B)
    }

    pub(crate) fn drop_history_for(&mut self, src: Src) {
        self.undo.retain(|e| e.src != src);
        self.redo.retain(|e| e.src != src);
        if self.copy_txn.last_edit.as_ref().is_some_and(|(s, _, _)| *s == src) {
            self.copy_txn.last_edit = None;
        }
        self.caches.history_cache.borrow_mut().clear();
    }

    pub(crate) fn open_compare(&mut self, path: PathBuf) {
        self.guard(Replace::OpenB(path));
    }

    pub(crate) fn open_compare_now(&mut self, path: PathBuf) -> Result<(), String> {
        self.open_compare_with_source(path, Source::Disk)
    }

    pub(crate) fn open_compare_with_source(&mut self, path: PathBuf, source: Source) -> Result<(), String> {
        let bytes = match camset_editor::schema::read_bytes_bounded(&path, camset_editor::schema::MAX_DAT_BYTES) {
            Ok(b) => b,
            Err(e) => {
                let err = LoadError::Io(e);
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let words = format!("{name}: {}", self.load_words(&path, &err));
                self.status = words.clone();
                return Err(words);
            }
        };
        if camset_editor::ftpset::is_case_file(&bytes) {
            let msg = "FTP transfer settings files (FTPSET*.DAT) open in Edit mode (File > Open), not as File B in Compare.";
            self.status = msg.into();
            return Err(msg.into());
        }
        let read = self.defs.open(&bytes, false).map(|o| (bytes, o)).map_err(LoadError::Parse);
        match read {
            Ok((bytes, o)) => {
                Self::keep_original(&path, &bytes);
                let c = o.set;
                if let Some(why) = self.compare_refusal(&c, "file B") {
                    self.status = why.clone();
                    return Err(why);
                }
                if self.doc.is_none() {
                    self.adopt(o.def);
                }
                let attach = matches!(source, Source::Disk);
                let (c, presets) = self.prepare_opened_camset(&path, c, attach);
                self.status = format!("Comparing with {} (saved {})", path.display(), self.stamp_words(&c.timestamp()));
                if !presets.is_empty() {
                    self.status += &format!(" ({} card preset{} attached)", presets.len(), if presets.len() == 1 { "" } else { "s" });
                }
                self.prefs.remember(&path);
                let mut doc = Doc::for_compare(path, c);
                doc.presets = presets;
                doc.source = source;
                doc.how = o.how;
                self.drop_history_for(Src::B);
                self.clear_doc_transients(Src::B);
                self.compare = Some(doc);
                if let Some(a) = &self.doc {
                    self.target = a.edited.clamp_target(self.target);
                } else if let Some(b) = &self.compare {
                    self.target = b.edited.clamp_target(self.target);
                }
                let mut cols = Vec::new();
                if let Some((_, base_cs)) = &self.base {
                    cols.push(Col::base(base_cs.clamp_target(self.target)));
                }
                if let Some(a) = &self.doc {
                    cols.push(Col::a(a.edited.clamp_target(self.target)));
                }
                if let Some(b) = &self.compare {
                    cols.push(Col::b(b.edited.clamp_target(self.target)));
                }
                self.cols = cols;
                self.cmp_mem.matrix_only_diff = self.prefs.matrix_only_diff;
                self.cmp_mem.matrix_only_same = false;
                self.mode = Mode::Compare;
                self.cmp_mem.diff_cursor = None;
        self.cmp_mem.cmp_head = None;
                // another firmware of the same camera: what that means, as Compare's line says it
                if let Some(note) = self.firmware_note() {
                    self.status = format!("{}. {note}", self.status);
                }
                self.remember_session();
                self.prompt_unlock_if_needed(Src::B);
                Ok(())
            }
            Err(e) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let words = format!("{name}: {}", self.load_words(&path, &e));
                self.status = words.clone();
                Err(words)
            }
        }
    }

    /// Three-way compare: open the file A and B both started from. It becomes the baseline column.
    pub(crate) fn open_base(&mut self, path: PathBuf) {
        match self.load(&path) {
            Ok(c) => {
                if let Some(why) = self.compare_refusal(&c, "the base file") {
                    self.status = why;
                    return;
                }
                let (c, _) = self.prepare_opened_camset(&path, c, false);
                self.status = format!("Three-way compare against base {} (saved {})", path.display(), self.stamp_words(&c.timestamp()));
                self.prefs.remember(&path);
                let base_sec = c.clamp_target(self.cols.first().map(|col| col.section).unwrap_or(self.target));
                self.base = Some((path, c));
                self.cols.retain(|c| c.src != Src::Base);
                self.cols.insert(0, Col::base(base_sec));
                if let Some(a) = &self.doc {
                    if !self.cols.iter().any(|c| c.src == Src::A) {
                        self.cols.push(Col::a(a.edited.clamp_target(base_sec)));
                    }
                }
                if let Some(b) = &self.compare {
                    if !self.cols.iter().any(|c| c.src == Src::B) {
                        self.cols.push(Col::b(b.edited.clamp_target(base_sec)));
                    }
                }
                self.cmp_mem.matrix_only_diff = self.prefs.matrix_only_diff;
                self.cmp_mem.matrix_only_same = false;
                self.mode = Mode::Compare;
                self.cmp_mem.compare_records = false;
                self.cmp_mem.diff_cursor = None;
        self.cmp_mem.cmp_head = None;
                if let Some(note) = self.firmware_note() {
                    self.status = format!("{}. {note}", self.status);
                }
                self.remember_session();
            }
            Err(e) => self.status = e,
        }
    }

    pub(crate) fn close_base(&mut self) {
        self.base = None;
        self.cols.retain(|c| c.src != Src::Base);
        self.cmp_mem.three_filter = ThreeFilter::All;
        self.remember_session();
    }

    /// The settings file behind a column's source, if that file is open.
    pub(crate) fn set_for(&self, src: Src) -> Option<&CamSet> {
        match src {
            Src::A => self.doc.as_ref().map(|d| &d.edited),
            Src::B => self.compare.as_ref().map(|d| &d.edited),
            Src::Base => self.base.as_ref().map(|(_, c)| c),
        }
    }

    pub(crate) fn file_name_of(&self, src: Src) -> String {
        let p = match src {
            Src::A => self.doc.as_ref().map(|d| d.path.clone()),
            Src::B => self.compare.as_ref().map(|d| d.path.clone()),
            Src::Base => self.base.as_ref().map(|(p, _)| p.clone()),
        };
        p.map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string()).unwrap_or_default()
    }

    /// Short, user-safe display label for `src`: filename alone when distinct, or with a concise
    /// source / parent-folder / save-date tag when two open files share the same filename.
    pub(crate) fn display_name_for(&self, src: Src) -> String {
        let name = self.file_name_of(src);
        if name.is_empty() {
            return name;
        }
        let others: Vec<Src> = [Src::Base, Src::A, Src::B].into_iter()
            .filter(|&s| s != src && self.set_for(s).is_some() && self.file_name_of(s) == name)
            .collect();
        if others.is_empty() {
            return name;
        }
        let source_tag = |s: Src| -> Option<&'static str> {
            match self.doc_for(s)?.source {
                Source::Camera { .. } => Some("from camera"),
                Source::Sample => Some("sample"),
                Source::Disk => None,
            }
        };
        if let Some(tag) = source_tag(src).filter(|t| others.iter().all(|&o| source_tag(o) != Some(*t))) {
            return format!("{name} ({tag})");
        }
        let cam_tag = |s: Src| -> Option<String> {
            match &self.doc_for(s)?.source {
                Source::Camera { camera_name, serial, .. } => {
                    let n = camera_name.trim();
                    let sn = serial.trim();
                    match (n.is_empty(), sn.is_empty()) {
                        (false, false) => Some(format!("{n} · S/N {sn}")),
                        (false, true) => Some(n.to_string()),
                        (true, false) => Some(format!("S/N {sn}")),
                        (true, true) => None,
                    }
                }
                _ => None,
            }
        };
        if let Some(tag) = cam_tag(src).filter(|t| others.iter().all(|&o| cam_tag(o).as_deref() != Some(t.as_str()))) {
            return format!("{name} ({tag})");
        }
        let folder_tag = |s: Src| -> Option<String> {
            let p = match s {
                Src::A => self.doc.as_ref().map(|d| d.path.as_path()),
                Src::B => self.compare.as_ref().map(|d| d.path.as_path()),
                Src::Base => self.base.as_ref().map(|(p, _)| p.as_path()),
            }?;
            p.parent()?.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|d| !d.is_empty())
        };
        if let Some(dir) = folder_tag(src).filter(|d| others.iter().all(|&o| folder_tag(o).as_deref() != Some(d.as_str()))) {
            return format!("{name} ({dir})");
        }
        let ts_tag = |s: Src| -> Option<String> {
            self.set_for(s).map(|c| self.stamp_words(&c.timestamp())).filter(|s| !s.is_empty())
        };
        if let Some(ts) = ts_tag(src).filter(|t| others.iter().all(|&o| ts_tag(o).as_deref() != Some(t.as_str()))) {
            return format!("{name} ({ts})");
        }
        name
    }

    /// Friendly model words for `c` (from matching definition if available, else raw `.DAT` header model).
    pub(crate) fn camset_model_words(&self, c: &CamSet) -> String {
        let m = c.model();
        if m.is_empty() {
            return "Unknown model".to_string();
        }
        if self.schema.model == m {
            self.schema.model_words()
        } else if let Some(s) = self.defs.in_use().find(|s| s.model == m) {
            s.model_words()
        } else {
            m
        }
    }

    /// Firmware version string for `c` (matched definition layout firmware when verified, else raw header).
    pub(crate) fn camset_firmware_words(&self, c: &CamSet, sig: &str) -> String {
        self.schema.checked_layout(c, sig)
            .filter(|_| c.checksums_ok())
            .map(|l| l.firmware.clone())
            .unwrap_or_else(|| c.firmware())
    }

    /// Structured identity of `d`: `(model_words, firmware, camera_name, serial)`.
    /// Body `serial` and `camera_name` are only present for `Source::Camera` (`.DAT` files store no serial).
    pub(crate) fn doc_identity_parts(&self, d: &Doc) -> (String, String, String, String) {
        let model = self.camset_model_words(&d.edited);
        let fw = self.camset_firmware_words(&d.edited, &d.signature);
        let (camera_name, serial) = match &d.source {
            Source::Camera { camera_name, serial, .. } => (camera_name.trim().to_string(), serial.trim().to_string()),
            _ => (String::new(), String::new()),
        };
        (model, fw, camera_name, serial)
    }

    /// Concise model + optional camera nickname + body serial (`S/N ...`), without repeating firmware.
    pub(crate) fn doc_model_and_camera(&self, src: Src) -> Option<String> {
        if let Some(d) = self.doc_for(src) {
            let (model, _, cam_name, serial) = self.doc_identity_parts(d);
            let mut parts = vec![model];
            if !cam_name.is_empty() { parts.push(cam_name); }
            if !serial.is_empty() { parts.push(format!("S/N {serial}")); }
            return Some(parts.join(" · "));
        }
        if src == Src::Base {
            let (_, c) = self.base.as_ref()?;
            return Some(self.camset_model_words(c));
        }
        None
    }

    /// Full concise identity string including firmware (`{model} · fw {fw}[ · {name}][ · S/N {serial}]`).
    pub(crate) fn doc_identity_tag(&self, src: Src) -> Option<String> {
        let (model, fw, cam_name, serial) = if let Some(d) = self.doc_for(src) {
            self.doc_identity_parts(d)
        } else if src == Src::Base {
            let (_, c) = self.base.as_ref()?;
            (self.camset_model_words(c), self.camset_firmware_words(c, &c.layout_signature()), String::new(), String::new())
        } else {
            return None;
        };
        let mut parts = vec![model];
        if !fw.is_empty() { parts.push(format!("fw {fw}")); }
        if !cam_name.is_empty() { parts.push(cam_name); }
        if !serial.is_empty() { parts.push(format!("S/N {serial}")); }
        Some(parts.join(" · "))
    }

    /// Hover tooltip for an open file slot naming path/source, model/firmware, and camera serial (if read live).
    pub(crate) fn doc_identity_tooltip(&self, src: Src) -> String {
        if let Some(d) = self.doc_for(src) {
            let (model, fw, cam_name, serial) = self.doc_identity_parts(d);
            let fw_note = if fw.is_empty() { String::new() } else { format!(" (firmware {fw})") };
            let src_line = match &d.source {
                Source::Camera { link, read_at, .. } => {
                    let who = match (cam_name.is_empty(), serial.is_empty()) {
                        (false, false) => format!("{cam_name} (S/N {serial})"),
                        (false, true) => cam_name,
                        (true, false) => format!("S/N {serial}"),
                        (true, true) => "camera".to_string(),
                    };
                    format!("Read over {link} from {who} at {}", self.stamp_words(read_at))
                }
                Source::Disk => "Opened from disk (Sony .DAT files do not store a camera serial number)".to_string(),
                Source::Sample => "Built-in sample file".to_string(),
            };
            let saved = self.stamp_words(&d.edited.timestamp());
            let mut lines = vec![
                d.path.display().to_string(),
                format!("{model}{fw_note} · saved {saved}"),
                src_line,
            ];
            if let Some((_, how)) = (src == Src::A).then(|| self.definition_words()).flatten() {
                lines.push(how);
            }
            lines.join("\n")
        } else if src == Src::Base {
            if let Some((p, c)) = &self.base {
                let model = self.camset_model_words(c);
                let fw = self.camset_firmware_words(c, &c.layout_signature());
                let fw_note = if fw.is_empty() { String::new() } else { format!(" (firmware {fw})") };
                format!("{}\n{model}{fw_note} · saved {}\nOpened from disk (Sony .DAT files do not store a camera serial number)", p.display(), self.stamp_words(&c.timestamp()))
            } else {
                String::new()
            }
        } else {
            String::new()
        }
    }

    /// Compare header tooltip combining `col_hover(c)` with the column's open file and camera identity.
    pub(crate) fn col_hover_with_doc(&self, c: Col) -> String {
        let base = self.col_hover(c);
        let file = self.display_name_for(c.src);
        let id = self.doc_identity_tag(c.src);
        match (file.is_empty(), id) {
            (false, Some(tag)) => format!("{base}\nFile {}: {file} ({tag})", c.src.letter()),
            (false, None) => format!("{base}\nFile {}: {file}", c.src.letter()),
            (true, Some(tag)) => format!("{base}\n{tag}"),
            (true, None) => base,
        }
    }

    /// Swap File A and File B in place (or promote File B into empty File A), keeping unsaved edits,
    /// undo/redo history, compare columns, and open session state aligned.
    pub(crate) fn swap_a_b(&mut self) -> bool {
        if self.compare.is_none() {
            return false;
        }
        let had_a = self.doc.is_some();
        std::mem::swap(&mut self.doc, &mut self.compare);
        std::mem::swap(&mut self.journal, &mut self.journal_b);
        let flip = |s: Src| match s {
            Src::A => Src::B,
            Src::B => Src::A,
            Src::Base => Src::Base,
        };
        let flip_replace = |r: Replace| match r {
            Replace::Open(p) => Replace::OpenB(p),
            Replace::OpenB(p) => Replace::Open(p),
            Replace::Read => Replace::ReadB,
            Replace::ReadB => Replace::Read,
            Replace::ReadDone { path, text, name, serial, at } => Replace::ReadDoneB { path, text, name, serial, at },
            Replace::ReadDoneB { path, text, name, serial, at } => Replace::ReadDone { path, text, name, serial, at },
            Replace::CloseA => Replace::CloseB,
            Replace::CloseB => Replace::CloseA,
            other => other,
        };
        for e in &mut self.undo {
            e.src = flip(e.src);
        }
        for e in &mut self.redo {
            e.src = flip(e.src);
        }
        for c in &mut self.cols {
            c.src = flip(c.src);
        }
        if let Some((s, _, _)) = &mut self.copy_txn.last_edit {
            *s = flip(*s);
        }
        if let Some((s, ..)) = &mut self.link_ui.on_camera {
            *s = flip(*s);
        }
        if let Some(p) = &mut self.copy_txn.untick_pending {
            p.src = flip(p.src);
        }
        for p in &mut self.copy_txn.untick_more {
            p.src = flip(p.src);
        }
        for s in &mut self.save_queue {
            *s = flip(*s);
        }
        if let Some(r) = self.unsaved_ask.take() {
            self.unsaved_ask = Some(flip_replace(r));
        }
        if let Some(r) = self.after_save.take() {
            self.after_save = Some(flip_replace(r));
        }
        self.review_src = flip(self.review_src);
        self.link_ui.sent_src = flip(self.link_ui.sent_src);
        self.unchecked_src = flip(self.unchecked_src);
        self.draft_unlock_src = flip(self.draft_unlock_src);
        std::mem::swap(&mut self.caches.issues_count, &mut self.caches.issues_count_b);
        self.nav_back.clear();
        self.nav_forward.clear();
        self.caches.history_cache.borrow_mut().clear();
        self.cmp_mem.diff_cursor = None;
        self.cmp_mem.cmp_head = None;
        self.cmp_mem.cmp_kept = None;
        self.cmp_mem.from_compare = None;
        let need_repick = self.doc.as_ref().is_some_and(|d| {
            d.edited.model() != self.schema.model
                || d.override_def.is_some()
                || self.compare.as_ref().is_some_and(|b| b.override_def.is_some())
                || (matches!(d.how, Match::Exact) && self.schema.checked_layout(&d.edited, &d.signature).is_none())
        });
        if need_repick {
            self.repick();
        }
        let n_sec = self.doc.as_ref().map_or(1, |d| d.edited.sections.len().max(1));
        self.target = self.doc.as_ref().map_or(0, |d| d.edited.clamp_target(self.target));
        self.fit_cols(n_sec);
        self.remember_session();
        self.status = if had_a {
            format!("Swapped File A ({}) and File B ({})", self.display_name_for(Src::A), self.display_name_for(Src::B))
        } else {
            format!("Moved {} to File A (ready to edit)", self.display_name_for(Src::A))
        };
        true
    }

    /// Drop columns whose file is not open any more, and clear out-of-range menu pins.
    pub(crate) fn prune_cols(&mut self) {
        let (a, b, base) = (self.doc.is_some(), self.compare.is_some(), self.base.is_some());
        let n_menus = self.schema.camera.menu_list().len();
        self.cols.retain(|c| match c.src { Src::A => a, Src::B => b, Src::Base => base });
        for col in &mut self.cols {
            if let Some(mi) = col.mode {
                if n_menus < 2 || mi >= n_menus {
                    col.mode = None;
                }
            }
        }
        let mut seen: Vec<Col> = Vec::new();
        self.cols.retain(|c| if seen.contains(c) { false } else { seen.push(*c); true });
    }

    /// Three-way standing of a row, when a Base, an A and a B column are all shown.
    pub(crate) fn three_cols(&self) -> Option<(Col, Col, Col)> {
        self.base.as_ref()?;
        let find = |src: Src| self.cols.iter().copied().find(|c| c.src == src);
        Some((find(Src::Base)?, find(Src::A)?, find(Src::B)?))
    }

    pub(crate) fn three_way(&self, cols: (Col, Col, Col), s: &Setting) -> Three {
        let (base, a, b) = cols;
        let col_slice = [base, a, b];
        let classify = |same_a: bool, same_b: bool, same_ab: bool| match (same_a, same_b, same_ab) {
            (true, true, _) => Three::Same,
            (false, true, _) => Three::AOnly,
            (true, false, _) => Three::BOnly,
            (false, false, true) => Three::Both,
            (false, false, false) => Three::Conflict,
        };
        if self.any_mode_col(&col_slice) {
            if let Some((n, d, _)) = self.combined_fraction(s) {
                let val = |c: Col| {
                    if !self.col_present(&col_slice, c, s) {
                        None
                    } else {
                        let nr = self.col_record(&col_slice, c, &n);
                        let dr = self.col_record(&col_slice, c, &d);
                        Some((self.col_value(c, nr), self.col_value(c, dr)))
                    }
                };
                let (vb, va, vbb) = (val(base), val(a), val(b));
                return classify(va == vb, vbb == vb, va == vbb);
            }
            let eq = |x: Col, y: Col| {
                let px = self.col_present(&col_slice, x, s);
                let py = self.col_present(&col_slice, y, s);
                if px != py {
                    return false;
                }
                if !px {
                    return true;
                }
                let rx = self.col_record(&col_slice, x, s);
                let ry = self.col_record(&col_slice, y, s);
                if rx.text.is_some() || ry.text.is_some() {
                    self.col_text(x, rx) == self.col_text(y, ry)
                } else {
                    self.col_value(x, rx) == self.col_value(y, ry)
                }
            };
            return classify(eq(a, base), eq(b, base), eq(a, b));
        }
        if let Some((n, d, _)) = self.combined_fraction(s) {
            let val = |c: Col| (self.col_value(c, &n), self.col_value(c, &d));
            let (vb, va, vbb) = (val(base), val(a), val(b));
            return classify(va == vb, vbb == vb, va == vbb);
        }
        classify(self.col_eq(a, base, s), self.col_eq(b, base, s), self.col_eq(a, b, s))
    }

    /// The columns Compare starts with for the open file, as the definition and the preferences say,
    /// omitting unedited unregistered memory slots whenever at least one memory slot is registered or edited.
    pub(crate) fn start_cols(&self) -> Vec<Col> {
        let n = self.doc.as_ref().map_or(usize::MAX, |d| d.edited.sections.len());
        let raw: Vec<usize> = self.schema.camera.start_columns(self.prefs.all_memory_cols).into_iter().filter(|&s| s < n).collect();
        let mems: Vec<usize> = raw.iter().copied().filter(|&s| s > 0).collect();
        let skip_empty = !self.expert_hidden_settings()
            && !self.menus().is_empty()
            && mems.iter().any(|&s| !self.col_is_unedited_empty(Col::a(s)));
        let v: Vec<Col> = raw
            .into_iter()
            .filter(|&s| !skip_empty || s == 0 || !self.col_is_unedited_empty(Col::a(s)))
            .map(Col::a)
            .collect();
        if v.is_empty() { vec![Col::a(0)] } else { v }
    }

    /// Whether the compare columns carry their file's letter (A, B, Base): when file B or a base file is open.
    pub(crate) fn letters_in_use(&self) -> bool {
        self.compare.is_some() || self.base.is_some()
    }

    /// Compare's one line when the files open were saved under different video systems (where their container block
    /// says where it is), in the window and the web page alike: which file was saved under which, and why their
    /// values may differ for that alone. None when they agree, or when fewer than two files say.
    pub(crate) fn video_systems_note(&self) -> Option<String> {
        let said: Vec<(Src, u8, String)> = [Src::Base, Src::A, Src::B].into_iter()
            .filter_map(|src| { let c = self.set_for(src)?; Some((src, c.video_system()?.0, video_words(c)?)) })
            .collect();
        if said.iter().all(|(_, v, _)| *v == said[0].1) {
            return None;
        }
        let each: Vec<String> = said.iter().map(|(src, _, w)| format!("{} on {w}", src.letter())).collect();
        Some(format!("These files were saved with the camera set to different video systems ({}). The two use different frame rates, so settings that depend on them can differ for that reason alone.", each.join(", ")))
    }

    /// True when any column in `cols` pins a specific camera menu (`c.mode.is_some()`), or when two or more
    /// mode-banked memory columns span distinct shooting modes / camera menus (e.g. `Still 1` vs `Movie 1`).
    /// Pure function of `(self.schema, cols)` — never depends on `self.compare_menu()`.
    pub(crate) fn any_mode_col(&self, cols: &[Col]) -> bool {
        if cols.iter().any(|c| c.mode.is_some()) {
            return true;
        }
        if self.menus().len() < 2 {
            return false;
        }
        let mut first_mode: Option<&str> = None;
        let mut first_menu: Option<&str> = None;
        for c in cols.iter().filter(|c| c.section > 0) {
            if let Some(m) = self.schema.camera.memory_mode(c.section) {
                match first_mode {
                    None => first_mode = Some(m),
                    Some(prev) if prev != m => return true,
                    Some(_) => {}
                }
            }
            if let Some(menu) = self.col_effective_menu(*c) {
                match first_menu {
                    None => first_menu = Some(menu),
                    Some(prev) if prev != menu => return true,
                    Some(_) => {}
                }
            }
        }
        false
    }

    /// Definition index in `self.menus()` for menu name `name`.
    pub(crate) fn mode_index(&self, name: &str) -> Option<usize> {
        self.menus().iter().position(|m| m.name == name)
    }

    /// Name of the pinned camera menu for column `c`, if any.
    pub(crate) fn col_mode_name(&self, c: Col) -> Option<&str> {
        c.mode.and_then(|i| self.menus().get(i).map(|m| m.name.as_str()))
    }

    /// Effective camera menu for column `c`: its explicit pinned menu (`col_mode_name`), or for a
    /// mode-banked memory section (`c.section > 0`) the camera menu covering `memory_mode(c.section)`.
    pub(crate) fn col_effective_menu(&self, c: Col) -> Option<&str> {
        if let Some(m) = self.col_mode_name(c) {
            return Some(m);
        }
        if c.section > 0 && !self.menus().is_empty() {
            return self
                .schema
                .camera
                .memory_mode(c.section)
                .and_then(|mode| self.schema.camera.menu_of_mode(mode))
                .map(|m| m.name.as_str());
        }
        None
    }

    /// Resolve the concrete definition record displayed/edited by column `c` for logical row setting `s`.
    /// When no column in `cols` specifies a mode, rows were already rebound by `compare_rows_in`, so `s` stands.
    pub(crate) fn col_record<'a>(&'a self, cols: &[Col], c: Col, s: &'a Setting) -> &'a Setting {
        if !self.any_mode_col(cols) {
            return s;
        }
        if let Some(m) = self.col_mode_name(c) {
            return self.mode_record_in(c.src, c.section, s, m);
        }
        let mode = if c.section == 0 {
            self.compare_saved_mode()
        } else {
            self.set_mode_in(c.src, c.section)
                .or_else(|| self.schema.camera.memory_mode(c.section).map(str::to_string))
        };
        mode.as_deref()
            .and_then(|m| self.schema.camera.menu_of_mode(m))
            .map(|menu| self.mode_record_in(c.src, c.section, s, &menu.name))
            .unwrap_or(s)
    }

    /// Whether row `s` is present and stored in column `c` (`kept_in`, file section bounds, and mode menu membership).
    pub(crate) fn col_present(&self, cols: &[Col], c: Col, s: &Setting) -> bool {
        let rec = self.col_record(cols, c, s);
        if c.section >= self.n_sections_for(c.src) || !kept_in(rec, c.section) {
            return false;
        }
        let menu_scope = self.col_mode_name(c).or_else(|| {
            (self.any_mode_col(cols) && !self.expert_hidden_settings() && self.camera_layout())
                .then(|| self.col_effective_menu(c))
                .flatten()
        });
        if let Some(m) = menu_scope {
            let rm = self.menus_of(rec);
            return rm.is_empty() || rm.iter().any(|x| x == m);
        }
        true
    }

    /// Whether two columns point at the exact same storage record in the same file section (e.g., Movie & S&Q shared record).
    pub(crate) fn same_storage(&self, cols: &[Col], a: Col, b: Col, s: &Setting) -> bool {
        a.src == b.src
            && a.section == b.section
            && (!self.any_mode_col(cols) || self.col_record(cols, a, s).key == self.col_record(cols, b, s).key)
    }

    /// Current Compare row filter (`All`, `Diffs`, or `Same`).
    pub(crate) fn diff_filter(&self) -> DiffFilter {
        if self.cmp_mem.matrix_only_diff {
            DiffFilter::Diffs
        } else if self.cmp_mem.matrix_only_same {
            DiffFilter::Same
        } else {
            DiffFilter::All
        }
    }

    /// Switch Compare row filter and reset kept row / selection state cleanly.
    pub(crate) fn set_diff_filter(&mut self, f: DiffFilter) {
        self.cmp_mem.matrix_only_diff = f == DiffFilter::Diffs;
        self.cmp_mem.matrix_only_same = f == DiffFilter::Same;
        self.cmp_mem.cmp_kept = None;
        self.cmp_mem.diff_cursor = None;
        self.cmp_mem.cmp_head = None;
    }

    /// Move column `from` to `to` (drag-and-drop column reordering), keeping cursor column aligned.
    pub(crate) fn move_col(&mut self, from: usize, to: usize) -> bool {
        if from < self.cols.len() && to < self.cols.len() && from != to {
            let col = self.cols.remove(from);
            self.cols.insert(to, col);
            if self.cmp_mem.cmp_col == from {
                self.cmp_mem.cmp_col = to;
            } else if from < to && (from + 1..=to).contains(&self.cmp_mem.cmp_col) {
                self.cmp_mem.cmp_col -= 1;
            } else if to < from && (to..from).contains(&self.cmp_mem.cmp_col) {
                self.cmp_mem.cmp_col += 1;
            }
            self.cmp_mem.diff_cursor = None;
            self.cmp_mem.cmp_head = None;
            true
        } else {
            false
        }
    }

    /// Swap column `i` with `i + delta` (`-1` left, `+1` right). Returns true if reordered.
    pub(crate) fn reorder_col(&mut self, i: usize, delta: isize) -> bool {
        let to = i as isize + delta;
        if i < self.cols.len() && to >= 0 && (to as usize) < self.cols.len() && to as usize != i {
            self.cols.swap(i, to as usize);
            self.cmp_mem.diff_cursor = None;
            self.cmp_mem.cmp_head = None;
            true
        } else {
            false
        }
    }

    /// A compare column's name: "A · Live", "A · Memory 1", "Still · Live", "A · Movie · M1";
    /// the plain section name when file A is the only file open and no mode is pinned.
    pub(crate) fn col_name(&self, c: Col) -> String {
        if let Some(m) = self.col_mode_name(c) {
            let section = self.schema.camera.short_name(c.section);
            return if c.src == Src::A && !self.letters_in_use() {
                format!("{m} · {section}")
            } else {
                format!("{} · {m} · {section}", c.src.letter())
            };
        }
        if c.src == Src::A && !self.letters_in_use() {
            return self.schema.camera.target_name(c.section);
        }
        let section = if c.section == 0 { self.schema.camera.short_name(0) } else { self.schema.camera.target_name(c.section) };
        format!("{} · {section}", c.src.letter())
    }

    /// A column's name with its file, for an export read away from the Compare bar: "A · Live (CAMSET01.DAT)".
    pub(crate) fn col_name_with_file(&self, c: Col) -> String {
        if self.letters_in_use() { format!("{} ({})", self.col_name(c), self.file_name_of(c.src)) } else { self.col_name(c) }
    }

    /// Section label with `(section N)` suffix when Expert technical details are enabled.
    pub(crate) fn section_tooltip(&self, section: usize) -> String {
        let base = self.schema.camera.target_name(section);
        if self.expert_tech_details() { format!("{base} (section {section})") } else { base }
    }

    /// Camera menu breadcrumb path for saving/registering a memory slot (`camera.ui.memory_register_path`).
    pub(crate) fn memory_register_breadcrumb(&self) -> Option<&str> {
        self.schema.camera.ui.as_ref().and_then(|u| u.memory_register_path.as_deref()).filter(|s| !s.is_empty())
    }

    /// Tooltip explaining an unregistered memory slot, pointing to the body's registration path when declared.
    pub(crate) fn empty_memory_slot_tip(&self) -> String {
        let via = self.memory_register_breadcrumb()
            .map(|p| format!(" via {p}"))
            .unwrap_or_default();
        format!(
            "Not set up on the camera yet (\"No settings registered.\"). The settings file stores placeholder values in this slot, but the camera ignores it until you save to it once{via}."
        )
    }

    /// Whether memory section `section` (`>= 1`) in `src` carries the camera's `Empty` marker (`camera.ui.memory_filled`).
    pub(crate) fn section_memory_empty(&self, src: Src, section: usize) -> bool {
        if section == 0 {
            return false;
        }
        if let Some(mf) = self.schema.camera.ui.as_ref().and_then(|u| u.memory_filled.as_ref()) {
            if let Some(key) = mf.key.as_deref() {
                if let Some(idx) = self.index_of_key(key) {
                    let filled_s = &self.schema.settings[idx];
                    if !mf.filled_values.is_empty() {
                        return self.col_value(Col::with_mode(src, section, None), filled_s)
                            .is_some_and(|v| !mf.filled_values.contains(&v));
                    }
                }
            }
        }
        false
    }

    /// Hover text for compare column `c` or its picker toggle, naming mode and section (with section number in Expert mode).
    pub(crate) fn col_hover(&self, c: Col) -> String {
        let sec = self.section_tooltip(c.section);
        let base = match self.col_mode_name(c) {
            Some(m) => format!("{m} · {sec}"),
            None => sec,
        };
        if self.section_memory_empty(c.src, c.section) {
            format!("{base} (Not set up)\n{}", self.empty_memory_slot_tip())
        } else {
            base
        }
    }

    /// The arrows a row gets between two adjacent compare columns, as (into the left column, into the
    /// right one): only an editable column (A or B, whose file allows editing) takes a value, and only
    /// where both columns store the setting, point at distinct records, and hold different values.
    pub(crate) fn arrows_between(&self, left: Col, right: Col, s: &Setting) -> (bool, bool) {
        self.arrows_between_cols(&self.cols, left, right, s)
    }

    pub(crate) fn arrows_between_cols(&self, cols: &[Col], left: Col, right: Col, s: &Setting) -> (bool, bool) {
        if !self.expert_unlock_edits() && self.is_mymenu_place(self.def_of(s)) {
            if left.section == 0 && right.section == 0 && left.src != right.src {
                let to_left = left.editable() && self.editable_src(left.src) && self.mymenu_copy_item_plan(right, left, s).is_ok();
                let to_right = right.editable() && self.editable_src(right.src) && self.mymenu_copy_item_plan(left, right, s).is_ok();
                return (to_left, to_right);
            }
            return (false, false);
        }
        if !self.any_mode_col(cols) {
            let place = self.compare_why(s).is_some();
            let half = self.fraction_of(s).is_some_and(|(n, d, _)| [n, d].iter().any(|p| self.col_value(left, p).is_none() || self.col_value(right, p).is_none()));
            let takes = |c: Col| c.editable() && self.editable_src(c.src) && !self.locked_for(c.src, s, c.section) && !place && !half;
            let has_both = if s.text.is_some() {
                self.col_text(left, s).is_some() && self.col_text(right, s).is_some()
            } else {
                self.col_value(left, s).is_some() && self.col_value(right, s).is_some()
            };
            return if has_both && !self.col_eq(left, right, s) {
                (takes(left), takes(right))
            } else {
                (false, false)
            };
        }
        if !self.col_present(cols, left, s) || !self.col_present(cols, right, s) || self.same_storage(cols, left, right, s) {
            return (false, false);
        }
        let lr = self.col_record(cols, left, s);
        let rr = self.col_record(cols, right, s);
        if self.compare_why(lr).is_some() || self.compare_why(rr).is_some() {
            return (false, false);
        }
        let takes = |c: Col, rec: &Setting| c.editable() && self.editable_src(c.src) && !self.locked_for(c.src, rec, c.section);
        if let Some((n, d, _)) = self.fraction_of(s) {
            let ln = self.col_record(cols, left, &n);
            let ld = self.col_record(cols, left, &d);
            let rn = self.col_record(cols, right, &n);
            let rd = self.col_record(cols, right, &d);
            let lv = (self.col_value(left, ln), self.col_value(left, ld));
            let rv = (self.col_value(right, rn), self.col_value(right, rd));
            if lv.0.is_none() || lv.1.is_none() || rv.0.is_none() || rv.1.is_none() || lv == rv {
                return (false, false);
            }
            let lt = takes(left, ln) && !self.locked_for(left.src, ld, left.section);
            let rt = takes(right, rn) && !self.locked_for(right.src, rd, right.section);
            return (lt, rt);
        }
        let diff = if lr.text.is_some() || rr.text.is_some() {
            let lt = self.col_text(left, lr);
            let rt = self.col_text(right, rr);
            lt.is_some() && rt.is_some() && lt != rt
        } else {
            let lv = self.col_value(left, lr);
            let rv = self.col_value(right, rr);
            lv.is_some() && rv.is_some() && lv != rv
        };
        if diff {
            (takes(left, lr), takes(right, rr))
        } else {
            (false, false)
        }
    }

    /// Text of a text setting (e.g. the file-name prefix) in a column.
    pub(crate) fn col_text(&self, c: Col, s: &Setting) -> Option<String> {
        self.set_for(c.src)?.sections.get(c.section)?.get(s.id)?.text()
    }

    /// Whether `s` differs from the opened file's original value in `section` (handling both scalar and multi-byte text records).
    pub(crate) fn setting_changed_in(doc: &Doc, section: usize, s: &Setting) -> bool {
        if s.text.is_some() {
            doc.edited.sections.get(section).and_then(|sec| sec.get(s.id)).and_then(|r| r.text())
                != doc.original.sections.get(section).and_then(|sec| sec.get(s.id)).and_then(|r| r.text())
        } else {
            doc.value(section, s.slot()) != doc.original_value(section, s.slot())
        }
    }

    /// Whether columns `a` and `b` hold the same value for `s` (handling both scalar and multi-byte text records).
    pub(crate) fn col_eq(&self, a: Col, b: Col, s: &Setting) -> bool {
        if s.text.is_some() {
            self.col_text(a, s) == self.col_text(b, s)
        } else {
            self.col_value(a, s) == self.col_value(b, s)
        }
    }

    /// Value of a setting's record in a column; None when the column does not store it, nor where its set does not keep
    /// the setting (`kept_in`: a memory's own record in the live settings, a live one in a memory).
    pub(crate) fn col_value(&self, c: Col, s: &Setting) -> Option<i64> {
        if !kept_in(s, c.section) {
            return None;
        }
        self.set_for(c.src)?.sections.get(c.section)?.get(s.id)?.get(s.index)
    }

    /// What an edited value of file A or file B was when that file was opened, in words (a text as it was), for the cell's hover.
    pub(crate) fn col_was(&self, c: Col, s: &Setting) -> String {
        let Some(doc) = self.doc_for(c.src) else { return String::new() };
        if let Some((n, d, _)) = self.combined_fraction(s) {
            return Self::format_fraction(doc.original_value(c.section, n.slot()), doc.original_value(c.section, d.slot()));
        }
        match &s.text {
            Some(_) => doc.original.sections.get(c.section).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default(),
            None => Self::describe(s, doc.original_value(c.section, s.slot())),
        }
    }

    /// Compute dynamic coordinate bounds from `Setting::frame` (`inside` + box size + aspect picture) in `doc[section]`.
    pub(crate) fn frame_bounds_in(&self, doc: &Doc, section: usize, s: &Setting) -> Option<(i64, i64)> {
        let f = s.frame.as_ref()?;
        let mode_str = self.section_mode(&doc.edited, section);
        let held_by = f.by.as_deref()
            .and_then(|k| self.index_of_key(k))
            .and_then(|i| doc.value(section, self.schema.settings[i].slot()));
        let picks = f.picks(mode_str.as_deref(), held_by)?;
        let by_val = picks.0;
        let fa_label: Option<String> = s.coord_pair.as_ref()
            .and_then(|cp| cp.focus_area_key.as_deref())
            .and_then(|k| self.index_of_key(k))
            .map(|i| &self.schema.settings[i])
            .and_then(|fa| doc.value(section, fa.slot()).and_then(|v| fa.label_for(v)).map(str::to_string));

        let eval_lim = |l: &camset_editor::schema::FrameLimit| -> Option<(i64, i64)> {
            if let Some((lo, hi)) = l.range {
                if !l.when.is_empty() && !by_val.is_some_and(|v| l.when.contains(&v)) {
                    return None;
                }
                return (lo <= hi).then_some((lo, hi));
            }
            let size_k = l.size.as_deref()?;
            let size_s = &self.schema.settings[self.index_of_key(size_k)?];
            let size_v = doc.value(section, size_s.slot())?;
            l.box_limits(size_v, by_val)
        };

        let mut matching_area: Vec<(i64, i64)> = Vec::new();
        let mut all_valid: Vec<(i64, i64)> = Vec::new();
        for l in &f.limits {
            if let Some(span) = eval_lim(l) {
                if span.0 <= span.1 {
                    if fa_label.as_deref().is_some_and(|fa| l.areas.iter().any(|a| a == fa)) {
                        matching_area.push(span);
                    }
                    all_valid.push(span);
                }
            }
        }
        let pool = if !matching_area.is_empty() { &matching_area } else { &all_valid };
        if pool.is_empty() {
            return None;
        }
        let lo = pool.iter().map(|x| x.0).min()?;
        let hi = pool.iter().map(|x| x.1).max()?;
        let clamped = if let Some((slo, shi)) = s.range {
            (lo.max(slo), hi.min(shi))
        } else {
            (lo, hi)
        };
        (clamped.0 <= clamped.1).then_some(clamped)
    }

    /// Paired unframed viewfinder AF coordinates declared via `coord_pair` and `coord_pair.canvas`.
    pub(crate) fn unframed_af_coord_bounds(&self, src: Src, section: usize, s: &Setting) -> Option<(i64, i64)> {
        if !s.scalar || !s.values.is_empty() || s.range.is_some() || s.frame.is_some() || !kept_in(s, section) {
            return None;
        }
        let cp = s.coord_pair.as_ref()?;
        let (cw, ch) = cp.canvas.filter(|&(w, h)| w > 0 && h > 0)?;
        let is_x = cp.axis == "x";
        let partner = self.index_of_key(&cp.with).map(|i| &self.schema.settings[i]).filter(|o| kept_in(o, section))?;
        let doc = self.doc_for(src)?;
        let sv = doc.value(section, s.slot())?;
        let pv = doc.value(section, partner.slot())?;
        let (xv, yv) = if is_x { (sv, pv) } else { (pv, sv) };
        ((0..cw).contains(&xv) && (0..ch).contains(&yv))
            .then_some(if is_x { (0, cw - 1) } else { (0, ch - 1) })
    }

    /// Numeric range offered for editing `s` in `(src, section)`: `s.range`, dynamic `Setting::frame` bounds,
    /// paired viewfinder coordinates, or `Expert mode + Allow raw edits` integer bounds (`Setting::raw_bounds`).
    pub(crate) fn edit_range_for(&self, src: Src, section: usize, s: &Setting) -> Option<(i64, i64)> {
        if s.prefers_named_values() {
            return None;
        }
        s.range
            .or_else(|| self.doc_for(src).and_then(|d| self.frame_bounds_in(d, section, s)))
            .or_else(|| self.unframed_af_coord_bounds(src, section, s))
            .or_else(|| (s.values.len() < 2 && self.prefs.expert && self.allow_raw_edits).then(|| s.raw_bounds()).flatten())
            .filter(|(lo, hi)| lo <= hi)
    }

    /// Numeric range offered for editing `s` in `section` of file A.
    pub(crate) fn edit_range_in(&self, section: usize, s: &Setting) -> Option<(i64, i64)> {
        self.edit_range_for(Src::A, section, s)
    }

    /// Numeric range offered for editing `s` in the active target set (`self.target`).
    pub(crate) fn edit_range(&self, s: &Setting) -> Option<(i64, i64)> {
        self.edit_range_for(Src::A, self.target, s)
    }

    /// Whether a compare cell takes a value in place (Compare's picker, `compare_picker`, and the page's): a column of
    /// file A or file B that keeps the setting, in a file open for editing, every record of the row in the shape it was mapped
    /// in, and a value that can change (a text, a number with a range, or two named values or more). Base is read-only.
    pub(crate) fn cell_editable(&self, c: Col, linked: &[Setting]) -> bool {
        let Some(s) = linked.first() else { return false };
        if !c.editable() || !self.editable_src(c.src) || !kept_in(s, c.section) || c.section >= self.n_sections_for(c.src) || !linked.iter().all(|l| self.shape_ok_for_src(l, c.section, c.src)) {
            return false;
        }
        if self.locked_for(c.src, s, c.section) || self.compare_why(s).is_some() || self.fraction_of(s).is_some() {
            return false;
        }
        let Some(doc) = self.doc_for(c.src) else { return false };
        if s.text.is_some() {
            return doc.edited.sections.get(c.section).and_then(|sec| sec.get(s.id)).is_some();
        }
        s.scalar && doc.value(c.section, s.slot()).is_some() && (self.edit_range_for(c.src, c.section, s).is_some() || s.values.len() >= 2)
    }

    /// Where a value can be copied: the editable columns (of A or B) that the compare shows, in the order shown,
    /// that allow editing, store the setting, and hold it, never the cell it comes from, nor a set where the setting
    /// is view only outside Expert mode (`locked_why`).
    pub(crate) fn copy_targets(&self, from: Col, s: &Setting) -> Vec<Col> {
        if !self.expert_unlock_edits() && self.is_mymenu_place(self.def_of(s)) {
            if from.section != 0 {
                return Vec::new();
            }
            return self.cols.iter().copied()
                .filter(|c| c.editable() && c.section == 0 && c.src != from.src && self.editable_src(c.src) && self.mymenu_copy_item_plan(from, *c, s).is_ok())
                .collect();
        }
        if !self.any_mode_col(&self.cols) {
            if self.compare_why(s).is_some() {
                return Vec::new();
            }
            return self.cols.iter().copied()
                .filter(|c| c.editable() && *c != from && self.editable_src(c.src) && kept_in(s, c.section) && c.section < self.n_sections_for(c.src) && !self.locked_for(c.src, s, c.section))
                .collect();
        }
        if !self.col_present(&self.cols, from, s) {
            return Vec::new();
        }
        let s_rec = self.col_record(&self.cols, from, s);
        if self.compare_why(s_rec).is_some() {
            return Vec::new();
        }
        self.cols.iter().copied()
            .filter(|c| {
                c.editable()
                    && *c != from
                    && self.editable_src(c.src)
                    && !self.same_storage(&self.cols, from, *c, s)
                    && self.col_present(&self.cols, *c, s)
                    && {
                        let d_rec = self.col_record(&self.cols, *c, s);
                        self.compare_why(d_rec).is_none() && !self.locked_for(c.src, d_rec, c.section)
                    }
            })
            .collect()
    }

    /// Format a shutter-speed numerator/denominator record pair for photographers (`1/250`, `2"`, `—`).
    pub(crate) fn format_fraction(n: Option<i64>, d: Option<i64>) -> String {
        match (n, d) {
            (Some(0), Some(0)) => "—".into(),
            (Some(n), Some(d)) if d > 1 => format!("{n}/{d}"),
            (Some(n), Some(1)) => format!("{n}\""),
            _ => "—".into(),
        }
    }

    /// Outside Expert technical details and Flat list mode, return a fraction tile's numerator, denominator, and tile caption
    /// so both halves appear as one combined photographer-friendly row. When Expert technical details or Flat list is on,
    /// keep both raw records separate.
    pub(crate) fn combined_fraction(&self, s: &Setting) -> Option<(Setting, Setting, String)> {
        (!self.expert_tech_details() && !self.prefs.flat_list).then(|| self.fraction_of(s)).flatten()
    }

    /// The two parts of the fraction tile `s` is one of (`TileKind::Fraction`: its `numerator_key` and `denominator_key`,
    /// the definition's settings) and the tile's label; None for any other setting. Taken from the definition's own
    /// tiles, never from a name.
    pub(crate) fn fraction_of(&self, s: &Setting) -> Option<(Setting, Setting, String)> {
        let key = &self.def_of(s).key;
        let sets = self.schema.camera.main_tiles.as_ref()?;
        sets.0.iter().flat_map(|set| &set.tiles).filter(|t| t.kind == TileKind::Fraction).find_map(|t| {
            let (n, d) = (t.numerator_key.as_ref()?, t.denominator_key.as_ref()?);
            if n != key && d != key {
                return None;
            }
            let find = |k: &String| self.index_of_key(k).map(|i| self.schema.settings[i].clone());
            Some((find(n)?, find(d)?, t.caption.clone()))
        })
    }

    /// What one is told before a copy of a fraction's part (`fraction_of`), where one presses (an arrow, a cell, a
    /// right-click), the window's and the page's: the two go together. None for any other setting, and where Compare
    /// copies neither (`compare_why`).
    pub(crate) fn fraction_words(&self, s: &Setting) -> Option<String> {
        if self.compare_why(s).is_some() {
            return None;
        }
        let (n, d, caption) = self.fraction_of(s)?;
        Some(format!("{} and {} are the two parts of {caption}: a copy takes both from the same column, in one step, or neither, so the value is always one a file held. Neither part takes a value of its own here.", n.name, d.name))
    }

    /// A copy over rows: the rows it goes over as shown (every record of each), so that a fraction's part whose other
    /// part is not among them is left, and counted (`copy_row`). Kept until the step is applied (`apply`).
    pub(crate) fn copying_over<'a>(&self, rows: impl IntoIterator<Item = &'a Row>) {
        *self.copy_txn.copy_shown.borrow_mut() = Some(rows.into_iter().flat_map(|r| r.2.iter().map(|s| self.def_of(s).key.clone())).collect());
        self.copy_txn.mymenu_staged.take();
    }

    #[cfg(test)]
    pub(crate) fn merge_rows(&self, rows: &[Row], cols: (Col, Col, Col), want: Three, take: Col) -> (Vec<Action>, usize) {
        self.merge_rows_into(rows, cols, want, take, cols.1)
    }

    /// Three-way merge into `dest` (`cols.1` for A, `cols.2` for B).
    pub(crate) fn merge_rows_into(&self, rows: &[Row], cols: (Col, Col, Col), want: Three, take: Col, dest: Col) -> (Vec<Action>, usize) {
        if !dest.editable() || !self.editable_src(dest.src) {
            return (Vec::new(), 0);
        }
        self.copying_over(rows);
        let (mut actions, mut n) = (Vec::new(), 0);
        for (_, _, linked) in rows {
            if self.three_way(cols, &linked[0]) == want {
                n += 1;
                actions.extend(self.copy_row(linked, take, dest));
            }
        }
        self.pin_families_for(None, dest, &mut actions);
        (actions, n)
    }

    /// Why Compare writes no value of `s` outside Expert mode, where a person would press, the window's and the page's:
    /// one of My Menu's places (`place_why`), or one of Expert mode's own records (`expert_why`). None where it may.
    pub(crate) fn compare_why(&self, s: &Setting) -> Option<String> {
        self.place_why(s).or_else(|| self.expert_why(s))
    }

    /// Why one of Expert mode's own records (`expert_only`) that Compare shows outside it (a fraction tile's parts:
    /// Edit's Main shows the tile and changes it nowhere, a tile of two settings not being edited in place) takes no
    /// value there. None for any other setting, and in Expert mode.
    pub(crate) fn expert_why(&self, s: &Setting) -> Option<String> {
        let d = self.def_of(s);
        if self.expert_unlock_edits() || !Self::expert_only(d) {
            return None;
        }
        Some(match self.fraction_of(d) {
            Some((_, _, caption)) => format!("{caption} is shown here for reference and cannot be changed outside Expert mode. Turn on Expert mode (⚙ Settings > Editing & Compare) to copy it between columns."),
            None => "This is an internal camera value: outside Expert mode it is shown, not changed. Expert mode (⚙ Settings > Editing & Compare) changes it.".to_string(),
        })
    }

    #[cfg(test)]
    pub(crate) fn cell_revert(&self, linked: &[Setting], section: usize) -> (String, Vec<Action>) {
        self.cell_revert_for(linked, Col::a(section))
    }

    pub(crate) fn cell_revert_for(&self, linked: &[Setting], col: Col) -> (String, Vec<Action>) {
        let wrap = |acts: Vec<Action>| -> Vec<Action> {
            if col.src == Src::B {
                acts.into_iter().map(|a| Action::For(Src::B, Box::new(a))).collect()
            } else {
                acts
            }
        };
        if linked.first().is_some_and(|s| self.place_why(s).is_some()) {
            let (words, acts) = self.mymenu_revert_all();
            return (words, wrap(acts));
        }
        // a fraction's part: both parts back, in either mode (`revert_actions`), and the words say so
        if let Some((n, d, caption)) = linked.first().and_then(|s| self.fraction_of(s)) {
            return (format!("Revert {caption} ({} and {} together, as the file was opened)", n.name, d.name), wrap(self.revert_actions(linked, col.section)));
        }
        ("Revert".into(), wrap(self.revert_actions(linked, col.section)))
    }

    /// The Revert of a row of records in set `section`, the window's and the page's: each record of the row as the file
    /// was opened; a fraction tile's part with its other part (`fraction_of`), so no Revert leaves a pair of values no
    /// camera wrote.
    pub(crate) fn revert_actions(&self, linked: &[Setting], section: usize) -> Vec<Action> {
        let mut slots: Vec<Slot> = linked.iter().map(|l| l.slot()).collect();
        if let Some((n, d, _)) = linked.first().and_then(|s| self.fraction_of(s)) {
            slots.extend([n.slot(), d.slot()].into_iter().filter(|s| !linked.iter().any(|l| l.slot() == *s)));
        }
        slots.into_iter().map(|slot| Action::Revert(section, slot)).collect()
    }

    /// Why one of My Menu's places (`is_mymenu_place`) takes no value from Compare outside Expert mode, in the window
    /// and on the page alike: Compare writes a record at a time and would pass by every rule the My Menu page keeps for
    /// its items (`mymenu_set`: an item once, the pages packed, what the camera takes). None for any other setting, and
    /// in Expert mode, which changes it here as before.
    pub(crate) fn place_why(&self, s: &Setting) -> Option<String> {
        (!self.expert_unlock_edits() && self.is_mymenu_place(self.def_of(s))).then(|| format!("{} Open in Edit opens this place there.", self.places_rule()))
    }

    /// My Menu's places as its page shows them, page by page and place by place, those the search `q` (lower case,
    /// trimmed) finds by their name or the item they hold in the live settings (`place_found`): Compare's rows for them,
    /// each under My Menu, in a group per page named as the page heads it (`place_page`).
    pub(crate) fn place_rows(&self, q: &str) -> Vec<Row> {
        let Some(mm) = self.schema.camera.my_menu.as_ref() else { return Vec::new() };
        let mut places: Vec<&Setting> = self.schema.settings.iter().filter(|s| self.is_mymenu_place(s) && self.place_found(s, q)).collect();
        places.sort_by_key(|s| (mm.records.iter().position(|&r| r == s.id), s.index));
        let name = self.schema.camera.text.my_menu_name().to_string();
        places.into_iter().map(|s| (name.clone(), self.place_page(s), vec![s.clone()])).collect()
    }

    /// Whether the search `q` (lower case, trimmed) finds one of My Menu's places: by its name, or by the name of the item
    /// it holds in file A's live settings (never by every item it could hold).
    pub(crate) fn place_found(&self, s: &Setting, q: &str) -> bool {
        q.is_empty() || s.name.to_lowercase().contains(q) || self.place_codes_at(s).into_iter().filter_map(|c| s.label_for(c)).any(|l| l.to_lowercase().contains(q))
    }

    /// The items the open files hold at place `s` of My Menu (file A as edited, file B as edited, the base), in that order.
    fn place_codes_at(&self, s: &Setting) -> Vec<i64> {
        let files = [self.doc.as_ref().map(|d| &d.edited), self.compare.as_ref().map(|d| &d.edited), self.base.as_ref().map(|(_, c)| c)];
        files.into_iter().flatten().filter_map(|c| c.sections.first()?.get(s.id)?.get(s.index)).collect()
    }

    /// What Compare's rows under the search `q` depend on in the files (`place_found`): the items every open file holds
    /// in My Menu's places, kept with the rows (`RowsKey`) so they are worked out again when one changes. Empty without
    /// a search, or without My Menu's page.
    pub(crate) fn rows_files_key(&self, q: &str) -> Vec<i64> {
        if q.trim().is_empty() || !self.has_mymenu_page() {
            return Vec::new();
        }
        self.schema.settings.iter().filter(|s| self.is_mymenu_place(s)).flat_map(|s| self.place_codes_at(s)).collect()
    }

    /// The page of My Menu a place is on, as its page heads it ("My Menu 2").
    pub(crate) fn place_page(&self, s: &Setting) -> String {
        let p = self.schema.camera.my_menu.as_ref().and_then(|m| m.records.iter().position(|&r| r == s.id)).unwrap_or(0);
        format!("{} {}", self.schema.camera.text.my_menu_name(), p + 1)
    }

    /// Actions that copy one row (every linked record) from column `from` into `to`. A row that either file holds
    /// in another shape than the setting was mapped in (another firmware, under "Edit anyway") is left alone, as
    /// the single-setting editors leave it: its values would be read and written by element or byte offset in a
    /// layout the mapping was not made on. Such rows are counted in `copy_skipped`, which `apply` reports. Of the
    /// records that differ, one view only outside Expert mode (`locked_why`: a setting no menu of the camera writes)
    /// is left alone, and so is a value the menus offer under another video system than file A was saved under
    /// (`Setting::other_system`); a row so left, whole or in part, is counted too, by why. A copy the camera keeps of
    /// another setting (`copy_of`) is changed as an edit changes it (`apply`): in step with its setting, it takes that
    /// setting and the copies in step with it along, as its row says (`copy_note`); a copy of several rows at once keeps
    /// each row's own value (`pin_families`).
    /// Copy all rows of one group from column `from` into column `to` (`Copy group ▾` heading menu).
    pub(crate) fn copy_group_rows(&self, group_rows: &[&Row], from: Col, to: Col, actions: &mut Vec<Action>) -> usize {
        self.copying_over(group_rows.iter().copied());
        let mut n = 0;
        for (_, _, linked) in group_rows {
            let r = self.copy_row(linked, from, to);
            if !r.is_empty() {
                n += 1;
            }
            actions.extend(r);
        }
        self.pin_families_for((from.src == to.src).then_some(from.section), to, actions);
        n
    }

    pub(crate) fn copy_row(&self, linked: &[Setting], from: Col, to: Col) -> Vec<Action> {
        if !to.editable() || linked.is_empty() {
            return Vec::new();
        }
        if !self.expert_unlock_edits() && from.section == 0 && to.section == 0 && from.src != to.src && linked.len() == 1 && self.is_mymenu_place(self.def_of(&linked[0])) {
            if self.col_value(from, &linked[0]) == self.col_value(to, &linked[0]) {
                return Vec::new();
            }
            let wrap = |a: Action| if to.src == Src::B { Action::For(Src::B, Box::new(a)) } else { a };
            return match self.mymenu_copy_item_plan(from, to, &linked[0]) {
                Ok((p, i, rec_id, slot_idx, code)) => {
                    if self.copy_txn.copy_shown.borrow().is_some() {
                        self.copy_txn.mymenu_staged.borrow_mut().push((to.src, p, i, code));
                    }
                    vec![wrap(Action::Set(0, (rec_id, Some(slot_idx)), code))]
                }
                Err(_) => {
                    let mut left = self.copy_txn.copy_skipped.get();
                    left.places += 1;
                    self.copy_txn.copy_skipped.set(left);
                    Vec::new()
                }
            };
        }
        if !self.any_mode_col(&[from, to]) {
            let wrap = |a: Action| if to.src == Src::B { Action::For(Src::B, Box::new(a)) } else { a };
            // a fraction tile's part (`fraction_of`) goes with its other part, from the same column, in this same step, or not
            // at all: where one of the two is not kept in both columns, is view only there, has another shape, or is not
            // among the rows a copy over rows shows (`copying_over`), neither is written, and the row is counted as left
            let mut with_other: Vec<Setting>;
            let linked = match linked.first().filter(|l| self.compare_why(l).is_none()).and_then(|l| self.fraction_of(l)) {
                None => linked,
                Some((num, den, _)) => {
                    let parts = [num, den];
                    let held: Vec<(Option<i64>, Option<i64>)> = parts.iter().map(|p| (self.col_value(from, p), self.col_value(to, p))).collect();
                    if held.iter().all(|(a, b)| a.is_none() || b.is_none()) || held.iter().all(|(a, b)| a == b) {
                        return Vec::new();
                    }
                    let src = self.set_for(from.src);
                    let whole = held.iter().all(|(a, b)| a.is_some() && b.is_some())
                        && parts.iter().all(|p| !self.locked_for(to.src, p, to.section) && self.shape_ok_for_src(p, to.section, to.src) && src.is_some_and(|c| shape_ok_for(c, from.section, p)));
                    let shown = self.copy_txn.copy_shown.borrow().as_ref().is_none_or(|keys| parts.iter().all(|p| keys.contains(&p.key)));
                    if !whole || !shown {
                        let mut left = self.copy_txn.copy_skipped.get();
                        left.fraction += 1;
                        self.copy_txn.copy_skipped.set(left);
                        return Vec::new();
                    }
                    with_other = linked.to_vec();
                    with_other.extend(parts.into_iter().filter(|p| !linked.iter().any(|l| l.key == p.key)));
                    &with_other
                }
            };
            let covered = |places: &mut dyn Iterator<Item = Slot>| self.copy_txn.rows_set.borrow_mut().extend(places.map(|slot| (to.section, slot)));
            let check_guards = |checks: &[&Setting], from_src: Option<&CamSet>| -> bool {
                let mut left = self.copy_txn.copy_skipped.get();
                if linked.iter().any(|l| self.place_why(l).is_some()) {
                    left.places += 1;
                    self.copy_txn.copy_skipped.set(left);
                    return false;
                }
                if linked.iter().any(|l| self.expert_why(l).is_some()) {
                    left.expert += 1;
                    self.copy_txn.copy_skipped.set(left);
                    return false;
                }
                let shaped = checks.iter().all(|l| from_src.is_some_and(|c| shape_ok_for(c, from.section, l)) && self.shape_ok_for_src(l, to.section, to.src));
                if !shaped {
                    left.shape += 1;
                    self.copy_txn.copy_skipped.set(left);
                    return false;
                }
                true
            };
            if linked.iter().any(|l| l.text.is_some()) {
                let tpairs: Vec<(&Setting, String, String)> = linked.iter()
                    .filter(|l| l.text.is_some() && kept_in(l, from.section) && kept_in(l, to.section))
                    .filter_map(|l| Some((l, self.col_text(from, l)?, self.col_text(to, l)?)))
                    .collect();
                if tpairs.is_empty() {
                    return Vec::new();
                }
                if tpairs.iter().all(|(_, fv, tv)| fv == tv) {
                    covered(&mut tpairs.iter().map(|(l, _, _)| l.slot()));
                    return Vec::new();
                }
                let checks: Vec<&Setting> = tpairs.iter().map(|(l, _, _)| *l).collect();
                let src = self.set_for(from.src);
                if !check_guards(&checks, src) {
                    return Vec::new();
                }
                let mut locked = false;
                let mut out = Vec::new();
                covered(&mut tpairs.iter().filter(|(_, fv, tv)| fv == tv).map(|(l, _, _)| l.slot()));
                for (l, fv, _) in tpairs.into_iter().filter(|(_, fv, tv)| fv != tv) {
                    if self.locked_for(to.src, l, to.section) {
                        locked = true;
                    } else {
                        out.push(wrap(Action::SetText(to.section, l.id, fv)));
                        covered(&mut std::iter::once(l.slot()));
                    }
                }
                let mut left = self.copy_txn.copy_skipped.get();
                left.locked += usize::from(locked);
                self.copy_txn.copy_skipped.set(left);
                return out;
            }
            let pairs: Vec<(&Setting, i64, i64)> = linked.iter().filter_map(|l| Some((l, self.col_value(from, l)?, self.col_value(to, l)?))).collect();
            if pairs.iter().all(|(_, v, cur)| v == cur) {
                covered(&mut pairs.iter().map(|(l, _, _)| l.slot()));
                return Vec::new();
            }
            let checks: Vec<&Setting> = pairs.iter().map(|(l, _, _)| *l).collect();
            let src = self.set_for(from.src);
            if !check_guards(&checks, src) {
                return Vec::new();
            }
            let mut left = self.copy_txn.copy_skipped.get();
            let sys = self.system_in_src(to.src, to.section);
            let (mut locked, mut other) = (false, false);
            let mut out = Vec::new();
            covered(&mut pairs.iter().filter(|(_, v, cur)| v == cur).map(|(l, _, _)| l.slot()));
            for (l, v, _) in pairs.into_iter().filter(|(_, v, cur)| v != cur) {
                if self.locked_for(to.src, l, to.section) {
                    locked = true;
                } else if l.other_system(v, sys.as_deref()).is_some() {
                    other = true;
                } else {
                    out.push(wrap(Action::Set(to.section, l.slot(), v)));
                    covered(&mut std::iter::once(l.slot()));
                }
            }
            left.locked += usize::from(locked);
            left.other_system += usize::from(other);
            self.copy_txn.copy_skipped.set(left);
            return out;
        }
        // Cross-mode or mixed-column copy path: resolve each column's own record per mode/section.
        let cols_ctx = if self.any_mode_col(&[from, to]) { vec![from, to] } else { self.cols.clone() };
        let lead = &linked[0];
        if !self.col_present(&cols_ctx, from, lead) || !self.col_present(&cols_ctx, to, lead) {
            return Vec::new();
        }
        let wrap = |a: Action| if to.src == Src::B { Action::For(Src::B, Box::new(a)) } else { a };
        let mut with_other: Vec<Setting>;
        let parts: &[Setting] = match self.fraction_of(lead).filter(|_| self.compare_why(self.col_record(&cols_ctx, to, lead)).is_none()) {
            None => linked,
            Some((num, den, _)) => {
                let frac_parts = [num, den];
                let pairs: Vec<(Setting, Setting)> = frac_parts.iter()
                    .map(|p| (self.col_record(&cols_ctx, from, p).clone(), self.col_record(&cols_ctx, to, p).clone()))
                    .collect();
                if pairs.iter().all(|(sr, dr)| (from.src == to.src && from.section == to.section && sr.key == dr.key) || self.col_value(from, sr) == self.col_value(to, dr)) {
                    return Vec::new();
                }
                let whole = pairs.iter().all(|(sr, dr)| {
                    self.col_value(from, sr).is_some()
                        && self.col_value(to, dr).is_some()
                        && !self.locked_for(to.src, dr, to.section)
                        && self.shape_ok_for_src(sr, from.section, from.src)
                        && self.shape_ok_for_src(dr, to.section, to.src)
                });
                let shown = self.copy_txn.copy_shown.borrow().as_ref().is_none_or(|keys| frac_parts.iter().all(|p| keys.contains(&p.key)));
                if !whole || !shown {
                    let mut left = self.copy_txn.copy_skipped.get();
                    left.fraction += 1;
                    self.copy_txn.copy_skipped.set(left);
                    return Vec::new();
                }
                with_other = linked.to_vec();
                with_other.extend(frac_parts.into_iter().filter(|p| !linked.iter().any(|l| l.key == p.key)));
                &with_other
            }
        };
        let mut actions = Vec::new();
        let mut left = self.copy_txn.copy_skipped.get();
        let sys = self.system_in_src(to.src, to.section);
        let (mut locked_hit, mut other_hit) = (false, false);
        for part in parts {
            let sr = self.col_record(&cols_ctx, from, part);
            let dr = self.col_record(&cols_ctx, to, part);
            if from.src == to.src && from.section == to.section && sr.key == dr.key {
                continue;
            }
            if !kept_in(sr, from.section) || !kept_in(dr, to.section) {
                continue;
            }
            if self.place_why(dr).is_some() {
                left.places += 1;
                continue;
            }
            if self.expert_why(dr).is_some() {
                left.expert += 1;
                continue;
            }
            if !self.shape_ok_for_src(sr, from.section, from.src) || !self.shape_ok_for_src(dr, to.section, to.src) {
                left.shape += 1;
                continue;
            }
            if dr.text.is_some() {
                let Some(st) = self.col_text(from, sr) else { continue };
                if self.col_text(to, dr).as_deref() == Some(st.as_str()) {
                    continue;
                }
                if self.locked_for(to.src, dr, to.section) {
                    locked_hit = true;
                } else {
                    actions.push(wrap(Action::SetText(to.section, dr.id, st)));
                    self.copy_txn.rows_set.borrow_mut().push((to.section, dr.slot()));
                }
                continue;
            }
            let (Some(sv), Some(dv)) = (self.col_value(from, sr), self.col_value(to, dr)) else { continue };
            if sv == dv {
                self.copy_txn.rows_set.borrow_mut().push((to.section, dr.slot()));
                continue;
            }
            if self.locked_for(to.src, dr, to.section) {
                locked_hit = true;
            } else if dr.other_system(sv, sys.as_deref()).is_some() {
                other_hit = true;
            } else {
                actions.push(wrap(Action::Set(to.section, dr.slot(), sv)));
                self.copy_txn.rows_set.borrow_mut().push((to.section, dr.slot()));
            }
        }
        left.locked += usize::from(locked_hit);
        left.other_system += usize::from(other_hit);
        self.copy_txn.copy_skipped.set(left);
        actions
    }

    /// The window's Compare rows: those of its Menu entry (`compare_key`) in the camera's menu it shows
    /// (`compare_menu`), for its search (the view uses `compare_rows`; the tests compare with it).
    #[cfg(test)]
    pub(crate) fn matrix_rows(&self) -> Vec<(String, String, Vec<Setting>)> {
        (*self.compare_rows(self.compare_menu().as_deref(), &self.compare_key(), &self.search)).clone()
    }

    /// The compare rows as before menus (no camera menu) for a search `q` (empty: every setting) and a tab's entry of the
    /// Menu (None: All settings): what the Memories page, a recall, the page's copy and the tests build on, whatever
    /// menu the window shows.
    pub(crate) fn matrix_rows_for(&self, q: &str, tab: Option<&str>) -> Vec<(String, String, Vec<Setting>)> {
        (*self.matrix_rows_shared(q, tab)).clone()
    }

    /// `matrix_rows_for` without a copy (`compare_rows` with no camera menu, without the records a Main tile shows that
    /// the live settings' rows leave out).
    pub(crate) fn matrix_rows_shared(&self, q: &str, tab: Option<&str>) -> std::rc::Rc<Vec<Row>> {
        self.rows_with(None, &tab.filter(|t| !t.is_empty()).map_or(BarKey::All, |t| BarKey::Tab(t.to_string())), q, false, None, None)
    }

    /// The camera's menu Compare shows: the one the Menu shows (`menu_shown`), one choice for Edit and Compare; None
    /// without menus.
    pub(crate) fn compare_menu(&self) -> Option<String> {
        self.menu_shown()
    }

    /// The window's Compare entry of the Menu (`compare_entry`): a key, so a tab named as the Main page or My Menu is
    /// never taken for them.
    pub(crate) fn compare_key(&self) -> BarKey {
        self.cmp_mem.compare_entry.clone()
    }

    /// Compare's rows of Menu entry `entry` in the camera's menu `menu`, for the search `q`: the one list the window
    /// draws, counts on its bar (`compare_bar`), exports and merges over, and the page answers with. In a menu (one of
    /// `menus`), as Edit shows that entry there (`entry_rows`): its groups and rows in the camera's layout and order in
    /// that menu, each row bound to the record of the mode the open file was saved in (`compare_record`: whichever
    /// menu is viewed, every column shows that mode's copy, or the live record where the mode is
    /// not known). Without one, All settings shows the rows (`build_matrix_rows`), a tab,
    /// Other, the entry for what the menus do not hold or My Menu those of them Edit lists under it (its tab as laid
    /// out, `menu_entry_of`, or `off_menu`), under its name, so each row is under one entry; Main its tiles' settings
    /// (`entry_rows`). Every record a Main tile shows is All's too, under the entry that shows it (`tile_records`). Kept
    /// for what they were worked out for (`RowsKey`), so a frame does not work them out again.
    pub(crate) fn compare_rows(&self, menu: Option<&str>, entry: &BarKey, q: &str) -> std::rc::Rc<Vec<Row>> {
        self.compare_rows_in(menu, entry, q, &self.cols)
    }

    /// `compare_rows` for the columns `cols` (the page's own, a copy's, a merge's): with the settings only the memories
    /// keep where a memory of the menu is among them (`lists_memory_settings`), as Edit lists them for that memory.
    pub(crate) fn compare_rows_in(&self, menu: Option<&str>, entry: &BarKey, q: &str, cols: &[Col]) -> std::rc::Rc<Vec<Row>> {
        if !self.any_mode_col(cols) {
            return self.rows_with(menu, entry, q, true, self.memory_column(menu, cols), Some(cols));
        }
        let mut mode_cols: Vec<String> = Vec::new();
        let mut has_unscoped_col = false;
        let scope_mem_menus = !self.expert_hidden_settings() && self.camera_layout();
        for c in cols {
            let col_menu = if scope_mem_menus {
                self.col_effective_menu(*c)
            } else {
                self.col_mode_name(*c)
            };
            if let Some(m) = col_menu {
                if !mode_cols.iter().any(|x| x == m) {
                    mode_cols.push(m.to_string());
                }
            } else {
                has_unscoped_col = true;
            }
        }
        if self.expert_hidden_settings() || has_unscoped_col || mode_cols.is_empty() {
            for m in self.menus() {
                if !mode_cols.iter().any(|x| x == &m.name) {
                    mode_cols.push(m.name.clone());
                }
            }
        }
        let all_mem = !cols.is_empty() && cols.iter().all(|c| c.section > 0);
        let has_mem = cols.iter().any(|c| c.section > 0);
        let iq_key = self.compare_active_cache_key(Some(cols));
        let key: RowsKey = (
            self.schema_gen,
            Self::query(q),
            None,
            entry.clone(),
            (self.expert_mode_copies(), self.expert_hidden_settings()),
            self.camera_layout(),
            false,
            self.rows_files_key(q),
            false,
            None,
            Some((mode_cols.clone(), all_mem, has_mem)),
            iq_key,
        );
        if let Some((_, rows)) = self.caches.rows_cache.borrow().iter().find(|(k, _)| *k == key) {
            return rows.clone();
        }
        let mut built = self.unified_mode_union_rows(entry, q, &mode_cols, all_mem, has_mem);
        if let Some(filtered) = self.filter_compare_iq_rows(&built, cols) {
            built = filtered;
        }
        if let Some(filtered) = self.filter_compare_active_rows(&built, cols) {
            built = filtered;
        }
        let rows = std::rc::Rc::new(built);
        let mut cache = self.caches.rows_cache.borrow_mut();
        if cache.len() >= ROWS_KEPT { cache.remove(0); }
        cache.push((key, rows.clone()));
        rows
    }

    /// All candidate Compare rows for `cols` without active-mode `Image Quality Settings` filtering
    /// (used as a fallback when an API request explicitly names a setting key).
    pub(crate) fn compare_all_rows_unfiltered(&self, cols: &[Col]) -> std::rc::Rc<Vec<Row>> {
        if !self.any_mode_col(cols) {
            return self.rows_with(None, &BarKey::All, "", true, self.memory_column(None, cols), None);
        }
        let all_mem = !cols.is_empty() && cols.iter().all(|c| c.section > 0);
        let has_mem = cols.iter().any(|c| c.section > 0);
        let mode_cols: Vec<String> = self.menus().iter().map(|m| m.name.clone()).collect();
        std::rc::Rc::new(self.unified_mode_union_rows(&BarKey::All, "", &mode_cols, all_mem, has_mem))
    }

    /// Whether Compare lists the settings only the memories keep (`area` "set": a slot's focus frames, its stored
    /// exposure and mode): with a memory among the columns `cols`, in menu `menu` one Edit offers there (`menu_sets`: a
    /// memory of one of the menu's modes, any in Expert mode; without menus any memory). The live settings hold none of
    /// them, so with the live settings alone they are listed nowhere.
    pub(crate) fn lists_memory_settings(&self, menu: Option<&str>, cols: &[Col]) -> bool {
        self.memory_column(menu, cols).is_some()
    }

    /// The set of the first column that makes Compare list the settings only the memories keep (`lists_memory_settings`),
    /// whose rows Edit lists for them.
    fn memory_column(&self, menu: Option<&str>, cols: &[Col]) -> Option<usize> {
        let offered = menu.filter(|m| self.menu_named(m).is_some()).map(|m| self.menu_sets(Some(m)));
        cols.iter().map(|c| c.section).find(|&s| s != 0 && s < self.n_sections() && offered.as_ref().is_none_or(|o| o.contains(&s)))
    }

    /// Compare's line under a search that finds settings only the memories keep where no memory of the menu is a
    /// column (`lists_memory_settings`), so none is shown: how many, and what shows them. None otherwise.
    pub(crate) fn compare_memory_note(&self, menu: Option<&str>, q: &str, cols: &[Col]) -> Option<String> {
        let q = Self::query(q);
        if q.is_empty() || self.lists_memory_settings(menu, cols) {
            return None;
        }
        let menu = menu.filter(|m| self.menu_named(m).is_some());
        let n = self.schema.settings.iter()
            .filter(|s| s.area == "set" && (self.expert_hidden_settings() || !Self::expert_only(s)) && Self::matches_query(s, &q))
            .filter(|s| menu.is_none_or(|m| self.menus_of(s).iter().any(|x| x == m) || self.menus_of(s).is_empty()))
            .count();
        (n > 0).then(|| {
            let whose = if menu.is_some() { "a memory of this menu" } else { "a memory" };
            format!("{n} setting(s) that match are kept only in the memories: they are shown when {whose} is one of the columns.")
        })
    }

    /// Rows for the Memories page (`area == "set"` included alongside shared live/memory settings, with combined fractions).
    #[cfg(test)]
    pub(crate) fn memory_page_rows_shared(&self, q: &str) -> std::rc::Rc<Vec<Row>> {
        let mem = (self.n_sections() > 1).then_some(1);
        self.rows_with(None, &BarKey::All, q, true, mem, None)
    }

    /// Build a File A column for the Memories page, pinning `Live` (`section == 0`) to `mode_hint`'s
    /// camera menu (`Still`, `Movie`, `S&Q`, …) so split per-mode settings resolve the exact same
    /// record as Compare's `Stills: Live` / `Movie: Live` columns.
    pub(crate) fn memory_col(&self, sec: usize, mode_hint: Option<&str>) -> Col {
        if sec == 0 {
            let live_mode_idx = mode_hint
                .and_then(|m| self.schema.camera.menu_of_mode(m))
                .and_then(|md| self.mode_index(&md.name));
            Col::with_mode(Src::A, 0, live_mode_idx)
        } else {
            Col::a(sec)
        }
    }

    /// Rows for a single shooting-mode bank on the Memories page, built through `compare_rows_in`
    /// with mode-pinned `Live` so Memories and Compare share identical row ordering, fraction
    /// collapsing, `Image Quality Settings` active-mode filtering, and dormant-row filtering.
    pub(crate) fn memory_page_rows_for_mode(&self, q: &str, mode_hint: Option<&str>) -> std::rc::Rc<Vec<Row>> {
        let mut bank_cols = vec![self.memory_col(0, mode_hint)];
        for sec in 1..self.n_sections() {
            if mode_hint.is_none_or(|m| self.schema.camera.memory_mode(sec) == Some(m)) {
                bank_cols.push(Col::a(sec));
            }
        }
        self.memory_page_rows_for_cols(q, mode_hint, &bank_cols)
    }

    /// Rows for the Memories page scoped to the actively displayed columns `cols` (for example
    /// `[Still · Live, 1, 2, 3]` or `[1, 2, 3]` when `Live` is toggled off), matching Compare.
    pub(crate) fn memory_page_rows_for_cols(&self, q: &str, mode_hint: Option<&str>, cols: &[Col]) -> std::rc::Rc<Vec<Row>> {
        if cols.is_empty() {
            return self.memory_page_rows_for_mode(q, mode_hint);
        }
        let any_mode = self.any_mode_col(cols);
        let eff_menu = (!any_mode)
            .then(|| {
                mode_hint
                    .and_then(|m| self.schema.camera.menu_of_mode(m))
                    .map(|m| m.name.as_str())
                    .or_else(|| cols.iter().find(|c| c.section > 0).and_then(|c| self.col_effective_menu(*c)))
            })
            .flatten();
        self.compare_rows_in(eff_menu, &BarKey::All, q, cols)
    }

    /// `compare_rows`, with the records a Main tile shows that the live settings' rows leave out (`tiles`) or without
    /// them (`matrix_rows_for`: the Memories page and a recall compare the sets' own rows).
    fn rows_with(&self, menu: Option<&str>, entry: &BarKey, q: &str, tiles: bool, mem: Option<usize>, iq_cols: Option<&[Col]>) -> std::rc::Rc<Vec<Row>> {
        let menu = menu.filter(|m| self.menu_named(m).is_some());
        let iq_key = self.compare_active_cache_key(iq_cols);
        let key: RowsKey = (
            self.schema_gen,
            Self::query(q),
            menu.map(str::to_string),
            entry.clone(),
            (self.expert_mode_copies(), self.expert_hidden_settings()),
            self.camera_layout(),
            tiles,
            self.rows_files_key(q),
            mem.is_some(),
            self.compare_saved_mode(),
            None,
            iq_key,
        );
        if let Some((_, rows)) = self.caches.rows_cache.borrow().iter().find(|(k, _)| *k == key) {
            return rows.clone();
        }
        let under = |s: &Setting, t: &str| self.entry_here(s) == t;
        let named = |t: String| -> Vec<Row> {
            self.rows_with(None, &BarKey::All, q, tiles, mem, iq_cols).iter().filter(|r| under(&r.2[0], &t)).map(|(_, g, linked)| (t.clone(), g.clone(), linked.clone())).collect()
        };
        let rows = match (menu, entry) {
            (Some(m), e) => self.rebind_rows(self.entry_rows_in(Some(m), e, &key.1, mem), m),
            (None, BarKey::All) => {
                let mut rows = self.build_matrix_rows(&key.1, None, mem.is_some());
                // a tile's record that those rows hold already (a memory's, with a memory column) is not listed twice
                let held: std::collections::HashSet<String> = rows.iter().flat_map(|r| r.2.iter().map(|s| s.key.clone())).collect();
                // the records a Main tile shows that those rows leave out, each beside its group (`tile_records`)
                // (a memory's record only with a memory column: the live settings hold none of it)
                for s in self.tile_records(&key.1).into_iter().filter(|s| tiles && !held.contains(&s.key) && (mem.is_some() || s.area != "set")) {
                    let at = rows.iter().rposition(|r| r.0 == s.tab && r.1 == s.group).or_else(|| rows.iter().rposition(|r| r.0 == s.tab)).map_or(rows.len(), |i| i + 1);
                    rows.insert(at, (s.tab.clone(), s.group.clone(), vec![s]));
                }
                rows
            }
            (None, BarKey::Tab(t)) => named(t.clone()),
            (None, BarKey::MyMenu) => named(self.schema.camera.text.my_menu_name().to_string()),
            (None, BarKey::Main) => self.entry_rows_in(None, &BarKey::Main, &key.1, mem),
        };
        let mut rows = self.collapse_fraction_rows(rows);
        if let Some(cols) = iq_cols {
            if let Some(filtered) = self.filter_compare_iq_rows(&rows, cols) {
                rows = filtered;
            }
            if let Some(filtered) = self.filter_compare_active_rows(&rows, cols) {
                rows = filtered;
            }
        }
        let rows = std::rc::Rc::new(rows);
        let mut cache = self.caches.rows_cache.borrow_mut();
        if cache.len() >= ROWS_KEPT { cache.remove(0); }
        cache.push((key, rows.clone()));
        rows
    }

    /// The shooting mode the open file was saved in (`set_mode` of the live settings, its `camera.live_mode` record):
    /// the mode every Compare column binds its rows by, whichever menu is viewed. None where it is not known - no
    /// `camera.live_mode`, or its record holds a value no mode names - and the rows fall back to the live record.
    pub(crate) fn compare_saved_mode(&self) -> Option<String> {
        self.set_mode(0).or_else(|| (self.doc.is_none()).then(|| self.set_mode_in(Src::B, 0)).flatten())
    }

    /// The record a Compare row shows in place of `s` (a row's placed record or a definition's setting): for a setting
    /// the camera keeps copies of, the copy of the file's saved mode (`compare_saved_mode`) - or the setting itself,
    /// the live record, where the mode is not known or no copy names it - in whatever menu is viewed, never the menu's
    /// own mode's. None where the row holds that record already, or the camera keeps no copies of the setting. A swapped
    /// record keeps the row's place, as `listed` places the record it binds.
    pub(crate) fn compare_record(&self, s: &Setting, menu: &str) -> Option<Setting> {
        let d = self.main_of(s).unwrap_or_else(|| self.def_of(s));
        if d.copies.is_empty() {
            return None;
        }
        let target = if self.compare_saved_mode().is_some() {
            self.copy_for_menu(d, menu).unwrap_or(d)
        } else {
            d
        };
        if target.key == s.key {
            return None;
        }
        let mut b = target.place_in(menu);
        (b.name, b.tab, b.group, b.row, b.row_at, b.row_icons, b.row_tab, b.row_group, b.under_option) = (s.name.clone(), s.tab.clone(), s.group.clone(), s.row.clone(), s.row_at.clone(), s.row_icons.clone(), s.row_tab.clone(), s.row_group.clone(), s.under_option.clone());
        Some(b)
    }

    /// Rebinds `entry_rows_in` rows using `compare_record`: when a file's saved mode is known, each menu shows
    /// its own mode's copy (`Still` -> Stills, `Movie`/`S&Q` -> Movie); otherwise it falls back to the live record.
    /// Expert mode lists each record as a row of its own and binds nothing, so its rows stay untouched.
    fn rebind_rows(&self, rows: Vec<Row>, menu: &str) -> Vec<Row> {
        if self.expert_mode_copies() {
            return rows;
        }
        rows.into_iter().map(|(t, g, linked)| (t, g, linked.into_iter().map(|s| self.compare_record(&s, menu).unwrap_or(s)).collect())).collect()
    }

    /// The label of the copy a Compare row of `s` shows in menu `menu`, the page's row
    /// field `"mode"`: the bound copy's primary mode (`Still` -> `"Stills"`, `Movie`/`S&Q` -> `"Movie"`), else `"Live"`
    /// when falling back to the live record.
    pub(crate) fn compare_mode_label(&self, s: &Setting, menu: Option<&str>) -> Option<String> {
        let m = menu?;
        if self.expert_mode_copies() {
            return None;
        }
        let d = self.main_of(s).unwrap_or_else(|| self.def_of(s));
        if d.copies.is_empty() {
            return None;
        }
        Some(if self.compare_saved_mode().is_some() {
            self.copy_for_menu(d, m)
                .and_then(|c| c.copy_for.first().cloned())
                .unwrap_or_else(|| "Live".to_string())
        } else {
            "Live".to_string()
        })
    }

    /// Outside Expert technical details and Flat list mode, collapse the two halves of each fraction tile (`fraction_of`)
    /// into a single combined row (`[numerator, denominator]`) so Shutter Speed appears as one photographer-friendly row instead
    /// of raw halves.
    pub(crate) fn collapse_fraction_rows(&self, rows: Vec<Row>) -> Vec<Row> {
        if self.expert_tech_details() || self.prefs.flat_list {
            return rows;
        }
        let mut seen: std::collections::HashSet<String> = Default::default();
        let mut out = Vec::with_capacity(rows.len());
        for (tab, group, linked) in rows {
            if let Some((n, d, _)) = linked.first().and_then(|s| self.fraction_of(s)) {
                if !seen.insert(n.key.clone()) {
                    continue;
                }
                let place = |part: Setting| match linked[0].shown_in.as_deref() {
                    Some(m) => {
                        let p = part.place_in(m);
                        self.compare_record(&p, m).unwrap_or(p)
                    }
                    None => part,
                };
                out.push((tab, group, vec![place(n), place(d)]));
            } else {
                out.push((tab, group, linked));
            }
        }
        out
    }

    /// Candidate 3rd-level sub-section heading for a setting inside a multi-panel group (`Compare` & `All settings`).
    pub(crate) fn candidate_sub_section(
        group: &str,
        s: &Setting,
        ui_spec: Option<&camset_editor::schema::CameraUi>,
    ) -> Option<String> {
        if let Some(u) = ui_spec {
            for p in &u.panels {
                if p.kind == "fn_menu" {
                    if let Some(fg) = p.fn_groups.iter().find(|g| {
                        g.upper.iter().chain(&g.lower).any(|k| k.as_deref() == Some(s.key.as_str()))
                    }) {
                        if !fg.label.is_empty() && !fg.label.eq_ignore_ascii_case(group) {
                            return Some(fg.label.clone());
                        }
                    }
                } else if p.kind == "custom_keys" && p.controls.iter().any(|c| c.key == s.key) {
                    if s.row_words(0).is_some() && !s.row.is_empty() {
                        let r0_raw = crate::menu_rows::drawn(&s.row[0]);
                        if !r0_raw.is_empty() && !r0_raw.eq_ignore_ascii_case(group) {
                            return Some(crate::menu_rows::with_words(&s.row[0], s.row_words(0)));
                        }
                    }
                    if let Some(h) = p.heading.last().filter(|h| !h.is_empty() && !h.eq_ignore_ascii_case(group)) {
                        if let Some(dl) = p.display_label.as_deref().filter(|d| !d.is_empty()) {
                            return Some(format!("{h} ({dl})"));
                        }
                        if let Some((pfx, _)) = s.name.split_once(':') {
                            let clean_pfx = pfx.split(" [").next().unwrap_or(pfx).trim();
                            if let (Some(a), Some(b)) = (clean_pfx.rfind('('), clean_pfx.rfind(')')) {
                                if a < b {
                                    return Some(format!("{h} ({})", clean_pfx[a + 1..b].trim()));
                                }
                            }
                        }
                        return Some(h.clone());
                    }
                }
            }
        }
        if !s.row.is_empty() {
            let r0_raw = crate::menu_rows::drawn(&s.row[0]);
            let r0 = crate::menu_rows::with_words(&s.row[0], s.row_words(0));
            if !r0_raw.is_empty()
                && !r0_raw.eq_ignore_ascii_case(group)
                && (s.row.len() >= 2 || s.row_words(0).is_some() || !r0_raw.eq_ignore_ascii_case(&s.name))
            {
                return Some(r0);
            }
        }
        if let Some((pfx, _)) = s.name.split_once(": ") {
            let clean_pfx = pfx.split(" [").next().unwrap_or(pfx).trim();
            if !clean_pfx.is_empty()
                && !clean_pfx.eq_ignore_ascii_case(group)
                && clean_pfx.chars().filter(|&c| c == '(').count()
                    == clean_pfx.chars().filter(|&c| c == ')').count()
            {
                return Some(clean_pfx.to_string());
            }
        }
        None
    }

    /// Resolve collapsible sub-section labels for one group's settings, gating to genuinely large multi-panel groups
    /// (`>= 12` rows with `>= 2` distinct sections of `>= 4` items) and enforcing contiguous unique section runs.
    pub(crate) fn resolve_group_sub_sections(
        group: &str,
        settings: &[&Setting],
        ui_spec: Option<&camset_editor::schema::CameraUi>,
    ) -> Vec<Option<String>> {
        if settings.len() < 12 {
            return vec![None; settings.len()];
        }
        let mut raw: Vec<Option<String>> = settings.iter().map(|s| Self::candidate_sub_section(group, s, ui_spec)).collect();
        let mut counts: std::collections::HashMap<String, usize> = Default::default();
        for sub in raw.iter().flatten() {
            *counts.entry(sub.clone()).or_default() += 1;
        }
        let major_count = counts.values().filter(|&&c| c >= 4).count();
        if major_count < 2 {
            return vec![None; settings.len()];
        }
        for item in &mut raw {
            if let Some(sub) = item.as_ref() {
                if counts.get(sub).copied().unwrap_or(0) < 3 {
                    *item = None;
                }
            }
        }
        let mut last: Option<String> = None;
        let mut finished: std::collections::HashSet<String> = Default::default();
        for item in &mut raw {
            if *item != last {
                if let Some(prev) = last.take() {
                    finished.insert(prev);
                }
            }
            if let Some(cur) = item {
                if finished.contains(cur.as_str()) {
                    *item = None;
                } else {
                    last = Some(cur.clone());
                }
            }
        }
        raw
    }

    /// Resolve sub-section headings across a full ordered `Row` slice per `(tab, group)` before diff filtering.
    pub(crate) fn resolve_rows_sub_sections(
        rows: &[Row],
        ui_spec: Option<&camset_editor::schema::CameraUi>,
    ) -> Vec<Option<String>> {
        let mut out = vec![None; rows.len()];
        let mut by_tg: std::collections::HashMap<(&str, &str), Vec<usize>> = Default::default();
        for (i, (t, g, _)) in rows.iter().enumerate() {
            by_tg.entry((t.as_str(), g.as_str())).or_default().push(i);
        }
        for ((_, group), idxs) in by_tg {
            if idxs.len() < 12 {
                continue;
            }
            let leads: Vec<&Setting> = idxs.iter().map(|&i| &rows[i].2[0]).collect();
            let resolved = Self::resolve_group_sub_sections(group, &leads, ui_spec);
            for (i, sub) in idxs.into_iter().zip(resolved) {
                out[i] = sub;
            }
        }
        out
    }

    /// A Compare row's title, the window's and the page's: its context-complete flat title (`flat_setting_title`), and
    /// under Main the tile's label first where that title does not begin with it, so a row says what it is part of.
    pub(crate) fn compare_title(&self, row: &Row) -> String {
        self.compare_title_in(&self.cols, row)
    }

    pub(crate) fn compare_title_in(&self, cols: &[Col], row: &Row) -> String {
        if let Some((_, _, caption)) = self.combined_fraction(&row.2[0]) {
            return caption;
        }
        let is_main = row.0 == self.schema.camera.text.main_title();
        if let Some(iq_title) = self.compare_iq_row_title(cols, is_main, &row.1, &row.2[0]) {
            return iq_title;
        }
        if self.is_mymenu_place(&row.2[0]) {
            let title = self.setting_title(&row.2[0]);
            let prefix = format!("{}: ", row.1);
            if let Some(rest) = title.strip_prefix(&prefix) {
                let mut chs = rest.chars();
                if let Some(first) = chs.next() {
                    return format!("{}{}", first.to_uppercase(), chs.as_str());
                }
            }
            return title;
        }
        if is_main {
            let title = self.setting_title(&row.2[0]);
            return if !title.to_lowercase().starts_with(&row.1.to_lowercase()) {
                format!("{}: {title}", row.1)
            } else {
                title
            };
        }
        self.flat_setting_title(&row.1, &row.2[0])
    }

    /// Whether a row differs between the columns `cols` (the first the baseline): a later column that keeps the setting
    /// holds another value (`RowInfo::differs`).
    pub(crate) fn row_differs(&self, cols: &[Col], s: &Setting) -> bool {
        let exclude_empty = self.compare_active_filter_enabled() && cols.iter().any(|c| !self.col_is_unedited_empty(*c));
        let active_col = |c: &Col| !exclude_empty || !self.col_is_unedited_empty(*c);
        if !self.any_mode_col(cols) {
            // the row's baseline is the first active column that keeps the setting (`RowInfo::base`)
            let Some(at) = cols.iter().position(|c| active_col(c) && kept_in(s, c.section)) else { return false };
            if let Some((n, d, _)) = self.combined_fraction(s) {
                let b = (self.col_value(cols[at], &n), self.col_value(cols[at], &d));
                return cols[at + 1..].iter().any(|c| active_col(c) && kept_in(s, c.section) && (self.col_value(*c, &n), self.col_value(*c, &d)) != b);
            }
            return cols[at + 1..].iter().any(|c| active_col(c) && kept_in(s, c.section) && !self.col_eq(*c, cols[at], s));
        }
        let Some(at) = cols.iter().position(|c| active_col(c) && self.col_present(cols, *c, s)) else { return false };
        if let Some((n, d, _)) = self.combined_fraction(s) {
            let bn = self.col_record(cols, cols[at], &n);
            let bd = self.col_record(cols, cols[at], &d);
            let b = (self.col_value(cols[at], bn), self.col_value(cols[at], bd));
            return cols[at + 1..].iter().any(|c| {
                active_col(c) && self.col_present(cols, *c, s) && {
                    let cn = self.col_record(cols, *c, &n);
                    let cd = self.col_record(cols, *c, &d);
                    (self.col_value(*c, cn), self.col_value(*c, cd)) != b
                }
            });
        }
        let br = self.col_record(cols, cols[at], s);
        cols[at + 1..].iter().any(|c| {
            active_col(c) && self.col_present(cols, *c, s) && {
                let cr = self.col_record(cols, *c, s);
                if cr.text.is_some() || br.text.is_some() {
                    self.col_text(*c, cr) != self.col_text(cols[at], br)
                } else {
                    self.col_value(*c, cr) != self.col_value(cols[at], br)
                }
            }
        })
    }

    /// Compare's entries of the Menu in the camera's menu `menu`, for the search `q`, the window's and the page's
    /// alike: "All settings", then Main, My Menu, the tabs, Other and the entry for what the menus do not hold as Edit
    /// lists them (`bar_keys`), each with how many rows it lists (`compare_rows`) and as its badge how many of them
    /// differ (`differs`, given a row's leading record).
    pub(crate) fn compare_bar(&self, menu: Option<&str>, q: &str, differs: &dyn Fn(&Setting) -> bool) -> Vec<BarEntry> {
        self.compare_bar_in(menu, q, &self.cols, differs)
    }

    /// `compare_bar` for the columns `cols` (the page's), whose memories decide the rows (`compare_rows_in`).
    pub(crate) fn compare_bar_in(&self, menu: Option<&str>, q: &str, cols: &[Col], differs: &dyn Fn(&Setting) -> bool) -> Vec<BarEntry> {
        let menu = (!self.any_mode_col(cols)).then_some(menu).flatten().filter(|m| self.menu_named(m).is_some());
        let off = self.schema.camera.text.off_menu_name();
        let mut keys = self.bar_keys(true, 0, menu, q, false);
        if self.lists_memory_settings(menu, cols) {
            for t in self.menu_tabs() {
                let bk = BarKey::Tab(t);
                if !keys.contains(&bk) && !self.compare_rows_in(menu, &bk, q, cols).is_empty() {
                    let pos = keys.iter().position(|x| matches!(x, BarKey::All)).unwrap_or(keys.len());
                    keys.insert(pos, bk);
                }
            }
        }
        keys.into_iter().map(|key| {
            let rows = self.compare_rows_in(menu, &key, q, cols);
            let (count, badge) = (Some(rows.len()), rows.iter().filter(|r| differs(&r.2[0])).count());
            let (label, color, hover) = match &key {
                BarKey::All => (ALL_SETTINGS.to_string(), None, None),
                BarKey::Main => (self.schema.camera.text.main_title().to_string(), None, None),
                BarKey::MyMenu => {
                    let name = self.schema.camera.text.my_menu_name();
                    (name.to_string(), Some(tab_color(&self.schema.camera, name)), None)
                }
                BarKey::Tab(t) => (t.clone(), Some(tab_color(&self.schema.camera, t)), (t == off).then(|| Self::off_menu_hover().to_string())),
            };
            BarEntry { key, label, color, hover, count, badge }
        }).collect()
    }

    /// How many rows differ in each of the camera's menus (`menus`, in their order), every setting it lists with the
    /// search `q` (`compare_rows` of All settings): the counts the menu buttons show in Compare.
    pub(crate) fn menu_differences(&self, q: &str, differs: &dyn Fn(&Setting) -> bool) -> Vec<usize> {
        self.menu_differences_in(q, &self.cols, differs)
    }

    /// `menu_differences` for the columns `cols` (the page's).
    pub(crate) fn menu_differences_in(&self, q: &str, cols: &[Col], differs: &dyn Fn(&Setting) -> bool) -> Vec<usize> {
        self.menus().iter().map(|m| self.compare_rows_in(Some(&m.name), &BarKey::All, q, cols).iter().filter(|r| differs(&r.2[0])).count()).collect()
    }

    /// Work out the compare matrix's rows as before menus: the live settings matching `q` (lower case) in `tab` (its own
    /// tab; None: every tab), in menu order, one row
    /// per setting as the Edit page has it (`same_row`): the records the editor writes together are one row, whole
    /// whatever the search or the tab leaves out, so a copy takes them all, as Edit's and the page's changes do; each
    /// Picture Profile's parameter is a row of its own under its profile's group, and a copy the camera keeps of a
    /// setting is never in that setting's row. Each group kept together where it first appears.
    /// With `mem`, the settings only the memories keep too (`lists_memory_settings`).
    pub(crate) fn build_matrix_rows(&self, q: &str, tab: Option<&str>, mem: bool) -> Vec<Row> {
        let my_menu_name = self.schema.camera.text.my_menu_name();
        let tab_idx: std::collections::HashMap<&str, usize> = self.schema.tabs.iter().enumerate().map(|(i, t)| (t.as_str(), i + 1)).collect();
        let tab_idx = |t: &str| if self.has_mymenu_page() && t == my_menu_name { 0 } else { tab_idx.get(t).copied().unwrap_or(99) };
        // My Menu's places in Expert mode or out of it, as its page shows them, which a search finds as `place_rows` does;
        // the settings only the memories keep with a memory column (`mem`)
        let show_noc = self.expert_hidden_settings();
        let shown = |s: &&Setting| (s.area == "global" || (mem && s.area == "set")) && (show_noc || (!Self::expert_only(s) && !s.not_on_camera()) || self.is_mymenu_place(s));
        let mut list: Vec<&Setting> = self.schema.settings.iter().filter(shown)
            .filter(|s| q.is_empty() || if self.is_mymenu_place(s) { self.place_found(s, q) } else { Self::matches_query(s, q) })
            .filter(|s| tab.is_none_or(|t| s.tab == t))
            .collect();
        // the camera's order over every setting (`menu_rank`), never the menu the window shows: these rows are cached
        // without it (`RowsKey`). Keep My Menu places (in `my_menu.records` / `index` order) before non-place
        // settings on the My Menu tab (`place_rows` before tab settings).
        let rank = self.camera_layout().then(|| self.menu_rank());
        let at = |s: &Setting| rank.as_ref().and_then(|r| r.get(&s.key).copied()).unwrap_or(s.order);
        let mm_records: &[u16] = self.schema.camera.my_menu.as_ref().map_or(&[], |m| m.records.as_slice());
        let mm_pos = |s: &Setting| {
            if self.is_mymenu_place(s) {
                (0u8, mm_records.iter().position(|&r| r == s.id).unwrap_or(usize::MAX), s.index.unwrap_or(0))
            } else {
                (1u8, 0, 0)
            }
        };
        list.sort_by_key(|s| (
            tab_idx(if self.is_mymenu_place(s) { my_menu_name } else { s.tab.as_str() }),
            mm_pos(s),
            at(s),
        ));
        // the settings of each name, where a setting's row partners are looked for
        let mut by_name: std::collections::HashMap<&str, Vec<&Setting>> = Default::default();
        for s in self.schema.settings.iter().filter(shown) {
            by_name.entry(s.name.as_str()).or_default().push(s);
        }
        let mut seen: std::collections::HashSet<&str> = Default::default();
        let mut rows: Vec<Row> = Vec::new();
        for s in list {
            if seen.contains(s.key.as_str()) {
                continue;
            }
            let mut linked: Vec<Setting> = vec![s.clone()];
            seen.insert(s.key.as_str());
            for o in by_name.get(s.name.as_str()).into_iter().flatten() {
                if !seen.contains(o.key.as_str()) && self.same_row(s, o) {
                    seen.insert(o.key.as_str());
                    linked.push((*o).clone());
                }
            }
            // a place of My Menu under My Menu, in a group per page (`place_rows`)
            match self.is_mymenu_place(s) {
                true => rows.push((self.schema.camera.text.my_menu_name().to_string(), self.place_page(s), linked)),
                false => rows.push((s.tab.clone(), s.group.clone(), linked)),
            }
        }
        // keep each group together, in the order its first setting appears
        let mut first: std::collections::HashMap<(String, String), usize> = Default::default();
        for (i, r) in rows.iter().enumerate() { first.entry((r.0.clone(), r.1.clone())).or_insert(i); }
        let mut keyed: Vec<((usize, usize), Row)> = rows.into_iter().map(|r| ((tab_idx(&r.0), first[&(r.0.clone(), r.1.clone())]), r)).collect();
        keyed.sort_by_key(|(k, _)| *k);
        keyed.into_iter().map(|(_, r)| r).collect()
    }

    /// Compare's "Open in Edit": Edit on the setting `s` in `section` of file A (the live settings when that section
    /// does not keep it), opened as every jump opens one (`go_to`: its page, the group as Edit shows it, a family by its
    /// title, and its row): in the camera's menu Compare shows where that menu lists the setting's row, on that row
    /// whatever record it shows in Edit, else the menu a jump to `s` opens; with "← Back to Compare" to the row it came
    /// from. Only edited is turned off when it would hide the setting.
    pub(crate) fn open_in_edit_from_compare(&mut self, s: &Setting, section: usize) {
        let menu = self.compare_menu();
        // the Compare row it came from, by its entry's name (a tab, Main, My Menu…) and the setting's key
        let row = self.compare_rows(menu.as_deref(), &self.compare_key(), &self.search).iter()
            .find(|r| r.2.iter().any(|x| x.key == s.key)).map_or_else(|| s.tab.clone(), |r| r.0.clone());
        self.mode = Mode::Edit;
        // the set that keeps the setting: the column's, else (a setting only the memories keep, from the live column) the
        // first memory of file A among the columns, else the live settings
        self.target = if kept_in(s, section) { section } else if s.area == "set" { self.cols.iter().find(|c| c.editable() && c.section != 0 && kept_in(s, c.section)).map_or(section, |c| c.section) } else { 0 };
        // Edit in the menu Compare showed, on the setting's row there, where that menu lists it
        match menu.and_then(|m| self.row_in_menu(s, self.target, &m).map(|row| (m, row))) {
            Some((m, row)) => {
                self.set_menu(&m);
                self.go_to(&row);
            }
            None => self.go_to(s),
        }
        if self.only_changed && !self.changed(s) {
            self.only_changed = false;
        }
        self.cmp_mem.from_compare = Some(FromCompare { view: self.view.clone(), group: self.group.clone(), item: self.item.clone(), target: self.target, row: (row, s.key.clone()) });
        self.status = if self.letters_in_use() {
            format!("{} opened in Edit — File A ({}), {}. ← Back to Compare returns to its row.", s.name, self.display_name_for(Src::A), self.schema.camera.target_name(self.target))
        } else {
            format!("{} opened in Edit, in {}. ← Back to Compare returns to its row.", s.name, self.schema.camera.target_name(self.target))
        };
    }

    /// "← Back to Compare": Compare again, the row the setting was opened from under the difference cursor and in view.
    pub(crate) fn back_to_compare(&mut self) {
        if let Some(f) = self.cmp_mem.from_compare.take() {
            self.mode = Mode::Compare;
            self.cmp_mem.compare_row_to = Some(f.row);
        }
    }

    /// One compare row's values in each column, worked out once a frame: whether each column stores the setting,
    /// which hold your edits, whether it differs from the first column, its three-way standing and its change-map mark.
    pub(crate) fn row_info(&self, cols: &[Col], three: Option<(Col, Col, Col)>, s: &Setting) -> RowInfo {
        let exclude_empty = self.compare_active_filter_enabled() && cols.iter().any(|c| !self.col_is_unedited_empty(*c));
        let col_active: Vec<bool> = cols.iter().map(|c| !exclude_empty || !self.col_is_unedited_empty(*c)).collect();
        if !self.any_mode_col(cols) {
            let vals: Vec<Option<i64>> = cols.iter().map(|c| self.col_value(*c, s)).collect();
            let stored: Vec<bool> = cols.iter().map(|c| kept_in(s, c.section)).collect();
            let base = stored.iter().zip(&col_active).position(|(st, ac)| *st && *ac);
            let (edited, col_differs) = if let Some((n, d, _)) = self.combined_fraction(s) {
                let pvals: Vec<Option<(Option<i64>, Option<i64>)>> = cols.iter().zip(&stored)
                    .map(|(c, st)| st.then(|| (self.col_value(*c, &n), self.col_value(*c, &d))))
                    .collect();
                let edited: Vec<bool> = cols.iter().zip(&pvals).zip(&stored)
                    .map(|((c, pv), st)| *st && c.editable() && self.doc_for(c.src).is_some_and(|doc| {
                        doc.original_value(c.section, n.slot()) != pv.and_then(|p| p.0)
                            || doc.original_value(c.section, d.slot()) != pv.and_then(|p| p.1)
                    }))
                    .collect();
                let col_differs: Vec<bool> = (0..cols.len())
                    .map(|i| col_active[i] && base.is_some_and(|b| b != i && stored[i] && pvals[i] != pvals[b]))
                    .collect();
                (edited, col_differs)
            } else {
                let edited: Vec<bool> = cols.iter().zip(&stored)
                    .map(|(c, st)| *st && c.editable() && self.doc_for(c.src).is_some_and(|d| Self::setting_changed_in(d, c.section, s)))
                    .collect();
                let col_differs: Vec<bool> = (0..cols.len())
                    .map(|i| col_active[i] && base.is_some_and(|b| b != i && stored[i] && !self.col_eq(cols[i], cols[b], s)))
                    .collect();
                (edited, col_differs)
            };
            // the first active column that keeps the setting is the row's baseline
            let differs = base.is_some_and(|b| (b + 1..cols.len()).any(|i| col_differs[i]));
            let class = three.map(|tc| self.three_way(tc, s));
            let mark = if edited.iter().any(|e| *e) { RowMark::Edited }
                else if class == Some(Three::Conflict) { RowMark::Conflict }
                else if differs { RowMark::Differs }
                else { RowMark::Same };
            return RowInfo { vals, stored, edited, col_differs, base, differs, class, mark };
        }
        let recs: Vec<&Setting> = cols.iter().map(|c| self.col_record(cols, *c, s)).collect();
        let stored: Vec<bool> = cols.iter().map(|c| self.col_present(cols, *c, s)).collect();
        let vals: Vec<Option<i64>> = cols.iter().zip(&recs).zip(&stored)
            .map(|((c, r), st)| st.then(|| self.col_value(*c, r)).flatten())
            .collect();
        let base = stored.iter().zip(&col_active).position(|(st, ac)| *st && *ac);
        let (edited, col_differs) = if let Some((n, d, _)) = self.combined_fraction(s) {
            let pvals: Vec<Option<(Option<i64>, Option<i64>)>> = cols.iter().zip(&stored)
                .map(|(c, st)| st.then(|| {
                    let nr = self.col_record(cols, *c, &n);
                    let dr = self.col_record(cols, *c, &d);
                    (self.col_value(*c, nr), self.col_value(*c, dr))
                }))
                .collect();
            let edited: Vec<bool> = cols.iter().zip(&pvals).zip(&stored)
                .map(|((c, pv), st)| *st && c.editable() && self.doc_for(c.src).is_some_and(|doc| {
                    let nr = self.col_record(cols, *c, &n);
                    let dr = self.col_record(cols, *c, &d);
                    doc.original_value(c.section, nr.slot()) != pv.and_then(|p| p.0)
                        || doc.original_value(c.section, dr.slot()) != pv.and_then(|p| p.1)
                }))
                .collect();
            let col_differs: Vec<bool> = (0..cols.len())
                .map(|i| col_active[i] && base.is_some_and(|b| b != i && stored[i] && pvals[i] != pvals[b]))
                .collect();
            (edited, col_differs)
        } else {
            let edited: Vec<bool> = cols.iter().zip(&recs).zip(&stored)
                .map(|((c, r), st)| *st && c.editable() && self.doc_for(c.src).is_some_and(|d| Self::setting_changed_in(d, c.section, r)))
                .collect();
            let col_differs: Vec<bool> = (0..cols.len())
                .map(|i| col_active[i] && base.is_some_and(|b| b != i && stored[i] && {
                    if recs[i].text.is_some() || recs[b].text.is_some() {
                        self.col_text(cols[i], recs[i]) != self.col_text(cols[b], recs[b])
                    } else {
                        vals[i] != vals[b]
                    }
                }))
                .collect();
            (edited, col_differs)
        };
        let differs = base.is_some_and(|b| (b + 1..cols.len()).any(|i| col_differs[i]));
        let class = three.map(|tc| self.three_way(tc, s));
        let mark = if edited.iter().any(|e| *e) { RowMark::Edited }
            else if class == Some(Three::Conflict) { RowMark::Conflict }
            else if differs { RowMark::Differs }
            else { RowMark::Same };
        RowInfo { vals, stored, edited, col_differs, base, differs, class, mark }
    }

    // --- Shooting-mode record resolution & row union ---

    /// Saved shooting mode string in `section` of file `src`, read via `camera.live_mode` / `camera.mode_sets`.
    pub(crate) fn set_mode_in(&self, src: Src, section: usize) -> Option<String> {
        self.set_for(src).and_then(|c| self.modes().of(c, section))
    }

    /// Resolve which record in `section` holds menu `menu`'s setting `s` inside file `src`.
    pub(crate) fn mode_record_in<'a>(&'a self, src: Src, section: usize, s: &'a Setting, menu: &str) -> &'a Setting {
        let bind = match self.set_mode_in(src, section) {
            Some(m) => Bind::Set(Some(m)),
            None => Bind::Menu,
        };
        self.row_record(s, menu, &bind)
    }

    /// Collect main-tile canonical setting keys for `BarKey::Main` in Shooting Modes across active menus.
    fn live_mode_tile_keys(&self, mode_cols: &[String]) -> std::collections::HashSet<String> {
        let mut out = std::collections::HashSet::new();
        let Some(sets) = self.schema.camera.main_tiles.as_ref() else { return out };
        for (idx, set) in sets.0.iter().enumerate() {
            let wanted = set.name.is_empty()
                || mode_cols.iter().any(|m| self.menu_tile_sets(m).contains(&idx));
            if !wanted {
                continue;
            }
            for tile in &set.tiles {
                for k in tile.keys.iter().chain(&tile.memory_keys).chain(&tile.numerator_key).chain(&tile.denominator_key) {
                    if let Some(i) = self.index_of_key(k) {
                        let s = &self.schema.settings[i];
                        out.insert(self.main_of(s).unwrap_or(s).key.clone());
                    }
                }
                if tile.role.as_deref() == Some("image_quality") && !self.expert_hidden_settings() && self.camera_layout() && !self.menus().is_empty() {
                    if let Some(iq) = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref()) {
                        for r in &iq.rows {
                            for k in [&r.standard_key, &r.slot1_key, &r.slot2_key].into_iter().flatten() {
                                if let Some(i) = self.index_of_key(k) {
                                    let s = &self.schema.settings[i];
                                    if !Self::expert_only(s) {
                                        out.insert(self.main_of(s).unwrap_or(s).key.clone());
                                    }
                                }
                            }
                        }
                    }
                } else if !self.expert_hidden_settings() && self.camera_layout() && !self.menus().is_empty() {
                    let want_role = tile.role.as_deref();
                    if matches!(want_role, Some("codec_frame_rate" | "codec_record_setting")) {
                        if let Some(cg) = self.schema.camera.ui.as_ref().and_then(|u| {
                            u.codec_groups.iter().find(|c| c.tile_set.as_deref() == Some(set.name.as_str()))
                        }) {
                            for fmt in &cg.formats {
                                let cands: Vec<&String> = if want_role == Some("codec_frame_rate") {
                                    fmt.fps_key.iter().chain(&fmt.capture_fps_key).chain(&fmt.playback_fps_key).collect()
                                } else {
                                    fmt.record_setting_key.iter().chain(fmt.record_setting_by_rate.iter().map(|r| &r.key)).collect()
                                };
                                for k in cands {
                                    if let Some(i) = self.index_of_key(k) {
                                        let s = &self.schema.settings[i];
                                        if !Self::expert_only(s) {
                                            out.insert(self.main_of(s).unwrap_or(s).key.clone());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Build the union of rows across `mode_cols`, ordered canonically and filtered by `entry`, `q`, and visible `mode_cols`.
    pub(crate) fn unified_mode_union_rows(
        &self,
        entry: &BarKey,
        q: &str,
        mode_cols: &[String],
        only_in_sets: bool,
        include_set_area: bool,
    ) -> Vec<Row> {
        let q = Self::query(q);
        let has_my_menu = self.has_mymenu_page();
        let my_menu = self.schema.camera.text.my_menu_name();
        let tab_idx: std::collections::HashMap<&str, usize> = self.schema.tabs.iter().enumerate().map(|(i, t)| (t.as_str(), i + 1)).collect();
        let tab_idx = |t: &str| if has_my_menu && t == my_menu { 0 } else { tab_idx.get(t).copied().unwrap_or(99) };
        let shown = |s: &&Setting| {
            let area_ok = if only_in_sets {
                s.in_sets || (include_set_area && s.area == "set")
            } else {
                s.area == "global" || (include_set_area && s.area == "set")
            };
            area_ok
                && self.main_of(s).is_none()
                && (self.expert_hidden_settings()
                    || (!Self::expert_only(s) && !s.not_on_camera())
                    || self.is_mymenu_place(s))
        };
        let mode_placed: Vec<Setting> = self.schema.settings.iter()
            .filter(|s| self.main_of(s).is_none())
            .map(|s| {
                let rm = self.menus_of(s);
                match mode_cols.iter().find(|m| rm.is_empty() || rm.iter().any(|x| x == *m)) {
                    Some(m) => s.place_in(m),
                    None => s.clone(),
                }
            })
            .collect();
        let rank_menu = mode_cols.first().map(String::as_str);
        let rank = self.camera_layout().then(|| self.rank_over(&mode_placed, rank_menu));
        let at = |s: &Setting| rank.as_ref().and_then(|r| r.get(&s.key).copied()).unwrap_or(s.order);
        let mm_records: &[u16] = self.schema.camera.my_menu.as_ref().map_or(&[], |m| m.records.as_slice());
        let mm_pos = |s: &Setting| {
            if self.is_mymenu_place(s) {
                (0u8, mm_records.iter().position(|&r| r == s.id).unwrap_or(usize::MAX), s.index.unwrap_or(0))
            } else {
                (1u8, 0, 0)
            }
        };
        let placed_tab = |s: &Setting| {
            let rm = self.menus_of(s);
            match mode_cols.iter().find(|m| rm.is_empty() || rm.iter().any(|x| x == *m)) {
                Some(m) => self.entry_here(&s.place_in(m)),
                None => self.entry_here(s),
            }
        };

        let mut list: Vec<&Setting> = self.schema.settings.iter().filter(shown).collect();
        list.sort_by_key(|s| (
            tab_idx(&if self.is_mymenu_place(s) { my_menu.to_string() } else { placed_tab(s) }),
            mm_pos(s),
            at(s),
        ));

        let mut by_name: std::collections::HashMap<&str, Vec<&Setting>> = Default::default();
        for s in &list {
            by_name.entry(s.name.as_str()).or_default().push(*s);
        }
        let mut seen: std::collections::HashSet<&str> = Default::default();
        let mut rows: Vec<Row> = Vec::new();
        for s in list {
            if seen.contains(s.key.as_str()) {
                continue;
            }
            let mut linked: Vec<Setting> = vec![s.clone()];
            seen.insert(s.key.as_str());
            for o in by_name.get(s.name.as_str()).into_iter().flatten() {
                if !seen.contains(o.key.as_str()) && self.same_row(s, o) {
                    seen.insert(o.key.as_str());
                    linked.push((*o).clone());
                }
            }
            rows.push((s.tab.clone(), s.group.clone(), linked));
        }

        // Include tile records (e.g. Shutter Speed fraction parts) not already present in the base list.
        let held: std::collections::HashSet<String> = rows.iter().flat_map(|r| r.2.iter().map(|s| s.key.clone())).collect();
        for s in self.tile_records("") {
            let keep = if only_in_sets { s.in_sets || (include_set_area && s.area == "set") } else { s.area == "global" || (include_set_area && s.area == "set") };
            if !keep || self.main_of(&s).is_some() || held.contains(&s.key) {
                continue;
            }
            let at_i = rows.iter().rposition(|r| r.0 == s.tab && r.1 == s.group)
                .or_else(|| rows.iter().rposition(|r| r.0 == s.tab))
                .map_or(rows.len(), |i| i + 1);
            rows.insert(at_i, (s.tab.clone(), s.group.clone(), vec![s]));
        }
        let rows = self.collapse_fraction_rows(rows);

        let my_menu_name = self.schema.camera.text.my_menu_name().to_string();
        let tile_keys = matches!(entry, BarKey::Main).then(|| self.live_mode_tile_keys(mode_cols));
        let matches_search = |s: &Setting| -> bool {
            if q.is_empty() {
                return true;
            }
            if self.is_mymenu_place(s) {
                return self.place_found(s, &q);
            }
            if Self::matches_query(s, &q) {
                return true;
            }
            if mode_cols.iter().any(|m| Self::matches_query(&s.place_in(m), &q)) {
                return true;
            }
            s.copies.iter().filter_map(|k| self.index_of_key(k)).map(|i| &self.schema.settings[i])
                .any(|c| Self::matches_query(c, &q))
        };

        let mut filtered: Vec<Row> = Vec::new();
        for (_, _, mut linked) in rows {
            let lead = &linked[0];
            let rm = self.menus_of(lead);
            let matching_menu = mode_cols.iter().find(|m| rm.is_empty() || rm.iter().any(|x| x == *m)).cloned();
            let Some(m) = matching_menu else { continue };
            if !linked.iter().any(&matches_search) {
                continue;
            }
            let (canon_tab, canon_group) = if self.is_mymenu_place(lead) {
                (my_menu_name.clone(), self.place_page(lead))
            } else {
                let placed = lead.place_in(&m);
                (self.entry_here(&placed), self.group_here(&placed))
            };
            let in_entry = match entry {
                BarKey::All => !(mode_cols.len() >= 2 && (self.is_mymenu_place(lead) || canon_tab == my_menu_name)),
                BarKey::Main => tile_keys.as_ref().is_some_and(|tk| linked.iter().any(|p| tk.contains(&p.key))),
                BarKey::MyMenu => self.is_mymenu_place(lead) || canon_tab == my_menu_name,
                BarKey::Tab(t) => canon_tab == *t,
            };
            if !in_entry {
                continue;
            }
            for item in &mut linked {
                if item.shown_in.is_none() {
                    *item = item.place_in(&m);
                }
            }
            let out_tab = if matches!(entry, BarKey::Main) {
                self.schema.camera.text.main_title().to_string()
            } else {
                canon_tab
            };
            filtered.push((out_tab, canon_group, linked));
        }

        let mut first: std::collections::HashMap<(String, String), usize> = Default::default();
        for (i, r) in filtered.iter().enumerate() {
            first.entry((r.0.clone(), r.1.clone())).or_insert(i);
        }
        let mut keyed: Vec<((usize, usize), Row)> = filtered.into_iter()
            .map(|r| ((tab_idx(&r.0), first[&(r.0.clone(), r.1.clone())]), r))
            .collect();
        keyed.sort_by_key(|(k, _)| *k);
        keyed.into_iter().map(|(_, r)| r).collect()
    }
}

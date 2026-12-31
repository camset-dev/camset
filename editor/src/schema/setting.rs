use serde::{Deserialize, Serialize};

/// Reference-counted read-only list of `(value, label)` option pairs so identical option tables across settings and
/// definitions share one heap allocation and cloning a `Setting` never copies the option strings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Values(std::sync::Arc<[(i64, String)]>);

impl Values {
    pub fn new(values: Vec<(i64, String)>) -> Self {
        Self(std::sync::Arc::from(values))
    }

    pub fn from_arc(arc: std::sync::Arc<[(i64, String)]>) -> Self {
        Self(arc)
    }

    pub fn arc(&self) -> &std::sync::Arc<[(i64, String)]> {
        &self.0
    }

    pub fn ptr_eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

impl PartialEq<Vec<(i64, String)>> for Values {
    fn eq(&self, other: &Vec<(i64, String)>) -> bool {
        self.0.as_ref() == other.as_slice()
    }
}

impl std::ops::Deref for Values {
    type Target = [(i64, String)];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<Vec<(i64, String)>> for Values {
    fn from(values: Vec<(i64, String)>) -> Self {
        Self::new(values)
    }
}

impl<'a> IntoIterator for &'a Values {
    type Item = &'a (i64, String);
    type IntoIter = std::slice::Iter<'a, (i64, String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'de> serde::Deserialize<'de> for Values {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Vec::<(i64, String)>::deserialize(d).map(Self::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Setting {
    pub key: String,
    pub area: String,
    pub id: u16,
    pub name: String,
    #[serde(default)]
    pub display_name: Option<String>,
    pub tab: String,
    pub group: String,
    #[serde(default)]
    pub order: i64,
    /// Where the setting sits on the camera's menu: the camera's row labels from its camera group's top row down to the
    /// row it is on (kit/camkit/placement.py), in `row_tab` when that is not `tab`, in `row_group` when that is not
    /// `group`, in `row_mode`'s menu when only
    /// that mode's has the row. Empty when the definition does not place it: then it comes after the camera's rows
    /// (`menu_rows`).
    #[serde(default)]
    pub row: Vec<String>,
    /// The sort key of `row`, one number per label: the top row's position in its tab (the rows only another mode's
    /// menu has slotted in where that menu has them), then each row's among its siblings, so the groups and rows follow
    /// the camera's order.
    #[serde(default)]
    pub row_at: Vec<i64>,
    /// The words for the icon the camera draws beside each label of `row` ("Still", "Movie", "Playback": the camera's
    /// own words for it, from the mapping's hand table), one per label, None where a label has none: what tells apart two
    /// rows the camera tells apart by an icon alone. Drawn after the label (`menu_rows::with_words`, `row_words`), never
    /// part of what a row is (`row`, `row_at`). Empty where no label has words.
    #[serde(default)]
    pub row_icons: Vec<Option<String>>,
    /// The option of its row's own setting this setting is the choice for ("Continuous Shooting" for the continuous
    /// shooting speed under Drive Mode): shown under that option in the detail panel.
    #[serde(default)]
    pub under_option: Option<String>,
    /// The tab whose menu holds `row`, when it is not `tab` (no row of its own tab is reached by its proofs, one of
    /// another's is): the tab that shows the setting while the rows are laid out as on the camera
    /// (`menu_rows::camera_tab`), in `row_group` there. The flat list, Compare and the exports keep `tab`.
    #[serde(default)]
    pub row_tab: Option<String>,
    /// The camera group whose page holds `row`, by the definition's name for it, when it is not `group` (a screen the
    /// definition keeps as a group of its own, which sits on its row in another group): the group that shows the
    /// setting while the rows are laid out as on the camera (`menu_rows::camera_group`).
    #[serde(default)]
    pub row_group: Option<String>,
    /// The shooting mode whose menu holds `row` ("Movie"), named by the definition, when the Stills menu has no such
    /// row: listed after its group's other rows, under the mode's name (`menu_rows::Line::Mode`).
    #[serde(default)]
    pub row_mode: Option<String>,
    /// The camera's menus (`camera.menus`, by name) whose rows hold this setting, read only where the definition lists
    /// its menus: each shows it, the others do not. Empty where the definition does not say (`Camera::menus_of` then
    /// takes `row_mode`'s menu, or the first). A copy (`copy_of`) carries none: it follows its setting.
    #[serde(default)]
    pub row_menus: Vec<String>,
    /// Where the setting sits in one menu, by the menu's name, where it sits other than `row`, `row_at`, `row_tab`,
    /// `row_group` and `under_option` say (`place_in`): each field it gives is read before the top-level one.
    #[serde(default)]
    pub row_places: std::collections::BTreeMap<String, RowPlace>,
    /// Additional camera menu paths in the same tab and group that open and edit this exact same record
    /// (for example shared per-subject detailed settings under Recognition Target, Auto, and Animal/Bird).
    #[serde(default)]
    pub also_rows: Vec<AlsoRow>,
    /// Not in the definition: the menu this copy of the setting was laid out for (`in_menu`), its place there in
    /// `row`… and, as the camera draws its row there, its title in `name`; None for the definition's own setting.
    #[serde(skip)]
    pub shown_in: Option<String>,
    /// Known (file value, label) pairs. Only these are offered for editing by default.
    #[serde(default)]
    pub values: Values,
    /// The same values as the camera lays them out when it nests them (`option_tree` in the definition): its main
    /// options in order, each one value or the choices of its own axis (Focus Area's Spot with its sizes). Empty when
    /// the camera lists them flat; `option_tree()` checks it fits `values` before the detail panel uses it.
    #[serde(default)]
    pub option_tree: Vec<OptionNode>,
    /// The master record of a two-pane camera screen (Focus Area: a scrollable left rail of entries, each opening a
    /// right pane of its own): the rail is `option_tree()`'s top level, and each record the pane of one rail entry
    /// shows names that entry in its `pane`. Written by kit/definition_update.py from its SCREEN_PANES hand table, never
    /// derived from the tree's shape; a master whose `option_tree()` does not fit its values has no rail to draw and
    /// lays out as any other record (`menu_rows::lay_out`).
    #[serde(default)]
    pub screen: bool,
    /// A record of a two-pane screen's right pane (`screen` on its master record): the label of the rail entry
    /// (a top-level `option_tree` node of the master) whose pane shows it. A pane no rail entry bears is never lost:
    /// the layout's also-kept section holds the record (`menu_rows::also_kept`). None: no pane names it.
    #[serde(default, deserialize_with = "pane_label")]
    pub pane: Option<String>,
    /// What the setting is and how it behaves, in plain words: shown in Expert mode only (`note_shown`).
    #[serde(default)]
    pub note: String,
    /// Whether the record also exists in the memory sets.
    #[serde(default)]
    pub in_sets: bool,
    /// Shown in Expert mode only: a derived working copy, a flag or an alternate numbering, not a setting of the
    /// camera's menus.
    #[serde(default)]
    pub expert: bool,
    #[serde(default)]
    pub scalar: bool,
    /// Record shape the mapping was made on (element size, element count); 0 = unknown.
    #[serde(default)]
    pub size: u16,
    #[serde(default)]
    pub count: u16,
    /// Numeric settings: inclusive [min, max] as stored in the file, and a display unit.
    #[serde(default)]
    pub range: Option<(i64, i64)>,
    #[serde(default)]
    pub unit: String,
    /// Allowed increment within the range (e.g. 250 for Knee Point); values are snapped to it.
    #[serde(default)]
    pub step: Option<i64>,
    /// This setting holds one coordinate of a movable focus frame's centre, and how far the frame travels there where
    /// it was measured (`Frame`). None: no frame's coordinate, or its travel is not known.
    #[serde(default)]
    pub frame: Option<Frame>,
    /// How a number is shown, when not as stored: the stored number divided by `divide`, with `decimals` decimals,
    /// before `unit` (7500 with divide 100 is "75 %"). Editing takes the shown number and stores it multiplied back.
    #[serde(default)]
    pub shown_as: Option<ShownAs>,
    /// Additive display formatter where plain `shown_as` scaling does not apply (`mm_ss`, `directional`, `f_number`, `hex_byte`).
    #[serde(default)]
    pub number_format: Option<NumberFormat>,
    /// Compact value badges for Main/Memories tiles (`(stored_value, short_label)`).
    #[serde(default)]
    pub short_labels: Vec<(i64, String)>,
    /// Read-only display labels for unprobed hardware-dial / memory-recall codes not present in `values`.
    #[serde(default)]
    pub display_labels: Vec<(i64, String)>,
    /// Per-body identity or factory meter-calibration setting preserved by default during cross-file Copy ALL.
    #[serde(default)]
    pub per_body: bool,
    /// Human-readable labels for multi-slot array elements.
    #[serde(default)]
    pub slot_labels: Vec<String>,
    /// Array element indices reserved for Expert mode.
    #[serde(default)]
    pub expert_indices: Vec<usize>,
    /// Paired 2D grid metadata (e.g. WB A-B × G-M).
    #[serde(default)]
    pub grid_2d: Option<Grid2d>,
    /// Precomputed 2D bracket matrix metadata (row/col axes and stored values).
    #[serde(default)]
    pub bracket_grid: Option<BracketGridSpec>,
    /// Paired X/Y coordinate metadata (with optional width/height box keys).
    #[serde(default)]
    pub coord_pair: Option<CoordPair>,
    /// Precomputed option picker categories (`(category, stored_values)`).
    #[serde(default)]
    pub picker_categories: Vec<(String, Vec<i64>)>,
    /// True when flat option values form an ordered numeric/stop/unit scale.
    #[serde(default)]
    pub ordered_scale: bool,
    /// Held `not_offered` values representing an empty slot rather than a reset-only factory floor sentinel.
    #[serde(default)]
    pub empty_sentinel_values: Vec<i64>,
    /// The proofs disagree on this setting: left out of them until a mapper decides (Expert mode says so).
    #[serde(default)]
    pub disputed: bool,
    /// Text settings (e.g. file-name prefix): exact length and allowed characters.
    #[serde(default)]
    pub text: Option<TextRule>,
    /// Greyed-out rule: the camera ignores this setting while another record has certain values.
    #[serde(default)]
    pub inactive_when: Option<InactiveRule>,
    /// The shooting modes (as `camera.live_mode` names them) in which the camera draws this row grey whatever the file
    /// holds ("S&Q", "Time-lapse"): each a mode of a menu the row is in, never all of them (`App::grey`).
    #[serde(default)]
    pub grey_in: Vec<String>,
    /// A greyed-out rule (`inactive_when`'s fields) that holds only in some shooting modes (`family`) or only with a
    /// device connected to the HDMI socket (`hdmi_device`): a field of its own, so an editor that does not know it shows
    /// no grey rather than a false one (`App::grey`).
    #[serde(default)]
    pub inactive_if: Option<InactiveIf>,
    /// Compound OR-of-AND greyed-out clauses: the setting is greyed when any clause in `inactive_rules` holds.
    #[serde(default)]
    pub inactive_rules: Vec<InactiveClause>,
    /// Conditional option-level greys proved on the camera: specific values greyed when a clause's conditions hold.
    #[serde(default)]
    pub option_inactive: Vec<OptionInactive>,
    /// For array records: which element this setting is (e.g. 0-10 for PP1-PP11).
    #[serde(default)]
    pub index: Option<u16>,
    /// Values the camera accepts but replaces on load: (written, stored), from verification runs.
    #[serde(default, deserialize_with = "vec_or_null")]
    pub rewritten: Vec<(i64, i64)>,
    /// Values that make the camera reject the whole file, from verification runs.
    #[serde(default)]
    pub refused: Vec<i64>,
    /// When the camera shows something other than the stored value (a physical dial, a mode, a clamp).
    #[serde(default)]
    pub display_rule: String,
    /// Shooting modes in which the menu item appears (Sony Help Guide): "still image, movie, S&Q".
    #[serde(default)]
    pub modes: String,
    /// Display-ready comma-separated shooting mode chip text.
    #[serde(default)]
    pub modes_label: Option<String>,
    /// The code My Menu stores for this setting's menu item (None = cannot be added, or not crawled).
    #[serde(default)]
    pub menu_code: Option<i64>,
    /// Proved on the camera: each option chosen in its own menu, the settings file downloaded and
    /// compared (the mapping kit's pass 2), as the lean definition says it: which values that checked. None = not
    /// proved yet.
    #[serde(default)]
    pub proved: Option<Proved>,
    /// Why no proof can be made, when none can, by kind (`unproved_words`): "not_on_camera" (no menu reaches it on
    /// this body), "skipped" (the owner chose not to prove it), "state" (a working value the camera keeps),
    /// "camera_only" (only the camera's own saves write it), "equipment" (greyed without equipment the camera was
    /// proved without), "network" (changed by hand only) or "unknown" (every row tried left it). None = not proved
    /// yet, or proved.
    #[serde(default)]
    pub unproved_reason: Option<UnprovedReason>,
    /// The memory sets (sections) of a set setting where no proof can reach it, and why; elsewhere it is as
    /// `proved` and `unproved_reason` say.
    #[serde(default)]
    pub unproved_sets: Option<UnprovedSets>,
    /// The settings (keys) the camera keeps at this setting's value (a Picture Profile parameter in use and its stills
    /// and movie copies): in a file the camera wrote, this setting's value is the value of at least one of them, and
    /// where the copies say whose mode they are (`copy_for`) the value of the copy for the mode of the set it is in. An
    /// edit takes the copy for that mode with it, or where no mode is known every copy that held the old value when the
    /// file was opened, in the same step (`App::apply`).
    #[serde(default)]
    pub copies: Vec<String>,
    /// The setting (key) whose value the camera keeps in this one (`copies` on that setting).
    #[serde(default)]
    pub copy_of: Option<String>,
    /// The shooting modes whose value this copy is (`camera.memory_sets.modes` names them): in a set of one of those
    /// modes (`Camera::mode_of`), the camera keeps the setting and this copy as one value. Empty: not said.
    #[serde(default)]
    pub copy_for: Vec<String>,
    /// This setting is a switch of the camera's own that keeps families of copies apart (a Different Set for Still/Mv
    /// box), and what it keeps apart, where a proof showed it (`KeepsApart`): while it holds a value of `apart`, a change
    /// made on the camera writes the family's setting and only the copy for that mode; unticking it on the camera sets
    /// the family to `untick_sets`. Empty: not a switch, or what it does is not proved.
    #[serde(default)]
    pub keeps_apart: Vec<KeepsApart>,
    /// This setting is the lower of two limits the camera keeps in order (`OtherLimit`: the upper, whose `at_least`
    /// names this one back): never past the upper by place in their value lists, which list the same values. A value
    /// chosen past it moves the upper to it (`App::apply`); `moves_it`, where a proof showed the camera do so. None: no
    /// such limit.
    #[serde(default)]
    pub at_most: Option<OtherLimit>,
    /// This setting is the upper of two limits the camera keeps in order (`OtherLimit`: the lower, whose `at_most`
    /// names this one back); `moves_it`, where a proof showed the camera move the lower down to a value chosen below it.
    #[serde(default)]
    pub at_least: Option<OtherLimit>,
    /// The values the camera's menus offer under one video system only, by the system's name as the container block
    /// names it (`camera.file.video_system.names`): a value listed under one is offered only in a file saved under
    /// that one, a value listed under none under both. None: every value under both.
    #[serde(default)]
    pub video_system_values: Option<std::collections::BTreeMap<String, Vec<i64>>>,
    /// Values the camera's menus never offer, with why (a list walked whole that never showed them): left out of the
    /// choice even in Expert mode, unless the file holds one now; one marked `held` (a factory value the camera writes
    /// itself, which its list cannot choose back) stays offered.
    #[serde(default)]
    pub not_offered: Vec<NotOffered>,
    /// Help for this setting's menu item: the project's own words in the published schema, or a help
    /// file's (`Schema::apply_help`). Empty = none written.
    #[serde(default)]
    pub help: String,
    /// Extended photographer-centric guidance (when to use, shooting trade-offs, menu interactions)
    /// from the published definition (never overwritten by local `private/help/`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub guide: String,
    /// Short scope badge naming what this setting affects (e.g. "RAW & JPEG/HEIF", "Movie & S&Q").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub affects: String,
    /// Original definition `help` text preserved when `Schema::apply_help` loads local camera help
    /// into `help`, so Design 1 UI can display Camera help first and AI `Brief` separately below.
    #[serde(skip)]
    pub own_help: String,
    /// `help` came from a help file found on this computer (the camera's own text, `Schema::apply_help`), not
    /// from the definition (the project's own words): the editor and the page say which.
    #[serde(skip)]
    pub help_from_file: bool,
    /// The values whose `option_help` came from that help file, value by value; the others' is the definition's
    /// own words. Each option's hover says whose.
    #[serde(skip)]
    pub option_help_from_file: Vec<i64>,
    /// Help for each option, by stored value: the definition's own words, each replaced by a help file's where it
    /// has one for that value (`option_help_from_file`).
    #[serde(default)]
    pub option_help: Vec<(i64, String)>,
}

impl Setting {
    /// Local camera In-Camera Guide text (from `private/help/`), if present for this setting.
    pub fn camera_help(&self) -> Option<&str> {
        (self.help_from_file && !self.help.is_empty()).then_some(self.help.as_str())
    }

    /// Camset's own concise 1-sentence AI summary (`own_help` if local camera help replaced `help`).
    pub fn ai_brief(&self) -> &str {
        if self.help_from_file {
            self.own_help.as_str()
        } else {
            self.help.as_str()
        }
    }

    /// True when this setting carries any Camset AI photographer-guide content (`Brief`, `guide`, or `affects`).
    pub fn has_ai_help(&self) -> bool {
        !self.ai_brief().is_empty() || !self.guide.is_empty() || !self.affects.is_empty()
    }

    /// Strip generic trailing copy markers when no definition `display_name` overrides the raw title.
    pub fn strip_copy_suffix(name: &str) -> String {
        if let Some(prefix) = name.strip_suffix(", copy)") {
            return format!("{prefix})");
        }
        if let Some(prefix) = name.strip_suffix(" (copy)") {
            return prefix.to_string();
        }
        name.to_string()
    }

    /// Photographer-facing display title: prefers `display_name` when provided by the definition,
    /// otherwise strips generic trailing copy suffixes from `name`.
    pub fn display_title(&self) -> String {
        if let Some(d) = self.display_name.as_deref().filter(|s| !s.is_empty()) {
            return d.to_string();
        }
        Self::strip_copy_suffix(&self.name)
    }
}

/// `Setting::pane` as the definition holds it: a rail entry's label, or the field left out. An explicit null is
/// refused as a wrong type (the field says nothing by being absent), so an editor of an older crate shows no pane
/// rather than a false one.
fn pane_label<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    match Option::<String>::deserialize(d)? {
        Some(s) => Ok(Some(s)),
        None => Err(serde::de::Error::custom("\"pane\" is a rail entry's label; leave the field out where none names the record")),
    }
}

/// Where a setting sits in one of the camera's menus (`Setting::row_places`), where that is not where its top-level
/// `row`, `row_at`, `row_tab`, `row_group` and `under_option` say: each field given here is read in their place for
/// that menu, each left out is the top-level one. `under_option` given as null says the place there has no option
/// above it (`Some(None)`), where the setting's own place is under one.
/// An additional camera menu path that opens and edits the same underlying setting record (`Setting::also_rows`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(default)]
pub struct AlsoRow {
    pub row: Vec<String>,
    pub row_at: Vec<i64>,
    pub row_icons: Vec<Option<String>>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RowPlace {
    pub row: Option<Vec<String>>,
    pub row_at: Option<Vec<i64>>,
    /// The words for this place's own `row` (`Setting::row_icons`); read only with that row: a place that gives its
    /// row and no words has none there.
    pub row_icons: Option<Vec<Option<String>>>,
    pub row_tab: Option<String>,
    pub row_group: Option<String>,
    #[serde(deserialize_with = "given")]
    pub under_option: Option<Option<String>>,
    pub also_rows: Option<Vec<AlsoRow>>,
}

/// A field that may be given as null, told from one left out (with `#[serde(default)]`, None): given, it is `Some`,
/// null or not.
fn given<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// An array field that may arrive as JSON `null` (`#[serde(default)]` alone only covers missing keys).
fn vec_or_null<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Option::<Vec<T>>::deserialize(d)?.unwrap_or_default())
}

/// One of the camera's menus (`Camera::menus`): one position of its switch of shooting modes, whose menu shows other
/// rows. `name` is the internal menu identifier settings give it (`Setting::row_menus`); optional `label` overrides
/// the visible selector button text (`display_label()`); `modes` the shooting modes it is the menu of, as
/// `memory_sets.modes` and `live_mode` name them; `main_tiles` the tile set of `main_tiles` the Main page shows in it;
/// `hover` plain words for its button.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct MenuDef {
    pub name: String,
    pub label: Option<String>,
    pub modes: Vec<String>,
    pub main_tiles: Option<String>,
    pub hover: Option<String>,
}

impl MenuDef {
    /// Visible selector button label: explicit `label` when present and non-empty, otherwise `name`.
    pub fn display_label(&self) -> &str {
        self.label.as_deref().filter(|s| !s.is_empty()).unwrap_or(&self.name)
    }
}

/// What a switch keeps apart (`Setting::keeps_apart`): the family's setting (`setting`, a key; one that lists its
/// copies), the switch's values with which the camera keeps that family's copies apart (`apart`), and what the camera
/// sets the setting and each copy to when the switch leaves those values on the camera (`untick_sets`), where proved.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct KeepsApart {
    pub setting: String,
    pub apart: Vec<i64>,
    #[serde(default)]
    pub untick_sets: Option<i64>,
}

/// The other limit of two the camera keeps in order (`Setting::at_most`, `at_least`): its key (`setting`), and whether
/// a proof on the camera showed a value chosen past it move it to that value (`moves_it`; false: not tried).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct OtherLimit {
    pub setting: String,
    #[serde(default)]
    pub moves_it: bool,
}

/// One coordinate of a focus frame's centre (`Setting::frame`): which (`axis`, "x" across or "y" down), the setting that
/// holds the other one in the same place (`with`, whose own frame names this one back), the setting whose value in the
/// same section picks the limits where they change with it (`by`; None: they hold whatever the camera's settings), how
/// the shooting mode decides which hold (`in_modes`; `Frame::picks`), and where the centre stops on this axis, by area
/// (`limits`).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Frame {
    pub axis: String,
    pub with: String,
    #[serde(default)]
    pub by: Option<String>,
    /// How each shooting mode's sections pick the limits (`FrameMode`), where the mode decides; empty: every section
    /// reads `by`. A section of a mode no entry names has no limits known.
    #[serde(default)]
    pub in_modes: Vec<FrameMode>,
    pub limits: Vec<FrameLimit>,
}

impl Frame {
    /// Which limits hold in a section whose shooting mode is `mode` (`Doc::section_mode`: a memory set's is the mode
    /// `camera.memory_sets.modes` lists it under, the live settings' the one `camera.live_mode` says) and whose `by`
    /// setting holds `held`: Some((the value of `by` whose limits hold, None where the frame has no `by`; whether that
    /// was inferred rather than measured)). Where a mode entry (`in_modes`) gives an `as_value`, it holds there whatever
    /// `held` is (the a1 II's Movie and S&Q: Stills' limits at 16:9, whatever Aspect Ratio the set holds). None where no
    /// limits are known: in a frame with entries, a mode none names or no mode (the definition does not say the
    /// section's); or `held` unknown where it is read.
    pub fn picks(&self, mode: Option<&str>, held: Option<i64>) -> Option<(Option<i64>, bool)> {
        let entry = match self.in_modes.is_empty() {
            true => None,
            false => Some(self.in_modes.iter().find(|m| mode.is_some_and(|x| m.modes.iter().any(|n| n == x)))?),
        };
        match entry.and_then(|m| m.as_value.map(|v| (v, m.inferred))) {
            Some((v, inferred)) => Some((Some(v), inferred)),
            None if self.by.is_some() => Some((Some(held?), false)),
            None => Some((None, false)),
        }
    }
}

/// Some shooting modes (`modes`, as `camera.memory_sets.modes` names them: a memory set's mode is the one it is listed
/// under, the live settings' `camera.live_mode`'s) and how their sections pick a frame's limits: by reading the frame's
/// `by` (`as_value` None), or as for one value of it, `by` not read there (`as_value`), that inferred rather than
/// measured where `inferred`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct FrameMode {
    pub modes: Vec<String>,
    #[serde(default, rename = "as")]
    pub as_value: Option<i64>,
    #[serde(default)]
    pub inferred: bool,
}

/// Where a frame's centre stops on one axis for some areas (`areas`, Focus Area options as the definition's values name
/// them): a frame measured area by area stops within `range`, for the values of the frame's `by` in `when`; a box whose
/// size the file holds stays whole inside `inside`, so its centre stops half the size its `size` setting holds (in the
/// same section) inside those bounds, the rule proved at the sizes `sizes_tried` (empty: not said), or, with
/// `pictures`, also inside the picture each value of `by` records on the grid's span `grid` (`FramePicture`), each end
/// rounded to the nearest whole number, a half toward the centre.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct FrameLimit {
    pub areas: Vec<String>,
    #[serde(default)]
    pub when: Vec<i64>,
    #[serde(default)]
    pub range: Option<(i64, i64)>,
    #[serde(default)]
    pub inside: Option<(f64, f64)>,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub sizes_tried: Vec<i64>,
    #[serde(default)]
    pub grid: Option<i64>,
    #[serde(default)]
    pub pictures: Vec<FramePicture>,
}

fn nearest_toward_centre_rat(num: i128, den: i128, c_num: i128, c_den: i128) -> i64 {
    let q = num.div_euclid(den);
    let r = num.rem_euclid(den);
    let two_r = r * 2;
    let rounded = if two_r > den || (two_r == den && num * c_den < c_num * den) {
        q + 1
    } else {
        q
    };
    rounded as i64
}

impl FrameLimit {
    /// Compute exact `(lowest, highest)` centre coordinates on this axis for a box of `size` and optional `by_value`.
    pub fn box_limits(&self, size: i64, by_value: Option<i64>) -> Option<(i64, i64)> {
        const SCALE: i128 = 1_000_000;
        let (lo_in, hi_in) = self.inside?;
        if size < 0 {
            return None;
        }
        let lo_n = (lo_in * SCALE as f64).round() as i128;
        let hi_n = (hi_in * SCALE as f64).round() as i128;
        let half = (size as i128) * (SCALE / 2);
        if self.pictures.is_empty() {
            let c_num = lo_n + hi_n;
            let c_den = 2 * SCALE;
            let lo = nearest_toward_centre_rat(lo_n + half, SCALE, c_num, c_den);
            let hi = nearest_toward_centre_rat(hi_n - half, SCALE, c_num, c_den);
            return (lo <= hi).then_some((lo, hi));
        }
        let v = by_value?;
        let pic = self.pictures.iter().find(|p| p.when.contains(&v))?;
        let grid = self.grid? as i128;
        let pn = pic.fraction.0 as i128;
        let pd = pic.fraction.1 as i128;
        if pn <= 0 || pd <= 0 {
            return None;
        }
        let c = grid * (SCALE / 2);
        let lo_in_d = lo_n * pd;
        let hi_in_d = hi_n * pd;
        let c_d = c * pd;
        let edge_lo_d = c * (pd - pn);
        let edge_hi_d = c * (pd + pn);
        let half_d = half * pd;
        let lo_s_d = lo_in_d.max(edge_lo_d) + half_d;
        let hi_s_d = hi_in_d.min(edge_hi_d) - half_d;
        let out_den = SCALE * pn;
        let lo_out = nearest_toward_centre_rat(c * pn + (lo_s_d - c_d), out_den, c, SCALE);
        let hi_out = nearest_toward_centre_rat(c * pn + (hi_s_d - c_d), out_den, c, SCALE);
        (lo_out <= hi_out).then_some((lo_out, hi_out))
    }
}

/// The picture a box's rule uses for some values of the frame's `by` (`when`): the part of the grid's span it covers on
/// the limit's axis, centred (`fraction`, [numerator, denominator]), the grid stretched over it, and the sizes the rule
/// was proved at for those values (`sizes_tried`, empty: not said), or the range of sizes it was proved across
/// (`sizes_range`, both ends and sizes between tried: every size in it counts as tried).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct FramePicture {
    pub when: Vec<i64>,
    pub fraction: (i64, i64),
    #[serde(default)]
    pub sizes_tried: Vec<i64>,
    #[serde(default)]
    pub sizes_range: Option<(i64, i64)>,
}

/// One main option of a setting's `option_tree`: as the camera names it, and either one stored value or the choices on
/// its own axis ([value, label under the option], in the camera's order).
#[derive(Clone, Debug, Deserialize)]
pub struct OptionNode {
    pub label: String,
    #[serde(default)]
    pub value: Option<i64>,
    #[serde(default)]
    pub options: Vec<(i64, String)>,
}

impl OptionNode {
    /// Whether the option opens a choice of its own.
    pub fn is_nest(&self) -> bool {
        !self.options.is_empty()
    }

    /// The stored values the option stands for: its one value, or its choices'.
    pub fn values(&self) -> impl Iterator<Item = i64> + '_ {
        self.value.into_iter().chain(self.options.iter().map(|(v, _)| *v))
    }

    pub fn holds(&self, v: i64) -> bool {
        self.values().any(|x| x == v)
    }

    /// What choosing this option stores: the value held now when it is one of the option's, else its one value or its
    /// first choice among `offered` (the values the editor offers), else its first choice.
    pub fn pick(&self, cur: Option<i64>, offered: &[i64]) -> Option<i64> {
        if let Some(c) = cur.filter(|&c| self.holds(c)) {
            return Some(c);
        }
        self.value.or_else(|| self.options.iter().map(|(v, _)| *v).find(|v| offered.contains(v))).or_else(|| self.options.first().map(|(v, _)| *v))
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct UnprovedSets {
    pub sets: Vec<usize>,
    pub kind: String,
    #[serde(default)]
    pub why: String,
}

/// What the proof line says of a setting whose list was proved partly on another setting (`Setting::list_shared`), after
/// "Proved on the camera": the window's and the page's, in the proof badge and on the Exposure page.
pub const SHARED_LIST_WORDS: &str = "partly on another setting of the same kind";

/// What "unmapped" means of a record no setting names, on hover in the record maps (the window's and the page's): true
/// of every such record, whether or not it ever changed, which the public files never say (docs/decisions/0027).
pub const UNMAPPED_WORDS: &str = "Unmapped: the mapping found no menu row that changes this record, so it does not know \
what the record holds. A change to it is not proved on the camera and is at your own risk.";

/// The same at the head of the Unmapped records page, the window's and the page's, with what to do before changing one.
pub const UNMAPPED_PAGE_WORDS: &str = "Unmapped records: the mapping found no menu row that changes them, so it does not \
know what they hold. A change to one is not proved on the camera and is at your own risk: the camera may refuse or \
misread it, so test an edited file one change at a time.";

/// Why no proof can reach a setting, in a few words, by its kind (`unproved_reason.kind`, the definition schema's); the
/// definition's `why` says it in full on hover. `in_set`: said of one memory set (`unproved_sets`). A kind this editor
/// does not know, from a newer definition, reads as no proof possible.
pub fn unproved_words(kind: &str, in_set: bool) -> String {
    let (words, set_words) = match kind {
        "not_on_camera" => ("Not on this camera", "Not on this camera in this memory set"),
        "skipped" => ("Not proved (skipped)", "Not proved in this memory set (skipped)"),
        "state" => ("Not a menu setting: the camera keeps it", "Not a menu setting in this memory set: the camera keeps it"),
        "camera_only" => ("Written only by the camera's own saves", "Written only by the camera's own saves in this memory set"),
        "equipment" => ("Not proved (needs equipment)", "Not proved in this memory set (needs equipment)"),
        "network" => ("Not proved (network, by hand only)", "Not proved in this memory set (network, by hand only)"),
        "unknown" => ("Not proved (nothing tried moved it)", "Not proved in this memory set (nothing tried moved it)"),
        _ => ("No proof possible", "No proof possible in this memory set"),
    };
    (if in_set { set_words } else { words }).to_string()
}

#[derive(Clone, Debug, Deserialize)]
pub struct UnprovedReason {
    pub kind: String,
    #[serde(default)]
    pub why: String,
}

/// A proof as the lean definition says it (definition format 2): never how, when or in which run it was made, nor
/// where each name came from; that evidence stays with whoever mapped the camera (docs/decisions/0016).
#[derive(Clone, Debug, Deserialize)]
pub struct Proved {
    /// The values a proof on the camera checked: chosen in the menu, or named from the camera's own word.
    #[serde(default)]
    pub values: Vec<i64>,
    /// Some of `values` were named from another setting's proof (one that offers the same list: another key, slot,
    /// hold or copy of the same kind) rather than chosen on this setting; which ones the definition never says, for the
    /// one no proof chose can be the owner's own value (docs/decisions/0016, 0025). An older definition has none.
    #[serde(default)]
    pub shared: bool,
    /// A scale proved by samples instead, and whether they lie on one line.
    #[serde(default)]
    pub sampled: Option<Sampled>,
    /// Evidence tier: omitted/`"camera_proved"` for empirical camera proofs, `"unverified"` for draft/unproved entries.
    #[serde(default)]
    pub evidence_tier: Option<String>,
}

impl Proved {
    /// Whether this proof entry is still unverified rather than confirmed by on-camera testing.
    pub fn is_unverified(&self) -> bool {
        self.evidence_tier.as_deref() == Some("unverified")
    }
}

/// A number shown other than as stored (`Setting::shown_as`): divided by `divide`, with `decimals` decimals.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct ShownAs {
    pub divide: i64,
    #[serde(default)]
    pub decimals: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Sampled {
    /// The samples lie on one straight line, so the values between are inferred (None: too few to tell).
    #[serde(default)]
    pub linear: Option<bool>,
}

/// A value the camera's menus never offer (`Setting::not_offered`): why in plain words, the menu whose list leaves it
/// out, and whether the camera writes it itself all the same (`held`: the factory value, still offered).
#[derive(Clone, Debug, Deserialize)]
pub struct NotOffered {
    pub value: i64,
    pub label: String,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub menu: String,
    #[serde(default)]
    pub held: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct InactiveRule {
    pub record: u16,
    #[serde(default)]
    pub index: Option<u16>,
    #[serde(default)]
    pub name: String,
    /// Inactive while the blocker has one of these values ...
    #[serde(default)]
    pub values: Vec<i64>,
    /// ... or any value except these.
    #[serde(default)]
    pub except: Vec<i64>,
    #[serde(default)]
    pub unlock: Option<i64>,
    #[serde(default)]
    pub unlock_label: String,
}

/// `Setting::inactive_if`: a greyed-out rule that holds only in the shooting modes `family` names (not all of them), or
/// only with a device connected to the HDMI socket (`hdmi_device`), or both.
#[derive(Clone, Debug, Deserialize)]
pub struct InactiveIf {
    #[serde(flatten)]
    pub rule: InactiveRule,
    #[serde(default)]
    pub family: Vec<String>,
    #[serde(default)]
    pub hdmi_device: bool,
}

/// One compound AND clause of `Setting::inactive_rules`: holds when all rules in `all` (and `family`/`hdmi_device`) hold.
#[derive(Clone, Debug, Deserialize)]
pub struct InactiveClause {
    pub all: Vec<InactiveRule>,
    #[serde(default)]
    pub family: Vec<String>,
    #[serde(default)]
    pub hdmi_device: bool,
}

/// Conditional option-level grey rule (`Setting::option_inactive`): specific `option_values` greyed when all conditions hold.
#[derive(Clone, Debug, Deserialize)]
pub struct OptionInactive {
    pub option_values: Vec<i64>,
    pub all: Vec<InactiveRule>,
    #[serde(default)]
    pub family: Vec<String>,
    #[serde(default)]
    pub hdmi_device: bool,
}

impl InactiveRule {
    pub fn slot(&self) -> (u16, Option<u16>) {
        (self.record, self.index)
    }

    pub fn inactive(&self, blocker: Option<i64>) -> bool {
        match blocker {
            None => false,
            Some(v) => self.values.contains(&v) || (!self.except.is_empty() && !self.except.contains(&v)),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct TextRule {
    #[serde(default)]
    pub min_len: usize,
    #[serde(default)]
    pub max_len: usize,
    /// Allowed characters, e.g. "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_".
    #[serde(default)]
    pub charset: String,
    #[serde(default)]
    pub uppercase: bool,
}

impl TextRule {
    pub fn check(&self, t: &str) -> Result<(), String> {
        let n = t.chars().count();
        if n < self.min_len || n > self.max_len {
            return Err(if self.min_len == self.max_len { format!("must be exactly {} characters", self.max_len) }
                       else { format!("must be {}-{} characters", self.min_len, self.max_len) });
        }
        if let Some(c) = t.chars().find(|c| !self.charset.contains(*c)) {
            return Err(format!("'{c}' is not allowed (allowed: {})", self.charset));
        }
        Ok(())
    }
}

/// A record layout (one per camera firmware) the mapping is known to be valid for.
#[derive(Clone, Debug, Deserialize)]
pub struct Layout {
    pub signature: String,
    pub model: String,
    pub firmware: String,
    #[serde(default)]
    pub note: String,
}

/// Where a setting lives: record id plus element index for array records.
pub type Slot = (u16, Option<u16>);

/// A note as the window and the web page show it: nothing outside Expert mode (a note is the mapping team's words),
/// its words in Expert mode.
pub fn note_words(note: &str, expert: bool) -> String {
    if expert { note.to_string() } else { String::new() }
}

impl Layout {
    /// Its note as shown (`note_words`).
    pub fn note_shown(&self, expert: bool) -> String {
        note_words(&self.note, expert)
    }
}

impl Setting {
    /// Its note as shown (`note_words`).
    pub fn note_shown(&self, expert: bool) -> String {
        note_words(&self.note, expert)
    }

    /// Inclusive integer bounds supported by this setting's underlying record layout when no camera range is defined.
    pub fn raw_bounds(&self) -> Option<(i64, i64)> {
        if !self.scalar || self.text.is_some() {
            return None;
        }
        if self.index.is_some_and(|ix| ix & crate::camset::FIELD != 0) {
            return Some((i16::MIN as i64, u16::MAX as i64));
        }
        match self.size {
            1 => Some((i8::MIN as i64, u8::MAX as i64)),
            2 => Some((i16::MIN as i64, u16::MAX as i64)),
            4 => Some((i32::MIN as i64, u32::MAX as i64)),
            8 => Some((i32::MIN as i64, i32::MAX as i64)),
            _ => None,
        }
    }

    /// True when a setting carries `range` purely as an editing grid bound, while every stepped
    /// value in that range already has a human-readable non-numeric option label in `values`.
    pub fn prefers_named_values(&self) -> bool {
        let Some((lo, hi)) = self.range else { return false; };
        if hi < lo || self.values.len() < 2 {
            return false;
        }
        let step = self.step.unwrap_or(1).max(1) as i128;
        let (lo128, hi128) = (lo as i128, hi as i128);
        if ((hi128 - lo128) / step) + 1 > 256 {
            return false;
        }
        let mut has_non_numeric = false;
        let mut v = lo128;
        while v <= hi128 {
            let vi = v as i64;
            let Some(lab) = self.label_for(vi) else {
                return false;
            };
            if lab != vi.to_string() && lab != self.shown_number(vi) {
                has_non_numeric = true;
            }
            v += step;
        }
        has_non_numeric
    }

    /// Whether the camera's menu has no row for it (`unproved_reason.kind` "not_on_camera").
    pub fn not_on_camera(&self) -> bool {
        self.unproved_reason.as_ref().is_some_and(|u| u.kind == "not_on_camera")
    }

    /// One setting kept in several records, shown as one row: the same name in the same place on the camera. A copy the
    /// camera keeps of a setting's value (`copy_of`) is never one of them, though it may share the setting's name and
    /// place (ISO AUTO Max and its stills copy): it is a row of its own, view only, and says whose copy it is.
    pub fn links_with(&self, o: &Setting) -> bool {
        self.key == o.key
            || (self.name == o.name
                && self.same_place(o)
                && self.copy_of.is_none()
                && o.copy_of.is_none()
                && (self.area == o.area || (self.in_sets && o.in_sets)))
    }

    /// Another record of the same row of linked records (`links_with`), in the same tab and group in both layouts (its
    /// own and as on the camera), so every view shows the two as one row: an edit of one takes the other along
    /// (`App::apply`, by `twin_value`). Two unplaced settings of one name in different groups (PP7's and PP8's Black
    /// Level) are never twins.
    pub fn twin_of(&self, o: &Setting) -> bool {
        self.key != o.key && self.links_with(o) && self.tab == o.tab && self.group == o.group
            && crate::menu_rows::camera_tab(self) == crate::menu_rows::camera_tab(o) && crate::menu_rows::camera_group(self) == crate::menu_rows::camera_group(o)
    }

    /// The value twin `o` (`twin_of`) takes when this one takes `v`: its value of the same name; for a number with no
    /// name here, the number itself where `o` is a number too. None when `o` has no such value: the editor does not
    /// guess one (Drive Mode's "Continuous Shooting" in a record that names only the speeds).
    pub fn twin_value(&self, v: i64, o: &Setting) -> Option<i64> {
        match self.label_for(v) {
            Some(label) => o.values.iter().find(|(_, l)| l == label).map(|(x, _)| *x),
            None => o.range.map(|_| v),
        }
    }

    /// The proof state in a few words, and its kind ("ok", "na" no proof can reach it, "no" not proved yet):
    /// one wording for the editor's detail and its web page. The count is of the values a proof checked; a list proved
    /// partly on another setting says so (`list_shared`, `SHARED_LIST_WORDS`).
    pub fn proof_badge(&self) -> (String, &'static str) {
        let shared = if self.list_shared() { format!(", {SHARED_LIST_WORDS}") } else { String::new() };
        match (&self.proved, &self.unproved_reason) {
            (Some(p), _) if p.is_unverified() => ("Not yet proved on camera".into(), "no"),
            (Some(p), _) if p.sampled.is_some() => (format!("Proved on the camera (sampled{shared})"), "ok"),
            (Some(p), _) => {
                let shown = self.values.iter().filter(|(v, _)| p.values.contains(v)).count();
                let of = self.values.len().max(shown);
                (format!("Proved on the camera ({shown}/{of}{shared})"), "ok")
            }
            (None, Some(u)) => (unproved_words(&u.kind, false), "na"),
            (None, None) => ("Not proved on the camera yet".into(), "no"),
        }
    }

    /// Why no proof can reach this setting in one section (a memory set it is not proved in), if so.
    pub fn unproved_in(&self, section: usize) -> Option<&UnprovedSets> {
        self.unproved_sets.as_ref().filter(|u| section > 0 && u.sets.contains(&section))
    }

    /// The proof badge for the setting as one section holds it.
    pub fn proof_badge_in(&self, section: usize) -> (String, &'static str) {
        match self.unproved_in(section) {
            Some(u) => (unproved_words(&u.kind, true), "na"),
            None => self.proof_badge(),
        }
    }

    /// The camera's help for one option, if it was read.
    pub fn option_help(&self, v: i64) -> Option<&str> {
        self.option_help.iter().find(|(x, _)| *x == v).map(|(_, t)| t.as_str())
    }

    pub fn slot(&self) -> Slot {
        (self.id, self.index)
    }

    /// Whether the definition places the setting on a row of the camera's menu (`row`, with a sort key as long).
    pub fn placed(&self) -> bool {
        !self.row.is_empty() && self.row.len() == self.row_at.len()
    }

    /// How many of `row`'s labels lead to the page the setting is on, when it is on one: the rows of its owner's row
    /// and the option (`under_option`, named right after them) whose Right opens a whole page of rows on the camera
    /// (Picture Profile > PP1 > Black Gamma > Level: 2). None for any other setting, a sub-choice shown beside its
    /// option among them (`row` ending at its owner's row).
    pub fn page_prefix(&self) -> Option<usize> {
        let opt = self.under_option.as_deref()?;
        if !self.placed() {
            return None;
        }
        (1..self.row.len().saturating_sub(1)).find(|&p| self.row[p] == opt).map(|p| p + 1)
    }

    /// Whether the setting is on a page an option of its owner's row opens (`page_prefix`), not beside the option.
    pub fn on_page(&self) -> bool {
        self.page_prefix().is_some()
    }

    /// Whether `own` is the row whose option opens the page `self` is on: its row is the rows before the option.
    pub fn page_of(&self, own: &Setting) -> bool {
        self.page_prefix().is_some_and(|n| own.row == self.row[..n - 1] && own.row_at == self.row_at[..n - 1])
    }

    /// On the same row of the camera's menu as `o`, in the same mode's menu (both unplaced counts as the same). Which of
    /// the camera's menus name the records (`row_menus`, `row_places`) is compared only inside one menu, where both are
    /// laid out (`shown_in`, `place_in`): rows laid out for two menus are two rows. So what an edit writes together
    /// (`twin_of`, `App::apply`) never depends on them.
    pub fn same_row(&self, o: &Setting) -> bool {
        self.row == o.row && self.row_at == o.row_at && self.row_mode == o.row_mode
            && (self.shown_in.is_none() || o.shown_in.is_none() || (self.shown_in == o.shown_in && self.row_menus == o.row_menus && self.row_places == o.row_places))
    }

    /// Whether the definition places the setting on a row of any of the camera's menus: its own `row`, or one of
    /// `row_places`.
    pub fn placed_anywhere(&self) -> bool {
        self.placed() || self.row_places.keys().any(|m| self.place_in(m).placed())
    }

    /// The setting as menu `menu` lays it out (`row_places[menu]` before the top-level place, field by field), with
    /// no other mode's menu named (`row_mode`) and that menu alone in `row_menus`, marked as laid out for it
    /// (`shown_in`). Its name, key and record stay the definition's. Laid out already for `menu`: itself.
    pub fn place_in(&self, menu: &str) -> Setting {
        let mut s = self.clone();
        if self.shown_in.as_deref() == Some(menu) {
            return s;
        }
        if let Some(p) = self.row_places.get(menu) {
            // its own row, with its own words or none
            if let Some(r) = &p.row { s.row = r.clone(); s.row_icons = p.row_icons.clone().unwrap_or_default(); }
            if let Some(r) = &p.row_at { s.row_at = r.clone(); }
            if p.row_tab.is_some() { s.row_tab = p.row_tab.clone(); }
            if p.row_group.is_some() { s.row_group = p.row_group.clone(); }
            if let Some(u) = &p.under_option { s.under_option = u.clone(); }
            if let Some(ar) = &p.also_rows {
                s.also_rows = ar.clone();
            } else if p.row.is_some() {
                s.also_rows.clear();
            }
        }
        s.row_mode = None;
        s.row_menus = vec![menu.to_string()];
        s.row_places.clear();
        s.shown_in = Some(menu.to_string());
        s
    }

    /// The words for label `level` of `row` (`row_icons`), trimmed; None where it has none (a missing item, null or
    /// empty).
    pub fn row_words(&self, level: usize) -> Option<&str> {
        self.row_icons.get(level).and_then(|w| w.as_deref()).map(str::trim).filter(|w| !w.is_empty())
    }

    /// In the same place as `o`: the same row and the same option, so the two can be one setting kept in several
    /// records (one row of linked records in the editor).
    pub fn same_place(&self, o: &Setting) -> bool {
        self.same_row(o) && self.under_option == o.under_option
    }

    /// Hex record ID like "0x01d8", "0x05db[0]", or "0x0180@288" (byte-offset field).
    pub fn record_id_hex(&self) -> String {
        match self.index {
            Some(i) if i & crate::camset::FIELD != 0 => format!("0x{:04x}@{}", self.id, i & !crate::camset::FIELD),
            Some(i) => format!("0x{:04x}[{i}]", self.id),
            None => format!("0x{:04x}", self.id),
        }
    }

    /// Display scaling for numeric settings: uses `shown_as` when declared, or falls back to `number_format`
    /// when it specifies `divide > 0` (directional WB fine-tune, f_number, etc.).
    pub fn effective_shown_as(&self) -> Option<ShownAs> {
        if let Some(a) = self.shown_as.filter(|a| a.divide > 0) {
            return Some(a);
        }
        if let Some(nf) = &self.number_format {
            if let Some(divide) = nf.divide.filter(|&d| d > 0) {
                return Some(ShownAs { divide, decimals: nf.decimals.unwrap_or(0) });
            }
        }
        None
    }

    /// Compact badge label for value `v`, if declared in `short_labels`.
    pub fn short_label_for(&self, v: i64) -> Option<&str> {
        self.short_labels.iter().find(|(k, _)| *k == v).map(|(_, l)| l.as_str())
    }

    /// Display label for value `v`: checks `values` first, then read-only `display_labels`.
    pub fn display_label_for(&self, v: i64) -> Option<&str> {
        self.label_for(v).or_else(|| self.display_labels.iter().find(|(k, _)| *k == v).map(|(_, l)| l.as_str()))
    }

    /// A stored number as shown (`shown_as`): 7500 divided by 100 with no decimals is "75", 3 by 10 with one "0.3";
    /// with more decimals when `decimals` would round it (9250 by 100 is "92.5", a step of 250 "2.5"), so no number
    /// shown stands for two stored ones. The number itself when the definition says nothing.
    pub fn shown_number(&self, v: i64) -> String {
        match self.effective_shown_as() {
            Some(a) => {
                let mut d = a.decimals.min(9);
                while d < 9 && (v as i128 * 10i128.pow(d)) % a.divide as i128 != 0 {
                    d += 1;
                }
                format!("{:.*}", d as usize, v as f64 / a.divide as f64)
            }
            None => v.to_string(),
        }
    }

    /// A stored number as shown with its unit: "75 %", or the shown number alone when there is no unit.
    pub fn shown_value(&self, v: i64) -> String {
        if self.unit.is_empty() { self.shown_number(v) } else { format!("{} {}", self.shown_number(v), self.unit) }
    }

    /// The number stored for a shown one ("75", "75 %", "0,3"): multiplied back by `shown_as`'s divide and rounded;
    /// None when it is no number.
    pub fn stored_number(&self, shown: &str) -> Option<i64> {
        let t = shown.trim();
        let t = t.strip_suffix(self.unit.as_str()).filter(|_| !self.unit.is_empty()).unwrap_or(t).trim().replace(',', ".");
        let x: f64 = t.parse().ok().filter(|x: &f64| x.is_finite())?;
        let d = self.effective_shown_as().map_or(1, |a| a.divide);
        Some((x * d as f64).round() as i64)
    }

    pub fn label_for(&self, v: i64) -> Option<&str> {
        self.values.iter().find(|(k, _)| *k == v).map(|(_, l)| l.as_str())
    }

    /// The options as the camera nests them, when the definition's `option_tree` fits the values: each value in it
    /// exactly once, every value there, each option one value or two choices and more, and one option with choices.
    /// None means the flat list.
    pub fn option_tree(&self) -> Option<&[OptionNode]> {
        let tree = &self.option_tree;
        if !tree.iter().any(OptionNode::is_nest) || tree.iter().any(|n| n.value.is_some() == n.is_nest() || n.options.len() == 1) {
            return None;
        }
        let mut held: Vec<i64> = tree.iter().flat_map(OptionNode::values).collect();
        let n = held.len();
        held.sort_unstable();
        held.dedup();
        let mut all: Vec<i64> = self.values.iter().map(|(v, _)| *v).collect();
        all.sort_unstable();
        all.dedup();
        (held.len() == n && held == all).then_some(tree.as_slice())
    }

    /// Whether the option tree shows `option`'s choices itself: a main option of that name with choices, or one whose
    /// choices hold the value of that flat label. A setting placed under such an option (`under_option`) is then not
    /// shown under it a second time.
    pub fn nests_option(&self, option: &str) -> bool {
        self.option_tree().is_some_and(|t| t.iter().filter(|n| n.is_nest()).any(|n| {
            n.label == option || n.options.iter().any(|(v, _)| self.label_for(*v) == Some(option))
        }))
    }

    /// Whether a proof on the camera established `v`, the editor's gate outside Expert mode: true for every value of a
    /// setting with no proof (nothing is known of it, so nothing is held back). In a proved setting, a scale proved by
    /// samples on a straight line (`proved.sampled.linear`) establishes every value, and a range every number in it;
    /// otherwise `v` is established when its proof checked it (`proved.values`: the kit lists there every value a
    /// proof chose and every one it named from the camera's own word or from another setting's proof, `list_shared`,
    /// never a name kept from the old schema).
    pub fn established(&self, v: i64) -> bool {
        let Some(p) = &self.proved else { return true };
        p.sampled.as_ref().is_some_and(|s| s.linear == Some(true)) || p.values.contains(&v)
    }

    /// Whether a proof on the camera checked `v` in `section` (0, the live settings, or a memory set): the setting is
    /// proved, not disputed, not one no proof reaches in that set (`unproved_sets`), and its proof established `v`. The
    /// write and save windows judge an edit by it. Unlike `established`, which lets every value of a setting with no
    /// proof be offered (nothing is known of it, so nothing is held back), a setting with no proof checks nothing. A
    /// value of a list proved partly on another setting (`maybe_lent`) passes too, but the windows' all-clear then says
    /// so instead of calling it checked on the camera (`ALL_CLEAR_SHARED`).
    pub fn checked_on_camera(&self, v: i64, section: usize) -> bool {
        self.proved.as_ref().is_some_and(|p| !p.is_unverified())
            && !self.disputed
            && self.unproved_in(section).is_none()
            && self.established(v)
    }

    /// Whether part of this setting's proved list was proved on another setting that offers the same list
    /// (`Proved::shared`): another key, slot, hold or copy of the same kind. The editor then never says its listed
    /// values were checked on the camera, for it cannot tell which of them were chosen on this one (docs/decisions/0025).
    pub fn list_shared(&self) -> bool {
        self.proved.as_ref().is_some_and(|p| p.shared)
    }

    /// Whether `v` is a value of such a list (`list_shared`) that its proof lists: offered as any proved value, but
    /// perhaps chosen on another setting rather than on this one. A value the proof does not list keeps its treatment
    /// (not checked on the camera).
    pub fn maybe_lent(&self, v: i64) -> bool {
        self.list_shared() && self.proved.as_ref().is_some_and(|p| p.values.contains(&v))
    }

    /// Why no menu of the camera writes this setting in `section`, when none does: the definition's words for
    /// `unproved_reason` (kind "not_on_camera"), or for the memory sets no proof reaches (`unproved_sets`, the same
    /// kind). None when a menu writes it there.
    pub fn not_on_camera_in(&self, section: usize) -> Option<&str> {
        if let Some(u) = self.unproved_in(section).filter(|u| u.kind == "not_on_camera") {
            return Some(u.why.as_str());
        }
        self.unproved_reason.as_ref().filter(|u| u.kind == "not_on_camera").map(|u| u.why.as_str())
    }

    /// The video system `v` belongs to when it is not `system` (`video_system_values`): the first system whose list
    /// holds `v`, when some list holds it and `system`'s does not. None when `system` is not known, when its list holds
    /// `v`, or when no list does (a value offered under both).
    pub fn other_system(&self, v: i64, system: Option<&str>) -> Option<&str> {
        let lists = self.video_system_values.as_ref()?;
        let system = system?;
        if lists.get(system).is_some_and(|l| l.contains(&v)) {
            return None;
        }
        lists.iter().find(|(_, l)| l.contains(&v)).map(|(k, _)| k.as_str())
    }

    /// What the camera stores for a written value, when a verification run saw it replaced.
    pub fn rewrite_of(&self, v: i64) -> Option<i64> {
        self.rewritten.iter().find(|(w, _)| *w == v).map(|(_, s)| *s)
    }

    /// Why the camera may not take this value, if there is a reason: refused, rewritten, never offered by its menus,
    /// or established by no proof on the camera (`established`).
    pub fn acceptance(&self, v: i64) -> Option<String> {
        if self.refused.contains(&v) {
            return Some("the camera refuses files holding this value".into());
        }
        if let Some(s) = self.rewrite_of(v) {
            return Some(format!("the camera stores {} instead", self.label_for(s).map(str::to_string).unwrap_or_else(|| s.to_string())));
        }
        if self.never_offered(v).is_some() {
            return Some("the camera's menus never offer this value; the camera may refuse a file holding it".into());
        }
        if !self.established(v) || self.proved.as_ref().is_some_and(|p| p.is_unverified()) {
            return Some("not checked on the camera yet; the camera may refuse a file holding it".into());
        }
        None
    }

    /// Why the camera's menus never offer `v`, when the definition says so (`not_offered`) and it is not
    /// a `held` factory/empty value (`held` values are accepted by the camera in existing files).
    pub fn never_offered(&self, v: i64) -> Option<&NotOffered> {
        self.not_offered.iter().find(|n| n.value == v && !n.held)
    }

    /// Whether `v` is one the editor offers when the person asks for every value: any but one the menus never offer,
    /// or a reset-only factory sentinel (`held` and not listed in `empty_sentinel_values`), which is shown only when currently held.
    pub fn offerable(&self, v: i64) -> bool {
        !self.not_offered.iter().any(|n| n.value == v && (!n.held || !self.empty_sentinel_values.contains(&n.value)))
    }

    /// The (value, label) pairs to offer: those a proof established (`established`), or all of them when `all` is set;
    /// never one the camera's menus never offer (`never_offered`), whatever `all` says. A caller that shows the value
    /// held now adds it.
    pub fn offered(&self, all: bool) -> Vec<(i64, String)> {
        self.values.iter().filter(|(v, _)| self.offerable(*v) && (all || self.established(*v))).cloned().collect()
    }

    /// How many values `offered` leaves out because no proof on the camera established them, Expert mode's "Offer
    /// values…" bringing them back; those the menus never offer are not counted, for nothing brings them back.
    pub fn hidden_unproved(&self, all: bool) -> usize {
        self.values.iter().filter(|(v, _)| self.offerable(*v) && !all && !self.established(*v)).count()
    }
}

/// One top row of the camera's menus ("menu" in schemas/definition.schema.json, written by kit/definition_update.py from
/// the camera's menu tree): the tab and camera group whose page holds it, its label as the tree names it (the labels
/// a setting's `row` begins with, `#n` included), and its place (`order`, a counter over the whole tree). A row no
/// placed setting of its tab and group claims (none whose `row[0]` is its label) is a row of the camera's menu a
/// settings file does not hold: `menu_rows::lay_out` lays it out as a `Line::NoRecord` among the group's rows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct MenuRow {
    pub tab: String,
    pub group: String,
    pub label: String,
    pub order: i64,
    #[serde(default)]
    pub path: Vec<String>,
    #[serde(default)]
    pub menus: Vec<String>,
}

/// Additive display formatter metadata for numeric settings (`number_format`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct NumberFormat {
    pub kind: String,
    pub divide: Option<i64>,
    pub decimals: Option<u32>,
    pub negative: Option<String>,
    pub positive: Option<String>,
    pub zero: Option<String>,
}

/// Paired 2D grid metadata (`grid_2d`, e.g. White Balance fine-tune A-B × G-M).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Grid2d {
    pub axis: String,
    pub with: String,
    pub bounds: Option<(i64, i64)>,
    pub pad_bounds: Option<(i64, i64)>,
    pub kelvin_key: Option<String>,
    pub sync_global_key: Option<String>,
    pub grid_divisions: Option<usize>,
    pub live_only_note: Option<String>,
}

/// Precomputed 2D matrix metadata for bracket settings (`bracket_grid`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct BracketGridSpec {
    pub rows: Vec<String>,
    pub cols: Vec<String>,
    pub cells: Vec<BracketGridCell>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct BracketGridCell {
    pub row: String,
    pub col: String,
    pub value: i64,
}

/// Paired X/Y coordinate metadata (`coord_pair`), optionally naming box width/height settings and viewfinder canvas size.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct CoordPair {
    pub axis: String,
    pub with: String,
    pub width_key: Option<String>,
    pub height_key: Option<String>,
    pub canvas: Option<(i64, i64)>,
    pub focus_area_key: Option<String>,
}

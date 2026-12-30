//! A group's rows as the camera's menu lists them ("As on the camera"): from each setting's place in its definition
//! (`row`, `row_at`, `under_option`, `row_tab`, `row_group`, `row_mode`, which kit/camkit/placement.py writes from the
//! camera's menu tree and the proofs). The editor knows no menu of its own: a group whose definition places none of
//! its settings stays the flat list. As on the camera a setting is shown in the tab (`camera_tab`) and the camera group
//! (`camera_group`) whose page holds its row, and a tab's groups come in the camera's order (`group_at`).

use crate::schema::{MenuRow, Setting};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// One line of a group laid out as the camera lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// A row of the camera's menu that holds no setting of its own here (a submenu, or a row whose settings bear
    /// other names): its label as drawn, how deep it is, its labels from the group's top row (a mode's name first under
    /// `Line::Mode`), and their places (`row_at`), which with the labels name it for folding (`fold_id`): two rows of
    /// one label, told apart on the camera by an icon alone, fold apart.
    Heading { label: String, depth: usize, path: Vec<String>, at: Vec<i64> },
    /// The settings row `rows[index]`, indented by `depth`. A setting alone on a row of the camera with nothing under
    /// it is that row, under its own name ("Interval Rec Mode" on "Interval Shooting": `place_words` names the row).
    Row { index: usize, depth: usize },
    /// The heading over the rows only another shooting mode's menu has (`row_mode`, its name as the definition gives
    /// it), after the group's Stills rows and in that mode's order: `mode_words` says it.
    Mode(String),
    /// A two-pane screen of the camera (`Setting::screen` on the master record `rows[index]`, its `option_tree()` the
    /// left rail): one line for the screen's camera row, at the depth the row sits, in place of the heading and the
    /// record lines the row would otherwise lay out as. What the screen holds is read from the group's rows, never
    /// from lines: `screen_panes` (the rail's panes, each with the rows whose `pane` names it) and `also_kept` (the
    /// rows on the screen's row that no pane claims). A master whose `option_tree()` does not fit its values has no
    /// rail to draw: its row lays out as any other.
    Screen { index: usize, depth: usize },
    /// The heading over the settings the definition does not place, after the camera's rows.
    More,
    /// A row of the camera's menu a settings file does not hold (`Schema::menu`: the definition's menu row no placed
    /// setting of the group claims, `lay_out`): its label as the camera's menu tree names it, the depth it sits at
    /// (0: the array holds top rows), and its place among the camera's rows (`MenuRow::order`, a counter over the
    /// whole tree — not a `row_at`, and never compared with one). Static text: no setting, so no value, no fold of
    /// its own, no Compare and no proof; the views draw it dimmed with the `CAMERA_ONLY` chip.
    NoRecord { label: String, depth: usize, at: i64 },
}

impl Line {
    /// Indentation depth of a camera menu line (`0` for `More` and `Mode` headings).
    pub fn depth(&self) -> usize {
        match self {
            Line::Heading { depth, .. }
            | Line::Row { depth, .. }
            | Line::Screen { depth, .. }
            | Line::NoRecord { depth, .. } => *depth,
            Line::More | Line::Mode(_) => 0,
        }
    }
}

/// The words of `Line::More`.
pub const MORE: &str = "More settings in this group";

/// The chip a `Line::NoRecord` carries: the row is the camera's menu's alone.
pub const CAMERA_ONLY: &str = "Camera only";

/// The hover of a `Line::NoRecord`: what the row is and why it is shown, the same words in the window, on the page
/// and in the kit's proof viewer (decision 28).
pub const NO_RECORD_HOVER: &str = "The camera's menu has this row, but a settings file does not hold it. Shown so the menu reads as the camera draws it; nothing on it is saved, changed or compared.";

/// The words of a screen's also-kept section (`also_kept`), the count of its records after them: the window's and
/// the page's one section for them (overridden by `camera.ui.also_kept_label`).
pub const ALSO_KEPT: &str = "Saved positions";

/// The words of a `Line::Mode` heading: "In Movie mode".
pub fn mode_words(mode: &str) -> String {
    format!("In {mode} mode")
}

/// The group that shows `s` while the rows are laid out as on the camera: the camera group whose page holds its row
/// (`row_group`), else its own. The flat list, Compare and the exports keep `group`.
pub fn camera_group(s: &Setting) -> &str {
    s.row_group.as_deref().filter(|g| !g.is_empty() && s.placed()).unwrap_or(&s.group)
}

/// The tab that shows `s` while the rows are laid out as on the camera: the tab whose menu holds its row (`row_tab`:
/// the Custom Key cells a definition keeps in another tab sit on the key settings' row), else its own. The flat list,
/// Compare and the exports keep `tab`.
pub fn camera_tab(s: &Setting) -> &str {
    s.row_tab.as_deref().filter(|t| !t.is_empty() && s.placed()).unwrap_or(&s.tab)
}

/// Where a group comes in its tab as on the camera: the number of the first of its rows the definition places
/// (`row_at`, counted over the tab's rows with the other modes' slotted in), None when it places none.
pub fn group_at<'a>(settings: impl IntoIterator<Item = &'a Setting>) -> Option<i64> {
    settings.into_iter().filter(|s| s.placed()).map(|s| s.row_at[0]).min()
}

/// A tab's groups' sort key as on the camera: the ones it places rows of by `group_at`, a page an option opens
/// (`Setting::on_page`) after the group of its owner's row, by the option's place (PP1, PP2… PP10), then the others by
/// their place in the definition (`order`, the first setting's), each by name last.
pub fn group_key<'a>(order: i64, name: &str, settings: impl IntoIterator<Item = &'a Setting>) -> (bool, i64, i64, String) {
    let settings: Vec<&Setting> = settings.into_iter().collect();
    let page = settings.iter().filter_map(|s| s.page_prefix().map(|n| s.row_at[n - 1])).min().unwrap_or(-1);
    match group_at(settings) {
        Some(at) => (false, at, page, name.to_string()),
        None => (true, order, page, name.to_string()),
    }
}

/// A row's label as the camera draws it: where two rows under one row bear one label, the definition tells them apart
/// by `#n` after it (docs/DATA_CONTRACTS.md, "Where a setting sits on the camera"), which is not drawn. The label
/// itself, with its `#n`, tells the rows apart.
pub fn drawn(label: &str) -> &str {
    match label.rsplit_once('#') {
        Some((l, n)) if !l.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => l,
        _ => label,
    }
}

/// A row's label as drawn with its words (`Setting::row_words`): the label without its `#n` (`drawn`), then the words
/// in brackets where there are any ("Custom Key/Dial Set. (Still)"), as the camera tells such rows apart by an icon.
pub fn with_words(label: &str, words: Option<&str>) -> String {
    match words.map(str::trim).filter(|w| !w.is_empty()) {
        Some(w) => format!("{} ({w})", drawn(label)),
        None => drawn(label).to_string(),
    }
}

/// `s`'s row as drawn, from its top label down, each with its words: "Custom Key/Dial Set. (Still) > Custom Key 1".
pub fn drawn_row(s: &Setting) -> String {
    s.row.iter().enumerate().map(|(i, l)| with_words(l, s.row_words(i))).collect::<Vec<_>>().join(" > ")
}

/// The title of a leaf of the camera-layout tree (a `Line::Row`): a leaf that is a row of the camera's menu of its own
/// (placed, with no option above it) is titled as the camera draws it, its row's last label with its words
/// (`with_words`: "Tracking Shift Range" for the row the definition names "Subject Recognition Person Tracking Subject
/// Shift Range", "Custom Key/Dial Set. (Still)" where the camera tells such rows apart by an icon alone); a leaf that
/// is no row of the camera's own keeps the internal name, which stays unique: an option's sub-choice, where the row's
/// last label is the owner's row and not the leaf's, and a setting the definition does not place. The flat list,
/// Search, Compare and the exports draw the internal name alone. Worked out here once, beside `lay_out`, for every
/// consumer of the layout (the window's Menu, the web page, the kit's copy in camkit/menu_rows.py); which leaves a
/// view draws, and which of two alike titles under one heading it keeps, is the caller's (`App::listed`).
pub fn leaf_label(s: &Setting) -> String {
    (s.placed() && s.under_option.is_none())
        .then(|| s.row.last().map(|l| with_words(l, s.row_words(s.row.len() - 1))).filter(|t| !t.is_empty()))
        .flatten()
        .unwrap_or_else(|| s.name.clone())
}

/// What names a heading for folding (`Line::Heading`): each of its labels with its place (`row_at`), a mode's name before
/// them as it is, so two rows of one label in one group (Custom Key/Dial Set. for stills and for movies) fold apart.
pub fn fold_id(path: &[String], at: &[i64]) -> Vec<String> {
    let lead = path.len().saturating_sub(at.len());
    path.iter().enumerate().map(|(i, l)| match i.checked_sub(lead).and_then(|j| at.get(j)) {
        Some(n) => format!("{l}@{n}"),
        None => l.clone(),
    }).collect()
}

/// What names a fold in the set of folded rows (`Folds`, `App::folded`): the tab, the camera group and the heading's
/// labels (`fold_id`), joined by the unit separator, which no label holds. One function for the key the view folds by
/// and the key the preferences keep, so the two can never drift apart.
pub fn fold_key(tab: &str, group: &str, path: &[String]) -> String {
    format!("{tab}\u{1f}{group}\u{1f}{}", path.join("\u{1f}"))
}

/// The Menu's fold state as `prefs.json` keeps it between runs: the fold keys (`fold_key`) of every definition the
/// editor has met, by that definition's own id — its file name without the `.json`, `<model>_fw<fw>`
/// (`Schema::file_name`). Kept per definition so a second body's folds of same-named rows never leak into this one,
/// and so a definition's entry holds only what its last session left: `remember` replaces it whole, which prunes the
/// keys of rows a later firmware renamed or moved instead of letting them pile up in the file. Such a key is inert in
/// any case — it matches no heading, so `hidden` folds nothing by it.
///
/// Forgiving to read, as every field of `Prefs` is: an empty object parses and a definition never folded in restores
/// nothing. That matters more than it looks: `Prefs::read_from` renames the whole file to `prefs.json.bad` when a
/// field of it fails to parse (editor/src/window/prefs.rs), and the known cameras and the recent files go with it, so
/// the fold state must never be the reason that happens. The keys are kept in a `BTreeMap` of `BTreeSet`s, not hashes:
/// `Prefs::save` writes only when the file's text changed, which a hash's order from one run to the next would break.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folds(BTreeMap<String, BTreeSet<String>>);

impl Folds {
    /// Store `keys` as `def`'s whole fold state, replacing what was stored for it (and leaving nothing stored when
    /// `keys` is empty): the window writes its current set of folds wholesale, so the dead keys of an earlier session
    /// go with it.
    pub fn remember(&mut self, def: &str, keys: impl IntoIterator<Item = String>) {
        let keys: BTreeSet<String> = keys.into_iter().collect();
        if keys.is_empty() {
            self.0.remove(def);
        } else {
            self.0.insert(def.to_string(), keys);
        }
    }

    /// The keys stored for `def`: what goes into the window's set of folds when that definition loads. Empty for a
    /// definition never folded in, and for one whose entry another session pruned.
    pub fn restore(&self, def: &str) -> HashSet<String> {
        self.0.get(def).map_or_else(HashSet::new, |k| k.iter().cloned().collect())
    }
}

/// Lower-case letters and digits only, as the kit compares menu labels (camkit.placement.norm).
pub fn norm(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

/// Whether `s` is its row's own setting: placed, named as the row, and not the sub-choice of an option.
pub fn is_own(s: &Setting) -> bool {
    s.placed()
        && s.under_option.is_none()
        && s.row.last().is_some_and(|l| {
            norm(l) == norm(&s.name)
                && l.chars().filter(|&c| c == '★').count() == s.name.chars().filter(|&c| c == '★').count()
        })
}

/// The row's own setting among `rows` (each a row of linked settings, the first leading) that `s` is a sub-choice
/// of, when `s` is one and its row's setting is there.
pub fn owner<'a>(rows: impl IntoIterator<Item = &'a Setting>, s: &Setting) -> Option<&'a Setting> {
    s.under_option.as_ref()?;
    rows.into_iter().find(|o| is_own(o) && o.same_row(s))
}

/// The row's own setting among `rows` that shows `s` beside its option in the detail panel, so that `s` is no row of
/// its own as on the camera: `s` a sub-choice (`owner`) of an option its owner lists, and not one of the choices the
/// owner's option tree nests already (`Setting::nests_option`). None for any other setting, which stays a row.
pub fn beside_owner<'a>(rows: impl IntoIterator<Item = &'a Setting>, s: &Setting) -> Option<&'a Setting> {
    let opt = s.under_option.as_ref()?;
    owner(rows, s).filter(|o| o.values.iter().any(|(_, l)| l == opt) && !o.nests_option(opt))
}

/// The settings of `among` shown beside `own`'s options (`beside_owner`: the sub-choices of its options, but those its
/// option tree nests already), each with the option: in the order `own` lists its options, an option's several
/// sub-choices (White Balance's fine-tune, Creative Look's parameters) by their `order` in the definition, then name.
pub fn sub_choices<'a>(own: &Setting, among: impl IntoIterator<Item = &'a Setting>) -> Vec<(&'a Setting, String)> {
    if !is_own(own) {
        return Vec::new();
    }
    let mut out: Vec<(usize, &Setting, String)> = among.into_iter()
        // a setting on the page an option opens is no choice beside it (`pages`)
        .filter(|s| s.same_row(own) && s.key != own.key && !s.on_page())
        .filter_map(|s| {
            let opt = s.under_option.as_ref().filter(|o| !own.nests_option(o))?;
            let at = own.values.iter().position(|(_, l)| l == opt)?;
            Some((at, s, opt.clone()))
        })
        .collect();
    out.sort_by_key(|a| (a.0, a.1.order));
    // one setting kept in several records is one choice, as it is one row
    let mut seen: Vec<&Setting> = Vec::new();
    out.retain(|(_, s, _)| {
        let new = !seen.iter().any(|o| o.links_with(s));
        seen.push(s);
        new
    });
    out.into_iter().map(|(_, s, o)| (s, o)).collect()
}

/// A page of rows an option of a row opens on the camera (Picture Profile's PP1: Black Level, Gamma, Black Gamma >
/// Range, Level…), from the settings on it (`Setting::on_page`): the option, the group that holds the page's rows as
/// on the camera (the group of the row that opens it, `opener_group`), a setting on it to open the page by, and how
/// many settings it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub option: String,
    pub group: String,
    pub key: String,
    pub count: usize,
}

/// The pages `own`'s options open (`Page`), from the settings of `among` on them, in the order `own` lists its
/// options; none unless `own` is its row's own setting. Its options' sub-choices are not among them (`sub_choices`).
pub fn pages<'a>(own: &Setting, among: impl IntoIterator<Item = &'a Setting>) -> Vec<Page> {
    if !is_own(own) {
        return Vec::new();
    }
    let mut out: Vec<(usize, Page)> = Vec::new();
    for s in among.into_iter().filter(|s| s.page_of(own)) {
        let Some(opt) = s.under_option.as_deref() else { continue };
        let Some(at) = own.values.iter().position(|(_, l)| l == opt) else { continue };
        match out.iter_mut().find(|(_, p)| p.option == opt) {
            Some((_, p)) => p.count += 1,
            None => out.push((at, Page { option: opt.to_string(), group: camera_group(own).to_string(), key: s.key.clone(), count: 1 })),
        }
    }
    out.sort_by_key(|(at, _)| *at);
    out.into_iter().map(|(_, p)| p).collect()
}

/// The page of `own`'s option `option` (`pages`), if it opens one.
pub fn page_for<'a>(pages: &'a [Page], option: &str) -> Option<&'a Page> {
    pages.iter().find(|p| p.option == option)
}

/// The camera group of the row whose option opens the page `s` is on (`Setting::page_of`), among `among`: the
/// group the page's rows are shown in as on the camera, which reaches them from that row (Picture Profile's row
/// in Color/Tone for a profile's parameters). None where `s` is on no page: a row of the camera's own, a
/// sub-choice beside its owner's option (a look's parameters, which the definition places on the look's row
/// itself, carry the row's group as their `Setting::row_group`), and a setting the definition places on no row.
pub fn opener_group<'a>(s: &Setting, among: impl IntoIterator<Item = &'a Setting>) -> Option<&'a str> {
    s.on_page().then(|| among.into_iter().find(|o| o.placed() && s.page_of(o))).flatten().map(camera_group)
}

/// The setting a page's row stands for: a copy the camera keeps of a setting's value (`copy_of`) stands for that
/// setting, so the copies of a page's parameter are one row of it, side by side, as the definition says, never by
/// their names.
pub fn row_of(s: &Setting) -> String {
    s.copy_of.clone().unwrap_or_else(|| s.key.clone())
}

/// The two-pane screens among a group's placed rows (`lay_out`): the master rows (`Setting::screen` with an
/// `option_tree()` that fits the values, so there is a rail to draw) and the rows on a screen's camera row that the
/// screen line stands for (`screen_panes`, `also_kept` reach them; no line of their own).
#[derive(Default)]
struct Screens {
    masters: HashSet<usize>,
    members: HashSet<usize>,
}

fn screens_of(rows: &[Vec<Setting>], placed: &[usize]) -> Screens {
    let mut out = Screens::default();
    for &i in placed {
        let s = &rows[i][0];
        if !s.screen || s.option_tree().is_none() {
            continue;
        }
        out.masters.insert(i);
        for &j in placed {
            if j != i && rows[j][0].same_row(s) {
                out.members.insert(j);
            }
        }
    }
    out
}

/// The group's rows (each a row of linked settings, the first leading) laid out as the camera lists them: the rows
/// its definition places in the camera's order, a submenu's rows indented under it, a row with no setting of its own
/// as a heading over its settings; an option's sub-choice is no row when its row's own setting is in the group
/// (`beside_owner`: the detail panel shows it beside the option, as the camera opens it with Right), else under the
/// row's heading; a setting on the page an option opens (`Setting::on_page`) is laid out as that page, its rows'
/// headings over their rows and the stills and movie copies of one parameter side by side - under its owner's row
/// where the group holds that row, as the camera reaches the page from it, and with the owner's row and the option
/// left out where it does not (the option kept as the top heading when the group holds the pages of several
/// options); a two-pane screen of
/// the camera (`Setting::screen` on the master record) is one `Line::Screen` for its row, the records the screen
/// holds left to `screen_panes` and `also_kept`; then the rows only another
/// mode's menu has, under `Line::Mode`, mode by mode (the one whose first row comes first, first); then, under
/// `Line::More`, the rows it does not place, as they came. A group whose definition places none of its rows comes
/// back as it is, with no heading.
///
/// `menu` is the group's camera menu rows (`Schema::menu` for the group's tab and camera group, empty for a
/// definition without them): with `show_no_record`, a row of it no placed setting of the group claims (none whose
/// `row[0]` is its label, compared as the kit compares menu labels: `drawn`, `norm`) becomes a `Line::NoRecord` in
/// the camera's order, interleaved with the Stills rows by the label sequence (`with_no_record`; a `MenuRow::order`
/// and a `row_at` are different numeric spaces and are never compared), the mode sections and `Line::More` staying
/// after them as they were. Without `show_no_record`, or with no `menu`, the lines are exactly the file's rows'.
pub fn lay_out(rows: &[Vec<Setting>], menu: &[MenuRow], show_no_record: bool) -> Vec<Line> {
    let every_placed: Vec<usize> = (0..rows.len()).filter(|&i| rows[i][0].placed()).collect();
    if every_placed.is_empty() {
        if show_no_record && !menu.is_empty() {
            let mut out: Vec<Line> = menu.iter()
                .filter(|m| m.path.len() <= 1)
                .map(|m| Line::NoRecord { label: m.label.clone(), depth: 0, at: m.order })
                .collect();
            if !rows.is_empty() {
                out.push(Line::More);
                out.extend((0..rows.len()).map(|index| Line::Row { index, depth: 0 }));
            }
            return out;
        }
        return (0..rows.len()).map(|index| Line::Row { index, depth: 0 }).collect();
    }
    // a sub-choice shown beside its owner's option is no row (its owner, placed, stays one)
    let placed: Vec<usize> = every_placed.iter().copied().filter(|&i| beside_owner(rows.iter().map(|r| &r[0]), &rows[i][0]).is_none()).collect();
    // the page's rows without the labels leading to it: its owner's row and, when it is the group's one page, the option
    let mut lead: Vec<(&[String], &[i64])> = Vec::new();
    for &i in &placed {
        let s = &rows[i][0];
        if let Some(n) = s.page_prefix() {
            if !lead.contains(&(&s.row[..n], &s.row_at[..n])) {
                lead.push((&s.row[..n], &s.row_at[..n]));
            }
        }
    }
    // a page whose owner's row is a row of this group keeps its whole path, so that its rows nest under that row,
    // as the camera reaches them from it (Picture Profile's row over its profiles' parameters, Zebra Level's over
    // its Custom boxes); a group that is the page alone has no row of its owner's to nest under
    let own_at: Vec<&[i64]> = placed.iter().map(|&i| &rows[i][0]).filter(|s| is_own(s)).map(|s| s.row_at.as_slice()).collect();
    let nested: Vec<&[i64]> = lead.iter().map(|(_, at)| &at[..at.len() - 1]).filter(|owner| own_at.contains(owner)).collect();
    let one = lead.len() == 1;
    let strip = |s: &Setting| match s.page_prefix() {
        Some(n) if nested.contains(&&s.row_at[..n - 1]) => 0,
        Some(n) => if one { n } else { n - 1 },
        None => 0,
    };
    let screens = screens_of(rows, &placed);
    let mut lines = Vec::new();
    nest(rows, placed.iter().copied().filter(|&i| rows[i][0].row_mode.is_none()).collect(), None, &strip, &screens, &mut lines);
    let mut modes: Vec<(i64, &str)> = Vec::new();
    for &i in &placed {
        if let Some(m) = rows[i][0].row_mode.as_deref() {
            match modes.iter_mut().find(|(_, x)| *x == m) {
                Some(e) => e.0 = e.0.min(rows[i][0].row_at[0]),
                None => modes.push((rows[i][0].row_at[0], m)),
            }
        }
    }
    modes.sort();
    for (_, m) in modes {
        lines.push(Line::Mode(m.to_string()));
        nest(rows, placed.iter().copied().filter(|&i| rows[i][0].row_mode.as_deref() == Some(m)).collect(), Some(m), &strip, &screens, &mut lines);
    }
    let rest: Vec<usize> = (0..rows.len()).filter(|&i| !rows[i][0].placed()).collect();
    if !rest.is_empty() {
        lines.push(Line::More);
        lines.extend(rest.into_iter().map(|index| Line::Row { index, depth: 0 }));
    }
    if show_no_record && !menu.is_empty() {
        lines = with_no_record(rows, &every_placed, menu, lines);
    }
    lines
}

/// The camera's menu rows `menu` that no row of the group claims interleaved among `lines` as `Line::NoRecord`s
/// (`lay_out`): the stills part of `lines` cut into its top-level blocks (a depth-0 line with the deeper lines under
/// it), then `menu` walked in the camera's order — a claimed label flushes the blocks up to the one whose top line
/// bears it (a block no menu row names flushes with the next claimed one, so the file's rows keep their order among
/// themselves), and an unclaimed one becomes its `Line::NoRecord` where the walk stands. The blocks none claimed,
/// then the mode and More sections, stay after, as they were.
fn line_depth(l: &Line) -> usize {
    l.depth()
}

fn child_top_label(block: &[Line], hpath: &[String], rows: &[Vec<Setting>]) -> String {
    match &block[0] {
        Line::Heading { path, .. } => path.last().cloned().unwrap_or_default(),
        Line::Row { index, .. } | Line::Screen { index, .. } => {
            let row = &rows[*index][0].row;
            if row.len() > hpath.len() {
                return row[hpath.len()].clone();
            }
            if let Some(last) = hpath.last() {
                for i in 0..row.len().saturating_sub(1) {
                    if norm(drawn(&row[i])) == norm(drawn(last)) {
                        return row[i + 1].clone();
                    }
                }
            }
            row.last().cloned().unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn fill_sub_no_records(
    seq: Vec<Line>,
    sub_by_parent: &BTreeMap<Vec<String>, Vec<&MenuRow>>,
    claimed_counts: &HashMap<Vec<String>, usize>,
    rows: &[Vec<Setting>],
) -> Vec<Line> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < seq.len() {
        let l = &seq[i];
        let Line::Heading { depth: hdepth, path: hpath, .. } = l else {
            out.push(l.clone());
            i += 1;
            continue;
        };
        out.push(l.clone());
        let mut end = i + 1;
        while end < seq.len() && line_depth(&seq[end]) > *hdepth {
            end += 1;
        }
        let body = &seq[i + 1..end];
        let mut child_blocks: Vec<Vec<Line>> = Vec::new();
        for x in body {
            if line_depth(x) <= hdepth + 1 || child_blocks.is_empty() {
                child_blocks.push(vec![x.clone()]);
            } else if let Some(last) = child_blocks.last_mut() {
                last.push(x.clone());
            }
        }
        child_blocks = child_blocks.into_iter()
            .map(|b| fill_sub_no_records(b, sub_by_parent, claimed_counts, rows))
            .collect();
        let pkey: Vec<String> = hpath.iter().map(|x| norm(drawn(x))).collect();
        if let Some(subs) = sub_by_parent.get(&pkey) {
            let block_keys: Vec<String> = child_blocks.iter().map(|b| norm(drawn(&child_top_label(b, hpath, rows)))).collect();
            let mut block_counts: HashMap<String, usize> = HashMap::new();
            for bk in &block_keys {
                *block_counts.entry(bk.clone()).or_default() += 1;
            }
            let mut hidden_claims: HashMap<String, usize> = HashMap::new();
            let mut want_keys: Vec<String> = Vec::with_capacity(subs.len());
            for m in subs {
                let want_full: Vec<String> = m.path.iter().map(|x| norm(drawn(x))).collect();
                let want = want_full.last().cloned().unwrap_or_default();
                if let Some(&total) = claimed_counts.get(&want_full) {
                    let bc = block_counts.get(&want).copied().unwrap_or(0);
                    hidden_claims.entry(want.clone()).or_insert_with(|| total.saturating_sub(bc));
                }
                want_keys.push(want);
            }
            let mut used = vec![false; child_blocks.len()];
            for (wi, m) in subs.iter().enumerate() {
                let want = &want_keys[wi];
                if let Some(j) = (0..child_blocks.len()).find(|&k| !used[k] && block_keys[k] == *want) {
                    let future_wants: HashSet<&str> = want_keys[wi + 1..].iter().map(String::as_str).collect();
                    for k in 0..j {
                        if !used[k] && !future_wants.contains(block_keys[k].as_str()) {
                            out.extend(std::mem::take(&mut child_blocks[k]));
                            used[k] = true;
                        }
                    }
                    out.extend(std::mem::take(&mut child_blocks[j]));
                    used[j] = true;
                } else if let Some(c) = hidden_claims.get_mut(want).filter(|c| **c > 0) {
                    *c -= 1;
                } else {
                    out.push(Line::NoRecord { label: m.label.clone(), depth: hdepth + 1, at: m.order });
                }
            }
            for (k, b) in child_blocks.iter_mut().enumerate() {
                if !used[k] {
                    out.extend(std::mem::take(b));
                }
            }
        } else {
            for b in child_blocks {
                out.extend(b);
            }
        }
        i = end;
    }
    out
}

fn with_no_record(rows: &[Vec<Setting>], placed: &[usize], menu: &[MenuRow], lines: Vec<Line>) -> Vec<Line> {
    let top_menu: Vec<&MenuRow> = menu.iter().filter(|m| m.path.len() < 2).collect();
    let sub_menu: Vec<&MenuRow> = menu.iter().filter(|m| m.path.len() >= 2).collect();
    let split = lines.iter().position(|l| matches!(l, Line::Mode(_) | Line::More)).unwrap_or(lines.len());
    let tail = lines[split..].to_vec();
    let mut blocks: Vec<Vec<Line>> = Vec::new();
    for l in lines.into_iter().take(split) {
        let depth = line_depth(&l);
        if depth == 0 || blocks.is_empty() {
            blocks.push(vec![l]);
        } else if let Some(last) = blocks.last_mut() {
            last.push(l);
        }
    }
    // a block's top label: a heading's path begins at the camera's top label, a row's is its first setting's row[0]
    let top = |b: &[Line]| -> String {
        match &b[0] {
            Line::Heading { path, .. } => path.first().cloned().unwrap_or_default(),
            Line::Row { index, .. } | Line::Screen { index, .. } => rows[*index][0].row.first().cloned().unwrap_or_default(),
            _ => String::new(),
        }
    };
    let mut walk: Vec<&MenuRow> = top_menu;
    walk.sort_by_key(|m| m.order);
    let block_keys: Vec<String> = blocks.iter().map(|b| norm(drawn(&top(b)))).collect();
    let mut block_counts: HashMap<String, usize> = HashMap::new();
    for bk in &block_keys {
        *block_counts.entry(bk.clone()).or_default() += 1;
    }
    // Count distinct placed top-level rows claiming each normalized label (handles duplicate-label icon rows and
    // placed rows without a top block such as mode-only or beside_owner rows).
    type TopSlot<'a> = (Option<i64>, Option<&'a str>, Option<&'a str>);
    let mut placed_slots: HashMap<String, HashSet<TopSlot<'_>>> = HashMap::new();
    for &i in placed {
        let s = &rows[i][0];
        let paths = std::iter::once((&s.row, &s.row_at, &s.row_icons)).chain(
            s.also_rows
                .iter()
                .filter(|ar| ar.row.len() == ar.row_at.len())
                .map(|ar| (&ar.row, &ar.row_at, &ar.row_icons)),
        );
        for (row, row_at, row_icons) in paths {
            if let Some(first) = row.first() {
                let lbl = norm(drawn(first));
                let slot = (
                    row_at.first().copied(),
                    row_icons.first().and_then(|o| o.as_deref()),
                    s.row_mode.as_deref(),
                );
                placed_slots.entry(lbl).or_default().insert(slot);
            }
        }
    }
    let mut hidden_claims: HashMap<String, usize> = placed_slots
        .into_iter()
        .map(|(lbl, slots)| {
            let bc = block_counts.get(&lbl).copied().unwrap_or(0);
            (lbl, slots.len().saturating_sub(bc))
        })
        .collect();
    let want_keys: Vec<String> = walk.iter().map(|m| norm(drawn(&m.label))).collect();
    let mut used = vec![false; blocks.len()];
    let mut out = Vec::new();
    for (wi, m) in walk.iter().enumerate() {
        let want = &want_keys[wi];
        if let Some(j) = (0..blocks.len()).find(|&k| !used[k] && block_keys[k] == *want) {
            let future_wants: HashSet<&str> = want_keys[wi + 1..].iter().map(String::as_str).collect();
            for k in 0..j {
                if !used[k] && !future_wants.contains(block_keys[k].as_str()) {
                    out.extend(std::mem::take(&mut blocks[k]));
                    used[k] = true;
                }
            }
            out.extend(std::mem::take(&mut blocks[j]));
            used[j] = true;
        } else if let Some(c) = hidden_claims.get_mut(want).filter(|c| **c > 0) {
            *c -= 1;
        } else {
            out.push(Line::NoRecord { label: m.label.clone(), depth: 0, at: m.order });
        }
    }
    for (k, b) in blocks.iter_mut().enumerate() {
        if !used[k] {
            out.extend(std::mem::take(b));
        }
    }
    if !sub_menu.is_empty() {
        type PathSlot<'a> = (Vec<i64>, Option<&'a str>, Option<&'a str>);
        let mut claimed_slots: HashMap<Vec<String>, HashSet<PathSlot<'_>>> = HashMap::new();
        for &i in placed {
            let s = &rows[i][0];
            let paths = std::iter::once((&s.row, &s.row_at, &s.row_icons)).chain(
                s.also_rows
                    .iter()
                    .filter(|ar| ar.row.len() == ar.row_at.len())
                    .map(|ar| (&ar.row, &ar.row_at, &ar.row_icons)),
            );
            for (row, row_at, row_icons) in paths {
                for k in 1..=row.len() {
                    let p: Vec<String> = row[..k].iter().map(|x| norm(drawn(x))).collect();
                    let at_prefix = row_at[..k.min(row_at.len())].to_vec();
                    let ic = row_icons.get(k - 1).and_then(|o| o.as_deref());
                    claimed_slots.entry(p).or_default().insert((at_prefix, ic, s.row_mode.as_deref()));
                }
            }
        }
        let claimed_counts: HashMap<Vec<String>, usize> = claimed_slots.into_iter().map(|(p, st)| (p, st.len())).collect();
        let mut sub_sorted = sub_menu;
        sub_sorted.sort_by_key(|m| m.order);
        let mut sub_by_parent: BTreeMap<Vec<String>, Vec<&MenuRow>> = BTreeMap::new();
        for m in sub_sorted {
            let pkey: Vec<String> = m.path[..m.path.len() - 1].iter().map(|x| norm(drawn(x))).collect();
            sub_by_parent.entry(pkey).or_default().push(m);
        }
        out = fill_sub_no_records(out, &sub_by_parent, &claimed_counts, rows);
    }
    out.extend(tail);
    out
}

/// The rows `placed` of one menu (the Stills menu's, or `mode`'s) nested as the camera lists them, onto `lines`; a
/// mode's headings are named for folding after the mode, so they fold apart from the Stills rows of the same labels.
/// `strip(s)` is how many of a setting's labels lead to the page it is on and are left out (`lay_out`). A screen's
/// master row is its `Line::Screen`, and the rows the screen holds (`screens.members`) get no line of their own.
fn nest(rows: &[Vec<Setting>], placed: Vec<usize>, mode: Option<&str>, strip: &dyn Fn(&Setting) -> usize, screens: &Screens, lines: &mut Vec<Line>) {
    type Node = (Vec<i64>, Vec<String>);
    struct Placement<'a> {
        row_idx: usize,
        row: &'a [String],
        row_at: &'a [i64],
        row_icons: &'a [Option<String>],
        strip_k: usize,
        is_also: bool,
    }
    let mut placements: Vec<Placement<'_>> = Vec::with_capacity(placed.len());
    for &i in &placed {
        if screens.members.contains(&i) {
            continue;          // a screen's record: its Line::Screen stands for it (screen_panes, also_kept)
        }
        let s = &rows[i][0];
        let k = strip(s);
        placements.push(Placement {
            row_idx: i,
            row: &s.row,
            row_at: &s.row_at,
            row_icons: &s.row_icons,
            strip_k: k,
            is_also: false,
        });
        if !screens.masters.contains(&i) {
            for ar in &s.also_rows {
                if ar.row.len() == ar.row_at.len() && ar.row.len() > k {
                    placements.push(Placement {
                        row_idx: i,
                        row: &ar.row,
                        row_at: &ar.row_at,
                        row_icons: &ar.row_icons,
                        strip_k: k,
                        is_also: true,
                    });
                }
            }
        }
    }
    let node_p = |p: &Placement<'_>, n: usize| -> Node {
        let k = p.strip_k;
        (p.row_at[k..k + n].to_vec(), p.row[k..k + n].to_vec())
    };
    let len_p = |p: &Placement<'_>| p.row.len() - p.strip_k;
    // which rows sit on each of the camera's rows (a page's stills and movie copies of one parameter as one), and
    // which have rows deeper down
    let mut here: HashMap<Node, HashSet<String>> = HashMap::new();
    let mut deeper: HashSet<Node> = HashSet::new();
    // the words each of the camera's rows is drawn with (`row_icons`): those every setting on or under it agrees on, none
    // where one has other words or none
    let mut words: HashMap<Node, Option<String>> = HashMap::new();
    for p in &placements {
        let s = &rows[p.row_idx][0];
        let plen = len_p(p);
        here.entry(node_p(p, plen)).or_default().insert(if s.on_page() { row_of(s) } else { s.key.clone() });
        for n in 1..plen {
            deeper.insert(node_p(p, n));
        }
        for n in 1..=plen {
            let idx = p.strip_k + n - 1;
            if p.is_also {
                let w = p.row_icons.get(idx).and_then(|o| o.as_deref()).map(str::trim).filter(|w| !w.is_empty()).map(str::to_string);
                words.entry(node_p(p, n)).and_modify(|e| if *e != w { *e = None }).or_insert(w);
            } else {
                for linked in &rows[p.row_idx] {
                    let w = linked.row_words(idx).map(str::to_string);
                    words.entry(node_p(p, n)).and_modify(|e| if *e != w { *e = None }).or_insert(w);
                }
            }
        }
    }
    placements.sort_by_cached_key(|p| {
        let s = &rows[p.row_idx][0];
        let mut k = p.row_at[p.strip_k..].to_vec();
        let own_here = if p.is_also {
            p.row.last().is_some_and(|l| norm(drawn(&s.name)) == norm(drawn(l)))
        } else {
            is_own(s)
        };
        if own_here {
            k.extend([-3, 0]);
        } else if let Some(opt) = &s.under_option {
            let at = owner(rows.iter().map(|r| &r[0]), s).and_then(|o| o.values.iter().position(|(_, l)| l == opt));
            k.extend([-2, at.map_or(i64::MAX, |a| a as i64)]);
        } else {
            k.extend([-1, 0]);
        }
        k.push(p.row_idx as i64);
        k
    });
    let mut open: Vec<(i64, String)> = Vec::new();          // the camera's rows open above the next line
    let mut row_here: Option<Vec<(i64, String)>> = None;          // the page's row drawn as its setting's own line
    for p in &placements {
        let i = p.row_idx;
        let s = &rows[i][0];
        let k = p.strip_k;
        let path: Vec<(i64, String)> = p.row_at[k..].iter().copied().zip(p.row[k..].iter().cloned()).collect();
        let common = open.iter().zip(&path).take_while(|(a, b)| a == b).count();
        open.truncate(common);
        if common == path.len() {
            // the other copy of a page's parameter beside the first, else a row under the one open
            let depth = if row_here.as_ref() == Some(&path) { path.len() - 1 } else { path.len() };
            lines.push(Line::Row { index: i, depth });
            continue;
        }
        row_here = None;
        for level in common..path.len() {
            let label = with_words(&path[level].1, words.get(&node_p(p, level + 1)).and_then(|w| w.as_deref()));
            let labels: Vec<String> = mode.map(str::to_string).into_iter().chain(path[..=level].iter().map(|x| x.1.clone())).collect();
            let at: Vec<i64> = path[..=level].iter().map(|x| x.0).collect();
            open.push(path[level].clone());
            let mine = node_p(p, level + 1);
            let own_here = if p.is_also {
                p.row.last().is_some_and(|l| norm(drawn(&s.name)) == norm(drawn(l)))
            } else {
                is_own(s)
            };
            if level + 1 < path.len() {
                lines.push(Line::Heading { label, depth: level, path: labels, at });
            } else if !p.is_also && screens.masters.contains(&i) {
                lines.push(Line::Screen { index: i, depth: level });
            } else if own_here || ((s.under_option.is_none() || s.on_page()) && here.get(&mine).is_some_and(|h| h.len() == 1) && !deeper.contains(&mine)) {
                // its own setting, or one alone on it with no rows under it: the row itself
                lines.push(Line::Row { index: i, depth: level });
                if s.on_page() {
                    row_here = Some(path.clone());
                }
            } else {
                lines.push(Line::Heading { label, depth: level, path: labels, at });
                lines.push(Line::Row { index: i, depth: level + 1 });
            }
        }
    }
}

/// One pane of a two-pane screen (`screen_panes`): a rail entry's label, and the indexes of the rows its pane shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pane {
    pub label: String,
    pub rows: Vec<usize>,
}

/// The panes of the screen whose master record is `master`, one per rail entry (a top-level `option_tree()` node) in
/// the rail's order, empty panes included (the rail is the tree's own): each holding the indexes of the rows whose
/// first setting's `pane` names it. Empty where `master` is no screen, or its `option_tree()` does not fit its values
/// (no rail to draw: its row lays out as any other). A pane label no rail entry bears holds no row here; `also_kept`
/// keeps the record.
pub fn screen_panes(master: &Setting, rows: &[Vec<Setting>]) -> Vec<Pane> {
    let Some(rail) = master.screen.then(|| master.option_tree()).flatten() else { return Vec::new() };
    rail.iter().map(|n| Pane {
        label: n.label.clone(),
        rows: rows.iter().enumerate().filter(|(_, r)| r[0].pane.as_deref() == Some(n.label.as_str())).map(|(i, _)| i).collect(),
    }).collect()
}

/// The rows on the screen's camera row that no pane claims (`screen_panes`): the "Also kept on this screen" section,
/// the master's own row left out (its `Line::Screen` is that row). A pane label no rail entry bears is never lost:
/// its row is here. Empty where `master` is no screen with a rail to draw.
pub fn also_kept(master: &Setting, rows: &[Vec<Setting>]) -> Vec<usize> {
    let Some(rail) = master.screen.then(|| master.option_tree()).flatten() else { return Vec::new() };
    let rail: HashSet<&str> = rail.iter().map(|n| n.label.as_str()).collect();
    rows.iter().enumerate()
        .filter(|(_, r)| r[0].key != master.key && r[0].same_row(master))
        .filter(|(_, r)| !r[0].pane.as_deref().is_some_and(|p| rail.contains(p)))
        .map(|(i, _)| i)
        .collect()
}

/// The rows of `lines` in the order they are drawn (a screen's line among them: its master record's row).
pub fn order(lines: &[Line]) -> Vec<usize> {
    lines.iter().filter_map(|l| match l { Line::Row { index, .. } | Line::Screen { index, .. } => Some(*index), _ => None }).collect()
}

/// One flush level of a group laid out as the camera lists it (`lay_out` builds the whole tree): the lines sitting at
/// the level of the path `page` (empty: the group's top rows), their depth rebased to 0. The golden Menu and the kit's
/// twin capture the group's resting level this way — every opener folded, the camera's flush rows (`golden_entries`);
/// the window draws the whole tree and folds it inline instead (`view_lines`, `hidden`). `Mode`/`More` headings and the
/// no-record rows are kept only at the group's top level (they belong to the group, not a submenu).
pub fn page_lines(lines: &[Line], rows: &[Vec<Setting>], page: &[String]) -> Vec<Line> {
    let level = page.len();
    let path_of = |l: &Line| -> Option<Vec<String>> {
        match l {
            Line::Heading { path, .. } => Some(path.clone()),
            Line::Row { index, .. } | Line::Screen { index, .. } => rows.get(*index).map(|r| r[0].row.clone()),
            _ => None,
        }
    };
    let mut out = Vec::new();
    for l in lines {
        match l {
            Line::Mode(_) | Line::More => { if level == 0 { out.push(l.clone()); } }
            Line::NoRecord { depth, .. } => { if level == 0 && *depth == 0 { out.push(l.clone()); } }
            Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } => {
                if *depth != level { continue; }
                let Some(path) = path_of(l) else { continue };
                // a setting the definition places on no row has no camera row: it is the off-menu entry's (drawn
                // flat by `view_lines`), not a line of a camera group's resting level
                if path.is_empty() { continue; }
                if path.len() != level + 1 { continue; }
                if !page.iter().zip(path.iter()).all(|(a, b)| a == b) { continue; }
                let mut l2 = l.clone();
                match &mut l2 {
                    Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } => *depth = 0,
                    _ => {}
                }
                out.push(l2);
            }
        }
    }
    out
}

/// What an own row of the camera's menu with the records it stores under it (AF Area Registration and the registered
/// areas) folds by, where line `at` is one: the row's own fold id (`fold_id` of its labels and places, a mode's name
/// first under `Line::Mode`, so it folds apart from the Stills row of the same labels). None for any other line: a
/// screen's line (its also-kept section is the view's own, folded by default), a sub-row, and an own row alone.
pub fn own_row_fold_id(lines: &[Line], rows: &[Vec<Setting>], at: usize) -> Option<Vec<String>> {
    let Line::Row { index, depth } = lines.get(at)? else { return None };
    let s = rows.get(*index)?.first()?;
    if !is_own(s) {
        return None;
    }
    // the records it stores under it: the next line is one of its own, deeper
    let deeper = match lines.get(at + 1) {
        Some(Line::Row { depth: d, .. } | Line::Heading { depth: d, .. }) => *d > *depth,
        _ => false,
    };
    if !deeper {
        return None;
    }
    let labels: Vec<String> = s.row_mode.iter().chain(s.row.iter()).cloned().collect();
    Some(fold_id(&labels, &s.row_at))
}

/// Which lines a folded heading hides: `folded(id)` says whether the heading of that fold id (`fold_id`: its labels and
/// their places) is folded. Each line's flag, true when one of the headings above it is folded. An own row of the
/// camera's menu with the records it stores under it folds as a heading does (`own_row_fold_id`).
pub fn hidden(lines: &[Line], rows: &[Vec<Setting>], folded: impl Fn(&[String]) -> bool) -> Vec<bool> {
    let mut out = Vec::with_capacity(lines.len());
    let mut under: Option<usize> = None;          // the depth of the folded heading lines are hidden below
    for (at, l) in lines.iter().enumerate() {
        let depth = match l {
            Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } | Line::NoRecord { depth, .. } => *depth,
            Line::Mode(_) | Line::More => 0,
        };
        if under.is_some_and(|d| depth <= d) || matches!(l, Line::Mode(_) | Line::More) {
            under = None;
        }
        out.push(under.is_some());
        if under.is_none() {
            let id = match l {
                Line::Heading { path, at, .. } => Some(fold_id(path, at)),
                Line::Row { .. } => own_row_fold_id(lines, rows, at),
                _ => None,
            };
            if id.is_some_and(|id| folded(&id)) {
                under = Some(depth);
            }
        }
    }
    out
}

/// The headings above line `at` (each by its fold id, `fold_id`), the nearest last: the ones to unfold to show it. An
/// own row the line sits under folds as a heading does (`own_row_fold_id`).
pub fn headings_above(lines: &[Line], rows: &[Vec<Setting>], at: usize) -> Vec<Vec<String>> {
    let mut depth = match lines.get(at) {
        Some(Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. }) => *depth,
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    for (a, l) in lines[..at].iter().enumerate().rev() {
        match l {
            Line::Mode(_) | Line::More => break,
            Line::Heading { depth: d, path, at: places, .. } if *d < depth => {
                out.push(fold_id(path, places));
                depth = *d;
            }
            Line::Row { depth: d, .. } if *d < depth => {
                if let Some(id) = own_row_fold_id(lines, rows, a) {
                    out.push(id);
                }
                depth = *d;
            }
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
    out.reverse();
    out
}

/// "Drive Mode > Bracket Settings", and the option a sub-choice belongs to: where a placed setting sits on the
/// camera, in words, its row's tab and group first when the row is in another tab (`row_tab`); None when the
/// definition does not place it.
pub fn place_words(s: &Setting) -> Option<String> {
    if !s.placed() {
        return None;
    }
    // each label as drawn, with its words (`drawn_row`)
    let labels = drawn_row(s);
    let row = match s.row_tab.as_deref().filter(|t| !t.is_empty() && *t != s.tab) {
        Some(tab) => format!("{tab} > {} > {labels}", camera_group(s)),
        None => labels,
    };
    let mode = s.row_mode.as_deref().map(|m| format!(" ({})", mode_words(m))).unwrap_or_default();
    Some(match &s.under_option {
        Some(o) if s.on_page() => format!("On the camera: {row}{mode}, on the page its option {o} opens"),
        Some(o) => format!("On the camera: {row}{mode}, the choice for its option {o}"),
        None => format!("On the camera: {row}{mode}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(key: &str, name: &str, row: &[&str], at: &[i64], under: Option<&str>, values: &[&str]) -> Setting {
        serde_json::from_value(serde_json::json!({
            "key": key, "area": "global", "id": 1, "name": name, "tab": "Shooting", "group": "Drive Mode",
            "order": 46, "row": row, "row_at": at, "under_option": under, "in_sets": false, "scalar": true,
            "values": values.iter().enumerate().map(|(i, l)| serde_json::json!([i, l])).collect::<Vec<_>>(),
        })).unwrap()
    }

    fn rows(list: Vec<Setting>) -> Vec<Vec<Setting>> {
        list.into_iter().map(|s| vec![s]).collect()
    }

    /// The lines with their headings' places left out, for the cases about the layout (`at` is `fold_id`'s).
    fn unplaced(lines: Vec<Line>) -> Vec<Line> {
        lines.into_iter().map(|l| match l { Line::Heading { label, depth, path, .. } => Line::Heading { label, depth, path, at: Vec::new() }, l => l }).collect()
    }

    /// Two rows of one label in one group, apart by their places alone (the camera tells them apart by an icon): two
    /// headings, each with its places, and two fold ids, so folding one leaves the other shown.
    #[test]
    fn two_rows_of_one_label_fold_apart() {
        let r = rows(vec![
            s("a", "Key A", &["Custom Key/Dial Set.", "Custom Key 1"], &[5, 0], None, &[]),
            s("b", "Key B", &["Custom Key/Dial Set.", "Custom Key 1"], &[6, 0], None, &[]),
        ]);
        let lines = lay_out(&r, &[], true);
        let heads: Vec<(&Vec<String>, &Vec<i64>)> = lines.iter().filter_map(|l| match l { Line::Heading { path, at, .. } => Some((path, at)), _ => None }).collect();
        assert_eq!(heads.len(), 2);
        assert_eq!((heads[0].0, heads[0].1), (&vec!["Custom Key/Dial Set.".to_string()], &vec![5]));
        assert_eq!(heads[1].1, &vec![6]);
        let first = fold_id(heads[0].0, heads[0].1);
        assert_ne!(first, fold_id(heads[1].0, heads[1].1), "two fold ids");
        assert_eq!(hidden(&lines, &r, |id| id == first.as_slice()), vec![false, true, false, false], "the first folded, the second shown");
        assert_eq!(headings_above(&lines, &r, 3), vec![fold_id(heads[1].0, heads[1].1)], "a jump to the second unfolds the second alone");
        assert_eq!(fold_id(&["Movie".into(), "SteadyShot".into()], &[7]), vec!["Movie".to_string(), "SteadyShot@7".into()], "a mode's name as it is");
    }

    /// The rows the camera tells apart by an icon alone (`row_icons`): the case of editor/tests/data/menu_row_icons.json,
    /// which the kit's copy lays out alike (kit/tests/test_menu_rows.py). A level is its label without its `#n`, then
    /// its words in brackets where every setting on or under the row agrees on them (two settings under one heading,
    /// one with words and one without: no words); the paths that name the headings keep the labels as they are. A
    /// menu's own place takes its own words, none where it gives its row and no words.
    #[test]
    fn rows_told_apart_by_an_icon_draw_its_words() {
        let case: serde_json::Value = serde_json::from_str(include_str!("../tests/data/menu_row_icons.json")).unwrap();
        let made = |v: &serde_json::Value| -> Setting {
            let mut base = serde_json::json!({ "area": "global", "id": 1, "tab": "Shooting", "group": "Drive Mode", "order": 46, "in_sets": false, "scalar": true, "values": [] });
            for (k, x) in v.as_object().unwrap() {
                base[k] = x.clone();
            }
            serde_json::from_value(base).unwrap()
        };
        let settings: Vec<Setting> = case["settings"].as_array().unwrap().iter().map(made).collect();
        let lines: Vec<serde_json::Value> = lay_out(&rows(settings.clone()), &[], true).into_iter().map(|l| match l {
            Line::Heading { label, depth, path, .. } => serde_json::json!(["heading", label, depth, path]),
            Line::Row { index, depth } => serde_json::json!(["row", index, depth]),
            Line::Mode(m) => serde_json::json!(["mode", m]),
            Line::Screen { index, depth } => serde_json::json!(["screen", index, depth]),
            Line::More => serde_json::json!(["more"]),
            Line::NoRecord { label, depth, at } => serde_json::json!(["no_record", label, depth, at]),
        }).collect();
        assert_eq!(serde_json::Value::Array(lines), case["lines"]);
        assert_eq!(place_words(&settings[0]).as_deref(), Some("On the camera: Custom Key/Dial Set. (Still) > Custom Key 1"));
        assert_eq!(drawn_row(&settings[5]), "Fn Menu Settings (Playback) > Fn Row", "an empty word is none");
        let placed = made(&case["placed"]);
        for c in case["places"].as_array().unwrap() {
            let p = placed.place_in(c["menu"].as_str().unwrap());
            let words: Vec<Option<&str>> = (0..p.row.len()).map(|i| p.row_words(i)).collect();
            assert_eq!(serde_json::json!(words), c["words"], "{}", c["menu"]);
            assert_eq!(drawn_row(&p), c["drawn"].as_str().unwrap());
        }
        // no words anywhere: the labels as before
        let plain = s("a", "Delay", &["Drive Mode#2", "Self-timer"], &[26, 0], None, &[]);
        assert_eq!(drawn_row(&plain), "Drive Mode > Self-timer");
    }

    /// Drive Mode first, the continuous speed under it as the choice for Continuous
    /// Shooting, submenus as headings with their rows under them, and unplaced settings last.
    #[test]
    fn a_group_as_on_the_camera() {
        let r = rows(vec![
            s("a", "Unplaced", &[], &[], None, &[]),
            s("b", "Hi(E-Shutter)", &["Cont. Shooting Speed", "Hi (E-Shutter)"], &[28, 1], None, &[]),
            s("c", "Speed", &["Drive Mode"], &[26], Some("Continuous Shooting"), &["Hi", "Lo"]),
            s("d", "Drive Mode", &["Drive Mode"], &[26], None, &["Single Shooting", "Continuous Shooting", "Self-timer"]),
            s("e", "Hi+(E-Shutter)", &["Cont. Shooting Speed", "Hi+ (E-Shutter)"], &[28, 0], None, &[]),
            s("f", "Delay", &["Drive Mode"], &[26], Some("Self-timer"), &[]),
            s("g", "Interval Rec Mode", &["Interval Shoot Func.", "Interval Shooting"], &[33, 0], None, &[]),
            s("h", "Limit: Lo", &["Drive Mode Limit"], &[27], None, &[]),
            s("i", "Limit: Hi", &["Drive Mode Limit"], &[27], None, &[]),
        ]);
        let lines = lay_out(&r, &[], true);
        let row = |index, depth| Line::Row { index, depth };
        let head = |label: &str, depth, path: &[&str]| Line::Heading { label: label.into(), depth, path: path.iter().map(|x| x.to_string()).collect(), at: vec![] };
        assert_eq!(unplaced(lines.clone()), vec![
            row(3, 0),          // its sub-choices (2, 5) beside its options in the detail panel, no rows
            head("Drive Mode Limit", 0, &["Drive Mode Limit"]), row(7, 1), row(8, 1),
            head("Cont. Shooting Speed", 0, &["Cont. Shooting Speed"]), row(4, 1), row(1, 1),
            head("Interval Shoot Func.", 0, &["Interval Shoot Func."]), row(6, 1),          // alone on Interval Shooting: that row
            Line::More, row(0, 0),
        ]);
        assert_eq!(order(&lines), vec![3, 7, 8, 4, 1, 6, 0]);
        // the sub-choices of Drive Mode, in the order it lists its options
        let subs: Vec<(&str, String)> = sub_choices(&r[3][0], r.iter().map(|x| &x[0])).into_iter().map(|(s, o)| (s.key.as_str(), o)).collect();
        assert_eq!(subs, vec![("c", "Continuous Shooting".to_string()), ("f", "Self-timer".to_string())]);
        assert_eq!(owner(r.iter().map(|x| &x[0]), &r[2][0]).map(|o| o.key.as_str()), Some("d"));
        assert!(sub_choices(&r[2][0], r.iter().map(|x| &x[0])).is_empty(), "a sub-choice has none of its own");
        assert_eq!(place_words(&r[2][0]).as_deref(), Some("On the camera: Drive Mode, the choice for its option Continuous Shooting"));
        assert_eq!(place_words(&r[0][0]), None);
    }

    /// The rows only the Movie menu has come after the group's Stills rows, under the mode's name and in its order;
    /// their headings fold apart from the Stills rows of the same labels, and unfolding stops at the mode's heading.
    #[test]
    fn a_modes_rows_after_the_stills_rows() {
        let movie = |mut x: Setting| { x.row_mode = Some("Movie".into()); x };
        let r = rows(vec![
            movie(s("a", "Rec Frame Rate", &["S&Q Settings", "Frame Rate Settings", "Rec Frame Rate"], &[5, 0, 1], None, &[])),
            s("b", "Aspect Ratio", &["Aspect Ratio"], &[2], None, &[]),
            movie(s("c", "Log Shooting", &["Log Shooting Setting", "Log Shooting"], &[7, 0], None, &[])),
            s("d", "Unplaced", &[], &[], None, &[]),
            movie(s("e", "Frame Rate", &["S&Q Settings", "Frame Rate Settings", "Frame Rate"], &[5, 0, 0], None, &[])),
            s("f", "Shading Comp.", &["Lens Compensation", "Shading Comp."], &[14, 0], None, &[]),
        ]);
        let lines = lay_out(&r, &[], true);
        let row = |index, depth| Line::Row { index, depth };
        let head = |label: &str, depth, path: &[&str]| Line::Heading { label: label.into(), depth, path: path.iter().map(|x| x.to_string()).collect(), at: vec![] };
        assert_eq!(unplaced(lines.clone()), vec![
            row(1, 0), head("Lens Compensation", 0, &["Lens Compensation"]), row(5, 1),
            Line::Mode("Movie".into()),
            head("S&Q Settings", 0, &["Movie", "S&Q Settings"]), head("Frame Rate Settings", 1, &["Movie", "S&Q Settings", "Frame Rate Settings"]),
            row(4, 2), row(0, 2),
            head("Log Shooting Setting", 0, &["Movie", "Log Shooting Setting"]), row(2, 1),
            Line::More, row(3, 0),
        ]);
        assert_eq!(mode_words("Movie"), "In Movie mode");
        assert_eq!(place_words(&r[0][0]).as_deref(), Some("On the camera: S&Q Settings > Frame Rate Settings > Rec Frame Rate (In Movie mode)"));
        // a folded Stills heading hides nothing past the mode's heading; the headings above a mode's row are its own
        let lens = lines.iter().find_map(|l| match l { Line::Heading { label, path, at, .. } if label == "Lens Compensation" => Some(fold_id(path, at)), _ => None }).unwrap();
        let fold = |p: &[String]| p == lens.as_slice();
        assert_eq!(hidden(&lines, &r, fold), vec![false, false, true, false, false, false, false, false, false, false, false, false]);
        assert_eq!(headings_above(&lines, &r, 6).len(), 2);
        assert!(headings_above(&lines, &r, 4).is_empty());
    }

    /// As on the camera a setting is in the camera group whose page holds its row, and a tab's groups follow the
    /// camera's order: the ones with placed rows by their first row, the others after, by the definition's order.
    #[test]
    fn the_camera_group_and_its_place() {
        let mut held = s("a", "Shoot Mode", &["Reg. Custom Shoot Set", "Recall Custom hold 1", "Shoot Mode"], &[33, 0, 0], None, &[]);
        held.group = "Recall Custom hold 1".into();
        held.row_group = Some("Shooting Mode".into());
        assert_eq!(camera_group(&held), "Shooting Mode");
        let mut unplaced = held.clone();
        unplaced.row.clear();
        unplaced.row_at.clear();
        assert_eq!(camera_group(&unplaced), "Recall Custom hold 1", "no row: its own group");
        let other = s("b", "Drive Mode", &["Drive Mode"], &[34], None, &[]);
        assert_eq!(camera_group(&other), "Drive Mode");
        assert_eq!(group_at([&held, &other]), Some(33));
        assert_eq!(group_at([&unplaced]), None);
        let mut keys = [group_key(1500, "My Menu", [&unplaced]), group_key(46, "Drive Mode", [&other]), group_key(9000, "Shooting Mode", [&held])];
        keys.sort();
        assert_eq!(keys.iter().map(|k| k.3.as_str()).collect::<Vec<_>>(), ["Shooting Mode", "Drive Mode", "My Menu"]);
    }

    /// A row in another tab (`row_tab`) shows the setting in that tab, and its words name the tab and group; without
    /// a row the setting stays in its own tab whatever it says.
    #[test]
    fn a_row_in_another_tab() {
        let mut cell = s("a", "Custom Key (Movie): AEL Button", &["Custom Key/Dial Set."], &[5], None, &[]);
        cell.row_tab = Some("Setup".into());
        cell.row_group = Some("Operation Customize".into());
        assert_eq!((camera_tab(&cell), camera_group(&cell)), ("Setup", "Operation Customize"));
        assert_eq!(place_words(&cell).as_deref(), Some("On the camera: Setup > Operation Customize > Custom Key/Dial Set."));
        let mut unplaced = cell.clone();
        unplaced.row.clear();
        unplaced.row_at.clear();
        assert_eq!(camera_tab(&unplaced), "Shooting", "no row: its own tab");
        let own = s("b", "Drive Mode", &["Drive Mode"], &[26], None, &[]);
        assert_eq!(camera_tab(&own), "Shooting");
    }

    /// Sub-choices under an option (two under B, one under A) are not shown as standalone rows;
    /// the detail panel lists them beside their option, ordered by definition order then name.
    /// Flat list keeps every row; nested option trees or stray unlisted options also remain rows.
    #[test]
    fn sub_choices_beside_their_option_not_rows() {
        let mut b2 = s("b2", "B second", &["Look"], &[5], Some("B"), &[]);
        b2.order = 50;
        let mut b1 = s("b1", "B first", &["Look"], &[5], Some("B"), &[]);
        b1.order = 49;
        let mut b3 = s("b3", "Another B first", &["Look"], &[5], Some("B"), &[]);
        b3.order = 50;
        let r = rows(vec![
            b2, s("a1", "A only", &["Look"], &[5], Some("A"), &[]),
            s("own", "Look", &["Look"], &[5], None, &["A", "B"]), b1, b3,
            s("x", "Stray", &["Look"], &[5], Some("C"), &[]),
        ]);
        let lines = lay_out(&r, &[], true);
        assert_eq!(lines, vec![Line::Row { index: 2, depth: 0 }, Line::Row { index: 5, depth: 1 }], "the owner, and the stray choice of an option it does not list");
        let firsts = || r.iter().map(|x| &x[0]);
        let subs: Vec<(&str, String)> = sub_choices(&r[2][0], firsts()).into_iter().map(|(s, o)| (s.key.as_str(), o)).collect();
        assert_eq!(subs, vec![("a1", "A".into()), ("b1", "B".into()), ("b2", "B".into()), ("b3", "B".into())]);
        let under_b: Vec<&str> = subs.iter().filter(|(_, o)| o == "B").map(|(k, _)| *k).collect();
        assert_eq!(under_b, ["b1", "b2", "b3"], "B's in their order, preserving definition order on ties");
        assert_eq!(beside_owner(firsts(), &r[0][0]).map(|o| o.key.as_str()), Some("own"));
        assert!(beside_owner(firsts(), &r[5][0]).is_none() && beside_owner(firsts(), &r[2][0]).is_none());
        // without its owner (a search left it out, or another group holds it) a sub-choice is a row again
        let alone = rows(vec![s("a1", "A only", &["Look"], &[5], Some("A"), &[])]);
        assert!(order(&lay_out(&alone, &[], true)) == [0]);
        // an option tree that nests the option shows its choices itself: the setting under it stays a row
        let mut nested = r.clone();
        nested[2][0].values = vec![(0, "A".into()), (1, "B: 1".into()), (2, "B: 2".into())].into();
        nested[2][0].option_tree = serde_json::from_value(serde_json::json!([{ "label": "A", "value": 0 }, { "label": "B", "options": [[1, "1"], [2, "2"]] }])).unwrap();
        assert!(nested[2][0].nests_option("B"));
        assert_eq!(order(&lay_out(&nested, &[], true)), vec![2, 0, 3, 4, 5], "B's settings stay rows; A's is beside its option");
    }

    /// Nested page under an option (such as Picture Profile > PP1): settings past the option are laid out as
    /// a sub-page with headings and Still/Movie copies side by side (`pages`). A standalone sub-page group omits
    /// the parent row and option; when grouped with the parent row, the sub-page nests directly underneath it.
    #[test]
    fn a_page_under_an_option() {
        let on = |key: &str, name: &str, row: &[&str], at: &[i64]| {
            let mut x = s(key, name, &[&["Profile", "P1"][..], row].concat(), &[&[29, 1][..], at].concat(), Some("P1"), &[]);
            x.group = "Profile P1".into();
            x.row_group = Some("Profile P1".into());
            x
        };
        // a copy the camera keeps of a parameter (`copy_of`) is one row with it, whatever its name
        let copy = |mut x: Setting, of: &str| { x.copy_of = Some(of.into()); x };
        let page = rows(vec![
            on("bl", "Black Level", &["Black Level"], &[0]),
            copy(on("bls", "Black Level (stills)", &["Black Level"], &[0]), "bl"),
            on("bgl", "Black Gamma Level", &["Black Gamma", "Level"], &[2, 1]),
            on("bgr", "Black Gamma Range", &["Black Gamma", "Range"], &[2, 0]),
            on("km", "Knee Mode", &["Knee", "Mode"], &[3, 0]),
            on("kmp", "Knee Auto Set Max Point", &["Knee", "Auto Set", "Max Point"], &[3, 1, 0]),
            copy(on("kmps", "Copy of the max point", &["Knee", "Auto Set", "Max Point"], &[3, 1, 0]), "kmp"),
        ]);
        assert!(page.iter().all(|r| r[0].on_page()) && page[0][0].page_prefix() == Some(2));
        let row = |index, depth| Line::Row { index, depth };
        let head = |label: &str, depth, path: &[&str]| Line::Heading { label: label.into(), depth, path: path.iter().map(|x| x.to_string()).collect(), at: vec![] };
        assert_eq!(unplaced(lay_out(&page, &[], true)), vec![
            row(0, 0), row(1, 0),          // the stills copy beside it, not under it
            head("Black Gamma", 0, &["Black Gamma"]), row(3, 1), row(2, 1),
            head("Knee", 0, &["Knee"]), row(4, 1), head("Auto Set", 1, &["Knee", "Auto Set"]), row(5, 2), row(6, 2),
        ]);
        assert_eq!(place_words(&page[2][0]).as_deref(), Some("On the camera: Profile > P1 > Black Gamma > Level, on the page its option P1 opens"));
        // the owner's row: P2's sub-choice beside its option, P1's page no choice of it, and P1 opens the page
        let mut own = s("own", "Profile", &["Profile"], &[29], None, &["Off", "P1", "P2"]);
        own.group = "Color/Tone".into();          // the group the page's rows are shown in is its owner's row's
        let fine = s("fine", "Fine", &["Profile"], &[29], Some("P2"), &[]);
        let all: Vec<Setting> = std::iter::once(own.clone()).chain([fine.clone()]).chain(page.iter().map(|r| r[0].clone())).collect();
        let subs: Vec<&str> = sub_choices(&own, &all).into_iter().map(|(x, _)| x.key.as_str()).collect();
        assert_eq!(subs, ["fine"]);
        assert!(all[2..].iter().all(|x| owner(&all, x).is_none() && beside_owner(&all, x).is_none() && x.page_of(&own)));
        let pages = pages(&own, &all);
        assert_eq!(pages, vec![Page { option: "P1".into(), group: "Color/Tone".into(), key: "bl".into(), count: 7 }]);
        assert!(page_for(&pages, "P1").is_some() && page_for(&pages, "P2").is_none());
        assert!(super::pages(&fine, &all).is_empty() && !fine.on_page(), "a sub-choice opens no page, nor is on one");
        assert_eq!(opener_group(&all[2], &all), Some("Color/Tone"), "the group of the row whose option opens the page");
        assert_eq!(opener_group(&own, &all), None, "a row of the camera's own is on no page");
        // the pages of two options in one group keep the option as their top heading
        let mut two = page.clone();
        let mut p2 = two[0][0].clone();
        (p2.key, p2.under_option, p2.row[1], p2.row_at[1]) = ("p2".into(), Some("P2".into()), "P2".into(), 2);
        two.push(vec![p2]);
        let lines = unplaced(lay_out(&two, &[], true));
        assert_eq!((&lines[0], lines.last()), (&head("P1", 0, &["P1"]), Some(&row(7, 1))), "{lines:?}");
        // a group that holds the owner's row too: the page nests under it, as the camera reaches it from that row,
        // the page's own headings under its option's, and a parameter's copy beside it as before
        let mut with_own = page.clone();
        with_own.insert(0, vec![own.clone()]);
        let lines = unplaced(lay_out(&with_own, &[], true));
        assert_eq!((&lines[0], &lines[1], &lines[2], &lines[3]),
            (&row(0, 0), &head("P1", 1, &["Profile", "P1"]), &row(1, 2), &row(2, 2)), "{lines:?}");
        assert_eq!(lines[4], head("Black Gamma", 2, &["Profile", "P1", "Black Gamma"]), "{lines:?}");
        assert!(lines.iter().all(|l| !matches!(l, Line::Row { depth, .. } if *depth > 4)), "the page's depths: {lines:?}");
        // its own row folds as a heading does, with the page's rows under it
        let folded = fold_id(&["Profile".to_string()], &[29]);
        let hidden = hidden(&lay_out(&with_own, &[], true), &with_own, |p| p == folded.as_slice());
        assert_eq!(&hidden[..4], &[false, true, true, true], "the row's page is under it");
    }

    /// Without its own setting (a search left it out) a row is a heading over the settings on it.
    #[test]
    fn a_row_without_its_own_setting_is_a_heading() {
        let r = rows(vec![s("c", "Speed", &["Drive Mode"], &[26], Some("Continuous Shooting"), &[])]);
        assert_eq!(unplaced(lay_out(&r, &[], true)), vec![
            Line::Heading { label: "Drive Mode".into(), depth: 0, path: vec!["Drive Mode".into()], at: vec![] },
            Line::Row { index: 0, depth: 1 },
        ]);
    }

    /// A definition that places nothing: the rows as they came, no heading.
    #[test]
    fn nothing_placed_is_the_flat_list() {
        let r = rows(vec![s("a", "A", &[], &[], None, &[]), s("b", "B", &[], &[], None, &[])]);
        assert_eq!(lay_out(&r, &[], true), vec![Line::Row { index: 0, depth: 0 }, Line::Row { index: 1, depth: 0 }]);
    }

    /// A folded heading hides what is under it, down to the next line as shallow; the headings above a line are the
    /// ones to unfold to show it.
    #[test]
    fn folding_hides_a_headings_rows() {
        let r = rows(vec![
            s("a", "Exposure Smoothing", &["Bracket Settings", "Focus Bracket Settings", "Exposure Smoothing"], &[32, 3, 1], None, &[]),
            s("b", "Selftimer during Bracket", &["Bracket Settings", "Selftimer during Bracket"], &[32, 1], None, &[]),
            s("c", "Interval Rec Mode", &["Interval Shoot Func.", "Interval Shooting"], &[33, 0], None, &[]),
        ]);
        let lines = lay_out(&r, &[], true);
        assert_eq!(lines.len(), 6, "{lines:?}");          // Bracket Settings, b, Focus Bracket Settings, a, Interval Shoot Func., c
        // each heading by its fold id (`fold_id`: its labels with their places)
        let fold = |p: &[String]| p == ["Bracket Settings@32".to_string(), "Focus Bracket Settings@3".to_string()];
        assert_eq!(hidden(&lines, &r, fold), vec![false, false, false, true, false, false]);
        let all = |p: &[String]| p.len() == 1 && p[0] == "Bracket Settings@32";
        assert_eq!(hidden(&lines, &r, all), vec![false, true, true, true, false, false]);
        assert_eq!(headings_above(&lines, &r, 3), vec![vec!["Bracket Settings@32".to_string()], vec!["Bracket Settings@32".to_string(), "Focus Bracket Settings@3".to_string()]]);
        assert!(headings_above(&lines, &r, 0).is_empty());
    }

    #[test]
    fn with_no_record_preserves_menu_order_for_out_of_order_blocks() {
        let r = rows(vec![
            s("a", "Alpha", &["Alpha"], &[0], None, &[]),
            s("c", "Gamma", &["Gamma"], &[1], None, &[]),
            s("b", "Beta", &["Beta"], &[9], None, &[]),
        ]);
        let menu = vec![
            MenuRow { tab: "Shooting".into(), group: "Drive Mode".into(), label: "Alpha".into(), order: 1, path: vec![], menus: vec![] },
            MenuRow { tab: "Shooting".into(), group: "Drive Mode".into(), label: "Beta".into(), order: 2, path: vec![], menus: vec![] },
            MenuRow { tab: "Shooting".into(), group: "Drive Mode".into(), label: "Gamma".into(), order: 3, path: vec![], menus: vec![] },
        ];
        assert_eq!(order(&lay_out(&r, &menu, true)), vec![0, 2, 1]);
    }
}

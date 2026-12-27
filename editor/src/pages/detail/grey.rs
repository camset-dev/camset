use super::*;

type ClauseHit<'a> = (&'a camset_editor::schema::InactiveRule, usize, Slot, Option<i64>);

impl App {
    /// The shooting modes the definition names (`camera.live_mode`, `memory_sets.modes`).
    pub(super) fn known_modes(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let names = self.schema.camera.live_mode.iter().flat_map(|l| l.modes.values().cloned())
            .chain(self.schema.camera.memory_sets.iter().flat_map(|m| m.modes.keys().cloned()));
        for n in names {
            if !out.contains(&n) {
                out.push(n);
            }
        }
        out
    }

    /// The shooting modes a view of menu `menu` for set `target` stands for: the set's own mode (`set_mode`: the live
    /// settings' by `camera.live_mode`, a memory's by `memory_sets.modes`) where it is one of the menu's, else every mode
    /// of the menu; with no menu, the set's mode where known, else every mode the definition names.
    pub(crate) fn view_modes(&self, target: usize, menu: Option<&str>) -> Vec<String> {
        let mode = self.set_mode(target);
        match menu.and_then(|m| self.menu_named(m)) {
            Some(m) => match mode.filter(|f| m.modes.contains(f)) {
                Some(f) => vec![f],
                None => m.modes.clone(),
            },
            None => mode.map_or_else(|| self.known_modes(), |f| vec![f]),
        }
    }

    /// `list` where the definition names every mode in it; None for a mode it does not name, so that grey is drawn
    /// as usual and said nowhere.
    pub(super) fn named_modes(&self, list: &[String]) -> Option<Vec<String>> {
        let known = self.known_modes();
        list.iter().all(|m| known.contains(m)).then(|| list.to_vec())
    }

    /// When a copy carries no grey rules of its own, fall back to its `copy_of` main setting.
    pub(super) fn grey_owner<'a>(&'a self, s: &'a Setting) -> &'a Setting {
        if s.grey_in.is_empty()
            && s.inactive_when.is_none()
            && s.inactive_if.is_none()
            && s.inactive_rules.is_empty()
            && s.option_inactive.is_empty()
        {
            self.main_of(s).unwrap_or(s)
        } else {
            s
        }
    }

    /// The modes `s` is grey in whatever the file holds (`grey_in`), where it names any and the definition names them all.
    pub(super) fn grey_in_modes(&self, s: &Setting) -> Option<Vec<String>> {
        self.named_modes(&self.grey_owner(s).grey_in).filter(|l| !l.is_empty())
    }

    /// The detail's words for `grey_in` ("The camera greys this out in S&Q and Time-lapse."), for every user.
    pub(crate) fn grey_in_words(&self, s: &Setting) -> Option<String> {
        self.grey_in_modes(s).map(|l| format!("The camera greys this out in {}.", modes_words(&l)))
    }

    /// Format a blocker slot's held value using its array index when present.
    pub(crate) fn describe_slot(schema: &Schema, slot: Slot, value: Option<i64>) -> String {
        if let Some(s) = schema.settings.iter().find(|s| s.id == slot.0 && s.index == slot.1) {
            return Self::describe(s, value);
        }
        Self::describe_record(schema, slot.0, value)
    }

    /// Which section and slot hold a grey blocker (`record`, optional `index`) when editing set `target` in `src`:
    /// `target` itself when present there (`in_sets` blockers); otherwise the camera's memory exposure mode
    /// (`exposure.memory_mode_key`) when `index` is None and `record` is the live exposure mode (`exposure.mode_key`)
    /// with matching labels on `codes` (or all values when empty); otherwise section `0` when live-only.
    pub(crate) fn blocker_target_for_codes(&self, src: Src, target: usize, record: u16, index: Option<u16>, codes: &[i64]) -> (usize, Slot) {
        let Some(doc) = self.doc_for(src) else { return (target, (record, index)) };
        let slot = (record, index);
        if target == 0 || doc.value(target, slot).is_some() {
            return (target, slot);
        }
        if index.is_none() {
            if let Some(ex) = &self.schema.camera.exposure {
                let find = |k: &str| (!k.is_empty()).then(|| self.index_of_key(k).map(|i| &self.schema.settings[i])).flatten();
                if let (Some(live), Some(mem)) = (find(&ex.mode_key), find(&ex.memory_mode_key)) {
                    let codes_match = if codes.is_empty() {
                        mem.values.iter().all(|(v, l)| live.label_for(*v) == Some(l.as_str()))
                    } else {
                        codes.iter().any(|c| mem.label_for(*c).is_some())
                            && mem.values.iter().filter(|(v, _)| codes.contains(v)).all(|(v, l)| live.label_for(*v) == Some(l.as_str()))
                    };
                    if live.id == record && live.index.is_none() && mem.index.is_none() && mem.in_sets
                        && doc.value(target, (mem.id, None)).is_some()
                        && codes_match
                    {
                        return (target, (mem.id, None));
                    }
                }
            }
        }
        if doc.value(0, slot).is_some() {
            return (0, slot);
        }
        (target, slot)
    }

    /// Resolve a grey-rule blocker to `(section, slot)`, following `row_record` in `menu` outside Expert mode's
    /// "Copies separately".
    pub(crate) fn blocker_target_in_for_codes(&self, src: Src, target: usize, record: u16, index: Option<u16>, menu: Option<&str>, codes: &[i64]) -> (usize, Slot) {
        let (sec, slot) = self.blocker_target_for_codes(src, target, record, index, codes);
        let (Some(m), Some(doc)) = (menu, self.doc_for(src)) else { return (sec, slot) };
        if self.expert_mode_copies() {
            return (sec, slot);
        }
        let base_idx = self.setting_indices_at_slot(slot)
            .into_iter()
            .find(|&i| {
                let s = &self.schema.settings[i];
                kept_in(s, sec) && !s.copies.is_empty()
            });
        let Some(base) = base_idx.map(|i| &self.schema.settings[i]) else {
            return (sec, slot);
        };
        let shown = self.row_record(base, m, &self.bind_for(sec));
        if shown.key != base.key && kept_in(shown, sec) && doc.value(sec, shown.slot()).is_some() {
            (sec, shown.slot())
        } else {
            (sec, slot)
        }
    }

    /// `s`'s `inactive_when` where its rule holds in set `target` and menu `menu` by the file, with the blocker's
    /// section, slot, and value there.
    pub(crate) fn inactive_when_holds<'a>(&'a self, s: &'a Setting, target: usize, menu: Option<&str>) -> Option<(&'a camset_editor::schema::InactiveRule, usize, Slot, Option<i64>)> {
        let r = self.grey_owner(s).inactive_when.as_ref()?;
        let (sec, slot) = self.blocker_target_in_for_codes(Src::A, target, r.record, r.index, menu, &r.values);
        let v = self.doc.as_ref()?.value(sec, slot);
        r.inactive(v).then_some((r, sec, slot, v))
    }

    /// Evaluate a conjunction of `InactiveRule`s scoped optionally by `family`.
    pub(super) fn inactive_clause_holds<'a>(
        &self,
        all: &'a [camset_editor::schema::InactiveRule],
        family: &[String],
        target: usize,
        menu: Option<&str>,
    ) -> Option<Vec<ClauseHit<'a>>> {
        self.inactive_clause_holds_for(Src::A, all, family, target, menu)
    }

    pub(super) fn inactive_clause_holds_for<'a>(
        &self,
        src: Src,
        all: &'a [camset_editor::schema::InactiveRule],
        family: &[String],
        target: usize,
        menu: Option<&str>,
    ) -> Option<Vec<ClauseHit<'a>>> {
        if all.is_empty() {
            return None;
        }
        self.named_modes(family)?;
        let doc = self.doc_for(src)?;
        let mut out = Vec::with_capacity(all.len());
        for r in all {
            let (sec, slot) = self.blocker_target_in_for_codes(src, target, r.record, r.index, menu, &r.values);
            let v = doc.value(sec, slot);
            if !r.inactive(v) {
                return None;
            }
            out.push((r, sec, slot, v));
        }
        Some(out)
    }

    /// `s`'s `inactive_if` where its rule holds in set `target` and menu `menu` by the file (and the definition names
    /// its modes), with the blocker's section, slot, and value there.
    pub(super) fn inactive_if_holds<'a>(&'a self, s: &'a Setting, target: usize, menu: Option<&str>) -> Option<(&'a camset_editor::schema::InactiveIf, usize, Slot, Option<i64>)> {
        let r = self.grey_owner(s).inactive_if.as_ref()?;
        self.named_modes(&r.family)?;
        let (sec, slot) = self.blocker_target_in_for_codes(Src::A, target, r.rule.record, r.rule.index, menu, &r.rule.values);
        let v = self.doc.as_ref()?.value(sec, slot);
        r.rule.inactive(v).then_some((r, sec, slot, v))
    }

    pub(super) fn format_clause_hits(&self, hits: &[ClauseHit<'_>]) -> String {
        hits.iter()
            .map(|(r, _sec, slot, v)| format!("{} = {}", r.name, Self::describe_slot(&self.schema, *slot, *v)))
            .collect::<Vec<_>>()
            .join(" and ")
    }

    /// Whether a specific option value `v` of `s` is conditionally greyed in `menu` / `target` (`option_inactive`),
    /// returning `(reason_text, dim)`.
    pub(crate) fn option_grey(&self, s: &Setting, v: i64, target: usize, menu: Option<&str>) -> Option<(String, bool)> {
        self.option_grey_for(Src::A, s, v, target, menu)
    }

    pub(crate) fn option_grey_for(&self, src: Src, s: &Setting, v: i64, target: usize, menu: Option<&str>) -> Option<(String, bool)> {
        let g = self.grey_owner(s);
        if g.option_inactive.is_empty() {
            return None;
        }
        let view = self.view_modes(target, menu);
        let mut texts = Vec::new();
        let mut dim = false;
        for entry in &g.option_inactive {
            if !entry.option_values.contains(&v) {
                continue;
            }
            let Some(hits) = self.inactive_clause_holds_for(src, &entry.all, &entry.family, target, menu) else {
                continue;
            };
            let covered: Vec<String> = view.iter().filter(|m| entry.family.contains(m)).cloned().collect();
            let all_modes = entry.family.is_empty() || (!covered.is_empty() && covered.len() == view.len());
            let some_modes = !all_modes && !covered.is_empty();
            if !all_modes && !some_modes {
                continue;
            }
            let what = self.format_clause_hits(&hits);
            let device = if entry.hdmi_device { " and a device is connected to the HDMI socket" } else { "" };
            let only = if entry.family.is_empty() { String::new() } else { format!(", in {} only", modes_words(&entry.family)) };
            texts.push(format!("Greyed out on the camera while {what}{device}{only}."));
            if !entry.hdmi_device && all_modes {
                dim = true;
            }
        }
        (!texts.is_empty()).then(|| (texts.join("\n"), dim))
    }

    /// What a row of `s` shows in a view of menu `menu` for set `target` (`view_modes`) of the greys the camera keeps.
    pub(crate) fn grey(&self, s: &Setting, target: usize, menu: Option<&str>) -> Grey {
        let g = self.grey_owner(s);
        if g.grey_in.is_empty() && g.inactive_when.is_none() && g.inactive_if.is_none() && g.inactive_rules.is_empty() {
            return Grey { dim: false, note: None };
        }
        let view = self.view_modes(target, menu);
        let covered = |list: &[String]| -> Vec<String> { view.iter().filter(|m| list.contains(m)).cloned().collect() };
        let mut dim = self.inactive_when_holds(s, target, menu).is_some();
        let mut notes: Vec<String> = Vec::new();
        let mut push_note = |n: String| {
            if !notes.contains(&n) {
                notes.push(n);
            }
        };
        if let Some(list) = self.grey_in_modes(s) {
            let c = covered(&list);
            if !c.is_empty() && c.len() == view.len() {
                dim = true;
            } else if !c.is_empty() {
                push_note(format!("grey in {}", modes_words(&c)));
            }
        }
        if let Some((r, _sec, slot, v)) = self.inactive_if_holds(s, target, menu) {
            let c = covered(&r.family);
            let all = r.family.is_empty() || (!c.is_empty() && c.len() == view.len());
            let some = !all && !c.is_empty();
            if r.hdmi_device {
                if all || some {
                    let modes = if some { format!(", in {}", modes_words(&c)) } else { String::new() };
                    push_note(format!("greyed with an HDMI device connected{modes}"));
                }
            } else if all {
                dim = true;
            } else if some {
                push_note(format!("greyed while {} = {}, in {}", r.rule.name, Self::describe_slot(&self.schema, slot, v), modes_words(&c)));
            }
        }
        for clause in &g.inactive_rules {
            if let Some(hits) = self.inactive_clause_holds(&clause.all, &clause.family, target, menu) {
                let c = covered(&clause.family);
                let all = clause.family.is_empty() || (!c.is_empty() && c.len() == view.len());
                let some = !all && !c.is_empty();
                if clause.hdmi_device {
                    if all || some {
                        let modes = if some { format!(", in {}", modes_words(&c)) } else { String::new() };
                        push_note(format!("greyed with an HDMI device connected{modes}"));
                    }
                } else if all {
                    dim = true;
                } else if some {
                    push_note(format!("greyed while {}, in {}", self.format_clause_hits(&hits), modes_words(&c)));
                }
            }
        }
        Grey { dim, note: (!notes.is_empty()).then(|| notes.join("; ")) }
    }

    pub(super) fn build_rule_line(
        &self,
        prefix: &str,
        family: &[String],
        hdmi_device: bool,
        hits: &[ClauseHit<'_>],
        target: usize,
        menu: Option<&str>,
    ) -> GreyLine {
        let what = self.format_clause_hits(hits);
        let device = if hdmi_device { " and a device is connected to the HDMI socket" } else { "" };
        let only = if family.is_empty() { String::new() } else { format!(", in {} only", modes_words(family)) };
        let view = self.view_modes(target, menu);
        let here = family.is_empty() || family.iter().any(|m| view.contains(m));
        let activate = if here {
            let candidates: Vec<_> = hits.iter().filter_map(|(r, sec, slot, _)| {
                let unlock = r.unlock.filter(|_| !r.unlock_label.is_empty())?;
                Some((r, *sec, *slot, unlock))
            }).collect();
            candidates.iter().find(|(_, sec, slot, unlock)| self.activate_blocked_why(*sec, *slot, *unlock).is_none())
                .or_else(|| candidates.first())
                .map(|(r, sec, slot, unlock)| (*sec, *slot, *unlock, r.name.clone(), r.unlock_label.clone()))
        } else {
            None
        };
        GreyLine {
            text: format!("{prefix}{what}{device}{only}."),
            is_rule: true,
            activate,
            muted: (!here).then(|| format!("Nothing to activate in this menu: the camera greys it in {} only.", modes_words(family))),
            cable: hdmi_device.then(|| "Unplugging the HDMI device is yours to do: Activate changes the setting only.".to_string()),
        }
    }

    /// The detail panel's lines about `s`'s greys in set `target` as menu `menu` shows it.
    pub(crate) fn grey_lines(&self, s: &Setting, target: usize, menu: Option<&str>) -> Vec<GreyLine> {
        let g = self.grey_owner(s);
        let mut out: Vec<GreyLine> = self.grey_in_words(s).into_iter().map(|text| GreyLine {
            text, is_rule: false, activate: None, muted: None, cable: None,
        }).collect();
        if let Some((r, sec, slot, v)) = self.inactive_if_holds(s, target, menu) {
            out.push(self.build_rule_line("Greyed out on the camera while ", &r.family, r.hdmi_device, &[(&r.rule, sec, slot, v)], target, menu));
        }
        for clause in &g.inactive_rules {
            if let Some(hits) = self.inactive_clause_holds(&clause.all, &clause.family, target, menu) {
                out.push(self.build_rule_line("Greyed out on the camera while ", &clause.family, clause.hdmi_device, &hits, target, menu));
            }
        }
        if let Some(cur) = self.doc.as_ref().and_then(|d| d.value(target, s.slot())) {
            for entry in &g.option_inactive {
                if entry.option_values.contains(&cur) {
                    if let Some(hits) = self.inactive_clause_holds(&entry.all, &entry.family, target, menu) {
                        let prefix = format!("Option \"{}\" is greyed out on the camera while ", Self::describe(s, Some(cur)));
                        out.push(self.build_rule_line(&prefix, &entry.family, entry.hdmi_device, &hits, target, menu));
                    }
                }
            }
        }
        if let Some(iq_line) = self.image_quality_inactive_line(s, target) {
            out.push(iq_line);
        }
        out
    }

    /// Active grey-rule lines (`inactive_when` first when it holds, then conditional rule lines from `grey_lines`)
    /// in clause order, so web rows and `"activate"` share one index mapping.
    pub(crate) fn active_grey_rules(&self, s: &Setting, target: usize, menu: Option<&str>) -> Vec<GreyLine> {
        let mut out = Vec::new();
        if let Some((r, sec, slot, bv)) = self.inactive_when_holds(s, target, menu) {
            out.push(GreyLine {
                text: format!(
                    "Greyed out on the camera while {} = {}. The value is kept and takes effect when {} changes.",
                    r.name, Self::describe_slot(&self.schema, slot, bv), r.name
                ),
                is_rule: true,
                activate: r.unlock.filter(|_| !r.unlock_label.is_empty()).map(|u| (sec, slot, u, r.name.clone(), r.unlock_label.clone())),
                muted: None,
                cable: None,
            });
        }
        out.extend(self.grey_lines(s, target, menu).into_iter().filter(|l| l.is_rule));
        out
    }

    /// The switch Activate sets for `s` in set `target` as menu `menu` shows it.
    pub(crate) fn activate_rule(&self, s: &Setting, target: usize, menu: Option<&str>) -> Option<(usize, Slot, i64, String, String)> {
        self.active_grey_rules(s, target, menu).into_iter().find_map(|l| l.activate)
    }
}

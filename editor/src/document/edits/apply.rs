use super::*;

impl App {
    /// Expand in-step `CopyRule` copies for `batch`, skipping any place already present in `direct`.
    pub(super) fn expand_copy_actions(
        &self,
        batch: Vec<Action>,
        d: &Doc,
        ctx: CopyExpandCtx<'_>,
        odd_copies: &mut std::collections::HashSet<(usize, Slot)>,
        why: &mut Option<String>,
    ) -> Vec<Action> {
        let CopyExpandCtx { rules, at, direct, check_puts_back } = ctx;
        let rec_slots: std::collections::HashSet<(usize, u16)> = batch.iter().filter_map(|a| match a {
            Action::SetRecord(si, rec) => Some((*si, rec.id)),
            _ => None,
        }).collect();
        let mut grown = Vec::with_capacity(batch.len());
        for a in batch {
            let (si, slot) = match &a {
                Action::Set(si, slot, _) | Action::Revert(si, slot) => (*si, *slot),
                Action::SetRecord(_, _) => {
                    grown.push(a.clone());
                    let Action::SetRecord(si, rec) = a else { unreachable!() };
                    for r in rules.iter().filter(|r| r.main.kept_in(si) && !direct.contains(&(si, r.main.slot)) && !rec_slots.contains(&(si, r.main.slot.0))) {
                        let tied: Vec<&CopyPlace> = r.in_step(&d.baseline, si).collect();
                        if let Some(p) = tied.into_iter().find(|p| p.slot.0 == rec.id) {
                            if let Some(v) = rec.get(p.slot.1) {
                                let main = &self.schema.settings[r.setting];
                                if !self.locked(main, si) && r.main.value(&d.edited, si).is_some() {
                                    grown.push(Action::Set(si, r.main.slot, v));
                                }
                            }
                        }
                    }
                    continue;
                }
                _ => {
                    grown.push(a);
                    continue;
                }
            };
            let put_back = check_puts_back && matches!(a, Action::Set(_, _, v) if self.puts_back(si, slot, v, at) || d.value(si, slot) == Some(v));
            let hit = rules.iter().filter(|r| r.main.kept_in(si)).find_map(|r| {
                let tied: Vec<&CopyPlace> = r.in_step(&d.baseline, si).collect();
                let on_main = r.main.slot == slot && matches!(a, Action::Revert(..));
                let on_copy = !direct.contains(&(si, r.main.slot)) && tied.iter().any(|p| p.slot == slot);
                (on_main || on_copy).then_some((r, tied))
            });
            let Some((r, tied)) = hit.filter(|_| !put_back) else {
                grown.push(a);
                continue;
            };
            // a setting that is view only takes no value through its copy either
            let main = &self.schema.settings[r.setting];
            if matches!(a, Action::Set(..)) && self.locked(main, si) {
                *why = (*why).take().or_else(|| self.locked_why(main, si).map(|(w, _)| w));
                continue;
            }
            for p in std::iter::once(&r.main).chain(tied) {
                // a place this step changes by its own action keeps it
                if p.slot != slot && direct.contains(&(si, p.slot)) {
                    continue;
                }
                if p.value(&d.edited, si).is_none() {
                    if p.slot != r.main.slot {
                        odd_copies.insert((si, p.slot));
                    }
                    continue;
                }
                grown.push(match &a {
                    Action::Set(_, _, v) => Action::Set(si, p.slot, *v),
                    _ => Action::Revert(si, p.slot),
                });
            }
        }
        grown
    }

    pub(super) fn apply_one(&mut self, mut actions: Vec<Action>) -> Option<String> {
        self.copy_txn.limits_moved = Default::default();
        // rows a copy left alone (`copy_row`): said once, after what the copy itself said
        let skipped = self.copy_txn.copy_skipped.replace(Left::default());
        self.copy_txn.copy_shown.take();
        self.copy_txn.mymenu_staged.take();
        // a copy of several rows at once (`pin_families`): a refusal says what to do about the copy
        let copied = self.copy_txn.rows_copied.replace(None);
        self.copy_txn.rows_set.take();
        if skipped.total() > 0 {
            self.status = self.with_left(&self.status, skipped);
        }
        if actions.is_empty() {
            return None;
        }
        if !self.editable() {
            let why = self.view_only_why(false);
            self.status = why.clone();
            return Some(why);
        }
        let unlock_edits = self.expert_unlock_edits();
        let mode_copies = self.expert_mode_copies();
        let tech_details = self.expert_tech_details();
        let rules = self.copy_rules();
        let at_rc = self.slot_map_rc();
        let at = &*at_rc;
        // one setting kept in several records (a row of linked records, `Setting::twin_of`): each other record takes the
        // value of the same name, or its Revert, in this same step, whichever view asked; one with no value of that name
        // is left as it was, and said, and the save and write windows list the row (`linked_apart`)
        let mut left = self.with_twins(&mut actions, at);
        // a copy whose record the file holds in another shape than mapped takes no value, whichever view asked (a
        // put-back, a copy taken along): it is left as it was, and said
        let mut odd_copies: std::collections::HashSet<(usize, Slot)> = Default::default();
        let mut why: Option<String> = None;
        if let Some(d) = &self.doc {
            actions.retain(|a| match a {
                Action::Set(si, slot, _) => {
                    let list = Self::at_for(at, slot);
                    let odd_copy = list.into_iter().flatten().map(|&i| &self.schema.settings[i])
                        .any(|s| s.copy_of.is_some() && kept_in(s, *si) && !shape_ok_for(&d.edited, *si, s));
                    if odd_copy {
                        odd_copies.insert((*si, *slot));
                        return false;
                    }
                    let odd_primary = list.into_iter().flatten().map(|&i| &self.schema.settings[i])
                        .any(|s| s.copy_of.is_none() && kept_in(s, *si) && !shape_ok_for(&d.edited, *si, s));
                    if odd_primary {
                        why.get_or_insert_with(|| "This record does not have the shape it was mapped with, so it cannot be changed.".into());
                        return false;
                    }
                    true
                }
                Action::SetText(si, id, _) => {
                    let odd_primary = at.get(&(*id, None)).into_iter().flatten().map(|&i| &self.schema.settings[i])
                        .any(|s| kept_in(s, *si) && !shape_ok_for(&d.edited, *si, s));
                    if odd_primary {
                        why.get_or_insert_with(|| "This record does not have the shape it was mapped with, so it cannot be changed.".into());
                        return false;
                    }
                    true
                }
                _ => true,
            });
            if actions.is_empty() {
                if !odd_copies.is_empty() {
                    self.status = self.with_left("", Left { copies_shape: odd_copies.len(), ..Default::default() });
                }
                if let Some(w) = &why {
                    self.status = w.clone();
                }
                return why;
            }
        }
        if !unlock_edits {
            let needs_sys = actions.iter().any(|a| match a {
                Action::Set(0, slot, _) => Self::at_for(at, slot).into_iter().flatten().map(|&i| &self.schema.settings[i])
                    .any(|s| kept_in(s, 0) && s.video_system_values.is_some()),
                _ => false,
            });
            let eff_sys0 = if needs_sys {
                self.doc.as_ref().and_then(|d| {
                    let mut sim = d.edited.clone();
                    for a in &actions {
                        if let Action::Set(0, (id, idx), v) = a {
                            let is_vs = Self::at_for(at, &(*id, *idx)).into_iter().flatten().map(|&i| &self.schema.settings[i])
                                .any(|s| kept_in(s, 0) && s.video_system_values.is_some());
                            if !is_vs {
                                if let Some(r) = sim.sections.first_mut().and_then(|s| s.get_mut(*id)) {
                                    let _ = r.put(*idx, *v);
                                }
                            }
                        }
                    }
                    sim.video_system().and_then(|(_, s)| s)
                })
            } else {
                None
            };
            // outside Expert mode a setting that is view only (one no proof stands for: `locked_why`) or offered
            // only under another video system takes no value but to be put back where the camera keeps it (or, in
            // a copy of several rows, the value it holds), whichever view asked: the last guard behind the views' own.
            actions.retain(|a| {
                let refused = match a {
                    Action::Set(si, slot, v) => {
                        let exempt = self.puts_back(*si, *slot, *v, at) || (copied.is_some() && self.doc.as_ref().and_then(|d| d.value(*si, *slot)) == Some(*v));
                        if exempt {
                            None
                        } else {
                            self.lock_at(*si, *slot, at).or_else(|| {
                                let sys = if *si == 0 { eff_sys0.as_deref() } else { None };
                                Self::at_for(at, slot).into_iter().flatten().map(|&i| &self.schema.settings[i])
                                    .filter(|s| kept_in(s, *si))
                                    .find_map(|s| s.other_system(*v, sys).map(|other| {
                                        format!("Not changed: {} is offered only with the camera set to {other}, and this file was saved with it set to {}. Choose one of the values offered.", Self::describe(s, Some(*v)), sys.unwrap_or_default())
                                    }))
                            })
                        }
                    }
                    Action::SetText(si, id, _) => self.lock_at(*si, (*id, None), at),
                    _ => None,
                };
                match refused {
                    Some(w) => {
                        why.get_or_insert(w);
                        false
                    }
                    None => true,
                }
            });
            if actions.is_empty() {
                if !odd_copies.is_empty() {
                    self.status = self.with_left("", Left { copies_shape: odd_copies.len(), ..Default::default() });
                }
                if let Some(w) = &why {
                    self.status = w.clone();
                }
                return why;
            }
        }
        if !mode_copies {
            // a copy in step with its setting (`follows`), changed or reverted by itself, takes the setting and the
            // copies in step with it along (a copy in step is never reverted alone: its Revert is its setting's), and
            // the setting's Revert reverts those copies too: the same change made to each, in this step, as the row says
            // beforehand (`copy_note`). Not where this step changes the setting itself (Compare's copy of a whole row
            // set: each takes its own value), nor for a put-back (`put_back_value`), which changes the copy
            // alone, nor for a Set that leaves the copy's own record as it is, which changes nothing anywhere
            if let Some(d) = &self.doc {
                let direct: std::collections::HashSet<(usize, Slot)> = actions.iter().filter_map(|a| match a {
                    Action::Set(si, slot, _) | Action::Revert(si, slot) => Some((*si, *slot)),
                    _ => None,
                }).collect();
                actions = self.expand_copy_actions(actions, d, CopyExpandCtx { rules: &rules, at, direct: &direct, check_puts_back: true }, &mut odd_copies, &mut why);
            }
            if actions.is_empty() {
                if !odd_copies.is_empty() {
                    self.status = self.with_left("", Left { copies_shape: odd_copies.len(), ..Default::default() });
                }
                if let Some(w) = &why {
                    self.status = w.clone();
                }
                return why;
            }
        }
        // two limits the camera keeps in order (`at_most`, `at_least`), whichever view asked: a step that changes one
        // past the other moves the other to it, as the camera does, in this same step (`limit_moves`), with its other
        // records (`with_twins`) and its copies in step (below, as an edit of it takes them). A limit to move that is
        // view only, or whose record has another shape than mapped, refuses the whole step, with why
        let moves = self.limit_moves(&actions);
        if !moves.is_empty() {
            let asked = actions.len();
            actions.extend(moves.iter().map(|m| Action::Set(m.section, self.schema.settings[m.moved].slot(), m.value)));
            for w in self.with_twins(&mut actions, at) {
                if !left.contains(&w) {
                    left.push(w);
                }
            }
            if !mode_copies {
                if let Some(d) = self.doc.as_ref() {
                    let direct: std::collections::HashSet<(usize, Slot)> = actions.iter().filter_map(|a| match a {
                        Action::Set(si, slot, _) | Action::Revert(si, slot) => Some((*si, *slot)),
                        _ => None,
                    }).collect();
                    let moved_tail = actions.split_off(asked);
                    let mut moved_why = None;
                    let grown_tail = self.expand_copy_actions(moved_tail, d, CopyExpandCtx { rules: &rules, at, direct: &direct, check_puts_back: false }, &mut odd_copies, &mut moved_why);
                    actions.extend(grown_tail);
                    if let Some(w) = moved_why {
                        self.status = w.clone();
                        return Some(w);
                    }
                }
            }
            let blocked = self.doc.as_ref().and_then(|d| actions[asked..].iter().find_map(|a| {
                let Action::Set(si, slot, _) = a else { return None };
                let s = Self::at_for(at, slot)?.iter().map(|&i| &self.schema.settings[i]).find(|s| kept_in(s, *si))?;
                let why = if !shape_ok_for(&d.edited, *si, s) {
                    Some("Its record in this file does not have the shape it was mapped with, so the editor cannot change it.".to_string())
                } else if !unlock_edits {
                    self.lock_at(*si, *slot, at)
                } else {
                    None
                };
                why.map(|w| (s.name.clone(), w))
            }));
            if let Some((name, why)) = blocked {
                // the move that needs it: the limit of that name (its other records share it)
                let m = moves.iter().find(|m| self.schema.settings[m.moved].name == name).unwrap_or(&moves[0]);
                let (moved, chosen) = (&self.schema.settings[m.moved], &self.schema.settings[m.chosen]);
                let (lower, upper) = if moved.at_least.is_some() { (chosen, moved) } else { (moved, chosen) };
                let words = format!("Not changed: the camera keeps {} at or below {}, so {} would have to move to {} too, and {name} cannot be changed here. {why}", lower.name, upper.name, moved.name, Self::describe(moved, Some(m.value)));
                self.status = words.clone();
                return Some(words);
            }
        }
        let moved: Vec<String> = moves.iter().map(|m| self.moved_words(m)).collect();
        let mirrors = self.doc.as_ref().map(|d| self.mirrors_for(&d.edited)).unwrap_or_default();
        let modes = self.modes();
        let Some(doc) = &mut self.doc else { return None };
        // a value being dragged sends a Set every frame: while the same slots change again soon after, those Sets
        // join the undo step the drag began with (no new snapshot, no copy of the file per frame)
        let slots: Option<Vec<(usize, Slot)>> = actions.iter().map(|a| if let Action::Set(si, slot, _) = a { Some((*si, *slot)) } else { None }).collect();
        let joins = match (&slots, &self.copy_txn.last_edit) {
            (Some(s), Some((last_src, last, at))) => {
                *last_src == self.undo_src
                    && s == last
                    && at.elapsed() < std::time::Duration::from_millis(800)
                    && self.undo.last().is_some_and(|e| e.src == self.undo_src)
                    && self.redo.is_empty()
            }
            _ => false,
        };
        // the places this step changes directly: a copy among them takes its own value, never its setting's (below)
        let direct: std::collections::HashSet<(usize, Slot)> = actions.iter().filter_map(|a| match a {
            Action::Set(si, slot, _) | Action::Revert(si, slot) => Some((*si, *slot)),
            _ => None,
        }).collect();
        // outside Expert mode, the settings with copies whose places this step touches, set by set, and whether the file
        // kept what the camera keeps there before it (`CopyRule::keeps`): a step that takes that away is refused (below)
        let mut watched: Vec<(usize, usize, Option<bool>)> = Vec::new();
        if !mode_copies {
            for a in &actions {
                let (si, id) = match a {
                    Action::Set(si, (id, _), _) | Action::Revert(si, (id, _)) | Action::SetText(si, id, _) => (*si, *id),
                    Action::SetRecord(si, rec) => (*si, rec.id),
                    Action::ShowInMap(_) | Action::For(_, _) => continue,
                };
                // the record that says the live settings' shooting mode changes which copy every setting there is checked
                // against (`camera.live_mode`)
                let mode_record = si == 0 && modes.live.as_ref().is_some_and(|(slot, _)| slot.0 == id);
                for (k, r) in rules.iter().enumerate() {
                    let touches = (mode_record && r.main.kept_in(0)) || std::iter::once(&r.main).chain(&r.copies).any(|p| p.slot.0 == id && p.kept_in(si));
                    if touches && !watched.iter().any(|w| w.0 == k && w.1 == si) {
                        watched.push((k, si, r.keeps(&doc.edited, si, modes.of(&doc.edited, si).as_deref())));
                    }
                }
            }
        }
        let start = (!joins || !watched.is_empty() || actions.len() > 1).then(|| doc.edited.clone());
        for a in actions {
            // the settings with copies in the record this action changes, and their values before it (`Setting::copies`)
            let touched = match &a {
                Action::Set(si, (id, _), _) | Action::Revert(si, (id, _)) | Action::SetText(si, id, _) => Some((*si, *id)),
                Action::SetRecord(si, rec) => Some((*si, rec.id)),
                Action::ShowInMap(_) | Action::For(_, _) => None,
            };
            let mains: Vec<(usize, usize, Option<i64>)> = touched.map(|(si, id)| {
                rules.iter().enumerate().filter(|(_, r)| r.main.slot.0 == id && r.main.kept_in(si))
                    .map(|(k, r)| (si, k, doc.value(si, r.main.slot))).collect()
            }).unwrap_or_default();
            match a {
                Action::Set(si, (id, index), v) => {
                    if let Some(r) = doc.edited.sections.get_mut(si).and_then(|s| s.get_mut(id)) {
                        if let Err(e) = r.put(index, v) {
                            let details = details(tech_details, &e);
                            let why = format!("That value does not fit this setting. Pick one of the offered values instead.{details}");
                            if let Some(prev) = start {
                                doc.edited = prev;
                            }
                            self.status = why.clone();
                            return Some(why);
                        } else {
                            Self::sync_mirror(&mirrors, &mut doc.edited, si, id, index);
                        }
                    }
                }
                Action::SetText(si, id, t) => {
                    if let Some(r) = doc.edited.sections.get_mut(si).and_then(|s| s.get_mut(id)) {
                        if let Err(e) = r.set_text(&t) {
                            let details = details(tech_details, &e);
                            let why = format!("That text does not fit. Use only the characters and length the camera allows for this text.{details}");
                            if let Some(prev) = start {
                                doc.edited = prev;
                            }
                            self.status = why.clone();
                            return Some(why);
                        }
                    }
                }
                Action::Revert(si, (id, index)) => {
                    let original = doc.original.sections.get(si).and_then(|s| s.get(id)).cloned();
                    if let (Some(o), Some(r)) = (original, doc.edited.sections.get_mut(si).and_then(|s| s.get_mut(id))) {
                        match index.and_then(|i| o.get(Some(i)).map(|v| (i, v))) {
                            Some((i, v)) => {
                                let _ = r.put(Some(i), v);
                                Self::sync_mirror(&mirrors, &mut doc.edited, si, id, Some(i));
                            }
                            None => {
                                *r = o;
                                Self::sync_mirror(&mirrors, &mut doc.edited, si, id, None);
                            }
                        }
                    }
                }
                Action::ShowInMap(_) | Action::For(_, _) => {}
                Action::SetRecord(si, rec) => {
                    let id = rec.id;
                    if let Some(r) = doc.edited.sections.get_mut(si).and_then(|s| s.get_mut(id)) {
                        *r = rec;
                        Self::sync_mirror(&mirrors, &mut doc.edited, si, id, None);
                    }
                }
            }
            // a setting the camera keeps in other records too: the copies in step with it take its new value, in this
            // same step. Which are in step is decided once, from the file as opened or read (`baseline`), set by set: a
            // copy that held the setting's value there follows it for the whole session, one that held another never
            // does, whatever values the two pass through meanwhile (a drag, steps of + and −). The set's shooting mode
            // (`copy_for`) does not decide it: whether the camera moves the other modes' copies too is a setting of its
            // own no proof has read. A copy this step changes itself keeps the value it was given. A copy whose record
            // has another shape than mapped is left as it was, and said
            for (si, k, old) in mains {
                let r = &rules[k];
                let (Some(old), Some(new)) = (old, doc.value(si, r.main.slot)) else { continue };
                if old == new {
                    continue;
                }
                let follow: Vec<(Slot, (u16, u16))> = r.in_step(&doc.baseline, si).filter(|p| !direct.contains(&(si, p.slot))).map(|p| (p.slot, p.shape)).collect();
                for (slot, (size, count)) in follow {
                    let Some(rec) = doc.edited.sections.get_mut(si).and_then(|s| s.get_mut(slot.0)) else { continue };
                    if size != 0 && (rec.elem_size != size || rec.count != count) {
                        odd_copies.insert((si, slot));
                        continue;
                    }
                    if rec.get(slot.1) != Some(new) && rec.put(slot.1, new).is_ok() {
                        Self::sync_mirror(&mirrors, &mut doc.edited, si, slot.0, slot.1);
                    }
                }
            }
        }
        // outside Expert mode, a step that leaves the file other than the camera keeps it (`CopyRule::keeps`: a setting
        // apart from the copy for its set's shooting mode, or where the mode is not known held by none of its copies),
        // where it kept it before, is a file no camera writes: it is undone and refused, with what to do, unless it puts
        // the setting and its copies back as the file was first opened or read. A file already so may be edited
        // further, or mended
        let broken = watched.iter().find(|&&(k, si, before)| {
            let r = &rules[k];
            before == Some(true) && r.keeps(&doc.edited, si, modes.of(&doc.edited, si).as_deref()) == Some(false) && (r.values(&doc.edited, si), modes.of(&doc.edited, si)) != (r.values(&doc.baseline, si), modes.of(&doc.baseline, si))
        }).map(|&(k, si, _)| (k, si));
        if let (Some((k, si)), Some(start)) = (broken, &start) {
            // the mode the step would have left the set in, which the words name
            let mode = modes.of(&doc.edited, si);
            doc.edited = start.clone();
            let r = &rules[k];
            let own = r.for_mode(mode.as_deref(), si).map(|p| p.setting);
            let held: Vec<String> = r.copies.iter().filter(|p| p.kept_in(si) && p.value(&doc.edited, si).is_some()).map(|p| self.schema.settings[p.setting].name.clone()).collect();
            let in_step = r.in_step(&doc.baseline, si).any(|p| p.value(&doc.edited, si).is_some());
            let own_in_step = own.is_some_and(|c| r.in_step(&doc.baseline, si).any(|p| p.setting == c));
            let live = modes.of(&doc.edited, 0);
            let main = &self.schema.settings[r.setting].name;
            // the row that says the live settings' shooting mode, by its own name, for a copy into them
            let mode_row = self.schema.camera.live_mode.as_ref().filter(|_| si == 0).and_then(|lm| self.index_of_key(&lm.key)).map(|i| self.schema.settings[i].name.clone());
            // a memory recalled into the live settings, or the live settings registered into one: the memory's mode and
            // the file's, by the definition's names
            let memory = match copied.flatten() {
                Some(m) if m != 0 && si == 0 => Some((m, "Not recalled", "recalls")),
                Some(0) if si != 0 => Some((si, "Not registered", "registers")),
                _ => None,
            };
            let words = match (own, &mode) {
                (Some(_), Some(_)) if memory.is_some_and(|(m, _, _)| modes.sets.contains_key(&m)) => {
                    let (m, not, does) = memory.unwrap_or((si, "Not copied", "copies"));
                    let its = modes.sets.get(&m).cloned().unwrap_or_default();
                    let saved = live.as_ref().map_or("this file does not say which mode it was saved in".to_string(), |l| format!("this file was saved in {l} mode"));
                    format!("{not}: {} is a {its} memory and {saved}; the camera {does} a mode's memories only in that mode, so these values would leave a file no camera writes. Expert mode (⚙ Settings > Editing & Compare) copies it all the same.", self.schema.camera.target_name(m))
                }
                (Some(c), Some(m)) if copied.is_some() => {
                    let copy = &self.schema.settings[c].name;
                    let todo = match &mode_row {
                        Some(row) => format!("Copy the {row} row too, so this file is in the same mode as the one copied from, or copy in Expert mode (⚙ Settings > Editing & Compare), which takes the rows as they are."),
                        None => "Copy in Expert mode (⚙ Settings > Editing & Compare), which takes the rows as they are.".to_string(),
                    };
                    format!("Not copied: {}, and in {m} mode the camera always holds {main} at the value of {copy}, so these rows would leave a file no camera writes. {todo}", self.mode_where(si, m))
                }
                (_, _) if copied.is_some() => {
                    format!("Not copied: {main} would then hold a value none of its copies here holds ({}), and no camera writes a file like that. Copy the rows of {main} and its copies together, or copy in Expert mode (⚙ Settings > Editing & Compare).", and_list(&held))
                }
                (Some(c), Some(m)) => {
                    let copy = &self.schema.settings[c].name;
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
            self.status = words.clone();
            return Some(words);
        }
        if !left.is_empty() || !moved.is_empty() {
            self.status = left.iter().chain(&moved).cloned().collect::<Vec<String>>().join(" ");
        }
        if !moved.is_empty() {
            self.copy_txn.limits_moved = (moves.iter().map(|m| (m.section, m.moved)).collect(), Some(moved.join(" ")));
        }
        if !odd_copies.is_empty() {
            self.status = with_left_in(&self.status, Left { copies_shape: odd_copies.len(), ..Default::default() }, self.schema.camera.text.my_menu_name());
        }
        doc.rev = next_open();
        let src = self.undo_src;
        match start.filter(|_| !joins) {
            // a new step, when the file changed (records compared directly: no copy of the whole file as bytes)
            Some(before) => {
                let changed = before.sections.iter().zip(&doc.edited.sections).any(|(a, b)| a.records() != b.records());
                if changed {
                    if self.undo.len() >= UNDO_LIMIT {
                        self.undo.remove(0);
                    }
                    self.undo.push(UndoEntry { src, snapshot: before });
                    self.redo.clear();
                }
                self.copy_txn.last_edit = slots.filter(|_| changed).map(|s| (src, s, std::time::Instant::now()));
            }
            // joined to the step the drag began with, which holds the file as it was before it
            None => self.copy_txn.last_edit = slots.map(|s| (src, s, std::time::Instant::now())),
        }
        None
    }
}

/// How many steps Undo keeps: a new step past it lets go of the oldest (`apply`, `apply_untick`).
pub(crate) const UNDO_LIMIT: usize = 300;

/// Names in a sentence: "A", "A and B", "A, B and C".
pub(crate) fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

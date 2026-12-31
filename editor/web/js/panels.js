function groupRows(g, where) {
  const famStrip = (g.group_families && g.group_families.length && !view.q)
    ? el("div", { class: "fam-strip" },
        el("span", { class: "small weak" }, "Compare in table:"),
        ...g.group_families.map((f) => el("button", {
          class: "small" + (f.edited ? " changed" : ""),
          title: `View and edit all columns of ${f.title} side by side`,
          onclick: () => openSubTable(g.tab || where, g.name, f.title),
        }, f.edited ? `${f.title} (${f.edited})` : f.title)))
    : null;
  for (const r of g.rows || []) if (r && r.key && !r.col) knownRowsByKey.set(r.key, r);
  if (!g.layout) return famStrip ? [famStrip, ...g.rows.map(drawRow)] : g.rows.map(drawRow);
  const byKey = new Map(g.rows.map((r) => [r.key, r]));
  const ui = (g && g.ui) || {};
  const uiPanels = Array.isArray(ui.panels) ? ui.panels : [];
  const findUiPanel = (kind, head) => uiPanels.find((p) => p.kind === kind && (!head || (Array.isArray(p.heading) && p.heading[p.heading.length - 1] === head)));
  const lines = g.layout.filter((l) => !("key" in l) && !("screen" in l) || byKey.has(l.key || l.screen));
  if (xp && xp.foldMode && xp.foldMode !== "normal" && xp.foldSeeded) {
    const seedKey = JSON.stringify([where, g.name]);
    if (!xp.foldSeeded.has(seedKey)) {
      xp.foldSeeded.add(seedKey);
      const collapse = xp.foldMode === "all-closed";
      for (const l of lines) {
        if ("head" in l && typeof rowFoldKey === "function") {
          const k = rowFoldKey(where, g.name, l);
          if (collapse) xp.rowFolds.add(k); else xp.rowFolds.delete(k);
        } else if (l.fold_id) {
          const fk = JSON.stringify([where, g.name, l.fold_id]);
          if (collapse) xp.rowFolds.add(fk); else xp.rowFolds.delete(fk);
        } else if ("screen" in l) {
          const scrId = JSON.stringify([where, g.name, l.screen]);
          if (collapse) xp.screenOpen.delete(scrId); else xp.screenOpen.add(scrId);
          if ((l.also || []).length) {
            const alsoId = JSON.stringify([where, g.name, l.screen, "also"]);
            if (collapse) xp.screenAlso.delete(alsoId); else xp.screenAlso.add(alsoId);
          }
        }
      }
    }
  }
  const showHidden = !!expOpt(state.prefs, "expert_hidden_settings");
  const cleanMode = !!g.clean_mode;
  const hiddenInternal = (key) => {
    const r = byKey.get(key);
    return !!(cleanMode && !showHidden && r && r.internal && !r.changed);
  };
  const holds = (i) => {
    const l = lines[i];
    for (let j = i + 1; j < lines.length; j++) {
      const m = lines[j];
      if ("more" in l) { if ("key" in m || "screen" in m) return !hiddenInternal(m.key); continue; }
      if ("mode" in l) { if ("key" in m || "screen" in m) return !hiddenInternal(m.key); if ("more" in m || "mode" in m) return false; continue; }
      if ("more" in m || "mode" in m || m.depth <= l.depth) return false;
      if (("key" in m && !hiddenInternal(m.key)) || "screen" in m) return true;
    }
    return false;
  };
  const shortHoldTitles = (holdList) => {
    const split = holdList.map((h) => String(h).trim().split(/\s+/));
    const minWords = Math.min(...split.map((w) => w.length));
    let prefix = 0;
    while (prefix + 1 < minWords) {
      const word = split[0][prefix].toLowerCase();
      if (split.every((w) => w[prefix].toLowerCase() === word)) prefix += 1;
      else break;
    }
    if (prefix >= 2 && split.every((w) => w.length - prefix === 1 && /^\d+$/.test(w[prefix]))) prefix -= 1;
    return split.map((w) => {
      const rest = w.slice(prefix).join(" ");
      return rest ? rest.replace(/^[a-z]/, (c) => c.toUpperCase()) : "";
    });
  };
  const drawHoldMatrix = (startIdx) => {
    const ch = ui.custom_holds;
    if (!ch || !Array.isArray(ch.rows) || !Array.isArray(ch.slots) || ch.slots.length < 2) return null;
    const headName = String(lines[startIdx].head || "").trim();
    if (Array.isArray(ch.heading) && ch.heading.length && ch.heading[0] !== headName) return null;
    const headDepth = lines[startIdx].depth;
    const chKeys = new Set(Array.isArray(ch.extra_keys) ? ch.extra_keys : []);
    for (const r of ch.rows) {
      for (const c of r.cells || []) {
        if (c.reg_key) chKeys.add(c.reg_key);
        if (c.val_key) chKeys.add(c.val_key);
      }
      for (const sub of r.subs || []) {
        for (const sl of sub.slots || []) {
          if (sl.key) chKeys.add(sl.key);
        }
      }
    }
    let endIdx = startIdx + 1;
    while (endIdx < lines.length) {
      const m = lines[endIdx];
      if ("more" in m || "mode" in m || m.depth <= headDepth) break;
      endIdx += 1;
    }
    let idx = startIdx + 1;
    while (idx < endIdx) {
      const m = lines[idx];
      if ("head" in m && m.depth === headDepth + 1) {
        let subEnd = idx + 1;
        while (subEnd < endIdx) {
          if ("head" in lines[subEnd] && lines[subEnd].depth <= headDepth + 1) break;
          subEnd += 1;
        }
        const hasChKey = lines.slice(idx + 1, subEnd).some((x) => "key" in x && chKeys.has(x.key));
        if (!hasChKey) { endIdx = idx; break; }
        idx = subEnd;
        continue;
      }
      idx += 1;
    }
    const used = new Set();
    const maxVis = typeof ch.max_visible_slot === "number" ? ch.max_visible_slot : Infinity;
    const visibleSlots = ch.slots.filter((sl) => {
      if (showHidden) return true;
      return ch.rows.some((r) => (r.cells || []).some((c) => c.slot === sl.index && byKey.has(c.reg_key)));
    }).filter((sl) => showHidden || sl.index <= maxVis);
    if (visibleSlots.length < 2) return null;
    const holdOrder = visibleSlots.map((sl) => sl.label);
    const paramNames = [];
    const displayByParam = new Map();
    const byHoldParam = new Map();
    const subsByParam = new Map();
    for (const hr of ch.rows) {
      const param = hr.canon;
      const cells = hr.cells || [];
      let anyCell = false;
      for (const sl of visibleSlots) {
        const c = cells.find((x) => x.slot === sl.index);
        if (!c) continue;
        const reg = byKey.get(c.reg_key);
        if (!reg) continue;
        if (typeof c.on_value !== "number" || typeof c.off_value !== "number") return null;
        const regSlot = (typeof c.reg_elem === "number" && reg.kind === "slots" && Array.isArray(reg.slots))
          ? (reg.slots.find((s) => s.index === c.reg_elem) || null)
          : null;
        const val = c.val_key ? (byKey.get(c.val_key) || null) : null;
        if (val && val.key) used.add(val.key);
        used.add(reg.key);
        byHoldParam.set(`${sl.label}\u0000${param}`, { reg, regSlot, val, onValue: c.on_value, offValue: c.off_value });
        anyCell = true;
        if (val && val.name && !displayByParam.has(param)) displayByParam.set(param, val.name);
      }
      if (!anyCell) continue;
      paramNames.push(param);
      if (!displayByParam.has(param)) displayByParam.set(param, hr.label || param);
      const subList = [];
      for (const sub of hr.subs || []) {
        const slotArr = visibleSlots.map((sl) => {
          const entry = (sub.slots || []).find((x) => x.slot === sl.index);
          if (!entry) return null;
          const r = byKey.get(entry.key);
          if (!r) return null;
          used.add(r.key);
          const slObj = (typeof entry.elem === "number" && r.kind === "slots" && Array.isArray(r.slots))
            ? (r.slots.find((s) => s.index === entry.elem) || null)
            : null;
          return { row: r, slot: slObj };
        });
        if (slotArr.some(Boolean)) {
          subList.push({
            label: sub.label,
            trigger_kind: sub.trigger_kind || "always",
            trigger_values: Array.isArray(sub.trigger_values) ? sub.trigger_values : [],
            slots: slotArr,
          });
        }
      }
      if (subList.length) subsByParam.set(param, subList);
    }
    if (paramNames.length < 2) return null;
    const subTriggerMatches = (sub, valRow) => {
      if (!sub || sub.trigger_kind === "always") return true;
      if (sub.trigger_kind === "expert_always") return false;
      return !!(valRow && sub.trigger_values.includes(valRow.value));
    };
    const extraNodes = lines.slice(startIdx + 1, endIdx)
      .filter((m) => "key" in m && !used.has(m.key) && !hiddenInternal(m.key))
      .map((m) => drawRow({ ...byKey.get(m.key), depth: m.depth }));
    const shortTitles = shortHoldTitles(holdOrder);
    const setHold = (row, body, undo) => act("set", { target: rowTarget(row), key: row.key, ...body }, null, { undo });
    const renderCellControl = (val, titleLbl, slObj, disabledOverride = false) => {
      if (slObj) {
        const curV = slObj.value;
        if (Array.isArray(val.options) && val.options.length >= 2) {
          const off = !val.editable || disabledOverride;
          const sel = el("select", { "aria-label": titleLbl, disabled: off, "data-ctl": "value",
            onchange: () => setHold(val, { index: slObj.index, value: Number(sel.value) }, () => { sel.value = String(curV); }) }, ...optionList(val, val.options));
          sel.value = String(curV);
          return el("span", { class: "combo narrow" + (off ? " off" : "") }, sel);
        }
        if (typeof val.lo === "number" && typeof val.hi === "number") {
          const numEl = numberInput({ ...val, value: curV, editable: val.editable && !disabledOverride }, titleLbl, (v) => setHold(val, { index: slObj.index, value: v }, () => { numEl.value = shownNumber(val, curV); }));
          return el("div", { class: "drag" }, numEl);
        }
        return el("span", { class: "shown" }, slObj.value_label || "—");
      }
      if (val.kind === "choice") {
        const off = !val.editable || disabledOverride;
        const sel = el("select", { "aria-label": titleLbl, disabled: off, "data-ctl": "value",
          onchange: () => setHold(val, { value: Number(sel.value) }, () => { sel.value = String(val.value); }) }, ...optionList(val, val.options));
        sel.value = String(val.value);
        return el("span", { class: "combo narrow" + (off ? " off" : "") }, sel);
      }
      if (val.kind === "range") {
        const numEl = numberInput({ ...val, editable: val.editable && !disabledOverride }, titleLbl, (v) => setHold(val, { value: v }, () => { numEl.value = shownNumber(val, val.value); }));
        return el("div", { class: "drag" }, numEl);
      }
      return el("span", { class: "shown" }, val.label);
    };
    const tbodyRows = [];
    for (const param of paramNames) {
      const visSubs = [];
      for (const sub of (subsByParam.get(param) || [])) {
        const anyVisible = sub.slots.some((sl) => sl && (!cleanMode || showHidden || !sl.row.internal || (sl.slot ? sl.slot.changed : sl.row.changed)));
        if (!anyVisible) continue;
        const anyChanged = sub.slots.some((sl) => sl && (sl.slot ? sl.slot.changed : sl.row.changed));
        const revealMatch = !!(xp.reveal && sub.slots.some((sl) => sl && sl.row.key === xp.reveal));
        const triggerMatched = holdOrder.some((h) => {
          const cell = byHoldParam.get(`${h}\u0000${param}`);
          return !!(cell && cell.val && subTriggerMatches(sub, cell.val));
        });
        visSubs.push({ ...sub, anyChanged, revealMatch, triggerMatched });
      }
      const displayName = displayByParam.get(param) || param;
      const subKey = `${where}::${g.name}::${param}`;
      const manual = xp.holdSubOpen.has(subKey) ? xp.holdSubOpen.get(subKey) : null;
      const openStates = visSubs.map((sub) => sub.revealMatch || (manual !== null ? manual : (sub.anyChanged || sub.triggerMatched)));
      const anySubOpen = openStates.some(Boolean);
      const nameTd = visSubs.length
        ? el("td", {}, el("button", {
            type: "button",
            class: "hold-parent-btn" + (anySubOpen ? " open" : ""),
            title: "Show or hide saved sub-settings for this parameter across Custom Holds",
            onclick: () => { xp.holdSubOpen.set(subKey, !anySubOpen); redraw(); },
          }, `${anySubOpen ? "⏷" : "⏵"} ${displayName}`))
        : el("td", {}, displayName);
      tbodyRows.push(el("tr", { "data-nav-stop": "row", "data-nav-id": `hold:${param}` }, nameTd, ...holdOrder.map((h) => {
        const cell = byHoldParam.get(`${h}\u0000${param}`);
        if (!cell) return el("td", { class: "weak" }, "—");
        const { reg, regSlot, val, onValue: regV, offValue: unregV } = cell;
        const regVal = regSlot ? regSlot.value : reg.value;
        const checked = regVal === regV;
        const box = el("input", { type: "checkbox", "aria-label": `${h}: ${displayName} registered`,
          title: "Include this setting when recalling this Custom Hold",
          disabled: !reg.editable, onchange: () => setHold(reg, regSlot ? { index: regSlot.index, value: box.checked ? regV : unregV } : { value: box.checked ? regV : unregV }, () => { box.checked = checked; }) });
        box.checked = checked;
        const ctl = val ? renderCellControl(val, `${h}: ${displayName}`, null, !checked) : null;
        const regChanged = !!(regSlot ? regSlot.changed : reg.changed);
        const changed = !!(regChanged || (val && val.changed));
        const revBtn = changed ? el("button", { class: "small", title: "Revert hold setting", onclick: async () => {
          if (val && val.changed) await act("revert", { target: rowTarget(val), key: val.key });
          if (regChanged) await (regSlot ? setHold(reg, { index: regSlot.index, value: regSlot.original }) : act("revert", { target: rowTarget(reg), key: reg.key }));
        } }, "↺") : null;
        return el("td", {}, el("div", { class: "hold-cell" + (checked ? "" : " off") + (changed ? " changed" : "") },
          box, ctl, revBtn));
      })));
      visSubs.forEach((sub, si) => {
        if (!openStates[si]) return;
        const revRowClass = sub.revealMatch ? " focus" : "";
        tbodyRows.push(el("tr", { class: "hold-sub-row" + revRowClass, "data-parent": displayName, "data-nav-stop": "row", "data-nav-id": `holdsub:${param}:${sub.label}` },
          el("td", { class: "hold-sub-name small weak" }, `↳ ${sub.label}`),
          ...holdOrder.map((h, hi) => {
            const sl = sub.slots[hi];
            if (!sl) return el("td", { class: "weak" }, "—");
            const r = sl.row;
            const slObj = sl.slot;
            const cellChanged = !!(slObj ? slObj.changed : r.changed);
            if (cleanMode && !showHidden && r.internal && !cellChanged) return el("td", { class: "weak" }, "—");
            const parentCell = byHoldParam.get(`${h}\u0000${param}`);
            const parentReg = parentCell && parentCell.reg;
            const parentRegSlot = parentCell && parentCell.regSlot;
            const parentChecked = !!(parentCell && parentReg && (parentRegSlot ? parentRegSlot.value : parentReg.value) === parentCell.onValue);
            const parentMatches = !!(parentCell && parentCell.val && subTriggerMatches(sub, parentCell.val));
            const off = !parentChecked || (!parentMatches && sub.trigger_kind !== "expert_always");
            const ctl = renderCellControl(r, `${h}: ${sub.label}`, slObj, off);
            let revBtn = null;
            if (cellChanged && r.editable) {
              if (slObj && slObj.original !== null && slObj.original !== undefined) {
                revBtn = el("button", { class: "small", title: `Revert ${sub.label} for ${h} to ${slObj.original_label}`,
                  onclick: () => setHold(r, { index: slObj.index, value: slObj.original }) }, "↺");
              } else if (!slObj) {
                revBtn = el("button", { class: "small", title: `Revert ${sub.label} for ${h}`,
                  onclick: () => act("revert", { target: rowTarget(r), key: r.key }) }, "↺");
              }
            }
            return el("td", {}, el("div", { class: "hold-cell" + (off ? " off" : "") + (cellChanged ? " changed" : "") },
              ctl, revBtn));
          })));
      });
    }
    const tbl = el("table", { class: "egrid hold-matrix" },
      el("thead", {}, el("tr", {}, el("th", {}, "Setting"), ...holdOrder.map((h, hi) => el("th", { title: h }, shortTitles[hi])))),
      el("tbody", {}, ...tbodyRows));
    const extraBlock = extraNodes.length ? [el("details", { class: "hold-extra", "data-depth": String(headDepth + 1) },
      el("summary", { class: "small weak" }, `Additional companion settings (${extraNodes.length})`),
      el("div", { class: "grid" }, ...extraNodes))] : [];
    return { endIdx, summary: { text: `${holdOrder.length} holds · ${tbodyRows.length} settings`, active: false }, nodes: [el("div", { class: "hold-matrix-wrap", "data-depth": String(headDepth + 1) }, tbl), ...extraBlock] };
  };

  // --- Fn Menu 2x6 Grid + Custom Key/Dial Camera Surface Map (Operation Customize Option A) ---
  const endOfHeading = (startIdx) => {
    const headDepth = lines[startIdx].depth;
    let endIdx = startIdx + 1;
    while (endIdx < lines.length) {
      const m = lines[endIdx];
      if ("more" in m || "mode" in m || m.depth <= headDepth) break;
      endIdx += 1;
    }
    return endIdx;
  };
  const SURF_LABELS = { rear: "Rear", dpad: "D-Pad", top: "Top", front: "Front", lens: "Lens", dials: "Dials" };
  const headingBaseOf = (h) => {
    if (h && Array.isArray(h.path) && h.path.length) return String(h.path[h.path.length - 1] || "").trim();
    return String((h && h.head) || "").replace(/\s*\([^()]+\)\s*$/, "").trim();
  };
  const panelMatchesHeading = (p, headLabel, baseLabel) => {
    if (!p || !Array.isArray(p.heading) || !p.heading.length) return false;
    const hLast = String(p.heading[p.heading.length - 1] || "");
    const hBase = hLast.replace(/\s*\([^()]+\)\s*$/, "").trim();
    return hLast === headLabel || hLast === baseLabel || hBase === baseLabel;
  };
  const spanKeysOf = (startIdx, endIdx) => {
    const ks = new Set();
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if ("key" in m && !hiddenInternal(m.key) && byKey.has(m.key)) ks.add(m.key);
    }
    return ks;
  };
  const drawExtraLines = (extraLines) => {
    const nonempty = extraLines.filter((m, pos) => {
      if (!("head" in m)) return true;
      for (let j = pos + 1; j < extraLines.length; j++) {
        const n = extraLines[j];
        if (("key" in n || "no_record" in n || "screen" in n) && n.depth > m.depth) return true;
      }
      return false;
    });
    const outNodes = [];
    for (const m of nonempty) {
      if ("key" in m) {
        if (!hiddenInternal(m.key)) outNodes.push(drawRow({ ...byKey.get(m.key), depth: m.depth }));
      } else if ("head" in m) outNodes.push(rowHead(m, g, where));
      else if ("no_record" in m) outNodes.push(noRecordRow(m));
      else if ("screen" in m) outNodes.push(...screenBlock(m, g, where, byKey));
    }
    return outNodes;
  };
  const wireRovingStrip = (bar, { autoActivate = true } = {}) => {
    bar.setAttribute("role", "toolbar");
    const ctrls = [...bar.querySelectorAll('button.sel, input[type="checkbox"]')];
    if (!ctrls.length) return;
    let init = ctrls.findIndex((c) => c.classList.contains("on"));
    if (init < 0) init = 0;
    ctrls.forEach((c, ci) => {
      c.setAttribute("tabindex", ci === init ? "0" : "-1");
      c.addEventListener("keydown", (e) => {
        const cur = ctrls.indexOf(c);
        let next = -1;
        if (e.key === "ArrowRight") next = Math.min(ctrls.length - 1, cur + 1);
        else if (e.key === "ArrowLeft") next = Math.max(0, cur - 1);
        else if (e.key === "Home") next = 0;
        else if (e.key === "End") next = ctrls.length - 1;
        else return;
        e.preventDefault();
        e.stopPropagation();
        const target = ctrls[next];
        if (!target) return;
        ctrls.forEach((x, xi) => x.setAttribute("tabindex", xi === next ? "0" : "-1"));
        target.focus({ preventScroll: true });
        if (autoActivate && target.tagName === "BUTTON" && target !== c) target.click();
      });
    });
  };
  const extractFnMenuBlock = (startIdx) => {
    const headLine = lines[startIdx];
    if (!headLine || !("head" in headLine)) return null;
    const base = headingBaseOf(headLine);
    const panel = uiPanels.find((p) => p.kind === "fn_menu" && Array.isArray(p.fn_groups) && p.fn_groups.length && panelMatchesHeading(p, headLine.head, base));
    if (!panel) return null;
    const panelKeys = new Set();
    for (const fg of panel.fn_groups) {
      for (const k of [...(fg.upper || []), ...(fg.lower || [])]) {
        if (k) panelKeys.add(k);
      }
    }
    let endIdx = endOfHeading(startIdx);
    const spanKeys = spanKeysOf(startIdx, endIdx);
    if (![...spanKeys].some((k) => panelKeys.has(k))) return null;
    let coalesced = 1;
    while (endIdx < lines.length && "head" in lines[endIdx] && lines[endIdx].depth === headLine.depth) {
      if (headingBaseOf(lines[endIdx]).toLowerCase() !== base.toLowerCase()) break;
      const nextEnd = endOfHeading(endIdx);
      const nextKeys = spanKeysOf(endIdx, nextEnd);
      if (![...nextKeys].some((k) => panelKeys.has(k))) break;
      coalesced += 1;
      for (const k of nextKeys) spanKeys.add(k);
      endIdx = nextEnd;
    }
    const usedKeys = new Set();
    const fnGroups = [];
    for (const fg of panel.fn_groups) {
      const upper = (fg.upper || []).slice(0, 6).map((k) => {
        if (k && spanKeys.has(k) && byKey.has(k)) { usedKeys.add(k); return byKey.get(k); }
        return null;
      });
      const lower = (fg.lower || []).slice(0, 6).map((k) => {
        if (k && spanKeys.has(k) && byKey.has(k)) { usedKeys.add(k); return byKey.get(k); }
        return null;
      });
      if (upper.some(Boolean) || lower.some(Boolean)) {
        fnGroups.push({
          prefix: fg.label,
          label: fg.short_label || fg.label,
          upper,
          lower,
        });
      }
    }
    if (!fnGroups.length) return null;
    const extraLines = lines.slice(startIdx + 1, endIdx).filter((m) => {
      if ("key" in m) return !hiddenInternal(m.key) && !usedKeys.has(m.key);
      return "no_record" in m || "screen" in m || "head" in m;
    });
    const headLabel = panel.display_label || ((coalesced > 1 || (fnGroups.length >= 2 && base && headLine.head !== base)) ? base : null);
    return { endIdx, fnGroups, extraLines, headLabel };
  };
  const drawFnMenuGrid = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    const block = extractFnMenuBlock(startIdx);
    if (!block) return null;
    const { endIdx, fnGroups, extraLines, headLabel } = block;
    const stateKey = rowFoldKey(where, g.name, headLine);
    let activeIdx = xp.fnTab.get(stateKey) || 0;
    if (xp.reveal) {
      const hitIdx = fnGroups.findIndex((fg) => fg.upper.concat(fg.lower).some((r) => r && r.key === xp.reveal));
      if (hitIdx >= 0) {
        activeIdx = hitIdx;
        xp.fnTab.set(stateKey, activeIdx);
        xp.rowFolds.delete(stateKey);
      }
    }
    if (activeIdx >= fnGroups.length) activeIdx = 0;

    const wrap = el("div", { class: "fn-grid-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } });
    const gridEl = el("div", { class: "fn-grid" });
    const renderGrid = (gi) => {
      activeIdx = gi;
      xp.fnTab.set(stateKey, gi);
      if (tabBar) {
        [...tabBar.querySelectorAll("button.sel")].forEach((b, bi) => {
          b.classList.toggle("on", bi === gi);
          b.setAttribute("tabindex", bi === gi ? "0" : "-1");
        });
      }
      const grp = fnGroups[gi];
      const tiles = [];
      [["U", grp.upper, 0], ["L", grp.lower, 1]].forEach(([tag, slots, rIdx]) => {
        slots.forEach((r, si) => {
          const slotTag = `${tag}${si + 1}`;
          if (!r) {
            tiles.push(el("div", { class: "fn-tile empty" }, el("span", { class: "fn-tag" }, slotTag), el("span", { class: "fn-val weak" }, "—")));
            return;
          }
          const makeTile = (curRow) => {
            const tile = el("button", {
              class: "fn-tile" + (curRow.changed ? " changed" : "") + (curRow.key === xp.reveal ? " focus" : ""),
              type: "button",
              "data-key": curRow.key,
              "data-nav-stop": "cell",
              "data-nav-id": `fn:${curRow.key}`,
              "data-row": String(rIdx),
              "data-slot": String(si),
              title: `${curRow.name}\nCurrent: ${curRow.label}\nClick to choose function`,
              onclick: () => openRowChoiceOrPicker(curRow, tile),
            },
              el("span", { class: "fn-tag" }, slotTag + (curRow.changed ? plain(" ✏") : "")),
              el("span", { class: "fn-val" }, curRow.label || "—"));
            tile._row = curRow;
            tile._patchRow = (fresh) => {
              tile._row = fresh;
              tile.classList.toggle("changed", !!fresh.changed);
              tile.querySelector(".fn-tag").textContent = slotTag + (fresh.changed ? plain(" ✏") : "");
              tile.querySelector(".fn-val").textContent = fresh.label || "—";
              tile.title = `${fresh.name}\nCurrent: ${fresh.label}\nClick to choose function`;
            };
            return tile;
          };
          tiles.push(makeTile(r));
        });
      });
      gridEl.replaceChildren(...tiles);
      const btns = [...gridEl.querySelectorAll("button.fn-tile")];
      if (btns.length) {
        let initBtn = btns.findIndex((b) => b.classList.contains("focus"));
        if (initBtn < 0) initBtn = 0;
        btns.forEach((b, bi) => {
          b.setAttribute("tabindex", bi === initBtn ? "0" : "-1");
          b.addEventListener("keydown", (e) => {
            const cur = btns.indexOf(b);
            const curRow = Number(b.dataset.row);
            const curSlot = Number(b.dataset.slot);
            let target = null;
            if (e.key === "ArrowRight") target = btns[Math.min(btns.length - 1, cur + 1)];
            else if (e.key === "ArrowLeft") {
              if (curSlot === 0 && (b.closest("#detail") || b.closest("#central"))) {
                return;
              }
              target = cur > 0 && Number(btns[cur - 1].dataset.row) === curRow ? btns[cur - 1] : null;
              if (!target) return;
            }
            else if (e.key === "Home") target = btns[0];
            else if (e.key === "End") target = btns[btns.length - 1];
            else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              const wantRow = e.key === "ArrowDown" ? 1 : 0;
              if (curRow !== wantRow) {
                const rowBtns = btns.filter((x) => Number(x.dataset.row) === wantRow);
                target = rowBtns.reduce((best, cand) =>
                  !best || Math.abs(Number(cand.dataset.slot) - curSlot) < Math.abs(Number(best.dataset.slot) - curSlot) ? cand : best, null);
              }
              if (!target && typeof webStepFromStop === "function" && webStepFromStop(b, e.key === "ArrowDown" ? 1 : -1)) {
                e.preventDefault();
                e.stopPropagation();
                return;
              }
              if (!target) return;
            } else return;
            e.preventDefault();
            e.stopPropagation();
            if (!target) return;
            btns.forEach((x) => x.setAttribute("tabindex", x === target ? "0" : "-1"));
            target.focus({ preventScroll: true });
          });
        });
      }
    };
    let tabBar = null;
    if (fnGroups.length >= 2) {
      tabBar = el("div", { class: "fn-tabs" },
        el("span", { class: "small weak" }, "Fn set:"),
        ...fnGroups.map((fg, gi) => selButton(gi === activeIdx, fg.label, () => renderGrid(gi))));
      wireRovingStrip(tabBar);
      wrap.append(tabBar);
    }
    wrap.append(gridEl);
    renderGrid(activeIdx);
    return { endIdx, headLabel, summary: { text: fnGroups.length >= 2 ? `${fnGroups.length} sets · 12 slots` : "12 slots", active: false }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };

  const joinOxford = (names) => {
    if (!names.length) return "modes";
    if (names.length === 1) return names[0];
    if (names.length === 2) return `${names[0]} and ${names[1]}`;
    return `${names.slice(0, -1).join(", ")}, and ${names[names.length - 1]}`;
  };
  const SURFACES = ["Rear", "D-Pad", "Top", "Front", "Lens", "Dials"];
  const makePickCell = (r, { followVals = null, followLabel = "", dimmed = false } = {}) => {
    let cur = r;
    const cellBtn = el("button", {
      class: "ck-cell",
      type: "button",
      "data-key": r.key,
      onclick: () => openRowChoiceOrPicker(cur, cellBtn),
    });
    const applyCell = (nr) => {
      cur = nr;
      const sv = String(nr.label != null ? nr.label : nr.value);
      const hint = Array.isArray(followVals) && followVals.includes(nr.value)
        ? (followLabel ? ` (↳ ${followLabel})` : " (↳ primary)")
        : "";
      setText(cellBtn, sv + hint + (nr.changed ? " ✏" : ""));
      cellBtn.title = `${nr.name}: ${sv}${nr.changed ? " (edited)" : ""}${nr.editable ? "" : " (locked)"}`;
      cellBtn.disabled = !nr.editable;
      cellBtn.className = "ck-cell" + (nr.changed ? " changed" : "") + (xp.reveal === nr.key ? " focus" : "") + (dimmed ? " weak" : "");
      cellBtn._row = nr;
    };
    applyCell(r);
    cellBtn._patchRow = applyCell;
    return cellBtn;
  };
  const extractMyDialGrid = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    const base = headingBaseOf(headLine);
    const panel = uiPanels.find((p) => p.kind === "my_dial" && Array.isArray(p.my_dial_sets) && p.my_dial_sets.length && panelMatchesHeading(p, headLine.head, base));
    if (!panel) return null;
    const endIdx = endOfHeading(startIdx);
    const spanKeys = spanKeysOf(startIdx, endIdx);
    const usedKeys = new Set();
    const dialRows = [];
    const sets = panel.my_dial_sets.slice(0, 3);
    sets.forEach((ms, si) => {
      for (const slot of ms.slots || []) {
        if (!spanKeys.has(slot.key)) continue;
        const r = byKey.get(slot.key);
        if (!r) continue;
        usedKeys.add(r.key);
        let existing = dialRows.find((d) => d.dialName.toLowerCase() === String(slot.slot_label || "").toLowerCase());
        if (!existing) { existing = { dialName: slot.slot_label, slots: [null, null, null] }; dialRows.push(existing); }
        if (!existing.slots[si]) existing.slots[si] = r;
      }
    });
    if (!dialRows.length) return null;
    const extraLines = lines.slice(startIdx + 1, endIdx).filter((m) => {
      if ("key" in m) return !hiddenInternal(m.key) && !usedKeys.has(m.key);
      return "no_record" in m || "screen" in m || "head" in m;
    });
    const setLabels = sets.map((s) => s.label);
    return { headLine, headDepth, endIdx, setLabels, dialRows, extraLines };
  };
  const drawMyDialGrid = (startIdx) => {
    const ext = extractMyDialGrid(startIdx);
    if (!ext) return null;
    const { headDepth, endIdx, setLabels, dialRows, extraLines } = ext;
    const hdrs = setLabels.length ? setLabels : ["My Dial 1", "My Dial 2", "My Dial 3"];
    const allMenus = (state && Array.isArray(state.menus)) ? state.menus.map((m) => m.name).filter(Boolean) : [];
    const wrap = el("div", { class: "mydial-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      el("div", { class: "small weak" }, `Temporary dial assignments toggled by a custom key; shared across ${allMenus.length >= 2 ? joinOxford(allMenus) : "modes"}.`),
      el("div", { class: "scrollx" }, el("table", { class: "egrid mydial-tbl" },
        el("thead", {}, el("tr", {}, el("th", {}, "Dial / Wheel"), ...hdrs.map((lbl) => el("th", {}, lbl)))),
        el("tbody", {}, ...dialRows.map((dr) => el("tr", { "data-nav-stop": "row", "data-nav-id": `mydial:${dr.dialName}` },
          el("th", { scope: "row" }, dr.dialName),
          ...dr.slots.slice(0, hdrs.length).map((sl) => el("td", {}, sl ? makePickCell(sl) : el("span", { class: "weak" }, "—")))))))));
    return { endIdx, summary: { text: "Shared across modes", active: false }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const extractDialWheelPanel = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    const base = headingBaseOf(headLine);
    const endIdx = endOfHeading(startIdx);
    const spanKeys = spanKeysOf(startIdx, endIdx);
    let panel = null, bestOverlap = 0;
    for (const p of uiPanels) {
      if (p.kind !== "dial_wheel" || !Array.isArray(p.slots) || !p.slots.length || !panelMatchesHeading(p, headLine.head, base)) continue;
      const ov = p.slots.filter((sl) => (sl.m_key && spanKeys.has(sl.m_key)) || (sl.other_key && spanKeys.has(sl.other_key)) || spanKeys.has(sl.key)).length;
      if (ov > bestOverlap) { bestOverlap = ov; panel = p; }
    }
    if (!panel || !bestOverlap) return null;
    const usedKeys = new Set();
    const dialRows = [];
    for (const sl of panel.slots) {
      const mKey = (sl.m_key && spanKeys.has(sl.m_key)) ? sl.m_key : (sl.key && spanKeys.has(sl.key) ? sl.key : null);
      const oKey = (sl.other_key && spanKeys.has(sl.other_key)) ? sl.other_key : null;
      const mRow = mKey ? byKey.get(mKey) : null;
      const otherRow = oKey ? byKey.get(oKey) : null;
      if (!mRow && !otherRow) continue;
      if (mRow) usedKeys.add(mRow.key);
      if (otherRow) usedKeys.add(otherRow.key);
      dialRows.push({ dialLabel: sl.label, mRow, otherRow });
    }
    if (!dialRows.length) return null;
    const separateRow = (panel.separate_key && spanKeys.has(panel.separate_key)) ? (byKey.get(panel.separate_key) || null) : null;
    if (separateRow) usedKeys.add(separateRow.key);
    const controls = [];
    for (const cs of panel.controls || []) {
      if (!spanKeys.has(cs.key)) continue;
      const r = byKey.get(cs.key);
      if (!r) continue;
      controls.push({ row: r, surface: SURF_LABELS[cs.surface] || "Dials", short: cs.short_label || r.name });
      usedKeys.add(r.key);
    }
    const extraLines = lines.slice(startIdx + 1, endIdx).filter((m) => {
      if ("key" in m) return !hiddenInternal(m.key) && !usedKeys.has(m.key);
      return "no_record" in m || "screen" in m || "head" in m;
    });
    return {
      headLine, headDepth, endIdx, panel, controls, dialRows, separateRow, extraLines,
      hasOtherCol: dialRows.some((d) => !!d.otherRow),
    };
  };
  const drawDialWheelPanel = (startIdx) => {
    const ext = extractDialWheelPanel(startIdx);
    if (!ext) return null;
    const { headLine, headDepth, endIdx, panel, dialRows, separateRow, extraLines, hasOtherCol } = ext;
    const modeLabel = customKeyModeLabel(headLine.head, panel, []);
    const movieMenus = (state && Array.isArray(state.movie_menus)) ? state.movie_menus : [];
    const allMenus = (state && Array.isArray(state.menus)) ? state.menus.map((m) => m.name).filter(Boolean) : [];
    const movieAmp = movieMenus.length ? movieMenus.join(" & ") : modeLabel;
    const movieSlash = movieMenus.length ? movieMenus.join(" / ") : modeLabel;
    const activeMenu = curMenu() || "";
    const activeIsMovie = movieMenus.includes(activeMenu);
    const panelIsMovie = movieMenus.some((mm) => mm.toLowerCase() === modeLabel.toLowerCase());
    const primaryMenu = allMenus.find((m) => !movieMenus.some((mm) => mm.toLowerCase() === m.toLowerCase()))
      || (!panelIsMovie ? modeLabel : "primary");
    const matchesActive = !!activeMenu && (activeIsMovie === panelIsMovie);
    const tabLbl = (typeof view !== "undefined" && view && view.tab) ? view.tab : "This tab";
    const summaryText = panelIsMovie
      ? (matchesActive ? `${movieAmp} (Active menu mode)` : movieAmp)
      : (activeIsMovie
        ? (movieMenus.length ? `${primaryMenu} only (${tabLbl} lists both ${primaryMenu} & ${movieMenus[0]})` : `${primaryMenu} only (${tabLbl} lists all modes)`)
        : primaryMenu);
    const headControls = [el("span", { class: "mode-badge" + (matchesActive ? " on" : "") }, panelIsMovie ? movieAmp : primaryMenu)];
    let separated = true;
    if (separateRow && typeof panel.separate_on_value === "number" && typeof panel.separate_off_value === "number") {
      const [onV, offV] = [panel.separate_on_value, panel.separate_off_value];
      {
        separated = separateRow.value === onV;
        const box = el("input", {
          type: "checkbox",
          disabled: !separateRow.editable,
          "aria-label": separateRow.name,
          onchange: () => setSetting(separateRow, { value: box.checked ? onV : offV }),
        });
        box.checked = separated;
        const sepLbl = separateRow.row_leaf || separateRow.display_name || separateRow.name;
        headControls.push(el("label", {
          class: "check" + (separateRow.changed ? " edit" : ""),
          title: "When checked, dials can be customized differently across primary and secondary modes.",
        }, box, (separateRow.changed ? " ✏ " : " ") + sepLbl));
        if (!separated) headControls.push(el("span", { class: "small weak" }, "(Unchecked: Other modes follow primary mode)"));
      }
    }
    const followVals = (panelIsMovie && Array.isArray(panel.follow_custom_values) && panel.follow_custom_values.length)
      ? panel.follow_custom_values
      : null;
    const wrap = el("div", { class: "dial-wheel-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      el("div", { class: "dial-wheel-head", ...(separateRow ? { "data-nav-stop": "row", "data-nav-id": `dialsep:${separateRow.key}` } : {}) }, ...headControls),
      followVals ? el("div", { class: "small weak" }, "Inherited dial slots follow your primary mode's dial assignment until customized here.") : null,
      el("div", { class: "scrollx" }, el("table", { class: "egrid dial-wheel-tbl" },
        el("thead", {}, el("tr", {},
          el("th", {}, "Dial / Wheel"),
          el("th", {}, hasOtherCol ? (panelIsMovie ? `${movieSlash} M` : "M Mode") : (panelIsMovie ? `${movieSlash} Dial` : "Assigned Function")),
          hasOtherCol ? el("th", {}, "Other Modes (P / A / S)") : null)),
        el("tbody", {}, ...dialRows.map((dr) => el("tr", { "data-nav-stop": "row", "data-nav-id": `dial:${modeLabel}:${dr.dialLabel}` },
          el("th", { scope: "row" }, dr.dialLabel),
          el("td", {}, dr.mRow ? makePickCell(dr.mRow, { followVals, followLabel: primaryMenu }) : el("span", { class: "weak" }, "—")),
          hasOtherCol ? el("td", {}, dr.otherRow ? makePickCell(dr.otherRow, { followVals, followLabel: primaryMenu, dimmed: !separated }) : el("span", { class: "weak" }, "—")) : null))))));
    return { endIdx, summary: { text: summaryText, active: matchesActive }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const drawPresetFocusZoom = (startIdx) => {
    const headLine = lines[startIdx];
    const pfzPanel = findUiPanel("preset_focus_zoom", String(headLine.head || "").trim());
    if (!pfzPanel) return null;
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    let primary = null;
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) continue;
      const r = byKey.get(m.key);
      if (r && Array.isArray(r.preset_slots) && r.preset_slots.length) { primary = r; break; }
    }
    if (!primary) return null;
    const slots = primary.preset_slots;
    const regCount = slots.filter((sl) => sl.registered).length;
    const summaryText = regCount === 0 ? "None registered" : `${regCount} of ${slots.length} registered`;
    const wrap = el("div", { class: "pfz-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      el("div", { class: "small weak" }, "Lens focus/zoom presets stored on the camera body (read-only in settings files)."),
      el("div", { class: "scrollx" }, el("table", { class: "egrid preset-tbl" },
        el("thead", {}, el("tr", {}, ...["Slot", "Status", "Lens", "Serial", "Focal length", "Focus pos.", "Zoom pos."].map((h) => el("th", {}, h)))),
        el("tbody", {}, ...slots.map((sl) => el("tr", { "data-nav-stop": "row", "data-nav-id": `pfz:${sl.slot}` },
          el("td", {}, el("strong", {}, `Preset ${sl.slot}`)),
          el("td", { class: sl.registered ? "strong" : "weak" }, sl.status),
          el("td", {}, sl.lens),
          el("td", {}, sl.serial),
          el("td", {}, sl.focal_length),
          el("td", {}, sl.focus_pos),
          el("td", {}, sl.zoom_pos)))))));
    return { endIdx, summary: { text: summaryText, active: regCount > 0 }, nodes: [wrap] };
  };
  const stripRawLabel = (lbl) => String(lbl || "").replace(/\s+\[-?\d+\]$/, "").trim();
  const makeStarBar = (starItems, dimmed = false, disabledOverride = false) => el("div", { class: "star-bar" },
    ...starItems.map((it) => {
      const r = it.row;
      const active = r.value === it.onVal;
      const btn = el("button", {
        type: "button",
        class: "small star-pill" + (active ? " on" : "") + (dimmed ? " dim" : "") + (r.changed ? " changed" : ""),
        disabled: !r.editable || disabledOverride,
        "aria-pressed": String(active),
        title: (!r.editable && r.locked) ? r.locked : ((typeof settingHoverHelp === "function" ? settingHoverHelp(r) : r.help) || r.name),
        "data-key": r.key,
        onclick: () => setSetting(r, { value: active ? it.offVal : it.onVal }),
      }, plain((active ? "✔ " : "") + it.tag + (r.changed ? " ✏" : "")));
      return btn;
    }));
  const drawStarRatingBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const head = String(headLine.head || "").trim();
    const srPanel = findUiPanel("star_rating", head);
    if (!srPanel || !Array.isArray(srPanel.slots) || !srPanel.slots.length) return null;
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const slotByKey = new Map(srPanel.slots.map((sl) => [sl.key, sl]));
    const items = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      const sl = r && slotByKey.get(r.key);
      if (!sl || typeof sl.on_value !== "number" || typeof sl.off_value !== "number") { extraLines.push(m); continue; }
      items.push({ row: r, tag: sl.tag || "", onVal: sl.on_value, offVal: sl.off_value });
    }
    if (!items.length) return null;
    const onCnt = items.filter((it) => it.row.value === it.onVal).length;
    const starBar = makeStarBar(items, false);
    starBar.setAttribute("data-nav-stop", "row");
    starBar.setAttribute("data-nav-id", `stars:${head}`);
    const barTitle = srPanel.caption || srPanel.display_label || null;
    const wrap = el("div", { class: "star-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      barTitle ? el("div", { class: "fal-cap" }, barTitle) : null,
      starBar);
    return { endIdx, summary: { text: `${onCnt} of ${items.length} active`, active: onCnt > 0 }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const makeCheckboxEl = (r, labelTxt, onVal, offVal, lockTitle = null, disabledOverride = false) => {
    const checked = r.value === onVal;
    const lockLast = checked && !!lockTitle;
    const box = el("input", {
      type: "checkbox",
      disabled: !r.editable || disabledOverride || lockLast,
      "aria-label": r.name,
      onchange: () => setSetting(r, { value: box.checked ? onVal : offVal }),
    });
    box.checked = checked;
    return el("div", { class: "fal-item" + (r.changed ? " changed" : ""), "data-key": r.key },
      el("label", { class: "check", title: lockLast ? lockTitle : ((!r.editable && r.locked) ? r.locked : ((typeof settingHoverHelp === "function" ? settingHoverHelp(r) : r.help) || r.name)) }, box, " " + labelTxt + (r.changed ? " ✏" : "")),
      r.changed ? el("button", { class: "small", type: "button", title: "Revert", onclick: () => act("revert", { target: rowTarget(r), key: r.key }) }, "↺") : null);
  };
  const drawChecklistBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const head = String(headLine.head || "").trim();
    const headDepth = headLine.depth;
    let endIdx = endOfHeading(startIdx);
    const panel = uiPanels.find((p) => p.kind === "checklist" && Array.isArray(p.heading) && p.heading[p.heading.length - 1] === head && (p.heading.length < 2 || (Array.isArray(headLine.path) && headLine.path[0] === p.heading[0])));
    if (!panel || !Array.isArray(panel.slots) || !panel.slots.length) return null;
    let caption = panel.caption || null;
    if (panel.leading_only || (Array.isArray(panel.heading) && panel.heading.length >= 2)) {
      let j = startIdx + 1;
      while (j < endIdx && "key" in lines[j] && lines[j].depth > headDepth) j += 1;
      endIdx = j;
    }
    const slotByKey = new Map(panel.slots.map((sl) => [sl.key, sl]));
    const items = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      const sl = r && slotByKey.get(r.key);
      if (!sl || typeof sl.on_value !== "number" || typeof sl.off_value !== "number") { extraLines.push(m); continue; }
      items.push({ row: r, short: sl.label || r.name, onVal: sl.on_value, offVal: sl.off_value });
    }
    if (items.length < 2) return null;
    const summaryWord = panel.summary_word || "enabled";
    const onCnt = items.filter((it) => it.row.value === it.onVal).length;
    const chkNodes = items.map((it) => {
      const node = makeCheckboxEl(it.row, it.short, it.onVal, it.offVal);
      node.setAttribute("data-nav-stop", "row");
      node.setAttribute("data-nav-id", `chk:${it.row.key}`);
      return node;
    });
    const wrap = el("div", { class: "fal-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      caption ? el("div", { class: "small weak" }, caption) : null,
      el("div", { class: "fal-grid" }, ...chkNodes));
    return { endIdx, summary: { text: `${onCnt} of ${items.length} ${summaryWord}`, active: false }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const compactSelect = (r, disabled = false, muted = false) => {
    const lockTitle = r.locked ? (typeof r.locked === "string" ? r.locked : (r.locked.why || r.locked.text || "")) : "";
    if (r.kind === "choice" && Array.isArray(r.options) && r.options.length >= 2) {
      const sel = el("select", { disabled: !r.editable || disabled, title: (!r.editable && lockTitle) ? lockTitle : undefined, "aria-label": r.name, "data-key": r.key, onchange: () => setSetting(r, { value: Number(sel.value) }) },
        ...optionList(r, r.options));
      sel.value = String(r.value);
      return el("span", { class: "pfc-ctl" + (disabled || muted ? " dim" : ""), title: (!r.editable && lockTitle) ? lockTitle : undefined },
        el("span", { class: "combo narrow" + (r.editable && !disabled ? "" : " off") }, sel),
        r.changed ? el("button", { class: "small", type: "button", title: "Revert", onclick: () => act("revert", { target: rowTarget(r), key: r.key }) }, "↺") : null);
    }
    return el("span", { class: "small weak", title: (!r.editable && lockTitle) ? lockTitle : undefined }, r.label || "—");
  };
  const drawDispScreenBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const pathArr = Array.isArray(headLine.path) ? headLine.path : [];
    const dispPanel = uiPanels.find((p) => p.kind === "disp_cycle" && Array.isArray(p.heading) && p.heading.length === pathArr.length && p.heading.every((h, idx) => h === pathArr[idx]));
    if (!dispPanel || !Array.isArray(dispPanel.slots) || !dispPanel.slots.length) return null;
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const consumedKeys = new Set(Array.isArray(dispPanel.keys) ? dispPanel.keys : []);
    for (const sl of dispPanel.slots) {
      consumedKeys.add(sl.key);
      if (sl.timeout_key) consumedKeys.add(sl.timeout_key);
      for (const st of sl.sub_toggles || []) consumedKeys.add(st.key);
    }
    const rowByKey = new Map();
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      if (consumedKeys.has(m.key) && byKey.has(m.key)) rowByKey.set(m.key, byKey.get(m.key));
      else extraLines.push(m);
    }
    const activeSelectors = (dispPanel.keys || []).map((k) => rowByKey.get(k)).filter(Boolean);
    const entries = [];
    const scopesSeen = new Set();
    for (const sl of dispPanel.slots) {
      const r = rowByKey.get(sl.key);
      if (!r || typeof sl.on_value !== "number" || typeof sl.off_value !== "number") continue;
      const scope = sl.tag || "Generic";
      scopesSeen.add(scope);
      const timeoutRow = sl.timeout_key ? (rowByKey.get(sl.timeout_key) || null) : null;
      const customToggles = (sl.sub_toggles || []).map((st) => {
        const sr = rowByKey.get(st.key);
        return sr ? { row: sr, part: st.label, pair: [st.on_value, st.off_value] } : null;
      }).filter(Boolean);
      entries.push({ row: r, scope, label: sl.label || r.name, pair: [sl.on_value, sl.off_value], timeoutRow, customToggles });
    }
    if (!entries.length) return null;
    const multiScope = scopesSeen.size > 1;
    const scopeOnCnt = new Map();
    for (const e of entries) if (e.row.value === e.pair[0]) scopeOnCnt.set(e.scope, (scopeOnCnt.get(e.scope) || 0) + 1);
    const guardMsg = "At least one DISP screen must remain enabled on the camera";
    const onCnt = entries.filter((e) => e.row.value === e.pair[0]).length;
    const tbl = el("table", { class: "egrid disp-tbl" }, el("tbody", {}, ...entries.map((e) => {
      const isChecked = e.row.value === e.pair[0];
      const lockLast = (scopeOnCnt.get(e.scope) || 0) <= 1 ? guardMsg : null;
      const right = el("div", { class: "disp-extras" + (isChecked ? "" : " dim") },
        e.timeoutRow ? compactSelect(e.timeoutRow, !isChecked, !isChecked) : null,
        ...e.customToggles.map((ct) => makeCheckboxEl(ct.row, ct.part, ct.pair[0], ct.pair[1], null, !isChecked)));
      return el("tr", { "data-nav-stop": "row", "data-nav-id": `disp:${e.row.key}` },
        el("td", {}, makeCheckboxEl(e.row, e.label, e.pair[0], e.pair[1], lockLast, false)),
        el("td", {}, (e.timeoutRow || e.customToggles.length) ? right : ""));
    })));
    const wrap = el("div", { class: "disp-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      ...activeSelectors.map((s) => el("div", { class: "disp-act", "data-nav-stop": "row", "data-nav-id": `dispact:${s.key}` }, el("span", { class: "small strong" }, multiScope ? s.name : "Active screen:"), compactSelect(s, false))),
      el("div", { class: "scrollx" }, tbl));
    return { endIdx, summary: { text: `${onCnt} of ${entries.length} screens`, active: false }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const drawPlaybackFilterBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    const head = String(headLine.head || "").trim();
    const pfcPanel = findUiPanel("playback_filter", head);
    if (!pfcPanel || !Array.isArray(pfcPanel.slots) || !pfcPanel.slots.length) return null;
    const endIdx = endOfHeading(startIdx);
    const slotByKey = new Map(pfcPanel.slots.map((sl) => [sl.key, sl]));
    const internalFlags = [], extraRows = [], critMap = new Map();
    const getCrit = (grpLbl) => {
      if (!critMap.has(grpLbl)) {
        critMap.set(grpLbl, { key: grpLbl.toLowerCase().replace(/[^a-z0-9]+/g, "_"), label: grpLbl, enable: null, valRows: [], arr: null, stars: [] });
      }
      return critMap.get(grpLbl);
    };
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) continue;
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (!r) continue;
      const sl = slotByKey.get(r.key);
      if (!sl) { extraRows.push(r); continue; }
      const role = sl.role || "";
      if (role === "internal") { internalFlags.push(r); continue; }
      if (!sl.group) { extraRows.push(r); continue; }
      const crit = getCrit(sl.group);
      if (role === "enable") {
        if (typeof sl.on_value === "number" && typeof sl.off_value === "number" && !crit.enable) {
          crit.enable = { row: r, pair: [sl.on_value, sl.off_value] };
        }
      } else if (role === "star") {
        if (typeof sl.on_value === "number" && typeof sl.off_value === "number") {
          const tag = sl.tag || "";
          if (!crit.stars.some((it) => it.tag === tag)) {
            crit.stars.push({ row: r, tag, onVal: sl.on_value, offVal: sl.off_value });
          }
        }
      } else if (role === "card_array") {
        if (!crit.arr) crit.arr = r;
      } else {
        crit.valRows.push(r);
      }
    }
    const criteria = [...critMap.values()].filter((c) => c.enable || c.valRows.length || c.arr || c.stars.length);
    if (!criteria.length) return null;
    const activeCnt = criteria.filter((c) => c.enable && c.enable.row.value === c.enable.pair[0]).length;
    const trs = criteria.map((c) => {
      const en = c.enable;
      const enabledCrit = en ? (en.row.value === en.pair[0]) : true;
      const left = en ? makeCheckboxEl(en.row, c.label, en.pair[0], en.pair[1]) : el("span", {}, c.label);
      let right = "";
      if (c.stars.length) right = makeStarBar(c.stars, !enabledCrit, !enabledCrit);
      else if (c.valRows.length) right = el("div", { class: "pfc-ctl" + (enabledCrit ? "" : " dim") }, ...c.valRows.map((vr) => compactSelect(vr, !enabledCrit, !enabledCrit)));
      else if (c.arr) right = el("span", { class: "small weak", "data-key": c.arr.key, title: "Camera-selected card dates/folders" }, "Selected on camera card");
      return el("tr", { "data-nav-stop": "row", "data-nav-id": `pfc:${c.key}` }, el("td", {}, left), el("td", {}, right));
    });
    const shownFlags = showHidden ? [...internalFlags, ...extraRows] : [...internalFlags, ...extraRows].filter((r) => r.changed);
    const flagsTitle = showHidden ? `Hidden / internal filter records (${shownFlags.length})` : `Additional edited filter records (${shownFlags.length})`;
    const wrap = el("div", { class: "pfc-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      el("div", { class: "scrollx" }, el("table", { class: "egrid pfc-tbl" }, el("tbody", {}, ...trs))),
      shownFlags.length ? el("details", { class: "hold-extra" },
        el("summary", { class: "small weak" }, flagsTitle),
        el("div", { class: "grid" }, ...shownFlags.map((r) => drawRow({ ...r, depth: headDepth + 1 })))) : null);
    return { endIdx, summary: { text: activeCnt ? `${activeCnt} active` : "No filters active", active: activeCnt > 0 }, nodes: [wrap] };
  };
  const parseNominalFps = (label) => {
    const core = stripRawLabel(label).toLowerCase().replace(/24 00p/g, "24.00p");
    if (!core || core === "-" || core === "—") return null;
    const m = /^([0-9]+(?:\.[0-9]+)?)\s*(?:fps|p)$/.exec(core);
    if (!m) return null;
    const raw = Number(m[1]);
    if (!(raw > 0)) return null;
    if (Math.abs(raw - 23.98) < 0.05) return 24;
    if (Math.abs(raw - 29.97) < 0.05) return 30;
    if (Math.abs(raw - 59.94) < 0.05) return 60;
    if (Math.abs(raw - 119.88) < 0.1) return 120;
    return raw;
  };
  const fmtFactor = (v) => {
    if (Math.abs(v - Math.round(v)) < 1e-3) return String(Math.round(v));
    if (Math.abs(v * 10 - Math.round(v * 10)) < 1e-3) return v.toFixed(1);
    return v.toFixed(2);
  };
  const sqSpeedSummary = (capLbl, recLbl) => {
    const cap = parseNominalFps(capLbl);
    const rec = parseNominalFps(recLbl);
    if (cap === null || rec === null) return null;
    const capClean = stripRawLabel(capLbl);
    const recClean = stripRawLabel(recLbl);
    if (cap > rec + 1e-4) return `${capClean} → ${recClean} · ${fmtFactor(cap / rec)}× slower (${(rec / cap).toFixed(2)}×)`;
    if (rec > cap + 1e-4) return `${capClean} → ${recClean} · ${fmtFactor(rec / cap)}× faster`;
    return `${capClean} → ${recClean} · 1× speed (no audio)`;
  };
  const timelapseSpeedSummary = (ivLbl, recLbl) => {
    const ivClean = stripRawLabel(ivLbl);
    const m = /^([0-9]+(?:\.[0-9]+)?)\s*s$/i.exec(ivClean);
    const rec = parseNominalFps(recLbl);
    if (!m || rec === null) return null;
    const secs = Number(m[1]);
    if (!(secs > 0)) return null;
    return `${ivClean} interval · ${stripRawLabel(recLbl)} · ${fmtFactor(secs * rec)}× faster`;
  };
  const iqSpec = ui.image_quality || null;
  const iqHeading = (iqSpec && iqSpec.heading) || null;
  const rmHeading = (iqSpec && iqSpec.rec_media_heading) || null;
  const iqRowInfo = (r) => {
    if (!r || !iqSpec || !Array.isArray(iqSpec.rows)) return null;
    for (const row of iqSpec.rows) {
      if (row.standard_key === r.key) return { prefix: row.label, col: "std", row };
      if (row.slot1_key === r.key) return { prefix: row.label, col: "s1", row };
      if (row.slot2_key === r.key) return { prefix: row.label, col: "s2", row };
    }
    return null;
  };
  const iqFmtSpec = (iqSpec && Array.isArray(iqSpec.rows))
    ? (iqSpec.rows.find((r) => (Array.isArray(r.raw_values) && r.raw_values.length) || (Array.isArray(r.jh_values) && r.jh_values.length)) || iqSpec.rows[0] || null)
    : null;
  const isRmSortActive = (r) => {
    if (!r) return false;
    if (iqSpec && typeof iqSpec.sort_value === "number" && r.key === iqSpec.rec_media_still_key) return r.value === iqSpec.sort_value;
    return /^Sort\s+/i.test(stripRawLabel(r.label || ""));
  };
  const buildImageQualityCard = (matrixRows, extraLines, endIdx, headDepth, fk, hasDualSlots) => {
    const rmRow = hasDualSlots
      ? (g.recording_media
        || (iqSpec && iqSpec.rec_media_still_key && (g.rows || []).find((r) => r.key === iqSpec.rec_media_still_key))
        || null)
      : null;
    const jhRow = (iqSpec && iqSpec.jh_switch_key && (g.rows || []).find((r) => r.key === iqSpec.jh_switch_key)) || null;
    const rmLabel = rmRow ? stripRawLabel(rmRow.label) : "";
    const isSort = hasDualSlots && isRmSortActive(rmRow);
    const isHeif = (jhRow && iqSpec && Array.isArray(iqSpec.jh_heif_values) && iqSpec.jh_heif_values.length)
      ? iqSpec.jh_heif_values.includes(jhRow.value)
      : null;

    let showAll = xp.iqAll.has(fk);
    const separateJh = !!(iqSpec && Array.isArray(iqSpec.rows) && iqSpec.rows.some((r) => r.gate === "jpeg") && iqSpec.rows.some((r) => r.gate === "heif"));
    const visRows = matrixRows.filter((r) => {
      if (showAll || !separateJh) return true;
      if ([r.std, r.s1, r.s2].some((x) => x && x.changed)) return true;
      if (isHeif === true && r.gate === "jpeg") return false;
      if (isHeif === false && r.gate === "heif") return false;
      return true;
    });

    const gateFor = (r, isSlot) => {
      if (!r || !iqFmtSpec) return { raw: true, jh: true };
      const hasSlot = isSlot && ((Array.isArray(iqFmtSpec.slot_raw_values) && iqFmtSpec.slot_raw_values.length) || (Array.isArray(iqFmtSpec.slot_jh_values) && iqFmtSpec.slot_jh_values.length));
      const rawVals = hasSlot
        ? (Array.isArray(iqFmtSpec.slot_raw_values) ? iqFmtSpec.slot_raw_values : [])
        : (Array.isArray(iqFmtSpec.raw_values) ? iqFmtSpec.raw_values : []);
      const jhVals = hasSlot
        ? (Array.isArray(iqFmtSpec.slot_jh_values) ? iqFmtSpec.slot_jh_values : [])
        : (Array.isArray(iqFmtSpec.jh_values) ? iqFmtSpec.jh_values : []);
      if (!rawVals.length && !jhVals.length) return { raw: true, jh: true };
      return { raw: rawVals.includes(r.value), jh: jhVals.includes(r.value) };
    };
    const fmtRow = (iqFmtSpec && matrixRows.find((r) => r.label === iqFmtSpec.label)) || matrixRows[0];
    const gStd = gateFor(fmtRow && fmtRow.std, false), gS1 = gateFor(fmtRow && fmtRow.s1, true), gS2 = gateFor(fmtRow && fmtRow.s2, true);
    const rmOptLbl = (val) => {
      if (typeof val !== "number" || !rmRow || !Array.isArray(rmRow.options)) return "";
      const hit = rmRow.options.find((o) => Array.isArray(o) && o[0] === val);
      return hit && hit[1] ? stripRawLabel(String(hit[1])) : "";
    };
    const stdLbl = (iqSpec && iqSpec.standard_label) || "Primary";
    const s1Lbl = (iqSpec && iqSpec.slot1_label) || rmOptLbl(iqSpec && iqSpec.slot1_value) || "1";
    const s2Lbl = (iqSpec && iqSpec.slot2_label) || rmOptLbl(iqSpec && iqSpec.slot2_value) || "2";
    const simLbl = (iqSpec && iqSpec.simult_label) || rmOptLbl(iqSpec && iqSpec.simult_value) || `${s1Lbl} & ${s2Lbl}`;
    const jpegLbl = (iqSpec && iqSpec.jpeg_label) || "Format A";
    const heifLbl = (iqSpec && iqSpec.heif_label) || "Format B";
    const nonSortHeader = (all) => {
      if (all) return stdLbl;
      if (rmRow && iqSpec) {
        if (rmRow.value === iqSpec.slot1_value) return s1Lbl;
        if (rmRow.value === iqSpec.slot2_value) return s2Lbl;
        if (rmRow.value === iqSpec.simult_value) return simLbl;
      }
      if (rmLabel && (rmLabel === s1Lbl || rmLabel === s2Lbl)) return rmLabel;
      return "Value";
    };
    const cols = !hasDualSlots
      ? [["std", "Value", gStd]]
      : showAll
        ? [["std", nonSortHeader(true), gStd], ["s1", s1Lbl, gS1], ["s2", s2Lbl, gS2]]
        : isSort
          ? [["s1", s1Lbl, gS1], ["s2", s2Lbl, gS2]]
          : [["std", nonSortHeader(false), gStd]];

    const showToggle = hasDualSlots || (separateJh && isHeif !== null);
    let rmDetailBox = null;
    let rmLabelNode = null;
    let rmSelectNode = null;
    if (rmRow) {
      const rmLines = typeof rowDetail === "function" ? rowDetail(rmRow) : [];
      const rmTitle = typeof settingHoverHelp === "function" ? settingHoverHelp(rmRow) : rmRow.name;
      const pickRmDetail = (fromEl) => {
        if (fromEl && fromEl.closest && fromEl.closest("#detail .d-custom-panel")) return false;
        if (typeof isWebDetailActive === "function" && isWebDetailActive() && typeof selectWebDetailRow === "function") {
          selectWebDetailRow(null, rmRow);
          return true;
        }
        return false;
      };
      if (rmLines.length) {
        rmDetailBox = el("div", { class: "detail", hidden: !xp.detail.has(rmRow.key) }, ...rmLines);
        rmLabelNode = el("span", { class: "name dt small" + (xp.detail.has(rmRow.key) ? " open" : ""), title: rmTitle || "Click for details about Recording Media options" }, "Recording Media:");
        rmLabelNode.setAttribute("aria-expanded", String(xp.detail.has(rmRow.key)));
        pressable(rmLabelNode, () => {
          if (pickRmDetail(rmLabelNode)) return;
          const on = !xp.detail.has(rmRow.key);
          if (on) xp.detail.add(rmRow.key); else xp.detail.delete(rmRow.key);
          rmDetailBox.hidden = !on;
          rmLabelNode.classList.toggle("open", on);
          rmLabelNode.setAttribute("aria-expanded", String(on));
        });
      } else {
        rmLabelNode = el("span", { class: "small weak", title: rmTitle || undefined }, "Recording Media:");
      }
      rmSelectNode = compactSelect(rmRow, false);
      const selEl = rmSelectNode.querySelector && rmSelectNode.querySelector("select");
      if (selEl) {
        selEl.addEventListener("focus", () => { pickRmDetail(selEl); });
        selEl.addEventListener("click", () => { pickRmDetail(selEl); });
      }
    }
    const topBarKids = [
      rmRow ? el("span", { class: "iq-rm" }, rmLabelNode, rmSelectNode) : null,
      isHeif !== null ? el("span", { class: "mode-badge" }, `Format: ${isHeif ? heifLbl : jpegLbl}`) : null,
      showToggle ? el("label", { class: "check small" },
        el("input", { type: "checkbox", checked: showAll, onchange: (e) => { if (e.target.checked) xp.iqAll.add(fk); else xp.iqAll.delete(fk); redraw(); } }),
        hasDualSlots ? " All columns" : ` Show ${jpegLbl} & ${heifLbl}`) : null,
    ].filter(Boolean);
    const topBar = topBarKids.length ? el("div", { class: "iq-bar", ...((rmRow || showToggle) ? { "data-nav-stop": "row", "data-nav-id": `iqbar:${fk}` } : {}) }, ...topBarKids) : null;
    const tbl = el("table", { class: "egrid iq-tbl" },
      el("thead", {}, el("tr", {}, el("th", {}, "Parameter"), ...cols.map(([, hdr]) => el("th", {}, hdr)))),
      el("tbody", {}, ...visRows.map((mr) => {
        const isRawRow = mr.gate === "raw";
        const isJhRow = mr.gate === "jh" || mr.gate === "jpeg" || mr.gate === "heif";
        const firstR = cols.map(([ck]) => mr[ck]).find(Boolean);
        const presentCols = cols.filter(([ck]) => !!mr[ck]);
        const rowGated = presentCols.length > 0 && presentCols.every(([, , gCol]) => (isRawRow && !gCol.raw) || (isJhRow && !gCol.jh));
        return el("tr", { "data-nav-stop": "row", "data-nav-id": `iq:${mr.label}`, ...(rowGated ? { "data-gated": "1" } : {}) },
          el("th", { title: firstR ? firstR.name : mr.label }, mr.label),
          ...cols.map(([ck, , gCol]) => {
            const cellRow = mr[ck];
            if (!cellRow) return el("td", { class: "weak" }, "—");
            const dim = (isRawRow && !gCol.raw) || (isJhRow && !gCol.jh);
            return el("td", { class: dim ? "iq-dim" : undefined, title: dim ? `${cellRow.name}\nInactive for current File Format` : cellRow.name },
              compactSelect(cellRow, dim, dim));
          }));
      }),
      hasDualSlots && g.rec_media_link
        ? (() => {
            const lnk = g.rec_media_link;
            const lName = lnk.name || "Recording Media";
            const lTip = "Open " + [lnk.open_tab, lnk.open_group, lName].filter(Boolean).join(" › ");
            return el("tr", { "data-nav-stop": "row", "data-nav-id": "iq:rec_media_settings" },
              el("th", {}, lName),
              el("td", { colspan: String(cols.length) },
                el("button", {
                  type: "button",
                  class: "small iq-cross-link",
                  title: lTip,
                  onclick: () => openCrossMenuLink(lnk),
                }, `${lName} ›`)));
          })()
        : null));
    const summaryText = isSort
      ? `Sort · 1: ${(fmtRow && fmtRow.s1 && stripRawLabel(fmtRow.s1.label)) || "—"} · 2: ${(fmtRow && fmtRow.s2 && stripRawLabel(fmtRow.s2.label)) || "—"}`
      : ((fmtRow && fmtRow.std && stripRawLabel(fmtRow.std.label)) || "—");
    const wrap = el("div", { class: "iq-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      topBar, rmDetailBox, el("div", { class: "scrollx" }, tbl));
    return { endIdx, summary: { text: summaryText, active: isSort }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const drawImageQualityBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    if (!iqHeading || String(headLine.head || "").trim() !== iqHeading || headDepth !== 0) return null;
    const endIdx = endOfHeading(startIdx);
    const matrixRows = [];
    const extraLines = [];
    let stdCnt = 0, s1Cnt = 0, s2Cnt = 0;
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) {
        if (!("head" in m)) extraLines.push(m);
        continue;
      }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      const parsed = iqRowInfo(r);
      if (!parsed) { extraLines.push(m); continue; }
      if (parsed.col === "std") stdCnt += 1;
      else if (parsed.col === "s1") s1Cnt += 1;
      else if (parsed.col === "s2") s2Cnt += 1;
      let mr = matrixRows.find((x) => x.label.toLowerCase() === parsed.prefix.toLowerCase());
      if (!mr) { mr = { label: parsed.prefix, gate: parsed.row.gate || "always", std: null, s1: null, s2: null }; matrixRows.push(mr); }
      if (!mr[parsed.col]) mr[parsed.col] = r;
      else extraLines.push(m);
    }
    const hasDualSlots = stdCnt >= 2 && s1Cnt >= 2 && s2Cnt >= 2;
    const isSingleSlot = stdCnt >= 3 && s1Cnt === 0 && s2Cnt === 0;
    if (!hasDualSlots && !isSingleSlot) return null;
    const fk = headLine.fold_id ? rowFoldKey(where, g.name, headLine) : `${g.name}:ImageQualitySettings`;
    return buildImageQualityCard(matrixRows, extraLines, endIdx, headDepth, fk, hasDualSlots);
  };
  const drawFlatSingleSlotIqBlock = (startIdx) => {
    const firstLine = lines[startIdx];
    if (!firstLine || !("key" in firstLine) || (firstLine.depth || 0) !== 0 || hiddenInternal(firstLine.key)) return null;
    if (!iqFmtSpec) return null;
    const firstParsed = iqRowInfo(byKey.get(firstLine.key));
    if (!firstParsed || firstParsed.col !== "std" || firstParsed.prefix !== iqFmtSpec.label) return null;
    const matrixRows = [];
    let endIdx = startIdx;
    while (endIdx < lines.length) {
      const m = lines[endIdx];
      if (!("key" in m) || (m.depth || 0) !== 0) break;
      if (hiddenInternal(m.key)) { endIdx += 1; continue; }
      const r = byKey.get(m.key);
      const parsed = iqRowInfo(r);
      if (!parsed || parsed.col !== "std") break;
      if (parsed.prefix === iqFmtSpec.label && matrixRows.some((x) => x.label === iqFmtSpec.label)) break;
      if (!matrixRows.some((x) => x.label.toLowerCase() === parsed.prefix.toLowerCase())) {
        matrixRows.push({ label: parsed.prefix, gate: parsed.row.gate || "always", std: r, s1: null, s2: null });
      }
      endIdx += 1;
    }
    if (matrixRows.length < 3) return null;
    const makeCustomMdRow = (headLine, label, summary, nodes, changed, foldKey) => {
      const sumText = (summary && summary.text) ? summary.text : "Configure";
      const row = el("div", {
        class: "row custom-md-row" + (changed ? " changed" : ""),
        "data-depth": String(headLine.depth || 0),
        "data-md-key": foldKey,
        tabindex: "-1",
        style: { "--depth": String(headLine.depth || 0) },
        title: `${label}: ${sumText} (select or press → to edit in the right pane)`,
      },
      el("div", { class: "name" }, el("strong", {}, (changed ? "✏ " : "") + label)),
      el("div", { class: "ctl head-summary" + (summary && summary.active ? " active" : "") + (changed ? " changed" : "") }, `${sumText}  ›`));
      row._customPanel = { key: foldKey, label, tab: where, group: g.name, summary, nodes, changed };
      row.addEventListener("click", () => {
        if (typeof selectWebCustomPanelRow === "function") selectWebCustomPanelRow(row, row._customPanel);
        if (typeof setWebPaneFocus === "function") setWebPaneFocus("central");
      });
      return row;
    };
    const title = iqHeading || "Image Quality";
    const synHead = { head: title, depth: 0, path: [title], at: [] };
    const fk = rowFoldKey(where, g.name, synHead);
    const built = buildImageQualityCard(matrixRows, [], endIdx, 0, fk, false);
    if (typeof isWebDetailActive === "function" && isWebDetailActive() && cleanMode && !view.only) {
      const iqChanged = matrixRows.some((mr) => mr.std && mr.std.changed) || !!(g.recording_media && g.recording_media.changed);
      return { endIdx, nodes: [makeCustomMdRow(synHead, title, built.summary, built.nodes, iqChanged, fk)] };
    }
    return { endIdx, nodes: [rowHead(synHead, g, where, built.summary), ...built.nodes] };
  };
  const drawCodecSettingsBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    const head = String(headLine.head || "").trim();
    const cgSpec = (Array.isArray(ui.codec_groups) ? ui.codec_groups : []).find((c) => Array.isArray(c.heading) && c.heading[c.heading.length - 1] === head);
    const ckind = cgSpec ? (cgSpec.kind === "timelapse" ? "tl" : cgSpec.kind) : null;
    if (!ckind || headDepth !== 0 || !cgSpec.file_format_key) return null;
    const ffRow = byKey.get(cgSpec.file_format_key) || (g.rows || []).find((r) => r.key === cgSpec.file_format_key);
    if (!ffRow) return null;
    const endIdx = endOfHeading(startIdx);
    const formats = Array.isArray(cgSpec.formats) ? cgSpec.formats : [];
    const activeCodec = stripRawLabel(ffRow.label) || "—";
    const activeFmt = (typeof ffRow.value === "number")
      ? (formats.find((f) => Array.isArray(f.match_values) && f.match_values.includes(ffRow.value)) || null)
      : null;

    const kindForKey = (k) => {
      if (formats.some((f) => f.fps_key === k || f.playback_fps_key === k)) return { rkind: "rec", tagged: true };
      if (formats.some((f) => f.capture_fps_key === k)) return { rkind: "cap", tagged: true };
      if (formats.some((f) => f.record_setting_key === k || (Array.isArray(f.record_setting_by_rate) && f.record_setting_by_rate.some((rr) => rr.key === k)))) {
        return { rkind: "rs", tagged: true };
      }
      if (cgSpec.capture_fps_key === k) return { rkind: "cap", tagged: false };
      if (cgSpec.interval_key === k) return { rkind: "iv", tagged: false };
      return { rkind: "other", tagged: false };
    };
    const entries = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) {
        if (!("head" in m)) extraLines.push(m);
        continue;
      }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (!r) continue;
      const { rkind, tagged } = kindForKey(r.key);
      entries.push({ row: r, rkind, tagged });
    }
    if (!entries.length) return null;

    const fk = headLine.fold_id ? rowFoldKey(where, g.name, headLine) : `${g.name}:${head}`;
    const showAll = xp.codecAll.has(fk);
    const hasTaggedRec = formats.some((f) => f.fps_key || f.playback_fps_key);
    const hasTaggedRs = formats.some((f) => f.record_setting_key || (Array.isArray(f.record_setting_by_rate) && f.record_setting_by_rate.length));
    const recEntry = activeFmt
      ? entries.find((e) => e.row.key === (activeFmt.fps_key || activeFmt.playback_fps_key))
      : (!hasTaggedRec ? entries.find((e) => e.rkind === "rec") : null);
    const capEntry = (activeFmt && activeFmt.capture_fps_key && entries.find((e) => e.row.key === activeFmt.capture_fps_key))
      || entries.find((e) => e.rkind === "cap") || null;
    const ivEntry = entries.find((e) => e.rkind === "iv") || null;
    let rsEntry = null;
    if (activeFmt) {
      const rv = recEntry && typeof recEntry.row.value === "number" ? recEntry.row.value : null;
      const byRate = (rv !== null && Array.isArray(activeFmt.record_setting_by_rate))
        ? activeFmt.record_setting_by_rate.find((rr) => Array.isArray(rr.fps_values) && rr.fps_values.includes(rv))
        : null;
      const rsKey = (byRate && byRate.key) || activeFmt.record_setting_key || null;
      rsEntry = rsKey ? (entries.find((e) => e.row.key === rsKey) || null) : null;
    } else if (!hasTaggedRs) {
      rsEntry = entries.find((e) => e.rkind === "rs") || null;
    }

    const speedBadge = ckind === "sq" && capEntry && recEntry
      ? sqSpeedSummary(capEntry.row.label, recEntry.row.label)
      : ckind === "tl" && ivEntry && recEntry
        ? timelapseSpeedSummary(ivEntry.row.label, recEntry.row.label)
        : null;
    const unavailNote = (ckind !== "movie" && hasTaggedRec && !recEntry)
      ? "Unavailable for the active File Format"
      : (recEntry && hasTaggedRs && !rsEntry)
        ? "Fixed bitrate for the active File Format and Frame Rate (no separate Record Setting on camera)"
        : null;

    const visEntries = showAll
      ? entries
      : [
        ...(ckind === "sq" ? [recEntry, capEntry] : ckind === "tl" ? [recEntry, ivEntry] : [recEntry]),
        rsEntry,
        ...entries.filter((e) => e.rkind === "other"),
      ].filter((e, idx, arr) => e && arr.indexOf(e) === idx);
    const hasTagged = entries.some((e) => e.tagged);
    const hiddenCnt = entries.length - visEntries.length;

    const hasCodecChk = !!(hasTagged && (hiddenCnt > 0 || showAll));
    const topBar = el("div", { class: "codec-bar", ...(hasCodecChk ? { "data-nav-stop": "row", "data-nav-id": `codecbar:${fk}` } : {}) },
      el("span", { class: "mode-badge" }, `Active format: ${activeCodec}`),
      speedBadge ? el("span", { class: "sq-speed-pill" }, speedBadge) : null,
      hasCodecChk
        ? el("label", { class: "check small" },
          el("input", { type: "checkbox", checked: showAll, onchange: (e) => { if (e.target.checked) xp.codecAll.add(fk); else xp.codecAll.delete(fk); redraw(); } }),
          " All codecs")
        : null);
    const shortCodecLabel = (e) => {
      if (e.rkind === "rec") return "Rec Frame Rate";
      if (e.rkind === "cap") return "Frame Rate";
      if (e.rkind === "iv") return "Interval Time";
      if (e.rkind === "rs") return "Record Setting";
      return e.row.name;
    };
    const rowNodes = visEntries.length
      ? el("table", { class: "egrid codec-tbl" }, el("tbody", {}, ...visEntries.map((e) => {
        const r = e.row;
        const lbl = showAll ? r.name : shortCodecLabel(e);
        return el("tr", { "data-key": r.key, "data-nav-stop": "row", "data-nav-id": `codec:${r.key}` },
          el("th", { class: r.changed ? "changed" : undefined, title: r.name }, lbl + (r.changed ? " ✏" : "")),
          el("td", {}, compactSelect(r, false)));
      })))
      : null;
    const sumText = (unavailNote && !visEntries.length)
      ? `${activeCodec} · N/A`
      : (speedBadge || [activeCodec, ...visEntries.map((e) => stripRawLabel(e.row.label)).filter((t) => t && t !== "—")].join(" · "));
    const wrap = el("div", { class: "codec-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      topBar,
      (!showAll && unavailNote) ? el("div", { class: "small weak" }, unavailNote) : null,
      rowNodes ? el("div", { class: "scrollx" }, rowNodes) : null);
    return { endIdx, summary: { text: sumText, active: !!speedBadge }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const tcOnOffVal = () => null;
  const tcIsOffLabel = (lbl) => {
    const low = stripRawLabel(lbl).toLowerCase();
    return low === "off" || low === "not ticked" || low === "iso off" || low === "invalid" || low === "disable";
  };
  const drawTimeCodeUserBitBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const head = String(headLine.head || "").trim();
    if (headLine.depth !== 0) return null;
    const tcPanel = findUiPanel("timecode", head);
    const ubPanel = findUiPanel("user_bit", head);
    const panel = ubPanel || tcPanel;
    if (!panel || !Array.isArray(panel.keys) || panel.keys.length !== 4) return null;
    const isUb = !!ubPanel;
    const endIdx = endOfHeading(startIdx);
    const rowByKey = new Map();
    const extraLines = [];
    const panelSet = new Set(panel.keys);
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { if (!("head" in m)) extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (!r) continue;
      if (panelSet.has(r.key)) rowByKey.set(r.key, r);
      else extraLines.push(m);
    }
    const slots = panel.keys.map((k) => rowByKey.get(k)).filter(Boolean);
    if (slots.length !== 4) return null;
    const tcFmtRow = (!isUb && tcPanel.format_key)
      ? ((g.rows || []).find((x) => !x.internal && x.key === tcPanel.format_key) || null)
      : null;
    const isDf = !!(tcFmtRow && Array.isArray(tcPanel.df_values) && tcPanel.df_values.includes(tcFmtRow.value));
    const vals = slots.map((r) => (typeof r.value === "number" ? r.value : 0));
    const anyChanged = slots.some((r) => r.changed);
    const anyNonZero = vals.some((v) => v !== 0);
    const allEditable = slots.every((r) => r.editable && r.kind === "range");
    const formatted = isUb
      ? vals.map((v) => (v & 0xFF).toString(16).toUpperCase().padStart(2, "0")).join(" ")
      : `${String(vals[0]).padStart(2, "0")}:${String(vals[1]).padStart(2, "0")}:${String(vals[2]).padStart(2, "0")}${isDf ? ";" : ":"}${String(vals[3]).padStart(2, "0")}`;

    const cellsEl = el("div", { class: "tcub-cells" }, ...slots.map((r, si) => {
      const lbl = isUb ? ["B1", "B2", "B3", "B4"][si] : ["HH", "MM", "SS", "FF"][si];
      const val = vals[si];
      const curLo = typeof r.lo === "number" ? r.lo : 0;
      const curHi = typeof r.hi === "number" ? r.hi : (isUb ? 255 : 59);
      const step = Math.max(1, r.step || 1);
      let ctlEl;
      if (r.kind === "range") {
        if (isUb) {
          const inp = el("input", {
            type: "text",
            class: "tcub-hex",
            maxlength: "2",
            value: (val & 0xFF).toString(16).toUpperCase().padStart(2, "0"),
            disabled: !r.editable,
            "aria-label": r.name || `${head} ${lbl}`,
            onchange: () => {
              const parsed = Number.parseInt(inp.value.trim(), 16);
              if (Number.isFinite(parsed) && /^[0-9a-fA-F]{1,2}$/.test(inp.value.trim())) {
                const next = Math.max(curLo, Math.min(curHi, parsed));
                inp.value = (next & 0xFF).toString(16).toUpperCase().padStart(2, "0");
                if (next !== val) setSetting(r, { value: next });
              } else {
                inp.value = (val & 0xFF).toString(16).toUpperCase().padStart(2, "0");
              }
            },
          });
          ctlEl = el("div", { class: "tcub-hex-ctl" },
            el("button", { class: "small", type: "button", disabled: !r.editable || val - step < curLo, "aria-label": `${r.name} down`, onclick: () => setSetting(r, { value: val - step }) }, "−"),
            inp,
            el("button", { class: "small", type: "button", disabled: !r.editable || val + step > curHi, "aria-label": `${r.name} up`, onclick: () => setSetting(r, { value: val + step }) }, "+"));
        } else {
          const inp = el("input", {
            type: "number",
            class: "tcub-num",
            min: String(curLo),
            max: String(curHi),
            step: String(step),
            value: String(val),
            disabled: !r.editable,
            "aria-label": r.name || `${head} ${lbl}`,
            onchange: () => {
              const n = Number(inp.value);
              const next = Number.isFinite(n) ? snapToStep(Math.round(n), curLo, curHi, step) : val;
              inp.value = String(next);
              if (next !== val) setSetting(r, { value: next });
            },
          });
          ctlEl = inp;
        }
      } else {
        ctlEl = el("span", { class: "tcub-ro-byte" }, isUb ? (val & 0xFF).toString(16).toUpperCase().padStart(2, "0") : String(val).padStart(2, "0"));
      }
      return el("div", { class: "tcub-cell" + (r.changed ? " changed" : ""), "data-key": r.key, "data-nav-stop": "cell", "data-nav-id": `tcub:${r.key}`, title: r.name },
        el("span", { class: "tcub-lbl" + (r.changed ? " changed" : "") }, lbl + (r.changed ? " ✏" : "")),
        ctlEl);
    }));

    const resetBtn = el("button", {
      class: "small",
      type: "button",
      disabled: !anyNonZero || !allEditable,
      title: "Set all 4 fields to 00",
      onclick: async () => {
        for (const r of slots) {
          if (r.editable && r.value !== 0) await setSetting(r, { value: 0 });
        }
      },
    }, "Reset");
    const fmtTag = !isUb && tcFmtRow ? el("span", { class: "mode-badge" }, isDf ? "DF" : "NDF") : null;
    const roNote = isUb && !allEditable
      ? el("span", { class: "small weak" }, "Hex bytes (read-only until proved on camera)")
      : null;
    const headBar = el("div", { class: "tcub-head", "data-nav-stop": "row", "data-nav-id": `tcubhead:${head}` },
      el("span", { class: "tcub-display" + (anyChanged ? " changed" : "") }, formatted + (anyChanged ? " ✏" : "")),
      fmtTag,
      resetBtn,
      roNote);
    const wrap = el("div", { class: "tcub-wrap", "data-depth": String(headLine.depth + 1), style: { "--depth": String(headLine.depth + 1) } },
      headBar, cellsEl);
    return { endIdx, summary: { text: formatted, active: anyNonZero }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const drawIntervalBulbBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const head = String(headLine.head || "").trim();
    const ibPanel = findUiPanel("interval_bulb", head);
    if (headLine.depth !== 0 || !ibPanel || !Array.isArray(ibPanel.slots) || !ibPanel.slots.length) return null;
    const isBulb = ibPanel.sub_kind === "bulb";
    const endIdx = endOfHeading(startIdx);
    const slotByKey = new Map(ibPanel.slots.map((sl) => [sl.key, sl]));
    const roleMap = { toggle: "toggle", start_time: "start", interval: "interval", shots: "shots", exposure_time: "exposure" };
    const items = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { if (!("head" in m)) extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (!r) continue;
      const sl = slotByKey.get(r.key);
      const fkind = (sl && roleMap[sl.role]) || "other";
      items.push({ row: r, fkind, slot: sl || null });
    }
    if (!items.some((it) => it.fkind === "start" || it.fkind === "interval" || it.fkind === "exposure")) return null;
    const findIt = (k) => items.find((it) => it.fkind === k);
    const toggleIt = findIt("toggle");
    const masterOn = toggleIt
      ? ((toggleIt.slot && typeof toggleIt.slot.on_value === "number")
        ? toggleIt.row.value === toggleIt.slot.on_value
        : !tcIsOffLabel(toggleIt.row.label))
      : true;
    const startIt = findIt("start");
    const ivIt = findIt("interval");
    const shotsIt = findIt("shots");
    const expIt = findIt("exposure");

    const rowsEl = [];
    if (!isBulb && ivIt && shotsIt && typeof ivIt.row.value === "number" && typeof shotsIt.row.value === "number") {
      const spanTxt = intervalDurationSummary(
        startIt && typeof startIt.row.value === "number" ? startIt.row.value : null,
        ivIt.row.value,
        shotsIt.row.value,
      );
      if (spanTxt) rowsEl.push(el("div", { class: "iv-span-pill" + (masterOn ? "" : " dim") }, spanTxt));
    }
    const tblRows = items.map((it) => {
      const r = it.row;
      const dimmed = "dim" in r ? !!r.dim : !!r.inactive;
      const shortLbl = String(r.name || "").includes(": ") ? String(r.name).split(": ").pop() : r.name;
      const th = el("th", { class: (r.changed ? "changed " : "") + (dimmed ? "dim" : ""), title: r.name },
        shortLbl + (r.changed ? " ✏" : ""));
      let tdNode;
      if (it.fkind === "start" || it.fkind === "interval" || it.fkind === "exposure") {
        const curV = typeof r.value === "number" ? r.value : 0;
        if (r.kind === "range") {
          const lo = typeof r.lo === "number" ? r.lo : 0;
          const hi = typeof r.hi === "number" ? r.hi : 3600;
          const step = Math.max(1, r.step || 1);
          const maxM = hi > 60 ? Math.floor(hi / 60) : 0;
          const mins = maxM > 0 ? Math.floor(curV / 60) : 0;
          const secs = maxM > 0 ? (curV % 60) : curV;
          const mIn = maxM > 0 ? el("input", {
            type: "number",
            class: "iv-num",
            min: "0",
            max: String(maxM),
            value: String(mins),
            disabled: !r.editable,
            "aria-label": `${r.name} minutes`,
          }) : null;
          const sIn = el("input", {
            type: "number",
            class: "iv-num",
            min: "0",
            max: String(maxM === 0 ? hi : 59),
            value: String(secs),
            disabled: !r.editable,
            "aria-label": `${r.name} seconds`,
          });
          const commitTime = () => {
            const mv = mIn ? (Number.isFinite(Number(mIn.value)) ? Math.max(0, Math.round(Number(mIn.value))) : mins) : 0;
            const sv = Number.isFinite(Number(sIn.value)) ? Math.max(0, Math.round(Number(sIn.value))) : secs;
            const next = snapToStep(Math.max(lo, Math.min(hi, mv * 60 + sv)), lo, hi, step);
            if (mIn) mIn.value = String(Math.floor(next / 60));
            sIn.value = String(maxM > 0 ? (next % 60) : next);
            if (next !== curV) setSetting(r, { value: next });
          };
          if (mIn) mIn.addEventListener("change", commitTime);
          sIn.addEventListener("change", commitTime);
          tdNode = el("div", { class: "iv-mmss" + (dimmed ? " dim" : "") },
            el("button", { class: "small", type: "button", disabled: !r.editable || curV - step < lo, "aria-label": `${r.name}: one step down`, onclick: () => setSetting(r, { value: curV - step }) }, "−"),
            mIn ? mIn : null,
            mIn ? el("span", { class: "weak" }, "m :") : null,
            sIn,
            el("span", { class: "weak" }, "s"),
            el("button", { class: "small", type: "button", disabled: !r.editable || curV + step > hi, "aria-label": `${r.name}: one step up`, onclick: () => setSetting(r, { value: curV + step }) }, "+"),
            maxM > 0 ? el("span", { class: "small weak mono" }, `(${formatMmSs(curV)})`) : null,
            r.changed ? el("button", { class: "small", type: "button", title: "Revert", onclick: () => act("revert", { target: rowTarget(r), key: r.key }) }, "↺") : null);
        } else {
          tdNode = el("span", { class: "small weak mono" }, `${formatMmSs(curV)} (${curV} s)`);
        }
      } else if (it.fkind === "shots") {
        if (r.kind === "range") {
          tdNode = el("div", { class: "iv-mmss" + (dimmed ? " dim" : "") },
            el("button", { class: "small", type: "button", disabled: !r.editable || r.value - r.step < r.lo, onclick: () => setSetting(r, { value: r.value - r.step }) }, "−"),
            numberInput(r, r.name, (v) => setSetting(r, { value: v })),
            el("span", { class: "weak" }, "shots"),
            el("button", { class: "small", type: "button", disabled: !r.editable || r.value + r.step > r.hi, onclick: () => setSetting(r, { value: r.value + r.step }) }, "+"));
        } else {
          tdNode = el("span", { class: "small weak" }, `${r.label || r.value} shots`);
        }
      } else if (r.kind === "choice") {
        tdNode = compactSelect(r, false);
      } else {
        tdNode = el("span", { class: "small weak" }, r.label || "—");
      }
      return el("tr", { class: "iv-row" + (dimmed ? " dim" : ""), "data-key": r.key, "data-nav-stop": "row", "data-nav-id": `iv:${r.key}` }, th, el("td", {}, tdNode));
    });
    const wrap = el("div", { class: "iv-wrap", "data-depth": String(headLine.depth + 1), style: { "--depth": String(headLine.depth + 1) } },
      el("table", { class: "egrid iv-tbl" }, el("tbody", {}, ...tblRows)),
      ...rowsEl);
    let sumText = masterOn ? "On" : "Off";
    if (masterOn) {
      if (isBulb && expIt && typeof expIt.row.value === "number") sumText = `${toggleIt ? "On · " : ""}${formatMmSs(expIt.row.value)}`;
      else if (ivIt && shotsIt && typeof ivIt.row.value === "number" && typeof shotsIt.row.value === "number") sumText = `${toggleIt ? "On · " : ""}${shotsIt.row.value} × ${formatMmSs(ivIt.row.value)}`;
    }
    return { endIdx, summary: { text: sumText, active: masterOn }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const drawRegFlashBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const head = String(headLine.head || "").trim();
    const rfPanel = findUiPanel("reg_flash", head);
    if (!rfPanel || headLine.depth !== 0 || !Array.isArray(rfPanel.slots) || !rfPanel.slots.length) return null;
    const endIdx = endOfHeading(startIdx);
    const slotByKey = new Map(rfPanel.slots.map((sl) => [sl.key, sl]));
    let ssToggle = null, ssToggleSlot = null, isoToggle = null, isoToggleSlot = null;
    let ssMin = null, ssMax = null, flashIso = null, flashIsoSlot = null, isoMin = null, isoMax = null;
    const extraLines = [];
    let matched = 0;
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { if (!("head" in m)) extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (!r) continue;
      const sl = slotByKey.get(r.key);
      if (!sl) { extraLines.push(m); continue; }
      if (sl.role === "ss_toggle" && !ssToggle) { ssToggle = r; ssToggleSlot = sl; matched += 1; }
      else if (sl.role === "iso_toggle" && !isoToggle) { isoToggle = r; isoToggleSlot = sl; matched += 1; }
      else if (sl.role === "ss_min" && !ssMin) { ssMin = r; matched += 1; }
      else if (sl.role === "ss_max" && !ssMax) { ssMax = r; matched += 1; }
      else if (sl.role === "iso_min" && !isoMin) { isoMin = r; matched += 1; }
      else if (sl.role === "iso_max" && !isoMax) { isoMax = r; matched += 1; }
      else if (sl.role === "flash_iso" && !flashIso) { flashIso = r; flashIsoSlot = sl; matched += 1; }
      else extraLines.push(m);
    }
    if (matched < 3) return null;
    const ssLabel = (ssToggleSlot && ssToggleSlot.label) || "SS Range";
    const isoLabel = (isoToggleSlot && isoToggleSlot.label) || "ISO";
    const ssOn = !!(ssToggle && ((ssToggleSlot && typeof ssToggleSlot.on_value === "number") ? ssToggle.value === ssToggleSlot.on_value : !tcIsOffLabel(ssToggle.label)));
    const isoOn = !!(isoToggle && ((isoToggleSlot && typeof isoToggleSlot.on_value === "number") ? isoToggle.value === isoToggleSlot.on_value : !tcIsOffLabel(isoToggle.label)));
    const ssOff = !!ssToggle && !ssOn;
    const isoOff = !!isoToggle && !isoOn;
    const isoAuto = !flashIso || ((flashIsoSlot && typeof flashIsoSlot.on_value === "number")
      ? flashIso.value === flashIsoSlot.on_value
      : stripRawLabel(flashIso.label).toUpperCase().includes("AUTO"));
    const makeToggleChk = (r, title, sl) => {
      const onV = (sl && typeof sl.on_value === "number") ? sl.on_value : tcOnOffVal(r, true);
      const offV = (sl && typeof sl.off_value === "number") ? sl.off_value : tcOnOffVal(r, false);
      if (onV === null || offV === null) return compactSelect(r, false);
      const checked = r.value === onV;
      const box = el("input", {
        type: "checkbox",
        disabled: !r.editable,
        "aria-label": r.name || title,
        onchange: () => setSetting(r, { value: box.checked ? onV : offV }),
      });
      box.checked = checked;
      return el("label", { class: "check rflash-chk" + (r.changed ? " changed" : ""), "data-key": r.key, title: r.name },
        box, " ", el("span", { class: "strong" }, title + (r.changed ? " ✏" : "")));
    };
    const rowsEl = [];
    if (ssToggle || ssMin || ssMax) {
      rowsEl.push(el("div", { class: "rflash-row", "data-nav-stop": "row", "data-nav-id": "rflash:ss" },
        ssToggle ? makeToggleChk(ssToggle, ssLabel, ssToggleSlot) : el("span", { class: "small strong" }, ssLabel),
        ssMin ? el("span", { class: "small weak" }, "Min:") : null,
        ssMin ? compactSelect(ssMin, ssOff, ssOff) : null,
        ssMax ? el("span", { class: "small weak" }, "Max:") : null,
        ssMax ? compactSelect(ssMax, ssOff, ssOff) : null));
    }
    if (isoToggle || flashIso || isoMin || isoMax) {
      rowsEl.push(el("div", { class: "rflash-row", "data-nav-stop": "row", "data-nav-id": "rflash:iso" },
        isoToggle ? makeToggleChk(isoToggle, isoLabel, isoToggleSlot) : el("span", { class: "small strong" }, isoLabel),
        flashIso ? compactSelect(flashIso, isoOff, isoOff) : null,
        isoMin ? el("span", { class: "small weak" }, "AUTO Min:") : null,
        isoMin ? compactSelect(isoMin, isoOff || !isoAuto, isoOff || !isoAuto) : null,
        isoMax ? el("span", { class: "small weak" }, "Max:") : null,
        isoMax ? compactSelect(isoMax, isoOff || !isoAuto, isoOff || !isoAuto) : null));
    }
    if (!rowsEl.length) return null;
    if (state && state.file && state.file.editable
      && [ssMin, ssMax, flashIso, isoMin, isoMax].some((x) => x && !x.editable && x.locked)) {
      rowsEl.push(el("div", { class: "rflash-row" },
        el("span", { class: "small note" }, `${ssLabel} & ${isoLabel} values haven't been camera-proved on this body yet (view-only by default).`),
        el("button", { class: "small", type: "button", title: "Allow editing unproved settings in this file (Save and Write to camera still flag unchecked values)", onclick: () => act("unlock_unproved", { on: true }) }, "Unlock unproved edits")));
    }
    const card = el("div", { class: "rflash-card" }, ...rowsEl);
    const wrap = el("div", { class: "rflash-wrap", "data-depth": String(headLine.depth + 1), style: { "--depth": String(headLine.depth + 1) } },
      el("div", { class: "small weak" }, `Menu shows ${ssLabel} and ${isoLabel} as checkboxes; registered parameters open alongside each.`),
      card);
    const sumText = (!ssToggle && !isoToggle)
      ? ([ssMin || ssMax ? ssLabel : null, flashIso || isoMin || isoMax ? isoLabel : null].filter(Boolean).join(" + ") || "None registered")
      : (ssOn && isoOn) ? `${ssLabel} + ${isoLabel}` : ssOn ? ssLabel : isoOn ? isoLabel : "None registered";
    return { endIdx, summary: { text: sumText, active: ssOn || isoOn }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const drawZebraCustomBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const pathArr = Array.isArray(headLine.path) ? headLine.path : [];
    const zPanel = uiPanels.find((p) => p.kind === "zebra_custom" && Array.isArray(p.heading) && p.heading.length === pathArr.length && p.heading.every((h, idx) => h === pathArr[idx]));
    if (!zPanel) return null;
    const endIdx = endOfHeading(startIdx);
    const subList = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { if (!("head" in m)) extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (r) subList.push({ r, depth: m.depth });
    }
    const zr = extractZebraRows(subList.map((x) => x.r), zPanel);
    if (!zr) return null;
    const vis = [zr.typeRow];
    if (zr.isLower) {
      if (zr.lowerRow) vis.push(zr.lowerRow);
      if (zr.stdRow && zr.stdRow.changed) vis.push(zr.stdRow);
      if (zr.rangeRow && zr.rangeRow.changed) vis.push(zr.rangeRow);
    } else {
      if (zr.stdRow) vis.push(zr.stdRow);
      if (zr.rangeRow) vis.push(zr.rangeRow);
      if (zr.lowerRow && zr.lowerRow.changed) vis.push(zr.lowerRow);
    }
    for (const item of subList) {
      if (item.r !== zr.typeRow && item.r !== zr.stdRow && item.r !== zr.rangeRow && item.r !== zr.lowerRow) vis.push(item.r);
    }
    const card = makeZebraBandCard(zr, headLine.depth + 1);
    const rowNodes = vis.map((r) => {
      const item = subList.find((x) => x.r === r);
      return drawRow({ ...r, depth: item ? item.depth : headLine.depth + 1 });
    });
    return { endIdx, summary: { text: zr.summary, active: false }, nodes: [card, ...rowNodes, ...drawExtraLines(extraLines)] };
  };
  const drawFilePreviewBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const head = String(headLine.head || "").trim();
    const fpPanel = findUiPanel("file_preview", head);
    if (headLine.depth !== 0 || !fpPanel || !fpPanel.preview) return null;
    const ps = fpPanel.preview;
    const isMovie = ps.kind === "movie";
    const endIdx = endOfHeading(startIdx);
    let prefixRow = null, folderRow = null, numRow = null;
    let fmtRow = null, titleRow = null, camIdRow = null, reelRow = null, camPosRow = null;
    const childNodes = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if ("key" in m) {
        if (hiddenInternal(m.key)) continue;
        const r = byKey.get(m.key);
        if (!r) continue;
        if (ps.prefix_key === r.key) prefixRow = r;
        else if (ps.folder_form_key === r.key) folderRow = r;
        else if (ps.number_key === r.key) numRow = r;
        else if (ps.format_key === r.key) fmtRow = r;
        else if (ps.title_key === r.key) titleRow = r;
        else if (ps.cam_id_key === r.key) camIdRow = r;
        else if (ps.reel_key === r.key) reelRow = r;
        else if (ps.cam_pos_key === r.key) camPosRow = r;
        childNodes.push(drawRow({ ...r, depth: m.depth }));
      } else if ("no_record" in m) {
        childNodes.push(noRecordRow(m));
      } else if ("head" in m) {
        childNodes.push(rowHead(m, g, where));
      } else if ("screen" in m) {
        childNodes.push(...screenBlock(m, g, where, byKey, cleanMode, showHidden));
      }
    }
    if (!childNodes.length) return null;
    const preview = isMovie
      ? movieFilePreview(
        fmtRow && typeof fmtRow.value === "number" ? fmtRow.value : null,
        fmtRow ? stripRawLabel(fmtRow.label) : "Standard",
        titleRow ? titleRow.label : "",
        camIdRow ? stripRawLabel(camIdRow.label) : "A",
        reelRow && typeof reelRow.value === "number" ? reelRow.value : 1,
        camPosRow ? stripRawLabel(camPosRow.label) : "C",
        ps,
      )
      : stillsFilePreview(
        prefixRow ? prefixRow.label : "",
        folderRow ? stripRawLabel(folderRow.label) : "Standard Form",
        numRow ? stripRawLabel(numRow.label) : "Series",
        ps,
        folderRow && typeof folderRow.value === "number" ? folderRow.value : null,
        numRow && typeof numRow.value === "number" ? numRow.value : null,
      );
    const wrap = el("div", { class: "fileprev-wrap", "data-depth": String(headLine.depth + 1), style: { "--depth": String(headLine.depth + 1) } },
      el("div", { class: "fileprev-pill" },
        el("span", { class: "small weak" }, "Preview:"),
        el("span", { class: "mono strong" }, preview)));
    return { endIdx, summary: { text: preview, active: false }, nodes: [wrap, ...childNodes] };
  };
  const drawFocusAreaLimit = (startIdx) => {
    const headLine = lines[startIdx];
    const head = String(headLine.head || "").trim();
    const falPanel = findUiPanel("focus_area_limit", head);
    if (!falPanel || !Array.isArray(falPanel.slots) || !falPanel.slots.length) return null;
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const slotKeys = new Set(falPanel.slots.map((sl) => sl.key));
    const rowByKey = new Map();
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (r && slotKeys.has(r.key)) rowByKey.set(r.key, r);
      else extraLines.push(m);
    }
    const items = [];
    for (const sl of falPanel.slots) {
      const r = rowByKey.get(sl.key);
      if (!r || typeof sl.on_value !== "number" || typeof sl.off_value !== "number") continue;
      items.push({ row: r, short: sl.label || r.name, isTracking: sl.group === "tracking", allowVal: sl.on_value, restrictVal: sl.off_value });
    }
    if (items.length < 4) return null;
    const allowedCount = items.filter((it) => it.row.value === it.allowVal).length;
    const stdItems = items.filter((it) => !it.isTracking);
    const trkItems = items.filter((it) => it.isTracking);
    const makeCol = (title, colItems) => el("div", { class: "fal-col" },
      el("div", { class: "small strong" }, title),
      ...colItems.map((it) => {
        const r = it.row;
        const checked = r.value === it.allowVal;
        const box = el("input", {
          type: "checkbox",
          disabled: !r.editable,
          "aria-label": r.name,
          onchange: () => setSetting(r, { value: box.checked ? it.allowVal : it.restrictVal }),
        });
        box.checked = checked;
        return el("div", { class: "fal-item" + (r.changed ? " changed" : ""), "data-key": r.key, "data-nav-stop": "row", "data-nav-id": `fal:${r.key}` },
          el("label", { class: "check", title: (!r.editable && r.locked) ? r.locked : ((typeof settingHoverHelp === "function" ? settingHoverHelp(r) : r.help) || r.name) }, box, " " + it.short + (r.changed ? " ✏" : "")),
          r.changed ? el("button", { class: "small", type: "button", title: "Revert", onclick: () => act("revert", { target: rowTarget(r), key: r.key }) }, "↺") : null);
      }));
    const gridCols = trkItems.length
      ? [makeCol("Standard AF Areas", stdItems), makeCol("Tracking AF Areas", trkItems)]
      : [makeCol("Standard AF Areas", stdItems)];
    const wrap = el("div", { class: "fal-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      el("div", { class: "fal-grid" }, ...gridCols));
    return { endIdx, summary: { text: `${allowedCount} of ${items.length} allowed`, active: false }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const extractCustomKeyControls = (startIdx) => {
    const headLine = lines[startIdx];
    if (extractDialWheelPanel(startIdx) || extractMyDialGrid(startIdx)) return null;
    const headDepth = headLine.depth;
    const base = headingBaseOf(headLine);
    const endIdx = endOfHeading(startIdx);
    const spanKeys = spanKeysOf(startIdx, endIdx);
    let panel = null, bestOverlap = 0;
    for (const p of uiPanels) {
      if (p.kind !== "custom_keys" || !Array.isArray(p.controls) || !p.controls.length || !panelMatchesHeading(p, headLine.head, base)) continue;
      const ov = p.controls.filter((cs) => spanKeys.has(cs.key)).length;
      if (ov > bestOverlap) { bestOverlap = ov; panel = p; }
    }
    if (!panel || !bestOverlap) return null;
    const usedKeys = new Set();
    const controls = [];
    for (const cs of panel.controls) {
      if (!spanKeys.has(cs.key)) continue;
      const r = byKey.get(cs.key);
      if (!r) continue;
      controls.push({ row: r, surface: SURF_LABELS[cs.surface] || "Rear", short: cs.short_label || r.name });
      usedKeys.add(r.key);
    }
    if (!controls.length) return null;
    const extraLines = lines.slice(startIdx + 1, endIdx).filter((m) => {
      if ("key" in m) return !hiddenInternal(m.key) && !usedKeys.has(m.key);
      return "no_record" in m || "screen" in m || "head" in m;
    });
    return { headLine, headDepth, endIdx, panel, controls, extraLines };
  };
  const fnMenuHeadingEnd = (startIdx) => {
    const b = extractFnMenuBlock(startIdx);
    return b ? b.endIdx : null;
  };
  const customKeyModeLabel = (head, panel, used) => {
    const hm = /\(([^()]+)\)\s*$/.exec(head || "");
    const base = (panel && panel.display_label)
      ? panel.display_label
      : (hm ? hm[1].trim() : String(head || "").trim());
    if (base && !used.includes(base)) return base;
    const full = String(head || "").trim();
    return full && !used.includes(full) ? full : `${base || "Mode"} ${used.length + 1}`;
  };
  const normCrossShort = (short) => String(short || "").replace(/,\s*movie\)/ig, ")");
  const collectCrossModeMatrix = () => {
    const sections = [];
    let i = 0;
    while (i < lines.length) {
      if ("head" in lines[i]) {
        const fnEnd = fnMenuHeadingEnd(i);
        if (fnEnd !== null) { i = fnEnd; continue; }
        const mdExt = extractMyDialGrid(i);
        if (mdExt) { i = mdExt.endIdx; continue; }
        const dwExt = extractDialWheelPanel(i);
        if (dwExt) { sections.push(dwExt); i = dwExt.endIdx; continue; }
        const ext = extractCustomKeyControls(i);
        if (ext) { sections.push(ext); i = ext.endIdx; continue; }
      }
      i += 1;
    }
    if (sections.length < 2) return null;
    const modes = [];
    for (const sec of sections) modes.push(customKeyModeLabel(sec.headLine.head, sec.panel, modes));
    const rowMap = new Map();
    sections.forEach((sec, si) => {
      for (const c of sec.controls) {
        const short = normCrossShort(c.short);
        const k = `${short.toLowerCase()}\u0000${c.surface}`;
        let entry = rowMap.get(k);
        if (!entry) {
          entry = { short, surface: c.surface, cells: new Array(sections.length).fill(null) };
          rowMap.set(k, entry);
        }
        if (!entry.cells[si]) entry.cells[si] = c.row;
      }
    });
    const surfOrder = (s) => { const idx = SURFACES.indexOf(s); return idx < 0 ? SURFACES.length : idx; };
    const rowsOut = [...rowMap.values()].sort((a, b) => surfOrder(a.surface) - surfOrder(b.surface));
    const valText = (r) => String(r.label != null ? r.label : r.value).trim();
    for (const entry of rowsOut) {
      const present = entry.cells.filter(Boolean);
      if (present.length < 2) { entry.differs = false; continue; }
      const first = valText(present[0]);
      entry.differs = present.some((r) => valText(r) !== first);
    }
    const diffCount = rowsOut.filter((r) => r.differs).length;
    return { modes, rows: rowsOut, diffCount };
  };
  const drawCustomKeyPanel = (startIdx) => {
    const ext = extractCustomKeyControls(startIdx);
    if (!ext) return null;
    const { headLine, headDepth, endIdx, controls, extraLines } = ext;

    const stateKey = rowFoldKey(where, g.name, headLine);
    let activeSurf = xp.ckSurface.get(stateKey) || null;
    if (xp.reveal) {
      const hit = controls.find((c) => c.row.key === xp.reveal);
      if (hit && activeSurf && activeSurf !== hit.surface) { activeSurf = null; xp.ckSurface.set(stateKey, null); }
    }
    const populated = SURFACES.map((sf) => [sf, controls.filter((c) => c.surface === sf)]).filter(([, list]) => list.length > 0);
    const panel = el("div", { class: "ck-panel", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } });
    const listWrap = el("div", { class: "ck-list" });
    let surfBar = null;

    const renderSurface = (nextSurf) => {
      activeSurf = nextSurf;
      xp.ckSurface.set(stateKey, activeSurf);
      if (surfBar) {
        for (const b of surfBar.querySelectorAll("button.sel")) {
          const sf = b.dataset.surface || null;
          const on = sf === activeSurf;
          b.classList.toggle("on", on);
          b.setAttribute("tabindex", on ? "0" : "-1");
        }
      }
      const showTags = activeSurf === null && populated.length >= 2;
      const shownCtrls = controls.filter((c) => activeSurf === null || c.surface === activeSurf);
      listWrap.replaceChildren(...shownCtrls.map((c) => {
        const r = c.row;
        const nameSpan = el("span", { class: "ck-list-name" });
        const fillName = (fresh) => {
          nameSpan.replaceChildren(
            document.createTextNode((fresh.changed ? plain("✏ ") : "") + c.short),
            showTags ? el("span", { class: "ck-surf-tag" }, c.surface) : null);
        };
        fillName(r);
        const item = el("button", {
          class: "ck-list-row" + (r.changed ? " changed" : "") + (r.key === xp.reveal ? " focus" : ""),
          type: "button",
          "data-nav-stop": "cell",
          "data-nav-id": `ck:${r.key}`,
          title: `${r.name}\nCurrent: ${r.label}\nClick to choose function`,
          onclick: () => openRowChoiceOrPicker(item._row || r, item),
        },
          nameSpan,
          el("span", { class: "ck-list-val" }, r.label || "—"));
        item._row = r;
        item._patchRow = (fresh) => {
          item._row = fresh;
          item.classList.toggle("changed", !!fresh.changed);
          fillName(fresh);
          item.querySelector(".ck-list-val").textContent = fresh.label || "—";
          item.title = `${fresh.name}\nCurrent: ${fresh.label}\nClick to choose function`;
        };
        item.dataset.key = r.key;
        return item;
      }));
    };

    if (populated.length >= 2) {
      const allBtn = selButton(activeSurf === null, `All (${controls.length})`, () => renderSurface(null));
      surfBar = el("div", { class: "ck-surfaces" }, el("span", { class: "small weak" }, "Surface:"), allBtn,
        ...populated.map(([sf, list]) => {
          const b = selButton(activeSurf === sf, `${sf} (${list.length})`, () => renderSurface(sf));
          b.dataset.surface = sf;
          return b;
        }));
      wireRovingStrip(surfBar);
      panel.append(surfBar);
    }
    panel.append(listWrap);
    renderSurface(activeSurf);
    return { endIdx, summary: { text: `${controls.length} controls`, active: false }, nodes: [panel, ...drawExtraLines(extraLines)] };
  };
  const out = [];
  const skipZebraKeys = new Set();
  if (cleanMode && !view.only && (where.startsWith("inline:") || where.startsWith("sub:"))) {
    const zPanelInline = uiPanels.find((p) => p.kind === "zebra_custom" && p.mode_key && (g.rows || []).some((r) => r && r.key === p.mode_key));
    const hasSubHead = zPanelInline && zPanelInline.option_label
      && lines.some((l) => "head" in l && String(l.head || "").trim() === zPanelInline.option_label);
    const zr = (!hasSubHead && zPanelInline) ? extractZebraRows((g.rows || []).filter((x) => x && !x.internal), zPanelInline) : null;
    if (zr) {
      out.push(makeZebraBandCard(zr, null));
      if (zr.isLower) {
        if (zr.stdRow && !zr.stdRow.changed) skipZebraKeys.add(zr.stdRow.key);
        if (zr.rangeRow && !zr.rangeRow.changed) skipZebraKeys.add(zr.rangeRow.key);
      } else if (zr.lowerRow && !zr.lowerRow.changed) {
        skipZebraKeys.add(zr.lowerRow.key);
      }
    }
  }
  if (famStrip) out.push(famStrip);
  if (cleanMode && g.memories_banner && state.memories) {
    out.push(el("div", { class: "shooting-links" },
      el("span", { class: "small weak" }, g.memories_banner.text || ""),
      el("button", { class: "small", title: g.memories_banner.hover || `Open ${state.memories}`,
        onclick: () => { memView.bank = "dial"; memOpen(); } }, g.memories_banner.button || `Open ${state.memories}`)));
  }
  const crossMat = (cleanMode && !view.only) ? collectCrossModeMatrix() : null;
  const crossKey = JSON.stringify([where, g.name, "ckCross"]);
  const crossModeOn = !!(crossMat && xp.ckCrossMode.get(crossKey));
  let modeWrap = null;
  if (crossMat) {
    modeWrap = el("div", { class: "ck-mode-wrap" });
    const rerenderCross = (focusSel, focusIdx) => {
      const body = modeWrap.parentElement;
      if (!body) return;
      const keepFocus = focusSel && Number.isInteger(focusIdx)
        && document.activeElement && modeWrap.contains(document.activeElement);
      body.replaceChildren(...groupRows(g, where));
      foldRows(body);
      if (keepFocus) {
        const ctrls = body.querySelectorAll(`${focusSel} button.sel, ${focusSel} input[type="checkbox"]`);
        ctrls.forEach((c, ci) => c.setAttribute("tabindex", ci === focusIdx ? "0" : "-1"));
        if (ctrls[focusIdx]) ctrls[focusIdx].focus({ preventScroll: true });
      }
    };
    const modeBar = el("div", { class: "ck-mode-bar" },
      el("span", { class: "small weak" }, "View:"),
      selButton(!crossModeOn, "By section", () => { xp.ckCrossMode.set(crossKey, false); rerenderCross(".ck-mode-bar", 0); }, "Show each mode's Surface Map separately"),
      selButton(crossModeOn, `Compare across modes (${crossMat.diffCount} differ)`, () => { xp.ckCrossMode.set(crossKey, true); rerenderCross(".ck-mode-bar", 1); }, "Compare custom controls side by side across modes"));
    wireRovingStrip(modeBar);
    modeWrap.append(modeBar);
    if (crossModeOn) {
      const presentSurfs = SURFACES.filter((sf) => crossMat.rows.some((r) => r.surface === sf));
      let activeSurf = xp.ckSurface.get(crossKey) || null;
      if (activeSurf && !presentSurfs.includes(activeSurf)) { activeSurf = null; xp.ckSurface.set(crossKey, null); }
      const diffOnly = !!xp.ckCrossDiffOnly.get(crossKey);
      const diffIdx = 1 + presentSurfs.length;
      const diffChk = el("input", { type: "checkbox", "aria-label": "Only differences",
        onchange: () => { xp.ckCrossDiffOnly.set(crossKey, diffChk.checked); rerenderCross(".ck-cross-tools", diffIdx); } });
      diffChk.checked = diffOnly;
      const crossBar = el("div", { class: "ck-cross-tools" },
        el("span", { class: "small weak" }, "Surface:"),
        selButton(activeSurf === null, `All (${crossMat.rows.length})`, () => { xp.ckSurface.set(crossKey, null); rerenderCross(".ck-cross-tools", 0); }),
        ...presentSurfs.map((sf, si) => {
          const n = crossMat.rows.filter((x) => x.surface === sf).length;
          return selButton(activeSurf === sf, `${sf} (${n})`, () => { xp.ckSurface.set(crossKey, sf); rerenderCross(".ck-cross-tools", 1 + si); });
        }),
        el("label", { class: "small", style: { display: "inline-flex", alignItems: "center", gap: "4px", marginLeft: "6px" } }, diffChk, "Only differences"));
      wireRovingStrip(crossBar);
      modeWrap.append(crossBar);
      const shownRows = crossMat.rows.filter((x) => (!activeSurf || x.surface === activeSurf) && (!diffOnly || x.differs));
      if (!shownRows.length) {
        modeWrap.append(el("p", { class: "small weak" }, "No controls match."));
      } else {
        modeWrap.append(el("table", { class: "egrid ck-matrix" },
          el("thead", {}, el("tr", {},
            el("th", { scope: "col" }, "Control"),
            el("th", { scope: "col" }, "Surface"),
            ...crossMat.modes.map((m) => el("th", { scope: "col" }, m)))),
          el("tbody", {}, ...shownRows.map((entry) => el("tr", { class: entry.differs ? "diff" : "", "data-nav-stop": "row", "data-nav-id": `ckmat:${entry.surface}:${entry.short}` },
            el("th", { scope: "row" }, entry.short),
            el("td", { class: "small weak" }, entry.surface),
            ...entry.cells.map((r) => {
              if (!r) return el("td", { class: "weak", title: "Not present in this mode" }, "—");
              let cur = r;
              const cellBtn = el("button", {
                class: "ck-cell",
                "data-key": r.key,
                onclick: () => openRowChoiceOrPicker(cur, cellBtn),
              });
              const applyCell = (nr) => {
                cur = nr;
                const sv = String(nr.label != null ? nr.label : nr.value);
                setText(cellBtn, sv + (nr.changed ? " ✏" : ""));
                cellBtn.title = `${nr.name}: ${sv}${nr.changed ? " (edited)" : ""}${nr.editable ? "" : " (locked)"}`;
                cellBtn.disabled = !nr.editable;
                cellBtn.className = "ck-cell" + (nr.changed ? " changed" : "") + (xp.reveal === nr.key ? " focus" : "");
                cellBtn._row = nr;
              };
              applyCell(r);
              cellBtn._patchRow = applyCell;
              return el("td", {}, cellBtn);
            }))))));
      }
    }
  }
  const drawSubmenuBlock = (startIdx) => {
    const headLine = lines[startIdx];
    if (!headLine || (headLine.depth || 0) !== 0) return null;
    let topLabel = "";
    let endIdx = startIdx + 1;
    let masterRow = null;
    if ("head" in headLine) {
      topLabel = String(headLine.head || "").trim();
      endIdx = endOfHeading(startIdx);
    } else if ("key" in headLine && headLine.fold_id && !hiddenInternal(headLine.key)) {
      masterRow = byKey.get(headLine.key) || null;
      if (!masterRow) return null;
      topLabel = String(masterRow.row_leaf || masterRow.display_name || masterRow.name || "").trim();
      while (endIdx < lines.length && !("more" in lines[endIdx]) && !("mode" in lines[endIdx]) && (lines[endIdx].depth || 0) > 0) {
        endIdx += 1;
      }
      if (endIdx <= startIdx + 1) return null;
    } else {
      return null;
    }
    const panel = uiPanels.find((p) => p.kind === "submenu" && Array.isArray(p.heading) && p.heading.length === 1 && p.heading[0] === topLabel);
    if (!panel) return null;

    const slotByKey = new Map((panel.slots || []).map((sl) => [sl.key, sl]));
    const items = [];
    const childRows = [];
    const ownedKeys = new Set();
    if (masterRow) ownedKeys.add(masterRow.key);

    let k = startIdx + 1;
    while (k < endIdx) {
      const m = lines[k];
      if ("head" in m && (m.depth || 0) >= 1) {
        const sub = drawDispScreenBlock(k) || drawChecklistBlock(k) || drawStarRatingBlock(k) || drawZebraCustomBlock(k);
        if (sub) {
          for (const sl of lines.slice(k, sub.endIdx)) {
            if ("key" in sl) ownedKeys.add(sl.key);
          }
          items.push({ kind: "nested", label: m.head, depth: m.depth || 1, summary: sub.summary, nodes: sub.nodes });
          k = Math.max(k + 1, sub.endIdx);
          continue;
        }
        items.push({ kind: "section", label: m.head, depth: m.depth || 1 });
        k += 1;
        continue;
      }
      if ("key" in m) {
        if (!hiddenInternal(m.key)) {
          const r = byKey.get(m.key);
          if (r) {
            ownedKeys.add(r.key);
            const sl = slotByKey.get(r.key);
            const lbl = (sl && sl.label) || r.row_leaf || r.display_name || r.name;
            const childDepth = Math.max(0, (m.depth || 1) - 1);
            items.push({ kind: "row", row: r, label: lbl, depth: childDepth });
            childRows.push(r);
            if (r.subs && Array.isArray(r.subs.rows)) {
              for (const subR of r.subs.rows) {
                if (subR.family) continue;
                ownedKeys.add(subR.key);
                if (subR.option === r.subs.now || subR.changed || subR.key === xp.subFocus) {
                  items.push({
                    kind: "row",
                    row: subR,
                    label: `↳ ${subR.display_name || subR.name}`,
                    depth: childDepth + 1,
                    isSub: true,
                  });
                }
              }
            }
          }
        }
      } else if ("no_record" in m) {
        items.push({ kind: "no_record", line: m });
      } else if ("screen" in m) {
        if (m.key) ownedKeys.add(m.key);
        items.push({ kind: "screen", line: m });
      }
      k += 1;
    }

    const hasContent = items.some((it) => it.kind !== "section");
    if (!hasContent) return null;

    const sectionHasItems = (fromIdx, secDepth) => {
      for (let j = fromIdx + 1; j < items.length; j += 1) {
        const nxt = items[j];
        if (nxt.kind === "section" && nxt.depth <= secDepth) return false;
        if (nxt.kind !== "section") return true;
      }
      return false;
    };

    const nodes = [];
    if (masterRow) {
      nodes.push(drawRow({ ...masterRow, display_name: topLabel, depth: 0 }));
    }
    for (let idx = 0; idx < items.length; idx += 1) {
      const it = items[idx];
      if (it.kind === "section") {
        if (sectionHasItems(idx, it.depth)) {
          nodes.push(el("div", {
            class: "small strong weak submenu-sec-head",
            style: { marginTop: "8px", marginBottom: "2px", paddingLeft: `${Math.max(0, it.depth - 1) * 12}px` },
          }, it.label));
        }
      } else if (it.kind === "nested") {
        nodes.push(el("div", {
          class: "small strong weak submenu-sec-head",
          style: { marginTop: "8px", marginBottom: "2px", paddingLeft: `${Math.max(0, it.depth - 1) * 12}px` },
        }, it.label));
        nodes.push(...it.nodes);
      } else if (it.kind === "row") {
        nodes.push(drawRow({ ...it.row, display_name: it.label, depth: it.depth }));
      } else if (it.kind === "no_record") {
        nodes.push(noRecordRow({ ...it.line, depth: Math.max(0, (it.line.depth || 1) - 1) }));
      } else if (it.kind === "screen") {
        nodes.push(...screenBlock(it.line, g, where, byKey, cleanMode, showHidden));
      }
    }

    const rowTxt = (r) => stripRawLabel(r.label || "") || "—";
    let sumText = "Configure";
    let sumActive = false;

    if (masterRow) {
      const mSlot = slotByKey.get(masterRow.key);
      const mTxt = rowTxt(masterRow);
      if (mSlot && typeof mSlot.on_value === "number" && typeof mSlot.off_value === "number") {
        if (masterRow.value === mSlot.off_value) {
          sumText = mTxt;
        } else {
          const parts = [mTxt, ...childRows.slice(0, 2).map(rowTxt)];
          sumText = parts.join(" · ");
          sumActive = masterRow.value === mSlot.on_value;
        }
      } else {
        sumText = mTxt;
      }
    } else {
      const minSl = (panel.slots || []).find((sl) => sl.role === "min" && byKey.has(sl.key));
      const maxSl = (panel.slots || []).find((sl) => sl.role === "max" && byKey.has(sl.key));
      const togSl = (panel.slots || []).find((sl) => sl.role === "toggle" && typeof sl.on_value === "number" && typeof sl.off_value === "number" && childRows.some((r) => r.key === sl.key));
      if (minSl && maxSl) {
        sumText = `${rowTxt(byKey.get(minSl.key))} – ${rowTxt(byKey.get(maxSl.key))}`;
      } else if (togSl) {
        const tr = byKey.get(togSl.key);
        const tTxt = rowTxt(tr);
        if (tr.value === togSl.off_value) {
          sumText = tTxt;
        } else {
          const second = childRows.find((r) => r.key !== tr.key);
          sumText = second ? `${tTxt} · ${rowTxt(second)}` : tTxt;
          sumActive = tr.value === togSl.on_value;
        }
      } else if (panel.sub_kind === "fps_list" && childRows.length >= 2 && childRows.every((r) => rowTxt(r).toLowerCase().endsWith(" fps"))) {
        sumText = `${childRows.map((r) => rowTxt(r).slice(0, -4).trim()).join(" / ")} fps`;
      } else if (!childRows.length) {
        const nestedParts = items
          .filter((it) => it.kind === "nested")
          .map((it) => (it.summary && it.summary.text) ? `${it.label}: ${it.summary.text}` : it.label);
        if (nestedParts.length) sumText = nestedParts.join(" · ");
      } else if (childRows.length === 1) {
        sumText = rowTxt(childRows[0]);
      } else if (childRows.length >= 2) {
        const vals = childRows.map(rowTxt);
        if (vals[0].length <= 16 && vals.every((v) => v === vals[0])) {
          sumText = `All ${vals[0]}`;
        } else if (vals.length === 2) {
          sumText = `${vals[0]} · ${vals[1]}`;
        } else {
          sumText = `${vals[0]} · ${vals[1]} …`;
        }
      }
    }

    return {
      endIdx,
      headLabel: topLabel,
      summary: { text: sumText, active: sumActive },
      nodes,
      keys: [...ownedKeys],
      guide: headLine.guide || (masterRow ? { affects: masterRow.affects || "", brief: masterRow.ai_brief || masterRow.help || "", detailed: masterRow.guide || "" } : null),
    };
  };
  let skipUntil = 0;
  let emittedCross = false;
  lines.forEach((l, i) => {
    if (i < skipUntil) return;
    if (crossMat && "head" in l && fnMenuHeadingEnd(i) === null && !extractMyDialGrid(i)) {
      const ext = extractDialWheelPanel(i) || extractCustomKeyControls(i);
      if (ext) {
        if (!emittedCross) { out.push(modeWrap); emittedCross = true; }
        if (crossModeOn) { skipUntil = ext.endIdx; return; }
      }
    }
    if ("key" in l) {
      if (skipZebraKeys.has(l.key)) return;
      if (cleanMode && !view.only) {
        const flatIq = drawFlatSingleSlotIqBlock(i);
        if (flatIq) {
          out.push(...flatIq.nodes);
          skipUntil = flatIq.endIdx;
          return;
        }
        if (l.fold_id && typeof isWebDetailActive === "function" && isWebDetailActive()) {
          const sm = drawSubmenuBlock(i);
          if (sm) {
            const mdLabel = sm.headLabel;
            const fk = JSON.stringify([where, g.name, l.fold_id]);
            const blockChanged = sm.keys.some((k) => byKey.get(k)?.changed);
            const sumText = (sm.summary && sm.summary.text) ? sm.summary.text : "Configure";
            const mdRow = el("div", {
              class: "row custom-md-row" + (blockChanged ? " changed" : ""),
              "data-depth": String(l.depth || 0),
              "data-md-key": fk,
              tabindex: "-1",
              style: { "--depth": String(l.depth || 0) },
              title: `${mdLabel}: ${sumText} (select or press → to edit in the right pane)`,
            },
            el("div", { class: "name" }, el("strong", {}, (blockChanged ? "✏ " : "") + mdLabel)),
            el("div", { class: "ctl head-summary" + (sm.summary && sm.summary.active ? " active" : "") + (blockChanged ? " changed" : "") }, `${sumText}  ›`));
            mdRow._customPanel = { key: fk, label: mdLabel, tab: where, group: g.name, guide: sm.guide, summary: sm.summary, nodes: sm.nodes, changed: blockChanged, keys: sm.keys };
            mdRow.addEventListener("click", () => {
              if (typeof selectWebCustomPanelRow === "function") selectWebCustomPanelRow(mdRow, mdRow._customPanel);
              if (typeof setWebPaneFocus === "function") setWebPaneFocus("central");
            });
            out.push(mdRow);
            skipUntil = sm.endIdx;
            return;
          }
        }
      }
      if (hiddenInternal(l.key)) {
        if (l.open_memories && l.menu_label) {
          out.push(noRecordRow({ no_record: l.menu_label, depth: l.depth, open_memories: true, open_label: l.open_label }));
        }
      } else {
        const curRow = byKey.get(l.key);
        const rowNode = drawRow({ ...curRow, depth: l.depth });
        if (l.open_memories && state && state.memories) {
          const ctlEl = rowNode.querySelector(".ctl");
          if (ctlEl) {
            ctlEl.append(" ", el("button", {
              class: "small",
              type: "button",
              title: `Open ${state.memories} to view, edit and compare every stored setting`,
              onclick: () => { memView.bank = "dial"; memOpen(); },
            }, l.open_label || `Open ${state.memories} ›`));
          }
        }
        if (l.fold_id) {
          const fk = JSON.stringify([where, g.name, l.fold_id]);
          const folded = xp.rowFolds.has(fk);
          rowNode.classList.add("rowownfold");
          if (folded) rowNode.classList.add("folded");
          rowNode.dataset.fold = fk;
          const nameEl = rowNode.querySelector(".name");
          let caret = null;
          const show = () => {
            const nowFolded = xp.rowFolds.has(fk);
            rowNode.classList.toggle("folded", nowFolded);
            if (caret) {
              caret.textContent = nowFolded ? "⏵" : "⏷";
              caret.setAttribute("aria-expanded", String(!nowFolded));
            }
          };
          const setFolded = (wantFolded) => {
            if (wantFolded) xp.rowFolds.add(fk); else xp.rowFolds.delete(fk);
            if (typeof saveWebFolds === "function") saveWebFolds();
            show();
            foldRows(rowNode.parentElement);
          };
          if (nameEl) {
            caret = el("button", {
              class: "small caret-btn",
              type: "button",
              "aria-expanded": String(!folded),
              title: "Click to fold or show the settings under this row",
              onclick: (ev) => {
                ev.stopPropagation();
                setFolded(!xp.rowFolds.has(fk));
              },
            }, folded ? "⏵" : "⏷");
            nameEl.prepend(caret, " ");
          }
          rowNode._show = show;
          rowNode._setFolded = setFolded;
        }
        out.push(rowNode);
        if (cleanMode && !view.only && !showHidden && l.fold_id && curRow && Array.isArray(curRow.orientations) && curRow.orientations.length
          && curRow.collapse_orient_children) {
          const orientKeys = new Set();
          for (const o of curRow.orientations) {
            if (o.h_key) orientKeys.add(o.h_key);
            if (o.up_key) orientKeys.add(o.up_key);
            if (o.down_key) orientKeys.add(o.down_key);
          }
          let j = i + 1;
          while (j < lines.length && !("more" in lines[j]) && !("mode" in lines[j]) && lines[j].depth > l.depth) {
            if ("key" in lines[j] && !orientKeys.has(lines[j].key) && !hiddenInternal(lines[j].key)) {
              out.push(drawRow({ ...byKey.get(lines[j].key), depth: lines[j].depth }));
            }
            j += 1;
          }
          skipUntil = j;
        }
      }
    }
    else if ("screen" in l) out.push(...screenBlock(l, g, where, byKey, cleanMode, showHidden));
    else if ("no_record" in l) out.push(noRecordRow(l));
    else if ("head" in l && l.open_memories && !holds(i) && state && state.memories) {
      out.push(noRecordRow({ no_record: l.head, depth: l.depth, open_memories: true, open_label: l.open_label }));
      skipUntil = endOfHeading(i);
    }
    else if (!holds(i)) return;
    else if ("head" in l) {
      const drawCopyBlock = (startIdx) => {
      const headLine = lines[startIdx];
      const copyPanel = findUiPanel("copy_form", String(headLine.head || "").trim());
      if (!copyPanel || !Array.isArray(copyPanel.slots) || !copyPanel.slots.length) return null;
      const endIdx = endOfHeading(startIdx);
      const slotByKey = new Map(copyPanel.slots.map((sl) => [sl.key, sl]));
      const entries = [];
      let starEntry = null;
      let summaryRow = null;
      let selectors = 0;
      let starCount = 0;
      // Follow exact `lines` (`row_at`) order per ADR 30 rather than hardcoding Copy field slots.
      for (const m of lines.slice(startIdx + 1, endIdx)) {
        if (!("key" in m) || hiddenInternal(m.key)) continue;
        const r = byKey.get(m.key);
        const sl = r && slotByKey.get(r.key);
        if (!sl) continue;
        if (sl.role === "star") {
          if (typeof sl.on_value !== "number" || typeof sl.off_value !== "number") continue;
          starCount += 1;
          const item = { row: r, tag: sl.tag || "", onVal: sl.on_value, offVal: sl.off_value };
          if (starEntry) starEntry.items.push(item);
          else {
            starEntry = { kind: "stars", items: [item] };
            entries.push(starEntry);
          }
        } else {
          selectors += 1;
          if (!summaryRow || sl.group === "summary") summaryRow = r;
          entries.push({ kind: "sel", row: r, label: sl.label || r.name });
        }
      }
      if (!selectors || !starCount) return null;
      const mkRow = (lbl, r) => el("tr", { "data-nav-stop": "row", "data-nav-id": `copy:${r.key}` }, el("th", { class: r.changed ? "changed" : "" }, lbl + (r.changed ? " ✏" : "")), el("td", {}, compactSelect(r, false)));
      const starRowLbl = copyPanel.caption || "Rating";
      const trows = entries.map((e) => (e.kind === "stars"
        ? el("tr", { "data-nav-stop": "row", "data-nav-id": "copy:stars" }, el("th", {}, starRowLbl), el("td", {}, makeStarBar(e.items, false)))
        : mkRow(e.label, e.row)));
      const wrap = el("div", { class: "pfc-wrap", "data-depth": String(headLine.depth + 1), style: { "--depth": String(headLine.depth + 1) } },
        el("table", { class: "egrid pfc-tbl" }, el("tbody", {}, ...trows)));
      const sumText = summaryRow ? stripRawLabel(summaryRow.label || "") : "";
      return { endIdx, summary: sumText ? { text: sumText, active: false } : null, nodes: [wrap] };
    };
    const drawBrightnessBlock = (startIdx) => {
      const headLine = lines[startIdx];
      const head = String(headLine.head || "").trim();
      const bPanel = findUiPanel("brightness", head);
      if (!bPanel || !bPanel.setup_key || !bPanel.manual_key) return null;
      const endIdx = endOfHeading(startIdx);
      let setupR = null, manualR = null;
      for (const m of lines.slice(startIdx + 1, endIdx)) {
        if (!("key" in m)) return null;
        const r = byKey.get(m.key);
        if (!r) return null;
        if (r.key === bPanel.setup_key) setupR = r;
        else if (r.key === bPanel.manual_key) manualR = r;
      }
      if (!setupR || !manualR) return null;
      const setupLbl = stripRawLabel(setupR.label || "");
      const isMan = (Array.isArray(bPanel.auto_values) && bPanel.auto_values.length)
        ? !bPanel.auto_values.includes(setupR.value)
        : setupLbl.toLowerCase() === "manual";
      const trows = [el("tr", { "data-nav-stop": "row", "data-nav-id": `bright:${setupR.key}` }, el("th", { class: setupR.changed ? "changed" : "" }, (setupR.row_leaf || "Mode") + (setupR.changed ? " ✏" : "")), el("td", {}, compactSelect(setupR, false)))];
      if (isMan || manualR.changed) {
        trows.push(el("tr", { "data-nav-stop": "row", "data-nav-id": `bright:${manualR.key}` }, el("th", { class: manualR.changed ? "changed" : "" }, "Manual Brightness" + (manualR.changed ? " ✏" : "")), el("td", {}, compactSelect(manualR, false))));
      }
      const wrap = el("div", { class: "bright-wrap", "data-depth": String(headLine.depth + 1), style: { "--depth": String(headLine.depth + 1) } },
        el("table", { class: "egrid" }, el("tbody", {}, ...trows)));
      const sumText = isMan ? `Manual · ${stripRawLabel(manualR.label || "")}` : setupLbl;
      return { endIdx, summary: { text: sumText, active: isMan }, nodes: [wrap] };
    };
    const drawRecMediaBlock = (startIdx) => {
      const headLine = lines[startIdx];
      if (!headLine || !rmHeading || String(headLine.head || "").trim() !== rmHeading || (headLine.depth || 0) !== 0) return null;
      let endIdx = endOfHeading(startIdx);
      while (lines[endIdx] && "head" in lines[endIdx] && (lines[endIdx].depth || 0) === 0 && String(lines[endIdx].head || "").trim() === rmHeading) {
        endIdx = endOfHeading(endIdx);
      }
      const isRmStill = (r) => !!(iqSpec && iqSpec.rec_media_still_key && r.key === iqSpec.rec_media_still_key);
      const isRmMovie = (r) => !!(iqSpec && iqSpec.rec_media_movie_key && r.key === iqSpec.rec_media_movie_key);
      const isRmAutoSwitch = (r) => !!(iqSpec && iqSpec.auto_switch_key && r.key === iqSpec.auto_switch_key);
      const rmKeys = Array.isArray(iqSpec && iqSpec.rec_media_keys) ? iqSpec.rec_media_keys : [];
      const rmRank = (r) => {
        const idx = rmKeys.indexOf(r.key);
        if (idx >= 0) return idx;
        if (isRmStill(r)) return rmKeys.length;
        if (isRmMovie(r)) return rmKeys.length + 1;
        if (isRmAutoSwitch(r)) return rmKeys.length + 2;
        return rmKeys.length + 3;
      };
      const seenKeys = new Set();
      const rmRows = [];
      for (const m of lines.slice(startIdx + 1, endIdx)) {
        if (!("key" in m) || hiddenInternal(m.key) || seenKeys.has(m.key)) continue;
        const r = byKey.get(m.key);
        if (!r) continue;
        seenKeys.add(m.key);
        rmRows.push(r);
      }
      if (!rmRows.length) return null;
      rmRows.sort((a, b) => rmRank(a) - rmRank(b));
      const isRmSlot = (r) => isRmStill(r) || isRmMovie(r);
      const rmCnt = rmRows.filter(isRmSlot).length;
      const trows = rmRows.map((r) => {
        const isRm = isRmSlot(r);
        const lbl = isRm && rmCnt >= 2
          ? (isRmStill(r) ? "Recording Media (Still)" : "Recording Media (Movie)")
          : (isRm ? "Recording Media" : String(r.row_leaf || r.name || ""));
        return el("tr", { "data-nav-stop": "row", "data-nav-id": `rm:${r.key}` },
          el("th", { class: r.changed ? "changed" : "", title: r.full_name || r.name }, (r.changed ? "✏ " : "") + lbl),
          el("td", {}, compactSelect(r, false)));
      });
      if (g.image_quality_link) {
        const lnk = g.image_quality_link;
        const lName = lnk.name || "Image Quality";
        const lTip = "Open " + [lnk.open_tab, lnk.open_group, lName].filter(Boolean).join(" › ");
        trows.push(el("tr", { "data-nav-stop": "row", "data-nav-id": "rm:image_quality_settings" },
          el("th", {}, lName),
          el("td", {}, el("button", {
            type: "button",
            class: "small rm-cross-link",
            title: lTip,
            onclick: () => openCrossMenuLink(lnk),
          }, `${lName} ›`))));
      }
      const stillR = rmRows.find(isRmStill) || rmRows[0];
      const movieR = rmRows.find((r) => !isRmStill(r) && isRmMovie(r));
      const stillTxt = stripRawLabel(stillR.label || "") || "—";
      const isSort = isRmSortActive(stillR);
      const sumText = (movieR && stripRawLabel(movieR.label || "") !== stillTxt)
        ? `Still: ${stillTxt} · Movie: ${stripRawLabel(movieR.label || "") || "—"}`
        : stillTxt;
      const wrap = el("div", { class: "rm-wrap", "data-depth": String((headLine.depth || 0) + 1), style: { "--depth": String((headLine.depth || 0) + 1) } },
        el("table", { class: "egrid rm-tbl" }, el("tbody", {}, ...trows)));
      return { endIdx, summary: { text: sumText, active: isSort }, nodes: [wrap] };
    };
    const m = (cleanMode && !view.only)
        ? (drawHoldMatrix(i) || drawFnMenuGrid(i) || drawMyDialGrid(i) || drawDialWheelPanel(i) || drawImageQualityBlock(i) || drawRecMediaBlock(i) || drawCodecSettingsBlock(i) || drawCustomKeyPanel(i) || drawPresetFocusZoom(i) || drawFocusAreaLimit(i) || drawCopyBlock(i) || drawStarRatingBlock(i) || drawChecklistBlock(i) || drawDispScreenBlock(i) || drawPlaybackFilterBlock(i) || drawTimeCodeUserBitBlock(i) || drawIntervalBulbBlock(i) || drawRegFlashBlock(i) || drawZebraCustomBlock(i) || drawFilePreviewBlock(i) || drawBrightnessBlock(i) || drawSubmenuBlock(i))
        : null;
      if (m && typeof isWebDetailActive === "function" && isWebDetailActive()) {
        const mdLabel = (m.headLabel || l.head);
        const fk = rowFoldKey(where, g.name, l);
        const ownedKeys = Array.isArray(m.keys) && m.keys.length
          ? m.keys
          : lines.slice(i, m.endIdx).filter((x) => "key" in x).map((x) => x.key);
        const blockChanged = ownedKeys.some((k) => byKey.get(k)?.changed)
          || (!!iqHeading && String(mdLabel).trim() === iqHeading && !!(g.recording_media && g.recording_media.changed));
        const sumText = (m.summary && m.summary.text) ? m.summary.text : "Configure";
        const mdRow = el("div", {
          class: "row custom-md-row" + (blockChanged ? " changed" : ""),
          "data-depth": String(l.depth || 0),
          "data-md-key": fk,
          tabindex: "-1",
          style: { "--depth": String(l.depth || 0) },
          title: `${mdLabel}: ${sumText} (select or press → to edit in the right pane)`,
        },
        el("div", { class: "name" }, el("strong", {}, (blockChanged ? "✏ " : "") + mdLabel)),
        el("div", { class: "ctl head-summary" + (m.summary && m.summary.active ? " active" : "") + (blockChanged ? " changed" : "") }, `${sumText}  ›`));
        mdRow._customPanel = { key: fk, label: mdLabel, tab: where, group: g.name, guide: m.guide || l.guide || null, summary: m.summary, nodes: m.nodes, changed: blockChanged, keys: ownedKeys };
        mdRow.addEventListener("click", () => {
          if (typeof selectWebCustomPanelRow === "function") selectWebCustomPanelRow(mdRow, mdRow._customPanel);
          if (typeof setWebPaneFocus === "function") setWebPaneFocus("central");
        });
        out.push(mdRow);
        skipUntil = m.endIdx;
        return;
      }
      out.push(rowHead(m && m.headLabel ? { ...l, head: m.headLabel } : l, g, where, m && m.summary));
      if (m) {
        out.push(...m.nodes);
        skipUntil = m.endIdx;
      }
    }
    else if ("mode" in l) out.push(el("div", { class: "row rowmore rowmode", "data-depth": 0, title: `The rows below are in the camera's menu in ${l.name} mode only` }, el("div", { class: "name" }, l.mode)));
    else out.push(el("div", { class: "row rowmore", "data-depth": 0, title: "The settings whose row in the camera's menu is not known yet" }, el("div", { class: "name" }, l.more)));
  });
  return out;
}

/** A row of the camera's menu a settings file does not hold (`Line::NoRecord`, the window's dimmed static line):
 *  its camera label with the "Camera only" chip, the window's hover, nothing to open, edit or compare. */

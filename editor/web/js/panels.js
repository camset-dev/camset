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
  const regPair = (regRow) => {
    const opts = regRow.options || [];
    const find = (re) => opts.find(([, label]) => re.test(String(label || "").trim().toLowerCase()));
    const r = find(/^(registered|on)$/), u = find(/^(not registered|off)$/);
    return (r && u) ? [r[0], u[0]] : null;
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
  const classifyHoldCompanion = (rawName) => {
    const trimmed = String(rawName || "").trim();
    const stripped = trimmed.replace(/^Recall [Cc]ustom hold:\s*/, "").trim();
    switch (stripped.toLowerCase()) {
      case "iso auto minimum": return { parent: "ISO", label: "ISO AUTO Min", trigger: "iso_auto" };
      case "iso auto maximum": return { parent: "ISO", label: "ISO AUTO Max", trigger: "iso_auto" };
      case "spot size": return { parent: "Metering Mode", label: "Spot size", trigger: "spot" };
      case "cont. bracket setting":
      case "drive mode bracket multi": return { parent: "Drive Mode", label: "Cont. Bracket", trigger: "cont_bracket" };
      case "single bracket setting":
      case "drive mode bracket single": return { parent: "Drive Mode", label: "Single Bracket", trigger: "single_bracket" };
      case "wb bracket setting":
      case "drive mode bracket white balance": return { parent: "Drive Mode", label: "WB Bracket", trigger: "wb_bracket" };
      case "dro bracket setting":
      case "drive mode bracket dro": return { parent: "Drive Mode", label: "DRO Bracket", trigger: "dro_bracket" };
      case "bracket order":
      case "drive mode bracket order": return { parent: "Drive Mode", label: "Bracket Order", trigger: "any_bracket" };
      case "continuous speed (remembered)": return { parent: "Drive Mode", label: "Cont. Speed", trigger: "cont_shooting" };
      case "exposure step": return { parent: "Exposure Comp.", label: "Exposure step", trigger: "expert_always" };
      default: return null;
    }
  };
  const holdTriggerMatches = (trigger, parentLabel) => {
    const low = String(parentLabel || "").trim().toLowerCase();
    switch (trigger) {
      case "iso_auto": return low === "auto" || low === "iso auto";
      case "spot": return low === "spot" || low.startsWith("spot:") || low.startsWith("spot ");
      case "cont_bracket": return low.includes("cont. bracket");
      case "single_bracket": return low.includes("single bracket");
      case "wb_bracket": return low.includes("wb bracket");
      case "dro_bracket": return low.includes("dro bracket");
      case "any_bracket": return low.includes("bracket");
      case "cont_shooting": return low.includes("cont. shooting") || low.includes("speed prior");
      default: return false;
    }
  };
  const drawHoldMatrix = (startIdx) => {
    const headDepth = lines[startIdx].depth;
    let endIdx = startIdx + 1;
    while (endIdx < lines.length) {
      const m = lines[endIdx];
      if ("more" in m || "mode" in m || m.depth <= headDepth) break;
      endIdx += 1;
    }
    // Keep child sub-headings containing `: registered` toggles or companion/bracket rows (e.g. Cont./Single Bracket).
    let idx = startIdx + 1;
    while (idx < endIdx) {
      const m = lines[idx];
      if ("head" in m && m.depth === headDepth + 1) {
        let subEnd = idx + 1;
        while (subEnd < endIdx) {
          if ("head" in lines[subEnd] && lines[subEnd].depth <= headDepth + 1) break;
          subEnd += 1;
        }
        const hasRegOrComp = lines.slice(idx + 1, subEnd).some((x) => {
          if (!("key" in x)) return false;
          const row = byKey.get(x.key);
          if (!row) return false;
          const nm = row.full_name || row.name || "";
          return nm.endsWith(": registered") || !!classifyHoldCompanion(nm) || !!classifyHoldCompanion(row.name || "");
        });
        if (!hasRegOrComp) { endIdx = idx; break; }
        idx = subEnd;
        continue;
      }
      idx += 1;
    }
    const holdOrder = [], byHoldParam = new Map(), paramNames = [], used = new Set();
    let curHold = "";
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if ("head" in m && m.depth === headDepth + 1) curHold = m.head;
      else if ("key" in m && curHold) {
        const r = byKey.get(m.key);
        if (!r || !r.name.endsWith(": registered")) continue;
        if (!regPair(r)) return null;
        if (!holdOrder.includes(curHold)) holdOrder.push(curHold);
        const param = r.name.slice(0, -": registered".length);
        if (!paramNames.includes(param)) paramNames.push(param);
        used.add(m.key);
        byHoldParam.set(`${curHold}\u0000${param}`, { reg: r, regSlot: null, val: null });
      }
    }
    if (holdOrder.length >= 2) {
      for (const m of lines.slice(startIdx + 1, endIdx)) {
        if (!("key" in m) || used.has(m.key)) continue;
        const r = byKey.get(m.key);
        if (!r || r.kind !== "slots" || !Array.isArray(r.slots)) continue;
        const mArr = /^Recall [Cc]ustom hold:\s*(.+?)\s+registered$/.exec(r.full_name || r.name || "");
        if (!mArr) continue;
        if (!regPair(r)) return null;
        const param = mArr[1].trim();
        if (!param) continue;
        if (!paramNames.includes(param)) paramNames.push(param);
        used.add(m.key);
        holdOrder.forEach((h, hi) => {
          const k = `${h}\u0000${param}`;
          if (!byHoldParam.has(k)) {
            byHoldParam.set(k, { reg: r, regSlot: r.slots.find((sl) => sl.index === hi) || null, val: null });
          }
        });
      }
    }
    curHold = "";
    const hold1Order = new Map();
    const displayByParam = new Map();
    const sliceValLines = lines.slice(startIdx + 1, endIdx);
    for (let li = 0; li < sliceValLines.length; li++) {
      const m = sliceValLines[li];
      if ("head" in m && m.depth === headDepth + 1) curHold = holdOrder.includes(m.head) ? m.head : "";
      else if ("key" in m && curHold) {
        const r = byKey.get(m.key);
        const canon = r ? (r.full_name || r.name) : "";
        if (!r || canon.endsWith(": registered")) continue;
        let matchedParam = byHoldParam.has(`${curHold}\u0000${canon}`) ? canon : null;
        if (!matchedParam && r.name && byHoldParam.has(`${curHold}\u0000${r.name}`)) matchedParam = r.name;
        if (matchedParam) {
          byHoldParam.get(`${curHold}\u0000${matchedParam}`).val = r;
          used.add(m.key);
          if (curHold === holdOrder[0]) {
            if (!hold1Order.has(matchedParam)) hold1Order.set(matchedParam, li);
            if (r.name && !displayByParam.has(matchedParam)) displayByParam.set(matchedParam, r.name);
          }
        }
      }
    }
    if (holdOrder.length < 2 || paramNames.length < 2) return null;
    paramNames.sort((a, b) => {
      const ha = hold1Order.has(a), hb = hold1Order.has(b);
      if (ha !== hb) return ha ? -1 : 1;
      return ha ? hold1Order.get(a) - hold1Order.get(b) : 0;
    });
    const subsByParam = new Map();
    let curSubHead = "";
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if ("head" in m && m.depth === headDepth + 1) { curSubHead = m.head; continue; }
      if (!("key" in m) || used.has(m.key)) continue;
      const r = byKey.get(m.key);
      if (!r) continue;
      const spec = classifyHoldCompanion(r.full_name || r.name) || classifyHoldCompanion(r.name);
      if (!spec || !paramNames.includes(spec.parent)) continue;
      let list = subsByParam.get(spec.parent);
      if (!list) { list = []; subsByParam.set(spec.parent, list); }
      if (r.kind === "slots" && Array.isArray(r.slots)) {
        const slots = holdOrder.map((_, hi) => ({ row: r, slot: r.slots.find((sl) => sl.index === hi) || null }));
        list.push({ label: spec.label, trigger: spec.trigger, slots });
        used.add(m.key);
      } else {
        const hi = curSubHead ? holdOrder.indexOf(curSubHead) : -1;
        if (hi >= 0) {
          let sub = list.find((s) => s.label === spec.label && s.trigger === spec.trigger);
          if (!sub) { sub = { label: spec.label, trigger: spec.trigger, slots: Array(holdOrder.length).fill(null) }; list.push(sub); }
          if (!sub.slots[hi]) sub.slots[hi] = { row: r, slot: null };
          used.add(m.key);
        } else if (r.internal || (r.place && /\b4\b/.test(r.place))) {
          used.add(m.key);
        }
      }
    }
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
          return !!(cell && cell.val && holdTriggerMatches(sub.trigger, cell.val.label || ""));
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
        const { reg, regSlot, val } = cell;
        const pair = regPair(reg);
        if (!pair) return el("td", { class: "weak" }, "—");
        const [regV, unregV] = pair;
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
            const pPair = parentReg ? regPair(parentReg) : null;
            const parentChecked = !!(pPair && (parentRegSlot ? parentRegSlot.value : parentReg.value) === pPair[0]);
            const parentMatches = !!(parentCell && parentCell.val && holdTriggerMatches(sub.trigger, parentCell.val.label || ""));
            const off = !parentChecked || (!parentMatches && sub.trigger !== "expert_always");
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
  const classifySurface = (name) => {
    const tail = String(name || "").includes(": ") ? String(name).split(": ", 2)[1] : String(name || "");
    const low = tail.toLowerCase();
    if (low.includes("dial") || low.includes("wheel")) return "Dials";
    if (low.includes("focus hold") || low.includes("lens") || low.includes("ring")) return "Lens";
    if (low.includes("multi-slc") || low.includes("joystick") || low.includes("d-pad")
      || low.split(/[^a-z0-9]+/).some((w) => ["center", "up", "down", "left", "right"].includes(w))) return "D-Pad";
    if (low.includes("custom button 5") || /\bc5\b/.test(low) || /\bfront\b/.test(low)) return "Front";
    if (low.includes("custom button 1") || low.includes("custom button 2") || low.includes(" c1") || low.includes(" c2")
      || low.startsWith("c1") || low.startsWith("c2") || low.includes("product showcase") || low.includes("background defocus")
      || low.includes("movie") || low.includes("rec ") || low.includes("shutter") || low.includes("top")) return "Top";
    return "Rear";
  };
  const shortCtrlName = (name) => {
    const tail = (String(name || "").includes(": ") ? String(name).split(": ", 2)[1] : String(name || "")).trim();
    const trimmed = tail.replace(/ (?:Button|Btn)$/i, "").trim();
    const m = /^Custom Button (\d+)$/i.exec(trimmed);
    return m ? `C${m[1]}` : trimmed;
  };
  const parseFnSlot = (name, headLabel) => {
    const raw = String(name || "").trim();
    const idx = raw.indexOf(": ");
    if (idx >= 0) {
      const prefix = raw.slice(0, idx).trim();
      const tail = raw.slice(idx + 2).trim();
      const m = /^(upper|lower)\s+([1-6])$/i.exec(tail);
      if (m) return { prefix, lower: m[1].toLowerCase() === "lower", slot: Number(m[2]) - 1 };
    }
    const parts = raw.split(" / ").map((p) => p.trim());
    if (parts.length === 3 && /^[1-6]$/.test(parts[2])) {
      const mm = /^(.*?)\b(upper|lower)$/i.exec(parts[1]);
      if (mm) {
        const mode = mm[1].trim();
        const prefix = mode ? `${parts[0]} (${mode})` : parts[0];
        return { prefix, lower: mm[2].toLowerCase() === "lower", slot: Number(parts[2]) - 1 };
      }
    }
    const m = /^(upper|lower)\s+([1-6])$/i.exec(raw);
    return m ? { prefix: String(headLabel || "").trim(), lower: m[1].toLowerCase() === "lower", slot: Number(m[2]) - 1 } : null;
  };
  const shortFnPrefix = (prefix, headLabel) => {
    const m = /\(([^)]+)\)\s*$/.exec(prefix);
    return m ? m[1].trim() : (prefix.replace(headLabel, "").trim() || prefix);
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
  const fnHeadingBase = (h) => {
    if (Array.isArray(h.path) && h.path.length) return String(h.path[h.path.length - 1] || "").trim();
    return String(h.head || "").replace(/\s*\([^()]+\)\s*$/, "").trim();
  };
  const extractFnMenuSingle = (idx) => {
    const h = lines[idx];
    if (!h || !("head" in h)) return null;
    const end = endOfHeading(idx);
    const entries = [];
    const extra = [];
    let matched = 0;
    for (const m of lines.slice(idx + 1, end)) {
      if (!("key" in m) || hiddenInternal(m.key)) { extra.push(m); continue; }
      const r = byKey.get(m.key);
      const parsed = r && parseFnSlot(r.name, h.head);
      if (!parsed) { extra.push(m); continue; }
      matched += 1;
      entries.push({ r, parsed, head: h.head });
    }
    if (matched < 6) return null;
    return { endIdx: end, entries, extraLines: extra, base: fnHeadingBase(h) };
  };
  const extractFnMenuBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const first = extractFnMenuSingle(startIdx);
    if (!first) return null;
    let endIdx = first.endIdx;
    const allEntries = [...first.entries];
    const extraLines = [...first.extraLines];
    let coalesced = 1;
    while (endIdx < lines.length && "head" in lines[endIdx] && lines[endIdx].depth === headLine.depth) {
      if (fnHeadingBase(lines[endIdx]).toLowerCase() !== first.base.toLowerCase()) break;
      const next = extractFnMenuSingle(endIdx);
      if (!next) break;
      coalesced += 1;
      allEntries.push(...next.entries);
      extraLines.push(...next.extraLines);
      endIdx = next.endIdx;
    }
    const groupsMap = new Map();
    for (const { r, parsed, head } of allEntries) {
      if (!groupsMap.has(parsed.prefix)) {
        groupsMap.set(parsed.prefix, {
          prefix: parsed.prefix,
          label: shortFnPrefix(parsed.prefix, head),
          upper: Array(6).fill(null),
          lower: Array(6).fill(null),
        });
      }
      const grp = groupsMap.get(parsed.prefix);
      if (parsed.lower) { if (!grp.lower[parsed.slot]) grp.lower[parsed.slot] = r; }
      else if (!grp.upper[parsed.slot]) grp.upper[parsed.slot] = r;
    }
    const fnGroups = [...groupsMap.values()];
    const headLabel = (coalesced > 1 || (fnGroups.length >= 2 && first.base && headLine.head !== first.base))
      ? first.base
      : null;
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

  const SURFACES = ["Rear", "D-Pad", "Top", "Front", "Lens", "Dials"];
  const isCustomKeyOrDialHeading = (headLabel) => {
    const low = String(headLabel || "").toLowerCase();
    if (low.includes("my dial") || low.includes("fn menu") || low.includes("function menu")) return false;
    if (["dial setup", "wheel setup", "wheel lock", "dial lock", "ev comp", "av/tv", "z. speed", "zoom speed", "rating set"]
      .some((k) => low.includes(k))) return false;
    return low.includes("custom key") || (low.includes("dial") && low.includes("set"));
  };
  const hasPhysicalControlNoun = (name) => {
    const low = String(name || "").toLowerCase();
    if (low.startsWith("my dial") || low.includes("separate m mode")) return false;
    if (["dial setup", "wheel setup", "wheel lock", "dial lock", "ev comp", "av/tv"]
      .some((k) => low.includes(k))) return false;
    if (low.startsWith("custom key")) return true;
    const tail = low.includes(": ") ? low.split(": ", 2)[1] : low;
    return ["button", " btn", "dial", "wheel", "ring", "joystick", "multi-slc",
      "af-on", "ael", "shutter", "c1", "c2", "c3", "c4", "c5", "c6", "c7"]
      .some((w) => tail.includes(w));
  };
  const isCustomControlRow = (r, underCkHeading = false) => {
    if (!r || (r.tree && r.tree.length)) return false;
    const nm = String(r.full_name || r.name || "").trim();
    if (!hasPhysicalControlNoun(nm)) return false;
    if (r.kind === "choice" && Array.isArray(r.options)) {
      const n = r.options.length;
      const isDial = /(dial|wheel)/i.test(nm);
      if (n >= 15) return true;
      if (n >= 10 && (isDial || underCkHeading)) return true;
    }
    return !!(underCkHeading && r.kind === "fixed" && r.sampled);
  };
  const resolvePanelSurfaces = (controls) => {
    const tailOf = (r) => (String(r.name || "").includes(": ") ? String(r.name).split(": ", 2)[1] : String(r.name || "")).trim().toLowerCase();
    const hasC6 = controls.some((c) => tailOf(c.row).includes("custom button 6"));
    if (hasC6) {
      controls.forEach((c) => {
        const t = tailOf(c.row);
        if (t.includes("custom button 5") || t.includes("custom button 6") || t.includes("custom button 7")) c.surface = "Top";
      });
      return;
    }
    const idxAel = controls.findIndex((c) => {
      const t = tailOf(c.row);
      return t.includes("ael") || t.includes("af-on");
    });
    const idxC34 = controls.findIndex((c) => {
      const t = tailOf(c.row);
      return t.includes("custom button 3") || t.includes("custom button 4") || t.includes("fn ");
    });
    if (idxAel >= 0 && idxC34 >= 0 && idxAel < idxC34) {
      controls.forEach((c, i) => {
        const t = tailOf(c.row);
        if (t.includes("movie") || t.includes("custom button 1")) c.surface = i < idxC34 ? "Rear" : "Top";
      });
    }
  };
  const makePickCell = (r, { followHint = false, dimmed = false } = {}) => {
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
      const hint = followHint && /^follow custom$/i.test(sv.trim()) ? " (↳ Still)" : "";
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
  const parseMyDialSlot = (name) => {
    const trimmed = String(name || "").trim();
    const idx = trimmed.indexOf(": ");
    if (idx >= 0) {
      const pfx = trimmed.slice(0, idx).trim().toLowerCase();
      const rest = trimmed.slice(idx + 2).trim();
      const m = /^my dial (\d+)$/.exec(pfx);
      if (m && Number(m[1]) >= 1 && Number(m[1]) <= 3 && rest) return { dialName: rest, slot: Number(m[1]) - 1 };
    }
    const parts = trimmed.split(" / ").map((p) => p.trim());
    if (parts.length === 3 && parts[0].toLowerCase().startsWith("my dial")) {
      const slot = Number(parts[2]);
      if (Number.isInteger(slot) && slot >= 1 && slot <= 3 && parts[1]) return { dialName: parts[1], slot: slot - 1 };
    }
    return null;
  };
  const extractMyDialGrid = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const dialRows = [];
    const extraLines = [];
    let matched = 0;
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      const parsed = r && parseMyDialSlot(r.name);
      if (!parsed) { extraLines.push(m); continue; }
      matched += 1;
      let existing = dialRows.find((d) => d.dialName.toLowerCase() === parsed.dialName.toLowerCase());
      if (!existing) { existing = { dialName: parsed.dialName, slots: [null, null, null] }; dialRows.push(existing); }
      if (!existing.slots[parsed.slot]) existing.slots[parsed.slot] = r;
    }
    if (matched < 6 || dialRows.length < 2) return null;
    return { headLine, headDepth, endIdx, dialRows, extraLines };
  };
  const drawMyDialGrid = (startIdx) => {
    const ext = extractMyDialGrid(startIdx);
    if (!ext) return null;
    const { headDepth, endIdx, dialRows, extraLines } = ext;
    const wrap = el("div", { class: "mydial-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      el("div", { class: "small weak" }, "Temporary dial assignments toggled by a custom key; shared across Still, Movie, and S&Q."),
      el("div", { class: "scrollx" }, el("table", { class: "egrid mydial-tbl" },
        el("thead", {}, el("tr", {}, el("th", {}, "Dial / Wheel"), el("th", {}, "My Dial 1"), el("th", {}, "My Dial 2"), el("th", {}, "My Dial 3"))),
        el("tbody", {}, ...dialRows.map((dr) => el("tr", { "data-nav-stop": "row", "data-nav-id": `mydial:${dr.dialName}` },
          el("th", { scope: "row" }, dr.dialName),
          ...dr.slots.map((sl) => el("td", {}, sl ? makePickCell(sl) : el("span", { class: "weak" }, "—")))))))));
    return { endIdx, summary: { text: "Shared across Still & Movie", active: false }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const parseDialSlot = (name) => {
    const tail = (String(name || "").includes(": ") ? String(name).split(": ", 2)[1] : String(name || "")).trim();
    const isOther = /other modes/i.test(tail);
    const dialLabel = tail
      .replace(/ \((?:M mode|other modes)(?:, movie)?\)/ig, "")
      .replace(/ \(movie\)/ig, "")
      .trim();
    return { dialLabel, isOther };
  };
  const extractDialWheelPanel = (startIdx) => {
    const headLine = lines[startIdx];
    if (!isCustomKeyOrDialHeading(headLine.head)) return null;
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const controls = [];
    const dialRows = [];
    const extraLines = [];
    let separateRow = null;
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (isCustomControlRow(r, true)) {
        if (classifySurface(r.name) !== "Dials") return null;
        controls.push({ row: r, surface: "Dials", short: shortCtrlName(r.name) });
        const { dialLabel, isOther } = parseDialSlot(r.name);
        let existing = dialRows.find((d) => d.dialLabel.toLowerCase() === dialLabel.toLowerCase());
        if (!existing) { existing = { dialLabel, mRow: null, otherRow: null }; dialRows.push(existing); }
        if (isOther) { if (!existing.otherRow) existing.otherRow = r; }
        else if (!existing.mRow) existing.mRow = r;
        continue;
      }
      if (r && Array.isArray(r.options) && r.options.length === 2 && /separate m mode/i.test(r.name || "") && !separateRow) {
        separateRow = r;
        continue;
      }
      extraLines.push(m);
    }
    const hasRich = controls.some((c) => Array.isArray(c.row.options) && c.row.options.length >= 10);
    if (!hasRich || controls.length < 4 || dialRows.length < 2) return null;
    return {
      headLine, headDepth, endIdx, controls, dialRows, separateRow, extraLines,
      hasOtherCol: dialRows.some((d) => !!d.otherRow),
    };
  };
  const separateOnOffPair = (sepRow) => {
    const reg = regPair(sepRow);
    if (reg) return reg;
    const opts = sepRow.options || [];
    const on = opts.find(([, l]) => /^on\b/i.test(String(l || "").trim()));
    const off = opts.find(([, l]) => /^off\b/i.test(String(l || "").trim()));
    return (on && off) ? [on[0], off[0]] : null;
  };
  const drawDialWheelPanel = (startIdx) => {
    const ext = extractDialWheelPanel(startIdx);
    if (!ext) return null;
    const { headLine, headDepth, endIdx, controls, dialRows, separateRow, extraLines, hasOtherCol } = ext;
    const modeLabel = customKeyModeLabel(headLine.head, controls[0]?.row?.name || "", []);
    const activeMenu = curMenu() || "";
    const activeIsMovie = /^(movie|s&q)/i.test(activeMenu);
    const panelIsMovie = /^movie$/i.test(modeLabel);
    const matchesActive = !!activeMenu && (activeIsMovie === panelIsMovie);
    const summaryText = panelIsMovie
      ? (matchesActive ? "Movie & S&Q (Active menu mode)" : "Movie & S&Q")
      : (activeIsMovie ? "Stills only (Setup lists both Still & Movie)" : "Stills");
    const headControls = [el("span", { class: "mode-badge" + (matchesActive ? " on" : "") }, panelIsMovie ? "Movie & S&Q" : "Stills")];
    let separated = true;
    if (separateRow) {
      const pair = separateOnOffPair(separateRow);
      if (pair) {
        const [onV, offV] = pair;
        separated = separateRow.value === onV;
        const box = el("input", {
          type: "checkbox",
          disabled: !separateRow.editable,
          "aria-label": separateRow.name,
          onchange: () => setSetting(separateRow, { value: box.checked ? onV : offV }),
        });
        box.checked = separated;
        headControls.push(el("label", {
          class: "check" + (separateRow.changed ? " edit" : ""),
          title: "When checked, dials can be customized differently in M mode vs P/A/S modes.",
        }, box, (separateRow.changed ? " ✏ " : " ") + "Separate M mode and other modes"));
        if (!separated) headControls.push(el("span", { class: "small weak" }, "(Unchecked: Other modes follow M Mode)"));
      }
    }
    const wrap = el("div", { class: "dial-wheel-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      el("div", { class: "dial-wheel-head", ...(separateRow ? { "data-nav-stop": "row", "data-nav-id": `dialsep:${separateRow.key}` } : {}) }, ...headControls),
      panelIsMovie ? el("div", { class: "small weak" }, 'Movie dial slots set to "Follow Custom" inherit your Stills dial assignment until customized here.') : null,
      el("div", { class: "scrollx" }, el("table", { class: "egrid dial-wheel-tbl" },
        el("thead", {}, el("tr", {},
          el("th", {}, "Dial / Wheel"),
          el("th", {}, hasOtherCol ? (panelIsMovie ? "Movie / S&Q M" : "M Mode") : (panelIsMovie ? "Movie / S&Q Dial" : "Assigned Function")),
          hasOtherCol ? el("th", {}, "Other Modes (P / A / S)") : null)),
        el("tbody", {}, ...dialRows.map((dr) => el("tr", { "data-nav-stop": "row", "data-nav-id": `dial:${modeLabel}:${dr.dialLabel}` },
          el("th", { scope: "row" }, dr.dialLabel),
          el("td", {}, dr.mRow ? makePickCell(dr.mRow, { followHint: panelIsMovie }) : el("span", { class: "weak" }, "—")),
          hasOtherCol ? el("td", {}, dr.otherRow ? makePickCell(dr.otherRow, { followHint: panelIsMovie, dimmed: !separated }) : el("span", { class: "weak" }, "—")) : null))))));
    return { endIdx, summary: { text: summaryText, active: matchesActive }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const drawPresetFocusZoom = (startIdx) => {
    const headLine = lines[startIdx];
    if (String(headLine.head || "").trim().toLowerCase() !== "preset focus/zoom") return null;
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
  const starCount = (lbl) => {
    const m = String(lbl || "").match(/★/g);
    return (m && m.length >= 1 && m.length <= 5) ? m.length : null;
  };
  const checkboxPair = (r) => {
    if (!r || !Array.isArray(r.options) || r.options.length !== 2) return null;
    const aV = r.options[0][0], bV = r.options[1][0];
    const aT = stripRawLabel(r.options[0][1]), bT = stripRawLabel(r.options[1][1]);
    const aL = aT.toLowerCase(), bL = bT.toLowerCase();
    if (aL.includes("timeout") || bL.includes("timeout")
      || (aL === "yes" && bL === "no") || (aL === "no" && bL === "yes")
      || (aL === "set once" && bL === "never set") || (aL === "never set" && bL === "set once")) return null;
    const isPos = (l) => ["allowed", "allowed (ticked)", "allow", "do not restrict", "not limited", "mode not limited",
      "ticked", "checked", "included in disp cycle", "valid", "registered", "on", "iso on", "enable", "enabled"].includes(l) || l.endsWith(" valid");
    const isNeg = (l) => ["excluded", "restrict", "not allow", "limited", "mode limited",
      "not ticked", "unchecked", "not included", "invalid", "not registered", "off", "iso off", "disable", "disabled"].includes(l) || l.endsWith(" invalid");
    if (isPos(aL) && isNeg(bL)) return [aV, bV];
    if (isPos(bL) && isNeg(aL)) return [bV, aV];
    if (starCount(aT) && !aL.includes("off") && (bL === "★off" || isNeg(bL))) return [aV, bV];
    if (starCount(bT) && !bL.includes("off") && (aL === "★off" || isNeg(aL))) return [bV, aV];
    if (aL === "★off" && isNeg(bL)) return [aV, bV];
    if (bL === "★off" && isNeg(aL)) return [bV, aV];
    return null;
  };
  const allowRestrictPair = (r) => checkboxPair(r) || regPair(r);
  const ratingStarTag = (r) => {
    const low = String(r.name || "").toLowerCase();
    const opts = r.options || [];
    const hasStarVal = opts.some(([, l]) => {
      const t = stripRawLabel(l);
      return !t.toLowerCase().includes("off") && starCount(t);
    });
    if (low.includes("★off") || low.endsWith("rating off") || low.endsWith("off selecting")
      || (opts.some(([, l]) => stripRawLabel(l).toLowerCase() === "★off") && !hasStarVal)) {
      return "★OFF";
    }
    let cnt = starCount(r.name);
    if (!cnt) {
      const m = /\brating\s+([1-5])\b/.exec(low);
      if (m) cnt = Number(m[1]);
    }
    if (!cnt) {
      for (const [, l] of opts) {
        const t = stripRawLabel(l);
        if (!t.toLowerCase().includes("off")) {
          const sc = starCount(t);
          if (sc) { cnt = sc; break; }
        }
      }
    }
    return cnt ? "★".repeat(cnt) : null;
  };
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
    if (head !== "Rating Set(Custom Key)" && head !== "Target Img (Rating)" && head !== "Copy") return null;
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const items = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      const tag = r && ratingStarTag(r);
      const pair = r && checkboxPair(r);
      if (!tag || !pair) { extraLines.push(m); continue; }
      items.push({ row: r, tag, onVal: pair[0], offVal: pair[1] });
    }
    if (items.length < 4) return null;
    const onCnt = items.filter((it) => it.row.value === it.onVal).length;
    const starBar = makeStarBar(items, false);
    starBar.setAttribute("data-nav-stop", "row");
    starBar.setAttribute("data-nav-id", `stars:${head}`);
    const wrap = el("div", { class: "star-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      head === "Copy" ? el("div", { class: "fal-cap" }, "Target Img (Rating)") : null,
      starBar);
    return { endIdx, summary: { text: `${onCnt} of ${items.length} active`, active: onCnt > 0 }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const cleanChecklistLabel = (head, rawName) => {
    let s = String(rawName || "").trim();
    if (head === "Drive Mode Limit") s = s.replace(/^Drive Mode Limit\s*/i, "");
    else if (head === "Different Set for Still/Mv") s = s.replace(/^(?:Different Set for Still\/Mv|Separate Movie)\s*/i, "");
    else if (head === "Recog Trgt Select Set") s = s.replace(/^Recog Trgt Select(?: Set)?\s*/i, "");
    else if (head === "Recog. Part Sel. Settings") {
      const idx = s.lastIndexOf("Recog. Part Sel. Settings");
      if (idx >= 0) s = s.slice(idx + "Recog. Part Sel. Settings".length);
    } else if (head === "Auto") s = s.replace(/^Auto Recog\. Target\s*/i, "");
    s = s.replace(/^\[[^\]]*\]\s*/, "").replace(/^:\s*/, "").trim();
    return s || String(rawName || "").trim();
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
    let summaryWord = null;
    let caption = null;
    let minItems = 4;
    if (head === "Drive Mode Limit") summaryWord = "allowed";
    else if (head === "Different Set for Still/Mv") {
      summaryWord = "separate";
      caption = "Checked settings keep separate values between Still and Movie/S&Q";
    } else if (head === "Recog Trgt Select Set") { summaryWord = "enabled"; minItems = 3; }
    else if (head === "Recog. Part Sel. Settings") { summaryWord = "enabled"; minItems = 2; }
    else if (head === "Auto" && Array.isArray(headLine.path) && headLine.path[0] === "Recognition Target") {
      summaryWord = "enabled";
      caption = "Subjects active when Recognition Target is set to Auto";
      minItems = 3;
      let j = startIdx + 1;
      while (j < endIdx && "key" in lines[j] && lines[j].depth > headDepth) j += 1;
      endIdx = j;
    } else return null;
    const items = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      const pair = r && checkboxPair(r);
      if (!pair) { extraLines.push(m); continue; }
      items.push({ row: r, short: cleanChecklistLabel(head, r.name), onVal: pair[0], offVal: pair[1] });
    }
    if (items.length < minItems) return null;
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
  const timeoutPair = (r) => {
    if (!r || !Array.isArray(r.options) || r.options.length !== 2) return null;
    const ti = r.options.findIndex(([, l]) => stripRawLabel(l).toLowerCase().includes("timeout"));
    return ti >= 0 ? [r.options[1 - ti][0], r.options[ti][0]] : null;
  };
  const dispScopeAndKey = (rawName) => {
    const low = String(rawName || "").toLowerCase();
    const scope = (low.includes("still shoot") || low.includes("still disp") || low.endsWith(" still") || low.includes("custom1 still") || low.includes("custom2 still") || low.includes("custom3 still"))
      ? "Still"
      : (low.includes("movie shoot") || low.includes("movie disp") || low.endsWith(" movie")) ? "Movie" : "Generic";
    const cSlot = (low.includes("custom 1") || low.includes("custom1") || low.includes("customize1")) ? "custom1"
      : (low.includes("custom 2") || low.includes("custom2") || low.includes("customize2")) ? "custom2"
      : (low.includes("custom 3") || low.includes("custom3") || low.includes("customize3")) ? "custom3" : null;
    const subPart = cSlot ? ((low.includes("histogram") || low.includes("histgram")) ? "Histogram" : low.includes("level") ? "Level" : null) : null;
    let canon = cSlot;
    if (!canon) {
      if (low.includes("all info")) canon = "all";
      else if (low.includes("no disp") || low.includes("no info")) canon = "none";
      else if (low.includes("histogram") && low.includes("level")) canon = "hist_level";
      else if (low.includes("histogram") || low.includes("histgram")) canon = "hist";
      else if (low.includes("level")) canon = "level";
      else if (low.includes("viewfinder")) canon = "vf";
      else if (low.includes("monitor off")) canon = "moff";
      else canon = low;
    }
    return { scope, canon, subPart };
  };
  const cleanDispLabel = (rawName, scope, multiScope) => {
    let s = String(rawName || "").trim().replace(/^(?:Monitor:|Finder:|Valid DISP Mode)\s*/i, "");
    s = s.replace(/^(?:Still Shoot Monitor|Still Shoot Finder|Movie Shoot Monitor|Movie Shoot Finder|Shoot Monitor|Shoot Finder|Still|Movie)\s*/i, "").trim();
    const map = { "all info": "Display All Info.", "no info": "No Disp. Info.", "for viewfinder": "For viewfinder",
      "monitor off": "Monitor Off", "histogram level": "Histogram & Level", "histogram&level": "Histogram & Level",
      "customize1": "Custom 1", "custom1": "Custom 1", "customize2": "Custom 2", "custom2": "Custom 2", "customize3": "Custom 3", "custom3": "Custom 3" };
    const pretty = map[s.toLowerCase()] || s.replace(/^:\s*/, "").trim();
    return (multiScope && scope !== "Generic") ? `${scope}: ${pretty}` : pretty;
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
    const head = String(headLine.head || "").trim();
    if ((head !== "Monitor" && head !== "Finder") || !Array.isArray(headLine.path) || !String(headLine.path[0] || "").startsWith("DISP ")) return null;
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const activeSelectors = [], rawEntries = [], timeouts = [], subToggles = [], extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (!r) { extraLines.push(m); continue; }
      if (r.kind === "choice" && Array.isArray(r.options) && r.options.length >= 4 && String(r.name || "").toLowerCase().includes("disp mode")) {
        activeSelectors.push(r);
        continue;
      }
      const { scope, canon, subPart } = dispScopeAndKey(r.name);
      if (timeoutPair(r)) { timeouts.push({ scope, canon, row: r }); continue; }
      const pair = checkboxPair(r);
      if (pair) {
        if (subPart) subToggles.push({ scope, canon, part: subPart, row: r, pair });
        else rawEntries.push({ row: r, scope, canon, pair });
        continue;
      }
      extraLines.push(m);
    }
    if (rawEntries.length < 3) return null;
    const scopesSeen = new Set(rawEntries.map((e) => e.scope));
    const multiScope = scopesSeen.size > 1;
    const entries = rawEntries.map((e) => {
      let toIdx = timeouts.findIndex((t) => t.scope === e.scope && t.canon === e.canon);
      if (toIdx < 0) toIdx = timeouts.findIndex((t) => t.canon === e.canon);
      const timeoutRow = toIdx >= 0 ? timeouts.splice(toIdx, 1)[0].row : null;
      const customToggles = [];
      for (let i = subToggles.length - 1; i >= 0; i--) {
        if (subToggles[i].canon === e.canon && (subToggles[i].scope === e.scope || !multiScope)) customToggles.unshift(subToggles.splice(i, 1)[0]);
      }
      return { ...e, label: cleanDispLabel(e.row.name, e.scope, multiScope), timeoutRow, customToggles };
    });
    for (const t of timeouts) extraLines.push({ key: t.row.key, depth: headDepth + 1 });
    for (const st of subToggles) extraLines.push({ key: st.row.key, depth: headDepth + 1 });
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
  const filterEnablePair = (r) => {
    const p = checkboxPair(r);
    if (p) return p;
    if (r && Array.isArray(r.options) && r.options.length === 2
      && stripRawLabel(r.options[0][1]).toLowerCase() === "not ticked" && !ratingStarTag(r)) {
      return [r.options[1][0], r.options[0][0]];
    }
    return null;
  };
  const drawPlaybackFilterBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    if (String(headLine.head || "").trim() !== "Playback Filter Condition" || headDepth !== 0) return null;
    const endIdx = endOfHeading(startIdx);
    const ORDER = [
      ["date", "Date"], ["folder", "Folder"], ["contents", "Still Images/Movies"],
      ["still_fmt", "Still Image File Format"], ["movie_fmt", "Movie File Format"], ["rating", "Rating"],
      ["protect", "Protect"], ["shot_mark", "Shot Mark"], ["ftp", "FTP Transfer Status"],
      ["smf", "Smartphone Trans State"], ["voice", "Voice Memo"],
    ];
    const classify = (r) => {
      const low = String(r.name || "").toLowerCase();
      if (low.includes("date")) return "date";
      if (low.includes("folder")) return "folder";
      if (low.includes("still images/movies") || low.includes("contents type") || low.includes("content type")) return "contents";
      if (low.includes("still image file format") || low.includes("still format") || (low.includes("file format") && low.includes("still"))) return "still_fmt";
      if (low.includes("movie file format") || low.includes("movie format") || (low.includes("file format") && low.includes("movie"))) return "movie_fmt";
      if (low.includes("rating") || low.includes("raiting")) return "rating";
      if (low.includes("protect")) return "protect";
      if (low.includes("shot mark") || low.includes("shotmark")) return "shot_mark";
      if (low.includes("ftp transfer")) return "ftp";
      if (low.includes("smartphone") || low.includes("smf transfer")) return "smf";
      if (low.includes("voice memo")) return "voice";
      return null;
    };
    const internalFlags = [], extraRows = [], customKeyStars = [], enables = new Map(), valRows = new Map(), cardArr = new Map(), fStars = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) continue;
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (!r) continue;
      const low = String(r.name || "").toLowerCase();
      if (low.endsWith(" never set") || low.endsWith(" not set")) { internalFlags.push(r); continue; }
      if (low.startsWith("rating set(custom key)") || (low.includes("is valid rating") && low.includes("selecting"))) {
        internalFlags.push(r);
        continue;
      }
      const kind = classify(r);
      if (!kind) { extraRows.push(r); continue; }
      if (r.kind === "slots" && (kind === "date" || kind === "folder")) { if (!cardArr.has(kind)) cardArr.set(kind, r); continue; }
      if (r.kind === "fixed" && (!r.options || r.options.length <= 1)) { internalFlags.push(r); continue; }
      if (kind === "rating") {
        if (low.includes("(box)") || low.includes("is valid playback filter raiting")) {
          const ep = filterEnablePair(r);
          if (ep && !enables.has("rating")) { enables.set("rating", { row: r, pair: ep }); continue; }
        }
        const tag = ratingStarTag(r), pair = checkboxPair(r);
        if (tag && pair) {
          if (!fStars.some((it) => it.tag === tag)) fStars.push({ row: r, tag, onVal: pair[0], offVal: pair[1] });
          else extraRows.push(r);
          continue;
        }
      }
      const looksBox = low.includes("(box)") || low.startsWith("is valid playback filter")
        || (Array.isArray(r.options) && r.options.length === 2 && stripRawLabel(r.options[0][1]).toLowerCase() === "not ticked");
      if (looksBox && !enables.has(kind)) {
        const ep = filterEnablePair(r);
        if (ep) { enables.set(kind, { row: r, pair: ep }); continue; }
      }
      const excl = checkboxPair(r);
      if (excl && !enables.has(kind) && (low.includes("exclusion") || low.includes("valid"))) { enables.set(kind, { row: r, pair: excl }); continue; }
      if (!valRows.has(kind)) valRows.set(kind, []);
      valRows.get(kind).push(r);
    }
    const rankStar = (t) => ({ "★": 0, "★★": 1, "★★★": 2, "★★★★": 3, "★★★★★": 4, "★OFF": 5 }[t] ?? 6);
    fStars.sort((a, b) => rankStar(a.tag) - rankStar(b.tag));
    const criteria = [];
    for (const [k, label] of ORDER) {
      const en = enables.get(k) || null, vs = valRows.get(k) || [], arr = cardArr.get(k) || null, st = k === "rating" ? fStars : [];
      if (!en && !vs.length && !arr && !st.length) continue;
      criteria.push({ key: k, label, enable: en, valRows: vs, arr, stars: st });
    }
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
    if (customKeyStars.length) trs.push(el("tr", { "data-nav-stop": "row", "data-nav-id": "pfc:ckstars" }, el("td", { class: "small weak" }, "Custom Key Rating Set"), el("td", {}, makeStarBar(customKeyStars, false))));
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
  const parseIqRow = (r) => {
    if (!r) return null;
    const s = String(r.full_name || r.name || "").trim();
    const m = /^(.*?)\s*\(([^()]+)\)$/.exec(s);
    if (m) {
      const prefix = m[1].trim();
      const tag = m[2].trim().toLowerCase();
      if (!prefix) return null;
      if (tag === "one slot" || tag === "stills" || tag === "single / simult.") return { prefix, col: "std" };
      if (tag === "slot 1" || tag === "slot 1 stills") return { prefix, col: "s1" };
      if (tag === "slot 2" || tag === "slot 2 stills") return { prefix, col: "s2" };
    }
    const low = s.toLowerCase();
    if (low === "file format") {
      const opts = Array.isArray(r.options) ? r.options : [];
      const hasXavc = opts.some(([, l]) => String(l || "").includes("XAVC"));
      const hasStill = opts.some(([, l]) => /\b(?:RAW|JPEG|HEIF)\b/i.test(String(l || "")));
      if (hasXavc || !hasStill) return null;
      return { prefix: "File Format", col: "std" };
    }
    const plain = {
      "raw file type": "RAW File Type",
      "jpeg quality": "JPEG Quality",
      "heif quality": "HEIF Quality",
      "jpeg/heif quality": "JPEG/HEIF Quality",
      "jpeg image size": "JPEG Image Size",
      "heif image size": "HEIF Image Size",
      "jpeg/heif image size": "JPEG/HEIF Image Size",
    };
    return plain[low] ? { prefix: plain[low], col: "std" } : null;
  };
  const buildImageQualityCard = (matrixRows, extraLines, endIdx, headDepth, fk, hasDualSlots) => {
    const rmRow = hasDualSlots
      ? (g.recording_media
        || (g.rows || []).find((r) => !r.internal && Array.isArray(r.options) && r.options.some(([, l]) => stripRawLabel(l) === "Sort Recording"))
        || (g.rows || []).find((r) => !r.internal && !/movie|#1/i.test(String(r.full_name || r.name || "")) && Array.isArray(r.options) && r.options.some(([, l]) => stripRawLabel(l) === "Slot 1") && r.options.some(([, l]) => stripRawLabel(l) === "Slot 2")))
      : null;
    const jhRow = (g.rows || []).find((r) => !r.internal && /^jpeg\/heif switch$/i.test(String(r.name || "")) && Array.isArray(r.options) && r.options.some(([, l]) => /^HEIF/i.test(stripRawLabel(l))));
    const rmLabel = rmRow ? stripRawLabel(rmRow.label) : "";
    const isSort = hasDualSlots && rmLabel === "Sort Recording";
    const isHeif = jhRow ? /^HEIF/i.test(stripRawLabel(jhRow.label)) : null;

    let showAll = xp.iqAll.has(fk);
    const separateJh = matrixRows.some((r) => /^JPEG Quality$/i.test(r.label)) && matrixRows.some((r) => /^HEIF Quality$/i.test(r.label));
    const visRows = matrixRows.filter((r) => {
      if (showAll || !separateJh) return true;
      if ([r.std, r.s1, r.s2].some((x) => x && x.changed)) return true;
      if (isHeif === true) return !/^JPEG /i.test(r.label);
      if (isHeif === false) return !/^HEIF /i.test(r.label);
      return true;
    });

    const gateFor = (r) => {
      const up = String((r && stripRawLabel(r.label)) || "").toUpperCase();
      if (!up || up === "—") return { raw: true, jh: true };
      const raw = up.includes("RAW");
      const jh = up.includes("JPEG") || up.includes("HEIF");
      return (!raw && !jh) ? { raw: true, jh: true } : { raw, jh };
    };
    const fmtRow = matrixRows.find((r) => /^file format$/i.test(r.label)) || matrixRows[0];
    const gStd = gateFor(fmtRow && fmtRow.std), gS1 = gateFor(fmtRow && fmtRow.s1), gS2 = gateFor(fmtRow && fmtRow.s2);
    const nonSortHeader = (all) => {
      if (all) return "Single / Simult.";
      if (rmLabel === "Slot 1") return "Slot 1";
      if (rmLabel === "Slot 2") return "Slot 2";
      if (rmLabel === "Simult. Recording") return "Slot 1 & 2";
      return "Value";
    };
    const cols = !hasDualSlots
      ? [["std", "Value", gStd]]
      : showAll
        ? [["std", nonSortHeader(true), gStd], ["s1", "Slot 1", gS1], ["s2", "Slot 2", gS2]]
        : isSort
          ? [["s1", "Slot 1", gS1], ["s2", "Slot 2", gS2]]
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
      isHeif !== null ? el("span", { class: "mode-badge" }, isHeif ? "Format: HEIF" : "Format: JPEG") : null,
      showToggle ? el("label", { class: "check small" },
        el("input", { type: "checkbox", checked: showAll, onchange: (e) => { if (e.target.checked) xp.iqAll.add(fk); else xp.iqAll.delete(fk); redraw(); } }),
        hasDualSlots ? " All columns" : " Show JPEG & HEIF") : null,
    ].filter(Boolean);
    const topBar = topBarKids.length ? el("div", { class: "iq-bar", ...((rmRow || showToggle) ? { "data-nav-stop": "row", "data-nav-id": `iqbar:${fk}` } : {}) }, ...topBarKids) : null;
    const tbl = el("table", { class: "egrid iq-tbl" },
      el("thead", {}, el("tr", {}, el("th", {}, "Parameter"), ...cols.map(([, hdr]) => el("th", {}, hdr)))),
      el("tbody", {}, ...visRows.map((mr) => {
        const low = mr.label.toLowerCase();
        const isRawRow = low.includes("raw");
        const isJhRow = low.includes("quality") || low.includes("image size");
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
        ? el("tr", { "data-nav-stop": "row", "data-nav-id": "iq:rec_media_settings" },
            el("th", {}, "Rec. Media Settings"),
            el("td", { colspan: String(cols.length) },
              el("button", {
                type: "button",
                class: "small iq-cross-link",
                title: "Open Shooting › Media › Rec. Media Settings",
                onclick: () => openCrossMenuLink(g.rec_media_link),
              }, "Rec. Media Settings ›")))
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
    if (String(headLine.head || "").trim() !== "Image Quality Settings" || headDepth !== 0) return null;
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
      const parsed = parseIqRow(r);
      if (!parsed) { extraLines.push(m); continue; }
      if (parsed.col === "std") stdCnt += 1;
      else if (parsed.col === "s1") s1Cnt += 1;
      else if (parsed.col === "s2") s2Cnt += 1;
      let mr = matrixRows.find((x) => x.label.toLowerCase() === parsed.prefix.toLowerCase());
      if (!mr) { mr = { label: parsed.prefix, std: null, s1: null, s2: null }; matrixRows.push(mr); }
      if (!mr[parsed.col]) mr[parsed.col] = r;
      else extraLines.push(m);
    }
    const hasDualSlots = stdCnt >= 2 && s1Cnt >= 2 && s2Cnt >= 2;
    const isSingleSlot = stdCnt >= 3 && s1Cnt === 0 && s2Cnt === 0;
    if (!hasDualSlots && !isSingleSlot) return null;
    const fk = headLine.fold_id ? foldKey(g, where, headLine.fold_id) : `${g.name}:ImageQualitySettings`;
    return buildImageQualityCard(matrixRows, extraLines, endIdx, headDepth, fk, hasDualSlots);
  };
  const drawFlatSingleSlotIqBlock = (startIdx) => {
    const firstLine = lines[startIdx];
    if (!firstLine || !("key" in firstLine) || (firstLine.depth || 0) !== 0 || hiddenInternal(firstLine.key)) return null;
    const firstParsed = parseIqRow(byKey.get(firstLine.key));
    if (!firstParsed || firstParsed.col !== "std" || firstParsed.prefix !== "File Format") return null;
    const matrixRows = [];
    let endIdx = startIdx;
    while (endIdx < lines.length) {
      const m = lines[endIdx];
      if (!("key" in m) || (m.depth || 0) !== 0) break;
      if (hiddenInternal(m.key)) { endIdx += 1; continue; }
      const r = byKey.get(m.key);
      const parsed = parseIqRow(r);
      if (!parsed || parsed.col !== "std") break;
      if (parsed.prefix === "File Format" && matrixRows.some((x) => x.label === "File Format")) break;
      if (!matrixRows.some((x) => x.label.toLowerCase() === parsed.prefix.toLowerCase())) {
        matrixRows.push({ label: parsed.prefix, std: r, s1: null, s2: null });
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
    const synHead = { head: "Image Quality Settings", depth: 0, path: ["Image Quality Settings"], at: [] };
    const fk = rowFoldKey(where, g.name, synHead);
    const built = buildImageQualityCard(matrixRows, [], endIdx, 0, fk, false);
    if (typeof isWebDetailActive === "function" && isWebDetailActive() && cleanMode && !view.only) {
      const iqChanged = matrixRows.some((mr) => mr.std && mr.std.changed) || !!(g.recording_media && g.recording_media.changed);
      return { endIdx, nodes: [makeCustomMdRow(synHead, "Image Quality Settings", built.summary, built.nodes, iqChanged, fk)] };
    }
    return { endIdx, nodes: [rowHead(synHead, g, where, built.summary), ...built.nodes] };
  };
  const drawCodecSettingsBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    const head = String(headLine.head || "").trim();
    const ckind = head === "Movie Settings" ? "movie" : head === "S&Q Settings" ? "sq" : head === "Time-lapse Settings" ? "tl" : null;
    if (!ckind || headDepth !== 0) return null;
    const ffRow = (g.rows || []).find((r) => !r.internal && Array.isArray(r.options) && /^(?:movie )?file format$/i.test(String(r.name || "")) && r.options.some(([, l]) => String(l).includes("XAVC")));
    if (!ffRow) return null;
    const endIdx = endOfHeading(startIdx);
    const codecs = [...new Set(ffRow.options.map(([, l]) => stripRawLabel(l)).filter(Boolean))].sort((a, b) => b.length - a.length);
    if (!codecs.length) return null;
    const activeCodec = stripRawLabel(ffRow.label) || "—";

    const parseCodecAndRates = (defName) => {
      const m = /\(([^()]+)\)\s*$/.exec(String(defName || "").trim());
      if (!m) return { codec: null, rates: [] };
      const paren = m[1].trim();
      const codec = codecs.find((c) => paren.includes(c)) || null;
      let rem = codec ? paren.replace(codec, " ") : paren;
      rem = rem.replace(/Time-lapse|S&Q|Movie/g, " ");
      const rates = [];
      for (const tok of rem.split(/[,/\s]+/)) {
        const t = tok.trim().toLowerCase();
        if (/^[0-9]+(?:\.[0-9]+)?p$/.test(t)) rates.push(t);
      }
      return { codec, rates };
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
      const dname = String(r.full_name || r.name || "").trim();
      const low = dname.toLowerCase();
      const { codec, rates } = parseCodecAndRates(dname);
      const derived = low.includes("active format");
      let rkind = "other";
      if (low.startsWith("rec frame rate")) rkind = "rec";
      else if (low.startsWith("s&q frame rate") || low.startsWith("frame rate")) rkind = "cap";
      else if (low.includes("interval time")) rkind = "iv";
      else if (low.startsWith("record setting")) rkind = "rs";
      entries.push({ row: r, rkind, codec, rates, derived });
    }
    if (!entries.length) return null;
    const taggedRecCodecs = new Set(entries.filter((e) => e.rkind === "rec" && !e.derived && e.codec).map((e) => e.codec));
    if (taggedRecCodecs.size > 0) {
      const missing = codecs.filter((c) => !taggedRecCodecs.has(c));
      const bareRec = entries.filter((e) => e.rkind === "rec" && !e.codec && !e.derived);
      if (missing.length === 1 && bareRec.length === 1 && ckind === "movie") bareRec[0].codec = missing[0];
      else if (!missing.length) for (const e of bareRec) e.derived = true;
    }

    const fk = headLine.fold_id ? foldKey(g, where, headLine.fold_id) : `${g.name}:${head}`;
    const showAll = xp.codecAll.has(fk);
    const hasTaggedRec = entries.some((e) => e.rkind === "rec" && e.codec);
    const hasTaggedRs = entries.some((e) => e.rkind === "rs" && e.codec);
    const recEntry = hasTaggedRec
      ? entries.find((e) => e.rkind === "rec" && !e.derived && e.codec === activeCodec)
      : entries.find((e) => e.rkind === "rec" && !e.derived);
    const capEntry = entries.find((e) => e.rkind === "cap" && e.codec === activeCodec)
      || entries.find((e) => e.rkind === "cap" && !e.codec);
    const ivEntry = entries.find((e) => e.rkind === "iv");
    const rateTokensFor = (lbl) => {
      const n = stripRawLabel(lbl).toLowerCase().replace("24 00p", "24.00p");
      if (n === "24.00p") return ["24.00p", "24p"];
      if (n === "60p" || n === "59.94p") return ["60p"];
      if (n === "50p") return ["50p", "60p"];
      if (n === "30p" || n === "29.97p") return ["30p"];
      if (n === "25p") return ["25p", "30p"];
      if (n === "24p" || n === "23.98p") return ["24p"];
      if (n === "120p" || n === "119.88p") return ["120p"];
      if (n === "100p") return ["100p", "120p"];
      return [];
    };
    const toks = recEntry ? rateTokensFor(recEntry.row.label) : [];
    const rsCodecList = hasTaggedRs ? entries.filter((e) => e.rkind === "rs" && e.codec === activeCodec) : entries.filter((e) => e.rkind === "rs");
    const rsEntry = !hasTaggedRs
      ? rsCodecList[0]
      : (rsCodecList.length
        ? (toks.map((t) => rsCodecList.find((e) => e.rates.includes(t))).find(Boolean)
          || entries.find((e) => e.rkind === "rs" && !e.codec))
        : null);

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
    const hasTagged = entries.some((e) => e.codec);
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
  const tcOnOffVal = (r, wantOn) => {
    const pair = regPair(r) || checkboxPair(r);
    if (pair) return wantOn ? pair[0] : pair[1];
    return null;
  };
  const tcIsOffLabel = (lbl) => {
    const low = stripRawLabel(lbl).toLowerCase();
    return low === "off" || low === "not ticked" || low === "iso off" || low === "invalid" || low === "disable";
  };
  const drawTimeCodeUserBitBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const head = String(headLine.head || "").trim();
    if (headLine.depth !== 0 || (head !== "Time Code Preset" && head !== "User Bit Preset")) return null;
    const isUb = head === "User Bit Preset";
    const endIdx = endOfHeading(startIdx);
    const parts = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { if (!("head" in m)) extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (r) parts.push(r);
    }
    if (parts.length !== 4) return null;
    const slotNames = isUb ? ["byte 1", "byte 2", "byte 3", "byte 4"] : ["hour", "minute", "second", "frame"];
    const ordered = [null, null, null, null];
    for (const r of parts) {
      const low = String(r.full_name || r.name || "").toLowerCase();
      const idx = slotNames.findIndex((tok) => isUb ? low.endsWith(tok) : low.includes(tok));
      if (idx >= 0 && !ordered[idx]) ordered[idx] = r;
    }
    const slots = ordered.every(Boolean) ? ordered : [...parts].sort((a, b) => (a.record_id || a.key).localeCompare(b.record_id || b.key));
    const tcFmtRow = !isUb && (g.rows || []).find((x) => !x.internal
      && /^(?:tc\/ub:\s*)?time code format$/i.test(String(x.full_name || x.name || "").trim())
      && Array.isArray(x.options)
      && x.options.some(([, l]) => stripRawLabel(l).toLowerCase() === "df"));
    const isDf = !!(tcFmtRow && stripRawLabel(tcFmtRow.label).toLowerCase() === "df");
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
    if (headLine.depth !== 0 || (head !== "Interval Shoot Func." && head !== "BULB Timer Settings")) return null;
    const isBulb = head === "BULB Timer Settings";
    const endIdx = endOfHeading(startIdx);
    const items = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { if (!("head" in m)) extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (!r) continue;
      const low = String(r.full_name || r.name || "").toLowerCase();
      let fkind = "other";
      if ((low.endsWith("interval shooting") || low.endsWith("bulb timer") || (tcOnOffVal(r, true) !== null && (low.includes("bulb timer") || (low.includes("interval") && low.includes("mode")))))) fkind = "toggle";
      else if (low.includes("shooting start time") || low.endsWith("start time")) fkind = "start";
      else if (low.includes("shooting interval")) fkind = "interval";
      else if (low.includes("number of shots")) fkind = "shots";
      else if (low.includes("exposure time")) fkind = "exposure";
      items.push({ row: r, fkind });
    }
    if (!items.some((it) => it.fkind === "start" || it.fkind === "interval" || it.fkind === "exposure")) return null;
    const findIt = (k) => items.find((it) => it.fkind === k);
    const toggleIt = findIt("toggle");
    const masterOn = toggleIt ? !tcIsOffLabel(toggleIt.row.label) : true;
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
    if (head.toLowerCase() !== "reg. flash shooting set") return null;
    const endIdx = endOfHeading(startIdx);
    let ssToggle = null, isoToggle = null, ssMin = null, ssMax = null, flashIso = null, isoMin = null, isoMax = null;
    const extraLines = [];
    let matched = 0;
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { if (!("head" in m)) extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (!r) continue;
      const low = String(r.full_name || r.name || "").toLowerCase();
      const opts = r.options || [];
      if (opts.length === 2 && (low.includes("ss range") || low.includes("shutter speed range")) && !ssToggle) { ssToggle = r; matched += 1; }
      else if (opts.length === 2 && (low.endsWith("iso") || low.endsWith(": iso")) && checkboxPair(r) && !isoToggle) { isoToggle = r; matched += 1; }
      else if (opts.length !== 2 && (low.includes("shutter speed min") || (low.includes("ss range") && low.includes("min")) || low.endsWith("minimum speed")) && !ssMin) { ssMin = r; matched += 1; }
      else if (opts.length !== 2 && (low.includes("shutter speed max") || (low.includes("ss range") && low.includes("max")) || low.endsWith("maximum speed")) && !ssMax) { ssMax = r; matched += 1; }
      else if (!checkboxPair(r) && low.includes("iso auto min") && !isoMin) { isoMin = r; matched += 1; }
      else if (!checkboxPair(r) && low.includes("iso auto max") && !isoMax) { isoMax = r; matched += 1; }
      else if (!checkboxPair(r) && r !== isoToggle && (low.endsWith("iso") || low.endsWith(": iso") || low.includes("flash iso")) && !flashIso) { flashIso = r; matched += 1; }
      else extraLines.push(m);
    }
    if (matched < 3) return null;
    const ssOn = !!(ssToggle && !tcIsOffLabel(ssToggle.label));
    const isoOn = !!(isoToggle && !tcIsOffLabel(isoToggle.label));
    const ssOff = !!ssToggle && !ssOn;
    const isoOff = !!isoToggle && !isoOn;
    const isoAuto = !flashIso || stripRawLabel(flashIso.label).toUpperCase().includes("AUTO");
    const makeToggleChk = (r, title) => {
      const onV = tcOnOffVal(r, true), offV = tcOnOffVal(r, false);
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
        ssToggle ? makeToggleChk(ssToggle, "Shutter Speed Range") : el("span", { class: "small strong" }, "Shutter Speed Range"),
        ssMin ? el("span", { class: "small weak" }, "Min:") : null,
        ssMin ? compactSelect(ssMin, ssOff, ssOff) : null,
        ssMax ? el("span", { class: "small weak" }, "Max:") : null,
        ssMax ? compactSelect(ssMax, ssOff, ssOff) : null));
    }
    if (isoToggle || flashIso || isoMin || isoMax) {
      rowsEl.push(el("div", { class: "rflash-row", "data-nav-stop": "row", "data-nav-id": "rflash:iso" },
        isoToggle ? makeToggleChk(isoToggle, "ISO") : el("span", { class: "small strong" }, "ISO"),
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
        el("span", { class: "small note" }, "Shutter Speed Range & ISO values haven't been camera-proved on this body yet (view-only by default)."),
        el("button", { class: "small", type: "button", title: "Allow editing unproved settings in this file (Save and Write to camera still flag unchecked values)", onclick: () => act("unlock_unproved", { on: true }) }, "Unlock unproved edits")));
    }
    const card = el("div", { class: "rflash-card" }, ...rowsEl);
    const wrap = el("div", { class: "rflash-wrap", "data-depth": String(headLine.depth + 1), style: { "--depth": String(headLine.depth + 1) } },
      el("div", { class: "small weak" }, "Menu shows Shutter Speed Range and ISO as checkboxes; registered parameters open alongside each."),
      card);
    const sumText = (!ssToggle && !isoToggle)
      ? ([ssMin || ssMax ? "Shutter Speed Range" : null, flashIso || isoMin || isoMax ? "ISO" : null].filter(Boolean).join(" + ") || "None registered")
      : (ssOn && isoOn) ? "SS Range + ISO" : ssOn ? "Shutter Speed Range" : isoOn ? "ISO" : "None registered";
    return { endIdx, summary: { text: sumText, active: ssOn || isoOn }, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };
  const drawZebraCustomBlock = (startIdx) => {
    const headLine = lines[startIdx];
    const head = String(headLine.head || "").trim();
    const path0 = Array.isArray(headLine.path) ? String(headLine.path[0] || "") : "";
    if (!/^custom\b/i.test(head) || path0 !== "Zebra Level") return null;
    const endIdx = endOfHeading(startIdx);
    const subList = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { if (!("head" in m)) extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (r) subList.push({ r, depth: m.depth });
    }
    const zr = extractZebraRows(subList.map((x) => x.r));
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
    if (headLine.depth !== 0 || (head !== "File/Folder Settings" && head !== "File Settings")) return null;
    const isMovie = head === "File Settings";
    const endIdx = endOfHeading(startIdx);
    let prefixRow = null, folderRow = null, numRow = null;
    let fmtRow = null, titleRow = null, camIdRow = null, reelRow = null, camPosRow = null;
    const childNodes = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if ("key" in m) {
        if (hiddenInternal(m.key)) continue;
        const r = byKey.get(m.key);
        if (!r) continue;
        const low = String(r.full_name || r.name || "").toLowerCase();
        if ((low.includes("file name (prefix)") || low.endsWith("set file name")) && !prefixRow) prefixRow = r;
        else if (low.includes("folder name") && !folderRow) folderRow = r;
        else if (low.includes("file number") && !numRow) numRow = r;
        else if (low.includes("file name format") && !fmtRow) fmtRow = r;
        else if (low.includes("title name") && !titleRow) titleRow = r;
        else if (low.includes("camera id") && !camIdRow) camIdRow = r;
        else if ((low.includes("reel number") || low.endsWith(": reel")) && !reelRow) reelRow = r;
        else if (low.includes("camera position") && !camPosRow) camPosRow = r;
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
        fmtRow ? stripRawLabel(fmtRow.label) : "Standard",
        titleRow ? titleRow.label : "",
        camIdRow ? stripRawLabel(camIdRow.label) : "A",
        reelRow && typeof reelRow.value === "number" ? reelRow.value : 1,
        camPosRow ? stripRawLabel(camPosRow.label) : "C",
      )
      : stillsFilePreview(
        prefixRow ? prefixRow.label : "DSC",
        folderRow ? stripRawLabel(folderRow.label) : "Standard Form",
        numRow ? stripRawLabel(numRow.label) : "Series",
      );
    const wrap = el("div", { class: "fileprev-wrap", "data-depth": String(headLine.depth + 1), style: { "--depth": String(headLine.depth + 1) } },
      el("div", { class: "fileprev-pill" },
        el("span", { class: "small weak" }, "Preview:"),
        el("span", { class: "mono strong" }, preview)));
    return { endIdx, summary: { text: preview, active: false }, nodes: [wrap, ...childNodes] };
  };
  const drawFocusAreaLimit = (startIdx) => {
    const headLine = lines[startIdx];
    if (String(headLine.head || "").trim().toLowerCase() !== "focus area limit") return null;
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const items = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m)) { extraLines.push(m); continue; }
      if (hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      const pair = r && allowRestrictPair(r);
      if (!pair) { extraLines.push(m); continue; }
      const short = (String(r.name || "").includes(": ") ? String(r.name).split(": ", 2)[1] : String(r.name || "")).trim();
      items.push({ row: r, short, isTracking: /^tracking/i.test(short), allowVal: pair[0], restrictVal: pair[1] });
    }
    if (items.length < 4) return null;
    const afAreaRank = (lbl) => {
      const base = String(lbl || "").trim().toLowerCase().replace(/^tracking[:\s]+/, "");
      const table = {
        wide: 0, zone: 1, center: 2, "center fix": 2,
        "spot: xs": 3, "flexible spot xs": 3,
        "spot: s": 4, "flexible spot s": 4, "spot s": 4,
        "spot: m": 5, "flexible spot m": 5, "spot m": 5,
        "spot: l": 6, "flexible spot l": 6, "spot l": 6,
        "spot: xl": 7, "flexible spot xl": 7, "spot xl": 7,
        "flexible spot": 7,
        "expand spot": 8, "expand flexible spot": 8,
        "custom 1": 9, "custom 2": 10, "custom 3": 11, custom: 12,
      };
      return Object.prototype.hasOwnProperty.call(table, base) ? table[base] : 99;
    };
    items.sort((a, b) => (Number(a.isTracking) - Number(b.isTracking))
      || (afAreaRank(a.short) - afAreaRank(b.short))
      || a.short.toLowerCase().localeCompare(b.short.toLowerCase()));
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
    if (!isCustomKeyOrDialHeading(headLine.head) || extractDialWheelPanel(startIdx) || extractMyDialGrid(startIdx)) return null;
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const controls = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m) || hiddenInternal(m.key)) { extraLines.push(m); continue; }
      const r = byKey.get(m.key);
      if (!isCustomControlRow(r, true)) { extraLines.push(m); continue; }
      controls.push({ row: r, surface: classifySurface(r.name), short: shortCtrlName(r.name) });
    }
    const hasRich = controls.some((c) => Array.isArray(c.row.options) && c.row.options.length >= 15);
    if (!hasRich || controls.length < 3) return null;
    resolvePanelSurfaces(controls);
    return { headLine, headDepth, endIdx, controls, extraLines };
  };
  const fnMenuHeadingEnd = (startIdx) => {
    const b = extractFnMenuBlock(startIdx);
    return b ? b.endIdx : null;
  };
  const customKeyModeLabel = (head, firstCtrlName, used) => {
    const hm = /\(([^()]+)\)\s*$/.exec(head || "");
    const cm = !hm && /^[^:]*\(([^()]+)\)[^:]*:/.exec(firstCtrlName || "");
    const base = hm ? hm[1].trim()
      : cm ? cm[1].trim()
      : /\bplayback\b/i.test(head) ? "Playback"
      : /\bmovie\b/i.test(head) ? "Movie"
      : /\bS&Q\b/i.test(head) ? "S&Q"
      : "Still";
    if (!used.includes(base)) return base;
    const full = String(head || "").trim();
    return full && !used.includes(full) ? full : `${base} ${used.length + 1}`;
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
    for (const sec of sections) modes.push(customKeyModeLabel(sec.headLine.head, sec.controls[0]?.row?.name || "", modes));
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
  if (cleanMode && !view.only && (where.startsWith("inline:") || where.startsWith("sub:"))
    && !lines.some((l) => "head" in l && /^custom [12]$/i.test(String(l.head || "").trim()))) {
    const zr = extractZebraRows((g.rows || []).filter((x) => x && !x.internal));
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
          && /^af area registration/i.test(curRow.name || "")) {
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
      if (String(headLine.head || "").trim() !== "Copy") return null;
      const endIdx = endOfHeading(startIdx);
      const entries = [];
      let starEntry = null;
      let summaryRow = null;
      let selectors = 0;
      let starCount = 0;
      // Follow exact `lines` (`row_at`) order per ADR 30 rather than hardcoding Copy field slots.
      for (const m of lines.slice(startIdx + 1, endIdx)) {
        if (!("key" in m) || hiddenInternal(m.key)) continue;
        const r = byKey.get(m.key);
        if (!r) continue;
        const tag = ratingStarTag(r);
        const pair = checkboxPair(r);
        if (tag && pair) {
          starCount += 1;
          const item = { row: r, tag, onVal: pair[0], offVal: pair[1] };
          if (starEntry) starEntry.items.push(item);
          else {
            starEntry = { kind: "stars", items: [item] };
            entries.push(starEntry);
          }
        } else {
          selectors += 1;
          const low = String(r.full_name || r.name || "").toLowerCase();
          if (!summaryRow || low.includes("target group")) summaryRow = r;
          const lbl = String(r.name || "").replace(/^Copy:\s*/i, "") || r.name;
          entries.push({ kind: "sel", row: r, label: lbl });
        }
      }
      if (!selectors || !starCount) return null;
      const mkRow = (lbl, r) => el("tr", { "data-nav-stop": "row", "data-nav-id": `copy:${r.key}` }, el("th", { class: r.changed ? "changed" : "" }, lbl + (r.changed ? " ✏" : "")), el("td", {}, compactSelect(r, false)));
      const trows = entries.map((e) => (e.kind === "stars"
        ? el("tr", { "data-nav-stop": "row", "data-nav-id": "copy:stars" }, el("th", {}, "Target Img (Rating)"), el("td", {}, makeStarBar(e.items, false)))
        : mkRow(e.label, e.row)));
      const wrap = el("div", { class: "pfc-wrap", "data-depth": String(headLine.depth + 1), style: { "--depth": String(headLine.depth + 1) } },
        el("table", { class: "egrid pfc-tbl" }, el("tbody", {}, ...trows)));
      const sumText = summaryRow ? stripRawLabel(summaryRow.label || "") : "";
      return { endIdx, summary: sumText ? { text: sumText, active: false } : null, nodes: [wrap] };
    };
    const drawBrightnessBlock = (startIdx) => {
      const headLine = lines[startIdx];
      const head = String(headLine.head || "").trim();
      if (head !== "Monitor Brightness" && head !== "Viewfinder Bright.") return null;
      const endIdx = endOfHeading(startIdx);
      let setupR = null, manualR = null;
      for (const m of lines.slice(startIdx + 1, endIdx)) {
        if (!("key" in m)) return null;
        const r = byKey.get(m.key);
        if (!r) return null;
        const opts = r.options || [];
        if (opts.length === 2 && opts.some((o) => String(o[1] || "").trim().toLowerCase() === "manual")) setupR = r;
        else if (opts.some((o) => String(o[1] || "").trim() === "±0" || String(o[1] || "").trim() === "+2")) manualR = r;
      }
      if (!setupR || !manualR) return null;
      const setupLbl = stripRawLabel(setupR.label || "");
      const isMan = setupLbl.toLowerCase() === "manual";
      const trows = [el("tr", { "data-nav-stop": "row", "data-nav-id": `bright:${setupR.key}` }, el("th", { class: setupR.changed ? "changed" : "" }, "Brightness Setup" + (setupR.changed ? " ✏" : "")), el("td", {}, compactSelect(setupR, false)))];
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
      if (!headLine || String(headLine.head || "").trim() !== "Rec. Media Settings" || (headLine.depth || 0) !== 0) return null;
      let endIdx = endOfHeading(startIdx);
      while (lines[endIdx] && "head" in lines[endIdx] && (lines[endIdx].depth || 0) === 0 && String(lines[endIdx].head || "").trim() === "Rec. Media Settings") {
        endIdx = endOfHeading(endIdx);
      }
      const isRmStill = (r) => (Array.isArray(r.options) && r.options.some(([, l]) => stripRawLabel(l) === "Sort Recording"))
        || (String(r.name || "").startsWith("Recording Media") && !/movie|#1/i.test(String(r.full_name || r.name || "")));
      const isRmMovie = (r) => /movie|#1/i.test(String(r.full_name || r.name || "")) || /^Recording Media$/i.test(String(r.name || "").trim());
      const rmRank = (r) => {
        if (isRmStill(r)) return 0;
        if (isRmMovie(r)) return 1;
        if (/auto switch/i.test(String(r.name || ""))) return 2;
        return 3;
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
      const rmCnt = rmRows.filter((r) => /^Recording Media/i.test(String(r.name || ""))).length;
      const trows = rmRows.map((r) => {
        const isRm = /^Recording Media/i.test(String(r.name || ""));
        const lbl = isRm && rmCnt >= 2
          ? (isRmStill(r) ? "Recording Media (Still)" : "Recording Media (Movie)")
          : (isRm ? "Recording Media" : String(r.name || "").replace(/\s*\([^)]+\)\s*$/, ""));
        return el("tr", { "data-nav-stop": "row", "data-nav-id": `rm:${r.key}` },
          el("th", { class: r.changed ? "changed" : "", title: r.full_name || r.name }, (r.changed ? "✏ " : "") + lbl),
          el("td", {}, compactSelect(r, false)));
      });
      if (g.image_quality_link) {
        trows.push(el("tr", { "data-nav-stop": "row", "data-nav-id": "rm:image_quality_settings" },
          el("th", {}, "Image Quality Settings"),
          el("td", {}, el("button", {
            type: "button",
            class: "small rm-cross-link",
            title: "Open Shooting › Image Quality/Rec › Image Quality Settings",
            onclick: () => openCrossMenuLink(g.image_quality_link),
          }, "Image Quality Settings ›"))));
      }
      const stillR = rmRows.find(isRmStill) || rmRows[0];
      const movieR = rmRows.find((r) => !isRmStill(r) && isRmMovie(r));
      const stillTxt = stripRawLabel(stillR.label || "") || "—";
      const isSort = stillTxt === "Sort Recording";
      const sumText = (movieR && stripRawLabel(movieR.label || "") !== stillTxt)
        ? `Still: ${stillTxt} · Movie: ${stripRawLabel(movieR.label || "") || "—"}`
        : stillTxt;
      const wrap = el("div", { class: "rm-wrap", "data-depth": String((headLine.depth || 0) + 1), style: { "--depth": String((headLine.depth || 0) + 1) } },
        el("table", { class: "egrid rm-tbl" }, el("tbody", {}, ...trows)));
      return { endIdx, summary: { text: sumText, active: isSort }, nodes: [wrap] };
    };
    const m = (cleanMode && !view.only)
        ? (drawHoldMatrix(i) || drawFnMenuGrid(i) || drawMyDialGrid(i) || drawDialWheelPanel(i) || drawImageQualityBlock(i) || drawRecMediaBlock(i) || drawCodecSettingsBlock(i) || drawCustomKeyPanel(i) || drawPresetFocusZoom(i) || drawFocusAreaLimit(i) || drawCopyBlock(i) || drawStarRatingBlock(i) || drawChecklistBlock(i) || drawDispScreenBlock(i) || drawPlaybackFilterBlock(i) || drawTimeCodeUserBitBlock(i) || drawIntervalBulbBlock(i) || drawRegFlashBlock(i) || drawZebraCustomBlock(i) || drawFilePreviewBlock(i) || drawBrightnessBlock(i))
        : null;
      if (m && typeof isWebDetailActive === "function" && isWebDetailActive()) {
        const mdLabel = (m.headLabel || l.head);
        const fk = rowFoldKey(where, g.name, l);
        const blockChanged = lines.slice(i, m.endIdx).some((x) => "key" in x && byKey.get(x.key)?.changed)
          || (String(mdLabel).trim() === "Image Quality Settings" && !!(g.recording_media && g.recording_media.changed));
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
        mdRow._customPanel = { key: fk, label: mdLabel, tab: where, group: g.name, guide: l.guide || null, summary: m.summary, nodes: m.nodes, changed: blockChanged };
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

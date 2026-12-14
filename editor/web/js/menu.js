// --- Main: its tiles and rows ---

/** The Main page: its pages (Stills, Movie, …), the tiles, then every setting they show as rows. */
function drawMain(j) {
  // the tile set picked with Main's own buttons; a camera menu's own tiles (no buttons: `sets` empty) leave that choice
  // for a menu without tiles of its own, as the window keeps its `main_set`
  if (j.sets.length) view.set = j.set;
  // its pages' buttons say which is shown (`aria-pressed`); none in a camera's menu that names its tiles (`sets` empty)
  const head = el("div", { class: "head" }, el("h1", {}, "Main"),
    ...j.sets.map((n, i) => el("button", { class: "sel" + (i === j.set ? " on" : ""), "aria-pressed": String(i === j.set), onclick: () => { view.set = i; maybeDraw(); } }, n)));
  if (!j.tiles.length) return [head, el("p", {}, "The editor has no Main page tiles for this camera. The settings are in the tabs on the left.")];
  return [head,
    el("div", { class: "tiles" }, ...j.tiles.map(drawTile)),
    el("hr", { style: { "margin-top": "10px" } }),
    el("div", { class: "strong sub" }, "All Main settings"),
    el("div", { class: "grid" }, ...j.rows.map(drawRow))];
}

/** The tile last clicked, and its rows, as the window marks them. */
function focusTile(caption) {
  view.focus = caption;
  for (const t of document.querySelectorAll(".tile")) t.classList.toggle("focus", t.dataset.caption === caption);
  for (const r of document.querySelectorAll(".row[data-caption]")) r.classList.toggle("focus", r.dataset.caption === caption);
}

/** The values of a number setting, for a list on its tile (none when there are too many). */
function rangeOptions(e) {
  const step = Math.max(1, e.step || 1);
  if ((e.hi - e.lo) / step > 30) return null;
  const out = [];
  for (let v = e.lo; v <= e.hi; v += step) out.push([v, e.unit ? `${shownNumber(e, v)} ${e.unit}` : shownNumber(e, v)]);
  return out;
}

function drawTile(t) {
  const e = t.edit;
  // a value not checked on the camera is marked, as the window draws it in italics, but not the value held now, which
  // the window draws as the current value (its hover says why)
  const options = !e ? null : e.kind === "choice" ? e.options.map(([v, label, seen]) => [v, seen === false && v !== e.value ? `${label} (not checked)` : label]) : rangeOptions(e);
  const canRangeInput = !!(e && e.kind === "range" && !options && e.editable);
  const tile = el("div", { class: "tile" + (t.changed ? " changed" : "") + (options || canRangeInput ? " can" : "") + (view.focus === t.caption ? " focus" : ""),
    "data-caption": t.caption, "data-key": options || canRangeInput ? e.key : null, title: t.why ? `${t.text}\n\n${t.why}` : t.text, onclick: () => focusTile(t.caption) },
  el("div", { class: "cap" }, t.caption, t.changed ? el("span", { class: "edited" }, "  · edited") : null),
  el("div", { class: "val" }, t.text));
  if (options) {
    // the whole tile opens the list, as a click on it opens the window's
    const sel = el("select", { "aria-label": t.caption, "data-ctl": "value", onfocus: () => focusTile(t.caption),
      onchange: () => setSetting(e, { value: Number(sel.value) }) },
    ...options.map(([v, label]) => el("option", { value: String(v) }, label)));
    sel.value = String(e.value);
    tile.append(sel);
  } else if (canRangeInput) {
    const input = numberInput(e, t.caption, (v) => setSetting(e, { value: v }));
    input.addEventListener("focus", () => focusTile(t.caption));
    tile.append(el("div", { class: "drag tile-num", onclick: (ev) => ev.stopPropagation() }, input));
  }
  tile._tile = t;
  return tile;
}

// --- a tab: its groups, a setting's row and what its details say, the family tables ---

/** The settings with edits only, when Only edited is ticked. */
function onlyEdited(groups) {
  if (!view.only) return groups;
  return groups.map((g) => ({
    ...g,
    rows: g.rows.filter((r) => r.changed || (g.beside && r.subs && r.subs.edited) || (r.pages && r.pages.some((p) => p.edited > 0))),
  })).filter((g) => g.rows.length || g.drill_edited > 0);
}

/** All settings: every group across every tab under colored collapsible Tab sections, reusing `drawGroups` so groups
 *  build their rows lazily when opened. */
function drawAll(j = {}) {
  const groups = onlyEdited(j.groups || []);
  const head = el("div", { class: "head" }, cmpBackButton(), el("h1", {}, "All settings"), groups.length ? groupFolds("of all settings") : null, j.places ? layoutSwitch(j.flat) : null);
  if (!groups.length) return [head, el("p", {}, "No settings match.")];
  const buckets = [];
  for (const g of groups) {
    const tab = g.menu_tab || g.tab || "";
    const color = g.tab_color || g.color;
    let bucket = buckets.length && buckets[buckets.length - 1].tab === tab ? buckets[buckets.length - 1] : null;
    if (!bucket) {
      bucket = { tab, color, groups: [] };
      buckets.push(bucket);
    }
    bucket.groups.push(g);
  }
  const sections = buckets.map((b, bi) => {
    const where = `all:${b.tab}`;
    if (!openGroups.has(where)) openGroups.set(where, bi === 0 && b.groups.length ? new Set([b.groups[0].name]) : new Set());
    const body = el("div", { class: "all-tab-body" }, ...drawGroups(b.groups, where, view.only));
    const d = el("details", { class: "all-tab", open: !allTabsClosed.has(b.tab), "data-tab": b.tab },
      el("summary", { style: { "--c": b.color } }, ...allTabHead(b.tab, b.groups)), body);
    d.addEventListener("toggle", () => {
      if (d.open) allTabsClosed.delete(b.tab); else allTabsClosed.add(b.tab);
    });
    return d;
  });
  return [head, ...sections];
}

/** A tab: its name (and the layout switch when the definition says where its settings sit on the camera), then its
 *  groups as the window's collapsing headers in the tab's colour. */
function drawTab(groups, j = {}) {
  const t = (state.tab_info || []).find((x) => x.name === view.tab);
  groups = onlyEdited(groups);
  const head = el("div", { class: "head" }, cmpBackButton(), el("h1", { style: { color: t && t.color } }, view.tab), groups.length ? groupFolds("of this tab") : null, j.places ? layoutSwitch(j.flat) : null);
  if (!groups.length) return [head, el("p", {}, "No settings match.")];
  return [head, ...drawGroups(groups, view.tab, view.only)];
}

/** Exit a drilled-in sub-view back to the resting group view, keeping scroll/reveal on the owner row if provided. */
function exitSubView(revealKey = null) {
  view.sub = null;
  if (revealKey) xp.reveal = revealKey;
  maybeDraw();
}

/** Open an option's drilled-in sub-page in Edit mode without altering the setting's active value. */
function openSubOption(p) {
  const tab = p.open_tab || view.tab;
  const group = p.open_group || p.group;
  const sub = { kind: "option", group, owner_key: p.owner_key, owner_name: p.owner_name, option: p.option };
  if (view.page !== "tab" || view.q || (tab && tab !== view.tab)) {
    openSetting({ ...p, tab, open_sub: sub });
  } else {
    view.sub = { ...sub, tab };
    maybeDraw();
  }
}

/** Open a side-by-side comparison table hosted inside a group without leaving the group's breadcrumb flow. */
function openSubTable(tab, group, familyTitle, rowKey = null) {
  const sub = { kind: "table", group, family_title: familyTitle };
  if (view.page !== "tab" || view.q || (tab && tab !== view.tab)) {
    openSetting({ open_tab: tab, open_group: group, key: rowKey || "", open_sub: sub });
  } else {
    view.sub = { ...sub, tab };
    maybeDraw();
  }
}

/** Drilled-in parameter sub-page (`option_page`) inside a camera group (`Color/Tone > Creative Look > ST`, `Picture Profile > PP1`). */
function drawSubOption(j) {
  const hasHeads = Array.isArray(j.layout) && j.layout.some((l) => "head" in l);
  const sel = el("select", { "aria-label": `${j.owner_name} parameter page`, onchange: () => {
    view.sub = { kind: "option", tab: j.tab, group: j.group, owner_key: j.owner_key, owner_name: j.owner_name, option: sel.value };
    maybeDraw();
  } }, ...(j.options || []).map((o) => el("option", { value: o.option }, o.edited ? `${o.option} (${o.edited} edited)` : o.option)));
  sel.value = j.option;
  const head = el("div", { class: "head sub-bar" },
    cmpBackButton(),
    el("button", { class: "small", title: `Back to ${j.group} (Esc)`, onclick: () => exitSubView(j.owner_key) }, `← ${j.group}`),
    el("span", { class: "sub-crumb", style: { color: j.color } }, `${j.owner_name}  ›`),
    el("span", { class: "combo narrow" }, sel),
    j.family_title ? el("button", { class: "small", title: `Compare all columns side by side in ${j.family_title}`,
      onclick: () => { view.sub = { kind: "table", tab: j.tab, group: j.group, family_title: j.family_title }; maybeDraw(); } }, "Compare all in table") : null,
    hasHeads ? foldButtons("Fold every heading on this page", "Open every heading on this page") : null,
    j.places ? layoutSwitch(j.flat) : null);
  const body = el("div", { class: "grid" }, ...groupRows({ name: j.group, rows: j.rows, layout: j.layout }, `sub:${j.tab}:${j.group}:${j.option}`));
  foldRows(body);
  return [head, body];
}

/** Drilled-in comparison table (`family_table`) opened from its hosting camera group. */
function drawSubTable(j) {
  const head = el("div", { class: "head sub-bar" },
    cmpBackButton(),
    el("button", { class: "small", title: `Back to ${j.group} (Esc)`, onclick: () => exitSubView() }, `← ${j.group}`),
    el("h1", { style: { color: j.color } }, j.title),
    ...((j.families && j.families.length > 1) ? j.families.map((f) => el("button", {
      class: "sel" + (f.title === j.title ? " on" : ""),
      "aria-pressed": String(f.title === j.title),
      onclick: () => { if (f.title !== j.title) { view.sub = { kind: "table", tab: j.tab, group: j.group, family_title: f.title }; maybeDraw(); } },
    }, f.edited ? `${f.title} (${f.edited})` : f.title)) : []),
    j.places ? layoutSwitch(j.flat) : null);
  return [head, drawFamily(j.family, new Set([j.family.name]), true)];
}

function drawSearch(groups, j = {}) {
  hits = groups.reduce((n, g) => n + g.rows.length, 0);
  const head = el("div", { class: "head" }, el("h1", {}, `Search: "${view.q}"`), scopeSwitch(j));
  const note = j.memory_note ? el("p", { class: "small weak" }, j.memory_note) : null;
  if (!hits) return [head, el("p", {}, j.scope_tab ? `Nothing matches in the ${j.scope_tab} tab. The search looks at setting names, groups, value labels and the camera's rows as drawn.` : "Nothing matches. The search looks at setting names, groups, value labels and the camera's rows as drawn."), note].filter(Boolean);
  groups = onlyEdited(groups);
  if (!groups.length) return [head, el("p", {}, `No edited settings match: none of the ${hits} setting(s) that match is edited.`), note].filter(Boolean);
  head.append(groupFolds("of the results"));
  return [head, el("p", { class: "small weak" }, `${hits} setting(s)${view.only ? ", the edited ones shown" : ""}`),
    note, ...drawGroups(groups, "?", true)].filter(Boolean);
}

/** The search's scope switch, the window's ("Search (c)"): both of its states shown, the current one marked
 *  (`aria-pressed`); "This tab" restricts the hits to the entry the page shows (`view.tab`, sent with the search;
 *  with no entry to scope to the editor falls back to every tab). The editor keeps the choice, for its window too. */
/** The entry the search's "This tab" scopes to, as the window keeps it (`search_tab_context`): the tab whose page is
 *  shown (the search overlays it), and null on any other page - so "This tab" is offered only with a tab to scope to,
 *  and a search with no tab context falls back to every tab, on the page as in the window. */
function searchTabCtx() {
  return view.page === "tab" ? view.tab : null;
}

function scopeSwitch(j) {
  const all = j.all_tabs !== false;
  const ctx = searchTabCtx();
  const pick = (on) => () => { if (all !== on) act("prefs", { name: "search_all_tabs", value: on }); };
  const pressed = (b, on) => { b.setAttribute("aria-pressed", String(on)); return b; };
  const thisBtn = selButton(!all, "This tab", pick(false), ctx ? `The search lists the hits of the ${ctx} tab only` : "The search lists the hits of the tab shown only; with no tab shown it falls back to every tab");
  if (!ctx) { thisBtn.disabled = true; thisBtn.title = "Open a tab to scope the search to it"; }
  return el("span", { class: "layout-switch" },
    pressed(selButton(all, "All tabs", pick(true), "The search lists the hits of every tab"), all),
    pressed(thisBtn, !all));
}

/** The window's switch above the rows: as on the camera (the camera's order, a submenu's rows under it) or one flat
 *  list. The editor keeps the choice, for its window too. */
function layoutSwitch(flat) {
  const pick = (on) => () => { if (flat !== on) { view.sub = null; act("prefs", { name: "flat_list", value: on }); } };
  // each button says whether it is the layout shown (`aria-pressed`)
  const pressed = (b, on) => { b.setAttribute("aria-pressed", String(on)); return b; };
  return el("span", { class: "layout-switch" },
    pressed(selButton(!flat, "As on the camera", pick(false), "The rows in the camera's order, each submenu's rows indented under it, as the camera's menu lists them"), !flat),
    pressed(selButton(flat, "Flat list", pick(true), "Every setting of the group in one list"), flat));
}

/** A tab's groups as the window's collapsing headers, open as they were left (all of them for a search); Picture
 *  Profiles and Creative Looks as one table per family where the window has one - the flat list and Expert mode, as
 *  on the camera a family's settings are the rows under the row whose option opens them. A group's rows are made
 *  when it is first opened: a tab can hold a thousand settings. */
function drawGroups(groups, where, allOpen) {
  if (!openGroups.has(where)) openGroups.set(where, new Set(groups.length ? [groups[0].name] : []));
  const open = openGroups.get(where);
  return groups.map((g) => {
    if (g.family) return Object.assign(drawFamily(g, open, allOpen), { _where: where });
    const body = el("div", { class: "grid" });
    const d = el("details", { class: "grp", open: allOpen || open.has(g.name), "data-group": g.name },
      el("summary", { style: { "--c": g.color } }, ...groupHead(g)), body);
    // what Collapse all and Expand all need (`foldAll`): the view the group is in, its rows' box
    Object.assign(d, { _group: g, _where: where, _body: body });
    const fill = () => { if (!body.childElementCount) { body.append(...groupRows(d._group, where)); foldRows(body); } };
    if (d.open) fill();
    d.addEventListener("toggle", () => {
      if (d.open) { open.add(g.name); fill(); } else open.delete(g.name);
    });
    const sum = d.querySelector(":scope > summary");
    const firstItemFocus = () => {
      const firstRow = [...body.children].find((n) => !n.hidden && (n.classList.contains("row") || n.classList.contains("screensplit")));
      if (!firstRow) return null;
      return firstRow.querySelector(":scope > .name[tabindex], button:not(:disabled), select:not(:disabled), input:not(:disabled), [tabindex]:not([tabindex='-1'])");
    };
    if (sum) {
      sum.addEventListener("keydown", (e) => {
        if (e.key === "ArrowRight") {
          e.preventDefault();
          if (!d.open) { d.open = true; open.add(g.name); }
          fill();
          const target = firstItemFocus();
          if (target) target.focus();
        }
      });
    }
    body.addEventListener("keydown", (e) => {
      if (e.key === "ArrowLeft" && sum) {
        const tag = e.target && e.target.tagName;
        if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA" || (e.target && e.target.closest && e.target.closest(".screensplit, .func-picker"))) return;
        e.preventDefault();
        sum.focus();
      }
    });
    return d;
  });
}

/** A group's rows as drawn: as on the camera when the editor lays them out so (`layout`: the camera's rows that are
 *  headings, each setting's depth, the rows only another shooting mode's menu has under that mode's name ("In Movie
 *  mode"), the settings its definition does not place under "More settings in this group"), else the flat list. With
 *  Only edited, a heading stays only with a row still under it. */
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
  if (!g.layout) return famStrip ? [famStrip, ...g.rows.map(drawRow)] : g.rows.map(drawRow);
  const byKey = new Map(g.rows.map((r) => [r.key, r]));
  const lines = g.layout.filter((l) => !("key" in l) && !("screen" in l) || byKey.has(l.key || l.screen));
  const cleanMode = !!g.clean_mode && !expOpt(state.prefs, "expert_hidden_settings");
  const hiddenInternal = (key) => {
    const r = byKey.get(key);
    return !!(cleanMode && r && r.internal && !r.changed);
  };
  const holds = (i) => {
    const l = lines[i];
    for (const m of lines.slice(i + 1)) {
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
  const drawHoldMatrix = (startIdx) => {
    const headDepth = lines[startIdx].depth;
    let endIdx = startIdx + 1;
    while (endIdx < lines.length) {
      const m = lines[endIdx];
      if ("more" in m || "mode" in m || m.depth <= headDepth) break;
      endIdx += 1;
    }
    // Stop before a child sub-heading that contains no `: registered` toggles (e.g. Cont./Single Bracket).
    let idx = startIdx + 1;
    while (idx < endIdx) {
      const m = lines[idx];
      if ("head" in m && m.depth === headDepth + 1) {
        let subEnd = idx + 1;
        while (subEnd < endIdx) {
          if ("head" in lines[subEnd] && lines[subEnd].depth <= headDepth + 1) break;
          subEnd += 1;
        }
        const hasReg = lines.slice(idx + 1, subEnd).some((x) => "key" in x && byKey.get(x.key)?.name.endsWith(": registered"));
        if (!hasReg) { endIdx = idx; break; }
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
        byHoldParam.set(`${curHold}\u0000${param}`, { reg: r, val: null });
      }
    }
    curHold = "";
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if ("head" in m && m.depth === headDepth + 1) curHold = m.head;
      else if ("key" in m && curHold) {
        const r = byKey.get(m.key);
        const canon = r ? (r.full_name || r.name) : "";
        if (!r || canon.endsWith(": registered")) continue;
        const cell = byHoldParam.get(`${curHold}\u0000${canon}`);
        if (cell) { cell.val = r; used.add(m.key); }
      }
    }
    if (holdOrder.length < 2 || paramNames.length < 2) return null;
    const extraNodes = lines.slice(startIdx + 1, endIdx)
      .filter((m) => "key" in m && !used.has(m.key) && !hiddenInternal(m.key))
      .map((m) => drawRow({ ...byKey.get(m.key), depth: m.depth }));
    const shortTitles = shortHoldTitles(holdOrder);
    const tbl = el("table", { class: "egrid hold-matrix" },
      el("thead", {}, el("tr", {}, el("th", {}, "Setting"), ...holdOrder.map((h, hi) => el("th", { title: h }, shortTitles[hi])))),
      el("tbody", {}, ...paramNames.map((param) => el("tr", {},
        el("td", {}, param),
        ...holdOrder.map((h) => {
          const cell = byHoldParam.get(`${h}\u0000${param}`);
          if (!cell) return el("td", { class: "weak" }, "—");
          const { reg, val } = cell;
          const pair = regPair(reg);
          if (!pair) return el("td", { class: "weak" }, "—");
          const [regV, unregV] = pair;
          const checked = reg.value === regV;
          const setHold = (row, body, undo) => act("set", { target: rowTarget(row), key: row.key, ...body }, null, { undo });
          const box = el("input", { type: "checkbox", "aria-label": `${h}: ${param} registered`,
            title: "Include this setting when recalling this Custom Hold",
            disabled: !reg.editable, onchange: () => setHold(reg, { value: box.checked ? regV : unregV }, () => { box.checked = checked; }) });
          box.checked = checked;
          let ctl = null;
          if (val) {
            if (val.kind === "choice") {
              const sel = el("select", { "aria-label": `${h}: ${param}`, disabled: !val.editable, "data-ctl": "value",
                onchange: () => setHold(val, { value: Number(sel.value) }, () => { sel.value = String(val.value); }) }, ...optionList(val, val.options));
              sel.value = String(val.value);
              ctl = el("span", { class: "combo narrow" + (val.editable ? "" : " off") }, sel);
            } else if (val.kind === "range") {
              const numEl = numberInput(val, `${h}: ${param}`, (v) => setHold(val, { value: v }, () => { numEl.value = shownNumber(val, val.value); }));
              ctl = el("div", { class: "drag" }, numEl);
            } else {
              ctl = el("span", { class: "shown" }, val.label);
            }
          }
          const changed = !!(reg.changed || (val && val.changed));
          const revBtn = changed ? el("button", { class: "small", title: "Revert hold setting", onclick: async () => {
            if (val && val.changed) await act("revert", { target: rowTarget(val), key: val.key });
            if (reg.changed) await act("revert", { target: rowTarget(reg), key: reg.key });
          } }, "↺") : null;
          return el("td", {}, el("div", { class: "hold-cell" + (checked ? "" : " off") + (changed ? " changed" : "") },
            box, ctl, revBtn));
        })))));
    const extraBlock = extraNodes.length ? [el("details", { class: "hold-extra", "data-depth": String(headDepth + 1) },
      el("summary", { class: "small weak" }, `Shared custom-hold settings (${extraNodes.length})`),
      el("div", { class: "grid" }, ...extraNodes))] : [];
    return { endIdx, nodes: [el("div", { class: "hold-matrix-wrap", "data-depth": String(headDepth + 1) }, tbl), ...extraBlock] };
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
    if (low.includes("custom button 1") || low.includes("custom button 2") || low.includes(" c1") || low.includes(" c2")
      || low.startsWith("c1") || low.startsWith("c2") || low.includes("movie") || low.includes("rec ")
      || low.includes("shutter") || low.includes("top")) return "Top";
    return "Rear";
  };
  const shortCtrlName = (name) => {
    const tail = (String(name || "").includes(": ") ? String(name).split(": ", 2)[1] : String(name || "")).trim();
    const trimmed = tail.replace(/ (?:Button|Btn)$/i, "").trim();
    const m = /^Custom Button (\d+)$/i.exec(trimmed);
    return m ? `C${m[1]}` : trimmed;
  };
  const parseFnSlot = (name, headLabel) => {
    const idx = String(name || "").indexOf(": ");
    const prefix = idx >= 0 ? name.slice(0, idx).trim() : String(headLabel || "").trim();
    const tail = idx >= 0 ? name.slice(idx + 2).trim() : String(name || "").trim();
    const m = /^(upper|lower)\s+([1-6])$/i.exec(tail);
    return m ? { prefix, lower: m[1].toLowerCase() === "lower", slot: Number(m[2]) - 1 } : null;
  };
  const shortFnPrefix = (prefix, headLabel) => {
    const m = /\(([^)]+)\)\s*$/.exec(prefix);
    return m ? m[1].trim() : (prefix.replace(headLabel, "").trim() || prefix);
  };
  const drawExtraLines = (extraLines) => {
    const nonempty = extraLines.filter((m, pos) => {
      if (!("head" in m)) return true;
      return extraLines.slice(pos + 1).some((n) => ("key" in n || "no_record" in n || "screen" in n) && n.depth > m.depth);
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
        const target = ctrls[next];
        if (!target) return;
        ctrls.forEach((x, xi) => x.setAttribute("tabindex", xi === next ? "0" : "-1"));
        target.focus({ preventScroll: true });
        if (autoActivate && target.tagName === "BUTTON" && target !== c) target.click();
      });
    });
  };
  const drawFnMenuGrid = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const groupsMap = new Map();
    const extraLines = [];
    let matched = 0;
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m) || hiddenInternal(m.key)) { extraLines.push(m); continue; }
      const r = byKey.get(m.key);
      const parsed = r && parseFnSlot(r.name, headLine.head);
      if (!parsed) { extraLines.push(m); continue; }
      matched += 1;
      if (!groupsMap.has(parsed.prefix)) {
        groupsMap.set(parsed.prefix, {
          prefix: parsed.prefix,
          label: shortFnPrefix(parsed.prefix, headLine.head),
          upper: Array(6).fill(null),
          lower: Array(6).fill(null),
        });
      }
      const grp = groupsMap.get(parsed.prefix);
      if (parsed.lower) grp.lower[parsed.slot] = r; else grp.upper[parsed.slot] = r;
    }
    if (matched < 6) return null;
    const fnGroups = [...groupsMap.values()];
    const stateKey = rowFoldKey(where, g.name, headLine);
    let activeIdx = xp.fnTab.get(stateKey) || 0;
    if (xp.reveal) {
      const hitIdx = fnGroups.findIndex((fg) => fg.upper.concat(fg.lower).some((r) => r && r.key === xp.reveal));
      if (hitIdx >= 0) { activeIdx = hitIdx; xp.fnTab.set(stateKey, activeIdx); }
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
            else if (e.key === "ArrowLeft") target = btns[Math.max(0, cur - 1)];
            else if (e.key === "Home") target = btns[0];
            else if (e.key === "End") target = btns[btns.length - 1];
            else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              const wantRow = e.key === "ArrowDown" ? 1 : 0;
              if (curRow !== wantRow) {
                const rowBtns = btns.filter((x) => Number(x.dataset.row) === wantRow);
                target = rowBtns.reduce((best, cand) =>
                  !best || Math.abs(Number(cand.dataset.slot) - curSlot) < Math.abs(Number(best.dataset.slot) - curSlot) ? cand : best, null);
              }
            } else return;
            e.preventDefault();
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
    return { endIdx, nodes: [wrap, ...drawExtraLines(extraLines)] };
  };

  const SURFACES = ["Top", "Rear", "D-Pad", "Lens", "Dials"];
  const ZONE_TITLES = { Top: "Top Plate", Rear: "Rear Body", "D-Pad": "Multi-Selector / D-Pad", Lens: "Lens Controls", Dials: "Dials & Wheel" };
  const extractCustomKeyControls = (startIdx) => {
    const headLine = lines[startIdx];
    const headDepth = headLine.depth;
    const endIdx = endOfHeading(startIdx);
    const controls = [];
    const extraLines = [];
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m) || hiddenInternal(m.key)) { extraLines.push(m); continue; }
      const r = byKey.get(m.key);
      const isCtrl = r && r.kind === "choice" && !(r.tree && r.tree.length)
        && ((r.options && r.options.length >= 25) || (r.options && r.options.length >= 10 && /(dial|wheel)/i.test(r.name)));
      if (!isCtrl) { extraLines.push(m); continue; }
      controls.push({ row: r, surface: classifySurface(r.name), short: shortCtrlName(r.name) });
    }
    if (controls.length < 6) return null;
    return { headLine, headDepth, endIdx, controls, extraLines };
  };
  const fnMenuHeadingEnd = (startIdx) => {
    const headLine = lines[startIdx];
    const endIdx = endOfHeading(startIdx);
    let matched = 0;
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if (!("key" in m) || hiddenInternal(m.key)) continue;
      const r = byKey.get(m.key);
      if (r && parseFnSlot(r.name, headLine.head)) matched += 1;
    }
    return matched >= 6 ? endIdx : null;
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
  const collectCrossModeMatrix = () => {
    const sections = [];
    let i = 0;
    while (i < lines.length) {
      if ("head" in lines[i]) {
        const fnEnd = fnMenuHeadingEnd(i);
        if (fnEnd !== null) { i = fnEnd; continue; }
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
        const k = `${c.short.toLowerCase()}\u0000${c.surface}`;
        let entry = rowMap.get(k);
        if (!entry) {
          entry = { short: c.short, surface: c.surface, cells: new Array(sections.length).fill(null) };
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
    const diagram = el("div", { class: "ck-diagram" });
    const listWrap = el("div", { class: "ck-list" });
    let surfBar = null;

    const makeChip = (c) => {
      const r = c.row;
      const chip = el("button", {
        class: "ck-chip" + (r.changed ? " changed" : "") + (r.key === xp.reveal ? " focus" : ""),
        type: "button",
        "data-key": r.key,
        title: `${r.name}\nCurrent: ${r.label}\nClick to choose function`,
        onclick: () => openRowChoiceOrPicker(r, chip),
      },
        el("span", { class: "ck-chip-k" }, (r.changed ? plain("✏ ") : "") + c.short + ":"),
        el("span", { class: "ck-chip-v" }, r.label || "—"));
      chip._row = r;
      chip._patchRow = (fresh) => {
        chip._row = fresh;
        chip.classList.toggle("changed", !!fresh.changed);
        chip.querySelector(".ck-chip-k").textContent = (fresh.changed ? plain("✏ ") : "") + c.short + ":";
        chip.querySelector(".ck-chip-v").textContent = fresh.label || "—";
        chip.title = `${fresh.name}\nCurrent: ${fresh.label}\nClick to choose function`;
      };
      return chip;
    };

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
      diagram.replaceChildren(...populated.map(([sf, list]) => {
        const dim = activeSurf !== null && activeSurf !== sf;
        return el("div", { class: "ck-zone" + (dim ? " dim" : "") },
          el("div", { class: "ck-zone-title" }, ZONE_TITLES[sf] || sf),
          el("div", { class: "ck-zone-chips" }, ...list.map(makeChip)));
      }));
      const shownCtrls = controls.filter((c) => activeSurf === null || c.surface === activeSurf);
      listWrap.replaceChildren(...shownCtrls.map((c) => {
        const r = c.row;
        const item = el("button", {
          class: "ck-list-row" + (r.changed ? " changed" : ""),
          type: "button",
          title: `${r.name}\nClick to choose function`,
          onclick: () => openRowChoiceOrPicker(r, item),
        },
          el("span", { class: "ck-list-name" }, (r.changed ? plain("✏ ") : "") + c.short),
          el("span", { class: "ck-list-val" }, r.label || "—"));
        item._row = r;
        item._patchRow = (fresh) => {
          item._row = fresh;
          item.classList.toggle("changed", !!fresh.changed);
          item.querySelector(".ck-list-name").textContent = (fresh.changed ? plain("✏ ") : "") + c.short;
          item.querySelector(".ck-list-val").textContent = fresh.label || "—";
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
    panel.append(diagram, listWrap);
    renderSurface(activeSurf);
    return { endIdx, nodes: [panel, ...drawExtraLines(extraLines)] };
  };
  const out = [];
  if (famStrip) out.push(famStrip);
  if (cleanMode && g.memories_banner && state.memories) {
    out.push(el("div", { class: "shooting-links" },
      el("span", { class: "small weak" }, g.memories_banner.text || ""),
      el("button", { class: "small", title: g.memories_banner.hover || `Open ${state.memories}`,
        onclick: () => { memView.bank = "dial"; memView.slot = null; memOpen(); } }, g.memories_banner.button || `Open ${state.memories}`)));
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
          el("tbody", {}, ...shownRows.map((entry) => el("tr", { class: entry.differs ? "diff" : "" },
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
    if (crossMat && "head" in l && fnMenuHeadingEnd(i) === null) {
      const ext = extractCustomKeyControls(i);
      if (ext) {
        if (!emittedCross) { out.push(modeWrap); emittedCross = true; }
        if (crossModeOn) { skipUntil = ext.endIdx; return; }
      }
    }
    if ("key" in l) {
      if (hiddenInternal(l.key)) {
        if (l.open_memories && l.menu_label) {
          out.push(noRecordRow({ no_record: l.menu_label, depth: l.depth, open_memories: true, open_label: l.open_label }));
        }
      } else {
        const rowNode = drawRow({ ...byKey.get(l.key), depth: l.depth });
        if (l.fold_id) {
          const fk = JSON.stringify([where, g.name, l.fold_id]);
          const folded = xp.rowFolds.has(fk);
          rowNode.classList.add("rowownfold");
          if (folded) rowNode.classList.add("folded");
          rowNode.dataset.fold = fk;
          const nameEl = rowNode.querySelector(".name");
          if (nameEl) {
            const caret = el("button", {
              class: "small caret-btn",
              type: "button",
              "aria-expanded": String(!folded),
              title: "Click to fold or show the settings under this row",
              onclick: (ev) => {
                ev.stopPropagation();
                if (xp.rowFolds.has(fk)) xp.rowFolds.delete(fk); else xp.rowFolds.add(fk);
                const nowFolded = xp.rowFolds.has(fk);
                rowNode.classList.toggle("folded", nowFolded);
                caret.textContent = nowFolded ? "⏵" : "⏷";
                caret.setAttribute("aria-expanded", String(!nowFolded));
                foldRows(rowNode.parentElement);
              },
            }, folded ? "⏵" : "⏷");
            nameEl.prepend(caret, " ");
          }
        }
        out.push(rowNode);
      }
    }
    else if ("screen" in l) out.push(...screenBlock(l, g, where, byKey));
    else if ("no_record" in l) out.push(noRecordRow(l));
    else if (!holds(i)) return;
    else if ("head" in l) {
      out.push(rowHead(l, g, where));
      if (cleanMode && !view.only) {
        const m = drawHoldMatrix(i) || drawFnMenuGrid(i) || drawCustomKeyPanel(i);
        if (m) {
          out.push(...m.nodes);
          skipUntil = m.endIdx;
        }
      }
    }
    else if ("mode" in l) out.push(el("div", { class: "row rowmore rowmode", "data-depth": 0, title: `The rows below are in the camera's menu in ${l.name} mode only` }, el("div", { class: "name" }, l.mode)));
    else out.push(el("div", { class: "row rowmore", "data-depth": 0, title: "The settings whose row in the camera's menu is not known yet" }, el("div", { class: "name" }, l.more)));
  });
  return out;
}

/** A row of the camera's menu a settings file does not hold (`Line::NoRecord`, the window's dimmed static line):
 *  its camera label with the "Camera only" chip, the window's hover, nothing to open, edit or compare. */
function noRecordDetailNodes(label) {
  const low = String(label || "").toLowerCase();
  const out = [];
  if (low === "version" && state && state.file) {
    const f = state.file;
    const model = f.model_words || f.model || "Camera";
    const fw = f.firmware || (f.definition && f.definition.firmware) || "";
    out.push(el("div", {}, fw ? `${model} — firmware version ${fw}` : model));
    out.push(el("div", { class: "weak" }, "Read from this file's header / active definition; the camera's own Version menu also lists lens and accessory firmware versions."));
  } else if (low === "ntsc/pal selector") {
    if (state && state.file && state.file.video_system) {
      out.push(el("div", { class: "strong" }, `This file's video system: ${state.file.video_system}`));
    }
    out.push(el("div", { class: "weak" }, "Switching between NTSC and PAL restarts the camera and prompts on the body because memory card formatting may differ."));
  } else if (low.includes("ftp") || low === "server setting" || low === "select on cam & send") {
    out.push(el("div", { class: "weak" }, "Sony cameras store FTP server profiles in an encrypted FTPSET.DAT container or camera memory, separate from CAMSET.DAT."));
    out.push(el("div", {}, el("button", {
      class: "small",
      type: "button",
      onclick: () => {
        view.page = "ftp";
        view.mode = "edit";
        drawSide();
        drawContent(contentKey());
      },
    }, "Open FTP Settings ›")));
  } else if (low === "display serial number") {
    out.push(el("div", { class: "weak" }, "Shows the body's hardware serial number on the camera screen. Not stored inside CAMSET*.DAT settings files (kept private)."));
  } else if (low === "area/date/time" || low === "date/time setup" || low === "language") {
    out.push(el("div", { class: "weak" }, "Region, clock, and menu language are set on the camera body itself and are not stored for bulk editing inside CAMSET*.DAT."));
  } else if (low.includes("wi-fi") || low.includes("access authen") || low.includes("wired lan") || low === "network streaming") {
    out.push(el("div", { class: "weak" }, "Network credentials, pairing keys, certificates, and live streaming presets live in camera NVRAM or network setup outside CAMSET*.DAT."));
  } else if (low === "sensor cleaning" || low === "cleaning mode") {
    out.push(el("div", { class: "weak" }, "Hardware sensor cleaning action triggered directly on the camera body."));
  } else if (low === "focus magnifier") {
    out.push(el("div", { class: "weak" }, "Activates live viewfinder/monitor magnification while shooting (initial ratio and AF behavior are in the sub-settings below)."));
  } else if (low === "zoom") {
    out.push(el("div", { class: "weak" }, "Live zoom lens drive control. Set Zoom Range (Optical / Clear Image Zoom / Digital) in the sub-row below."));
  } else {
    out.push(el("div", { class: "weak" }, "The camera's menu has this row, but CAMSET*.DAT does not store a setting record for it."));
  }
  return out;
}

/** A row of the camera's menu a settings file does not hold (`Line::NoRecord`, the window's clickable static line):
 *  its camera label with the "Camera only" chip; a click toggles camera-body details or FTP/version info. */
function noRecordRow(l) {
  if (l.open_memories && state && state.memories) {
    return el("div", { class: "row", "data-depth": l.depth || 0, style: { "--depth": String(l.depth || 0) },
      title: `Opens ${state.memories} side by side so you can adjust every slot item directly.` },
      el("div", { class: "name" }, el("strong", {}, l.no_record)),
      el("div", { class: "ctl" }, el("button", {
        title: `Open ${state.memories} to view, edit and compare every stored setting`,
        onclick: () => { memView.bank = "dial"; memView.slot = null; memOpen(); },
      }, l.open_label || `Open ${state.memories} ›`)));
  }
  const title = "The camera's menu has this row, but a settings file does not hold it. Click for details about this camera-only menu item.";
  const name = el("div", { class: "name dt", title }, el("span", { class: "norec-name" }, l.no_record), el("span", { class: "norec-chip" }, "Camera only"));
  const detailBox = el("div", { class: "detail" }, ...noRecordDetailNodes(l.no_record));
  const row = el("div", { class: "row rowmore rownorec clickable", "data-depth": l.depth || 0, style: { "--depth": String(l.depth || 0) }, title },
    name, detailBox);
  const show = (on) => {
    row.classList.toggle("open", on);
    detailBox.hidden = !on;
    name.setAttribute("aria-expanded", String(on));
  };
  pressable(name, () => {
    const on = !xp.noRecOpen.has(l.no_record);
    if (on) xp.noRecOpen.add(l.no_record); else xp.noRecOpen.delete(l.no_record);
    show(on);
  });
  show(xp.noRecOpen.has(l.no_record));
  return row;
}

/** A two-pane screen of the camera, as the window's split view (`Line::Screen`): collapsed by default behind a caret
 *  on the master record's row; when expanded, draws a left rail of pane labels with the chosen pane beside it, then
 *  the "Saved AF box & tracking positions (n)" section folded until opened. */
function screenBlock(l, g, where, byKey) {
  const out = [];
  const master = byKey.get(l.screen);
  if (!master) return out;
  const panes = (l.panes || []).map((p) => ({ label: p.label, rows: (p.rows || []).filter((k) => byKey.has(k)) }))
    .filter((p) => p.rows.length);
  const also = (l.also || []).filter((k) => byKey.has(k));
  const d = l.depth + 1;
  const id = JSON.stringify([where, g.name, l.screen]);
  const revealInside = !!xp.reveal && (panes.some((p) => p.rows.includes(xp.reveal)) || also.includes(xp.reveal));
  if (revealInside) xp.screenOpen.add(id);
  const masterRow = drawRow({ ...master, depth: l.depth });
  out.push(masterRow);
  if (!panes.length && !also.length) return out;
  const isOpen = xp.screenOpen.has(id);
  masterRow.classList.add("rowownfold");
  if (!isOpen) masterRow.classList.add("folded");
  const mNameEl = masterRow.querySelector(".name");
  if (mNameEl) {
    const caret = el("button", {
      class: "small caret-btn",
      type: "button",
      "aria-expanded": String(isOpen),
      title: "Click to show or hide this screen's panes",
      onclick: (ev) => {
        ev.stopPropagation();
        if (xp.screenOpen.has(id)) xp.screenOpen.delete(id); else xp.screenOpen.add(id);
        const body = masterRow.parentElement;
        if (body) {
          body.replaceChildren(...groupRows(g, where));
          foldRows(body);
        }
      },
    }, isOpen ? "⏷" : "⏵");
    mNameEl.prepend(caret, " ");
  }
  if (!isOpen) return out;
  if (panes.length) {
    let label = xp.screenRail.get(id);
    if (!panes.some((p) => p.label === label)) label = panes[0].label;
    // the pane's rows are a grid of their own (the page's `.grid` class, so its rows keep their subgrid columns and
    // the narrow-screen rules); the rail is the split view's first column
    const listBox = el("div", { class: "grid screenpane", role: "group", style: { gridColumn: "2 / -1", minWidth: 0 } });
    const rail = el("div", { class: "screenrail", role: "listbox", tabindex: "0",
      "aria-label": "The screen's rail: each entry opens its own pane of records",
      title: "The camera's left rail: Up and Down move it, Right shows the pane's records, a click picks one",
      style: { gridColumn: "1", alignSelf: "start", justifySelf: "stretch", paddingLeft: `calc(14px * ${d})` } });
    const opts = panes.map((p) => el("div", { class: "screenrail-opt", role: "option", tabindex: "-1",
      "aria-selected": "false", "data-label": p.label,
      style: { padding: "3px 8px", borderRadius: "6px", cursor: "pointer" },
      onclick: () => { pick(p.label); rail.focus(); } }, p.label));
    const pick = (label2, focusPane) => {
      label = label2;
      xp.screenRail.set(id, label);
      for (const o of opts) {
        const on = o.dataset.label === label;
        o.setAttribute("aria-selected", String(on));
        o.style.fontWeight = on ? "600" : "";
        o.style.background = on ? "rgba(127,127,127,0.22)" : "transparent";
      }
      const pane = panes.find((p) => p.label === label) || { rows: [] };
      listBox.replaceChildren(...pane.rows.map((k) => drawRow({ ...byKey.get(k), depth: 0 })));
      listBox.setAttribute("aria-label", `The records the ${label} pane shows`);
      if (focusPane) {
        const first = listBox.querySelector("select:not(:disabled), input:not(:disabled), button:not(:disabled), [tabindex]:not([tabindex='-1'])");
        if (first) first.focus();
      }
    };
    rail.append(...opts);
    // the camera's keys on the rail: Up/Down move the choice, Right enters the pane, Left (in the pane) comes back
    rail.addEventListener("keydown", (e) => {
      const at = opts.findIndex((o) => o.dataset.label === label);
      if (e.key === "ArrowDown" && at + 1 < opts.length) { e.preventDefault(); pick(opts[at + 1].dataset.label); }
      else if (e.key === "ArrowUp" && at > 0) { e.preventDefault(); pick(opts[at - 1].dataset.label); }
      else if (e.key === "ArrowRight") { e.preventDefault(); pick(label, true); }
      else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); pick(label, true); }
    });
    listBox.addEventListener("keydown", (e) => {
      if (e.key === "ArrowLeft") { e.preventDefault(); rail.focus(); const o = opts.find((x) => x.dataset.label === label); if (o) o.focus(); }
    });
    pick(label);
    // the split view: one row of the group's grid spanning its columns, subgrid so the rail takes the name column
    // and the pane the rest (where subgrid is not read the declaration drops and the rail stacks above the pane)
    out.push(el("div", { class: "screensplit", "data-depth": d,
      style: { gridColumn: "1 / -1", display: "grid", gridTemplateColumns: "subgrid", alignItems: "start" } },
    rail, listBox));
  }
  if (also.length) {
    const alsoId = JSON.stringify([where, g.name, l.screen, "also"]);
    for (const k of also) xp.alsoReg.set(k, alsoId);
    const head = el("div", { class: "row rowhead", "data-depth": d, "data-also": alsoId, style: { "--depth": String(d) } },
      el("div", { class: "name", title: "The records this screen's row keeps that no rail entry's pane shows: click to show or hide them" },
        `${l.also_words} (${also.length})`));
    const name = head.querySelector(".name");
    const rerender = () => {
      const body = head.parentElement;
      if (!body) return;
      body.replaceChildren(...groupRows(g, where));
      foldRows(body);
    };
    const show = () => {
      const open = xp.screenAlso.has(alsoId);
      head.classList.toggle("folded", !open);
      name.setAttribute("aria-expanded", String(open));
    };
    pressable(name, () => {
      if (xp.screenAlso.has(alsoId)) xp.screenAlso.delete(alsoId); else xp.screenAlso.add(alsoId);
      rerender();
    });
    show();
    out.push(head);
    if (xp.screenAlso.has(alsoId)) out.push(...also.map((k) => drawRow({ ...byKey.get(k), depth: d })));
  }
  return out;
}

/** What names a heading of the camera's layout for folding in group `group` of view `where`: its labels and their
 *  places (`at`, the window's `fold_id`), so two rows of one label (told apart on the camera by an icon alone) fold
 *  apart. */
function rowFoldKey(where, group, l) {
  return JSON.stringify(l.at && l.at.length ? [where, group, l.path, l.at] : [where, group, l.path]);
}

/** A row of the camera's menu that holds no setting of its own here: a heading that folds the rows under it, kept
 *  folded while the page is open, as the window keeps its own. */
function rowHead(l, g, where) {
  const key = rowFoldKey(where, g.name, l);
  const name = el("div", { class: "name", title: "A row of the camera's menu: click to fold or show the settings under it" }, l.head);
  const head = el("div", { class: "row rowhead", "data-depth": l.depth, "data-fold": key, style: { "--depth": String(l.depth) } }, name);
  const show = () => {
    const folded = xp.rowFolds.has(key);
    head.classList.toggle("folded", folded);
    name.setAttribute("aria-expanded", String(!folded));
  };
  head._show = show;
  pressable(name, () => {
    if (xp.rowFolds.has(key)) xp.rowFolds.delete(key); else xp.rowFolds.add(key);
    show();
    foldRows(head.parentElement);
  });
  show();
  return head;
}

/** Hide the rows a folded heading of the camera's layout holds, down to the next line as shallow. */
function foldRows(body) {
  if (!body) return;
  let under = null;
  for (const n of body.children) {
    const d = Number(n.dataset.depth || 0);
    if (under !== null && (d <= under || n.classList.contains("rowmore"))) under = null;
    n.hidden = under !== null;
    if (under === null && (n.classList.contains("rowhead") || n.classList.contains("rowownfold")) && n.classList.contains("folded")) under = d;
  }
}

/** A setting's row drawn again in place: how deep the camera's layout put it and whether a folded heading hides it
 *  stay as they were. */
function redrawRow(node, r) {
  const was = node._row || {};
  const fresh = drawRow(was.depth !== undefined ? { ...r, depth: was.depth } : r);
  fresh.hidden = node.hidden;
  swapNode(node, fresh);
}

/** How many settings in a group hold edits (direct rows, sub-choices shown beside owners, and placed drill-down settings). */
function groupEditedCount(g) {
  return g.rows.filter((r) => r.changed).length
    + (g.beside ? g.rows.reduce((n, r) => n + ownSubs(r).filter((x) => x.changed).length, 0) : 0)
    + (g.drill_edited || 0);
}

/** A tab section's head in `All settings`: its name, setting count, and edit count badge. */
function allTabHead(tab, tabGroups) {
  const total = tabGroups.reduce((n, g) => n + groupCount(g), 0);
  const edited = tabGroups.reduce((n, g) => n + groupEditedCount(g), 0);
  return [el("span", {}, `${tab}  (${total})`),
    edited ? el("span", { class: "badge", title: "settings edited in this tab" }, String(edited)) : null].filter(Boolean);
}

/** A group's head: its name and count, and how many of its settings are edited. */
function groupHead(g) {
  const edited = groupEditedCount(g);
  // the page an option opens (`page`), marked as the window's group column marks it
  return [el("span", { style: { "white-space": "pre-wrap" }, title: g.page ? "A page of settings an option opens on the camera (Right on it)" : undefined }, `${g.page ? "› " : ""}${g.name}  (${groupCount(g)})`),
    edited ? el("span", { class: "badge", title: "settings edited in this group" }, String(edited)) : null].filter(Boolean);
}

/** How many settings a group shows, as the window counts them: its rows, and as on the camera the sub-choices beside
 *  their owners' options (`beside`), which are no rows (with Only edited, the edited ones), plus placed drill-down rows. */
function groupCount(g) {
  const drill = view.only ? (g.drill_edited || 0) : (g.drill_count || 0);
  if (!g.beside) return g.rows.length + drill;
  return g.rows.reduce((n, r) => n + 1 + ownSubs(r).filter((x) => !view.only || x.changed).length, 0) + drill;
}

/** A row's sub-choices this group counts: a family's (a look's parameters) are counted once, in the family's table. */
function ownSubs(r) {
  return ((r.subs && r.subs.rows) || []).filter((x) => !x.family);
}

/** A stored number as shown (`shown_as`, as the window's `Setting::shown_number`): divided by `divide`, with
 *  `decimals` decimals (7500 by 100 is "75", 3 by 10 with one decimal "0.3"), more when those would round it (9250
 *  by 100 is "92.5"); the number itself without one. */
function shownNumber(r, v) {
  const a = r && r.shown_as;
  if (!a || !(a.divide > 0)) return String(v);
  let d = Math.min(a.decimals || 0, 9);
  while (d < 9 && (v * 10 ** d) % a.divide !== 0) d += 1;
  return (v / a.divide).toFixed(d);
}

/** The number stored for a shown one ("75", "0,3"): multiplied back by `shown_as`'s divide and rounded; null when it
 *  is no number. */
function storedNumber(r, text) {
  const x = Number(String(text).trim().replace(",", "."));
  if (String(text).trim() === "" || !Number.isFinite(x)) return null;
  const a = r && r.shown_as;
  return Math.round(x * (a && a.divide > 0 ? a.divide : 1));
}

/** A number's range in the terms it is shown in, as the window's: "%, 0 to 100 in steps of 5". */
function rangeWords(r) {
  const steps = r.step > 1 || r.shown_as ? " in steps of " + shownNumber(r, r.step) : "";
  return `${r.unit ? r.unit + ", " : ""}${shownNumber(r, r.lo)} to ${shownNumber(r, r.hi)}${steps}`;
}

/** A typed number put on the setting's steps and into its range, as the window's number box does (`snap_to_step`):
 *  the nearest step from the bottom of the range, at most the last step under its top. */
function snapToStep(v, lo, hi, step) {
  step = Math.max(1, step || 1);
  const top = Math.max(lo, hi - (hi - lo) % step);
  return Math.min(top, Math.max(lo, lo + Math.round((v - lo) / step) * step));
}

/** A number box for a range row, shown and typed in the terms `shown_as` gives. What is typed is put on the
 *  setting's steps and into its range before it is sent, as the window does (else the editor would refuse it); a
 *  box left empty, or holding no number, shows the value again. */
function numberInput(r, label, set) {
  const s = (v) => shownNumber(r, v);
  const input = el("input", { type: "number", min: s(r.lo), max: s(r.hi), step: s(r.step), value: s(r.value), disabled: !r.editable, "aria-label": label, "data-ctl": "value" });
  input.addEventListener("change", () => {
    const typed = storedNumber(r, input.value);
    const v = typed === null ? r.value : snapToStep(typed, r.lo, r.hi, r.step);
    input.value = s(v);
    if (v !== r.value) set(v);
  });
  return input;
}

/** An option of a row's list in words, and its hover: "(not checked)" after a value not checked on the camera yet
 *  (`unseen`, the window's italics; the callers leave the value held now unmarked, as the window draws it as the
 *  current value), "(refused by the camera)" after one the camera refuses (`refused`, with the window's hover); its
 *  help on hover, which says why for either. A value the menus never offer (seen null: listed only while the file
 *  holds it) has no mark, its help saying why, as the window draws it. */
function optionWords(r, v, label, unseen, help) {
  const refused = !!r.refused && r.refused.includes(v);
  const grey = r.option_grey && r.option_grey[String(v)];
  // an option that opens a whole page of rows on the camera (`pages`: Picture Profile's PP1), marked "›" as in the window
  const page = (r.pages || []).find((p) => p.option === label);
  const named = label + (page ? "  ›" : "");
  const base = grey ? `${named} (greyed)` : named;
  const text = refused ? `${base} (refused by the camera)` : unseen ? `${base} (not checked)` : base;
  const title = [help, grey ? grey.text : null, refused ? r.refused_why : null, page ? `Opens a page of ${page.count} settings on the camera (Right on it).` : null].filter(Boolean).join("\n\n") || undefined;
  return [text, title];
}

/** A row's list of values as options of a list box, in words (`optionWords`). */
function optionList(r, options) {
  return options.map(([v, label, seen, help]) => {
    const [text, title] = optionWords(r, v, label, seen === false && v !== r.value, help);
    return el("option", { value: String(v), title }, text);
  });
}

/** The main option of a row's option tree that holds its value, or -1 (then the row shows its flat list). */
function treeAt(r) {
  return (r.tree || []).findIndex((n) => n.value === r.value || (n.options || []).some(([v]) => v === r.value));
}

/** What choosing a main option of the tree stores, as the window's detail panel: the value held now when it is one
 *  of the option's, else its one value, else its first choice. */
function treePick(node, value) {
  if (node.options) return node.options.some(([v]) => v === value) ? value : node.options[0][0];
  return node.value;
}

/** A setting's options as the camera lays them out (`tree`, from the definition's option_tree): a list of its main
 *  options, and under it, when the value belongs to an option with a choice of its own, the list of that choice. The
 *  stored value is still one of the flat list's; each option's help and "not checked" come with it. */
function treeControls(r, set) {
  const at = treeAt(r);
  const flat = new Map(r.options.map((o) => [o[0], o]));
  const main = el("select", { disabled: !r.editable, "aria-label": r.name, "data-ctl": "value", onchange: () => {
    const v = treePick(r.tree[Number(main.value)], r.value);
    if (v !== r.value) set({ value: v });
  } }, ...r.tree.map((n, i) => {
    if (n.options) return el("option", { value: String(i), title: `Has a choice of its own: ${n.options.map(([, l]) => l).join(", ")}` }, n.label);
    const [, , seen, help] = flat.get(n.value) || [];
    const [text, title] = optionWords(r, n.value, n.label, seen === false && n.value !== r.value, help);
    return el("option", { value: String(i), title }, text);
  }));
  main.value = String(at);
  const out = [el("span", { class: "combo" + (r.editable ? "" : " off") }, main)];
  const node = r.tree[at];
  if (node.options) {
    const sub = el("select", { disabled: !r.editable, "aria-label": `${r.name}: ${node.label}`, onchange: () => set({ value: Number(sub.value) }) },
      ...optionList(r, node.options));
    sub.value = String(r.value);
    out.push(el("span", { class: "combo sub" + (r.editable ? "" : " off") }, sub));
  }
  return out;
}

/** Open either the categorized 2-column function picker (when `categories` exist or `options.length >= 25`) or a
 *  compact quick option picker anchored near `tile` / `chip`. */
function openRowChoiceOrPicker(r, anchor) {
  openFuncPicker(r, anchor);
}

let activeFuncPicker = null;
function closeFuncPicker(restoreFocus = false) {
  if (!activeFuncPicker) return;
  const { box, anchor, onDown, onKey } = activeFuncPicker;
  document.removeEventListener("pointerdown", onDown, true);
  document.removeEventListener("keydown", onKey, true);
  box.remove();
  activeFuncPicker = null;
  if (restoreFocus && anchor && anchor.isConnected) anchor.focus();
}

/** 2-column Categorized Function Picker dialog for high-option Custom Key / Fn Menu controls and flat choice rows. */
function openFuncPicker(r, anchor) {
  closeFuncPicker(false);
  const options = r.options || [];
  const cats = Array.isArray(r.categories) && r.categories.length ? r.categories : [];
  let activeCat = null;
  let query = "";

  const searchIn = el("input", {
    type: "search",
    class: "fp-search-in",
    placeholder: "Filter functions…",
    "aria-label": "Filter functions",
  });
  const countEl = el("span", { class: "small weak fp-count" }, "");
  const railEl = el("div", { class: "fp-rail" });
  const listEl = el("div", { class: "fp-list" });
  const closeBtn = el("button", {
    class: "small",
    type: "button",
    "aria-label": "Close picker",
    onclick: () => closeFuncPicker(true),
  }, "×");

  const box = el("div", {
    class: "func-picker",
    role: "dialog",
    "aria-label": r.full_name || r.name,
  },
    el("div", { class: "fp-head" },
      el("div", {},
        el("div", { class: "strong" }, r.full_name || r.name),
        el("div", { class: "small weak" }, `Current: ${r.label || "—"}`)),
      closeBtn),
    el("div", { class: "fp-search" }, searchIn, countEl),
    cats.length >= 2
      ? el("div", { class: "fp-body" }, railEl, listEl)
      : el("div", { class: "fp-body single" }, listEl));

  const renderRail = () => {
    if (cats.length < 2) return;
    const mkBtn = (catName, color, labelTxt, count, hasCur) => {
      const on = activeCat === catName;
      return el("button", {
        class: "small fp-cat-btn" + (on ? " on" : ""),
        type: "button",
        "aria-pressed": String(on),
        onclick: () => { activeCat = catName; renderRail(); renderList(); },
      },
        color ? el("span", { class: "mem-tab-dot", style: { "--c": color } }) : null,
        el("span", { class: "fp-cat-name" }, `${labelTxt} (${count})`),
        hasCur ? el("span", { class: "fp-cat-cur", title: "Contains current value" }, "●") : null);
    };
    railEl.replaceChildren(
      mkBtn(null, null, "All", options.length, false),
      ...cats.map((c) => mkBtn(c.name, c.color, c.name, c.values.length, c.values.includes(r.value))));
  };

  const renderList = () => {
    const allowed = activeCat ? new Set((cats.find((c) => c.name === activeCat) || {}).values || []) : null;
    const q = query.trim().toLowerCase();
    const matched = options.filter(([v, lbl]) => {
      if (allowed && !allowed.has(v)) return false;
      return !q || String(lbl || "").toLowerCase().includes(q);
    });
    setText(countEl, `${matched.length} of ${options.length}`);
    if (!matched.length) {
      listEl.replaceChildren(el("div", { class: "small weak", style: { padding: "8px" } }, "No matching options."));
      return;
    }
    const btns = matched.map(([v, label, seen, help]) => {
      const isCur = v === r.value;
      const [text, title] = optionWords(r, v, label, seen === false && !isCur, help);
      return el("button", {
        class: "fp-opt" + (isCur ? " current" : "") + (seen === false && !isCur ? " unseen" : ""),
        type: "button",
        disabled: !r.editable,
        title,
        onclick: async () => {
          closeFuncPicker(true);
          if (r.editable && v !== r.value) await setSetting(r, { value: v });
        },
      }, text);
    });
    listEl.replaceChildren(...btns);
    const curBtn = listEl.querySelector(".fp-opt.current");
    if (curBtn && typeof curBtn.scrollIntoView === "function") curBtn.scrollIntoView({ block: "center" });
  };

  searchIn.addEventListener("input", () => { query = searchIn.value; renderList(); });
  renderRail();
  renderList();

  document.body.append(box);
  const vw = window.innerWidth || 960;
  const vh = window.innerHeight || 720;
  const x = Math.max(12, Math.min(vw - box.offsetWidth - 12, (vw - box.offsetWidth) / 2));
  const y = Math.max(12, Math.min(vh - box.offsetHeight - 12, (vh - box.offsetHeight) / 2));
  placeAt(box, x, y);
  searchIn.focus();

  const onDown = (e) => {
    if (!box.contains(e.target) && e.target !== anchor) closeFuncPicker(false);
  };
  const onKey = (e) => {
    if (e.key === "Escape") { e.preventDefault(); if (e.stopPropagation) e.stopPropagation(); closeFuncPicker(true); return; }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const opts = [...listEl.querySelectorAll("button.fp-opt:not(:disabled)")];
      if (!opts.length) return;
      e.preventDefault();
      const i = opts.indexOf(document.activeElement);
      const next = e.key === "ArrowDown" ? (i < 0 ? 0 : (i + 1) % opts.length) : (i <= 0 ? opts.length - 1 : i - 1);
      opts[next].focus();
    }
  };
  document.addEventListener("pointerdown", onDown, true);
  document.addEventListener("keydown", onKey, true);
  activeFuncPicker = { box, anchor, onDown, onKey };
}

/** One setting: its name (the record id beside it when Settings asks; a click unfolds the window's detail panel), its
 *  control, what it was, the proof line, the raw value, its notes, and why it is greyed out on the camera. */
function drawRow(r) {
  const set = (body) => setSetting(r, body);
  const ctl = el("div", { class: "ctl" });
  const more = [];
  const slotNodes = [];
  if (r.kind === "choice" && treeAt(r) >= 0) {
    ctl.append(...treeControls(r, set));
  } else if (r.kind === "choice") {
    const sel = el("select", { disabled: !r.editable, "aria-label": r.name, "data-ctl": "value", onchange: () => set({ value: Number(sel.value) }) }, ...optionList(r, r.options));
    sel.value = String(r.value);
    ctl.append(el("span", { class: "combo" + (r.editable ? "" : " off") }, sel));
    if (Array.isArray(r.categories) && r.categories.length >= 2) {
      const browse = el("button", {
        class: "small fp-browse-btn",
        type: "button",
        title: "Browse options by camera category",
        onclick: () => openFuncPicker(r, browse),
      }, "Browse…");
      ctl.append(browse);
    }
  } else if (r.kind === "slots") {
    ctl.append(el("span", { class: "shown" }, r.label || `${(r.slots || []).length} slots`));
    const slots = r.slots || [];
    const showAll = xp.slotsAll.has(r.key);
    const visSlots = slots.length > 12 && !showAll ? slots.slice(0, 12) : slots;
    const grid = el("div", { class: "slot-list" });
    for (const sl of visSlots) {
      grid.append(el("span", { class: sl.changed ? "edit strong" : "weak" }, sl.label));
      if (Array.isArray(r.options) && r.options.length >= 2) {
        const sel = el("select", { disabled: !r.editable, "aria-label": `${r.name} ${sl.label}`, onchange: () => set({ index: sl.index, value: Number(sel.value) }) },
          ...optionList(r, r.options));
        sel.value = String(sl.value);
        grid.append(el("span", { class: "combo" + (r.editable ? "" : " off") }, sel));
      } else if (typeof r.lo === "number" && typeof r.hi === "number") {
        const num = numberInput({ ...r, value: sl.value }, `${r.name} ${sl.label}`, (v) => set({ index: sl.index, value: v }));
        grid.append(el("div", { class: "drag" }, num));
      } else {
        grid.append(el("span", { class: "shown" }, sl.value_label || "—"));
      }
      grid.append(sl.changed && r.editable && sl.original !== null && sl.original !== undefined
        ? el("span", { class: "small" },
            el("span", { class: "weak" }, `was ${sl.original_label} `),
            el("button", { class: "small", type: "button", title: `Revert ${sl.label} to ${sl.original_label}`, onclick: () => set({ index: sl.index, value: sl.original }) }, "↺"))
        : el("span", {}));
    }
    slotNodes.push(grid);
    if (slots.length > 12) {
      slotNodes.push(el("div", {}, el("button", {
        class: "small",
        type: "button",
        onclick: () => {
          if (xp.slotsAll.has(r.key)) xp.slotsAll.delete(r.key); else xp.slotsAll.add(r.key);
          redraw();
        },
      }, showAll ? "Show first 12 slots" : `Show all ${slots.length} slots`)));
    }
  } else if (r.kind === "range") {
    const input = numberInput(r, r.name, (v) => set({ value: v }));
    const nudge = (d) => () => set({ value: r.value + d * r.step });
    ctl.append(el("div", { class: "drag" },
      el("button", { class: "small", disabled: !r.editable || r.value - r.step < r.lo, onclick: nudge(-1), "aria-label": `${r.name}: one step down` }, "−"),
      input,
      el("button", { class: "small", disabled: !r.editable || r.value + r.step > r.hi, onclick: nudge(1), "aria-label": `${r.name}: one step up` }, "+")));
    more.push(el("span", { class: "weak" }, rangeWords(r)));
  } else if (r.kind === "text") {
    const input = el("input", { type: "text", maxlength: r.max_len, value: r.label, disabled: !r.editable, spellcheck: "false", autocomplete: "off", "aria-label": r.name, "data-ctl": "value" });
    const apply = () => set({ text: input.value });
    input.addEventListener("keydown", (e) => { if (e.key === "Enter") apply(); });
    ctl.append(el("div", { class: "textset" }, input, el("button", { class: "small", disabled: !r.editable, onclick: apply }, "Apply")));
  } else {
    ctl.append(el("span", { class: "shown" }, r.label));
  }
  // a number with no name yet says why on hover (the row's details say it too)
  if (r.unnamed) ctl.title = r.unnamed;
  const drillPages = (r.pages || []).filter((p) => p.drill);
  if (drillPages.length && !r.col) {
    const active = drillPages.find((p) => p.option === r.label) || drillPages[0];
    const edSum = drillPages.reduce((n, p) => n + (p.edited || 0), 0);
    more.push(el("button", {
      class: "small",
      title: `Edit ${active.option} parameters (${active.count} settings) without changing the active selection`,
      onclick: () => openSubOption(active),
    }, edSum ? `Edit ${active.option} › (${edSum})` : `Edit ${active.option} ›`));
  }
  if (r.changed) {
    // a copy in step with its setting takes the setting back along, as its note says (the editor's Revert)
    more.push(el("span", { class: "weak" }, "was " + (r.original || "(empty)")),
      el("button", { class: "small", onclick: () => act("revert", { target: rowTarget(r), key: r.key, ...(r.col ? { src: r.col[0] } : {}) }) }, "Revert"));
  }
  // where the plain Revert changes nothing: a value a Save As kept put back to what the camera wrote, or a copy put back
  // in step with its setting (`put_back`, in the editor's words, with what it does on hover)
  if (r.put_back) more.push(el("button", { class: "small", "data-put-back": "", title: r.put_back_why || undefined, onclick: () => act("restore", { target: rowTarget(r), key: r.key, ...(r.col ? { src: r.col[0] } : {}) }) }, r.put_back));
  const expert = !!(state.prefs && state.prefs.expert);
  const tech = expOpt(state.prefs, "expert_tech_details");
  // a setting whose proofs disagree says so in place of the proof line (the editor sends it in Expert mode only)
  if (r.disputed && expert && tech) more.push(el("span", { class: "proof no", title: "The proofs of this setting disagree: what the editor shows is not counted as proved" }, r.disputed));
  else if (r.proof && expert) more.push(el("span", { class: "proof " + (r.proof_kind || "no"), title: r.proof_why || undefined }, r.proof));
  if (r.raw !== undefined && r.raw !== null) more.push(el("span", { class: "weak mono" }, r.kind === "text" ? `raw bytes: ${r.raw}` : `raw value: ${r.raw}`));
  const under = [...slotNodes];
  if (r.warn) under.push(el("div", { class: "warn" }, plain("⚠ " + r.warn)));
  // view only outside Expert mode (a copy the camera keeps of another setting, or a setting no menu writes): why, in
  // the window's words, the definition's own reason on hover
  if (r.locked) under.push(el("div", { class: "note", "data-locked": "", title: r.locked_why || undefined }, plain(r.locked)));
  // a value the camera keeps in more than one record: compact badge + ⓘ full details + optional inline share toggle
  if (r.copy_badge && r.copy_badge.kind !== "out_of_step") {
    let infoOpen = false;
    const fullNote = el("div", { class: "note copy-full", "data-copy-note": "", hidden: true, title: r.copy_note_why || undefined }, plain(r.copy_note || ""));
    const infoBtn = el("button", {
      class: "small copy-info-btn",
      "aria-expanded": "false",
      title: r.copy_note || r.copy_note_why || "Details",
      onclick: () => {
        infoOpen = !infoOpen;
        fullNote.hidden = !infoOpen;
        infoBtn.setAttribute("aria-expanded", String(infoOpen));
      },
    }, "ⓘ");
    let swEl = null;
    if (r.share_switch) {
      const sw = r.share_switch;
      const box = el("input", {
        type: "checkbox",
        checked: !!sw.separate,
        disabled: !sw.editable,
        onchange: () => act("set", { target: rowTarget(r), key: sw.key, ...(r.col ? { src: r.col[0], col: r.col } : {}), value: box.checked ? sw.separate_val : sw.shared_val }, null, {
          undo: () => { box.checked = !!sw.separate; },
        }),
      });
      swEl = el("label", {
        class: "check share-toggle",
        title: sw.editable ? `${sw.name}: ${sw.now_label} (click to set ${sw.next_label})` : `${sw.name}: view only outside Expert mode`,
      }, box, " Separate per mode");
    }
    under.push(el("div", { class: "copy-bar" },
      el("span", { class: "copy-chip", title: r.copy_note ? `${r.copy_note}${r.copy_note_why ? `\n\n${r.copy_note_why}` : ""}` : (r.copy_note_why || undefined) }, plain(r.copy_badge.short)),
      infoBtn,
      swEl));
    if (r.copy_note) under.push(fullNote);
  } else {
    if (r.copy_note) under.push(el("div", { class: "note" + (r.copy_badge && r.copy_badge.kind === "out_of_step" ? " warn" : ""), "data-copy-note": "", title: r.copy_note_why || undefined }, plain(r.copy_note)));
    if (r.share_switch) {
      const sw = r.share_switch;
      const box = el("input", {
        type: "checkbox",
        checked: !!sw.separate,
        disabled: !sw.editable,
        onchange: () => act("set", { target: rowTarget(r), key: sw.key, ...(r.col ? { src: r.col[0], col: r.col } : {}), value: box.checked ? sw.separate_val : sw.shared_val }, null, {
          undo: () => { box.checked = !!sw.separate; },
        }),
      });
      under.push(el("div", { class: "copy-bar" }, el("label", {
        class: "check share-toggle",
        title: sw.editable ? `${sw.name}: ${sw.now_label} (click to set ${sw.next_label})` : `${sw.name}: view only outside Expert mode`,
      }, box, " Separate per mode")));
    }
  }
  for (const inact of [r.inactive, ...(r.inactive_extra || [])].filter(Boolean)) {
    under.push(el("div", { class: "weak" }, inact.text, " ",
      inact.unlock ? offButton({ class: "small" }, inact.unlock, () => act("activate", {
        target: rowTarget(r), key: r.key, ...(r.col ? { src: r.col[0], col: r.col } : {}),
        ...(inact.menu ? { menu: inact.menu } : {}),
        ...(typeof inact.clause === "number" ? { clause: inact.clause } : {}),
      }), inact.unlock_why) : null,
      // a rule of modes none of this menu's: no Activate, and why
      inact.muted ? el("span", { class: "small", "data-muted": "" }, " " + inact.muted) : null,
      // a rule that needs a device on the HDMI socket: the cable is the owner's
      inact.cable ? el("span", { class: "small" }, " " + inact.cable) : null));
  }
  // greyed on the camera in only some of the modes this menu stands for; Column-3 HDMI hints live in detail only
  if (r.grey_note && !String(r.grey_note).includes("HDMI device")) more.push(el("span", { class: "weak", "data-grey": "" }, r.grey_note));
  // the record id beside the name, as Settings asks (the Main page's rows keep their tile's caption)
  const name = el("div", { class: "name", "data-ctl": "name" }, r.name, expert && r.record_id && !r.caption ? `\u00a0\u00a0${r.record_id}` : null);
  // dimmed where the camera greys it in every mode the menu stands for (`dim`; an older answer: where it is greyed)
  const dim = "dim" in r ? r.dim : !!r.inactive;
  const row = el("div", { class: "row" + (r.changed ? " changed" : "") + (dim ? " inactive" : "") + (r.caption && r.caption === view.focus ? " focus" : ""),
    "data-caption": r.caption, "data-key": r.key, "data-depth": r.depth, style: r.depth ? { "--depth": String(r.depth) } : undefined },
  name, ctl, el("div", { class: "more" }, ...more),
  under.length ? el("div", { class: "under" }, ...under) : null);
  const lines = rowDetail(r);
  if (lines.length) {
    const box = el("div", { class: "detail" }, ...lines);
    const show = (on) => {
      row.classList.toggle("open", on);
      box.hidden = !on;
      name.setAttribute("aria-expanded", String(on));
      if (on) {
        const wrap = box.querySelector(".page-drill-wrap");
        if (wrap && wrap._loadInline) wrap._loadInline(false);
      }
    };
    name.classList.add("dt");
    name.title = "Click for more about this setting";
    pressable(name, () => {
      const on = !xp.detail.has(r.key);
      if (on) xp.detail.add(r.key); else xp.detail.delete(r.key);
      show(on);
    });
    show(xp.detail.has(r.key));
    row._show = show;
    row.append(box);
  }
  // where it sits on the camera, as the window's hover says
  if (r.place) name.title = [r.place, name.title || null].filter(Boolean).join("\n");
  if (r.mymenu_on && !r.col) name.addEventListener("contextmenu", (e) => { e.preventDefault(); showMyMenu(r, e.clientX, e.clientY); });
  row._row = r;
  return row;
}

/** The links to the pages a row's options open on the camera (`pages`), as the window's option list has them: the
 *  chosen option's ("Open the PP1 page"), then the others, each opening its page's group where it is shown. */
function pageLinks(r) {
  const drill = (r.pages || []).filter((p) => p.drill);
  if (drill.length) {
    const saved = xp.inspectOpt.get(r.key);
    let inspected = drill.find((p) => p.option === saved) || drill.find((p) => p.option === r.label) || drill[0];
    const famTitle = inspected.family_title || drill[0].family_title;
    const tab = inspected.open_tab || view.tab;
    const group = inspected.open_group || inspected.group;

    const pillBtns = drill.map((p) => {
      const b = el("button", {
        class: "small page-pill" + (p.option === r.label ? " cur" : "") + (p.option === inspected.option ? " inspecting" : "") + (p.edited ? " edited" : ""),
        title: `Inspect ${p.option} parameters (${p.count} settings) below without changing the active selection`,
        onclick: () => {
          xp.inspectOpt.set(r.key, p.option);
          sel.value = p.option;
          syncPills(p.option);
          loadInline(p.option, false);
        },
      }, p.edited ? `${p.option} › (${p.edited})` : `${p.option} ›`);
      b._opt = p.option;
      return b;
    });
    const pillsEl = el("div", { class: "page-pills" }, ...pillBtns);
    const syncPills = (opt) => {
      for (const b of pillBtns) b.classList.toggle("inspecting", b._opt === opt);
      const chosen = drill.find((p) => p.option === opt);
      if (chosen) inspected = chosen;
    };

    const sel = el("select", {
      "aria-label": `${r.name} inspected parameters`,
      onchange: () => {
        xp.inspectOpt.set(r.key, sel.value);
        syncPills(sel.value);
        loadInline(sel.value, false);
      },
    }, ...drill.map((p) => el("option", { value: p.option }, p.edited ? `${p.option} (${p.edited} edited)` : p.option)));
    sel.value = inspected.option;

    const paramsBox = el("div", { class: "grid inline-params" });
    let loadedKey = null;
    let reqSeq = 0;
    const loadInline = async (opt, force = false) => {
      if (r.col) return;
      const key = `${state ? state.rev : 0}|${view.target}|${curMenu() || ""}|${r.key}|${opt}`;
      if (!force && loadedKey === key) return;
      const seq = ++reqSeq;
      let j = !force ? xp.inlineCache.get(key) : null;
      if (!j) {
        if (!paramsBox.childElementCount) {
          paramsBox.replaceChildren(el("div", { class: "small weak", style: { gridColumn: "1 / -1" } }, "Loading parameters…"));
        }
        try {
          j = await api("option_page", {
            target: view.target,
            tab,
            group,
            owner_key: r.key,
            owner_name: r.name,
            option: opt,
          });
        } catch {
          if (seq === reqSeq) paramsBox.replaceChildren();
          return;
        }
      }
      if (seq !== reqSeq || !j || !Array.isArray(j.rows)) return;
      xp.inlineCache.set(key, j);
      loadedKey = key;
      paramsBox.replaceChildren(...groupRows({ name: j.group || group, rows: j.rows, layout: j.layout }, `inline:${tab}:${group}:${opt}`));
      foldRows(paramsBox);
    };

    const inspectorEl = el("div", { class: "inline-inspector" },
      el("div", { class: "inline-inspector-head" },
        el("span", { class: "small weak" }, "Parameters:"),
        el("span", { class: "combo narrow" }, sel),
        el("button", {
          class: "small",
          title: "Expand all parameter sections below",
          onclick: () => {
            for (const h of paramsBox.querySelectorAll(".rowhead, .rowownfold")) {
              if (h.dataset.fold) xp.rowFolds.delete(h.dataset.fold);
              if (h._show) h._show();
            }
            foldRows(paramsBox);
          },
        }, "Expand all"),
        el("button", {
          class: "small",
          title: "Collapse all parameter sections below",
          onclick: () => {
            for (const h of paramsBox.querySelectorAll(".rowhead, .rowownfold")) {
              if (h.dataset.fold) xp.rowFolds.add(h.dataset.fold);
              if (h._show) h._show();
            }
            foldRows(paramsBox);
          },
        }, "Collapse all"),
        el("button", {
          class: "small",
          title: "Open all parameters in the center list with full help text",
          onclick: () => openSubOption(drill.find((p) => p.option === sel.value) || inspected),
        }, "Open in center pane"),
        famTitle ? el("button", {
          class: "small",
          title: `Compare all columns side by side in ${famTitle}`,
          onclick: () => openSubTable(tab, group, famTitle, r.key),
        }, "Compare all in table") : null),
      paramsBox);

    const grip = el("div", {
      class: "split-grip",
      role: "separator",
      "aria-orientation": "horizontal",
      tabindex: "0",
      "aria-label": "Resize options and parameters split",
      title: "Drag to resize; double-click to reset",
    });
    const setH = (next) => {
      const h = Math.max(36, Math.min(280, Math.round(next)));
      pillsEl.style.height = h + "px";
      pillsEl.classList.add("sized");
      store.set("drill_split", String(h));
    };
    const resetH = () => {
      pillsEl.style.height = "";
      pillsEl.classList.remove("sized");
      store.set("drill_split", "");
    };
    const savedH = Number(store.get("drill_split") || "");
    if (Number.isFinite(savedH) && savedH >= 36) setH(savedH);
    const curHeight = () => parseInt(pillsEl.style.height, 10)
      || (pillsEl.getBoundingClientRect ? Math.round(pillsEl.getBoundingClientRect().height) : 0)
      || pillsEl.offsetHeight || 80;
    grip.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      e.stopPropagation();
      const startY = e.clientY;
      const startH = curHeight();
      grip.classList.add("drag");
      if (grip.setPointerCapture) grip.setPointerCapture(e.pointerId);
      const onMove = (ev) => setH(startH + (ev.clientY - startY));
      const onUp = () => { grip.classList.remove("drag"); grip.removeEventListener("pointermove", onMove); };
      grip.addEventListener("pointermove", onMove);
      grip.addEventListener("pointerup", onUp, { once: true });
      grip.addEventListener("pointercancel", onUp, { once: true });
    });
    grip.addEventListener("dblclick", resetH);
    grip.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown") { e.preventDefault(); setH(curHeight() + 16); }
      else if (e.key === "ArrowUp") { e.preventDefault(); setH(curHeight() - 16); }
    });

    const wrap = el("div", { class: "page-drill-wrap" }, pillsEl, grip, inspectorEl);
    wrap._loadInline = (force) => loadInline(sel.value, force);
    return wrap;
  }
  const link = (p, words) => el("a", { href: "#", "data-page": p.option, title: `The ${p.count} settings the camera lists on the page ${p.option} opens`,
    onclick: (e) => { e.preventDefault(); openSetting({ ...p, tab: p.open_tab }); } }, words);
  const now = r.pages.find((p) => p.option === r.label);
  const others = r.pages.filter((p) => p !== now);
  return el("div", { class: "small pages" }, now ? link(now, now.words) : null,
    others.length ? el("span", { class: "weak" }, now ? "  · Other pages: " : "Pages: ") : null,
    ...others.flatMap((p, i) => [i ? " · " : "", link(p, p.option)]));
}

function formatWbOffset(v, negCh, posCh, hi) {
  if (!v) return "0";
  const ch = v < 0 ? negCh : posCh;
  const mag = Math.abs(v);
  if (Math.abs(hi) >= 1000) {
    const whole = Math.floor(mag / 1000);
    const rem = mag % 1000;
    if (!rem) return `${ch}${whole}`;
    const frac = String(rem).padStart(3, "0").replace(/0+$/, "");
    return `${ch}${whole}.${frac}`;
  }
  return `${ch}${mag}`;
}

function drawWbFineTuneGrid(abSub, gmSub, option) {
  const abLo = typeof abSub.lo === "number" ? abSub.lo : -7000;
  const abHi = typeof abSub.hi === "number" ? abSub.hi : 7000;
  const abStep = Math.max(1, abSub.step || 500);
  const gmLo = typeof gmSub.lo === "number" ? gmSub.lo : -7000;
  const gmHi = typeof gmSub.hi === "number" ? gmSub.hi : 7000;
  const gmStep = Math.max(1, gmSub.step || 250);
  const abVal = typeof abSub.value === "number" ? abSub.value : 0;
  const gmVal = typeof gmSub.value === "number" ? gmSub.value : 0;
  const editable = !!(abSub.editable && gmSub.editable);
  const badgeTxt = `(${formatWbOffset(abVal, "B", "A", abHi)}, ${formatWbOffset(gmVal, "M", "G", gmHi)})`;
  const W = 180, H = 180;
  const canvas = el("canvas", {
    class: "wb-canvas" + (editable ? "" : " ro"),
    width: String(W),
    height: String(H),
    role: "img",
    "aria-label": `${option} White Balance Fine-Tune Grid ${badgeTxt}`,
  });
  const paintPad = (curAb, curGm) => {
    const ctx = typeof canvas.getContext === "function" ? canvas.getContext("2d") : null;
    if (!ctx) return;
    if (typeof ctx.createImageData === "function") {
      const img = ctx.createImageData(W, H);
      const data = img.data;
      const TL = [0x00, 0xBB, 0x44], TR = [0xCC, 0xBB, 0x00], BL = [0x22, 0x44, 0xBB], BR = [0xCC, 0x00, 0x88], C = [0xC4, 0xCC, 0xCC];
      for (let py = 0; py < H; py++) {
        const v = py / (H - 1), dv = v - 0.5;
        for (let px = 0; px < W; px++) {
          const u = px / (W - 1), du = u - 0.5;
          let wc, wA, wB, cA, cB;
          if (dv <= 0 && -dv >= Math.abs(du)) { wc = 1 + 2 * dv; wA = -dv - du; wB = -dv + du; cA = TL; cB = TR; }
          else if (du >= 0 && du >= Math.abs(dv)) { wc = 1 - 2 * du; wA = du - dv; wB = du + dv; cA = TR; cB = BR; }
          else if (dv >= 0 && dv >= Math.abs(du)) { wc = 1 - 2 * dv; wA = dv + du; wB = dv - du; cA = BR; cB = BL; }
          else { wc = 1 + 2 * du; wA = -du + dv; wB = -du - dv; cA = BL; cB = TL; }
          const off = (py * W + px) * 4;
          data[off] = Math.round(wc * C[0] + wA * cA[0] + wB * cB[0]);
          data[off + 1] = Math.round(wc * C[1] + wA * cA[1] + wB * cB[1]);
          data[off + 2] = Math.round(wc * C[2] + wA * cA[2] + wB * cB[2]);
          data[off + 3] = 255;
        }
      }
      ctx.putImageData(img, 0, 0);
    }
    ctx.strokeStyle = "rgba(0,0,0,0.18)";
    ctx.lineWidth = 1;
    for (let k = 1; k < 14; k++) {
      const p = (k / 14) * W;
      ctx.beginPath(); ctx.moveTo(p, 0); ctx.lineTo(p, H); ctx.stroke();
      ctx.beginPath(); ctx.moveTo(0, p); ctx.lineTo(W, p); ctx.stroke();
    }
    ctx.strokeStyle = "rgba(20,20,20,0.55)";
    ctx.lineWidth = 1.2;
    ctx.beginPath(); ctx.moveTo(W / 2, 0); ctx.lineTo(W / 2, H); ctx.stroke();
    ctx.beginPath(); ctx.moveTo(0, H / 2); ctx.lineTo(W, H / 2); ctx.stroke();
    const nx = Math.max(0, Math.min(1, (curAb - abLo) / (abHi - abLo)));
    const ny = Math.max(0, Math.min(1, 1 - (curGm - gmLo) / (gmHi - gmLo)));
    const x = nx * W, y = ny * H;
    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = 2;
    ctx.beginPath(); ctx.moveTo(x - 7, y); ctx.lineTo(x + 7, y); ctx.stroke();
    ctx.beginPath(); ctx.moveTo(x, y - 7); ctx.lineTo(x, y + 7); ctx.stroke();
    ctx.fillStyle = "#dd5533";
    ctx.beginPath(); ctx.arc(x, y, 5, 0, Math.PI * 2); ctx.fill();
    ctx.strokeStyle = "#ffffff"; ctx.lineWidth = 1.5; ctx.stroke();
  };
  paintPad(abVal, gmVal);

  const commitPair = async (nextAb, nextGm) => {
    if (!editable) return;
    if (nextAb !== abVal) await setSetting(abSub, { value: nextAb });
    if (nextGm !== gmVal) await setSetting(gmSub, { value: nextGm });
  };
  const atEvent = (ev) => {
    const rect = canvas.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const nx = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
    const ny = Math.max(0, Math.min(1, 1 - (ev.clientY - rect.top) / rect.height));
    const nextAb = snapToStep(Math.round(abLo + nx * (abHi - abLo)), abLo, abHi, abStep);
    const nextGm = snapToStep(Math.round(gmLo + ny * (gmHi - gmLo)), gmLo, gmHi, gmStep);
    paintPad(nextAb, nextGm);
    return [nextAb, nextGm];
  };
  if (editable) {
    let dragging = false;
    let lastPick = null;
    canvas.addEventListener("pointerdown", (ev) => {
      dragging = true;
      if (typeof canvas.setPointerCapture === "function") canvas.setPointerCapture(ev.pointerId);
      lastPick = atEvent(ev);
    });
    canvas.addEventListener("pointermove", (ev) => { if (dragging) lastPick = atEvent(ev); });
    const finish = () => {
      if (!dragging) return;
      dragging = false;
      if (lastPick) commitPair(lastPick[0], lastPick[1]);
      lastPick = null;
    };
    canvas.addEventListener("pointerup", finish);
    canvas.addEventListener("pointercancel", finish);
  }
  const resetBtn = el("button", {
    class: "small",
    type: "button",
    disabled: !editable || (abVal === 0 && gmVal === 0),
    onclick: () => commitPair(0, 0),
  }, "Pos. Reset");
  return el("div", { class: "wb-pad-box" },
    el("div", { class: "wb-pad-head" },
      el("span", { class: "strong" }, `For ${option}: White Balance Fine-Tune Grid`),
      el("span", { class: "strong" }, badgeTxt),
      resetBtn),
    el("div", { class: "wb-pad-grid" },
      el("span", {}), el("span", { class: "wb-axis wb-axis-g" }, "G"), el("span", {}),
      el("span", { class: "wb-axis wb-axis-b" }, "B"), canvas, el("span", { class: "wb-axis wb-axis-a" }, "A"),
      el("span", {}), el("span", { class: "wb-axis wb-axis-m" }, "M"), el("span", {})));
}

/** The detail panel's lines the row does not show already. */
function rowDetail(r) {
  const h = state.row_hovers || {};
  const expert = !!(state.prefs && state.prefs.expert);
  const tech = expOpt(state.prefs, "expert_tech_details");
  const recPages = expOpt(state.prefs, "expert_record_pages");
  const out = [];
  // in a camera's menu a row is titled as the camera draws it there: the setting's full name heads its details
  if (r.full_name) out.push(el("div", { class: "strong", title: "The setting's full name" }, r.full_name));
  // a search's hit in a camera's menu: where it is, and a way there (that menu shown, its tab and group open)
  if (r.open && r.open.where && !r.col) {
    out.push(el("div", { class: "small" }, el("a", { href: "#", "data-open": "", title: "Show the camera menu that has this setting, with the setting open",
      onclick: (e) => { e.preventDefault(); openSetting(r.open); } }, `Open in ${r.open.where}`)));
  }
  // the photographer's line first: whose words the help is, as the window's hover says, the camera's own (a help file
  // on that computer) or Camset's
  if (r.help) out.push(el("div", { class: "help", title: r.help_from_file ? h.help : h.help_own }, r.help));
  // a setting this camera's menu does not have, said in plain words where the proof badge does not say it
  if (r.not_on_camera && !(expert && state.prefs.show_proof)) out.push(el("div", { class: "small weak" }, "Not on this camera's menu"));
  // as under the window's option list: the options with a choice of their own (named in Expert mode), and the choice
  // of the one chosen now, changed as on its own row
  if (r.subs) {
    const box = el("div", { class: "subs" },
      tech ? el("div", { class: "weak" }, `These options have a choice of their own on the camera: ${r.subs.options.join(", ")}`) : null);
    // every choice of the option chosen now, in the definition's order, and any other edited or opened from elsewhere
    const flat = !!(state.prefs && state.prefs.flat_list);
    const visSubs = (r.subs.rows || []).filter((x) => x.option === r.subs.now || x.changed || x.key === xp.subFocus);
    const drawnPads = new Set();
    for (const abSub of visSubs) {
      if (!String(abSub.name || "").includes("A-B")) continue;
      const gmName = String(abSub.name).replace("A-B", "G-M");
      const gmSub = visSubs.find((g) => g.option === abSub.option && g.name === gmName);
      if (!gmSub) continue;
      const pid = `${abSub.option}::${abSub.name}`;
      if (drawnPads.has(pid)) continue;
      drawnPads.add(pid);
      box.append(drawWbFineTuneGrid(abSub, gmSub, abSub.option));
    }
    for (const s of visSubs) {
      const title = s.option !== r.subs.now ? `The camera shows this choice beside ${s.option} when ${s.option} is chosen; it is shown here as it is edited or was opened.`
        : flat ? "The choice the camera shows beside this option. It is also a row of its own in this group." : "The choice the camera shows beside this option (Right opens it on the camera).";
      const one = el("div", { class: "grid" + (s.key === xp.subFocus ? " focus" : "") }, drawRow(r.col ? { ...s, col: r.col } : s));
      box.append(el("div", { class: "strong", title }, `For ${s.option}:`), one);
    }
    out.push(box);
  }
  if (Array.isArray(r.preset_slots) && r.preset_slots.length) {
    const tbl = el("table", { class: "egrid preset-tbl" },
      el("thead", {}, el("tr", {}, ...["Slot", "Status", "Lens", "Serial", "Focal length", "Focus pos.", "Zoom pos."].map((h) => el("th", {}, h)))),
      el("tbody", {}, ...r.preset_slots.map((sl) => el("tr", {},
        el("td", {}, el("strong", {}, `Preset ${sl.slot}`)),
        el("td", {}, sl.status),
        el("td", {}, sl.lens),
        el("td", {}, sl.serial),
        el("td", {}, sl.focal_length),
        el("td", {}, sl.focus_pos),
        el("td", {}, sl.zoom_pos)))));
    out.push(el("div", { class: "scrollx" }, tbl));
  }
  if (Array.isArray(r.orientations) && r.orientations.length) {
    const hasCur = r.orientations.some((o) => o.current);
    const tbl = el("table", { class: "egrid af-orient-table" },
      el("thead", {}, el("tr", {}, ...["Setting", "Horizontal", "Vertical (Grip Up)", "Vertical (Grip Down)"].map((h) => el("th", {}, h)))),
      el("tbody", {}, ...r.orientations.map((o) => el("tr", {},
        el("td", { class: o.current ? "strong" : undefined }, o.name),
        el("td", {}, o.h || "—"),
        el("td", {}, o.up || "—"),
        el("td", {}, o.down || "—")))));
    out.push(el("details", { class: "af-orient", open: hasCur },
      el("summary", { class: "strong" }, "Saved values by camera orientation"),
      el("div", { class: "scrollx" }, tbl)));
  }
  // the pages its options open (Picture Profile's PP1…): the chosen option's link first, the others after it
  if (r.pages && !r.col) out.push(pageLinks(r));
  // a sub-choice listed by a search: as on the camera it is beside its row's option, which this opens
  if (r.beside && !r.col) {
    out.push(el("div", { class: "small" }, el("a", { href: "#", title: `As on the camera it is beside ${r.beside.option} of ${r.beside.name}`,
      onclick: (e) => { e.preventDefault(); openSetting({ ...r.beside, key: r.key }); } }, `Open beside ${r.beside.name} > ${r.beside.option}`)));
  }
  // the mapping team's note, and the records and what is written with them: Expert tech details only
  if (tech && r.note) out.push(el("div", { class: "note" }, r.note));
  if (r.unnamed) out.push(el("div", { class: "note" }, r.unnamed));
  const meta = [];
  if (r.modes) meta.push(el("span", { class: "modes", title: h.modes }, `Applies in: ${r.modes}`));
  // where the camera greys it whatever the file holds (`grey_in`)
  if (r.grey_in) meta.push(el("span", { class: "modes", "data-grey-in": "" }, r.grey_in));
  if (r.stored === "sets") meta.push(el("span", { class: "weak", title: "Registering a memory (Camera Set. Memory) copies this setting into it. The Memories page shows them side by side." }, "Kept in the memories too"));
  if (r.stored === "live" && tech) meta.push(el("span", { class: "weak", title: h.live }, "Live settings only"));
  if (r.record && tech) meta.push(el("span", { class: "weak", title: h.record }, r.record));
  if (meta.length) out.push(el("div", { class: "meta" }, ...meta));
  // the values its menus never offer, and a factory value the camera writes itself, in the window's words (not_offered_lines)
  for (const n of r.not_offered || []) out.push(el("div", { class: "note", title: n.title || undefined }, n.text));
  if (r.display_rule) out.push(el("div", { class: "weak" }, `Shown differently on the camera: ${r.display_rule}`));
  // the values the gate holds back, in the window's words (hidden_words), as its detail panel says them
  if (r.hidden_words && tech) out.push(el("div", { class: "weak" }, r.hidden_words));
  if (r.kind === "fixed") out.push(el("div", { class: "weak" }, "Only one value is known for this setting, so it cannot be changed here."));
  if (r.compare_text !== undefined) out.push(el("div", {}, el("span", { class: "weak" }, "Compare file: "), el("span", { class: "cmpval" }, r.compare_text)));
  if ((tech && r.records) || (recPages && !r.col && r.record_hex)) {
    out.push(el("div", { class: "meta" },
      tech && r.records ? el("span", { class: "weak" }, r.records) : null,
      recPages && !r.col && r.record_hex ? el("button", { class: "small", title: h.record_map, onclick: () => showInMap(r.record_hex) }, "Show in record map") : null));
  }
  if (r.mymenu_on && !r.col) out.push(el("div", { class: "meta" }, ...myMenuItems(r)));
  return out;
}

// --- Resizable table columns ---

/** Persist dragged column widths under `camset_cw_<key>` and index `<key>` in `camset_cw_keys` for reset cleanup. */
function saveColWidths(key, widths) {
  store.set("cw_" + key, JSON.stringify(widths));
  let keys = [];
  try {
    const raw = JSON.parse(store.get("cw_keys") || "[]");
    if (Array.isArray(raw)) keys = raw;
  } catch {}
  if (!keys.includes(key)) {
    keys.push(key);
    store.set("cw_keys", JSON.stringify(keys));
  }
}

/** Make a `<table>`'s columns drag-resizable, replicating the proof viewer's structure-tree grip pattern.
 *  A grip at each header cell's right edge (except the last resizable column, and any column whose `<th>`
 *  carries `skipClass`) can be dragged to resize; double-click resets to default; ArrowLeft/ArrowRight
 *  resize by 1rem (16 px). Widths persist in localStorage under `camset_cw_<key>`. The table gets
 *  `table-layout: fixed` and a `<colgroup>` of `<col>` elements whose widths the drag updates. */
function wireTableGrips(table, key, defaults, skipClass) {
  const ths = [...table.querySelectorAll("thead > tr > th")];
  const n = ths.length;
  if (n < 2) return;
  let stored = null;
  try { stored = JSON.parse(store.get("cw_" + key) || "null"); } catch {}
  const widths = (stored && Array.isArray(stored) && stored.length === n) ? stored.slice() : defaults.slice();
  while (widths.length < n) widths.push(120);
  table.style.tableLayout = "fixed";
  const syncTableW = () => { table.style.width = widths.reduce((a, b) => a + b, 0) + "px"; };
  syncTableW();
  const cg = el("colgroup");
  const cols = [];
  for (let i = 0; i < n; i++) { const c = el("col", { style: { width: widths[i] + "px" } }); cols.push(c); cg.append(c); }
  table.prepend(cg);
  for (let i = 0; i < n; i++) {
    if (skipClass && ths[i].classList.contains(skipClass)) continue;
    const grip = el("span", { class: "colgrip", role: "separator", tabindex: "0",
      "aria-label": "Resize column", "data-col": String(i), title: "Drag to resize; double-click to reset" });
    ths[i].append(grip);
  }
  const save = () => saveColWidths(key, widths);
  table.addEventListener("pointerdown", (e) => {
    const grip = e.target.closest && e.target.closest(".colgrip");
    if (!grip || !table.contains(grip)) return;
    e.preventDefault(); e.stopPropagation();
    const i = +grip.dataset.col, x0 = e.clientX, w0 = widths[i];
    grip.classList.add("drag");
    if (grip.setPointerCapture) grip.setPointerCapture(e.pointerId);
    const onMove = (ev) => { widths[i] = Math.max(36, Math.round(w0 + ev.clientX - x0)); cols[i].style.width = widths[i] + "px"; syncTableW(); };
    const onUp = () => { grip.classList.remove("drag"); grip.removeEventListener("pointermove", onMove); save(); };
    grip.addEventListener("pointermove", onMove);
    grip.addEventListener("pointerup", onUp, { once: true });
    grip.addEventListener("pointercancel", onUp, { once: true });
  });
  table.addEventListener("dblclick", (e) => {
    const grip = e.target.closest && e.target.closest(".colgrip");
    if (!grip || !table.contains(grip)) return;
    const i = +grip.dataset.col;
    widths[i] = defaults[i] || 120; cols[i].style.width = widths[i] + "px"; syncTableW(); save();
  });
  // a grip's click must not reach a header button beneath it (the compare matrix's column menu)
  table.addEventListener("click", (e) => { if (e.target.closest && e.target.closest(".colgrip")) e.stopPropagation(); }, true);
  table.addEventListener("keydown", (e) => {
    const grip = e.target.closest && e.target.closest(".colgrip");
    if (!grip || !table.contains(grip)) return;
    const step = 16; let delta = 0;
    if (e.key === "ArrowLeft") delta = -step; else if (e.key === "ArrowRight") delta = step; else return;
    e.preventDefault();
    const i = +grip.dataset.col;
    widths[i] = Math.max(36, widths[i] + delta); cols[i].style.width = widths[i] + "px"; syncTableW(); save();
  });
}

/** A family (Picture Profiles, Creative Looks) as the window's table: a row per parameter, a column per profile, its
 *  cells made when the group is first opened. */
function drawFamily(g, open, allOpen) {
  const body = el("div", { class: "fam" });
  const d = el("details", { class: "grp", open: allOpen || open.has(g.name) || g.rows.some((r) => r.key === xp.reveal), "data-group": g.name },
    el("summary", { style: { "--c": g.color } }, ...groupHead(g)), body);
  d._group = g;
  const fill = () => {
    if (body.childElementCount) return;
    // the group as it is now (patchGroups keeps it up to date while folded); Only edited keeps the changed cells, as
    // the window's table keeps only the edited settings
    const now = d._group;
    const byKey = new Map(now.rows.map((r) => [r.key, r]));
    const lines = now.params.map((p, i) => [p, now.cells[i].map((k) => (k && byKey.get(k)) || null)]).filter(([, cells]) => cells.some(Boolean));
    const famTable = el("table", { class: "egrid" },
      el("thead", {}, el("tr", {}, el("th", {}, "Parameter"), ...now.profiles.map((p) => el("th", {}, p)))),
      el("tbody", {}, ...lines.map(([name, cells]) => el("tr", {}, el("td", {}, name), ...cells.map(familyCell)))));
    wireTableGrips(famTable, "family", [200, ...now.profiles.map(() => 200)]);
    body.append(el("div", { class: "small weak" }, now.note),
      el("div", { class: "scrollx" }, famTable));
  };
  if (d.open) fill();
  d.addEventListener("toggle", () => {
    if (d.open) { open.add(g.name); fill(); } else open.delete(g.name);
  });
  return d;
}

/** One cell of a family's table: the setting's control, named by its place (`cell_title`). */
function familyCell(r) {
  if (!r) return el("td", {});
  const set = (value) => setSetting(r, { value });
  let ctl;
  if (r.kind === "choice") {
    // the values in words as a row's list has them, the ones the camera refuses marked (choosing one makes the camera
    // reject the whole file)
    const sel = el("select", { disabled: !r.editable, "aria-label": r.cell_title, "data-ctl": "value", onchange: () => set(Number(sel.value)) },
      ...optionList(r, r.options));
    sel.value = String(r.value);
    ctl = el("span", { class: "combo" + (r.editable ? "" : " off") }, sel);
  } else if (r.kind === "range") {
    ctl = el("div", { class: "drag" }, numberInput(r, r.cell_title, set));
  } else {
    ctl = el("span", {}, r.label);
  }
  // its place, and why a number has no name yet, on hover (the window's table cell)
  const title = [r.cell_title, r.unnamed].filter(Boolean).join("\n\n") || undefined;
  const td = el("td", { class: r.changed ? "fam-changed" : undefined, title, "data-key": r.key }, ctl);
  td._row = r;
  return td;
}

/** Where the Menu shows the settings of a tab, as the window has it (`shown_view`): the tab's own entry, or for a tab
 *  with none the editor's route (`routes`): the My Menu page, or Other. */
function menuPlace(tab) {
  const r = (state.routes || {})[tab];
  return r ? { page: r.page, tab: r.tab || null } : { page: "tab", tab };
}

/** Open a setting in its tab (or where the Menu shows it: `open_tab`, the entry for what the camera's menus do not
 *  hold as on the camera, else where the Menu shows its tab: `menuPlace`), with its group and details unfolded, and
 *  bring it into view. Its group is the one that shows it in the layout in use, as the editor names it
 *  (`open_group`: as on the camera, the camera group whose page holds its row), else its own. Where the definition
 *  lists the camera's menus, the editor names the menu that shows it (`open_menu`, as the window's jump picks it), which
 *  the page then shows, and the row there that shows it where that is another's (`open_key`: a copy in its setting's
 *  row). Answers the row (or the sub-choice's box) brought into view, if any. */
async function openSetting(s) {
  cmpPickClose();
  const menu = s.open_menu && s.open_menu !== curMenu() ? s.open_menu : null;
  if (menu) view.menu = menu;
  const place = menuPlace(s.open_tab || s.tab);
  view.page = place.page;
  if (place.tab) view.tab = place.tab;
  view.sub = (s.open_sub && place.page === "tab") ? { ...s.open_sub, tab: place.tab } : null;
  clearSearch();
  const where = place.page === "tab" ? place.tab : place.page;
  if (!openGroups.has(where)) openGroups.set(where, new Set());
  openGroups.get(where).add(s.open_group || s.group);
  const shown = s.open_key || s.key;
  xp.detail.add(shown);
  xp.reveal = shown;
  xp.subFocus = shown;
  drawSide();
  await drawContent(contentKey());
  // another menu: its Menu column follows once the page is drawn (asked before, the state's answer would race the
  // page's own request and could have it dropped)
  if (menu) refresh();
  // its own row of the group, not its copy in another row's details (a choice shown under its option)
  const key = CSS.escape(shown);
  let at = document.querySelector(`details.grp > .grid > [data-key="${key}"]`);
  if (!at) {
    // as on the camera a sub-choice is no row: its owner's row opens, its details showing it beside the option, marked
    const owner = [...document.querySelectorAll("details.grp > .grid > .row")].find((n) => n._row && n._row.subs && (n._row.subs.rows || []).some((x) => x.key === shown));
    if (owner) {
      xp.detail.add(owner._row.key);
      if (owner.hidden) unfoldTo(owner);
      redrawRow(owner, owner._row);
      const fresh = document.querySelector(`details.grp > .grid > [data-key="${CSS.escape(owner._row.key)}"]`);
      at = (fresh && fresh.querySelector(`.subs [data-key="${key}"]`)) || fresh;
    }
  }
  if (!at && xp.alsoReg.has(shown)) {
    // a record a screen's also-kept section holds: the section opens, then the row is there to find
    const alsoId = xp.alsoReg.get(shown);
    const head = document.querySelector(`[data-also="${CSS.escape(alsoId)}"]`);
    if (head && !xp.screenAlso.has(alsoId)) head.querySelector(".name").click();
  }
  at = at || document.querySelector(`[data-key="${key}"]`);
  if (at && at.hidden) unfoldTo(at);
  if (at) at.scrollIntoView({ block: "center" });
  xp.reveal = null;
  return at;
}

/** Show a row a folded heading of the camera's layout hides: the headings above it unfold, the nearest first. */
function unfoldTo(node) {
  let depth = Number(node.dataset.depth || 0);
  for (let n = node.previousElementSibling; n && depth > 0; n = n.previousElementSibling) {
    const d = Number(n.dataset.depth || 0);
    if (d >= depth) continue;
    if (n.classList.contains("rowhead") && n.classList.contains("folded")) n.querySelector(".name").click();
    depth = d;
  }
}

/** "Show in record map": the record map, searched for the record, as the window's button does. */
function showInMap(hex) {
  view.page = "records";
  view.q = hex;
  hits = null;
  $("search").value = hex;
  $("b-clear").hidden = false;
  drawSide();
  drawContent(contentKey());
}

/** A value whose label is its own number ("30 [30]") shown once, as one without a label is. */
const sameNumber = (t) => String(t ?? "").replace(/^([+-]?\d+(?:\.\d+)?)\s*\[\1\]$/, "$1");

/** Every edit: where, which setting, what it was and is, as the window's All edits; Revert puts back that setting
 *  alone (by its key), or bytes no setting covers by their record. */
function drawChanges(list) {
  const head = el("div", { class: "head" }, el("h1", {}, "All edits"));
  if (!list.length) return [head, el("p", {}, "No edits yet.")];
  const t = el("table", { class: "egrid" },
    el("thead", {}, el("tr", {}, el("th", {}, "Where"), el("th", {}, "Setting"), el("th", {}, "Was"), el("th", {}, "Now"), el("th", {}, ""))),
    el("tbody", {}, ...list.map((c) => el("tr", {},
      el("td", {}, c.where), el("td", {}, c.name), el("td", {}, sameNumber(c.was)), el("td", { class: "now" }, sameNumber(c.now)),
      el("td", {}, el("button", { class: "small", title: c.revert_words || undefined, onclick: () => (c.key ? act("revert", { target: c.section, key: c.key }) : act("revert_record", { section: c.section, id: c.id })) }, "Revert"))))));
  wireTableGrips(t, "edits", [160, 200, 120, 120, 80]);
  return [head, el("div", { class: "scrollx" }, t)];
}


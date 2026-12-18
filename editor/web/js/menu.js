// --- Main: its tiles and rows ---

/** The Main page: its pages (Stills, Movie, …), the tiles, then every setting they show as rows. */
function drawMain(j) {
  for (const r of j.rows || []) if (r && r.key && !r.col) knownRowsByKey.set(r.key, r);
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

const knownRowsByKey = new Map();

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
      const tag = e.target && e.target.tagName;
      if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA" || (e.target && e.target.closest && e.target.closest(".screensplit, .func-picker"))) return;
      const foldRow = e.target && e.target.closest && e.target.closest(".rowhead, .rowownfold");
      if (e.key === "ArrowRight" && foldRow && foldRow._setFolded && foldRow.classList.contains("folded")) {
        e.preventDefault();
        foldRow._setFolded(false);
        return;
      }
      if (e.key === "ArrowLeft" && foldRow && foldRow._setFolded && !foldRow.classList.contains("folded")) {
        e.preventDefault();
        foldRow._setFolded(true);
        return;
      }
      if (e.key === "ArrowLeft" && sum) {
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
  for (const r of g.rows || []) if (r && r.key && !r.col) knownRowsByKey.set(r.key, r);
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
        byHoldParam.set(`${curHold}\u0000${param}`, { reg: r, val: null });
      }
    }
    curHold = "";
    for (const m of lines.slice(startIdx + 1, endIdx)) {
      if ("head" in m && m.depth === headDepth + 1) curHold = holdOrder.includes(m.head) ? m.head : "";
      else if ("key" in m && curHold) {
        const r = byKey.get(m.key);
        const canon = r ? (r.full_name || r.name) : "";
        if (!r || canon.endsWith(": registered")) continue;
        const cell = byHoldParam.get(`${curHold}\u0000${canon}`);
        if (cell) { cell.val = r; used.add(m.key); }
      }
    }
    if (holdOrder.length < 2 || paramNames.length < 2) return null;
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
    const renderCellControl = (val, titleLbl, slObj) => {
      if (slObj) {
        const curV = slObj.value;
        if (Array.isArray(val.options) && val.options.length >= 2) {
          const sel = el("select", { "aria-label": titleLbl, disabled: !val.editable, "data-ctl": "value",
            onchange: () => setHold(val, { index: slObj.index, value: Number(sel.value) }, () => { sel.value = String(curV); }) }, ...optionList(val, val.options));
          sel.value = String(curV);
          return el("span", { class: "combo narrow" + (val.editable ? "" : " off") }, sel);
        }
        if (typeof val.lo === "number" && typeof val.hi === "number") {
          const numEl = numberInput({ ...val, value: curV }, titleLbl, (v) => setHold(val, { index: slObj.index, value: v }, () => { numEl.value = shownNumber(val, curV); }));
          return el("div", { class: "drag" }, numEl);
        }
        return el("span", { class: "shown" }, slObj.value_label || "—");
      }
      if (val.kind === "choice") {
        const sel = el("select", { "aria-label": titleLbl, disabled: !val.editable, "data-ctl": "value",
          onchange: () => setHold(val, { value: Number(sel.value) }, () => { sel.value = String(val.value); }) }, ...optionList(val, val.options));
        sel.value = String(val.value);
        return el("span", { class: "combo narrow" + (val.editable ? "" : " off") }, sel);
      }
      if (val.kind === "range") {
        const numEl = numberInput(val, titleLbl, (v) => setHold(val, { value: v }, () => { numEl.value = shownNumber(val, val.value); }));
        return el("div", { class: "drag" }, numEl);
      }
      return el("span", { class: "shown" }, val.label);
    };
    const tbodyRows = [];
    for (const param of paramNames) {
      const visSubs = [];
      for (const sub of (subsByParam.get(param) || [])) {
        const anyVisible = sub.slots.some((sl) => sl && (!cleanMode || !sl.row.internal || (sl.slot ? sl.slot.changed : sl.row.changed)));
        if (!anyVisible) continue;
        const anyChanged = sub.slots.some((sl) => sl && (sl.slot ? sl.slot.changed : sl.row.changed));
        const revealMatch = !!(xp.reveal && sub.slots.some((sl) => sl && sl.row.key === xp.reveal));
        const triggerMatched = holdOrder.some((h) => {
          const cell = byHoldParam.get(`${h}\u0000${param}`);
          return !!(cell && cell.val && holdTriggerMatches(sub.trigger, cell.val.label || ""));
        });
        visSubs.push({ ...sub, anyChanged, revealMatch, triggerMatched });
      }
      const subKey = `${where}::${g.name}::${param}`;
      const manual = xp.holdSubOpen.has(subKey) ? xp.holdSubOpen.get(subKey) : null;
      const openStates = visSubs.map((sub) => sub.revealMatch || sub.anyChanged || (manual !== null ? manual : sub.triggerMatched));
      const anySubOpen = openStates.some(Boolean);
      const nameTd = visSubs.length
        ? el("td", {}, el("button", {
            type: "button",
            class: "hold-parent-btn" + (anySubOpen ? " open" : ""),
            title: "Show or hide saved sub-settings for this parameter across Custom Holds",
            onclick: () => { xp.holdSubOpen.set(subKey, !anySubOpen); redraw(); },
          }, `${anySubOpen ? "⏷" : "⏵"} ${param}`))
        : el("td", {}, param);
      tbodyRows.push(el("tr", {}, nameTd, ...holdOrder.map((h) => {
        const cell = byHoldParam.get(`${h}\u0000${param}`);
        if (!cell) return el("td", { class: "weak" }, "—");
        const { reg, val } = cell;
        const pair = regPair(reg);
        if (!pair) return el("td", { class: "weak" }, "—");
        const [regV, unregV] = pair;
        const checked = reg.value === regV;
        const box = el("input", { type: "checkbox", "aria-label": `${h}: ${param} registered`,
          title: "Include this setting when recalling this Custom Hold",
          disabled: !reg.editable, onchange: () => setHold(reg, { value: box.checked ? regV : unregV }, () => { box.checked = checked; }) });
        box.checked = checked;
        const ctl = val ? renderCellControl(val, `${h}: ${param}`, null) : null;
        const changed = !!(reg.changed || (val && val.changed));
        const revBtn = changed ? el("button", { class: "small", title: "Revert hold setting", onclick: async () => {
          if (val && val.changed) await act("revert", { target: rowTarget(val), key: val.key });
          if (reg.changed) await act("revert", { target: rowTarget(reg), key: reg.key });
        } }, "↺") : null;
        return el("td", {}, el("div", { class: "hold-cell" + (checked ? "" : " off") + (changed ? " changed" : "") },
          box, ctl, revBtn));
      })));
      visSubs.forEach((sub, si) => {
        if (!openStates[si]) return;
        const revRowClass = sub.revealMatch ? " focus" : "";
        tbodyRows.push(el("tr", { class: "hold-sub-row" + revRowClass, "data-parent": param },
          el("td", { class: "hold-sub-name small weak" }, `↳ ${sub.label}`),
          ...holdOrder.map((h, hi) => {
            const sl = sub.slots[hi];
            if (!sl) return el("td", { class: "weak" }, "—");
            const r = sl.row;
            const slObj = sl.slot;
            const cellChanged = !!(slObj ? slObj.changed : r.changed);
            if (cleanMode && r.internal && !cellChanged) return el("td", { class: "weak" }, "—");
            const parentCell = byHoldParam.get(`${h}\u0000${param}`);
            const parentReg = parentCell && parentCell.reg;
            const pPair = parentReg ? regPair(parentReg) : null;
            const parentChecked = !!(pPair && parentReg.value === pPair[0]);
            const parentMatches = !!(parentCell && parentCell.val && holdTriggerMatches(sub.trigger, parentCell.val.label || ""));
            const off = !parentChecked || (!parentMatches && sub.trigger !== "expert_always");
            const ctl = renderCellControl(r, `${h}: ${sub.label}`, slObj);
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
    if (low.includes("custom button 5") || /\bc5\b/.test(low) || /\bfront\b/.test(low)) return "Front";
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
    const tailOf = (r) => (String(r.name || "").includes(": ") ? String(r.name).split(": ", 2)[1] : String(r.name || "")).toLowerCase();
    const hasC6 = controls.some((c) => { const t = tailOf(c.row); return t.includes("custom button 6") || /\bc6\b/.test(t); });
    let c34 = -1;
    controls.forEach((c, i) => {
      const t = tailOf(c.row);
      if (t.includes("custom button 3") || t.includes("custom button 4") || /\bc3\b/.test(t) || /\bc4\b/.test(t)) c34 = i;
    });
    if (!hasC6 && c34 >= 0) {
      const fnIdx = controls.findIndex((c) => { const t = tailOf(c.row); return t.includes("fn button") || t === "fn"; });
      const topMark = Math.max(c34, fnIdx);
      const c1At = controls.findIndex((c) => tailOf(c.row).includes("custom button 1"));
      if (c1At >= 0 && c1At < topMark) {
        controls.forEach((c, i) => {
          const t = tailOf(c.row);
          if (t.includes("movie") || t.includes("custom button 1")) c.surface = i < c34 ? "Rear" : "Top";
        });
      } else {
        controls.forEach((c, i) => {
          const t = tailOf(c.row);
          if (t.includes("movie")) c.surface = i < c34 ? "Rear" : "Top";
          else if (t.includes("custom button 1") || t.includes("custom button 2")) c.surface = "Top";
        });
      }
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
        el("tbody", {}, ...dialRows.map((dr) => el("tr", {},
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
      el("div", { class: "dial-wheel-head" }, ...headControls),
      panelIsMovie ? el("div", { class: "small weak" }, 'Movie dial slots set to "Follow Custom" inherit your Stills dial assignment until customized here.') : null,
      el("div", { class: "scrollx" }, el("table", { class: "egrid dial-wheel-tbl" },
        el("thead", {}, el("tr", {},
          el("th", {}, "Dial / Wheel"),
          el("th", {}, hasOtherCol ? (panelIsMovie ? "Movie / S&Q M" : "M Mode") : (panelIsMovie ? "Movie / S&Q Dial" : "Assigned Function")),
          hasOtherCol ? el("th", {}, "Other Modes (P / A / S)") : null)),
        el("tbody", {}, ...dialRows.map((dr) => el("tr", {},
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
        el("tbody", {}, ...slots.map((sl) => el("tr", {},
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
      "ticked", "checked", "included in disp cycle", "valid", "registered", "on", "enable", "enabled"].includes(l) || l.endsWith(" valid");
    const isNeg = (l) => ["excluded", "restrict", "not allow", "limited", "mode limited",
      "not ticked", "unchecked", "not included", "invalid", "not registered", "off", "disable", "disabled"].includes(l) || l.endsWith(" invalid");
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
  const makeStarBar = (starItems, dimmed = false) => el("div", { class: "star-bar" },
    ...starItems.map((it) => {
      const r = it.row;
      const active = r.value === it.onVal;
      const btn = el("button", {
        type: "button",
        class: "small star-pill" + (active ? " on" : "") + (dimmed ? " dim" : "") + (r.changed ? " changed" : ""),
        disabled: !r.editable,
        "aria-pressed": String(active),
        title: r.help || r.name,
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
    const wrap = el("div", { class: "star-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      head === "Copy" ? el("div", { class: "fal-cap" }, "Target Img (Rating)") : null,
      makeStarBar(items, false));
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
      el("label", { class: "check", title: lockLast ? lockTitle : (r.help || r.name) }, box, " " + labelTxt + (r.changed ? " ✏" : "")),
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
    const wrap = el("div", { class: "fal-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      caption ? el("div", { class: "small weak" }, caption) : null,
      el("div", { class: "fal-grid" }, ...items.map((it) => makeCheckboxEl(it.row, it.short, it.onVal, it.offVal))));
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
  const compactSelect = (r, disabled = false) => {
    if (r.kind === "choice" && Array.isArray(r.options) && r.options.length >= 2) {
      const sel = el("select", { disabled: !r.editable || disabled, "aria-label": r.name, "data-key": r.key, onchange: () => setSetting(r, { value: Number(sel.value) }) },
        ...optionList(r, r.options));
      sel.value = String(r.value);
      return el("span", { class: "pfc-ctl" + (disabled ? " dim" : "") },
        el("span", { class: "combo narrow" + (r.editable && !disabled ? "" : " off") }, sel),
        r.changed ? el("button", { class: "small", type: "button", title: "Revert", onclick: () => act("revert", { target: rowTarget(r), key: r.key }) }, "↺") : null);
    }
    return el("span", { class: "small weak" }, r.label || "—");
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
        e.timeoutRow ? compactSelect(e.timeoutRow, false) : null,
        ...e.customToggles.map((ct) => makeCheckboxEl(ct.row, ct.part, ct.pair[0], ct.pair[1], null, !isChecked)));
      return el("tr", {},
        el("td", {}, makeCheckboxEl(e.row, e.label, e.pair[0], e.pair[1], lockLast, false)),
        el("td", {}, (e.timeoutRow || e.customToggles.length) ? right : ""));
    })));
    const wrap = el("div", { class: "disp-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      ...activeSelectors.map((s) => el("div", { class: "disp-act" }, el("span", { class: "small strong" }, multiScope ? s.name : "Active screen:"), compactSelect(s, false))),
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
        const tag = ratingStarTag(r), pair = checkboxPair(r);
        if (tag && pair) { customKeyStars.push({ row: r, tag, onVal: pair[0], offVal: pair[1] }); continue; }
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
      if (c.stars.length) right = makeStarBar(c.stars, !enabledCrit);
      else if (c.valRows.length) right = el("div", { class: "pfc-ctl" + (enabledCrit ? "" : " dim") }, ...c.valRows.map((vr) => compactSelect(vr, false)));
      else if (c.arr) right = el("span", { class: "small weak", "data-key": c.arr.key, title: "Camera-selected card dates/folders" }, "Selected on camera card");
      return el("tr", {}, el("td", {}, left), el("td", {}, right));
    });
    if (customKeyStars.length) trs.push(el("tr", {}, el("td", { class: "small weak" }, "Custom Key Rating Set"), el("td", {}, makeStarBar(customKeyStars, false))));
    const editedFlags = [...internalFlags, ...extraRows].filter((r) => r.changed);
    const wrap = el("div", { class: "pfc-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      el("div", { class: "scrollx" }, el("table", { class: "egrid pfc-tbl" }, el("tbody", {}, ...trs))),
      editedFlags.length ? el("details", { class: "hold-extra" },
        el("summary", { class: "small weak" }, `Additional edited filter records (${editedFlags.length})`),
        el("div", { class: "grid" }, ...editedFlags.map((r) => drawRow({ ...r, depth: headDepth + 1 })))) : null);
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
      if (tag === "one slot" || tag === "stills") return { prefix, col: "std" };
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
      ? (g.recording_media || (g.rows || []).find((r) => !r.internal && Array.isArray(r.options) && r.options.some(([, l]) => stripRawLabel(l) === "Sort Recording")))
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
    const cols = !hasDualSlots
      ? [["std", "Value", gStd]]
      : showAll
        ? [["std", "Standard", gStd], ["s1", "Slot 1", gS1], ["s2", "Slot 2", gS2]]
        : isSort
          ? [["s1", "Slot 1", gS1], ["s2", "Slot 2", gS2]]
          : [["std", "Standard", gStd]];

    const showToggle = hasDualSlots || (separateJh && isHeif !== null);
    const topBarKids = [
      rmRow ? el("span", { class: "iq-rm" }, el("span", { class: "small weak" }, "Recording Media:"), compactSelect(rmRow, false)) : null,
      isHeif !== null ? el("span", { class: "mode-badge" }, isHeif ? "Format: HEIF" : "Format: JPEG") : null,
      showToggle ? el("label", { class: "check small" },
        el("input", { type: "checkbox", checked: showAll, onchange: (e) => { if (e.target.checked) xp.iqAll.add(fk); else xp.iqAll.delete(fk); redraw(); } }),
        hasDualSlots ? " All columns" : " Show JPEG & HEIF") : null,
    ].filter(Boolean);
    const topBar = topBarKids.length ? el("div", { class: "iq-bar" }, ...topBarKids) : null;
    const tbl = el("table", { class: "egrid iq-tbl" },
      el("thead", {}, el("tr", {}, el("th", {}, "Parameter"), ...cols.map(([, hdr]) => el("th", {}, hdr)))),
      el("tbody", {}, ...visRows.map((mr) => {
        const low = mr.label.toLowerCase();
        const isRawRow = low.includes("raw");
        const isJhRow = low.includes("quality") || low.includes("image size");
        const firstR = cols.map(([ck]) => mr[ck]).find(Boolean);
        return el("tr", {},
          el("th", { title: firstR ? firstR.name : mr.label }, mr.label),
          ...cols.map(([ck, , gCol]) => {
            const cellRow = mr[ck];
            if (!cellRow) return el("td", { class: "weak" }, "—");
            const dim = (isRawRow && !gCol.raw) || (isJhRow && !gCol.jh);
            return el("td", { class: dim ? "iq-dim" : undefined, title: dim ? `${cellRow.name}\nInactive for current File Format` : cellRow.name },
              compactSelect(cellRow, false));
          }));
      })));
    const summaryText = isSort
      ? `Sort · 1: ${(fmtRow && fmtRow.s1 && stripRawLabel(fmtRow.s1.label)) || "—"} · 2: ${(fmtRow && fmtRow.s2 && stripRawLabel(fmtRow.s2.label)) || "—"}`
      : ((fmtRow && fmtRow.std && stripRawLabel(fmtRow.std.label)) || "Standard");
    const wrap = el("div", { class: "iq-wrap", "data-depth": String(headDepth + 1), style: { "--depth": String(headDepth + 1) } },
      topBar, el("div", { class: "scrollx" }, tbl));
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
    const synHead = { head: "Image Quality Settings", depth: 0, path: ["Image Quality Settings"], at: [] };
    const fk = rowFoldKey(where, g.name, synHead);
    const built = buildImageQualityCard(matrixRows, [], endIdx, 0, fk, false);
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

    const topBar = el("div", { class: "codec-bar" },
      el("span", { class: "mode-badge" }, `Active format: ${activeCodec}`),
      speedBadge ? el("span", { class: "sq-speed-pill" }, speedBadge) : null,
      (hasTagged && (hiddenCnt > 0 || showAll))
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
        return el("tr", { "data-key": r.key },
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
      return el("div", { class: "tcub-cell" + (r.changed ? " changed" : ""), "data-key": r.key, title: r.name },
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
    const headBar = el("div", { class: "tcub-head" },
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
      const dimmed = it.fkind !== "toggle" && !masterOn;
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
      return el("tr", { class: "iv-row", "data-key": r.key }, th, el("td", {}, tdNode));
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
      else if (opts.length === 2 && (low.endsWith("iso") || low.endsWith(": iso")) && !isoToggle) { isoToggle = r; matched += 1; }
      else if (opts.length !== 2 && (low.includes("shutter speed min") || (low.includes("ss range") && low.includes("min")) || low.endsWith("minimum speed")) && !ssMin) { ssMin = r; matched += 1; }
      else if (opts.length !== 2 && (low.includes("shutter speed max") || (low.includes("ss range") && low.includes("max")) || low.endsWith("maximum speed")) && !ssMax) { ssMax = r; matched += 1; }
      else if (opts.length >= 10 && low.includes("iso auto min") && !isoMin) { isoMin = r; matched += 1; }
      else if (opts.length >= 10 && low.includes("iso auto max") && !isoMax) { isoMax = r; matched += 1; }
      else if (opts.length >= 10 && (low.endsWith("iso") || low.endsWith(": iso") || low.includes("flash iso")) && !flashIso) { flashIso = r; matched += 1; }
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
      rowsEl.push(el("div", { class: "rflash-row" },
        ssToggle ? makeToggleChk(ssToggle, "Shutter Speed Range") : el("span", { class: "small strong" }, "Shutter Speed Range"),
        ssMin ? el("span", { class: "small weak" }, "Min:") : null,
        ssMin ? compactSelect(ssMin, ssOff) : null,
        ssMax ? el("span", { class: "small weak" }, "Max:") : null,
        ssMax ? compactSelect(ssMax, ssOff) : null));
    }
    if (isoToggle || flashIso || isoMin || isoMax) {
      rowsEl.push(el("div", { class: "rflash-row" },
        isoToggle ? makeToggleChk(isoToggle, "ISO") : el("span", { class: "small strong" }, "ISO"),
        flashIso ? compactSelect(flashIso, isoOff) : null,
        isoMin ? el("span", { class: "small weak" }, "AUTO Min:") : null,
        isoMin ? compactSelect(isoMin, isoOff || !isoAuto) : null,
        isoMax ? el("span", { class: "small weak" }, "Max:") : null,
        isoMax ? compactSelect(isoMax, isoOff || !isoAuto) : null));
    }
    if (!rowsEl.length) return null;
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
        childNodes.push(...screenBlock(m, g, where, byKey, cleanMode));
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
        return el("div", { class: "fal-item" + (r.changed ? " changed" : ""), "data-key": r.key },
          el("label", { class: "check", title: r.help || r.name }, box, " " + it.short + (r.changed ? " ✏" : "")),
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
    return { endIdx, nodes: [panel, ...drawExtraLines(extraLines)] };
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
              onclick: () => { memView.bank = "dial"; memView.slot = null; memOpen(); },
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
        if (cleanMode && !view.only && l.fold_id && curRow && Array.isArray(curRow.orientations) && curRow.orientations.length
          && /^af area registration/i.test(curRow.name || "")) {
          const d = (l.depth || 0) + 1;
          const inlineBox = el("div", { class: "af-orient-inline", "data-depth": String(d), style: { "--depth": String(d) } },
            drawOrientationTable(curRow.orientations, null, (k) => byKey.get(k), true));
          if (xp.rowFolds.has(rowNode.dataset.fold)) inlineBox.hidden = true;
          out.push(inlineBox);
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
    else if ("screen" in l) out.push(...screenBlock(l, g, where, byKey, cleanMode));
    else if ("no_record" in l) out.push(noRecordRow(l));
    else if ("head" in l && l.open_memories && !holds(i) && state && state.memories) {
      out.push(noRecordRow({ no_record: l.head, depth: l.depth, open_memories: true, open_label: l.open_label }));
      skipUntil = endOfHeading(i);
    }
    else if (!holds(i)) return;
    else if ("head" in l) {
      const m = (cleanMode && !view.only)
        ? (drawHoldMatrix(i) || drawFnMenuGrid(i) || drawMyDialGrid(i) || drawDialWheelPanel(i) || drawImageQualityBlock(i) || drawCodecSettingsBlock(i) || drawCustomKeyPanel(i) || drawPresetFocusZoom(i) || drawFocusAreaLimit(i) || drawStarRatingBlock(i) || drawChecklistBlock(i) || drawDispScreenBlock(i) || drawPlaybackFilterBlock(i) || drawTimeCodeUserBitBlock(i) || drawIntervalBulbBlock(i) || drawRegFlashBlock(i) || drawZebraCustomBlock(i) || drawFilePreviewBlock(i))
        : null;
      out.push(rowHead(l, g, where, m && m.summary));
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
  } else if (low === "var. shutter set." || low === "variable shutter set.") {
    out.push(el("div", { class: "weak" }, "Live exposure high-resolution shutter speed adjusted directly on the camera when Var. Shutter is On. Like live dial shutter speed, Var. Shutter Set. is not saved in CAMSET*.DAT (only the Var. Shutter On/Off switch above and any Camera Set. Memory shutter snapshots are saved)."));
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
 *  on the master record's row; when expanded, draws an editable 3-orientation matrix (when orientations exist), a left
 *  rail of pane labels with the chosen pane beside it, then any remaining "Saved AF box & tracking positions (n)". */
function screenBlock(l, g, where, byKey, cleanMode = true) {
  const out = [];
  const master = byKey.get(l.screen);
  if (!master) return out;
  const hasOrients = !!(cleanMode && Array.isArray(master.orientations) && master.orientations.length);
  const orientKeys = new Set();
  if (hasOrients) {
    for (const o of master.orientations) {
      if (o.h_key) orientKeys.add(o.h_key);
      if (o.up_key) orientKeys.add(o.up_key);
      if (o.down_key) orientKeys.add(o.down_key);
    }
  }
  const keepScreenRow = (k) => {
    const r = byKey.get(k);
    if (!r) return false;
    if (!hasOrients) return true;
    if (orientKeys.has(k)) return false;
    if (r.internal && !r.changed) return false;
    if (/(?:contrast|contrast af)/i.test(r.name || "") && !r.changed) return false;
    return true;
  };
  const panes = (l.panes || []).map((p) => ({ label: p.label, rows: (p.rows || []).filter(keepScreenRow) }))
    .filter((p) => p.rows.length);
  const also = (l.also || []).filter(keepScreenRow);
  const d = l.depth + 1;
  const id = JSON.stringify([where, g.name, l.screen]);
  const revealInside = !!xp.reveal && (panes.some((p) => p.rows.includes(xp.reveal)) || also.includes(xp.reveal) || orientKeys.has(xp.reveal));
  if (revealInside) xp.screenOpen.add(id);
  const masterRow = drawRow({ ...master, depth: l.depth });
  out.push(masterRow);
  if (!panes.length && !also.length && !hasOrients) return out;
  const isOpen = xp.screenOpen.has(id);
  masterRow.classList.add("rowownfold");
  if (!isOpen) masterRow.classList.add("folded");
  const setMasterFolded = (wantFolded) => {
    if (wantFolded) xp.screenOpen.delete(id); else xp.screenOpen.add(id);
    const body = masterRow.parentElement;
    if (body) {
      body.replaceChildren(...groupRows(g, where));
      foldRows(body);
    }
  };
  masterRow._setFolded = setMasterFolded;
  const mNameEl = masterRow.querySelector(".name");
  if (mNameEl) {
    const caret = el("button", {
      class: "small caret-btn",
      type: "button",
      "aria-expanded": String(isOpen),
      title: "Click to show or hide this screen's panes",
      onclick: (ev) => {
        ev.stopPropagation();
        setMasterFolded(xp.screenOpen.has(id));
      },
    }, isOpen ? "⏷" : "⏵");
    mNameEl.prepend(caret, " ");
  }
  if (!isOpen) return out;
  if (hasOrients) {
    out.push(el("div", { class: "af-orient-inline", "data-depth": String(d), style: { "--depth": String(d) } },
      drawOrientationTable(master.orientations, master.switch_vh_note, (k) => byKey.get(k), true)));
  }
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
    const setAlsoFolded = (wantFolded) => {
      if (wantFolded) xp.screenAlso.delete(alsoId); else xp.screenAlso.add(alsoId);
      rerender();
    };
    head._setFolded = setAlsoFolded;
    pressable(name, () => setAlsoFolded(xp.screenAlso.has(alsoId)));
    show();
    out.push(head);
    if (xp.screenAlso.has(alsoId)) {
      if (hasOrients && view.target > 0) {
        const bucketOf = (r) => {
          const low = String(r.name || "").toLowerCase();
          if (low.includes("af area reg")) return 3;
          if (low.includes("custom 1") || low.includes("custom 2") || low.includes("custom 3") || low.includes("frame size")) return 0;
          if (low.includes("vertical")) return 2;
          return 1;
        };
        const titles = [
          "Custom 1–3 AF box sizes",
          "AF frame positions — Horizontal",
          "AF frame positions — Vertical",
          "Registered AF area positions",
        ];
        titles.forEach((title, bi) => {
          const grpKeys = also.filter((k) => bucketOf(byKey.get(k)) === bi);
          if (!grpKeys.length) return;
          out.push(el("div", { class: "af-mem-subhead", "data-depth": d + 1, style: { "--depth": String(d + 1) } }, title));
          out.push(...grpKeys.map((k) => drawRow({ ...byKey.get(k), depth: d + 1 })));
        });
      } else {
        out.push(...also.map((k) => drawRow({ ...byKey.get(k), depth: d })));
      }
    }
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
function rowHead(l, g, where, summary = null) {
  const key = rowFoldKey(where, g.name, l);
  const name = el("div", { class: "name", title: "A row of the camera's menu: click to fold or show the settings under it" }, l.head);
  const summaryNode = summary && summary.text
    ? el("div", { class: "ctl head-summary" + (summary.active ? " active" : "") }, summary.text)
    : null;
  const head = el("div", { class: "row rowhead", "data-depth": l.depth, "data-fold": key, style: { "--depth": String(l.depth) } }, name, summaryNode);
  const show = () => {
    const folded = xp.rowFolds.has(key);
    head.classList.toggle("folded", folded);
    name.setAttribute("aria-expanded", String(!folded));
  };
  head._show = show;
  const setHeadFolded = (wantFolded) => {
    if (wantFolded) xp.rowFolds.add(key); else xp.rowFolds.delete(key);
    show();
    foldRows(head.parentElement);
  };
  head._setFolded = setHeadFolded;
  pressable(name, () => setHeadFolded(!xp.rowFolds.has(key)));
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

/** Whether a range setting should render a visual scale bar (bounded scales: Creative Look, Picture Profile, etc.). */
function gaugeGeometry(r) {
  if (!r || r.lo === undefined || r.hi === undefined) return null;
  const step = Math.max(1, r.step || 1);
  const span = r.hi - r.lo;
  if (span <= 0 || span / step > 64) return null;
  if (r.lo < 0 && r.hi === -r.lo) return { bipolar: true };
  if (r.lo >= 0) return { bipolar: false };
  return null;
}

/** Pure DOM (no extra <input>) horizontal gauge bar for bounded scales, supporting click/drag when editable. */
function makeRangeGauge(r, geom, set, compact = false) {
  const span = Math.max(1, r.hi - r.lo);
  const step = Math.max(1, r.step || 1);
  const pct = (v) => `${Math.max(0, Math.min(100, ((v - r.lo) / span) * 100))}%`;
  const curPct = Math.max(0, Math.min(100, ((r.value - r.lo) / span) * 100));
  const fillLeft = geom.bipolar ? `${Math.min(50, curPct)}%` : "0%";
  const fillWidth = geom.bipolar ? `${Math.abs(curPct - 50)}%` : `${curPct}%`;
  const ticks = (!compact && span / step <= 18)
    ? Array.from({ length: Math.floor(span / step) - 1 }, (_, i) => el("span", { class: "range-gauge-tick", style: { left: pct(r.lo + (i + 1) * step) } }))
    : [];
  const track = el("div", { class: "range-gauge-track" },
    ...ticks,
    geom.bipolar ? el("span", { class: "range-gauge-zero" }) : null,
    el("span", { class: "range-gauge-fill" + (r.changed ? " changed" : ""), style: { left: fillLeft, width: fillWidth } }),
    el("span", { class: "range-gauge-thumb" + (r.changed ? " changed" : ""), style: { left: `${curPct}%` } }));
  const wrap = el("div", {
    class: "range-gauge" + (compact ? " compact" : "") + (r.editable ? "" : " off"),
    title: rangeWords(r),
  }, track);
  if (r.editable) {
    const pick = (ev) => {
      const box = track.getBoundingClientRect ? track.getBoundingClientRect() : null;
      if (!box || box.width <= 0) return;
      const t = Math.max(0, Math.min(1, (ev.clientX - box.left) / box.width));
      const v = snapToStep(Math.round(r.lo + span * t), r.lo, r.hi, step);
      if (v !== r.value) set(v);
    };
    wrap.addEventListener("pointerdown", (e) => {
      if (e.button && e.button !== 0) return;
      pick(e);
    });
  }
  return wrap;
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

function formatMmSs(totalSec) {
  const s = Math.max(0, Math.round(totalSec || 0));
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
}

function formatCameraShootingTime(totalSec) {
  const s = Math.max(0, Math.round(totalSec || 0));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const rem = s % 60;
  return `${h}h ${String(m).padStart(2, "0")}min ${String(rem).padStart(2, "0")}sec`;
}

function intervalDurationSummary(startSec, intervalSec, shots) {
  if (typeof intervalSec !== "number" || typeof shots !== "number" || intervalSec < 1 || shots < 1) return null;
  const span = Math.max(0, shots - 1) * intervalSec;
  const startTail = typeof startSec === "number" && startSec > 0 ? `, + ${formatMmSs(startSec)} start` : "";
  return `Shooting Time: ${formatCameraShootingTime(span)}  (${shots} shots × ${formatMmSs(intervalSec)}${startTail})`;
}

function zebraBandSummary(isLowerLimit, stdVal, rangeVal, lowerVal) {
  if (isLowerLimit) {
    const lo = Math.max(0, Math.min(109, lowerVal || 0));
    return { summary: `${lo}+ IRE (${lo}% – 109%+)`, tLo: lo / 110, tHi: 1 };
  }
  const lo = Math.max(0, Math.min(109, (stdVal || 0) - (rangeVal || 0)));
  const hi = Math.max(0, Math.min(109, (stdVal || 0) + (rangeVal || 0)));
  return { summary: `${lo}% – ${hi}% IRE (${stdVal}% ± ${rangeVal}%)`, tLo: lo / 110, tHi: Math.min(110, hi + 1) / 110 };
}

function extractZebraRows(rowList) {
  const list = (rowList || []).filter(Boolean);
  const typeRow = list.find((r) => Array.isArray(r.options) && r.options.length === 2
    && /\btype$/i.test(String(r.name || "").trim())
    && r.options.some(([, l]) => /lower/i.test(String(l || "")))
    && r.options.some(([, l]) => /standard/i.test(String(l || ""))));
  if (!typeRow) return null;
  const stdRow = list.find((r) => /\bstandard$/i.test(String(r.name || "").trim())) || null;
  const rangeRow = list.find((r) => /\brange$/i.test(String(r.name || "").trim())) || null;
  const lowerRow = list.find((r) => /\blower limit$/i.test(String(r.name || "").trim())) || null;
  if (!stdRow && !lowerRow) return null;
  const isLower = String(typeRow.label || "").toLowerCase().includes("lower");
  const sv = stdRow && typeof stdRow.value === "number" ? stdRow.value : 70;
  const rv = rangeRow && typeof rangeRow.value === "number" ? rangeRow.value : 5;
  const lv = lowerRow && typeof lowerRow.value === "number" ? lowerRow.value : 100;
  const { summary, tLo, tHi } = zebraBandSummary(isLower, sv, rv, lv);
  return { typeRow, stdRow, rangeRow, lowerRow, isLower, sv, rv, lv, summary, tLo, tHi };
}

function makeZebraBandCard(zr, depth = null) {
  const fillLeft = `${(zr.tLo * 100).toFixed(2)}%`;
  const fillW = `${Math.max(2, (zr.tHi - zr.tLo) * 100).toFixed(2)}%`;
  const stdPct = `${((Math.max(0, Math.min(109, zr.sv)) / 110) * 100).toFixed(2)}%`;
  const track = el("div", { class: "zebra-ire-track" },
    el("div", { class: "zebra-ire-fill", style: { left: fillLeft, width: fillW } }),
    !zr.isLower ? el("div", { class: "zebra-ire-std", style: { left: stdPct }, title: `Standard ${zr.sv}%` }) : null,
    el("div", { class: "zebra-ire-100", title: "100% IRE reference" }));
  const card = el("div", { class: "zebra-band-card" },
    el("div", { class: "zebra-band-head" },
      el("span", { class: "small weak" }, "IRE Band:"),
      el("strong", {}, zr.summary)),
    track,
    el("div", { class: "zebra-ire-ticks" },
      el("span", {}, "0%"),
      el("span", {}, "50%"),
      el("span", {}, "70%"),
      el("span", {}, "109%+")));
  return el("div", {
    class: "zebra-band-wrap",
    ...(depth !== null ? { "data-depth": String(depth), style: { "--depth": String(depth) } } : {}),
  }, card);
}

function stillsFilePreview(prefix, folderLabel, numberLabel) {
  const cleaned = String(prefix || "").trim().replace(/\0/g, "");
  const pfx = cleaned || "DSC";
  const folder = String(folderLabel || "").toLowerCase().includes("date") ? "100YMMDD" : "100MSDCF";
  const numTag = String(numberLabel || "").trim().toLowerCase() === "reset" ? "Reset → 00001" : "Series";
  return `DCIM/${folder}/${pfx}00001.ARW  (${numTag})`;
}

function movieFilePreview(fmtLabel, title, camId, reel, camPos) {
  const t = String(title || "").trim() || "C";
  const low = String(fmtLabel || "").toLowerCase();
  if (low.includes("cam id")) {
    const cid = String(camId || "").trim() || "A";
    const r = String(Math.max(1, Math.min(999, Math.round(Number(reel) || 1)))).padStart(3, "0");
    const pos = String(camPos || "").trim() || "C";
    return `${cid}${r}${pos}0001_YYMMDD_0000.MP4`;
  }
  if (low.includes("date + title")) return `YYYYMMDD_${t}0001.MP4`;
  if (low.includes("title + date")) return `${t}_YYYYMMDD_0001.MP4`;
  if (low.includes("title")) return `${t}0001.MP4`;
  return "C0001.MP4";
}

function parseBracketLabel(label) {
  const stripped = String(label || "").replace(/\s+\[-?\d+\]$/, "").trim();
  const idx = stripped.lastIndexOf(": ");
  const body = (idx >= 0 ? stripped.slice(idx + 2) : stripped).trim().replace(/\s*\((?:HW|old)\)$/i, "").trim();
  const m = /^([0-9]+(?:\.[0-9]+)?)\s*EV\s+(\d+)(.*)$/i.exec(body);
  if (!m) return null;
  const evStep = `${m[1]} EV`;
  const count = m[2];
  const rest = (m[3] || "").trim().toLowerCase();
  let col = count;
  if (count === "2") {
    if (rest.endsWith("+") || rest.includes("plus")) col = "2+";
    else if (rest.endsWith("-") || rest.endsWith("−") || rest.includes("minus")) col = "2−";
    else return null;
  }
  return { evStep, col };
}

function makeTouchPadAreaPicker(r, set) {
  if (r.kind !== "choice" || !Array.isArray(r.options) || r.options.length !== 9) return null;
  const zoneMap = {
    "whole screen": [0, 0, 1, 1],
    "right 1/2": [0.5, 0, 1, 1],
    "right 1/4": [0.75, 0, 1, 1],
    "upper right": [0.5, 0, 1, 0.5],
    "lower right": [0.5, 0.5, 1, 1],
    "left 1/2": [0, 0, 0.5, 1],
    "left 1/4": [0, 0, 0.25, 1],
    "upper left": [0, 0, 0.5, 0.5],
    "lower left": [0, 0.5, 0.5, 1],
  };
  const cleanOpts = r.options.map(([v, l]) => [v, String(l || "").replace(/\s+\[-?\d+\]$/, "").trim()]);
  if (!cleanOpts.every(([, l]) => Object.prototype.hasOwnProperty.call(zoneMap, l.toLowerCase()))) return null;
  const curOpt = cleanOpts.find(([v]) => v === r.value);
  const curRect = (curOpt && zoneMap[curOpt[1].toLowerCase()]) || [0, 0, 1, 1];
  const zoneBox = el("div", {
    class: "tpad-zone",
    style: {
      left: `${curRect[0] * 100}%`,
      top: `${curRect[1] * 100}%`,
      width: `${(curRect[2] - curRect[0]) * 100}%`,
      height: `${(curRect[3] - curRect[1]) * 100}%`,
    },
  });
  const btnFor = (want, short) => {
    const found = cleanOpts.find(([, l]) => l.toLowerCase() === want);
    if (!found) return null;
    const on = found[0] === r.value;
    return el("button", {
      class: "small tpad-btn" + (on ? " on" : ""),
      type: "button",
      disabled: !r.editable,
      "aria-pressed": String(on),
      title: found[1],
      onclick: () => { if (!on) set({ value: found[0] }); },
    }, short);
  };
  return el("div", { class: "tpad-wrap" },
    el("div", { class: "small weak" }, "Rear screen active touch area:"),
    el("div", { class: "tpad-body" },
      el("div", { class: "tpad-lcd", title: curOpt ? curOpt[1] : undefined }, zoneBox),
      el("div", { class: "tpad-btns" },
        el("div", { class: "tpad-row" }, btnFor("whole screen", "Whole Screen")),
        el("div", { class: "tpad-row" }, el("span", { class: "small weak" }, "Left:"), btnFor("left 1/2", "1/2"), btnFor("left 1/4", "1/4"), btnFor("upper left", "Upper"), btnFor("lower left", "Lower")),
        el("div", { class: "tpad-row" }, el("span", { class: "small weak" }, "Right:"), btnFor("right 1/2", "1/2"), btnFor("right 1/4", "1/4"), btnFor("upper right", "Upper"), btnFor("lower right", "Lower")))));
}

function makeBracket2dMatrix(r, set) {
  if (r.kind !== "choice" || !Array.isArray(r.options) || r.options.length < 12) return null;
  const evSteps = [];
  const colsSeen = [];
  const cells = new Map();
  let parsed = 0;
  for (const [val, lbl] of r.options) {
    const p = parseBracketLabel(lbl);
    if (!p) continue;
    parsed += 1;
    if (!evSteps.includes(p.evStep)) evSteps.push(p.evStep);
    if (!colsSeen.includes(p.col)) colsSeen.push(p.col);
    const ck = `${p.evStep}|${p.col}`;
    const isLegacy = /\((?:HW|old)\)\s*$/i.test(String(lbl || "").replace(/\s+\[-?\d+\]$/, ""));
    const prev = cells.get(ck);
    if (!prev || val === r.value || (!isLegacy && /\((?:HW|old)\)/i.test(prev[1]))) cells.set(ck, [val, lbl]);
  }
  if (parsed < 12 || evSteps.length < 2 || colsSeen.length < 2) return null;
  evSteps.sort((a, b) => (parseFloat(a) || 99) - (parseFloat(b) || 99));
  const colOrder = ["3", "5", "7", "9", "2+", "2−"];
  const cols = [...colOrder.filter((c) => colsSeen.includes(c)), ...colsSeen.filter((c) => !colOrder.includes(c))];
  const tbl = el("table", { class: "egrid brk-tbl" },
    el("thead", {}, el("tr", {}, el("th", {}, "Step"), ...cols.map((c) => el("th", {}, c)))),
    el("tbody", {}, ...evSteps.map((ev) => el("tr", {},
      el("th", { scope: "row" }, ev),
      ...cols.map((c) => {
        const hit = cells.get(`${ev}|${c}`);
        if (!hit) return el("td", {});
        const [val, fullLbl] = hit;
        const on = val === r.value;
        return el("td", {}, el("button", {
          class: "small brk-cell" + (on ? " on" : ""),
          type: "button",
          disabled: !r.editable,
          "aria-pressed": String(on),
          title: fullLbl,
          onclick: () => { if (!on) set({ value: val }); },
        }, on ? "✔" : "·"));
      })))));
  return el("div", { class: "brk-grid-wrap" },
    el("div", { class: "small weak" }, "EV step × frames grid"),
    el("div", { class: "scrollx" }, tbl));
}

function makeAfFrameCanvas(r) {
  const af = r && r.af_frame;
  if (!af || typeof af !== "object") return null;
  const cx = Math.max(af.x_lo, Math.min(af.x_hi, 320));
  const cy = Math.max(af.y_lo, Math.min(af.y_hi, 240));
  const atCenter = af.x === cx && af.y === cy;
  const commitCoords = async (nx, ny) => {
    if (!af.editable) return;
    if (nx !== af.x) await setSetting({ ...r, key: af.x_key }, { value: nx });
    if (ny !== af.y) await setSetting({ ...r, key: af.y_key }, { value: ny });
  };
  const info = (af.box_w > 0 && af.box_h > 0)
    ? `640×480 viewfinder frame — (${af.x}, ${af.y}) · box ${af.box_w}×${af.box_h}`
    : `640×480 viewfinder frame — (${af.x}, ${af.y})`;
  const coordsEl = el("span", { class: "small weak" }, info);
  const dotEl = el("div", {
    class: "af-dot",
    style: { left: `${(Math.max(0, Math.min(639, af.x)) / 639) * 100}%`, top: `${(Math.max(0, Math.min(479, af.y)) / 479) * 100}%` },
  });
  const hasBounds = af.x_lo > 0 || af.x_hi < 639 || af.y_lo > 0 || af.y_hi < 479;
  const boundsEl = hasBounds ? el("div", {
    class: "af-bounds",
    style: {
      left: `${(af.x_lo / 639) * 100}%`,
      top: `${(af.y_lo / 479) * 100}%`,
      width: `${((af.x_hi - af.x_lo) / 639) * 100}%`,
      height: `${((af.y_hi - af.y_lo) / 479) * 100}%`,
    },
  }) : null;
  const boxEl = (af.box_w > 0 && af.box_h > 0) ? el("div", {
    class: "af-box",
    style: {
      left: `${(Math.max(0, af.x - af.box_w / 2) / 639) * 100}%`,
      top: `${(Math.max(0, af.y - af.box_h / 2) / 479) * 100}%`,
      width: `${Math.min(100, (af.box_w / 639) * 100)}%`,
      height: `${Math.min(100, (af.box_h / 479) * 100)}%`,
    },
  }) : null;
  const canvas = el("div", { class: "af-canvas" + (af.editable ? "" : " ro") },
    el("div", { class: "af-third v1" }), el("div", { class: "af-third v2" }),
    el("div", { class: "af-third h1" }), el("div", { class: "af-third h2" }),
    boundsEl, boxEl, dotEl);
  if (af.editable) {
    let dragging = false;
    let lastPt = null;
    const atEv = (ev) => {
      const rect = canvas.getBoundingClientRect ? canvas.getBoundingClientRect() : null;
      if (!rect || !rect.width || !rect.height) return null;
      const u = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
      const v = Math.max(0, Math.min(1, (ev.clientY - rect.top) / rect.height));
      const nx = Math.max(af.x_lo, Math.min(af.x_hi, Math.round(u * 639)));
      const ny = Math.max(af.y_lo, Math.min(af.y_hi, Math.round(v * 479)));
      dotEl.style.left = `${(nx / 639) * 100}%`;
      dotEl.style.top = `${(ny / 479) * 100}%`;
      coordsEl.textContent = (af.box_w > 0 && af.box_h > 0)
        ? `640×480 viewfinder frame — (${nx}, ${ny}) · box ${af.box_w}×${af.box_h}`
        : `640×480 viewfinder frame — (${nx}, ${ny})`;
      return [nx, ny];
    };
    canvas.addEventListener("pointerdown", (ev) => {
      if (ev.button && ev.button !== 0) return;
      dragging = true;
      if (typeof canvas.setPointerCapture === "function") canvas.setPointerCapture(ev.pointerId);
      lastPt = atEv(ev);
    });
    canvas.addEventListener("pointermove", (ev) => { if (dragging) lastPt = atEv(ev); });
    const finish = () => {
      if (!dragging) return;
      dragging = false;
      if (lastPt) commitCoords(lastPt[0], lastPt[1]);
      lastPt = null;
    };
    canvas.addEventListener("pointerup", finish);
    canvas.addEventListener("pointercancel", finish);
  }
  return el("div", { class: "af-canvas-wrap" },
    el("div", { class: "af-canvas-head" },
      coordsEl,
      el("button", {
        class: "small af-center-btn",
        type: "button",
        disabled: !af.editable || atCenter,
        onclick: () => commitCoords(cx, cy),
      }, "Center (320, 240)")),
    canvas);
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
    if (r.wb_ctemp_summary) ctl.append(el("span", { class: "small weak wb-ctemp-pill" }, `(${r.wb_ctemp_summary})`));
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
    const setVal = (v) => set({ value: v });
    const input = numberInput(r, r.name, setVal);
    const nudge = (d) => () => set({ value: r.value + d * r.step });
    ctl.append(el("div", { class: "drag" },
      el("button", { class: "small", disabled: !r.editable || r.value - r.step < r.lo, onclick: nudge(-1), "aria-label": `${r.name}: one step down` }, "−"),
      input,
      r.unit ? el("span", { class: "drag-unit" }, r.unit) : null,
      el("button", { class: "small", disabled: !r.editable || r.value + r.step > r.hi, onclick: nudge(1), "aria-label": `${r.name}: one step up` }, "+")));
    const geom = gaugeGeometry(r);
    if (geom) ctl.append(makeRangeGauge(r, geom, setVal, false));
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
  const afNode = makeAfFrameCanvas(r);
  if (afNode) under.push(afNode);
  const tpadNode = makeTouchPadAreaPicker(r, set);
  if (tpadNode) under.push(tpadNode);
  const brkNode = makeBracket2dMatrix(r, set);
  if (brkNode) under.push(brkNode);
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

function wbFineTuneAxis(name) {
  const s = String(name || "");
  if (!/(wb fine-tune|white balance adjustment|white balance:)/i.test(s)) return null;
  if (s.includes("A-B")) return "A-B";
  if (s.includes("G-M")) return "G-M";
  return null;
}

function wbPadBounds(lo, hi, val) {
  if (lo === -14000 && hi === 14000 && Math.abs(val) <= 7000) return [-7000, 7000];
  return [lo, hi];
}

function isWbKelvinSub(s) {
  if (!s || s.kind !== "choice" || !Array.isArray(s.options) || s.options.length < 50) return false;
  const rx = /^\d{4}\s*K(?:\s+\[-?\d+\])?$/i;
  const first = String(s.options[0][1] || "").trim();
  const last = String(s.options[s.options.length - 1][1] || "").trim();
  return rx.test(first) && rx.test(last);
}

function drawWbFineTuneGrid(abSub, gmSub, option, kelvinSub = null) {
  const hasAb = !!abSub;
  const abVal = hasAb && typeof abSub.value === "number" ? abSub.value : 0;
  const gmVal = typeof gmSub.value === "number" ? gmSub.value : 0;
  const [abLo, abHi] = hasAb ? wbPadBounds(typeof abSub.lo === "number" ? abSub.lo : -7000, typeof abSub.hi === "number" ? abSub.hi : 7000, abVal) : [-7000, 7000];
  const abStep = hasAb ? Math.max(1, abSub.step || 500) : 500;
  const [gmLo, gmHi] = wbPadBounds(typeof gmSub.lo === "number" ? gmSub.lo : -7000, typeof gmSub.hi === "number" ? gmSub.hi : 7000, gmVal);
  const gmStep = Math.max(1, gmSub.step || 250);
  const editable = hasAb ? !!(abSub.editable && gmSub.editable) : !!gmSub.editable;
  const kelvinOpts = (kelvinSub && kelvinSub.kind === "choice" && Array.isArray(kelvinSub.options)) ? kelvinSub.options : null;
  const kelvinIdx = kelvinOpts ? kelvinOpts.findIndex(([v]) => v === kelvinSub.value) : -1;
  const kelvinLbl = kelvinOpts ? ((kelvinIdx >= 0 ? String(kelvinOpts[kelvinIdx][1] || "") : String(kelvinSub.label || "")).replace(/\s+\[-?\d+\]$/, "")) : "";
  const coordsText = (curAb, curGm) => {
    const base = hasAb
      ? `(${formatWbOffset(curAb, "B", "A", abHi)}, ${formatWbOffset(curGm, "M", "G", gmHi)})`
      : `(A-B: body, ${formatWbOffset(curGm, "M", "G", gmHi)})`;
    return kelvinLbl ? `${kelvinLbl} · ${base}` : base;
  };
  const badgeTxt = coordsText(abVal, gmVal);
  const coordsEl = el("span", { class: "wb-pad-coords" }, badgeTxt);
  const W = 180, H = 180;
  const canvas = el("canvas", {
    class: "wb-canvas" + (editable ? "" : " ro"),
    width: String(W),
    height: String(H),
    role: "img",
    "aria-label": `${option} White Balance Fine-Tune Grid ${badgeTxt}`,
  });
const _wbBgCache = new Map();

function getWbBgCanvas(W, H, hasAb) {
  const key = `${W}x${H}:${hasAb ? 1 : 0}`;
  const hit = _wbBgCache.get(key);
  if (hit) return hit;
  const off = el("canvas", { width: String(W), height: String(H) });
  const ctx = typeof off.getContext === "function" ? off.getContext("2d") : null;
  if (!ctx || typeof ctx.createImageData !== "function" || typeof ctx.putImageData !== "function") return null;
  paintWbBackground(ctx, W, H, hasAb);
  _wbBgCache.set(key, off);
  return off;
}

function paintWbBackground(ctx, W, H, hasAb) {
  if (typeof ctx.createImageData === "function") {
    const img = ctx.createImageData(W, H);
    const data = img.data;
    const C = [0xC4, 0xCC, 0xCC];
    const TL = [0x00, 0xBB, 0x44], TR = [0xCC, 0xBB, 0x00], BL = [0x22, 0x44, 0xBB], BR = [0xCC, 0x00, 0x88];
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
  if (!hasAb) {
    ctx.strokeStyle = "rgba(255,255,255,0.5)";
    ctx.lineWidth = 3.2;
    ctx.beginPath(); ctx.moveTo(W / 2, 0); ctx.lineTo(W / 2, H); ctx.stroke();
  }
  ctx.strokeStyle = "rgba(20,20,20,0.55)";
  ctx.lineWidth = hasAb ? 1.2 : 1.8;
  ctx.beginPath(); ctx.moveTo(W / 2, 0); ctx.lineTo(W / 2, H); ctx.stroke();
  ctx.lineWidth = 1.2;
  ctx.beginPath(); ctx.moveTo(0, H / 2); ctx.lineTo(W, H / 2); ctx.stroke();
}

  let shownAb = null, shownGm = null;
  const paintPad = (curAb, curGm) => {
    if (curAb === shownAb && curGm === shownGm) return;
    shownAb = curAb;
    shownGm = curGm;
    coordsEl.textContent = coordsText(curAb, curGm);
    const ctx = typeof canvas.getContext === "function" ? canvas.getContext("2d") : null;
    if (!ctx) return;
    const bg = typeof ctx.drawImage === "function" ? getWbBgCanvas(W, H, hasAb) : null;
    if (bg) ctx.drawImage(bg, 0, 0);
    else paintWbBackground(ctx, W, H, hasAb);
    const nx = hasAb ? Math.max(0, Math.min(1, (curAb - abLo) / (abHi - abLo))) : 0.5;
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
    if (hasAb && nextAb !== abVal) await setSetting(abSub, { value: nextAb });
    if (nextGm !== gmVal) {
      await setSetting(gmSub, { value: nextGm });
      if (gmSub.mirror_gm_key && gmSub.mirror_gm_key !== gmSub.key) {
        await setSetting({ ...gmSub, key: gmSub.mirror_gm_key }, { value: nextGm });
      }
    }
  };
  const pickAt = (ev, dragRect) => {
    const rect = dragRect || canvas.getBoundingClientRect();
    if (!rect || !rect.width || !rect.height) return null;
    const nx = hasAb ? Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width)) : 0.5;
    const ny = Math.max(0, Math.min(1, 1 - (ev.clientY - rect.top) / rect.height));
    const nextAb = hasAb ? snapToStep(Math.round(abLo + nx * (abHi - abLo)), abLo, abHi, abStep) : 0;
    const nextGm = snapToStep(Math.round(gmLo + ny * (gmHi - gmLo)), gmLo, gmHi, gmStep);
    return [nextAb, nextGm];
  };
  if (editable) {
    let dragging = false;
    let dragRect = null;
    let lastPick = null;
    let rafId = 0;
    const schedulePaint = () => {
      if (rafId) return;
      const run = () => {
        rafId = 0;
        if (lastPick) paintPad(lastPick[0], lastPick[1]);
      };
      if (typeof requestAnimationFrame === "function") rafId = requestAnimationFrame(run);
      else run();
    };
    canvas.addEventListener("pointerdown", (ev) => {
      dragging = true;
      dragRect = canvas.getBoundingClientRect();
      if (typeof canvas.setPointerCapture === "function") canvas.setPointerCapture(ev.pointerId);
      const pick = pickAt(ev, dragRect);
      if (pick) {
        lastPick = pick;
        paintPad(pick[0], pick[1]);
      }
    });
    canvas.addEventListener("pointermove", (ev) => {
      if (!dragging) return;
      const pick = pickAt(ev, dragRect);
      if (pick && (!lastPick || pick[0] !== lastPick[0] || pick[1] !== lastPick[1])) {
        lastPick = pick;
        schedulePaint();
      }
    });
    const finish = () => {
      if (!dragging) return;
      dragging = false;
      dragRect = null;
      if (rafId && typeof cancelAnimationFrame === "function") {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
      if (lastPick) {
        paintPad(lastPick[0], lastPick[1]);
        commitPair(lastPick[0], lastPick[1]);
      }
      lastPick = null;
    };
    canvas.addEventListener("pointerup", finish);
    canvas.addEventListener("pointercancel", finish);
  }
  const resetBtn = el("button", {
    class: "small",
    type: "button",
    disabled: !editable || ((hasAb ? abVal === 0 : true) && gmVal === 0),
    onclick: () => commitPair(0, 0),
  }, "Pos. Reset");
  let kelvinNode = null;
  if (kelvinOpts && kelvinOpts.length >= 2) {
    const kCan = !!kelvinSub.editable;
    const kSel = el("select", {
      disabled: !kCan,
      "aria-label": `${option} Color Temp.`,
      onchange: () => setSetting(kelvinSub, { value: Number(kSel.value) }),
    }, ...optionList(kelvinSub, kelvinOpts));
    kSel.value = String(kelvinSub.value);
    const kRange = el("input", {
      type: "range",
      class: "wb-kelvin-range",
      min: "0",
      max: String(kelvinOpts.length - 1),
      step: "1",
      value: String(Math.max(0, kelvinIdx)),
      disabled: !kCan,
      "aria-label": `${option} Color Temp. slider`,
      onchange: () => {
        const opt = kelvinOpts[Number(kRange.value)];
        if (opt && opt[0] !== kelvinSub.value) setSetting(kelvinSub, { value: opt[0] });
      },
    });
    const stepK = (d) => () => {
      const ni = kelvinIdx + d;
      if (ni >= 0 && ni < kelvinOpts.length) setSetting(kelvinSub, { value: kelvinOpts[ni][0] });
    };
    kelvinNode = el("div", { class: "wb-kelvin-box" },
      el("div", { class: "wb-kelvin-row" },
        el("span", { class: "wb-kelvin-lbl" }, "Color Temp."),
        el("button", { class: "small", type: "button", disabled: !kCan || kelvinIdx <= 0, "aria-label": `${option} Color Temp. down`, onclick: stepK(-1) }, "−"),
        el("span", { class: "combo narrow" + (kCan ? "" : " off") }, kSel),
        el("button", { class: "small", type: "button", disabled: !kCan || kelvinIdx < 0 || kelvinIdx >= kelvinOpts.length - 1, "aria-label": `${option} Color Temp. up`, onclick: stepK(1) }, "+")),
      kRange);
  }
  return el("div", { class: "wb-pad-box" },
    el("div", { class: "wb-pad-head" },
      el("div", { class: "wb-pad-title" }, `For ${option}: White Balance Fine-Tune Grid`),
      el("div", { class: "wb-pad-toolbar" }, coordsEl, resetBtn)),
    kelvinNode,
    el("div", { class: "wb-pad-grid" },
      el("span", {}), el("span", { class: "wb-axis wb-axis-g" }, "G"), el("span", {}),
      el("span", { class: "wb-axis wb-axis-b" }, "B"), canvas, el("span", { class: "wb-axis wb-axis-a" }, "A"),
      el("span", {}), el("span", { class: "wb-axis wb-axis-m" }, "M"), el("span", {})),
    !hasAb ? el("div", { class: "wb-pad-note" }, "Live CAMSET files save only G-M for Custom 1–3 (A-B stays in camera Custom WB memory; Memory slots save the full 2D A-B / G-M grid). Base Kelvin (K) is captured optically via [Custom Setup] and is not stored in CAMSET — choose C.Temp./Filter to dial a K value.") : null);
}

/** Render Horizontal / Vertical (Grip Up) / Vertical (Grip Down) values side by side, editable when rows exist. */
function drawOrientationTable(orientations, switchVhNote, lookupFn, editable = true) {
  const cols = [
    ["Horizontal", "h", "h_key"],
    ["Vertical (Grip Up)", "up", "up_key"],
    ["Vertical (Grip Down)", "down", "down_key"],
  ];
  const makeCell = (o, [colTitle, txtKey, rowKeyProp]) => {
    const rowKey = o[rowKeyProp];
    const target = editable && rowKey && lookupFn ? lookupFn(rowKey) : null;
    if (target && target.kind === "choice" && Array.isArray(target.options) && target.options.length >= 2) {
      const sel = el("select", {
        disabled: !target.editable,
        "aria-label": `${o.name} ${colTitle}`,
        "data-key": target.key,
        onchange: () => setSetting(target, { value: Number(sel.value) }),
      }, ...optionList(target, target.options));
      sel.value = String(target.value);
      return el("td", { class: target.changed ? "now" : undefined },
        el("span", { class: "combo narrow" + (target.editable ? "" : " off") }, sel));
    }
    return el("td", {}, o[txtKey] || "—");
  };
  const tbl = el("table", { class: "egrid af-orient-table" },
    el("thead", {}, el("tr", {}, ...["Setting", "Horizontal", "Vertical (Grip Up)", "Vertical (Grip Down)"].map((h) => el("th", {}, h)))),
    el("tbody", {}, ...orientations.map((o) => el("tr", {},
      el("td", { class: o.current ? "strong" : undefined }, o.name),
      ...cols.map((c) => makeCell(o, c))))));
  return el("div", { class: "af-orient-wrap" },
    switchVhNote ? el("div", { class: "small weak" }, switchVhNote) : null,
    el("div", { class: "scrollx" }, tbl));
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
    const pairedOpts = new Set();
    for (const abSub of visSubs) {
      if (wbFineTuneAxis(abSub.name) !== "A-B") continue;
      const gmName = String(abSub.name).replace("A-B", "G-M");
      const gmSub = visSubs.find((g) => g.option === abSub.option && g.name === gmName)
        || visSubs.find((g) => g.option === abSub.option && wbFineTuneAxis(g.name) === "G-M");
      if (!gmSub) continue;
      const pid = `${abSub.option}::${abSub.name}`;
      if (drawnPads.has(pid)) continue;
      drawnPads.add(pid);
      pairedOpts.add(abSub.option);
      const kelvinSub = visSubs.find((k) => k.option === abSub.option && isWbKelvinSub(k)) || null;
      box.append(drawWbFineTuneGrid(abSub, gmSub, abSub.option, kelvinSub));
    }
    for (const gmSub of visSubs) {
      if (wbFineTuneAxis(gmSub.name) !== "G-M") continue;
      if (pairedOpts.has(gmSub.option)) continue;
      pairedOpts.add(gmSub.option);
      const kelvinSub = visSubs.find((k) => k.option === gmSub.option && isWbKelvinSub(k)) || null;
      box.append(drawWbFineTuneGrid(null, gmSub, gmSub.option, kelvinSub));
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
    out.push(el("details", { class: "af-orient", open: hasCur },
      el("summary", { class: "strong" }, "Saved values by camera orientation"),
      drawOrientationTable(r.orientations, r.switch_vh_note, (k) => knownRowsByKey.get(k), !r.col)));
  }
  if (Array.isArray(r.hold_companions) && r.hold_companions.length) {
    const pName = String(r.full_name || r.name || "").replace(/: registered$/, "");
    const title = pName === "ISO" ? "ISO AUTO range saved per Custom Hold"
      : pName === "Metering Mode" ? "Spot Metering size saved per Custom Hold"
      : pName === "Drive Mode" ? "Bracket settings saved per Custom Hold"
      : "Exposure step saved per Custom Hold";
    const subNote = pName === "ISO" ? "Used when a Custom Hold's ISO is set to AUTO."
      : pName === "Metering Mode" ? "Used when a Custom Hold's Metering Mode is set to Spot."
      : pName === "Drive Mode" ? "Used when a Custom Hold's Drive Mode is set to a Bracket mode."
      : "Stored with each Custom Hold registration.";
    out.push(el("div", { class: "subs hold-comp-detail" },
      el("div", { class: "strong" }, title),
      el("div", { class: "small weak" }, subNote),
      el("div", { class: "grid" }, ...r.hold_companions.map((c) => drawRow(r.col ? { ...c, col: r.col } : c)))));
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
  if (r.camera_wide) out.push(el("div", { class: "weak wide-note" }, "Camera-wide setting: applies across Still, Movie, and S&Q modes."));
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
    const geom = gaugeGeometry(r);
    ctl = el("div", { class: "fam-range" },
      el("div", { class: "drag" }, numberInput(r, r.cell_title, set), r.unit ? el("span", { class: "drag-unit" }, r.unit) : null),
      geom ? makeRangeGauge(r, geom, set, true) : null);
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


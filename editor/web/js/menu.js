// --- Main: its tiles and rows ---

/** The Main page: its pages (Stills, Movie, …), the tiles, then every setting they show as rows. */
function drawMain(j) {
  for (const r of j.rows || []) if (r && r.key && !r.col) knownRowsByKey.set(r.key, r);
  // the tile set picked with Main's own buttons; a camera menu's own tiles (no buttons: `sets` empty) leave that choice
  // for a menu without tiles of its own, as the window keeps its `main_set`
  if (j.sets.length) view.set = j.set;
  // its pages' buttons say which is shown (`aria-pressed`); none in a camera's menu that names its tiles (`sets` empty)
  const head = el("div", { class: "head" }, el("h1", {}, "Main"),
    ...j.sets.map((n, i) => {
      const id = Array.isArray(j.set_ids) && j.set_ids.length === j.sets.length ? j.set_ids[i] : i;
      return el("button", { class: "sel" + (id === j.set ? " on" : ""), "aria-pressed": String(id === j.set), onclick: () => { view.set = id; maybeDraw(); } }, n);
    }),
    j.tiles.length ? el("span", { class: "small weak main-kbd-hint" }, "Enter change · −/+ step · ↓ all rows") : null);
  if (!j.tiles.length) return [head, el("p", {}, "The editor has no Main page tiles for this camera. The settings are in the tabs on the left.")];
  const pages = [];
  for (const t of j.tiles) {
    const pName = t.page || "";
    if (!pages.length || pages[pages.length - 1].name !== pName) pages.push({ name: pName, tiles: [] });
    pages[pages.length - 1].tiles.push(t);
  }
  const tileSections = [];
  pages.forEach((p, idx) => {
    if (p.name) tileSections.push(el("div", { class: "tiles-page-head" + (idx === 0 ? " first" : "") }, p.name));
    tileSections.push(el("div", { class: "tiles", "data-page": p.name || null }, ...p.tiles.map(drawTile)));
  });
  return [head,
    ...tileSections,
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

/** Step a choice or numeric range setting by `dir` (-1 or +1) via keyboard shortcuts (`-`/`[` or `+`/`=`/`]`). */
function stepWebSettingBy(e, dir) {
  if (!e || e.editable === false || !dir) return false;
  if (e.kind === "choice" && Array.isArray(e.options) && e.options.length >= 2) {
    const curIdx = Math.max(0, e.options.findIndex(([v]) => v === e.value));
    const nextIdx = Math.max(0, Math.min(e.options.length - 1, curIdx + dir));
    if (nextIdx !== curIdx) {
      setSetting(e, { value: e.options[nextIdx][0] });
      return true;
    }
    return false;
  }
  if (e.kind === "range") {
    const step = Math.max(1, e.step || 1);
    const nextVal = Math.max(e.lo, Math.min(e.hi, e.value + dir * step));
    if (nextVal !== e.value) {
      setSetting(e, { value: nextVal });
      return true;
    }
    return false;
  }
  return false;
}

let activeMainTilePicker = null;

function closeMainTilePicker(refocusCaption = null) {
  if (!activeMainTilePicker) return;
  const { box, onDocDown, caption } = activeMainTilePicker;
  activeMainTilePicker = null;
  document.removeEventListener("pointerdown", onDocDown, true);
  box.remove();
  if (typeof syncWebPopupOpenClass === "function") syncWebPopupOpenClass();
  const cap = refocusCaption || caption;
  if (cap) {
    const targetTile = document.querySelector(`.tiles .tile[data-caption="${CSS.escape(cap)}"]`);
    if (targetTile) {
      if (!targetTile.hasAttribute("tabindex")) targetTile.setAttribute("tabindex", "-1");
      targetTile.focus({ preventScroll: true });
    }
  }
}

/** Open a keyboard-navigable option picker popup (or Shoot Mode dial popover) anchored below a focused `Main` tile. */
function openMainTilePicker(tile, t) {
  const e = t && t.edit;
  const dp = !e && t && t.dial_popover;
  if (!e && !dp) return false;
  if (activeMainTilePicker && activeMainTilePicker.caption === t.caption) {
    closeMainTilePicker(t.caption);
    return false;
  }
  let headNodes = [];
  let btns = [];
  if (dp) {
    closeMainTilePicker(null);
    headNodes.push(el("div", { class: "strong small", style: { padding: "4px 8px 2px" } }, `Shoot Mode — ${dp.full_mode || t.text || ""}`));
    headNodes.push(el("div", { class: "small weak", style: { padding: "0 8px 6px", "max-width": "320px", "white-space": "normal" } }, dp.reason || ""));
    if (dp.setup_link) {
      btns.push(el("button", {
        type: "button",
        class: "sel",
        role: "option",
        onclick: () => {
          closeMainTilePicker(null);
          openSetting(dp.setup_link);
        },
      }, "Open Shooting Mode Dial in Setup ›"));
    }
    btns.push(el("button", {
      type: "button",
      class: "sel" + (dp.target === 0 ? " on" : ""),
      role: "option",
      "aria-selected": String(dp.target === 0),
      onclick: () => {
        closeMainTilePicker(null);
        if (view.target !== 0) { view.target = 0; maybeDraw(); }
      },
    }, dp.target === 0 ? "Live (current)" : "Live"));
    for (const sl of dp.slots || []) {
      const lbl = sl.registered === false ? `${sl.mr} ${sl.badge} (empty)` : (sl.badge === "—" ? sl.mr : `${sl.mr} ${sl.badge}`);
      btns.push(el("button", {
        type: "button",
        class: "sel" + (dp.target === sl.section ? " on" : ""),
        role: "option",
        "aria-selected": String(dp.target === sl.section),
        onclick: () => {
          closeMainTilePicker(null);
          if (view.target !== sl.section) { view.target = sl.section; maybeDraw(); }
        },
      }, lbl));
    }
    if (dp.has_memories && typeof memOpen === "function") {
      btns.push(el("button", {
        type: "button",
        class: "sel",
        role: "option",
        onclick: () => {
          closeMainTilePicker(null);
          memOpen();
        },
      }, "Open Memories ›"));
    }
  } else {
    const options = e.kind === "choice" ? e.options.map(([v, label, seen]) => [v, seen === false && v !== e.value ? `${label} (not checked)` : label]) : rangeOptions(e);
    if (!options || !options.length) return false;
    closeMainTilePicker(null);
    btns = options.map(([v, label]) => el("button", {
      type: "button",
      class: "sel" + (v === e.value ? " on" : ""),
      role: "option",
      "aria-selected": String(v === e.value),
      onclick: () => {
        const cap = t.caption;
        closeMainTilePicker(null);
        if (v !== e.value) setSetting(e, { value: v });
        const liveTile = document.querySelector(`.tiles .tile[data-caption="${CSS.escape(cap)}"]`);
        if (liveTile) {
          if (!liveTile.hasAttribute("tabindex")) liveTile.setAttribute("tabindex", "-1");
          liveTile.focus({ preventScroll: true });
        }
      },
    }, label));
  }
  const box = el("div", { class: "popmenu tile-picker", role: "listbox", "aria-label": t.caption });
  box.append(...headNodes, ...btns);
  box.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape") {
      ev.preventDefault();
      ev.stopPropagation();
      closeMainTilePicker(t.caption);
      return;
    }
    if (ev.key === "Tab") {
      ev.preventDefault();
      ev.stopPropagation();
      const idx = btns.indexOf(document.activeElement);
      const nextIdx = ev.shiftKey
        ? (idx <= 0 ? btns.length - 1 : idx - 1)
        : (idx < 0 || idx === btns.length - 1 ? 0 : idx + 1);
      if (btns[nextIdx]) btns[nextIdx].focus({ preventScroll: false });
      return;
    }
    if (ev.key === "ArrowDown" || ev.key === "ArrowUp" || ev.key === "Home" || ev.key === "End") {
      ev.preventDefault();
      ev.stopPropagation();
      const idx = btns.indexOf(document.activeElement);
      const nextIdx = ev.key === "Home" ? 0
        : ev.key === "End" ? btns.length - 1
        : ev.key === "ArrowDown" ? (idx < 0 ? 0 : (idx + 1) % btns.length)
        : (idx <= 0 ? btns.length - 1 : idx - 1);
      btns[nextIdx].focus({ preventScroll: false });
      return;
    }
    if (ev.key === "Enter" || ev.key === " ") {
      const curBtn = document.activeElement;
      if (btns.includes(curBtn)) {
        ev.preventDefault();
        ev.stopPropagation();
        curBtn.click();
      }
    }
  });
  const onDocDown = (ev) => {
    if (!box.contains(ev.target) && !tile.contains(ev.target)) {
      closeMainTilePicker(null);
    }
  };
  document.body.append(box);
  const r = tile.getBoundingClientRect();
  placeAt(box, r.left, r.bottom + 2);
  activeMainTilePicker = { box, onDocDown, caption: t.caption };
  if (typeof syncWebPopupOpenClass === "function") syncWebPopupOpenClass();
  document.addEventListener("pointerdown", onDocDown, true);
  const activeBtn = box.querySelector("button.on") || btns[0];
  if (activeBtn) activeBtn.focus({ preventScroll: false });
  return true;
}

function drawTile(t) {
  const e = t.edit;
  // a value not checked on the camera is marked, as the window draws it in italics, but not the value held now, which
  // the window draws as the current value (its hover says why)
  const options = !e ? null : e.kind === "choice" ? e.options.map(([v, label, seen]) => [v, seen === false && v !== e.value ? `${label} (not checked)` : label]) : rangeOptions(e);
  const canRangeInput = !!(e && e.kind === "range" && !options && e.editable);
  const span = Math.max(1, Math.min(4, Number(t.col_span) || 1));
  const tLen = String(t.text || "").length, capLen = 13 * span;
  const valCls = "val" + (tLen > capLen + 5 ? " xcompact" : tLen > capLen ? " compact" : "");
  const hasDialPop = !!(t.dial_popover && !options);
  const tile = el("div", { class: "tile" + (span > 1 ? ` span-${span}` : "") + (t.changed ? " changed" : "") + (options || canRangeInput || hasDialPop ? " can" : "") + (view.focus === t.caption ? " focus" : ""),
    tabindex: "-1",
    "data-caption": t.caption, "data-span": String(span), "data-page": t.page || "", "data-key": options || canRangeInput ? e.key : null, title: t.why ? `${t.text}\n\n${t.why}` : t.text,
    onclick: (ev) => {
      if (typeof clearWebRowFocus === "function") clearWebRowFocus();
      focusTile(t.caption);
      if (((options && (!e || e.editable !== false)) || hasDialPop) && typeof openMainTilePicker === "function") {
        ev.stopPropagation();
        openMainTilePicker(tile, t);
      }
    } },
  el("div", { class: "cap" }, t.caption, t.changed ? el("span", { class: "edited" }, "  · edited") : null),
  el("div", { class: valCls }, t.text));
  if (canRangeInput) {
    const input = numberInput(e, t.caption, (v) => setSetting(e, { value: v }));
    input.addEventListener("focus", () => focusTile(t.caption));
    input.addEventListener("keydown", (ev) => {
      if (ev.key === "Escape") {
        ev.preventDefault();
        ev.stopPropagation();
        tile.focus({ preventScroll: true });
      } else if (ev.key === "Enter") {
        input.blur();
        tile.focus({ preventScroll: true });
      }
    });
    tile.append(el("div", { class: "drag tile-num", onclick: (ev) => ev.stopPropagation() }, input));
  }
  tile._tile = t;
  return tile;
}

const knownRowsByKey = new Map();

/** Persist per-scope fold state in browser storage only when the effective policy is `remember`. */
function canRememberWebFolds() {
  return !state || !state.effective_menu_open || state.effective_menu_open === "remember";
}

function saveWebFolds() {
  if (!canRememberWebFolds()) return;
  const scope = (xp && xp.foldScope) || (state && state.fold_scope);
  if (!scope) return;
  const data = {
    foldMode: (xp && xp.foldMode) || "normal",
    openGroups: [...openGroups.entries()].map(([k, set]) => [k, [...set]]),
    allTabsClosed: [...allTabsClosed],
    rowFolds: [...xp.rowFolds],
    screenOpen: [...xp.screenOpen],
    screenAlso: [...xp.screenAlso],
  };
  store.set("folds_" + scope, JSON.stringify(data));
}

function restoreWebFolds(scope) {
  openGroups.clear();
  allTabsClosed.clear();
  xp.rowFolds.clear();
  xp.screenOpen.clear();
  xp.screenAlso.clear();
  xp.foldMode = "normal";
  if (xp.foldSeeded) xp.foldSeeded.clear();
  if (!scope) return false;
  let raw = null;
  try { raw = JSON.parse(store.get("folds_" + scope) || "null"); } catch {}
  if (!raw || typeof raw !== "object") return false;
  if (raw.foldMode === "all-open" || raw.foldMode === "all-closed" || raw.foldMode === "normal") {
    xp.foldMode = raw.foldMode;
  }
  if (Array.isArray(raw.openGroups)) {
    for (const pair of raw.openGroups) {
      if (Array.isArray(pair) && typeof pair[0] === "string" && Array.isArray(pair[1])) {
        openGroups.set(pair[0], new Set(pair[1]));
      }
    }
  }
  if (Array.isArray(raw.allTabsClosed)) for (const t of raw.allTabsClosed) allTabsClosed.add(t);
  if (Array.isArray(raw.rowFolds)) for (const k of raw.rowFolds) xp.rowFolds.add(k);
  if (Array.isArray(raw.screenOpen)) for (const k of raw.screenOpen) xp.screenOpen.add(k);
  if (Array.isArray(raw.screenAlso)) for (const k of raw.screenAlso) xp.screenAlso.add(k);
  return true;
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
  const head = el("div", { class: "head" }, cmpBackButton(), el("h1", {}, "All settings"), groups.length ? groupFolds("of all settings") : null);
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
    if (!openGroups.has(where)) {
      openGroups.set(where, xp.foldMode === "all-closed"
        ? new Set()
        : new Set(b.groups.map((g) => g.name)));
    }
    const tabSeedKey = `tab:${b.tab}`;
    if (xp.foldSeeded && xp.foldMode && xp.foldMode !== "normal" && !xp.foldSeeded.has(tabSeedKey)) {
      xp.foldSeeded.add(tabSeedKey);
      if (xp.foldMode === "all-closed") allTabsClosed.add(b.tab);
      else allTabsClosed.delete(b.tab);
    }
    const body = el("div", { class: "all-tab-body" }, ...drawGroups(b.groups, where, view.only));
    const d = el("details", { class: "all-tab", open: !allTabsClosed.has(b.tab), "data-tab": b.tab },
      el("summary", { style: { "--c": b.color } }, ...allTabHead(b.tab, b.groups)), body);
    d.addEventListener("toggle", () => {
      if (d.open) allTabsClosed.delete(b.tab); else allTabsClosed.add(b.tab);
      if (typeof saveWebFolds === "function") saveWebFolds();
    });
    return d;
  });
  return [head, ...sections];
}

/** Whether desktop multi-pane layout (`> 760 px`) is active in a real 4-pane DOM. */
function isDesktop4Pane() {
  return typeof window !== "undefined" && (window.innerWidth || 0) > 760 && !!$("groups") && !!$("detail");
}

/** Whether 4-pane Tab mode (`Tabs | Groups | Items | Detail`) is currently engaged by `syncWebPaneLayout()`. */
function isWeb4PaneTabActive() {
  const app = $("app");
  return !!(isDesktop4Pane() && app && app.classList.contains("has-groups"));
}

/** Whether the right `#detail` pane is currently active for the shown page. */
function isWebDetailActive() {
  const app = $("app");
  return !!(app && app.classList.contains("has-detail") && isDesktop4Pane());
}

let webTabState = null; // { tab, color, groups, j }

/** Render the 2nd column (`#groups`) for 4-pane desktop Tab view, with independent top-right sidebar toggle. */
function drawGroupsColumn(tabName, tabColor, groups) {
  const host = $("groups");
  if (!host) return;
  const active = document.activeElement;
  const inHost = !!(active && host.contains(active));
  const wasCollapse = !!(inHost && active.classList && active.classList.contains("rail-collapse"));
  const wasPin = !!(inHost && active.classList && active.classList.contains("rail-pin"));
  const wasGroup = inHost && active.getAttribute ? active.getAttribute("data-group") : null;
  const [grpC, grpAc] = typeof webRailTileColors === "function"
    ? webRailTileColors("tab:" + (tabName || ""), tabColor)
    : [tabColor || "#626c7c", tabColor || "#626c7c"];
  host.style.setProperty("--tab-c", grpC);
  host.style.setProperty("--tab-ac", grpAc);
  const toggleBtn = typeof webGroupsRailToggleBtn === "function" ? webGroupsRailToggleBtn() : null;
  const head = el("div", { class: "grp-head" },
    el("h2", { class: "grp-title", style: tabColor ? { color: tabColor } : undefined }, tabName || "Groups"),
    toggleBtn);
  const items = groups.map((g, idx) => {
    const on = g.name === view.group;
    const edited = groupEditedCount(g);
    const num = String(idx + 1);
    const cnt = groupCount(g);
    const title = `${num}. ${g.name} (${cnt})${edited ? ` · ${edited} edited` : ""}`;
    return el("div", { class: "gi" + (edited ? " has-edit" : "") },
      el("button", {
        type: "button",
        class: "sel" + (on ? " on" : ""),
        "data-group": g.name,
        "aria-current": on ? "true" : "false",
        title,
        onclick: () => pickWebGroup(g.name, true),
      },
        el("span", { class: "gnum" }, num),
        el("span", { class: "glab" }, `${g.page ? "› " : ""}${g.name}`),
        el("span", { class: "gcnt" }, `(${cnt})`),
        edited ? el("span", { class: "badge", title: "settings edited in this group" }, String(edited)) : null));
  });
  host.replaceChildren(head, ...items);
  if (typeof webRailApply === "function") webRailApply();
  if (inHost) {
    if (wasCollapse || wasPin) {
      const cBtn = host.querySelector(".rail-collapse");
      const pBtn = host.querySelector(".rail-pin");
      const target = wasCollapse ? (cBtn || pBtn) : (pBtn || cBtn);
      if (target) target.focus({ preventScroll: true });
    } else if (wasGroup) {
      const again = [...host.querySelectorAll(".gi button[data-group]")].find((b) => b.getAttribute("data-group") === wasGroup)
        || host.querySelector(".gi button.on")
        || host.querySelector(".gi button:not(:disabled)");
      if (again) again.focus({ preventScroll: true });
    }
  }
}

/** Switch the active group inside 4-pane Tab view without re-fetching the tab from the server. */
function pickWebGroup(groupName, keepKbdOpen = true) {
  if (!webTabState) return;
  const g = webTabState.groups.find((x) => x.name === groupName) || webTabState.groups[0];
  if (!g) return;
  view.group = g.name;
  view.selKey = null;
  view.selMdKey = null;
  if (!keepKbdOpen && typeof webGroupsClearTemp === "function") webGroupsClearTemp();
  drawGroupsColumn(webTabState.tab, webTabState.color, webTabState.groups);
  const nodes = drawActiveGroupContent(g, webTabState.tab, webTabState.color, webTabState.j);
  const content = $("content");
  if (content) content.replaceChildren(...nodes);
  if ($("central")) $("central").scrollTop = 0;
  if (typeof syncGridHead === "function") syncGridHead();
  syncWebDetailAfterDraw();
  // Re-focus the fresh active group button so keyboard/click browsing inside #groups never drops focus.
  const freshBtn = $("groups")?.querySelector(".gi button.on");
  if (freshBtn && keepKbdOpen) freshBtn.focus({ preventScroll: true });
}

const webNavBackStack = [];
const webNavFwdStack = [];
function webNavSnapshot() {
  return { page: view.page, tab: view.tab, group: view.group, sub: view.sub ? { ...view.sub } : null, q: view.q || "", selKey: view.selKey || null, selMdKey: view.selMdKey || null, menu: view.menu || null, target: view.target };
}
function webNavPush() {
  const snap = webNavSnapshot();
  const top = webNavBackStack[webNavBackStack.length - 1];
  if (top && top.page === snap.page && top.tab === snap.tab && top.group === snap.group && top.q === snap.q && top.target === snap.target && top.selKey === snap.selKey && top.selMdKey === snap.selMdKey && top.menu === snap.menu) return;
  webNavBackStack.push(snap);
  if (webNavBackStack.length > 40) webNavBackStack.shift();
  webNavFwdStack.length = 0;
}
function webNavApply(snap) {
  if (!snap) return;
  view.page = snap.page;
  view.tab = snap.tab;
  view.group = snap.group;
  view.sub = snap.sub ? { ...snap.sub } : null;
  view.target = snap.target;
  view.selKey = snap.selKey;
  view.selMdKey = snap.selMdKey || null;
  if (snap.menu !== undefined) view.menu = snap.menu;
  view.q = snap.q || "";
  if ($("search")) $("search").value = view.q;
  if ($("b-clear")) $("b-clear").hidden = !view.q;
  hits = null;
  drawSide();
  maybeDraw();
}
function webNavStep(dir) {
  if (dir < 0) {
    if (!webNavBackStack.length) return false;
    webNavFwdStack.push(webNavSnapshot());
    webNavApply(webNavBackStack.pop());
    return true;
  }
  if (!webNavFwdStack.length) return false;
  webNavBackStack.push(webNavSnapshot());
  webNavApply(webNavFwdStack.pop());
  return true;
}
function webNavButtons() {
  if (!webNavBackStack.length && !webNavFwdStack.length) return null;
  return el("span", { class: "nav-hist" },
    el("button", { type: "button", class: "small", disabled: !webNavBackStack.length, title: `Back (${fmtKey("⌘ [", "Ctrl+[")})`, "aria-label": "Back", onclick: () => webNavStep(-1) }, "◀"),
    el("button", { type: "button", class: "small", disabled: !webNavFwdStack.length, title: `Forward (${fmtKey("⌘ ]", "Ctrl+]")})`, "aria-label": "Forward", onclick: () => webNavStep(1) }, "▶"));
}
function webBackToSearchBtn() {
  if (!xp.lastSearch || view.q) return null;
  return el("button", {
    type: "button",
    class: "small",
    title: `Return to search results for "${xp.lastSearch}"`,
    onclick: () => {
      webNavPush();
      view.q = xp.lastSearch;
      if ($("search")) $("search").value = view.q;
      if ($("b-clear")) $("b-clear").hidden = false;
      hits = null;
      drawSide();
      maybeDraw();
    },
  }, "← Back to search");
}
async function stepWebEdit(dir) {
  if (!state || !state.file || typeof api !== "function") return;
  let j;
  try { j = await api("changes"); } catch { return; }
  const list = ((j && j.changes) || []).filter((c) => c && c.key && Number(c.section) === Number(view.target || 0));
  if (!list.length) { toast("No edits in the active target."); return; }
  const curIdx = list.findIndex((c) => c.key === view.selKey);
  const nextIdx = curIdx < 0 ? (dir > 0 ? 0 : list.length - 1) : (curIdx + dir + list.length) % list.length;
  const pick = list[nextIdx];
  toast(`Edit ${nextIdx + 1} of ${list.length}: ${pick.name}`);
  openSetting(pick);
}

/** Build `#content` for the active group in 4-pane Tab view. */
function drawActiveGroupContent(g, tabName, tabColor, j = {}) {
  const tabCrumb = tabName ? el("span", { class: "head-tab-crumb" },
    el("button", {
      type: "button",
      class: "crumb-tab-btn",
      style: tabColor ? { color: tabColor } : undefined,
      title: `Open ${tabName} subgroups`,
      onclick: () => { if (typeof webFocusGroupsCurrent === "function") webFocusGroupsCurrent(true); },
    }, tabName),
    el("span", { class: "crumb-sep", "aria-hidden": "true" }, "›")) : null;
  const head = el("div", { class: "head" },
    cmpBackButton(),
    webNavButtons(),
    webBackToSearchBtn(),
    tabCrumb,
    el("h1", { style: { color: tabColor } }, g.name));
  if (g.family) {
    return [head, drawFamily(g, new Set([g.name]), true)];
  }
  const body = el("div", { class: "grid", "data-group": g.name });
  body._group = g;
  body._where = tabName;
  body.append(...groupRows(g, tabName));
  foldRows(body);
  return [head, body];
}

/** Select a row in `#central` and populate the right `#detail` inspector pane. */
function selectWebDetailRow(rowNode, r) {
  if (!r || !isWebDetailActive()) return;
  const changed = view.selKey !== r.key || view.selMdKey !== null;
  view.selKey = r.key;
  view.selMdKey = null;
  if (typeof clearWebRowFocus === "function") clearWebRowFocus();
  if (rowNode) rowNode.classList.add("kbd-focus");
  if (typeof drawDetailPane === "function" && (changed || !$("detail")?.childElementCount)) {
    drawDetailPane(r);
  }
}

/** Select a Master–Detail custom summary row in `#central` and render its full panel inside `#detail`. */
function selectWebCustomPanelRow(rowNode, panel) {
  if (!panel || !isWebDetailActive()) return;
  const changed = view.selMdKey !== panel.key || view.selKey !== null;
  view.selKey = null;
  view.selMdKey = panel.key;
  if (typeof clearWebRowFocus === "function") clearWebRowFocus();
  if (rowNode) rowNode.classList.add("kbd-focus");
  if (typeof drawCustomPanelDetailPane === "function" && (changed || !$("detail")?.querySelector(".d-custom-panel"))) {
    drawCustomPanelDetailPane(panel);
  }
}

/** After drawing `#content`, ensure `#detail` shows `view.selMdKey` / `view.selKey` (or auto-selects the first visible row). */
function syncWebDetailAfterDraw() {
  if (!isWebDetailActive()) return;
  const content = $("content");
  if (!content) return;
  let targetRow = null;
  if (view.selMdKey) {
    targetRow = [...content.querySelectorAll(".grid > .row.custom-md-row")].find((n) => n.dataset.mdKey === view.selMdKey) || null;
    if (targetRow && (targetRow.hidden || !targetRow._customPanel)) targetRow = null;
    if (targetRow) {
      view.selKey = null;
      if (typeof clearWebRowFocus === "function") clearWebRowFocus();
      targetRow.classList.add("kbd-focus");
      if (typeof drawCustomPanelDetailPane === "function") drawCustomPanelDetailPane(targetRow._customPanel);
      return;
    }
  }
  if (view.selKey) {
    targetRow = content.querySelector(`.grid > .row[data-key="${CSS.escape(view.selKey)}"]`);
    if (targetRow && targetRow.hidden) targetRow = null;
    if (!targetRow && webTabState && Array.isArray(webTabState.groups)) {
      const ag = webTabState.groups.find((x) => x && x.name === view.group);
      if (ag && ag.recording_media && ag.recording_media.key === view.selKey && content.querySelector(`.iq-rm [data-key="${CSS.escape(view.selKey)}"]`)) {
        if (typeof clearWebRowFocus === "function") clearWebRowFocus();
        if (typeof drawDetailPane === "function") drawDetailPane(ag.recording_media);
        return;
      }
    }
  }
  if (!targetRow) {
    for (const n of content.querySelectorAll(".grid > .row")) {
      if (n.hidden || (!n._row && !n._customPanel)) continue;
      if (typeof webStopVisible === "function" && !webStopVisible(n)) continue;
      targetRow = n;
      break;
    }
  }
  if (targetRow && targetRow._customPanel) {
    view.selKey = null;
    view.selMdKey = targetRow._customPanel.key;
    if (typeof clearWebRowFocus === "function") clearWebRowFocus();
    targetRow.classList.add("kbd-focus");
    if (typeof drawCustomPanelDetailPane === "function") drawCustomPanelDetailPane(targetRow._customPanel);
  } else if (targetRow && targetRow._row) {
    view.selMdKey = null;
    view.selKey = targetRow._row.key;
    if (typeof clearWebRowFocus === "function") clearWebRowFocus();
    targetRow.classList.add("kbd-focus");
    if (typeof drawDetailPane === "function") drawDetailPane(targetRow._row);
  } else if (typeof drawDetailPane === "function") {
    drawDetailPane(null);
  }
}

/** A tab: on desktop (`> 760 px`), 4-pane Miller layout (`#groups` column + active group in `#central` + `#detail`);
 *  on mobile (`<= 760 px`), collapsible `<details class="grp">` accordion. */
function drawTab(groups, j = {}) {
  const t = (state.tab_info || []).find((x) => x.name === view.tab);
  groups = onlyEdited(groups);
  if (isWeb4PaneTabActive()) {
    webTabState = { tab: view.tab, color: t && t.color, groups, j };
    if (!groups.length) {
      drawGroupsColumn(view.tab, t && t.color, []);
      return [el("div", { class: "head" }, cmpBackButton(), el("h1", { style: { color: t && t.color } }, view.tab)),
        el("p", {}, "No settings match.")];
    }
    let active = groups.find((g) => g.name === view.group) || groups[0];
    if (xp.pendingGroupEdge === "last") {
      active = groups[groups.length - 1];
      xp.pendingGroupEdge = null;
      view.selKey = null;
      view.selMdKey = null;
    } else if (xp.pendingGroupEdge === "first") {
      active = groups[0];
      xp.pendingGroupEdge = null;
      view.selKey = null;
      view.selMdKey = null;
    }
    view.group = active.name;
    drawGroupsColumn(view.tab, t && t.color, groups);
    return drawActiveGroupContent(active, view.tab, t && t.color, j);
  }
  const head = el("div", { class: "head" }, cmpBackButton(), webNavButtons(), webBackToSearchBtn(), el("h1", { style: { color: t && t.color } }, view.tab), groups.length ? groupFolds("of this tab") : null);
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
    hasHeads ? foldButtons("Fold every heading on this page", "Open every heading on this page") : null);
  const body = el("div", { class: "grid" }, ...groupRows({ name: j.group, rows: j.rows, layout: j.layout }, `sub:${j.tab}:${j.group}:${j.option}`));
  foldRows(body);
  const ppBar = (typeof renderPpActionsBar === "function" && j.pp_actions) ? renderPpActionsBar(j.pp_actions, () => maybeDraw()) : null;
  return ppBar ? [head, body, ppBar] : [head, body];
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
    }, f.edited ? `${f.title} (${f.edited})` : f.title)) : []));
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
  if (!openGroups.has(where)) {
    openGroups.set(where, xp.foldMode === "all-open"
      ? new Set(groups.map((g) => g.name))
      : xp.foldMode === "all-closed"
        ? new Set()
        : new Set(groups.length ? [groups[0].name] : []));
  }
  const open = openGroups.get(where);
  return groups.map((g) => {
    if (g.family) return Object.assign(drawFamily(g, open, allOpen), { _where: where });
    const body = el("div", { class: "grid" });
    const d = el("details", { class: "grp", open: allOpen || open.has(g.name), "data-group": g.name },
      el("summary", { style: { "--c": g.color } }, ...groupHead(g)), body);
    // what Collapse all and Expand all need (`foldAll`): the view the group is in, its rows' box
    Object.assign(d, { _group: g, _where: where, _body: body });
    const fill = () => { if (!body.childElementCount) { body.append(...groupRows(d._group, where)); foldRows(body); } };
    d._fill = fill;
    if (d.open) fill();
    d.addEventListener("toggle", () => {
      if (d.open) { open.add(g.name); fill(); } else open.delete(g.name);
      if (typeof saveWebFolds === "function") saveWebFolds();
    });
    const sum = d.querySelector(":scope > summary");
    const firstItemRow = () => [...body.children].find((n) => !n.hidden && (n.classList.contains("row") || n.classList.contains("screensplit"))) || null;
    if (sum) {
      sum.addEventListener("keydown", (e) => {
        if (e.key === "ArrowRight") {
          e.preventDefault();
          if (!d.open) { d.open = true; open.add(g.name); }
          fill();
          const row = firstItemRow();
          if (row && typeof focusWebRow === "function") focusWebRow(row);
          else if (row) {
            const target = row.querySelector(":scope > .name[tabindex], button:not(:disabled), select:not(:disabled), input:not(:disabled), [tabindex]:not([tabindex='-1'])");
            if (target) target.focus();
          }
        }
      });
    }
    body.addEventListener("keydown", (e) => {
      if (e.defaultPrevented) return;
      const tag = e.target && e.target.tagName;
      if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA" || (e.target && e.target.closest && e.target.closest(".screensplit, .func-picker, [role='toolbar'], .fn-grid"))) return;
      const foldRow = e.target && e.target.closest && e.target.closest(".rowhead, .rowownfold");
      if (e.key === "ArrowRight" && foldRow && foldRow._setFolded && foldRow.classList.contains("folded")) {
        e.preventDefault();
        foldRow._setFolded(false);
        return;
      }
      if (e.key === "ArrowLeft" && foldRow && foldRow._setFolded && !foldRow.classList.contains("folded") && state && state.prefs && state.prefs.fold_arrow_mode === "tree") {
        e.preventDefault();
        foldRow._setFolded(true);
        return;
      }
      if (e.key === "ArrowLeft" && sum) {
        e.preventDefault();
        if (typeof clearWebRowFocus === "function") clearWebRowFocus();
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
    out.push(el("div", { class: "weak" }, "Sony cameras store FTP server profiles in an encrypted FTP settings file (FTPSET.DAT) or internal camera memory, separate from camera settings files."));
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
    out.push(el("div", { class: "weak" }, "Shows the body's hardware serial number on the camera screen. Not stored inside camera settings files (kept private)."));
  } else if (low === "area/date/time" || low === "date/time setup" || low === "language") {
    out.push(el("div", { class: "weak" }, "Region, clock, and menu language are set on the camera body itself and are not stored for bulk editing inside camera settings files."));
  } else if (low.includes("wi-fi") || low.includes("access authen") || low.includes("wired lan") || low === "network streaming") {
    out.push(el("div", { class: "weak" }, "Network credentials, pairing keys, certificates, and live streaming presets live in internal camera memory or network setup outside camera settings files."));
  } else if (low === "sensor cleaning" || low === "cleaning mode") {
    out.push(el("div", { class: "weak" }, "Hardware sensor cleaning action triggered directly on the camera body."));
  } else if (low === "focus magnifier") {
    out.push(el("div", { class: "weak" }, "Activates live viewfinder/monitor magnification while shooting (initial ratio and AF behavior are in the sub-settings below)."));
  } else if (low === "var. shutter set." || low === "variable shutter set.") {
    out.push(el("div", { class: "weak" }, "Live exposure high-resolution shutter speed adjusted directly on the camera when Var. Shutter is On. Like live dial shutter speed, Var. Shutter Set. is not saved in camera settings files (only the Var. Shutter On/Off switch above and any Camera Set. Memory shutter snapshots are saved)."));
  } else if (low === "zoom") {
    out.push(el("div", { class: "weak" }, "Live zoom lens drive control. Set Zoom Range (Optical / Clear Image Zoom / Digital) in the sub-row below."));
  } else if (low === "forced file number reset") {
    out.push(el("div", { class: "weak" }, "One-shot camera action that creates a new folder on the active memory card and resets still-image file numbering to 0001 for the next shot—even while File Number is set to Series. Executed directly on the camera body (not stored in camera settings files)."));
  } else if (low === "series counter reset") {
    out.push(el("div", { class: "weak" }, "One-shot camera action that resets the movie clip counter back to 0001 on the active memory card (not stored in camera settings files)."));
  } else if (low === "create new folder" || low === "select rec folder") {
    out.push(el("div", { class: "weak" }, "Card-specific folder action executed directly on the active memory card in the camera body (not stored in camera settings files)."));
  } else {
    out.push(el("div", { class: "weak" }, "The camera's menu has this row, but camera settings files do not store a setting for it."));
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
        onclick: () => { memView.bank = "dial"; memOpen(); },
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
    if (typeof isWebDetailActive === "function" && isWebDetailActive()) {
      if (typeof clearWebRowFocus === "function") clearWebRowFocus();
      row.classList.add("kbd-focus");
      view.selKey = null;
      if (typeof drawNoRecordDetailPane === "function") drawNoRecordDetailPane(l.no_record, l.guide || null);
      return;
    }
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
function screenBlock(l, g, where, byKey, cleanMode = true, showHidden = false) {
  const out = [];
  const master = byKey.get(l.screen);
  if (!master) return out;
  if (typeof isWebDetailActive === "function" && isWebDetailActive() && cleanMode && !showHidden) {
    return [drawRow({ ...master, depth: l.depth })];
  }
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
    if (!showHidden && r.internal && !r.changed) return false;
    if (!showHidden && /(?:contrast|contrast af)/i.test(r.name || "") && !r.changed) return false;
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
    if (typeof saveWebFolds === "function") saveWebFolds();
    const body = masterRow.parentElement;
    if (body) {
      const active = document.activeElement;
      const selfFocused = active === masterRow;
      const hadCaret = !!(active && masterRow.contains(active) && active.classList && active.classList.contains("caret-btn"));
      const mark = (!selfFocused && !hadCaret) ? focusMark(body) : null;
      body.replaceChildren(...groupRows(g, where));
      foldRows(body);
      if (hadCaret) {
        const fresh = body.querySelector(`.row[data-key="${CSS.escape(master.key)}"] .caret-btn`);
        if (fresh) fresh.focus({ preventScroll: true });
      } else if (selfFocused) {
        const fresh = body.querySelector(`.row[data-key="${CSS.escape(master.key)}"]`);
        if (fresh && typeof focusWebRow === "function") focusWebRow(fresh);
        else if (fresh) fresh.focus({ preventScroll: true });
      } else if (mark) {
        focusAgain(body, mark);
      }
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
  if (panes.length) {
    let label = xp.screenRail.get(id);
    if (!panes.some((p) => p.label === label)) label = panes[0].label;
    // the pane's rows are a grid of their own (the page's `.grid` class, so its rows keep their subgrid columns and
    // the narrow-screen rules); the rail is the split view's first column
    const listBox = el("div", { class: "grid screenpane", role: "group", style: { gridColumn: "2 / -1", minWidth: 0 } });
    const rail = el("div", { class: "screenrail", role: "listbox", tabindex: "0", "data-nav-stop": "cell", "data-nav-id": `rail:${id}`,
      "aria-label": "The screen's left-column categories: each opens its own settings pane",
      title: "The camera's left column: Up and Down move it, Right shows the pane's settings, a click picks one",
      style: { gridColumn: "1", alignSelf: "start", justifySelf: "stretch", paddingLeft: `calc(14px * ${d})` } });
    const opts = panes.map((p) => el("div", { class: "screenrail-opt", role: "option", tabindex: "-1",
      "aria-selected": "false", "data-label": p.label,
      style: { padding: "3px 8px", borderRadius: "2px", cursor: "pointer" },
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
      listBox.setAttribute("aria-label", `Settings shown in the ${label} category`);
      if (focusPane) {
        const first = listBox.querySelector("select:not(:disabled), input:not(:disabled), button:not(:disabled), [tabindex]:not([tabindex='-1'])");
        if (first) first.focus();
      }
    };
    rail.append(...opts);
    // the camera's keys on the rail: Up/Down move the choice (escaping at boundaries), Right enters the pane, Left (in the pane) comes back
    rail.addEventListener("keydown", (e) => {
      const at = opts.findIndex((o) => o.dataset.label === label);
      if (e.key === "ArrowDown") {
        if (at + 1 < opts.length) { e.preventDefault(); e.stopPropagation(); pick(opts[at + 1].dataset.label); }
        else if (typeof webStepFromStop === "function" && webStepFromStop(rail, 1)) { e.preventDefault(); e.stopPropagation(); }
      } else if (e.key === "ArrowUp") {
        if (at > 0) { e.preventDefault(); e.stopPropagation(); pick(opts[at - 1].dataset.label); }
        else if (typeof webStepFromStop === "function" && webStepFromStop(rail, -1)) { e.preventDefault(); e.stopPropagation(); }
      } else if (e.key === "ArrowRight") { e.preventDefault(); e.stopPropagation(); pick(label, true); }
      else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); pick(label, true); }
    });
    listBox.addEventListener("keydown", (e) => {
      if (e.key === "ArrowLeft" && !(e.target && e.target.tagName === "INPUT" && typeof textBox === "function" && textBox(e.target))) {
        e.preventDefault();
        e.stopPropagation();
        rail.focus();
        const o = opts.find((x) => x.dataset.label === label);
        if (o) o.focus();
      } else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && !(e.target && e.target.tagName === "SELECT")) {
        const rows = [...listBox.querySelectorAll(":scope > .row")].filter((n) => !n.hidden);
        const curRow = e.target && e.target.closest && e.target.closest(".row");
        const ri = curRow ? rows.indexOf(curRow) : -1;
        if (e.key === "ArrowUp" && ri === 0 && typeof webStepFromStop === "function" && webStepFromStop(curRow, -1)) {
          e.preventDefault(); e.stopPropagation();
        } else if (e.key === "ArrowDown" && ri === rows.length - 1 && typeof webStepFromStop === "function" && webStepFromStop(curRow, 1)) {
          e.preventDefault(); e.stopPropagation();
        }
      }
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
      el("div", { class: "name", title: "Settings stored under this screen that do not appear in a left-column category: click to show or hide them" },
        `${l.also_words} (${also.length})`));
    const name = head.querySelector(".name");
    const rerender = () => {
      const body = head.parentElement;
      if (!body) return;
      const active = document.activeElement;
      const hadHead = active === head;
      const hadName = active === name;
      const mark = (!hadHead && !hadName) ? focusMark(body) : null;
      body.replaceChildren(...groupRows(g, where));
      foldRows(body);
      const freshHead = body.querySelector(`[data-also="${CSS.escape(alsoId)}"]`);
      if (hadHead && freshHead && typeof focusWebRow === "function") focusWebRow(freshHead);
      else if (hadName && freshHead) {
        const fn = freshHead.querySelector(".name");
        if (fn) fn.focus({ preventScroll: true });
      } else if (mark) {
        focusAgain(body, mark);
      }
    };
    const show = () => {
      const open = xp.screenAlso.has(alsoId);
      head.classList.toggle("folded", !open);
      name.setAttribute("aria-expanded", String(open));
    };
    const setAlsoFolded = (wantFolded) => {
      if (wantFolded) xp.screenAlso.delete(alsoId); else xp.screenAlso.add(alsoId);
      if (typeof saveWebFolds === "function") saveWebFolds();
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
    if (typeof saveWebFolds === "function") saveWebFolds();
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
  if (node.classList && node.classList.contains("kbd-focus")) fresh.classList.add("kbd-focus");
  swapNode(node, fresh);
  return fresh;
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
  if (!view.only && typeof g.count === "number") return g.count;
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
  table.classList.add("sized");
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
    try { if (grip.setPointerCapture) grip.setPointerCapture(e.pointerId); } catch {}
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
/** Navigate bidirectionally between `Rec. Media Settings` and `Image Quality Settings`, keeping `All settings` when started there. */
async function openCrossMenuLink(link) {
  if (!link) return null;
  const stayInAll = view.page === "all" && !view.q;
  if (!stayInAll && !link.md_head) {
    return openSetting(link);
  }
  cmpPickClose();
  if (view.q) xp.lastSearch = view.q;
  webNavPush();
  const wantMenu = link.open_menu && link.open_menu !== curMenu() ? link.open_menu : null;
  if (wantMenu) view.menu = wantMenu;
  const openTab = link.open_tab || link.tab;
  const openGrp = link.open_group || link.group;
  clearSearch();
  if (stayInAll) {
    allTabsClosed.delete(openTab);
    const where = `all:${openTab}`;
    if (!openGroups.has(where)) openGroups.set(where, new Set());
    openGroups.get(where).add(openGrp);
    if (link.md_head) {
      view.selKey = null;
    } else {
      view.selMdKey = null;
      view.selKey = link.open_key || link.key;
      xp.reveal = view.selKey;
    }
    drawSide();
    await drawContent(contentKey());
    if (wantMenu) refresh();
    const tabEl = [...document.querySelectorAll("#content details.all-tab")].find((d) => d.dataset.tab === openTab);
    if (tabEl) {
      tabEl.open = true;
      const grpEl = [...tabEl.querySelectorAll("details.grp")].find((d) => {
        const nm = d.querySelector("summary .gname");
        return (nm && nm.textContent === openGrp) || (d.querySelector("summary")?.textContent || "").includes(openGrp);
      });
      if (grpEl) grpEl.open = true;
    }
  } else {
    const place = menuPlace(openTab);
    view.page = place.page;
    if (place.tab) view.tab = place.tab;
    if (place.page === "tab" && openGrp) view.group = openGrp;
    view.sub = null;
    view.selKey = null;
    const where = place.page === "tab" ? place.tab : place.page;
    if (!openGroups.has(where)) openGroups.set(where, new Set());
    openGroups.get(where).add(openGrp);
    drawSide();
    await drawContent(contentKey());
    if (wantMenu) refresh();
  }
  if (link.md_head) {
    const mdRow = [...document.querySelectorAll("#content .row.custom-md-row")]
      .find((n) => n._customPanel && n._customPanel.label === link.md_head);
    if (mdRow) {
      if (typeof selectWebCustomPanelRow === "function") selectWebCustomPanelRow(mdRow, mdRow._customPanel);
      mdRow.scrollIntoView({ block: "center" });
      xp.reveal = null;
      return mdRow;
    }
    const headRow = [...document.querySelectorAll("#content .row.rowhead")]
      .find((n) => (n.querySelector(".name")?.textContent || "").trim() === link.md_head);
    if (headRow) {
      if (headRow.classList.contains("folded") && headRow._setFolded) headRow._setFolded(false);
      headRow.scrollIntoView({ block: "center" });
      xp.reveal = null;
      return headRow;
    }
  }
  const key = CSS.escape(link.open_key || link.key);
  const at = document.querySelector(`#content [data-key="${key}"]`);
  if (at) {
    const top = at.closest(".grid > *") || at;
    if (top.hidden) unfoldTo(top);
    if (at._row && typeof selectWebDetailRow === "function") selectWebDetailRow(at, at._row);
    at.scrollIntoView({ block: "center" });
  }
  xp.reveal = null;
  return at;
}

/** Open the setting a link names (search, Compare, All edits, My Menu, a page's link, a sub-choice's row): show its
 *  tab and group, unfold it if hidden, select it and scroll it into view. */
async function openSetting(s) {
  cmpPickClose();
  if (view.q) xp.lastSearch = view.q;
  webNavPush();
  const menu = s.open_menu && s.open_menu !== curMenu() ? s.open_menu : null;
  if (menu) view.menu = menu;
  const place = menuPlace(s.open_tab || s.tab);
  view.page = place.page;
  if (place.tab) view.tab = place.tab;
  if (place.page === "tab" && (s.open_group || s.group)) view.group = s.open_group || s.group;
  view.sub = (s.open_sub && place.page === "tab") ? { ...s.open_sub, tab: place.tab } : null;
  clearSearch();
  const where = place.page === "tab" ? place.tab : place.page;
  if (!openGroups.has(where)) openGroups.set(where, new Set());
  openGroups.get(where).add(s.open_group || s.group);
  const shown = s.open_key || s.key;
  view.selKey = shown;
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
  let at = document.querySelector(`#content > .grid > [data-key="${key}"]`) || document.querySelector(`details.grp > .grid > [data-key="${key}"]`);
  if (!at) {
    // as on the camera a sub-choice is no row: its owner's row opens, its details showing it beside the option, marked
    const topRows = [...document.querySelectorAll("#content > .grid > .row"), ...document.querySelectorAll("details.grp > .grid > .row")];
    const owner = topRows.find((n) => n._row && n._row.subs && (n._row.subs.rows || []).some((x) => x.key === shown));
    if (owner) {
      xp.detail.add(owner._row.key);
      view.selKey = owner._row.key;
      if (owner.hidden) unfoldTo(owner);
      redrawRow(owner, owner._row);
      const okey = CSS.escape(owner._row.key);
      const fresh = document.querySelector(`#content > .grid > [data-key="${okey}"]`) || document.querySelector(`details.grp > .grid > [data-key="${okey}"]`);
      if (fresh && fresh._row && typeof selectWebDetailRow === "function") selectWebDetailRow(fresh, fresh._row);
      at = (fresh && fresh.querySelector(`.subs [data-key="${key}"]`)) || fresh;
    }
  }
  if (!at && xp.alsoReg.has(shown)) {
    // a record a screen's also-kept section holds: the section opens, then the row is there to find
    const alsoId = xp.alsoReg.get(shown);
    const head = document.querySelector(`[data-also="${CSS.escape(alsoId)}"]`);
    if (head && !xp.screenAlso.has(alsoId)) head.querySelector(".name").click();
  }
  at = at || document.querySelector(`#content [data-key="${key}"]`);
  const topNode = at && (at.closest("#content > .grid > *, details.grp > .grid > *") || at);
  if (topNode && topNode.hidden) unfoldTo(topNode);
  if (at && at._row && typeof selectWebDetailRow === "function") selectWebDetailRow(at, at._row);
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
      el("td", {}, c.where),
      el("td", {}, c.key ? el("a", {
        href: "#",
        title: c.tab && c.group ? `${c.tab} > ${c.group} — click to open in menu` : "Click to open in menu",
        onclick: (ev) => {
          ev.preventDefault();
          if (Number.isInteger(c.section)) view.target = c.section;
          openSetting({ key: c.key, tab: c.tab, open_tab: c.open_tab || c.tab, group: c.group, open_group: c.open_group || c.group, open_menu: c.open_menu });
        },
      }, c.name) : c.name),
      el("td", {}, sameNumber(c.was)), el("td", { class: "now" }, sameNumber(c.now)),
      el("td", {}, el("button", { class: "small", title: c.revert_words || undefined, onclick: () => (c.key ? act("revert", { target: c.section, key: c.key }) : act("revert_record", { section: c.section, id: c.id })) }, "Revert"))))));
  wireTableGrips(t, "edits", [160, 200, 120, 120, 80]);
  return [head, el("div", { class: "scrollx" }, t)];
}


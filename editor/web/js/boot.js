// --- the toolbar: what does not fit folds into More ---

// the top bar keeps one row: the buttons that do not fit fold into More, the lowest data-fold first (the text size,
// Recent, Samples, Export CSV, Backups, History, Download, Settings, Redo, Open, the camera, then Edit/Compare), so on a phone
// Undo, Read, Write and More stay; the row wraps only when even those do not fit
const bar1 = $("bar1");
function fitBar() {
  const items = [...bar1.querySelectorAll("[data-fold]")];
  const before = items.filter((x) => x.classList.contains("folded")).map((x) => x.id).join();
  bar1.classList.remove("fold", "wrap");
  for (const x of items) x.classList.remove("folded");
  // Batch layout reads before class writes to avoid forced synchronous reflows.
  const shownSet = new Set(items.filter((x) => !x.hidden && getComputedStyle(x).display !== "none"));
  const isShown = (x) => shownSet.has(x);
  loneSeparators(isShown);
  const avail = bar1.clientWidth + 1;
  const totalW = bar1.scrollWidth;
  if (totalW > avail) {
    const can = items.filter(isShown).sort((a, b) => a.dataset.fold - b.dataset.fold);
    const widths = can.map((x) => x.offsetWidth);
    bar1.classList.add("fold");
    if (can.length && widths.every((w) => w > 0)) {
      let excess = totalW - avail;
      for (let i = 0; i < can.length && excess > 0; i++) {
        can[i].classList.add("folded");
        excess -= widths[i];
      }
      loneSeparators(isShown);
      if (bar1.scrollWidth > bar1.clientWidth + 1) {
        for (let i = 0; i < can.length; i++) {
          if (can[i].classList.contains("folded")) continue;
          can[i].classList.add("folded");
          if (bar1.scrollWidth <= bar1.clientWidth + 1) break;
        }
        loneSeparators(isShown);
      }
    } else {
      for (const x of can) {
        x.classList.add("folded");
        loneSeparators(isShown);
        if (bar1.scrollWidth <= bar1.clientWidth + 1) break;
      }
    }
    if (!can.length) bar1.classList.remove("fold");
    if (bar1.scrollWidth > bar1.clientWidth + 1) bar1.classList.add("wrap");
  }
  const after = items.filter((x) => x.classList.contains("folded")).map((x) => x.id).join();
  if (!$("moremenu").hidden && after !== before) openMore(false);
  const a = document.activeElement;
  if (a && bar1.contains(a) && a.closest && a.closest(".folded")) {
    const more = $("b-more");
    if (more && !more.hidden) more.focus({ preventScroll: true });
  }
}

/** The bar fitted once the page has settled: a resize, or a button shown, hidden or relabelled. */
let fitQueued = false;
function queueFit() {
  if (fitQueued) return;
  fitQueued = true;
  requestAnimationFrame(() => { fitQueued = false; fitBar(); });
}

/** A separator with nothing shown on one side of it is not drawn. */
function loneSeparators(isShown = (x) => !x.hidden && getComputedStyle(x).display !== "none") {
  for (const row of [bar1, bar1.querySelector(".right")]) {
    const shown = new Set();
    for (const x of row.children) {
      if (!x.classList.contains("vsep") && !x.classList.contains("folded") && isShown(x)) shown.add(x);
    }
    let last = null;
    const changes = [];
    for (const x of row.children) {
      if (x.classList.contains("vsep")) {
        const want = !last || last.classList.contains("vsep");
        if (x.classList.contains("lone") !== want) changes.push([x, want]);
        if (!want) last = x;
      } else if (shown.has(x)) last = x;
    }
    if (last && last.classList.contains("vsep")) {
      const hit = changes.find(([n]) => n === last);
      if (hit) hit[1] = true;
      else if (!last.classList.contains("lone")) changes.push([last, true]);
    }
    for (const [x, want] of changes) x.classList.toggle("lone", want);
  }
}

/** What More offers: each button folded out of the bar, in the bar's order, as it stands (greyed out where the button
 *  is: one greyed out with a reason, `greyOut`, stays reachable and says it when chosen); Recent as its files, the
 *  text size as its two steps, Edit/Compare as the mode not shown. */
function moreItems() {
  const out = [];
  const off = (b) => b.classList.contains("off");
  for (const x of bar1.querySelectorAll(".folded")) {
    if (x.hidden) continue;
    if (x.id === "mode") {
      const to = view.mode === "compare" ? $("b-edit") : $("b-compare");
      out.push([to.textContent, to.title, () => to.click()]);
    } else if (x.id === "b-file") {
      out.push(["File ⏷", x.title, () => openCmpTriggerMenu($("b-more"), fileMenuItems())]);
    } else if (x.id === "b-view") {
      out.push(["View ⏷", x.title, () => openCmpTriggerMenu($("b-more"), viewMenuItems())]);
    } else if (x.id === "b-recent-box") {
      (state.recent || []).forEach((r, i) => out.push([`Recent: ${r.name}`, "Open a file opened before", () => openRecent(i)]));
    } else if (x.id === "font-scale") {
      out.push(["A− Smaller text", $("b-font-dec").title, () => $("b-font-dec").click(), $("b-font-dec").disabled, off($("b-font-dec"))],
        ["A+ Larger text", $("b-font-inc").title, () => $("b-font-inc").click(), $("b-font-inc").disabled, off($("b-font-inc"))]);
    } else if (x.tagName === "BUTTON") {
      out.push([x.textContent.trim(), x.title, () => x.click(), x.disabled, off(x)]);
    }
  }
  return out;
}

/** More's menu under its button, open until a choice, a tap elsewhere or Escape; the page's polls leave it open. */
function openMore(focus = true) {
  const box = $("moremenu"), btn = $("b-more");
  const items = moreItems();
  if (!items.length) { closeMore(false); return; }
  const at = box.contains(document.activeElement) ? [...box.children].indexOf(document.activeElement) : -1;
  box.replaceChildren(...items.map(([label, title, run, disabled, off]) =>
    el("button", { role: "menuitem", title, disabled, class: off ? "off" : null, "aria-disabled": off ? "true" : null, onclick: () => { closeMore(true); run(); } }, plain(label))));
  box.hidden = false;
  btn.setAttribute("aria-expanded", "true");
  const r = btn.getBoundingClientRect();
  placeAt(box, r.left, r.bottom + 2);
  const enabled = [...box.querySelectorAll("button:not(:disabled)")];
  if (at >= 0 && box.children[at]) box.children[at].focus();
  else if (focus && enabled.length) enabled[0].focus();
  if (typeof syncWebPopupOpenClass === "function") syncWebPopupOpenClass();
}

/** The pop-ups open placed again inside the window once its size changes (a phone turned): More, My Menu and the
 *  compare's picker. (A compare cell's menu closes instead.) */
function placePopups() {
  if (!$("moremenu").hidden) openMore(false);
  if (!$("mymenu").hidden && myMenuAt) placeAt($("mymenu"), myMenuAt.x, myMenuAt.y);
  if (cmp.pick) placeAt(cmp.pick.box, cmp.pick.x, cmp.pick.y);
}

/** More's menu closed; `focusBack`: the focus goes back to its button. */
function closeMore(focusBack) {
  const box = $("moremenu");
  if (box.hidden) return;
  box.hidden = true;
  box.replaceChildren();
  $("b-more").setAttribute("aria-expanded", "false");
  if (focusBack) $("b-more").focus();
  if (typeof syncWebPopupOpenClass === "function") syncWebPopupOpenClass();
}

// --- the keyboard ---

/** Whether the page is in use: shown (not the login), the editor in reach, and no question, Write window or Camera
 *  link report over it. */
function pageInUse() {
  return !!state && !$("app").hidden && !$("app").inert && !away.since;
}

/** Collapse all and Expand all, as the window's: Cmd+Shift+↑ / ↓ on a Mac, Ctrl+Shift+↑ / ↓ elsewhere, in words and as
 *  `aria-keyshortcuts`. */
let onMac = /Mac|iPhone|iPad/.test(navigator.platform || "");
const FOLD_KEYS = onMac ? ["⇧ ⌘ ↑", "⇧ ⌘ ↓"] : ["Ctrl+Shift+↑", "Ctrl+Shift+↓"];
const FOLD_ARIA = onMac ? ["Meta+Shift+ArrowUp", "Meta+Shift+ArrowDown"] : ["Control+Shift+ArrowUp", "Control+Shift+ArrowDown"];

/** A right-click menu, the My Menu pop-up or Compare's value picker open: the fold keys are left to it, as the
 *  window leaves them to its own. */
function popupOpen() {
  const mm = $("mymenu");
  return !!cmpMenuBox || !!cmp.pick || (!mm.hidden && mm.childElementCount > 0) || (typeof activeFuncPicker !== "undefined" && !!activeFuncPicker);
}

/** Collapse all and Expand all over what folds in the view in front (`foldAll`), each saying what it does (`fold`,
 *  `open`) and its keys, in words and as `aria-keyshortcuts`. */
function foldButtons(fold, open) {
  return el("span", { class: "fold-all" },
    el("button", { class: "small", title: `${fold} (${FOLD_KEYS[0]})`, "aria-keyshortcuts": FOLD_ARIA[0], onclick: () => foldAll(true) }, "Collapse all"),
    el("button", { class: "small", title: `${open} (${FOLD_KEYS[1]})`, "aria-keyshortcuts": FOLD_ARIA[1], onclick: () => foldAll(false) }, "Expand all"));
}

/** `foldButtons` over groups of settings: every group `where` says ("of this tab", "of the results", "below"). */
function groupFolds(where) {
  return foldButtons(`Fold every group ${where} and every row of the camera's menu that holds others`, `Open every group ${where} and every row of the camera's menu`);
}

/** Collapse all (`collapse`) or expand all, by the buttons or the keys, as the window's (`fold_all`): in Compare its
 *  tabs and groups (`cmp.folded`, as its Collapse all and Expand all have always done); in Edit every group of the view
 *  in front, whichever it is (a tab, the search results, My Menu's tab: `openGroups`), and the camera's rows that hold
 *  others in them (`xp.rowFolds`); the window draws the
 *  search results and My Menu as lists, with nothing to fold. The
 *  page keeps them as it keeps any fold, while it is open. A control with the keyboard in a group a fold closes gives
 *  it to that group's head. False where nothing folds, so the browser keeps the keys there. */
function foldAll(collapse) {
  if (view.mode === "compare") {
    if (cmp.records || !cmp.last || !cmp.last.rows) return false;
    // the row with the keyboard: if the fold takes it out of sight, its tab's heading takes the keyboard
    const a = document.activeElement;
    const holder = a && a.closest && $("content").contains(a) ? a.closest("tr[data-key]") : null;
    const held = holder && cmp.last.rows.find((r) => r.key === holder.dataset.key);
    if (collapse) for (const r of cmp.last.rows) for (const k of foldKeys(r)) cmp.folded.add(k);
    else cmp.folded.clear();
    redrawCompare();
    if (held && !$("content").contains(document.activeElement)) {
      const head = [...$("content").querySelectorAll(".cmp-fold")].find((h) => h.dataset.fold === foldKeys(held)[0]);
      if (head) head.focus({ preventScroll: true });
    }
    return true;
  }
  // the Memories page: every group folded or open; a row with the keyboard that a fold hides gives it to its heading
  if (pageName() === "memories") {
    const heads = $("content").querySelectorAll("tr.mem-head");
    if (!heads.length) return false;
    const a = document.activeElement;
    const row = a && a.closest ? a.closest("tr") : null;
    for (const h of heads) {
      if (collapse) memView.closed.add(h.dataset.fold); else memView.closed.delete(h.dataset.fold);
      h._show();
    }
    if (row && row.hidden) {
      let p = row.previousElementSibling;
      while (p && !p.classList.contains("mem-head")) p = p.previousElementSibling;
      if (p) p.querySelector(".mem-fold").focus({ preventScroll: true });
    }
    return true;
  }
  // the record map: every record's bytes folded, or those of the records listed shown (the editor sends them)
  if (pageName() === "records") {
    const big = (xp.rm.rows || []).filter((r) => r.big);
    if (!big.length) return false;
    if (collapse) xp.rm.open.clear(); else for (const r of big) xp.rm.open.add(r.id);
    redraw();
    return true;
  }
  const allTabs = [...$("content").querySelectorAll("details.all-tab[data-tab]")];
  const groups = [...$("content").querySelectorAll("details.grp")].filter((d) => d._where !== undefined);
  if (!allTabs.length && !groups.length) {
    const subHeads = [...$("content").querySelectorAll(".rowhead[data-fold], .rowownfold[data-fold]")];
    if (!subHeads.length) return false;
    for (const h of subHeads) {
      const k = h.dataset.fold;
      if (collapse) xp.rowFolds.add(k); else xp.rowFolds.delete(k);
      if (h._show) h._show();
    }
    foldRows($("content").querySelector(".grid"));
    if (typeof saveWebFolds === "function") saveWebFolds();
    return true;
  }
  for (const d of allTabs) {
    if (collapse) allTabsClosed.add(d.dataset.tab); else allTabsClosed.delete(d.dataset.tab);
    d.open = !collapse;
  }
  for (const d of groups) {
    if (!openGroups.has(d._where)) openGroups.set(d._where, new Set());
    const open = openGroups.get(d._where);
    if (collapse) open.delete(d.dataset.group); else open.add(d.dataset.group);
    d.open = !collapse;
    // every heading and screen also-kept sub-folder of its layout, its rows made or not yet (a group's rows are made when it is first opened)
    let alsoChanged = false;
    for (const l of (d._group && d._group.layout) || []) {
      if ("head" in l) {
        const k = rowFoldKey(d._where, d._group.name, l);
        if (collapse) xp.rowFolds.add(k); else xp.rowFolds.delete(k);
      } else if (l.fold_id) {
        const fk = JSON.stringify([d._where, d._group.name, l.fold_id]);
        if (collapse) xp.rowFolds.add(fk); else xp.rowFolds.delete(fk);
      } else if ("screen" in l) {
        const scrId = JSON.stringify([d._where, d._group.name, l.screen]);
        const hadScr = xp.screenOpen.has(scrId);
        if (collapse) xp.screenOpen.delete(scrId); else xp.screenOpen.add(scrId);
        if (hadScr !== xp.screenOpen.has(scrId)) alsoChanged = true;
        if ((l.also || []).length) {
          const alsoId = JSON.stringify([d._where, d._group.name, l.screen, "also"]);
          const had = xp.screenAlso.has(alsoId);
          if (collapse) xp.screenAlso.delete(alsoId); else xp.screenAlso.add(alsoId);
          if (had !== xp.screenAlso.has(alsoId)) alsoChanged = true;
        }
      }
    }
    if (alsoChanged && d._body && d._body.childElementCount) {
      d._body.replaceChildren(...groupRows(d._group, d._where));
    }
  }
  for (const h of $("content").querySelectorAll(".rowhead[data-fold], .rowownfold[data-fold]")) if (h._show) h._show();
  for (const d of groups) if (d._body) foldRows(d._body);
  // Collapse all closes the rows' own details too, those of every row the groups hold, drawn or not; Expand all opens
  // none: a row's details are one setting's own (its help, its proof), as the window shows one setting's at a time
  if (collapse) {
    for (const d of groups) for (const r of (d._group && d._group.rows) || []) xp.detail.delete(r.key);
    for (const row of $("content").querySelectorAll(".row")) if (row._show && row.dataset.key) row._show(xp.detail.has(row.dataset.key));
  }
  // the keyboard where it can still be seen: a group or tab closed over it gives it to that section's head
  const a = document.activeElement;
  const shutTab = a && a.closest && a.closest("details.all-tab");
  if (shutTab && !shutTab.open && !shutTab.firstChild.contains(a)) { shutTab.firstChild.focus(); return true; }
  const shut = a && a.closest && a.closest("details.grp");
  if (shut && !shut.open && !shut.firstChild.contains(a)) shut.firstChild.focus();
  if (typeof saveWebFolds === "function") saveWebFolds();
  return true;
}

/** One-shot expand or collapse of every tab, group, menu heading, screen, and secondary list across the entire file. */
function foldEntireFile(collapse, syncServer = true) {
  xp.foldMode = collapse ? "all-closed" : "all-open";
  if (xp.foldSeeded) xp.foldSeeded.clear();
  openGroups.clear();
  allTabsClosed.clear();
  xp.rowFolds.clear();
  xp.screenOpen.clear();
  xp.screenAlso.clear();
  if (collapse) {
    const tabs = (state && (state.tabs || (state.tab_info || []).map((t) => t.name))) || [];
    for (const t of tabs) allTabsClosed.add(t);
    if (typeof cmp !== "undefined" && cmp.last && cmp.last.rows) {
      for (const r of cmp.last.rows) for (const k of foldKeys(r)) cmp.folded.add(k);
    }
    if (typeof memView !== "undefined" && memView.rows) {
      for (const r of memView.rows) memView.closed.add(`${r.tab} > ${r.group}`);
    }
    if (xp.rm && xp.rm.open) xp.rm.open.clear();
    if (xp.detail) xp.detail.clear();
  } else {
    if (typeof cmp !== "undefined" && cmp.folded) cmp.folded.clear();
    if (typeof memView !== "undefined" && memView.closed) memView.closed.clear();
  }
  if (typeof saveWebFolds === "function") saveWebFolds();
  if (drawn) {
    if (view.mode === "compare" && typeof redrawCompare === "function") redrawCompare();
    else if (typeof redraw === "function") redraw();
  }
  if (syncServer) {
    act("fold_entire_file", { collapse }, null, { done: () => {} });
  }
}

/** Apply the server's effective open-fold policy for the active file/camera without overwriting saved `remember` state. */
function applyWebOpenPolicy(s) {
  if (!s) return;
  xp.foldScope = s.fold_scope || null;
  xp.lastEffectiveOpen = s.effective_menu_open || "remember";
  if (!s.file) {
    xp.foldMode = "normal";
    if (xp.foldSeeded) xp.foldSeeded.clear();
    openGroups.clear();
    allTabsClosed.clear();
    xp.rowFolds.clear();
    xp.screenOpen.clear();
    xp.screenAlso.clear();
    return;
  }
  if (xp.lastEffectiveOpen === "expanded") {
    foldEntireFile(false, false);
  } else if (xp.lastEffectiveOpen === "collapsed") {
    foldEntireFile(true, false);
  } else {
    if (typeof restoreWebFolds === "function") restoreWebFolds(xp.foldScope);
    if (xp.foldSeeded) xp.foldSeeded.clear();
    if (drawn) {
      if (view.mode === "compare" && typeof redrawCompare === "function") redrawCompare();
      else if (typeof redraw === "function") redraw();
    }
  }
}

/** A text field with the caret in it (`a`, the focused element): a box to type in, not a tick box, a radio button or a
 *  slider, which leave the shortcuts to the page as any other control does. */
function textBox(a) {
  if (!a) return false;
  if (a.tagName === "TEXTAREA" || a.isContentEditable) return true;
  const type = (a.getAttribute && a.getAttribute("type")) || a.type || "text";
  return a.tagName === "INPUT" && !["checkbox", "radio", "range", "button", "submit", "reset", "color", "file"].includes(type.toLowerCase());
}

function openBarMenuTrigger(btnId, itemsFn) {
  const btn = $(btnId);
  const shown = btn && !btn.hidden && !btn.classList.contains("folded") && btn.offsetParent !== null && !(btn.closest && btn.closest("[hidden]"));
  if (shown) {
    openCmpTriggerMenu(btn, itemsFn());
    return true;
  }
  const more = $("b-more");
  if (more && !more.hidden && more.offsetParent !== null) {
    openCmpTriggerMenu(more, itemsFn());
    return true;
  }
  return false;
}

/** The shortcuts, unless a text field has the keyboard (save/find/open/settings still work inside text fields). */
function shortcut(e) {
  const a = document.activeElement;
  const inText = textBox(a);
  if (e.key === "F10" && !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && pageInUse() && !dialogs.length) {
    const top = $("top");
    if (top && a && top.contains(a)) {
      if (a.blur) a.blur();
      if (typeof webRestoreWorkspaceFocus === "function") webRestoreWorkspaceFocus();
    } else if (typeof webFocusToolbarBar === "function") {
      webFocusToolbarBar("bar1", true);
    }
    e.preventDefault();
    return true;
  }
  if (!inText && pageInUse() && !dialogs.length && e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
    if (e.code === "Digit1") { const b = $("b-edit"); if (b) { b.click(); e.preventDefault(); return true; } }
    if (e.code === "Digit2") { const b = $("b-compare"); if (b) { b.click(); e.preventDefault(); return true; } }
  }
  const menuMod = onMac
    ? (e.ctrlKey && e.altKey && !e.metaKey && !e.shiftKey)
    : (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && !inText);
  if (menuMod && pageInUse() && !dialogs.length) {
    if (e.code === "KeyF" && view.mode !== "compare" && openBarMenuTrigger("b-file", fileMenuItems)) {
      e.preventDefault();
      return true;
    }
    if (e.code === "KeyV" && openBarMenuTrigger("b-view", viewMenuItems)) {
      e.preventDefault();
      return true;
    }
    if (view.mode === "compare" && !$("bar-compare").hidden) {
      const cmpMenus = {
        KeyC: ["b-cmp-menu", cmpTopMenuItems],
        KeyE: ["b-menu-base", cmpBaseMenuItems],
        KeyA: ["b-menu-a", () => cmpSlotMenuItems("a")],
        KeyB: ["b-menu-b", () => cmpSlotMenuItems("b")],
      };
      const entry = cmpMenus[e.code];
      if (entry) {
        const b = $(entry[0]);
        if (b && !b.hidden && !(b.closest && b.closest("[hidden]")) && b.offsetParent !== null) {
          openCmpTriggerMenu(b, entry[1]());
          e.preventDefault();
          return true;
        }
      }
    }
  }
  if (e.key === "F3" && !e.ctrlKey && !e.metaKey && !e.altKey && !inText && pageInUse() && !dialogs.length && view.mode === "edit" && typeof stepWebEdit === "function") {
    e.preventDefault();
    stepWebEdit(e.shiftKey ? -1 : 1);
    return true;
  }
  if (!(e.ctrlKey || e.metaKey)) return false;
  const k = e.key.toLowerCase();
  const isSaveKey = k === "s" || e.code === "KeyS";
  if (e.altKey) {
    if (isSaveKey && !e.shiftKey && pageInUse()) {
      const ftpActive = view.mode === "edit" && state.ftp && (view.page === "ftp" || !state.file);
      if (ftpActive && typeof askFtpDownload === "function") askFtpDownload(state.ftp.name);
      else if (view.mode === "compare") cmpSaveAll();
      else if (state.file) downloadFile("a");
      else return false;
      e.preventDefault();
      return true;
    }
    if (!e.shiftKey && pageInUse() && !dialogs.length && e.code === "KeyR") {
      const b = $("b-read");
      if (b) { b.click(); e.preventDefault(); return true; }
    }
    if (!e.shiftKey && pageInUse() && !dialogs.length && e.code === "KeyW") {
      const b = $("b-send");
      if (b) { b.click(); e.preventDefault(); return true; }
    }
    return false;
  }
  if (e.code === "KeyK" && !e.shiftKey && !e.altKey && pageInUse()) {
    toggleWindow("connect", a);
    e.preventDefault();
    return true;
  }
  if (k === "f" && !e.shiftKey && pageInUse() && !dialogs.length) {
    const inp = view.mode === "compare" ? $("cmp-q") : $("search");
    if (inp && !inp.hidden) { inp.focus(); if (inp.select) inp.select(); e.preventDefault(); return true; }
  }
  if (k === "o" && !e.shiftKey && pageInUse() && !dialogs.length) {
    const opener = $("f-open");
    if (opener) { opener.click(); e.preventDefault(); return true; }
  }
  if (e.key === "," && !e.shiftKey && pageInUse()) {
    toggleWindow("settings");
    e.preventDefault();
    return true;
  }
  if (isSaveKey && pageInUse()) {
    const ftpActive = view.mode === "edit" && state.ftp && (view.page === "ftp" || !state.file);
    const cmpB = state.compare && state.compare.b;
    const canA = cmpCanSave(state.file);
    const canB = cmpCanSave(cmpB);
    if (ftpActive && typeof askFtpDownload === "function") {
      askFtpDownload(state.ftp.name);
    } else if (view.mode === "compare") {
      if (!e.shiftKey && canA && canB) cmpSaveAll();
      else if (e.shiftKey) {
        const focusedSlot = (typeof cmp !== "undefined" && Array.isArray(cmp.cols) && Number.isInteger(cmp.col) && cmp.cols[cmp.col]) ? cmp.cols[cmp.col][0] : null;
        if (focusedSlot === "a" && cmpCanSaveAs(state.file)) downloadFile("a");
        else if (focusedSlot === "b" && cmpCanSaveAs(cmpB)) downloadFile("b");
        else if (cmpCanSaveAs(state.file)) downloadFile("a");
        else if (cmpCanSaveAs(cmpB)) downloadFile("b");
        else saysWhy($("b-download"));
      } else if (canB && cmpCanSaveAs(cmpB)) downloadFile("b");
      else if (!state.file && cmpCanSaveAs(cmpB)) downloadFile("b");
      else if (cmpCanSaveAs(state.file)) downloadFile("a");
      else if (cmpCanSaveAs(cmpB)) downloadFile("b");
      else saysWhy($("b-download"));
    } else if (state.file) {
      if (cmpCanSaveAs(state.file)) downloadFile("a");
      else saysWhy($("b-download"));
    } else return false;
    e.preventDefault();
    return true;
  }
  if (inText) return false;
  // Edit-mode navigation history: Cmd/Ctrl+[ and Cmd/Ctrl+]
  if (view.mode === "edit" && !e.shiftKey && (e.key === "[" || e.key === "]") && pageInUse() && !dialogs.length && typeof webNavStep === "function") {
    if (webNavStep(e.key === "[" ? -1 : 1)) { e.preventDefault(); return true; }
  }
  // Collapse all / Expand all (`foldAll`), as the window takes them: Cmd+Shift on a Mac, Ctrl+Shift elsewhere, never
  // with Alt (refused above); a list with the keyboard keeps its arrows, an open menu or the picker the keys
  if (e.shiftKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
    if (onMac ? !e.metaKey || e.ctrlKey : !e.ctrlKey || e.metaKey) return false;
    if ((a && a.tagName === "SELECT") || popupOpen()) return false;
    if (!foldAll(e.key === "ArrowUp")) return false;
  } else if (k === "=" || k === "+") setFontScale(getFontScale() + 0.1);
  else if (k === "-" || k === "_") setFontScale(getFontScale() - 0.1);
  else if (k === "0") setFontScale(1.0);
  else if ((k === "z" || (k === "y" && !e.shiftKey)) && pageInUse()) {
    // `act` is async: a failure inside it ends its promise too, so the count always comes down again
    undoKeys += 1;
    act(k === "z" && !e.shiftKey ? "undo" : "redo").finally(() => { undoKeys -= 1; });
  } else if (k === "u" && !e.shiftKey && pageInUse() && view.mode === "compare" && state.compare && state.compare.b) {
    act("swap_ab");
  } else return false;
  e.preventDefault();
  return true;
}

/** Tab stays strictly within the frontmost open `#windows section:not([hidden])` (or top dialog). */
function keepTabInWindow(e) {
  const winStack = $("windows");
  const frontSec = winStack && [...winStack.children].find((n) => n.tagName === "SECTION" && !n.hidden);
  const top = dialogs[dialogs.length - 1];
  const box = (top && top.modal && top.box) || frontSec || (top && top.box);
  if (!box) return;
  const all = [...box.querySelectorAll(FOCUSABLE)].filter((x) => !x.hidden && (!x.getClientRects || x.getClientRects().length > 0));
  if (!all.length) { e.preventDefault(); return; }
  const i = all.indexOf(document.activeElement);
  if (e.shiftKey && i <= 0) { e.preventDefault(); all[all.length - 1].focus(); }
  else if (!e.shiftKey && (i === all.length - 1 || i < 0)) { e.preventDefault(); all[0].focus(); }
}

// --- the controls of the frame, wired once ---

/** A file input: the file chosen handed to `use`, and the input emptied, so the same file can be chosen again. */
function onFile(id, use) {
  $(id).addEventListener("change", () => {
    const f = $(id).files[0];
    $(id).value = "";
    if (f) use(f);
  });
}

$("login-form").addEventListener("submit", (e) => {
  e.preventDefault();
  code = $("code").value.trim();
  if (code) {
    session.forget();
    connect();
  }
});

// the toolbar
$("b-edit").addEventListener("click", () => { if (!saysWhy($("b-edit"))) cmpSetMode("edit"); });
$("b-compare").addEventListener("click", () => cmpSetMode("compare"));
$("b-file").addEventListener("click", () => openCmpTriggerMenu($("b-file"), fileMenuItems()));
$("b-view").addEventListener("click", () => openCmpTriggerMenu($("b-view"), viewMenuItems()));
$("b-open").addEventListener("click", () => $("f-open").click());
$("b-cmp-menu").addEventListener("click", () => openCmpTriggerMenu($("b-cmp-menu"), cmpTopMenuItems()));
$("b-menu-base").addEventListener("click", () => openCmpTriggerMenu($("b-menu-base"), cmpBaseMenuItems()));
$("b-menu-a").addEventListener("click", () => openCmpTriggerMenu($("b-menu-a"), cmpSlotMenuItems("a")));
$("b-menu-b").addEventListener("click", () => openCmpTriggerMenu($("b-menu-b"), cmpSlotMenuItems("b")));
onFile("f-open", (f) => openMaybeFtpFile(f, (file) => replaceAct("open", {}, file, "Open a settings file", opening(file.name), "Open anyway")));
$("b-download").addEventListener("click", () => { if (!saysWhy($("b-download"))) downloadFile(!state.file && view.mode === "compare" && state.compare && state.compare.b ? "b" : "a"); });
$("b-recent").addEventListener("change", () => {
  const sel = $("b-recent");
  const i = sel.value === "" ? -1 : Number(sel.value);
  sel.value = "";
  if (i >= 0) openRecent(i);
});
const dialogTrigger = (btn) => (btn && !btn.hidden && !btn.classList.contains("folded") && !(btn.closest && btn.closest(".in-file-menu")) && btn.offsetParent !== null) ? btn : document.activeElement;
$("b-samples").addEventListener("click", () => {
  if (state && (state.samples || []).length > 1) {
    if (onWelcomePage()) {
      closeWindow("samples");
      xp.welcomeSamples = !xp.welcomeSamples;
      maybeDraw();
    } else {
      toggleWindow("samples", dialogTrigger($("b-samples")));
    }
  } else {
    replaceAct("sample", {}, null, "Explore a sample", opening("the sample"), "Open the sample");
  }
});
$("b-csv").addEventListener("click", () => downloadAnswer("csv", { target: view.target, q: view.q, only: view.only }, "settings.csv"));
$("b-backups").addEventListener("click", () => toggleWindow("backups", dialogTrigger($("b-backups"))));
// a button greyed out says why when pressed (`greyOut`), Write's among them
$("b-undo").addEventListener("click", () => { if (!saysWhy($("b-undo"))) act("undo"); });
$("b-redo").addEventListener("click", () => { if (!saysWhy($("b-redo"))) act("redo"); });
$("b-history").addEventListener("click", () => { if (!saysWhy($("b-history"))) toggleWindow("history", dialogTrigger($("b-history"))); });
$("b-camera").addEventListener("click", () => openWindow("connect", dialogTrigger($("b-camera"))));
$("b-read").addEventListener("click", () => { if (!saysWhy($("b-read"))) replaceAct("read", {}, null, "Read from camera", reading, "Read anyway"); });
$("b-send").addEventListener("click", () => { if (!saysWhy($("b-send"))) openSend("a", dialogTrigger($("b-send"))); });
$("b-more").addEventListener("click", () => { if ($("moremenu").hidden) openMore(true); else closeMore(true); });
menuKeys($("moremenu"), closeMore);
$("b-settings").addEventListener("click", () => toggleWindow("settings", dialogTrigger($("b-settings"))));
$("b-font-dec").addEventListener("click", () => { if (!saysWhy($("b-font-dec"))) setFontScale(getFontScale() - 0.1); });
$("b-font-inc").addEventListener("click", () => { if (!saysWhy($("b-font-inc"))) setFontScale(getFontScale() + 0.1); });
new ResizeObserver(queueFit).observe($("top"));
new MutationObserver(queueFit).observe(bar1, { subtree: true, attributes: true, attributeFilter: ["hidden"], childList: true, characterData: true });

// the Editing row
$("search").addEventListener("input", () => {
  clearTimeout(searchTimer);
  $("b-clear").hidden = !$("search").value;
  searchTimer = setTimeout(() => {
    view.q = $("search").value.trim();
    hits = null;
    drawSide();
    maybeDraw();
  }, 300);
});
// clearing the search box shows every row again; on the Memories page it also drops the words the page was opened
// with, so the page is drawn anew
$("b-clear").addEventListener("click", () => {
  if (view.page === "memories" && memView.q) {
    memView.q = "";
    drawn = null;
  }
  xp.lastSearch = "";
  clearSearch();
  drawSide();
  maybeDraw();
});
$("only").addEventListener("change", () => {
  view.only = $("only").checked;
  drawSide();
  maybeDraw();
});

// the Compare bar
onFile("f-open-a", (f) => replaceAct("open", {}, f, "Open a settings file", opening(`${f.name} as file A`), "Open anyway"));
onFile("f-open-b", (f) => replaceActFor("b", "open_b", {}, f, "Open file B", opening(`${f.name} as file B`), "Open anyway"));
onFile("f-open-base", (f) => act("open_base", {}, f));
$("b-swap").addEventListener("click", () => { if (!saysWhy($("b-swap"))) act("swap_ab"); });
$("b-save-all-cmp").addEventListener("click", () => { cmpSaveAll(); });
$("b-csv-cmp").addEventListener("click", () => {
  if (saysWhy($("b-csv-cmp"))) return;
  const csv = cmpCsvPayload();
  downloadAnswer("csv", csv.body, csv.name);
});
$("cmp-q").addEventListener("input", () => {
  clearTimeout(cmpSearchTimer);
  cmpSearchTimer = setTimeout(() => { cmp.q = $("cmp-q").value.trim(); maybeDraw(); }, 300);
});
for (const [id, filterMode] of [["cmp-f-all", "all"], ["cmp-f-diff", "diff"], ["cmp-f-same", "same"]]) {
  const b = $(id);
  if (b) {
    b.addEventListener("click", () => {
      cmp.filter = filterMode;
      cmp.kept = null;
      if (state) drawCompareBar(state, state.file);
      if (typeof drawSide === "function") drawSide();
      maybeDraw();
    });
  }
}
$("cmp-raw").addEventListener("change", () => { cmp.raw = $("cmp-raw").checked; maybeDraw(); });
$("cmp-records").addEventListener("change", () => { cmp.records = $("cmp-records").checked; render(); });
$("cmp-map").addEventListener("pointerdown", (e) => { e.preventDefault(); $("cmp-map").setPointerCapture(e.pointerId); cmpMapAt(e); });
$("cmp-map").addEventListener("pointermove", (e) => { if ($("cmp-map").hasPointerCapture(e.pointerId)) cmpMapAt(e); });

// the editor-closed notice, the Menu strip (a phone) and the status bar, which a phone cuts to one line: a tap shows
// all of it, the open file's name first
$("b-retry").addEventListener("click", () => {
  $("offline-why").textContent = "Trying again…";
  refresh();
});
$("side").addEventListener("scroll", stripEdges, { passive: true });
$("statusbar").addEventListener("click", () => {
  if (matchMedia("(max-width: 760px)").matches) $("statusbar").classList.toggle("open");
});
// the status bar's version opens Settings on its About tab, and leaves the status bar as it was
$("foot-version").addEventListener("click", (e) => {
  e.stopPropagation();
  openSettings(SETTINGS_ABOUT);
});
$("foot-link").addEventListener("click", async (e) => {
  e.stopPropagation();
  if (state && state.has_last_report) {
    try { await api("open_last_report"); await refresh(); } catch (_) { openWindow("connect"); }
  } else {
    openWindow("connect");
  }
});

// how the focus is reached (`focusOrigin`): the last key or tap before it moved. A tap or a click elsewhere also ends
// keyboard use (Safari focuses no clicked button, so the focus would stay on a list reached with the keys), and a key
// that moves within a control (an arrow on a list clicked open) starts it; Enter and the text keys do not, so a phone's
// Go still lets go of a number box tapped into
const NAVIGATION_KEYS = new Set(["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End", "PageUp", "PageDown", " ", "Enter", "Tab", "F6", "F10"]);
document.addEventListener("keydown", (e) => {
  focusOrigin.last = "key";
  if (NAVIGATION_KEYS.has(e.key)) focusOrigin.keys = true;
}, true);
document.addEventListener("pointerdown", () => {
  focusOrigin.last = "pointer";
  focusOrigin.keys = false;
}, true);
document.addEventListener("focusin", () => { focusOrigin.keys = focusOrigin.last === "key"; }, true);

// the keyboard: Compare's keys first; Escape closes the My Menu pop-up, else the window on top; Tab stays in the
// window on top; then the shortcuts
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    if (!$("moremenu").hidden) { e.preventDefault(); if (e.stopPropagation) e.stopPropagation(); closeMore(true); return; }
    if (!$("mymenu").hidden) { e.preventDefault(); if (e.stopPropagation) e.stopPropagation(); hideMyMenu(true); return; }
    if (typeof activeMainTilePicker !== "undefined" && activeMainTilePicker) { e.preventDefault(); if (e.stopPropagation) e.stopPropagation(); closeMainTilePicker(); return; }
    if (typeof activeFuncPicker !== "undefined" && activeFuncPicker) { e.preventDefault(); if (e.stopPropagation) e.stopPropagation(); closeFuncPicker(true); return; }
    if (typeof cmpMenuBox !== "undefined" && cmpMenuBox) { e.preventDefault(); if (e.stopPropagation) e.stopPropagation(); cmpHideMenu(true); return; }
    if (typeof cmp !== "undefined" && cmp.pick) { e.preventDefault(); if (e.stopPropagation) e.stopPropagation(); cmpPickClose(); return; }
    const top = dialogs[dialogs.length - 1];
    if (top && top.close) {
      e.preventDefault();
      if (e.stopPropagation) e.stopPropagation();
      top.close();
      return;
    }
  }
  if (cmpKey(e) || e.defaultPrevented) return;
  if (e.key === "Escape") {
    if (onWelcomePage() && xp.welcomeSamples && !textBox(document.activeElement)) {
      e.preventDefault();
      xp.welcomeSamples = false;
      maybeDraw();
      const expBtn = document.querySelector('.welcome [data-ctl="welcome-samples"]');
      if (expBtn) expBtn.focus({ preventScroll: true });
    } else if (view.mode === "edit" && view.page === "tab" && view.sub && !textBox(document.activeElement)) {
      e.preventDefault();
      exitSubView(view.sub.owner_key || null);
    } else if (view.mode === "compare" && (cmp.q || document.activeElement === $("cmp-q"))) {
      e.preventDefault();
      const wasIn = document.activeElement === $("cmp-q");
      cmp.q = "";
      if ($("cmp-q")) { $("cmp-q").value = ""; $("cmp-q").blur(); }
      maybeDraw();
      if (wasIn && typeof webRestoreWorkspaceFocus === "function") webRestoreWorkspaceFocus();
    } else if (view.mode === "edit" && (view.q || $("search").value || document.activeElement === $("search"))) {
      e.preventDefault();
      const wasIn = document.activeElement === $("search");
      xp.lastSearch = "";
      clearSearch();
      if ($("search")) $("search").blur();
      drawSide();
      maybeDraw();
      if (wasIn && typeof webRestoreWorkspaceFocus === "function") webRestoreWorkspaceFocus();
    } else if (typeof webPaneArrowKey === "function") {
      webPaneArrowKey(e);
    }
  } else if (e.key === "Tab") {
    const winStack = $("windows");
    const hasOpenWin = dialogs.length > 0 || !!(winStack && [...winStack.children].some((n) => n.tagName === "SECTION" && !n.hidden));
    if (hasOpenWin) keepTabInWindow(e);
    else if (typeof webPaneTabKey === "function" && webPaneTabKey(e)) return;
  }
  else if (!shortcut(e) && typeof webPaneArrowKey === "function") webPaneArrowKey(e);
});

// a tap or a click elsewhere closes the menus and the picker floating over the page
document.addEventListener("pointerdown", (e) => {
  const t = e.target;
  if (!t || typeof t.closest !== "function") return;
  // (not a press on the column header the menu was opened from, which closes it itself)
  if (cmpMenuBox && !cmpMenuBox.contains(t) && !(cmpMenuFrom && cmpMenuFrom.classList && (cmpMenuFrom.classList.contains("cmp-head") || cmpMenuFrom.classList.contains("cmp-slot-btn")) && cmpMenuFrom.contains(t))) cmpHideMenu();
  // the compare's picker too, unless the click is on its own cell (which closes it itself) or in a menu/popup opened from it
  if (cmp.pick && !t.closest(".cmp-picker, td.cmp-v.take, td.cmp-val.take, td.mem-td.take, #ask, .func-picker, #mymenu") && !(cmpMenuBox && cmpMenuBox.contains(t))) cmpPickClose();
  if (!$("mymenu").contains(t)) hideMyMenu(false);
  if (!$("moremenu").contains(t) && !$("b-more").contains(t)) closeMore(false);
}, true);
// a compare cell's menu closes when the page scrolls under it (not when the menu itself scrolls) or the window is
// resized; the change map, the toolbar and the Menu strip follow the window's size
document.addEventListener("scroll", (e) => {
  if (cmpMenuBox && !cmpMenuBox.contains(e.target)) cmpHideMenu();
  if (typeof view !== "undefined" && view.mode === "compare" && !cmp.records) cmpPlaceMap();
}, { capture: true, passive: true });
window.addEventListener("resize", () => {
  cmpHideMenu();
  cmpPlaceMap();
  queueFit();
  stripEdges();
  placePopups();
  if (typeof syncGridHead === "function") syncGridHead();
});

// a file dropped on the page: opened with no file open, else compared as file B (the window's drop)
document.addEventListener("dragover", (e) => { if (e.dataTransfer && [...e.dataTransfer.types].includes("Files")) e.preventDefault(); });
document.addEventListener("drop", (e) => {
  if (!e.dataTransfer || !e.dataTransfer.files.length) return;
  e.preventDefault();
  if (!$("app").hidden && state) cmpDrop([...e.dataTransfer.files]);
});

document.addEventListener("visibilitychange", () => { if (!document.hidden && !$("app").hidden) refresh(); });

function shouldWarnBeforeUnload() {
  return pageInUse() && ((state.total_edits ?? state.edits) > 0);
}
window.addEventListener("beforeunload", (e) => {
  if (shouldWarnBeforeUnload()) {
    e.preventDefault();
    e.returnValue = "";
  }
});

// --- start ---

wireCmpOverflowPop(document);
wireSideSplit();
wireGroupsSplit();
wireDetailSplit();
wireGridHead();
setPageTheme(pageTheme());
if (typeof applyPageHighlight === "function") applyPageHighlight();
if (window.matchMedia) {
  const mq = window.matchMedia("(prefers-color-scheme: light)");
  const onMq = () => { if (typeof applyPageHighlight === "function") applyPageHighlight(); };
  if (mq.addEventListener) mq.addEventListener("change", onMq);
  else if (mq.addListener) mq.addListener(onMq);
}
setPageFont(pageFont());
setPageDensity(pageDensity());
setFontScale(getFontScale());
$("b-edit").title = `Edit the open file (${fmtKey("⌥ 1", "Alt+1")})`;
$("b-compare").title = `Compare file A with file B (and a base file) side by side (${fmtKey("⌥ 2", "Alt+2")})`;
$("b-file").title = `File menu: open, FTP, recent, samples, save/download, export CSV, backups, history, revert, close (${fmtKey("⌃ ⌥ F", "Alt+F")})`;
$("b-view").title = `View menu: expand or collapse menus and quick display options (${fmtKey("⌃ ⌥ V", "Alt+V")})`;
$("b-open").title = `Open a settings file the camera saved to a card (${fmtKey("⌘ O", "Ctrl+O")})`;
$("b-download").title = `Save / download the open file with its edits (${fmtKey("⌘ S", "Ctrl+S")})`;
$("b-undo").title = `Undo the last edit (${fmtKey("⌘ Z", "Ctrl+Z")})`;
$("b-redo").title = `Redo (${fmtKey("⇧ ⌘ Z", "Ctrl+Shift+Z")})`;
$("b-camera").title = `Click to open Connect to the camera (${fmtKey("⌘ K", "Ctrl+K")})`;
$("b-read").title = `Read the camera's current settings over USB or the network (${fmtKey("⌥ ⌘ R", "Ctrl+Alt+R")})`;
$("b-send").title = `Write this file to the camera after an acceptance check. The camera's settings are read and kept first; the camera restarts (${fmtKey("⌥ ⌘ W", "Ctrl+Alt+W")})`;
$("b-settings").title = `Camera definitions, camera link program, startup and recent files (${fmtKey("⌘ ,", "Ctrl+,")})`;
$("b-font-dec").title = `Smaller text (${fmtKey("⌘ −", "Ctrl+−")})`;
$("b-font-inc").title = `Larger text (${fmtKey("⌘ +", "Ctrl++")})`;
$("search").title = `Search settings, menu groups, or option values (${fmtKey("⌘ F", "Ctrl+F")})`;
$("cmp-q").title = `Search settings, menu groups, or option values (${fmtKey("⌘ F", "Ctrl+F")})`;
$("b-cmp-menu").title = `Compare actions: swap files, export CSV, backups, close all (${fmtKey("⌃ ⌥ C", "Alt+C")})`;
$("b-menu-base").title = `Base file: read-only three-way baseline (${fmtKey("⌃ ⌥ E", "Alt+E")})`;
$("b-menu-a").title = `File A actions: open, read from camera, download, write to camera, history, revert, close (${fmtKey("⌃ ⌥ A", "Alt+A")})`;
$("b-menu-b").title = `File B actions: open, read from camera, download, write to camera, revert, close (${fmtKey("⌃ ⌥ B", "Alt+B")})`;
$("b-swap").title = `Swap File A and File B in place (${fmtKey("⌘ U", "Ctrl+U")}; keeps unsaved edits on both files)`;
$("b-save-all-cmp").title = `Save / download both edited files A and B (${fmtKey("⌥ ⌘ S", "Ctrl+Alt+S")})`;
$("login-where").textContent = WEB_SETTINGS;
// a link with the code after # fills it in; the code is then taken out of the address
const fromLink = /[#&]code=([A-Za-z0-9-]+)/.exec(location.hash);
if (fromLink) history.replaceState(null, "", location.pathname + location.search);
session.load();
code = fromLink ? fromLink[1] : session.token ? null : store.get("code");
if (fromLink) session.forget();
if (code || session.token) connect(); else showLogin("");

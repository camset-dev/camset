// --- Compare ---

// The Compare mode, as the window's: file A beside file B and a base file, any of their sets as
// columns (the first is the baseline), the rows that differ highlighted, arrows and menus that put a
// value into file A, the three-way tags and merge, a difference cursor and the change map. The
// columns, filters, folds and cursor are the page's own; every copy is an edit of the open file.

const emptySlotTip = () => (state && state.empty_slot_tip) || "Not set up on the camera yet. The settings file stores placeholder values in this slot, but the camera ignores it until you save to it once.";

let cmpIncludePerBody = false;

let cmpWatcher = null;      // what watches which rows are on screen, for the change map's frame
const cmpSeen = new Set();  // the rows on screen, by index

/** Row filter ("all" | "diff" | "same"): `cmp.filter`, else window default. */
function cmpFilter() {
  if (cmp.filter === "all" || cmp.filter === "diff" || cmp.filter === "same") return cmp.filter;
  return state && state.compare && state.compare.only_diff_default ? "diff" : "all";
}
function cmpRaw() {
  return cmp.raw ?? !!(state && state.compare && state.compare.show_raw);
}

/** What the compare asks the editor for: the page's columns, search, entry of the Menu column, camera menu (the set
 *  edited opens on its own: `target`) and filters. */
function cmpBody() {
  return { cols: cmp.cols || [], q: cmp.q, entry: cmp.entry, target: view.target, diff_filter: cmpFilter(), raw: cmpRaw(), three: cmp.three, keep: cmp.kept };
}

/** A copy from Compare's rows: in a camera's menu a row holds the record for that menu, so the copy names the entry its
 *  row was shown in (and, as every request, the menu: `placed`). */
function cmpWhere(body) {
  return { ...body, entry: cmp.entry };
}

/** The compare drawn from the editor's answer: the cursor kept on a row still shown; back from Edit ("← Back to
 *  Compare"), the row the setting was opened from opened, under the cursor and in view; the picker open kept on its
 *  cell, showing the setting as it is now (after a change, a Revert or an undo). */
function drawCompareAnswer(j) {
  cmp.last = j;
  if (j && Array.isArray(j.rows)) {
    j._rowIndex = new Map(j.rows.map((r, idx) => [r.key, idx]));
  }
  // the entry the editor showed: the one asked for while the Menu column lists it, else All settings
  if (typeof j.entry === "string") cmp.entry = j.entry;
  if (cmp.cursor !== null && cmp.cursor >= j.rows.length) cmp.cursor = null;
  if (cmp.goKey !== null) {
    const i = j._rowIndex && j._rowIndex.has(cmp.goKey) ? j._rowIndex.get(cmp.goKey) : -1;
    cmp.goKey = null;
    if (i >= 0) {
      const r = j.rows[i];
      for (const k of foldKeys(r)) cmp.folded.delete(k);
      const sk = subFoldKey(r);
      if (sk) cmp.folded.delete(sk);
      cmp.cursor = i;
      requestAnimationFrame(() => cmpJump(i));
    }
  }
  if (cmp.pick) cmpPickRefresh();
  return drawCompare();
}

/** The Compare mode's part of the frame (called first in render): the mode switch, which bar shows,
 *  the page's columns kept in step with the open files, and the Compare bar. */
function cmpRender(s, f) {
  const on = view.mode === "compare";
  $("app").classList.toggle("compare", on);
  // the record map has no Menu column, as the window's
  $("app").classList.toggle("cmp-records", on && cmp.records);
  $("bar-compare").hidden = !on;
  $("b-edit").classList.toggle("on", !on);
  $("b-edit").setAttribute("aria-pressed", String(!on));
  $("b-compare").classList.toggle("on", on);
  $("b-compare").setAttribute("aria-pressed", String(on));
  cmpSync(s);
  if (on) view.page = cmp.records ? "compare_records" : "compare";
  else if (view.page === "compare" || view.page === "compare_records") view.page = "main";
  if (!on) { if (typeof drawTopMenus === "function") drawTopMenus(); return; }
  drawCompareBar(s, f);
  if (typeof drawTopMenus === "function") drawTopMenus();
  if (!f && !(s.compare && s.compare.b)) cmpMap(null);
  cmpPlaceMap();
}

/** The page's columns follow the files as the window's do: file B opened (from this page, the window
 *  or another page) starts "A against B" in the set the page edits, the base first when one is open
 *  (`open_compare`); a base opened becomes the baseline (`open_base`); a file closed, or a set no
 *  longer shown, takes its columns with it (`prune_cols`). */
function cmpSync(s) {
  const c = s.compare || { b: null, base: null, cols: [] };
  const fid = (f) => (f ? `${f.opened ?? ""}:${f.name}` : null);
  const files = { a: fid(s.file), b: fid(c.b), base: fid(c.base) };
  const was = cmp.files, t = view.target;
  const swapped = was && files.a && files.b && files.a === was.b && files.b === was.a;
  if (cmp.cols === null || !was) {
    cmp.cols = (c.cols || []).map((x) => x.slice());
  } else if (swapped) {
    cmp.cursor = null;
  } else if (files.b && files.b !== was.b) {
    cmp.cols = [];
    if (files.base) cmp.cols.push(["base", t]);
    if (files.a) cmp.cols.push(["a", t]);
    cmp.cols.push(["b", t]);
    cmp.filter = null;
    cmp.cursor = null;
  } else if (files.base && files.base !== was.base) {
    const sec = cmp.cols.length ? cmp.cols[0][1] : t;
    cmp.cols = [["base", sec], ...cmp.cols.filter(([src]) => src !== "base")];
    if (files.a && !cmp.cols.some(([src]) => src === "a")) cmp.cols.push(["a", sec]);
    if (files.b && !cmp.cols.some(([src]) => src === "b")) cmp.cols.push(["b", sec]);
    cmp.filter = null;
    cmp.records = false;
    cmp.cursor = null;
  }
  if (was && was.base && !files.base) cmp.three = "all";
  cmp.files = files;
  // the sets a column can show: every memory set the open file has (`all_column_sets`), else `column_sets`
  const sets = new Set(s.all_column_sets || s.column_sets || s.targets.map(([i]) => i));
  const modes = new Set((s.menus || []).map((m) => m.name));
  cmp.cols = cmp.cols.filter(([src, sec, mode]) =>
    (src === "base" ? !!files.base : src === "b" ? !!files.b : !!s.file) && sets.has(sec) && (!mode || modes.has(mode)));
}

/** Edit or Compare, as the two buttons at the window's top left; Edit comes back to the page it left. */
function cmpSetMode(mode) {
  if (!state || view.mode === mode) return;
  if (mode === "edit" && !state.file && state.compare && state.compare.b) return;
  cmpHideMenu();
  cmpPickClose();
  if (mode === "compare") {
    cmp.back = { page: view.page, q: view.q };
    clearSearch();
    view.mode = "compare";
  } else {
    view.mode = "edit";
    const b = cmp.back || { page: "main", q: "" };
    view.page = b.page;
    if (b.q) {
      view.q = b.q;
      $("search").value = b.q;
      $("b-clear").hidden = false;
    }
    cmp.back = null;
  }
  render();
}

async function closeCompareSlot(src) {
  const f = src === "b" ? (state && state.compare && state.compare.b) : (state && state.file);
  if (!f) return;
  const label = src === "b" ? "file B" : "file A";
  const n = f.changes || 0;
  if (n && !(await ask(`Close ${label}`, `Closing ${label} discards its ${unsavedNoun(n, f)}. Download it first to keep them.`, `Close ${label}`))) return;
  await act(src === "b" ? "close_b" : "close_a", { discard: true });
}

async function closeAllCompare() {
  const s = state || {};
  const c = s.compare || {};
  const total = (s.total_edits ?? s.edits) || 0;
  const onlyA = !!(s.file && !(c.b || c.base));
  if (total) {
    const ok = onlyA
      ? await ask("Close file", `Closing ${s.file.name} discards its ${unsavedNoun(total, s.file)}. Use Save / Download first to keep them.`, "Close file")
      : await ask("Close all files", `Closing all open files discards ${total} unsaved edit(s).`, "Close all files");
    if (!ok) return;
  }
  if (s.file || c.b || c.base) await act("close_all", { discard: true });
  if (state && state.ftp) await act("ftp_close");
}

function readFromCameraB() {
  replaceActFor("b", "read_b", {}, null, "Read camera into file B", (n, f) => `Reading the camera replaces file B and its ${unsavedNoun(n, f)} in the editor.`, "Read anyway");
}

function cmpCsvPayload() {
  return {
    body: { target: view.target, compare: true, cols: cmp.cols, diff_filter: cmpFilter(), raw: cmpRaw(), q: cmp.q, entry: cmp.entry },
    name: "compare.csv",
  };
}

async function cmpSaveAll() {
  if (state && state.file) await downloadFile("a");
  if (state && state.compare && state.compare.b) await downloadFile("b");
}

function cmpTopMenuItems() {
  const s = state || {};
  const c = s.compare || {};
  const items = [];
  if (cmpCanSave(s.file) && cmpCanSave(c.b)) {
    items.push(["Save All (download A & B)", "Download both edited files A and B", cmpSaveAll, { key: fmtKey("⌥ ⌘ S", "Ctrl+Alt+S") }]);
  }
  if (s.file && c.b) items.push(["Swap A ↔ B", "Swap file A and file B in place (keeps edits on both)", () => act("swap_ab"), { key: fmtKey("⌘ U", "Ctrl+U") }]);
  else if (!s.file && c.b) items.push(["Move B to File A (for Edit)", "Move File B into File A so you can edit it in Edit mode", () => act("swap_ab")]);
  if ((cmp.cols || []).length >= 2) {
    const csv = cmpCsvPayload();
    items.push(["Export CSV…", "Download the comparison as a spreadsheet", () => downloadAnswer("csv", csv.body, csv.name)]);
  }
  items.push(["📂 Backups…", "Open a backup saved earlier", (from) => toggleWindow("backups", from)]);
  if (s.file || c.b || c.base) {
    items.push("-", ["Close all files", "Close A, B, and Base", closeAllCompare]);
  }
  return items;
}

function cmpBaseMenuItems() {
  const s = state || {};
  const c = s.compare || {};
  const recent = (s.recent || []).slice(0, 8);
  const items = [
    ["Open…", "Choose a baseline settings file from disk", () => $("f-open-base").click()],
  ];
  if (c.b && recent.length) {
    items.push("-", "Recent:");
    recent.forEach((r, i) => items.push([r.name, r.path || "Open as Base", () => openRecentFor(i, "base")]));
  }
  if (c.base) items.push("-", ["Close Base", "Close the base file (return to two-way compare)", () => act("close_base")]);
  return items;
}

function cmpSlotMenuItems(src) {
  const s = state || {};
  const c = s.compare || {};
  const f = src === "b" ? c.b : s.file;
  const label = src === "b" ? "B" : "A";
  const recent = (s.recent || []).slice(0, 8);
  const items = [
    ["Open…", `Choose file ${label} from disk`, () => $(src === "b" ? "f-open-b" : "f-open-a").click()],
    [src === "b" ? "⬇ Read from camera" : "⬇ Read from camera", `Read the camera's current settings into file ${label}`,
      () => (src === "b" ? readFromCameraB() : replaceAct("read", {}, null, "Read from camera", reading, "Read anyway"))],
  ];
  if (recent.length) {
    items.push("-", "Recent:");
    recent.forEach((r, i) => items.push([r.name, r.path || `Open as ${label}`, () => openRecentFor(i, src)]));
  }
  if (f) {
    if (cmpCanSaveAs(f) || !f.send_blocked) {
      items.push("-");
      if (cmpCanSaveAs(f)) items.push([`Download ${label}`, `Download file ${label} with its edits`, () => downloadFile(src)]);
      if (!f.send_blocked) items.push(["⬆ Write to camera…", `Write file ${label} to the camera after an acceptance check`, (from) => openSend(src, from)]);
    }
    if (s.history || (f.changes && f.editable)) {
      items.push("-");
      if (s.history) items.push(["🕓 Edit history…", "Open session edit history across A and B", (from) => toggleWindow("history", from)]);
      if (f.changes && f.editable) items.push([`↩ Revert all edits (${f.changes})`, `Revert all unsaved edits in file ${label}`, () => act("revert_all", { src })]);
    }
    items.push("-", [`Close ${label}`, `Close file ${label}`, () => closeCompareSlot(src)]);
  }
  return items;
}

function openCmpTriggerMenu(btn, items) {
  if (cmpMenuBox && cmpMenuFrom === btn) { cmpHideMenu(true); return; }
  const r = btn.getBoundingClientRect();
  cmpShowMenu(r.left, r.bottom + 2, items, false, btn);
}

/** Open an O(N) side-by-side `From` | `Copy into` popover for 3+ columns (or direct 1-click menu for 2 columns).
 *  `cols`: `[{ id, name, editable, raw }]`; `onCopy(fromCol, toColsArray, scopeMode)`. */
function openCopyPairMenu(btn, cols, onCopy, opts = {}) {
  if (cmpMenuBox && cmpMenuFrom === btn) { cmpHideMenu(true); return; }
  if (!Array.isArray(cols) || cols.length < 2) return;
  if (cols.length <= 2 && !opts.extraBottomItems) {
    const items = [];
    for (let fi = 0; fi < cols.length; fi++) {
      for (let ti = 0; ti < cols.length; ti++) {
        if (fi === ti || !cols[ti].editable) continue;
        const lbl = (opts.pairLabel && opts.pairLabel(cols[fi], cols[ti], "shown")) || `${cols[fi].name} → ${cols[ti].name}`;
        items.push([lbl, null, () => onCopy(cols[fi], [cols[ti]], "shown")]);
      }
    }
    if (items.length) openCmpTriggerMenu(btn, items);
    return;
  }
  cmpHideMenu();
  const hasTarget = (fi) => cols.some((c, ti) => ti !== fi && c.editable);
  let fromIdx = 0;
  if (!hasTarget(fromIdx)) {
    const v = cols.findIndex((_, i) => hasTarget(i));
    if (v >= 0) fromIdx = v;
  }
  let scopeMode = opts.defaultScope || "shown";
  const box = el("div", { class: "cmp-menu copy-split-menu", role: "menu" });
  const render = (focusTargetCol = null) => {
    const children = [];
    if (Array.isArray(opts.scopes) && opts.scopes.length >= 2) {
      children.push(el("div", { class: "copy-split-scope cmp-tools" },
        el("span", { class: "small weak" }, "Scope:"),
        ...opts.scopes.map((sc) => el("button", {
          type: "button",
          class: "small sel" + (scopeMode === sc.id ? " on" : ""),
          "aria-pressed": String(scopeMode === sc.id),
          title: sc.tip || undefined,
          onclick: (ev) => { ev.stopPropagation(); scopeMode = sc.id; render(); },
        }, sc.label))));
    }
    const fromList = el("div", { class: "copy-split-list", "data-split-col": "from" });
    cols.forEach((c, fi) => {
      const active = fi === fromIdx;
      const b = el("button", {
        type: "button",
        role: "menuitemradio",
        class: active ? "on" : null,
        "aria-checked": String(active),
        disabled: !hasTarget(fi),
        onclick: (ev) => { ev.stopPropagation(); fromIdx = fi; render("from"); },
      }, el("span", { class: "menu-lbl" }, `${active ? "●" : "○"} ${c.name}`));
      fromList.append(b);
    });
    const toList = el("div", { class: "copy-split-list", "data-split-col": "to" });
    const targets = cols.filter((c, ti) => ti !== fromIdx && c.editable);
    for (const t of targets) {
      const lbl = (opts.pairLabel && opts.pairLabel(cols[fromIdx], t, scopeMode)) || `→ ${t.name}`;
      toList.append(el("button", {
        type: "button",
        role: "menuitem",
        onclick: () => { cmpHideMenu(true); onCopy(cols[fromIdx], [t], scopeMode); },
      }, el("span", { class: "menu-lbl" }, lbl)));
    }
    if (targets.length >= 2) {
      toList.append(el("hr"));
      toList.append(el("button", {
        type: "button",
        role: "menuitem",
        title: `Copy from ${cols[fromIdx].name} into all ${targets.length} editable destinations shown`,
        onclick: () => { cmpHideMenu(true); onCopy(cols[fromIdx], targets, scopeMode); },
      }, el("span", { class: "menu-lbl strong" }, `→ All other shown (${targets.length})`)));
    }
    children.push(el("div", { class: "copy-split-cols" },
      el("div", { class: "copy-split-col" }, el("div", { class: "small weak strong" }, "From"), fromList),
      el("div", { class: "copy-split-sep" }),
      el("div", { class: "copy-split-col" }, el("div", { class: "small weak strong" }, "Copy into"), toList)));
    if (typeof opts.extraFooter === "function") {
      const extra = opts.extraFooter(() => render());
      if (extra) children.push(extra);
    }
    box.replaceChildren(...children);
    if (focusTargetCol === "from") {
      const fb = fromList.querySelector('button[aria-checked="true"]') || fromList.querySelector("button:not(:disabled)");
      if (fb) fb.focus({ preventScroll: true });
    } else if (focusTargetCol === "to") {
      const tb = toList.querySelector("button:not(:disabled)");
      if (tb) tb.focus({ preventScroll: true });
    }
  };
  render();
  box.addEventListener("keydown", (e) => {
    const active = document.activeElement;
    const inFrom = active && active.closest && active.closest('[data-split-col="from"]');
    const inTo = active && active.closest && active.closest('[data-split-col="to"]');
    if (e.key === "Escape" || e.key === "Tab") {
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); }
      cmpHideMenu(true);
      return;
    }
    if (e.key === "ArrowRight" && inFrom) {
      e.preventDefault(); e.stopPropagation();
      const tb = box.querySelector('[data-split-col="to"] button:not(:disabled)');
      if (tb) tb.focus({ preventScroll: false });
      return;
    }
    if (e.key === "ArrowLeft" && inTo) {
      e.preventDefault(); e.stopPropagation();
      const fb = box.querySelector('[data-split-col="from"] button[aria-checked="true"]')
        || box.querySelector('[data-split-col="from"] button:not(:disabled)');
      if (fb) fb.focus({ preventScroll: false });
      return;
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Home" || e.key === "End") {
      const colBox = inFrom || inTo || box;
      const btns = [...colBox.querySelectorAll("button:not(:disabled)")];
      if (!btns.length) return;
      e.preventDefault(); e.stopPropagation();
      const idx = btns.indexOf(active);
      const next = e.key === "Home" ? 0
        : e.key === "End" ? btns.length - 1
        : e.key === "ArrowDown" ? (idx < 0 ? 0 : (idx + 1) % btns.length)
        : (idx <= 0 ? btns.length - 1 : idx - 1);
      btns[next].focus({ preventScroll: false });
      if (btns[next].scrollIntoView) btns[next].scrollIntoView({ block: "nearest" });
    }
  });
  document.body.append(box);
  const r = btn.getBoundingClientRect();
  placeAt(box, r.left, r.bottom + 2);
  const firstTo = box.querySelector('[data-split-col="to"] button:not(:disabled)') || box.querySelector("button:not(:disabled)");
  if (firstTo) firstTo.focus({ preventScroll: true });
  cmpMenuBox = box;
  cmpMenuAt = Date.now();
  cmpMenuFrom = btn;
  if (btn.getAttribute && btn.getAttribute("aria-haspopup") === "menu") btn.setAttribute("aria-expanded", "true");
  syncWebPopupOpenClass();
}

function drawCompareBar(s, f) {
  const c = s.compare || { b: null, base: null };
  const bar = $("bar-compare");
  const canSaveA = cmpCanSave(f);
  const canSaveB = cmpCanSave(c.b);
  const slotSig = (x) => x && [x.name, x.model, x.model_words, x.camera_name, x.saved, x.badge, x.changes, x.source, cmpCanSave(x), cmpCanSaveAs(x), x.edit_anyway, x.edit_draft, x.draft_editing, x.unlock];
  const key = JSON.stringify([slotSig(f), slotSig(c.b), slotSig(c.base), c.video_note, c.firmware_note]);
  if (bar.dataset.key !== key) {
    bar.dataset.key = key;
    const none = () => el("span", { class: "weak" }, "none");
    // a badge and its Describe for support… name their file to a screen reader, as A, B and the base each have one
    const who = { a: "file A", b: "file B", base: "the base file" };
    const peers = { a: [c.b, c.base], b: [f, c.base], base: [f, c.b] };
    const slotLabel = (x, src) => {
      if (!x) return "";
      const peer = (peers[src] || []).find((p) => p && p.name === x.name);
      return editFileLabel(x, peer);
    };
    const badge = (b, src) => (!b ? [] : [firmwareBadge(b, who[src]), b.describe_support ? describeButton(src, who[src]) : null]);
    const file = (x, src) => {
      if (!x) return [none()];
      const lbl = slotLabel(x, src);
      const tag = fileModelTag(x);
      const tip = `${tag || x.model || ""}${x.saved ? " · saved " + x.saved : ""}${x.source === "disk" ? "\nSony .DAT files do not store a camera serial number" : ""}`.trim();
      return [
        el("strong", { class: "cmp-src-" + src, title: tip }, lbl),
        tag ? el("span", { class: "small weak", title: tip }, tag) : null,
        x.changes ? el("span", { class: "cmp-dirty", title: `${x.changes} unsaved edit(s)` }, `(${x.changes})`) : null,
        (src === "a" || src === "b") && cmpCanSave(x)
          ? el("button", { class: "small", "data-ctl": `cmp-save-${src}`, title: `Save / download file ${src.toUpperCase()} with its edits`, onclick: () => downloadFile(src) }, `Save ${src.toUpperCase()}`)
          : null,
        ...badge(x.badge, src),
        x.edit_anyway ? editAnywayButton(src, x) : null,
        x.edit_draft ? editDraftButton(src, x) : (x.draft_editing ? draftEditingBadge() : null),
      ];
    };
    refill($("cmp-a"), ...file(f, "a").filter(Boolean));
    refill($("cmp-b"), ...file(c.b, "b").filter(Boolean));
    refill($("cmp-base"), ...file(c.base, "base").filter(Boolean));
    for (const e of bar.querySelectorAll(".cmp-base")) e.hidden = !(c.b || c.base);
    const letters = !(c.b || c.base) ? [] : [
      c.base ? el("span", { class: "cmp-src-base" }, `Base = ${slotLabel(c.base, "base")}`) : null,
      f ? el("span", { class: "cmp-src-a" }, `A = ${slotLabel(f, "a")}`) : null,
      c.b ? el("span", { class: "cmp-src-b" }, `B = ${slotLabel(c.b, "b")}`) : null,
      // file B or the base from another firmware of this camera: the window's line, in normal-size text
      c.firmware_note ? el("strong", { class: "warn" }, plain(`⚠ ${c.firmware_note}`)) : null,
      c.video_note ? el("span", { class: "small warn" }, c.video_note) : null].filter(Boolean);
    $("cmp-letters").replaceChildren(...letters);
    $("cmp-letters").hidden = !letters.length;
  }
  const swapBtn = $("b-swap");
  if (swapBtn) {
    swapBtn.hidden = !c.b;
    const moveOnly = !f && !!c.b;
    setText(swapBtn, plain(moveOnly ? "Move B → A" : "⇄ Swap A ↔ B"));
    swapBtn.title = moveOnly
      ? "Move File B into File A so you can edit it in Edit mode"
      : `Swap File A and File B in place (${fmtKey("⌘ U", "Ctrl+U")}; keeps unsaved edits on both files)`;
    greyOut(swapBtn, !c.b ? (f ? "Open both file A and file B to swap them." : "Open file B in Compare to swap or move it to file A.") : "");
  }
  $("b-save-all-cmp").hidden = !(canSaveA && canSaveB);
  greyOut($("b-csv-cmp"), !(f || c.b) ? "Open a file first: there is nothing to export yet."
    : (cmp.cols || []).length < 2 ? "Pick at least two columns first: the export is the comparison as shown." : "");
  const curFilter = cmpFilter();
  for (const [id, mode] of [["cmp-f-all", "all"], ["cmp-f-diff", "diff"], ["cmp-f-same", "same"]]) {
    const b = $(id);
    if (!b) continue;
    const on = mode === curFilter;
    b.classList.toggle("on", on);
    b.setAttribute("aria-pressed", String(on));
  }
  $("cmp-raw").checked = cmpRaw();
  // the record map for mapping work: Expert record pages only, as the Menu's
  const expert = !!(s.prefs && s.prefs.expert);
  const recPages = expOpt(s.prefs, "expert_record_pages");
  if (!recPages && cmp.records) { cmp.records = false; if (view.page === "compare_records") view.page = "compare"; }
  $("cmp-records").checked = cmp.records;
  const recBox = $("cmp-records").closest("label");
  if (recBox) recBox.hidden = !recPages;
  // the raw numbers switch stays accessible regardless of Expert mode
  const rawBox = $("cmp-raw").closest("label");
  if (rawBox) rawBox.hidden = false;
}

/** Normalize a column entry (2/3-tuple or `{ src, section, mode }`) to a canonical tuple. */
function cmpColTuple(c) {
  if (Array.isArray(c)) return c[2] ? [c[0], c[1], c[2]] : [c[0], c[1]];
  return c.mode ? [c.src, c.section, c.mode] : [c.src, c.section];
}

/** Whether two columns reference the same `(src, section, mode)`. */
function cmpColEq(a, b) {
  const ta = cmpColTuple(a), tb = cmpColTuple(b);
  return ta[0] === tb[0] && ta[1] === tb[1] && (ta[2] || null) === (tb[2] || null);
}

/** Move column `i` by `delta` (-1 left, +1 right) and keep header focus tracking aligned. */
function cmpReorder(i, delta) {
  cmpMoveCol(i, i + delta);
}

/** Dragged column index during header drag-and-drop reordering. */
let cmpDragFrom = null;

/** Move column `from` to `to` (drag-and-drop or step reorder) and keep header focus aligned. */
function cmpMoveCol(from, to) {
  if (!cmp.cols || from === to || from < 0 || to < 0 || from >= cmp.cols.length || to >= cmp.cols.length) return;
  const next = cmp.cols.slice();
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  cmp.cols = next;
  cmp.cursor = null;
  if (cmp.head) {
    cmp.head = { col: moved[2] ? `${moved[0]}:${moved[1]}:${moved[2]}` : `${moved[0]}:${moved[1]}`, i: to };
  }
  maybeDraw();
}

/** Section tooltip text, appending `(section N)` only when Expert technical details are enabled. */
function cmpSecTip(sec, longName) {
  return expOpt(state && state.prefs, "expert_tech_details") ? `${longName} (section ${sec})` : longName;
}

function cmpModeMenus(j) {
  return Array.isArray(j && j.modes) ? j.modes : ((state && state.menus) || []).map((m) => m.name);
}

function cmpDefaultLiveMenu(j) {
  const menus = cmpModeMenus(j);
  if (menus.length < 2) return null;
  const cur = curMenu();
  if (cur && menus.includes(cur)) return cur;
  return menus[0] || null;
}

function cmpModeGroups(j, allSecs, perModeLive = true) {
  const hasLive = allSecs.some(([s]) => s === 0);
  const menus = cmpModeMenus(j);
  const hasGroups = Array.isArray(j.section_groups) && j.section_groups.length > 0;
  const usePerMode = hasLive && perModeLive && menus.length >= 2;
  if (hasGroups) {
    if (usePerMode && j.standalone_live === false) {
      return {
        standaloneLive: false,
        groups: j.section_groups.map((g) => ({
          mode: g.mode ?? null,
          liveMenu: g.live_menu || null,
          sections: g.sections || [],
        })),
      };
    }
    if (!usePerMode) {
      const groups = j.section_groups
        .map((g) => ({ mode: g.mode ?? null, liveMenu: null, sections: g.sections || [] }))
        .filter((g) => g.sections.length > 0);
      return { standaloneLive: hasLive, groups };
    }
  }
  const raw = hasGroups
    ? j.section_groups.map((g) => ({ mode: g.mode ?? null, liveMenu: g.live_menu || null, sections: g.sections || [] }))
    : (allSecs.filter(([s]) => s !== 0).length
      ? [{ mode: null, liveMenu: null, sections: allSecs.filter(([s]) => s !== 0).map(([s, short]) => [s, short]) }]
      : []);
  if (!usePerMode) {
    return { standaloneLive: hasLive, groups: raw.filter((g) => g.sections.length > 0).map((g) => ({ ...g, liveMenu: null })) };
  }
  const used = new Set(raw.map((g) => g.liveMenu).filter(Boolean));
  const groups = raw.map((g) => {
    if (g.liveMenu || !g.mode) return g;
    const m = menus.find((name) => !used.has(name) && (name.toLowerCase() === g.mode.toLowerCase() || g.mode.toLowerCase().startsWith(name.toLowerCase())));
    if (m) { used.add(m); return { ...g, liveMenu: m }; }
    return g;
  });
  const unclaimed = menus.filter((m) => !used.has(m)).map((m) => ({ mode: m, liveMenu: m, sections: [] }));
  const merged = [];
  for (const m of menus) {
    const match = groups.find((g) => g.liveMenu === m) || unclaimed.find((g) => g.liveMenu === m);
    if (match) merged.push(match);
  }
  for (const g of groups) {
    if (!g.liveMenu) merged.push(g);
  }
  return { standaloneLive: false, groups: merged };
}

function cmpOpenSources(j) {
  const c = (state && state.compare) || {};
  const f = (state && state.file) || null;
  const jf = (j && j.files) || null;
  const hasBase = jf ? !!jf.base : !!c.base;
  const hasA = jf ? !!jf.a : !!f;
  const hasB = jf ? !!jf.b : !!c.b;
  const out = [];
  if (hasBase) out.push("base");
  if (hasA) out.push("a");
  if (hasB) out.push("b");
  return out;
}

function cmpSrcRank(src) {
  return src === "base" ? 0 : src === "a" ? 1 : 2;
}

function cmpAvailableScopes(openSources) {
  const hasBase = openSources.includes("base");
  const hasA = openSources.includes("a");
  const hasB = openSources.includes("b");
  const out = [];
  if (hasA) out.push(["a", "A", ["a"]]);
  if (hasB) out.push(["b", "B", ["b"]]);
  if (hasA && hasB) out.push(["ab", "A ↔ B", ["a", "b"]]);
  if (hasBase && hasA) out.push(["base_a", "Base ↔ A", ["base", "a"]]);
  if (hasBase && hasB) out.push(["base_b", "Base ↔ B", ["base", "b"]]);
  if (hasBase && hasA && hasB) out.push(["base_ab", "Base ↔ A ↔ B", ["base", "a", "b"]]);
  return out;
}

function cmpEffectiveScope(j) {
  const open = cmpOpenSources(j);
  if (open.length <= 1) return { id: "auto", sources: open };
  const scopes = cmpAvailableScopes(open);
  const found = scopes.find(([id]) => id === cmp.scope);
  if (found) return { id: found[0], sources: found[2] };
  for (const want of ["base_ab", "ab", "base_a", "base_b"]) {
    const m = scopes.find(([id]) => id === want);
    if (m) return { id: m[0], sources: m[2] };
  }
  return { id: "auto", sources: open };
}

function cmpCanonicalSlots(j, allSecs, perModeLive = true) {
  const { standaloneLive, groups } = cmpModeGroups(j, allSecs, perModeLive);
  const out = [];
  if (standaloneLive && allSecs.some(([s]) => s === 0)) out.push([0, null]);
  for (const g of groups) {
    if (g.liveMenu) out.push([0, g.liveMenu]);
    for (const [sec] of g.sections) out.push([sec, null]);
  }
  return out;
}

function cmpSectionEffectiveMenu(j, sec) {
  if (!sec || sec <= 0) return null;
  const allSecs = (j && (j.all_sections || j.sections)) || [];
  const { groups } = cmpModeGroups(j, allSecs, true);
  for (const g of groups) {
    if (g.liveMenu && g.sections.some(([s]) => s === sec)) return g.liveMenu;
  }
  return null;
}

function cmpOrderCols(j, rawCols, pairBySlot = true, perModeLive = true) {
  const open = new Set(cmpOpenSources(j));
  const allSecs = (j && (j.all_sections || j.sections)) || [];
  const hasModeLive = rawCols.some((c) => {
    const t = cmpColTuple(c);
    return t[1] === 0 && !!t[2];
  });
  const defMenu = cmpDefaultLiveMenu(j);
  const hasCrossModeMem = !!defMenu && rawCols.some((c) => {
    const t = cmpColTuple(c);
    const em = t[1] > 0 ? cmpSectionEffectiveMenu(j, t[1]) : null;
    return em && em !== defMenu;
  });
  const unpinnedMenu = (hasModeLive || hasCrossModeMem) ? defMenu : null;
  const dedup = [];
  const seen = new Set();
  for (const c of rawCols) {
    const t = cmpColTuple(c);
    if (!open.has(t[0])) continue;
    const mode = (t[1] === 0 && !t[2] && unpinnedMenu) ? unpinnedMenu : (t[2] || null);
    const id = `${t[0]}:${t[1]}:${mode || ""}`;
    if (seen.has(id)) continue;
    seen.add(id);
    dedup.push(mode ? [t[0], t[1], mode] : [t[0], t[1]]);
  }
  const order = cmpCanonicalSlots(j, allSecs, perModeLive);
  const rank = (t) => {
    const mode = t[2] || null;
    const idx = order.findIndex(([s, m]) => s === t[1] && (m || null) === mode);
    if (idx >= 0) return idx;
    const bySec = order.findIndex(([s]) => s === t[1]);
    return bySec >= 0 ? bySec : order.length + t[1];
  };
  dedup.sort((a, b) => {
    const sa = rank(a), sb = rank(b);
    const fa = cmpSrcRank(a[0]), fb = cmpSrcRank(b[0]);
    return pairBySlot ? (sa - sb || fa - fb) : (fa - fb || sa - sb);
  });
  return dedup.slice(0, 64);
}

function cmpExpandSlots(j, sources, slots, pairBySlot = true, perModeLive = true) {
  const raw = [];
  for (const src of sources) {
    for (const [sec, mode] of slots) {
      raw.push(mode ? [src, sec, mode] : [src, sec]);
    }
  }
  return cmpOrderCols(j, raw, pairBySlot, perModeLive);
}

function cmpAllModesAndMemoriesCols(j, primary, allSecs) {
  const sources = Array.isArray(primary) ? primary : [primary];
  const slots = cmpCanonicalSlots(j, allSecs, true);
  return cmpExpandSlots(j, sources, slots, cmp.pairBySlot, true);
}

function cmpResolveSavedPreset(j, preset) {
  if (!preset || !Array.isArray(preset.cols)) return [];
  const open = new Set(cmpOpenSources(j));
  const menus = cmpModeMenus(j);
  const out = [];
  const seen = new Set();
  for (const sc of preset.cols) {
    const src = sc.src;
    const sec = Number(sc.section);
    const mode = sc.mode || null;
    if (!open.has(src) || !Number.isInteger(sec) || sec < 0) continue;
    if (mode && menus.length && !menus.includes(mode)) continue;
    const id = `${src}:${sec}:${mode || ""}`;
    if (seen.has(id)) continue;
    seen.add(id);
    out.push(mode ? [src, sec, mode] : [src, sec]);
  }
  return out;
}

function cmpColEffectiveMenu(col) {
  const t = cmpColTuple(col);
  if (t[2]) return t[2];
  const sec = t[1];
  if (sec > 0 && state && Array.isArray(state.memory_modes) && Array.isArray(state.menus)) {
    const hit = state.memory_modes.find(([, secs]) => Array.isArray(secs) && secs.includes(sec));
    const memMode = hit ? hit[0] : null;
    if (memMode) {
      const menuObj = state.menus.find((m) => Array.isArray(m.modes) && m.modes.includes(memMode));
      if (menuObj && menuObj.name) return menuObj.name;
    }
  }
  return null;
}

function cmpApplyCols(next) {
  cmp.cols = next;
  cmp.cursor = null;
  if (next.length > 0 && !next.some((c) => !!cmpColTuple(c)[2])) {
    const eff = next.map(cmpColEffectiveMenu);
    if (eff.every(Boolean) && eff.every((m) => m === eff[0])) {
      view.menu = eff[0];
    }
  }
  drawSide();
  maybeDraw();
}

function cmpToggleSlots(j, sources, slots, { solo = false, multiFile = false, perModeLive = true } = {}) {
  const hasMode = slots.some(([sec, m]) => sec === 0 && !!m);
  const defMenu = cmpDefaultLiveMenu(j);
  const hasCrossModeMem = !!defMenu && slots.some(([sec]) => {
    const em = sec > 0 ? cmpSectionEffectiveMenu(j, sec) : null;
    return em && em !== defMenu;
  });
  const unpinnedMenu = (hasMode || hasCrossModeMem) ? defMenu : null;
  const matchesSlot = (col, sec, mode) => {
    const t = cmpColTuple(col);
    const cm = t[2] || null;
    if (t[1] === sec && cm === (mode || null)) return true;
    return sec === 0 && t[1] === 0 && !cm && !!mode && unpinnedMenu === mode;
  };
  const srcHasSec = (s, sec) => {
    const fObj = j && j.files && j.files[s];
    return !fObj || !Array.isArray(fObj.present_sections) || fObj.present_sections.includes(sec);
  };
  const targets = [];
  for (const src of sources) {
    for (const [sec, mode] of slots) {
      if (!srcHasSec(src, sec)) continue;
      targets.push(mode ? [src, sec, mode] : [src, sec]);
    }
  }
  if (!targets.length) return;
  if (solo) {
    cmpApplyCols(multiFile ? cmpOrderCols(j, targets, cmp.pairBySlot, perModeLive) : targets);
    return;
  }
  const cur = cmp.cols || [];
  const allOn = targets.every((tgt) => {
    const tt = cmpColTuple(tgt);
    return cur.some((col) => cmpColTuple(col)[0] === tt[0] && matchesSlot(col, tt[1], tt[2] || null));
  });
  if (allOn) {
    const next = cur.filter((col) => {
      const ct = cmpColTuple(col);
      return !targets.some((tgt) => {
        const tt = cmpColTuple(tgt);
        return ct[0] === tt[0] && matchesSlot(col, tt[1], tt[2] || null);
      });
    });
    cmpApplyCols(next);
    return;
  }
  let next = cur.slice();
  if (unpinnedMenu) {
    next = next.map((x) => {
      const t = cmpColTuple(x);
      return (t[1] === 0 && !t[2]) ? [t[0], 0, unpinnedMenu] : x;
    });
  }
  for (const tgt of targets) {
    if (!next.some((x) => cmpColEq(x, tgt))) next.push(tgt);
  }
  if (multiFile) {
    next = cmpOrderCols(j, next, cmp.pairBySlot, perModeLive);
  } else {
    const seen = new Set();
    next = next.filter((x) => {
      const t = cmpColTuple(x);
      const id = `${t[0]}:${t[1]}:${t[2] || ""}`;
      if (seen.has(id)) return false;
      seen.add(id);
      return true;
    });
  }
  cmpApplyCols(next);
}

/** The unified column picker: optional aligned `All files:` matrix row (when 2+ files are open), clickable mode
 *  labels, per-mode Live toggles and memory sections grouped by shooting mode per open file, plus removable chips
 *  only for any column outside those groups. */
function cmpPicker(j, perModeLive = true) {
  const c = (state && state.compare) || {};
  const f = state && state.file;
  const secs = j.all_sections || j.sections || [];
  const secMap = new Map(secs.map(([sec, short, long]) => [sec, [short, long]]));
  const { standaloneLive, groups } = cmpModeGroups(j, secs, perModeLive);
  const unpinnedMenu = standaloneLive ? null : cmpDefaultLiveMenu(j);
  const representedMenus = new Set(groups.map((g) => g.liveMenu).filter(Boolean));
  const representedSecs = new Set(groups.flatMap((g) => g.sections.map(([s]) => s)));
  const isRepresented = (col) => {
    if (col.section === 0) {
      if (!col.mode) return standaloneLive || (!!unpinnedMenu && representedMenus.has(unpinnedMenu));
      return !standaloneLive && representedMenus.has(col.mode);
    }
    return !col.mode && representedSecs.has(col.section);
  };
  const files = [["base", "Base", c.base && c.base.name], ["a", "A", f && f.name], ["b", "B", c.b && c.b.name]].filter(([, , name]) => !!name);
  const openSrcs = files.map(([src]) => src);
  const slotIsOn = (src, sec, mode) => (cmp.cols || []).some((x) => {
    const t = cmpColTuple(x);
    if (t[0] !== src) return false;
    if (t[1] === sec && (t[2] || null) === (mode || null)) return true;
    return sec === 0 && t[1] === 0 && !t[2] && !!mode && unpinnedMenu === mode;
  });
  const emptyMap = j.empty_sections || {};
  const isSecEmpty = (s, sec) => sec > 0 && Array.isArray(emptyMap[s]) && emptyMap[s].includes(sec);
  const mkSecBtn = (src, letter, sec, short, long, displayLbl, isAll = false) => {
    const targets = isAll ? openSrcs : [src];
    const on = targets.length > 0 && targets.every((s) => slotIsOn(s, sec, null));
    const isEmpty = sec > 0 && targets.length > 0 && targets.every((s) => isSecEmpty(s, sec));
    let title = isAll
      ? `Toggle ${cmpSecTip(sec, long)} across all open files (Alt-click or Solo: isolate)`
      : `${cmpSecTip(sec, long)} (Alt-click or Solo: isolate · Shift-click: all open files)`;
    if (isEmpty) title += `\n\n${emptySlotTip()}`;
    const ariaLabel = `${letter} ${short}`;
    const dataCol = isAll ? `all:${sec}` : cmpColId({ src, section: sec, mode: null });
    return el("button", { class: "sel" + (on ? " on" : "") + (isEmpty ? " cmp-slot-empty" : ""), title, "aria-label": ariaLabel, "aria-pressed": String(on), "data-col": dataCol, onclick: (e) => {
      const solo = !!((e && e.altKey) || cmp.solo);
      const multi = isAll || (!!(e && e.shiftKey) && openSrcs.length >= 2);
      cmpToggleSlots(j, multi ? openSrcs : [src], [[sec, null]], { solo, multiFile: multi, perModeLive });
    } }, displayLbl);
  };
  const mkLiveBtn = (src, letter, menuName, isAll = false) => {
    const [liveShort, liveLong] = secMap.get(0) || ["Live", "Live settings"];
    const targets = isAll ? openSrcs : [src];
    const on = targets.length > 0 && targets.every((s) => slotIsOn(s, 0, menuName));
    const title = isAll
      ? `Toggle ${menuName} ${cmpSecTip(0, liveLong)} across all open files (Alt-click or Solo: isolate)`
      : `${menuName} · ${cmpSecTip(0, liveLong)} (Alt-click or Solo: isolate · Shift-click: all open files)`;
    const ariaLabel = `${letter} ${menuName} ${liveShort}`;
    const dataCol = isAll ? `all:0:${menuName}` : cmpColId({ src, section: 0, mode: menuName });
    return el("button", { class: "sel" + (on ? " on" : ""), title, "aria-label": ariaLabel, "aria-pressed": String(on), "data-col": dataCol, onclick: (e) => {
      const solo = !!((e && e.altKey) || cmp.solo);
      const multi = isAll || (!!(e && e.shiftKey) && openSrcs.length >= 2);
      cmpToggleSlots(j, multi ? openSrcs : [src], [[0, menuName]], { solo, multiFile: multi, perModeLive });
    } }, liveShort);
  };
  const mkModeLabel = (src, letter, g, items, isAll = false) => {
    const grpSlots = [];
    if (g.liveMenu) grpSlots.push([0, g.liveMenu]);
    for (const [sec] of items) grpSlots.push([sec, null]);
    const targets = isAll ? openSrcs : [src];
    const grpOn = grpSlots.length > 0 && targets.length > 0 && targets.every((s) => grpSlots.every(([sec, m]) => slotIsOn(s, sec, m)));
    const tip = isAll
      ? `Toggle all ${g.mode} columns across all open files (Alt-click or Solo: isolate)`
      : `Toggle all ${g.mode} columns for ${letter} (Alt-click or Solo: isolate · Shift-click: all open files)`;
    const lbl = el("span", {
      class: "cmp-pick-mode" + (grpOn ? " on" : ""),
      title: tip,
      "aria-label": `${letter} ${g.mode} group`,
      "aria-pressed": String(grpOn),
      "data-mode-grp": `${isAll ? "all" : src}:${g.mode}`,
    }, `${g.mode}:`);
    return pressable(lbl, (e) => {
      const solo = !!((e && e.altKey) || cmp.solo);
      const multi = isAll || (!!(e && e.shiftKey) && openSrcs.length >= 2);
      cmpToggleSlots(j, multi ? openSrcs : [src], grpSlots, { solo, multiFile: multi, perModeLive });
    });
  };
  const buildToggles = (src, letter, isAll) => {
    const fObj = !isAll && j && j.files && j.files[src];
    const srcHas = fObj && Array.isArray(fObj.present_sections) ? new Set(fObj.present_sections) : null;
    const keepSec = (sec) => !srcHas || srcHas.has(sec);
    let toggles;
    if (groups.length) {
      toggles = [];
      if (standaloneLive && secMap.has(0) && keepSec(0)) {
        const [short, long] = secMap.get(0);
        toggles.push(mkSecBtn(src, letter, 0, short, long, short, isAll));
      }
      for (const g of groups) {
        const items = (g.sections || []).filter(([sec]) => secMap.has(sec) && keepSec(sec));
        const hasLive = !!g.liveMenu && keepSec(0);
        if (!hasLive && !items.length) continue;
        if (g.mode) {
          const gEff = hasLive === !!g.liveMenu ? g : { ...g, liveMenu: null };
          toggles.push(el("span", { class: "cmp-pick-grp" },
            mkModeLabel(src, letter, gEff, items, isAll),
            hasLive ? mkLiveBtn(src, letter, g.liveMenu, isAll) : null,
            ...items.map(([sec, slotLbl]) => {
              const [short, long] = secMap.get(sec);
              return mkSecBtn(src, letter, sec, short, long, slotLbl, isAll);
            })));
        } else {
          for (const [sec] of items) {
            const [short, long] = secMap.get(sec);
            toggles.push(el("span", { class: "cmp-pick-grp" }, mkSecBtn(src, letter, sec, short, long, short, isAll)));
          }
        }
      }
    } else {
      toggles = secs.filter(([sec]) => keepSec(sec)).map(([sec, short, long]) => mkSecBtn(src, letter, sec, short, long, short, isAll));
    }
    return toggles;
  };
  const allRow = files.length >= 2
    ? el("div", { class: "cmp-pick-all cmp-setup-row" },
      el("strong", { class: "cmp-src-all", title: "Toggle a slot or mode across every open file" }, "All files:"),
      el("div", { class: "cmp-pick-btns" }, ...buildToggles("all", "All files", true)))
    : null;
  const fileRows = files.map(([src, letter, name]) => {
    const extra = (j.cols || []).filter((col) => col.src === src && !isRepresented(col));
    const toggles = buildToggles(src, letter, false);
    const labelText = `${letter} ${name || ""}:`;
    return el("div", { class: "cmp-pick cmp-setup-row" },
      el("strong", { class: "cmp-src-" + src, title: labelText }, labelText),
      el("div", { class: "cmp-pick-btns" },
        ...toggles,
        ...extra.map((ec, idx) => el("button", { class: "sel on cmp-extra-col", title: "Click to remove column", "aria-label": `Remove ${ec.name}`, "aria-pressed": "true", "data-col": cmpColId(ec), onclick: () => {
          cmp.focusFallback = { kind: "extra", idx };
          cmp.cols = cmp.cols.filter((x) => !cmpColEq(x, ec));
          cmp.cursor = null;
          drawSide();
          maybeDraw();
        } }, `${ec.name} ×`))));
  });
  return el("div", { class: "cmp-picks" }, allRow, ...fileRows);
}

/** The rows the difference cursor steps over: the rows shown that differ from the baseline. */
function cmpDiffRows() {
  const out = [];
  ((cmp.last && cmp.last.rows) || []).forEach((r, i) => { if (r.differs) out.push(i); });
  return out;
}

/** The keys a row's tab and group are folded under in `cmp.folded`. */
function foldKeys(r) {
  return ["t\u0000" + r.tab, "g\u0000" + r.tab + "\u0000" + r.group];
}

/** Optional 3rd-level sub-section fold key in `cmp.folded` when a multi-panel group splits into sub-sections. */
function subFoldKey(r) {
  return r && r.sub_group ? `s\u0000${r.tab}\u0000${r.group}\u0000${r.sub_group}` : null;
}

/** The lock beside the name of a read-only column (Base, or a view-only file). */
function cmpLock(c) {
  return c.editable ? null : el("span", { class: "small weak", title: c.src === "base" ? "Base file is read-only" : "This file is view only" }, " 🔒");
}

/** Where the difference cursor is, in words: "difference 3 of 12", or how many there are. */
function cmpAtText() {
  const rows = cmpDiffRows();
  const at = cmp.cursor === null ? -1 : rows.indexOf(cmp.cursor);
  return at >= 0 ? `difference ${at + 1} of ${rows.length}` : `${rows.length} differences`;
}

/** Build the Beyond Compare–style `Copy all ▾` menu items for unified Compare. */
function cmpCopyAllItems(j) {
  const items = [];
  const filtered = j.shown < j.total || cmpFilter() !== "all" || !!cmp.q || cmp.entry !== "all" || (j.three && cmp.three !== "all");
  const editableTargets = (j.cols || []).filter((c) => c.editable);
  if (editableTargets.length && (j.cols || []).length >= 2) {
    items.push("Compare columns");
    for (const from of j.cols) {
      for (const to of editableTargets) {
        if (cmpColEq(from, to)) continue;
        const fromT = cmpColTuple(from), toT = cmpColTuple(to);
        if (filtered) {
          items.push([`Copy shown rows (${j.rows.length}): ${from.name} → ${to.name}`,
            `Copy the ${j.rows.length} shown setting(s) from ${from.name} into ${to.name}`,
            () => act("copy_rows", cmpWhere({ from: fromT, to: toT, keys: j.rows.map((r) => r.key) }))]);
          items.push([`Copy ALL settings: ${from.name} → ${to.name}`,
            (state && state.copy_all_tip) || "Copy every setting across all menus",
            () => act("copy_rows", cmpWhere({ from: fromT, to: toT, all: true, include_per_body: cmpIncludePerBody }))]);
        } else {
          items.push([`Copy shown rows (${j.rows.length}): ${from.name} → ${to.name}`,
            `Copy all ${j.rows.length} shown setting(s) from ${from.name} into ${to.name}`,
            () => act("copy_rows", cmpWhere({ from: fromT, to: toT, keys: j.rows.map((r) => r.key) }))]);
          items.push([`Copy ALL settings: ${from.name} → ${to.name}`,
            (state && state.copy_all_tip) || "Copy every setting across all menus",
            () => act("copy_rows", cmpWhere({ from: fromT, to: toT, all: true, include_per_body: cmpIncludePerBody }))]);
        }
      }
    }
    const hasCross = j.cols.some((a) => editableTargets.some((b) => a.src !== b.src));
    if (hasCross) {
      items.push("-");
      items.push([`${cmpIncludePerBody ? "✓ " : ""}${(state && state.per_body_label) || "Include file name prefix & meter calibration"}`,
        (state && state.per_body_hover) || "When off (recommended for B-cam cloning), Copy ALL settings preserves per-body values on the destination file.",
        () => { cmpIncludePerBody = !cmpIncludePerBody; redrawCompare(); }]);
    }
  }
  const canWholeSets = (j.editable_a ?? j.editable) && j.whole_sets && j.whole_sets.length;
  if (canWholeSets) {
    if (items.length) items.push("-");
    const c = state && state.compare;
    const hasMulti = !!(c && (c.b || c.base));
    items.push(hasMulti ? "Whole memory sets (File A)" : "Whole memory sets");
    const filter = cmp.q || cmp.entry !== "all" ? { q: cmp.q, entry: cmp.entry } : null;
    for (const b of j.whole_sets) {
      const isDial = j.dial && j.dial.some(([s]) => s === b.section);
      if (!b.empty) {
        items.push([b.recall, b.recall_tip, () => copySet("recall", b.section, b.recall, filter, !isDial)]);
      }
      items.push([b.register, b.register_tip, () => copySet("register", b.section, b.register, filter, !isDial)]);
    }
    if (filter) {
      items.push([`${wholeSets.onlyShown ? "✓ " : ""}Only the rows shown (Recall / Register)`,
        "Off: entire memory set. On: only the rows matching the current search or category.",
        () => { wholeSets.onlyShown = !wholeSets.onlyShown; redrawCompare(); }]);
    }
  }
  return items;
}

/** Build `Copy group ▾` menu items for one settings group in the matrix. */
function cmpGroupCopyItems(j, grpRows, group) {
  const items = [];
  if (!j || !j.cols || j.cols.length < 2 || !grpRows.length) return items;
  const keys = grpRows.map((r) => r.key);
  for (const from of j.cols) {
    for (const to of j.cols) {
      if (!to.editable || cmpColEq(from, to)) continue;
      items.push([`${from.name} → ${to.name}`, `Copy all shown rows in ${group} from ${from.name} into ${to.name}`,
        () => act("copy_rows", cmpWhere({ from: cmpColTuple(from), to: cmpColTuple(to), keys }))]);
    }
  }
  return items;
}

/** Two-axis `Files:` × `Presets:` bar with `Order:` (`Pair by slot` / `Group by file`), saved custom presets,
 *  `Solo` latch, and `Clear`. */
function cmpPresetsBar(j) {
  const openSources = cmpOpenSources(j);
  if (!openSources.length) return null;
  const menus = cmpModeMenus(j);
  const dial = j.dial || [];
  const allSecs = j.all_sections || j.sections || [];
  const hasModes = menus.length >= 2;
  const hasAll = allSecs.length > dial.length + 1 || (hasModes && allSecs.length > 1);
  const { id: activeScope, sources: scopeSources } = cmpEffectiveScope(j);
  const { standaloneLive, groups: modeGroups } = cmpModeGroups(j, allSecs, true);
  const groupsWithSecs = modeGroups.filter((g) => (g.sections || []).length > 0).length;
  const hasPerModeAll = !standaloneLive && groupsWithSecs >= 2;
  const defLiveMenu = cmpDefaultLiveMenu(j);
  const hasExplicitMode = (cmp.cols || []).some((c) => !!cmpColTuple(c)[2]);
  const colsEq = (t, cur) => {
    if (cmpColEq(t, cur)) return true;
    if (!hasExplicitMode && defLiveMenu) {
      const tt = cmpColTuple(t);
      const ct = cmpColTuple(cur);
      return tt[0] === ct[0] && tt[1] === 0 && ct[1] === 0 && !ct[2] && tt[2] === defLiveMenu;
    }
    return false;
  };
  const isOn = (target) => target.length > 0 && (cmp.cols || []).length === target.length && target.every((t, k) => colsEq(t, cmp.cols[k]));
  const applyPreset = (target) => {
    cmpHideMenu();
    cmpPickClose();
    cmpApplyCols(target.map((x) => x.slice()));
  };

  let scopeBar = null;
  if (openSources.length >= 2) {
    const scopes = cmpAvailableScopes(openSources);
    const pairBtn = selButton(cmp.pairBySlot, "Pair by slot", () => {
      cmp.pairBySlot = true;
      if ((cmp.cols || []).length >= 2) cmpApplyCols(cmpOrderCols(j, cmp.cols, true, true));
      else redrawCompare();
    });
    pairBtn.title = "Place matching slots side by side across files (A 1 │ B 1) so copy arrows connect them directly";
    const groupBtn = selButton(!cmp.pairBySlot, "Group by file", () => {
      cmp.pairBySlot = false;
      if ((cmp.cols || []).length >= 2) cmpApplyCols(cmpOrderCols(j, cmp.cols, false, true));
      else redrawCompare();
    });
    groupBtn.title = "Keep all columns of each file grouped together (A 1, A 2 │ B 1, B 2)";
    scopeBar = el("div", { class: "cmp-presets-scope cmp-setup-row" },
      el("strong", {}, "Files:"),
      ...scopes.map(([scId, label, srcs]) => {
        const b = selButton(activeScope === scId, label, () => {
          cmp.scope = scId;
          const slots = [];
          const seen = new Set();
          for (const col of (cmp.cols || [])) {
            const t = cmpColTuple(col);
            const k = `${t[1]}:${t[2] || ""}`;
            if (!seen.has(k)) { seen.add(k); slots.push([t[1], t[2] || null]); }
          }
          if (!slots.length) slots.push([0, null]);
          applyPreset(cmpExpandSlots(j, srcs, slots, cmp.pairBySlot, true));
        });
        b.title = "Apply presets across these open files (also re-projects the currently selected slots)";
        return b;
      }),
      el("span", { class: "vsep", "aria-hidden": "true" }),
      el("span", { class: "small strong weak" }, "Order:"),
      pairBtn,
      groupBtn);
  }

  const presets = [];
  if (scopeSources.length >= 2) {
    presets.push(["Live", "Compare Live settings across the scoped files", cmpExpandSlots(j, scopeSources, [[0, null]], cmp.pairBySlot, true)]);
  }
  if (dial.length) {
    const hasModeDial = j.has_dial !== false;
    const dialSlots = dial.map(([sec]) => [sec, null]);
    const dialRange = dial.length >= 2 ? `${dial[0][0]}–${dial[dial.length - 1][0]}` : "";
    if (!hasPerModeAll) {
      const lvdLbl = hasModeDial ? "Live vs Dial" : (dialRange ? `Live vs ${dialRange}` : "Live vs Memories");
      const lvdTip = hasModeDial ? "Compare Live settings against the Dial memories" : "Compare Live settings against the saved memory slots";
      presets.push([lvdLbl, lvdTip, cmpExpandSlots(j, scopeSources, [[0, null], ...dialSlots], cmp.pairBySlot, true)]);
    }
    const dialTarget = cmpExpandSlots(j, scopeSources, dialSlots, cmp.pairBySlot, true);
    if (dialTarget.length >= 2) {
      const dialLbl = hasModeDial ? (dialRange ? `Dial ${dialRange}` : "Dial only") : (dialRange ? `Memories ${dialRange}` : "Memories only");
      const dialTip = hasModeDial ? "Compare the Dial memories without Live" : "Compare the saved memory slots without Live";
      presets.push([dialLbl, dialTip, dialTarget]);
    }
  }
  if (hasModes) {
    presets.push([`Live modes (${menus.join(" · ")})`, "Compare live non-memory settings across shooting modes side by side", cmpExpandSlots(j, scopeSources, menus.map((m) => [0, m]), cmp.pairBySlot, true)]);
  }
  if (hasPerModeAll) {
    for (const g of modeGroups) {
      if (!g.mode || !g.liveMenu || !(g.sections || []).length) continue;
      const gSlots = [[0, g.liveMenu], ...g.sections.map(([sec]) => [sec, null])];
      const gTarget = cmpExpandSlots(j, scopeSources, gSlots, cmp.pairBySlot, true);
      if (gTarget.length >= 2) presets.push([`${g.mode} all`, `Compare all ${g.mode} Live and memory columns`, gTarget]);
    }
  }
  if (hasAll) {
    const target = cmpAllModesAndMemoriesCols(j, scopeSources, allSecs);
    if (hasModes) presets.push(["All modes & memories", "Compare every shooting mode's Live settings and all memory banks", target]);
    else presets.push(["All memories", "Compare Live settings and every memory bank", target]);
  }

  const savedPresets = Array.isArray(j.saved_presets) ? j.saved_presets : ((state && state.prefs && state.prefs.compare_presets) || []);
  const savedNodes = savedPresets.map((preset, idx) => {
    const resolved = cmpResolveSavedPreset(j, preset);
    const ok = resolved.length >= 2;
    const b = selButton(ok && isOn(resolved), `★ ${preset.name}`, () => applyPreset(resolved));
    b.disabled = !ok;
    b.dataset.preset = preset.name;
    b.title = ok ? `Saved preset: ${resolved.length} column(s)` : "Open the missing file(s) (e.g. File B or Base) to apply this saved preset";
    const del = el("button", {
      class: "small cmp-saved-del",
      "aria-label": `Delete saved preset ${preset.name}`,
      title: `Delete saved preset "${preset.name}"`,
      onclick: async () => {
        const wasFocused = document.activeElement === del;
        try {
          const res = await api("compare_preset", { op: "delete", name: preset.name });
          if (state && state.prefs && res && res.prefs) state.prefs = res.prefs;
          if (cmp.last && res && Array.isArray(res.saved_presets)) cmp.last.saved_presets = res.saved_presets;
          redrawCompare();
          const content = $("content");
          if (content && (wasFocused || !content.contains(document.activeElement))) {
            const chips = [...content.querySelectorAll(".cmp-saved-chip button:first-child:not(:disabled)")];
            const adj = chips[idx] || chips[idx - 1] || content.querySelector(".cmp-save-open:not(:disabled)") || content.querySelector(".cmp-presets button:not(:disabled)");
            if (adj) adj.focus({ preventScroll: true });
          }
        } catch (e) { failed(e); }
      },
    }, "×");
    return el("span", { class: "cmp-saved-chip" }, b, del);
  });

  const submitSave = async () => {
    const name = String(cmp.presetDraft || "").trim();
    if (!name) { toast("Enter a name for the preset."); return; }
    try {
      const res = await api("compare_preset", { op: "save", name, cols: cmp.cols || [] });
      if (state && state.prefs && res && res.prefs) state.prefs = res.prefs;
      if (cmp.last && res && Array.isArray(res.saved_presets)) cmp.last.saved_presets = res.saved_presets;
      cmp.savingPreset = false;
      cmp.presetDraft = "";
      redrawCompare();
      const content = $("content");
      const savedBtn = content && (content.querySelector(`[data-preset="${CSS.escape(name)}"]:not(:disabled)`) || content.querySelector(".cmp-save-open:not(:disabled)"));
      if (savedBtn) savedBtn.focus({ preventScroll: true });
    } catch (e) { failed(e); }
  };

  let saveNode;
  if (cmp.savingPreset) {
    const closeSaveForm = () => {
      cmp.savingPreset = false;
      cmp.presetDraft = "";
      redrawCompare();
      const openBtn = document.querySelector("#content .cmp-save-open:not(:disabled)");
      if (openBtn) openBtn.focus({ preventScroll: true });
    };
    const input = el("input", {
      type: "text",
      class: "cmp-save-in",
      placeholder: "Preset name",
      maxlength: "48",
      value: cmp.presetDraft || "",
      "aria-label": "Saved preset name",
      oninput: (e) => { cmp.presetDraft = e.target.value; },
      onkeydown: (e) => {
        if (e.key === "Enter") { e.preventDefault(); submitSave(); }
        else if (e.key === "Escape") { e.preventDefault(); closeSaveForm(); }
      },
    });
    saveNode = el("span", { class: "cmp-save-form" },
      input,
      el("button", { class: "small", onclick: submitSave }, "Save"),
      el("button", { class: "small", onclick: closeSaveForm }, "Cancel"));
  } else {
    saveNode = el("button", {
      class: "small cmp-save-open",
      "data-ctl": "cmp-save-open",
      disabled: (cmp.cols || []).length < 2,
      title: "Save the current Compare columns and order as a reusable 1-click preset",
      onclick: () => { cmp.savingPreset = true; cmp.presetDraft = ""; redrawCompare(); const inp = document.querySelector(".cmp-save-in"); if (inp) inp.focus(); },
    }, "+ Save preset…");
  }

  const soloBtn = selButton(!!cmp.solo, "Solo", () => { cmp.solo = !cmp.solo; redrawCompare(); });
  soloBtn.title = "When on, clicking any slot or mode isolates only that selection (same as Alt-click)";
  const clearBtn = el("button", {
    "data-ctl": "cmp-clear",
    disabled: !(cmp.cols || []).length,
    title: "Clear all selected Compare columns",
    onclick: () => {
      cmp.focusFallback = "preset-first";
      applyPreset([]);
    },
  }, "Clear");

  const presetsRow = el("div", { class: "cmp-presets cmp-setup-row" },
    el("strong", {}, "Presets:"),
    ...presets.map(([label, title, target]) => {
      const b = selButton(isOn(target), label, () => applyPreset(target));
      b.title = title;
      return b;
    }),
    ...savedNodes,
    saveNode,
    el("span", { class: "vsep", "aria-hidden": "true" }),
    soloBtn,
    clearBtn);

  return el("div", { class: "cmp-presets-wrap" }, scopeBar, presetsRow);
}

/** First adjacent left/right copy pairs available on the active cursor row. */
function cmpActiveCopyPairs(j) {
  const rows = (j && j.rows) || [];
  const cols = (j && j.cols) || [];
  if (cmp.cursor === null || cmp.cursor < 0 || cmp.cursor >= rows.length || cols.length < 2) {
    return { row: null, left: null, right: null };
  }
  const r = rows[cmp.cursor];
  const arrows = r.arrows || [];
  let left = null, right = null;
  for (let k = 0; k + 1 < cols.length; k++) {
    const [intoL, intoR] = arrows[k] || [false, false];
    if (!left && intoL) left = { from: cols[k + 1], to: cols[k] };
    if (!right && intoR) right = { from: cols[k], to: cols[k + 1] };
  }
  return { row: r, left, right };
}

function cmpToolbarCopy(dir) {
  if (!cmp.last) return;
  const { row, left, right } = cmpActiveCopyPairs(cmp.last);
  const pair = dir < 0 ? left : right;
  if (!row || !pair) return;
  act("copy", cmpWhere({ from: cmpColTuple(pair.from), to: cmpColTuple(pair.to), key: row.key }));
}

function cmpShortcutLabels() {
  return {
    left: fmtKey("⌥ ←", "Alt+←"),
    right: fmtKey("⌥ →", "Alt+→"),
    prev: fmtKey("⇧ F3 or ⌥ ↑", "Shift+F3 or Alt+↑"),
    next: fmtKey("F3 or ⌥ ↓", "F3 or Alt+↓"),
  };
}

function cmpUpdateCopyButtons(j) {
  const { left, right } = cmpActiveCopyPairs(j);
  const keys = cmpShortcutLabels();
  const lb = document.querySelector('[data-ctl="cmp-copy-left"]');
  if (lb) {
    const tip = left ? `Copy selected row: ${left.from.name} → ${left.to.name} (${keys.left})` : "";
    greyOut(lb, left ? "" : `Select a diff row with an editable left column to copy left (${keys.left})`);
    if (tip) lb.title = tip;
  }
  const rb = document.querySelector('[data-ctl="cmp-copy-right"]');
  if (rb) {
    const tip = right ? `Copy selected row: ${right.from.name} → ${right.to.name} (${keys.right})` : "";
    greyOut(rb, right ? "" : `Select a diff row with an editable right column to copy right (${keys.right})`);
    if (tip) rb.title = tip;
  }
}

let _cmpPop = null, _cmpPopAnchor = null, _cmpPopTimer = null;
let _cmpPopSuppress = false, _cmpPopLastX = null, _cmpPopLastY = null;
function hideCmpPop() {
  clearTimeout(_cmpPopTimer);
  if (_cmpPop) { _cmpPop.remove(); _cmpPop = null; }
  _cmpPopAnchor = null;
}
function showCmpPop(span, fullText) {
  if (_cmpPop && _cmpPopAnchor === span) return;
  hideCmpPop();
  _cmpPopAnchor = span;
  const copyBtn = el("button", { class: "small", type: "button", onclick: async () => {
    try { await navigator.clipboard.writeText(fullText); copyBtn.textContent = "Copied"; } catch {}
  } }, "Copy");
  const pop = el("div", { class: "cell-pop", role: "tooltip" }, el("div", { class: "cell-pop-txt" }, fullText), copyBtn);
  pop.addEventListener("mouseenter", () => clearTimeout(_cmpPopTimer));
  pop.addEventListener("mouseleave", () => { _cmpPopTimer = setTimeout(hideCmpPop, 120); });
  document.body.append(pop);
  const r = span.getBoundingClientRect();
  placeAt(pop, r.left, r.bottom + 4);
  _cmpPop = pop;
}
function wireCmpOverflowPop(root = document) {
  if (typeof document !== "undefined" && !document._overflowPopDocWired) {
    document._overflowPopDocWired = true;
    document.addEventListener("keydown", (e) => {
      if (e.key === "Shift" || e.key === "Control" || e.key === "Alt" || e.key === "Meta") return;
      _cmpPopSuppress = true;
      hideCmpPop();
    }, true);
    document.addEventListener("scroll", () => {
      _cmpPopSuppress = true;
      hideCmpPop();
    }, { capture: true, passive: true });
    document.addEventListener("pointermove", (e) => {
      if (e.clientX !== _cmpPopLastX || e.clientY !== _cmpPopLastY) {
        _cmpPopLastX = e.clientX;
        _cmpPopLastY = e.clientY;
        _cmpPopSuppress = false;
      }
    }, { capture: true, passive: true });
  }
  if (root._overflowPopWired) return;
  root._overflowPopWired = true;
  const sel = ".cmp-v > span, [data-full], .mem-val > span";
  root.addEventListener("mouseover", (e) => {
    if (_cmpPopSuppress) return;
    const span = e.target.closest && e.target.closest(sel);
    if (!span) return;
    if (_cmpPop && _cmpPopAnchor === span) {
      clearTimeout(_cmpPopTimer);
      return;
    }
    const full = span.dataset.full || span.textContent;
    if (full && (span.scrollWidth > span.clientWidth + 1 || (span.dataset.full && span.dataset.full !== span.textContent))) {
      clearTimeout(_cmpPopTimer);
      showCmpPop(span, full);
    }
  });
  root.addEventListener("mouseout", (e) => {
    if (e.target.closest && e.target.closest(sel)) _cmpPopTimer = setTimeout(hideCmpPop, 150);
  });
  root.addEventListener("contextmenu", hideCmpPop, true);
  root.addEventListener("pointerdown", (e) => { if (_cmpPop && !_cmpPop.contains(e.target)) hideCmpPop(); }, true);
}

function cmpSelectCursor(j, i) {
  cmp.cursor = i;
  for (const x of document.querySelectorAll("#content tr.cmp-cursor")) x.classList.remove("cmp-cursor");
  const tr = document.querySelector(`#content tr[data-i="${i}"]`);
  if (tr) tr.classList.add("cmp-cursor");
  const at = $("cmp-at");
  if (at) setText(at, cmpAtText());
  cmpMapCursor();
  cmpUpdateCopyButtons(j);
}

/** The compare page (the window's `matrix_view`). */
function drawCompare() {
  const j = cmp.last;
  const out = [cmpPresetsBar(j), cmpPicker(j),
    el("p", { class: "small weak" }, "The first column is the baseline; cells that differ from it are highlighted. The arrows between columns copy values in either direction into A or B (Base is read-only); click any editable cell to change its value; a click on a column header ▾ opens its menu (← and → move between the headers) to make baseline, reorder, or remove a column, or drag a header left/right to reorder; right-click a cell for more.")].filter(Boolean);
  out.push(el("hr"));
  if (j.cols.length < 2) {
    cmpMap(null);
    const canDialOnly = (j.editable_a ?? j.editable) && j.dial && j.dial.length && j.whole_sets && j.whole_sets.length;
    if (canDialOnly) {
      const btn = el("button", { "aria-haspopup": "menu", "aria-expanded": "false", "data-ctl": "cmp-copy-all",
        title: "Recall or register a Dial Memory", onclick: (e) => openCmpTriggerMenu(e.currentTarget, cmpCopyAllItems(j)) }, "Copy all ▾");
      out.push(el("div", { class: "cmp-tools" }, btn));
    }
    out.push(el("p", {}, "Pick at least two columns."));
    return out;
  }
  if (j.three) out.push(cmpThree(j));
  const diffs = cmpDiffRows().length;
  // with no difference, Previous and Next stay in the Tab order and say so when pressed (`offButton`)
  const none = diffs ? "" : "No row shown differs from the baseline: there is no difference to step to.";
  const copyItems = cmpCopyAllItems(j);
  const copyBtn = copyItems.length ? el("button", { "aria-haspopup": "menu", "aria-expanded": "false", "data-ctl": "cmp-copy-all",
    title: "Copy shown rows, entire columns, or recall/register a Dial Memory",
    onclick: (e) => {
      if ((j.cols || []).length >= 3 && (j.cols || []).some((c) => c.editable)) {
        const hasCross = j.cols.some((a) => j.cols.some((b) => b.editable && a.src !== b.src));
        openCopyPairMenu(e.currentTarget, j.cols, (from, tos, mode) => {
          const keys = j.rows.map((r) => r.key);
          for (const to of tos) {
            if (mode === "all") {
              act("copy_rows", cmpWhere({ from: cmpColTuple(from), to: cmpColTuple(to), all: true, include_per_body: cmpIncludePerBody }));
            } else {
              act("copy_rows", cmpWhere({ from: cmpColTuple(from), to: cmpColTuple(to), keys }));
            }
          }
        }, {
          scopes: [
            { id: "shown", label: `Shown rows (${j.rows.length})` },
            { id: "all", label: "ALL settings", tip: (state && state.copy_all_tip) || "Copy every setting across all menus" },
          ],
          extraFooter: hasCross ? (rerender) => el("div", { style: { "border-top": "1px solid var(--sep)", "padding-top": "4px" } },
            el("button", {
              type: "button",
              class: "small",
              title: (state && state.per_body_hover) || undefined,
              onclick: (ev) => { ev.stopPropagation(); cmpIncludePerBody = !cmpIncludePerBody; rerender(); },
            }, `${cmpIncludePerBody ? "✓ " : "   "}${(state && state.per_body_label) || "Include file name prefix & meter calibration"}`)) : null,
        });
      } else {
        openCmpTriggerMenu(e.currentTarget, cmpCopyAllItems(j));
      }
    } }, "Copy all ▾") : null;
  const { left: bcL, right: bcR } = cmpActiveCopyPairs(j);
  const keys = cmpShortcutLabels();
  const copyLeftBtn = offButton({ "data-ctl": "cmp-copy-left", "aria-keyshortcuts": "Alt+ArrowLeft",
    title: bcL ? `Copy selected row: ${bcL.from.name} → ${bcL.to.name} (${keys.left})` : "" },
  "← Copy Left", () => cmpToolbarCopy(-1),
  bcL ? "" : `Select a diff row with an editable left column to copy left (${keys.left})`);
  const copyRightBtn = offButton({ "data-ctl": "cmp-copy-right", "aria-keyshortcuts": "Alt+ArrowRight",
    title: bcR ? `Copy selected row: ${bcR.from.name} → ${bcR.to.name} (${keys.right})` : "" },
  "Copy Right →", () => cmpToolbarCopy(1),
  bcR ? "" : `Select a diff row with an editable right column to copy right (${keys.right})`);
  out.push(el("div", { class: "cmp-tools" },
    el("span", {}, `${j.shown} of ${j.total} settings shown`),
    // a search that finds settings only the memories keep, none shown with these columns: why (the editor's words)
    j.memory_note ? el("span", { class: "small weak" }, j.memory_note) : null,
    el("button", { title: `Fold every tab and group; click a tab or group heading to open it (${FOLD_KEYS[0]})`, "aria-keyshortcuts": FOLD_ARIA[0], onclick: () => foldAll(true) }, "Collapse all"),
    el("button", { title: `Open every tab and group (${FOLD_KEYS[1]})`, "aria-keyshortcuts": FOLD_ARIA[1], onclick: () => foldAll(false) }, "Expand all"),
    copyBtn,
    copyLeftBtn,
    copyRightBtn,
    el("span", { class: "vsep" }),
    offButton({ title: `Previous difference (${keys.prev})`, "aria-label": "Previous difference", "aria-keyshortcuts": "Shift+F3 Alt+ArrowUp", "data-ctl": "cmp-prev" },
      "⏶ Previous", () => cmpStep(-1), none),
    offButton({ title: `Next difference (${keys.next})`, "aria-label": "Next difference", "aria-keyshortcuts": "F3 Alt+ArrowDown", "data-ctl": "cmp-next" },
      "⏷ Next", () => cmpStep(1), none),
    el("span", { id: "cmp-at" }, cmpAtText())));
  const { table, marks } = cmpTable(j);
  out.push(el("div", { class: "cmp-scroll" }, table));
  wireCmpOverflowPop(table);
  cmpMap(marks);
  cmpWatch(table);
  return out;
}

/** The three-way line: the counts, the filter, and the merge buttons (into A and into B, over the same rows). */
function cmpThree(j) {
  const t = j.three;
  const merge = (kind) => act("merge", { base: t.cols[0], a: t.cols[1], b: t.cols[2], kind, q: cmp.q, entry: cmp.entry, target: view.target });
  const sel = el("select", { "aria-label": "Rows of the three-way compare", onchange: () => { cmp.three = sel.value; cmp.cursor = null; cmp.kept = null; drawContent(contentKey()); } },
    ...t.filters.map(([w, label]) => el("option", { value: w }, label)));
  sel.value = cmp.three;
  const noConflict = t.conflict ? "" : "No setting was changed differently in A and B: there is no conflict to settle.";
  const editA = j.editable_a ?? j.editable;
  const editB = !!j.editable_b;
  return el("div", { class: "cmp-tools" },
    el("strong", { class: "cmp-src-base" }, "Three-way:"),
    el("span", { title: t.against }, `${t.a} changed in A, ${t.b} in B, ${t.both} the same change, ${t.conflict} conflicts`),
    el("span", { class: "combo narrow" }, sel),
    ...(editA ? [
      offButton({ title: "Take every change B made where A kept the base value. Conflicts are left alone.", "data-ctl": "cmp-merge-b" }, `Merge B into A (${t.b})`, () => merge("b_into_a"),
        t.b ? "" : "B made no change where A kept the base value: there is nothing to merge."),
      offButton({ title: "Where A and B changed a setting differently, take B's value into A", "data-ctl": "cmp-conflicts-b" }, "Conflicts: take B", () => merge("conflicts_b"), noConflict),
      offButton({ title: "Where A and B changed a setting differently, reset A to the base value", "data-ctl": "cmp-conflicts-base" }, "Conflicts: take Base",
        () => merge("conflicts_base"), noConflict)] : []),
    ...(editB ? [
      offButton({ title: "Take every change A made where B kept the base value. Conflicts are left alone.", "data-ctl": "cmp-merge-a" }, `Merge A into B (${t.a})`, () => merge("a_into_b"),
        t.a ? "" : "A made no change where B kept the base value: there is nothing to merge."),
      offButton({ title: "Where A and B changed a setting differently, take A's value into B", "data-ctl": "cmp-conflicts-a-b" }, "Conflicts → B: take A", () => merge("conflicts_a_to_b"), noConflict),
      offButton({ title: "Where A and B changed a setting differently, reset B to the base value", "data-ctl": "cmp-conflicts-base-b" }, "Conflicts → B: take Base",
        () => merge("conflicts_base_to_b"), noConflict)] : []));
}

/** The header row's key (`data-key`), which no setting has. */
const CMP_HEAD = "(columns)";

/** What names a compare column whatever its place: its file, set, and optional pinned mode. */
const cmpColId = (c) => (c.mode ? `${c.src}:${c.section}:${c.mode}` : `${c.src}:${c.section}`);

/** The place of the column header holding the header row's Tab stop (`cmp.head`): its column's, else, its column
 *  removed, the header now in its place, else the first. */
function cmpHeadAt(cols) {
  const h = cmp.head;
  if (!h || !cols.length) return 0;
  const i = cols.findIndex((c) => cmpColId(c) === h.col);
  return i >= 0 ? i : Math.max(0, Math.min(h.i, cols.length - 1));
}

/** Build the collapsible grouped comparison table for Matrix Compare. */
function buildCmpTable({ j, cols, gripKey, threeCol, headCell, renderRow, headMenu, cellMenu, foldedMark = (r) => r.mark }) {
  const span = String((threeCol ? 2 : 1) + 2 * cols.length - 1);
  // the header row's key and its Tab stop's `data-ctl` let the focus be found again on the same column's header once
  // the compare is drawn anew (`focusMark`), whatever its words (its count of differences) became
  const head = el("tr", { "data-key": CMP_HEAD },
    el("th", { class: "cmp-name" }, "Setting"),
    threeCol ? el("th", { title: "A: changed in A only; B: changed in B only; A=B: the same change; !: conflict" }, "3-way") : null,
    ...cols.flatMap((c, i) => [
      i > 0 ? el("th", { class: "cmp-gap", title: "Transfer column: click ← or → to copy a setting between adjacent columns" }, "⇄") : null,
      el("th", {
        class: "cmp-col",
        "data-c": String(i),
        ondragover: !cmp.records && cols.length >= 2 ? (e) => {
          if (cmpDragFrom === null || cmpDragFrom === i) return;
          e.preventDefault();
          if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
          for (const th of head.querySelectorAll("th.cmp-col")) th.classList.remove("cmp-drop-left", "cmp-drop-right");
          e.currentTarget.classList.add(i < cmpDragFrom ? "cmp-drop-left" : "cmp-drop-right");
        } : null,
        ondragleave: !cmp.records && cols.length >= 2 ? (e) => {
          e.currentTarget.classList.remove("cmp-drop-left", "cmp-drop-right");
        } : null,
        ondrop: !cmp.records && cols.length >= 2 ? (e) => {
          if (cmpDragFrom === null) return;
          e.preventDefault();
          e.stopPropagation();
          const from = cmpDragFrom;
          cmpDragFrom = null;
          for (const th of head.querySelectorAll("th.cmp-col")) th.classList.remove("cmp-dragging", "cmp-drop-left", "cmp-drop-right");
          cmpMoveCol(from, i);
        } : null,
      }, headCell(c, i))]));
  const tally = new Map();
  const tabRows = new Map();
  const groupRows = new Map();
  const subRows = new Map();
  const add = (k, d) => { const t = tally.get(k) || [0, 0]; t[0] += 1; t[1] += d; tally.set(k, t); };
  for (const r of j.rows) {
    const [tk, gk] = foldKeys(r);
    add(tk, r.differs ? 1 : 0);
    add(gk, r.differs ? 1 : 0);
    const tlist = tabRows.get(tk) || [];
    tlist.push(r);
    tabRows.set(tk, tlist);
    const list = groupRows.get(gk) || [];
    list.push(r);
    groupRows.set(gk, list);
    const sk = subFoldKey(r);
    if (sk) {
      add(sk, r.differs ? 1 : 0);
      const slist = subRows.get(sk) || [];
      slist.push(r);
      subRows.set(sk, slist);
    }
  }
  const canGroupCopy = !cmp.records && cols.length >= 2 && cols.some((c) => c.editable);
  const heading = (cls, key, text, counts, color, what, extra = null) => el("tr", { class: cls }, el("td", { colspan: span },
    el("span", { class: "cmp-fold", role: "button", tabindex: "0", "aria-expanded": String(!cmp.folded.has(key)), "data-fold": key, title: `Click to fold or open the ${what}`, style: { "--c": color } },
      `${cmp.folded.has(key) ? "⏵" : "⏷"} ${text}`),
    el("span", { class: "small weak" }, `   ${counts}`),
    extra));
  const body = [], marks = [];
  let lastTab = null, lastGroup = "", lastSub = "";
  j.rows.forEach((r, i) => {
    const [tk, gk] = foldKeys(r);
    if (r.tab !== lastTab) {
      const [n, d] = tally.get(tk);
      const tabBtn = canGroupCopy ? el("button", {
        class: "small cmp-group-copy",
        type: "button",
        "aria-haspopup": "menu",
        "aria-expanded": "false",
        title: `Copy all shown rows in ${r.tab} from one column to another`,
        onclick: (e) => {
          e.stopPropagation();
          const grpRows = tabRows.get(tk) || [];
          if (!grpRows.length) return;
          const keys = grpRows.map((x) => x.key);
          openCopyPairMenu(e.currentTarget, j.cols, (from, tos) => {
            for (const to of tos) act("copy_rows", cmpWhere({ from: cmpColTuple(from), to: cmpColTuple(to), keys }));
          });
        },
      }, "Copy tab ▾") : null;
      body.push(heading("cmp-tabhead", tk, r.tab, `${n} settings · ${d} differ`, r.color, "tab", tabBtn));
      lastTab = r.tab;
      lastGroup = "";
      lastSub = "";
    }
    const tabClosed = cmp.folded.has(tk);
    if (!tabClosed && r.group !== lastGroup) {
      const [n, d] = tally.get(gk);
      const grpBtn = canGroupCopy ? el("button", {
        class: "small cmp-group-copy",
        type: "button",
        "aria-haspopup": "menu",
        "aria-expanded": "false",
        title: `Copy all shown rows in ${r.group} from one column to another`,
        onclick: (e) => {
          e.stopPropagation();
          const grpRows = groupRows.get(gk) || [];
          if (!grpRows.length) return;
          const keys = grpRows.map((x) => x.key);
          openCopyPairMenu(e.currentTarget, j.cols, (from, tos) => {
            for (const to of tos) act("copy_rows", cmpWhere({ from: cmpColTuple(from), to: cmpColTuple(to), keys }));
          });
        },
      }, "Copy group ▾") : null;
      body.push(heading("cmp-grouphead", gk, r.group, `${n} · ${d} differ`, r.color, "group", grpBtn));
      lastGroup = r.group;
      lastSub = "";
    }
    const groupClosed = cmp.folded.has(gk);
    const sk = subFoldKey(r);
    if (!tabClosed && !groupClosed) {
      if (sk && r.sub_group !== lastSub) {
        const [sn, sd] = tally.get(sk);
        const subBtn = canGroupCopy ? el("button", {
          class: "small cmp-group-copy cmp-subgroup-copy",
          type: "button",
          "aria-haspopup": "menu",
          "aria-expanded": "false",
          title: `Copy all shown rows in ${r.sub_group} from one column to another`,
          onclick: (e) => {
            e.stopPropagation();
            const grpRows = subRows.get(sk) || [];
            if (!grpRows.length) return;
            const keys = grpRows.map((x) => x.key);
            openCopyPairMenu(e.currentTarget, j.cols, (from, tos) => {
              for (const to of tos) act("copy_rows", cmpWhere({ from: cmpColTuple(from), to: cmpColTuple(to), keys }));
            });
          },
        }, "Copy section ▾") : null;
        body.push(heading("cmp-subhead", sk, r.sub_group, `${sn} · ${sd} differ`, r.color, "section", subBtn));
        lastSub = r.sub_group;
      } else if (!sk) {
        lastSub = "";
      }
    }
    if (tabClosed || groupClosed || (sk && cmp.folded.has(sk))) {
      // a folded row is not drawn but keeps its mark, so the change map and the cursor still count it
      marks.push(foldedMark(r));
      return;
    }
    marks.push(r.mark);
    body.push(renderRow(r, i));
  });
  const table = el("table", { class: "egrid cmp" }, el("thead", {}, head), el("tbody", {}, ...body));
  // build defaults matching the header's th count: Setting, optional 3-way, then gap+col pairs
  const cmpDefaults = [200];
  if (threeCol) cmpDefaults.push(80);
  cols.forEach((_, i) => { if (i > 0) cmpDefaults.push(48); cmpDefaults.push(180); });
  wireTableGrips(table, gripKey, cmpDefaults, "cmp-gap");
  const fold = (e) => {
    const k = e.target.closest("[data-fold]");
    if (!k) return false;
    const key = k.dataset.fold, focused = document.activeElement === k;
    if (cmp.folded.has(key)) cmp.folded.delete(key); else cmp.folded.add(key);
    redrawCompare();
    if (focused) {
      const again = [...document.querySelectorAll("#content [data-fold]")].find((x) => x.dataset.fold === key);
      if (again) again.focus();
    }
    return true;
  };
  const activateCell = (td, isKey) => {
    const tr = td.closest("tr[data-i]");
    if (!tr || td.dataset.c === undefined) return false;
    const i = Number(tr.dataset.i), ci = Number(td.dataset.c);
    if (!Number.isInteger(i) || !Number.isInteger(ci) || !j.rows[i]) return false;
    if (!isKey) cmpSelectCursor(j, i);
    if (td.classList.contains("take")) cmpPick(j, j.rows[i], ci, td);
    return true;
  };
  table.addEventListener("click", (e) => {
    if (fold(e)) return;
    if (e.target.closest(".cmp-arrow, button, a, input, select")) return;
    const td = e.target.closest("td.cmp-v[data-c]");
    if (td) activateCell(td, false);
  });
  table.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" && e.key !== " ") return;
    if (fold(e)) { e.preventDefault(); return; }
    const td = e.target.closest("td.cmp-v.take[data-c]");
    if (td && e.target === td) { e.preventDefault(); activateCell(td, true); }
  });
  cmpMenus(table, (target) => {
    const th = target.closest("th[data-c]");
    if (th) return headMenu(Number(th.dataset.c));
    const td = target.closest("td[data-c]"), tr = target.closest("tr[data-i]");
    return td && tr ? cellMenu(j.rows[Number(tr.dataset.i)], Number(td.dataset.c)) : [];
  });
  return { table, marks };
}

/** The matrix: a header with each column's name, its lock (B and Base) and how many rows differ (`cmpHead`); then
 *  per tab and group a heading that folds, with its counts, and a row per setting shown. Also each
 *  row's mark for the change map, folded rows included. */
function cmpTable(j) {
  const cols = j.cols;
  const at = cmpHeadAt(cols);
  if (cmp.head) cmp.head = { col: cmpColId(cols[at]), i: at };
  return buildCmpTable({
    j,
    cols,
    gripKey: "cmp_matrix",
    threeCol: !!j.three,
    headCell: (c, i) => cmpHead(j, c, i, i === at),
    renderRow: (r, i) => cmpRow(j, r, i),
    headMenu: (c) => cmpHeadMenu(j, c),
    cellMenu: (r, c) => cmpCellMenu(j, r, c),
    foldedMark: (r) => (r.mark === "conflict" ? "differs" : r.mark),
  });
}

/** Whether row `r`'s setting lives in set `section`, as the editor's `kept_in`: the live settings hold the live ones
 *  (`live`, false for a setting only the memories keep), a memory the ones the memories keep (`in_sets`). */
function keptIn(r, section) {
  return section === 0 ? r.live !== false : !!r.in_sets;
}

/** One setting's row: its name (the record on hover), its three-way tag, and per column its value,
 *  filled where it differs from the baseline or was edited, with the copy arrows between columns. */
function cmpRow(j, r, i) {
  const tag = r.three && j.three ? j.three.tags[r.three] : null;
  // the name is a link, as the window's: it opens the setting in Edit, in the first column of file A that keeps it
  const intoIdx = j.cols.findIndex((c, ci) => c.src === "a" && r.cells[ci] && r.cells[ci].stored !== false && r.cells[ci].present !== false);
  const into = intoIdx >= 0 ? j.cols[intoIdx] : j.cols.find((c) => c.src === "a" && keptIn(r, c.section));
  const section = into ? into.section : 0;
  const openMode = into && into.mode ? into.mode : null;
  // where it is kept, in the editor's words (the record in Expert mode only)
  const canOpenEdit = !!((j.files && j.files.a) || (state && state.file));
  const helpTip = typeof settingHoverHelp === "function" ? settingHoverHelp(r) : (r.help || "");
  const linkTitle = [helpTip, r.where, canOpenEdit ? "Click to open it in Edit" : null].filter(Boolean).join("\n\n");
  const link = el("span", { class: canOpenEdit ? "cmp-link" : null, title: linkTitle }, r.name);
  // the setting's key and each cell's column (`data-ctl`) let the keyboard's place be found again once the compare is
  // drawn anew with the cell's new value (its words, which name the value, change)
  const tr = el("tr", { "data-i": String(i), "data-key": r.key, class: cmp.cursor === i ? "cmp-cursor" : null },
    el("td", { class: "cmp-name" }, canOpenEdit ? pressable(link, () => cmpOpenInEdit(r, section, openMode)) : link, r.mode ? el("span", { class: "cmp-mode-chip", title: "Which shooting mode's copy this row shows" }, r.mode) : null),
    j.three ? el("td", {}, tag ? el("span", { class: "cmp-tag " + r.three, title: tag[1] }, tag[0]) : null) : null);
  r.cells.forEach((c, ci) => {
    if (ci > 0) tr.append(cmpGap(j, r, ci));
    const colMeta = j.cols[ci] || {};
    const stored = c.stored !== false && c.present !== false;
    // the full text of a value cut short, and why a number has no name yet (`why`), on hover
    // an edit says what it was; a value of A or B that can change says a click changes it (`editable`)
    const otherSysNote = c.other_system ? `Value belongs to ${c.other_system}, not this column's video system` : null;
    const sharedNote = c.shared_with && c.shared_with.length ? `Uses the same camera record as ${c.shared_with.join(", ")}` : null;
    const missingNote = !stored && colMeta.mode ? `Not kept in ${colMeta.mode}` : null;
    const title = !stored
      ? missingNote
      : [c.text_full, otherSysNote, c.inactive_why, c.why, c.was !== undefined ? `was ${c.was || "(empty)"}` : null, sharedNote, c.editable ? "Click to change this value; right-click for more" : null].filter(Boolean).join("\n\n") || null;
    const span = el("span", { class: !stored || c.inactive ? "weak" : null, title }, c.text);
    if (c.text_full) span.dataset.full = c.text_full;
    const td = el("td", { class: "cmp-v" + (c.edited ? " edited" : c.inactive ? " inactive" : c.differs ? " diff" : "") + (c.editable ? " take" : ""), "data-c": String(ci), "data-ctl": "c" + ci, "data-cell-key": r.key, "data-col": cmpColId(colMeta) },
      span, c.other_system ? el("span", { class: "cmp-sys-chip warn", title: otherSysNote }, c.other_system) : null);
    if (c.editable) {
      td.setAttribute("role", "button");
      td.setAttribute("tabindex", "0");
      td.setAttribute("aria-label", `${r.name}, ${colMeta.name}: ${c.text}. Change`);
    }
    tr.append(td);
  });
  return tr;
}

/** The narrow cell between two columns (the window's `gap_cell`): an arrow into each editable column (A or B)
 *  that can take the other column's value in this row; a column keeps the arrow's place when it
 *  gets none, so the arrows stay in line down the table. */
function cmpGap(j, r, ci) {
  const left = j.cols[ci - 1], right = j.cols[ci];
  const [intoL, intoR] = r.arrows[ci - 1];
  const td = el("td", { class: "cmp-gap" });
  const inner = el("div", { class: "cmp-gap-inner" });
  for (const [slot, on, glyph, from, to] of [[left.editable, intoL, "←", right, left], [right.editable, intoR, "→", left, right]]) {
    if (!slot) continue;
    const what = `Put the value from ${from.name} into ${to.name}`;
    const destCls = to.src === "b" ? " to-b" : to.src === "base" ? " to-base" : " to-a";
    inner.append(on
      ? el("button", { class: "cmp-arrow" + destCls, title: what, "aria-label": what, onclick: () => act("copy", cmpWhere({ from: cmpColTuple(from), to: cmpColTuple(to), key: r.key })) }, glyph)
      : el("span", { class: "cmp-arrow empty" }));
  }
  td.append(inner);
  return td;
}

/** A cell's menu: copy its value into any other editable column shown (A or B), or all of them; Revert an edited
 *  value; Open in Edit for A; nothing for a value not stored. */
function cmpCellMenu(j, r, ci) {
  const c = j.cols[ci], cell = r && r.cells[ci];
  const stored = !!cell && cell.stored !== false && cell.present !== false;
  if (!stored) return [];
  const sec = cell.section !== undefined ? cell.section : c.section;
  const cellKey = cell.key || r.key;
  // a value cut short in its cell, in full (a touch screen shows no hover text)
  const whole = cell.text_full && cell.text_full !== cell.text ? [cell.text_full, "-"] : [];
  // a set where the setting is view only outside Expert mode (`locked`, the editor's) takes no copy
  const targets = j.cols.filter((t, ti) => {
    if (!t.editable || cmpColEq(t, c)) return false;
    const tCell = r.cells && r.cells[ti];
    const tStored = tCell ? (tCell.stored !== false && tCell.present !== false) : keptIn(r, t.section);
    if (!tStored) return false;
    const tSec = tCell && tCell.section !== undefined ? tCell.section : t.section;
    const tKey = (tCell && tCell.key) || r.key;
    if (t.src === c.src && tSec === sec && tKey === cellKey) return false;
    if (tCell && tCell.locked) return false;
    if (!t.mode && (r.locked || []).includes(t.section)) return false;
    return true;
  });
  const canCopy = targets.length > 0;
  // a column of file A also opens the setting in Edit, in that column's set and mode
  const open = c.src === "a" ? [[`Open in Edit: ${c.name}`, "Open this setting in Edit, in this column's set", () => cmpOpenInEdit(r, sec, c.mode || null)]] : [];
  // a value that can change: the picker, as a click on the cell opens it
  if (cell.editable) {
    const rowIdx = j._rowIndex && j._rowIndex.has(r.key) ? j._rowIndex.get(r.key) : j.rows.indexOf(r);
    const td = document.querySelector(`#content tr[data-i="${rowIdx}"] td[data-c="${ci}"]`);
    open.unshift(["Change…", "Choose another value here, as in Edit", () => cmpPick(j, r, ci, td)]);
  }
  if (!canCopy && c.editable && !cell.edited && !cell.put_back) return [...whole, ...open];
  const from = cmpColTuple(c);
  const items = [...whole];
  if (canCopy) {
    items.push(`Copy ${r.name} from ${c.name}`);
    for (const t of targets) {
      const at = j.cols.findIndex((x) => cmpColEq(x, t));
      items.push([`${at < ci ? "◀︎" : "▶︎"} ${t.name}`, `Put this value into ${t.name}`, () => act("copy", cmpWhere({ from, to: cmpColTuple(t), key: r.key }))]);
    }
    if (targets.length > 1) {
      const allA = targets.every((t) => t.src === "a"), allB = targets.every((t) => t.src === "b");
      const allLabel = allA ? `All of A (${targets.length} columns)` : allB ? `All of B (${targets.length} columns)` : `Copy to all (${targets.length} columns)`;
      items.push([allLabel, `Put this value into ${targets.map((t) => t.name).join(", ")}`,
        () => act("copy", cmpWhere({ from, to: targets.map(cmpColTuple), key: r.key }))]);
    }
    items.push("-");
  }
  items.push(...open);
  if (c.editable && cell.edited) items.push(["Revert", null, () => act("revert", { target: sec, key: cellKey, src: c.src })]);
  if (c.editable && cell.put_back) items.push([cell.put_back, null, () => act("restore", { target: sec, key: cellKey, src: c.src })]);
  if (!c.editable) {
    items.push(c.src === "base" ? "Base file is read-only." : (j.files && j.files[c.src] && j.files[c.src].view_only) || "This file is view only.");
  }
  return items;
}

/** The compare's picker for an editable cell of A or B (`c.editable`), as the window's: the setting as the page's
 *  rows draw it in that column's set (`compare_cell`), with the same control, under the cell. A change goes through
 *  "set" (with `col`), so linked records, edit marks, undo and write checks follow. Base cells are read-only. */
function wireCmpPickerTrap(box) {
  box.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      cmpPickClose();
      return;
    }
    if (e.key === "Tab") {
      const all = [...box.querySelectorAll(FOCUSABLE)].filter((x) => !x.hidden && (!x.getClientRects || x.getClientRects().length > 0));
      if (!all.length) { e.preventDefault(); return; }
      const i = all.indexOf(document.activeElement);
      if (e.shiftKey && i <= 0) { e.preventDefault(); all[all.length - 1].focus(); }
      else if (!e.shiftKey && (i === all.length - 1 || i < 0)) { e.preventDefault(); all[0].focus(); }
    }
  });
}

async function cmpPick(j, r, ci, td) {
  const c = j.cols[ci], cell = r.cells[ci];
  const cellKey = (cell && cell.key) || r.key;
  const colTuple = cmpColTuple(c);
  cmpHideMenu();
  if (typeof hideMyMenu === "function") hideMyMenu(false);
  if (!c || !c.editable || !cell || !cell.editable) return;
  const was = cmp.pick;
  cmpPickClose();
  if (was && was.key === cellKey && cmpColEq(was.col, colTuple)) return; // a second click closes it
  const rect = td ? td.getBoundingClientRect() : { left: 8, bottom: 80 };
  const box = el("div", { class: "cmp-picker", role: "dialog", "aria-label": `${r.name}, ${c.name}` });
  wireCmpPickerTrap(box);
  document.body.append(box);
  cmp.pick = { box, key: cellKey, mainKey: r.key, ci, col: colTuple, colId: cmpColId(c), name: c.name, x: rect.left, y: rect.bottom + 2, keys: true, from: td, focused: false };
  placeAt(box, cmp.pick.x, cmp.pick.y);
  // its row stays shown while it is changed or reverted here, even once it no longer differs
  cmp.kept = r.key;
  await cmpPickRefresh();
}

let cmpPickSeq = 0;

/** Build an inline 2-column searchable + categorized option browser for high-option cells in Compare. */
function buildCmpFuncBrowser(r) {
  const options = r.options || [];
  const cats = r.categories || [];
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
  const wrap = el("div", { class: "cmp-picker-browser" },
    el("div", { class: "fp-search" }, searchIn, countEl),
    el("div", { class: "fp-body" }, railEl, listEl));

  const renderRail = () => {
    const wasInRail = !!(document.activeElement && railEl.contains(document.activeElement));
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
    if (wasInRail) {
      const onBtn = railEl.querySelector(".fp-cat-btn.on");
      if (onBtn) onBtn.focus({ preventScroll: true });
    }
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
          if (r.editable && v !== r.value) await cmpPickSet(r, { value: v });
          else cmpPickClose();
        },
      }, text);
    });
    listEl.replaceChildren(...btns);
  };

  searchIn.addEventListener("input", () => { query = searchIn.value; renderList(); });
  wrap.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && e.target === searchIn) {
      const firstOpt = listEl.querySelector("button.fp-opt:not(:disabled)");
      if (firstOpt) { e.preventDefault(); e.stopPropagation(); firstOpt.click(); }
      return;
    }
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const opts = [...listEl.querySelectorAll("button.fp-opt:not(:disabled)")];
    if (!opts.length) return;
    e.preventDefault();
    const i = opts.indexOf(document.activeElement);
    const next = e.key === "ArrowDown" ? (i < 0 ? 0 : (i + 1) % opts.length) : (i <= 0 ? opts.length - 1 : i - 1);
    opts[next].focus({ preventScroll: true });
  });
  renderRail();
  renderList();
  return wrap;
}

/** The picker drawn again from the setting as it is now; closed when the editor no longer offers it. */
async function cmpPickRefresh() {
  const p = cmp.pick;
  if (!p) return;
  if (!p.mem && cmp.last && Array.isArray(cmp.last.rows) && p.mainKey !== undefined && typeof p.ci === "number") {
    const ri = cmp.last._rowIndex ? cmp.last._rowIndex.get(p.mainKey) : undefined;
    const cr = ri !== undefined ? cmp.last.rows[ri] : cmp.last.rows.find((x) => x.key === p.mainKey);
    const cell = cr && cr.cells && cr.cells[p.ci];
    if (cell && cell.key) p.key = cell.key;
  }
  const seq = ++cmpPickSeq;
  let j;
  try {
    j = await api("compare_cell", {
      target: p.col[1],
      key: p.key,
      ...(p.col[0] === "b" ? { src: "b" } : {}),
      ...(p.col[2] ? { mode: p.col[2] } : {}),
    });
  } catch (e) {
    if (seq !== cmpPickSeq) return;
    if (e instanceof CodeError) { lostAccess(e); return; }
    cmpPickClose();
    failed(e);
    return;
  }
  if (seq !== cmpPickSeq || cmp.pick !== p || !j || !j.row) return;
  const mark = focusMark(p.box);
  const rowWithCol = { ...j.row, col: p.col };
  const row = drawRow(rowWithCol);
  const inlineCat = !!(j.row.editable && j.row.kind === "choice" && !j.row.tree
    && Array.isArray(j.row.categories) && j.row.categories.length >= 2
    && Array.isArray(j.row.options) && j.row.options.length >= 15);
  const plainChoiceList = !!(j.row.editable && j.row.kind === "choice" && !j.row.tree && !inlineCat
    && Array.isArray(j.row.options) && j.row.options.length);
  p.box.classList.toggle("cmp-picker-cat", inlineCat);
  const browser = inlineCat ? buildCmpFuncBrowser(rowWithCol) : null;
  let choiceList = null;
  if (plainChoiceList) {
    const btns = j.row.options.map(([v, label, seen, help]) => {
      const isCur = v === j.row.value;
      const [text, title] = optionWords(j.row, v, label, seen === false && !isCur, help);
      return el("button", {
        type: "button",
        class: "sel" + (isCur ? " on" : ""),
        role: "option",
        "aria-selected": String(isCur),
        "data-ctl": "value",
        title,
        onclick: async () => {
          if (v !== j.row.value) await cmpPickSet(rowWithCol, { value: v });
          else cmpPickClose();
        },
      }, text);
    });
    choiceList = el("div", { class: "cmp-choice-list", role: "listbox", "aria-label": j.row.name }, ...btns);
    choiceList.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Home" || e.key === "End") {
        e.preventDefault();
        e.stopPropagation();
        const i = btns.indexOf(document.activeElement);
        const nextIdx = e.key === "Home" ? 0
          : e.key === "End" ? btns.length - 1
          : e.key === "ArrowDown" ? (i < 0 ? 0 : (i + 1) % btns.length)
          : (i <= 0 ? btns.length - 1 : i - 1);
        btns[nextIdx].focus({ preventScroll: false });
      }
    });
  }
  const plainHeader = plainChoiceList ? el("div", { class: "set-row" },
    el("strong", {}, j.row.name),
    Array.isArray(j.row.categories) && j.row.categories.length >= 2
      ? el("button", {
          class: "small fp-browse-btn",
          type: "button",
          title: "Browse options by camera category",
          onclick: (ev) => openFuncPicker(rowWithCol, ev.currentTarget),
        }, "Browse…")
      : null,
    j.row.changed ? el("button", { class: "small", type: "button", onclick: () => act("revert", { target: rowTarget(rowWithCol), key: rowWithCol.key, src: p.col[0] }) }, "Revert") : null,
    j.row.put_back ? el("button", { class: "small", type: "button", "data-put-back": "", title: j.row.put_back_why || undefined, onclick: () => act("restore", { target: rowTarget(rowWithCol), key: rowWithCol.key, src: p.col[0] }) }, j.row.put_back) : null) : null;
  // why a value is not in the choice, as the window's in-place choice says it: the values held back (hidden_words, in
  // Expert mode) and those the menus never offer (not_offered_lines)
  const held = expOpt(state.prefs, "expert_tech_details") && j.row.hidden_words ? [el("div", { class: "small weak" }, j.row.hidden_words)] : [];
  const why = [...held, ...(j.row.not_offered || []).map((n) => el("div", { class: "small note", title: n.title || undefined }, n.text))];
  p.box.replaceChildren(el("div", { class: "small weak" }, p.name), plainChoiceList ? plainHeader : row, plainChoiceList ? choiceList : browser, ...why);
  placeAt(p.box, p.x, p.y);
  if (mark) focusAgain(p.box, mark);
  else if (!p.focused) {
    const first = (inlineCat && p.box.querySelector(".cmp-picker-browser .fp-search-in"))
      || (plainChoiceList && (p.box.querySelector(".cmp-choice-list button.on") || p.box.querySelector(".cmp-choice-list button")))
      || p.box.querySelector('[data-ctl="value"]')
      || p.box.querySelector(FOCUSABLE);
    if (first) first.focus({ preventScroll: true });
  }
  p.focused = true;
}

/** The compare's picker closed; the focus, if it was in it, back on the cell it was opened from (when still shown). */
function cmpPickClose() {
  const p = cmp.pick;
  cmp.pick = null;
  if (!p) return;
  if (typeof closeFuncPicker === "function") closeFuncPicker(false);
  const inside = p.box.contains(document.activeElement) || document.activeElement === document.body;
  p.box.remove();
  if (inside) {
    if (p.from && document.contains(p.from)) {
      if (p.from.tagName === "TD" && !p.from.hasAttribute("tabindex")) p.from.setAttribute("tabindex", "-1");
      p.from.focus({ preventScroll: true });
    } else if (p.colId) {
      const again = document.querySelector(`#content td[data-cell-key="${CSS.escape(p.mainKey || p.key)}"][data-col="${CSS.escape(p.colId)}"]`);
      if (again) again.focus({ preventScroll: true });
    }
  }
}

/** A change from the picker: "set" with the cell's column (its row stays shown where it was: `kept`), and a choice
 *  from a plain list closes the picker as the window's final choice does (an option with a choice of its own, a
 *  number and a text keep it open, drawn again with the compare). */
function cmpPickSet(r, body) {
  const final = r.kind === "choice" && !r.tree;
  return act("set", { target: rowTarget(r), key: r.key, col: r.col, ...body }, null, {
    done: (j) => { if (final) cmpPickClose(); if (j && j.message) toast(j.message); },
    undo: () => cmpPickRefresh(),
  });
}

/** A column header's menu: Make baseline, Move left/right, Remove column, and copy every row shown into any editable column. */
function cmpHeadMenu(j, i) {
  const c = j.cols[i];
  const items = [];
  if (i > 0) {
    items.push(["Make baseline", null, () => {
      const k = cmp.cols.findIndex((x) => cmpColEq(x, c));
      if (k > 0) [cmp.cols[0], cmp.cols[k]] = [cmp.cols[k], cmp.cols[0]];
      cmp.cursor = null;
      maybeDraw();
    }]);
    items.push(["Move left", "Move this column one position to the left", () => cmpReorder(i, -1)]);
  }
  if (i + 1 < j.cols.length) {
    items.push(["Move right", "Move this column one position to the right", () => cmpReorder(i, 1)]);
  }
  items.push(["Remove column", null, () => { cmp.cols = cmp.cols.filter((x) => !cmpColEq(x, c)); cmp.cursor = null; maybeDraw(); }]);
  const filtered = j.shown < j.total || cmpFilter() !== "all" || !!cmp.q || cmp.entry !== "all";
  for (const t of j.cols.filter((col) => col.editable && !cmpColEq(col, c))) {
    items.push([`Copy all shown rows to ${t.name}`, null, () => act("copy_rows", cmpWhere({ from: cmpColTuple(c), to: cmpColTuple(t), keys: j.rows.map((r) => r.key) }))]);
    if (filtered || j.cols.length >= 2) {
      items.push([`Copy ALL settings to ${t.name}`, (state && state.copy_all_tip) || "Copy every setting across all menus", () => act("copy_rows", cmpWhere({ from: cmpColTuple(c), to: cmpColTuple(t), all: true, include_per_body: cmpIncludePerBody }))]);
    }
  }
  return items;
}

let cmpMenuBox = null;    // a cell's or a column header's menu, while it is open
let cmpMenuAt = 0;        // when it opened (a second right-click or hold right after does not open another)
let cmpMenuFrom = null;   // the control it was opened from, to give the focus back to

/** The menu closed; `focusBack`: the focus goes back where it was opened from (Escape, or an item chosen with the
 *  keyboard). A column header it was opened from says its menu is closed (`aria-expanded`). */
function syncWebPopupOpenClass() {
  const app = $("app");
  if (!app) return;
  const open = !!(
    (typeof cmpMenuBox !== "undefined" && cmpMenuBox)
    || document.querySelector(".cmp-menu, .cmp-picker, .func-picker, .popmenu.tile-picker, #moremenu:not([hidden]), #mymenu:not([hidden])")
    || (typeof cmp !== "undefined" && cmp.pick)
    || (typeof activeMainTilePicker !== "undefined" && activeMainTilePicker)
    || (typeof activeFuncPicker !== "undefined" && activeFuncPicker)
  );
  app.classList.toggle("popup-open", open);
}

function cmpHideMenu(focusBack = false) {
  if (cmpMenuBox) cmpMenuBox.remove();
  cmpMenuBox = null;
  const from = cmpMenuFrom;
  cmpMenuFrom = null;
  if (from && from.getAttribute && from.getAttribute("aria-expanded") === "true") from.setAttribute("aria-expanded", "false");
  syncWebPopupOpenClass();
  if (focusBack && from && document.contains(from)) {
    if (from.tagName === "TD" && !from.hasAttribute("tabindex")) from.setAttribute("tabindex", "-1");
    from.focus({ preventScroll: true });
  }
}

/** A menu at (x, y), as the window's right-click menu: [label, hover, action] items, plain lines
 *  (strings) and separators ("-"). Opened with a mouse or the keyboard, the focus moves to its first item; `from` is
 *  what it was opened from (a column header opened by a click, else what had the focus), which an item chosen with the
 *  keyboard gives the focus back to, so the compare drawn anew keeps it there (`drawContent`). */
function cmpShowMenu(x, y, items, touch, from = document.activeElement) {
  cmpHideMenu();
  while (items.length && items[items.length - 1] === "-") items.pop();
  if (!items.length) return;
  const box = el("div", { class: "cmp-menu", role: "menu" }, ...items.map((it) => {
    if (it === "-") return el("hr");
    if (typeof it === "string") return el("div", { class: "small weak cmp-menu-label" }, it);
    const opts = it[3] || {};
    const btn = el("button", {
      role: "menuitem",
      class: opts.on ? "on" : null,
      "aria-checked": opts.on ? "true" : null,
      title: opts.off || it[1],
      onclick: () => {
        if (saysWhy(btn)) return;
        const from = cmpMenuFrom;
        cmpHideMenu(true);
        it[2](from);
      },
      onkeydown: heldKey,
    }, el("span", { class: "menu-lbl" }, plain(it[0])), opts.key ? el("span", { class: "menu-key" }, opts.key) : null);
    if (opts.off) greyOut(btn, opts.off);
    return btn;
  }));
  box.addEventListener("keydown", (e) => {
    const items = [...box.querySelectorAll("button:not(:disabled)")];
    const i = items.indexOf(document.activeElement);
    if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Home" || e.key === "End") {
      if (!items.length) return;
      e.preventDefault();
      e.stopPropagation();
      const nextIdx = e.key === "Home" ? 0
        : e.key === "End" ? items.length - 1
        : e.key === "ArrowDown" ? (i < 0 ? 0 : (i + 1) % items.length)
        : (i <= 0 ? items.length - 1 : i - 1);
      items[nextIdx].focus({ preventScroll: false });
      if (items[nextIdx].scrollIntoView) items[nextIdx].scrollIntoView({ block: "nearest" });
    } else if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault();
      e.stopPropagation();
      const bar = cmpMenuFrom && cmpMenuFrom.closest && cmpMenuFrom.closest(".bar");
      if (bar) {
        const triggers = [...bar.querySelectorAll('[aria-haspopup="menu"]:not(:disabled)')].filter((n) => !n.hidden && !n.classList.contains("folded") && n.offsetParent !== null);
        const ti = triggers.indexOf(cmpMenuFrom);
        if (ti >= 0 && triggers.length > 1) {
          const nextTrig = triggers[(ti + (e.key === "ArrowRight" ? 1 : -1) + triggers.length) % triggers.length];
          cmpHideMenu(false);
          nextTrig.focus({ preventScroll: true });
          nextTrig.click();
        }
      }
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      cmpHideMenu(true);
    } else if (e.key === "Tab") {
      cmpHideMenu(true);
    }
  });
  document.body.append(box);
  placeAt(box, x, y);
  // the finger lifted after a touch and hold does not choose the item under it
  if (touch) {
    box.style.pointerEvents = "none";
    setTimeout(() => { box.style.pointerEvents = ""; }, 450);
  } else {
    const first = box.querySelector("button:not(:disabled):not(.off)") || box.querySelector("button:not(:disabled)");
    if (first) first.focus({ preventScroll: true });
  }
  cmpMenuBox = box;
  cmpMenuAt = Date.now();
  cmpMenuFrom = from;
  if (from && from.getAttribute && from.getAttribute("aria-haspopup") === "menu") from.setAttribute("aria-expanded", "true");
  syncWebPopupOpenClass();
}

/** The keyboard on a column header drawn no more (the columns cut down to one, so no header row): it goes to the
 *  column picker's toggle of that column, from where it is put back, else to the picker's first toggle. */
function cmpFocusFallback(mark) {
  const fb = cmp.focusFallback;
  cmp.focusFallback = null;
  const content = $("content");
  if (!content) return;
  const lost = !document.activeElement || document.activeElement === document.body || !content.contains(document.activeElement);
  if (!lost) return;
  if (fb === "preset-first" || (mark && mark.part === "cmp-clear")) {
    const first = content.querySelector(".cmp-presets button:not(:disabled)");
    if (first) { first.focus({ preventScroll: true }); return; }
  }
  if (fb && fb.kind === "extra") {
    const extras = [...content.querySelectorAll(".cmp-extra-col:not(:disabled)")];
    const pick = extras[fb.idx] || extras[fb.idx - 1]
      || [...content.querySelectorAll(".cmp-pick button:not(:disabled)")].pop()
      || content.querySelector(".cmp-presets button:not(:disabled)");
    if (pick) pick.focus({ preventScroll: true });
  }
}

function cmpHeadGone(mark) {
  cmpFocusFallback(mark);
  if (!mark || mark.key !== CMP_HEAD || $("content").contains(document.activeElement)) return;
  const toggles = [...$("content").querySelectorAll(".cmp-pick button")];
  const to = (cmp.head && toggles.find((b) => b.dataset.col === cmp.head.col)) || toggles[0];
  if (to) to.focus({ preventScroll: true });
}

/** A column's header: its name, its lock (B and Base) and how many rows differ, as a button that opens the column's
 *  menu (Make baseline, Move left/right, Remove column, Copy all shown rows), as a right-click or a touch and hold on
 *  it does too; its name to a screen reader says all three in words. The header row is one Tab stop (a roving tabindex:
 *  0 on the header `cmp.head` names, -1 on the others), and the arrows move along it (`cmpHeadKey`). */
function cmpHead(j, c, i, on) {
  const count = i === 0 ? "baseline" : `${j.counts[i]} differ`;
  const ro = c.src === "base" ? ", read-only" : ", view only";
  const secInfo = (j.all_sections || j.sections || []).find(([sec]) => sec === c.section);
  const secLong = secInfo ? secInfo[2] : c.name;
  let baseTip = c.mode ? `${c.mode} · ${cmpSecTip(c.section, secLong)}` : cmpSecTip(c.section, secLong);
  if (c.empty) baseTip += ` (Not set up)\n${emptySlotTip()}`;
  const canDrag = (j.cols || []).length >= 2;
  const headTip = canDrag ? `${baseTip}\nDrag header to reorder` : baseTip;
  const emptyWord = c.empty ? " (Not set up)" : "";
  const b = el("button", { class: "cmp-head", title: headTip, draggable: canDrag ? "true" : null, tabindex: on ? "0" : "-1", "data-ctl": on ? "head" : null, "data-col": cmpColId(c),
    "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": `${c.name}${emptyWord}${c.editable ? "" : ro}: ${count}` },
  el("span", { class: "cmp-src-" + c.src }, c.name),
  c.empty ? el("span", { class: "cmp-empty-chip", title: emptySlotTip() }, "Not set up") : null,
  (j.mixed_systems && c.system) ? el("span", { class: "cmp-sys-chip", title: "Video system this file was saved under" }, c.system) : null, cmpLock(c), el("span", { class: "cmp-head-chev", "aria-hidden": "true" }, " ▾"), el("span", { class: "small weak cmp-count" }, count));
  b.addEventListener("click", () => cmpHeadOpen(j, i, b));
  b.addEventListener("keydown", (e) => cmpHeadKey(e, b));
  // a header that takes the focus any other way (a right-click, a screen reader's cursor) takes the stop with it, so
  // the compare drawn anew finds it again
  b.addEventListener("focus", () => cmpHeadStop(b));
  if (canDrag) {
    b.addEventListener("dragstart", (e) => {
      cmpDragFrom = i;
      cmpHideMenu();
      const th = b.closest("th");
      if (th) th.classList.add("cmp-dragging");
      if (e.dataTransfer) {
        e.dataTransfer.effectAllowed = "move";
        e.dataTransfer.setData("text/x-camset-col", String(i));
      }
    });
    b.addEventListener("dragend", () => {
      cmpDragFrom = null;
      for (const th of document.querySelectorAll("#content th.cmp-col")) th.classList.remove("cmp-dragging", "cmp-drop-left", "cmp-drop-right");
    });
  }
  return b;
}

/** A column header's keys: ← and → move to the header beside it (stopping at either end), Home and End to the first
 *  and the last; the header moved to takes the row's Tab stop. Enter and Space are the button's own: they click it,
 *  as on every button of the page (Space on its release), which opens its menu. */
function cmpHeadKey(e, b) {
  if (e.altKey || e.ctrlKey || e.metaKey) return;
  const all = [...b.closest("tr").querySelectorAll("button.cmp-head")];
  const i = all.indexOf(b);
  const to = { ArrowLeft: i - 1, ArrowRight: i + 1, Home: 0, End: all.length - 1 }[e.key];
  if (to === undefined) return;
  e.preventDefault();
  const next = all[Math.max(0, Math.min(all.length - 1, to))];
  cmpHeadStop(next);
  next.focus();
}

/** The header row's Tab stop on header `b`, and kept for its column (`cmp.head`) through the compare drawn anew. */
function cmpHeadStop(b) {
  for (const x of b.closest("tr").querySelectorAll("button.cmp-head")) {
    x.setAttribute("tabindex", x === b ? "0" : "-1");
    if (x === b) x.dataset.ctl = "head";
    else x.removeAttribute("data-ctl");
  }
  cmp.head = { col: b.dataset.col, i: Number(b.closest("th").dataset.c) };
}

/** A column header's menu under it (a click, Enter or Space on it); a second click on the header closes it. */
function cmpHeadOpen(j, i, b) {
  // the finger lifted after a touch and hold, or a click right after the one that opened it, opens no other
  if (cmpMenuBox && Date.now() - cmpMenuAt < 700) return;
  if (cmpMenuBox && cmpMenuFrom === b) {
    cmpHideMenu(true);
    return;
  }
  cmpHeadStop(b);
  const r = b.getBoundingClientRect();
  cmpShowMenu(r.left, r.bottom + 2, cmpHeadMenu(j, i), false, b);
}

/** Enter or Space held down where a menu was opened (a column header) repeats onto the menu's first item, which takes
 *  the focus: a repeat chooses nothing. */
function heldKey(e) {
  if (e.repeat && (e.key === "Enter" || e.key === " ")) e.preventDefault();
}

/** Right-click, or touch and hold, in the matrix opens the menu `menuFor(target)` gives, if any. */
function cmpMenus(table, menuFor) {
  const recent = () => cmpMenuBox && Date.now() - cmpMenuAt < 700;
  table.addEventListener("contextmenu", (e) => {
    const items = menuFor(e.target);
    if (!items.length) return;
    e.preventDefault();
    const from = (e.target && e.target.closest && e.target.closest("td, th, button, [tabindex]")) || e.target;
    if (!recent()) cmpShowMenu(e.clientX, e.clientY, items, false, from);
  });
  let hold = null;
  const cancel = () => { if (hold) clearTimeout(hold.timer); hold = null; };
  table.addEventListener("pointerdown", (e) => {
    cancel();
    if (e.pointerType !== "touch") return;
    const { clientX: x, clientY: y, target } = e;
    hold = { x, y, timer: setTimeout(() => {
      hold = null;
      const items = menuFor(target);
      const from = (target && target.closest && target.closest("td, th, button, [tabindex]")) || target;
      if (items.length && !recent()) cmpShowMenu(x, y + 8, items, true, from);
    }, 500) };
  });
  table.addEventListener("pointermove", (e) => { if (hold && Math.hypot(e.clientX - hold.x, e.clientY - hold.y) > 10) cancel(); });
  table.addEventListener("pointerup", cancel);
  table.addEventListener("pointercancel", cancel);
}

/** The next (1) or previous (-1) difference from the cursor, round at either end (the window's F3). */
function cmpStep(d) {
  if (view.mode !== "compare" || cmp.records || !cmp.last) return;
  const rows = cmpDiffRows();
  if (!rows.length) return;
  const c = cmp.cursor;
  let pos;
  if (c === null) pos = d > 0 ? 0 : rows.length - 1;
  else if (d > 0) {
    pos = rows.findIndex((i) => i > c);
    if (pos < 0) pos = 0;
  } else {
    pos = rows.length - 1;
    while (pos >= 0 && rows[pos] >= c) pos -= 1;
    if (pos < 0) pos = rows.length - 1;
  }
  cmpJump(rows[pos]);
}

/** The cursor on row i: its tab and group opened, the row outlined and brought to the middle. */
function cmpJump(i) {
  const r = cmp.last && cmp.last.rows && cmp.last.rows[i];
  if (!r || cmp.records) return;
  const [tk, gk] = foldKeys(r);
  const sk = subFoldKey(r);
  cmp.cursor = i;
  if (cmp.folded.has(tk) || cmp.folded.has(gk) || (sk && cmp.folded.has(sk))) {
    cmp.folded.delete(tk);
    cmp.folded.delete(gk);
    if (sk) cmp.folded.delete(sk);
    redrawCompare();
  } else {
    for (const x of document.querySelectorAll("#content tr.cmp-cursor")) x.classList.remove("cmp-cursor");
    const tr = document.querySelector(`#content tr[data-i="${i}"]`);
    if (tr) tr.classList.add("cmp-cursor");
    const at = $("cmp-at");
    if (at) setText(at, cmpAtText());
    cmpMapCursor();
    cmpUpdateCopyButtons(cmp.last);
  }
  const tr = document.querySelector(`#content tr[data-i="${i}"]`);
  if (tr) tr.scrollIntoView({ block: "center", inline: "nearest" });
}

/** The compare drawn again from its last answer (a fold, the cursor), where it was scrolled to, the focus kept on the
 *  same control (`focusMark`: a column header, a cell, Next). */
function redrawCompare() {
  if (view.mode !== "compare" || cmp.records || !cmp.last) return;
  const keep = keepScroll();
  const mark = focusMark($("content"));
  $("content").replaceChildren(...drawCompare());
  keep();
  focusAgain($("content"), mark);
  cmpFocusFallback(mark);
}

/** The change map at the right (the window's minimap): a mark per row, folded ones too, differences
 *  orange, edits brighter, conflicts red, the rows on screen framed and the cursor marked; null hides it. */
function cmpMap(marks) {
  const m = $("cmp-map");
  cmp.marks = marks || [];
  m.hidden = !marks;
  if (!marks) {
    if (cmpWatcher) cmpWatcher.disconnect();
    cmpSeen.clear();
    return;
  }
  const n = marks.length;
  let cv = m.querySelector("canvas");
  if (!cv) cv = el("canvas", { style: { position: "absolute", inset: "0", width: "100%", height: "100%", pointerEvents: "none" } });
  const frame = m.querySelector("span") || el("span", { hidden: true });
  m.replaceChildren(cv, frame);
  const ctx = cv.getContext && cv.getContext("2d");
  if (ctx && n > 0) {
    const cs = getComputedStyle(m);
    const colors = {
      differs: cs.getPropertyValue("--cmp-map-diff").trim() || "#be8228",
      edited: cs.getPropertyValue("--cmp-map-edit").trim() || "#ffa500",
      conflict: cs.getPropertyValue("--cmp-map-conflict").trim() || "#f06e64",
    };
    const w = Math.max(10, m.clientWidth || 14);
    const h = Math.max(40, Math.min(2048, m.clientHeight || 400));
    cv.width = w;
    cv.height = h;
    ctx.clearRect(0, 0, w, h);
    const rowH = Math.max(1, h / n);
    for (let i = 0; i < n; i++) {
      const k = marks[i];
      if (k === "same") continue;
      ctx.fillStyle = colors[k] || colors.differs;
      ctx.fillRect(0, (i / n) * h, w, rowH);
    }
  }
  cmpMapCursor();
  cmpPlaceMap();
}

function cmpMapCursor() {
  const m = $("cmp-map"), n = cmp.marks.length;
  let b = m.querySelector("b");
  if (cmp.cursor === null || cmp.cursor >= n) {
    if (b) b.remove();
    return;
  }
  if (!b) {
    b = el("b");
    m.append(b);
  }
  b.style.top = `${(cmp.cursor / n) * 100}%`;
  b.style.height = `max(2px, ${100 / n}%)`;
}

/** The change map runs from the top of the page to the status bar, as the window's right-hand panel. */
let cmpPlacing = false;
function cmpPlaceMap() {
  if (cmpPlacing) return;
  cmpPlacing = true;
  requestAnimationFrame(() => {
    cmpPlacing = false;
    const m = $("cmp-map");
    if (m.hidden || $("bar-compare").hidden) return;
    const c = $("central"), box = c.getBoundingClientRect();
    const top = Math.max(0, box.top) + 4;
    const bottom = Math.min(innerHeight, $("statusbar").getBoundingClientRect().top) - 4;
    m.style.top = `${top}px`;
    m.style.height = `${Math.max(40, bottom - top)}px`;
    // beside the page's own scroll bar, not over it
    m.style.right = `${Math.max(0, innerWidth - box.right) + Math.max(0, c.offsetWidth - c.clientWidth) + 5}px`;
  });
}

/** The rows on screen, for the change map's frame. */
function cmpWatch(table) {
  if (cmpWatcher) cmpWatcher.disconnect();
  cmpSeen.clear();
  if (!("IntersectionObserver" in window)) return;
  cmpWatcher = new IntersectionObserver((entries) => {
    for (const e of entries) {
      const i = Number(e.target.dataset.i);
      if (e.isIntersecting) cmpSeen.add(i); else cmpSeen.delete(i);
    }
    const f = $("cmp-map").querySelector("span"), n = cmp.marks.length;
    if (!f) return;
    if (!cmpSeen.size || !n) {
      f.hidden = true;
      return;
    }
    let a = Infinity, b = -1;
    for (const i of cmpSeen) { a = Math.min(a, i); b = Math.max(b, i); }
    f.hidden = false;
    f.style.top = `${(a / n) * 100}%`;
    f.style.height = `${((b + 1 - a) / n) * 100}%`;
  });
  for (const tr of table.querySelectorAll("tr[data-i]")) cmpWatcher.observe(tr);
}

/** The compare's record map (the window's `records_matrix`): every record in the file order of the
 *  baseline column, unmapped ones in amber; a setting's name opens it in Edit mode. */
function drawCompareRecords() {
  const j = cmp.last;
  cmpMap(null);
  const out = [cmpPicker(j, false),
    el("p", { class: "small weak" }, "Records in file order of the first column (the baseline); cells that differ from it are highlighted; unmapped records in amber. Click a setting to open it."),
    el("hr")];
  if (!j.cols.length) return [...out, el("p", {}, "Pick at least one column.")];
  const base = j.cols[0];
  const head = el("tr", {}, el("th", {}, "Offset"), el("th", {}, "Record"), el("th", {}, "Shape"), el("th", {}, "Setting"),
    ...j.cols.map((c) => el("th", { class: "cmp-col" }, el("span", { class: "cmp-src-" + c.src }, c.name), cmpLock(c))));
  const rows = j.rows.map((r) => {
    const s = r.setting;
    const mono = (t) => el("td", { class: "cmp-mono" + (s ? "" : " cmp-amber") }, t);
    return el("tr", {}, mono(r.offset), mono(r.id), mono(r.shape),
      s ? el("td", {}, pressable(el("span", { class: "cmp-link", title: `${s.tab} > ${s.group}\n${s.note}` }, s.name), () => cmpOpenSetting(s, base.section)))
        : el("td", { class: "cmp-amber", title: j.unmapped_words }, "— unmapped —"),
      ...r.cells.map((c, i) => {
        const chars = [...c.text];
        const long = chars.length > 28;
        return el("td", { class: "cmp-v" + (i > 0 && c.differs ? " diff" : "") },
          el("span", { class: "cmp-mono", title: long ? c.text : null }, long ? chars.slice(0, 28).join("") + "…" : c.text));
      }));
  });
  const cmpRecTable = el("table", { class: "egrid cmp" }, el("thead", {}, head), el("tbody", {}, ...rows));
  wireTableGrips(cmpRecTable, "cmp_records", [80, 100, 100, 200, ...j.cols.map(() => 140)]);
  return [...out, el("div", { class: "cmp-scroll" }, cmpRecTable)];
}

/** A setting of the record map opened in Edit mode, in the baseline column's set, as the window opens it: where the
 *  Menu shows it, its group and details unfolded and its row in view, found by its key (`openSetting`). */
async function cmpOpenSetting(s, section) {
  const was = view.target;
  if (state.targets.some(([i]) => i === section)) view.target = section;
  cmp.back = { page: "tab", q: "" };
  cmpSetMode("edit");
  const at = await openSetting(s);
  // another set: the Menu column's counts follow once the page is drawn (asked before, the state's answer would race
  // the page's own request and could have it dropped)
  if (view.target !== was) refresh();
  return at;
}

/** A row's "Open in Edit" (its name, or a value's menu in a column of file A), as the window's: Edit on that setting in
 *  `section` (the live settings when that set does not keep it), its tab shown with its group and details unfolded and
 *  the row in view (`openSetting`), and "← Back to Compare" at the head of the tab while it stays there. Only edited
 *  is turned off when it would hide the setting. */
async function cmpOpenInEdit(r, section, mode = null) {
  cmpHideMenu();
  // the column's set where it keeps the setting, as the window opens it: one of file A's columns Compare shows (another
  // camera menu's memory set too, which the Editing row of the menu shown does not offer), or one the Editing row offers
  const keeps = !!mode || keptIn(r, section);
  const isFileA = (c) => (c.src ? c.src === "a" : !!c.editable);
  const known = ((cmp.last && cmp.last.cols) || []).some((c) => isFileA(c) && c.section === section) || state.targets.some(([i]) => i === section);
  // one only the memories keep, asked for in a set that does not keep it: the first memory of file A among the columns
  const memory = r.live === false ? ((cmp.last && cmp.last.cols) || []).find((c) => isFileA(c) && c.section !== 0) : null;
  const target = keeps && known ? section : memory ? memory.section : 0;
  const ci = ((cmp.last && cmp.last.cols) || []).findIndex((c) => isFileA(c) && c.section === target && (!mode || c.mode === mode));
  const edited = ci >= 0 ? (!!r.cells[ci] && r.cells[ci].edited) : (r.cells || []).some((cell) => !!cell.edited);
  if (view.only && !edited) {
    view.only = false;
    $("only").checked = false;
  }
  view.target = target;
  cmp.from = { key: r.key, tab: r.open_tab || r.tab, target };
  cmp.back = { page: "tab", q: "" };
  cmpSetMode("edit");
  // in the camera's menu Compare showed it in, its row there (`open_menu`, `open_key`)
  const modeCellKey = mode && mode !== r.open_menu && ci >= 0 && r.cells[ci] && r.cells[ci].key;
  await openSetting({
    tab: r.tab,
    group: r.group,
    open_group: r.open_group,
    open_tab: r.open_tab,
    open_sub: r.open_sub,
    open_menu: mode || r.open_menu,
    ...(mode && mode !== r.open_menu ? { key: modeCellKey || r.key } : { open_key: r.open_key, key: r.key }),
  });
}

/** Whether Edit still shows what "Open in Edit" opened: that setting's tab, in that set. */
function cmpFromHere() {
  return !!cmp.from && view.mode === "edit" && pageName() === "tab" && view.tab === cmp.from.tab && view.target === cmp.from.target;
}

/** "← Back to Compare" at the head of the tab "Open in Edit" opened, while it is shown (`cmpFromHere`). */
function cmpBackButton() {
  return cmpFromHere() ? el("button", { title: "Return to Compare, on the row this setting was opened from", onclick: cmpBackToCompare }, plain("← Back to Compare")) : null;
}

/** "← Back to Compare": Compare again, the row the setting was opened from under the cursor and in view. */
function cmpBackToCompare() {
  const f = cmp.from;
  cmp.from = null;
  if (!f) return;
  cmp.goKey = f.key;
  cmpSetMode("compare");
}

/** F3 / Shift+F3 (and Alt+↓ / Alt+↑) step through the differences; Alt+← / Alt+→ copy on cursor row unless a field has the keyboard;
 *  Escape closes a cell's menu. True when the key was taken. */
function cmpKey(e) {
  if (e.key === "Escape" && cmpMenuBox) {
    e.preventDefault();
    cmpHideMenu(true);
    return true;
  }
  if (e.key === "Escape" && cmp.pick) {
    e.preventDefault();
    cmpPickClose();
    return true;
  }
  if (view.mode !== "compare" || cmp.records || !state || (!state.file && !(state.compare && state.compare.b))) return false;
  const a = document.activeElement;
  if (a && (a.tagName === "INPUT" || a.tagName === "TEXTAREA" || a.tagName === "SELECT" || a.isContentEditable)) return false;
  if (e.altKey && !e.ctrlKey && !e.metaKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
    e.preventDefault();
    cmpToolbarCopy(e.key === "ArrowLeft" ? -1 : 1);
    return true;
  }
  const next = (e.key === "F3" && !e.shiftKey) || (e.altKey && !e.ctrlKey && !e.metaKey && e.key === "ArrowDown");
  const prev = (e.key === "F3" && e.shiftKey) || (e.altKey && !e.ctrlKey && !e.metaKey && e.key === "ArrowUp");
  if (!next && !prev) return false;
  e.preventDefault();
  cmpStep(next ? 1 : -1);
  return true;
}

/** Files dropped on the page, as on the window: with no file open the first opens, any other is
 *  compared as file B; an encrypted Sony CASE FTP file opens the FTP unlock dialog without disturbing A or B. */
async function cmpDrop(files) {
  for (const f of files) {
    await openMaybeFtpFile(f, async (file) => {
      if (!state.file && !(state.compare && state.compare.b)) await act("open", {}, file);
      else if (await act("open_b", {}, file)) cmpSetMode("compare");
    });
  }
}

let cmpSearchTimer = null;

// the change map: a click, or a drag, jumps to that row
let cmpMapRow = null;
function cmpMapAt(e) {
  const m = $("cmp-map"), n = cmp.marks.length;
  if (!n) return;
  const r = m.getBoundingClientRect();
  if (cmpMapRow === null) requestAnimationFrame(() => { const i = cmpMapRow; cmpMapRow = null; cmpJump(i); });
  cmpMapRow = Math.max(0, Math.min(n - 1, Math.floor(((e.clientY - r.top) / r.height) * n)));
}


// --- Compare ---

// The Compare mode, as the window's: file A beside file B and a base file, any of their sets as
// columns (the first is the baseline), the rows that differ highlighted, arrows and menus that put a
// value into file A, the three-way tags and merge, a difference cursor and the change map. The
// columns, filters, folds and cursor are the page's own; every copy is an edit of the open file.

let cmpWatcher = null;      // what watches which rows are on screen, for the change map's frame
const cmpSeen = new Set();  // the rows on screen, by index

/** "Only rows that differ" and "Show raw values": the page's choice, else the window's. */
function cmpOnly() {
  return cmp.only ?? !!(state && state.compare && state.compare.only_diff_default);
}
function cmpRaw() {
  return cmp.raw ?? !!(state && state.compare && state.compare.show_raw);
}

/** What the compare asks the editor for: the page's columns, search, entry of the Menu column, camera menu (the set
 *  edited opens on its own: `target`) and filters. */
function cmpBody() {
  return { cols: cmp.cols || [], q: cmp.q, entry: cmp.entry, target: view.target, only_diff: cmpOnly(), raw: cmpRaw(), three: cmp.three, keep: cmp.kept };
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
  // the entry the editor showed: the one asked for while the Menu column lists it, else All settings
  if (typeof j.entry === "string") cmp.entry = j.entry;
  if (cmp.cursor !== null && cmp.cursor >= j.rows.length) cmp.cursor = null;
  if (cmp.goKey !== null) {
    const i = j.rows.findIndex((r) => r.key === cmp.goKey);
    cmp.goKey = null;
    if (i >= 0) {
      const r = j.rows[i];
      for (const k of foldKeys(r)) cmp.folded.delete(k);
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
  if (!on) return;
  drawCompareBar(s, f);
  if (!f && !(s.compare && s.compare.b)) cmpMap(null);
  cmpPlaceMap();
}

/** The page's columns follow the files as the window's do: file B opened (from this page, the window
 *  or another page) starts "A against B" in the set the page edits, the base first when one is open
 *  (`open_compare`); a base opened becomes the baseline (`open_base`); a file closed, or a set no
 *  longer shown, takes its columns with it (`prune_cols`). */
function cmpSync(s) {
  const c = s.compare || { b: null, base: null, cols: [] };
  const files = { a: s.file ? s.file.name : null, b: c.b ? c.b.name : null, base: c.base ? c.base.name : null };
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
    cmp.session = "files";
    cmp.liveModes = null;
    cmp.liveSlot = null;
    cmp.only = null;
    cmp.cursor = null;
  } else if (files.base && files.base !== was.base) {
    const sec = cmp.cols.length ? cmp.cols[0][1] : t;
    cmp.cols = [["base", sec], ...cmp.cols.filter(([src]) => src !== "base")];
    if (files.a && !cmp.cols.some(([src]) => src === "a")) cmp.cols.push(["a", sec]);
    if (files.b && !cmp.cols.some(([src]) => src === "b")) cmp.cols.push(["b", sec]);
    cmp.session = "files";
    cmp.liveModes = null;
    cmp.liveSlot = null;
    cmp.only = null;
    cmp.records = false;
    cmp.cursor = null;
  }
  if (cmp.liveSrc === "b" && !files.b) cmp.liveSrc = "a";
  if (cmp.liveSrc === "a" && !files.a && files.b) cmp.liveSrc = "b";
  if (was && was.base && !files.base) cmp.three = "all";
  cmp.files = files;
  // the sets a column can show: every camera menu's (`column_sets`), though the Editing row offers the menu's own
  const sets = new Set(s.column_sets || s.targets.map(([i]) => i));
  cmp.cols = cmp.cols.filter(([src, sec]) => (src === "base" ? !!files.base : src === "b" ? !!files.b : !!s.file) && sets.has(sec));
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
  const total = (state && (state.total_edits ?? state.edits)) || 0;
  if (total && !(await ask("Close all files", `Closing all open files discards ${total} unsaved edit(s).`, "Close all files"))) return;
  await act("close_all", { discard: true });
}

function readFromCameraB() {
  replaceActFor("b", "read_b", {}, null, "Read camera into file B", (n, f) => `Reading the camera replaces file B and its ${unsavedNoun(n, f)} in the editor.`, "Read anyway");
}

function cmpLiveModeList() {
  const all = ((state && state.menus) || []).map((m) => m.name);
  if (!cmp.liveModes || !cmp.liveModes.length) return all;
  const kept = cmp.liveModes.filter((m) => all.includes(m));
  return kept.length ? kept : all;
}

function cmpCsvPayload() {
  if (cmp.session === "live_modes" && state && (state.menus || []).length >= 2) {
    return {
      body: { live_modes: true, src: cmp.liveSrc, slot: cmp.liveSlot, modes: cmpLiveModeList(), only_diff: cmpOnly(), include_mode_only: cmp.liveIncludeOnly, raw: cmpRaw(), q: cmp.q, entry: cmp.entry },
      name: "live_modes.csv",
    };
  }
  return {
    body: { target: view.target, compare: true, cols: cmp.cols, only_diff: cmpOnly(), raw: cmpRaw(), q: cmp.q, entry: cmp.entry },
    name: "compare.csv",
  };
}

function cmpTopMenuItems() {
  const s = state || {};
  const c = s.compare || {};
  const items = [];
  if (s.file && c.b) items.push(["Swap A ↔ B", "Swap file A and file B in place (keeps edits on both)", () => act("swap_ab")]);
  const liveReady = cmp.session === "live_modes" && (s.menus || []).length >= 2 && cmpLiveModeList().length >= 2;
  if (liveReady || (cmp.cols || []).length >= 2) {
    const csv = cmpCsvPayload();
    items.push(["Export CSV…", "Download the comparison as a spreadsheet", () => downloadAnswer("csv", csv.body, csv.name)]);
  }
  items.push(["📂 Backups…", "Open a backup saved earlier", () => toggleWindow("backups")]);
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
    items.push("-", [`Download ${label}`, `Download file ${label} with its edits`, () => downloadFile(src)]);
    if (!f.send_blocked) items.push(["⬆ Write to camera…", `Write file ${label} to the camera after an acceptance check`, () => openSend(src)]);
    if (s.history || (f.changes && f.editable)) {
      items.push("-");
      if (s.history) items.push(["🕓 Edit history…", "Open session edit history across A and B", () => toggleWindow("history")]);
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

function drawCompareBar(s, f) {
  const c = s.compare || { b: null, base: null };
  const bar = $("bar-compare");
  const key = JSON.stringify([
    f && [f.name, f.model, f.saved, f.badge, f.changes, f.edit_anyway_in_desktop],
    c.b && [c.b.name, c.b.model, c.b.saved, c.b.badge, c.b.changes, c.b.edit_anyway_in_desktop],
    c.base, c.video_note, c.firmware_note,
  ]);
  if (bar.dataset.key !== key) {
    bar.dataset.key = key;
    const none = () => el("span", { class: "weak" }, "none");
    // a badge and its Describe for support… name their file to a screen reader, as A, B and the base each have one
    const who = { a: "file A", b: "file B", base: "the base file" };
    const badge = (b, src) => (!b ? [] : [firmwareBadge(b, who[src]), b.kind === "ok" ? null : describeButton(src, who[src])]);
    const file = (x, src) => (x ? [
      el("strong", { class: "cmp-src-" + src, title: `${x.model}${x.saved ? " · saved " + x.saved : ""}` }, x.name),
      x.changes ? el("span", { class: "cmp-dirty", title: `${x.changes} unsaved edit(s)` }, `(${x.changes})`) : null,
      ...badge(x.badge, src),
      x.edit_anyway_in_desktop ? editAnywayInDesktop() : null,
    ] : [none()]);
    $("cmp-a").replaceChildren(...file(f, "a").filter(Boolean));
    $("cmp-b").replaceChildren(...file(c.b, "b").filter(Boolean));
    $("cmp-base").replaceChildren(...file(c.base, "base").filter(Boolean));
    for (const e of bar.querySelectorAll(".cmp-base")) e.hidden = !(c.b || c.base);
    const letters = !(c.b || c.base) ? [] : [
      c.base ? el("span", { class: "cmp-src-base" }, `Base = ${c.base.name}`) : null,
      f ? el("span", { class: "cmp-src-a" }, `A = ${f.name}`) : null,
      c.b ? el("span", { class: "cmp-src-b" }, `B = ${c.b.name}`) : null,
      // file B or the base from another firmware of this camera: the window's line, in normal-size text
      c.firmware_note ? el("strong", { class: "warn" }, plain(`⚠ ${c.firmware_note}`)) : null,
      c.video_note ? el("span", { class: "small warn" }, c.video_note) : null].filter(Boolean);
    $("cmp-letters").replaceChildren(...letters);
    $("cmp-letters").hidden = !letters.length;
  }
  $("b-swap").hidden = !(c.b && f);
  greyOut($("b-swap"), !(c.b && f) ? "Open both file A and file B to swap them." : "");
  const isLive = cmp.session === "live_modes" && (s.menus || []).length >= 2;
  greyOut($("b-csv-cmp"), !(f || c.b) ? "Open a file first: there is nothing to export yet."
    : isLive ? (cmpLiveModeList().length < 2 ? "Pick at least two modes first: the export is the comparison as shown." : "")
      : (cmp.cols || []).length < 2 ? "Pick at least two columns first: the export is the comparison as shown." : "");
  $("cmp-only").checked = cmpOnly();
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

/** The column picker (the window's `column_picker`): a row per open file, a toggle per set, named with its file's
 *  letter to a screen reader ("B Live"), as each file's row has the same sets. */
function cmpPicker(j) {
  const c = state.compare || {};
  const f = state.file;
  const files = [["base", "Base", c.base && c.base.name], ["a", "A", f && f.name], ["b", "B", c.b && c.b.name]].filter(([, , name]) => !!name);
  return el("div", {}, ...files.map(([src, letter, name]) => el("div", { class: "cmp-pick" },
    el("strong", { class: "cmp-src-" + src }, `${letter} ${name || ""}:`),
    ...j.sections.map(([sec, short, long]) => {
      const on = (cmp.cols || []).some((x) => x[0] === src && x[1] === sec);
      return el("button", { class: "sel" + (on ? " on" : ""), title: long, "aria-label": `${letter} ${short}`, "aria-pressed": String(on), "data-col": `${src}:${sec}`, onclick: () => {
        cmp.cols = on ? cmp.cols.filter((x) => !(x[0] === src && x[1] === sec)) : [...cmp.cols, [src, sec]];
        cmp.cursor = null;
        maybeDraw();
      } }, short);
    }))));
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

/** Build the Beyond Compare–style `Copy all ▾` menu items for Files & Memories Compare. */
function cmpCopyAllItems(j) {
  const items = [];
  const filtered = j.shown < j.total || cmpOnly() || !!cmp.q || cmp.entry !== "all" || (j.three && cmp.three !== "all");
  const editableTargets = (j.cols || []).filter((c) => c.editable);
  if (editableTargets.length && (j.cols || []).length >= 2) {
    items.push("Compare columns");
    for (const from of j.cols) {
      for (const to of editableTargets) {
        if (from.src === to.src && from.section === to.section) continue;
        if (filtered) {
          items.push([`Copy shown rows (${j.rows.length}): ${from.name} → ${to.name}`,
            `Copy the ${j.rows.length} shown setting(s) from ${from.name} into ${to.name}`,
            () => act("copy_rows", cmpWhere({ from: [from.src, from.section], to: [to.src, to.section], keys: j.rows.map((r) => r.key) }))]);
          items.push([`Copy ALL settings: ${from.name} → ${to.name}`,
            `Copy every setting from ${from.name} into ${to.name}`,
            () => act("copy_rows", cmpWhere({ from: [from.src, from.section], to: [to.src, to.section], all: true }))]);
        } else {
          items.push([`Copy all settings (${j.rows.length}): ${from.name} → ${to.name}`,
            `Copy all ${j.rows.length} setting(s) from ${from.name} into ${to.name}`,
            () => act("copy_rows", cmpWhere({ from: [from.src, from.section], to: [to.src, to.section], keys: j.rows.map((r) => r.key) }))]);
        }
      }
    }
  }
  const canWholeSets = (j.editable_a ?? j.editable) && j.dial && j.dial.length && j.whole_sets && j.whole_sets.length;
  if (canWholeSets) {
    if (items.length) items.push("-");
    const c = state && state.compare;
    const hasMulti = !!(c && (c.b || c.base));
    items.push(hasMulti ? "Dial Memories (File A)" : "Dial Memories");
    const filter = cmp.q || cmp.entry !== "all" ? { q: cmp.q, entry: cmp.entry } : null;
    for (const b of j.whole_sets) {
      items.push([b.recall, b.recall_tip, () => copySet("recall", b.section, b.recall, filter)]);
      items.push([b.register, b.register_tip, () => copySet("register", b.section, b.register, filter)]);
    }
    if (filter) {
      items.push([`${wholeSets.onlyShown ? "✓ " : ""}Only the rows shown (Recall / Register)`,
        "Off: entire memory set. On: only the rows matching the current search or category.",
        () => { wholeSets.onlyShown = !wholeSets.onlyShown; redrawCompare(); }]);
    }
  }
  return items;
}

/** Beyond Compare–style session switcher when the camera definition lists at least two shooting-mode menus. */
function cmpSessionBar() {
  const menus = (state && state.menus) || [];
  if (menus.length < 2) return null;
  const label = `Shooting Modes (${menus.map((m) => m.name).join(" | ")})`;
  const pickSession = (sess) => () => {
    if (cmp.session === sess) return;
    cmpHideMenu();
    cmpPickClose();
    cmp.session = sess;
    cmp.cursor = null;
    if (sess === "live_modes" && (!cmp.liveModes || !cmp.liveModes.length)) {
      cmp.liveModes = menus.map((m) => m.name);
    }
    drawSide();
    maybeDraw();
  };
  const sideBtn = selButton(cmp.session !== "live_modes", "Side by Side", pickSession("files"));
  sideBtn.title = "Compare any open files or saved Memories side by side in any columns";
  const modesBtn = selButton(cmp.session === "live_modes", label, pickSession("live_modes"));
  modesBtn.title = "Compare shooting-mode menus side by side within one file (Live current settings, or a saved Memory slot)";
  return el("div", { class: "cmp-session-bar" },
    el("strong", {}, "Compare:"),
    sideBtn,
    modesBtn);
}

/** Build `Copy all ▾` menu items for Shooting Modes comparison. */
function cmpLiveCopyAllItems(j) {
  if (!j.editable || (j.cols || []).length < 2) return [];
  const setOpt = (j.set_options || []).find(([o]) => o === (j.slot ?? null));
  const items = [setOpt ? `Shooting modes · ${setOpt[1]}` : "Shooting modes"];
  const slot = j.slot ?? null;
  const filtered = j.shown < j.total || cmpOnly() || !!cmp.q || cmp.entry !== "all";
  const allModes = j.cols.map((c) => c.mode);
  const shownKeys = (j.rows || []).map((r) => r.key);
  for (const fromCol of j.cols) {
    for (const toCol of j.cols) {
      if (fromCol.mode === toCol.mode) continue;
      if (filtered) {
        items.push([`Copy shown rows (${j.rows.length}): ${fromCol.name} → ${toCol.name}`,
          `Copy the ${j.rows.length} shown setting(s) from ${fromCol.name} into ${toCol.name}`,
          () => act("copy_live_mode", { src: j.src, slot, from_mode: fromCol.mode, to_mode: toCol.mode, keys: shownKeys, modes: allModes })]);
        items.push([`Copy ALL settings: ${fromCol.name} → ${toCol.name}`,
          `Copy every shared setting with mode copies from ${fromCol.name} into ${toCol.name}`,
          () => act("copy_live_mode", { src: j.src, slot, from_mode: fromCol.mode, to_mode: toCol.mode, all: true, modes: allModes })]);
      } else {
        items.push([`Copy all settings (${j.rows.length}): ${fromCol.name} → ${toCol.name}`,
          `Copy all ${j.rows.length} setting(s) from ${fromCol.name} into ${toCol.name}`,
          () => act("copy_live_mode", { src: j.src, slot, from_mode: fromCol.mode, to_mode: toCol.mode, keys: shownKeys, modes: allModes })]);
      }
    }
  }
  return items;
}

/** Column header menu for Shooting Modes comparison. */
function cmpLiveHeadMenu(j, i) {
  const c = j.cols[i];
  const slot = j.slot ?? null;
  const allModes = j.cols.map((x) => x.mode);
  const items = [];
  if (i > 0) {
    items.push(["Make baseline", null, () => {
      const next = allModes.slice();
      [next[0], next[i]] = [next[i], next[0]];
      cmp.liveModes = next;
      cmp.cursor = null;
      maybeDraw();
    }]);
  }
  items.push(["Remove column", null, () => {
    cmp.liveModes = allModes.filter((m) => m !== c.mode);
    cmp.cursor = null;
    maybeDraw();
  }]);
  if (j.editable) {
    const filtered = j.shown < j.total || !!cmp.q || cmp.entry !== "all";
    const shownKeys = (j.rows || []).map((r) => r.key);
    for (const t of j.cols.filter((col) => col.mode !== c.mode)) {
      items.push([`Copy all shown rows to ${t.name}`, null,
        () => act("copy_live_mode", { src: j.src, slot, from_mode: c.mode, to_mode: t.mode, keys: shownKeys, modes: allModes })]);
      if (filtered) {
        items.push([`Copy ALL settings to ${t.name}`, null,
          () => act("copy_live_mode", { src: j.src, slot, from_mode: c.mode, to_mode: t.mode, all: true, modes: allModes })]);
      }
    }
  }
  return items;
}

function cmpLiveHead(j, c, i, on) {
  const count = i === 0 ? "baseline" : `${j.counts[i]} differ`;
  const ro = ", view only";
  const b = el("button", { class: "cmp-head", tabindex: on ? "0" : "-1", "data-ctl": on ? "head" : null, "data-col": `mode:${c.mode}`,
    "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": `${c.name}${j.editable ? "" : ro}: ${count}` },
  el("span", { class: "cmp-src-" + j.src }, c.name),
  j.editable ? null : el("span", { class: "small weak", title: "This file is view only" }, " 🔒"),
  el("span", { class: "cmp-head-chev", "aria-hidden": "true" }, " ▾"),
  el("span", { class: "small weak cmp-count" }, count));
  b.addEventListener("click", () => {
    if (cmpMenuBox && Date.now() - cmpMenuAt < 700) return;
    if (cmpMenuBox && cmpMenuFrom === b) { cmpHideMenu(true); return; }
    cmpHeadStop(b);
    const r = b.getBoundingClientRect();
    cmpShowMenu(r.left, r.bottom + 2, cmpLiveHeadMenu(j, i), false, b);
  });
  b.addEventListener("keydown", (e) => cmpHeadKey(e, b));
  b.addEventListener("focus", () => cmpHeadStop(b));
  return b;
}

async function cmpLivePick(j, r, ci, td) {
  const c = j.cols[ci], cell = r.cells[ci], sec = cell && cell.section !== undefined ? cell.section : 0;
  cmpHideMenu();
  if (!j.editable || !cell || !cell.present || !cell.editable) return;
  const was = cmp.pick;
  cmpPickClose();
  if (was && was.key === cell.key && was.col[0] === j.src && was.col[1] === sec && was.name === c.name) return;
  const rect = td ? td.getBoundingClientRect() : { left: 8, bottom: 80 };
  const box = el("div", { class: "cmp-picker", role: "dialog", "aria-label": `${r.name}, ${c.name}` });
  document.body.append(box);
  cmp.pick = { box, key: cell.key, col: [j.src, sec], name: c.name, x: rect.left, y: rect.bottom + 2, keys: keyboardFocus(), from: td, focused: false };
  placeAt(box, cmp.pick.x, cmp.pick.y);
  cmp.kept = r.key;
  await cmpPickRefresh();
}

function cmpLiveCellMenu(j, r, ci) {
  const c = j.cols[ci], cell = r && r.cells[ci];
  if (!cell || !cell.present) return [];
  const sec = cell.section ?? 0;
  const slot = j.slot ?? null;
  const allModes = j.cols.map((x) => x.mode);
  const items = [];
  if (cell.text_full && cell.text_full !== cell.text) items.push(cell.text_full, "-");
  const copyTargets = j.editable ? j.cols.filter((t, ti) => ti !== ci && r.cells[ti].present && (r.cells[ti].key !== cell.key || (r.cells[ti].section ?? 0) !== sec) && !r.cells[ti].lock) : [];
  if (copyTargets.length) {
    items.push(`Copy ${r.name} from ${c.name}`);
    for (const t of copyTargets) {
      const ti = j.cols.indexOf(t);
      items.push([`${ti < ci ? "◀︎" : "▶︎"} ${t.name}`, `Put this value into ${t.name}`,
        () => act("copy_live_mode", { src: j.src, slot, from_mode: c.mode, to_mode: t.mode, key: r.key, modes: allModes })]);
    }
    items.push("-");
  }
  if (cell.editable) {
    const td = document.querySelector(`#content tr[data-i="${j.rows.indexOf(r)}"] td[data-c="${ci}"]`);
    items.push(["Change…", "Choose another value here", () => cmpLivePick(j, r, ci, td)]);
  }
  if (j.src === "a") {
    items.push([`Open in Edit (${c.name})`, "Open this setting in Edit", () => {
      if (state && (state.menus || []).some((m) => m.name === c.mode)) view.menu = c.mode;
      cmpOpenInEdit({ ...r, open_key: cell.key, open_menu: c.mode }, sec);
    }]);
  }
  if (j.editable && cell.edited) items.push(["Revert", null, () => act("revert", { target: sec, key: cell.key, src: j.src })]);
  if (j.editable && cell.put_back) items.push([cell.put_back, null, () => act("restore", { target: sec, key: cell.key, src: j.src })]);
  if (j.src === "a" && r.share_switch && r.share_switch.editable) {
    items.push("-", [`Switch ${r.share_switch.name} to ${r.share_switch.next_label}`, null,
      () => act("set", { target: sec, key: r.share_switch.key, value: r.share_switch.next_value })]);
  }
  return items;
}

function cmpLiveRow(j, r, i) {
  const allModes = j.cols.map((c) => c.mode);
  const slot = j.slot ?? null;
  const canOpenEdit = j.src === "a";
  const linkTitle = [
    r.where,
    r.share_switch ? `${r.share_switch.name}: ${r.share_switch.now_label}` : null,
    canOpenEdit ? "Click to open it in Edit" : null,
  ].filter(Boolean).join("\n");
  const openEdit = () => {
    if (r.first_mode && state && (state.menus || []).some((m) => m.name === r.first_mode)) view.menu = r.first_mode;
    cmpOpenInEdit(r, r.section ?? 0);
  };
  const link = el("span", { class: canOpenEdit ? "cmp-link" : null, title: linkTitle }, r.name);
  const tr = el("tr", { "data-i": String(i), "data-key": r.key, class: cmp.cursor === i ? "cmp-cursor" : null },
    el("td", { class: "cmp-name" }, canOpenEdit ? pressable(link, openEdit) : link));
  r.cells.forEach((cell, ci) => {
    if (ci > 0) {
      const left = j.cols[ci - 1], right = j.cols[ci];
      const [intoL, intoR] = r.arrows[ci - 1];
      const td = el("td", { class: "cmp-gap" });
      const inner = el("div", { class: "cmp-gap-inner" });
      if (j.editable) {
        for (const [on, glyph, from, to] of [[intoL, "←", right, left], [intoR, "→", left, right]]) {
          const what = `Put the value from ${from.name} into ${to.name}`;
          inner.append(on
            ? el("button", { class: "cmp-arrow to-" + j.src, title: what, "aria-label": what,
              onclick: () => act("copy_live_mode", { src: j.src, slot, from_mode: from.mode, to_mode: to.mode, key: r.key, modes: allModes }) }, glyph)
            : el("span", { class: "cmp-arrow empty" }));
        }
      }
      td.append(inner);
      tr.append(td);
    }
    const colInfo = j.cols[ci];
    const modeName = colInfo.name;
    const sharedNote = cell.shared_with && cell.shared_with.length ? `Uses the same camera record as ${cell.shared_with.join(", ")}` : null;
    const missingNote = colInfo.section === null || colInfo.section === undefined
      ? `No saved Memory slot in ${colInfo.mode}`
      : `Not in ${colInfo.mode} menu`;
    const title = !cell.present ? missingNote
      : [cell.text_full, cell.why, cell.was !== undefined ? `was ${cell.was || "(empty)"}` : null, sharedNote,
        cell.editable ? "Click to change this value; right-click for more" : null].filter(Boolean).join("\n\n") || null;
    const span = el("span", { class: cell.present ? null : "weak", title }, cell.text);
    if (cell.text_full) span.dataset.full = cell.text_full;
    const td = el("td", { class: "cmp-v" + (cell.edited ? " edited" : cell.differs ? " diff" : "") + (cell.editable ? " take" : ""), "data-c": String(ci), "data-ctl": "c" + ci }, span);
    td.addEventListener("click", () => cmpSelectCursor(j, i));
    if (cell.editable) {
      pressable(td, () => cmpLivePick(j, r, ci, td));
      td.setAttribute("aria-label", `${r.name}, ${modeName}: ${cell.text}. Change`);
    }
    tr.append(td);
  });
  return tr;
}

let _cmpPop = null, _cmpPopAnchor = null, _cmpPopTimer = null;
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
function wireCmpOverflowPop(table) {
  table.addEventListener("mouseover", (e) => {
    const span = e.target.closest(".cmp-v > span");
    if (!span) return;
    const full = span.dataset.full || span.textContent;
    if (span.scrollWidth > span.clientWidth + 1 || (span.dataset.full && span.dataset.full !== span.textContent)) {
      clearTimeout(_cmpPopTimer);
      showCmpPop(span, full);
    }
  });
  table.addEventListener("mouseout", (e) => {
    if (e.target.closest(".cmp-v > span")) _cmpPopTimer = setTimeout(hideCmpPop, 150);
  });
}

function cmpDetailNode(j) {
  const rows = (j && j.rows) || [];
  if (!rows.length) return null;
  const i = (cmp.cursor !== null && cmp.cursor >= 0 && cmp.cursor < rows.length) ? cmp.cursor : 0;
  const r = rows[i];
  const cols = j.cols || [];
  const txtOf = (c) => (c.text_full || c.text || "");
  const copyRowBtn = el("button", { class: "small", type: "button", onclick: async () => {
    const summary = `${r.name}\n` + cols.map((c, ci) => `${c.name}: ${txtOf(r.cells[ci] || {})}`).join("\n");
    try { await navigator.clipboard.writeText(summary); copyRowBtn.textContent = "Copied row"; } catch {}
  } }, "Copy row");
  const grid = el("table", { class: "cmp-detail-grid" }, ...cols.map((c, ci) => {
    const cell = r.cells[ci] || {};
    const valText = txtOf(cell);
    const hasVal = cell.stored !== false && cell.present !== false;
    const cls = "cmp-detail-val" + (cell.edited ? " edited" : cell.differs ? " diff" : "") + (hasVal ? "" : " weak");
    const cBtn = hasVal ? el("button", { class: "small", type: "button", onclick: async () => {
      try { await navigator.clipboard.writeText(valText); cBtn.textContent = "Copied"; } catch {}
    } }, "Copy") : null;
    return el("tr", {},
      el("td", { class: "cmp-detail-col " + (c.src ? "cmp-src-" + c.src : (j.src ? "cmp-src-" + j.src : "")) }, c.name),
      el("td", {}, el("div", { class: cls }, valText)),
      el("td", { style: { width: "1%" } }, cBtn));
  }));
  return el("section", { id: "cmp-detail", class: "cmp-detail", "aria-label": "Selected row details" },
    el("div", { class: "cmp-detail-head" },
      el("strong", {}, r.name),
      r.mode ? el("span", { class: "cmp-mode-chip" }, r.mode) : null,
      el("span", { class: "small weak" }, `${r.tab} › ${r.group}`),
      r.record ? el("span", { class: "small weak cmp-mono" }, r.record) : null,
      copyRowBtn),
    grid);
}
function refreshCmpDetail() {
  const cur = $("cmp-detail");
  if (!cur || !cmp.last) return;
  const fresh = cmpDetailNode(cmp.last);
  if (fresh) cur.replaceWith(fresh);
}
function cmpSelectCursor(j, i) {
  cmp.cursor = i;
  for (const x of document.querySelectorAll("#content tr.cmp-cursor")) x.classList.remove("cmp-cursor");
  const tr = document.querySelector(`#content tr[data-i="${i}"]`);
  if (tr) tr.classList.add("cmp-cursor");
  const at = $("cmp-at");
  if (at) setText(at, cmpAtText());
  cmpMapCursor();
  refreshCmpDetail();
}

/** Draw the side-by-side Live Modes Compare session. */
function drawLiveModesCompare(j) {
  const out = [];
  const f = j.files || {};
  if (f.a && f.b) {
    out.push(el("div", { class: "cmp-pick" },
      el("strong", {}, "File:"),
      selButton(j.src === "a", `A · ${f.a.name}`, () => { cmp.liveSrc = "a"; cmp.cursor = null; maybeDraw(); }),
      selButton(j.src === "b", `B · ${f.b.name}`, () => { cmp.liveSrc = "b"; cmp.cursor = null; maybeDraw(); })));
  }
  const setOpts = j.set_options || [];
  if (setOpts.length > 1) {
    const curSlot = j.slot ?? null;
    out.push(el("div", { class: "cmp-pick", "data-ctl": "live-set-bar" },
      el("strong", {}, "Set:"),
      ...setOpts.map(([opt, lbl]) => {
        const b = selButton(curSlot === opt, lbl, () => {
          cmp.liveSlot = opt;
          cmp.cursor = null;
          maybeDraw();
        });
        b.title = opt === null
          ? "Current camera settings saved in this file outside the numbered Memory slots (one set per shooting mode, not a live camera connection)"
          : `Settings saved in ${lbl} for each shooting mode in this file`;
        b.setAttribute("data-live-slot", opt === null ? "live" : String(opt));
        return b;
      })));
  }
  const activeModes = j.cols.map((c) => c.mode);
  out.push(el("div", { class: "cmp-pick" },
    el("strong", {}, "Modes:"),
    ...(j.all_modes || []).map((m) => {
      const on = activeModes.includes(m);
      return el("button", { class: "sel" + (on ? " on" : ""), "aria-pressed": String(on), "data-mode-col": m, onclick: () => {
        cmp.liveModes = on ? activeModes.filter((x) => x !== m) : [...activeModes, m];
        cmp.cursor = null;
        maybeDraw();
      } }, m);
    })));
  out.push(el("p", { class: "small weak" }, "The first mode is the baseline; cells that differ from it are highlighted, edits are orange, and — means that setting is not in that mode's menu. Click any editable cell to change its value, use ← / → to copy values between modes, or click a column header ▾ for column actions."));
  out.push(el("hr"));
  if (j.cols.length < 2) {
    cmpMap(null);
    out.push(el("p", {}, "Pick at least two modes."));
    return out;
  }
  const diffs = cmpDiffRows().length;
  const none = diffs ? "" : "No row shown differs from the baseline: there is no difference to step to.";
  const copyItems = cmpLiveCopyAllItems(j);
  const copyBtn = copyItems.length ? el("button", { "aria-haspopup": "menu", "aria-expanded": "false", "data-ctl": "cmp-copy-all",
    title: "Copy shown rows or all settings between visible shooting modes", onclick: (e) => openCmpTriggerMenu(e.currentTarget, cmpLiveCopyAllItems(j)) }, "Copy all ▾") : null;
  const incBox = cmpOnly() && j.mode_only_count > 0 ? el("label", { class: "check", title: "Also show settings that appear in only some mode menus (shown as — elsewhere)" },
    el("input", { type: "checkbox", checked: cmp.liveIncludeOnly, onchange: (e) => { cmp.liveIncludeOnly = e.target.checked; cmp.cursor = null; maybeDraw(); } }),
    ` Include mode-only settings (${j.mode_only_count})`) : null;
  out.push(el("div", { class: "cmp-tools" },
    el("span", {}, `${j.shown} of ${j.total} settings shown`),
    incBox,
    el("button", { title: `Fold every tab and group; click a tab or group heading to open it (${FOLD_KEYS[0]})`, "aria-keyshortcuts": FOLD_ARIA[0], onclick: () => foldAll(true) }, "Collapse all"),
    el("button", { title: `Open every tab and group (${FOLD_KEYS[1]})`, "aria-keyshortcuts": FOLD_ARIA[1], onclick: () => foldAll(false) }, "Expand all"),
    copyBtn,
    el("span", { class: "vsep" }),
    offButton({ title: "Previous difference (Shift+F3 or Alt+Up)", "aria-label": "Previous difference", "aria-keyshortcuts": "Shift+F3 Alt+ArrowUp", "data-ctl": "cmp-prev" },
      "⏶ Previous", () => cmpStep(-1), none),
    offButton({ title: "Next difference (F3 or Alt+Down)", "aria-label": "Next difference", "aria-keyshortcuts": "F3 Alt+ArrowDown", "data-ctl": "cmp-next" },
      "⏷ Next", () => cmpStep(1), none),
    el("span", { id: "cmp-at" }, cmpAtText())));
  const cols = j.cols;
  const at = cmpHeadAt(cols.map((c) => ({ src: j.src, section: c.mode })));
  if (cmp.head) cmp.head = { col: `mode:${cols[at].mode}`, i: at };
  const { table, marks } = buildCmpTable({
    j,
    cols,
    gripKey: "cmp_live_modes",
    threeCol: false,
    headCell: (c, i) => cmpLiveHead(j, c, i, i === at),
    renderRow: (r, i) => cmpLiveRow(j, r, i),
    headMenu: (c) => cmpLiveHeadMenu(j, c),
    cellMenu: (r, c) => cmpLiveCellMenu(j, r, c),
  });
  out.push(el("div", { class: "cmp-scroll" }, table));
  const detailNode = cmpDetailNode(j);
  if (detailNode) out.push(detailNode);
  wireCmpOverflowPop(table);
  cmpMap(marks);
  cmpWatch(table);
  return out;
}

/** The compare page (the window's `matrix_view`). */
function drawCompare() {
  const j = cmp.last;
  const sessionBar = cmpSessionBar();
  if (j.session === "live_modes") {
    return [sessionBar, ...drawLiveModesCompare(j)].filter(Boolean);
  }
  const out = [sessionBar, cmpPicker(j),
    el("p", { class: "small weak" }, "The first column is the baseline; cells that differ from it are highlighted. The arrows between columns copy values in either direction into A or B (Base is read-only); click any editable cell to change its value; a click on a column header ▾ opens its menu (← and → move between the headers); right-click a cell for more.")].filter(Boolean);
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
    title: "Copy shown rows, entire columns, or recall/register a Dial Memory", onclick: (e) => openCmpTriggerMenu(e.currentTarget, cmpCopyAllItems(j)) }, "Copy all ▾") : null;
  out.push(el("div", { class: "cmp-tools" },
    el("span", {}, `${j.shown} of ${j.total} settings shown`),
    // a search that finds settings only the memories keep, none shown with these columns: why (the editor's words)
    j.memory_note ? el("span", { class: "small weak" }, j.memory_note) : null,
    el("button", { title: `Fold every tab and group; click a tab or group heading to open it (${FOLD_KEYS[0]})`, "aria-keyshortcuts": FOLD_ARIA[0], onclick: () => foldAll(true) }, "Collapse all"),
    el("button", { title: `Open every tab and group (${FOLD_KEYS[1]})`, "aria-keyshortcuts": FOLD_ARIA[1], onclick: () => foldAll(false) }, "Expand all"),
    copyBtn,
    el("span", { class: "vsep" }),
    offButton({ title: "Previous difference (Shift+F3 or Alt+Up)", "aria-label": "Previous difference", "aria-keyshortcuts": "Shift+F3 Alt+ArrowUp", "data-ctl": "cmp-prev" },
      "⏶ Previous", () => cmpStep(-1), none),
    offButton({ title: "Next difference (F3 or Alt+Down)", "aria-label": "Next difference", "aria-keyshortcuts": "F3 Alt+ArrowDown", "data-ctl": "cmp-next" },
      "⏷ Next", () => cmpStep(1), none),
    el("span", { id: "cmp-at" }, cmpAtText())));
  const { table, marks } = cmpTable(j);
  out.push(el("div", { class: "cmp-scroll" }, table));
  const detailNode = cmpDetailNode(j);
  if (detailNode) out.push(detailNode);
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

/** What names a compare column whatever its place: its file and its set. */
const cmpColId = (c) => `${c.src}:${c.section}`;

/** The place of the column header holding the header row's Tab stop (`cmp.head`): its column's, else, its column
 *  removed, the header now in its place, else the first. */
function cmpHeadAt(cols) {
  const h = cmp.head;
  if (!h || !cols.length) return 0;
  const i = cols.findIndex((c) => (c.mode ? `mode:${c.mode}` : cmpColId(c)) === h.col);
  return i >= 0 ? i : Math.max(0, Math.min(h.i, cols.length - 1));
}

/** Build the collapsible grouped comparison table shared by Live Modes Compare and Matrix Compare. */
function buildCmpTable({ j, cols, gripKey, threeCol, headCell, renderRow, headMenu, cellMenu, foldedMark = (r) => r.mark }) {
  const span = String((threeCol ? 2 : 1) + 2 * cols.length - 1);
  // the header row's key and its Tab stop's `data-ctl` let the focus be found again on the same column's header once
  // the compare is drawn anew (`focusMark`), whatever its words (its count of differences) became
  const head = el("tr", { "data-key": CMP_HEAD },
    el("th", { class: "cmp-name" }, "Setting"),
    threeCol ? el("th", { title: "A: changed in A only; B: changed in B only; A=B: the same change; !: conflict" }, "3-way") : null,
    ...cols.flatMap((c, i) => [
      i > 0 ? el("th", { class: "cmp-gap", title: "Transfer column: click ← or → to copy a setting between adjacent columns" }, "⇄") : null,
      el("th", { class: "cmp-col", "data-c": String(i) }, headCell(c, i))]));
  const tally = new Map();
  const add = (k, d) => { const t = tally.get(k) || [0, 0]; t[0] += 1; t[1] += d; tally.set(k, t); };
  for (const r of j.rows) {
    for (const k of foldKeys(r)) add(k, r.differs ? 1 : 0);
  }
  const heading = (cls, key, text, counts, color, what) => el("tr", { class: cls }, el("td", { colspan: span },
    el("span", { class: "cmp-fold", role: "button", tabindex: "0", "aria-expanded": String(!cmp.folded.has(key)), "data-fold": key, title: `Click to fold or open the ${what}`, style: { "--c": color } },
      `${cmp.folded.has(key) ? "⏵" : "⏷"} ${text}`),
    el("span", { class: "small weak" }, `   ${counts}`)));
  const body = [], marks = [];
  let lastTab = null, lastGroup = "";
  j.rows.forEach((r, i) => {
    const [tk, gk] = foldKeys(r);
    if (r.tab !== lastTab) {
      const [n, d] = tally.get(tk);
      body.push(heading("cmp-tabhead", tk, r.tab, `${n} settings · ${d} differ`, r.color, "tab"));
      lastTab = r.tab;
      lastGroup = "";
    }
    const tabClosed = cmp.folded.has(tk);
    if (!tabClosed && r.group !== lastGroup) {
      const [n, d] = tally.get(gk);
      body.push(heading("cmp-grouphead", gk, r.group, `${n} · ${d} differ`, r.color, "group"));
      lastGroup = r.group;
    }
    if (tabClosed || cmp.folded.has(gk)) {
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
  table.addEventListener("click", fold);
  table.addEventListener("keydown", (e) => { if ((e.key === "Enter" || e.key === " ") && fold(e)) e.preventDefault(); });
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
  const into = j.cols.find((c) => c.src === "a" && keptIn(r, c.section));
  const section = into ? into.section : 0;
  // where it is kept, in the editor's words (the record in Expert mode only)
  const canOpenEdit = !!((j.files && j.files.a) || (state && state.file));
  const link = el("span", { class: canOpenEdit ? "cmp-link" : null, title: canOpenEdit ? `${r.where}\nClick to open it in Edit` : r.where }, r.name);
  // the setting's key and each cell's column (`data-ctl`) let the keyboard's place be found again once the compare is
  // drawn anew with the cell's new value (its words, which name the value, change)
  const tr = el("tr", { "data-i": String(i), "data-key": r.key, class: cmp.cursor === i ? "cmp-cursor" : null },
    el("td", { class: "cmp-name" }, canOpenEdit ? pressable(link, () => cmpOpenInEdit(r, section)) : link, r.mode ? el("span", { class: "cmp-mode-chip", title: "Which shooting mode's copy this row shows" }, r.mode) : null),
    j.three ? el("td", {}, tag ? el("span", { class: "cmp-tag " + r.three, title: tag[1] }, tag[0]) : null) : null);
  r.cells.forEach((c, ci) => {
    if (ci > 0) tr.append(cmpGap(j, r, ci));
    // the full text of a value cut short, and why a number has no name yet (`why`), on hover
    // an edit says what it was; a value of A or B that can change says a click changes it (`editable`)
    const otherSysNote = c.other_system ? `Value belongs to ${c.other_system}, not this column's video system` : null;
    const title = [c.text_full, otherSysNote, c.why, c.was !== undefined ? `was ${c.was || "(empty)"}` : null, c.editable ? "Click to change this value; right-click for more" : null].filter(Boolean).join("\n\n") || null;
    const span = el("span", { class: c.stored ? null : "weak", title }, c.text);
    if (c.text_full) span.dataset.full = c.text_full;
    const td = el("td", { class: "cmp-v" + (c.edited ? " edited" : c.differs ? " diff" : "") + (c.editable ? " take" : ""), "data-c": String(ci), "data-ctl": "c" + ci },
      span, c.other_system ? el("span", { class: "cmp-sys-chip warn", title: otherSysNote }, c.other_system) : null);
    td.addEventListener("click", () => cmpSelectCursor(j, i));
    if (c.editable) {
      pressable(td, () => cmpPick(j, r, ci, td));
      td.setAttribute("aria-label", `${r.name}, ${j.cols[ci].name}: ${c.text}. Change`);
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
      ? el("button", { class: "cmp-arrow" + destCls, title: what, "aria-label": what, onclick: () => act("copy", cmpWhere({ from: [from.src, from.section], to: [to.src, to.section], key: r.key })) }, glyph)
      : el("span", { class: "cmp-arrow empty" }));
  }
  td.append(inner);
  return td;
}

/** A cell's menu: copy its value into any other editable column shown (A or B), or all of them; Revert an edited
 *  value; Open in Edit for A; nothing for a value not stored. */
function cmpCellMenu(j, r, ci) {
  const c = j.cols[ci], cell = r && r.cells[ci];
  if (!cell || !cell.stored) return [];
  // a value cut short in its cell, in full (a touch screen shows no hover text)
  const whole = cell.text_full && cell.text_full !== cell.text ? [cell.text_full, "-"] : [];
  // a set where the setting is view only outside Expert mode (`locked`, the editor's) takes no copy
  const targets = j.cols.filter((t) => t.editable && !(t.src === c.src && t.section === c.section) && keptIn(r, t.section) && !(r.locked || []).includes(t.section));
  const canCopy = targets.length > 0;
  // a column of file A also opens the setting in Edit, in that column's set
  const open = c.src === "a" ? [[`Open in Edit: ${c.name}`, "Open this setting in Edit, in this column's set", () => cmpOpenInEdit(r, c.section)]] : [];
  // a value that can change: the picker, as a click on the cell opens it
  if (cell.editable) {
    const td = document.querySelector(`#content tr[data-i="${j.rows.indexOf(r)}"] td[data-c="${ci}"]`);
    open.unshift(["Change…", "Choose another value here, as in Edit", () => cmpPick(j, r, ci, td)]);
  }
  if (!canCopy && c.editable && !cell.edited && !cell.put_back) return [...whole, ...open];
  const from = [c.src, c.section];
  const items = [...whole];
  if (canCopy) {
    items.push(`Copy ${r.name} from ${c.name}`);
    for (const t of targets) {
      const at = j.cols.findIndex((x) => x.src === t.src && x.section === t.section);
      items.push([`${at < ci ? "◀︎" : "▶︎"} ${t.name}`, `Put this value into ${t.name}`, () => act("copy", cmpWhere({ from, to: [t.src, t.section], key: r.key }))]);
    }
    if (targets.length > 1) {
      const allA = targets.every((t) => t.src === "a"), allB = targets.every((t) => t.src === "b");
      const allLabel = allA ? `All of A (${targets.length} columns)` : allB ? `All of B (${targets.length} columns)` : `Copy to all (${targets.length} columns)`;
      items.push([allLabel, `Put this value into ${targets.map((t) => t.name).join(", ")}`,
        () => act("copy", cmpWhere({ from, to: targets.map((t) => [t.src, t.section]), key: r.key }))]);
    }
    items.push("-");
  }
  items.push(...open);
  if (c.editable && cell.edited) items.push(["Revert", null, () => act("revert", { target: c.section, key: r.key, src: c.src })]);
  if (c.editable && cell.put_back) items.push([cell.put_back, null, () => act("restore", { target: c.section, key: r.key, src: c.src })]);
  if (!c.editable) {
    items.push(c.src === "base" ? "Base file is read-only." : (j.files && j.files[c.src] && j.files[c.src].view_only) || "This file is view only.");
  }
  return items;
}

/** The compare's picker for an editable cell of A or B (`c.editable`), as the window's: the setting as the page's
 *  rows draw it in that column's set (`compare_cell`), with the same control, under the cell. A change goes through
 *  "set" (with `col`), so linked records, edit marks, undo and write checks follow. Base cells are read-only. */
async function cmpPick(j, r, ci, td) {
  const c = j.cols[ci], cell = r.cells[ci];
  cmpHideMenu();
  if (!c || !c.editable || !cell || !cell.editable) return;
  const was = cmp.pick;
  cmpPickClose();
  if (was && was.key === r.key && was.col[0] === c.src && was.col[1] === c.section) return; // a second click closes it
  const rect = td ? td.getBoundingClientRect() : { left: 8, bottom: 80 };
  const box = el("div", { class: "cmp-picker", role: "dialog", "aria-label": `${r.name}, ${c.name}` });
  document.body.append(box);
  cmp.pick = { box, key: r.key, col: [c.src, c.section], name: c.name, x: rect.left, y: rect.bottom + 2, keys: keyboardFocus(), from: td, focused: false };
  placeAt(box, cmp.pick.x, cmp.pick.y);
  // its row stays shown while it is changed or reverted here, even once it no longer differs
  cmp.kept = r.key;
  await cmpPickRefresh();
}

/** The picker drawn again from the setting as it is now; closed when the editor no longer offers it. */
async function cmpPickRefresh() {
  const p = cmp.pick;
  if (!p) return;
  let j;
  try {
    j = await api("compare_cell", { target: p.col[1], key: p.key, ...(p.col[0] === "b" ? { src: "b" } : {}) });
  } catch (e) {
    if (e instanceof CodeError) { lostAccess(e); return; }
    cmpPickClose();
    failed(e);
    return;
  }
  if (cmp.pick !== p || !j || !j.row) return;
  const mark = focusMark(p.box);
  const row = drawRow({ ...j.row, col: p.col });
  // why a value is not in the choice, as the window's in-place choice says it: the values held back (hidden_words, in
  // Expert mode) and those the menus never offer (not_offered_lines)
  const held = expOpt(state.prefs, "expert_tech_details") && j.row.hidden_words ? [el("div", { class: "small weak" }, j.row.hidden_words)] : [];
  const why = [...held, ...(j.row.not_offered || []).map((n) => el("div", { class: "small note", title: n.title || undefined }, n.text))];
  p.box.replaceChildren(el("div", { class: "small weak" }, p.name), row, ...why);
  placeAt(p.box, p.x, p.y);
  if (mark) focusAgain(p.box, mark);
  else if (p.keys && !p.focused) {
    const first = p.box.querySelector('[data-ctl="value"]') || p.box.querySelector(FOCUSABLE);
    if (first) first.focus({ preventScroll: true });
  }
  p.focused = true;
}

/** The compare's picker closed; the focus, if it was in it, back on the cell it was opened from (when still shown). */
function cmpPickClose() {
  const p = cmp.pick;
  cmp.pick = null;
  if (!p) return;
  const inside = p.box.contains(document.activeElement);
  p.box.remove();
  if (inside && p.from && document.contains(p.from)) p.from.focus({ preventScroll: true });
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

/** A column header's menu: Make baseline, Remove column, and copy every row shown into any editable column (A or B). */
function cmpHeadMenu(j, i) {
  const c = j.cols[i];
  const same = (x) => x[0] === c.src && x[1] === c.section;
  const items = [];
  if (i > 0) {
    items.push(["Make baseline", null, () => {
      const k = cmp.cols.findIndex(same);
      if (k > 0) [cmp.cols[0], cmp.cols[k]] = [cmp.cols[k], cmp.cols[0]];
      cmp.cursor = null;
      maybeDraw();
    }]);
  }
  items.push(["Remove column", null, () => { cmp.cols = cmp.cols.filter((x) => !same(x)); cmp.cursor = null; maybeDraw(); }]);
  const filtered = j.shown < j.total || !!cmp.q || cmp.entry !== "all";
  for (const t of j.cols.filter((col) => col.editable && !(col.src === c.src && col.section === c.section))) {
    items.push([`Copy all shown rows to ${t.name}`, null, () => act("copy_rows", cmpWhere({ from: [c.src, c.section], to: [t.src, t.section], keys: j.rows.map((r) => r.key) }))]);
    if (filtered) {
      items.push([`Copy ALL settings to ${t.name}`, null, () => act("copy_rows", cmpWhere({ from: [c.src, c.section], to: [t.src, t.section], all: true }))]);
    }
  }
  return items;
}

let cmpMenuBox = null;    // a cell's or a column header's menu, while it is open
let cmpMenuAt = 0;        // when it opened (a second right-click or hold right after does not open another)
let cmpMenuFrom = null;   // the control it was opened from, to give the focus back to

/** The menu closed; `focusBack`: the focus goes back where it was opened from (Escape, or an item chosen with the
 *  keyboard). A column header it was opened from says its menu is closed (`aria-expanded`). */
function cmpHideMenu(focusBack = false) {
  if (cmpMenuBox) cmpMenuBox.remove();
  cmpMenuBox = null;
  const from = cmpMenuFrom;
  cmpMenuFrom = null;
  if (from && from.getAttribute && from.getAttribute("aria-expanded") === "true") from.setAttribute("aria-expanded", "false");
  if (focusBack && from && document.contains(from)) from.focus({ preventScroll: true });
}

/** A menu at (x, y), as the window's right-click menu: [label, hover, action] items, plain lines
 *  (strings) and separators ("-"). Opened with a mouse or the keyboard, the focus moves to its first item; `from` is
 *  what it was opened from (a column header opened by a click, else what had the focus), which an item chosen with the
 *  keyboard gives the focus back to, so the compare drawn anew keeps it there (`drawContent`). */
function cmpShowMenu(x, y, items, touch, from = document.activeElement) {
  cmpHideMenu();
  while (items.length && items[items.length - 1] === "-") items.pop();
  if (!items.length) return;
  const box = el("div", { class: "cmp-menu", role: "menu" }, ...items.map((it) => (it === "-" ? el("hr")
    : typeof it === "string" ? el("div", { class: "small weak cmp-menu-label" }, it)
      : el("button", { role: "menuitem", title: it[1], onclick: () => { cmpHideMenu(keyboardFocus()); it[2](); }, onkeydown: heldKey }, plain(it[0])))));
  menuKeys(box, cmpHideMenu);
  document.body.append(box);
  placeAt(box, x, y);
  // the finger lifted after a touch and hold does not choose the item under it
  if (touch) {
    box.style.pointerEvents = "none";
    setTimeout(() => { box.style.pointerEvents = ""; }, 450);
  } else {
    const first = box.querySelector("button");
    if (first) first.focus({ preventScroll: true });
  }
  cmpMenuBox = box;
  cmpMenuAt = Date.now();
  cmpMenuFrom = from;
  if (from && from.getAttribute && from.getAttribute("aria-haspopup") === "menu") from.setAttribute("aria-expanded", "true");
}

/** The keyboard on a column header drawn no more (the columns cut down to one, so no header row): it goes to the
 *  column picker's toggle of that column, from where it is put back, else to the picker's first toggle. */
function cmpHeadGone(mark) {
  if (!mark || mark.key !== CMP_HEAD || $("content").contains(document.activeElement)) return;
  const toggles = [...$("content").querySelectorAll(".cmp-pick button")];
  const to = (cmp.head && toggles.find((b) => b.dataset.col === cmp.head.col)) || toggles[0];
  if (to) to.focus({ preventScroll: true });
}

/** A column's header: its name, its lock (B and Base) and how many rows differ, as a button that opens the column's
 *  menu (Make baseline, Remove column, Copy all shown rows), as a right-click or a touch and hold on it does too; its
 *  name to a screen reader says all three in words. The header row is one Tab stop (a roving tabindex: 0 on the
 *  header `cmp.head` names, -1 on the others), and the arrows move along it (`cmpHeadKey`). */
function cmpHead(j, c, i, on) {
  const count = i === 0 ? "baseline" : `${j.counts[i]} differ`;
  const ro = c.src === "base" ? ", read-only" : ", view only";
  const b = el("button", { class: "cmp-head", tabindex: on ? "0" : "-1", "data-ctl": on ? "head" : null, "data-col": cmpColId(c),
    "aria-haspopup": "menu", "aria-expanded": "false", "aria-label": `${c.name}${c.editable ? "" : ro}: ${count}` },
  el("span", { class: "cmp-src-" + c.src }, c.name), (j.mixed_systems && c.system) ? el("span", { class: "cmp-sys-chip", title: "Video system this file was saved under" }, c.system) : null, cmpLock(c), el("span", { class: "cmp-head-chev", "aria-hidden": "true" }, " ▾"), el("span", { class: "small weak cmp-count" }, count));
  b.addEventListener("click", () => cmpHeadOpen(j, i, b));
  b.addEventListener("keydown", (e) => cmpHeadKey(e, b));
  // a header that takes the focus any other way (a right-click, a screen reader's cursor) takes the stop with it, so
  // the compare drawn anew finds it again
  b.addEventListener("focus", () => cmpHeadStop(b));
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
    if (!recent()) cmpShowMenu(e.clientX, e.clientY, items, false);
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
      if (items.length && !recent()) cmpShowMenu(x, y + 8, items, true);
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
  cmp.cursor = i;
  if (cmp.folded.has(tk) || cmp.folded.has(gk)) {
    cmp.folded.delete(tk);
    cmp.folded.delete(gk);
    redrawCompare();
  } else {
    for (const x of document.querySelectorAll("#content tr.cmp-cursor")) x.classList.remove("cmp-cursor");
    const tr = document.querySelector(`#content tr[data-i="${i}"]`);
    if (tr) tr.classList.add("cmp-cursor");
    const at = $("cmp-at");
    if (at) setText(at, cmpAtText());
    cmpMapCursor();
    refreshCmpDetail();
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
  const kids = [];
  marks.forEach((k, i) => {
    if (k !== "same") kids.push(el("i", { class: k, style: { top: `${(i / n) * 100}%`, height: `max(1px, ${100 / n}%)` } }));
  });
  m.replaceChildren(...kids, el("span", { hidden: true }));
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
  const out = [cmpPicker(j),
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
async function cmpOpenInEdit(r, section) {
  cmpHideMenu();
  // the column's set where it keeps the setting, as the window opens it: one of file A's columns Compare shows (another
  // camera menu's memory set too, which the Editing row of the menu shown does not offer), or one the Editing row offers
  const keeps = keptIn(r, section);
  const known = ((cmp.last && cmp.last.cols) || []).some((c) => c.editable && c.section === section) || state.targets.some(([i]) => i === section);
  // one only the memories keep, asked for in a set that does not keep it: the first memory of file A among the columns
  const memory = r.live === false ? ((cmp.last && cmp.last.cols) || []).find((c) => c.editable && c.section !== 0) : null;
  const target = keeps && known ? section : memory ? memory.section : 0;
  const ci = ((cmp.last && cmp.last.cols) || []).findIndex((c) => c.editable && c.section === target);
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
  await openSetting({ tab: r.tab, group: r.group, open_group: r.open_group, open_tab: r.open_tab, open_menu: r.open_menu, open_key: r.open_key, key: r.key });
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

/** F3 / Shift+F3 (and Alt+↓ / Alt+↑) step through the differences unless a field has the keyboard;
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
  if (view.mode !== "compare" || cmp.records || !state || !state.file) return false;
  const a = document.activeElement;
  if (a && (a.tagName === "INPUT" || a.tagName === "TEXTAREA" || a.tagName === "SELECT" || a.isContentEditable)) return false;
  const next = (e.key === "F3" && !e.shiftKey) || (e.altKey && !e.ctrlKey && !e.metaKey && e.key === "ArrowDown");
  const prev = (e.key === "F3" && e.shiftKey) || (e.altKey && !e.ctrlKey && !e.metaKey && e.key === "ArrowUp");
  if (!next && !prev) return false;
  e.preventDefault();
  cmpStep(next ? 1 : -1);
  return true;
}

/** Files dropped on the page, as on the window: with no file open the first opens, any other is
 *  compared as file B. */
async function cmpDrop(files) {
  for (const f of files) {
    if (!state.file && !(state.compare && state.compare.b)) await act("open", {}, f);
    else if (await act("open_b", {}, f)) cmpSetMode("compare");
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


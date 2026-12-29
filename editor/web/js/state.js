"use strict";
// The web page of Camset Editor, laid out like its window: the toolbar, the Editing row, the Menu
// column, the page and the status bar. The editor does all the work: this page asks it for the
// open file's settings, sends it each change, and shows what it answers.

const $ = (id) => document.getElementById(id);

/** An element with attributes, listeners (on…), a style ({prop: value}) and children. */
function el(tag, attrs = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === null || v === false) continue;
    if (k === "class") e.className = v;
    else if (k === "style") for (const [p, x] of Object.entries(v)) { if (x) e.style.setProperty(p, x); }
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k === "value") e.value = v;
    else e.setAttribute(k, v === true ? "" : v);
  }
  for (const k of kids.flat()) if (k !== null && k !== undefined && k !== false) e.append(k);
  return e;
}

/** Format a keyboard shortcut using spaced Apple symbols on macOS or `+`-joined labels elsewhere. */
function fmtKey(macStr, winStr) {
  const mac = typeof onMac !== "undefined" ? onMac : /Mac|iPhone|iPad/.test(navigator.platform || "");
  return mac ? macStr : winStr;
}

/** The editor draws ✔ ⚠ ⬇ ⬆ ↩ as plain symbols; a browser may draw them as coloured emoji unless asked not to. */
const plain = (s) => String(s).replace(/([\u2190-\u21ff\u23f4-\u23f7\u2600-\u27bf\u2b00-\u2bff])(?!\ufe0e)/g, "$1\ufe0e");

/** Put a text into an element only when it changed: the status bar's live regions are then not read out again, nor
 *  the toolbar measured again, for the same words at every poll. */
function setText(node, text) {
  if (node.textContent !== text) node.textContent = text;
}

/** An element that acts as a button (a name that unfolds, a link in a table, a badge with more to say): reached with
 *  Tab, and Enter or Space does what a click does. */
function pressable(node, run) {
  node.setAttribute("role", "button");
  node.setAttribute("tabindex", "0");
  node.addEventListener("click", run);
  node.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); run(e); } });
  return node;
}

/** A button greyed out while `why` says why (empty turns it back on), kept in the Tab order: a disabled button is
 *  skipped by Tab, so a keyboard user would not know it is there, and its hover text reaches neither the keyboard nor
 *  a touch screen. Pressed while greyed out, it says why (`saysWhy`) instead of acting. */
function greyOut(b, why) {
  b.disabled = false;
  b.classList.toggle("off", !!why);
  b.setAttribute("aria-disabled", String(!!why));
  b.dataset.why = why || "";
  return b;
}

/** A button pressed while greyed out (`greyOut`): its reason in the toast, and true, so its own action is not done. */
function saysWhy(b) {
  if (!b.dataset.why) return false;
  toast(b.dataset.why);
  return true;
}

/** A button that acts with `run`, or, greyed out while `why` says why, says that instead (`greyOut`). */
function offButton(attrs, label, run, why) {
  const b = el("button", { ...attrs, onclick: () => { if (!saysWhy(b)) run(); } }, label);
  return greyOut(b, why);
}

/** Whether Save / Save All highlights an open file (unsaved edits or a fresh camera pull). */
function cmpCanSave(f) {
  return !!(f && (f.can_save ?? ((f.changes || 0) > 0 || f.source === "camera")));
}

/** Whether Save As / Download is allowed on an open file (any editable file, even with 0 edits, or a camera pull). */
function cmpCanSaveAs(f) {
  return !!(f && (f.can_save_as ?? (f.editable || f.source === "camera")));
}

/** A pop-up (a menu, a picker) at (x, y), moved in where it would run off the screen, and no taller than the part of
 *  the screen the browser leaves visible (a phone's browser bars take some of what CSS's 100vh counts), so its own
 *  scroll reaches its last item. */
function placeAt(box, x, y) {
  box.style.maxHeight = `${Math.max(40, innerHeight - 8)}px`;
  box.style.left = `${Math.max(4, Math.min(x, innerWidth - box.offsetWidth - 4))}px`;
  box.style.top = `${Math.max(4, Math.min(y, innerHeight - box.offsetHeight - 4))}px`;
}

/** A menu's keys (More, a compare cell's menu): the arrows, Home and End step through its items; Escape closes it
 *  and gives the focus back (`close(true)`); Tab closes it too, the focus back on the control that opened it, from
 *  where the browser's Tab moves on (not from the edge of the page, as from a menu taken away under the focus). */
function menuKeys(box, close) {
  box.addEventListener("keydown", (e) => {
    const items = [...box.querySelectorAll("button:not(:disabled)")];
    const i = items.indexOf(document.activeElement);
    const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: items.length - 1 }[e.key];
    if (to !== undefined && items.length) {
      e.preventDefault();
      items[(to + items.length) % items.length].focus();
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close(true);
    } else if (e.key === "Tab") close(true);
  });
}

/** How the control that has the focus got it: from the keyboard (Tab, an arrow, a key that opened something), or
 *  from a tap or a click. Typing into a field it was tapped into does not change it, so a phone's number box, typed
 *  into and sent with Go, still lets go of the focus (and of the on-screen keyboard), as it always did; a browser's
 *  `:focus-visible` cannot tell that apart, as it always matches a text field. Kept by the listeners at the end. */
const focusOrigin = { last: "pointer", keys: false };

/** Whether the focus came from the keyboard, so it is worth keeping through a change and a redraw; a tapped or
 *  clicked control lets go, so the page is drawn again with the answer at once. */
function keyboardFocus() {
  return focusOrigin.keys;
}

/** What the page keeps in this browser only (camset_…): the page works when nothing can be kept. */
const store = {
  get(k) { try { return localStorage.getItem("camset_" + k); } catch { return null; } },
  set(k, v) { try { localStorage.setItem("camset_" + k, v); } catch { /* not kept */ } },
  remove(k) { try { localStorage.removeItem("camset_" + k); } catch { /* nothing kept */ } },
};
// the access code was kept as camset-code before the keys were named alike
try {
  const old = localStorage.getItem("camset-code");
  if (old !== null) { localStorage.removeItem("camset-code"); if (store.get("code") === null) store.set("code", old); }
} catch { /* nothing kept */ }

/** The file name of a path, whatever follows it in brackets (an explanation) left out; the full text stays as hover text. */
function fileName(t) {
  const path = String(t || "").replace(/\s+\(.*$/s, "");
  return path.split(/[\\/]/).filter(Boolean).pop() || String(t || "");
}

/** Where the desktop app shows the access code. */
const WEB_SETTINGS = "Settings > Camera support & web page > Web page for a phone or tablet";
/** Where the desktop app takes the camera's user name and password. */
const DESK_LOGIN = "Connect to the camera > Network address and camera login";
/** A message naming the access code's place in older words, put in the desktop app's. */
const wherePut = (t) => String(t).replace(/Settings(?: > |, )Web page/g, WEB_SETTINGS);

class CodeError extends Error {}
/** A request the editor refused (4xx): its reason, and the rest of its answer (a setting's current value or row). */
class Refused extends Error {
  constructor(message, status, body) {
    super(message);
    this.status = status;
    this.body = body || {};
  }
}
/** The editor did not answer: it closed or turned its web page off (`closed`, a 503), or is out of reach. */
class Offline extends Error {
  constructor(message, closed = false) {
    super(message);
    this.closed = closed;
  }
}
/** Too many wrong codes reached the editor (from anywhere): it takes none for a while. The code kept here stays. */
class TooMany extends Error {}
const UNREACHABLE = "The editor could not be reached. Is it still running, with the web page on?";

// --- the page's state: what it shows and how, none of it the editor's ---

let code = null;   // the access code typed or given by the link, for this page's life
let state = null;
// page: "main", "tab" or "edits"; a search (q) shows its results over any of them; menu: the camera's menu picked on
// this page (null: the one the set edited opens on, as the editor says in `state.menu`), sent with each request that
// lists rows, as `target` is, and kept nowhere else
const view = { page: "main", tab: null, group: null, selKey: null, selMdKey: null, sub: null, target: 0, q: "", only: false, set: 0, focus: null, mode: "edit", menu: null };
let drawn = null;          // what the page was last drawn for
let loading = 0;           // the newest page request; answers to older ones are dropped
let hits = null;           // settings the search found
const openGroups = new Map();  // per tab: the groups left open
const allTabsClosed = new Set();  // All settings: tab sections folded shut
// The page's own Compare view, kept here as the window keeps its own, so neither moves the other:
// the columns ([file, set], the first the baseline; null until the state gives the window's), the
// search, the entry of the Menu column shown ("all", "main", "mymenu" or "tab:<name>", as the editor names its
// `entries`), "Only rows that differ" and "Show raw values" (null: the window's choice), the three-way filter, the
// tabs and groups folded, the difference cursor (a row's index), the record map, the files the columns were made for,
// the Edit page to go back to, the last answer drawn and the change map's marks. The camera's menu is Edit's
// (`view.menu`): one choice for both.
const cmp = { cols: null, q: "", entry: "all", only: null, filter: null, raw: null, three: "all", folded: new Set(), cursor: null,
  records: false, files: null, back: null, last: null, marks: [],
  // "Open in Edit" from a row: where Edit was opened (setting key, tab, set) while it offers "← Back to Compare",
  // and the row (setting key) that Back puts under the cursor once the comparison is drawn
  from: null, goKey: null,
  // the row (setting key) last changed with the compare's picker, kept shown until a filter changes (the window's
  // `cmp_kept`), and the picker open (its box, the cell's column and setting)
  kept: null, pick: null,
  // the column header that holds the header row's one Tab stop: its column (`cmpColId`) and its place, which a header
  // takes when its column is removed (null: the first)
  head: null,
  // 2-axis Files scope, ordering mode, Solo latch, and inline saved-preset form
  scope: "auto", pairBySlot: true, solo: false, savingPreset: false, presetDraft: "" };
let pollTimer = null;
let askOpen = null;        // how the question shown ends (with false when another takes its place or the login comes up)
let polls = 0;             // the newest state request; an older one answered later is dropped, so it cannot undo a newer state
/** The editor out of reach: since when, how many polls in a row failed, the file open before. */
const away = { since: 0, fails: 0, file: null, slow: false };
/** The camera's menu the page shows, the one every request names (`placed`): the one picked, while the definition still
 *  lists it, else the editor's (`state.menu`); null where the definition lists no menus. */
function curMenu() {
  const menus = (state && state.menus) || [];
  if (view.menu && menus.some((m) => m.name === view.menu)) return view.menu;
  return (state && state.menu) || null;
}

/** Show the camera's menu `name`: the state and the page are asked for again in it. Nothing in the file changes. */
function pickMenu(name) {
  if (name === curMenu()) return;
  view.menu = name;
  cmp.cursor = null;
  drawSide();
  refresh();
}

// the page's own state for the rest of the window (none of it is the editor's)
const xp = {
  detail: new Set(),                                          // the rows whose details are unfolded, by setting key
  reveal: null,                                               // a setting to bring into view once its tab is drawn
  expert: null,                                               // the Expert switch as the Menu column was drawn for
  rm: { unmapped: false, edited: false, open: new Set() },    // the record map's filters and unfolded records
  windows: { backups: false, samples: false, history: false, settings: false, connect: false, changelog: false },   // the windows open, by their element's id
  welcomeSamples: false,                                      // whether the welcome screen's inline Sample cameras list is open
  keys: {},                                                   // what each window was last drawn for
  backups: null, history: null, historyRev: null,             // the lists Backups and Edit history show
  changelog: null, changelogFailed: false,                    // the changelog the Changes window shows, and whether asking failed
  historyAsked: 0,                                            // the newest Edit history request; older answers are dropped
  settingsTab: 0,                                             // the Settings tab shown (`SETTINGS_ABOUT` the last)
  settingsResetAsk: false,                                    // false | "display" | "all" inline confirmation inside Settings > Appearance
  defReplace: null,                                           // pending definition replacement prompt { file, model, firmware, fileName }
  webNewCode: null,                                           // freshly rotated access code shown after pressing New code
  webRestarting: false,                                       // true while the server is restarting with new port/TLS settings
  sdkSetupOpen: false,                                        // inline Sony SDK setup panel inside Camera link program card
  sdkUploading: null,                                         // null or { name, pct } while uploading a Sony SDK zip
  connectLoginOpen: false,                                    // inline login editor toggle inside Connect dialog
  connectManualOpen: null,                                    // null = auto (open when no saved/found cameras), else bool
  connectTipsOpen: null,                                      // null = auto (open when no saved/found cameras), else bool
  connectingCam: null,                                        // immediate optimistic feedback key while switching/scanning camera
  folds: new Set(),                                           // the folding parts of the windows left open
  cardFolds: new Map(),                                       // user toggles for collapsible camera cards (<details class="set-card">)
  rowFolds: new Set(),                                        // the camera's rows folded in the "As on the camera" layout
  foldMode: "normal",                                         // "normal" | "all-open" | "all-closed" (whole-file one-shot / open policy)
  foldSeeded: new Set(),                                      // groups/tabs already initialized from foldMode
  foldScope: null,                                            // opaque fold scope from server (`state.fold_scope`)
  lastEffectiveOpen: null,                                    // last applied `state.effective_menu_open`
  fnTab: new Map(),                                           // Fn Menu active prefix tab per heading fold key
  ckSurface: new Map(),                                       // Custom Key active surface filter per heading fold key
  ckCrossMode: new Map(),                                     // Custom Key cross-mode matrix toggle per group
  ckCrossDiffOnly: new Map(),                                 // Custom Key cross-mode Only differences toggle per group
  screenRail: new Map(),                                      // a two-pane screen's rail entry chosen, by the screen's id
  screenOpen: new Set(),                                      // collapsed-by-default two-pane screens opened by click/jump
  screenAlso: new Set(),                                      // the screens' "Also kept" sections opened, by the section's id
  noRecOpen: new Set(),                                       // camera-only rows whose info/navigation drawer is open
  holdSubOpen: new Map(),                                     // Custom Hold matrix sub-rows manually toggled open/closed
  iqAll: new Set(),                                           // Image Quality Settings "All columns" toggles by fold key
  codecAll: new Set(),                                        // Movie/S&Q/Time-lapse "All codecs" toggles by fold key
  slotsAll: new Set(),                                        // multi-slot array rows expanded past the initial 12 slots
  alsoReg: new Map(),                                         // a record an also-kept section holds -> the section's id (a jump opens it)
  subFocus: null,                                             // the sub-choice opened from elsewhere, marked beside its option, by key
  inspectOpt: new Map(),                                      // which drillable option's parameters are inspected per owner setting key
  pendingGroupEdge: null,                                     // "first" | "last" when wrapping across numbered tabs from #groups
  pendingFocusGroups: false,                                  // true when cross-tab wrap should keep keyboard focus inside #groups
  pendingCentralEdge: null,                                   // "first" | "last" when wrapping across numbered tabs from #central
  inlineCache: new Map(),                                     // cached option_page payloads for inline inspector drawers
  camera: null, cameraKey: null,                              // the camera cards (`camera_cards`), the state's camera they follow
  sending: false,                                             // Write… is being opened: a second tap waits for it
  sendRound: 0,                                               // the login ends a Write check still running (`checkSend`)
  opened: undefined,                                          // the opening of the file the camera's menu was picked for
  dismissedUnlock: new Set(),                                 // unlock modals dismissed with Keep view-only (`opened:kind`)
};

let searchTimer = null;    // the search box's wait for the typing to stop

/** The Memories page's own view: the search it was opened with (the window's Memories page lists the
 *  rows its search box matches) and whether the file's other memory sets are columns too (null: as
 *  the editor's "all memory columns" preference has it). */
const memView = { q: "", all: null, only: null, bank: null, selected: null, tab: null, kept: null, closed: new Set(), seenQ: "" };    // closed: the groups folded, by "tab > group"; seenQ: the search whose hits' groups were opened
/** The FTP Settings page's own selection & mask-reveal state (none kept across page reloads). */
const ftpView = { slot: 0, revealAll: false, revealed: new Set() };


// --- talking to the editor: the session, requests, the login, the polls and what a request does ---

/** How the page proves it may ask. An editor with sessions exchanges the access code once (`login`) for a session
 *  (`session`, ending after `idle_hours` without a request), sent as X-Camset-Session from then on; this browser keeps
 *  the session, not the code. An editor without them is asked with the code on every request, as before. */
const session = {
  token: null,
  until: 0,
  idle: 0,
  load() {
    const t = store.get("session"), until = Number(store.get("session_until")) || 0;
    if (t && until > Date.now()) [this.token, this.until, this.idle] = [t, until, Number(store.get("session_idle")) || 12 * 3600e3];
    else this.forget();
  },
  /** The session `login` answered with: true when there is one. */
  take(j) {
    if (!j || typeof j.session !== "string" || !j.session) return false;
    this.token = j.session;
    this.idle = (Number(j.idle_hours) || 12) * 3600e3;
    store.set("session", this.token);
    store.set("session_idle", String(this.idle));
    store.remove("code");
    this.touch();
    return true;
  },
  /** A request went through: the session lasts `idle` from now (kept at most once a minute). */
  touch() {
    if (!this.token || Date.now() + this.idle - this.until < 60000) return;
    this.until = Date.now() + this.idle;
    store.set("session_until", String(this.until));
  },
  forget() {
    this.token = null;
    this.until = 0;
    for (const k of ["session", "session_until", "session_idle"]) store.remove(k);
  },
  headers() {
    return this.token ? { "X-Camset-Session": this.token } : { "X-Camset-Code": code || "" };
  },
};

/** Where the page is, as every request says it: the camera's menu it drew with (`curMenu`; null where it shows none)
 *  and the set it edits (`target`, unless the request names its own: a row's set, a cell's column), so the editor
 *  never takes a menu of its own for rows the page showed. The state's names only a menu picked on this page, the one
 *  it is to draw with (none: the one the set edited opens on, which the state then names). The login names neither. */
function placed(name, body) {
  if (name === "login" || name === "logout") return body;
  if (name === "state") return view.menu ? { ...body, menu: view.menu } : body;
  return { target: view.target, menu: curMenu(), ...body };
}

let webInFlight = 0;
if (typeof globalThis !== "undefined") {
  globalThis.__camsetWebBusy = () => webInFlight > 0;
}

/** One request to the editor: JSON in and out, or a file up (`file`) or down (a Response). A file sent up carries
 *  `body.discard` as a header, as it has no JSON body. A JSON request says where the page is (`placed`). */
async function api(name, body = {}, file = null) {
  webInFlight++;
  try {
    const withSession = !!session.token;
    const headers = session.headers();
    let payload;
    if (file) {
      headers["Content-Type"] = "application/octet-stream";
      headers["X-File-Name"] = encodeURIComponent(file.name);
      if (body.discard) headers["X-Camset-Discard"] = "1";   // the person agreed: the file may replace unsaved edits
      payload = file;
    } else {
      headers["Content-Type"] = "application/json";
      payload = JSON.stringify(placed(name, body));
    }
    let r;
    try {
      r = await fetch("/api/" + name, { method: "POST", headers, body: payload, cache: "no-store" });
    } catch {
      throw new Offline(UNREACHABLE);
    }
    const json = (r.headers.get("Content-Type") || "").startsWith("application/json");
    const j = json ? await r.json().catch(() => ({})) : null;
    const said = (j && j.error) || `${r.status} ${r.statusText}`;
    if (r.status === 401) {
      // a session that ended (12 hours unused, signed out, the page turned off or a new code): the code again
      if (withSession || (j && j.session === "ended")) {
        session.forget();
        throw new CodeError((j && j.error) || "Your session ended: enter the access code again.");
      }
      throw new CodeError(wherePut((j && j.error) || "The access code was not accepted."));
    }
    if (r.status === 429) throw new TooMany(wherePut((j && j.error) || "Too many wrong access codes reached the editor: it takes none for a minute."));
    if (r.status === 503) throw new Offline(said, Boolean(j && j.closed));
    if (!r.ok) throw new Refused(said, r.status, j);
    session.touch();
    return json ? j : r;
  } finally {
    webInFlight--;
  }
}

/** Upload a large binary file (such as Sony's SDK .zip) with live progress callback using XMLHttpRequest. */
async function uploadWithProgress(name, file, onProgress) {
  if (typeof XMLHttpRequest !== "function") {
    return api(name, {}, file);
  }
  const withSession = !!session.token;
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open("POST", "/api/" + name, true);
    const hdrs = session.headers();
    for (const [k, v] of Object.entries(hdrs)) xhr.setRequestHeader(k, v);
    xhr.setRequestHeader("Content-Type", "application/octet-stream");
    xhr.setRequestHeader("X-File-Name", encodeURIComponent(file.name));
    if (xhr.upload && typeof onProgress === "function") {
      xhr.upload.addEventListener("progress", (ev) => {
        if (ev.lengthComputable && ev.total > 0) {
          onProgress(Math.min(100, Math.round((ev.loaded / ev.total) * 100)));
        }
      });
    }
    xhr.addEventListener("error", () => reject(new Offline(UNREACHABLE)));
    xhr.addEventListener("abort", () => reject(new Refused("Upload cancelled.", 0, null)));
    xhr.addEventListener("load", () => {
      const ct = xhr.getResponseHeader("Content-Type") || "";
      let j = null;
      if (ct.startsWith("application/json")) {
        try { j = JSON.parse(xhr.responseText || "{}"); } catch { j = {}; }
      }
      const said = (j && j.error) || `${xhr.status} ${xhr.statusText}`;
      if (xhr.status === 401) {
        if (withSession || (j && j.session === "ended")) {
          session.forget();
          reject(new CodeError((j && j.error) || "Your session ended: enter the access code again."));
        } else {
          reject(new CodeError(wherePut((j && j.error) || "The access code was not accepted.")));
        }
        return;
      }
      if (xhr.status === 429) { reject(new TooMany(wherePut(said))); return; }
      if (xhr.status === 503) { reject(new Offline(said, Boolean(j && j.closed))); return; }
      if (xhr.status < 200 || xhr.status >= 300) { reject(new Refused(said, xhr.status, j)); return; }
      session.touch();
      resolve(j || {});
    });
    xhr.send(file);
  });
}

let toastTimer = null;
/** A message at the foot of the page for 7 seconds (10 with Undo, which `undo` adds: one tap takes the change back). */
function toast(text, undo = false) {
  const t = $("toast");
  // its Undo, like the shortcut, only while the page is in use (not behind the login, a question or Write…)
  t.replaceChildren(plain(text), undo ? el("button", { class: "small", onclick: () => { t.hidden = true; if (pageInUse()) act("undo"); } }, plain("↺ Undo")) : "");
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { t.hidden = true; }, undo ? 10000 : 7000);
}

/** The code or the session was not accepted: nothing is kept for it any more, and the login asks again. */
function lostAccess(e) {
  store.remove("code");
  session.forget();
  code = null;
  showLogin(e.message);
}

/** A failure of a request the person made: the login, the editor-closed notice, or the reason in the toast. */
function failed(e) {
  if (e instanceof CodeError) lostAccess(e);
  else {
    if (e instanceof Offline) goneAway(e, true);
    toast(e.message);
  }
}

let loginRound = 0;

/** The login in place of the page: every window, menu and picker over the page closed, the editor-closed notice
 *  taken down (the login says what went wrong), a Write check still running ended, the toast (and its Undo) gone,
 *  and a poll already on its way dropped when it answers, so it cannot replace the login's message with its own. */
function showLogin(msg) {
  loginRound += 1;
  clearTimeout(pollTimer);
  clearTimeout(retryLogin);
  clearTimeout(toastTimer);
  polls += 1;
  loading += 1;
  notAway();
  for (const w of Object.keys(xp.windows)) closeWindow(w);
  hideMyMenu(false);
  closeMore(false);
  cmpHideMenu();
  cmpPickClose();
  if (typeof closeFuncPicker === "function") closeFuncPicker(false);
  if (typeof hideCmpPop === "function") hideCmpPop();
  if (askOpen) askOpen(false);
  xp.sendRound += 1;
  xp.dismissedUnlock.clear();
  $("toast").hidden = true;
  $("app").hidden = true;
  // the modal windows emptied too: the Camera link report, still in the state after the code is entered again, is
  // then shown as a modal window again, not just unhidden
  for (const w of ["ask", "send", "unlock", "report"]) {
    $(w).hidden = true;
    $(w).replaceChildren();
    $(w).dataset.key = "";
    setDialog($(w), false);
  }
  $("login").hidden = false;
  $("login-msg").textContent = msg || "";
  $("code").focus();
}

let retryLogin = null;
async function connect() {
  clearTimeout(retryLogin);
  try {
    // the code for a session, once; an editor without sessions does not know `login` and takes the code each time
    if (code && !session.token) {
      try {
        session.take(await api("login"));
      } catch (e) {
        if (!(e instanceof Refused)) throw e;
      }
    }
    state = await api("state", { target: view.target });
  } catch (e) {
    if (e instanceof CodeError) lostAccess(e);
    else {
      // the code is kept: the editor is out of reach, or takes no code for a while (too many wrong ones, from
      // anywhere); the page tries again by itself
      showLogin(e.message);
      if (code) {
        $("code").value = code;
        retryLogin = setTimeout(connect, e instanceof TooMany ? 30000 : 10000);
      }
    }
    return;
  }
  if (!session.token && code) store.set("code", code);
  notAway();
  $("login").hidden = true;
  $("app").hidden = false;
  render();
  schedule();
}

function schedule() {
  clearTimeout(pollTimer);
  const wait = document.hidden ? 15000 : away.since ? 4000 : away.slow ? 10000 : state && state.job ? 1000 : 2500;
  pollTimer = setTimeout(poll, wait);
}

/** The editor closed, or a few polls in a row could not reach it (`now`: at once): a notice over the page with a
 *  Retry, and the page's controls out of use until it answers again. */
function goneAway(e, now) {
  away.fails += 1;
  if (!(now || e.closed || away.fails >= 2)) return;
  if (!away.since) {
    away.since = Date.now();
    away.file = state && state.file ? { name: state.file.name, edits: state.edits } : null;
  }
  if (typeof closeFuncPicker === "function") closeFuncPicker(false);
  if (typeof hideCmpPop === "function") hideCmpPop();
  setText($("offline-why"), e.message);
  $("offline").hidden = false;
  for (const id of ["top", "side", "central", "windows"]) $(id).inert = true;
  $("app").classList.add("away");
}

/** The editor-closed notice taken down, and the page's controls back in use. */
function notAway() {
  away.since = 0;
  away.fails = 0;
  $("offline").hidden = true;
  for (const id of ["top", "side", "central", "windows"]) $(id).inert = false;
  $("app").classList.remove("away");
}

/** The editor answers again: the notice goes, and the page says what changed if the editor restarted meanwhile. */
function backAgain(s) {
  away.fails = 0;
  if (!away.since) return;
  const was = away.file, now = s.file;
  notAway();
  if (was && (!now || now.name !== was.name)) {
    toast(now ? `The editor restarted: the open file is now ${now.name}.`
      : `The editor restarted with no file open${was.edits ? `; the ${was.edits} unsaved edit(s) shown before are gone` : ""}.`);
  }
  drawn = null;
}

/** Ask for the state again and draw it; nothing while the login is shown (a request would only be refused, and the
 *  refusal would replace the login's message). */
async function poll() {
  if ($("app").hidden) return;
  const n = ++polls;
  try {
    const req = state && state.poll_sig ? { target: view.target, since_rev: state.poll_sig } : { target: view.target };
    const s = await api("state", req);
    if (n !== polls) return;
    if (s && s.unchanged) {
      away.slow = false;
      $("status").classList.remove("bad");
      schedule();
      return;
    }
    // a file opened since the camera's menu was picked opens on its own menu, as in the window: asked for again so
    const openedChanged = s.opened !== xp.opened;
    if (openedChanged) {
      const was = xp.opened;
      xp.opened = s.opened;
      if (was !== undefined && view.menu) {
        view.menu = null;
        return poll();
      }
    }
    const nextScope = s.fold_scope || null;
    const nextPolicy = s.effective_menu_open || "remember";
    const policyChanged = openedChanged || nextScope !== xp.foldScope || nextPolicy !== xp.lastEffectiveOpen;
    // a menu picked that the camera's menus no longer hold (another definition): the one the editor names from now on
    if (view.menu && s.menus && !s.menus.some((m) => m.name === view.menu)) view.menu = null;
    if (!state || state.rev !== s.rev) xp.inlineCache.clear();
    state = s;
    if (policyChanged && typeof applyWebOpenPolicy === "function") applyWebOpenPolicy(s);
    away.slow = false;
    backAgain(s);
    $("status").classList.remove("bad");
    render();
  } catch (e) {
    if (n !== polls) return;
    if (e instanceof CodeError) { lostAccess(e); return; }
    if (e instanceof Offline) goneAway(e, false);
    away.slow = e instanceof TooMany;
    setText($("status"), e.message);
    $("status").title = e.message;
    $("status").classList.add("bad");
  }
  schedule();
}

async function refresh() {
  clearTimeout(pollTimer);
  await poll();
}

/** Ask the editor to do something, then show the outcome; a refusal goes to the toast in the editor's words.
 *  `done` draws the answer at once (before the state is asked for again), `undo` puts back what the page showed
 *  when the editor did not take it (a control the person changed). A control of the page tapped or clicked lets go of
 *  the focus, so the page is drawn again with the answer (it is not drawn under a field that has the focus); one
 *  reached with the keyboard keeps it, and the rows drawn again carry it to the same control (`swapNode`). */
async function act(name, body = {}, file = null, { done = null, undo = null } = {}) {
  const round = loginRound;
  const a = document.activeElement;
  if (a && $("content").contains(a) && !keyboardFocus()) a.blur();
  let counted = true;
  webInFlight++;
  try {
    const j = await api(name, body, file);
    if (round !== loginRound) return null;
    // a change the editor holds back with a question (`ask`: a box whose untick on the camera changes other settings
    // too, as the window asks it): its choices and Cancel, then the same request again with the answer chosen in the
    // field the question names and the file's state the question was asked of (`rev`, sent back as `ask_rev`: the
    // editor refuses an answer to a file since changed); Cancel changes nothing and puts the control back
    if (j && j.ask && Array.isArray(j.ask.choices)) {
      if (counted) { webInFlight--; counted = false; }
      const answer = await choose(j.ask);
      if (round !== loginRound) return null;
      if (answer === null) {
        if (undo) undo({ body: j });
        await refresh();
        return null;
      }
      return act(name, { ...body, [j.ask.field]: answer, ask_rev: j.ask.rev }, file, { done, undo });
    }
    keepCamera(j);
    if (name === "set" || name === "revert" || name === "restore" || name === "activate") xp.inlineCache.clear();
    if (done) done(j);
    await refresh();
    return j;
  } catch (e) {
    if (round !== loginRound) return null;
    if (e instanceof CodeError) { lostAccess(e); return null; }
    failed(e);
    if (undo) undo(e);
    await refresh();
    return null;
  } finally {
    if (counted) webInFlight--;
  }
}

/** A request that replaces the open file (Read, Open…, a recent file, a kept copy, the sample, Switch to USB and read).
 *  With unsaved edits it asks first, and tells the editor to discard them only once the person agreed (`discard`, a
 *  header for a file sent up). An editor holding edits the page did not know of (made in its window a moment
 *  ago) refuses (409), and the page asks then. `why(n)` is the question for n unsaved edits; edits the camera holds
 *  but the file does not are said to be so first, in the editor's words (`on_camera`). */
async function replaceActFor(src, name, body, file, title, why, yes) {
  const round = loginRound;
  const f = src === "b" ? (state && state.compare && state.compare.b) : (state && state.file);
  const n = f ? f.changes : 0;
  const camera = n && f && f.on_camera ? f.on_camera + " " : "";
  if (n && !(await ask(title, camera + why(n, f), yes))) return null;
  if (round !== loginRound) return null;
  let discard = n > 0;
  for (;;) {
    try {
      const j = await api(name, discard ? { ...body, discard: true } : body, file);
      if (round !== loginRound) return null;
      await refresh();
      return j;
    } catch (e) {
      if (round !== loginRound) return null;
      if (!discard && e instanceof Refused && e.status === 409 && /unsaved edit/i.test(e.message)) {
        if (!(await ask(title, e.message, yes))) return null;
        if (round !== loginRound) return null;
        discard = true;
        continue;
      }
      failed(e);
      await refresh();
      return null;
    }
  }
}

function replaceAct(name, body, file, title, why, yes) {
  return replaceActFor("a", name, body, file, title, why, yes);
}

/** The open file's edits in a question: "N unsaved edit(s)", or "N edit(s)" after the editor's line saying they are on
 *  the camera but not saved to a file (`replaceAct`). */
const unsavedNoun = (n, f = null) => {
  const doc = f || (state && state.file);
  return doc && doc.on_camera ? `${n} edit(s)` : `${n} unsaved edit(s)`;
};

/** Opening a file the editor has on its computer replaces the open one. */
const opening = (what) => (n, f = null) => `Opening ${what} replaces the open file and its ${unsavedNoun(n, f)} in the editor.`;

function openRecentFor(i, src = "a") {
  const r = (state.recent || [])[i];
  if (!r) return;
  if (src === "base") { act("open_recent", { index: i, src: "base" }); return; }
  const label = src === "b" ? `${r.name} as file B` : r.name;
  replaceActFor(src, "open_recent", { index: i, src }, null, "Open a recent file", opening(label), "Open anyway");
}

function openRecent(i) {
  openRecentFor(i, "a");
}

/** Reading the camera replaces the open file. */
const reading = (n) => `Reading the camera replaces the open file and its ${unsavedNoun(n)} in the editor. Download the file first to keep them.`;

/** Ask the editor for a file and hand it to the browser as a download, by the name the editor gives it (the window's
 *  Save and Export dialogs); `said(file)` is the message after it. */
async function downloadAnswer(name, body, fallback, said = (file) => `Downloaded ${file}`) {
  const round = loginRound;
  try {
    const r = await api(name, body);
    if (round !== loginRound) return;
    if (!(r instanceof Response)) throw new Error("The editor sent no file.");
    const file = (/filename="([^"]+)"/.exec(r.headers.get("Content-Disposition") || "") || [])[1] || fallback;
    const url = URL.createObjectURL(await r.blob());
    const a = el("a", { href: url, download: file });
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 10000);
    toast(said(file));
    refresh();
  } catch (e) {
    if (round === loginRound) failed(e);
  }
}

/** The open file with its edits, downloaded; the message says when the camera may not take some of them, and, for the
 *  sample or a file made from it, that it must never be loaded into a camera (`sample_words`, the editor's). */
function downloadFile(src = "a") {
  const body = src === "b" ? { src: "b" } : {};
  return downloadAnswer("file", body, "CAMSET.DAT", (file) => {
    const f = src === "b" ? ((state && state.compare && state.compare.b) || {}) : ((state && state.file) || {});
    const said = f.issues ? `Downloaded ${file}. ${f.issues} changed value(s) the camera is not known to take: Write lists them.` : `Downloaded ${file}`;
    return f.sample_words ? `${said}${said.endsWith(".") ? "" : "."} ${f.sample_words}` : said;
  });
}

/** Describe for support…: how a file is laid out, without any settings values (file A, B or the base). */
function downloadLayout(src) {
  return downloadAnswer("layout", { src }, "camera_layout.json");
}

/** Sign out: the session ends at the editor when it has sessions, and this browser forgets the code and the token. */
async function signOut() {
  if (session.token) {
    try { await api("logout"); } catch { /* the session ends here in any case */ }
  }
  session.forget();
  store.remove("code");
  code = null;
  $("code").value = "";
  xp.camera = null;
  showLogin("Signed out. Enter the access code to use the page again.");
}

// --- the windows and questions floating over the page ---

const FOCUSABLE = "button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), summary, [tabindex]:not([tabindex='-1'])";

/** The windows open, the last on top: each a dialog (named by its title), with the focus moved into it when it opens
 *  and given back where it was when it closes; Escape closes the top one. A modal one (a question, Write, the
 *  Camera link report) dims the page and keeps the rest out of reach. */
const dialogs = [];
function setDialog(box, open, { modal = false, close = null, back = undefined } = {}) {
  const i = dialogs.findIndex((d) => d.box === box);
  let closed = null;
  if (open) {
    const t = box.querySelector(".title > span") || box.querySelector(".title");
    if (t) {
      t.id = box.id + "-title";
      box.setAttribute("aria-labelledby", t.id);
    }
    box.setAttribute("role", modal ? "alertdialog" : "dialog");
    box.setAttribute("aria-modal", String(modal));
    if (i >= 0) {
      dialogs[i].close = close;
      if (back !== undefined) dialogs[i].back = back;
      delete box._dialogBack;
      return;
    }
    const explicitBack = back !== undefined ? back : box._dialogBack;
    delete box._dialogBack;
    const backEl = explicitBack && explicitBack !== document.body ? explicitBack : document.activeElement;
    dialogs.push({ box, modal, close, back: backEl });
    if (!box.hasAttribute("tabindex")) box.setAttribute("tabindex", "-1");
    const first = box.querySelector(".wbody " + FOCUSABLE.split(", ").join(", .wbody ")) || box;
    first.focus({ preventScroll: true });
  } else if (i >= 0) {
    delete box._dialogBack;
    [closed] = dialogs.splice(i, 1);
  }
  const top = [...dialogs].reverse().find((d) => d.modal);
  $("backdrop").hidden = !top;
  $("app").inert = !!top;
  for (const d of dialogs) d.box.inert = !!top && d !== top;
  if (closed) {
    if (closed.back && closed.back !== document.body && document.contains(closed.back) && !closed.back.closest("[inert], [hidden]")) {
      closed.back.focus({ preventScroll: true });
    } else if (top && !top.box.contains(document.activeElement)) {
      const first = top.box.querySelector(".wbody " + FOCUSABLE.split(", ").join(", .wbody ")) || top.box;
      first.focus({ preventScroll: true });
    }
  }
}

/** What names the control that has the focus inside `scope`, to find it again once `scope` is drawn anew:
 *  - the setting it belongs to (the nearest `data-key`), and which of that setting's places in `scope` it is in (Main
 *    shows a setting as a tile and as a row; a flat list shows a sub-choice as a row and beside its owner's option);
 *  - its part of the setting (`data-ctl`: its value control, its name, a compare cell's column), else its kind and its
 *    words (its label, else its text);
 *  - and which of those it is, when several match.
 *  Never its place among all the controls: a row's controls come, go and grey out with its value ("+" at the top of
 *  the range, Revert once it is edited), so a place would name another control, and the next key press would act on
 *  it. Null when the focus is not in `scope`. */
function focusMark(scope) {
  const a = document.activeElement;
  if (!a || a === scope || !scope.contains(a)) return null;
  const holder = a.closest("[data-key]");
  const key = holder && (holder === scope || scope.contains(holder)) ? holder.dataset.key : null;
  const mark = { key, place: key ? holdersOf(scope, key).indexOf(holder) : 0, part: a.dataset.ctl || null, tag: a.tagName, words: controlWords(a), nth: 0 };
  mark.nth = controlsOf(scope, mark).indexOf(a);
  return mark;
}

/** A control's words, which tell it apart from the others of its setting: its label, else its text. */
function controlWords(c) {
  return c.getAttribute("aria-label") || c.textContent.trim();
}

/** The elements in `scope` (itself included) that show the setting `key`, in the page's order. */
function holdersOf(scope, key) {
  const sel = `[data-key="${CSS.escape(key)}"]`;
  return [...(scope.matches(sel) ? [scope] : []), ...scope.querySelectorAll(sel)];
}

/** The controls in `scope` that can take the focus and belong to the setting `mark` names, in the same place of the
 *  page (not to a row of sub-choices in its details): those of `part` (a `data-ctl`), else of `mark`'s kind and words.
 *  A place no longer there falls back to the setting's first. */
function controlsOf(scope, mark, part = mark.part) {
  const holders = mark.key ? holdersOf(scope, mark.key) : [scope];
  const holder = holders[mark.place] || holders[0];
  if (!holder) return [];
  return [...holder.querySelectorAll(FOCUSABLE)].filter((c) => (!mark.key || c.closest("[data-key]") === holder)
    && (part ? c.dataset.ctl === part : c.tagName === mark.tag && controlWords(c) === mark.words));
}

/** Put the focus back on the control `mark` names, in `scope` drawn anew. In a setting whose control is gone or greyed
 *  out (the "+" of a value now at its top), the setting's value control takes it, else its name: never another
 *  button, which a key press would then press. In a window, a control gone or greyed out (a button off while the
 *  camera is busy) leaves the focus on the window itself, so Tab goes on inside it. Else, nothing found, the focus
 *  stays where the browser left it. */
function focusAgain(scope, mark) {
  if (!mark) return;
  const c = controlsOf(scope, mark)[mark.nth] || (mark.key ? controlsOf(scope, mark, "value")[0] || controlsOf(scope, mark, "name")[0] : null);
  if (c) c.focus({ preventScroll: true });
  else if (!mark.key && scope.hasAttribute("tabindex")) scope.focus({ preventScroll: true });
}

/** Put focus on the first visible control inside open modal/window dialogs if focus fell onto the body. */
function refocusModalIfLost(box) {
  if (!box || box.hidden || !box.matches || !box.matches("#connect, #history, #changelog, #send, #settings, #backups, #samples, #ask, #unlock, #report")) return;
  const top = dialogs[dialogs.length - 1];
  if (top && top.box !== box) return;
  const a = document.activeElement;
  if (!a || a === document.body || a === document.documentElement) {
    const first = box.querySelector(".wbody " + FOCUSABLE.split(", ").join(", .wbody ")) || box.querySelector(FOCUSABLE);
    if (first && typeof first.focus === "function") first.focus({ preventScroll: true });
  }
}

/** Draw a window's contents again, the focus kept on the same control where it can be (`focusMark`). */
function refill(box, ...kids) {
  const mark = focusMark(box);
  box.replaceChildren(...kids);
  focusAgain(box, mark);
  refocusModalIfLost(box);
}

/** Fill one of the modal windows (egui's Window): a title bar, then its contents; `close` is what Escape does. */
function showWindow(box, title, close, ...kids) {
  refill(box, el("div", { class: "title" }, title), el("div", { class: "wbody" }, ...kids));
  box.hidden = false;
  setDialog(box, true, { modal: true, close });
  refocusModalIfLost(box);
}

/** A question in the page (not a browser dialog): resolves true for `yes`. */
function ask(title, text, yes) {
  if (askOpen) askOpen(false);
  return new Promise((resolve) => {
    const box = $("ask");
    const done = (v) => { askOpen = null; box.hidden = true; box.replaceChildren(); setDialog(box, false); resolve(v); };
    askOpen = done;
    showWindow(box, title, () => done(false), el("p", {}, text), el("div", { class: "buttons" },
      el("button", { onclick: () => done(true) }, yes),
      el("button", { onclick: () => done(false) }, "Cancel")));
  });
}

/** A question the editor asks with choices of its own (`q`: its title and words, each choice as [words, answer,
 *  hover, why it cannot be chosen or null], Cancel's hover), in the same window as `ask`: the answer chosen, or null
 *  for Cancel, the window closed, or another question taking its place. A choice that cannot be made is greyed out
 *  (`offButton`): it stays reachable, says why on hover and when pressed, and leaves the question open. */
function choose(q) {
  if (askOpen) askOpen(false);
  return new Promise((resolve) => {
    const box = $("ask");
    const done = (v) => { askOpen = null; box.hidden = true; box.replaceChildren(); setDialog(box, false); resolve(v); };
    askOpen = () => done(null);
    showWindow(box, q.title, () => done(null), el("p", {}, q.text), el("div", { class: "buttons" },
      ...q.choices.map(([words, answer, hover, why]) => offButton({ title: why || hover || undefined }, words, () => done(answer), why || "")),
      el("button", { title: q.cancel || undefined, onclick: () => done(null) }, "Cancel")));
  });
}


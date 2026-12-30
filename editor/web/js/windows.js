// --- Write… ---

async function openSend(src = "a", triggerEl = null) {
  if (xp.sending) return;
  const back = (triggerEl && triggerEl !== document.body) ? triggerEl : document.activeElement;
  const box = $("send");
  if (box && back && back !== document.body && !box.contains(back)) box._dialogBack = back;
  xp.sending = true;
  try {
    await checkSend(src);
  } finally {
    xp.sending = false;
  }
}

/** The Write window closed. */
function closeSend() {
  const box = $("send");
  box.hidden = true;
  box.replaceChildren();
  setDialog(box, false);
}

/** The check behind Write…; it ends, asking nothing more, once its window is closed or the login takes the page's
 *  place (`xp.sendRound`): behind the login a request would carry no code, which the editor counts as a wrong one. */
async function checkSend(src = "a") {
  const box = $("send");
  const round = xp.sendRound;
  let closed = false;
  const gone = () => closed || round !== xp.sendRound || $("app").hidden;
  const title = src === "b" ? "Write File B to camera" : "Write to camera";
  let j;
  try { j = await api("send_check", { read: true, src }); } catch (e) { if (!gone()) failed(e); await refresh(); return; }
  if (gone()) return;
  if (j.reading) {
    const close = () => {
      closed = true;
      closeSend();
      // the read goes on (a camera action is never cut short), but nobody waits for it any more
      api("send_cancel").catch(() => {});
    };
    box.classList.remove("alarm");
  showWindow(box, title, close,
      el("div", { class: "set-row" }, el("span", { class: "spinner" }), el("strong", {}, "Reading the camera, to list what this write changes…")),
      el("p", { class: "small weak" }, `${state && state.read_time ? `Usually about ${state.read_time}. ` : ""}Nothing is written until you press Write to camera.`),
      el("div", { class: "buttons" },
        el("button", { disabled: true, title: "The camera is read first, so the window can list what the write changes" }, "Write to camera"),
        el("button", { onclick: close }, "Cancel")));
    // the editor is busy with the camera while it reads: the state names the job (asked every second meanwhile)
    const until = Date.now() + 180000;
    await refresh();
    while (!gone() && state && state.job && Date.now() < until) {
      await new Promise((r) => setTimeout(r, 1000));
      await refresh();
    }
    if (gone()) return;
    try { j = await api("send_check", { src }); } catch (e) {
      if (gone()) return;
      closeSend();
      await refresh();
      // a read that failed: the Camera link report says why, so the toast does not say it twice
      if (!(e instanceof Refused && state && state.report)) failed(e);
      return;
    }
    if (gone()) return;
    if (j.reading) {
      closeSend();
      toast("The camera is still being read. Press Write again in a moment.");
      return;
    }
  }
  drawSend(j);
}

/** The values the Write window lists (`issues`), under what each is (`kind`, its line on hover and under it), in the
 *  editor's order, as the window lists them. */
function issueGroups(issues) {
  const out = [];
  for (const i of issues) {
    const last = out[out.length - 1];
    if (last && last.kind === i.kind) last.rows.push(i);
    else out.push({ kind: i.kind, line: i.kind_line, rows: [i] });
  }
  return out.flatMap((g) => [
    el("p", { class: "strong issue-kind", title: g.line || undefined }, g.kind),
    g.line ? el("p", { class: "small weak" }, g.line) : null,
    el("div", { class: "scrollx" }, el("table", { class: "egrid" }, el("tbody", {}, ...g.rows.map((i) =>
      el("tr", {}, el("td", {}, i.name), el("td", {}, el("strong", {}, i.value)), el("td", { class: "small" }, i.reason)))))),
  ]).filter(Boolean);
}

/** The Write window's check: what the write changes, how long to leave the camera on, a write that would turn the
 *  link off (Write anyway, once a box says it is understood), and the values the camera is not known to take, under
 *  what each is; the all-clear only when the editor sends no value, in its words (every changed one checked on the
 *  camera, or one of a list proved partly on another setting, which it says). With
 *  values listed, the button says it writes them anyway. */
function drawSend(j) {
  const box = $("send");
  const close = closeSend;
  const round = xp.sendRound;
  const src = j.src || "a";
  const title = src === "b" ? "Write File B to camera" : "Write to camera";
  // a file that would turn off the link the editor uses: sending it may leave the camera out of reach
  const risky = j.warnings.length > 0;
  const words = j.words || {};
  // what only the camera's copy shows (`camera_only`) is no flagged value, though it keeps the all-clear away
  const flagged = j.issues.filter((i) => !i.camera_only).length;
  const theirs = j.issues.length - flagged;
  const unregSlots = Array.isArray(j.unregistered_slots) ? j.unregistered_slots : [];
  const blockedUnreg = unregSlots.length > 0 && !j._allowUnreg;
  // the file the check was made for (`rev`): the editor writes nothing if the file changed meanwhile
  const label = flagged ? `Write anyway, with ${flagged} flagged` : risky || theirs ? "Write anyway" : "Write to camera";
  const go = el("button", { disabled: risky || blockedUnreg, onclick: async () => { close(); await act("send", j.rev ? { rev: j.rev, src } : { src }); } }, label);
  const sure = risky ? el("input", { type: "checkbox", onchange: (e) => { go.disabled = blockedUnreg || !e.target.checked; } }) : null;
  const again = async () => {
    await act("revert_flagged", { src });
    if ($("send").hidden || $("app").hidden || round !== xp.sendRound) return;
    try {
      const next = await api("send_check", { src });
      if ($("send").hidden || $("app").hidden || round !== xp.sendRound) return;
      drawSend(next);
    } catch (e) {
      if (!$("send").hidden && !$("app").hidden && round === xp.sendRound) failed(e);
    }
  };
  box.classList.toggle("alarm", risky);
  const rv = j.review;
  const topNodes = [];
  const footNodes = [];
  if (rv) {
    if (Array.isArray(rv.chips) && rv.chips.length) {
      topNodes.push(el("div", { class: "send-chips" }, ...rv.chips.map((c) =>
        el("span", { class: "send-chip", title: c.tooltip || undefined }, plain(c.label)))));
    }
    const ch = rv.changes;
    if (ch) {
      if (ch.kind === "diff") {
        const diffRows = (ch.rows || []).map((r) =>
          el("tr", {},
            el("td", {}, r.name),
            el("td", {}, el("span", { class: "weak" }, r.before), " ", plain("➡"), " ", el("strong", { class: "now" }, r.after))));
        topNodes.push(el("div", { class: "send-card" },
          el("div", { class: "send-card-head" }, plain(ch.heading || "Changes on camera")),
          el("div", { class: "send-diff-scroll" },
            el("table", { class: "egrid" }, el("tbody", {}, ...diffRows)),
            ch.more > 0 ? el("p", { class: "small weak" }, `… and ${ch.more} more (see All edits for the full list)`) : null)));
      } else {
        topNodes.push(el("div", { class: "send-card" },
          el("div", { class: "send-card-head" }, plain(ch.heading || "Changes on camera")),
          el("p", { class: ch.warn ? "warn" : "small weak" }, plain(ch.text || ""))));
      }
    }
    let tipOpen = !rv.safety_seen;
    const safetyTitle = el("strong", {}, rv.safety_seen ? "Safety tips — full settings replacement" : "First-time safety tip — full settings replacement");
    let gotItBtn = null;
    const tipBtn = el("button", {
      class: "small",
      hidden: !rv.safety_seen,
      "aria-expanded": String(tipOpen),
      onclick: () => {
        tipOpen = !tipOpen;
        safetyBox.hidden = !tipOpen;
        tipBtn.textContent = tipOpen ? "ℹ Hide tips" : "ℹ Safety tips";
        tipBtn.setAttribute("aria-expanded", String(tipOpen));
      },
    }, tipOpen ? "ℹ Hide tips" : "ℹ Safety tips");
    const safetyBox = el("div", { class: "send-safety", hidden: !tipOpen },
      el("div", { class: "send-safety-head" }, safetyTitle, gotItBtn = !rv.safety_seen
        ? el("button", {
            class: "small",
            title: "Hide this tip on future writes (you can still open ℹ Safety tips anytime)",
            onclick: () => {
              rv.safety_seen = true;
              tipOpen = false;
              safetyBox.hidden = true;
              gotItBtn.hidden = true;
              safetyTitle.textContent = "Safety tips — full settings replacement";
              tipBtn.hidden = false;
              tipBtn.textContent = "ℹ Safety tips";
              tipBtn.setAttribute("aria-expanded", "false");
              api("prefs", { name: "write_safety_seen", value: true }).catch(() => {});
            },
          }, "Got it")
        : null),
      el("ul", {}, ...(rv.safety_bullets || []).map((b) => el("li", {}, plain(b)))));
    footNodes.push(safetyBox);
    footNodes.push(el("div", { class: "send-foot" },
      el("span", { class: "small weak" }, plain(rv.footer || "")),
      tipBtn));
  } else {
    topNodes.push(el("div", {}, ...j.summary.map(([t, warn]) => el("p", { class: warn ? "edit" : "" }, plain(t)))));
    topNodes.push(el("p", { class: "small weak" }, "The whole file is written and the camera restarts; memories, custom keys and everything else in the file are replaced by what the file holds."));
    if (j.leave_on) topNodes.push(el("p", {}, plain(j.leave_on)));
  }
  if (blockedUnreg) {
    const slotList = unregSlots.map((s) => s.name).join(", ");
    topNodes.unshift(el("div", { class: "send-warn" },
      el("p", { class: "strong warn" }, "Register edited memory slot on the camera first"),
      el("p", { class: "small" }, j.unregistered_warning || `Edits to ${slotList} may not activate until saved once on the camera body.`),
      el("p", { class: "small strong" }, `Save to ${slotList} once on the camera${(state && state.memory_register_path) ? ` (${state.memory_register_path})` : ""}, then click Re-check camera.`),
      el("div", { class: "buttons" },
        el("button", { class: "small", onclick: () => checkSend(src) }, "🔄 Re-check camera"),
        el("button", { class: "small", onclick: () => { j._allowUnreg = true; drawSend(j); } }, "Write other changes anyway"))));
  }
  showWindow(box, title, close,
    ...topNodes,
    j.warnings.length
      ? el("div", { class: rv ? "send-warn" : undefined }, ...j.warnings.map((w) => el("p", { class: "edit" }, plain(w))))
      : null,
    risky ? el("label", { class: "check", style: { "white-space": "normal" } }, sure, " I understand the camera may drop off the network, and that someone has to reach it to turn the link back on.") : null,
    j.issues.length
      ? el("div", { class: "issues" },
          flagged ? el("p", { class: "warn" }, words.issues || `${flagged} value(s) the camera is not known to take as written.`) : null,
          flagged && words.todo ? el("p", { class: "small" }, words.todo) : null,
          theirs && words.camera_only ? el("p", { class: "warn", "data-camera-only": "" }, words.camera_only) : null,
          ...issueGroups(j.issues),
          j.issues.some((i) => i.edited !== false && !i.camera_only) ? el("div", { class: "buttons" }, el("button", { onclick: again }, "Revert all flagged")) : null)
      : el("p", { class: "ok" }, plain(words.all_clear || "✔ Every changed value was checked on the camera and is one it takes.")),
    ...footNodes,
    el("div", { class: "buttons" }, go, el("button", { onclick: close }, "Cancel")));
}

// --- the windows: Settings (About is its last tab), Connect to the camera, Backups, Edit history and Changes, stacked
// from the top by when they were opened, the newest first (`toFront`) ---

// Settings' About tab, the last: its place in the editor's `SettingsTab::ALL`, whose labels come as `settings_tabs`
// (a test of the editor's holds the two together)
const SETTINGS_ABOUT = 5;

// the windows a question, Write, unlock confirmation and the Camera link report float in: they keep their place at the top of the stack
const FIXED_WINDOWS = ["ask", "send", "unlock", "report"];

function unlockDismissKey(fileInfo) {
  return fileInfo && fileInfo.unlock ? `${fileInfo.opened}:${fileInfo.unlock.kind}` : "";
}

function closeUnlockModal(dismissKey = null) {
  if (dismissKey) xp.dismissedUnlock.add(dismissKey);
  const box = $("unlock");
  if (!box.hidden) {
    box.hidden = true;
    box.replaceChildren();
    box.dataset.key = "";
    box.dataset.src = "";
    box.dataset.dismissKey = "";
    setDialog(box, false);
  }
}

function openUnlockModal(src, fileInfo) {
  const u = fileInfo && fileInfo.unlock;
  if (!u) return;
  const box = $("unlock");
  const isB = src === "b";
  const dismissKey = unlockDismissKey(fileInfo);
  const key = JSON.stringify([src, dismissKey, u]);
  if (!box.hidden && box.dataset.key === key) return;
  box.dataset.key = key;
  box.dataset.src = src;
  box.dataset.dismissKey = dismissKey;
  const close = () => closeUnlockModal(dismissKey);
  if (u.kind === "unchecked") {
    const title = isB ? "Edit file B from another firmware" : "Edit a file from another firmware";
  showWindow(box, title, close,
      el("p", {}, `This file comes from firmware ${u.firmware}; the editor was checked on firmware ${u.checked_firmwares}. A firmware update can move settings, so the file opened view-only.`),
      el("p", { class: "strong" }, "Editing it anyway:"),
      el("ul", {},
        el("li", {}, `${u.held} of ${u.total} live settings sit where the editor expects them, and can be changed. The others stay locked.`),
        el("li", {}, "A setting a newer firmware changed may be refused: the camera can then reject the whole file, or change the value."),
        el("li", {}, "Before writing, the editor keeps the camera's current settings, so ↩ Put the camera back can undo the write; afterwards it reads the camera back and lists what differs."),
        el("li", {}, "Save As writes a new file. The file you opened stays as it is, and a copy of it is kept under 📂 Backups.")),
      el("div", { class: "buttons" },
        el("button", { onclick: async () => { closeUnlockModal(dismissKey); await act("edit_anyway", { src }); } }, "Edit this file"),
        el("button", { onclick: close }, "Keep view-only")));
  } else {
    const mixed = !!u.mixed;
    const title = mixed
      ? (isB ? "Unlock unverified settings in file B" : "Partly verified definition — unlock unverified settings?")
      : (isB ? "Edit file B with unverified draft definition" : "Edit with unverified draft definition");
    const lead = mixed
      ? `${u.model} firmware ${u.firmware} uses a partly verified definition (${u.proved} of ${u.all_settings} settings verified on camera); camera-verified settings are already editable, and unlocking lets you edit the remaining ${u.held} of ${u.total} live unverified settings.`
      : `${u.model} firmware ${u.firmware} is currently described by an unverified draft definition that has not yet been verified on a camera.`;
    const firstBullet = mixed
      ? `${u.held} of ${u.total} live unverified settings match the format of this file and will unlock alongside camera-verified settings. Unverified, conflicting, or unavailable settings stay locked.`
      : `${u.held} of ${u.total} live draft settings match the format of this file and can be changed. Unverified, conflicting, or unavailable settings stay locked.`;
    const cancelLabel = mixed ? "Keep unverified locked" : "Keep view-only";
  showWindow(box, title, close,
      el("p", {}, lead),
      el("p", { class: "strong" }, "Editing draft settings anyway:"),
      el("ul", {},
        el("li", {}, firstBullet),
        el("li", {}, "Every edited value is flagged as not yet checked on a camera in the pre-save and write review window, and a camera may reject the file or rewrite a value."),
        el("li", {}, "Before writing to a camera, the editor keeps the camera's current settings so ↩ Put the camera back can undo the write."),
        el("li", {}, "Save As writes a new file. The file you opened stays untouched, and a backup copy is kept under 📂 Backups.")),
      el("div", { class: "buttons" },
        el("button", { onclick: async () => { closeUnlockModal(dismissKey); await act("edit_draft", { src }); } }, "Edit draft settings"),
        el("button", { onclick: close }, cancelLabel)));
  }
}

function maybeAutoUnlock(f, cmpB) {
  const box = $("unlock");
  if (!box.hidden) {
    const activeInfo = box.dataset.src === "b" ? cmpB : f;
    const activeKey = unlockDismissKey(activeInfo);
    if (!activeKey || activeKey !== box.dataset.dismissKey) {
      closeUnlockModal();
    } else {
      return;
    }
  }
  if (dialogs.some((d) => d.modal)) return;
  for (const [src, fileInfo] of [["a", f], ["b", cmpB]]) {
    const k = unlockDismissKey(fileInfo);
    if (k && !(fileInfo && fileInfo.unlock && fileInfo.unlock.mixed) && !xp.dismissedUnlock.has(k)) {
      openUnlockModal(src, fileInfo);
      break;
    }
  }
}

/** Put a window at the front of the stack, under the questions (`FIXED_WINDOWS`), and on top of `dialogs`, so that
 *  Escape closes it first. #windows does not scroll and each window is as tall as the screen at most, so the windows
 *  stack by when they were opened or asked for, the newest first: one opened later never lands out of sight below
 *  another. Moved in the page itself, not only in its look, so Tab and a screen reader meet the windows as they are
 *  seen; the focus stays where it was, and where it goes back to when the window closes is unchanged. */
function toFront(box, focusIfNeeded = true) {
  const stack = $("windows");
  const first = [...stack.children].find((n) => n.tagName === "SECTION" && !FIXED_WINDOWS.includes(n.id));
  if (first && first !== box) {
    const had = document.activeElement;
    stack.insertBefore(box, first);
    if (had && box.contains(had) && document.activeElement !== had) had.focus({ preventScroll: true });
  }
  const i = dialogs.findIndex((d) => d.box === box);
  if (i >= 0 && !dialogs[i].modal) {
    const [d] = dialogs.splice(i, 1);
    const modal = dialogs.findIndex((x) => x.modal);
    dialogs.splice(modal < 0 ? dialogs.length : modal, 0, d);
  }
  if (focusIfNeeded && !box.hidden && !dialogs.some((x) => x.modal) && !box.contains(document.activeElement)) {
    const first = box.querySelector(".wbody " + FOCUSABLE.split(", ").join(", .wbody ")) || box.querySelector(FOCUSABLE);
    if (first && typeof first.focus === "function") first.focus({ preventScroll: true });
  }
}

/** Open one of the windows (`xp.windows`), with what it shows asked for afresh, at the front of the stack (`toFront`):
 *  a window open already comes to the front too. */
function openWindow(name, triggerEl = null) {
  const wasOpen = !!xp.windows[name];
  const box = $(name);
  if (!wasOpen && box) {
    const back = (triggerEl && triggerEl !== document.body) ? triggerEl : document.activeElement;
    if (back && back !== document.body && !box.contains(back)) box._dialogBack = back;
  }
  xp.windows[name] = true;
  xp.keys[name] = null;
  toFront($(name), !wasOpen);
  if (name === "connect") loadCameraCards(true);
  else if (name === "settings" && xp.settingsTab === 1) loadCameraCards();
  if (name === "backups") loadBackups();
  if (name === "history") xp.historyRev = null;
  if (name === "changelog") loadChangelog();
  drawWindows();
  if (name === "settings" && !wasOpen) {
    const tabBtn = $("settings") && $("settings").querySelector(".set-tabs button.on");
    if (tabBtn) tabBtn.focus({ preventScroll: true });
  }
}

/** Open Settings on one of its tabs (an index into `settings_tabs`), or turn the open Settings to it: drawn here, as
 *  its tab buttons draw it, since `drawWindows` leaves a window alone while one of its text fields has the focus. */
function openSettings(tab) {
  const wasOpen = !!xp.windows.settings;
  xp.settingsTab = tab;
  openWindow("settings");
  drawSettings();
  if (!wasOpen) {
    const tabBtn = $("settings") && $("settings").querySelector(".set-tabs button.on");
    if (tabBtn) tabBtn.focus({ preventScroll: true });
  }
}

function closeWindow(name) {
  xp.windows[name] = false;
  xp.keys[name] = null;
  if (name === "settings") xp.settingsResetAsk = false;
  if (name === "connect") { xp.connectLoginOpen = false; xp.connectManualOpen = null; xp.connectTipsOpen = null; xp.connectingCam = null; }
  $(name).hidden = true;
  $(name).replaceChildren();
  setDialog($(name), false);
}

function toggleWindow(name, triggerEl = null) {
  if (xp.windows[name]) closeWindow(name); else openWindow(name, triggerEl);
}

/** Fill one of the windows (Settings, Connect to the camera, Backups, Edit history): a title bar with its ✖, then its
 *  contents; what was scrolled stays scrolled. They float over the page as the window's do, not modal. */
function fillWindow(name, title, ...kids) {
  const box = $(name);
  const top = box.scrollTop;
  refill(box,
    el("div", { class: "title wtitle" }, el("span", {}, plain(title)),
      el("button", { class: "small sel", title: "Close", "aria-label": "Close", onclick: () => closeWindow(name) }, plain("✖"))),
    el("div", { class: "wbody" }, ...kids));
  box.hidden = false;
  box.scrollTop = top;
  setDialog(box, true, { close: () => closeWindow(name) });
  if (typeof refocusModalIfLost === "function") refocusModalIfLost(box);
}

/** True when the window was last drawn for `key` (nothing to do); else it is drawn now, for this key. */
function drawnFor(name, key) {
  if (xp.keys[name] === key) return true;
  xp.keys[name] = key;
  return false;
}

/** The open windows, drawn again when what they show changed, but not under the cursor of one of their fields. */
function drawWindows() {
  if (!state) return;
  const ck = JSON.stringify(state.camera || null);
  if (ck !== xp.cameraKey) {
    xp.cameraKey = ck;
    if (xp.windows.connect || (xp.windows.settings && xp.settingsTab === 1)) loadCameraCards();
  }
  const draw = { backups: drawBackups, samples: drawSamples, history: drawHistory, settings: drawSettings, connect: drawConnect, changelog: drawChangelog };
  for (const name of Object.keys(xp.windows)) {
    const box = $(name);
    if (!xp.windows[name]) {
      if (!box.hidden) closeWindow(name);
      continue;
    }
    const a = document.activeElement;
    if (a && box.contains(a) && a.tagName === "INPUT" && a.type !== "checkbox" && a.type !== "radio") continue;
    draw[name]();
  }
}

/** A frame of the window's Settings and camera cards, with its title. */
function setCard(title, ...kids) {
  return el("div", { class: "set-card" }, el("div", { class: "ct" }, title), ...kids);
}

/** A card that folds, as the window's setup steps; whether it is open is kept while the page is open. */
function folding(id, title, ...kids) {
  const d = el("details", { class: "grp", open: xp.folds.has(id) }, el("summary", {}, title), ...kids);
  d.addEventListener("toggle", () => { if (d.open) xp.folds.add(id); else xp.folds.delete(id); });
  return d;
}

/** A collapsible card (`<details class="set-card grp">`) whose initial open state follows `defaultOpen` until toggled. */
function cardFold(id, defaultOpen, title, ...kids) {
  const isOpen = xp.cardFolds.has(id) ? xp.cardFolds.get(id) : !!defaultOpen;
  const d = el("details", { class: "set-card grp", open: isOpen }, el("summary", {}, plain(title)), ...kids);
  d.addEventListener("toggle", () => { xp.cardFolds.set(id, d.open); });
  return d;
}

/** egui's selectable label. */
function selButton(on, label, onclick, title) {
  return el("button", { class: "sel" + (on ? " on" : ""), onclick, title }, label);
}

/** Whether one of the editor's switches is the desktop app's only (`prefs.desktop`, or not in `prefs.page_sets`). */
function deskOnly(name) {
  const p = (state && state.prefs) || {};
  return (Array.isArray(p.desktop) && p.desktop.includes(name)) || (Array.isArray(p.page_sets) && !p.page_sets.includes(name));
}

/** A checkbox for one of the editor's own switches: the change goes to the editor, which keeps it; one the desktop
 *  app keeps to itself is shown as it stands. */
function prefBox(name, label, opts = {}) {
  if (deskOnly(name)) return deskBox(state.prefs[name], label);
  const box = el("input", { type: "checkbox", disabled: opts.disabled });
  box.checked = !!state.prefs[name];
  box.addEventListener("change", () => act("prefs", { name, value: box.checked }));
  return el("div", { class: "set-row" }, el("label", { class: "check wrap", title: opts.title }, box, label));
}

/** A switch of the window's own, shown as it stands: it is set in the desktop app. */
function deskBox(on, label) {
  const box = el("input", { type: "checkbox", disabled: true });
  box.checked = !!on;
  return el("div", { class: "set-row" }, el("label", { class: "check wrap", title: "Set in the desktop app" }, box, label,
    el("span", { class: "small weak" }, "(set in the desktop app)")));
}

/** A control the page cannot offer (a dialog on the editor's computer), greyed out with where it is. */
function deskButton(label, where) {
  return el("span", { title: where }, el("button", { disabled: true }, label));
}

/** Settings, as the window's: its six tabs, each with its subtitle and cards, About the last (`SETTINGS_ABOUT`). */
function drawSettings() {
  const s = state;
  const tabs = s.settings_tabs || [];
  const key = JSON.stringify([xp.settingsTab, xp.settingsResetAsk, xp.defReplace && xp.defReplace.fileName, xp.webNewCode, xp.webRestarting,
    xp.sdkSetupOpen, xp.sdkUploading, [...xp.cardFolds], s.prefs, s.ftp_allowed, !!s.places, camData(), !!s.job, s.recent, s.schemas, s.dirs, s.web_url,
    pageTheme(), pageDensity(), getFontScale(), session.token, s.version, s.version_short, s.build, s.works_with, s.not_sony, s.about]);
  if (drawnFor("settings", key)) return;
  const tab = Math.max(0, Math.min(xp.settingsTab, tabs.length - 1));
  const draw = [settingsAppearance, () => cameraCards("settings"), settingsEditing, settingsFiles, settingsDefinitions, settingsAbout][tab] || (() => []);
  const tabBar = el("div", { class: "set-tabs", role: "tablist", "aria-label": "Settings tabs" },
    ...tabs.map(([label], i) => {
      const b = el("button", {
        type: "button",
        role: "tab",
        class: "sel" + (i === tab ? " on" : ""),
        "aria-selected": String(i === tab),
        tabindex: i === tab ? "0" : "-1",
        onclick: () => { xp.settingsTab = i; xp.settingsResetAsk = false; if (i === 1) loadCameraCards(); drawSettings(); },
      }, plain(label));
      return b;
    }));
  tabBar.addEventListener("keydown", (e) => {
    const btns = [...tabBar.querySelectorAll("button[role='tab']")];
    if (!btns.length) return;
    let next = -1;
    if (e.key === "ArrowRight") next = (tab + 1) % btns.length;
    else if (e.key === "ArrowLeft") next = (tab - 1 + btns.length) % btns.length;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = btns.length - 1;
    else return;
    e.preventDefault();
    e.stopPropagation();
    xp.settingsTab = next;
    xp.settingsResetAsk = false;
    if (next === 1) loadCameraCards();
    drawSettings();
    const activeTab = $("settings") && $("settings").querySelector(".set-tabs button.on");
    if (activeTab) activeTab.focus({ preventScroll: true });
  });
  fillWindow("settings", "Settings",
    tabBar,
    el("hr"),
    el("div", { class: "small weak set-row" }, tabs[tab] ? tabs[tab][1] : ""),
    el("div", {}, ...draw()),
    el("hr"),
    // where the settings are kept; the version, the not-affiliated line and Changes are the About tab's alone, as in
    // the window
    el("div", { class: "set-foot small weak" },
      el("span", { title: `Preferences file: ${s.prefs.prefs_path}` }, plain("⚙ Preferences"))));
}

function settingsAppearance() {
  const p = state.prefs;
  const [theme, font, density, scale] = [pageTheme(), pageFont(), pageDensity(), getFontScale()];
  const again = () => drawSettings();
  const spacing = ["Compact", "Comfortable", "Spacious"];
  const themeGroups = [];
  for (const t of (typeof THEMES !== "undefined" ? THEMES : [])) {
    let g = themeGroups.find((entry) => entry[0] === t.group);
    if (!g) { g = [t.group, []]; themeGroups.push(g); }
    g[1].push(t);
  }
  const themeSel = el("select", { "aria-label": "Theme", title: "Choose a theme, or follow this browser or phone", onchange: () => { setPageTheme(themeSel.value); again(); } },
    el("option", { value: "system" }, "Follow the system"),
    ...themeGroups.map(([group, items]) => el("optgroup", { label: group },
      ...items.map((t) => el("option", { value: t.id }, t.label)))));
  themeSel.value = theme;
  const hiMode = typeof pageHighlightMode === "function" ? pageHighlightMode() : "orange";
  const hiHex = typeof pageHighlightColor === "function" ? pageHighlightColor() : "#F2762E";
  const hiColorIn = el("input", {
    type: "color",
    "aria-label": "Custom highlight color",
    value: hiHex.toLowerCase(),
    onchange: () => { if (typeof setPageHighlightColor === "function") setPageHighlightColor(hiColorIn.value); again(); },
  });
  const hiHexIn = el("input", {
    type: "text",
    "aria-label": "Custom highlight hex",
    maxlength: "7",
    value: hiHex,
    style: { width: "6.5em" },
    onchange: () => {
      if (typeof setPageHighlightColor === "function") setPageHighlightColor(hiHexIn.value);
      again();
    },
  });

  return [
    setCard("Theme and text size",
      el("div", { class: "set-row" }, "Theme:",
        el("span", { class: "combo" }, themeSel)),
      el("div", { class: "set-row" }, "Highlight color:",
        selButton(hiMode === "orange", "Sony Orange", () => { setPageHighlightMode("orange"); again(); }, "Sony camera orange selection and focus highlight (default)"),
        selButton(hiMode === "theme", "Follow theme", () => { setPageHighlightMode("theme"); again(); }, "Use the active theme's native accent color"),
        selButton(hiMode === "custom", "Custom", () => { setPageHighlightMode("custom"); again(); }, "Pick a custom highlight color (WCAG contrast adjusted)"),
        hiMode === "custom" ? hiColorIn : null,
        hiMode === "custom" ? hiHexIn : null),
      el("div", { class: "set-row" }, "Font:",
        ...PAGE_FONTS.map(([id, label, tip]) => selButton(font === id, label, () => { setPageFont(id); again(); }, tip))),
      el("div", { class: "set-row" }, "Text size:",
        ...[[0.9, "90%"], [1.0, "100%"], [1.15, "115%"], [1.3, "130%"], [1.5, "150%"]].map(([v, label]) =>
          selButton(Math.abs(scale - v) < 0.02, label, () => { setFontScale(v); again(); })),
        el("button", { title: `Smaller text (${fmtKey("⌘ −", "Ctrl+−")})`, "aria-label": "Smaller text", onclick: () => { setFontScale(getFontScale() - 0.1); again(); } }, "−"),
        el("button", { title: `Larger text (${fmtKey("⌘ +", "Ctrl++")})`, "aria-label": "Larger text", onclick: () => { setFontScale(getFontScale() + 0.1); again(); } }, "+")),
      el("div", { class: "small weak" }, `Shortcut: ${fmtKey("⌘ +", "Ctrl++")} and ${fmtKey("⌘ −", "Ctrl+−")}, or ${fmtKey("⌘ 0", "Ctrl+0")} for 100%.`),
      el("div", { class: "set-row" }, "Row spacing:", ...spacing.map((label, i) => selButton(density === i, label, () => { setPageDensity(i); again(); }))),
      el("div", { class: "small weak" }, `These four are this page's own, kept in this browser (its text goes from 85% to 160%). The editor's window: `
        + `${themeLabel(p.theme) || (p.light ? "Light" : "Dark")}, ${fontLabel(p.font)} font, ${Math.round(p.zoom * 100)}% text, ${spacing[p.density] || spacing[1]} rows, set in the desktop app.`)),
    setCard("Keyboard shortcuts",
      el("div", { class: "scrollx" },
        el("table", { class: "egrid shortcut-tbl small" },
          el("thead", {}, el("tr", {}, el("th", {}, "Shortcut"), el("th", {}, "Action"))),
          el("tbody", {}, ...[
            [fmtKey("⌘ O", "Ctrl+O"), "Open a settings file"],
            [fmtKey("⌘ S", "Ctrl+S"), "Save / download active file"],
            [fmtKey("⌥ ⌘ S", "Ctrl+Alt+S"), "Save All (download A and B in Compare)"],
            [fmtKey("⌘ F", "Ctrl+F"), "Search settings, groups, or values"],
            [fmtKey("⌘ Z", "Ctrl+Z"), "Undo the last edit"],
            [fmtKey("⇧ ⌘ Z", "Ctrl+Shift+Z"), "Redo"],
            [fmtKey("⌘ ,", "Ctrl+,"), "Open Settings"],
            [fmtKey("⌘ K", "Ctrl+K"), "Open Camera Setup / Connect"],
            [fmtKey("⌥ ⌘ R", "Ctrl+Alt+R"), "Read from camera"],
            [fmtKey("⌥ ⌘ W", "Ctrl+Alt+W"), "Write to camera…"],
            [fmtKey("⌥ 1 / ⌥ 2", "Alt+1 / Alt+2"), "Switch to Edit / Compare mode"],
            [fmtKey("⌃ ⌥ F", "Alt+F"), "Open File menu"],
            [fmtKey("⌃ ⌥ V", "Alt+V"), "Open View menu"],
            [fmtKey("⌃ ⌥ C", "Alt+C"), "Open Compare menu (Compare)"],
            [fmtKey("⌃ ⌥ E / ⌃ ⌥ A / ⌃ ⌥ B", "Alt+E / Alt+A / Alt+B"), "Open Base / File A / File B menu (Compare)"],
            [fmtKey("⌘ U", "Ctrl+U"), "Swap File A and File B (Compare)"],
            [fmtKey("⌘ \\", "Ctrl+\\"), "Collapse / expand Menu pane"],
            [fmtKey("⇧ ⌘ \\", "Ctrl+Shift+\\"), "Collapse / expand Subgroups pane"],
            [fmtKey("⌘ [ / ⌘ ]", "Ctrl+[ / Ctrl+]"), "Back / Forward navigation history (Edit)"],
            [fmtKey("F3 / ⇧ F3", "F3 / Shift+F3"), "Next / previous edit (Edit) or difference (Compare)"],
            [fmtKey("⌥ ↑ / ⌥ ↓", "Alt+↑ / Alt+↓"), "Previous / next difference (Compare)"],
            [fmtKey("⌥ ← / ⌥ →", "Alt+← / Alt+→"), "Copy selected row left / right (Compare)"],
            [fmtKey("⇧ ⌘ ↑ / ⇧ ⌘ ↓", "Ctrl+Shift+↑ / Ctrl+Shift+↓"), "Collapse / expand all in view"],
            [fmtKey("⌘ − / ⌘ + / ⌘ 0", "Ctrl+− / Ctrl++ / Ctrl+0"), "Smaller text / larger text / reset to 100%"],
            ["F6 / Shift+F6", "Cycle focus between toolbar bars and workspace"],
            ["F10", "Focus top toolbar or return to workspace"],
            ["Esc", "Close menu or dialog, clear search, or return to workspace"],
            ["File ⏷ → Close file", `Close open file (${fmtKey("⌘ W", "Ctrl+W")} is reserved by the browser)`],
          ].map(([keys, desc]) => el("tr", {}, el("td", {}, keys), el("td", {}, desc))))))),
    setCard("Menu",
      state.places ? el("div", { class: "set-row" }, "Layout:", layoutSwitch(!!p.flat_list)) : null,
      prefBox("show_raw", "Show raw values (number stored beside each value's name)",
        { title: "Display the raw integer stored in the settings file next to the camera's value" }),
      prefBox("show_no_record", "Show rows the file does not hold",
        { title: "The camera's menu has this row, but a settings file does not hold it. Shown so the menu reads as the camera draws it; nothing on it is saved, changed or compared." }),
      el("div", { class: "set-row" }, "Left / Right keys on collapsible rows:",
        (() => {
          const isTree = p.fold_arrow_mode === "tree";
          const camBtn = selButton(!isTree, "Move between panes (Sony camera)", () => {
            if (!isTree) return;
            act("prefs", { name: "fold_arrow_mode", value: "camera" });
          }, "Left moves straight to the pane on its left without collapsing open sections. Enter or Space toggles collapse/expand.");
          const treeBtn = selButton(isTree, "Collapse / expand first (Tree view)", () => {
            if (isTree) return;
            act("prefs", { name: "fold_arrow_mode", value: "tree" });
          }, "First Left collapses an open section; second Left moves to the pane on its left.");
          return [camBtn, treeBtn];
        })()),
      el("div", { class: "set-row" }, "Photographer guide (AI):",
        ...[["brief", "Brief", "Show concise 1-sentence summary below camera help"],
            ["detailed", "Detailed", "Show summary plus extended photographer tips"],
            ["off", "Off", "Hide AI photographer guide (keeps real camera help)"]].map(([m, lbl, tip]) => {
          const b = selButton((typeof aiHelpMode === "function" ? aiHelpMode() : "brief") === m, lbl, () => setAiHelpMode(m));
          b.title = tip;
          return b;
        }))),
    setCard("Reset to defaults",
      el("div", { class: "small weak" }, "Reset display & layout defaults keeps your saved cameras, backups, and desktop settings. Reset all preferences restores every preference (keeping open files, backups, and camera login)."),
      xp.settingsResetAsk === "display"
        ? el("div", { class: "set-row" },
            el("span", { class: "strong" }, "Reset display & layout defaults?"),
            el("button", { onclick: () => {
              xp.settingsResetAsk = false;
              resetPageDisplayDefaults();
              drawSettings();
              act("reset_display_prefs", {}, null, {
                done: (j) => {
                  if (j && j.prefs && state) state.prefs = j.prefs;
                  toast("Display and layout settings reset to defaults.");
                  drawSettings();
                },
              });
            } }, "Confirm reset"),
            el("button", { onclick: () => { xp.settingsResetAsk = false; drawSettings(); } }, "Cancel"))
        : xp.settingsResetAsk === "all"
          ? el("div", { class: "set-row" },
              el("span", { class: "strong warn" }, "Reset all preferences (keeps open files, backups, and camera login)?"),
              el("button", { onclick: () => {
                xp.settingsResetAsk = false;
                resetPageDisplayDefaults();
                drawSettings();
                act("reset_all_prefs", {}, null, {
                  done: (j) => {
                    if (j && j.prefs && state) state.prefs = j.prefs;
                    toast("All preferences reset to defaults.");
                    drawSettings();
                  },
                });
              } }, "Confirm reset all"),
              el("button", { onclick: () => { xp.settingsResetAsk = false; drawSettings(); } }, "Cancel"))
          : el("div", { class: "buttons" },
              el("button", { onclick: () => { xp.settingsResetAsk = "display"; drawSettings(); } }, "Reset display & layout defaults…"),
              el("button", { onclick: () => { xp.settingsResetAsk = "all"; drawSettings(); } }, "Reset all preferences…"))),
  ];
}

function settingsEditing() {
  const p = state.prefs;
  const off = !p.expert;
  return [
    setCard("Compare and Memories",
      prefBox("matrix_only_diff", "Compare starts with only the rows that differ"),
      prefBox("all_memory_cols", "Compare starts with a second shooting mode's memories too")),
    setCard("Expert mode",
      prefBox("expert", "Expert mode",
        { title: "Master switch for advanced and mapping options. Choose individual features below." }),
      el("div", { class: "set-indent" },
        el("div", { class: "small strong weak set-row" }, "Editing overrides (use with care)"),
        prefBox("expert_unlock_edits", "Unlock unverified and view-only settings", { disabled: off }),
        prefBox("allow_unobserved", "Offer untested option values", { disabled: off }),
        prefBox("allow_raw_edits", "Allow raw numeric edits on unnamed records", { disabled: off }),
        el("div", { class: "small strong weak set-row" }, "Mapping & diagnostics"),
        prefBox("expert_hidden_settings", "Show off-menu & internal camera records", { disabled: off }),
        prefBox("expert_record_pages", "Show Unmapped records and Record map pages", { disabled: off }),
        prefBox("expert_tech_details", "Show mapping notes, Open with…, and diagnostic logs", { disabled: off }),
        prefBox("expert_mode_copies", "Separate shooting-mode copies in Edit", { disabled: off }),
        prefBox("show_record_ids", "Show record IDs inline beside setting names", { disabled: off }),
        prefBox("show_proof", "Show camera verification badges", { disabled: off }))),
    el("div", { class: "small weak" }, "All switches update the editor immediately and stay saved on the host computer."),
  ];
}

function settingsFiles() {
  const s = state;
  const d = s.dirs || {};
  const recent = s.recent || [];
  return [
    setCard("Copies kept",
      el("div", { class: "small weak" }, `Kept copies: files as first opened in ${d.originals}, the camera's settings in ${d.camera}`),
      prefBox("backup_on_save", "Keep a copy of a file before Save As replaces it"),
      el("div", { class: "set-row" },
        el("button", { onclick: () => openWindow("backups") }, "📂 View backups…"),
        deskButton("Open backups folder", "The folder is on the editor's computer: opened from the desktop app"))),
    setCard("Start-up and recent files",
      prefBox("reopen_last", "Reopen the last files, mode and page at start"),
      el("div", { class: "strong" }, "Recent files:"),
      recent.length ? null : el("div", { class: "weak" }, "none yet"),
      ...recent.map((r, i) => el("div", { class: "set-row" },
        el("button", { class: "small", onclick: () => { closeWindow("settings"); openRecent(i); } }, "Open"), el("span", { class: "mono" }, r.path))),
      recent.length ? el("div", { class: "set-row" }, el("button", { class: "small", onclick: () => act("clear_recent") }, "Clear list")) : null),
  ];
}

function uploadDefinitionFile(file, discard = false) {
  if (!file) return;
  act("add_definition", { discard }, file, {
    done: (j) => {
      if (j && j.confirm_replace) {
        xp.defReplace = { file, model: j.model, firmware: j.firmware, fileName: j.file };
        xp.keys.settings = null;
        drawSettings();
      } else {
        xp.defReplace = null;
        if (j && j.message) toast(j.message);
        else if (j && j.added) toast(`Added ${j.added}.`);
        xp.keys.settings = null;
        refresh();
      }
    },
  });
}

function webTransportDirty(p) {
  if (p.web_running_port == null) return false;
  return Number(p.web_port) !== Number(p.web_running_port)
    || Boolean(p.web_local_only) !== Boolean(p.web_running_local_only)
    || Boolean(p.web_tls) !== Boolean(p.web_running_tls)
    || (Boolean(p.web_tls) && Boolean(p.web_tls_custom) !== Boolean(p.web_running_tls_custom));
}

function webServerConfig(patch) {
  act("web_server", { op: "config", ...patch }, null, {
    done: (j) => {
      if (j && j.prefs && state) state.prefs = j.prefs;
      xp.keys.settings = null;
      drawSettings();
    },
  });
}

async function webServerRestart(op = "restart") {
  xp.webRestarting = true;
  xp.keys.settings = null;
  drawSettings();
  try {
    const j = await api("web_server", { op });
    clearTimeout(pollTimer);
    polls += 1;
    const scheme = (j && j.scheme) || (state.prefs.web_tls ? "https" : "http");
    const port = (j && j.port) || state.prefs.web_port || 8642;
    const curPort = String(location.port || (location.protocol === "https:" ? 443 : 80));
    const sameOrigin = `${scheme}:` === location.protocol && String(port) === curPort;
    toast(sameOrigin ? "Restarting web page…" : `Restarting at ${scheme}://${location.hostname}:${port}/…`);
    setTimeout(async () => {
      xp.webRestarting = false;
      if (!sameOrigin && typeof location !== "undefined" && location.hostname) {
        const frag = j && j.code ? `#code=${encodeURIComponent(j.code)}` : "";
        location.href = `${scheme}://${location.hostname}:${port}/${frag}`;
        return;
      }
      if (j && j.code) {
        try {
          code = j.code;
          session.forget();
          session.take(await api("login"));
        } catch { /* fall through to refresh */ }
      }
      xp.keys.settings = null;
      refresh();
    }, 450);
  } catch (e) {
    xp.webRestarting = false;
    xp.keys.settings = null;
    drawSettings();
    failed(e);
  }
}

async function webServerNewCode() {
  try {
    const j = await api("web_server", { op: "new_code" });
    if (!j || !j.new_code) return;
    clearTimeout(pollTimer);
    polls += 1;
    xp.webNewCode = j.new_code;
    xp.keys.settings = null;
    drawSettings();
    toast(`New access code: ${j.new_code}`);
    setTimeout(async () => {
      try {
        code = j.new_code;
        session.forget();
        session.take(await api("login"));
      } catch { /* fall through to refresh */ }
      refresh();
    }, 400);
  } catch (e) {
    failed(e);
  }
}

function settingsDefinitions() {
  const s = state;
  const p = s.prefs;
  const defInput = el("input", { type: "file", accept: ".json,application/json", hidden: true });
  defInput.addEventListener("change", () => {
    const f = defInput.files && defInput.files[0];
    defInput.value = "";
    if (f) uploadDefinitionFile(f, false);
  });
  const portInput = el("input", { type: "number", min: "1024", max: "65535", value: String(p.web_port || 8642),
    "aria-label": "Web page port", style: { width: "6.5rem" } });
  const applyPort = () => {
    const v = Number(portInput.value);
    if (!Number.isInteger(v) || v < 1024 || v > 65535) {
      toast("Choose a port between 1024 and 65535.");
      return;
    }
    webServerConfig({ port: v });
  };
  portInput.addEventListener("change", applyPort);
  const netRadio = (localOnly, label, tip) => {
    const r = el("input", { type: "radio", name: "web-bind-scope" });
    r.checked = Boolean(p.web_local_only) === localOnly;
    r.addEventListener("click", () => { if (Boolean(p.web_local_only) !== localOnly) webServerConfig({ local_only: localOnly }); });
    return el("label", { class: "check", title: tip }, r, label);
  };
  const tlsBox = el("input", { type: "checkbox" });
  tlsBox.checked = !!p.web_tls;
  tlsBox.addEventListener("change", () => webServerConfig({ tls: tlsBox.checked }));
  const tlsCustomRadio = (useCustom, label) => {
    const r = el("input", { type: "radio", name: "web-tls-kind" });
    r.checked = Boolean(p.web_tls_custom) === useCustom;
    r.addEventListener("click", () => { if (Boolean(p.web_tls_custom) !== useCustom) webServerConfig({ tls_custom: useCustom }); });
    return el("label", { class: "check" }, r, label);
  };
  const dirty = webTransportDirty(p);
  return [
    setCard("Camera definitions",
      el("div", { class: "small weak" }, "A camera definition tells the editor what every setting of one camera model and firmware means. The built-in ones come with the editor; your own, uploaded here or added in the desktop app, are used in place of a built-in one of the same model and firmware."),
      el("div", { class: "set-row" },
        defInput,
        el("button", { onclick: () => defInput.click() }, "Add definition…"),
        el("button", { onclick: () => act("reload_schemas") }, "Reload")),
      xp.defReplace ? el("div", { class: "set-row" },
        el("span", { class: "strong warn" }, `Replace ${xp.defReplace.model} firmware ${xp.defReplace.firmware} (${xp.defReplace.fileName})?`),
        el("button", { onclick: () => uploadDefinitionFile(xp.defReplace.file, true) }, "Replace"),
        el("button", { onclick: () => { xp.defReplace = null; xp.keys.settings = null; drawSettings(); } }, "Cancel")) : null,
      el("div", { class: "mono" }, `Yours: ${p.definitions_dir || ""}`),
      (() => { const t = el("table", { class: "egrid" },
        el("thead", {}, el("tr", {}, ...["Model", "Firmware", "Status", "Settings", "File"].map((h) => el("th", {}, h)))),
        el("tbody", {}, ...(s.schemas || []).map((d) => el("tr", { class: d.active ? "ok" : "" },
          el("td", {}, d.model), el("td", {}, d.firmwares),
          el("td", {}, el("span", { class: d.draft ? "warn" : "ok" }, d.status || (d.draft ? "Draft" : "Verified"))),
          el("td", {}, String(d.settings)),
          el("td", { title: d.active ? "in use for the opened file" : undefined }, d.src)))));
        wireTableGrips(t, "definitions", [160, 90, 80, 75, 200]); return el("div", { class: "scrollx" }, t); })(),
      // the camera's own help text in use, by its file name, as the window's; and a help file of a definition's name
      // that is another camera's (or not a help file): not used, and why
      s.help_src ? el("div", { class: "small weak" }, `The camera's own help text: ${s.help_src}`) : null,
      ...(s.schemas || []).flatMap((d) => d.help_refused || []).map((t) => el("div", { class: "small warn" }, t))),
    (p.expert && s.proof_viewer) ? setCard("Proof viewer",
      el("div", { class: "small weak" }, s.proof_viewer.ready
        ? `Shows ${s.proof_viewer.camera}'s settings beside the camera screens recorded by the mapping kit.`
        : `Kit runs found for ${s.proof_viewer.camera}, but the proof viewer page has not been built yet.`),
      s.proof_viewer.ready
        ? el("div", { class: "set-row" }, deskButton("Open proof viewer", "A local file on the editor's computer: opened in the desktop app"))
        : el("div", { class: "mono small weak" }, "Build it with: python3 kit/tools/proof_viewer.py --open")) : null,
    setCard("Web page for a phone or tablet",
      el("div", { class: "small weak" }, "Use this editor from a browser on another computer, a tablet or a phone: read the camera, change settings and send them. The page works on the file open on the host, so edits show in both."),
      el("div", { class: "set-row" }, "Port:", portInput,
        el("button", { class: "small", onclick: applyPort }, "Apply"),
        netRadio(false, "from the network", "Other computers and phones on the network may open the page"),
        netRadio(true, "this computer only", "Accept connections from loopback (127.0.0.1) only")),
      el("div", { class: "set-row" },
        el("label", { class: "check wrap" }, tlsBox, "Use HTTPS (TLS)"),
        p.web_tls && p.web_tls_has_custom_paths ? tlsCustomRadio(false, "Automatic self-signed") : null,
        p.web_tls && p.web_tls_has_custom_paths ? tlsCustomRadio(true, "Custom PEM") : null,
        p.web_tls ? el("button", { class: "small", disabled: xp.webRestarting, onclick: () => webServerRestart("regenerate_tls") }, "Regenerate self-signed certificate") : null),
      p.web_tls_summary ? el("div", { class: "small weak mono" }, `Active TLS: ${p.web_tls_summary}`) : null,
      dirty ? el("div", { class: "small warn" }, plain("⚠ Web page settings changed — click ↻ Restart web page to apply.")) : null,
      p.web_error ? el("div", { class: "small warn" }, plain(p.web_error)) : null,
      el("div", { class: "set-row" },
        el("button", { disabled: xp.webRestarting, onclick: () => webServerRestart("restart") }, plain(dirty ? "↻ Restart web page" : "↻ Restart web page")),
        el("button", { disabled: xp.webRestarting, onclick: webServerNewCode }, "New code"),
        xp.webRestarting ? el("span", { class: "spinner" }) : null,
        xp.webNewCode ? el("span", { class: "mono strong" }, `New code: ${xp.webNewCode}`) : null),
      el("div", { class: "set-row" }, "Open", el("strong", { class: "mono" }, s.web_url || location.origin)),
      el("div", { class: p.web_tls ? "small ok" : "small http-warn" }, p.web_tls
        ? "This connection uses HTTPS (TLS), so the access code, settings, FTP files, and camera logins are encrypted on the network."
        : "The page is plain HTTP, so the code and settings cross the network unencrypted: on an untrusted network, turn on HTTPS (TLS), use a VPN or SSH tunnel, and do not expose the port on a router."),
      el("div", { class: "set-row" },
        el("button", { onclick: signOut, title: "This browser forgets the access code and its session; the page asks for the code again" }, "Sign out"),
        el("span", { class: "small weak" }, session.token
          ? `This browser keeps a session, not the code; it ends after ${Math.round(session.idle / 3600e3)} hours unused. New code signs every other browser out.`
          : "This browser keeps the access code until you sign out here or New code is pressed.")),
      prefBox("web_at_start", "Turn the web page on when the editor starts"),
      prefBox("web_allow_ftp", "Allow FTP settings (FTPSET.DAT and live FTP) over plain HTTP on the local network",
        { disabled: !s.ftp_allowed && !p.web_allow_ftp, title: (!s.ftp_allowed && s.ftp_disabled_why) || undefined })),
  ].filter(Boolean);
}

/** The camera cards, the same in Connect to the camera and Settings > Camera link: the link and the search, the
 *  setup steps (their fold and ticks are the editor's, shared with its window), the known cameras, the address
 *  and where the login is entered (network only) and the helper. `where` keeps the two windows' radio buttons apart. */
function cameraCards(where) {
  const s = state;
  const c = camData();
  if (!c) return [el("p", { class: "weak" }, "Asking the editor for the camera details…")];
  const busy = !!s.job;
  const net = c.link === "network";
  const link = (value, label) => {
    const r = el("input", { type: "radio", name: `${where}-link` });
    r.checked = (value === "network") === net;
    // as the window's radio buttons: a click sets the link, also the one shown when none was chosen yet
    r.addEventListener("click", () => { if (c.link !== value) act("camera_link", { link: value }); });
    return el("label", { class: "check" }, r, label);
  };
  const found = c.found || [];
  const ipNow = String(c.ip || "").trim();
  const netChecking = !!c.net_checking;
  if (netChecking && !cameraCards._netPoll) {
    cameraCards._netPoll = setTimeout(() => {
      cameraCards._netPoll = null;
      if (xp.windows.connect || (xp.windows.settings && xp.settingsTab === 1)) loadCameraCards();
    }, 450);
  }
  const health = net && c.net_health && c.net_health.ip === ipNow ? c.net_health : null;
  const sdk = c.sdk || null;
  if (xp.sdkSetupOpen && sdk && (sdk.checking_tools || sdk.building) && !cameraCards._sdkPoll) {
    cameraCards._sdkPoll = setTimeout(() => {
      cameraCards._sdkPoll = null;
      if (xp.sdkSetupOpen && (xp.windows.connect || (xp.windows.settings && xp.settingsTab === 1))) loadSdkStatus();
    }, 600);
  }
  const haveHelper = c.have_helper !== false && c.helper !== "(not found)";
  const outdated = Boolean(sdk && sdk.probe_outdated);
  const helperTitle = !haveHelper
    ? "Camera link program · ⚠ Setup needed"
    : outdated
      ? "Camera link program · ⚠ Update available"
      : c.probe_custom
        ? "Camera link program · ✔ Custom path"
        : "Camera link program · ✔ Ready";
  const showHelperInConnect = !haveHelper || outdated || !!c.probe_custom || !!xp.sdkSetupOpen;
  if (xp.sdkSetupOpen) xp.cardFolds.set(`${where}-helper`, true);
  const makeHelperCard = () => cardFold(`${where}-helper`, !haveHelper || outdated || !!c.probe_custom || !!xp.sdkSetupOpen, helperTitle,
    el("div", { class: "small weak" }, "Uses camset_probe on the host computer (built locally from Sony's SDK zip)."),
    el("div", { class: "set-row" }, "Program:",
      el("button", { onclick: () => {
        xp.sdkSetupOpen = !xp.sdkSetupOpen;
        if (xp.sdkSetupOpen) xp.cardFolds.set(`${where}-helper`, true);
        xp.keys.connect = xp.keys.settings = null;
        if (xp.sdkSetupOpen) loadSdkStatus();
        drawWindows();
      } }, plain(xp.sdkSetupOpen ? "Hide SDK setup" : "⚙ Set up from Sony SDK…")),
      c.probe_custom ? el("button", { onclick: () => act("sdk_auto_probe") }, "Find automatically") : null),
    el("div", { class: "mono" }, c.helper),
    xp.sdkSetupOpen ? sdkSetupPanel(sdk) : null);

  if (where === "connect") {
    const out = [];
    const matchedIdx = new Set();
    const matchKnown = (d) => c.known.findIndex((k) =>
      (k.serial && d.serial && d.serial === k.serial)
      || (k.mac && d.mac && d.mac === k.mac)
      || (String(k.ip || "").trim() && d.link && d.link.includes(String(k.ip).trim())));
    for (const d of found) {
      const mi = matchKnown(d);
      if (mi >= 0) matchedIdx.add(mi);
    }
    const newFound = found.filter((d) => matchKnown(d) < 0);

    const connecting = xp.connectingCam;
    const isBusy = busy || !!connecting;
    const isScanning = connecting === "scan" || Boolean(s.job && /search/i.test(s.job.title || ""));
    const runScan = async () => {
      if (isBusy || !haveHelper) return;
      xp.connectingCam = "scan";
      xp.keys.connect = null;
      drawConnect();
      try {
        await act("camera_search");
      } finally {
        if (xp.connectingCam === "scan") {
          xp.connectingCam = null;
          xp.keys.connect = null;
          if (xp.windows.connect) drawConnect();
        }
      }
    };
    out.push(el("div", { class: "conn-head" },
      el("span", { class: "ct" }, "Cameras"),
      el("span", { class: "conn-head-acts" },
        isBusy ? el("span", { class: "spinner" }) : null,
        el("button", { class: "small", disabled: isBusy || !haveHelper, onclick: runScan,
          title: c.search_tip || "Looks for every camera this computer can reach" }, isScanning ? "🔍 Scanning…" : "🔍 Scan"),
        el("button", { class: "small", title: "Rename, inspect serial/MAC, or forget saved cameras in Settings > Camera",
          onclick: () => { closeWindow("connect"); openSettings(1); } }, "Manage…"))));

    if (showHelperInConnect) out.push(makeHelperCard());

    const rows = [];
    c.known.forEach((k, idx) => {
      const kip = String(k.ip || "").trim();
      const label = k.name && k.name.trim() ? `${k.name.trim()} (${k.model})` : (k.model || "Camera");
      const linkTxt = kip ? `LAN · ${kip}` : (String(k.link || "").toLowerCase().includes("usb") ? "USB" : (k.link || ""));
      const isFound = matchedIdx.has(idx);
      const isChecking = netChecking && kip && kip === ipNow;
      const kh = kip && c.net_health && c.net_health.ip === kip ? c.net_health : null;
      let dot = "○", dotCls = "small weak", errLine = null;
      let tip = k.last_seen ? `Last seen: ${k.last_seen}` : "Double-click row or click Connect to read settings.";
      if (isFound) { dot = "●"; dotCls = "small ok"; tip = "Found on this computer and ready to connect."; }
      else if (kh) {
        tip = kh.detail ? `${kh.summary}\n${kh.detail}` : (kh.summary || tip);
        if (kh.grade === "good") { dot = "●"; dotCls = "small ok"; }
        else if (kh.grade === "weak" || kh.grade === "service_down") { dot = "●"; dotCls = "small warn"; errLine = kh.summary || ""; }
        else if (kh.grade === "unreachable") { dot = "●"; dotCls = "small weak"; errLine = kh.summary || ""; }
      }
      const rowKey = `known:${k.index}`;
      const go = async (ev) => {
        if (ev) ev.stopPropagation();
        if (isBusy || !haveHelper) return;
        xp.connectingCam = rowKey;
        xp.keys.connect = null;
        drawConnect();
        try {
          const ok = await act("camera_use_known", { index: k.index });
          if (ok) {
            closeWindow("connect");
            $("b-read").click();
          }
        } finally {
          if (xp.connectingCam === rowKey) {
            xp.connectingCam = null;
            xp.keys.connect = null;
            if (xp.windows.connect) drawConnect();
          }
        }
      };
      rows.push(el("div", { class: "conn-row", ondblclick: go },
        el("div", { class: "conn-row-info", title: tip },
          el("div", { class: "conn-row-main" },
            isChecking ? el("span", { class: "spinner" }) : el("span", { class: dotCls }, plain(dot)),
            el("span", { class: "strong" }, label),
            linkTxt ? el("span", { class: "small weak" }, linkTxt) : null),
          errLine ? el("div", { class: "small warn" }, plain(errLine)) : null),
        el("button", { class: "small", disabled: isBusy || !haveHelper, onclick: go, ondblclick: (ev) => ev.stopPropagation() },
          connecting === rowKey ? "Connecting…" : "Connect")));
    });
    newFound.forEach((d) => {
      const rowKey = `found:${d.index}`;
      const go = async (ev) => {
        if (ev) ev.stopPropagation();
        if (isBusy || !haveHelper) return;
        xp.connectingCam = rowKey;
        xp.keys.connect = null;
        drawConnect();
        try {
          const ok = await act("camera_use", { index: d.index });
          if (ok) {
            closeWindow("connect");
            $("b-read").click();
          }
        } finally {
          if (xp.connectingCam === rowKey) {
            xp.connectingCam = null;
            xp.keys.connect = null;
            if (xp.windows.connect) drawConnect();
          }
        }
      };
      rows.push(el("div", { class: "conn-row", ondblclick: go },
        el("div", { class: "conn-row-info", title: d.link_hover || undefined },
          el("div", { class: "conn-row-main" },
            el("span", { class: "small ok" }, plain("●")),
            el("span", { class: "strong" }, d.model || "Found camera"),
            d.link ? el("span", { class: "small weak" }, d.link) : null)),
        el("button", { class: "small", disabled: isBusy || !haveHelper, onclick: go, ondblclick: (ev) => ev.stopPropagation() },
          connecting === rowKey ? "Connecting…" : "Connect")));
    });

    out.push(el("div", { class: "conn-list" }, ...(rows.length
      ? rows
      : [el("div", { class: "conn-empty small weak" }, "No saved cameras yet. Click Scan or open manual connection below.")])));

    if (c.msg && !found.length) out.push(el("div", { class: "small weak" }, plain(c.msg)));
    if (c.detail) out.push(el("pre", { class: "small weak" }, c.detail));
    if (c.detail_note) out.push(el("div", { class: "small weak" }, plain(c.detail_note)));
    if (c.text) out.push(folding(`${where}-text`, "Details from the camera link", el("pre", { class: "small weak" }, c.text)));

    const manualOpen = xp.connectManualOpen !== null ? xp.connectManualOpen : (!c.known.length && !found.length);
    const tipsOpen = xp.connectTipsOpen !== null ? xp.connectTipsOpen : (!c.known.length && !found.length);
    out.push(el("div", { class: "conn-foot-links" },
      el("button", { class: "conn-link-btn", type: "button", onclick: () => {
        xp.connectManualOpen = !manualOpen;
        xp.keys.connect = null;
        drawWindows();
      } }, plain(manualOpen ? "▾ Other / manual connection" : "▸ Other / manual connection…")),
      el("button", { class: "conn-link-btn", type: "button", onclick: () => {
        xp.connectTipsOpen = !tipsOpen;
        xp.keys.connect = null;
        drawWindows();
      } }, plain(tipsOpen ? "▾ Setup tips" : "? Setup tips"))));

    if (manualOpen) {
      const segBtn = (value, label) => el("button", {
        type: "button",
        class: ((value === "network") === net) ? "on" : "",
        onclick: () => { if (c.link !== value) act("camera_link", { link: value }); },
      }, label);
      const netBits = [];
      if (net) {
        const curIp = String(c.ip || "").trim();
        const ipInput = el("input", { type: "text", class: "mono", maxlength: 64, placeholder: "192.168.1.50", value: curIp,
          autocomplete: "off", spellcheck: "false", "aria-label": "Camera IP address", style: { width: "130px" } });
        const applyIp = () => act("camera_link", { link: "network", ip: ipInput.value.trim() });
        ipInput.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); applyIp(); } });
        let statusNode = null;
        if (netChecking) statusNode = el("span", { class: "spinner", title: "Checking Wi-Fi / LAN link…" });
        else if (health) {
          const g = health.grade || "";
          const [txt, cls] = g === "good" ? ["● Ready", "small ok"]
            : g === "weak" ? ["● Weak", "small warn"]
            : g === "service_down" ? ["● Service off", "small warn"]
            : ["● Offline", "small warn"];
          statusNode = el("span", { class: cls, title: health.detail ? `${health.summary}\n${health.detail}` : (health.summary || "") }, plain(txt));
        }
        netBits.push(el("div", { class: "set-row" },
          el("span", { class: "small weak" }, "IP:"),
          ipInput,
          el("button", { class: "small", disabled: netChecking || !ipInput.value.trim(), onclick: () => {
            if (ipInput.value.trim() !== curIp) applyIp();
            act("camera_net_check");
          } }, "Check"),
          statusNode));
        if (c.login_saved && !xp.connectLoginOpen) {
          netBits.push(el("div", { class: "set-row" },
            el("span", { class: "small weak" }, "Login:"),
            el("span", { class: "small ok", title: loginKept(c) || "" }, plain("✔ Saved")),
            c.login_allowed ? el("button", { class: "small", onclick: () => {
              xp.connectLoginOpen = true;
              xp.keys.connect = null;
              drawWindows();
            } }, "Edit") : null));
        } else if (c.login_allowed) {
          const userInput = el("input", { type: "text", maxlength: 128, placeholder: "user", autocomplete: "off", spellcheck: "false", "aria-label": "Camera user name", style: { width: "90px" } });
          const passInput = el("input", { type: "password", maxlength: 256, placeholder: "password", autocomplete: "new-password", "aria-label": "Camera password", style: { width: "105px" } });
          const saveLogin = () => {
            const user = userInput.value.trim();
            const password = passInput.value;
            if (!user || !password) { toast("Enter both a camera user name and password."); return; }
            act("camera_login", { user, password }, null, {
              done: (j) => {
                userInput.value = "";
                passInput.value = "";
                xp.connectLoginOpen = false;
                if (j && j.camera) keepCamera(j);
                toast("Camera login saved (write-only).");
                drawWindows();
              },
            });
          };
          passInput.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); saveLogin(); } });
          netBits.push(el("div", { class: "set-row" },
            el("span", { class: "small weak" }, "Login:"), userInput, passInput,
            el("button", { class: "small", onclick: saveLogin }, "Save"),
            c.login_saved ? el("button", { class: "small", onclick: () => {
              xp.connectLoginOpen = false;
              xp.keys.connect = null;
              drawWindows();
            } }, "Cancel") : null));
        } else {
          netBits.push(el("div", { class: "set-row" },
            el("span", { class: "small weak" }, "Login:"),
            el("span", { class: "small weak" }, plain(loginKept(c) || c.login_disabled_why || ""))));
        }
      }
      out.push(el("div", { class: "conn-manual" },
        el("div", { class: "conn-manual-head" },
          el("span", { class: "conn-seg" }, segBtn("usb", "USB"), segBtn("network", "Network")),
          el("button", { class: "small", disabled: isBusy || !haveHelper, onclick: () => { closeWindow("connect"); $("b-read").click(); } }, "Connect and read from camera")),
        ...netBits));
    }

    if (tipsOpen) {
      out.push(el("div", { class: "conn-tips small" },
        el("ul", {}, ...c.steps.map((t) => el("li", {}, t))),
        c.steps_note ? el("div", { class: "small weak" }, c.steps_note) : null));
    }
    return out;
  }

  const cards = [setCard("Connection",
    el("div", { class: "set-row" }, "Connection method:", link("usb", "USB cable"), link("network", "Network (wired LAN or Wi-Fi)")),
    el("div", { class: "set-row" },
      el("button", { disabled: busy, onclick: () => act("camera_search"),
        title: c.search_tip || "Looks for every camera this computer can reach: USB ones set to remote control over USB and network ones with remote control on" }, "🔍 Search for cameras"),
      net ? el("button", { disabled: netChecking || !ipNow, onclick: () => act("camera_net_check"),
        title: !ipNow ? "Enter the camera IP address in the desktop app first" : "Check Wi-Fi/LAN ping latency, packet loss, and whether the camera remote control port answers (without changing any setting)" }, "Check Wi-Fi / LAN") : null,
      netChecking ? el("span", { class: "spinner", title: "Checking Wi-Fi / LAN link…" }) : null,
      busy ? el("span", { class: "spinner" }) : null),
    health ? el("div", { class: "net-health " + (health.grade || "") },
      el("div", { class: "net-health-sum" }, plain(health.summary || "")),
      health.detail ? el("div", { class: "small weak" }, plain(health.detail)) : null) : null,
    c.msg ? el("div", { class: "small weak" }, plain(c.msg)) : null,
    c.detail ? el("pre", { class: "small weak" }, c.detail) : null,
    c.detail_note ? el("div", { class: "small weak" }, plain(c.detail_note)) : null,
    found.length ? foundTable(c, found) : null,
    found.length ? el("div", { class: c.found_line && c.found_line.startsWith("✔") ? "ok" : "warn" }, plain(c.found_line)) : null,
    c.text ? folding(`${where}-text`, "Details from the camera link", el("pre", { class: "small weak" }, c.text)) : null)];

  if (net) {
    const curIp = String(c.ip || "").trim();
    const met = [...new Set([curIp, ...(c.known || []).map((k) => k.ip)].map((x) => String(x || "").trim()).filter(Boolean))];
    const ipInput = el("input", { type: "text", class: "mono", maxlength: 64, placeholder: "e.g. 192.168.1.50", value: curIp,
      autocomplete: "off", spellcheck: "false", "aria-label": "Camera IP address" });
    const applyIp = () => act("camera_link", { link: "network", ip: ipInput.value.trim() });
    ipInput.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); applyIp(); } });
    let ipPick = null;
    if (met.length > 0) {
      ipPick = el("select", { "aria-label": "Known camera addresses", onchange: () => {
        if (ipPick.value) { ipInput.value = ipPick.value; act("camera_link", { link: "network", ip: ipPick.value }); }
      } },
        el("option", { value: "" }, "Known addresses…"),
        ...met.map((a) => el("option", { value: a }, a)));
    }
    const loginRows = [];
    if (c.login_allowed) {
      const userInput = el("input", { type: "text", maxlength: 128, placeholder: "User name", autocomplete: "off", spellcheck: "false", "aria-label": "Camera user name" });
      const passInput = el("input", { type: "password", maxlength: 256, placeholder: "Password", autocomplete: "new-password", "aria-label": "Camera password" });
      const saveLogin = () => {
        const user = userInput.value.trim();
        const password = passInput.value;
        if (!user || !password) {
          toast("Enter both a camera user name and password.");
          return;
        }
        act("camera_login", { user, password }, null, {
          done: (j) => {
            userInput.value = "";
            passInput.value = "";
            if (j && j.camera) keepCamera(j);
            toast("Camera login saved (write-only).");
            drawWindows();
          },
        });
      };
      passInput.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); saveLogin(); } });
      loginRows.push(
        el("div", { class: "set-row" }, userInput, passInput, el("button", { onclick: saveLogin }, "Save login")),
        el("div", { class: "small weak" }, "Write-only: saved locally on the host computer (mode 600 on macOS/Linux) and never sent to the browser."));
    } else if (c.login_disabled_why) {
      loginRows.push(el("div", { class: "small weak" }, c.login_disabled_why));
    }
    cards.push(setCard("Network address and camera login",
      el("div", { class: "set-row" }, "Camera IP address:", ipInput, el("button", { class: "small", onclick: applyIp }, "Apply"),
        ipPick ? el("span", { class: "combo narrow" }, ipPick) : null,
        c.address_hint ? el("span", { class: "small weak" }, `(${c.address_hint})`) : null),
      el("div", { class: "set-row" }, "Camera login:", el("span", {}, plain(loginKept(c) || ""))),
      ...loginRows));
  }

  cards.push(setCard("Writing to the camera",
    prefBox("expert_skip_pre_write_read", "Skip pre-write camera read & backup", {
      title: "Open the Write confirmation immediately (~10 s faster) without downloading a pre-write backup from the camera first. Local checks and flagged-value warnings still run, but no pre-write backup is saved for Put the camera back.",
    }),
    prefBox("expert_skip_post_write_verify", "Skip post-write verification", {
      title: "Finish as soon as the upload completes instead of waiting for the camera to restart and reading settings back to verify every record.",
    }),
    prefBox("expert_quiet_link", "Quiet camera status", {
      title: "Show camera read/write progress and results in the bottom status bar instead of opening a blocking popup. Click the bottom camera pill anytime for the full report or Retry controls.",
    })));

  const steps = el("details", { class: "set-card grp", open: c.steps_open },
    el("summary", {}, "Camera setup checklist"),
    ...c.steps.map((t, i) => {
      const b = el("input", { type: "checkbox" });
      b.checked = !!c.checks[i];
      b.addEventListener("change", () => act("camera_check", { index: i, value: b.checked }));
      return el("div", { class: "set-row" }, el("label", { class: "check wrap" }, b, t));
    }),
    c.steps_note ? el("div", { class: "small weak" }, c.steps_note) : null);
  steps.addEventListener("toggle", () => { if (steps.open !== c.steps_open) act("camera_steps", { open: steps.open }); });
  cards.push(steps);

  const knownTitle = c.known.length ? `Known cameras (${c.known.length})` : "Known cameras";
  const knownDefault = c.known.length > 0;
  cards.push(cardFold(`${where}-known`, knownDefault, knownTitle, ...(!c.known.length
    ? [el("div", { class: "small weak" }, "None yet — remembered automatically when you pick or connect to a camera.")]
    : [el("div", { class: "small weak" }, "Optional custom names; network logins are saved per MAC address."),
      (() => { const t = el("table", { class: "egrid conn-table" },
        el("thead", {}, el("tr", {}, ...["Your name", "Model", "Serial", "MAC address", "Last link", "Last seen", ""].map((h) => el("th", {}, h)))),
        el("tbody", {}, ...c.known.map((k) => el("tr", {},
          el("td", {}, nameField(k.name, false, (name) => act("camera_name", { known: k.index, name }))),
          el("td", {}, k.model), el("td", {}, idCell(k.serial, c.learned)), el("td", {}, idCell(k.mac, c.learned)),
          el("td", {}, k.link), el("td", {}, k.last_seen),
          el("td", {}, el("button", { class: "small", title: "Remove this camera, its saved login, and the host-key trust in it from the editor's computer",
            onclick: () => act("camera_forget", { index: k.index }) }, "Forget"))))));
        wireTableGrips(t, "known_cameras", [160, 120, 120, 140, 120, 100, 80]); return el("div", { class: "scrollx" }, t); })()])));

  cards.push(makeHelperCard());
  return cards;
}

async function loadSdkStatus() {
  const round = loginRound;
  try {
    const j = await api("sdk_status");
    if (round !== loginRound) return;
    if (j && j.camera) keepCamera(j);
    else if (j && j.sdk && xp.camera) {
      xp.camera.sdk = j.sdk;
      xp.keys.connect = xp.keys.settings = null;
    }
  } catch (e) {
    if (round !== loginRound) return;
    failed(e);
  }
  if (round === loginRound) drawWindows();
}

async function uploadSdkZip(file) {
  if (!file) return;
  xp.sdkUploading = { name: file.name, pct: 0 };
  xp.keys.connect = xp.keys.settings = null;
  drawWindows();
  try {
    const j = await uploadWithProgress("sdk_upload", file, (pct) => {
      xp.sdkUploading = { name: file.name, pct };
      xp.keys.connect = xp.keys.settings = null;
      drawWindows();
    });
    xp.sdkUploading = null;
    if (j && j.camera) keepCamera(j);
    else if (j && j.sdk && xp.camera) xp.camera.sdk = j.sdk;
    toast("Sony SDK uploaded — building camset_probe…");
    loadSdkStatus();
  } catch (e) {
    xp.sdkUploading = null;
    failed(e);
  }
  xp.keys.connect = xp.keys.settings = null;
  drawWindows();
}

function sdkSetupPanel(sdk) {
  if (!sdk) return el("div", { class: "small weak" }, "Checking build tools…");
  const zipInput = el("input", { type: "file", accept: ".zip,application/zip", hidden: true });
  zipInput.addEventListener("change", () => {
    const f = zipInput.files && zipInput.files[0];
    zipInput.value = "";
    if (f) uploadSdkZip(f);
  });
  const busy = Boolean(sdk.building || xp.sdkUploading);
  const toolsReady = Boolean(sdk.tools && sdk.tools.ready);
  const toolRow = (t) => !t ? null : el("div", { class: "set-row" },
    el("span", { class: t.ok ? "ok strong" : "warn strong" }, plain(`${t.ok ? "✔" : "⚠"} ${t.name}:`)),
    el("span", {}, t.detail || ""),
    t.hint_cmd ? el("code", { class: "mono small" }, t.hint_cmd) : null,
    t.hint_url ? el("a", { href: t.hint_url, target: "_blank", rel: "noopener noreferrer" }, "Download CMake") : null);
  const logText = (sdk.building && sdk.building.log) || sdk.log || "";
  return el("div", { class: "set-indent" },
    el("hr"),
    el("div", { class: "strong" }, "1. Build tools"),
    el("div", { class: "set-row" },
      el("button", { class: "small", disabled: sdk.checking_tools || busy, onclick: () => act("sdk_recheck", {}, null, { done: (j) => { if (j && j.camera) keepCamera(j); drawWindows(); } }) }, "Re-check"),
      sdk.checking_tools ? el("span", { class: "spinner" }) : null),
    sdk.tools ? toolRow(sdk.tools.cmake) : null,
    sdk.tools ? toolRow(sdk.tools.compiler) : null,
    sdk.tools && sdk.tools.extra_note ? el("div", { class: "small warn" }, sdk.tools.extra_note) : null,
    el("div", { class: "strong" }, "2. Download Sony's Camera Remote SDK"),
    el("div", { class: "small weak" }, `Download CrSDK_v..._${sdk.want_os || "OS"}.zip (matching the host OS) from Sony, then upload it below:`),
    el("a", { href: sdk.sony_url, target: "_blank", rel: "noopener noreferrer" }, "Sony's Camera Remote SDK page"),
    el("div", { class: "strong" }, "3. Build camset_probe"),
    el("div", { class: "small weak mono" }, `Builds into: ${sdk.managed_dir || ""}`),
    sdk.probe_outdated ? el("div", { class: "small warn" }, plain("⚠ Camera link helper source updated — click Rebuild with installed SDK.")) : null,
    el("div", { class: "set-row" },
      zipInput,
      el("button", { disabled: !toolsReady || busy, onclick: () => zipInput.click(),
        title: !toolsReady ? "Install CMake and a C++ compiler on the host first, then click Re-check" : "Upload your downloaded Sony Camera Remote SDK .zip (up to 256 MB) and build camset_probe" }, "Upload Sony SDK zip & build…"),
      sdk.sdk_cached ? el("button", { disabled: !toolsReady || busy, onclick: () => act("sdk_rebuild", {}, null, { done: (j) => { if (j && j.camera) keepCamera(j); drawWindows(); } }) }, "Rebuild with installed SDK") : null,
      sdk.building && !sdk.building.cancelling ? el("button", { class: "small", onclick: () => act("sdk_cancel") }, "Cancel") : null),
    xp.sdkUploading ? el("div", { class: "set-row" }, el("span", { class: "spinner" }), el("span", {}, `Uploading ${xp.sdkUploading.name}: ${xp.sdkUploading.pct}%`)) : null,
    sdk.building ? el("div", { class: "set-row" }, el("span", { class: "spinner" }), el("span", { class: "strong" }, `${sdk.building.stage} (${sdk.building.secs} s)`)) : null,
    sdk.outcome ? el("div", { class: sdk.outcome.ok ? "small ok" : "small warn" },
      plain(sdk.outcome.ok ? `✔ Camera link built: ${sdk.outcome.probe_path || ""}${sdk.outcome.note ? ` — ${sdk.outcome.note}` : ""}` : `⚠ ${sdk.outcome.error || "Build failed."}`)) : null,
    logText.trim() ? folding("sdk-build-log", "Build log", el("pre", { class: "small weak" }, logText)) : null);
}

/** Whether the editor's computer keeps a login for the chosen camera, in the page's words: `login_saved`, and from the
 *  editor's note whether that is the default pair (the note's own words are not shown). */
function loginKept(c) {
  if (String(c.credentials_note || "").toLowerCase().includes("default pair")) return "Using default saved login (no camera-specific login yet).";
  if (c.login_saved === true) return "✔ Saved on host computer.";
  if (c.login_saved === false) return "Not saved yet.";
  return "";
}

/** The camera cards' details: the last `camera_cards` answer, with the state's link, busy and button (which the
 *  state carries every few seconds); null until it has come. */
function camData() {
  return xp.camera ? { ...xp.camera, ...((state && state.camera) || {}) } : null;
}

/** An answer carrying the camera cards (`camera`, as every camera request's does): kept for the windows. */
function keepCamera(j) {
  if (j && j.camera && typeof j.camera === "object" && Array.isArray(j.camera.steps)) {
    xp.camera = j.camera;
    xp.keys.connect = xp.keys.settings = null;
  }
}

/** Ask the editor for the camera cards (the state carries only the link, busy and the button). */
let cameraCardsSeq = 0;
async function loadCameraCards(probe = false) {
  const seq = ++cameraCardsSeq;
  const round = loginRound;
  try {
    const j = await api("camera_cards", probe ? { probe: true } : {});
    if (seq !== cameraCardsSeq || round !== loginRound) return;
    keepCamera(j);
  } catch (e) {
    if (round !== loginRound) return;
    if (seq === cameraCardsSeq) failed(e);
  }
  if (seq === cameraCardsSeq && round === loginRound) drawWindows();
}

/** A serial number or MAC address cell: the value, or a weak "not yet known" that says why on hover. */
function idCell(value, why) {
  return value ? el("span", { class: "mono" }, value) : el("span", { class: "small weak", title: why }, "not yet known");
}

/** The person's own name for a camera, saved when the field is left. */
function nameField(value, disabled, save) {
  const f = el("input", { type: "text", class: "conn-name", maxlength: 60, placeholder: "e.g. Studio camera", value, disabled,
    autocomplete: "off", spellcheck: "false", "aria-label": "Your name for this camera" });
  f.addEventListener("change", () => save(f.value));
  return f;
}

/** The "Cameras found" table of the last search, as the window's: "Use this one" first, so it shows on any screen
 *  without scrolling (and stays in place while a narrow screen scrolls the table sideways). */
function foundTable(c, found) {
  const head = [[""], ["Model"], ["Link"], ["Your name", "Your own name for this camera; the editor names it so wherever it names the camera"],
    ["Serial", "The body's serial number: a USB camera sends it, a network camera tells it when the editor first connects"],
    ["MAC address", "The camera's network card: the search sends it, or for a camera answered at its address, this computer's network table. Each camera's user name and password are kept under it"]];
  const t = el("table", { class: "egrid conn-table conn-found" },
    el("thead", {}, el("tr", {}, ...head.map(([h, t]) => el("th", { title: t }, h)))),
    el("tbody", {}, ...found.map((d) => el("tr", {},
      el("td", {}, el("button", { onclick: () => act("camera_use", { index: d.index }) }, "Use this one")),
      el("td", { title: d.own_name ? `The camera's own name for itself: ${d.own_name}` : undefined }, d.model),
      el("td", { title: d.link_hover }, d.link, d.link_note ? el("div", { class: "small weak" }, d.link_note) : null),
      el("td", {}, nameField(d.name, !d.can_name, (name) => act("camera_name", { found: d.index, name }))),
      el("td", {}, idCell(d.serial, d.serial_why)),
      el("td", {}, idCell(d.mac, d.mac_why))))));
  wireTableGrips(t, "found_cameras", [120, 100, 210, 160, 110, 140]);
  return el("div", { class: "scrollx" }, t);
}

/** Connect to the camera: compact unified device picker. */
function drawConnect() {
  const s = state;
  if (drawnFor("connect", JSON.stringify([camData(), !!s.job, xp.connectingCam, expOpt(s.prefs, "expert_tech_details"), xp.sdkSetupOpen, xp.sdkUploading, xp.connectLoginOpen, xp.connectManualOpen, xp.connectTipsOpen, [...xp.cardFolds]]))) return;
  fillWindow("connect", "Connect to the camera", ...cameraCards("connect"));
}

/** Ask the editor for the copies it keeps, for Backups. */
async function loadBackups() {
  const round = loginRound;
  try {
    const j = await api("backups");
    if (round !== loginRound) return;
    xp.backups = j;
  } catch (e) {
    if (round !== loginRound) return;
    failed(e);
  }
  drawWindows();
}

/** Backups: every copy the editor keeps, newest first, each one opened by request. */
function drawBackups() {
  const b = xp.backups;
  if (drawnFor("backups", JSON.stringify([b, state.file ? state.file.changes : 0]))) return;
  const d = (b && b.dirs) || state.dirs || {};
  const list = b ? b.list : [];
  // a copy by its folder and name; not opened (a copy no longer kept, say), the list is fetched again as it is now
  const open = (x) => async () => {
    if (!(await replaceAct("open_backup", { folder: x.folder, name: x.name }, null, "Open a kept copy", opening(x.name), "Open anyway")) && pageInUse()) loadBackups();
  };
  fillWindow("backups", "Backups",
    el("p", { class: "small" }, "The editor never writes into a file it opened. It keeps every settings file as first opened (and any file a Save As replaces), and the camera's settings at every read, just before every write and after it. To go back, open a copy and write it to the camera or Save As."),
    el("p", { class: "small weak", style: { "white-space": "pre-wrap" } }, `Originals: ${d.originals}\nCamera: ${d.camera}`),
    el("button", { class: "small", onclick: loadBackups }, "Refresh"),
    b && !list.length ? el("p", {}, "Nothing kept yet.") : null,
    list.length ? el("div", { class: "scrollx" }, el("table", { class: "egrid" }, el("tbody", {}, ...list.map((x) => el("tr", {},
      el("td", {}, x.when), el("td", {}, x.kind), el("td", { class: "small" }, x.name),
      el("td", {}, el("button", { class: "small", onclick: open(x), title: "Open this copy; edits go to a new file with Save As, so the copy stays as it is" }, "Open"))))))) : null);
}

/** Shared Verified / Partly verified / Draft sample-camera tier tables used by the welcome inline panel and #samples modal. */
function sampleTierNodes(list, onPick) {
  if (!list.length) return [el("p", {}, "No bundled sample cameras found.")];
  const verified = list.filter((x) => !x.draft && !x.partly_verified);
  const mixed = list.filter((x) => x.partly_verified);
  const draft = list.filter((x) => x.draft);
  const group = (heading, note, items, topMargin) => (items.length
    ? el("div", topMargin ? { style: { "margin-top": "10px" } } : {},
      el("div", { class: "strong", style: { "margin-bottom": "4px" } }, heading),
      note ? el("p", { class: "small weak", style: { margin: "0 0 6px" } }, note) : null,
      el("div", { class: "scrollx" }, el("table", { class: "egrid" }, el("tbody", {},
        ...items.map((x) => el("tr", {},
          el("td", {}, x.model_words),
          el("td", { class: "small weak" }, `fw ${x.firmware}`),
          el("td", {}, el("button", {
            class: "small",
            "aria-label": `Open ${x.model_words} (fw ${x.firmware})`,
            title: x.draft
              ? "Draft definition — opens view-only by default; use \"Edit draft anyway…\" to try editing."
              : x.partly_verified
                ? "Partly verified definition — camera-verified settings are editable; unverified settings open view-only until unlocked."
                : `Open scrubbed sample for ${x.model_words} firmware ${x.firmware}`,
            onclick: () => onPick(x),
          }, "Open"))))))))
    : null);
  return [
    group(`Verified (${verified.length})`, null, verified, false),
    group(`Partly verified (${mixed.length})`, "Camera-verified core settings editable right away; remaining unverified settings open view-only until unlocked.", mixed, verified.length > 0),
    group(`Draft — view-only (${draft.length})`, "Preliminary definitions not yet verified option-by-option on hardware; open view-only by default (use \"Edit draft anyway…\" to try editing).", draft, verified.length > 0 || mixed.length > 0),
  ];
}

/** Sample cameras: bundled scrubbed camera files grouped into Verified, Partly verified, and Draft (view-only). */
function drawSamples() {
  const list = state.samples || [];
  if (drawnFor("samples", JSON.stringify(list))) return;
  const openSample = (x) => {
    closeWindow("samples");
    replaceAct(
      "sample",
      { model: x.model, firmware: x.firmware },
      null,
      "Explore a sample",
      opening(`${x.model_words} sample`),
      "Open the sample",
    );
  };
  fillWindow("samples", "Sample cameras",
    el("p", { class: "small weak" }, "Open a bundled scrubbed camera file to explore the editor without connecting a camera. Never load a sample file onto a real camera."),
    ...sampleTierNodes(list, openSample));
}

/** Ask the editor for the session's edits, for Edit history. Two edits in a row ask twice: the answer to the older
 *  request, should it come last, is dropped, so it cannot show the list as it was before the newer edit. */
async function loadHistory() {
  const n = ++xp.historyAsked;
  const round = loginRound;
  let h = null;
  const hasAny = !!(state.file || (state.compare && state.compare.b));
  try {
    h = hasAny ? await api("history") : null;
  } catch (e) {
    if (round !== loginRound) return;
    if (n === xp.historyAsked) failed(e);
  }
  if (n !== xp.historyAsked || round !== loginRound) return;
  xp.history = h;
  drawWindows();
}

/** Edit history: every edit of the session with its before and after, setting by setting, each revertable alone. */
function drawHistory() {
  const s = state;
  if (xp.historyRev !== s.rev) {
    xp.historyRev = s.rev;
    loadHistory();
  }
  const hasAny = !!(s.file || (s.compare && s.compare.b));
  const h = xp.history;
  if (drawnFor("history", JSON.stringify([h, hasAny, s.history]))) return;
  let body = [];
  if (!hasAny) body = [el("p", {}, "No file open.")];
  else if (!s.history) body = [el("p", {}, "No edits yet in this session.")];
  else if (h) {
    const histTable = el("table", { class: "egrid" },
      el("thead", {}, el("tr", {}, ...["#", "File", "Setting", "Before", "After", ""].map((x) => el("th", {}, x)))),
      el("tbody", {}, ...h.steps.map((x) => {
        const src = x.src || "a";
        return el("tr", {},
          el("td", {}, String(x.step + 1)),
          el("td", {}, el("strong", { class: "cmp-src-" + src }, x.file || (src === "b" ? "B" : "A"))),
          el("td", {}, x.name && x.key && src === "a"
            ? el("a", { href: "#", onclick: (ev) => {
                ev.preventDefault();
                if (typeof openSetting === "function") {
                  view.mode = "edit";
                  if (Number.isInteger(x.section)) view.target = x.section;
                  closeWindow("history");
                  openSetting({ key: x.key, tab: x.tab, open_tab: x.open_tab || x.tab, group: x.group, open_group: x.open_group || x.group, open_menu: x.open_menu });
                }
              } }, x.name)
            : x.name), el("td", {}, x.before), el("td", { class: "hist-after" }, x.after),
          el("td", {}, x.revert === false ? null : el("button", { class: "small", title: x.revert_words || "Put this setting back to its value before this edit",
            onclick: () => act("revert_history", { step: x.step, section: x.section, id: x.id, key: x.key }) }, "Revert")));
      })));
    wireTableGrips(histTable, "history", [45, 45, 190, 140, 140, 80]);
    body = [el("p", { class: "small weak" }, "Oldest first. Revert puts one setting back to what it was before that edit; Undo and Redo in the top bar step through the whole list."),
      el("div", { class: "scrollx" }, histTable)];
  }
  fillWindow("history", "Edit history", ...body);
}

/** The status bar's version, at its right end, as the window's: the editor's name and short version (the version alone
 *  on a phone), the whole version on hover; a click or a tap opens Settings on its About tab. */
function drawVersion(s) {
  const b = $("foot-version");
  const short = s.version_short || s.version || "";
  if (b.dataset.key === `${short}|${s.version}`) return;
  b.dataset.key = `${short}|${s.version}`;
  b.replaceChildren(el("span", { class: "vname" }, "Camset Editor "), short);
  b.title = `Camset Editor ${s.version || short}\nClick for Settings > About`;
  b.setAttribute("aria-label", `Camset Editor ${short}`);
}

/** Settings > About, as the window's: which editor this is (its version, and the commit of a build made from the
 *  repository), the system the editor runs on, the cameras it works with, whether the camera link program is there,
 *  the licence, the project's pages, and the ways to what changed, to the licences (a page on the editor's computer,
 *  which the desktop app opens) and to a copy of the details for a message about a problem. All of it is the editor's
 *  (`state.about`, `web_about`), so the page and the window say the same. */
function settingsAbout() {
  const s = state;
  const a = s.about || {};
  return [
    setCard("Camset Editor",
      el("p", {}, `Version ${s.version_short || s.version || ""}`),
      s.build ? el("p", { title: "The commit it was built from, in the project's repository" }, `Build ${s.build}`) : null,
      a.system ? el("p", { title: "The computer the editor runs on, and the processor the program was built for" }, a.system) : null,
      (() => {
        const cams = a.supported_cameras || (s.works_with || []).map((w) => ({ model: w, firmware: "", draft: false, status: "Verified", note: "" }));
        const summary = a.support_summary || (cams.length ? `${cams.length} supported` : "none");
        if (!cams.length && !a.support_summary) return null;
        return el("div", {},
          el("div", { class: "set-row" },
            el("span", { class: "weak", title: "The cameras and firmware the editor has a definition for: built in, or added in Settings > Camera support & web page" }, `Supported cameras: ${summary}`),
            el("button", { title: "Open Settings > Camera support & web page to see all supported cameras", onclick: () => openSettings(4) }, "View supported cameras…")),
          cams.length ? el("details", { class: "grp" },
            el("summary", {}, "Supported camera list"),
            el("ul", { class: "small", style: { margin: "4px 0 6px 18px", padding: "0" } },
              ...cams.map((c) => el("li", {},
                c.firmware ? `${c.model} (firmware ${c.firmware})` : c.model,
                " ",
                el("span", { class: c.draft ? "warn" : "ok" }, c.status || (c.draft ? "Draft" : "Verified")),
                c.note ? el("span", { class: "weak" }, ` · ${c.note}`) : null)))) : null);
      })(),
      a.helper ? el("p", { class: "weak", title: "The program that reads and writes a camera over USB or the network; without it the editor opens files only" }, a.helper) : null,
      el("div", { class: "buttons" },
        a.details ? el("button", { title: `Copies these lines, to paste into a message about a problem:\n${a.details}`,
          onclick: async () => toast(await copyText(a.details) ? "About's details copied, to paste into a message about a problem"
            : "This browser did not let the page copy: select the lines above and copy them") }, "Copy details") : null,
        el("button", { title: "What changed, release by release", onclick: () => openWindow("changelog") }, "Changes"))),
    // in a new tab, and the project's pages are not told which page sent the reader there
    setCard("The project's pages",
      el("div", { class: "buttons about-links" }, ...(a.links || []).map((l) =>
        el("a", { href: l.url, target: "_blank", rel: "noopener noreferrer", title: `${l.title}\n${l.url}` }, l.text)))),
    setCard("Licence",
      a.licence ? el("p", { class: "weak" }, a.licence) : null,
      el("p", { class: "weak" }, s.not_sony),
      el("div", { class: "buttons" },
        deskButton("Third-party licences", "In the desktop app: Settings > About opens the licences page on the editor's computer"))),
  ];
}

/** Put a text on the clipboard of the device the page is on: with the Clipboard API where the browser offers it (on a
 *  secure page only: localhost or https), else with the older copy command, which also works on the page's plain
 *  http address on the network. False when neither did; the text box it copies from is always taken away again, and
 *  the focus goes back where it was. */
async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch (e) { /* no Clipboard API on an http address: the copy command below */ }
  const back = document.activeElement;
  const t = el("textarea", { readonly: true, "aria-hidden": "true", tabindex: "-1", style: { position: "fixed", top: "0", left: "0", opacity: "0" } });
  t.value = text;
  try {
    document.body.append(t);
    t.select();
    t.setSelectionRange(0, text.length);   // iOS selects nothing with select() alone
    return document.execCommand("copy") === true;
  } catch (e) {
    return false;
  } finally {
    t.remove();
    if (back && back.focus) back.focus();
  }
}

/** Ask the editor for the changelog built into it, for Changes, each time the window opens: a request that failed
 *  leaves nothing kept, so opening Changes again asks again. */
async function loadChangelog() {
  const round = loginRound;
  xp.changelog = null;
  xp.changelogFailed = false;
  try {
    const j = await api("changelog");
    if (round !== loginRound) return;
    xp.changelog = j.blocks || [];
  } catch (e) {
    if (round !== loginRound) return;
    xp.changelogFailed = true;
    failed(e);
  }
  drawWindows();
}

/** Changes, as the window's: the changelog built into this editor, release by release (kind 2 a release, 3 a part,
 *  1 a point, 0 a paragraph; `changelog_blocks`). */
function drawChangelog() {
  const b = xp.changelog;
  if (drawnFor("changelog", JSON.stringify([b, xp.changelogFailed, state.version]))) return;
  const block = ([kind, text]) => kind === 2 ? el("h1", { style: { "margin-top": "10px" } }, text)
    : kind === 3 ? el("div", { class: "strong", style: { "margin-top": "6px" } }, text)
    : kind === 1 ? el("div", { class: "set-row", style: { "align-items": "flex-start" } }, el("span", {}, "•"), el("span", {}, text))
    : el("p", {}, text);
  fillWindow("changelog", "Changes",
    el("p", { class: "weak" }, `Camset Editor ${state.version || ""}`),
    b ? el("div", {}, ...b.map(block))
      : xp.changelogFailed ? el("p", { class: "warn" }, "The editor could not be asked for what changed. Close Changes and open it again to try again.")
      : el("p", { class: "weak" }, "Asking the editor…"));
}

/** Prompt for the password to decrypt an encrypted Sony CASE FTP container (`FTPSET.DAT`). */
function askFtpUnlock(name) {
  if (askOpen) askOpen(false);
  const box = $("ask");
  let done = false;
  const pw = el("input", { type: "password", autocomplete: "off", placeholder: "Encryption password", "aria-label": "Encryption password" });
  const err = el("p", { class: "bad small", hidden: true });
  const goBtn = el("button", { type: "submit" }, "Unlock");
  const close = (cancelRemote) => {
    if (done) return;
    done = true;
    askOpen = null;
    pw.value = "";
    box.hidden = true;
    box.replaceChildren();
    setDialog(box, false);
    if (cancelRemote) api("ftp_unlock_cancel").catch(() => {});
  };
  askOpen = () => close(true);
  const form = el("form", {
    onsubmit: async (e) => {
      e.preventDefault();
      if (!pw.value) {
        err.textContent = "Enter the encryption password.";
        err.hidden = false;
        pw.focus();
        return;
      }
      goBtn.disabled = true;
      err.hidden = true;
      try {
        await api("ftp_unlock", { password: pw.value });
        if (done) return;
        close(false);
        ftpView.slot = 0;
        ftpView.revealAll = false;
        ftpView.revealed.clear();
        view.page = "ftp";
        view.mode = "edit";
        drawn = null;
        await refresh();
      } catch (ex) {
        if (done) return;
        goBtn.disabled = false;
        err.textContent = ex.message || "Could not unlock file.";
        err.hidden = false;
        pw.focus();
        pw.select();
      }
    },
  },
    el("p", {}, `Enter the encryption password for ${name || "FTPSET.DAT"}.`),
    el("p", { class: "small weak" }, "The decryption password stays in memory only and is never saved to disk."),
    el("div", { class: "ftp-field" }, pw),
    err,
    el("div", { class: "buttons" }, goBtn, el("button", { type: "button", onclick: () => close(true) }, "Cancel")));
  showWindow(box, "Unlock encrypted FTP settings", () => close(true), form);
  pw.focus();
}

/** Prompt for a password (confirmed) to encrypt and download an `FTPSET.DAT` container. */
function askFtpDownload(defaultName) {
  if (askOpen) askOpen(false);
  const box = $("ask");
  let done = false;
  const pw1 = el("input", { type: "password", autocomplete: "off", "aria-label": "Encryption password" });
  const pw2 = el("input", { type: "password", autocomplete: "off", "aria-label": "Confirm password" });
  const err = el("p", { class: "bad small", hidden: true });
  const close = () => {
    if (done) return;
    done = true;
    askOpen = null;
    pw1.value = "";
    pw2.value = "";
    box.hidden = true;
    box.replaceChildren();
    setDialog(box, false);
  };
  askOpen = close;
  const form = el("form", {
    onsubmit: async (e) => {
      e.preventDefault();
      const v1 = pw1.value;
      const v2 = pw2.value;
      if (!v1) {
        err.textContent = "Password cannot be empty.";
        err.hidden = false;
        pw1.focus();
        return;
      }
      if (new TextEncoder().encode(v1).length > 256) {
        err.textContent = "Password must be at most 256 characters.";
        err.hidden = false;
        pw1.focus();
        return;
      }
      if (v1 !== v2) {
        err.textContent = "Passwords do not match.";
        err.hidden = false;
        pw2.focus();
        return;
      }
      close();
      await downloadAnswer("ftp_download", { password: v1 }, defaultName || "FTPSET.DAT");
    },
  },
    el("p", {}, "Choose a password to encrypt this Sony FTP settings file (FTPSET.DAT):"),
    el("div", { class: "set-row" }, el("label", {}, "Password: ", pw1)),
    el("div", { class: "set-row" }, el("label", {}, "Confirm: ", pw2)),
    err,
    el("div", { class: "buttons" },
      el("button", { type: "submit" }, "Encrypt & Download"),
      el("button", { type: "button", onclick: close }, "Cancel")));
  showWindow(box, "Encrypt and download FTP settings", close, form);
  pw1.focus();
}

/** Peek the container header against `state.ftp_magic` so FTP containers unlock without disturbing CAMSET files. */
async function openMaybeFtpFile(file, fallbackFn) {
  let isFtp = false;
  const magic = (typeof state !== "undefined" && state && typeof state.ftp_magic === "string" && state.ftp_magic) || "";
  if (magic && file && typeof file.slice === "function") {
    try {
      isFtp = (await file.slice(0, magic.length).text()) === magic;
    } catch {
      isFtp = false;
    }
  }
  if (isFtp) {
    const round = loginRound;
    try {
      const j = await api("open", {}, file);
      if (round !== loginRound) return;
      if (j && j.ftp_locked) askFtpUnlock(j.name || file.name);
      else await refresh();
    } catch (e) {
      if (round !== loginRound) return;
      failed(e);
      await refresh();
    }
    return;
  }
  return fallbackFn(file);
}


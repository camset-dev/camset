// --- the page's own look: text size, theme and row spacing, kept in this browser ---

// The text size (90 % to 140 %, in steps of 5 %), the page's own; 1 is egui's 14 px body text, so it
// scales the page as the editor's zoom scales the window.
const BASE_PX = 14;
function getFontScale() {
  const v = parseFloat(store.get("font_scale"));
  return Number.isFinite(v) && v >= 0.85 && v <= 1.65 ? v : 1.0;
}

function setFontScale(scale) {
  const v = Math.round(Math.min(1.6, Math.max(0.85, scale)) * 20) / 20;
  store.set("font_scale", v.toFixed(2));
  document.documentElement.style.fontSize = `${BASE_PX * v}px`;
  $("font-scale-pct").textContent = `${Math.round(v * 100)}%`;
  greyOut($("b-font-dec"), v <= 0.85 ? "The text is at its smallest size (85 %)." : "");
  greyOut($("b-font-inc"), v >= 1.6 ? "The text is at its largest size (160 %)." : "");
}

/** True when `t` is one of the generated concrete theme slugs. */
function validTheme(t) {
  return typeof t === "string" && typeof THEME_MAP === "object" && Object.prototype.hasOwnProperty.call(THEME_MAP, t);
}

/** Human-readable name for a desktop or web theme slug (`"system"` -> `"Follow the system"`). */
function themeLabel(t) {
  if (t === "system") return "Follow the system";
  return validTheme(t) ? THEME_MAP[t].label : "";
}

/** The page's own theme, chosen in its Settings: `"system"` follows the browser, or any concrete theme slug. */
function pageTheme() {
  const t = store.get("theme");
  return validTheme(t) ? t : "system";
}
function setPageTheme(t) {
  const next = validTheme(t) ? t : "system";
  store.set("theme", next);
  const root = document.documentElement;
  if (next === "system") {
    delete root.dataset.theme;
    root.classList.remove("theme-light", "theme-dark");
  } else {
    const meta = THEME_MAP[next];
    root.dataset.theme = next;
    root.classList.toggle("theme-light", !meta.dark);
    root.classList.toggle("theme-dark", Boolean(meta.dark));
  }
  if (typeof applyPageHighlight === "function") applyPageHighlight();
}

const DEFAULT_HIGHLIGHT_HEX = "#F2762E";
const HIGHLIGHT_CSS_VARS = ["--sel-bg", "--sel-fg", "--sel-muted-bg", "--sel-muted-fg", "--focus", "--a-line", "--focus-tile", "--focus-tile-fg", "--focus-tile-cap", "--focus-name", "--cmp-cursor"];
function normalizeHexColor(raw) {
  const s = String(raw || "").trim();
  const m = /^#?([0-9a-fA-F]{6})$/.exec(s);
  return m ? "#" + m[1].toUpperCase() : null;
}
function hexToRgb(hex) {
  const h = normalizeHexColor(hex) || DEFAULT_HIGHLIGHT_HEX;
  return [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)];
}
function rgbToHex(c) {
  return "#" + c.map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, "0")).join("");
}
function mixRgb(a, b, t) {
  const k = Math.max(0, Math.min(1, t));
  return [a[0] * (1 - k) + b[0] * k, a[1] * (1 - k) + b[1] * k, a[2] * (1 - k) + b[2] * k];
}
function relLum(c) {
  const lin = (u) => {
    const s = Math.max(0, Math.min(255, u)) / 255;
    return s <= 0.04045 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
}
function wcagContrast(a, b) {
  const l1 = relLum(a), l2 = relLum(b);
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
}
function effectiveThemeSlug() {
  const t = pageTheme();
  if (t !== "system") return t;
  const light = typeof window !== "undefined" && window.matchMedia && window.matchMedia("(prefers-color-scheme: light)").matches;
  return light ? "light" : "dark";
}
function pageHighlightMode() {
  const m = store.get("highlight_mode");
  return (m === "theme" || m === "custom") ? m : "orange";
}
function pageHighlightColor() {
  return normalizeHexColor(store.get("highlight_color")) || DEFAULT_HIGHLIGHT_HEX;
}
function setPageHighlightMode(m) {
  const next = (m === "theme" || m === "custom") ? m : "orange";
  store.set("highlight_mode", next);
  applyPageHighlight();
}
function setPageHighlightColor(hex) {
  const clean = normalizeHexColor(hex);
  if (!clean) return;
  store.set("highlight_color", clean);
  if (pageHighlightMode() !== "custom") store.set("highlight_mode", "custom");
  applyPageHighlight();
}
function parseCssColor(str, fallbackHex) {
  const s = String(str || "").trim();
  const h = normalizeHexColor(s);
  if (h) return hexToRgb(h);
  const m3 = /^#([0-9a-fA-F])([0-9a-fA-F])([0-9a-fA-F])$/.exec(s);
  if (m3) return [parseInt(m3[1] + m3[1], 16), parseInt(m3[2] + m3[2], 16), parseInt(m3[3] + m3[3], 16)];
  const mr = /rgba?\(\s*([0-9.]+)\s*,\s*([0-9.]+)\s*,\s*([0-9.]+)/.exec(s);
  if (mr) return [Number(mr[1]), Number(mr[2]), Number(mr[3])];
  return hexToRgb(fallbackHex);
}
function applyPageHighlight() {
  const root = document.documentElement;
  if (!root || !root.style) return;
  const mode = pageHighlightMode();
  if (mode === "orange") {
    for (const v of HIGHLIGHT_CSS_VARS) root.style.removeProperty(v);
    return;
  }
  const slug = effectiveThemeSlug();
  const meta = (typeof THEME_MAP === "object" && THEME_MAP[slug]) || { dark: slug !== "light", high_contrast: false };
  const isDark = Boolean(meta.dark);
  let ac = null;
  if (mode === "theme" && typeof THEME_NATIVE_ACCENTS === "object" && THEME_NATIVE_ACCENTS[slug]) {
    ac = THEME_NATIVE_ACCENTS[slug];
  } else {
    const base = hexToRgb(pageHighlightColor());
    const cs = typeof getComputedStyle === "function" ? getComputedStyle(root) : null;
    const tok = (prop, fb) => parseCssColor(cs ? cs.getPropertyValue(prop) : "", fb);
    const panel = tok("--panel", isDark ? "#202020" : "#f4f4f4");
    const card = tok("--card", isDark ? "#2a2a2a" : "#ffffff");
    const field = tok("--field", isDark ? "#1b1b1b" : "#ffffff");
    const aBg = tok("--a-bg", isDark ? "#333333" : "#d8d8d8");
    const stripe = tok("--stripe", isDark ? "#252525" : "#ebebeb");
    const strong = tok("--strong", isDark ? "#f0f0f0" : "#000000");
    const white = [255, 255, 255], black = [0, 0, 0];
    const textMin = meta.high_contrast ? 7.0 : 4.5;
    const nonTextMin = meta.high_contrast ? 4.5 : 3.0;
    let focus = base;
    for (let step = 0; step <= 24; step++) {
      const cand = mixRgb(base, isDark ? white : black, step / 24);
      if (wcagContrast(cand, panel) >= nonTextMin && wcagContrast(cand, card) >= nonTextMin && wcagContrast(cand, field) >= nonTextMin && wcagContrast(cand, aBg) >= nonTextMin) {
        focus = cand;
        break;
      }
    }
    let selBg = isDark ? mixRgb(base, black, 0.35) : mixRgb(base, white, 0.60);
    for (let step = 0; step <= 16; step++) {
      const cand = isDark ? mixRgb(base, black, Math.min(0.95, 0.35 + step * 0.04)) : mixRgb(base, white, Math.min(0.95, 0.60 + step * 0.025));
      selBg = cand;
      if (wcagContrast(isDark ? white : black, cand) >= textMin) break;
    }
    let selFg = wcagContrast(white, selBg) >= wcagContrast(black, selBg) ? white : black;
    if (wcagContrast(selFg, selBg) < textMin) {
      selBg = isDark ? mixRgb(base, black, 0.85) : mixRgb(base, white, 0.88);
      selFg = wcagContrast(white, selBg) >= wcagContrast(black, selBg) ? white : black;
    }
    let focusTile = mixRgb(base, black, 0.35);
    for (let step = 0; step <= 16; step++) {
      const cand = mixRgb(base, black, Math.min(0.95, 0.35 + step * 0.04));
      focusTile = cand;
      if (wcagContrast(white, cand) >= textMin) break;
    }
    const capCand = mixRgb(white, base, 0.12);
    const focusTileCap = wcagContrast(capCand, focusTile) >= textMin ? capCand : white;
    let focusName = base;
    for (let step = 0; step <= 24; step++) {
      const cand = mixRgb(base, strong, step / 24);
      if (wcagContrast(cand, panel) >= textMin && wcagContrast(cand, stripe) >= textMin && wcagContrast(cand, card) >= textMin) {
        focusName = cand;
        break;
      }
    }
    const selMuted = mixRgb(panel, strong, isDark ? 0.16 : 0.13);
    ac = {
      selBg: rgbToHex(selBg),
      selFg: rgbToHex(selFg),
      selMutedBg: rgbToHex(selMuted),
      selMutedFg: rgbToHex(strong),
      focus: rgbToHex(focus),
      aLine: rgbToHex(wcagContrast(focus, aBg) >= 3.0 ? focus : strong),
      focusTile: rgbToHex(focusTile),
      focusTileFg: "#ffffff",
      focusTileCap: rgbToHex(focusTileCap),
      focusName: rgbToHex(focusName),
      cmpCursor: rgbToHex(focusName),
    };
  }
  root.style.setProperty("--sel-bg", ac.selBg);
  root.style.setProperty("--sel-fg", ac.selFg);
  root.style.setProperty("--sel-muted-bg", ac.selMutedBg);
  root.style.setProperty("--sel-muted-fg", ac.selMutedFg || (isDark ? "#ffffff" : "#000000"));
  root.style.setProperty("--focus", ac.focus);
  root.style.setProperty("--a-line", ac.aLine);
  root.style.setProperty("--focus-tile", ac.focusTile);
  root.style.setProperty("--focus-tile-fg", ac.focusTileFg);
  root.style.setProperty("--focus-tile-cap", ac.focusTileCap);
  root.style.setProperty("--focus-name", ac.focusName);
  root.style.setProperty("--cmp-cursor", ac.cmpCursor);
}

const PAGE_FONTS = [
  ["inter", "Inter", "Crisp cross-platform UI sans-serif (default)"],
  ["system", "System UI", "This browser or computer's native UI font"],
  ["ubuntu", "Ubuntu", "Classic egui humanist sans-serif"],
  ["hack", "Hack", "Fixed-width monospace typeface"],
];
function validPageFont(f) {
  return PAGE_FONTS.some(([id]) => id === f);
}
function fontLabel(f) {
  const hit = PAGE_FONTS.find(([id]) => id === f);
  return hit ? hit[1] : "Inter";
}
function pageFont() {
  const f = store.get("font");
  return validPageFont(f) ? f : "inter";
}
function setPageFont(f) {
  const next = validPageFont(f) ? f : "inter";
  store.set("font", next);
  const root = document.documentElement;
  if (next === "inter") root.removeAttribute("data-font");
  else root.dataset.font = next;
}

/** The page's own row spacing, as the window's: 0 compact, 1 comfortable, 2 spacious. */
function pageDensity() {
  const d = store.get("density");
  return d === "0" ? 0 : d === "2" ? 2 : 1;
}
function setPageDensity(d) {
  store.set("density", String(d));
  for (const i of [0, 1, 2]) document.body.classList.toggle("density-" + i, i === d);
}

/** Reset browser-local theme, font, text size, row spacing, split heights, dragged column widths, and ephemeral page folds/filters
 *  while preserving the active sign-in session (`camset_session*` / `camset_code`). */
function resetPageDisplayDefaults() {
  setPageTheme("system");
  store.set("highlight_mode", "orange");
  store.set("highlight_color", DEFAULT_HIGHLIGHT_HEX);
  applyPageHighlight();
  setPageFont("inter");
  setFontScale(1.0);
  setPageDensity(1);
  store.remove("drill_split");
  store.remove("side_w");
  store.remove("grid_cols");
  webRailModePref = null;
  webGroupsRailModePref = null;
  try {
    localStorage.removeItem(WEB_RAIL_KEY);
    localStorage.removeItem(WEB_GROUPS_RAIL_KEY);
  } catch { /* ignore */ }
  webRailApply();
  const appEl = $("app");
  if (appEl && appEl.style) {
    appEl.style.removeProperty("--side-w");
    appEl.style.removeProperty("--grid-name-w");
    appEl.style.removeProperty("--grid-ctl-w");
  }
  if (typeof syncGridHead === "function") syncGridHead();
  let tracked = [];
  try {
    const raw = JSON.parse(store.get("cw_keys") || "[]");
    if (Array.isArray(raw)) tracked = raw;
  } catch {}
  for (const k of tracked) store.remove("cw_" + k);
  store.remove("cw_keys");
  try {
    if (typeof localStorage !== "undefined" && typeof localStorage.length === "number" && typeof localStorage.key === "function") {
      const dead = [];
      for (let i = 0; i < localStorage.length; i++) {
        const k = localStorage.key(i);
        if (k && (k.startsWith("camset_cw_") || k.startsWith("camset_folds_"))) dead.push(k);
      }
      for (const k of dead) localStorage.removeItem(k);
    }
  } catch {}
  xp.folds.clear();
  xp.rowFolds.clear();
  xp.foldMode = "normal";
  if (xp.foldSeeded) xp.foldSeeded.clear();
  xp.foldScope = null;
  xp.lastEffectiveOpen = null;
  xp.detail.clear();
  xp.fnTab.clear();
  xp.ckSurface.clear();
  xp.ckCrossMode.clear();
  xp.ckCrossDiffOnly.clear();
  xp.inspectOpt.clear();
  xp.screenRail.clear();
  xp.screenAlso.clear();
  openGroups.clear();
  allTabsClosed.clear();
  cmp.folded.clear();
  cmp.filter = null;
  cmp.raw = null;
  cmp.three = "all";
  memView.closed.clear();
  memView.all = null;
  memView.only = null;
  memView.diffFilter = null;
  memView.selected = null;
  memView.slots = null;
  memView.tabs = null;
  drawn = null;
  xp.keys = {};
}

// --- the frame: the toolbar, the Editing row, the Menu column and the status bar ---

/** The set, page and tab the page shows, kept to what the state has: the live settings for a set the file does not
 *  show; a tab with no entry of its own where the Menu shows its settings (My Menu's page, or Other); a page the file
 *  or its definition does not have (another camera's file opened meanwhile) given up for Main, so it is not asked
 *  for, and refused, at every poll. */
function keepViewValid(s) {
  if (view.page === "ftp" && !s.ftp && !s.file) view.page = "main";
  if (!s.file && !(s.compare && s.compare.b && view.mode === "compare") && s.ftp) {
    view.page = "ftp";
    view.mode = "edit";
  }
  if (!s.targets.some(([i]) => i === view.target) && !(cmp.from && cmp.from.target === view.target && view.target > 0 && (!s.n_sections || view.target < s.n_sections))) view.target = 0;
  if (view.page === "tab" && view.tab && !s.tabs.includes(view.tab)) Object.assign(view, menuPlace(view.tab));
  if ((view.page === "mymenu" && !s.my_menu) || (view.page === "memories" && !s.memories)) view.page = "main";
  if (!view.tab || !s.tabs.includes(view.tab)) view.tab = s.tabs[0] || null;
  if (view.page === "tab" && !view.tab) view.page = "main";
  const hasMain = !Array.isArray(s.main_sets) || s.main_sets.length > 0;
  if (view.page === "main" && !hasMain && s.file) view.page = view.tab ? "tab" : "all";
  if (view.page !== "tab" || (view.sub && view.sub.tab && view.sub.tab !== view.tab)) view.sub = null;
}

/** The frame drawn from the state (after each poll and each request): the toolbar, the Editing row, a camera job,
 *  the Camera link report, the Menu column, the status bar and the open windows; then the content, if it changed. */
function render() {
  const s = state;
  const f = s.file;
  const cmpB = s.compare && s.compare.b;
  const hasAny = !!(f || cmpB || s.ftp);
  const busy = !!s.job;
  if (!f && cmpB && !s.ftp && view.mode !== "compare") view.mode = "compare";
  else if (!f && !cmpB && s.ftp && view.mode !== "edit") view.mode = "edit";
  cmpRender(s, f);
  $("app").classList.toggle("nofile", !hasAny);
  keepViewValid(s);

  // the toolbar
  const up = s.link.up === true ? "up" : s.link.up === false ? "down" : "";
  const link = `${s.link.text} · ${s.link.state}`;
  if ($("link").dataset.key !== up + link) {
    $("link").dataset.key = up + link;
    $("link").replaceChildren(el("span", { class: "dot " + up }), link);
    $("link").title = `Camera: ${link}`;
  }
  const cmpBase = s.compare && s.compare.base;
  const hasOther = !!(cmpB || cmpBase);
  const aPeer = f ? [cmpB, cmpBase].find((x) => x && x.name === f.name) : null;
  const aLabel = f ? editFileLabel(f, aPeer) : "";
  const bLabel = cmpB ? editFileLabel(cmpB, f) : "";
  const aTag = fileModelTag(f);
  const bTag = fileModelTag(cmpB);
  if (view.mode === "compare") {
    if (f && cmpB) document.title = `Compare: A (${aLabel}) vs B (${bLabel})${aTag ? " — " + aTag : ""} — Camset Editor`;
    else if (f) document.title = `Compare: ${aLabel}${aTag ? " — " + aTag : ""} — Camset Editor`;
    else if (cmpB) document.title = `Compare: B (${bLabel})${bTag ? " — " + bTag : ""} — Camset Editor`;
    else document.title = "Camset Editor";
  } else if (f && hasOther) {
    document.title = `Editing File A: ${aLabel}${aTag ? " — " + aTag : ""} — Camset Editor`;
  } else if (f) {
    document.title = `${aLabel}${aTag ? " — " + aTag : ""} — Camset Editor`;
  } else if (s.ftp) {
    document.title = "FTP Settings — Camset Editor";
  } else {
    document.title = "Camset Editor";
  }
  const editKey = fmtKey("⌥ 1", "Alt+1");
  $("b-edit").title = f && hasOther ? `Edit File A (${aLabel}; ${editKey})` : `Edit the open file (${editKey})`;
  greyOut($("b-edit"), !f && cmpB ? "File A is closed. Open a file as A (or move B to A in Compare) to use Edit mode." : "");
  // a greyed-out button of the toolbar stays in the Tab order and says why when pressed (`greyOut`), as Write does
  greyOut($("b-read"), busy ? "The camera link is busy: wait for the camera action under way to finish, then read." : "");
  // how long a read usually takes, as this computer has timed it (the window's hover)
  const readKey = fmtKey("⌥ ⌘ R", "Ctrl+Alt+R");
  const readBase = s.read_tip || "Read the camera's current settings over USB or the network";
  $("b-read").title = readBase.includes(readKey)
    ? readBase
    : (/\([^)]*\)$/.test(readBase) ? readBase.replace(/\)$/, `; ${readKey})`) : `${readBase} (${readKey})`);
  // Write greyed out says why when tapped (a touch screen shows no hover text)
  const why = !f ? "Read the camera or open a file first: there is nothing to write yet."
    : f.source === "sample" ? "The sample is not your camera's file, so it cannot be written to a camera."
      : !f.editable ? `${f.view_only || "This file is view only."} It is not written to a camera.`
        : busy ? "The camera link is busy."
          : f.send_blocked || "";
  greyOut($("b-send"), why);
  const sendKey = fmtKey("⌥ ⌘ W", "Ctrl+Alt+W");
  const sendBase = why || "Write this file to the camera after an acceptance check. The camera's settings are read and kept first; the camera restarts";
  $("b-send").title = sendBase.includes(sendKey) ? sendBase : `${sendBase} (${sendKey})`;
  setText($("b-send"), plain(s.edits ? `⬆ Write (${s.edits})…` : "⬆ Write…"));
  $("busy").hidden = !busy;
  greyOut($("b-undo"), s.can_undo ? "" : "There is no edit to undo.");
  greyOut($("b-redo"), s.can_redo ? "" : "There is nothing to redo: Redo puts back an edit that Undo took away.");
  const dlTarget = f || (view.mode === "compare" ? cmpB : null);
  greyOut($("b-download"), !dlTarget
    ? "Read the camera or open a file first: there is nothing to download yet."
    : !cmpCanSaveAs(dlTarget)
      ? `${dlTarget.view_only || "This file is view only."} It cannot be saved.`
      : "");

  // the Editing row: the camera menu switcher, the sets, the search, the file and its firmware
  $("bar2").hidden = !f;
  drawTopMenus();
  drawTargets();
  drawFile(f);
  drawEditFileBar(s, f);
  const memory = f && view.target !== 0 ? (s.targets.find(([i]) => i === view.target) || [])[1] : null;
  $("memnote").hidden = !memory;
  if (memory) setText($("memnote"), `${memory} is a memory set: changes here apply when that memory is recalled, not to the live settings.`);

  const job = s.job;
  $("job").hidden = !job;
  if (job) {
    $("job").replaceChildren(
      el("div", { class: "jt" }, el("span", { class: "spinner" }), job.title),
      typeof job.progress === "number"
        ? el("div", { class: "pbar" }, el("i", { style: { width: `${Math.round(Math.min(1, Math.max(0, job.progress)) * 100)}%` } }), el("span", {}, job.line))
        : el("div", { class: "weak" }, job.line));
  }
  drawReport(s.report, busy);
  maybeAutoUnlock(f, cmpB);
  drawSide();

  // the status bar, in the editor's words: "N unsaved edit(s)", or "N edit(s) on the camera, not saved to …"
  const totalEdits = s.total_edits ?? (s.edits || 0);
  setText($("edits"), totalEdits ? s.edits_text : "No edits");
  $("edits").className = totalEdits ? "edit" : "";
  const footLink = $("foot-link");
  const footLinkSep = $("foot-link-sep");
  const showFootLink = !!(s.link && (s.link.has_helper || s.link.up !== null || s.has_last_report || job));
  footLink.hidden = !showFootLink;
  footLinkSep.hidden = !showFootLink;
  if (showFootLink) {
    const linkName = s.link.text && s.link.text !== "no link chosen" ? s.link.text : "Camera";
    let cls = "foot-link idle";
    let text = `• ${linkName} · idle`;
    let desc = "No camera action yet this session";
    if (job) {
      cls = "foot-link busy";
      text = `● ${linkName} · ${job.title || "working…"}`;
      desc = job.line || job.title || "Camera action in progress";
    } else if (s.link.up === true && s.link.warn) {
      cls = "foot-link warn";
      text = `▲ ${linkName} · warning`;
      desc = `Camera answered (${s.link.state}) with warnings`;
    } else if (s.link.up === true) {
      cls = "foot-link up";
      text = `● ${linkName} · ${s.link.state}`;
      desc = `Connected · ${s.link.state}`;
    } else if (s.link.up === false) {
      cls = "foot-link down";
      text = `✖ ${linkName} · failed`;
      desc = s.link.why ? `Connection failed: ${s.link.why}` : "Connection failed";
    }
    footLink.className = cls;
    setText(footLink, text);
    footLink.title = `${desc}\n${s.has_last_report ? "Click to open the last Camera link report (details / retry)" : "Click to open Connect to the camera"}`;
  }
  setText($("status"), s.status || "");
  $("status").className = "tone-" + (s.status_tone || "neutral");
  $("status").title = s.status || "";
  drawVersion(s);
  drawMore(s, f);
  maybeDraw();
}

/** Target label tooltip, appending `(section N)` only when Expert technical details are enabled. */
function targetTip(sec, name) {
  return expOpt(state && state.prefs, "expert_tech_details") ? `${name} (section ${sec})` : name;
}

/** One button per set (the live settings and the dial memories), the others in a grouped list (expert mode). */
function drawTargets() {
  const expertSecs = expOpt(state && state.prefs, "expert_tech_details");
  const modeGroups = Array.isArray(state.memory_modes) ? state.memory_modes : [];
  const key = JSON.stringify([state.targets, view.target, expertSecs, modeGroups]);
  if ($("targets").dataset.key === key) return;
  $("targets").dataset.key = key;
  // another set edited opens on its own camera menu, as in the window
  const pick = (i) => {
    if (i === view.target) return;
    view.target = i;
    view.menu = null;
    drawTargets();
    refresh();
  };
  const groupOpts = (list) => {
    if (!modeGroups.length) {
      return list.map(([i, n]) => el("option", { value: String(i), title: targetTip(i, n) }, n));
    }
    const bySec = new Map(list.map(([i, n]) => [i, n]));
    const out = [];
    const used = new Set();
    if (bySec.has(0)) {
      const n0 = bySec.get(0);
      out.push(el("option", { value: "0", title: targetTip(0, n0) }, n0));
      used.add(0);
    }
    for (const [m, secs] of modeGroups) {
      const items = secs.filter((s) => bySec.has(s) && !used.has(s));
      if (!items.length) continue;
      items.forEach((s) => used.add(s));
      out.push(el("optgroup", { label: m }, ...items.map((s) => el("option", { value: String(s), title: targetTip(s, bySec.get(s)) }, bySec.get(s)))));
    }
    for (const [i, n] of list) {
      if (!used.has(i)) out.push(el("option", { value: String(i), title: targetTip(i, n) }, n));
    }
    return out;
  };
  const own = state.targets.filter((t) => t[2] !== false);
  const others = state.targets.filter((t) => t[2] === false);
  const kids = own.map(([i, n]) => el("button", { class: "sel" + (i === view.target ? " on" : ""), "data-ctl": `target:${i}`, title: targetTip(i, n), onclick: () => pick(i) }, n));
  if (others.length) {
    const cur = others.find(([i]) => i === view.target);
    const sel = el("select", { "data-ctl": "target:more", "aria-label": "Other memories", title: cur ? targetTip(cur[0], cur[1]) : "Choose a memory slot from another shooting mode", onchange: () => pick(Number(sel.value)) },
      el("option", { value: "", disabled: true }, "Other memories"),
      ...groupOpts(others));
    sel.value = cur ? String(cur[0]) : "";
    kids.push(el("span", { class: "combo narrow" }, sel));
  }
  // a phone: every set in one list
  const all = el("select", { "data-ctl": "target:all", "aria-label": "Memory or Live settings to edit", onchange: () => pick(Number(all.value)) }, ...groupOpts(state.targets));
  all.value = String(view.target);
  kids.push(el("span", { class: "combo narrow tsel" }, all));
  refill($("targets"), ...kids);
}

function fileModelTag(f) {
  if (!f) return "";
  const parts = [];
  const model = f.model_words || f.model || "";
  if (model) parts.push(model);
  if (f.camera_name) parts.push(f.camera_name);
  return parts.join(" · ");
}

/** Short, privacy-safe label for `f`: appends camera/sample/timestamp only if another open slot has the same name. */
function editFileLabel(f, other) {
  const name = (f && f.name) || "";
  if (!name || !other || other.name !== name) return name;
  if (f.source === "camera" && other.source !== "camera") return `${name} (from camera)`;
  if (f.source === "camera" && other.source === "camera" && f.camera_name && other.camera_name && f.camera_name !== other.camera_name) {
    return `${name} (${f.camera_name})`;
  }
  if (f.source === "sample" && other.source !== "sample") return `${name} (sample)`;
  if (f.saved && other.saved && f.saved !== other.saved) return `${name} (${f.saved})`;
  return name;
}

/** Banner in Edit mode when B or Base is also loaded so it is always clear which file is being edited (and swappable). */
function drawEditFileBar(s, f) {
  const bar = $("edit-file-bar");
  const cmpB = s.compare && s.compare.b;
  const cmpBase = s.compare && s.compare.base;
  const show = view.mode === "edit" && !!f && !!(cmpB || cmpBase);
  bar.hidden = !show;
  if (!show) {
    bar.dataset.key = "";
    bar.replaceChildren();
    return;
  }
  const peer = [cmpB, cmpBase].find((x) => x && x.name === f.name);
  const aLabel = editFileLabel(f, peer);
  const bLabel = cmpB ? editFileLabel(cmpB, f) : "";
  const key = JSON.stringify([aLabel, f.changes || 0, bLabel, cmpBase && cmpBase.name]);
  if (bar.dataset.key === key) return;
  bar.dataset.key = key;
  const pill = el("span", { class: "edit-file-pill" },
    el("strong", { class: "cmp-src-a" }, `Editing File A: ${aLabel}`),
    f.changes ? el("span", { class: "edit" }, `· ${f.changes}`) : null);
  const swapBtn = cmpB ? el("button", {
    class: "small",
    "data-ctl": "edit-swap-b",
    title: `Swap File A and File B so you edit ${bLabel} here (keeps unsaved edits on both files)`,
    onclick: () => act("swap_ab"),
  }, el("span", { class: "cmp-src-b" }, `⇄ Swap to File B (${bLabel})`)) : null;
  const baseLbl = cmpBase ? el("span", { class: "small cmp-src-base" }, `Base: ${cmpBase.name} (read-only)`) : null;
  const mark = focusMark(bar);
  bar.replaceChildren(...[pill, swapBtn, baseLbl].filter(Boolean));
  focusAgain(bar, mark);
}

/** The file's name and the firmware badge, at the right of the Editing row. */
function drawFile(f) {
  const cmpB = state && state.compare && state.compare.b;
  const cmpBase = state && state.compare && state.compare.base;
  const hasOther = !!(cmpB || cmpBase);
  const peer = hasOther && f ? [cmpB, cmpBase].find((x) => x && x.name === f.name) : null;
  const dispName = f ? editFileLabel(f, peer) : "";
  const shownName = hasOther && dispName ? `A · ${dispName}` : dispName;
  const expertTech = expOpt(state && state.prefs, "expert_tech_details");
  const key = f ? JSON.stringify([shownName, f.source, f.link, f.read_at, f.camera_name, f.model, f.model_words, f.saved, f.firmware, f.badge, f.definition, f.edit_anyway, f.edit_draft, f.draft_editing, f.unlock, expertTech]) : "";
  if ($("file").dataset.key === key) return;
  $("file").dataset.key = key;
  $("file").classList.toggle("warn", !!(f && f.badge && f.badge.kind !== "ok"));
  // the definition the file is read with, named beside it (model, firmware, built-in or yours)
  const def = f && f.definition;
  $("foot-file").textContent = shownName;
  $("foot-file").title = f ? (def ? `${dispName}\n${def.tip}` : dispName) : "";
  if (!f) { $("file").replaceChildren(); return; }
  const where = f.source === "camera"
    ? `Read over ${f.link}${f.camera_name ? " from " + f.camera_name : ""} at ${f.read_at}`
    : f.source === "sample" ? "Built-in sample file" : "Opened from a file (Sony .DAT files do not store a camera serial number)";
  const badge = f.badge || { kind: "ok", text: f.firmware ? `✔ firmware ${f.firmware}` : "", tip: "" };
  const modelTag = fileModelTag(f);
  const titleTip = `${where}\n${modelTag || f.model}${f.saved ? " · saved " + f.saved : ""}${def ? "\n" + def.tip : ""}`;
  const openWithBtn = expertTech ? el("button", {
    id: "b-open-with",
    class: "small cmp-slot-btn",
    "aria-haspopup": "menu",
    "aria-expanded": "false",
    title: "Expert mode: read this file with another camera definition",
    onclick: (e) => openCmpTriggerMenu(e.currentTarget, openWithMenuItems(f)),
  }, def && def.chosen ? "⚙ Open with… (chosen by hand) ⏷" : "Open with… ⏷") : null;
  refill($("file"), ...[
    el("strong", { class: hasOther ? "cmp-src-a" : null, title: titleTip }, shownName),
    modelTag ? el("span", { class: "small weak", title: titleTip }, modelTag) : null,
    def ? el("span", { class: "small weak", title: def.tip }, def.text) : null,
    firmwareBadge(badge),
    // Describe for support… for an unrecognised firmware; Edit anyway… / Edit draft anyway… open the unlock modal
    f.badge && f.badge.describe_support ? describeButton("a") : null,
    f.edit_anyway ? editAnywayButton("a", f) : null,
    f.edit_draft ? editDraftButton("a", f) : (f.draft_editing ? draftEditingBadge() : null),
    openWithBtn].filter(Boolean));
}

/** Items for Edit mode's `File ⏷` menu (matching desktop `top_bar.rs:file_menu`). */
function fileMenuItems() {
  const s = state || {};
  const f = s.file;
  const c = s.compare || {};
  const cmpB = c.b;
  const cmpBase = c.base;
  const hasDoc = !!(f || cmpB);
  const ftpActive = !!(s.ftp && (pageName() === "ftp" || !f));
  const totalEdits = s.total_edits ?? ((s.edits || 0) + (s.edits_b || (cmpB && cmpB.changes) || 0));
  const hasHelper = !!((s.link && s.link.has_helper) ?? (s.camera && s.camera.button));
  const ftpOff = s.ftp_allowed === false
    ? (s.ftp_disabled_why || "Encrypted FTP settings and passwords stay on the computer running the editor (or over a local loopback connection) and are never sent over plain network HTTP.")
    : "";
  const hasHistory = hasDoc && (totalEdits > 0 || !!s.can_undo || !!s.can_redo);
  const recent = (s.recent || []).slice(0, 8);
  const items = [
    ["Open…", "Open a settings file the camera saved (.DAT)", () => $("f-open").click(), { key: fmtKey("⌘ O", "Ctrl+O") }],
    ["FTP Settings (FTPSET.DAT)…", "Open an encrypted Sony FTP settings file (FTPSET.DAT)", () => $("f-open").click(), { off: ftpOff }],
  ];
  if (hasHelper && s.ftp_supported !== false) {
    items.push([
      "⬇ Read FTP from camera",
      "Download the camera's live internal FTP transfer settings directly from memory (no file on the memory card needed)",
      (from) => { if (s.camera && !s.camera.link) openWindow("connect", from); else act("ftp_read"); },
      { off: ftpOff || (s.job ? "The camera link is busy: wait for the current camera action to finish." : "") },
    ]);
  }
  if (s.ftp && pageName() !== "ftp" && !ftpOff) {
    items.push(["View open FTP settings", `Show ${s.ftp.name || "FTP settings"}`, () => { view.page = "ftp"; drawSide(); maybeDraw(); }]);
  }
  if (recent.length) {
    items.push("-", "Recent:");
    recent.forEach((r, i) => items.push([r.name, r.path || "Open a file opened before", () => openRecent(i)]));
  } else {
    items.push(["Recent", "Open a file opened before", () => {}, { off: "No recent files yet." }]);
  }
  if (s.sample) {
    items.push(["Samples…", "Open a bundled sample camera to explore the editor", (from) => {
      if ((s.samples || []).length > 1) {
        if (onWelcomePage()) {
          closeWindow("samples");
          xp.welcomeSamples = !xp.welcomeSamples;
          maybeDraw();
        } else {
          toggleWindow("samples", from);
        }
      } else {
        replaceAct("sample", {}, null, "Explore a sample", opening("the sample"), "Open the sample");
      }
    }]);
  }
  items.push("-");
  if (ftpActive) {
    items.push(["Save / Download FTPSET.DAT…", "Choose an encryption password and save as an encrypted FTPSET.DAT file", () => askFtpDownload(s.ftp.name), { key: fmtKey("⌘ S", "Ctrl+S") }]);
  } else {
    items.push(["Save / Download", $("b-download").title || "Save / download the open file with its edits", () => $("b-download").click(), { off: $("b-download").dataset.why || "", key: fmtKey("⌘ S", "Ctrl+S") }]);
  }
  items.push([
    "Export CSV…",
    view.mode === "compare" ? "The comparison as shown, as a spreadsheet (export only)" : "Export the active memory or Live settings as a CSV spreadsheet",
    () => $("b-csv").click(),
    { off: !f ? "Open a settings file first: there is nothing to export yet." : "" },
  ]);
  items.push("-");
  items.push(["📂 Backups…", "Every settings file as first opened, and the camera's settings at each read and around each write", (from) => toggleWindow("backups", from)]);
  items.push([
    totalEdits ? `🕓 Edit history (${totalEdits})…` : "🕓 Edit history…",
    "Every edit of this session, with its before and after, each one revertable",
    (from) => { if (!saysWhy($("b-history"))) toggleWindow("history", from); },
    { off: !hasHistory ? (!hasDoc ? "Open a settings file first." : ($("b-history").dataset.why || "No edits in this session yet.")) : "" },
  ]);
  if (ftpActive && s.ftp.edits > 0) {
    items.push([`↩ Revert all FTP edits (${s.ftp.edits})`, "Revert all unsaved edits in the open FTP settings", () => act("ftp_revert_all")]);
  } else if (f && f.changes > 0 && f.editable) {
    items.push([`↩ Revert all edits (${f.changes})`, "Revert all unsaved edits in the open file back to when it was opened", () => act("revert_all", { src: "a" })]);
  }
  items.push("-");
  if (ftpActive && !f) {
    items.push(["Close FTP", "Close the open FTP settings", () => act("ftp_close")]);
  } else if (f && (cmpB || cmpBase)) {
    items.push(["Close File A", "Close File A (keep Compare files open)", () => closeCompareSlot("a")]);
    items.push(["Close all files", "Close File A, File B, and Base", () => closeAllCompare()]);
  } else {
    items.push([
      "Close file",
      "Close the open file and return to the start screen",
      () => closeAllCompare(),
      { off: !(f || cmpB || cmpBase || s.ftp) ? "No file is open right now." : "" },
    ]);
  }
  return items;
}

/** Items for the top bar's `View ⏷` menu (matching desktop `top_bar.rs:view_menu`). */
function viewMenuItems() {
  const s = state || {};
  const f = s.file;
  const c = s.compare || {};
  const hasDoc = !!f;
  const hasAny = !!(f || c.b || c.base);
  const p = s.prefs || {};
  const items = [
    ["Expand all in view", `Expand every foldable group in the current view (${FOLD_KEYS[1]})`, () => foldAll(false), { off: !hasAny ? "Open a settings file first." : "", key: FOLD_KEYS[1] }],
    ["Collapse all in view", `Collapse every foldable group in the current view (${FOLD_KEYS[0]})`, () => foldAll(true), { off: !hasAny ? "Open a settings file first." : "", key: FOLD_KEYS[0] }],
    "-",
    ["Expand entire file (all tabs)", "Expand every tab, group, menu heading, and screen across the open file", () => foldEntireFile(false), { off: !hasDoc ? "Open a settings file first." : "" }],
    ["Collapse entire file (all tabs)", "Collapse every tab, group, and menu heading across the open file", () => foldEntireFile(true), { off: !hasDoc ? "Open a settings file first." : "" }],
  ];
  items.push("-");
  const tMode = webRailEffectiveMode();
  items.push("Menu pane:");
  items.push(["Pinned open", "Keep the Menu pane docked open at full width", () => webSetRailMode("open"), { on: tMode === "open" }]);
  items.push(["Expandable (flyout)", "Compact icon rail that pops open on hover or arrow focus", () => webSetRailMode("auto"), { on: tMode === "auto" }]);
  items.push(["Pinned collapsed", "Lock compact Sony-style icon rail without auto-expanding", () => webSetRailMode("collapsed"), { on: tMode === "collapsed" }]);
  if ($("app")?.classList.contains("has-groups")) {
    const gMode = webGroupsEffectiveMode();
    items.push("-");
    items.push("Subgroups pane:");
    items.push(["Pinned open", "Keep the Subgroups pane docked open at full width", () => webSetGroupsMode("open"), { on: gMode === "open" }]);
    items.push(["Expandable (flyout)", "Compact numbered rail that pops open on hover or arrow focus", () => webSetGroupsMode("auto"), { on: gMode === "auto" }]);
    items.push(["Pinned collapsed", "Lock compact numbered rail without auto-expanding", () => webSetGroupsMode("collapsed"), { on: gMode === "collapsed" }]);
  }
  items.push("-");
  const hMode = typeof aiHelpMode === "function" ? aiHelpMode() : "detailed";
  items.push(["Photographer guide: Brief", "Show concise 1-sentence AI summaries (real camera help stays on top)", () => setAiHelpMode("brief"), { on: hMode === "brief" }]);
  items.push(["Photographer guide: Detailed", "Show summary plus extended photographer tips", () => setAiHelpMode("detailed"), { on: hMode === "detailed" }]);
  items.push(["Photographer guide: Off", "Hide AI photographer guide (keeps real camera help)", () => setAiHelpMode("off"), { on: hMode === "off" }]);
  items.push("-");
  items.push("Advanced / Expert:");
  if (view.mode === "edit" && hasDoc && s.places) {
    items.push(["Layout: As on the camera", "Show rows grouped and ordered as they appear on the camera", () => { if (p.flat_list) { view.sub = null; act("prefs", { name: "flat_list", value: false }); } }, { on: !p.flat_list }]);
    items.push(["Layout: Flat list", "Show each group's rows as a single flat list", () => { if (!p.flat_list) { view.sub = null; act("prefs", { name: "flat_list", value: true }); } }, { on: !!p.flat_list }]);
  }
  items.push(["Show raw values", "Show the stored number beside each value's name", () => act("prefs", { name: "show_raw", value: !p.show_raw }), { on: !!p.show_raw }]);
  items.push(["Show hidden settings", "Show internal and off-menu settings that do not appear in the camera's own menus", () => act("show_hidden", { on: !expOpt(p, "expert_hidden_settings") }), { on: !!expOpt(p, "expert_hidden_settings") }]);
  items.push(["Unlock unverified settings", "Allow editing settings not yet verified on a camera body (Save and Write to camera still flag unchecked values)", () => act("unlock_unproved", { on: !expOpt(p, "expert_unlock_edits") }), { on: !!expOpt(p, "expert_unlock_edits") }]);
  items.push(["Expert mode", "Turn Expert mode options on or off (individual options are in Settings > Editing)", () => act("prefs", { name: "expert", value: !p.expert }), { on: !!p.expert }]);
  return items;
}

/** Items for Expert mode's `Open with… ⏷` menu beside the file badge (`top_bar.rs:open_with_menu`). */
function openWithMenuItems(f) {
  const s = state || {};
  const def = f && f.definition;
  const chosen = !!(def && def.chosen);
  const items = [
    "Read this file with another camera definition (names only; editing still needs a checked layout or Edit anyway).",
    ["The definition its header picks", "Restore automatic definition matching", () => act("override_definition", { index: null }), { off: !chosen ? "Already using the definition the file's header picks." : "" }],
    "-",
  ];
  (s.schemas || []).forEach((sc, i) => {
    const srcWord = sc.origin || (sc.src ? "yours" : "built-in");
    const over = sc.overridden ? ", yours is used instead" : "";
    const label = `${sc.model} firmware ${sc.firmwares} (${srcWord}${over})`;
    items.push([label, sc.src || label, () => act("override_definition", { index: i }), { on: !!sc.active }]);
  });
  return items;
}

/** A file's firmware badge, its details on a tap too (a touch screen shows no hover text); `who` names the file to a
 *  screen reader where several files show one (the Compare bar: "file B"). */
function firmwareBadge(b, who = null) {
  const shown = el("span", { class: b.kind + " tip", title: b.tip, "aria-label": who ? `${plain(b.text)} (${who})` : null }, plain(b.text));
  return b.tip ? pressable(shown, () => toast(b.tip)) : shown;
}

/** Describe for support… beside a file whose firmware is not checked (file A, B or the base); `who` as the badge's. */
function describeButton(src, who = null) {
  return el("button", { class: "small", onclick: () => downloadLayout(src), "aria-label": who ? `Describe for support… (${who})` : null,
    title: "Save a description of how this file is laid out, without any settings values, so support for this firmware can be added" }, "Describe for support…");
}

/** Edit anyway… for a file of another firmware. */
function editAnywayButton(src, fileInfo) {
  return el("button", { class: "small", onclick: () => openUnlockModal(src, fileInfo),
    title: "Change the settings this firmware keeps where the editor expects them; the others stay locked" }, "Edit anyway…");
}

/** Edit draft anyway… for an unverified draft definition. */
function editDraftButton(src, fileInfo) {
  return el("button", { class: "small", onclick: () => openUnlockModal(src, fileInfo),
    title: "Unlock draft definition settings for editing outside Expert mode; edits are flagged as not checked" }, "Edit draft anyway…");
}

function draftEditingBadge() {
  const why = "Draft settings unlocked for editing; unverified edits are flagged as not checked before saving or writing.";
  return pressable(el("span", { class: "warn tip", title: why }, "⚠ draft: editing on"), () => toast(why));
}

/** The Camera link window: what happened, the link's own words (Expert mode only, asked for when unfolded; else a
 *  note saying where they are), how often it retried, and the ways on the window offers: Change connection, Switch to
 *  USB and read, Try again, Put the camera back. What only the desktop app does (enter the camera's login) the
 *  editor says in a line of its own (`in_desktop`), with no button. */
function drawReport(rep, busy) {
  const box = $("report");
  box.hidden = !rep;
  if (!rep) { box.dataset.key = ""; setDialog(box, false); return; }
  const key = JSON.stringify(rep) + busy;
  if (box.dataset.key === key) return;  // redrawn only when it changes, so open details stay open
  box.dataset.key = key;
  const changeConnection = async () => { await act("dismiss"); openWindow("connect"); };
  showWindow(box, "Camera link", () => act("dismiss"),
    el("div", { class: "big " + (rep.ok ? "ok" : "bad") }, plain(rep.title)),
    el("div", {}, ...rep.lines.map(([t, warn]) => el("p", { class: warn ? "edit" : "" }, plain(t)))),
    rep.retries ? el("p", { class: "small weak" }, `The link retried ${rep.retries} time(s) before connecting; that is normal when the computer's own camera service grabs the camera first.`) : null,
    rep.has_probe ? probeDetails() : null,
    rep.note ? el("p", { class: "small weak" }, plain(rep.note)) : null,
    el("div", { class: "buttons" },
      el("button", { onclick: () => act("dismiss") }, "Close"),
      rep.retry ? el("button", { disabled: busy, onclick: () => act("retry") }, "Try again") : null,
      !rep.ok && !rep.in_desktop ? el("button", { onclick: changeConnection, title: "Open Connect to the camera: choose USB or network and find the camera" }, "Change connection") : null,
      rep.offer_usb ? el("button", { disabled: busy, onclick: () => replaceAct("switch_usb", {}, null, "Switch to USB and read", reading, "Read anyway"),
        title: rep.switch_usb_hover || "Set the link to USB and read the camera" }, "Switch to USB and read") : null,
      rep.put_back ? el("button", { disabled: busy, title: `Write the camera's settings read at ${rep.put_back}, just before the last write; the camera restarts`,
        onclick: () => act("put_back") }, plain(`↩ Put the camera back as it was at ${rep.put_back}`)) : null));
}

/** The camera link's own words, asked for when unfolded (Expert mode: they name the camera's address and serial). */
function probeDetails() {
  const pre = el("pre", {}, "…");
  const d = el("details", { class: "grp" }, el("summary", {}, "Details from the camera link"), pre);
  d.addEventListener("toggle", async () => {
    if (!d.open || d.dataset.got) return;
    d.dataset.got = "1";
    try { pre.textContent = (await api("camera_report")).probe || "(nothing)"; } catch (e) { pre.textContent = e.message; }
  });
  return d;
}

/** The camera's menus to pick one of, heading the Menu column (the window's selector): its words, then a button per
 *  menu in the definition's order, the one shown pressed, each with its hover (the file's own menu says it was saved
 *  in it); in Compare each also says how many of its rows differ. Only where the definition lists two or more and the
 *  rows are laid out as on the camera (the editor sends `menus` then). */
function webRailSvgHtml() {
  return '<svg class="rail-ico" viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><rect class="rail-pane" x="2" y="2.5" width="4.5" height="11" rx="1"/><rect x="1.5" y="2.5" width="13" height="11" rx="2" fill="none" stroke="currentColor" stroke-width="1.4"/><line x1="6.5" y1="2.5" x2="6.5" y2="13.5" stroke="currentColor" stroke-width="1.3"/></svg>';
}

function webPinSvgHtml() {
  return '<svg class="rail-ico" viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><g class="pin-g"><polygon class="pin-head" points="5,2.5 11,2.5 10,6.5 12,8.5 4,8.5 6,6.5" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/><line x1="8" y1="8.5" x2="8" y2="13.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/></g></svg>';
}

function openRailModeMenu(anchor, isTabs) {
  const cur = isTabs ? webRailEffectiveMode() : webGroupsEffectiveMode();
  const apply = (m) => isTabs ? webSetRailMode(m) : webSetGroupsMode(m);
  if (typeof openCmpTriggerMenu !== "function") return;
  openCmpTriggerMenu(anchor, [
    [cur === "open" ? "✓ Pinned open" : "Pinned open", "Keep this column docked open", () => apply("open")],
    [cur === "auto" ? "✓ Expandable (flyout)" : "Expandable (flyout)", "Compact rail that pops open on hover or arrow focus", () => apply("auto")],
    [cur === "collapsed" ? "✓ Pinned collapsed" : "Pinned collapsed", "Lock compact icon/number rail without auto-expanding", () => apply("collapsed")],
  ]);
}

function webRailCollapseBtn(isTabs) {
  const mode = isTabs ? webRailEffectiveMode() : webGroupsEffectiveMode();
  const colName = isTabs ? "Menu" : "Subgroups";
  const sc = isTabs ? fmtKey("⌘ \\", "Ctrl+\\") : fmtKey("⇧ ⌘ \\", "Ctrl+Shift+\\");
  const expanded = mode !== "collapsed";
  const tip = expanded ? `Collapse ${colName} pane to compact rail (${sc})` : `Expand & pin ${colName} pane open (${sc})`;
  const btn = el("button", { class: "small rail-collapse", type: "button", "data-state": expanded ? "open" : "closed", title: tip, "aria-label": tip,
    oncontextmenu: (e) => { e.preventDefault(); e.stopPropagation(); openRailModeMenu(btn, isTabs); },
    onclick: (e) => {
      e.stopPropagation();
      const next = (isTabs ? webRailEffectiveMode() : webGroupsEffectiveMode()) === "collapsed" ? "open" : "collapsed";
      if (isTabs) webSetRailMode(next); else webSetGroupsMode(next);
    } });
  btn.innerHTML = webRailSvgHtml();
  return btn;
}

function webRailPinBtn(isTabs) {
  const mode = isTabs ? webRailEffectiveMode() : webGroupsEffectiveMode();
  const colName = isTabs ? "Menu" : "Subgroups";
  const pinned = mode === "open";
  const tip = pinned ? `Unpin ${colName} pane (switch to expandable flyout)` : `Pin ${colName} pane open`;
  const btn = el("button", { class: "small rail-pin", type: "button", "data-pinned": String(pinned), title: tip, "aria-label": tip,
    oncontextmenu: (e) => { e.preventDefault(); e.stopPropagation(); openRailModeMenu(btn, isTabs); },
    onclick: (e) => {
      e.stopPropagation();
      const cur = isTabs ? webRailEffectiveMode() : webGroupsEffectiveMode();
      const next = cur === "open" ? "auto" : "open";
      if (isTabs) webSetRailMode(next); else webSetGroupsMode(next);
    } });
  btn.innerHTML = webPinSvgHtml();
  return btn;
}

function webRailHeaderBtns(isTabs, isFlyout) {
  const mode = isTabs ? webRailEffectiveMode() : webGroupsEffectiveMode();
  if (mode === "open" || isFlyout) {
    return { lead: webRailCollapseBtn(isTabs), pin: webRailPinBtn(isTabs) };
  }
  if (mode === "auto") {
    return { lead: webRailPinBtn(isTabs), pin: null };
  }
  return { lead: webRailCollapseBtn(isTabs), pin: null };
}

function webGroupsRailToggleBtn() {
  return webRailCollapseBtn(false);
}

function menuSelector() {
  const s = state;
  if (!s.menus || s.menus.length < 2) return null;
  const cur = curMenu();
  const counts = view.mode === "compare" && cmp.last && cmp.last.menus ? new Map(cmp.last.menus.map((m) => [m.name, m.differ])) : null;
  const label = s.menus_label || "Camera menu:";
  return el("span", { class: "menus", role: "group", "aria-label": label.replace(/:\s*$/, ""), title: s.menus_hover || undefined },
    el("span", { class: "menus-label", "aria-hidden": "true" }, label),
    ...s.menus.map((m) => {
      const on = m.name === cur;
      const n = counts ? counts.get(m.name) : undefined;
      return el("button", { class: "sel" + (on ? " on" : ""), "aria-pressed": String(on), "data-menu": m.name, "data-ctl": "menu:" + m.name,
        title: m.title || s.menus_hover || undefined, onclick: () => pickMenu(m.name) },
      m.label || m.name, n ? el("span", { class: "badge", title: `rows that differ in the ${m.name} menu` }, String(n)) : null);
    }));
}

function drawTopMenus() {
  const s = state;
  if (!s) return;
  const compare = view.mode === "compare";
  const editHost = $("edit-menus"), editSep = $("edit-menus-sep");
  const cmpHost = $("cmp-menus"), cmpSep = $("cmp-menus-sep");
  const hasMenus = Array.isArray(s.menus) && s.menus.length >= 2;
  const showEdit = !compare && !!s.file && hasMenus;
  const showCmp = compare && !cmpHasMode() && hasMenus;
  if (editHost) {
    editHost.hidden = !showEdit;
    if (editSep) editSep.hidden = !showEdit;
    refill(editHost, ...(showEdit ? [menuSelector()].filter(Boolean) : []));
  }
  if (cmpHost) {
    cmpHost.hidden = !showCmp;
    if (cmpSep) cmpSep.hidden = !showCmp;
    refill(cmpHost, ...(showCmp ? [menuSelector()].filter(Boolean) : []));
  }
}

/** Whether Expert mode and individual sub-toggle `name` are active. */
function expOpt(p, name) {
  return !!(p && p.expert && p[name]);
}

function cmpHasMode() {
  return (cmp.cols || []).some((c) => c.length > 2 && !!c[2]) || !!(cmp.last && cmp.last.cross_mode);
}

const WEB_RAIL_KEY = "camset_web_rail_mode";
const WEB_GROUPS_RAIL_KEY = "camset_web_groups_rail_mode";
const parseWebRailMode = (v) => (v === "open" || v === "auto" || v === "collapsed") ? v : null;
let webRailModePref = (() => {
  try { return parseWebRailMode(localStorage.getItem(WEB_RAIL_KEY)); } catch { return null; }
})();
let webGroupsRailModePref = (() => {
  try { return parseWebRailMode(localStorage.getItem(WEB_GROUPS_RAIL_KEY)); } catch { return null; }
})();
let webRailLastInputKbd = false;
let webRailHoverIn = 0;
let webRailHoverOut = 0;
let webGroupsHoverIn = 0;
let webGroupsHoverOut = 0;
let webPriorWorkspacePane = "side";
let webPriorWorkspaceFocus = null;

function webRailEffectiveMode() {
  if (window.innerWidth <= 760) return "open";
  return webRailModePref || "auto";
}

function webGroupsEffectiveMode() {
  if (window.innerWidth <= 760) return "open";
  return webGroupsRailModePref || "auto";
}

function webRailIsCompact() {
  return webRailEffectiveMode() !== "open";
}

function webGroupsRailIsCompact() {
  return webGroupsEffectiveMode() !== "open";
}

function webHideRailPill() {
  const pill = $("rail-pill");
  if (pill) pill.hidden = true;
}

function webShowRailPill(btn, text) {
  const pill = $("rail-pill");
  if (!pill || !btn || !text) return;
  const host = btn.closest("#side, #groups");
  if (!host) return;
  const hr = host.getBoundingClientRect();
  const br = btn.getBoundingClientRect();
  pill.textContent = text;
  pill.hidden = false;
  pill.style.left = `${Math.round(hr.right + 6)}px`;
  pill.style.top = `${Math.round(br.top + br.height / 2 - pill.offsetHeight / 2)}px`;
}

function webSetRailMode(mode) {
  webRailModePref = parseWebRailMode(mode);
  try {
    if (webRailModePref) localStorage.setItem(WEB_RAIL_KEY, webRailModePref);
    else localStorage.removeItem(WEB_RAIL_KEY);
  } catch { /* ignore */ }
  clearTimeout(webRailHoverIn);
  clearTimeout(webRailHoverOut);
  const app = $("app");
  if (app) {
    app.classList.remove("rail-kbd-open", "rail-hover-open", "rail-flyout-open");
  }
  webHideRailPill();
  webRailApply();
}

function webSetGroupsMode(mode) {
  webGroupsRailModePref = parseWebRailMode(mode);
  try {
    if (webGroupsRailModePref) localStorage.setItem(WEB_GROUPS_RAIL_KEY, webGroupsRailModePref);
    else localStorage.removeItem(WEB_GROUPS_RAIL_KEY);
  } catch { /* ignore */ }
  clearTimeout(webGroupsHoverIn);
  clearTimeout(webGroupsHoverOut);
  const app = $("app");
  if (app) {
    app.classList.remove("groups-kbd-open", "groups-hover-open", "groups-flyout-open");
  }
  webHideRailPill();
  webRailApply();
}

function webRailSetKbdOpen(on) {
  const app = $("app");
  if (!app) return;
  const open = Boolean(on && webRailEffectiveMode() === "auto");
  app.classList.toggle("rail-kbd-open", open);
  if (open) app.classList.remove("groups-kbd-open");
  webRailApply();
}

function webRailSetHoverOpen(on) {
  const app = $("app");
  if (!app) return;
  const open = Boolean(on && webRailEffectiveMode() === "auto");
  app.classList.toggle("rail-hover-open", open);
  webRailApply();
}

function webGroupsSetKbdOpen(on) {
  const app = $("app");
  if (!app) return;
  const open = Boolean(on && webGroupsEffectiveMode() === "auto");
  app.classList.toggle("groups-kbd-open", open);
  if (open) {
    app.classList.remove("rail-kbd-open");
    if (webRailLastInputKbd) app.classList.remove("rail-hover-open");
  }
  webRailApply();
}

function webGroupsSetHoverOpen(on) {
  const app = $("app");
  if (!app) return;
  const open = Boolean(on && webGroupsEffectiveMode() === "auto");
  app.classList.toggle("groups-hover-open", open);
  webRailApply();
}

function webGroupsClearTemp() {
  clearTimeout(webGroupsHoverIn);
  clearTimeout(webGroupsHoverOut);
  const app = $("app");
  if (app) {
    app.classList.remove("groups-kbd-open", "groups-hover-open", "groups-flyout-open");
  }
  webRailApply();
}

let webMeasureCanvas = null;
function webMeasureWidestMiddlePx() {
  let maxW = 0;
  let sawAny = false;
  const measureText = (txt, font) => {
    const s = String(txt || "");
    if (!s) return 0;
    try {
      if (!webMeasureCanvas && typeof document.createElement === "function") {
        webMeasureCanvas = document.createElement("canvas");
      }
      const ctx2 = webMeasureCanvas && typeof webMeasureCanvas.getContext === "function"
        ? webMeasureCanvas.getContext("2d")
        : null;
      if (ctx2) {
        ctx2.font = font;
        return ctx2.measureText(s).width;
      }
    } catch {}
    return s.length * 7.6;
  };
  let font = '14px system-ui, -apple-system, sans-serif';
  try {
    const central = $("central");
    if (central && typeof getComputedStyle === "function") {
      const cs = getComputedStyle(central);
      if (cs && cs.font) font = cs.font;
    }
  } catch {}
  const sample = state && state.widest_mid_row;
  if (sample && sample.title) {
    sawAny = true;
    const depth = Number(sample.depth) || 0;
    const titleW = measureText(sample.title, font);
    const valW = sample.val ? Math.max(228, measureText(sample.val, font) + 48) : 228;
    maxW = Math.max(maxW, depth * 14 + 24 + titleW + valW);
  }
  const content = $("content");
  if (content && typeof content.querySelectorAll === "function") {
    for (const row of content.querySelectorAll(".row")) {
      const nm = row.querySelector && row.querySelector(".name");
      if (!nm || !nm.textContent) continue;
      sawAny = true;
      const depth = parseInt((row.dataset && row.dataset.depth) || "0", 10) || 0;
      const titleW = measureText(nm.textContent, font);
      maxW = Math.max(maxW, depth * 14 + 24 + titleW + 228);
    }
  }
  if (!sawAny) return null;
  return Math.round(Math.max(340, Math.min(620, maxW)));
}

function webSyncAutoDetailWidth() {
  const app = $("app");
  if (!app || !app.classList.contains("has-detail") || window.innerWidth <= 760) return;
  if (store.get("detail_w")) return;
  const sideW = webRailIsCompact() ? 52 : (parseFloat(store.get("side_w")) || 190);
  const groupsW = !app.classList.contains("has-groups") ? 0 : (webGroupsRailIsCompact() ? 42 : (parseFloat(store.get("groups_w")) || 205));
  const avail = Math.max(400, (window.innerWidth || 1280) - sideW - groupsW);
  const midTarget = webMeasureWidestMiddlePx();
  const minDet = Math.min(340, Math.max(220, avail - 220));
  const maxDet = Math.max(minDet, avail - 260);
  const rawW = midTarget !== null ? Math.max(340, Math.min(640, avail - midTarget)) : Math.max(380, Math.min(640, avail * 0.50));
  const autoW = Math.round(Math.max(minDet, Math.min(maxDet, rawW)));
  app.style.setProperty("--detail-w", `${autoW}px`);
}

function webSyncRailHeaderDom(host, isTabs, isFlyout) {
  if (!host) return;
  const head = host.querySelector(isTabs ? ".menu-head" : ".grp-head");
  if (!head) return;
  const active = document.activeElement;
  const wasCollapse = !!(active && head.contains(active) && active.classList && active.classList.contains("rail-collapse"));
  const wasPin = !!(active && head.contains(active) && active.classList && active.classList.contains("rail-pin"));
  const titleEl = head.querySelector(isTabs ? ".menu-title" : ".grp-title");
  const { lead, pin } = webRailHeaderBtns(isTabs, isFlyout);
  const left = el("span", { class: "rail-head-left" }, lead, titleEl || null);
  head.replaceChildren(...[left, pin].filter(Boolean));
  if (wasCollapse || wasPin) {
    const newCollapse = head.querySelector(".rail-collapse");
    const newPin = head.querySelector(".rail-pin");
    const target = wasCollapse ? (newCollapse || newPin) : (newPin || newCollapse);
    if (target) target.focus({ preventScroll: true });
  }
}

function webRailApply() {
  const app = $("app");
  if (!app) return;
  const tMode = webRailEffectiveMode();
  const gMode = webGroupsEffectiveMode();
  const compact = tMode !== "open";
  const gCompact = gMode !== "open";
  app.classList.toggle("rail-compact", compact);
  app.classList.toggle("groups-compact", gCompact);
  if (tMode !== "auto") {
    app.classList.remove("rail-kbd-open", "rail-hover-open");
  }
  if (gMode !== "auto") {
    app.classList.remove("groups-kbd-open", "groups-hover-open");
  }
  const hasGroups = app.classList.contains("has-groups");
  const tFlyout = tMode === "auto" && (app.classList.contains("rail-kbd-open") || app.classList.contains("rail-hover-open"));
  const gFlyout = hasGroups && gMode === "auto" && (tFlyout || app.classList.contains("groups-kbd-open") || app.classList.contains("groups-hover-open"));
  app.classList.toggle("rail-flyout-open", tFlyout);
  app.classList.toggle("groups-flyout-open", gFlyout);
  if (tFlyout || gFlyout) webHideRailPill();
  webSyncRailHeaderDom($("side"), true, tFlyout);
  webSyncRailHeaderDom($("groups"), false, gFlyout);
  webSyncAutoDetailWidth();
}

function webRailToggle() {
  webSetRailMode(webRailEffectiveMode() === "open" ? "collapsed" : "open");
}

function webGroupsRailToggle() {
  webSetGroupsMode(webGroupsEffectiveMode() === "open" ? "collapsed" : "open");
}

/** Update `#app` multi-pane classes (`has-groups`, `has-detail`) and pane visibility for the active page. */
function syncWebPaneLayout() {
  const app = $("app");
  if (!app) return;
  const nofile = app.classList.contains("nofile");
  const desktop = typeof isDesktop4Pane === "function" ? isDesktop4Pane() : (window.innerWidth || 1280) > 760;
  const pn = typeof pageName === "function" ? pageName() : view.page;
  const isEdit = !nofile && desktop && view.mode === "edit";
  const inSubTable = !!(view.sub && view.sub.kind === "table");
  const inSubOpt = !!(view.sub && view.sub.kind === "option");
  const hasGroups = isEdit && pn === "tab" && !inSubTable && !inSubOpt;
  const hasDetail = isEdit && (pn === "tab" || pn === "all" || pn === "search") && !inSubTable;
  app.classList.toggle("has-groups", hasGroups);
  app.classList.toggle("has-detail", hasDetail);
  const grpEl = $("groups"), grpSp = $("groups-split"), detEl = $("detail"), detSp = $("detail-split");
  if (grpEl) grpEl.hidden = !hasGroups;
  if (grpSp) grpSp.hidden = !hasGroups;
  if (detEl) detEl.hidden = !hasDetail;
  if (detSp) detSp.hidden = !hasDetail;
  if (!hasGroups && webPaneFocus === "groups") setWebPaneFocus("side");
  if (!hasDetail && webPaneFocus === "detail") setWebPaneFocus("central");
  webRailApply();
}

function webRailIconKind(ctl, label, menuName) {
  const c = String(ctl || "");
  if (c === "page:all" || c === "entry:all") return "sliders";
  if (c === "page:main" || c === "entry:main") return "home";
  if (c === "page:mymenu" || c === "entry:mymenu") return "star";
  if (c === "page:memories") return "memories";
  if (c === "page:edits") return "edits";
  if (c === "page:ftp") return "ftp";
  if (c === "page:unmapped" || c === "page:records") return "records";
  const icons = (state && state.tab_icons) || {};
  const movieMenus = (state && Array.isArray(state.movie_menus)) ? state.movie_menus : [];
  const movie = movieMenus.includes(String(menuName || ""));
  const tabKey = c.startsWith("tab:") ? c.slice(4) : (c.startsWith("entry:") ? c.slice(6) : String(label || "").replace(/\s+\(\d+\)\s*$/, "").trim());
  const kind = icons[tabKey] || icons[String(label || "").trim()];
  if (kind === "camera") return movie ? "camera-movie" : "camera-still";
  if (kind) return kind;
  return "records";
}

function webRailTileColors(ctl, rawColor) {
  const c = String(ctl || "");
  let hex = (rawColor && !String(rawColor).startsWith("var(")) ? String(rawColor) : "";
  if (!hex) {
    hex = (c === "page:main" || c === "entry:main") ? "#707886"
      : (c === "page:mymenu" || c === "entry:mymenu") ? "#686c76"
      : "#626c7c";
  }
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  if (!m) return [hex, hex];
  let [r, g, b] = [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)];
  const lum = 0.299 * r + 0.587 * g + 0.114 * b;
  if (lum > 124) {
    const k = 124 / lum;
    r = Math.round(r * k); g = Math.round(g * k); b = Math.round(b * k);
  }
  const activeHex = `#${[r, g, b].map((x) => x.toString(16).padStart(2, "0")).join("")}`;
  return [hex, activeHex];
}

function webRailIconNode(kind) {
  const NS = "http://www.w3.org/2000/svg";
  const s = (tag, attrs = {}) => {
    const n = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, String(v));
    return n;
  };
  const svg = s("svg", { class: "rail-svg", viewBox: "0 0 20 20", fill: "currentColor", stroke: "none", "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" });
  const cut = "var(--tile-bg, #262930)";
  if (kind === "star") {
    svg.append(s("polygon", { points: "10.0,3.35 11.91,7.72 16.66,8.19 13.09,11.35 14.11,16.01 10.0,13.60 5.89,16.01 6.91,11.35 3.34,8.19 8.09,7.72", stroke: "currentColor", "stroke-width": "0.9" }));
  } else if (kind === "home") {
    svg.append(
      s("path", { d: "M10 3.0 L2.8 9.6 H4.8 V16.25 A0.55 0.55 0 0 0 5.35 16.8 H14.65 A0.55 0.55 0 0 0 15.2 16.25 V9.6 H17.2 Z", stroke: "currentColor", "stroke-width": "0.8" }),
      s("rect", { x: "8.3", y: "11.8", width: "3.4", height: "5.2", rx: "0.4", fill: cut }),
    );
  } else if (kind === "camera-still") {
    svg.append(
      s("path", { d: "M3.2 7.2 A1.0 1.0 0 0 1 4.2 6.2 H6.7 L7.9 4.1 H12.1 L13.3 6.2 H15.8 A1.0 1.0 0 0 1 16.8 7.2 V14.8 A1.0 1.0 0 0 1 15.8 15.8 H4.2 A1.0 1.0 0 0 1 3.2 14.8 Z" }),
      s("circle", { cx: "10", cy: "11.0", r: "3.15", fill: cut }),
      s("circle", { cx: "10", cy: "11.0", r: "1.55" }),
      s("circle", { cx: "14.8", cy: "8.2", r: "0.8", fill: cut }),
    );
  } else if (kind === "camera-movie") {
    svg.append(
      s("rect", { x: "2.9", y: "5.7", width: "9.3", height: "8.6", rx: "1.0" }),
      s("polygon", { points: "12.4,8.6 17.1,5.9 17.1,14.1 12.4,11.4", stroke: "currentColor", "stroke-width": "0.8" }),
      s("circle", { cx: "6.0", cy: "8.7", r: "1.4", fill: cut }),
      s("line", { x1: "12.25", y1: "6.6", x2: "12.25", y2: "13.4", stroke: cut, "stroke-width": "0.95" }),
    );
  } else if (kind === "exposure") {
    // Eased ~60% fill so optical weight matches curved icons beside it
    svg.append(
      s("rect", { x: "4.3", y: "4.3", width: "11.4", height: "11.4", rx: "0.85", fill: cut, stroke: "currentColor", "stroke-width": "1.35" }),
      s("path", { d: "M4.3 15.5 L15.5 4.3 H5.15 A0.85 0.85 0 0 0 4.3 5.15 Z" }),
      s("line", { x1: "5.9", y1: "7.6", x2: "9.2", y2: "7.6", stroke: cut, "stroke-width": "1.35" }),
      s("line", { x1: "7.55", y1: "5.95", x2: "7.55", y2: "9.25", stroke: cut, "stroke-width": "1.35" }),
      s("line", { x1: "10.8", y1: "12.7", x2: "14.1", y2: "12.7", stroke: "currentColor", "stroke-width": "1.35" }),
    );
  } else if (kind === "focus") {
    svg.append(
      s("path", { d: "M3.4 7.7 V4.6 H6.5 M13.5 4.6 H16.6 V7.7 M3.4 12.3 V15.4 H6.5 M13.5 15.4 H16.6 V12.3", fill: "none", stroke: "currentColor", "stroke-width": "1.75" }),
      s("circle", { cx: "10", cy: "10", r: "2.55" }),
    );
  } else if (kind === "playback") {
    svg.append(
      s("polygon", { points: "7.2,5.0 15.5,10.0 7.2,15.0", stroke: "currentColor", "stroke-width": "1.4" }),
    );
  } else if (kind === "network") {
    svg.append(
      s("path", { d: "M3.7 8.2 A8.7 8.7 0 0 1 16.3 8.2 M6.1 10.7 A5.3 5.3 0 0 1 13.9 10.7", fill: "none", stroke: "currentColor", "stroke-width": "1.65" }),
      s("circle", { cx: "10", cy: "14.2", r: "1.75" }),
    );
  } else if (kind === "setup") {
    svg.append(
      s("path", { d: "M7.5 7.1 V5.3 A1.0 1.0 0 0 1 8.5 4.3 H11.5 A1.0 1.0 0 0 1 12.5 5.3 V7.1", fill: "none", stroke: "currentColor", "stroke-width": "1.55" }),
      s("rect", { x: "3.2", y: "6.9", width: "13.6", height: "8.9", rx: "0.9" }),
      s("line", { x1: "3.2", y1: "10.9", x2: "16.8", y2: "10.9", stroke: cut, "stroke-width": "1.2" }),
      s("rect", { x: "8.65", y: "9.45", width: "2.7", height: "2.9", rx: "0.4", fill: cut }),
    );
  } else if (kind === "sliders") {
    svg.append(
      s("line", { x1: "3.6", y1: "7.0", x2: "16.4", y2: "7.0", stroke: "currentColor", "stroke-width": "1.75" }),
      s("line", { x1: "3.6", y1: "13.0", x2: "16.4", y2: "13.0", stroke: "currentColor", "stroke-width": "1.75" }),
      s("circle", { cx: "7.4", cy: "7.0", r: "2.75", fill: cut }),
      s("circle", { cx: "7.4", cy: "7.0", r: "1.85" }),
      s("circle", { cx: "12.6", cy: "13.0", r: "2.75", fill: cut }),
      s("circle", { cx: "12.6", cy: "13.0", r: "1.85" }),
    );
  } else if (kind === "memories") {
    svg.append(
      s("polygon", { points: "4.9,3.6 12.0,3.6 15.1,6.7 15.1,16.3 4.9,16.3", stroke: "currentColor", "stroke-width": "0.8" }),
      s("rect", { x: "6.8", y: "5.5", width: "1.35", height: "3.1", rx: "0.35", fill: cut }),
      s("rect", { x: "9.1", y: "5.5", width: "1.35", height: "3.1", rx: "0.35", fill: cut }),
      s("rect", { x: "11.4", y: "6.4", width: "1.35", height: "2.2", rx: "0.35", fill: cut }),
    );
  } else if (kind === "edits") {
    svg.append(
      s("polygon", { points: "12.6,3.7 16.3,7.4 8.7,15.0 5.0,11.3", stroke: "currentColor", "stroke-width": "0.7" }),
      s("line", { x1: "11.1", y1: "5.2", x2: "14.8", y2: "8.9", stroke: cut, "stroke-width": "1.05" }),
      s("polygon", { points: "4.5,11.9 8.1,15.5 3.7,16.3" }),
      s("line", { x1: "10.5", y1: "16.0", x2: "16.2", y2: "16.0", stroke: "currentColor", "stroke-width": "1.45" }),
    );
  } else if (kind === "ftp") {
    svg.append(
      s("path", { d: "M3.0 5.1 A0.9 0.9 0 0 1 3.9 4.2 H8.1 L9.7 6.2 H16.1 A0.9 0.9 0 0 1 17.0 7.1 V14.9 A0.9 0.9 0 0 1 16.1 15.8 H3.9 A0.9 0.9 0 0 1 3.0 14.9 Z" }),
      s("polygon", { points: "10.0,7.5 13.1,10.8 6.9,10.8", fill: cut }),
      s("rect", { x: "9.05", y: "10.4", width: "1.9", height: "3.8", rx: "0.25", fill: cut }),
    );
  } else {
    // Tightened width (x=4.4..15.6) to balance visual weight across the rail
    for (const [y, nx] of [[4.4, 7.3], [8.6, 11.9], [12.8, 9.2]]) {
      svg.append(s("rect", { x: "4.4", y, width: "11.2", height: "2.85", rx: "0.55" }));
      svg.append(s("rect", { x: nx, y, width: "1.15", height: "2.85", fill: cut }));
    }
  }
  return el("span", { class: "ricon", "data-icon": kind, "aria-hidden": "true" }, svg);
}

let webPaneFocus = "side";

function setWebPaneFocus(which) {
  if (!["side", "groups", "central", "detail"].includes(which)) return;
  webPaneFocus = which;
  for (const id of ["side", "groups", "central", "detail"]) {
    const node = $(id);
    if (node) node.classList.toggle("pane-focused", id === which);
  }
}

function clearWebRowFocus() {
  const central = $("central");
  if (!central) return;
  for (const el of central.querySelectorAll(".kbd-focus")) el.classList.remove("kbd-focus");
}

function focusWebRow(row) {
  if (!row) return;
  const det = $("detail");
  if (det && det.contains(row)) {
    for (const n of det.querySelectorAll(".kbd-focus")) n.classList.remove("kbd-focus");
    setWebPaneFocus("detail");
    row.classList.add("kbd-focus");
    if (!row.hasAttribute("tabindex")) row.setAttribute("tabindex", "-1");
    row.focus({ preventScroll: false });
    if (row.scrollIntoView) row.scrollIntoView({ block: "nearest" });
    return;
  }
  clearWebRowFocus();
  setWebPaneFocus("central");
  row.classList.add("kbd-focus");
  if (!row.hasAttribute("tabindex")) row.setAttribute("tabindex", "-1");
  row.focus({ preventScroll: false });
  if (row.scrollIntoView) row.scrollIntoView({ block: "nearest" });
  if (view.page === "main" && row.dataset && row.dataset.caption && typeof focusTile === "function") {
    focusTile(row.dataset.caption);
  }
  if (row._customPanel && typeof isWebDetailActive === "function" && isWebDetailActive()) {
    view.selKey = null;
    view.selMdKey = row._customPanel.key;
    if (typeof drawCustomPanelDetailPane === "function") drawCustomPanelDetailPane(row._customPanel);
  } else if (row._row && typeof isWebDetailActive === "function" && isWebDetailActive()) {
    view.selMdKey = null;
    view.selKey = row._row.key;
    if (typeof drawDetailPane === "function") drawDetailPane(row._row);
  }
}

let webLastCentralTarget = null;
let webLastCentralCtx = "";

function webCentralCtxKey() {
  return `${view.mode}:${view.page}:${view.tab || ""}:${view.group || ""}`;
}

function webRememberCentralTarget(node) {
  const central = $("central");
  if (central && node && node !== central && central.contains(node)) {
    webLastCentralTarget = node;
    webLastCentralCtx = webCentralCtxKey();
  }
}

function webFocusSideCurrent(fromKbd = true) {
  webRememberCentralTarget(document.activeElement);
  setWebPaneFocus("side");
  if (fromKbd && webRailIsCompact()) webRailSetKbdOpen(true);
  const side = $("side");
  const cur = side && (side.querySelector(".mi button.on") || side.querySelector(".mi button:not(:disabled)"));
  if (cur) {
    cur.focus({ preventScroll: false });
    if (cur.scrollIntoView) cur.scrollIntoView({ block: "nearest" });
  }
}

function webFocusGroupsCurrent(fromKbd = true) {
  webRememberCentralTarget(document.activeElement);
  clearTimeout(webRailHoverIn);
  clearTimeout(webRailHoverOut);
  webRailSetKbdOpen(false);
  webRailSetHoverOpen(false);
  setWebPaneFocus("groups");
  if (fromKbd && webGroupsRailIsCompact()) webGroupsSetKbdOpen(true);
  const grp = $("groups");
  const cur = grp && (grp.querySelector(".gi button.on") || grp.querySelector(".gi button:not(:disabled)"));
  if (cur) {
    cur.focus({ preventScroll: false });
    if (cur.scrollIntoView) cur.scrollIntoView({ block: "nearest" });
  }
}

function webNodeVisibleIn(node, root) {
  if (!node || node.hidden || node.disabled) return false;
  if (node.getClientRects && node.getClientRects().length === 0) return false;
  let cur = node.parentElement;
  while (cur && cur !== root) {
    if (cur.hidden) return false;
    if (cur.tagName === "DETAILS" && !cur.open && !(node.tagName === "SUMMARY" && cur === node.parentElement)) return false;
    cur = cur.parentElement;
  }
  return true;
}

function webFocusDetailStart() {
  const det = $("detail");
  if (!det || det.hidden) return false;
  setWebPaneFocus("detail");
  const target = [...det.querySelectorAll(".dopt.on:not(:disabled)")].find((n) => webNodeVisibleIn(n, det))
    || [...det.querySelectorAll(".d-custom-panel [data-nav-stop], .dopt:not(:disabled), input:not(:disabled), select:not(:disabled), button:not(:disabled):not(.help-tab), details > summary")].find((n) => webNodeVisibleIn(n, det))
    || det;
  if (target) {
    if (target.matches && target.matches("[data-nav-stop]") && !target.hasAttribute("tabindex")) {
      target.setAttribute("tabindex", "-1");
    }
    target.focus({ preventScroll: false });
  }
  return true;
}

function webCameraTabButtons() {
  const camNames = new Set(((typeof state !== "undefined" && state && state.tab_info) || []).map((t) => t.name));
  return [...document.querySelectorAll('#side .mi button[data-ctl^="tab:"]:not(:disabled)')]
    .filter((b) => !camNames.size || camNames.has(b.getAttribute("data-ctl").slice(4)));
}

function webFocusCentralEdge(edge) {
  const grpBtn = $("groups")?.querySelector(".gi button.on");
  if (grpBtn && grpBtn.scrollIntoView) grpBtn.scrollIntoView({ block: "nearest" });
  setWebPaneFocus("central");
  const stops = webCentralStops();
  if (stops.length) {
    if (edge === "first" && $("central")) $("central").scrollTop = 0;
    const target = edge === "last" ? stops[stops.length - 1] : stops[0];
    if (target.tagName === "SUMMARY") {
      clearWebRowFocus();
      target.focus({ preventScroll: false });
      if (target.scrollIntoView) target.scrollIntoView({ block: "nearest" });
    } else {
      focusWebRow(target);
    }
    return;
  }
  webFocusCentralStart();
}

function webStepCentralGroupOrWrap(dir) {
  if (view.mode !== "edit" || view.page !== "tab" || view.sub || view.q || typeof isWeb4PaneTabActive !== "function" || !isWeb4PaneTabActive()) return false;
  const grp = $("groups");
  if (!grp || grp.hidden) return false;
  const btns = [...grp.querySelectorAll(".gi button:not(:disabled)")];
  if (!btns.length) return false;
  const gi = Math.max(0, btns.findIndex((b) => b.classList.contains("on")));
  if (gi + dir >= 0 && gi + dir < btns.length) {
    const gName = btns[gi + dir].getAttribute("data-group");
    if (gName && typeof pickWebGroup === "function") pickWebGroup(gName, false);
    else btns[gi + dir].click();
    webFocusCentralEdge(dir > 0 ? "first" : "last");
    return true;
  }
  const tabBtns = webCameraTabButtons();
  const ti = tabBtns.findIndex((b) => b.getAttribute("data-ctl") === "tab:" + view.tab);
  if (tabBtns.length >= 2 && ti >= 0) {
    const nextTi = (ti + (dir > 0 ? 1 : -1) + tabBtns.length) % tabBtns.length;
    xp.pendingGroupEdge = dir > 0 ? "first" : "last";
    xp.pendingCentralEdge = dir > 0 ? "first" : "last";
    tabBtns[nextTi].click();
    setWebPaneFocus("central");
    return true;
  }
  return false;
}

function webStepGroups(dir) {
  const grp = $("groups");
  if (!grp || grp.hidden) return false;
  const btns = [...grp.querySelectorAll(".gi button:not(:disabled)")];
  if (!btns.length) return false;
  setWebPaneFocus("groups");
  if (webGroupsRailIsCompact()) webGroupsSetKbdOpen(true);
  let i = btns.findIndex((b) => b.classList.contains("on"));
  if (i < 0) i = btns.indexOf(document.activeElement);
  const curIdx = i >= 0 ? i : 0;
  if (curIdx + dir < 0 || curIdx + dir >= btns.length) {
    const tabBtns = webCameraTabButtons();
    if (tabBtns.length >= 2 && view.page === "tab" && view.tab) {
      const ti = tabBtns.findIndex((b) => b.getAttribute("data-ctl") === "tab:" + view.tab);
      if (ti >= 0) {
        const nextTi = (ti + (dir > 0 ? 1 : -1) + tabBtns.length) % tabBtns.length;
        xp.pendingGroupEdge = dir > 0 ? "first" : "last";
        xp.pendingFocusGroups = true;
        tabBtns[nextTi].click();
        setWebPaneFocus("groups");
        return true;
      }
    }
  }
  const next = btns[Math.max(0, Math.min(btns.length - 1, curIdx + dir))];
  if (!next) return false;
  const gName = next.getAttribute("data-group");
  if (gName && typeof pickWebGroup === "function") pickWebGroup(gName, true);
  else next.click();
  setWebPaneFocus("groups");
  if (webGroupsRailIsCompact()) webGroupsSetKbdOpen(true);
  const fresh = grp.querySelector(".gi button.on") || grp.querySelector(".gi button:not(:disabled)");
  if (fresh) {
    fresh.focus({ preventScroll: false });
    if (fresh.scrollIntoView) fresh.scrollIntoView({ block: "nearest" });
  }
  return true;
}

const WEB_STOP_SEL = "details.all-tab > summary, details.grp > summary, details.hold-extra > summary, table.egrid.mm tbody tr, .grid > .row, [data-nav-stop]";

function webStopVisible(node) {
  if (!node || node.hidden || node.disabled || (node.dataset && node.dataset.gated === "1")) return false;
  if (typeof isWebDetailActive === "function" && isWebDetailActive() && node.closest && node.closest(".row > .detail")) return false;
  if (node.getClientRects && node.getClientRects().length === 0) return false;
  let cur = node.parentElement;
  while (cur && cur.id !== "central") {
    if (cur.hidden) return false;
    if (cur.tagName === "DETAILS" && !cur.open && !(node.tagName === "SUMMARY" && cur === node.parentElement)) return false;
    cur = cur.parentElement;
  }
  return true;
}

function webCentralStops() {
  const root = $("content") || $("central");
  if (!root) return [];
  const raw = [...root.querySelectorAll(WEB_STOP_SEL)];
  return raw.filter(webStopVisible);
}

function webWrapAllSettingsEdge(stops, dir) {
  if (view.mode !== "edit" || view.page !== "all" || !stops || stops.length <= 1) return false;
  const wrapStop = dir > 0 ? stops[0] : stops[stops.length - 1];
  setWebPaneFocus("central");
  if (wrapStop.tagName === "SUMMARY") {
    clearWebRowFocus();
    wrapStop.focus({ preventScroll: false });
    if (wrapStop.scrollIntoView) wrapStop.scrollIntoView({ block: "nearest" });
  } else {
    focusWebRow(wrapStop);
  }
  return true;
}

function webStepFromStop(node, dir) {
  const stops = webCentralStops();
  const idx = stops.indexOf(node);
  const nextIdx = idx < 0 ? 0 : idx + dir;
  if (nextIdx < 0 || nextIdx >= stops.length) {
    return idx >= 0 && (webWrapAllSettingsEdge(stops, dir) || webStepCentralGroupOrWrap(dir));
  }
  const next = stops[nextIdx];
  setWebPaneFocus("central");
  if (next.tagName === "SUMMARY") {
    clearWebRowFocus();
    next.focus({ preventScroll: false });
    if (next.scrollIntoView) next.scrollIntoView({ block: "nearest" });
  } else {
    focusWebRow(next);
  }
  return true;
}

function webSaveWorkspaceFocus() {
  const a = document.activeElement;
  if (a && !(a.closest && a.closest("#top, #windows")) && a !== document.body && a !== document.documentElement) {
    webPriorWorkspaceFocus = a;
  }
  if (["side", "groups", "central", "detail"].includes(webPaneFocus)) {
    webPriorWorkspacePane = webPaneFocus;
  }
}

function webRestoreWorkspaceFocus() {
  const prev = webPriorWorkspaceFocus;
  webPriorWorkspaceFocus = null;
  if (prev && document.contains(prev) && !(prev.closest && prev.closest("[hidden], [inert]")) && (!prev.getClientRects || prev.getClientRects().length > 0)) {
    const pId = ["side", "groups", "central", "detail"].find((id) => $(id)?.contains(prev));
    if (pId) setWebPaneFocus(pId);
    prev.focus({ preventScroll: false });
    return true;
  }
  const app = $("app");
  if (app && app.classList.contains("nofile")) {
    const card = app.querySelector(".welcome button.card:not(:disabled), .welcome-lower a");
    if (card) { card.focus({ preventScroll: false }); return true; }
    return false;
  }
  const pane = ["side", "groups", "central", "detail"].includes(webPaneFocus) ? webPaneFocus : webPriorWorkspacePane;
  if (pane === "side") { webFocusSideCurrent(true); return true; }
  if (pane === "groups" && app?.classList.contains("has-groups")) { webFocusGroupsCurrent(true); return true; }
  if (pane === "detail" && app?.classList.contains("has-detail")) return webFocusDetailStart();
  webFocusCentralStart();
  return true;
}

function webToolbarStops(barId) {
  const bar = $(barId);
  if (!bar || bar.hidden) return [];
  const cs = getComputedStyle(bar);
  if (cs.display === "none" || cs.visibility === "hidden") return [];
  return [...bar.querySelectorAll("button:not(:disabled), input:not(:disabled), select:not(:disabled)")].filter((node) => {
    if (node.hidden || (node.closest && node.closest("[hidden], .folded, .in-file-menu"))) return false;
    const ncs = getComputedStyle(node);
    if (ncs.display === "none" || ncs.visibility === "hidden") return false;
    return !node.getClientRects || node.getClientRects().length > 0;
  });
}

function webActiveTopBars() {
  const bars = [];
  if (webToolbarStops("bar1").length) bars.push("bar1");
  if (view.mode === "compare") {
    const cmpBar = $("bar-compare");
    if (cmpBar && !cmpBar.hidden) {
      const before = bars.length;
      if (webToolbarStops("bar-compare-files").length) bars.push("bar-compare-files");
      if (webToolbarStops("bar-compare-tools").length) bars.push("bar-compare-tools");
      if (bars.length === before && webToolbarStops("bar-compare").length) bars.push("bar-compare");
    }
  } else if (webToolbarStops("bar2").length) {
    bars.push("bar2");
  }
  return bars;
}

function webFocusToolbarBar(barId, fromWorkspace = false) {
  const stops = webToolbarStops(barId);
  if (!stops.length) return false;
  if (fromWorkspace) webSaveWorkspaceFocus();
  stops[0].focus({ preventScroll: false });
  return true;
}

function webFocusTopToolbar(preferBottom = true) {
  const bars = webActiveTopBars();
  if (!bars.length) return false;
  return webFocusToolbarBar(preferBottom ? bars[bars.length - 1] : bars[0], true);
}

function cmpSetupRows(central) {
  if (!central) return [];
  const rows = [];
  for (const row of central.querySelectorAll(".cmp-setup-row")) {
    const ctls = [...row.querySelectorAll('button:not(:disabled), input:not(:disabled), select:not(:disabled), [role="button"][tabindex="0"]')].filter((n) => {
      if (n.hidden || n.disabled) return false;
      return !n.getClientRects || n.getClientRects().length > 0;
    });
    if (ctls.length) rows.push({ row, ctls });
  }
  return rows;
}

function cmpNavRows(cmpTable) {
  if (!cmpTable) return [];
  return [...cmpTable.querySelectorAll("tbody tr")].filter((tr) => (tr.hasAttribute("data-i") || !!tr.querySelector(".cmp-fold")) && webStopVisible(tr));
}

function cmpFocusNavRow(tr, colIdx = 0) {
  if (!tr) return false;
  const foldEl = !tr.hasAttribute("data-i") ? tr.querySelector(".cmp-fold") : null;
  if (foldEl) {
    foldEl.focus({ preventScroll: false });
    if (foldEl.scrollIntoView) foldEl.scrollIntoView({ block: "nearest" });
    return true;
  }
  const cells = [...tr.querySelectorAll("td.cmp-name, td.cmp-v[data-c]")];
  const targetCell = cells[Math.min(colIdx, Math.max(0, cells.length - 1))] || tr;
  if (!targetCell.hasAttribute("tabindex")) targetCell.setAttribute("tabindex", "-1");
  if (typeof cmp !== "undefined" && tr.dataset.i !== undefined) {
    cmp.cursor = Number(tr.dataset.i);
    if (typeof cmp.last === "object" && cmp.last && typeof cmpSelectCursor === "function") cmpSelectCursor(cmp.last, cmp.cursor);
  }
  if (targetCell.dataset && targetCell.dataset.c !== undefined && typeof cmp !== "undefined") cmp.col = Number(targetCell.dataset.c);
  targetCell.focus({ preventScroll: false });
  if (targetCell.scrollIntoView) targetCell.scrollIntoView({ block: "nearest" });
  return true;
}

function cmpFocusSetupStart(central, preferLast = false) {
  const rows = cmpSetupRows(central);
  if (!rows.length) return false;
  if (!preferLast) {
    const presetRow = rows.find((r) => r.row.classList.contains("cmp-presets"));
    const pick = presetRow ? presetRow.ctls[0] : rows[0].ctls[0];
    pick.focus({ preventScroll: false });
    if (pick.scrollIntoView) pick.scrollIntoView({ block: "nearest" });
    return true;
  }
  const pick = rows[rows.length - 1].ctls[0];
  pick.focus({ preventScroll: false });
  if (pick.scrollIntoView) pick.scrollIntoView({ block: "nearest" });
  return true;
}

function memSetupRows(central) {
  if (!central) return [];
  const vis = (n) => n && !n.hidden && !n.disabled && (!n.getClientRects || n.getClientRects().length > 0);
  const groups = [
    [...central.querySelectorAll(".mem-banks button:not(:disabled)")].filter(vis),
    (() => {
      const cards = [...central.querySelectorAll(".mem-summary .mem-card.slot")].filter(vis);
      if (cards.length) return cards;
      return [...central.querySelectorAll(".mem-slot-bar button:not(:disabled)")].filter(vis);
    })(),
    [...central.querySelectorAll(".mem-summary .mem-card-actions button:not(:disabled)")].filter(vis),
    [...central.querySelectorAll(".head .fold-btns button:not(:disabled), .mem-actions input:not(:disabled), .mem-actions button:not(:disabled)")].filter(vis),
    [...central.querySelectorAll(".mem-tabs button:not(:disabled)")].filter(vis),
  ];
  return groups.filter((ctls) => ctls.length > 0);
}

function memFocusSetupStart(central, preferLast = false) {
  const rows = memSetupRows(central);
  if (!rows.length) return false;
  const band = preferLast ? rows[rows.length - 1] : rows[0];
  const pick = band[0];
  if (pick) {
    pick.focus({ preventScroll: false });
    if (pick.scrollIntoView) pick.scrollIntoView({ block: "nearest" });
    return true;
  }
  return false;
}

function webFocusCentralStart() {
  clearTimeout(webRailHoverIn);
  clearTimeout(webRailHoverOut);
  clearTimeout(webGroupsHoverIn);
  clearTimeout(webGroupsHoverOut);
  webRailSetKbdOpen(false);
  webRailSetHoverOpen(false);
  webGroupsSetKbdOpen(false);
  webGroupsSetHoverOpen(false);
  setWebPaneFocus("central");
  const central = $("central");
  if (!central) return;
  const saved = (webLastCentralCtx === webCentralCtxKey()
    && webLastCentralTarget
    && central.contains(webLastCentralTarget)
    && webNodeVisibleIn(webLastCentralTarget, central))
    ? webLastCentralTarget
    : null;
  if (view.mode === "compare") {
    if (saved && saved.closest && saved.closest(".cmp-setup-row")) {
      saved.focus({ preventScroll: false });
      if (saved.scrollIntoView) saved.scrollIntoView({ block: "nearest" });
      return;
    }
    const cmpTable = central.querySelector("table.egrid.cmp");
    const cmpRows = cmpNavRows(cmpTable);
    if (cmpRows.length) {
      const cur = cmpRows.find((tr) => tr.classList.contains("cmp-cursor") || tr.classList.contains("cursor")) || cmpRows[0];
      const colIdx = (typeof cmp !== "undefined" && typeof cmp.col === "number") ? cmp.col : 0;
      cmpFocusNavRow(cur, colIdx);
      return;
    }
    if (cmpFocusSetupStart(central, false)) return;
  }
  if (view.mode === "edit" && view.page === "memories") {
    if (saved) {
      const tr = saved.closest && saved.closest("table.egrid tbody tr");
      if (tr) {
        const allTrs = [...central.querySelectorAll("table.egrid tbody tr")];
        for (const t of allTrs) t.classList.toggle("kbd-focus", t === tr);
        if (!saved.hasAttribute("tabindex")) saved.setAttribute("tabindex", "-1");
        saved.focus({ preventScroll: false });
        if (saved.scrollIntoView) saved.scrollIntoView({ block: "nearest" });
        return;
      }
      if (memSetupRows(central).some((ctls) => ctls.includes(saved))) {
        saved.focus({ preventScroll: false });
        if (saved.scrollIntoView) saved.scrollIntoView({ block: "nearest" });
        return;
      }
    }
    const kbdTr = central.querySelector("table.egrid tbody tr.kbd-focus");
    if (kbdTr && webNodeVisibleIn(kbdTr, central)) {
      if (!kbdTr.hasAttribute("tabindex")) kbdTr.setAttribute("tabindex", "-1");
      kbdTr.focus({ preventScroll: false });
      if (kbdTr.scrollIntoView) kbdTr.scrollIntoView({ block: "nearest" });
      return;
    }
    if (memFocusSetupStart(central, false)) return;
  }
  if (view.mode === "edit" && view.page === "main") {
    if (saved && saved.closest && saved.closest(".grid > .row, .mr-recall-strip")) {
      const row = saved.closest(".grid > .row");
      if (row) focusWebRow(row);
      else {
        saved.focus({ preventScroll: false });
        if (saved.scrollIntoView) saved.scrollIntoView({ block: "nearest" });
      }
      return;
    }
    const bottomKbd = central.querySelector(".grid > .row.kbd-focus");
    if (bottomKbd && webNodeVisibleIn(bottomKbd, central)) {
      focusWebRow(bottomKbd);
      return;
    }
    const tiles = [...central.querySelectorAll(".tiles .tile")];
    if (tiles.length) {
      const cur = tiles.find((t) => t.classList.contains("focus")) || tiles[0];
      if (typeof focusTile === "function" && cur.dataset.caption) focusTile(cur.dataset.caption);
      if (!cur.hasAttribute("tabindex")) cur.setAttribute("tabindex", "-1");
      cur.focus({ preventScroll: false });
      if (cur.scrollIntoView) cur.scrollIntoView({ block: "nearest" });
      return;
    }
  }
  if (view.mode === "edit" && view.page === "edits") {
    const kbdTr = (saved && saved.closest && saved.closest("table.egrid tbody tr")) || central.querySelector("table.egrid tbody tr.kbd-focus");
    if (kbdTr && webNodeVisibleIn(kbdTr, central)) {
      const allTrs = [...central.querySelectorAll("table.egrid tbody tr")];
      for (const t of allTrs) t.classList.toggle("kbd-focus", t === kbdTr);
      if (!kbdTr.hasAttribute("tabindex")) kbdTr.setAttribute("tabindex", "-1");
      kbdTr.focus({ preventScroll: false });
      if (kbdTr.scrollIntoView) kbdTr.scrollIntoView({ block: "nearest" });
      return;
    }
  }
  const stops = webCentralStops();
  if (stops.length) {
    const first = stops.find((s) => s.classList.contains("kbd-focus"))
      || (saved && stops.find((s) => s === saved || s.contains(saved)))
      || stops[0];
    if (first.tagName === "SUMMARY") {
      clearWebRowFocus();
      first.focus({ preventScroll: false });
      if (first.scrollIntoView) first.scrollIntoView({ block: "nearest" });
    } else {
      focusWebRow(first);
    }
    return;
  }
  const fallback = central.querySelector("button:not(:disabled), select:not(:disabled), input:not(:disabled), summary, [tabindex='0']") || central;
  if (fallback) fallback.focus({ preventScroll: false });
}

function webStepSide(dir) {
  const side = $("side");
  if (!side) return false;
  const btns = [...side.querySelectorAll(".mi button:not(:disabled)")];
  if (!btns.length) return false;
  setWebPaneFocus("side");
  if (webRailIsCompact()) webRailSetKbdOpen(true);
  let i = btns.findIndex((b) => b.classList.contains("on"));
  if (i < 0) i = btns.indexOf(document.activeElement);
  // ArrowUp from the top sidebar entry moves up into the top toolbar (#bar2, or #bar1 if #bar2 is hidden).
  if (dir < 0 && i === 0) {
    return webFocusTopToolbar(true);
  }
  const nextIdx = Math.max(0, Math.min(btns.length - 1, (i >= 0 ? i : 0) + dir));
  const next = btns[nextIdx];
  if (!next) return false;
  const ctl = next.getAttribute("data-ctl");
  next.click();
  setWebPaneFocus("side");
  if (webRailIsCompact()) webRailSetKbdOpen(true);
  const fresh = (ctl && side.querySelector(`.mi button[data-ctl="${ctl.replace(/"/g, '\\"')}"]`))
    || side.querySelector(".mi button.on")
    || side.querySelector(".mi button:not(:disabled)");
  if (fresh) {
    fresh.focus({ preventScroll: false });
    if (fresh.scrollIntoView) fresh.scrollIntoView({ block: "nearest" });
  }
  return true;
}

let webMainLastTileIdx = 0;

function webPaneArrowKey(e) {
  if (!e || e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return false;
  const app = $("app");
  if (!app || app.hidden) return false;
  if (typeof dialogs !== "undefined" && dialogs.length > 0) return false;
  if (app.classList.contains("nofile")) {
    const login = $("login");
    if (login && !login.hidden) return false;
  }
  const target = e.target;
  const tag = target && target.tagName;
  if ($("mymenu") && !$("mymenu").hidden) return false;
  if ($("moremenu") && !$("moremenu").hidden) return false;
  if (typeof activeMainTilePicker !== "undefined" && activeMainTilePicker) return false;
  if (typeof activeFuncPicker !== "undefined" && activeFuncPicker) return false;
  if (typeof cmp !== "undefined" && cmp.pick) return false;
  if (typeof cmpMenuBox !== "undefined" && cmpMenuBox) return false;

  if (e.key === "F6") {
    const bars = webActiveTopBars();
    const centralF6 = $("central");
    const hasCmpSetup = !app.classList.contains("nofile") && view.mode === "compare" && cmpSetupRows(centralF6).length > 0;
    const hasMemSetup = !app.classList.contains("nofile") && view.mode === "edit" && view.page === "memories" && memSetupRows(centralF6).length > 0;
    const regions = hasCmpSetup ? [...bars, "cmp-setup"] : hasMemSetup ? [...bars, "mem-setup"] : bars;
    if (!regions.length) return false;
    const inSetup = hasCmpSetup && target && target.closest && !!target.closest(".cmp-setup-row");
    const inMemSetup = hasMemSetup && memSetupRows(centralF6).some((ctls) => ctls.includes(target));
    const inRegion = (inSetup || inMemSetup) ? regions.length - 1 : bars.findIndex((id) => $(id) && $(id).contains(target));
    const focusRegion = (regId, fromWorkspace) => {
      if (regId === "cmp-setup") {
        if (fromWorkspace) webSaveWorkspaceFocus();
        setWebPaneFocus("central");
        return cmpFocusSetupStart(centralF6, false);
      }
      if (regId === "mem-setup") {
        if (fromWorkspace) webSaveWorkspaceFocus();
        setWebPaneFocus("central");
        return memFocusSetupStart(centralF6, false);
      }
      return webFocusToolbarBar(regId, fromWorkspace);
    };
    e.preventDefault();
    if (inRegion < 0) {
      focusRegion(e.shiftKey ? regions[regions.length - 1] : regions[0], true);
    } else if (!e.shiftKey) {
      if (inRegion + 1 < regions.length) focusRegion(regions[inRegion + 1], false);
      else webRestoreWorkspaceFocus();
    } else {
      if (inRegion - 1 >= 0) focusRegion(regions[inRegion - 1], false);
      else webRestoreWorkspaceFocus();
    }
    return true;
  }

  if (target && target.closest && target.closest("#top")) {
    const bars = webActiveTopBars();
    const curBarId = bars.find((id) => $(id) && $(id).contains(target)) || null;
    if (e.key === "Escape") {
      e.preventDefault();
      if (target.blur) target.blur();
      webRestoreWorkspaceFocus();
      return true;
    }
    if (tag === "SELECT" && (e.key === "ArrowUp" || e.key === "ArrowDown" || e.key === "Home" || e.key === "End")) return false;
    if (e.key === "Home" || e.key === "End") {
      if (typeof textBox === "function" && textBox(target) && target.value && target.value.length > 0) return false;
      if (!curBarId) return false;
      const stops = webToolbarStops(curBarId);
      if (!stops.length) return false;
      e.preventDefault();
      (e.key === "Home" ? stops[0] : stops[stops.length - 1]).focus({ preventScroll: false });
      return true;
    }
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      if (typeof textBox === "function" && textBox(target) && target.value && target.value.length > 0) return false;
      if (!curBarId) return false;
      const stops = webToolbarStops(curBarId);
      if (!stops.length) return false;
      e.preventDefault();
      const idx = stops.indexOf(target);
      const nextIdx = e.key === "ArrowRight"
        ? (idx < 0 ? 0 : (idx + 1) % stops.length)
        : (idx <= 0 ? stops.length - 1 : idx - 1);
      stops[nextIdx].focus({ preventScroll: false });
      return true;
    }
    if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      if (e.key === "ArrowDown" && target && target.getAttribute && target.getAttribute("aria-haspopup") === "menu") {
        e.preventDefault();
        target.click();
        return true;
      }
      e.preventDefault();
      const bi = curBarId ? bars.indexOf(curBarId) : -1;
      if (e.key === "ArrowUp") {
        if (bi > 0) webFocusToolbarBar(bars[bi - 1], false);
        return true;
      }
      if (bi >= 0 && bi + 1 < bars.length) {
        webFocusToolbarBar(bars[bi + 1], false);
      } else {
        const centralDown = $("central");
        if (view.mode === "edit" && view.page === "memories" && webSavedPane !== "side" && centralDown) {
          if (target.blur) target.blur();
          setWebPaneFocus("central");
          if (webSavedTarget && webSavedTarget.closest && webSavedTarget.closest(".mem-banks") && centralDown.contains(webSavedTarget) && webNodeVisibleIn(webSavedTarget, centralDown)) {
            webSavedTarget.focus({ preventScroll: false });
          } else if (!memFocusSetupStart(centralDown, false)) {
            webRestoreWorkspaceFocus();
          }
        } else {
          if (target.blur) target.blur();
          webRestoreWorkspaceFocus();
        }
      }
      return true;
    }
    return false;
  }

  if (app.classList.contains("nofile")) {
    if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return false;
    const isNavArrow = e.key === "ArrowLeft" || e.key === "ArrowRight" || e.key === "ArrowDown" || e.key === "ArrowUp";
    if (!isNavArrow) return false;
    const stops = [...app.querySelectorAll(".welcome button.card:not(:disabled), .welcome-lower a")].filter((n) => !n.hidden && n.offsetParent !== null);
    if (!stops.length) return false;
    e.preventDefault();
    const cur = stops.indexOf(document.activeElement);
    const step = (e.key === "ArrowRight" || e.key === "ArrowDown") ? 1 : -1;
    const next = cur < 0 ? stops[0] : stops[(cur + step + stops.length) % stops.length];
    if (next) {
      next.focus({ preventScroll: false });
      if (next.scrollIntoView) next.scrollIntoView({ block: "nearest" });
    }
    return true;
  }
  if (target && target.closest && target.closest("#windows, .func-picker")) return false;
  if (target && target.closest) {
    const tb = target.closest("[role='toolbar']");
    if (tb) {
      if (e.key === "ArrowRight" || e.key === "Home" || e.key === "End") return false;
      if (e.key === "ArrowLeft") {
        const ctrls = [...tb.querySelectorAll('button.sel, input[type="checkbox"]')];
        const ci = ctrls.indexOf(target);
        if (ci > 0) return false;
      }
      // ArrowUp, ArrowDown, Escape, and left-edge ArrowLeft fall through to pane navigation.
    }
  }

  // Escape inside a row control returns focus to its row; Escape inside #detail closes an inline picker
  // back to the parent custom panel, or exits #detail back to the active row in #central.
  if (e.key === "Escape" && target && target.closest) {
    if (view.mode === "compare" && target.closest(".cmp-setup-row") && !(typeof textBox === "function" && textBox(target))) {
      e.preventDefault();
      const centralEsc = $("central");
      const cmpRows = cmpNavRows(centralEsc && centralEsc.querySelector("table.egrid.cmp"));
      if (cmpRows.length) cmpFocusNavRow(cmpRows[0], 0);
      else webFocusSideCurrent(true);
      return true;
    }
    const row = target.closest(WEB_STOP_SEL);
    if (row && target !== row) {
      e.preventDefault();
      focusWebRow(row);
      return true;
    }
    const detEsc = $("detail");
    if (detEsc && !detEsc.hidden && detEsc.contains(target)) {
      const closeBtn = detEsc.querySelector('button[aria-label="Close options"]:not(:disabled)');
      if (closeBtn) {
        e.preventDefault();
        closeBtn.click();
        webFocusDetailStart();
        return true;
      }
      e.preventDefault();
      const centralEsc = $("central");
      const kbdRow = centralEsc && centralEsc.querySelector(".row.kbd-focus");
      const curRow = (kbdRow && ((!view.selKey && !view.selMdKey) || kbdRow.dataset.key === view.selKey || kbdRow.dataset.mdKey === view.selMdKey) ? kbdRow : null)
        || (view.selMdKey && centralEsc && [...centralEsc.querySelectorAll(".grid > .row.custom-md-row")].find((n) => n.dataset.mdKey === view.selMdKey))
        || (view.selKey && centralEsc && centralEsc.querySelector(`.grid > .row[data-key="${CSS.escape(view.selKey)}"]`))
        || kbdRow;
      if (curRow) focusWebRow(curRow);
      else webFocusCentralStart();
      return true;
    }
    return false;
  }

  const isArrow = e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "ArrowLeft" || e.key === "ArrowRight";
  const isStep = e.key === "-" || e.key === "[" || e.key === "+" || e.key === "=" || e.key === "]";
  if (!isArrow && !isStep && e.key !== "Enter" && e.key !== " ") return false;
  const side = $("side");
  const grp = $("groups");
  const central = $("central");
  const det = $("detail");
  const inSide = !!(target && side && side.contains(target));
  const inGroups = !!(target && grp && !grp.hidden && grp.contains(target));
  const inCentral = !!(target && central && central.contains(target));
  const inDetail = !!(target && det && !det.hidden && det.contains(target));
  // Horizontal arrow navigation across enabled orientation selects inside #detail, or ArrowLeft back to #central.
  if (inDetail && tag === "SELECT" && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
    const orientTr = target.closest && target.closest("table.af-orient-table tr");
    if (orientTr) {
      const rowSels = [...orientTr.querySelectorAll("select:not(:disabled)")];
      const si = rowSels.indexOf(target);
      if (e.key === "ArrowRight" && si >= 0 && si + 1 < rowSels.length) {
        e.preventDefault();
        rowSels[si + 1].focus({ preventScroll: false });
        return true;
      }
      if (e.key === "ArrowLeft" && si > 0) {
        e.preventDefault();
        rowSels[si - 1].focus({ preventScroll: false });
        return true;
      }
    }
  }
  // Horizontal arrow navigation across inline enabled controls inside a custom [data-nav-stop] row (central or detail).
  const isTextLike = tag === "INPUT" && (target.type === "text" || target.type === "search" || target.type === "password");
  const atLeftEdge = !isTextLike || target.selectionStart === 0;
  const atRightEdge = !isTextLike || target.selectionEnd === target.value.length;
  const canStepRowH = tag === "SELECT" || tag === "BUTTON" || (tag === "INPUT" && ((e.key === "ArrowLeft" && atLeftEdge) || (e.key === "ArrowRight" && atRightEdge)));
  if ((inCentral || inDetail) && (e.key === "ArrowLeft" || e.key === "ArrowRight") && canStepRowH) {
    const navStop = target.closest && target.closest("[data-nav-stop]");
    if (navStop && target !== navStop) {
      const ctls = [...navStop.querySelectorAll("select:not(:disabled), input:not(:disabled), button:not(:disabled), a[href]")].filter((c) => !c.closest("details:not([open])") && (!c.getClientRects || c.getClientRects().length > 0));
      const ci = ctls.indexOf(target);
      if (ci >= 0) {
        if (e.key === "ArrowRight" && ci + 1 < ctls.length) {
          e.preventDefault();
          ctls[ci + 1].focus({ preventScroll: false });
          return true;
        }
        if (e.key === "ArrowLeft") {
          e.preventDefault();
          if (ci > 0) ctls[ci - 1].focus({ preventScroll: false });
          else focusWebRow(navStop);
          return true;
        }
      }
    }
  }
  // Escape ArrowLeft from controls inside #detail back to the active row in #central (keep ArrowUp/Down native on <select>/<input type="number">).
  if (e.key === "ArrowLeft" && inDetail && (tag === "SELECT" || (tag === "INPUT" && (target.type !== "text" && target.type !== "search" && target.type !== "password" || target.selectionStart === 0)))) {
    e.preventDefault();
    const kbdRow = central && central.querySelector(".row.kbd-focus");
    const curRow = (kbdRow && ((!view.selKey && !view.selMdKey) || kbdRow.dataset.key === view.selKey || kbdRow.dataset.mdKey === view.selMdKey) ? kbdRow : null)
      || (view.selMdKey && central && [...central.querySelectorAll(".grid > .row.custom-md-row")].find((n) => n.dataset.mdKey === view.selMdKey))
      || (view.selKey && central && central.querySelector(`.grid > .row[data-key="${CSS.escape(view.selKey)}"]`))
      || kbdRow;
    if (curRow) focusWebRow(curRow);
    else webFocusCentralStart();
    return true;
  }
  if (typeof textBox === "function" && textBox(target)) return false;
  if (tag === "SELECT" || tag === "TEXTAREA") return false;
  if (tag === "INPUT" && (e.key === "ArrowLeft" || e.key === "ArrowRight" || e.key === "Enter" || e.key === " ")) return false;

  const activePane = inSide ? "side" : inGroups ? "groups" : inDetail ? "detail" : inCentral ? "central" : webPaneFocus;

  if (activePane === "side") {
    const inMenus = !!(target && target.closest && target.closest("#side .menus"));
    if (inMenus && !target.classList.contains("rail-pin")) {
      const mBtns = [...side.querySelectorAll(".menus button:not(:disabled):not(.rail-pin)")];
      if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
        e.preventDefault();
        if (mBtns.length) {
          let mi = mBtns.indexOf(target);
          if (mi < 0) mi = mBtns.findIndex((b) => b.classList.contains("on"));
          const nextM = mBtns[Math.max(0, Math.min(mBtns.length - 1, (mi >= 0 ? mi : 0) + (e.key === "ArrowRight" ? 1 : -1)))];
          if (nextM) {
            nextM.click();
            setWebPaneFocus("side");
            if (webRailIsCompact()) webRailSetKbdOpen(true);
            const activeM = side.querySelector(".menus button.on:not(:disabled):not(.rail-pin)") || nextM;
            if (activeM) activeM.focus({ preventScroll: false });
          }
        }
        return true;
      }
      if (e.key === "ArrowDown") {
        e.preventDefault();
        const firstEntry = side.querySelector(".mi button:not(:disabled)");
        if (firstEntry) {
          firstEntry.focus({ preventScroll: false });
          if (firstEntry.scrollIntoView) firstEntry.scrollIntoView({ block: "nearest" });
        }
        return true;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        return true;
      }
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      return webStepSide(e.key === "ArrowDown" ? 1 : -1);
    }
    if (e.key === "ArrowRight") {
      e.preventDefault();
      if (app.classList.contains("has-groups") && grp && !grp.hidden) webFocusGroupsCurrent(true);
      else webFocusCentralStart();
      return true;
    }
    return false;
  }

  if (activePane === "groups") {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      return webStepGroups(e.key === "ArrowDown" ? 1 : -1);
    }
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      webGroupsSetKbdOpen(false);
      webFocusSideCurrent(true);
      return true;
    }
    if (e.key === "ArrowRight" || e.key === "Enter") {
      e.preventDefault();
      webFocusCentralStart();
      return true;
    }
    return false;
  }

  if (activePane === "detail") {
    if ((e.key === "Enter" || e.key === " ") && target && target.matches && target.matches("[data-nav-stop]") && tag !== "BUTTON" && tag !== "SUMMARY") {
      const chk = target.querySelector('input[type="checkbox"]:not(:disabled)');
      if (chk) { e.preventDefault(); chk.click(); return true; }
      const sel = target.querySelector("select:not(:disabled)");
      if (sel) { e.preventDefault(); sel.focus({ preventScroll: false }); return true; }
      const btn = target.querySelector("button:not(:disabled), a[href]");
      if (btn) { e.preventDefault(); btn.click(); return true; }
      const inp = target.querySelector("input:not(:disabled)");
      if (inp) { e.preventDefault(); inp.focus({ preventScroll: false }); return true; }
    }
    if (e.key === "ArrowRight" && target && target.matches && target.matches("[data-nav-stop]") && tag !== "BUTTON") {
      const ctl = target.querySelector("select:not(:disabled), input:not(:disabled), button:not(:disabled), a[href]");
      if (ctl && ctl !== target) {
        e.preventDefault();
        ctl.focus({ preventScroll: false });
        return true;
      }
    }
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      const kbdRow = central && central.querySelector(".row.kbd-focus");
      const curRow = (kbdRow && ((!view.selKey && !view.selMdKey) || kbdRow.dataset.key === view.selKey || kbdRow.dataset.mdKey === view.selMdKey) ? kbdRow : null)
        || (view.selMdKey && central && [...central.querySelectorAll(".grid > .row.custom-md-row")].find((n) => n.dataset.mdKey === view.selMdKey))
        || (view.selKey && central && central.querySelector(`.grid > .row[data-key="${CSS.escape(view.selKey)}"]`))
        || kbdRow;
      if (curRow) focusWebRow(curRow);
      else webFocusCentralStart();
      return true;
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const rawStops = det ? [...det.querySelectorAll(".dopt:not(:disabled), details.af-orient > summary, .af-orient-wrap button:not(:disabled), .af-orient-wrap select:not(:disabled), .d-custom-panel [data-nav-stop], .d-custom-panel select:not(:disabled), .d-custom-panel input:not(:disabled), .d-custom-panel button:not(:disabled), .d-sec details > summary, .d-sec select:not(:disabled), .d-sec input:not(:disabled), .d-sec button:not(:disabled), button:not(:disabled):not(.help-tab):not(.help-fold), a[href]")].filter((n) => webNodeVisibleIn(n, det) && !n.classList.contains("help-tab") && !n.classList.contains("help-fold")) : [];
      const seenStops = new Set();
      const stops = rawStops.filter((n) => {
        if (seenStops.has(n)) return false;
        if (!n.matches("[data-nav-stop]")) {
          const owner = n.closest && n.closest(".d-custom-panel [data-nav-stop]");
          if (owner && owner !== n) return false;
        }
        const tb = n.closest && n.closest("[role='toolbar']");
        if (tb) {
          const activeTb = tb.querySelector('button.sel[tabindex="0"], input[type="checkbox"][tabindex="0"]') || tb.querySelector('button.sel, input[type="checkbox"]');
          if (activeTb && n !== activeTb) return false;
        }
        seenStops.add(n);
        return true;
      });
      if (stops.length) {
        e.preventDefault();
        let oi = stops.indexOf(target);
        if (oi < 0) oi = stops.findIndex((b) => b.classList.contains("on") || b.classList.contains("kbd-focus"));
        const nextIdx = oi < 0
          ? 0
          : Math.max(0, Math.min(stops.length - 1, oi + (e.key === "ArrowDown" ? 1 : -1)));
        const nextStop = stops[nextIdx];
        if (nextStop) {
          if (nextStop.matches("[data-nav-stop]")) focusWebRow(nextStop);
          else {
            nextStop.focus({ preventScroll: false });
            if (nextStop.scrollIntoView) nextStop.scrollIntoView({ block: "nearest" });
          }
        }
        return true;
      }
    }
    return false;
  }

  // Active pane is #central
  if (view.mode === "compare") {
    const cmpTable = central && central.querySelector("table.egrid.cmp");
    const cmpRows = cmpNavRows(cmpTable);
    const setupRows = cmpSetupRows(central);
    const inSetup = target && target.closest ? target.closest(".cmp-setup-row") : null;
    if (inSetup && setupRows.length && isArrow) {
      const ri = setupRows.findIndex((r) => r.row === inSetup);
      if (ri >= 0) {
        const ctls = setupRows[ri].ctls;
        const ci = Math.max(0, ctls.indexOf(target));
        if (e.key === "ArrowRight") {
          e.preventDefault();
          const next = ctls[Math.min(ctls.length - 1, ci + 1)];
          if (next) { next.focus({ preventScroll: false }); if (next.scrollIntoView) next.scrollIntoView({ block: "nearest" }); }
          return true;
        }
        if (e.key === "ArrowLeft") {
          e.preventDefault();
          if (ci <= 0) webFocusSideCurrent(true);
          else { const prev = ctls[ci - 1]; prev.focus({ preventScroll: false }); if (prev.scrollIntoView) prev.scrollIntoView({ block: "nearest" }); }
          return true;
        }
        if (e.key === "ArrowDown") {
          e.preventDefault();
          if (ri + 1 < setupRows.length) {
            const nc = setupRows[ri + 1].ctls;
            const pick = nc[Math.min(ci, nc.length - 1)];
            pick.focus({ preventScroll: false });
            if (pick.scrollIntoView) pick.scrollIntoView({ block: "nearest" });
          } else if (cmpRows.length) {
            cmpFocusNavRow(cmpRows[0], 0);
          }
          return true;
        }
        if (e.key === "ArrowUp") {
          e.preventDefault();
          if (ri > 0) {
            const pc = setupRows[ri - 1].ctls;
            const pick = pc[Math.min(ci, pc.length - 1)];
            pick.focus({ preventScroll: false });
            if (pick.scrollIntoView) pick.scrollIntoView({ block: "nearest" });
          } else {
            webFocusTopToolbar(true);
          }
          return true;
        }
      }
    }
    if (cmpRows.length && (isArrow || e.key === "Enter" || e.key === " ")) {
      const curTr = (target && target.closest && target.closest("tbody tr")) || cmpRows.find((tr) => tr.classList.contains("cmp-cursor") || tr.classList.contains("cursor")) || cmpRows[0];
      const rIdx = Math.max(0, cmpRows.indexOf(curTr));
      const foldEl = !curTr.hasAttribute("data-i") ? curTr.querySelector(".cmp-fold") : null;
      const rowCells = (tr) => [...tr.querySelectorAll("td.cmp-name, td.cmp-v[data-c]")];
      const cells = foldEl ? [] : rowCells(curTr);
      const curTd = target && target.closest && target.closest("td.cmp-name, td.cmp-v[data-c]");
      const cIdx = Math.max(0, curTd ? cells.indexOf(curTd) : 0);
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        if (e.key === "ArrowUp" && rIdx === 0 && setupRows.length) {
          cmpFocusSetupStart(central, true);
          return true;
        }
        const nextTr = cmpRows[Math.max(0, Math.min(cmpRows.length - 1, rIdx + (e.key === "ArrowDown" ? 1 : -1)))];
        cmpFocusNavRow(nextTr, cIdx);
        return true;
      }
      if (e.key === "ArrowRight") {
        e.preventDefault();
        if (foldEl) {
          if (typeof cmp !== "undefined" && cmp.folded && cmp.folded.has(foldEl.dataset.fold)) {
            foldEl.click();
          } else if (rIdx + 1 < cmpRows.length) {
            cmpFocusNavRow(cmpRows[rIdx + 1], 0);
          }
          return true;
        }
        const nextCell = cells[Math.min(cells.length - 1, cIdx + 1)];
        if (nextCell) {
          if (!nextCell.hasAttribute("tabindex")) nextCell.setAttribute("tabindex", "-1");
          if (nextCell.dataset && nextCell.dataset.c !== undefined && typeof cmp !== "undefined") cmp.col = Number(nextCell.dataset.c);
          nextCell.focus({ preventScroll: false });
        }
        return true;
      }
      if (e.key === "ArrowLeft") {
        e.preventDefault();
        if (foldEl) {
          const isTree = !!(state && state.prefs && state.prefs.fold_arrow_mode === "tree");
          if (isTree && typeof cmp !== "undefined" && cmp.folded && !cmp.folded.has(foldEl.dataset.fold)) {
            foldEl.click();
          } else {
            webFocusSideCurrent(true);
          }
          return true;
        }
        if (cIdx <= 0) { webFocusSideCurrent(true); return true; }
        const prevCell = cells[cIdx - 1];
        if (prevCell) {
          if (!prevCell.hasAttribute("tabindex")) prevCell.setAttribute("tabindex", "-1");
          if (prevCell.dataset && prevCell.dataset.c !== undefined && typeof cmp !== "undefined") cmp.col = Number(prevCell.dataset.c);
          prevCell.focus({ preventScroll: false });
        }
        return true;
      }
      if ((e.key === "Enter" || e.key === " ") && !foldEl && curTd && target === curTd) {
        if (curTd.classList.contains("take")) { e.preventDefault(); curTd.click(); return true; }
        const foldBtn = curTr.querySelector("[data-fold]");
        if (foldBtn) { e.preventDefault(); foldBtn.click(); return true; }
      }
    }
    if (e.key === "ArrowLeft" && (!target || target === central || target === document.body)) {
      e.preventDefault();
      webFocusSideCurrent(true);
      return true;
    }
    if (e.key === "ArrowUp" && !cmpRows.length && setupRows.length && (!target || target === central || target === document.body)) {
      e.preventDefault();
      cmpFocusSetupStart(central, true);
      return true;
    }
    return false;
  }

  // Memories setup bands (Shooting Mode banks, M1–M3 slot cards, actions, filters, categories) and table 2D nav
  if (view.page === "memories") {
    const mRows = memSetupRows(central);
    const trs = central ? [...central.querySelectorAll("table.egrid tbody tr")].filter(webStopVisible) : [];
    const ri = mRows.findIndex((ctls) => ctls.includes(target));
    if (ri >= 0 && (isArrow || e.key === "Home" || e.key === "End")) {
      const ctls = mRows[ri];
      const ci = Math.max(0, ctls.indexOf(target));
      if (e.key === "ArrowRight") {
        e.preventDefault();
        const next = ctls[Math.min(ctls.length - 1, ci + 1)];
        if (next) { next.focus({ preventScroll: false }); if (next.scrollIntoView) next.scrollIntoView({ block: "nearest" }); }
        return true;
      }
      if (e.key === "ArrowLeft") {
        e.preventDefault();
        if (ci <= 0) webFocusSideCurrent(true);
        else { const prev = ctls[ci - 1]; prev.focus({ preventScroll: false }); if (prev.scrollIntoView) prev.scrollIntoView({ block: "nearest" }); }
        return true;
      }
      if (e.key === "Home") {
        e.preventDefault();
        ctls[0].focus({ preventScroll: false });
        if (ctls[0].scrollIntoView) ctls[0].scrollIntoView({ block: "nearest" });
        return true;
      }
      if (e.key === "End") {
        e.preventDefault();
        ctls[ctls.length - 1].focus({ preventScroll: false });
        if (ctls[ctls.length - 1].scrollIntoView) ctls[ctls.length - 1].scrollIntoView({ block: "nearest" });
        return true;
      }
      if (e.key === "ArrowDown") {
        e.preventDefault();
        if (ri + 1 < mRows.length) {
          const nc = mRows[ri + 1];
          const pick = nc[Math.min(ci, nc.length - 1)];
          pick.focus({ preventScroll: false });
          if (pick.scrollIntoView) pick.scrollIntoView({ block: "nearest" });
        } else if (trs.length) {
          for (const t of trs) t.classList.toggle("kbd-focus", t === trs[0]);
          if (!trs[0].hasAttribute("tabindex")) trs[0].setAttribute("tabindex", "-1");
          trs[0].focus({ preventScroll: false });
          if (trs[0].scrollIntoView) trs[0].scrollIntoView({ block: "nearest" });
        }
        return true;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        if (ri > 0) {
          const pc = mRows[ri - 1];
          const pick = pc[Math.min(ci, pc.length - 1)];
          pick.focus({ preventScroll: false });
          if (pick.scrollIntoView) pick.scrollIntoView({ block: "nearest" });
        } else {
          webFocusTopToolbar(true);
        }
        return true;
      }
    }
    if (trs.length) {
      const curTr = (target && target.closest && target.closest("table.egrid tbody tr")) || trs.find((t) => t.classList.contains("kbd-focus")) || null;
      const ti = curTr ? trs.indexOf(curTr) : -1;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        if (e.key === "ArrowUp" && ti === 0 && mRows.length) {
          memFocusSetupStart(central, true);
          return true;
        }
        const nextTr = trs[ti < 0 ? 0 : Math.max(0, Math.min(trs.length - 1, ti + (e.key === "ArrowDown" ? 1 : -1)))];
        for (const t of trs) t.classList.toggle("kbd-focus", t === nextTr);
        if (!nextTr.hasAttribute("tabindex")) nextTr.setAttribute("tabindex", "-1");
        nextTr.focus({ preventScroll: false });
        if (nextTr.scrollIntoView) nextTr.scrollIntoView({ block: "nearest" });
        return true;
      }
      if (curTr && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
        const cellCtls = [...curTr.querySelectorAll(".cmp-link, .mem-fold, button:not(:disabled), a[href], td.take")].filter(webStopVisible);
        const ci = cellCtls.indexOf(target);
        if (e.key === "ArrowRight") {
          e.preventDefault();
          const pick = cellCtls[ci < 0 ? 0 : Math.min(cellCtls.length - 1, ci + 1)];
          if (pick) {
            if (!pick.hasAttribute("tabindex")) pick.setAttribute("tabindex", "-1");
            pick.focus({ preventScroll: false });
          }
          return true;
        }
        e.preventDefault();
        if (ci <= 0) webFocusSideCurrent(true);
        else {
          const prev = cellCtls[ci - 1];
          if (!prev.hasAttribute("tabindex")) prev.setAttribute("tabindex", "-1");
          prev.focus({ preventScroll: false });
        }
        return true;
      }
      if ((e.key === "Enter" || e.key === " ") && curTr && target === curTr) {
        const link = curTr.querySelector(".mem-fold, .cmp-link, a, button:not(:disabled)");
        if (link) { e.preventDefault(); link.click(); return true; }
      }
    } else if (e.key === "ArrowUp" && mRows.length && (!target || target === central || target === document.body)) {
      e.preventDefault();
      memFocusSetupStart(central, true);
      return true;
    }
  }
  // All edits table: ArrowUp/ArrowDown + Enter to open the setting link
  if (view.page === "edits" && (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter")) {
    const trs = central ? [...central.querySelectorAll("table.egrid tbody tr")].filter(webStopVisible) : [];
    if (trs.length) {
      const curTr = (target && target.closest && target.closest("table.egrid tbody tr")) || trs.find((t) => t.classList.contains("kbd-focus")) || null;
      const ti = curTr ? trs.indexOf(curTr) : -1;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const nextTr = trs[ti < 0 ? 0 : Math.max(0, Math.min(trs.length - 1, ti + (e.key === "ArrowDown" ? 1 : -1)))];
        for (const t of trs) t.classList.toggle("kbd-focus", t === nextTr);
        if (!nextTr.hasAttribute("tabindex")) nextTr.setAttribute("tabindex", "-1");
        nextTr.focus({ preventScroll: false });
        if (nextTr.scrollIntoView) nextTr.scrollIntoView({ block: "nearest" });
        return true;
      }
      if (e.key === "Enter" && curTr && target === curTr) {
        const link = curTr.querySelector("a, button:not(:disabled)");
        if (link) { e.preventDefault(); link.click(); return true; }
      }
    }
  }

  // Main page: 4-column tile grid (3 columns on <= 899px, 2 columns on <= 699px) with col_span and Main1/Main2 sub-pages
  if (view.page === "main") {
    const tiles = central ? [...central.querySelectorAll(".tiles .tile")] : [];
    const tileEl = target && target.closest && target.closest(".tiles .tile");
    const inBottomGrid = !!(target && target.closest && target.closest(".grid > .row, .mr-recall-strip"));
    const hasBottomKbd = !tileEl && !!(central && central.querySelector(".grid > .row.kbd-focus"));
    if (tiles.length && !inBottomGrid && !hasBottomKbd && (tileEl || !inCentral || target === central)) {
      const cols = window.innerWidth <= 760 ? 2 : window.innerWidth <= 899 ? 3 : 4;
      let idx = tiles.findIndex((t) => t.classList.contains("focus"));
      if (idx < 0) idx = 0;
      if (isStep) {
        const tObj = tiles[idx]._tile;
        if (tObj && tObj.edit && typeof stepWebSettingBy === "function") {
          e.preventDefault();
          stepWebSettingBy(tObj.edit, (e.key === "-" || e.key === "[") ? -1 : 1);
          return true;
        }
        return false;
      }
      if (e.key === "Enter" || e.key === " ") {
        if (tileEl && tag !== "BUTTON" && tag !== "SELECT" && tag !== "INPUT") {
          const tObj = tiles[idx]._tile;
          if (tObj && ((tObj.edit && (tObj.edit.kind === "choice" || (typeof rangeOptions === "function" && rangeOptions(tObj.edit)))) || tObj.dial_popover) && typeof openMainTilePicker === "function") {
            e.preventDefault();
            openMainTilePicker(tiles[idx], tObj);
            return true;
          }
          const numInp = tiles[idx].querySelector(".tile-num input:not(:disabled)");
          if (numInp) {
            e.preventDefault();
            numInp.focus();
            if (numInp.select) numInp.select();
            return true;
          }
          const cap = tiles[idx].dataset.caption;
          const allStops = webCentralStops();
          const matchRow = allStops.find((r) => r.dataset && r.dataset.caption === cap) || allStops[0];
          if (matchRow) {
            e.preventDefault();
            webMainLastTileIdx = idx;
            focusWebRow(matchRow);
            return true;
          }
        }
        return false;
      }
      if (!isArrow) return false;
      e.preventDefault();
      // Compute 2D layout slots honoring col_span and page breaks (matches Desktop layout_main_tiles)
      const slots = [];
      let vRow = 0, col = 0, curPage = null;
      for (let i = 0; i < tiles.length; i++) {
        const p = tiles[i].dataset.page || "";
        const span = Math.max(1, Math.min(cols, Number(tiles[i].dataset.span) || 1));
        if (curPage !== null && p !== curPage) {
          if (col > 0) vRow += 1;
          col = 0;
        }
        curPage = p;
        if (col > 0 && col + span > cols) {
          vRow += 1;
          col = 0;
        }
        slots.push({ i, row: vRow, c0: col, c1: col + span });
        col += span;
        if (col >= cols) { vRow += 1; col = 0; }
      }
      const cur = slots[idx];
      if (e.key === "ArrowLeft") {
        if (cur.c0 === 0) { webFocusSideCurrent(true); return true; }
        idx -= 1;
      } else if (e.key === "ArrowRight") {
        idx = Math.min(tiles.length - 1, idx + 1);
      } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        const maxRow = slots[slots.length - 1].row;
        if (e.key === "ArrowDown" && cur.row >= maxRow) {
          const stops = webCentralStops();
          if (stops.length) {
            webMainLastTileIdx = idx;
            focusWebRow(stops[0]);
            if (stops[0].dataset.caption && typeof focusTile === "function") focusTile(stops[0].dataset.caption);
            return true;
          }
        }
        const targetRow = e.key === "ArrowDown" ? cur.row + 1 : cur.row - 1;
        if (e.key === "ArrowUp" && targetRow < 0) {
          return webFocusTopToolbar(true);
        }
        if (targetRow >= 0 && targetRow <= maxRow) {
          const curMid2 = cur.c0 + cur.c1;
          let best = null;
          for (const s of slots) {
            if (s.row !== targetRow) continue;
            const ov = Math.max(0, Math.min(s.c1, cur.c1) - Math.max(s.c0, cur.c0));
            const dist = Math.abs((s.c0 + s.c1) - curMid2);
            if (!best || ov > best.ov || (ov === best.ov && (dist < best.dist || (dist === best.dist && s.c0 < best.s.c0)))) {
              best = { s, ov, dist };
            }
          }
          if (best) idx = best.s.i;
        }
      }
      const next = tiles[idx];
      if (next) {
        setWebPaneFocus("central");
        if (typeof focusTile === "function" && next.dataset.caption) focusTile(next.dataset.caption);
        if (!next.hasAttribute("tabindex")) next.setAttribute("tabindex", "-1");
        next.focus({ preventScroll: false });
        if (next.scrollIntoView) next.scrollIntoView({ block: "nearest" });
      }
      return true;
    }
  }

  // Tabs, All settings, Search, My Menu, Sub-views: unified visible stops (summaries, My Menu rows, setting rows)
  const stops = webCentralStops();
  if (!stops.length) {
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && webStepCentralGroupOrWrap(e.key === "ArrowDown" ? 1 : -1)) {
      e.preventDefault();
      return true;
    }
    if (e.key === "ArrowLeft") { e.preventDefault(); webFocusSideCurrent(true); return true; }
    return false;
  }
  const curStop = (target && target.closest && target.closest(WEB_STOP_SEL))
    || stops.find((s) => s.classList.contains("kbd-focus"))
    || null;
  const curIdx = curStop ? stops.indexOf(curStop) : -1;

  if (isStep) {
    if (view.page === "main" && curStop && curStop.classList.contains("row") && curStop._row && curStop._row.editable && typeof stepWebSettingBy === "function") {
      e.preventDefault();
      stepWebSettingBy(curStop._row, (e.key === "-" || e.key === "[") ? -1 : 1);
      return true;
    }
    return false;
  }

  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    if (view.page === "main" && e.key === "ArrowUp" && curIdx <= 0) {
      const tiles = central ? [...central.querySelectorAll(".tiles .tile")] : [];
      if (tiles.length) {
        clearWebRowFocus();
        const backTile = tiles[webMainLastTileIdx] || tiles[tiles.length - 1];
        if (typeof focusTile === "function" && backTile.dataset.caption) focusTile(backTile.dataset.caption);
        if (!backTile.hasAttribute("tabindex")) backTile.setAttribute("tabindex", "-1");
        backTile.focus({ preventScroll: false });
        if (backTile.scrollIntoView) backTile.scrollIntoView({ block: "nearest" });
        return true;
      }
    }
    const dir = e.key === "ArrowDown" ? 1 : -1;
    if (curIdx >= 0 && (curIdx + dir < 0 || curIdx + dir >= stops.length)
      && (webWrapAllSettingsEdge(stops, dir) || webStepCentralGroupOrWrap(dir))) {
      return true;
    }
    const nextIdx = curIdx < 0
      ? 0
      : Math.max(0, Math.min(stops.length - 1, curIdx + dir));
    const next = stops[nextIdx];
    if (next) {
      setWebPaneFocus("central");
      if (next.tagName === "SUMMARY") {
        clearWebRowFocus();
        next.focus({ preventScroll: false });
        if (next.scrollIntoView) next.scrollIntoView({ block: "nearest" });
      } else {
        focusWebRow(next);
      }
    }
    return true;
  }

  if (e.key === "ArrowRight") {
    if (!curStop) return false;
    if (curStop.tagName === "SUMMARY") {
      e.preventDefault();
      const det = curStop.parentElement;
      if (det && det.tagName === "DETAILS") {
        if (!det.open) det.open = true;
        if (typeof det._fill === "function") det._fill();
        const freshStops = webCentralStops();
        const at = freshStops.indexOf(curStop);
        const inside = at >= 0 ? freshStops[at + 1] : null;
        if (inside && det.contains(inside)) {
          if (inside.tagName === "SUMMARY") { clearWebRowFocus(); inside.focus({ preventScroll: false }); }
          else focusWebRow(inside);
        }
      }
      return true;
    }
    if (curStop.classList.contains("row")) {
      if ((curStop.classList.contains("rowhead") || curStop.classList.contains("rowownfold")) && curStop._setFolded && curStop.classList.contains("folded")) {
        e.preventDefault();
        curStop._setFolded(false);
        return true;
      }
      if (app.classList.contains("has-detail") && det && !det.hidden) {
        e.preventDefault();
        if (curStop._customPanel && typeof selectWebCustomPanelRow === "function") selectWebCustomPanelRow(curStop, curStop._customPanel);
        else if (curStop._row && typeof selectWebDetailRow === "function") selectWebDetailRow(curStop, curStop._row);
        webFocusDetailStart();
        return true;
      }
      const ctls = [...curStop.querySelectorAll(".ctl select:not(:disabled), .ctl input:not(:disabled), .ctl button:not(:disabled), .more button:not(:disabled), .name button:not(:disabled), .name a[href]")];
      const atCtl = ctls.indexOf(target);
      const nextCtl = atCtl >= 0 ? ctls[atCtl + 1] : ctls[0];
      if (nextCtl && nextCtl !== target) {
        e.preventDefault();
        nextCtl.focus({ preventScroll: false });
        return true;
      }
    } else if (curStop.tagName === "TR") {
      const ctl = curStop.querySelector("td.mm-item a, td.mm-do button:not(:disabled), select:not(:disabled), input:not(:disabled), button:not(:disabled), a[href]");
      if (ctl && ctl !== target) {
        e.preventDefault();
        ctl.focus({ preventScroll: false });
        return true;
      }
    } else if (curStop.matches && curStop.matches("[data-nav-stop]") && curStop.tagName !== "BUTTON") {
      const ctl = curStop.querySelector("select:not(:disabled), input:not(:disabled), button:not(:disabled), a[href]");
      if (ctl && ctl !== target) {
        e.preventDefault();
        ctl.focus({ preventScroll: false });
        return true;
      }
    }
    return false;
  }

  if (e.key === "ArrowLeft") {
    e.preventDefault();
    if (curStop && target && target !== curStop && curStop.contains(target) && (curStop.classList.contains("row") || curStop.tagName === "TR" || (curStop.matches && curStop.matches("[data-nav-stop]")))) {
      focusWebRow(curStop);
      return true;
    }
    if (curStop && curStop.classList.contains("row")) {
      if ((curStop.classList.contains("rowhead") || curStop.classList.contains("rowownfold")) && curStop._setFolded && !curStop.classList.contains("folded")) {
        curStop._setFolded(true);
        return true;
      }
      const grpSum = curStop.closest("details.grp")?.querySelector(":scope > summary");
      if (grpSum) {
        clearWebRowFocus();
        grpSum.focus({ preventScroll: false });
        if (grpSum.scrollIntoView) grpSum.scrollIntoView({ block: "nearest" });
        return true;
      }
    }
    if (app.classList.contains("has-groups") && grp && !grp.hidden) {
      webFocusGroupsCurrent(true);
    } else {
      webFocusSideCurrent(true);
    }
    return true;
  }

  if ((e.key === "Enter" || e.key === " ") && curStop && target === curStop) {
    if (curStop.tagName === "BUTTON" || curStop.tagName === "SUMMARY") return false;
    if (curStop.matches && curStop.matches("[data-nav-stop]")) {
      const chk = curStop.querySelector('input[type="checkbox"]:not(:disabled)');
      if (chk) {
        e.preventDefault();
        chk.click();
        return true;
      }
      const sel = curStop.querySelector("select:not(:disabled)");
      if (sel) {
        e.preventDefault();
        sel.focus({ preventScroll: false });
        return true;
      }
      const btn = curStop.querySelector("button:not(:disabled), a[href]");
      if (btn) {
        e.preventDefault();
        btn.click();
        return true;
      }
      const inp = curStop.querySelector("input:not(:disabled)");
      if (inp) {
        e.preventDefault();
        inp.focus({ preventScroll: false });
        return true;
      }
      return false;
    }
    if (curStop.tagName === "TR" && e.key === "Enter") {
      const link = curStop.querySelector("td.mm-item a");
      if (link) {
        e.preventDefault();
        link.click();
        return true;
      }
    } else if (curStop.classList.contains("row")) {
      e.preventDefault();
      if ((curStop.classList.contains("rowhead") || curStop.classList.contains("rowownfold")) && curStop._setFolded) {
        curStop._setFolded(!curStop.classList.contains("folded"));
        return true;
      }
      const btn = curStop.querySelector(".caret-btn, .name button:not(:disabled), .name a[href], .ctl button:not(:disabled), .ctl select:not(:disabled), .ctl input:not(:disabled)");
      if (btn) {
        if (btn.tagName === "SELECT" || btn.tagName === "INPUT") btn.focus({ preventScroll: false });
        else btn.click();
        return true;
      }
      if (app.classList.contains("has-detail") && det && !det.hidden) {
        if (curStop._customPanel && typeof selectWebCustomPanelRow === "function") selectWebCustomPanelRow(curStop, curStop._customPanel);
        else if (curStop._row && typeof selectWebDetailRow === "function") selectWebDetailRow(curStop, curStop._row);
        webFocusDetailStart();
        return true;
      }
    }
  }
  return false;
}

/** Cycle Tab / Shift+Tab across visible desktop panes (`#side` <-> `#groups` <-> `#central` <-> `#detail`). */
function webPaneTabKey(e) {
  if (!e || e.key !== "Tab" || e.altKey || e.ctrlKey || e.metaKey) return false;
  const app = $("app");
  if (!app || app.hidden || app.classList.contains("nofile") || (window.innerWidth || 1280) <= 760) return false;
  if (typeof dialogs !== "undefined" && dialogs.length > 0) return false;
  const t = e.target;
  if (t && t.closest && t.closest("#top, #windows, .screensplit, .func-picker, .fn-grid, th.cmp-head, .cmp-picker")) return false;
  const tag = t && t.tagName;
  if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return false;
  const panes = ["side", "groups", "central", "detail"].filter((id) => {
    const el = $(id);
    return el && !el.hidden && (id === "side" || id === "central" || app.classList.contains(id === "groups" ? "has-groups" : "has-detail"));
  });
  if (panes.length < 2) return false;
  const curId = panes.find((id) => $(id)?.contains(t)) || webPaneFocus;
  const ci = Math.max(0, panes.indexOf(curId));
  const nextId = panes[(ci + (e.shiftKey ? -1 : 1) + panes.length) % panes.length];
  e.preventDefault();
  if (nextId === "side") webFocusSideCurrent(true);
  else if (nextId === "groups") webFocusGroupsCurrent(true);
  else if (nextId === "detail") webFocusDetailStart();
  else webFocusCentralStart();
  return true;
}

function initWebRail() {
  const side = $("side");
  const grp = $("groups");
  const central = $("central");
  const det = $("detail");
  if (!side || side.dataset.railInit) return;
  side.dataset.railInit = "1";
  document.addEventListener("pointerdown", () => { webRailLastInputKbd = false; }, true);
  document.addEventListener("keydown", (e) => {
    webRailLastInputKbd = true;
    const isBackslash = e.code === "Backslash" || e.key === "\\" || (e.shiftKey && e.key === "|");
    if ((e.metaKey || e.ctrlKey) && !e.altKey && isBackslash) {
      const app = $("app");
      if (app && !app.classList.contains("nofile")) {
        e.preventDefault();
        if (e.shiftKey && app.classList.contains("has-groups")) webGroupsRailToggle();
        else if (!e.shiftKey) webRailToggle();
      }
    }
  }, true);
  side.addEventListener("pointerdown", () => {
    setWebPaneFocus("side");
  }, true);
  side.addEventListener("focusin", (e) => {
    setWebPaneFocus("side");
    if (webRailLastInputKbd && webRailEffectiveMode() === "auto") webRailSetKbdOpen(true);
    const btn = e.target && e.target.closest && e.target.closest(".mi button");
    if (btn && webRailLastInputKbd && webRailEffectiveMode() === "collapsed") {
      webShowRailPill(btn, btn.getAttribute("title") || btn.textContent || "");
    }
  });
  if (grp) {
    grp.addEventListener("pointerdown", () => {
      setWebPaneFocus("groups");
    }, true);
    grp.addEventListener("focusin", (e) => {
      setWebPaneFocus("groups");
      if (webRailLastInputKbd && webGroupsEffectiveMode() === "auto") webGroupsSetKbdOpen(true);
      const btn = e.target && e.target.closest && e.target.closest(".gi button");
      if (btn && webRailLastInputKbd && webGroupsEffectiveMode() === "collapsed") {
        webShowRailPill(btn, btn.getAttribute("title") || btn.textContent || "");
      }
    });
    grp.addEventListener("mouseenter", () => {
      clearTimeout(webGroupsHoverOut);
      clearTimeout(webRailHoverOut);
      if (webGroupsEffectiveMode() !== "auto" || $("app")?.classList.contains("groups-hover-open")) return;
      clearTimeout(webGroupsHoverIn);
      webGroupsHoverIn = setTimeout(() => {
        webGroupsSetHoverOpen(true);
      }, 200);
    });
    grp.addEventListener("mouseleave", () => {
      clearTimeout(webGroupsHoverIn);
      const app = $("app");
      if (app?.classList.contains("groups-hover-open")) {
        clearTimeout(webGroupsHoverOut);
        webGroupsHoverOut = setTimeout(() => {
          webGroupsSetHoverOpen(false);
        }, 250);
      }
      if (app?.classList.contains("rail-hover-open")) {
        clearTimeout(webRailHoverOut);
        webRailHoverOut = setTimeout(() => webRailSetHoverOpen(false), 250);
      }
    });
    grp.addEventListener("focusout", (e) => {
      const to = e && e.relatedTarget;
      if (to && !grp.contains(to)) {
        webGroupsSetKbdOpen(false);
        webHideRailPill();
      }
    });
    grp.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        webHideRailPill();
        webFocusCentralStart();
      }
    });
  }
  if (central) {
    const enterCentral = (e) => {
      if (e && e.target && e.target !== central) webRememberCentralTarget(e.target);
      setWebPaneFocus("central");
      webHideRailPill();
      webRailSetKbdOpen(false);
      webRailSetHoverOpen(false);
      webGroupsSetKbdOpen(false);
      webGroupsSetHoverOpen(false);
      if (e && e.target && e.target.closest) {
        const navEl = e.target.closest("[data-nav-stop]");
        if (navEl) {
          clearWebRowFocus();
          navEl.classList.add("kbd-focus");
        } else {
          const tr = e.target.closest("table.egrid tbody tr");
          if (tr && !tr.closest("table.cmp")
            && !tr.classList.contains("cmp-tabhead")
            && !tr.classList.contains("cmp-grouphead")
            && !tr.classList.contains("cmp-subhead")
            && !tr.querySelector("td:only-child[colspan]")) {
            clearWebRowFocus();
            tr.classList.add("kbd-focus");
          }
        }
      }
    };
    central.addEventListener("pointerdown", enterCentral, true);
    central.addEventListener("focusin", enterCentral);
  }
  if (det) {
    const enterDetail = () => {
      setWebPaneFocus("detail");
      webHideRailPill();
      webRailSetKbdOpen(false);
      webRailSetHoverOpen(false);
      webGroupsSetKbdOpen(false);
      webGroupsSetHoverOpen(false);
    };
    det.addEventListener("pointerdown", enterDetail, true);
    det.addEventListener("focusin", enterDetail);
  }
  side.addEventListener("mouseenter", () => {
    clearTimeout(webRailHoverOut);
    clearTimeout(webGroupsHoverOut);
    if (webRailEffectiveMode() !== "auto" || $("app").classList.contains("rail-hover-open")) return;
    clearTimeout(webRailHoverIn);
    webRailHoverIn = setTimeout(() => {
      webRailSetHoverOpen(true);
    }, 200);
  });
  side.addEventListener("mouseleave", () => {
    clearTimeout(webRailHoverIn);
    if (!$("app").classList.contains("rail-hover-open")) return;
    clearTimeout(webRailHoverOut);
    webRailHoverOut = setTimeout(() => {
      webRailSetHoverOpen(false);
    }, 250);
  });
  side.addEventListener("focusout", (e) => {
    const to = e && e.relatedTarget;
    if (to && !side.contains(to)) {
      webRailSetKbdOpen(false);
      webHideRailPill();
    }
  });
  side.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      if ($("app").classList.contains("rail-kbd-open") || $("app").classList.contains("rail-hover-open")) {
        e.preventDefault();
        webHideRailPill();
        webFocusCentralStart();
      }
    }
  });
  $("grid-head")?.addEventListener("click", (e) => {
    const fold = e.target && e.target.closest && e.target.closest(".help-fold");
    if (fold && typeof toggleAiHelpFold === "function") toggleAiHelpFold();
  });
  setWebPaneFocus(webPaneFocus);
  let lastWasDesktop = typeof isDesktop4Pane === "function" ? isDesktop4Pane() : (window.innerWidth || 1280) > 760;
  window.addEventListener("resize", () => {
    const nowDesktop = typeof isDesktop4Pane === "function" ? isDesktop4Pane() : (window.innerWidth || 1280) > 760;
    syncWebPaneLayout();
    if (nowDesktop !== lastWasDesktop) {
      lastWasDesktop = nowDesktop;
      if (typeof redraw === "function" && !$("app")?.classList.contains("nofile")) redraw();
    }
  });
  syncWebPaneLayout();
}

function drawSide() {
  const s = state;
  const compare = view.mode === "compare";
  const recPages = expOpt(s.prefs, "expert_record_pages");
  const tech = expOpt(s.prefs, "expert_tech_details");
  const key = JSON.stringify([s.all_settings, s.tab_info, s.my_menu, s.edits, s.memories, s.known, s.definition, s.help_src, s.help_refused,
    s.ftp, !!s.file,
    recPages, tech,
    view.page, view.tab, view.q, view.only, hits, s.menus, s.menu, s.menus_label, s.menus_hover, view.menu, compare,
    compare ? [cmp.entry, cmpHasMode(), cmpFilter(), cmp.last && cmp.last.entries, cmp.last && cmp.last.menus] : 0]);
  if ($("side").dataset.key === key) return;
  $("side").dataset.key = key;
  const go = (page, tab) => () => {
    cmpPickClose();
    const tabChanged = page === "tab" && tab && tab !== view.tab;
    view.page = page;
    view.sub = null;
    if (tab) view.tab = tab;
    if (tabChanged || page !== "tab") { view.group = null; view.selKey = null; }
    clearSearch();
    // Preserve any active temporary rail expansion while the user is still browsing inside the left panes;
    // rails collapse only when focus or pointer leaves for #central/#detail (or Escape).
    if (webRailLastInputKbd && webRailIsCompact()) webRailSetKbdOpen(true);
    if (page === "tab" && webGroupsRailIsCompact() && (webRailLastInputKbd || $("app")?.classList.contains("rail-hover-open"))) {
      if (webRailLastInputKbd) webGroupsSetKbdOpen(true);
      else webGroupsSetHoverOpen(true);
    }
    drawSide();
    maybeDraw();
  };
  const searching = !!view.q;
  // the page shown, unless a search's results are shown over it
  const showing = (page) => !searching && view.page === page;
  // one entry, as the window's selectable label: a mark in its colour (the tabs), how many of its settings are edited
  // (`ctl` names it for the focus, as its words hold a count)
  const activeMenuName = curMenu();
  const item = ({ label, on, onclick, color, edited, title, badgeTitle, ctl }) => {
    const iconKind = webRailIconKind(ctl, label, activeMenuName);
    const [tileC, tileAc] = webRailTileColors(ctl, color);
    return el("div", { class: "mi" + (edited ? " has-edit" : "") },
      color ? el("span", { class: "mark", style: { background: color } }) : null,
      el("button", { class: "sel" + (on ? " on" : ""), "aria-current": on ? "page" : null, title: title || label, onclick, "data-ctl": ctl || null, "data-icon": iconKind, style: { "--tile-c": tileC, "--tile-ac": tileAc } },
        webRailIconNode(iconKind),
        el("span", { class: "mlab" }, label),
        edited ? el("span", { class: "badge", title: badgeTitle || "settings edited in this tab" }, String(edited)) : null));
  };
  const menuHead = () => el("div", { class: "menu-head" },
    el("span", { class: "rail-head-left" }, webRailCollapseBtn(true), el("h1", { class: "menu-title" }, "Menu")),
    webRailPinBtn(true));
  const side = $("side"), was = side.dataset.at, left = side.scrollLeft;
  // the column is drawn anew: the keyboard stays on the button it was on (a menu, an entry), as the window keeps it
  const mark = focusMark(side);
  side.dataset.at = JSON.stringify([view.page, view.tab, searching, compare, cmp.entry]);
  const mm = s.my_menu;
  // the foot: what the editor knows of this camera, Expert tech details only, as the window's side bar has it
  const foot = el("div", { class: "foot" }, ...(!tech ? [] : [
    el("div", { class: "small", title: "The settings the editor can name for this camera. Where they come from: ⚙ Settings > Camera support & web page" }, `${s.known} known settings`),
    // the definition and the help file in Expert mode only, as the window's side bar has them
    el("div", { class: "small weak", title: s.definition }, `definition: ${fileName(s.definition)}`),
    s.help_src ? el("div", { class: "small weak", title: s.help_src }, `help: ${fileName(s.help_src)}`) : null,
    // a help file of the definition's name that is another camera's: not used, said by its name, why in the hover
    ...(s.help_refused || []).map((r) => el("div", { class: "small warn", title: r.text }, `help: ${r.file} not used`))]));
  // Compare's bar: a click filters Compare to that entry; the badge is how many of its rows differ
  const pickEntry = (k) => () => { if (cmp.entry === k) return; cmp.entry = k; cmp.cursor = null; drawSide(); maybeDraw(); };
  // each as the window's Compare bar draws it: its words, how many rows it lists, a badge of how many differ (in the
  // window's words)
  const entries = () => ((cmp.last && cmp.last.entries) || []).flatMap((e, idx) => [
    (e.key === "all" && idx > 0) ? el("hr") : null,
    item({ label: `${e.name}  (${e.count})`,
      color: e.color || (e.key === "main" ? "var(--main-mark)" : null), on: cmp.entry === e.key, onclick: pickEntry(e.key),
      edited: e.differ, title: e.title || undefined, badgeTitle: "rows that differ between the columns", ctl: "entry:" + e.key }),
  ]);
  const ftpEntry = (s.file || s.ftp) ? item({
    label: "FTP Settings",
    on: showing("ftp"),
    onclick: go("ftp"),
    edited: (s.ftp && s.ftp.edits) || 0,
    badgeTitle: "edited FTP settings fields",
    title: "Edit encrypted FTP transfer settings (FTPSET.DAT)",
    ctl: "page:ftp",
  }) : null;
  const editList = !s.file ? [
    menuHead(),
    ftpEntry,
  ] : [
    menuHead(),
    (!Array.isArray(s.main_sets) || s.main_sets.length > 0) ? item({ label: s.main_title || "Main", color: "var(--main-mark)", on: showing("main"), onclick: go("main"), ctl: "page:main" }) : null,
    // My Menu, a tab of its own on the camera, under Main as in the window
    mm ? item({ label: mm.label, color: mm.color, on: showing("mymenu"), onclick: go("mymenu"), edited: mm.edited, title: mm.title,
      badgeTitle: `places and settings edited in ${mm.name}`, ctl: "page:mymenu" }) : null,
    ...(s.tab_info || []).map((t) => item({ label: `${t.name}  (${view.only ? t.edited : t.count})`, color: t.color,
      on: showing("tab") && view.tab === t.name, onclick: go("tab", t.name), edited: t.edited, title: t.title || undefined, ctl: "tab:" + t.name })),
    el("hr"),
    searching ? item({ label: `Search results${hits === null ? "" : ` (${hits})`}`, on: true }) : null,
    s.memories ? item({ label: s.memories, on: showing("memories"), onclick: memOpen, ctl: "page:memories",
      title: "The camera's saved memory slots beside the live settings: recall one into the live settings, or register the live settings into one" }) : null,
    item({ label: `All edits (${s.edit_lines ?? s.edits ?? 0})`, on: showing("edits"), onclick: go("edits"), ctl: "page:edits" }),
    // the Expert record pages stay shown under a search, which filters them
    recPages ? item({ label: "Unmapped records", on: view.page === "unmapped", onclick: go("unmapped"), ctl: "page:unmapped" }) : null,
    recPages ? item({ label: "Record map", on: view.page === "records", onclick: go("records"), ctl: "page:records",
      title: "Every record of the set in file order, mapped or not, so an unmapped record can be read next to its neighbours" }) : null,
    ftpEntry ? el("hr") : null,
    ftpEntry,
    el("hr"),
    foot,
  ];
  side.replaceChildren(...(compare ? [menuHead(), ...entries(), el("hr"), foot] : editList).filter(Boolean));
  drawTopMenus();
  initWebRail();
  webRailApply();
  focusAgain(side, mark);
  // the Menu as a strip (a phone): where it was, or the page now shown brought into view (an entry's, not the camera
  // menu's pressed button, which heads the strip)
  const on = side.querySelector(".mi button.on");
  if (was === side.dataset.at || !on) side.scrollLeft = left;
  else if (side.scrollWidth > side.clientWidth) side.scrollLeft = Math.max(0, on.offsetLeft - side.offsetLeft - side.clientWidth / 3);
  stripEdges();
}

/** The Menu strip fades at an edge with more of it off that side. */
function stripEdges() {
  const side = $("side");
  const can = side.scrollWidth > side.clientWidth + 1;
  side.classList.toggle("more-left", can && side.scrollLeft > 2);
  side.classList.toggle("more-right", can && side.scrollLeft + side.clientWidth < side.scrollWidth - 2);
}

/** What the rest of the page leaves to this part, at the end of each render: the bar's Recent, Export CSV,
 *  History and camera buttons, what the Expert switch changes, and the open windows. */
function drawMore(s, f) {
  const recent = s.recent || [];
  const sel = $("b-recent");
  const rk = JSON.stringify(recent);
  if (sel.dataset.key !== rk) {
    sel.dataset.key = rk;
    sel.replaceChildren(el("option", { value: "" }, "Recent"), ...recent.map((r, i) => el("option", { value: String(i), title: r.path }, r.name)));
    sel.value = "";
  }
  $("b-recent-box").hidden = !recent.length;
  $("b-samples").hidden = !s.sample;
  $("b-csv").hidden = !f;
  const cmpB = s.compare && s.compare.b;
  const hasDoc = !!(f || cmpB);
  const totalEdits = s.total_edits ?? ((s.edits || 0) + (s.edits_b || (cmpB && cmpB.changes) || 0));
  const hist = $("b-history");
  hist.hidden = !hasDoc;
  greyOut(hist, s.history || s.can_redo || totalEdits ? "" : "No edits in this session yet: Edit history lists each one once it is made.");
  setText(hist, totalEdits ? `🕓 History (${totalEdits})` : "🕓 History");
  const cam = s.camera && s.camera.button;
  // the camera button carries the link and its state; the link's own text only stands in without it
  $("link").hidden = !!cam;
  if (cam) {
    const b = $("b-camera");
    setText(b, cam.text);
    const camKey = fmtKey("⌘ K", "Ctrl+K");
    b.title = cam.tip ? (cam.tip.includes(camKey) ? cam.tip : `${cam.tip} (${camKey})`) : `Click to open Connect to the camera (${camKey})`;
    b.classList.toggle("ok", cam.up === true);
    b.classList.toggle("bad", cam.up === false);
  }
  // Expert off leaves the Expert pages, as the window does; the Menu column gains or loses them
  const recPages = expOpt(s.prefs, "expert_record_pages");
  const expertKey = JSON.stringify([!!(s.prefs && s.prefs.expert), recPages, expOpt(s.prefs, "expert_tech_details")]);
  if (xp.expert !== expertKey) {
    xp.expert = expertKey;
    if (!recPages && (view.page === "unmapped" || view.page === "records")) {
      view.page = "main";
      clearSearch();
    }
    $("side").dataset.key = "";
    drawSide();
  }
  drawWindows();
}

function clearSearch() {
  clearTimeout(searchTimer);
  view.q = "";
  hits = null;
  const clearBtn = $("b-clear");
  const searchEl = $("search");
  if (clearBtn && document.activeElement === clearBtn && searchEl && !searchEl.hidden && !$("bar2")?.hidden) {
    searchEl.focus({ preventScroll: true });
  }
  if (searchEl) searchEl.value = "";
  if (clearBtn) clearBtn.hidden = true;
}

// --- the page's content: which page is shown, fetched and drawn, and changes patched in place ---

/** What the page's content is drawn for: it is fetched and drawn again when this changes. */
function contentKey() {
  // a search scoped to "This tab" is fetched again for another entry shown (the scope switch itself changes `state.rev`)
  const subKey = view.page === "tab" && !(view.mode !== "compare" && view.q) && view.sub && view.sub.tab === view.tab ? "|sub:" + JSON.stringify(view.sub) : "";
  const what = (view.mode !== "compare" && view.q) ? "?" + view.q + (state.prefs && state.prefs.search_all_tabs === false && searchTabCtx() ? "@" + searchTabCtx() : "") : view.page === "main" ? "main:" + view.set : view.page === "tab" ? "tab:" + view.tab + subKey : "*" + view.page;
  // the camera's menu the page shows, picked or the editor's (a change that moves the set edited into another mode
  // moves its menu too, and the rows are fetched again for it)
  const menu = curMenu();
  return [state.rev, view.target, what, view.only, aiHelpMode(), extraKey()].join("|") + (menu ? "|" + menu : "");
}

/** Sticky AI Photographer guide mode ("brief" | "detailed" | "off"), defaulting to "brief". */
let lastExpandedAiHelpMode = "brief";
function aiHelpMode() {
  const m = state && state.prefs && state.prefs.ai_help_mode;
  return (m === "detailed" || m === "off") ? m : "brief";
}

function toggleAiHelpFold() {
  const cur = aiHelpMode();
  if (cur !== "off") {
    lastExpandedAiHelpMode = cur;
    setAiHelpMode("off");
  } else {
    setAiHelpMode(lastExpandedAiHelpMode === "detailed" ? "detailed" : "brief");
  }
}

function syncHelpTabs() {
  const mode = aiHelpMode();
  if (mode !== "off") lastExpandedAiHelpMode = mode;
  for (const btn of document.querySelectorAll("#grid-head .help-tab[data-hmode], #detail .help-tab[data-hmode]")) {
    const on = btn.dataset.hmode === mode;
    btn.classList.toggle("on", on);
    btn.setAttribute("aria-selected", String(on));
  }
  for (const fold of document.querySelectorAll("#grid-head .help-fold, #detail .help-fold")) {
    fold.textContent = mode === "off" ? "▸ Guide:" : "▾ Guide:";
    fold.setAttribute("aria-expanded", String(mode !== "off"));
  }
}

let aiHelpSeq = 0;
async function setAiHelpMode(mode) {
  if (mode !== "brief" && mode !== "detailed" && mode !== "off") return;
  const seq = ++aiHelpSeq;
  if (typeof polls === "number") polls += 1;
  if (state && state.prefs) state.prefs.ai_help_mode = mode;
  if (state) state.ai_help_mode = mode;
  syncHelpTabs();
  if (!onWelcomePage()) {
    const name = typeof pageName === "function" ? pageName() : "";
    const page = name && typeof pages === "object" ? pages[name] : null;
    if (shownPage && shownPage.name === name && page && typeof page.draw === "function" && $("content")) {
      loading += 1;
      syncWebPaneLayout();
      const keep = typeof keepScroll === "function" ? keepScroll() : null;
      const mark = typeof focusMark === "function" ? focusMark($("content")) : null;
      $("content").replaceChildren(...page.draw(shownPage.data));
      if (keep) keep();
      if (typeof focusAgain === "function") focusAgain($("content"), mark);
      if (name === "compare" && typeof cmpHeadGone === "function") cmpHeadGone(mark);
      drawn = contentKey();
      syncWebPaneLayout();
      if (typeof syncGridHead === "function") syncGridHead();
      if (typeof syncWebDetailAfterDraw === "function") syncWebDetailAfterDraw();
    } else if (typeof redraw === "function") {
      redraw();
    }
  }
  try {
    const res = await api("ai_help_mode", { mode });
    if (seq !== aiHelpSeq) return;
    if (typeof polls === "number") polls += 1;
    if (res && res.prefs && state) state.prefs = res.prefs;
    if (state) state.ai_help_mode = aiHelpMode();
    syncHelpTabs();
    if (typeof maybeDraw === "function" && !onWelcomePage()) maybeDraw();
  } catch (e) {
    if (seq !== aiHelpSeq) return;
    failed(e);
  }
}

/** Hover help respecting Design 1 separation: local camera help first, then AI guide per `aiHelpMode()`. */
function settingHoverHelp(r) {
  const parts = [];
  if (r && r.help_from_file && r.help) parts.push(r.help);
  const mode = aiHelpMode();
  const brief = (r && (r.ai_brief || (!r.help_from_file ? r.help : ""))) || "";
  if (mode !== "off" && r && (brief || r.guide || r.affects)) {
    const ai = [];
    if (r.affects) ai.push(`Affects: ${r.affects}`);
    if (r.help_from_file && r.help) {
      if (mode === "detailed" && r.guide) ai.push(r.guide);
    } else {
      if (brief) ai.push(brief);
      else if (r.guide) ai.push(r.guide);
      if (mode === "detailed" && r.guide && brief) ai.push(r.guide);
    }
    if (ai.length) parts.push(`Photographer guide (AI)\n${ai.join("\n")}`);
  }
  if (r && r.iq_role_note) parts.push(r.iq_role_note);
  return parts.join("\n\n");
}

/** More that a page's content depends on beyond `view`: Compare is fetched again when its columns or filters change
 *  (its folds and cursor are drawn from the last answer). */
function extraKey() {
  if (view.mode === "compare") return JSON.stringify([cmp.cols, cmp.q, cmp.entry, cmpFilter(), cmpRaw(), cmp.three]);
  if (pageName() === "memories") return JSON.stringify([memView.bank, memView.selected, memView.slots, memView.tab, memView.tabs, memView.all, memView.only, memView.diffFilter, memView.q]);
  if (pageName() === "ftp") return JSON.stringify([ftpView.slot, ftpView.revealAll, [...ftpView.revealed].sort()]);
  return "";
}

/** How many Undo and Redo pressed on the keyboard the editor has not answered yet (`shortcut`). The key came to the
 *  page, so no list was open under the person's hand (an open list takes the keys): the page is drawn again with the
 *  value put back even while a list of the settings has the focus, and the focus stays on that list (`drawContent`).
 *  A count, not a yes or no: with the key held down several presses are on their way at once, and the first one
 *  answered must not keep the last one from being drawn. */
let undoKeys = 0;

/** Typing in a field of the settings, or a list of values open: they are not drawn again under the person's hand. A
 *  list focused while an Undo or Redo from the keyboard is on its way is not open, and is drawn again (`undoKeys`). */
function typing() {
  const a = document.activeElement;
  return !!a && $("content").contains(a) && ((a.tagName === "SELECT" && !undoKeys) || (a.tagName === "INPUT" && a.type !== "checkbox" && a.type !== "radio"));
}

function onWelcomePage() {
  return !(state && (state.file || state.ftp || (view.mode === "compare" && state.compare && state.compare.b)));
}

function welcomeKey() {
  const s = state || {};
  const hasHelper = !!((s.link && s.link.has_helper) ?? true);
  return "welcome|" + JSON.stringify([
    !!xp.welcomeSamples,
    hasHelper,
    s.read_sub || "",
    s.open_sub || "",
    !!(s.camera && s.camera.link),
    !!s.sample,
    s.samples || [],
    s.recent || [],
    s.not_sony || "",
  ]);
}

function maybeDraw() {
  if (onWelcomePage()) {
    const wKey = welcomeKey();
    if (drawn !== wKey) {
      const content = $("content");
      const mark = focusMark(content);
      content.replaceChildren(welcome());
      focusAgain(content, mark);
      if (mark && !content.contains(document.activeElement)) {
        const expBtn = content.querySelector('[data-ctl="welcome-samples"]');
        if (expBtn) expBtn.focus({ preventScroll: true });
      }
      drawn = wKey;
    }
    return;
  }
  if (xp.welcomeSamples) xp.welcomeSamples = false;
  const key = contentKey();
  if (key !== drawn && !typing()) drawContent(key);
}

/** The pages by name (`pageName`): how each is fetched from the editor and drawn from its answer, and for the pages
 *  of settings how a newer answer is patched in (false when its rows are not the same ones: the page is drawn anew). */
// the pages that list rows or link to them ask in the camera's menu the page shows, as every request does (`placed`)
const pages = {
  all: {
    load: () => api("all_settings", { target: view.target }),
    draw: (j) => drawAll(j),
    patch: (a, b) => patchGroups(a.groups, b.groups),
  },
  main: { load: () => api("main", { target: view.target, set: view.set }), draw: (j) => drawMain(j), patch: patchMain },
  tab: {
    load: () => {
      if (view.sub && view.sub.tab === view.tab) {
        if (view.sub.kind === "option") {
          return api("option_page", { target: view.target, tab: view.tab, group: view.sub.group, owner_key: view.sub.owner_key, owner_name: view.sub.owner_name, option: view.sub.option });
        }
        if (view.sub.kind === "table") {
          return api("family_table", { target: view.target, tab: view.tab, group: view.sub.group, title: view.sub.family_title });
        }
      }
      return api("tab", { target: view.target, tab: view.tab });
    },
    draw: (j) => {
      if (j.sub_kind === "option") return drawSubOption(j);
      if (j.sub_kind === "table") return drawSubTable(j);
      if (view.sub) view.sub = null;
      return drawTab(j.groups, j);
    },
    patch: (a, b) => !a.sub_kind && !b.sub_kind && patchGroups(a.groups, b.groups),
  },
  search: { load: () => api("tab", { target: view.target, tab: searchTabCtx(), q: view.q }), draw: (j) => drawSearch(j.groups, j), patch: (a, b) => a.memory_note === b.memory_note && a.all_tabs === b.all_tabs && patchGroups(a.groups, b.groups) },
  edits: { load: () => api("changes"), draw: (j) => drawChanges(j.changes) },
  memories: { load: () => api("memories", { q: memView.q, ...(memView.all === null ? {} : { all: memView.all }),
    ...(memView.diffFilter ? { diff_filter: memView.diffFilter } : (memView.only === null ? {} : { only_diff: memView.only })),
    ...(memView.bank === null ? {} : { bank: memView.bank }),
    ...(Array.isArray(memView.slots) ? { slots: memView.slots } : (memView.selected === null ? {} : { selected: memView.selected })),
    ...(Array.isArray(memView.tabs) ? { tabs: memView.tabs } : (memView.tab === null ? {} : { tab: memView.tab })),
    ...(memView.kept ? { keep: memView.kept } : {}) }),
    draw: (j) => drawMemories(j) },
  mymenu: { load: () => api("mymenu_page", { target: view.target }), draw: (j) => drawMyMenu(j) },
  ftp: {
    load: () => (state && state.ftp_allowed === false)
      ? Promise.resolve({ open: false, blocked_why: state.ftp_disabled_why || "Encrypted FTP settings and passwords stay on the computer running the editor (or over a local loopback connection) and are never sent over plain network HTTP." })
      : api("ftp_state", { server: ftpView.slot }),
    draw: (j) => drawFtp(j),
  },
  unmapped: { load: () => api("unmapped", { target: view.target, q: view.q, only: view.only }), draw: (j) => drawUnmapped(j) },
  records: { load: () => api("records", { target: view.target, q: view.q, only_unmapped: xp.rm.unmapped, only_edited: xp.rm.edited, open: [...xp.rm.open] }),
    draw: (j) => drawRecords(j) },
  compare: {
    load: () => api("compare", cmpBody()),
    draw: (j) => drawCompareAnswer(j),
  },
  compare_records: { load: () => api("compare_records", cmpBody()), draw: (j) => { cmp.last = j; return drawCompareRecords(); } },
};

/** The page shown: a search's results over any page but the Expert ones, which a search filters, as in the window. */
function pageName() {
  if (view.mode !== "compare" && view.q && view.page !== "unmapped" && view.page !== "records" && view.page !== "ftp") return "search";
  return pages[view.page] ? view.page : "tab";
}

let shownPage = null;   // the page drawn and the answer it was drawn from: { name, data }

/** The page's content for `key`, fetched from the editor. The same page again (after an edit, here, in another
 *  browser or in the window) has the rows that changed drawn in place when its rows are the same ones, else is drawn
 *  anew where it was scrolled to, sideways too; another page starts at its top. `whole` draws it anew in any case.
 *  A page the editor refuses says why in its place, once (not again at every poll); one that could not be asked
 *  for at all is asked for again when the editor answers. The same page drawn anew keeps the focus on the same
 *  control (`focusMark`), and so does Compare drawn for other columns or filters. */
async function drawContent(key, whole = false) {
  const n = ++loading;
  const name = pageName(), page = pages[name];
  try {
    const data = await page.load();
    if (n !== loading) return;
    const of = (k) => (k || "").split("|").slice(1).join("|");
    const same = !!shownPage && shownPage.name === name && of(drawn) === of(key);
    // Compare keeps the focus also when it is drawn for other columns or filters: a column moved or removed from its
    // header's menu, a column picked, the three-way list; the keyboard stays on the control that changed them
    const held = same || (!!shownPage && shownPage.name === name && ["compare", "memories", "ftp", "records"].includes(name));
    let drawnKey = key;
    syncWebPaneLayout();
    if (!(same && !whole && page.patch && page.patch(shownPage.data, data))) {
      const keep = held ? keepScroll() : null;
      const activeNavId = (held && document.activeElement && $("content").contains(document.activeElement) && document.activeElement.dataset) ? document.activeElement.dataset.navId || null : null;
      const mark = (held && !activeNavId) ? focusMark($("content")) : null;
      drawnKey = contentKey();
      $("content").replaceChildren(...page.draw(data));
      if (keep) keep();
      else {
        $("central").scrollTop = 0;
        const top = $("central").getBoundingClientRect().top + window.scrollY;
        if (window.scrollY > top) window.scrollTo(window.scrollX, top);
      }
      if (activeNavId) {
        const navAgain = $("content").querySelector(`[data-nav-id="${CSS.escape(activeNavId)}"]`);
        if (navAgain) focusWebRow(navAgain);
      } else {
        focusAgain($("content"), mark);
      }
      if (name === "compare") cmpHeadGone(mark);
      // drawn from its top, the control that kept the focus is brought into view
      const a = document.activeElement;
      if ((mark || activeNavId) && !keep && a && $("content").contains(a)) a.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
    shownPage = { name, data };
    drawn = drawnKey;
    // "← Back to Compare" is gone for good once the person goes elsewhere on their own
    if (cmp.from && !cmpFromHere()) cmp.from = null;
    syncWebPaneLayout();
    drawSide();
    syncGridHead();
    if (typeof syncWebDetailAfterDraw === "function") syncWebDetailAfterDraw();
    if (xp.pendingFocusGroups && typeof webFocusGroupsCurrent === "function") {
      xp.pendingFocusGroups = false;
      webFocusGroupsCurrent(true);
    }
    if (xp.pendingCentralEdge) {
      const edge = xp.pendingCentralEdge;
      xp.pendingCentralEdge = null;
      webFocusCentralEdge(edge);
    }
  } catch (e) {
    if (n !== loading) return;
    if (e instanceof Refused) {
      $("content").replaceChildren(el("p", { class: "bad" }, e.message));
      shownPage = null;
      drawn = key;
    } else if (e instanceof CodeError) lostAccess(e);
    // out of reach: counted as a failed poll is (the notice comes after two in a row, not at one Wi-Fi blip)
    else if (e instanceof Offline) goneAway(e, false);
    else toast(e.message);
  }
}

// --- resizable Menu sidebar (#side-split) and Edit-mode .grid column header (#grid-head) ---

function clampSideWidth(px) {
  const maxW = Math.min(460, Math.max(220, (window.innerWidth || 1280) - 280));
  return Math.round(Math.max(130, Math.min(px, maxW)));
}

function wireSideSplit() {
  const sp = $("side-split"), app = $("app"), side = $("side");
  if (!sp || !app || !side) return;
  const saved = parseFloat(store.get("side_w"));
  if (Number.isFinite(saved) && saved >= 130) app.style.setProperty("--side-w", `${clampSideWidth(saved)}px`);
  const setW = (px) => {
    const w = clampSideWidth(px);
    app.style.setProperty("--side-w", `${w}px`);
    store.set("side_w", String(w));
    sp.setAttribute("aria-valuenow", String(w));
  };
  const curW = () => side.getBoundingClientRect().width || parseFloat(app.style.getPropertyValue("--side-w")) || 190;
  sp.addEventListener("pointerdown", (e) => {
    e.preventDefault(); e.stopPropagation();
    const x0 = e.clientX, w0 = curW();
    sp.classList.add("drag");
    try { if (sp.setPointerCapture) sp.setPointerCapture(e.pointerId); } catch {}
    const onMove = (ev) => {
      const w = clampSideWidth(w0 + ev.clientX - x0);
      app.style.setProperty("--side-w", `${w}px`);
      sp.setAttribute("aria-valuenow", String(w));
      syncGridHead();
    };
    const onUp = () => {
      sp.removeEventListener("pointermove", onMove);
      sp.classList.remove("drag");
      const w = Math.round(curW());
      store.set("side_w", String(w));
      syncGridHead();
    };
    sp.addEventListener("pointermove", onMove);
    sp.addEventListener("pointerup", onUp, { once: true });
    sp.addEventListener("pointercancel", onUp, { once: true });
  });
  sp.addEventListener("keydown", (e) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    setW(curW() + (e.key === "ArrowRight" ? 16 : -16));
    syncGridHead();
  });
  sp.addEventListener("dblclick", () => {
    store.remove("side_w");
    app.style.removeProperty("--side-w");
    sp.removeAttribute("aria-valuenow");
    webSyncAutoDetailWidth();
    syncGridHead();
  });
}

function wireGroupsSplit() {
  const sp = $("groups-split"), app = $("app"), grp = $("groups");
  if (!sp || !app || !grp) return;
  let grpWheelAccum = 0;
  let grpWheelCrossAt = 0;
  grp.addEventListener("wheel", (e) => {
    if (!app.classList.contains("has-groups") || grp.hidden) return;
    if (!e || e.ctrlKey || !Number.isFinite(e.deltaY) || e.deltaY === 0) return;
    const now = Date.now();
    if (now < grpWheelCrossAt) { e.preventDefault(); return; }
    grpWheelAccum += e.deltaY;
    if (Math.abs(grpWheelAccum) < 28) { e.preventDefault(); return; }
    const step = grpWheelAccum > 0 ? 1 : -1;
    grpWheelAccum = 0;
    const beforeTab = view.tab;
    if (webStepGroups(step)) {
      e.preventDefault();
      if (view.tab !== beforeTab) grpWheelCrossAt = now + 160;
    }
  }, { passive: false });
  const clampW = (px) => Math.round(Math.max(140, Math.min(px, Math.min(420, (window.innerWidth || 1280) - 420))));
  const saved = parseFloat(store.get("groups_w"));
  if (Number.isFinite(saved) && saved >= 140) app.style.setProperty("--groups-w", `${clampW(saved)}px`);
  const curW = () => grp.getBoundingClientRect().width || parseFloat(app.style.getPropertyValue("--groups-w")) || 205;
  const setW = (px) => {
    const w = clampW(px);
    app.style.setProperty("--groups-w", `${w}px`);
    store.set("groups_w", String(w));
    sp.setAttribute("aria-valuenow", String(w));
    webSyncAutoDetailWidth();
  };
  sp.addEventListener("pointerdown", (e) => {
    e.preventDefault(); e.stopPropagation();
    const x0 = e.clientX, w0 = curW();
    sp.classList.add("drag");
    try { if (sp.setPointerCapture) sp.setPointerCapture(e.pointerId); } catch {}
    const onMove = (ev) => {
      const w = clampW(w0 + ev.clientX - x0);
      app.style.setProperty("--groups-w", `${w}px`);
      sp.setAttribute("aria-valuenow", String(w));
      syncGridHead();
    };
    const onUp = () => {
      sp.removeEventListener("pointermove", onMove);
      sp.classList.remove("drag");
      store.set("groups_w", String(Math.round(curW())));
      webSyncAutoDetailWidth();
      syncGridHead();
    };
    sp.addEventListener("pointermove", onMove);
    sp.addEventListener("pointerup", onUp, { once: true });
    sp.addEventListener("pointercancel", onUp, { once: true });
  });
  sp.addEventListener("keydown", (e) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    setW(curW() + (e.key === "ArrowRight" ? 16 : -16));
    syncGridHead();
  });
  sp.addEventListener("dblclick", () => {
    store.remove("groups_w");
    app.style.removeProperty("--groups-w");
    sp.removeAttribute("aria-valuenow");
    webSyncAutoDetailWidth();
    syncGridHead();
  });
}

function wireDetailSplit() {
  const sp = $("detail-split"), app = $("app"), det = $("detail");
  if (!sp || !app || !det) return;
  const clampW = (px) => Math.round(Math.max(260, Math.min(px, Math.min(720, (window.innerWidth || 1280) - 360))));
  const saved = parseFloat(store.get("detail_w"));
  if (Number.isFinite(saved) && saved >= 260) app.style.setProperty("--detail-w", `${clampW(saved)}px`);
  const curW = () => det.getBoundingClientRect().width || parseFloat(app.style.getPropertyValue("--detail-w")) || 380;
  const setW = (px) => {
    const w = clampW(px);
    app.style.setProperty("--detail-w", `${w}px`);
    store.set("detail_w", String(w));
    sp.setAttribute("aria-valuenow", String(w));
  };
  sp.addEventListener("pointerdown", (e) => {
    e.preventDefault(); e.stopPropagation();
    const x0 = e.clientX, w0 = curW();
    sp.classList.add("drag");
    try { if (sp.setPointerCapture) sp.setPointerCapture(e.pointerId); } catch {}
    const onMove = (ev) => {
      const w = clampW(w0 - (ev.clientX - x0));
      app.style.setProperty("--detail-w", `${w}px`);
      sp.setAttribute("aria-valuenow", String(w));
      syncGridHead();
    };
    const onUp = () => {
      sp.removeEventListener("pointermove", onMove);
      sp.classList.remove("drag");
      store.set("detail_w", String(Math.round(curW())));
      syncGridHead();
    };
    sp.addEventListener("pointermove", onMove);
    sp.addEventListener("pointerup", onUp, { once: true });
    sp.addEventListener("pointercancel", onUp, { once: true });
  });
  sp.addEventListener("keydown", (e) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    setW(curW() + (e.key === "ArrowLeft" ? 16 : -16));
    syncGridHead();
  });
  sp.addEventListener("dblclick", () => {
    store.remove("detail_w");
    app.style.removeProperty("--detail-w");
    sp.removeAttribute("aria-valuenow");
    webSyncAutoDetailWidth();
    syncGridHead();
  });
}

function loadGridCols() {
  try {
    const raw = JSON.parse(store.get("grid_cols") || "null");
    return raw && typeof raw === "object" ? raw : {};
  } catch { return {}; }
}

function saveGridCols(cols) {
  const clean = {};
  if (Number.isFinite(cols.name) && cols.name > 0) clean.name = Math.round(cols.name);
  if (Number.isFinite(cols.ctl) && cols.ctl > 0) clean.ctl = Math.round(cols.ctl);
  if (Object.keys(clean).length) store.set("grid_cols", JSON.stringify(clean));
  else store.remove("grid_cols");
}

function clampGridCol(which, px) {
  return Math.round(which === "name" ? Math.max(100, Math.min(px, 600)) : Math.max(120, Math.min(px, 520)));
}

function firstVisibleGridRow() {
  const content = $("content");
  if (!content) return null;
  const rows = content.querySelectorAll(".grid > .row");
  for (const r of rows) {
    if (r.hidden) continue;
    if (r.closest && r.closest(".subs")) continue;
    let vis = true;
    for (let p = r.parentNode; p && p !== content; p = p.parentNode) {
      if (p.hidden) { vis = false; break; }
      if (p.tagName === "DETAILS" && !p.open) { vis = false; break; }
    }
    if (vis) return r;
  }
  return null;
}

function syncGridHead() {
  const head = $("grid-head"), app = $("app");
  if (!head || !app) return;
  syncHelpTabs();
  const show = !!(typeof view !== "undefined" && view.mode === "edit" && (window.innerWidth || 1280) > 760 && firstVisibleGridRow());
  head.hidden = !show;
  if (!show) return;
  const row = firstVisibleGridRow();
  const nameCell = row && row.querySelector ? row.querySelector(".name") : null;
  const hr = head.getBoundingClientRect();
  const nr = nameCell ? nameCell.getBoundingClientRect() : null;
  if (nr && nr.width > 0 && hr.width > 0) {
    const pad = Math.max(0, Math.min(120, Math.round(nr.left - hr.left)));
    head.style.setProperty("--gh-pad", `${pad}px`);
    if (!(app.style.getPropertyValue && app.style.getPropertyValue("--grid-name-w"))) head.style.setProperty("--gh-name-w", `${Math.round(nr.width)}px`);
    else head.style.removeProperty("--gh-name-w");
  } else {
    head.style.removeProperty("--gh-pad");
    head.style.removeProperty("--gh-name-w");
  }
}

function wireGridHead() {
  const head = $("grid-head"), app = $("app"), content = $("content");
  if (!head || !app) return;
  const saved = loadGridCols();
  if (Number.isFinite(saved.name) && saved.name >= 100) app.style.setProperty("--grid-name-w", `${clampGridCol("name", saved.name)}px`);
  if (Number.isFinite(saved.ctl) && saved.ctl >= 120) app.style.setProperty("--grid-ctl-w", `${clampGridCol("ctl", saved.ctl)}px`);
  const setCol = (which, px, persist) => {
    const v = clampGridCol(which, px);
    app.style.setProperty(which === "name" ? "--grid-name-w" : "--grid-ctl-w", `${v}px`);
    if (which === "name") head.style.removeProperty("--gh-name-w");
    const grip = head.querySelector(`.colgrip[data-gcol="${which}"]`);
    if (grip) grip.setAttribute("aria-valuenow", String(v));
    if (persist) {
      const cur = loadGridCols();
      cur[which] = v;
      saveGridCols(cur);
    }
  };
  const colW = (g, which) => g.parentElement.getBoundingClientRect().width
    || parseFloat(app.style.getPropertyValue(which === "name" ? "--grid-name-w" : "--grid-ctl-w"))
    || (which === "name" ? 220 : 220);
  head.addEventListener("pointerdown", (e) => {
    const g = e.target.closest && e.target.closest(".colgrip");
    if (!g || !head.contains(g)) return;
    e.preventDefault(); e.stopPropagation();
    const which = g.dataset.gcol, x0 = e.clientX, w0 = colW(g, which);
    g.classList.add("drag");
    try { if (g.setPointerCapture) g.setPointerCapture(e.pointerId); } catch {}
    const onMove = (ev) => setCol(which, w0 + ev.clientX - x0, false);
    const onUp = () => {
      g.removeEventListener("pointermove", onMove);
      g.classList.remove("drag");
      setCol(which, colW(g, which), true);
    };
    g.addEventListener("pointermove", onMove);
    g.addEventListener("pointerup", onUp, { once: true });
    g.addEventListener("pointercancel", onUp, { once: true });
  });
  head.addEventListener("keydown", (e) => {
    const g = e.target.closest && e.target.closest(".colgrip");
    if (!g || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
    e.preventDefault(); e.stopPropagation();
    const which = g.dataset.gcol;
    setCol(which, colW(g, which) + (e.key === "ArrowRight" ? 16 : -16), true);
  });
  head.addEventListener("dblclick", (e) => {
    const g = e.target.closest && e.target.closest(".colgrip");
    if (!g || !head.contains(g)) return;
    const which = g.dataset.gcol;
    app.style.removeProperty(which === "name" ? "--grid-name-w" : "--grid-ctl-w");
    const cur = loadGridCols();
    delete cur[which];
    saveGridCols(cur);
    g.removeAttribute("aria-valuenow");
    syncGridHead();
  });
  head.addEventListener("click", (e) => {
    const tab = e.target.closest && e.target.closest(".help-tab[data-hmode]");
    if (!tab || !head.contains(tab)) return;
    setAiHelpMode(tab.dataset.hmode);
  });
  if (content) content.addEventListener("toggle", () => syncGridHead(), true);
  syncGridHead();
}

/** The page drawn anew now, where it was scrolled to, for a change of its own view rather than of the file. */
function redraw() {
  drawContent(contentKey(), true);
}

/** Draw `fresh` in place of `node`; a focus in `node` moves to the same control in `fresh` (`focusMark`), so a
 *  keyboard user's place survives the redraw. */
function swapNode(node, fresh) {
  const selfFocused = document.activeElement === node;
  const hadKbd = node.classList && node.classList.contains("kbd-focus");
  const mark = selfFocused ? null : focusMark(node);
  if (hadKbd && fresh.classList) fresh.classList.add("kbd-focus");
  node.replaceWith(fresh);
  if (selfFocused) {
    if (!fresh.hasAttribute("tabindex")) fresh.setAttribute("tabindex", "-1");
    fresh.focus({ preventScroll: true });
  } else {
    focusAgain(fresh, mark);
  }
}

/** Main again with the same tiles and rows: the ones that changed drawn in place. Its rows are the grid's own (a row's
 *  details hold grids of sub-choices too, which are not Main's rows). */
function patchMain(a, b) {
  const plan = (j) => JSON.stringify([j.set, j.sets, j.set_ids || null, j.tiles.map((t) => [t.caption, t.col_span || 1, t.page || "", t.edit ? t.edit.key : null]), j.rows.map((r) => [r.key, r.caption, r.name])]);
  if (plan(a) !== plan(b)) return false;
  const grid = [...$("content").children].find((c) => c.classList.contains("grid"));
  const tiles = $("content").querySelectorAll(".tiles > .tile"), rows = grid ? [...grid.children] : [];
  if (tiles.length !== b.tiles.length || rows.length !== b.rows.length) return false;
  const same = (x, y) => JSON.stringify(x) === JSON.stringify(y);
  b.tiles.forEach((t, i) => { if (!same(t, a.tiles[i])) swapNode(tiles[i], drawTile(t)); });
  b.rows.forEach((r, i) => { if (!same(r, a.rows[i])) swapNode(rows[i], drawRow(r)); });
  return true;
}

const CUSTOM_WIDGET_SEL = ".page-drill-wrap, .ck-panel, .ck-matrix, .fn-grid-wrap, .ck-mode-wrap, .hold-matrix-wrap, .iq-wrap, .rm-wrap, .codec-wrap, .tcub-wrap, .iv-wrap, .rflash-wrap, .zebra-band-wrap, .fileprev-wrap, .af-canvas-wrap, .tpad-wrap, .brk-grid-wrap, .fal-wrap, .pfc-wrap, .bright-wrap, .mydial-wrap, .dial-wheel-wrap, .pfz-wrap, .star-wrap, .disp-wrap";

/** A tab or a search again with the same groups and rows (as Only edited shows them): each group's head and the rows
 *  and cells that changed drawn in place; a group still folded draws its rows as they are now when it opens. */
function patchGroups(a, b) {
  const [da, db] = [onlyEdited(a), onlyEdited(b)];
  const plan = (gs) => JSON.stringify(gs.map((g) => [g.menu_tab || g.tab || "", g.name, g.family ? [g.profiles, g.params, g.cells] : 0, g.rows.map((r) => r.key), g.layout || 0]));
  if (plan(da) !== plan(db)) return false;
  const jsonCache = new WeakMap();
  const same = (x, y) => {
    if (x === y) return true;
    let sx = jsonCache.get(x);
    if (sx === undefined) { sx = JSON.stringify(x); jsonCache.set(x, sx); }
    let sy = jsonCache.get(y);
    if (sy === undefined) { sy = JSON.stringify(y); jsonCache.set(y, sy); }
    return sx === sy;
  };
  // 4-pane desktop Tab view: `#content` renders the single active `.grid[data-group]` directly.
  const singleGrid = $("content").querySelector(":scope > .grid[data-group]");
  if (singleGrid && typeof isWeb4PaneTabActive === "function" && isWeb4PaneTabActive()) {
    const gName = singleGrid.getAttribute("data-group");
    const i = db.findIndex((g) => g.name === gName);
    if (i < 0) return false;
    const g = db[i], was = da[i];
    if (!same(was, g) && (singleGrid.querySelector(CUSTOM_WIDGET_SEL) || singleGrid.querySelector(".custom-md-row") || $("detail")?.querySelector(".d-custom-panel"))) return false;
    singleGrid._group = g;
    if (typeof webTabState !== "undefined" && webTabState) {
      webTabState.groups = db;
      if (typeof drawGroupsColumn === "function") drawGroupsColumn(webTabState.tab, webTabState.color, db);
    }
    if (!same(was, g)) {
      const before = new Map(was.rows.map((r) => [r.key, r]));
      for (const r of g.rows) {
        if (same(before.get(r.key), r)) continue;
        for (const node of singleGrid.querySelectorAll(`[data-key="${CSS.escape(r.key)}"]`)) {
          if (typeof node._patchRow === "function") node._patchRow(r);
          else if (node.tagName === "TD") swapNode(node, familyCell(r));
          else if (node.classList && node.classList.contains("row")) redrawRow(node, r);
        }
        if (view.selKey === r.key && typeof drawDetailPane === "function") drawDetailPane(r);
      }
    }
    return true;
  }
  const boxes = $("content").querySelectorAll("details.grp[data-group]");
  if (boxes.length !== db.length) return false;
  for (let i = 0; i < db.length; i++) {
    if (!same(da[i], db[i]) && (boxes[i].querySelector(CUSTOM_WIDGET_SEL) || boxes[i].querySelector(".custom-md-row"))) return false;
  }
  db.forEach((g, i) => {
    const d = boxes[i], was = da[i];
    d._group = g;
    if (same(was, g)) return;
    d.querySelector(":scope > summary").replaceChildren(...groupHead(g));
    const before = new Map(was.rows.map((r) => [r.key, r]));
    for (const r of g.rows) {
      if (same(before.get(r.key), r)) continue;
      for (const node of d.querySelectorAll(`[data-key="${CSS.escape(r.key)}"]`)) {
        if (typeof node._patchRow === "function") node._patchRow(r);
        else if (node.tagName === "TD") swapNode(node, familyCell(r));
        else if (node.classList && node.classList.contains("row")) redrawRow(node, r);
      }
    }
  });
  for (const tabEl of $("content").querySelectorAll("details.all-tab[data-tab]")) {
    const tabGroups = [...tabEl.querySelectorAll(":scope > .all-tab-body > details.grp")].map((x) => x._group).filter(Boolean);
    tabEl.querySelector(":scope > summary").replaceChildren(...allTabHead(tabEl.dataset.tab, tabGroups));
  }
  return true;
}

/** Where the page is scrolled (down, and sideways in each wide table), to put back after it is drawn again. */
function keepScroll() {
  const boxes = () => document.querySelectorAll("#content .scrollx, #content .cmp-scroll");
  const left = [...boxes()].map((b) => b.scrollLeft), top = $("central").scrollTop, y = window.scrollY;
  return () => {
    boxes().forEach((b, i) => { if (left[i]) b.scrollLeft = left[i]; });
    $("central").scrollTop = top;
    if (window.scrollY !== y) window.scrollTo(window.scrollX, y);
  };
}

/** The set a row shows and changes: the one it was drawn for (the My Menu page's rows are the live settings'), else
 *  the set the page edits. */
const rowTarget = (r) => r.target ?? (Array.isArray(r.col) ? r.col[1] : undefined) ?? view.target;

/** The rows an answer carries: `rows`, or the one `row`. */
const replyRows = (j) => (!j ? [] : Array.isArray(j.rows) ? j.rows.filter(Boolean) : j.row ? [j.row] : []);

/** Change a setting from its row, its Main tile or its Picture Profile cell. The rows the editor answers with are
 *  drawn in place at once, and the rest of the page follows when it is fetched again; a change the editor did not
 *  take puts the setting's real value back: the one the refusal carries, else the one shown before. */
let setSeq = 0;

function setSetting(r, body) {
  // from the compare's picker: the cell's column goes with it, and the compare, not a page of rows, shows the answer
  if (r.col) return cmpPickSet(r, body);
  const seq = ++setSeq;
  // the rows the editor answers with are drawn as the page's camera menu shows them (`placed`)
  return act("set", { target: rowTarget(r), key: r.key, ...body }, null, {
    done: (j) => {
      if (seq !== setSeq) return;
      xp.inlineCache.clear();
      const rows = replyRows(j);
      if (r.pages && r.pages.some((p) => p.drill) && "value" in body && rows[0]) {
        const chosenLbl = rows[0].label;
        if (r.pages.some((p) => p.drill && p.option === chosenLbl)) xp.inspectOpt.set(r.key, chosenLbl);
      }
      const touchedCustom = () => {
        if (typeof isWebDetailActive === "function" && isWebDetailActive() && view.selMdKey && $("detail")?.querySelector(".d-custom-panel")) {
          return true;
        }
        const keys = new Set([r.key, ...rows.map((x) => x.key)]);
        for (const k of keys) {
          for (const node of document.querySelectorAll(`#content [data-key="${CSS.escape(k)}"], #detail .d-custom-panel [data-key="${CSS.escape(k)}"]`)) {
            if (node.closest && node.closest("#detail .d-custom-panel")) return true;
            const grp = node.closest ? node.closest("details.grp, .grid[data-group]") : null;
            if (grp && (grp.querySelector(CUSTOM_WIDGET_SEL) || grp.querySelector(".custom-md-row"))) return true;
          }
        }
        return false;
      };
      const skipFastForward = r.sub_kind || rows.some((x) => x.sub_kind) || touchedCustom();
      patchRows(rows, r.key);
      if (!skipFastForward) noteRows(rows, r.key);
      // another record of the setting with no value of that name, left as it was: the editor's words (`message`)
      if (j && j.message) toast(j.message);
      // the editor names every row the change touched (`rows`, those it greys out or brings back included) and the
      // new `rev`, so a tab or a search is left as it is now drawn: it is not fetched again for this change (each
      // group's head is drawn again for its count of edits)
      if (skipFastForward && drawn && shownPage && (shownPage.name === "tab" || shownPage.name === "all" || shownPage.name === "search")) {
        redraw();
      } else if (drawn && shownPage && shownPage.name === "main" && typing()) {
        redraw();
      } else if (!skipFastForward && typeof j.rev === "string" && Array.isArray(j.rows) && drawn && shownPage && (shownPage.name === "tab" || shownPage.name === "all" || shownPage.name === "search") && !view.only) {
        drawn = [j.rev, ...drawn.split("|").slice(1)].join("|");
        for (const d of $("content").querySelectorAll("details.grp[data-group]")) if (d._group) d.querySelector(":scope > summary").replaceChildren(...groupHead(d._group));
        for (const tabEl of $("content").querySelectorAll("details.all-tab[data-tab]")) {
          const tabGroups = [...tabEl.querySelectorAll(":scope > .all-tab-body > details.grp")].map((x) => x._group).filter(Boolean);
          tabEl.querySelector(":scope > summary").replaceChildren(...allTabHead(tabEl.dataset.tab, tabGroups));
        }
      }
    },
    undo: (e) => {
      if (seq !== setSeq) return;
      const b = (e && e.body) || {};
      const rows = replyRows(b);
      if (rows.length) patchRows(rows, r.key);
      else if ("value" in b) patchRows([{ ...r, value: b.value }], r.key);
      else patchRows([r], r.key);
    },
  });
}

/** Draw these rows again wherever the page shows them: a setting's row, its Picture Profile or Creative Look cell,
 *  its Main tile. The first is also drawn for `asKey`, the setting changed, which the editor may answer for under
 *  the key of another of its records. */
function patchRows(rows, asKey) {
  rows.forEach((r, i) => {
    const keys = new Set([r.key]);
    if (i === 0 && asKey) keys.add(asKey);
    for (const k of keys) {
      for (const node of document.querySelectorAll(`#content [data-key="${CSS.escape(k)}"]`)) {
        const was = node._row || {}, row = { ...r, key: k };
        if (typeof node._patchRow === "function") node._patchRow(row);
        else if (node.classList.contains("tile")) swapNode(node, drawTile({ ...node._tile, edit: row, text: row.label, changed: row.changed }));
        else if (node.tagName === "TD") swapNode(node, familyCell({ ...row, cell_title: was.cell_title }));
        // a Main row is named by its tile
        else if (node.classList && node.classList.contains("row")) {
          redrawRow(node, was.caption ? { ...row, name: was.name, caption: was.caption, editable: was.editable && row.editable } : row);
        }
      }
      if (view.selKey === k && typeof isWebDetailActive === "function" && isWebDetailActive() && typeof drawDetailPane === "function") {
        const det = $("detail");
        const inDet = !!(det && document.activeElement && det.contains(document.activeElement));
        const mark = inDet && typeof focusMark === "function" ? focusMark(det) : null;
        drawDetailPane({ ...r, key: k });
        if (inDet && det) {
          const activeNow = document.activeElement;
          if ((!activeNow || activeNow === document.body || !det.contains(activeNow)) && mark && typeof focusAgain === "function") {
            focusAgain(det, mark);
          }
          const after = document.activeElement;
          if (!after || after === document.body || !det.contains(after)) {
            const keep = det.querySelector(".dopt.on:not(:disabled)") || det;
            if (keep) keep.focus({ preventScroll: true });
          }
        }
      }
    }
  });
  if (typeof webTabState !== "undefined" && webTabState && typeof drawGroupsColumn === "function" && $("groups") && !$("groups").hidden) {
    drawGroupsColumn(webTabState.tab, webTabState.color, webTabState.groups);
  }
}

/** The answer the page was drawn from, brought up to date with the rows of a change, so the next answer is compared
 *  with what is shown (a Main row keeps its tile's name, a table cell its title). */
function noteRows(rows, asKey) {
  if (!shownPage || !shownPage.data || !rows.length) return;
  const by = new Map(rows.map((r) => [r.key, r]));
  if (asKey && !by.has(asKey)) by.set(asKey, { ...rows[0], key: asKey });
  const fix = (r) => {
    const n = r && by.get(r.key);
    if (!n) return r;
    return { ...n, ...(r.caption ? { name: r.name, caption: r.caption, editable: r.editable && n.editable } : {}), ...(r.cell_title ? { cell_title: r.cell_title } : {}) };
  };
  const d = shownPage.data;
  if (Array.isArray(d.rows)) d.rows = d.rows.map(fix);
  if (d.family && Array.isArray(d.family.rows)) d.family.rows = d.family.rows.map(fix);
  if (Array.isArray(d.tiles)) d.tiles = d.tiles.map((t) => (t.edit && by.has(t.edit.key) ? { ...t, edit: fix(t.edit), text: by.get(t.edit.key).label, changed: by.get(t.edit.key).changed } : t));
  if (Array.isArray(d.groups)) for (const g of d.groups) { g.rows = g.rows.map(fix); if (g.recording_media) g.recording_media = fix(g.recording_media); }
  if (typeof webTabState !== "undefined" && webTabState && Array.isArray(webTabState.groups)) {
    for (const g of webTabState.groups) { g.rows = g.rows.map(fix); if (g.recording_media) g.recording_media = fix(g.recording_media); }
  }
}

// --- the welcome page, before a file is open ---

/** A text with a place to break the line after each "/", so a path on the card (PRIVATE/SONY/…) wraps at its folders. */
const slashBreaks = (t) => t.split("/").flatMap((part, i) => (i ? ["/", el("wbr"), part] : [part]));

/** What the window shows before a file is open: the ways in (Read names the camera it reads, or opens Connect to the
 *  camera while no link is chosen; a file; the sample), then Recent files on the left and, when expanded, Sample
 *  cameras beside it. */
function welcome() {
  const s = state;
  const recent = s.recent || [];
  const multiSamples = (s.samples || []).length > 1;
  const card = (title, sub, onclick, ctl = null) => el("button", { class: "card", "data-ctl": ctl, onclick }, el("span", { class: "ct" }, plain(title)), el("span", { class: "weak" }, sub));
  const lowerBox = el("div", { class: "welcome-lower" });
  let exploreBtn = null;
  const syncLower = () => {
    const showSamples = !!(xp.welcomeSamples && s.sample && multiSamples);
    if (exploreBtn) {
      exploreBtn.classList.toggle("on", showSamples);
      exploreBtn.setAttribute("aria-expanded", showSamples ? "true" : "false");
    }
    const recentEl = recent.length
      ? el("div", { class: "welcome-recent" },
        el("div", { class: "strong", style: { "margin-bottom": "4px" } }, "Recent files"),
        ...recent.map((r, i) => el("div", { class: "welcome-recent-item" },
          el("a", { href: "#", title: r.path || r.name, style: { color: "var(--link)" }, onclick: (e) => { e.preventDefault(); xp.welcomeSamples = false; openRecent(i); } }, r.name))))
      : null;
    const sampleGroups = () => {
      const list = s.samples || [];
      if (!list.length) return [el("div", { class: "small weak" }, "No bundled sample cameras found.")];
      const verified = list.filter((x) => !x.draft && !x.partly_verified);
      const mixed = list.filter((x) => x.partly_verified);
      const draft = list.filter((x) => x.draft);
      const tiers = [
        ["Verified", verified, null],
        ["Partly verified", mixed, "Partly verified sample — proved settings are editable; unverified settings open view-only until unlocked. Never load a sample file onto a real camera."],
        ["Draft — view-only", draft, "Draft sample — opens view-only by default (use \"Edit draft anyway…\" to try editing). Never load a sample file onto a real camera."],
      ].filter(([, items]) => items.length);
      return [
        el("div", { class: "sample-note", style: { "font-size": "0.857rem", color: "var(--weak)", "margin-bottom": "6px" } }, "Verified and partly verified samples edit right away; Draft samples open view-only until unlocked with Edit draft anyway."),
        ...tiers.map(([heading, items, fixedTitle], idx) => el("div", idx ? { style: { "margin-top": "8px" } } : {},
        el("div", { class: "small weak", style: { "margin-bottom": "2px" } }, heading),
        ...items.map((x) => el("div", { class: "welcome-recent-item" },
          el("a", {
            href: "#",
            style: { color: "var(--link)" },
            title: fixedTitle || `Open scrubbed sample for ${x.model_words} firmware ${x.firmware} (never load a sample file onto a real camera)`,
            onclick: (e) => {
              e.preventDefault();
              xp.welcomeSamples = false;
              syncLower();
              replaceAct(
                "sample",
                { model: x.model, firmware: x.firmware },
                null,
                "Explore a sample",
                opening(`${x.model_words} sample`),
                "Open the sample",
              );
            },
          }, `${x.model_words} (fw ${x.firmware})`)) )))];
    };
    const samplesEl = showSamples
      ? el("div", { class: "welcome-samples" },
        el("div", { class: "strong", style: { "margin-bottom": "4px" } }, "Sample cameras"),
        ...sampleGroups())
      : null;
    lowerBox.replaceChildren(...[recentEl, samplesEl].filter(Boolean));
    lowerBox.hidden = !lowerBox.childElementCount;
    const content = $("content");
    if (content && content.contains(root)) drawn = welcomeKey();
  };
  if (s.sample) {
    exploreBtn = card("✨ Explore a sample", "Look around with a sample camera, no setup needed.",
      () => {
        if (multiSamples) {
          closeWindow("samples");
          xp.welcomeSamples = !xp.welcomeSamples;
          syncLower();
        } else {
          xp.welcomeSamples = false;
          replaceAct("sample", {}, null, "Explore a sample", opening("the sample"), "Open the sample");
        }
      }, "welcome-samples");
  }
  const hasHelper = !!((s.link && s.link.has_helper) ?? true);
  const readSub = hasHelper
    ? (s.read_sub || "Over USB or the network.")
    : "Reading the camera needs an extra program you set up once. Click to see how.";
  const readCard = card("⬇ Read from camera", readSub,
    () => { if (!hasHelper || (s.camera && !s.camera.link)) openWindow("connect"); else $("b-read").click(); }, "welcome-read");
  const openCard = card("📂 Open a settings file", slashBreaks(s.open_sub || "A settings file the camera saved."), () => $("f-open").click(), "welcome-open");
  const welcomeCards = hasHelper ? [readCard, openCard, exploreBtn] : [openCard, readCard, exploreBtn];
  const root = el("div", { class: "welcome" },
    el("h1", {}, "Camset Editor"),
    el("p", { class: "lead" }, "See and change your Sony camera's settings in plain words, compare setups, and write them back to the camera."),
    el("div", { class: "cards" }, ...welcomeCards.filter(Boolean)),
    el("p", { class: "small weak" }, s.not_sony),
    // which editor this is: the status bar's version (a tap opens Settings > About), alone
    lowerBox);
  syncLower();
  return root;
}


import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WEB_DIR = path.resolve(HERE, "..");
const WEB_JS = path.join(WEB_DIR, "js");
const REPO_ROOT = path.resolve(WEB_DIR, "..", "..");

test("Batch 4 Web shortcuts, macOS Alt+Cmd+S, FTP save, Escape, and breakpoints", () => {
  const indexHtml = fs.readFileSync(path.join(WEB_DIR, "index.html"), "utf8");
  const bootJs = fs.readFileSync(path.join(WEB_JS, "boot.js"), "utf8");
  const frameJs = fs.readFileSync(path.join(WEB_JS, "frame.js"), "utf8");
  const menuJs = fs.readFileSync(path.join(WEB_JS, "menu.js"), "utf8");
  const windowsJs = fs.readFileSync(path.join(WEB_JS, "windows.js"), "utf8");

  // Breakpoint gap 700-760 closed, #detail clamped, dead .colgrip[data-gcol="ctl"] hidden.
  assert.doesNotMatch(indexHtml, /@media \(max-width: 699px\)/);
  assert.match(indexHtml, /@media \(max-width: 760px\)/);
  assert.match(indexHtml, /clamp\(16rem, var\(--detail-w, 27rem\), 46vw\)/);
  assert.match(indexHtml, /\.colgrip\[data-gcol="ctl"\] \{ display: none; \}/);

  // Backslash check works when Shift produces "|".
  assert.match(frameJs, /e\.code === "Backslash" \|\| e\.key === "\\\\" \|\| \(e\.shiftKey && e\.key === "\|"\)/);
  // Save/Find/Open/Settings still work in text & number inputs; Backslash handles Shift+"|".
  assert.match(bootJs, /if \(isSaveKey && pageInUse\(\)\)/);
  assert.match(bootJs, /const inText = textBox\(a\);/);
  // macOS Option+Cmd+S uses e.code === "KeyS".
  assert.match(bootJs, /isSaveKey = k === "s" \|\| e\.code === "KeyS"/);
  // Standard shortcuts: Cmd/Ctrl+F, Cmd/Ctrl+O, Cmd/Ctrl+,, Edit F3.
  assert.match(bootJs, /k === "f" && !e\.shiftKey && pageInUse\(\)/);
  assert.match(bootJs, /k === "o" && !e\.shiftKey && pageInUse\(\)/);
  assert.match(bootJs, /e\.key === "," && !e\.shiftKey && pageInUse\(\)/);
  assert.match(bootJs, /e\.key === "F3"/);
  assert.match(bootJs, /askFtpDownload\(state\.ftp\.name\)/);
  // Escape closes #moremenu and clears active search.
  assert.match(bootJs, /if \(!\$\("moremenu"\)\.hidden\)/);
  assert.match(bootJs, /xp\.lastSearch = "";\s*clearSearch\(\);/);

  // Pane cycling, top-bar menu switcher, 3-mode rails, Back/Forward, Back to search, clickable All edits & History.
  assert.match(frameJs, /function webPaneTabKey\(e\)/);
  assert.match(indexHtml, /id="edit-menus"/);
  assert.match(indexHtml, /id="cmp-menus"/);
  assert.match(frameJs, /function drawTopMenus\(\)/);
  assert.match(frameJs, /function webSetRailMode\(mode\)/);
  assert.match(frameJs, /function webSetGroupsMode\(mode\)/);
  assert.match(menuJs, /function webNavButtons\(\)/);
  assert.match(menuJs, /function webBackToSearchBtn\(\)/);
  assert.match(menuJs, /openSetting\(\{ key: c\.key/);
  assert.match(windowsJs, /openSetting\(\{ key: x\.key/);
  assert.match(windowsJs, /setCard\("Keyboard shortcuts"/);
  assert.match(windowsJs, /\[1\.5, "150%"\]/);
});

test("Batch 4 Public Viewer parity, Backslash, cross-tab Search, and layout fixes", () => {
  const pvHtml = fs.readFileSync(path.join(REPO_ROOT, "kit", "tools", "proof_viewer.html"), "utf8");

  assert.match(pvHtml, /e\.code === "Backslash" \|\| e\.key === "\\\\" \|\| \(e\.shiftKey && e\.key === "\|"\)/);
  assert.match(pvHtml, /const subId = `\$\{node\.id\}:\$\{sub\.name\}`;/);
  assert.doesNotMatch(pvHtml, /const subId = `\$\{node\.id\}\|\$\{sub\.name\}`;/);
  assert.match(pvHtml, /MENU_NAMES\.length > 1 && MENU_NOW && MENU_NOW !== ALL_MENU/);
  assert.doesNotMatch(pvHtml, /state\.menu && state\.menu !== "all"/);
  assert.match(pvHtml, /const mStacked = \(\) => false;/);
  assert.match(pvHtml, /#strip-rail-pin \{ display: none !important; \}/);
  assert.match(pvHtml, /function pvSetTabsMode\(mode\)/);
  assert.match(pvHtml, /function pvSetGroupsMode\(mode\)/);
  assert.match(pvHtml, /id: "pv-rail-ctx"/);
  assert.match(pvHtml, /id="q-scope-all"/);
  assert.match(pvHtml, /id="q-scope-this"/);
  assert.match(pvHtml, /id="pv-theme"/);
  assert.match(pvHtml, /id="pv-density"/);
  assert.match(pvHtml, /id="pv-zoom-pct"/);
  assert.match(pvHtml, /let MENU_NAMES = MENU_SETS \? MENU_SETS\.map\(\(m\) => m\.name\) : \[\];/);
});

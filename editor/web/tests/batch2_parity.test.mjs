import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WEB_JS = path.resolve(HERE, "..", "js");
const CUST_RS = path.resolve(HERE, "..", "..", "src", "pages", "customize.rs");
const DEFS_DIR = path.resolve(HERE, "..", "..", "definitions");

function customKeySurfaceMap(fileName) {
  const def = JSON.parse(fs.readFileSync(path.join(DEFS_DIR, fileName), "utf8"));
  const nameByKey = new Map(def.settings.map((s) => [s.key, s.name]));
  const panel = def.camera.ui.panels.find((p) => p.kind === "custom_keys");
  assert.ok(panel, `${fileName} must include a custom_keys panel`);
  return new Map(panel.controls.map((c) => [nameByKey.get(c.key), c.surface]));
}

test("detail.js removes loadOpt typo and handles slots in drawDetailPane", () => {
  const detailSrc = fs.readFileSync(path.join(WEB_JS, "detail.js"), "utf8");
  assert.ok(!detailSrc.includes("loadOpt("), "detail.js must not call undefined loadOpt(");
  const drawDetailStart = detailSrc.indexOf("function drawDetailPane");
  assert.ok(drawDetailStart >= 0, "drawDetailPane not found in detail.js");
  const slotsBranch = detailSrc.indexOf('else if (r.kind === "slots")', drawDetailStart);
  assert.ok(slotsBranch > drawDetailStart, "drawDetailPane must handle r.kind === 'slots'");
});

test("panels.js and customize.rs rely on declarative camera.ui surface metadata (Decision 20)", () => {
  const panelsSrc = fs.readFileSync(path.join(WEB_JS, "panels.js"), "utf8");
  const custRs = fs.readFileSync(CUST_RS, "utf8");

  assert.match(panelsSrc, /SURF_LABELS\s*=\s*\{\s*rear:\s*"Rear",\s*dpad:\s*"D-Pad",\s*top:\s*"Top",\s*front:\s*"Front",\s*lens:\s*"Lens",\s*dials:\s*"Dials"\s*\}/);
  assert.ok(!panelsSrc.includes("resolvePanelSurfaces"), "panels.js must not hold resolvePanelSurfaces");
  assert.ok(!panelsSrc.includes('"product showcase"'), "panels.js must not hardcode product showcase surface heuristic");
  assert.ok(!panelsSrc.includes('"background defocus"'), "panels.js must not hardcode background defocus surface heuristic");
  assert.ok(!panelsSrc.includes("rating set(custom key)"), "panels.js must not hardcode rating set(custom key) heuristic");
  assert.ok(!custRs.includes('"product showcase"'), "customize.rs must not hardcode product showcase surface heuristic");
  assert.ok(!custRs.includes('"background defocus"'), "customize.rs must not hardcode background defocus surface heuristic");

  const fx3 = customKeySurfaceMap("ILME-FX3_fw7.02.json");
  assert.equal(fx3.get("Custom Key (Still): Custom Button 5"), "top");
  assert.equal(fx3.get("Custom Key (Still): Custom Button 6"), "top");

  const a1m2 = customKeySurfaceMap("ILCE-1M2_fw4.00.json");
  assert.equal(a1m2.get("Custom Key (Still): Custom Button 1"), "top");
  assert.equal(a1m2.get("Custom Key (Still): Custom Button 5"), "front");

  const zve10m2 = customKeySurfaceMap("ZV-E10M2_fw1.02.json");
  assert.equal(zve10m2.get("Custom Key (Still): Product Showcase Button"), "top");

  const a7m4 = customKeySurfaceMap("ILCE-7M4_fw6.02.json");
  assert.equal(a7m4.get("Custom Key (Still): Custom Button 1"), "rear");
});

test("declarative submenu and brightness panels route middle-pane submenus into right #detail pane", () => {
  const panelsSrc = fs.readFileSync(path.join(WEB_JS, "panels.js"), "utf8");
  const detailSrc = fs.readFileSync(path.join(WEB_JS, "detail.js"), "utf8");
  const menuSrc = fs.readFileSync(path.join(WEB_JS, "menu.js"), "utf8");

  assert.match(panelsSrc, /const drawSubmenuBlock = \(startIdx\) =>/);
  assert.match(panelsSrc, /drawBrightnessBlock\(i\) \|\| drawSubmenuBlock\(i\)/);
  assert.match(detailSrc, /row\.closest\("#detail \.d-custom-panel"\)/);
  assert.match(menuSrc, /n\._customPanel\.keys\.includes\(view\.selKey\)/);

  const a1m2 = JSON.parse(fs.readFileSync(path.join(DEFS_DIR, "ILCE-1M2_fw4.00.json"), "utf8"));
  const a1m2Submenus = new Set(
    a1m2.camera.ui.panels.filter((p) => p.kind === "submenu").map((p) => p.heading[0]),
  );
  for (const expected of ["Cont. Shooting Speed", "Bracket Settings", "Lens Compensation", "HDMI Output Settings", "DISP (Screen Disp) Set", "Recognition Target", "ISO Range Limit"]) {
    assert.ok(a1m2Submenus.has(expected), `ILCE-1M2_fw4.00 must declare submenu panel for ${expected}`);
  }

  const a1 = JSON.parse(fs.readFileSync(path.join(DEFS_DIR, "ILCE-1_fw4.00.json"), "utf8"));
  const a1Kinds = new Map(a1.camera.ui.panels.map((p) => [`${p.kind}:${p.heading.join("/")}`, p]));
  assert.ok(a1Kinds.has("submenu:Cont. Shooting Speed"), "ILCE-1_fw4.00 must declare submenu panel for Cont. Shooting Speed");
  assert.ok(a1Kinds.has("brightness:Monitor Brightness"), "ILCE-1_fw4.00 must declare brightness panel for Monitor Brightness");
  assert.ok(a1Kinds.has("brightness:Viewfinder Bright."), "ILCE-1_fw4.00 must declare brightness panel for Viewfinder Bright.");
});

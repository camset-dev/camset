import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WEB_JS = path.resolve(HERE, "..", "js");
const CUST_RS = path.resolve(HERE, "..", "..", "src", "pages", "customize.rs");

function extractResolvePanelSurfaces(panelsSrc) {
  const start = panelsSrc.indexOf("const resolvePanelSurfaces = (controls) => {");
  assert.ok(start >= 0, "resolvePanelSurfaces definition not found in panels.js");
  const end = panelsSrc.indexOf("  };\n  const makePickCell", start);
  assert.ok(end > start, "resolvePanelSurfaces closing brace not found in panels.js");
  const body = panelsSrc.slice(start, end + 4);
  return new Function(`${body}\nreturn resolvePanelSurfaces;`)();
}

test("detail.js removes loadOpt typo and handles slots in drawDetailPane", () => {
  const detailSrc = fs.readFileSync(path.join(WEB_JS, "detail.js"), "utf8");
  assert.ok(!detailSrc.includes("loadOpt("), "detail.js must not call undefined loadOpt(");
  const drawDetailStart = detailSrc.indexOf("function drawDetailPane");
  assert.ok(drawDetailStart >= 0, "drawDetailPane not found in detail.js");
  const slotsBranch = detailSrc.indexOf('else if (r.kind === "slots")', drawDetailStart);
  assert.ok(slotsBranch > drawDetailStart, "drawDetailPane must handle r.kind === 'slots'");
});

test("panels.js resolvePanelSurfaces matches desktop customize.rs", () => {
  const panelsSrc = fs.readFileSync(path.join(WEB_JS, "panels.js"), "utf8");
  const custRs = fs.readFileSync(CUST_RS, "utf8");
  const resolvePanelSurfaces = extractResolvePanelSurfaces(panelsSrc);

  // Surface::Top includes Product Showcase and Background Defocus in both Desktop and Web.
  assert.match(custRs, /"product showcase"/);
  assert.match(custRs, /"background defocus"/);
  assert.match(panelsSrc, /"product showcase"/);
  assert.match(panelsSrc, /"background defocus"/);

  // Cinema Line (hasC6): C5, C6, C7 move to Top.
  const fxControls = [
    { row: { name: "Custom Key (Still): Custom Button 1" }, surface: "Front" },
    { row: { name: "Custom Key (Still): Custom Button 5" }, surface: "Front" },
    { row: { name: "Custom Key (Still): Custom Button 6" }, surface: "Rear" },
    { row: { name: "Custom Key (Still): Custom Button 7" }, surface: "Rear" },
  ];
  resolvePanelSurfaces(fxControls);
  assert.deepEqual(
    fxControls.map((c) => c.surface),
    ["Front", "Top", "Top", "Top"],
  );

  // Top-C1/C2 pro body (MOVIE/C1 after C3/C4): C1 stays on Top.
  const proControls = [
    { row: { name: "Custom Key (Still): AEL Button" }, surface: "Rear" },
    { row: { name: "Custom Key (Still): Custom Button 3" }, surface: "Rear" },
    { row: { name: "Custom Key (Still): Custom Button 1" }, surface: "Rear" },
    { row: { name: "Custom Key (Still): MOVIE Button" }, surface: "Rear" },
  ];
  resolvePanelSurfaces(proControls);
  assert.deepEqual(
    proControls.map((c) => c.surface),
    ["Rear", "Rear", "Top", "Top"],
  );

  // Standard body (MOVIE/C1 before C3/C4): C1 & MOVIE stay on Rear.
  const stdControls = [
    { row: { name: "Custom Key (Still): AEL Button" }, surface: "Rear" },
    { row: { name: "Custom Key (Still): MOVIE Button" }, surface: "Top" },
    { row: { name: "Custom Key (Still): Custom Button 1" }, surface: "Top" },
    { row: { name: "Custom Key (Still): Custom Button 3" }, surface: "Rear" },
  ];
  resolvePanelSurfaces(stdControls);
  assert.deepEqual(
    stdControls.map((c) => c.surface),
    ["Rear", "Rear", "Rear", "Rear"],
  );

  // Playback Filter Condition hides Rating Set(Custom Key) and is valid rating ... selecting in internalFlags.
  assert.match(panelsSrc, /rating set\(custom key\)/);
  assert.match(panelsSrc, /is valid rating.*selecting/s);
});

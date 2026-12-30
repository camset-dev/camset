import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WEB_JS = path.resolve(HERE, "..", "js");

function extractHumanizeDisplayTitle(detailSrc) {
  const start = detailSrc.indexOf("function humanizeDisplayTitle(name) {");
  assert.ok(start >= 0, "humanizeDisplayTitle not found in detail.js");
  const end = detailSrc.indexOf("\n}\n", start);
  assert.ok(end > start, "humanizeDisplayTitle closing brace not found in detail.js");
  return new Function(`${detailSrc.slice(start, end + 2)}\nreturn humanizeDisplayTitle;`)();
}

test("humanizeDisplayTitle strips generic copy suffixes and definitions carry display_name", () => {
  const detailSrc = fs.readFileSync(path.join(WEB_JS, "detail.js"), "utf8");
  const humanize = extractHumanizeDisplayTitle(detailSrc);

  for (const [input, expected] of [
    ["ISO (copy)", "ISO"],
    ["Focus Area (horizontal, copy)", "Focus Area (horizontal)"],
  ]) {
    assert.equal(humanize(input), expected, `humanizeDisplayTitle(${JSON.stringify(input)})`);
  }

  const defsDir = path.resolve(HERE, "..", "..", "definitions");
  const byName = new Map();
  for (const file of fs.readdirSync(defsDir).filter((f) => f.endsWith(".json"))) {
    const def = JSON.parse(fs.readFileSync(path.join(defsDir, file), "utf8"));
    for (const s of def.settings || []) {
      if (s.display_name) byName.set(s.name, s.display_name);
    }
  }
  const cases = [
    ["Exposure mode stored in the memory (P/A/S/M), the value the camera recalls", "Memory Recall Exposure Mode (P/A/S/M)"],
    ["Exposure mode last registered to a memory slot (P/A/S/M)", "Last Registered Exposure Mode (P/A/S/M)"],
    ["Finder Frame Rate (memory sets)", "Finder Frame Rate (Memory Recall)"],
    ["Focus Area remembered (horizontal)", "Focus Area (Horizontal)"],
    ["Custom area remembered (vertical)", "Registered AF Area (Vertical)"],
    ["File Format (one slot)", "File Format (Single / Simult.)"],
    ["Playback Filter Condition: Date (box)", "Playback Filter Condition: Date"],
  ];
  for (const [raw, expected] of cases) {
    if (byName.has(raw)) {
      assert.equal(byName.get(raw), expected, `display_name for ${JSON.stringify(raw)}`);
    }
  }
  assert.ok(byName.size > 0, "expected shipped definitions to emit display_name");
});

test("Batch 3 plain terminology and Proof viewer gating across web JS", () => {
  const detailSrc = fs.readFileSync(path.join(WEB_JS, "detail.js"), "utf8");
  const frameSrc = fs.readFileSync(path.join(WEB_JS, "frame.js"), "utf8");
  const pagesSrc = fs.readFileSync(path.join(WEB_JS, "pages.js"), "utf8");
  const compareSrc = fs.readFileSync(path.join(WEB_JS, "compare.js"), "utf8");
  const windowsSrc = fs.readFileSync(path.join(WEB_JS, "windows.js"), "utf8");

  // drawDetailPane collapses copy_note behind a "?" / "Hide" toggle when copy_badge.kind !== "out_of_step".
  const drawDetailStart = detailSrc.indexOf("function drawDetailPane");
  assert.ok(drawDetailStart >= 0);
  const drawDetailBody = detailSrc.slice(drawDetailStart);
  assert.match(drawDetailBody, /collapsibleNote\s*=\s*!!\([^)]*copy_badge\.kind\s*!==\s*"out_of_step"/);
  assert.match(drawDetailBody, /hidden:\s*collapsibleNote/);
  assert.match(drawDetailBody, /class:\s*"small copy-info-btn"/);
  assert.match(drawDetailBody, /infoBtn\.textContent\s*=\s*infoOpen\s*\?\s*"Hide"\s*:\s*"\?"/);
  assert.match(drawDetailBody, /"Unlock unverified settings"/);
  assert.doesNotMatch(detailSrc, /Unlock unproved edits/);

  // frame.js: Other memories + Unlock unverified settings.
  assert.match(frameSrc, /"Other memories"/);
  assert.doesNotMatch(frameSrc, /"Other sets"/);
  assert.match(frameSrc, /"Unlock unverified settings"/);
  assert.doesNotMatch(frameSrc, /"Unlock unproved edits"/);

  // pages.js: Shooting Mode:, Load into Live, Live Settings (Baseline), chars instead of B, raw code gating.
  assert.match(pagesSrc, /"Shooting Mode:"/);
  assert.doesNotMatch(pagesSrc, /"Bank:"/);
  assert.match(pagesSrc, /"Load into Live"/);
  assert.doesNotMatch(pagesSrc, /"Recall → Live"/);
  assert.match(pagesSrc, /"Live Settings \(Baseline\)"/);
  assert.doesNotMatch(pagesSrc, /\/\$\{f\.max_bytes\} B`/);
  assert.doesNotMatch(pagesSrc, /\/\$\{maxBytes\} B`/);
  assert.match(pagesSrc, /showRawFtp \? `\$\{lbl\}  \[\$\{v\}\]` : lbl/);

  // compare.js: non-dial preset switching when has_dial === false (dynamic dialRange).
  assert.match(compareSrc, /const hasModeDial = j\.has_dial !== false;/);
  assert.match(compareSrc, /`Live vs \$\{dialRange\}`/);
  assert.match(compareSrc, /`Memories \$\{dialRange\}`/);

  // windows.js: Proof viewer gated behind p.expert, FTP wording uses characters & FTPSET.DAT.
  assert.match(windowsSrc, /\(p\.expert && s\.proof_viewer\) \? setCard\("Proof viewer"/);
  assert.match(windowsSrc, /"Password must be at most 256 characters\."/);
  assert.match(windowsSrc, /"Choose a password to encrypt this Sony FTP settings file \(FTPSET\.DAT\):"/);
});

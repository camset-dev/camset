import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";

const viewerHtmlPath = process.argv[2];
assert.ok(viewerHtmlPath && fs.existsSync(viewerHtmlPath), `Viewer HTML path missing or not found: ${viewerHtmlPath}`);

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function findHeadlessShellBinary() {
  const exe = process.platform === "win32" ? "chrome-headless-shell.exe" : "chrome-headless-shell";
  const pathDirs = (process.env.PATH || "").split(path.delimiter).filter(Boolean);
  for (const dir of pathDirs) {
    const full = path.join(dir, exe);
    if (fs.existsSync(full)) return full;
  }
  const home = os.homedir();
  const roots = [
    process.env.XDG_CACHE_HOME && path.join(process.env.XDG_CACHE_HOME, "camset", "browsers", "chrome-headless-shell"),
    path.join(home, ".cache", "camset", "browsers", "chrome-headless-shell"),
    path.join(home, ".cache", "puppeteer", "chrome-headless-shell"),
    path.join(home, "Library", "Caches", "ms-playwright"),
    process.env.XDG_CACHE_HOME && path.join(process.env.XDG_CACHE_HOME, "ms-playwright"),
  ];
  if (process.platform === "win32" && process.env.LOCALAPPDATA) {
    roots.push(
      path.join(process.env.LOCALAPPDATA, "camset", "browsers", "chrome-headless-shell"),
      path.join(process.env.LOCALAPPDATA, "ms-playwright"),
    );
  }
  const found = [];
  const walk = (dir, depth) => {
    if (depth > 4) return;
    let entries;
    try {
      entries = fs.readdirSync(dir, { withFileTypes: true });
    } catch {
      return;
    }
    for (const ent of entries) {
      const full = path.join(dir, ent.name);
      if (ent.isDirectory()) {
        walk(full, depth + 1);
      } else if (ent.isFile() && ent.name === exe) {
        try {
          if (process.platform !== "win32") fs.accessSync(full, fs.constants.X_OK);
          const stat = fs.statSync(full);
          found.push({ path: full, mtimeMs: stat.mtimeMs });
        } catch {}
      }
    }
  };
  for (const root of new Set(roots.filter(Boolean))) {
    walk(root, 0);
  }
  found.sort((a, b) => (b.mtimeMs - a.mtimeMs) || b.path.localeCompare(a.path));
  return found[0]?.path || null;
}

function findChromeBinary() {
  if (process.env.CHROME_BIN && fs.existsSync(process.env.CHROME_BIN)) {
    return process.env.CHROME_BIN;
  }
  const headlessShell = findHeadlessShellBinary();
  if (headlessShell) return headlessShell;
  const candidates = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "/usr/bin/microsoft-edge",
    "/usr/bin/microsoft-edge-stable",
  ];
  if (process.platform === "win32") {
    const roots = [process.env.ProgramFiles, process.env["ProgramFiles(x86)"], process.env.LOCALAPPDATA].filter(Boolean);
    for (const root of roots) {
      candidates.push(
        path.join(root, "Google", "Chrome", "Application", "chrome.exe"),
        path.join(root, "Chromium", "Application", "chrome.exe"),
        path.join(root, "Microsoft", "Edge", "Application", "msedge.exe"),
      );
    }
  }
  for (const p of candidates.filter(Boolean)) {
    if (fs.existsSync(p)) return p;
  }
  const pathDirs = (process.env.PATH || "").split(path.delimiter).filter(Boolean);
  const pathBins =
    process.platform === "win32"
      ? ["chrome.exe", "chromium.exe", "msedge.exe"]
      : ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "microsoft-edge-stable"];
  for (const dir of pathDirs) {
    for (const bin of pathBins) {
      const full = path.join(dir, bin);
      if (fs.existsSync(full)) return full;
    }
  }
  return null;
}

const CdpWebSocket =
  process.env.CAMSET_FORCE_FALLBACK_WS !== "1" && typeof globalThis.WebSocket === "function"
    ? globalThis.WebSocket
    : class MinimalCdpWebSocket extends EventTarget {
        static CONNECTING = 0;
        static OPEN = 1;
        static CLOSING = 2;
        static CLOSED = 3;

        constructor(url) {
          super();
          const parsed = new URL(url);
          this.readyState = MinimalCdpWebSocket.CONNECTING;
          this._socket = null;
          this._buf = Buffer.alloc(0);
          this._fragments = [];
          this._fragOpcode = 0;
          this._closeFired = false;
          const key = crypto.randomBytes(16).toString("base64");
          const expectedAccept = crypto.createHash("sha1").update(`${key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest("base64");
          const req = http.request({
            hostname: parsed.hostname,
            port: Number(parsed.port) || 80,
            path: `${parsed.pathname}${parsed.search}`,
            method: "GET",
            headers: {
              Connection: "Upgrade",
              Upgrade: "websocket",
              "Sec-WebSocket-Key": key,
              "Sec-WebSocket-Version": "13",
            },
          });
          this._req = req;
          req.on("response", (res) => {
            res.resume();
            req.destroy();
            if (!this._closeFired) this._fail(new Error(`WebSocket handshake failed: HTTP ${res.statusCode}`));
          });
          req.on("error", (err) => {
            if (!this._closeFired) this._fail(err);
          });
          req.on("upgrade", (res, socket, head) => {
            this._req = null;
            if (String(res.headers["sec-websocket-accept"] || "") !== expectedAccept) {
              socket.destroy();
              this._fail(new Error("WebSocket handshake rejected: bad Sec-WebSocket-Accept"));
              return;
            }
            this._socket = socket;
            socket.on("data", (chunk) => this._onData(chunk));
            socket.on("error", (err) => {
              if (!this._closeFired) this._fail(err);
            });
            socket.on("close", () => this._finishClose());
            this.readyState = MinimalCdpWebSocket.OPEN;
            this.dispatchEvent(new Event("open"));
            if (head?.length) setImmediate(() => { if (this._socket && !this._closeFired) this._onData(head); });
          });
          req.end();
        }
        send(data) {
          const payload = Buffer.isBuffer(data) ? data : Buffer.from(String(data), "utf8");
          const len = payload.length;
          let header;
          if (len < 126) header = Buffer.from([0x81, 0x80 | len]);
          else if (len <= 0xffff) {
            header = Buffer.allocUnsafe(4);
            header[0] = 0x81;
            header[1] = 0x80 | 126;
            header.writeUInt16BE(len, 2);
          } else {
            header = Buffer.allocUnsafe(10);
            header[0] = 0x81;
            header[1] = 0x80 | 127;
            header.writeBigUInt64BE(BigInt(len), 2);
          }
          const mask = crypto.randomBytes(4);
          const masked = Buffer.allocUnsafe(len);
          for (let i = 0; i < len; i++) masked[i] = payload[i] ^ mask[i & 3];
          this._socket.write(Buffer.concat([header, mask, masked]));
        }
        close() {
          if (this.readyState >= MinimalCdpWebSocket.CLOSING) return;
          this.readyState = MinimalCdpWebSocket.CLOSING;
          this._socket?.end();
          setTimeout(() => { if (!this._closeFired) this._socket?.destroy(); }, 200).unref();
        }
        _onData(chunk) {
          this._buf = this._buf.length ? Buffer.concat([this._buf, chunk]) : chunk;
          while (this._buf.length >= 2) {
            const b0 = this._buf[0], b1 = this._buf[1];
            const fin = (b0 & 0x80) !== 0, opcode = b0 & 0x0f, masked = (b1 & 0x80) !== 0;
            let payloadLen = b1 & 0x7f, offset = 2;
            if (payloadLen === 126) {
              if (this._buf.length < 4) break;
              payloadLen = this._buf.readUInt16BE(2);
              offset = 4;
            } else if (payloadLen === 127) {
              if (this._buf.length < 10) break;
              payloadLen = Number(this._buf.readBigUInt64BE(2));
              offset = 10;
            }
            const maskLen = masked ? 4 : 0;
            if (this._buf.length < offset + maskLen + payloadLen) break;
            let payload = this._buf.subarray(offset + maskLen, offset + maskLen + payloadLen);
            if (masked) {
              const mk = this._buf.subarray(offset, offset + 4);
              const u = Buffer.allocUnsafe(payloadLen);
              for (let i = 0; i < payloadLen; i++) u[i] = payload[i] ^ mk[i & 3];
              payload = u;
            }
            this._buf = this._buf.subarray(offset + maskLen + payloadLen);
            if (opcode === 0x8) { this._finishClose(); break; }
            if (opcode === 0x9 || opcode === 0xa) continue;
            if (opcode !== 0x0) { this._fragOpcode = opcode; this._fragments = [Buffer.from(payload)]; }
            else this._fragments.push(Buffer.from(payload));
            if (fin) {
              const full = this._fragments.length === 1 ? this._fragments[0] : Buffer.concat(this._fragments);
              const mo = this._fragOpcode;
              this._fragments = [];
              this._fragOpcode = 0;
              const ev = new Event("message");
              ev.data = mo === 0x1 ? full.toString("utf8") : full;
              this.dispatchEvent(ev);
            }
          }
        }
        _fail(err) {
          const ev = new Event("error");
          ev.error = err;
          this.dispatchEvent(ev);
          this._finishClose();
        }
        _finishClose() {
          if (this._closeFired) return;
          this._closeFired = true;
          this.readyState = MinimalCdpWebSocket.CLOSED;
          this.dispatchEvent(new Event("close"));
        }
      };

async function httpGetJson(url) {
  return new Promise((resolve, reject) => {
    const req = http.get(url, (res) => {
      const chunks = [];
      res.on("data", (c) => chunks.push(c));
      res.on("end", () => {
        try {
          resolve(JSON.parse(Buffer.concat(chunks).toString("utf8")));
        } catch (err) {
          reject(err);
        }
      });
    });
    req.on("error", reject);
  });
}

async function httpPutJson(url) {
  return new Promise((resolve, reject) => {
    const req = http.request(url, { method: "PUT" }, (res) => {
      const chunks = [];
      res.on("data", (c) => chunks.push(c));
      res.on("end", () => {
        try {
          resolve(JSON.parse(Buffer.concat(chunks).toString("utf8")));
        } catch (err) {
          reject(err);
        }
      });
    });
    req.on("error", reject);
    req.end();
  });
}

async function launchHeadlessChrome(chromeBin) {
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "camset-pv-chrome-"));
  const isHeadlessShell = /^chrome-headless-shell(?:\.exe)?$/i.test(path.basename(chromeBin));
  const proc = spawn(
    chromeBin,
    [
      isHeadlessShell ? "--headless" : "--headless=new",
      "--disable-gpu",
      "--no-first-run",
      "--no-default-browser-check",
      "--no-sandbox",
      "--disable-dev-shm-usage",
      "--disable-extensions",
      "--disable-background-networking",
      "--disable-sync",
      "--no-service-autorun",
      "--password-store=basic",
      "--remote-debugging-port=0",
      `--user-data-dir=${userDataDir}`,
      "about:blank",
    ],
    { stdio: ["ignore", "pipe", "pipe"] },
  );
  const exitPromise = new Promise((resolve) => proc.once("exit", resolve));
  let ws = null;
  let cdp = null;
  const errors = [];

  const stop = async () => {
    if (cdp) {
      await Promise.race([cdp("Browser.close").catch(() => {}), sleep(1_500)]);
    }
    try { ws?.close(); } catch {}
    if (proc.exitCode === null) {
      const graceful = await Promise.race([exitPromise.then(() => true), sleep(1_000).then(() => false)]);
      if (!graceful && proc.exitCode === null) {
        proc.kill(process.platform === "win32" ? undefined : "SIGTERM");
        const stopped = await Promise.race([exitPromise.then(() => true), sleep(2_000).then(() => false)]);
        if (!stopped && proc.exitCode === null) {
          proc.kill("SIGKILL");
          await Promise.race([exitPromise, sleep(3_000)]);
        }
      }
    }
    try {
      fs.rmSync(userDataDir, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
    } catch {}
  };

  try {
    let stderr = "";
    const debugPort = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`Chrome did not open DevTools port in time; stderr:\n${stderr}`)), 25_000);
      proc.stderr.on("data", (chunk) => {
        stderr += chunk.toString("utf8");
        const m = stderr.match(/DevTools listening on ws:\/\/127\.0\.0\.1:(\d+)\//);
        if (m) {
          clearTimeout(timer);
          resolve(Number(m[1]));
        }
      });
      proc.once("exit", (code, sig) => {
        clearTimeout(timer);
        reject(new Error(`Chrome exited early (${code ?? sig}); stderr:\n${stderr}`));
      });
    });

    const targets = await httpGetJson(`http://127.0.0.1:${debugPort}/json/list`);
    let target = targets.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
    if (!target) {
      target = await httpPutJson(`http://127.0.0.1:${debugPort}/json/new?about:blank`);
    }
    assert.ok(target?.webSocketDebuggerUrl, "Chrome DevTools page target missing webSocketDebuggerUrl");

    ws = new CdpWebSocket(target.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("Chrome CDP WebSocket open timed out")), 25_000);
      ws.addEventListener("open", () => { clearTimeout(timer); resolve(); }, { once: true });
      ws.addEventListener("error", (ev) => { clearTimeout(timer); reject(ev.error || new Error("WebSocket error")); }, { once: true });
    });

    let nextId = 1;
    const pending = new Map();
    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(String(ev.data));
      if (msg.method === "Runtime.exceptionThrown") {
        const d = msg.params?.exceptionDetails;
        errors.push(`exception: ${d?.exception?.description || d?.text || "unknown"}`);
      } else if (msg.method === "Runtime.consoleAPICalled" && msg.params?.type === "error") {
        const args = (msg.params.args || []).map((a) => a.value ?? a.description ?? "").join(" ");
        errors.push(`console.error: ${args}`);
      }
      if (msg.id && pending.has(msg.id)) {
        const { resolve, reject } = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) reject(new Error(`CDP ${msg.error.message || JSON.stringify(msg.error)}`));
        else resolve(msg.result);
      }
    });
    ws.addEventListener("close", () => {
      for (const { reject } of pending.values()) reject(new Error("Chrome CDP WebSocket closed"));
      pending.clear();
    });

    cdp = (method, params = {}) => new Promise((resolve, reject) => {
      const id = nextId++;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });

    const evalJs = async (expression) => {
      const res = await cdp("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (res.exceptionDetails) {
        const detail = res.exceptionDetails.exception?.description || res.exceptionDetails.text || "JS exception";
        throw new Error(`Browser eval failed: ${detail}`);
      }
      return res.result?.value;
    };

    return { cdp, evalJs, errors, stop };
  } catch (err) {
    await stop();
    throw err;
  }
}

async function cdpDrag(cdp, x0, y0, dx) {
  const sx = Math.round(x0);
  const sy = Math.round(y0);
  const mx = sx + Math.round(dx / 2);
  const ex = sx + Math.round(dx);
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: sx, y: sy, button: "none", buttons: 0 });
  await cdp("Input.dispatchMouseEvent", { type: "mousePressed", x: sx, y: sy, button: "left", buttons: 1, clickCount: 1 });
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: mx, y: sy, button: "left", buttons: 1 });
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: ex, y: sy, button: "left", buttons: 1 });
  await cdp("Input.dispatchMouseEvent", { type: "mouseReleased", x: ex, y: sy, button: "left", buttons: 0, clickCount: 1 });
}

const chromeBin = findChromeBinary();
if (!chromeBin) {
  const requireBrowser =
    process.env.CAMSET_ALLOW_NO_BROWSER !== "1" &&
    (process.env.CAMSET_REQUIRE_BROWSER === "1" || Boolean(process.env.CI));
  if (requireBrowser) {
    console.error("Chromium/Chrome/Edge executable not found while running in CI (install Chrome/Chromium/Edge or set CHROME_BIN)");
    process.exit(1);
  }
  console.log("SKIP: Chromium/Chrome/Edge not found");
  process.exit(77);
}

const htmlBytes = fs.readFileSync(viewerHtmlPath);
const srv = http.createServer((req, res) => {
  res.writeHead(200, { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store" });
  res.end(htmlBytes);
});
await new Promise((resolve) => srv.listen(0, "127.0.0.1", resolve));
const { port } = srv.address();

try {
  const browser = await launchHeadlessChrome(chromeBin);
  try {
    await browser.cdp("Page.enable");
    await browser.cdp("Runtime.enable");

    // Audit 1: Wide Desktop (1480x900)
    await browser.cdp("Emulation.setDeviceMetricsOverride", {
      width: 1480,
      height: 900,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await browser.cdp("Page.navigate", { url: `http://127.0.0.1:${port}/` });

    const ready = await browser.evalJs(`(async () => {
      for (let i = 0; i < 120; i++) {
        const loading = document.getElementById("loading");
        const mainfile = document.getElementById("mainfile");
        if (!loading && mainfile && !mainfile.disabled && document.querySelectorAll("#ilist .item").length > 0) return true;
        await new Promise((r) => setTimeout(r, 50));
      }
      return false;
    })()`);
    assert.equal(ready, true, "Proof Viewer failed to finish loading menu items");

    const desktopCheck = await browser.evalJs(`(() => {
      const vw = window.innerWidth;
      const docW = document.documentElement.scrollWidth;
      const symbols = ["·","×","–","—","…","›","←","↑","→","↓","≠","⌘","▣","▲","▸","▼","▾","◆","✓","✗","🔍"];
      const seen = new Set(symbols);
      for (const ch of (document.body.textContent || "")) {
        const cp = ch.codePointAt(0);
        if (cp > 127 && !/\\s/.test(ch) && cp !== 0xfe0e && cp !== 0xfe0f) seen.add(ch);
      }
      const canvas = document.createElement("canvas");
      canvas.width = 40;
      canvas.height = 40;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      ctx.font = getComputedStyle(document.body).font;
      ctx.textBaseline = "top";
      ctx.fillStyle = "#000";
      const sig = (ch) => {
        ctx.clearRect(0, 0, 40, 40);
        ctx.fillText(ch, 4, 4);
        const data = ctx.getImageData(0, 0, 40, 40).data;
        let hasInk = false;
        for (let i = 3; i < data.length; i += 4) {
          if (data[i] > 0) { hasInk = true; break; }
        }
        return { hasInk, data };
      };
      const notdef = sig("\\u0378");
      const samePixels = (a, b) => {
        for (let i = 3; i < a.length; i += 4) {
          if (Math.abs(a[i] - b[i]) > 2) return false;
        }
        return true;
      };
      const missingGlyphs = [];
      for (const ch of seen) {
        const s = sig(ch);
        if (!s.hasInk || (notdef.hasInk && samePixels(s.data, notdef.data))) {
          missingGlyphs.push(ch + " (U+" + ch.codePointAt(0).toString(16).toUpperCase() + ")");
        }
      }
      return { vw, docW, missingGlyphs, checkedCount: seen.size };
    })()`);
    assert.ok(desktopCheck.docW <= desktopCheck.vw + 2, `Desktop overflow: ${desktopCheck.docW} > ${desktopCheck.vw}`);
    assert.deepEqual(desktopCheck.missingGlyphs, [], `Proof Viewer glyphs rendered blank or .notdef: ${desktopCheck.missingGlyphs.join(", ")}`);

    // Outer 4-pane splitter real drag (#cols .csplit[data-mcol="1"])
    const outerBefore = await browser.evalJs(`(() => {
      const sp = document.querySelector('#cols .csplit[data-mcol="1"]');
      const menu = document.getElementById("menu");
      const r = sp.getBoundingClientRect();
      const cx = r.left + r.width / 2, cy = r.top + Math.min(r.height / 2, 120);
      const hit = document.elementFromPoint(cx, cy);
      return { w: menu.getBoundingClientRect().width, cx, cy, hitOk: !!hit?.closest('.csplit[data-mcol="1"]') };
    })()`);
    assert.equal(outerBefore.hitOk, true, "Outer splitter .csplit[data-mcol=1] failed hit-test");
    await cdpDrag(browser.cdp, outerBefore.cx, outerBefore.cy, 60);
    const outerAfter = await browser.evalJs(`({
      w: document.getElementById("menu").getBoundingClientRect().width,
      docW: document.documentElement.scrollWidth,
      vw: window.innerWidth,
    })`);
    assert.ok(outerAfter.w >= outerBefore.w + 45, `Outer splitter drag did not widen #menu: ${outerBefore.w} -> ${outerAfter.w}`);
    assert.ok(outerAfter.docW <= outerAfter.vw + 2, `Outer splitter drag overflowed viewport: ${outerAfter.docW} > ${outerAfter.vw}`);

    // Inner Menu Setting | Value column grip real drag (#ihead .colgrip[data-col="1"])
    const innerBefore = await browser.evalJs(`(() => {
      const g = document.querySelector('#ihead .colgrip[data-col="1"]');
      const nm = document.querySelector('#ilist > .item > .nm');
      const r = g.getBoundingClientRect();
      const gx = r.left + r.width / 2, gy = r.top + r.height / 2;
      const hit = document.elementFromPoint(gx, gy);
      return { w: nm.getBoundingClientRect().width, gx, gy, hitOk: !!hit?.classList.contains("colgrip") };
    })()`);
    assert.equal(innerBefore.hitOk, true, "Menu #ihead .colgrip[data-col=1] failed hit-test (likely clipped)");
    await cdpDrag(browser.cdp, innerBefore.gx, innerBefore.gy, 55);
    const innerAfter = await browser.evalJs(`({
      w: document.querySelector('#ilist > .item > .nm').getBoundingClientRect().width,
    })`);
    assert.ok(innerAfter.w >= innerBefore.w + 40, `Inner #ihead colgrip drag did not widen Setting column: ${innerBefore.w} -> ${innerAfter.w}`);

    // File layout / Structure view grip
    const openedFormat = await browser.evalJs(`(async () => {
      const btn = document.getElementById("m-layout");
      if (!btn) return false;
      btn.click();
      for (let i = 0; i < 60; i++) {
        const lay = document.getElementById("lay");
        if (lay && !lay.hidden && document.querySelector("#tree .row:not(.head)")) return true;
        await new Promise((r) => setTimeout(r, 40));
      }
      return false;
    })()`);
    assert.equal(openedFormat, true, "Failed to switch Proof Viewer to File layout view");

    const treeBefore = await browser.evalJs(`(() => {
      const g = document.querySelector('#tree .row.head .colgrip[data-col="1"]');
      const headCell = document.querySelector('#tree .row.head > span:first-child');
      const r = g.getBoundingClientRect();
      const tx = r.left + r.width / 2, ty = r.top + r.height / 2;
      const hit = document.elementFromPoint(tx, ty);
      return { w: headCell.getBoundingClientRect().width, tx, ty, hitOk: !!hit?.classList.contains("colgrip") };
    })()`);
    assert.equal(treeBefore.hitOk, true, "Structure #tree .colgrip[data-col=1] failed hit-test (likely clipped)");
    await cdpDrag(browser.cdp, treeBefore.tx, treeBefore.ty, 50);
    const treeAfter = await browser.evalJs(`({
      w: document.querySelector('#tree .row.head > span:first-child').getBoundingClientRect().width,
      docW: document.documentElement.scrollWidth,
      vw: window.innerWidth,
    })`);
    assert.ok(treeAfter.w >= treeBefore.w + 35, `Structure colgrip drag did not widen Name column: ${treeBefore.w} -> ${treeAfter.w}`);
    assert.ok(treeAfter.docW <= treeAfter.vw + 2, `Structure drag overflowed viewport: ${treeAfter.docW} > ${treeAfter.vw}`);

    await browser.evalJs(`(async () => {
      document.getElementById("m-menu")?.click();
      for (let i = 0; i < 60; i++) {
        if (!document.getElementById("cols").hidden && document.querySelector("#ilist .item")) break;
        await new Promise((r) => setTimeout(r, 40));
      }
    })()`);

    // Audit 2: Tablet (1024x800)
    await browser.cdp("Emulation.setDeviceMetricsOverride", {
      width: 1024,
      height: 800,
      deviceScaleFactor: 1,
      mobile: false,
    });
    const tablet = await browser.evalJs(`(async () => {
      window.dispatchEvent(new Event("resize"));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const strip = document.querySelector(".tabstrip");
      return {
        stripDisplay: strip ? getComputedStyle(strip).display : "none",
        docW: document.documentElement.scrollWidth,
        vw: window.innerWidth,
      };
    })()`);
    assert.notEqual(tablet.stripDisplay, "none", "Expected .tabstrip visible at 1024px tablet viewport");
    assert.ok(tablet.docW <= tablet.vw + 2, `Tablet overflow: ${tablet.docW} > ${tablet.vw}`);

    // Audit 3: Mobile (390x844)
    await browser.cdp("Emulation.setDeviceMetricsOverride", {
      width: 390,
      height: 844,
      deviceScaleFactor: 1,
      mobile: true,
    });
    const mobile = await browser.evalJs(`(async () => {
      window.dispatchEvent(new Event("resize"));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const docW1 = document.documentElement.scrollWidth;
      const vw = window.innerWidth;
      const grp = document.querySelector("#glist .sel");
      if (grp) grp.click();
      await new Promise((r) => setTimeout(r, 50));
      const item = document.querySelector("#ilist .item > .nm");
      if (item) item.click();
      await new Promise((r) => setTimeout(r, 60));
      const detail = document.getElementById("detail");
      const back = detail?.querySelector(".back");
      const backVisible = !!back && getComputedStyle(back).display !== "none" && back.getBoundingClientRect().width > 0;
      const detailVisible = !!detail && getComputedStyle(detail).display !== "none" && detail.getBoundingClientRect().width > 0;
      return { vw, docW1, docW2: document.documentElement.scrollWidth, detailVisible, backVisible };
    })()`);
    assert.ok(mobile.docW1 <= mobile.vw + 2, `Mobile initial overflow: ${mobile.docW1} > ${mobile.vw}`);
    assert.ok(mobile.docW2 <= mobile.vw + 2, `Mobile detail overflow: ${mobile.docW2} > ${mobile.vw}`);
    assert.equal(mobile.detailVisible, true, "Expected #detail visible after tapping item on mobile");
    assert.equal(mobile.backVisible, true, "Expected visible .back button in mobile #detail view");

    assert.deepEqual(browser.errors, [], `Browser console/runtime errors in Proof Viewer: ${browser.errors.join("; ")}`);
    console.log(`PASS: Proof Viewer real Chromium layout, resize, glyph (${desktopCheck.checkedCount} chars), and mobile checks`);
  } finally {
    await browser.stop().catch(() => {});
  }
} finally {
  await new Promise((resolve) => srv.close(resolve));
}

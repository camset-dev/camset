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
      const tPin = document.getElementById("rail-pin");
      const gPin = document.getElementById("grp-rail-pin");
      const menuEl = document.getElementById("menu");
      const grpEl = document.getElementById("groups");
      const menusEl = document.getElementById("menus");
      const tRect = tPin.getBoundingClientRect();
      const gRect = gPin.getBoundingClientRect();
      const mRect = menuEl.getBoundingClientRect();
      const grRect = grpEl.getBoundingClientRect();
      const menusRect = menusEl && !menusEl.hidden ? menusEl.getBoundingClientRect() : null;
      return {
        vw, docW, missingGlyphs, checkedCount: seen.size,
        tState: tPin.dataset.state, gState: gPin.dataset.state,
        tHasSvg: !!tPin.querySelector("svg.rail-ico"), gHasSvg: !!gPin.querySelector("svg.rail-ico"),
        tTopRight: tRect.right >= mRect.right - 20 && (!menusRect || tRect.bottom <= menusRect.top + 8),
        gTopRight: gRect.right >= grRect.right - 20,
        sameBaseline: Math.abs(tRect.top - gRect.top) <= 2,
      };
    })()`);
    assert.ok(desktopCheck.docW <= desktopCheck.vw + 2, `Desktop overflow: ${desktopCheck.docW} > ${desktopCheck.vw}`);
    assert.deepEqual(desktopCheck.missingGlyphs, [], `Proof Viewer glyphs rendered blank or .notdef: ${desktopCheck.missingGlyphs.join(", ")}`);
    assert.equal(desktopCheck.tState, "open", "Wide desktop #rail-pin should have data-state=open");
    assert.equal(desktopCheck.gState, "open", "Wide desktop #grp-rail-pin should have data-state=open");
    assert.equal(desktopCheck.tHasSvg && desktopCheck.gHasSvg, true, "Both rail pins must render inline SVG sidebar icons");
    assert.equal(desktopCheck.tTopRight, true, "#rail-pin must sit in top-right corner of #menu above #menus");
    assert.equal(desktopCheck.gTopRight, true, "#grp-rail-pin must sit in top-right corner of #groups");
    assert.equal(desktopCheck.sameBaseline, true, "#rail-pin and #grp-rail-pin must align on the same top baseline");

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

    const expandedIcons = await browser.evalJs(`(async () => {
      document.getElementById("m-menu")?.click();
      for (let i = 0; i < 60; i++) {
        if (!document.getElementById("cols").hidden && document.querySelector("#ilist .item")) break;
        await new Promise((r) => setTimeout(r, 40));
      }
      const tabSvg = document.querySelector("#tabs button.sel svg.rail-svg")?.getBoundingClientRect();
      const ricon = document.querySelector("#tabs button.sel .ricon");
      const riconBg = ricon ? getComputedStyle(ricon).backgroundColor : "";
      const numEl = document.querySelector("#glist button.sel .num");
      const numBg = numEl ? getComputedStyle(numEl).backgroundColor : "";
      return {
        svgVis: Boolean(tabSvg && tabSvg.width >= 12 && tabSvg.height >= 12),
        riconTinted: Boolean(riconBg && riconBg !== "rgba(0, 0, 0, 0)" && riconBg !== "transparent"),
        numTinted: Boolean(numBg && numBg !== "rgba(0, 0, 0, 0)" && numBg !== "transparent"),
      };
    })()`);
    assert.equal(expandedIcons.svgVis, true, "Expanded Proof Viewer Tabs pane must keep vector SVG icons visible");
    assert.equal(expandedIcons.riconTinted, true, "Expanded Proof Viewer Tabs pane must keep color-tinted icon tiles");
    assert.equal(expandedIcons.numTinted, true, "Expanded Proof Viewer Groups pane must keep tab-tinted number badges");

    // Audit 2a: Laptop (1280x800) — progressive collapse: ONLY Tabs collapses (48px) while Groups stays open.
    await browser.cdp("Emulation.setDeviceMetricsOverride", {
      width: 1280,
      height: 800,
      deviceScaleFactor: 1,
      mobile: false,
    });
    const laptop = await browser.evalJs(`(async () => {
      window.dispatchEvent(new Event("resize"));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      return {
        tabsCompact: document.body.classList.contains("tabs-compact"),
        groupsCompact: document.body.classList.contains("groups-compact"),
        tState: document.getElementById("rail-pin")?.dataset.state,
        gState: document.getElementById("grp-rail-pin")?.dataset.state,
        sameBaseline: Math.abs(document.getElementById("rail-pin").getBoundingClientRect().top - document.getElementById("grp-rail-pin").getBoundingClientRect().top) <= 2,
        menuW: document.getElementById("menu").getBoundingClientRect().width,
        groupsW: document.getElementById("groups").getBoundingClientRect().width,
        docW: document.documentElement.scrollWidth,
        vw: window.innerWidth,
      };
    })()`);
    assert.equal(laptop.tabsCompact, true, "Expected ONLY Tabs compact at 1280px laptop viewport");
    assert.equal(laptop.groupsCompact, false, "Expected Groups to remain expanded at 1280px so subgroup names stay visible");
    assert.equal(laptop.tState, "closed", "1280px #rail-pin should have data-state=closed");
    assert.equal(laptop.gState, "open", "1280px #grp-rail-pin should have data-state=open");
    assert.equal(laptop.sameBaseline, true, "1280px collapsed #rail-pin and open #grp-rail-pin must align at identical height");
    assert.ok(laptop.menuW >= 40 && laptop.menuW <= 56, `Expected compact #menu ~48px at 1280px, got ${laptop.menuW}`);
    assert.ok(laptop.groupsW >= 150, `Expected full #groups >= 150px at 1280px, got ${laptop.groupsW}`);
    assert.ok(laptop.docW <= laptop.vw + 2, `Laptop overflow: ${laptop.docW} > ${laptop.vw}`);

    // Audit 2b: Tablet (1024x800) — BOTH Tabs (48px) and Groups (42px) auto-collapse; independent pins & inline keyboard push (no overlay).
    await browser.cdp("Emulation.setDeviceMetricsOverride", {
      width: 1024,
      height: 800,
      deviceScaleFactor: 1,
      mobile: false,
    });
    const tablet = await browser.evalJs(`(async () => {
      window.dispatchEvent(new Event("resize"));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const tabsOn = document.body.classList.contains("tabs-compact");
      const groupsOn = document.body.classList.contains("groups-compact");
      const menuW = document.getElementById("menu").getBoundingClientRect().width;
      const groupsW = document.getElementById("groups").getBoundingClientRect().width;
      const itemsLeftCompact = document.getElementById("items").getBoundingClientRect().left;
      const docWCompact = document.documentElement.scrollWidth;
      // Independent Groups pin: expands Groups inline (pushing #items right, no overlay) while Tabs stays 48px compact!
      document.getElementById("grp-rail-pin")?.click();
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const tabsStillCompact = document.body.classList.contains("tabs-compact");
      const groupsPinnedOpen = !document.body.classList.contains("groups-compact");
      const itemsLeftAfterGrpPin = document.getElementById("items").getBoundingClientRect().left;
      const menuPos = getComputedStyle(document.getElementById("menu")).position;
      const grpPos = getComputedStyle(document.getElementById("groups")).position;
      const docWGrpPin = document.documentElement.scrollWidth;
      // Collapse Groups back, then test keyboard ArrowLeft from #ilist expanding Groups inline.
      document.getElementById("grp-rail-pin")?.click();
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const firstItem = document.querySelector("#ilist .item");
      if (firstItem) firstItem.focus();
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const kbdExpandedGroups = !document.body.classList.contains("groups-compact");
      const kbdTabsStillCompact = document.body.classList.contains("tabs-compact");
      const kbdGrpState = document.getElementById("grp-rail-pin")?.dataset.state;
      const isOpaqueTop = (id) => {
        const c = getComputedStyle(document.getElementById(id)).borderTopColor;
        return c !== "rgba(0, 0, 0, 0)" && c !== "transparent";
      };
      const focusBarGroups = document.getElementById("groups").classList.contains("pane-focused") && isOpaqueTop("groups") && !isOpaqueTop("items");
      // Stepping ArrowDown inside #groups must keep #groups expanded AND keep keyboard focus on the newly selected group!
      document.getElementById("groups").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const groupsStayOpenOnStep = !document.body.classList.contains("groups-compact")
        && document.getElementById("groups").contains(document.activeElement);
      // ArrowLeft from Groups steps into Menu (focus bar moves to #menu); ArrowDown in #menu keeps BOTH #menu and cascaded #groups open!
      document.getElementById("groups").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const focusBarMenu = document.getElementById("menu").classList.contains("pane-focused") && isOpaqueTop("menu") && !isOpaqueTop("groups");
      document.getElementById("menu").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const menuStaysOpenOnStep = !document.body.classList.contains("tabs-compact")
        && !document.body.classList.contains("groups-compact")
        && document.getElementById("menu").contains(document.activeElement);
      // Step back up to the original tab before traversing Menu -> Groups -> Items -> Detail.
      document.getElementById("menu").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      document.getElementById("menu").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      document.getElementById("groups").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const focusBarItems = document.getElementById("items").classList.contains("pane-focused") && isOpaqueTop("items");
      // Step to a non-foldable item or press ArrowRight into #detail
      const leaf = [...document.querySelectorAll("#ilist .item")].find((el) => !el.textContent.trim().startsWith("▸") && !el.textContent.trim().startsWith("▾")) || document.querySelector("#ilist .item");
      if (leaf) { leaf.click(); leaf.focus(); }
      await new Promise((r) => requestAnimationFrame(r));
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const focusBarDetail = document.getElementById("detail").classList.contains("pane-focused") && isOpaqueTop("detail") && !isOpaqueTop("items");
      document.getElementById("detail").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const focusBarBackToItems = document.getElementById("items").classList.contains("pane-focused") && isOpaqueTop("items");
      // Re-open Groups via ArrowLeft so Escape test below runs cleanly.
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      // Escape collapses Groups back.
      document.getElementById("groups").dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const escRestored = document.body.classList.contains("groups-compact");
      const waitUntil = async (fn, limitMs = 1500) => {
        const deadline = Date.now() + limitMs;
        while (Date.now() < deadline) {
          if (fn()) return true;
          await new Promise((r) => setTimeout(r, 25));
        }
        return !!fn();
      };
      // Hovering #groups for 200ms expands ONLY #groups inline; leaving collapses it back after 250ms.
      document.getElementById("groups").dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      const hoverExpandedGroups = await waitUntil(() => !document.body.classList.contains("groups-compact"));
      const hoverTabsStillCompact = document.body.classList.contains("tabs-compact");
      const hoverGrpState = document.getElementById("grp-rail-pin")?.dataset.state;
      document.getElementById("groups").dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
      const hoverCollapsedBack = await waitUntil(() => document.body.classList.contains("groups-compact"));
      // Hovering parent #menu (Tabs) cascades #groups open alongside #menu for subgroup drill-down!
      document.getElementById("menu").dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      const hoverMenuExpandedBoth = await waitUntil(() => !document.body.classList.contains("tabs-compact") && !document.body.classList.contains("groups-compact"));
      document.getElementById("menu").dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
      const hoverMenuCollapsedBoth = await waitUntil(() => document.body.classList.contains("tabs-compact") && document.body.classList.contains("groups-compact"));
      return {
        tabsOn, groupsOn, menuW, groupsW, itemsLeftCompact,
        tabsStillCompact, groupsPinnedOpen, itemsLeftAfterGrpPin, menuPos, grpPos,
        kbdExpandedGroups, kbdTabsStillCompact, kbdGrpState, escRestored,
        groupsStayOpenOnStep, menuStaysOpenOnStep,
        focusBarGroups, focusBarMenu, focusBarItems, focusBarDetail, focusBarBackToItems,
        hoverExpandedGroups, hoverTabsStillCompact, hoverGrpState, hoverCollapsedBack,
        hoverMenuExpandedBoth, hoverMenuCollapsedBoth,
        docWCompact, docWGrpPin, vw: window.innerWidth,
      };
    })()`);
    assert.equal(tablet.tabsOn, true, "Expected Tabs compact at 1024px tablet viewport");
    assert.equal(tablet.groupsOn, true, "Expected Groups compact at 1024px tablet viewport");
    assert.ok(tablet.menuW >= 40 && tablet.menuW <= 56, `Expected compact #menu ~48px, got ${tablet.menuW}`);
    assert.ok(tablet.groupsW >= 36 && tablet.groupsW <= 50, `Expected compact #groups ~42px, got ${tablet.groupsW}`);
    assert.equal(tablet.tabsStillCompact, true, "Pinning Groups open must leave Tabs independently compact");
    assert.equal(tablet.groupsPinnedOpen, true, "Clicking #grp-rail-pin must expand Groups");
    assert.ok(tablet.itemsLeftAfterGrpPin > tablet.itemsLeftCompact + 100, `Expanding Groups must push #items inline: ${tablet.itemsLeftCompact} -> ${tablet.itemsLeftAfterGrpPin}`);
    assert.notEqual(tablet.menuPos, "fixed", "Tabs must push inline, never float as fixed overlay");
    assert.notEqual(tablet.grpPos, "fixed", "Groups must push inline, never float as fixed overlay");
    assert.equal(tablet.kbdExpandedGroups, true, "ArrowLeft from top-level #ilist must expand Groups inline");
    assert.equal(tablet.kbdTabsStillCompact, true, "ArrowLeft into Groups must leave Tabs compact");
    assert.equal(tablet.kbdGrpState, "temp", "Temporarily keyboard-expanded #grp-rail-pin should have data-state=temp");
    assert.equal(tablet.focusBarGroups, true, "ArrowLeft into #groups must light up #groups 2px top focus bar");
    assert.equal(tablet.groupsStayOpenOnStep, true, "ArrowDown in #groups must keep #groups expanded and focused");
    assert.equal(tablet.focusBarMenu, true, "ArrowLeft into #menu must light up #menu 2px top focus bar");
    assert.equal(tablet.menuStaysOpenOnStep, true, "ArrowDown in #menu must keep #menu and cascaded #groups open and focused");
    assert.equal(tablet.focusBarItems, true, "ArrowRight into #items must light up #items 2px top focus bar");
    assert.equal(tablet.focusBarDetail, true, "ArrowRight from leaf item must move 2px top focus bar to #detail");
    assert.equal(tablet.focusBarBackToItems, true, "ArrowLeft from #detail must move 2px top focus bar back to #items");
    assert.equal(tablet.escRestored, true, "Escape must collapse temporary Groups expansion back");
    assert.equal(tablet.hoverExpandedGroups, true, "200ms hover on #groups must expand Groups inline");
    assert.equal(tablet.hoverTabsStillCompact, true, "Hovering #groups must leave Tabs compact");
    assert.equal(tablet.hoverGrpState, "temp", "Hover-expanded #grp-rail-pin should have data-state=temp");
    assert.equal(tablet.hoverCollapsedBack, true, "Leaving #groups for 250ms must collapse Groups back");
    assert.equal(tablet.hoverMenuExpandedBoth, true, "200ms hover on parent #menu must cascade #groups open alongside #menu");
    assert.equal(tablet.hoverMenuCollapsedBoth, true, "Leaving #menu for 250ms must collapse both #menu and cascaded #groups back");
    assert.ok(tablet.docWCompact <= tablet.vw + 2, `Tablet compact overflow: ${tablet.docWCompact} > ${tablet.vw}`);
    assert.ok(tablet.docWGrpPin <= tablet.vw + 2, `Tablet Groups-pinned overflow: ${tablet.docWGrpPin} > ${tablet.vw}`);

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

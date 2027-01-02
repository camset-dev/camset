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
  const homes = new Set([os.homedir()].filter(Boolean));
  try {
    const infoHome = os.userInfo().homedir;
    if (infoHome) homes.add(infoHome);
  } catch {}
  if (process.platform === "darwin" && process.env.USER) {
    homes.add(path.join("/Users", process.env.USER));
  }
  const roots = [
    process.env.XDG_CACHE_HOME && path.join(process.env.XDG_CACHE_HOME, "camset", "browsers", "chrome-headless-shell"),
    process.env.XDG_CACHE_HOME && path.join(process.env.XDG_CACHE_HOME, "ms-playwright"),
  ];
  for (const home of homes) {
    roots.push(
      path.join(home, ".cache", "camset", "browsers", "chrome-headless-shell"),
      path.join(home, ".cache", "puppeteer", "chrome-headless-shell"),
      path.join(home, ".cache", "ms-playwright"),
      path.join(home, "Library", "Caches", "ms-playwright"),
    );
  }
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

function allowMacGuiChromeApp() {
  const isGithubHostedVm =
    process.env.GITHUB_ACTIONS === "true" &&
    process.env.GITHUB_SERVER_URL === "https://github.com" &&
    process.env.GITEA_ACTIONS !== "true";
  return (
    process.platform !== "darwin" ||
    process.env.CAMSET_ALLOW_GUI_CHROME === "1" ||
    isGithubHostedVm
  );
}

function findChromeBinary() {
  if (process.env.CHROME_BIN && fs.existsSync(process.env.CHROME_BIN)) {
    return process.env.CHROME_BIN;
  }
  const headlessShell = findHeadlessShellBinary();
  if (headlessShell) return headlessShell;
  const candidates = [];
  if (allowMacGuiChromeApp()) {
    candidates.push(
      "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
      "/Applications/Chromium.app/Contents/MacOS/Chromium",
      "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    );
  }
  candidates.push(
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "/usr/bin/microsoft-edge",
    "/usr/bin/microsoft-edge-stable",
  );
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
    { stdio: ["ignore", "pipe", "pipe"], detached: process.platform !== "win32" },
  );
  const exitPromise = new Promise((resolve) => proc.once("exit", resolve));
  let ws = null;
  let cdp = null;
  const errors = [];
  const killTree = (sig) => {
    if (process.platform === "win32") {
      try { proc.kill(); } catch {}
      return;
    }
    if (proc.pid) {
      try {
        process.kill(-proc.pid, sig);
        return;
      } catch {}
    }
    try { proc.kill(sig); } catch {}
  };

  const stop = async () => {
    if (cdp) {
      await Promise.race([cdp("Browser.close").catch(() => {}), sleep(1_500)]);
    }
    try { ws?.close(); } catch {}
    if (proc.exitCode === null) {
      const graceful = await Promise.race([exitPromise.then(() => true), sleep(1_000).then(() => false)]);
      if (!graceful && proc.exitCode === null) {
        killTree("SIGTERM");
        const stopped = await Promise.race([exitPromise.then(() => true), sleep(2_000).then(() => false)]);
        if (!stopped && proc.exitCode === null) {
          killTree("SIGKILL");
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

    await cdp("Page.bringToFront").catch(() => {});
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true }).catch(() => {});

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

async function cdpClick(cdp, x, y) {
  const px = Math.round(x);
  const py = Math.round(y);
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: px, y: py, button: "none", buttons: 0 });
  await cdp("Input.dispatchMouseEvent", { type: "mousePressed", x: px, y: py, button: "left", buttons: 1, clickCount: 1 });
  await cdp("Input.dispatchMouseEvent", { type: "mouseReleased", x: px, y: py, button: "left", buttons: 0, clickCount: 1 });
}

async function cdpKey(cdp, key, code, windowsVirtualKeyCode, { modifiers = 0, text = undefined } = {}) {
  const base = { key, code, windowsVirtualKeyCode, nativeVirtualKeyCode: windowsVirtualKeyCode, modifiers };
  await cdp("Input.dispatchKeyEvent", { ...base, type: text ? "keyDown" : "rawKeyDown", ...(text ? { text, unmodifiedText: text } : {}) });
  await cdp("Input.dispatchKeyEvent", { ...base, type: "keyUp" });
}

const chromeBin = findChromeBinary();
if (!chromeBin) {
  const requireBrowser =
    process.env.CAMSET_ALLOW_NO_BROWSER !== "1" &&
    (process.env.CAMSET_REQUIRE_BROWSER === "1" || Boolean(process.env.CI));
  if (requireBrowser) {
    const hint =
      process.platform === "darwin" && !allowMacGuiChromeApp()
        ? "chrome-headless-shell not found on macOS (install it under ~/.cache/camset/browsers/chrome-headless-shell, or set CHROME_BIN or CAMSET_ALLOW_GUI_CHROME=1; GUI .app Chrome bundles pollute the macOS Dock)"
        : "Chromium/Chrome/Edge executable not found while running in CI (install Chrome/Chromium/Edge or set CHROME_BIN)";
    console.error(hint);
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

    const desktopCheck = await browser.evalJs(`(async () => {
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
      const initTabsAuto = document.body.classList.contains("tabs-compact")
        && document.getElementById("rail-pin") && !document.getElementById("rail-pin").hidden
        && document.getElementById("rail-pin").dataset.pinned === "false"
        && document.getElementById("rail-collapse")?.hidden;
      const initGroupsAuto = document.body.classList.contains("groups-compact")
        && document.getElementById("grp-rail-pin") && !document.getElementById("grp-rail-pin").hidden
        && document.getElementById("grp-rail-pin").dataset.pinned === "false"
        && document.getElementById("grp-rail-collapse")?.hidden;
      // Pin both open explicitly to verify open-header alignment and splitter drags below.
      document.getElementById("rail-pin")?.click();
      document.getElementById("grp-rail-pin")?.click();
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const tCol = document.getElementById("rail-collapse");
      const gCol = document.getElementById("grp-rail-collapse");
      const tPin = document.getElementById("rail-pin");
      const gPin = document.getElementById("grp-rail-pin");
      const menuEl = document.getElementById("menu");
      const grpEl = document.getElementById("groups");
      const menusEl = document.getElementById("menus");
      const tcRect = tCol.getBoundingClientRect();
      const gcRect = gCol.getBoundingClientRect();
      const tRect = tPin.getBoundingClientRect();
      const gRect = gPin.getBoundingClientRect();
      const mRect = menuEl.getBoundingClientRect();
      const grRect = grpEl.getBoundingClientRect();
      const menusRect = menusEl && !menusEl.hidden ? menusEl.getBoundingClientRect() : null;
      const hexToRgb = (hex) => {
        const h = (hex || "").trim();
        if (!h.startsWith("#")) return h;
        const v = h.length === 4 ? h[1] + h[1] + h[2] + h[2] + h[3] + h[3] : h.slice(1);
        return "rgb(" + parseInt(v.slice(0, 2), 16) + ", " + parseInt(v.slice(2, 4), 16) + ", " + parseInt(v.slice(4, 6), 16) + ")";
      };
      const rootCs = getComputedStyle(document.documentElement);
      const selMutedRgb = hexToRgb(rootCs.getPropertyValue("--sel-muted"));
      const selRgb = hexToRgb(rootCs.getPropertyValue("--sel"));
      const checkTier2 = (el) => {
        if (!el) return null;
        const cs = getComputedStyle(el);
        return { bg: cs.backgroundColor, shadow: cs.boxShadow, ok: cs.backgroundColor === selMutedRgb && cs.backgroundColor !== selRgb && cs.boxShadow !== "none" };
      };
      const tier2Menu = checkTier2(document.getElementById("m-menu"));
      const tier2CameraMenu = checkTier2(menusEl && !menusEl.hidden ? menusEl.querySelector('button[aria-pressed="true"]') : null);
      return {
        vw, docW, missingGlyphs, checkedCount: seen.size,
        initTabsAuto, initGroupsAuto,
        tState: tCol.dataset.state, gState: gCol.dataset.state,
        tPinned: tPin.dataset.pinned, gPinned: gPin.dataset.pinned,
        tHasSvg: !!tCol.querySelector("svg.rail-ico"), gHasSvg: !!gCol.querySelector("svg.rail-ico"),
        menusInTopBar: !menusRect || menusRect.bottom <= mRect.top + 4,
        tTopRight: tRect.right >= mRect.right - 20,
        gTopRight: gRect.right >= grRect.right - 20,
        sameBaseline: Math.abs(tcRect.top - gcRect.top) <= 2 && Math.abs(tRect.top - gRect.top) <= 2,
        tier2Menu, tier2CameraMenu,
      };
    })()`);
    assert.ok(desktopCheck.docW <= desktopCheck.vw + 2, `Desktop overflow: ${desktopCheck.docW} > ${desktopCheck.vw}`);
    assert.deepEqual(desktopCheck.missingGlyphs, [], `Proof Viewer glyphs rendered blank or .notdef: ${desktopCheck.missingGlyphs.join(", ")}`);
    assert.equal(desktopCheck.initTabsAuto, true, "Wide desktop Tabs must default to AutoExpand until pinned");
    assert.equal(desktopCheck.initGroupsAuto, true, "Wide desktop Groups must default to AutoExpand until pinned");
    assert.equal(desktopCheck.tState, "open", "Wide desktop pinned #rail-collapse should have data-state=open");
    assert.equal(desktopCheck.gState, "open", "Wide desktop pinned #grp-rail-collapse should have data-state=open");
    assert.equal(desktopCheck.tPinned, "true", "Wide desktop pinned #rail-pin should have data-pinned=true");
    assert.equal(desktopCheck.gPinned, "true", "Wide desktop pinned #grp-rail-pin should have data-pinned=true");
    assert.equal(desktopCheck.tHasSvg && desktopCheck.gHasSvg, true, "Both rail collapse toggles must render inline SVG sidebar icons");
    assert.equal(desktopCheck.menusInTopBar, true, "#menus must sit in top bar above #menu");
    assert.equal(desktopCheck.tTopRight, true, "#rail-pin must sit in top-right corner of #menu");
    assert.equal(desktopCheck.gTopRight, true, "#grp-rail-pin must sit in top-right corner of #groups");
    assert.equal(desktopCheck.sameBaseline, true, "Menu and Groups header buttons must align on the same top baseline");
    assert.equal(desktopCheck.tier2Menu?.ok, true, `#m-menu must use 2nd-tier --sel-muted underline style, got ${JSON.stringify(desktopCheck.tier2Menu)}`);
    if (desktopCheck.tier2CameraMenu) {
      assert.equal(desktopCheck.tier2CameraMenu.ok, true, `#menus active button must use 2nd-tier --sel-muted underline style, got ${JSON.stringify(desktopCheck.tier2CameraMenu)}`);
    }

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

    // Audit 2a: Laptop (1280x800) — both Tabs and Groups default to AutoExpand until pinned.
    await browser.cdp("Emulation.setDeviceMetricsOverride", {
      width: 1280,
      height: 800,
      deviceScaleFactor: 1,
      mobile: false,
    });
    const laptop = await browser.evalJs(`(async () => {
      if (!document.getElementById("rail-pin")?.hidden && document.getElementById("rail-pin")?.dataset.pinned === "true") {
        document.getElementById("rail-pin")?.click();
      }
      if (!document.getElementById("grp-rail-pin")?.hidden && document.getElementById("grp-rail-pin")?.dataset.pinned === "true") {
        document.getElementById("grp-rail-pin")?.click();
      }
      localStorage.removeItem("camset-viewer-tabs-mode");
      localStorage.removeItem("camset-viewer-groups-mode");
      window.dispatchEvent(new Event("resize"));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const tabsCompact = document.body.classList.contains("tabs-compact");
      const groupsCompact = document.body.classList.contains("groups-compact");
      const pinBtn = document.getElementById("rail-pin");
      const gPinBtn = document.getElementById("grp-rail-pin");
      const gDefaultAuto = Boolean(gPinBtn && !gPinBtn.hidden && gPinBtn.dataset.pinned === "false" && document.getElementById("grp-rail-collapse")?.hidden);
      const tabsDefaultAuto = Boolean(pinBtn && !pinBtn.hidden && pinBtn.dataset.pinned === "false" && document.getElementById("rail-collapse")?.hidden);
      const sameBaseline = Math.abs(pinBtn.getBoundingClientRect().top - gPinBtn.getBoundingClientRect().top) <= 2;
      const menuW = document.getElementById("menu").getBoundingClientRect().width;
      const groupsW = document.getElementById("groups").getBoundingClientRect().width;
      const docW = document.documentElement.scrollWidth;
      const vw = window.innerWidth;

      // Responsive Push (>= 1100px): verify #pv-rail-ctx (ArrowDown + Escape restore) on #rail-pin,
      // confirm Pinned collapsed sets #rail-collapse data-state="closed", then switch back to AutoExpand
      // and verify 200ms hover pushes #items inline (position: relative, boxShadow: none) and focuses active tab,
      // and 250ms leave closes and restores prior focus.
      const waitUntil = async (fn, limitMs = 1500) => {
        const deadline = Date.now() + limitMs;
        while (Date.now() < deadline) {
          if (fn()) return true;
          await new Promise((r) => setTimeout(r, 25));
        }
        return !!fn();
      };
      const colBtn = pinBtn;
      colBtn.focus();
      colBtn.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const ctx = document.getElementById("pv-rail-ctx");
      const ctxFirst = document.activeElement;
      ctxFirst?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true, cancelable: true }));
      const ctxMoved = document.activeElement !== ctxFirst && !!ctx?.contains(document.activeElement);
      document.activeElement?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const ctxEscRestored = !document.getElementById("pv-rail-ctx") && document.activeElement === colBtn;

      colBtn.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const pinColOpt = [...(document.getElementById("pv-rail-ctx")?.querySelectorAll("button") || [])].find((b) => b.textContent.includes("Pinned collapsed"));
      pinColOpt?.click();
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const tState = document.getElementById("rail-collapse")?.dataset.state;

      document.getElementById("rail-collapse").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const autoBtn = [...(document.getElementById("pv-rail-ctx")?.querySelectorAll("button") || [])].find((b) => b.textContent.includes("Expandable (flyout)"));
      autoBtn?.click();
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const unlockHover = (x0 = 260, y0 = 220, x1 = 20, y1 = 220) => {
        document.dispatchEvent(new PointerEvent("pointermove", { clientX: x0, clientY: y0, bubbles: true }));
        document.dispatchEvent(new PointerEvent("pointermove", { clientX: x1, clientY: y1, bubbles: true }));
      };
      const itemsEl = document.getElementById("items");
      const prevFocusEl = document.getElementById("detail");
      prevFocusEl?.focus();
      const itemsLeftBeforePush = itemsEl.getBoundingClientRect().left;
      const menuEl = document.getElementById("menu");
      unlockHover(260, 220, 20, 220);
      menuEl.dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      const pushOpened = await waitUntil(() => document.body.classList.contains("tabs-flyout-open"));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const menuCs = getComputedStyle(menuEl);
      const pushInline = menuCs.position === "relative" && menuCs.boxShadow === "none";
      const pushShiftedItems = itemsEl.getBoundingClientRect().left > itemsLeftBeforePush + 100;
      const pushDidNotStealFocus = document.activeElement === prevFocusEl;
      menuEl.dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
      const pushClosed = await waitUntil(() => !document.body.classList.contains("tabs-flyout-open"));
      const pushKeptFocus = document.activeElement === prevFocusEl;

      // Hovering AutoExpand #menu while #m-menu in #top holds focus must expand visually without stealing #top focus.
      const topMenuBtn = document.getElementById("m-menu");
      topMenuBtn?.focus();
      unlockHover(260, 220, 24, 220);
      menuEl.dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      await new Promise((r) => setTimeout(r, 260));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const hoverKeptTopFocus = document.activeElement?.id === "m-menu";
      menuEl.dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
      await waitUntil(() => !document.body.classList.contains("tabs-flyout-open"));

      // Top-bar roving toolbar: ArrowUp from first #tabs button enters #top, ArrowRight roves, F6 toggles back.
      const prevMenuBtnName = document.querySelector('#menus button[aria-pressed="true"]')?.dataset.menu || "";
      const firstTab = document.querySelector("#tabs button.sel");
      firstTab?.focus();
      firstTab?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true, cancelable: true }));
      const enteredTop = !!document.activeElement?.closest("#top");
      const topFirst = document.activeElement;
      topFirst?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true }));
      const topMoved = document.activeElement !== topFirst && !!document.activeElement?.closest("#top");
      document.activeElement?.dispatchEvent(new KeyboardEvent("keydown", { key: "F6", bubbles: true, cancelable: true }));
      // If ArrowRight switched #menus (rebuilding #tabs), focus returns to the fresh active #tabs button (not the detached node).
      const f6Returned = document.activeElement === firstTab || !!document.activeElement?.closest("#menu #tabs");
      if (prevMenuBtnName) {
        const restoreMenu = [...document.querySelectorAll("#menus button[data-menu]")].find((b) => b.dataset.menu === prevMenuBtnName);
        if (restoreMenu && restoreMenu.getAttribute("aria-pressed") !== "true") restoreMenu.click();
      }

      // #pv-guide-tabs ArrowLeft / ArrowRight switching in real Chromium (defaults to Brief = index 0)
      const guideTabs = [...document.querySelectorAll("#pv-guide-tabs button[data-hmode]")];
      const guideStart = guideTabs.findIndex((b) => b.getAttribute("aria-selected") === "true");
      guideTabs[guideStart]?.focus();
      guideTabs[guideStart]?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true }));
      const guideAfterRight = guideTabs.findIndex((b) => b.getAttribute("aria-selected") === "true");
      // Restore Brief default
      guideTabs[0]?.click();

      // .item.off[aria-current="true"] must NOT render muted grey on Sony-orange selection
      const offRow = document.querySelector("#ilist .item.off:not(.foldable)") || document.querySelector("#ilist .item.off");
      let offContrastOk = true;
      if (offRow) {
        const wasFoldable = offRow.classList.contains("foldable");
        const prevItem = offRow.getAttribute("aria-current");
        offRow.click();
        await new Promise((r) => requestAnimationFrame(r));
        const activeOff = document.querySelector("#ilist .item[aria-current='true']");
        const nm = activeOff?.querySelector(".nm");
        const muted = getComputedStyle(document.documentElement).getPropertyValue("--muted").trim();
        offContrastOk = nm ? getComputedStyle(nm).color !== muted : true;
        const selInk = getComputedStyle(document.documentElement).getPropertyValue("--sel-ink").trim();
        if (nm && selInk.startsWith("#")) {
          const hex = selInk.slice(1);
          const want = "rgb(" + parseInt(hex.slice(0, 2), 16) + ", " + parseInt(hex.slice(2, 4), 16) + ", " + parseInt(hex.slice(4, 6), 16) + ")";
          const paneFocused = document.getElementById("items")?.classList.contains("pane-focused");
          if (paneFocused) offContrastOk = getComputedStyle(nm).color === want;
        }
        if (wasFoldable && activeOff) activeOff.click();
        if (prevItem === "false") {
          const firstNonFold = document.querySelector("#ilist .item:not(.foldable)");
          if (firstNonFold) firstNonFold.click();
        }
      }

      // Reset Tabs rail pref back to default ("auto") so tablet audit starts clean.
      const colAfter = !document.getElementById("rail-collapse")?.hidden ? document.getElementById("rail-collapse") : document.getElementById("rail-pin");
      colAfter?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const autoResetOpt = [...(document.getElementById("pv-rail-ctx")?.querySelectorAll("button") || [])].find((b) => b.textContent.includes("Expandable (flyout)"));
      autoResetOpt?.click();
      localStorage.removeItem("camset-viewer-tabs-mode");
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));

      return {
        tabsCompact, groupsCompact, tabsDefaultAuto, gDefaultAuto, tState, sameBaseline, menuW, groupsW, docW, vw,
        ctxMoved, ctxEscRestored, pushOpened, pushInline, pushShiftedItems, pushDidNotStealFocus, pushClosed, pushKeptFocus, hoverKeptTopFocus,
        enteredTop, topMoved, f6Returned, guideChanged: guideStart === 0 && guideAfterRight === 1, offContrastOk,
      };
    })()`);
    assert.equal(laptop.tabsCompact, true, "Expected Tabs compact by default at 1280px laptop viewport");
    assert.equal(laptop.groupsCompact, true, "Expected Groups compact (AutoExpand) by default at 1280px laptop viewport");
    assert.equal(laptop.tabsDefaultAuto, true, "Expected 1280px Tabs to default to AutoExpand");
    assert.equal(laptop.gDefaultAuto, true, "Expected 1280px Groups to default to AutoExpand");
    assert.equal(laptop.tState, "closed", "1280px Pinned collapsed #rail-collapse should have data-state=closed");
    assert.equal(laptop.sameBaseline, true, "1280px #rail-pin and #grp-rail-pin must align at identical height");
    assert.ok(laptop.menuW >= 40 && laptop.menuW <= 56, `Expected compact #menu ~48px at 1280px, got ${laptop.menuW}`);
    assert.ok(laptop.groupsW >= 36 && laptop.groupsW <= 52, `Expected compact #groups ~42px at 1280px, got ${laptop.groupsW}`);
    assert.ok(laptop.docW <= laptop.vw + 2, `Laptop overflow: ${laptop.docW} > ${laptop.vw}`);
    assert.equal(laptop.ctxMoved, true, "#pv-rail-ctx ArrowDown must move focus inside context menu");
    assert.equal(laptop.ctxEscRestored, true, "#pv-rail-ctx Escape must close and restore anchor focus");
    assert.equal(laptop.pushOpened, true, "200ms hover on AutoExpand #menu at 1280px must open tabs-flyout-open");
    assert.equal(laptop.pushInline, true, "Responsive Push at 1280px must keep #menu position:relative and box-shadow:none");
    assert.equal(laptop.pushShiftedItems, true, "Responsive Push at 1280px must widen track so #items slides right inline");
    assert.equal(laptop.pushDidNotStealFocus, true, "200ms hover-open must never steal focus from active workspace element");
    assert.equal(laptop.pushClosed, true, "250ms leave must close hover-expanded #menu");
    assert.equal(laptop.pushKeptFocus, true, "250ms leave must keep prior focus intact");
    assert.equal(laptop.hoverKeptTopFocus, true, "200ms hover on AutoExpand #menu must not steal focus from #top (#m-menu)");
    assert.equal(laptop.enteredTop, true, "ArrowUp from first #tabs item must enter #top");
    assert.equal(laptop.topMoved, true, "ArrowRight inside #top must rove to next enabled control");
    assert.equal(laptop.f6Returned, true, "F6 inside #top must return focus to prior workspace element");
    assert.equal(laptop.guideChanged, true, "#pv-guide-tabs ArrowRight must switch from Brief to Detailed");
    assert.equal(laptop.offContrastOk, true, "Selected .item.off must use --sel-ink instead of --muted grey");

    // Audit 2b: Tablet (1024x800) — BOTH Tabs (48px) and Groups (42px) default to AutoExpand;
    // test AutoExpand default, pin Groups open, collapse to PinnedCollapsed, and verify zero-shift flyouts (ΔX == 0 on #items).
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
      const defaultAuto = Boolean(
        !document.getElementById("rail-pin")?.hidden
        && document.getElementById("rail-pin")?.dataset.pinned === "false"
        && document.getElementById("rail-collapse")?.hidden
        && !document.getElementById("grp-rail-pin")?.hidden
        && document.getElementById("grp-rail-pin")?.dataset.pinned === "false"
        && document.getElementById("grp-rail-collapse")?.hidden
      );
      const menuW = document.getElementById("menu").getBoundingClientRect().width;
      const groupsW = document.getElementById("groups").getBoundingClientRect().width;
      const itemsLeftCompact = document.getElementById("items").getBoundingClientRect().left;
      const docWCompact = document.documentElement.scrollWidth;
      // Independent Groups pin via #grp-rail-pin (visible in AutoExpand): expands Groups inline (pushing #items right) while Tabs stays 48px compact!
      document.getElementById("grp-rail-pin")?.click();
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const tabsStillCompact = document.body.classList.contains("tabs-compact");
      const groupsPinnedOpen = !document.body.classList.contains("groups-compact");
      const itemsLeftAfterGrpPin = document.getElementById("items").getBoundingClientRect().left;
      const docWGrpPin = document.documentElement.scrollWidth;
      // Collapse Groups to PinnedCollapsed via #grp-rail-collapse, and switch Tabs to PinnedCollapsed via #pv-rail-ctx.
      document.getElementById("grp-rail-collapse")?.click();
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const setModeViaCtx = async (btnId, labelPart) => {
        document.getElementById(btnId)?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
        await new Promise((r) => requestAnimationFrame(r));
        const ctx = document.getElementById("pv-rail-ctx");
        const target = [...(ctx?.querySelectorAll("button") || [])].find((b) => b.textContent.includes(labelPart));
        if (!target) return false;
        target.click();
        await new Promise((r) => requestAnimationFrame(r));
        return !document.getElementById("pv-rail-ctx");
      };
      await setModeViaCtx("rail-pin", "Pinned collapsed");
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      // In PinnedCollapsed, ArrowLeft moves 2px top focus bar across panes WITHOUT opening flyouts.
      const firstItem = document.querySelector("#ilist .item");
      if (firstItem) firstItem.focus();
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const colNoFlyoutGrp = !document.body.classList.contains("groups-flyout-open");
      const isOpaqueTop = (id) => {
        const c = getComputedStyle(document.getElementById(id)).borderTopColor;
        return c !== "rgba(0, 0, 0, 0)" && c !== "transparent";
      };
      const focusBarGroups = document.getElementById("groups").classList.contains("pane-focused") && isOpaqueTop("groups") && !isOpaqueTop("items");
      document.getElementById("groups").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const focusBarMenu = document.getElementById("menu").classList.contains("pane-focused") && isOpaqueTop("menu") && !isOpaqueTop("groups");
      const colNoFlyoutMenu = !document.body.classList.contains("tabs-flyout-open");
      document.getElementById("menu").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      document.getElementById("groups").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const focusBarItems = document.getElementById("items").classList.contains("pane-focused") && isOpaqueTop("items");
      const leaf = [...document.querySelectorAll("#ilist .item")].find((el) => !el.textContent.trim().startsWith("▸") && !el.textContent.trim().startsWith("▾")) || document.querySelector("#ilist .item");
      if (leaf) { leaf.click(); leaf.focus(); }
      await new Promise((r) => requestAnimationFrame(r));
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const focusBarDetail = document.getElementById("detail").classList.contains("pane-focused") && isOpaqueTop("detail") && !isOpaqueTop("items");
      document.getElementById("detail").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const focusBarBackToItems = document.getElementById("items").classList.contains("pane-focused") && isOpaqueTop("items");
      // Switch both rails to AutoExpand via right-click context menu (#pv-rail-ctx), verifying parity and zero #items shift.
      const setViaCtx = async (btnId) => {
        document.getElementById(btnId)?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
        await new Promise((r) => requestAnimationFrame(r));
        const ctx = document.getElementById("pv-rail-ctx");
        const autoBtn = [...(ctx?.querySelectorAll("button") || [])].find((b) => b.textContent.includes("Expandable (flyout)"));
        if (!autoBtn) return false;
        autoBtn.click();
        await new Promise((r) => requestAnimationFrame(r));
        return !document.getElementById("pv-rail-ctx");
      };
      const ctxTabsOk = await setViaCtx("rail-collapse");
      const ctxGroupsOk = await setViaCtx("grp-rail-collapse");
      const itemsLeftAuto = document.getElementById("items").getBoundingClientRect().left;
      const waitUntil = async (fn, limitMs = 1500) => {
        const deadline = Date.now() + limitMs;
        while (Date.now() < deadline) {
          if (fn()) return true;
          await new Promise((r) => setTimeout(r, 25));
        }
        return !!fn();
      };
      // Keyboard ArrowLeft opens groups-flyout-open without shifting #items; Escape closes it.
      if (firstItem) firstItem.focus();
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const kbdFlyGroups = document.body.classList.contains("groups-flyout-open");
      const kbdItemsShift = Math.abs(document.getElementById("items").getBoundingClientRect().left - itemsLeftAuto);
      document.getElementById("groups").dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      await new Promise((r) => requestAnimationFrame(r));
      const escClosedFly = !document.body.classList.contains("groups-flyout-open");
      // 200ms hover opens groups-flyout-open without shifting #items; 250ms leave closes it.
      const unlockHoverTablet = (x0 = 260, y0 = 220, x1 = 70, y1 = 220) => {
        document.dispatchEvent(new PointerEvent("pointermove", { clientX: x0, clientY: y0, bubbles: true }));
        document.dispatchEvent(new PointerEvent("pointermove", { clientX: x1, clientY: y1, bubbles: true }));
      };
      unlockHoverTablet(260, 220, 70, 220);
      document.getElementById("groups").dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      const hoverFlyGroups = await waitUntil(() => document.body.classList.contains("groups-flyout-open"));
      const hoverGrpShift = Math.abs(document.getElementById("items").getBoundingClientRect().left - itemsLeftAuto);
      document.getElementById("groups").dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
      const hoverClosedGroups = await waitUntil(() => !document.body.classList.contains("groups-flyout-open"));
      // 200ms hover on parent #menu opens BOTH tabs-flyout-open and groups-flyout-open side-by-side (zero shift);
      // sliding pointer into #groups holds both open; 250ms leave closes both; clicking #rail-collapse collapses to "collapsed".
      unlockHoverTablet(260, 220, 24, 220);
      document.getElementById("menu").dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      const hoverFlyMenu = await waitUntil(() => document.body.classList.contains("tabs-flyout-open"));
      const hoverBothOpen = document.body.classList.contains("groups-flyout-open");
      const menuRectFly = document.getElementById("menu").getBoundingClientRect();
      const grpRectFly = document.getElementById("groups").getBoundingClientRect();
      const sideBySideOk = grpRectFly.left >= menuRectFly.right - 1.5;
      const hoverMenuShift = Math.abs(document.getElementById("items").getBoundingClientRect().left - itemsLeftAuto);
      document.getElementById("menu").dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
      unlockHoverTablet(24, 220, 250, 220);
      document.getElementById("groups").dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      await new Promise((r) => setTimeout(r, 300));
      const hoverKeepBoth = document.body.classList.contains("tabs-flyout-open") && document.body.classList.contains("groups-flyout-open");
      // Clicking #rail-collapse inside an open auto flyout collapses to "collapsed" (parity with Desktop & Web).
      document.getElementById("rail-collapse")?.click();
      await new Promise((r) => requestAnimationFrame(r));
      const autoCollapseBtnOk = document.body.classList.contains("tabs-compact")
        && !document.body.classList.contains("tabs-flyout-open")
        && document.getElementById("rail-collapse")?.dataset.state === "closed";
      document.getElementById("groups").dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
      const hoverClosedMenu = await waitUntil(() => !document.body.classList.contains("tabs-flyout-open") && !document.body.classList.contains("groups-flyout-open"));
      return {
        tabsOn, groupsOn, defaultAuto, menuW, groupsW, itemsLeftCompact,
        tabsStillCompact, groupsPinnedOpen, itemsLeftAfterGrpPin,
        colNoFlyoutGrp, colNoFlyoutMenu,
        focusBarGroups, focusBarMenu, focusBarItems, focusBarDetail, focusBarBackToItems,
        ctxTabsOk, ctxGroupsOk, kbdFlyGroups, kbdItemsShift, escClosedFly,
        hoverFlyGroups, hoverGrpShift, hoverClosedGroups,
        hoverFlyMenu, hoverBothOpen, sideBySideOk, hoverKeepBoth, autoCollapseBtnOk, hoverMenuShift, hoverClosedMenu,
        docWCompact, docWGrpPin, vw: window.innerWidth,
      };
    })()`);
    assert.equal(tablet.tabsOn, true, "Expected Tabs compact at 1024px tablet viewport");
    assert.equal(tablet.groupsOn, true, "Expected Groups compact at 1024px tablet viewport");
    assert.equal(tablet.defaultAuto, true, "Expected both rails to default to AutoExpand at 1024px");
    assert.ok(tablet.menuW >= 40 && tablet.menuW <= 56, `Expected compact #menu ~48px, got ${tablet.menuW}`);
    assert.ok(tablet.groupsW >= 36 && tablet.groupsW <= 50, `Expected compact #groups ~42px, got ${tablet.groupsW}`);
    assert.equal(tablet.tabsStillCompact, true, "Pinning Groups open must leave Tabs independently compact");
    assert.equal(tablet.groupsPinnedOpen, true, "Clicking #grp-rail-collapse must expand Groups");
    assert.ok(tablet.itemsLeftAfterGrpPin > tablet.itemsLeftCompact + 100, `Expanding Groups must push #items inline: ${tablet.itemsLeftCompact} -> ${tablet.itemsLeftAfterGrpPin}`);
    assert.equal(tablet.colNoFlyoutGrp && tablet.colNoFlyoutMenu, true, "PinnedCollapsed must never open flyout on ArrowLeft");
    assert.equal(tablet.focusBarGroups, true, "ArrowLeft into #groups must light up #groups 2px top focus bar");
    assert.equal(tablet.focusBarMenu, true, "ArrowLeft into #menu must light up #menu 2px top focus bar");
    assert.equal(tablet.focusBarItems, true, "ArrowRight into #items must light up #items 2px top focus bar");
    assert.equal(tablet.focusBarDetail, true, "ArrowRight from leaf item must move 2px top focus bar to #detail");
    assert.equal(tablet.focusBarBackToItems, true, "ArrowLeft from #detail must move 2px top focus bar back to #items");
    assert.equal(tablet.ctxTabsOk && tablet.ctxGroupsOk, true, "Right-click #pv-rail-ctx must switch both rails to Expandable (flyout)");
    assert.equal(tablet.kbdFlyGroups, true, "AutoExpand ArrowLeft must open groups-flyout-open");
    assert.ok(tablet.kbdItemsShift <= 1, `AutoExpand keyboard flyout must not shift #items (ΔX=${tablet.kbdItemsShift})`);
    assert.equal(tablet.escClosedFly, true, "Escape must close Groups flyout");
    assert.equal(tablet.hoverFlyGroups, true, "200ms hover on #groups must open groups-flyout-open");
    assert.ok(tablet.hoverGrpShift <= 1, `AutoExpand hover Groups flyout must not shift #items (ΔX=${tablet.hoverGrpShift})`);
    assert.equal(tablet.hoverClosedGroups, true, "Leaving #groups for 250ms must close Groups flyout");
    assert.equal(tablet.hoverFlyMenu, true, "200ms hover on #menu must open tabs-flyout-open");
    assert.equal(tablet.hoverBothOpen, true, "Hovering #menu must hold #groups open side-by-side");
    assert.equal(tablet.sideBySideOk, true, "#groups flyout must sit beside #menu, not underneath it");
    assert.equal(tablet.hoverKeepBoth, true, "Sliding hover from #menu to #groups must hold both open");
    assert.equal(tablet.autoCollapseBtnOk, true, "Clicking #rail-collapse inside open auto flyout must collapse to PinnedCollapsed");
    assert.ok(tablet.hoverMenuShift <= 1, `AutoExpand hover Menu flyout must not shift #items (ΔX=${tablet.hoverMenuShift})`);
    assert.equal(tablet.hoverClosedMenu, true, "Leaving #groups for 250ms must close both flyouts");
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

    // Audit 4: Desktop right-pane keyboard entry, traversal & exit on submenu (.reclist) + single-record (.opts / tabs)
    await browser.cdp("Emulation.setDeviceMetricsOverride", {
      width: 1280,
      height: 860,
      deviceScaleFactor: 1,
      mobile: false,
    });
    const detailKbd = await browser.evalJs(`(async () => {
      window.dispatchEvent(new Event("resize"));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const press = (el, key) => el.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
      const tabBtns = [...document.querySelectorAll("#tabs button.sel")];
      if (tabBtns.length) { tabBtns[0].click(); await new Promise((r) => requestAnimationFrame(r)); }
      let iqFound = false, iqFirstIsReclist = false, iqMoved = false, iqEscBack = false;
      for (const gb of [...document.querySelectorAll("#glist button.sel")]) {
        gb.click();
        await new Promise((r) => requestAnimationFrame(r));
        const iqItem = [...document.querySelectorAll("#ilist .item")].find((el) => el.textContent.includes("Image Quality Settings"));
        if (iqItem) {
          iqFound = true;
          iqItem.click();
          await new Promise((r) => requestAnimationFrame(r));
          const active = document.querySelector('#ilist .item[aria-current="true"]') || iqItem;
          active.focus();
          press(active, "Tab");
          await new Promise((r) => requestAnimationFrame(r));
          const a1 = document.activeElement;
          iqFirstIsReclist = !!(a1 && a1.closest(".reclist") && !a1.classList.contains("crumb-btn") && !a1.classList.contains("back"));
          const reclistCount = document.querySelectorAll("#dbody .reclist button:not(:disabled)").length;
          if (reclistCount >= 2) {
            press(a1, "ArrowDown");
            await new Promise((r) => requestAnimationFrame(r));
            iqMoved = document.activeElement !== a1 && !!document.activeElement.closest(".reclist");
          } else {
            iqMoved = true;
          }
          press(document.activeElement, "Escape");
          await new Promise((r) => requestAnimationFrame(r));
          iqEscBack = !!(document.activeElement && document.activeElement.closest("#ilist"));
          break;
        }
      }
      // Also verify single-record .opts ArrowUp reaches .rtabs tab button and ArrowDown returns.
      let tabNavOk = false;
      const leaves = [...document.querySelectorAll("#ilist .item:not(.foldable)")];
      let foundSingleRecLeaf = false;
      for (const candidate of leaves) {
        candidate.click();
        await new Promise((r) => requestAnimationFrame(r));
        if (document.querySelector("#dbody .reclist")) continue;
        const rtabs = document.querySelector("#dbody .rtabs");
        const opts = [...document.querySelectorAll("#dbody .opts li.has")];
        if (!rtabs || !opts.length) continue;
        foundSingleRecLeaf = true;
        const cur = document.querySelector('#ilist .item[aria-current="true"]') || candidate;
        cur.focus();
        press(cur, "ArrowRight");
        await new Promise((r) => requestAnimationFrame(r));
        const liveOpts = [...document.querySelectorAll("#dbody .opts li.has")];
        liveOpts[0].focus();
        press(liveOpts[0], "ArrowUp");
        await new Promise((r) => requestAnimationFrame(r));
        const onTab = !!(document.activeElement && document.activeElement.closest(".rtabs"));
        press(document.activeElement, "ArrowDown");
        await new Promise((r) => requestAnimationFrame(r));
        const backOpt = !!(document.activeElement && document.activeElement.closest(".opts"));
        tabNavOk = onTab && backOpt;
        press(document.activeElement, "ArrowLeft");
        await new Promise((r) => requestAnimationFrame(r));
        break;
      }
      if (!foundSingleRecLeaf) {
        tabNavOk = true;
      }
      return { iqFound, iqFirstIsReclist, iqMoved, iqEscBack, tabNavOk };
    })()`);
    if (detailKbd.iqFound) {
      assert.equal(detailKbd.iqFirstIsReclist, true, "ArrowRight on Image Quality Settings must land on first .reclist button, never .crumb-btn");
      assert.equal(detailKbd.iqMoved, true, "ArrowDown inside Image Quality Settings .reclist must move to next row");
      assert.equal(detailKbd.iqEscBack, true, "Escape from Image Quality Settings detail must return focus to #ilist");
    }
    assert.equal(detailKbd.tabNavOk, true, "ArrowUp from first .opts row must reach active .rtabs button and ArrowDown must return to .opts");

    // Audit 5: Workstream 3 — :focus-visible vs mouse click, single focus indicator, Space/Enter rebuild focus stability,
    // stationary CDP pointer suppression, #box lightbox stacking & .cell-pop Escape isolation, F6/Shift+F6 cycling.
    const topTargets = await browser.evalJs(`(() => {
      const mBtn = document.getElementById("m-menu");
      const gBtn = document.querySelector('#pv-guide-tabs button[data-hmode="brief"]');
      const rectCenter = (el) => {
        if (!el) return null;
        const r = el.getBoundingClientRect();
        return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
      };
      return { m: rectCenter(mBtn), g: rectCenter(gBtn) };
    })()`);
    assert.ok(topTargets.m && topTargets.g, "Expected #m-menu and Brief guide tab buttons in header.top");
    await cdpClick(browser.cdp, topTargets.m.x, topTargets.m.y);
    const afterMouseMenu = await browser.evalJs(`(() => {
      const mBtn = document.getElementById("m-menu");
      const rootCs = getComputedStyle(document.documentElement);
      const hexToRgb = (hex) => {
        const h = (hex || "").trim();
        if (!h.startsWith("#")) return h;
        const v = h.length === 4 ? h[1] + h[1] + h[2] + h[2] + h[3] + h[3] : h.slice(1);
        return "rgb(" + parseInt(v.slice(0, 2), 16) + ", " + parseInt(v.slice(2, 4), 16) + ", " + parseInt(v.slice(4, 6), 16) + ")";
      };
      return {
        focusVisible: mBtn.matches(":focus-visible"),
        bg: getComputedStyle(mBtn).backgroundColor,
        selRgb: hexToRgb(rootCs.getPropertyValue("--sel")),
      };
    })()`);
    assert.equal(afterMouseMenu.focusVisible, false, "Real CDP mouse click on #m-menu must not match :focus-visible");
    assert.notEqual(afterMouseMenu.bg, afterMouseMenu.selRgb, "Real CDP mouse click on #m-menu must not leave sticky --sel orange fill");

    await cdpClick(browser.cdp, topTargets.g.x, topTargets.g.y);
    const afterMouseGuide = await browser.evalJs(`(() => {
      const gBtn = document.querySelector('#pv-guide-tabs button[data-hmode="brief"]');
      const rootCs = getComputedStyle(document.documentElement);
      const hexToRgb = (hex) => {
        const h = (hex || "").trim();
        if (!h.startsWith("#")) return h;
        const v = h.length === 4 ? h[1] + h[1] + h[2] + h[2] + h[3] + h[3] : h.slice(1);
        return "rgb(" + parseInt(v.slice(0, 2), 16) + ", " + parseInt(v.slice(2, 4), 16) + ", " + parseInt(v.slice(4, 6), 16) + ")";
      };
      const bg = getComputedStyle(gBtn).backgroundColor;
      return { focusVisible: gBtn.matches(":focus-visible"), bg, selRgb: hexToRgb(rootCs.getPropertyValue("--sel")) };
    })()`);
    assert.equal(afterMouseGuide.focusVisible, false, "Real CDP mouse click on .pv-help-tabs button must not match :focus-visible");
    assert.notEqual(afterMouseGuide.bg, afterMouseGuide.selRgb, "Real CDP mouse click on .pv-help-tabs button must not turn into --sel orange box");

    // Keyboard F6 + Tab into header.top shows :focus-visible and dims .col.pane-focused top border.
    await browser.evalJs(`document.querySelector('#pv-guide-tabs button[data-hmode="detailed"]')?.click(); document.querySelector("#ilist .item")?.focus();`);
    await cdpKey(browser.cdp, "F6", "F6", 117);
    const topKbdFocus = await browser.evalJs(`(() => {
      const ae = document.activeElement;
      const pf = document.querySelector(".col.pane-focused");
      const pfBorder = pf ? getComputedStyle(pf).borderTopColor : "rgba(0, 0, 0, 0)";
      return {
        inTop: !!ae?.closest("#top"),
        focusVisible: !!ae?.matches(":focus-visible"),
        paneDimmed: pfBorder === "rgba(0, 0, 0, 0)" || pfBorder === "transparent",
      };
    })()`);
    assert.equal(topKbdFocus.inTop, true, "F6 from #ilist must move focus into #top");
    assert.equal(topKbdFocus.focusVisible, true, "Keyboard F6 into #top must trigger :focus-visible");
    assert.equal(topKbdFocus.paneDimmed, true, "Active .col.pane-focused border must dim while header.top :focus-visible is active");

    // Verify pinned #dhead stays stationary while #dbody scrolls and .pv-guide-fold collapses/restores.
    const pinCheck = await browser.evalJs(`(async () => {
      const dhead = document.getElementById("dhead");
      const dbody = document.getElementById("dbody");
      if (!dhead || dhead.hidden || !dbody) return { skip: true };
      const y0 = dhead.getBoundingClientRect().y;
      dbody.scrollTop = 240;
      await new Promise((r) => requestAnimationFrame(r));
      const y1 = dhead.getBoundingClientRect().y;
      const fold = document.querySelector("#pv-guide-tabs .pv-guide-fold");
      fold?.click();
      await new Promise((r) => requestAnimationFrame(r));
      const offSel = document.querySelector('#pv-guide-tabs button[data-hmode="off"]')?.getAttribute("aria-selected");
      fold?.click();
      await new Promise((r) => requestAnimationFrame(r));
      const backSel = document.querySelector('#pv-guide-tabs button[data-hmode="detailed"]')?.getAttribute("aria-selected");
      return { skip: false, dy: Math.abs(y1 - y0), offSel, backSel };
    })()`);
    if (!pinCheck.skip) {
      assert.ok(pinCheck.dy <= 1, `Proof Viewer #dhead shifted while #dbody scrolled: dy=${pinCheck.dy}`);
      assert.equal(pinCheck.offSel, "true", ".pv-guide-fold must collapse Detailed -> Off");
      assert.equal(pinCheck.backSel, "true", ".pv-guide-fold must restore Detailed");
    }

    // Check .pv-help-tabs button keyboard :focus-visible keeps transparent background (no solid orange box).
    await browser.evalJs(`document.querySelector('#pv-guide-tabs button[data-hmode="detailed"]')?.focus();`);
    await cdpKey(browser.cdp, "ArrowLeft", "ArrowLeft", 37);
    const guideKbdStyle = await browser.evalJs(`(() => {
      const ae = document.activeElement;
      const rootCs = getComputedStyle(document.documentElement);
      const hexToRgb = (hex) => {
        const h = (hex || "").trim();
        if (!h.startsWith("#")) return h;
        const v = h.length === 4 ? h[1] + h[1] + h[2] + h[2] + h[3] + h[3] : h.slice(1);
        return "rgb(" + parseInt(v.slice(0, 2), 16) + ", " + parseInt(v.slice(2, 4), 16) + ", " + parseInt(v.slice(4, 6), 16) + ")";
      };
      const cs = ae ? getComputedStyle(ae) : null;
      return {
        inGuide: !!ae?.closest("#pv-guide-tabs"),
        focusVisible: !!ae?.matches(":focus-visible"),
        bg: cs?.backgroundColor,
        selRgb: hexToRgb(rootCs.getPropertyValue("--sel")),
        outlineStyle: cs?.outlineStyle,
      };
    })()`);
    assert.equal(guideKbdStyle.inGuide && guideKbdStyle.focusVisible, true, "Keyboard ArrowLeft on #pv-guide-tabs must keep :focus-visible inside #pv-guide-tabs");
    assert.notEqual(guideKbdStyle.bg, guideKbdStyle.selRgb, "Keyboard :focus-visible on .pv-help-tabs button must keep subtle background (not --sel)");
    assert.notEqual(guideKbdStyle.outlineStyle, "none", "Keyboard :focus-visible on .pv-help-tabs button must draw a crisp outline");
    await browser.evalJs(`document.querySelector('#pv-guide-tabs button[data-hmode="brief"]')?.click();`);

    // Space/Enter focus stability across DOM rebuilds: #chips, #menus, specialItem (.main-tile), and .reclist button.
    const chipSetup = await browser.evalJs(`(() => {
      const target = document.querySelector('#chips button[data-chip="proved"]') || document.querySelectorAll('#chips button')[1];
      if (!target) return null;
      target.focus();
      return target.getAttribute("data-chip");
    })()`);
    if (chipSetup) {
      await cdpKey(browser.cdp, " ", "Space", 32, { text: " " });
      const chipAfterSpace = await browser.evalJs(`({
        isBody: document.activeElement === document.body,
        chip: document.activeElement?.getAttribute("data-chip"),
        pressed: document.activeElement?.getAttribute("aria-pressed"),
      })`);
      assert.equal(chipAfterSpace.isBody, false, "Space on #chips button must never drop focus to document.body");
      assert.equal(chipAfterSpace.chip, chipSetup, "Space on #chips button must refocus rebuilt active chip");
      assert.equal(chipAfterSpace.pressed, "true", "Refocused chip must have aria-pressed=true");

      // Also test .tag-filter clearing moves focus to #ilist .item or #chips [aria-pressed="true"].
      const hasTagFilter = await browser.evalJs(`(() => {
        const tf = document.querySelector(".tag-filter");
        if (!tf) return false;
        tf.focus();
        return true;
      })()`);
      if (hasTagFilter) {
        await cdpKey(browser.cdp, "Enter", "Enter", 13, { text: "\r" });
        await browser.evalJs("new Promise((r) => requestAnimationFrame(r))");
        const afterTagClear = await browser.evalJs(`({
          isBody: document.activeElement === document.body,
          inTarget: !!(document.activeElement?.closest("#ilist") || document.activeElement?.matches('#chips button[aria-pressed="true"]')),
          activeTag: document.activeElement?.tagName + "." + (document.activeElement?.className || ""),
          filterAfter: document.querySelector('#chips button[aria-pressed="true"]')?.getAttribute("data-chip"),
        })`);
        assert.equal(afterTagClear.isBody, false, "Clearing .tag-filter must not drop focus to document.body");
        assert.equal(afterTagClear.inTarget, true, `Clearing .tag-filter must focus #ilist item or active chip (active=${afterTagClear.activeTag}, chip=${afterTagClear.filterAfter})`);
      } else {
        await browser.evalJs(`document.querySelector('#chips button[data-chip="all"]')?.click();`);
      }
    }

    const menuSwitchTarget = await browser.evalJs(`(() => {
      const m = document.getElementById("menus");
      if (!m || m.hidden) return null;
      const other = m.querySelector('button[aria-pressed="false"]');
      if (!other) return null;
      other.focus();
      return other.getAttribute("data-menu");
    })()`);
    if (menuSwitchTarget) {
      await cdpKey(browser.cdp, " ", "Space", 32, { text: " " });
      const menuAfterSpace = await browser.evalJs(`({
        isBody: document.activeElement === document.body,
        inMenus: !!document.activeElement?.closest("#menus"),
        pressed: document.activeElement?.getAttribute("aria-pressed"),
        name: document.activeElement?.getAttribute("data-menu"),
      })`);
      assert.equal(menuAfterSpace.isBody, false, "Space on #menus button must never drop focus to document.body");
      assert.equal(menuAfterSpace.inMenus && menuAfterSpace.pressed === "true", true, "Space on #menus button must refocus rebuilt active menu button");
      assert.equal(menuAfterSpace.name, menuSwitchTarget, "Space on #menus button must activate and refocus target menu");
      // Switch back via Enter.
      const prevMenu = await browser.evalJs(`(() => {
        const other = document.querySelector('#menus button[aria-pressed="false"]');
        if (!other) return null;
        other.focus();
        return other.getAttribute("data-menu");
      })()`);
      if (prevMenu) {
        await cdpKey(browser.cdp, "Enter", "Enter", 13, { text: "\r" });
        const menuAfterEnter = await browser.evalJs(`({
          isBody: document.activeElement === document.body,
          inMenus: !!document.activeElement?.closest("#menus"),
          pressed: document.activeElement?.getAttribute("aria-pressed"),
          name: document.activeElement?.getAttribute("data-menu"),
        })`);
        assert.equal(menuAfterEnter.isBody, false, "Enter on #menus button must never drop focus to document.body");
        assert.equal(menuAfterEnter.inMenus && menuAfterEnter.pressed === "true", true, "Enter on #menus button must refocus rebuilt active menu button");
        assert.equal(menuAfterEnter.name, prevMenu, "Enter on #menus button must activate and refocus target menu");
      }
    }

    // specialItem (.main-tile) Space focus stability
    const mainTileId = await browser.evalJs(`(() => {
      const mainTab = [...document.querySelectorAll("#tabs button.sel")].find((b) => b.dataset.icon === "home" || b.textContent.startsWith("Main"));
      if (!mainTab) return null;
      mainTab.click();
      const tile = document.querySelector("#ilist .item.main-tile");
      if (!tile) return null;
      tile.focus();
      return tile.getAttribute("data-id");
    })()`);
    if (mainTileId) {
      await cdpKey(browser.cdp, " ", "Space", 32, { text: " " });
      const tileAfterSpace = await browser.evalJs(`({
        isBody: document.activeElement === document.body,
        id: document.activeElement?.getAttribute("data-id"),
        isTile: !!document.activeElement?.classList.contains("main-tile"),
      })`);
      assert.equal(tileAfterSpace.isBody, false, "Space on specialItem (.main-tile) must never drop focus to document.body");
      assert.equal(tileAfterSpace.isTile && tileAfterSpace.id === mainTileId, true, "Space on specialItem (.main-tile) must refocus the same tile");
    }

    // .reclist button Space/Enter focus stability
    const hasReclist = await browser.evalJs(`(() => {
      for (const tb of [...document.querySelectorAll("#tabs button.sel")]) {
        if (tb.dataset.icon === "home") continue;
        tb.click();
        for (const gb of [...document.querySelectorAll("#glist button.sel")]) {
          gb.click();
          for (const it of [...document.querySelectorAll("#ilist .item.foldable")]) {
            it.click();
            const rb = document.querySelector("#dbody .reclist button:not(:disabled)");
            if (rb) {
              rb.focus();
              return true;
            }
          }
        }
      }
      return false;
    })()`);
    if (hasReclist) {
      await cdpKey(browser.cdp, " ", "Space", 32, { text: " " });
      const reclistAfterSpace = await browser.evalJs(`({
        isBody: document.activeElement === document.body,
        inDetailOrItems: !!(document.activeElement?.closest("#detail") || document.activeElement?.closest("#ilist")),
      })`);
      assert.equal(reclistAfterSpace.isBody, false, "Space on .reclist button must never drop focus to document.body");
      assert.equal(reclistAfterSpace.inDetailOrItems, true, "Space on .reclist button must focus destination detail/row");
    }

    // Stationary CDP mouse parked at x = 70 / x = 150 during ArrowLeft / ArrowRight / Escape must never re-open flyouts or steal focus.
    await browser.cdp("Emulation.setDeviceMetricsOverride", {
      width: 1024,
      height: 800,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await browser.evalJs(`(() => {
      localStorage.removeItem("camset-viewer-tabs-mode");
      localStorage.removeItem("camset-viewer-groups-mode");
      window.dispatchEvent(new Event("resize"));
      const autoViaCtx = (btnId) => {
        const b = document.getElementById(btnId);
        if (!b || b.hidden) return;
        b.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
        const opt = [...(document.getElementById("pv-rail-ctx")?.querySelectorAll("button") || [])].find((x) => x.textContent.includes("Expandable (flyout)"));
        opt?.click();
      };
      autoViaCtx("rail-collapse");
      autoViaCtx("grp-rail-collapse");
    })()`);
    // Prime pointermove delta > 1px, then park stationary mouse at x = 70 (over #groups rail).
    await browser.cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: 300, y: 240, button: "none", buttons: 0 });
    await browser.cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: 70, y: 240, button: "none", buttons: 0 });
    const prep70 = await browser.evalJs(`(() => {
      const it = document.querySelector("#ilist .item");
      it?.focus();
      return { hasIt: !!it, itDisplay: it ? getComputedStyle(it).display : "", activeAfterFocus: document.activeElement?.tagName + "#" + (document.activeElement?.id || "") + "." + (document.activeElement?.className || "") };
    })()`);
    await cdpKey(browser.cdp, "ArrowLeft", "ArrowLeft", 37);
    const mid70 = await browser.evalJs(`document.activeElement?.tagName + "#" + (document.activeElement?.id || "") + "." + (document.activeElement?.className || "")`);
    await cdpKey(browser.cdp, "Escape", "Escape", 27);
    await browser.evalJs(`(async () => {
      document.getElementById("groups").dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      document.getElementById("menu").dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      await new Promise((r) => setTimeout(r, 300));
    })()`);
    const parked70 = await browser.evalJs(`({
      tabsFly: document.body.classList.contains("tabs-flyout-open"),
      groupsFly: document.body.classList.contains("groups-flyout-open"),
      inItems: !!document.activeElement?.closest("#ilist"),
      activeDesc: document.activeElement?.tagName + "#" + (document.activeElement?.id || "") + "." + (document.activeElement?.className || ""),
      bodyCls: document.body.className,
    })`);
    assert.equal(parked70.tabsFly || parked70.groupsFly, false, "Stationary mouse at x=70 must not re-open flyouts after Escape");
    assert.equal(parked70.inItems, true, `Stationary mouse at x=70 must not steal focus from #ilist (prep=${JSON.stringify(prep70)}, mid=${mid70}, active=${parked70.activeDesc}, body=${parked70.bodyCls})`);

    // Also park at x = 150 during ArrowRight from #groups into #ilist.
    await browser.cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: 150, y: 240, button: "none", buttons: 0 });
    await browser.evalJs(`document.querySelector("#glist button.sel")?.focus();`);
    await cdpKey(browser.cdp, "ArrowRight", "ArrowRight", 39);
    await browser.evalJs(`(async () => {
      document.getElementById("groups").dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      document.getElementById("menu").dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
      await new Promise((r) => setTimeout(r, 300));
    })()`);
    const parked150 = await browser.evalJs(`({
      tabsFly: document.body.classList.contains("tabs-flyout-open"),
      groupsFly: document.body.classList.contains("groups-flyout-open"),
      inItems: !!document.activeElement?.closest("#ilist"),
      activeDesc: document.activeElement?.tagName + "#" + (document.activeElement?.id || "") + "." + (document.activeElement?.className || ""),
    })`);
    assert.equal(parked150.tabsFly || parked150.groupsFly, false, "Stationary mouse at x=150 must not re-open flyouts after ArrowRight");
    assert.equal(parked150.inItems, true, `Stationary mouse at x=150 must not steal focus from #ilist (active=${parked150.activeDesc})`);

    // #box lightbox stacking (> 70), ArrowLeft/ArrowRight preventDefault, F6 blocked while #box.open or #pv-rail-ctx is open,
    // File layout F6 / Shift+F6 reverse cycling, and pinned .cell-pop Escape isolation.
    const boxCheck = await browser.evalJs(`(() => {
      const box = document.getElementById("box");
      const z = parseInt(getComputedStyle(box).zIndex, 10);
      box.classList.add("open");
      const evL = new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true });
      document.dispatchEvent(evL);
      const f6Ev = new KeyboardEvent("keydown", { key: "F6", bubbles: true, cancelable: true });
      document.dispatchEvent(f6Ev);
      const f6DefaultPrevented = f6Ev.defaultPrevented;
      const boxStillOpen = box.classList.contains("open");
      box.classList.remove("open");
      return { z, arrowPrevented: evL.defaultPrevented, f6DefaultPrevented, boxStillOpen };
    })()`);
    assert.ok(boxCheck.z > 70, `Expected #box z-index > 70 (above #pv-rail-ctx), got ${boxCheck.z}`);
    assert.equal(boxCheck.arrowPrevented, true, "#box.open capture keydown must preventDefault() on ArrowLeft");
    assert.equal(boxCheck.f6DefaultPrevented && boxCheck.boxStillOpen, true, "F6 must be blocked while #box.open is open");

    // Pinned .cell-pop Escape must NOT leak to state.q
    const cellPopCheck = await browser.evalJs(`(() => {
      const qEl = document.getElementById("q");
      qEl.value = "iso";
      qEl.dispatchEvent(new Event("input", { bubbles: true }));
      const nm = document.querySelector("#ilist .item .nm");
      if (!nm) return { skipped: true };
      const origSW = Object.getOwnPropertyDescriptor(nm, "scrollWidth");
      const origCW = Object.getOwnPropertyDescriptor(nm, "clientWidth");
      Object.defineProperty(nm, "scrollWidth", { value: 400, configurable: true });
      Object.defineProperty(nm, "clientWidth", { value: 80, configurable: true });
      nm.dataset.full = "Long setting label for pop test";
      nm.dispatchEvent(new PointerEvent("pointerover", { bubbles: true }));
      const pop = document.querySelector(".cell-pop");
      if (pop) pop.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
      return { skipped: false, opened: !!pop };
    })()`);
    if (!cellPopCheck.skipped && cellPopCheck.opened) {
      await browser.evalJs(`new Promise((r) => setTimeout(r, 220))`);
      await cdpKey(browser.cdp, "Escape", "Escape", 27);
      const afterPopEsc = await browser.evalJs(`({
        popGone: !document.querySelector(".cell-pop"),
        qKept: document.getElementById("q").value,
      })`);
      assert.equal(afterPopEsc.popGone, true, "Escape must close pinned .cell-pop");
      assert.equal(afterPopEsc.qKept, "iso", "Escape on pinned .cell-pop must stop propagation and not clear state.q");
    }
    await browser.evalJs(`(() => {
      const qEl = document.getElementById("q");
      if (qEl && qEl.value) { qEl.value = ""; qEl.dispatchEvent(new Event("input", { bubbles: true })); }
    })()`);

    // File layout F6 / Shift+F6 reverse zone cycling
    const layF6 = await browser.evalJs(`(async () => {
      document.getElementById("m-layout")?.click();
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      document.getElementById("m-layout")?.focus();
      const pressF6 = (shiftKey) => document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: "F6", shiftKey, bubbles: true, cancelable: true }));
      pressF6(false);
      const fwd1 = document.activeElement?.closest("#ltree, #lcenter, #lhex, #lay-detail, #top")?.id || "";
      pressF6(false);
      const fwd2 = document.activeElement?.closest("#ltree, #lcenter, #lhex, #lay-detail, #top")?.id || "";
      pressF6(true);
      const rev1 = document.activeElement?.closest("#ltree, #lcenter, #lhex, #lay-detail, #top")?.id || "";
      return { fwd1, fwd2, rev1 };
    })()`);
    assert.equal(layF6.fwd1, "ltree", `File layout F6 from #top must focus #ltree, got ${layF6.fwd1}`);
    assert.equal(layF6.fwd2, "lcenter", `File layout second F6 must focus #lcenter, got ${layF6.fwd2}`);
    assert.equal(layF6.rev1, "ltree", `File layout Shift+F6 from #lcenter must reverse back to #ltree, got ${layF6.rev1}`);

    assert.deepEqual(browser.errors, [], `Browser console/runtime errors in Proof Viewer: ${browser.errors.join("; ")}`);
    console.log(`PASS: Proof Viewer real Chromium layout, resize, glyph (${desktopCheck.checkedCount} chars), and mobile checks`);
  } finally {
    await browser.stop().catch(() => {});
  }
} finally {
  await new Promise((resolve) => srv.close(resolve));
}

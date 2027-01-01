import test from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import https from "node:https";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const EDITOR_DIR = path.resolve(__dirname, "..", "..");

function findEditorBinary() {
  const fromEnv = process.env.CAMSET_EDITOR_BIN;
  if (fromEnv) {
    assert.ok(fs.existsSync(fromEnv), `CAMSET_EDITOR_BIN does not exist: ${fromEnv}`);
    return fromEnv;
  }
  const exe = process.platform === "win32" ? "camset_editor.exe" : "camset_editor";
  const targetDirs = [];
  if (process.env.CARGO_TARGET_DIR) {
    targetDirs.push(path.resolve(EDITOR_DIR, process.env.CARGO_TARGET_DIR));
    targetDirs.push(path.resolve(process.env.CARGO_TARGET_DIR));
  }
  targetDirs.push(path.join(EDITOR_DIR, "target"));
  const candidates = [];
  for (const dir of new Set(targetDirs)) {
    candidates.push(path.join(dir, "release", exe));
    candidates.push(path.join(dir, "debug", exe));
  }
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }
  assert.fail(
    `No camset_editor binary found. Build with cargo build --release or set CAMSET_EDITOR_BIN. Checked: ${candidates.join(", ")}`,
  );
}

function getFreePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on("error", reject);
    srv.listen(0, "127.0.0.1", () => {
      const addr = srv.address();
      if (!addr || typeof addr === "string") {
        srv.close(() => reject(new Error("Failed to acquire numeric TCP port")));
        return;
      }
      const { port } = addr;
      srv.close((err) => (err ? reject(err) : resolve(port)));
    });
  });
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function rawHttpRequest({ port, method, reqPath, headers = {}, body = "" }) {
  return new Promise((resolve, reject) => {
    const req = http.request(
      {
        host: "127.0.0.1",
        port,
        method,
        path: reqPath,
        headers,
      },
      (res) => {
        const chunks = [];
        res.on("data", (c) => chunks.push(c));
        res.on("end", () => {
          resolve({
            status: res.statusCode ?? 0,
            headers: res.headers,
            body: Buffer.concat(chunks),
          });
        });
      },
    );
    req.on("error", reject);
    if (body) {
      req.write(body);
    }
    req.end();
  });
}

async function httpFetch(input, init = {}) {
  const url = input instanceof URL ? input : new URL(String(input));
  const method = (init.method || "GET").toUpperCase();
  const outHeaders = {};
  if (init.headers) {
    if (typeof init.headers.forEach === "function") {
      init.headers.forEach((v, k) => {
        outHeaders[k] = v;
      });
    } else if (Array.isArray(init.headers)) {
      for (const [k, v] of init.headers) outHeaders[k] = v;
    } else {
      Object.assign(outHeaders, init.headers);
    }
  }
  let bodyBuf = null;
  if (init.body !== undefined && init.body !== null) {
    if (Buffer.isBuffer(init.body)) {
      bodyBuf = init.body;
    } else if (typeof init.body === "string") {
      bodyBuf = Buffer.from(init.body, "utf8");
    } else if (init.body instanceof ArrayBuffer) {
      bodyBuf = Buffer.from(init.body);
    } else if (ArrayBuffer.isView(init.body)) {
      bodyBuf = Buffer.from(init.body.buffer, init.body.byteOffset, init.body.byteLength);
    } else if (typeof init.body.arrayBuffer === "function") {
      bodyBuf = Buffer.from(await init.body.arrayBuffer());
    } else {
      bodyBuf = Buffer.from(String(init.body), "utf8");
    }
  }
  const hasCl = Object.keys(outHeaders).some((k) => k.toLowerCase() === "content-length");
  if (!hasCl && bodyBuf !== null) {
    outHeaders["Content-Length"] = String(bodyBuf.length);
  } else if (!hasCl && (method === "POST" || method === "PUT")) {
    outHeaders["Content-Length"] = "0";
  }
  return new Promise((resolve, reject) => {
    const req = http.request(
      {
        host: url.hostname,
        port: Number(url.port) || 80,
        method,
        path: `${url.pathname}${url.search}`,
        headers: outHeaders,
        agent: false,
      },
      (res) => {
        const chunks = [];
        res.on("data", (c) => chunks.push(c));
        res.on("error", reject);
        res.on("end", () => {
          const buf = Buffer.concat(chunks);
          const respHeaders = new Headers();
          for (const [k, v] of Object.entries(res.headers)) {
            if (Array.isArray(v)) {
              for (const item of v) respHeaders.append(k, item);
            } else if (v !== undefined) {
              respHeaders.set(k, v);
            }
          }
          const status = res.statusCode ?? 200;
          const nullBody = status === 101 || status === 204 || status === 205 || status === 304;
          resolve(
            new Response(nullBody ? null : buf, {
              status,
              statusText: res.statusMessage || "",
              headers: respHeaders,
            }),
          );
        });
      },
    );
    req.on("error", reject);
    if (bodyBuf && bodyBuf.length > 0) {
      req.write(bodyBuf);
    }
    req.end();
  });
}

const fetch = httpFetch;

async function startHeadlessServer() {
  const bin = findEditorBinary();
  const port = await getFreePort();
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "camset-live-contract-"));
  const codeFile = path.join(tmpDir, "web-code.txt");
  const homeDir = path.join(tmpDir, "home");
  fs.mkdirSync(homeDir, { recursive: true });

  const env = {
    ...process.env,
    HOME: homeDir,
    USERPROFILE: homeDir,
    XDG_CONFIG_HOME: path.join(tmpDir, "xdg-config"),
    XDG_CACHE_HOME: path.join(tmpDir, "xdg-cache"),
    XDG_DATA_HOME: path.join(tmpDir, "xdg-data"),
    APPDATA: path.join(tmpDir, "appdata"),
    LOCALAPPDATA: path.join(tmpDir, "localappdata"),
    CAMSET_WEB_CODE_FILE: codeFile,
  };

  let logs = "";
  const child = spawn(bin, ["--headless", "--web-local", `--web-port=${port}`], {
    env,
    stdio: ["ignore", "pipe", "pipe"],
  });
  child.stdout?.on("data", (d) => {
    logs += d.toString("utf8");
  });
  child.stderr?.on("data", (d) => {
    logs += d.toString("utf8");
  });

  const baseUrl = `http://127.0.0.1:${port}`;
  let exitInfo = null;
  const exitPromise = new Promise((resolve) => {
    child.once("exit", (code, signal) => {
      exitInfo = { code, signal };
      resolve(exitInfo);
    });
  });

  const deadline = Date.now() + 20_000;
  let accessCode = "";
  while (Date.now() < deadline) {
    if (exitInfo) {
      throw new Error(
        `camset_editor exited early (${JSON.stringify(exitInfo)}). Logs:\n${logs}`,
      );
    }
    if (fs.existsSync(codeFile)) {
      const candidate = fs.readFileSync(codeFile, "utf8").trim();
      if (candidate) {
        try {
          const res = await fetch(`${baseUrl}/`);
          if (res.status === 200) {
            accessCode = candidate;
            break;
          }
        } catch {
          // Server is still binding.
        }
      }
    }
    await sleep(75);
  }

  if (!accessCode) {
    child.kill("SIGKILL");
    await exitPromise;
    fs.rmSync(tmpDir, { recursive: true, force: true });
    throw new Error(`Timed out waiting for headless web server on ${baseUrl}. Logs:\n${logs}`);
  }

  async function stop() {
    try {
      if (!exitInfo) {
        child.kill(process.platform === "win32" ? undefined : "SIGTERM");
        const stopped = await Promise.race([
          exitPromise.then(() => true),
          sleep(5_000).then(() => false),
        ]);
        if (!stopped && !exitInfo) {
          child.kill("SIGKILL");
          await exitPromise;
        }
      }
    } finally {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  }

  return { baseUrl, port, accessCode, stop, getLogs: () => logs };
}

function buildCaseContainer(payloadBytes, password) {
  const salt = crypto.randomBytes(16);
  const iv = crypto.randomBytes(16);
  const key = crypto
    .createHash("sha256")
    .update(Buffer.concat([Buffer.from(password, "utf8"), salt]))
    .digest();
  const cipher = crypto.createCipheriv("aes-256-cbc", key, iv);
  const inner = Buffer.concat([Buffer.from("SIPS", "ascii"), Buffer.from(payloadBytes)]);
  const ct = Buffer.concat([cipher.update(inner), cipher.final()]);
  const out = Buffer.concat([Buffer.from("CASE", "ascii"), Buffer.alloc(4), salt, iv, ct]);
  let sum = out.readUInt32LE(0);
  for (let i = 8; i + 4 <= out.length; i += 4) {
    sum = (sum ^ out.readUInt32LE(i)) >>> 0;
  }
  out.writeUInt32LE(sum >>> 0, 4);
  return out;
}

function decryptCaseContainer(caseBytes, password) {
  const buf = Buffer.from(caseBytes);
  assert.equal(buf.subarray(0, 4).toString("ascii"), "CASE");
  let sum = buf.readUInt32LE(0);
  for (let i = 8; i + 4 <= buf.length; i += 4) {
    sum = (sum ^ buf.readUInt32LE(i)) >>> 0;
  }
  assert.equal(sum >>> 0, buf.readUInt32LE(4), "CASE XOR checksum mismatch");
  const salt = buf.subarray(8, 24);
  const iv = buf.subarray(24, 40);
  const key = crypto
    .createHash("sha256")
    .update(Buffer.concat([Buffer.from(password, "utf8"), salt]))
    .digest();
  const decipher = crypto.createDecipheriv("aes-256-cbc", key, iv);
  const plain = Buffer.concat([decipher.update(buf.subarray(40)), decipher.final()]);
  assert.equal(plain.subarray(0, 4).toString("ascii"), "SIPS");
  return plain.subarray(4);
}

function createDomSandbox(html, baseUrl, fetchImpl) {
  const byId = new Map();
  const pageSpecs = new Map();
  const timers = new Set();
  const blobUrls = new Map();
  const downloads = [];
  let nextBlobId = 1;

  class Text {
    constructor(s) {
      this.data = String(s);
      this.parentNode = null;
      this.nodeType = 3;
    }
    get textContent() {
      return this.data;
    }
  }

  function parseSelector(sel) {
    return sel.split(",").map((one) => {
      const steps = [];
      let comb = " ";
      for (const tok of one.trim().match(/>|(?:[^\s>\[]+|\[[^\]]*\])+/g) || []) {
        if (tok === ">") {
          comb = ">";
          continue;
        }
        const c = { comb, tag: null, id: null, cls: [], attrs: [], not: [] };
        const re =
          /^[a-zA-Z][\w-]*|#[\w-]+|\.[\w-]+|\[([\w-]+)(?:="([^"]*)"|='([^']*)')?\]|:not\(([^)]*)\)|:[\w-]+/g;
        let m;
        while ((m = re.exec(tok))) {
          const t = m[0];
          if (t[0] === "#") c.id = t.slice(1);
          else if (t[0] === ".") c.cls.push(t.slice(1));
          else if (t[0] === "[") c.attrs.push([m[1], m[2] ?? m[3]]);
          else if (t.startsWith(":not(")) c.not.push(m[4]);
          else if (t === ":disabled") c.attrs.push(["disabled", undefined]);
          else if (t[0] === ":") {
            // Other pseudo-classes (e.g. :scope, :focus-visible) ignored cleanly.
          } else c.tag = t.toUpperCase();
        }
        steps.push(c);
        comb = " ";
      }
      return steps;
    });
  }

  function matchOne(e, c) {
    if (!(e instanceof Element)) return false;
    if (c.tag && e.tagName !== c.tag) return false;
    if (c.id && e.id !== c.id) return false;
    for (const k of c.cls) if (!e.classList.contains(k)) return false;
    for (const [a, v] of c.attrs) {
      if (!e.hasAttribute(a) || (v !== undefined && e.getAttribute(a) !== v)) return false;
    }
    for (const n of c.not) if (e.matches(n)) return false;
    return true;
  }

  function matchSteps(e, steps, i = steps.length - 1) {
    if (!matchOne(e, steps[i])) return false;
    if (i === 0) return true;
    if (steps[i].comb === ">") return !!e.parentElement && matchSteps(e.parentElement, steps, i - 1);
    for (let p = e.parentElement; p; p = p.parentElement) {
      if (matchSteps(p, steps, i - 1)) return true;
    }
    return false;
  }

  class ClassList {
    constructor(e) {
      this.e = e;
    }
    get set() {
      return new Set((this.e.getAttribute("class") || "").split(/\s+/).filter(Boolean));
    }
    write(s) {
      this.e.setAttribute("class", [...s].join(" "));
    }
    contains(k) {
      return this.set.has(k);
    }
    add(...ks) {
      const s = this.set;
      ks.forEach((k) => s.add(k));
      this.write(s);
    }
    remove(...ks) {
      const s = this.set;
      ks.forEach((k) => s.delete(k));
      this.write(s);
    }
    toggle(k, on) {
      const s = this.set;
      const want = on === undefined ? !s.has(k) : !!on;
      if (want) s.add(k);
      else s.delete(k);
      this.write(s);
      return want;
    }
  }

  let doc;
  let body;

  class Element {
    constructor(tag) {
      this.tagName = String(tag).toUpperCase();
      this.nodeType = 1;
      this.childNodes = [];
      this.parentNode = null;
      this.attributes = new Map();
      this.listeners = {};
      this.style = {
        getPropertyValue(p) {
          return this[p] || "";
        },
        setProperty(p, v) {
          this[p] = v;
        },
        removeProperty(p) {
          delete this[p];
        },
      };
      this.classList = new ClassList(this);
      this.dataset = new Proxy(
        {},
        {
          get: (_, k) =>
            typeof k === "string"
              ? this.getAttribute("data-" + k.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase())) ?? undefined
              : undefined,
          set: (_, k, v) => {
            this.setAttribute("data-" + String(k).replace(/[A-Z]/g, (c) => "-" + c.toLowerCase()), v);
            return true;
          },
        },
      );
      this.checked = false;
      this.value = "";
      this.offsetWidth = 0;
      this.offsetHeight = 24;
      this.clientWidth = 1200;
      this.scrollWidth = 1000;
      this.scrollTop = 0;
      this.tabIndex = 0;
      this.spaceDown = false;
      this._capturedPointers = new Set();
    }
    get id() {
      return this.getAttribute("id") || "";
    }
    set id(v) {
      this.setAttribute("id", v);
    }
    get className() {
      return this.getAttribute("class") || "";
    }
    set className(v) {
      this.setAttribute("class", v);
    }
    get title() {
      return this.getAttribute("title") || "";
    }
    set title(v) {
      this.setAttribute("title", v);
    }
    get type() {
      return this.getAttribute("type") || "";
    }
    set type(v) {
      this.setAttribute("type", v);
    }
    get href() {
      return this.getAttribute("href") || "";
    }
    set href(v) {
      this.setAttribute("href", v);
    }
    get download() {
      return this.getAttribute("download") || "";
    }
    set download(v) {
      this.setAttribute("download", v);
    }
    get open() {
      return this.hasAttribute("open");
    }
    set open(v) {
      if (v) this.setAttribute("open", "");
      else this.removeAttribute("open");
    }
    get hidden() {
      return this.hasAttribute("hidden");
    }
    set hidden(v) {
      this.toggleAttribute("hidden", !!v);
    }
    get inert() {
      return this.hasAttribute("inert");
    }
    set inert(v) {
      this.toggleAttribute("inert", !!v);
    }
    get disabled() {
      return this.hasAttribute("disabled");
    }
    set disabled(v) {
      this.toggleAttribute("disabled", !!v);
    }
    setAttribute(k, v) {
      const key = String(k);
      const val = String(v);
      this.attributes.set(key, val);
      if (key === "id" && val) {
        byId.set(val, this);
      }
    }
    getAttribute(k) {
      const key = String(k);
      return this.attributes.has(key) ? this.attributes.get(key) : null;
    }
    hasAttribute(k) {
      return this.attributes.has(String(k));
    }
    removeAttribute(k) {
      this.attributes.delete(String(k));
    }
    toggleAttribute(k, on) {
      const want = on === undefined ? !this.hasAttribute(k) : !!on;
      if (want) this.setAttribute(k, "");
      else this.removeAttribute(k);
      return want;
    }
    get children() {
      return this.childNodes.filter((n) => n instanceof Element);
    }
    get childElementCount() {
      return this.children.length;
    }
    get firstChild() {
      return this.childNodes[0] || null;
    }
    get firstElementChild() {
      return this.children[0] || null;
    }
    get lastElementChild() {
      const c = this.children;
      return c[c.length - 1] || null;
    }
    get parentElement() {
      return this.parentNode instanceof Element ? this.parentNode : null;
    }
    sibling(d) {
      if (!this.parentNode) return null;
      const c = this.parentNode.children;
      return c[c.indexOf(this) + d] || null;
    }
    get previousElementSibling() {
      return this.sibling(-1);
    }
    get nextElementSibling() {
      return this.sibling(1);
    }
    get textContent() {
      return this.childNodes.map((n) => n.textContent).join("");
    }
    set textContent(v) {
      this.replaceChildren(String(v ?? ""));
    }
    get innerText() {
      return this.textContent;
    }
    set innerHTML(_v) {
      this.replaceChildren();
    }
    adopt(k) {
      if (k instanceof Element && k.tagName === "#FRAGMENT") {
        return [...k.childNodes];
      }
      const n = k instanceof Element || k instanceof Text ? k : new Text(k);
      if (n.parentNode) {
        const idx = n.parentNode.childNodes.indexOf(n);
        if (idx >= 0) n.parentNode.childNodes.splice(idx, 1);
      }
      n.parentNode = this;
      return [n];
    }
    append(...ks) {
      for (const k of ks) {
        for (const n of this.adopt(k)) {
          n.parentNode = this;
          this.childNodes.push(n);
        }
      }
    }
    appendChild(k) {
      this.append(k);
      return k;
    }
    prepend(...ks) {
      const nodes = [];
      for (const k of ks) {
        for (const n of this.adopt(k)) {
          n.parentNode = this;
          nodes.push(n);
        }
      }
      this.childNodes.unshift(...nodes);
    }
    insertBefore(k, ref) {
      const nodes = this.adopt(k);
      const i = ref ? this.childNodes.indexOf(ref) : -1;
      for (let idx = 0; idx < nodes.length; idx++) {
        const n = nodes[idx];
        n.parentNode = this;
        if (i < 0) this.childNodes.push(n);
        else this.childNodes.splice(i + idx, 0, n);
      }
      return k;
    }
    removeChild(k) {
      const idx = this.childNodes.indexOf(k);
      if (idx >= 0) this.childNodes.splice(idx, 1);
      k.parentNode = null;
      return k;
    }
    replaceChildren(...ks) {
      for (const n of this.childNodes) n.parentNode = null;
      this.childNodes = [];
      this.append(...ks);
    }
    remove() {
      if (this.parentNode) this.parentNode.removeChild(this);
    }
    replaceWith(n) {
      const p = this.parentNode;
      if (!p) return;
      const i = p.childNodes.indexOf(this);
      this.parentNode = null;
      p.childNodes.splice(i, 1);
      const adopted = p.adopt(n);
      for (let k = 0; k < adopted.length; k++) {
        adopted[k].parentNode = p;
        p.childNodes.splice(i + k, 0, adopted[k]);
      }
    }
    before(n) {
      if (this.parentNode) this.parentNode.insertBefore(n, this);
    }
    after(n) {
      if (this.parentNode) this.parentNode.insertBefore(n, this.nextElementSibling);
    }
    contains(n) {
      for (let x = n; x; x = x.parentNode) if (x === this) return true;
      return false;
    }
    setPointerCapture(id) {
      this._capturedPointers.add(id);
    }
    hasPointerCapture(id) {
      return this._capturedPointers.has(id);
    }
    releasePointerCapture(id) {
      this._capturedPointers.delete(id);
    }
    addEventListener(t, f) {
      (this.listeners[t] ||= []).push(f);
    }
    removeEventListener(t, f) {
      this.listeners[t] = (this.listeners[t] || []).filter((x) => x !== f);
    }
    dispatchEvent(ev) {
      ev.target ||= this;
      const e = {
        currentTarget: this,
        defaultPrevented: false,
        preventDefault() {
          this.defaultPrevented = true;
        },
        stopPropagation() {},
        ...ev,
      };
      for (const f of [...(this.listeners[ev.type] || [])]) {
        f.call(this, e);
      }
      if (this.tagName === "BUTTON" && ev.key === " " && (ev.type === "keydown" || ev.type === "keyup")) {
        const armed = this.spaceDown;
        this.spaceDown = ev.type === "keydown" && !e.defaultPrevented;
        if (ev.type === "keyup" && armed && !this.disabled && !e.defaultPrevented) this.click();
      } else if (
        this.tagName === "BUTTON" &&
        !this.disabled &&
        !e.defaultPrevented &&
        ev.type === "keydown" &&
        ev.key === "Enter"
      ) {
        this.click();
      }
      return true;
    }
    click() {
      if (this.disabled) return;
      if (this.tagName === "A" && (this.hasAttribute("download") || this.hasAttribute("href"))) {
        const href = this.getAttribute("href") || "";
        downloads.push({
          download: this.getAttribute("download") || "",
          href,
          blob: blobUrls.get(href) || null,
        });
      }
      this.dispatchEvent({ type: "click" });
    }
    focus() {
      doc.activeElement = this;
      this.dispatchEvent({ type: "focus" });
      for (const f of doc.listeners.focusin || []) f({ type: "focusin", target: this });
    }
    blur() {
      if (doc.activeElement === this) doc.activeElement = body;
    }
    select() {}
    scrollIntoView() {
      this.scrolledTo = true;
    }
    getBoundingClientRect() {
      return { left: 0, top: 0, right: 120, bottom: 24, width: 120, height: 24 };
    }
    getClientRects() {
      for (let x = this; x instanceof Element; x = x.parentNode) if (x.hidden) return [];
      return [this.getBoundingClientRect()];
    }
    matches(sel) {
      return parseSelector(sel).some((steps) => matchSteps(this, steps));
    }
    closest(sel) {
      for (let x = this; x instanceof Element; x = x.parentNode) if (x.matches(sel)) return x;
      return null;
    }
    *all() {
      for (const c of this.children) {
        yield c;
        yield* c.all();
      }
    }
    querySelectorAll(sel) {
      const ss = parseSelector(sel);
      return [...this.all()].filter((e) => ss.some((steps) => matchSteps(e, steps)));
    }
    querySelector(sel) {
      return this.querySelectorAll(sel)[0] || null;
    }
    showModal() {
      this.open = true;
    }
    close() {
      this.open = false;
    }
  }

  const root = new Element("html");
  body = new Element("body");
  root.append(body);

  const VOID_TAGS = new Set([
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta",
    "param", "source", "track", "wbr", "circle", "path",
  ]);
  const decodeHtml = (s) =>
    s.replace(/&(?:amp|lt|gt|quot|#39|#xFE0E);/gi, (m) => ({
      "&amp;": "&",
      "&lt;": "<",
      "&gt;": ">",
      "&quot;": '"',
      "&#39;": "'",
      "&#xFE0E;": "",
    }[m.toLowerCase()] ?? m));
  const bodyMatch = /<body\b[^>]*>([\s\S]*?)<\/body>/i.exec(html);
  const bodyHtml = bodyMatch ? bodyMatch[1] : html;
  const stack = [body];
  let skipUntil = null;
  const tokRe = /<!--[\s\S]*?-->|<\/([a-zA-Z][\w-]*)\s*>|<([a-zA-Z][\w-]*)([^<>]*?)(\/?)>|([^<]+)/g;
  for (const tok of bodyHtml.matchAll(tokRe)) {
    if (tok[0].startsWith("<!--")) continue;
    if (skipUntil) {
      if (tok[1] && tok[1].toLowerCase() === skipUntil) skipUntil = null;
      continue;
    }
    if (tok[1]) {
      const closeTag = tok[1].toUpperCase();
      while (stack.length > 1) {
        const popped = stack.pop();
        if (popped.tagName === closeTag) break;
      }
      continue;
    }
    if (tok[2]) {
      const tag = tok[2];
      const lower = tag.toLowerCase();
      const attrStr = tok[3] || "";
      const selfClose = Boolean(tok[4]) || VOID_TAGS.has(lower);
      const el = new Element(tag);
      for (const am of attrStr.matchAll(/\b([a-zA-Z_:][\w:.-]*)(?:=(?:"([^"]*)"|'([^']*)'|([^\s"'>]+)))?/g)) {
        const aname = am[1];
        const aval = am[2] ?? am[3] ?? am[4] ?? "";
        el.setAttribute(aname, decodeHtml(aval));
        if (aname.toLowerCase() === "id" && aval) {
          if (!pageSpecs.has(aval)) pageSpecs.set(aval, { tag, attrs: attrStr });
        }
      }
      stack[stack.length - 1].append(el);
      if (!selfClose) {
        if (lower === "script" || lower === "style") skipUntil = lower;
        else stack.push(el);
      }
      continue;
    }
    if (tok[5] && tok[5].trim()) {
      stack[stack.length - 1].append(new Text(decodeHtml(tok[5])));
    }
  }

  function buildElementFromSpec(id) {
    const spec = pageSpecs.get(id);
    const el = new Element(spec ? spec.tag : "div");
    el.id = id;
    if (spec) {
      if (/\bhidden\b/i.test(spec.attrs)) el.hidden = true;
      if (/\bdisabled\b/i.test(spec.attrs)) el.disabled = true;
      if (/\binert\b/i.test(spec.attrs)) el.inert = true;
      const cls = /\bclass="([^"]*)"/i.exec(spec.attrs);
      if (cls) el.className = cls[1];
      const typ = /\btype="([^"]*)"/i.exec(spec.attrs);
      if (typ) el.type = typ[1];
      for (const dm of spec.attrs.matchAll(/\bdata-([\w-]+)="([^"]*)"/g)) {
        el.setAttribute(`data-${dm[1]}`, dm[2]);
      }
    }
    body.append(el);
    byId.set(id, el);
    return el;
  }

  doc = {
    documentElement: root,
    body,
    activeElement: body,
    title: "Camset Editor",
    hidden: false,
    listeners: {},
    getElementById(id) {
      return byId.get(id) || buildElementFromSpec(id);
    },
    createElement: (t) => new Element(t),
    createElementNS: (_, t) => new Element(t),
    createTextNode: (s) => new Text(s),
    createDocumentFragment: () => new Element("#fragment"),
    querySelectorAll: (sel) => root.querySelectorAll(sel),
    querySelector: (sel) => root.querySelector(sel),
    contains: (n) => root.contains(n),
    addEventListener(t, f) {
      (this.listeners[t] ||= []).push(f);
    },
    removeEventListener(t, f) {
      this.listeners[t] = (this.listeners[t] || []).filter((x) => x !== f);
    },
    dispatchEvent(ev) {
      const e = { currentTarget: doc, target: doc.activeElement || body, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, stopPropagation() {}, ...ev };
      for (const f of [...(this.listeners[ev.type] || [])]) f.call(doc, e);
      return true;
    },
  };

  function makeStorage() {
    const kept = new Map();
    return {
      get length() {
        return kept.size;
      },
      key: (i) => Array.from(kept.keys())[i] ?? null,
      getItem: (k) => (kept.has(k) ? kept.get(k) : null),
      setItem: (k, v) => {
        kept.set(String(k), String(v));
      },
      removeItem: (k) => {
        kept.delete(String(k));
      },
      clear: () => kept.clear(),
    };
  }

  const winListeners = new Map();
  const sandbox = {
    console,
    document: doc,
    localStorage: makeStorage(),
    sessionStorage: makeStorage(),
    location: new URL(baseUrl),
    history: { replaceState() {}, pushState() {} },
    navigator: {
      platform: "MacIntel",
      userAgent: "node",
      clipboard: { writeText: async () => {} },
    },
    matchMedia: () => ({ matches: false, addEventListener() {}, removeEventListener() {} }),
    getComputedStyle: () => ({ display: "block", getPropertyValue: () => "" }),
    ResizeObserver: class {
      observe() {}
      disconnect() {}
    },
    MutationObserver: class {
      observe() {}
      disconnect() {}
    },
    IntersectionObserver: class {
      observe() {}
      disconnect() {}
    },
    CSS: { escape: (s) => String(s).replace(/["\\]/g, "\\$&") },
    innerWidth: 1280,
    innerHeight: 800,
    scrollX: 0,
    scrollY: 0,
    scrollTo(x, y) {
      sandbox.scrollX = Number(x) || 0;
      sandbox.scrollY = Number(y) || 0;
    },
    setTimeout(fn, ms, ...args) {
      if (timersClosed) return 0;
      const id = globalThis.setTimeout(fn, ms, ...args);
      timers.add({ kind: "t", id });
      return id;
    },
    clearTimeout(id) {
      globalThis.clearTimeout(id);
    },
    setInterval(fn, ms, ...args) {
      if (timersClosed) return 0;
      const id = globalThis.setInterval(fn, ms, ...args);
      timers.add({ kind: "i", id });
      return id;
    },
    clearInterval(id) {
      globalThis.clearInterval(id);
    },
    requestAnimationFrame(fn) {
      return sandbox.setTimeout(() => fn(Date.now()), 0);
    },
    cancelAnimationFrame(id) {
      sandbox.clearTimeout(id);
    },
    URL: class extends URL {
      static createObjectURL(blob) {
        const u = `blob:camset-test/${nextBlobId++}`;
        blobUrls.set(u, blob);
        return u;
      }
      static revokeObjectURL(u) {
        blobUrls.delete(u);
      }
    },
    URLSearchParams,
    Blob,
    Headers,
    AbortController,
    FormData: class {
      append() {}
    },
    TextEncoder,
    TextDecoder,
    DecompressionStream: globalThis.DecompressionStream,
    CompressionStream: globalThis.CompressionStream,
    Response,
    fetch(input, init) {
      const url = typeof input === "string" && input.startsWith("/") ? `${baseUrl}${input}` : input;
      return fetchImpl(url, init);
    },
    addEventListener(type, fn) {
      if (!winListeners.has(type)) winListeners.set(type, []);
      winListeners.get(type).push(fn);
    },
    removeEventListener(type, fn) {
      const list = winListeners.get(type);
      if (!list) return;
      const idx = list.indexOf(fn);
      if (idx !== -1) list.splice(idx, 1);
    },
    alert() {},
    confirm: () => true,
  };
  sandbox.window = sandbox;
  sandbox.self = sandbox;
  sandbox.globalThis = sandbox;

  let timersClosed = false;
  function cleanupTimers() {
    timersClosed = true;
    for (const t of timers) {
      if (t.kind === "t") globalThis.clearTimeout(t.id);
      else globalThis.clearInterval(t.id);
    }
    timers.clear();
  }

  return { context: vm.createContext(sandbox), sandbox, doc, downloads, cleanupTimers };
}

test("headless binary serves web assets, enforces auth/CSRF, completes API contract, and runs live JS client", async () => {
  const srv = await startHeadlessServer();
  try {
    // 1. Static asset serving and HTTP security headers
    const rootRes = await fetch(`${srv.baseUrl}/`);
    assert.equal(rootRes.status, 200);
    assert.equal(rootRes.headers.get("cross-origin-resource-policy"), "same-origin");
    assert.ok(rootRes.headers.get("content-security-policy"), "CSP header should be set");
    const indexHtml = await rootRes.text();
    assert.ok(indexHtml.includes('id="login"') && indexHtml.includes('id="app"'));

    const cssHrefs = [...indexHtml.matchAll(/<link\b[^>]*rel="stylesheet"[^>]*href="([^"]+)"/g)].map(
      (m) => m[1],
    );
    if (cssHrefs.length > 0) {
      for (const href of cssHrefs) {
        const cssRes = await fetch(`${srv.baseUrl}${href}`);
        assert.equal(cssRes.status, 200, `stylesheet ${href} failed`);
        assert.ok((await cssRes.text()).length > 100);
      }
    } else {
      assert.ok(indexHtml.includes("<style>"), "expected inline <style> block in index.html");
    }

    for (const fontPath of ["/font-inter.ttf", "/font-ubuntu.ttf", "/font-hack.ttf"]) {
      const fontRes = await fetch(`${srv.baseUrl}${fontPath}`);
      assert.equal(fontRes.status, 200, `font ${fontPath} failed`);
      const ct = (fontRes.headers.get("content-type") || "").toLowerCase();
      assert.ok(ct.startsWith("font/ttf"), `font ${fontPath} unexpected content-type ${ct}`);
      const fontBytes = Buffer.from(await fontRes.arrayBuffer());
      assert.ok(fontBytes.length > 50_000, `font ${fontPath} unexpectedly small: ${fontBytes.length}`);
      const magic = fontBytes.subarray(0, 4);
      const validSfnt =
        (magic[0] === 0x00 && magic[1] === 0x01 && magic[2] === 0x00 && magic[3] === 0x00) ||
        magic.toString("ascii") === "OTTO" ||
        magic.toString("ascii") === "ttcf";
      assert.ok(validSfnt, `font ${fontPath} missing valid TTF/OTF header`);
    }

    const scriptSrcs = [...indexHtml.matchAll(/<script\s+[^>]*src="([^"]+)"/g)].map((m) => m[1]);
    assert.ok(scriptSrcs.length >= 8, `expected script tags in index.html, got ${scriptSrcs}`);
    const scripts = [];
    for (const src of scriptSrcs) {
      const jsRes = await fetch(`${srv.baseUrl}${src}`);
      assert.equal(jsRes.status, 200, `script ${src} failed`);
      const code = await jsRes.text();
      assert.ok(code.length > 0, `script ${src} was empty`);
      scripts.push({ src, code });
    }

    // 2. Security & auth gates
    const unauth = await fetch(`${srv.baseUrl}/api/state`, { method: "POST", body: "{}" });
    assert.equal(unauth.status, 401);

    const badCode = await fetch(`${srv.baseUrl}/api/login`, {
      method: "POST",
      headers: { "X-Camset-Code": "wrong-code" },
      body: "{}",
    });
    assert.equal(badCode.status, 401);

    const crossSite = await fetch(`${srv.baseUrl}/api/login`, {
      method: "POST",
      headers: {
        "X-Camset-Code": srv.accessCode,
        "Sec-Fetch-Site": "cross-site",
      },
      body: "{}",
    });
    assert.equal(crossSite.status, 403);

    const badHost = await rawHttpRequest({
      port: srv.port,
      method: "POST",
      reqPath: "/api/login",
      headers: {
        Host: "evil.example",
        "X-Camset-Code": srv.accessCode,
        "Content-Length": "2",
      },
      body: "{}",
    });
    assert.equal(badHost.status, 403);

    const getApiRes = await fetch(`${srv.baseUrl}/api/state`, { method: "GET" });
    assert.equal(getApiRes.status, 404);
    const putRes = await fetch(`${srv.baseUrl}/api/state`, { method: "PUT" });
    assert.equal(putRes.status, 405);
    const crossOrigin = await fetch(`${srv.baseUrl}/api/login`, {
      method: "POST",
      headers: {
        Origin: "http://evil.example",
        "X-Camset-Code": srv.accessCode,
      },
      body: "{}",
    });
    assert.equal(crossOrigin.status, 403);

    // Verify /api/logout invalidates a live session token cleanly.
    const tmpLogin = await fetch(`${srv.baseUrl}/api/login`, {
      method: "POST",
      headers: { "X-Camset-Code": srv.accessCode },
      body: "{}",
    });
    assert.equal(tmpLogin.status, 200);
    const { session: tmpSession } = await tmpLogin.json();
    const logoutRes = await fetch(`${srv.baseUrl}/api/logout`, {
      method: "POST",
      headers: { "X-Camset-Session": tmpSession },
      body: "{}",
    });
    assert.equal(logoutRes.status, 200);
    const afterLogout = await fetch(`${srv.baseUrl}/api/state`, {
      method: "POST",
      headers: { "X-Camset-Session": tmpSession },
      body: "{}",
    });
    assert.equal(afterLogout.status, 401);
    assert.equal((await afterLogout.json()).session, "ended");

    // 3. Authenticated API round-trip against live Rust state
    const loginRes = await fetch(`${srv.baseUrl}/api/login`, {
      method: "POST",
      headers: { "X-Camset-Code": srv.accessCode },
      body: "{}",
    });
    assert.equal(loginRes.status, 200);
    const loginJson = await loginRes.json();
    assert.ok(loginJson.session && typeof loginJson.session === "string");
    assert.ok(loginJson.idle_hours > 0);
    const authHeaders = {
      "Content-Type": "application/json",
      "X-Camset-Session": loginJson.session,
    };

    const api = async (endpoint, payload = {}) => {
      const res = await fetch(`${srv.baseUrl}/api/${endpoint}`, {
        method: "POST",
        headers: authHeaders,
        body: JSON.stringify(payload),
      });
      return { status: res.status, json: await res.json() };
    };

    const s0 = await api("state");
    assert.equal(s0.status, 200);
    assert.equal(s0.json.file, null);
    assert.ok(Array.isArray(s0.json.samples) && s0.json.samples.length >= 16);

    const verifiedSample = s0.json.samples.find((s) => !s.draft && !s.partly_verified);
    const draftSample = s0.json.samples.find((s) => s.draft);
    assert.ok(verifiedSample, "expected a camera-verified sample");
    assert.ok(draftSample, "expected a draft sample");

    // Open verified sample camera and find an editable choice row
    const sampleReply = await api("sample", {
      model: verifiedSample.model,
      firmware: verifiedSample.firmware,
      discard: true,
    });
    assert.equal(sampleReply.status, 200);
    const opened = await api("state");
    assert.equal(opened.status, 200);
    assert.ok(opened.json.file, "expected opened file metadata after opening verified sample");
    assert.equal(opened.json.file.definition.model, verifiedSample.model);
    assert.equal(opened.json.file.definition.firmware, verifiedSample.firmware);
    assert.equal(typeof opened.json.file.can_save, "boolean");
    assert.ok(
      "send_blocked" in opened.json.file &&
        (opened.json.file.send_blocked === null || typeof opened.json.file.send_blocked === "string"),
    );
    assert.ok(opened.json.targets.length >= 1 && opened.json.tabs.length >= 1);

    const targetId = opened.json.targets[0][0];
    const menuName = opened.json.menu ?? (Array.isArray(opened.json.menus) && opened.json.menus[0]?.name) ?? "";
    let chosenRow = null;
    for (const tabName of opened.json.tabs) {
      const tabRes = await api("tab", { target: targetId, menu: menuName, tab: tabName });
      assert.equal(tabRes.status, 200);
      for (const grp of tabRes.json.groups || []) {
        for (const r of grp.rows || []) {
          if (
            r.kind === "choice" &&
            r.editable &&
            !r.locked &&
            Array.isArray(r.options) &&
            r.options.length > 1
          ) {
            const altOpt = r.options.find((o) => {
              const v = Array.isArray(o) ? o[0] : o;
              return String(v) !== String(r.value);
            });
            if (altOpt !== undefined) {
              chosenRow = {
                key: r.key,
                before: r.value,
                after: Array.isArray(altOpt) ? altOpt[0] : altOpt,
              };
              break;
            }
          }
        }
        if (chosenRow) break;
      }
      if (chosenRow) break;
    }
    assert.ok(chosenRow, "expected at least one editable multi-option choice row in verified sample");

    // Edit -> Undo -> Redo
    const setReply = await api("set", {
      target: targetId,
      menu: menuName,
      key: chosenRow.key,
      value: chosenRow.after,
    });
    assert.equal(setReply.status, 200);
    const afterSet = await api("state");
    assert.equal(afterSet.json.can_undo, true);
    assert.ok(afterSet.json.edits >= 1);

    const undoReply = await api("undo");
    assert.equal(undoReply.status, 200);
    const afterUndo = await api("state");
    assert.equal(afterUndo.json.can_undo, false);
    assert.equal(afterUndo.json.can_redo, true);

    const redoReply = await api("redo");
    assert.equal(redoReply.status, 200);
    const afterRedo = await api("state");
    assert.equal(afterRedo.json.can_redo, false);
    assert.equal(afterRedo.json.can_undo, true);

    // Download edited .DAT -> re-upload to /api/open -> confirm edited value persisted -> /api/csv & /api/layout & /api/reload_schemas
    const editedFileRes = await fetch(`${srv.baseUrl}/api/file`, {
      method: "POST",
      headers: authHeaders,
      body: JSON.stringify({ src: "a" }),
    });
    assert.equal(editedFileRes.status, 200);
    const editedDat = Buffer.from(await editedFileRes.arrayBuffer());

    const reopenDat = await fetch(`${srv.baseUrl}/api/open`, {
      method: "POST",
      headers: {
        "Content-Type": "application/octet-stream",
        "X-Camset-Session": loginJson.session,
        "X-File-Name": "REUPLOADED.DAT",
        "X-Camset-Discard": "1",
      },
      body: editedDat,
    });
    assert.equal(reopenDat.status, 200);
    let persistedVal = null;
    for (const tabName of (await api("state")).json.tabs) {
      const tr = await api("tab", { target: targetId, menu: menuName, tab: tabName });
      const hit = (tr.json.groups || []).flatMap((g) => g.rows || []).find((r) => r.key === chosenRow.key);
      if (hit) {
        persistedVal = hit.value;
        break;
      }
    }
    assert.equal(persistedVal, chosenRow.after, "re-opened .DAT must persist edited value");

    const csvRes = await fetch(`${srv.baseUrl}/api/csv`, {
      method: "POST",
      headers: authHeaders,
      body: JSON.stringify({ target: targetId }),
    });
    assert.equal(csvRes.status, 200);
    const csvText = await csvRes.text();
    assert.ok(csvText.length > 200 && csvText.includes("\n"), "expected non-empty CSV export");

    const layoutRes = await fetch(`${srv.baseUrl}/api/layout`, {
      method: "POST",
      headers: authHeaders,
      body: JSON.stringify({ src: "a" }),
    });
    assert.equal(layoutRes.status, 200);
    const layoutJson = JSON.parse(await layoutRes.text());
    assert.ok(layoutJson && typeof layoutJson === "object");

    const reloadRes = await api("reload_schemas");
    assert.equal(reloadRes.status, 200);
    assert.ok(reloadRes.json.n >= 16);

    // Prefs: per-browser theme stays refused over web (400); authenticated editing/display prefs toggle cleanly
    assert.equal((await api("prefs", { name: "theme", value: "dark" })).status, 400);
    assert.equal((await api("prefs", { name: "expert", value: true })).status, 200);
    assert.equal((await api("state")).json.prefs.expert, true);
    assert.equal((await api("prefs", { name: "expert", value: false })).status, 200);
    const idsOn = await api("prefs", { name: "show_record_ids", value: true });
    assert.equal(idsOn.status, 200);
    assert.equal((await api("state")).json.prefs.show_record_ids, true);
    assert.equal((await api("prefs", { name: "show_record_ids", value: false })).status, 200);

    // Export DAT -> Open as Compare B -> Compare -> Compare Cell -> Close A -> Close B
    const fileRes = await fetch(`${srv.baseUrl}/api/file`, {
      method: "POST",
      headers: authHeaders,
      body: JSON.stringify({ src: "a" }),
    });
    assert.equal(fileRes.status, 200);
    const datBytes = Buffer.from(await fileRes.arrayBuffer());
    assert.ok(datBytes.length > 1000, "expected non-trivial CAMSET DAT download");

    const openBRes = await fetch(`${srv.baseUrl}/api/open_b`, {
      method: "POST",
      headers: {
        "Content-Type": "application/octet-stream",
        "X-Camset-Session": loginJson.session,
        "X-File-Name": "LIVE_B.DAT",
        "X-Camset-Discard": "1",
      },
      body: datBytes,
    });
    assert.equal(openBRes.status, 200);
    const openBState = await api("state");
    assert.ok(openBState.json.compare.b, "File B should be loaded");

    const cmpRes = await api("compare", { cols: [["a", 0], ["b", 0]], diff_filter: "all" });
    assert.equal(cmpRes.status, 200);
    assert.ok(Array.isArray(cmpRes.json.rows) && cmpRes.json.rows.length > 0);
    assert.ok(openBState.json.file.sample_words, "Compare A state metadata should expose sample_words");

    const cellRes = await api("compare_cell", { src: "a", target: targetId, key: chosenRow.key });
    assert.equal(cellRes.status, 200);
    assert.ok(cellRes.json.row && Array.isArray(cellRes.json.row.options), "compare_cell should return row options");

    const closeAReply = await api("close_a", { discard: true });
    assert.equal(closeAReply.status, 200);
    const closeAState = await api("state");
    assert.equal(closeAState.json.file, null, "expected File A closed");
    assert.ok(closeAState.json.compare.b, "File B stays open when File A closes");

    const closeBReply = await api("close_b", { discard: true });
    assert.equal(closeBReply.status, 200);
    assert.equal((await api("state")).json.compare.b, null);

    // Open draft sample and verify edit_draft unlocks it cleanly
    const draftSampleReply = await api("sample", {
      model: draftSample.model,
      firmware: draftSample.firmware,
      discard: true,
    });
    assert.equal(draftSampleReply.status, 200);
    const draftBefore = await api("state");
    assert.equal(draftBefore.json.file.edit_draft, true);
    assert.equal(draftBefore.json.file.draft_editing, false);
    assert.equal(draftBefore.json.file.view_only, null);

    const unlockReply = await api("edit_draft", { src: "a" });
    assert.equal(unlockReply.status, 200);
    const draftAfter = await api("state");
    assert.equal(draftAfter.json.file.edit_draft, false);
    assert.equal(draftAfter.json.file.draft_editing, true);
    assert.equal(draftAfter.json.file.view_only, null);

    assert.equal((await api("close_all", { discard: true })).status, 200);

    // Encrypted CASE FTP lifecycle over real HTTP
    const caseBytes = buildCaseContainer(datBytes, "LiveCase#1");
    const uploadCase = () =>
      fetch(`${srv.baseUrl}/api/open`, {
        method: "POST",
        headers: {
          "Content-Type": "application/octet-stream",
          "X-Camset-Session": loginJson.session,
          "X-File-Name": "FTPSET.DAT",
          "X-Camset-Discard": "1",
        },
        body: caseBytes,
      });
    const ftpLocked = await uploadCase();
    assert.equal(ftpLocked.status, 200);
    assert.equal((await ftpLocked.json()).ftp_locked, true);
    assert.equal((await api("ftp_unlock_cancel")).status, 200);

    assert.equal((await uploadCase()).status, 200);
    const ftpUnlocked = await api("ftp_unlock", { password: "LiveCase#1" });
    assert.equal(ftpUnlocked.status, 200);
    assert.equal(ftpUnlocked.json.ok, true);
    assert.equal((await api("ftp_revert_all")).status, 200);

    const ftpDlRes = await fetch(`${srv.baseUrl}/api/ftp_download`, {
      method: "POST",
      headers: authHeaders,
      body: JSON.stringify({ password: "LiveCase#2" }),
    });
    assert.equal(ftpDlRes.status, 200);
    const decFtp = decryptCaseContainer(Buffer.from(await ftpDlRes.arrayBuffer()), "LiveCase#2");
    assert.equal(decFtp.subarray(0, 4).toString("hex"), Buffer.from(datBytes).subarray(0, 4).toString("hex"));
    assert.equal((await api("ftp_close")).status, 200);

    // 4. Execute actual fetched JS frontend scripts inside VM DOM sandbox against live backend
    const vmEnv = createDomSandbox(indexHtml, srv.baseUrl, fetch);
    try {
      for (const { src, code } of scripts) {
        vm.runInContext(code, vmEnv.context, { filename: src });
      }
      assert.equal(vmEnv.doc.getElementById("login").hidden, false, "login form visible on boot");
      assert.equal(vmEnv.doc.getElementById("app").hidden, true, "app shell hidden before login");

      vmEnv.doc.getElementById("code").value = srv.accessCode;
      vmEnv.doc.getElementById("login-form").dispatchEvent({ type: "submit" });

      const bootDeadline = Date.now() + 8_000;
      while (Date.now() < bootDeadline) {
        if (!vmEnv.doc.getElementById("app").hidden && vmEnv.doc.getElementById("login").hidden) {
          break;
        }
        await sleep(50);
      }
      assert.equal(vmEnv.doc.getElementById("app").hidden, false, "Live JS boot reveals #app");
      assert.equal(vmEnv.doc.getElementById("login").hidden, true, "Live JS boot hides #login");

      const modelJson = JSON.stringify(verifiedSample.model);
      const fwJson = JSON.stringify(verifiedSample.firmware);
      await vm.runInContext(
        `act("sample", { model: ${modelJson}, firmware: ${fwJson}, discard: true })`,
        vmEnv.context,
      );

      const renderDeadline = Date.now() + 5_000;
      let contentEl = vmEnv.doc.getElementById("content");
      while (Date.now() < renderDeadline && (!contentEl || contentEl.children.length === 0)) {
        await sleep(50);
        contentEl = vmEnv.doc.getElementById("content");
      }
      assert.ok(contentEl && contentEl.children.length > 0, "Live JS should render setting groups in #content");
      assert.equal(
        vm.runInContext("state && state.file && state.file.definition && state.file.definition.model", vmEnv.context),
        verifiedSample.model,
      );
      assert.ok(
        vmEnv.doc.getElementById("side").textContent.length > 0,
        "Live JS should populate #side navigation for opened sample",
      );

      // UI interactions inside nested VM DOM: tab click, search input filtering, modal dialogs, and Compare mode
      const sideButtons = [...vmEnv.doc.getElementById("side").querySelectorAll("button")].filter((b) =>
        (b.getAttribute("data-ctl") || "").startsWith("tab:"),
      );
      assert.ok(sideButtons.length >= 2, "expected multiple camera tab buttons in #side");
      const beforeTab = vm.runInContext("view.tab", vmEnv.context);
      const otherTabBtn = sideButtons.find((b) => b.getAttribute("data-ctl") !== `tab:${beforeTab}`);
      assert.ok(otherTabBtn, "expected another tab button to switch to");
      otherTabBtn.click();
      const tabSwitchDeadline = Date.now() + 4_000;
      while (Date.now() < tabSwitchDeadline && vm.runInContext("view.tab", vmEnv.context) === beforeTab) {
        await sleep(50);
      }
      assert.notEqual(vm.runInContext("view.tab", vmEnv.context), beforeTab, "tab click should navigate views");

      const searchEl = vmEnv.doc.getElementById("search");
      searchEl.value = "ISO";
      searchEl.dispatchEvent({ type: "input" });
      await sleep(450);
      assert.ok(vmEnv.doc.getElementById("content").textContent.length > 0, "search results rendered");
      vmEnv.doc.getElementById("b-clear").click();
      await sleep(100);

      vmEnv.doc.getElementById("b-camera").click();
      assert.equal(vmEnv.doc.getElementById("connect").hidden, false, "#connect dialog opens");
      vmEnv.doc.dispatchEvent({ type: "keydown", key: "Escape", preventDefault() {}, stopPropagation() {} });
      vmEnv.doc.getElementById("b-settings").click();
      assert.equal(vmEnv.doc.getElementById("settings").hidden, false, "#settings dialog opens");
      vmEnv.doc.dispatchEvent({ type: "keydown", key: "Escape", preventDefault() {}, stopPropagation() {} });

      // Load File B over HTTP then click Compare button in VM DOM
      const openBForVm = await fetch(`${srv.baseUrl}/api/open_b`, {
        method: "POST",
        headers: {
          "Content-Type": "application/octet-stream",
          "X-Camset-Session": loginJson.session,
          "X-File-Name": "VM_B.DAT",
          "X-Camset-Discard": "1",
        },
        body: datBytes,
      });
      assert.equal(openBForVm.status, 200);
      await vm.runInContext("api('state', { target: view.target }).then((s) => { state = s; render(); })", vmEnv.context);
      vmEnv.doc.getElementById("b-compare").click();
      const cmpDeadline = Date.now() + 5_000;
      while (Date.now() < cmpDeadline) {
        const cmpReady =
          !vmEnv.doc.getElementById("bar-compare").hidden &&
          vm.runInContext(
            "Boolean(typeof shownPage !== 'undefined' && shownPage && shownPage.name === 'compare' && drawn === contentKey())",
            vmEnv.context,
          );
        if (cmpReady) break;
        await sleep(50);
      }
      assert.equal(vmEnv.doc.getElementById("bar-compare").hidden, false, "Compare bar visible in UI");
      assert.ok(vmEnv.doc.getElementById("content").children.length > 0, "Compare rows rendered in #content");
      assert.ok(Boolean(vmEnv.doc.getElementById("content").querySelector(".cmp-picks")), "Compare picker rendered in #content");
      const emptyPickBtn = vmEnv.doc.getElementById("content").querySelector('button.sel.cmp-slot-empty[data-col="a:1"]');
      assert.ok(Boolean(emptyPickBtn), "Empty memory slot button carries .cmp-slot-empty in Compare picker");
      assert.match(String(emptyPickBtn.getAttribute("title") || ""), /Not set up on the camera yet/);
      emptyPickBtn.click();
      const emptyChipDeadline = Date.now() + 5_000;
      while (Date.now() < emptyChipDeadline) {
        if (vmEnv.doc.getElementById("content").querySelector(".cmp-empty-chip")) break;
        await sleep(50);
      }
      const emptyChip = vmEnv.doc.getElementById("content").querySelector(".cmp-empty-chip");
      assert.ok(Boolean(emptyChip), "Compare column header renders .cmp-empty-chip for unregistered memory slot");
      assert.equal(emptyChip.textContent, "Not set up");
      assert.match(String(emptyChip.getAttribute("title") || ""), /Camera Set\. Memory/);
      const cmpNames = [...vmEnv.doc.getElementById("content").querySelectorAll("td.cmp-name")].map((n) => n.textContent || "");
      assert.ok(!cmpNames.some((n) => n.includes("(one slot)")), "Compare rows must never show confusing '(one slot)' suffix");

      // Switch back to 4-pane Edit > Shooting > Image Quality/Rec and verify clicking & changing the inline
      // Recording Media dropdown stays in Shooting > Image Quality/Rec and live-updates the Image Quality Settings table.
      vmEnv.doc.getElementById("b-edit").click();
      await vm.runInContext(
        `view.mode = "edit"; view.page = "tab"; view.tab = "Shooting"; view.group = "Image Quality/Rec"; xp.foldMode = "all-open"; drawSide(); drawContent(contentKey(), true);`,
        vmEnv.context,
      );
      const iqDeadline = Date.now() + 5_000;
      while (Date.now() < iqDeadline) {
        const iqMd = [...vmEnv.doc.getElementById("content").querySelectorAll(".custom-md-row")]
          .find((el) => (el.textContent || "").includes("Image Quality Settings"));
        if (iqMd) {
          iqMd.click();
          await sleep(50);
        }
        if (vmEnv.doc.getElementById("detail").querySelector(".iq-rm select")
          || vmEnv.doc.getElementById("content").querySelector(".iq-rm select")) break;
        await sleep(50);
      }
      const iqRoot = vmEnv.doc.getElementById("detail").querySelector(".iq-rm select")
        ? vmEnv.doc.getElementById("detail")
        : vmEnv.doc.getElementById("content");
      const iqRmSel = iqRoot.querySelector(".iq-rm select");
      assert.ok(Boolean(iqRmSel), "Shooting > Image Quality/Rec renders .iq-rm select in Detail");
      iqRmSel.click();
      iqRmSel.focus();
      assert.equal(
        vm.runInContext("view.group", vmEnv.context),
        "Image Quality/Rec",
        "Clicking Recording Media dropdown must keep active group on Image Quality/Rec",
      );
      const sortOpt = [...iqRmSel.querySelectorAll("option")].find((o) => (o.textContent || "").includes("Sort Recording"));
      assert.ok(Boolean(sortOpt), "Recording Media dropdown offers Sort Recording");
      const slot1Opt = [...iqRmSel.querySelectorAll("option")].find((o) => (o.textContent || "").trim() === "Slot 1");
      assert.ok(Boolean(slot1Opt), "Recording Media dropdown offers Slot 1");
      // First switch to Slot 1 if already on Sort Recording, then switch to Sort Recording.
      if (iqRmSel.value === sortOpt.value) {
        iqRmSel.value = slot1Opt.value;
        iqRmSel.dispatchEvent({ type: "change" });
        const slot1Deadline = Date.now() + 5_000;
        while (Date.now() < slot1Deadline) {
          const hdrs = [...iqRoot.querySelectorAll(".iq-tbl thead th")].map((th) => (th.textContent || "").trim());
          if (hdrs.length === 2 && hdrs[1] === "Slot 1") break;
          await sleep(50);
        }
      }
      const iqRmSel2 = iqRoot.querySelector(".iq-rm select");
      iqRmSel2.value = sortOpt.value;
      iqRmSel2.dispatchEvent({ type: "change" });
      const sortHdrDeadline = Date.now() + 5_000;
      while (Date.now() < sortHdrDeadline) {
        const hdrs = [...iqRoot.querySelectorAll(".iq-tbl thead th")].map((th) => (th.textContent || "").trim());
        if (hdrs.includes("Slot 1") && hdrs.includes("Slot 2")) break;
        await sleep(50);
      }
      assert.equal(
        vm.runInContext("view.group", vmEnv.context),
        "Image Quality/Rec",
        "Changing Recording Media dropdown must stay in Shooting > Image Quality/Rec",
      );
      const iqHdrs = [...iqRoot.querySelectorAll(".iq-tbl thead th")].map((th) => (th.textContent || "").trim());
      assert.deepEqual(iqHdrs, ["Parameter", "Slot 1", "Slot 2"]);
    } finally {
      vmEnv.cleanupTimers();
    }
  } finally {
    await srv.stop();
  }
});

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
          if (parsed.protocol !== "ws:") {
            throw new Error(`MinimalCdpWebSocket only supports ws:// URLs (got ${parsed.protocol})`);
          }
          this.readyState = MinimalCdpWebSocket.CONNECTING;
          this._socket = null;
          this._req = null;
          this._buf = Buffer.alloc(0);
          this._fragments = [];
          this._fragOpcode = 0;
          this._closeFired = false;

          const key = crypto.randomBytes(16).toString("base64");
          const expectedAccept = crypto
            .createHash("sha1")
            .update(`${key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
            .digest("base64");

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
            if (!this._closeFired) {
              this._fail(new Error(`WebSocket handshake failed: HTTP ${res.statusCode}`));
            }
          });
          req.on("error", (err) => {
            if (!this._closeFired) this._fail(err);
          });
          req.on("upgrade", (res, socket, head) => {
            this._req = null;
            const accept = String(res.headers["sec-websocket-accept"] || "");
            if (accept !== expectedAccept) {
              socket.destroy();
              this._fail(new Error("WebSocket handshake rejected: bad Sec-WebSocket-Accept"));
              return;
            }
            if (this.readyState !== MinimalCdpWebSocket.CONNECTING) {
              socket.destroy();
              this._finishClose();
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
            if (head && head.length) {
              setImmediate(() => {
                if (this._socket && !this._closeFired) this._onData(head);
              });
            }
          });
          req.end();
        }

        send(data) {
          if (this.readyState !== MinimalCdpWebSocket.OPEN) {
            throw new Error("WebSocket is not open");
          }
          const payload = Buffer.isBuffer(data) ? data : Buffer.from(String(data), "utf8");
          this._sendFrame(0x1, payload);
        }

        close() {
          if (
            this.readyState === MinimalCdpWebSocket.CLOSING ||
            this.readyState === MinimalCdpWebSocket.CLOSED
          ) {
            return;
          }
          this.readyState = MinimalCdpWebSocket.CLOSING;
          if (this._socket && !this._socket.destroyed) {
            try {
              this._sendFrame(0x8, Buffer.alloc(0));
              this._socket.end();
            } catch {}
            setTimeout(() => {
              if (!this._closeFired) this._socket?.destroy();
            }, 200).unref();
          } else {
            this._req?.destroy();
            this._finishClose();
          }
        }

        _sendFrame(opcode, payload) {
          if (!this._socket || !this._socket.writable) return;
          const len = payload.length;
          let header;
          if (len < 126) {
            header = Buffer.from([0x80 | opcode, 0x80 | len]);
          } else if (len <= 0xffff) {
            header = Buffer.allocUnsafe(4);
            header[0] = 0x80 | opcode;
            header[1] = 0x80 | 126;
            header.writeUInt16BE(len, 2);
          } else {
            header = Buffer.allocUnsafe(10);
            header[0] = 0x80 | opcode;
            header[1] = 0x80 | 127;
            header.writeBigUInt64BE(BigInt(len), 2);
          }
          const mask = crypto.randomBytes(4);
          const masked = Buffer.allocUnsafe(len);
          for (let i = 0; i < len; i++) {
            masked[i] = payload[i] ^ mask[i & 3];
          }
          this._socket.write(Buffer.concat([header, mask, masked]));
        }

        _onData(chunk) {
          this._buf = this._buf.length ? Buffer.concat([this._buf, chunk]) : chunk;
          while (this._buf.length >= 2) {
            const b0 = this._buf[0];
            const b1 = this._buf[1];
            const fin = (b0 & 0x80) !== 0;
            const opcode = b0 & 0x0f;
            const masked = (b1 & 0x80) !== 0;
            let payloadLen = b1 & 0x7f;
            let offset = 2;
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
              const maskKey = this._buf.subarray(offset, offset + 4);
              const unmasked = Buffer.allocUnsafe(payloadLen);
              for (let i = 0; i < payloadLen; i++) {
                unmasked[i] = payload[i] ^ maskKey[i & 3];
              }
              payload = unmasked;
            }
            this._buf = this._buf.subarray(offset + maskLen + payloadLen);

            if (opcode === 0x8) {
              if (this.readyState === MinimalCdpWebSocket.OPEN) {
                this.readyState = MinimalCdpWebSocket.CLOSING;
                try {
                  this._sendFrame(0x8, Buffer.alloc(0));
                  this._socket?.end();
                } catch {}
              }
              this._finishClose();
              break;
            }
            if (opcode === 0x9) {
              if (this.readyState === MinimalCdpWebSocket.OPEN) {
                this._sendFrame(0xa, payload);
              }
              continue;
            }
            if (opcode === 0xa) {
              continue;
            }

            if (opcode !== 0x0) {
              this._fragOpcode = opcode;
              this._fragments = [Buffer.from(payload)];
            } else {
              this._fragments.push(Buffer.from(payload));
            }
            if (fin) {
              const full =
                this._fragments.length === 1 ? this._fragments[0] : Buffer.concat(this._fragments);
              const msgOpcode = this._fragOpcode;
              this._fragments = [];
              this._fragOpcode = 0;
              const ev = new Event("message");
              ev.data = msgOpcode === 0x1 ? full.toString("utf8") : full;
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

async function launchHeadlessChrome(chromeBin) {
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "camset-chrome-cdp-"));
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
      const graceful = await Promise.race([
        exitPromise.then(() => true),
        sleep(1_000).then(() => false),
      ]);
      if (!graceful && proc.exitCode === null) {
        killTree("SIGTERM");
        const stopped = await Promise.race([
          exitPromise.then(() => true),
          sleep(2_000).then(() => false),
        ]);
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
      const timer = setTimeout(() => {
        reject(new Error(`Chrome did not open DevTools port in time; stderr:\n${stderr}`));
      }, 25_000);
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

    const targetsRes = await httpFetch(`http://127.0.0.1:${debugPort}/json/list`);
    const targets = await targetsRes.json();
    let target = targets.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
    if (!target) {
      const newRes = await httpFetch(`http://127.0.0.1:${debugPort}/json/new?about:blank`, { method: "PUT" });
      target = await newRes.json();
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
    const errors = [];
    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(String(ev.data));
      if (msg.method === "Runtime.exceptionThrown") {
        const d = msg.params?.exceptionDetails;
        errors.push(`exception: ${d?.exception?.description || d?.text || "unknown"}`);
      }
      if (msg.id && pending.has(msg.id)) {
        const { resolve, reject } = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) reject(new Error(`CDP ${msg.error.message || JSON.stringify(msg.error)}`));
        else resolve(msg.result);
      }
    });
    ws.addEventListener("close", () => {
      for (const { reject } of pending.values()) {
        reject(new Error("Chrome CDP WebSocket closed"));
      }
      pending.clear();
    });

    cdp = (method, params = {}) => new Promise((resolve, reject) => {
      if (!ws || ws.readyState !== CdpWebSocket.OPEN) {
        reject(new Error(`CDP socket not open for ${method}`));
        return;
      }
      const id = nextId++;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });

    await cdp("Page.bringToFront").catch(() => {});
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true }).catch(() => {});

    const evalJs = async (expression) => {
      const res = await cdp("Runtime.evaluate", {
        expression,
        awaitPromise: true,
        returnByValue: true,
      });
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

test("headless Chromium real CSS layout & overflow check across Desktop (1280x860) and Mobile (390x844)", async (t) => {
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
      assert.fail(hint);
    }
    t.skip("Chromium/Chrome executable not found");
    return;
  }

  const srv = await startHeadlessServer();
  try {
    const browser = await launchHeadlessChrome(chromeBin);
    try {
    await browser.cdp("Page.enable");
    await browser.cdp("Runtime.enable");
    const cdpDrag = async (x0, y0, dx) => {
      const sx = Math.round(x0);
      const sy = Math.round(y0);
      const mx = sx + Math.round(dx / 2);
      const ex = sx + Math.round(dx);
      await browser.cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: sx, y: sy, button: "none", buttons: 0 });
      await browser.cdp("Input.dispatchMouseEvent", { type: "mousePressed", x: sx, y: sy, button: "left", buttons: 1, clickCount: 1 });
      await browser.cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: mx, y: sy, button: "left", buttons: 1 });
      await browser.cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: ex, y: sy, button: "left", buttons: 1 });
      await browser.cdp("Input.dispatchMouseEvent", { type: "mouseReleased", x: ex, y: sy, button: "left", buttons: 0, clickCount: 1 });
    };
    const auditPopupMenu = async (triggerSel, expectedItemText, label, menuSel = ".cmp-menu") => {
      const check = await browser.evalJs(`(async () => {
        const trigger = document.querySelector(${JSON.stringify(triggerSel)});
        if (!trigger) return { present: false };
        const ts = getComputedStyle(trigger);
        if (trigger.hidden || ts.display === "none" || ts.visibility === "hidden" || trigger.getBoundingClientRect().width < 1) {
          return { present: false };
        }
        trigger.click();
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        const menu = document.querySelector(${JSON.stringify(menuSel)});
        if (!menu || menu.hidden) return { present: true, opened: false };
        const mr = menu.getBoundingClientRect();
        const vw = window.innerWidth, vh = window.innerHeight;
        const inViewport = mr.left >= -2 && mr.top >= -2 && mr.right <= vw + 2 && mr.bottom <= vh + 2;
        const btns = [...menu.querySelectorAll("button")].filter((b) => {
          const r = b.getBoundingClientRect();
          return !b.hidden && getComputedStyle(b).display !== "none" && r.width > 1 && r.height > 1;
        });
        const overlaps = [];
        for (let i = 0; i < btns.length; i++) {
          for (let j = i + 1; j < btns.length; j++) {
            const a = btns[i].getBoundingClientRect(), b = btns[j].getBoundingClientRect();
            if (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 2 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 2) {
              overlaps.push([btns[i].textContent.trim(), btns[j].textContent.trim()]);
            }
          }
        }
        const want = ${JSON.stringify(expectedItemText)};
        const targetBtn = want ? btns.find((b) => (b.textContent || "").includes(want)) : btns[0];
        let hitOk = false;
        let hitDesc = null;
        if (targetBtn) {
          const tr = targetBtn.getBoundingClientRect();
          const cx = tr.left + tr.width / 2, cy = tr.top + tr.height / 2;
          const hit = document.elementFromPoint(cx, cy);
          hitOk = !!hit && (hit === targetBtn || targetBtn.contains(hit));
          hitDesc = hit ? (hit.tagName + "#" + hit.id + "." + hit.className) : "null";
        }
        trigger.click();
        await new Promise((r) => requestAnimationFrame(r));
        const closedMenu = document.querySelector(${JSON.stringify(menuSel)});
        const closedOk = !closedMenu || closedMenu.hidden;
        return { present: true, opened: true, inViewport, mr, vw, vh, overlaps, hasTarget: !!targetBtn, hitOk, hitDesc, closedOk };
      })()`);
      if (!check.present) return;
      assert.equal(check.opened, true, `${label}: ${triggerSel} did not open ${menuSel}`);
      assert.equal(check.inViewport, true, `${label}: ${menuSel} clipped outside viewport (${JSON.stringify(check.mr)} in ${check.vw}x${check.vh})`);
      assert.deepEqual(check.overlaps, [], `${label}: overlapping buttons inside ${menuSel}`);
      assert.equal(check.hasTarget, true, `${label}: expected item ${JSON.stringify(expectedItemText)} in ${menuSel}`);
      assert.equal(check.hitOk, true, `${label}: item ${JSON.stringify(expectedItemText)} blocked by ${check.hitDesc}`);
      assert.equal(check.closedOk, true, `${label}: clicking ${triggerSel} again did not close ${menuSel}`);
    };
    await browser.cdp("Emulation.setDeviceMetricsOverride", {
      width: 1280,
      height: 860,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await browser.cdp("Page.navigate", { url: srv.baseUrl });

    // Wait for #login to become ready
    const loginReady = await browser.evalJs(`(async () => {
      for (let i = 0; i < 80; i++) {
        const login = document.getElementById("login");
        const code = document.getElementById("code");
        if (login && !login.hidden && code) return true;
        await new Promise((r) => setTimeout(r, 50));
      }
      return false;
    })()`);
    assert.equal(loginReady, true, "Login screen failed to become ready in Chrome");

    const fontCheck = await browser.evalJs(`(async () => {
      await document.fonts.load("14px 'Camset Inter'");
      return {
        interLoaded: document.fonts.check("14px 'Camset Inter'"),
        families: [...document.fonts].map((f) => [f.family, f.status]),
      };
    })()`);
    assert.equal(fontCheck.interLoaded, true, `Expected 'Camset Inter' font to load, got ${JSON.stringify(fontCheck)}`);

    // Sign in with accessCode
    const signedIn = await browser.evalJs(`(async () => {
      const input = document.getElementById("code");
      const form = document.getElementById("login-form");
      input.value = ${JSON.stringify(srv.accessCode)};
      form.requestSubmit();
      for (let i = 0; i < 120; i++) {
        const app = document.getElementById("app");
        const welcome = document.querySelector(".welcome");
        if (app && !app.hidden && welcome) return true;
        await new Promise((r) => setTimeout(r, 50));
      }
      return false;
    })()`);
    assert.equal(signedIn, true, "Failed to log in to Camset web UI in Chrome");

    const auditViewport = async (vpName, width, height, mobile) => {
      await browser.cdp("Emulation.setDeviceMetricsOverride", {
        width,
        height,
        deviceScaleFactor: 1,
        mobile,
      });

      const audit = async (label) => {
        const res = await browser.evalJs(`(async () => {
          const waitSettled = async () => {
            for (let i = 0; i < 120; i++) {
              const busy = document.getElementById("busy");
              const pageSettled =
                typeof onWelcomePage === "function" && typeof contentKey === "function"
                  ? (onWelcomePage() ? drawn === welcomeKey() : drawn === contentKey())
                  : true;
              if ((!busy || busy.hidden) && pageSettled) break;
              await new Promise((r) => setTimeout(r, 40));
            }
            await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
            await new Promise((r) => setTimeout(r, 80));
          };
          await waitSettled();

          const vw = window.innerWidth;
          const docW = document.documentElement.scrollWidth;
          const isVisible = (el) => {
            if (!el) return false;
            for (let cur = el; cur && cur.nodeType === 1; cur = cur.parentElement) {
              if (cur.hidden) return false;
              const st = getComputedStyle(cur);
              if (st.display === "none" || st.visibility === "hidden" || st.opacity === "0") return false;
            }
            const r = el.getBoundingClientRect();
            return r.width > 1 && r.height > 1;
          };
          const clippedRect = (el) => {
            let r = el.getBoundingClientRect();
            let left = r.left, top = r.top, right = r.right, bottom = r.bottom;
            for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
              const st = getComputedStyle(p);
              if (st.overflowX !== "visible" || st.overflowY !== "visible") {
                const pr = p.getBoundingClientRect();
                left = Math.max(left, pr.left);
                top = Math.max(top, pr.top);
                right = Math.min(right, pr.right);
                bottom = Math.min(bottom, pr.bottom);
              }
            }
            return (right > left + 1 && bottom > top + 1) ? { left, top, right, bottom } : null;
          };
          const scopeKey = (el) => {
            const modal = el.closest("#windows > section:not([hidden]), #moremenu:not([hidden])");
            if (modal) return modal.id;
            if (el.closest("#top")) return "top";
            if (el.closest("#side")) return "side";
            if (el.closest("#statusbar")) return "statusbar";
            if (el.closest("#central")) return "central";
            return "root";
          };

          const ctls = [];
          for (const el of document.querySelectorAll('button, input:not([type="hidden"]), select, a[href]')) {
            if (!isVisible(el)) continue;
            const cr = clippedRect(el);
            if (!cr) continue;
            ctls.push({
              el,
              cr,
              scope: scopeKey(el),
              desc: (el.id ? "#" + el.id : el.tagName.toLowerCase()) + " " + JSON.stringify((el.textContent || el.getAttribute("aria-label") || el.value || "").trim().slice(0, 32)),
            });
          }
          const overlaps = [];
          for (let i = 0; i < ctls.length; i++) {
            for (let j = i + 1; j < ctls.length; j++) {
              const a = ctls[i], b = ctls[j];
              if (a.scope !== b.scope) continue;
              if (a.el.contains(b.el) || b.el.contains(a.el)) continue;
              const ox = Math.min(a.cr.right, b.cr.right) - Math.max(a.cr.left, b.cr.left);
              const oy = Math.min(a.cr.bottom, b.cr.bottom) - Math.max(a.cr.top, b.cr.top);
              if (ox > 2 && oy > 2) {
                overlaps.push({ a: a.desc, b: b.desc, aRect: a.cr, bRect: b.cr, scope: a.scope });
                if (overlaps.length >= 6) break;
              }
            }
            if (overlaps.length >= 6) break;
          }
          const pageRightOverflows = [];
          if (docW > vw + 2) {
            for (const el of document.querySelectorAll("*")) {
              if (!isVisible(el)) continue;
              if (el.closest(".scrollx")) continue;
              const r = el.getBoundingClientRect();
              if (r.right > vw + 2 && r.width < vw * 2) {
                pageRightOverflows.push({
                  tag: el.tagName.toLowerCase(),
                  id: el.id || null,
                  cls: typeof el.className === "string" ? el.className : null,
                  right: Math.round(r.right),
                  vw,
                });
                if (pageRightOverflows.length >= 8) break;
              }
            }
          }
          return { vw, docW, overlaps, pageRightOverflows };
        })()`);
        assert.ok(
          res.docW <= res.vw + 2,
          `${label}: horizontal page overflow scrollWidth=${res.docW} > innerWidth=${res.vw}; offenders=${JSON.stringify(res.pageRightOverflows)}`,
        );
        assert.equal(
          res.overlaps.length,
          0,
          `${label}: overlapping visible controls: ${JSON.stringify(res.overlaps)}`,
        );
      };

      // Reset to Welcome when switching viewports if a file was open
      const resetOk = await browser.evalJs(`(async () => {
        if (typeof state !== "undefined" && state.compare && state.compare.b) {
          await api("close_b", { discard: true });
        }
        if (typeof state !== "undefined" && state.file) {
          await api("close_a", { discard: true });
        }
        if (typeof refresh === "function") await refresh();
        if (typeof xp !== "undefined") xp.welcomeSamples = false;
        window.dispatchEvent(new Event("resize"));
        for (let i = 0; i < 80; i++) {
          if (document.querySelector(".welcome")) return true;
          await new Promise((r) => setTimeout(r, 40));
        }
        return false;
      })()`);
      assert.equal(resetOk, true, `${vpName}: did not reset to Welcome screen`);

      // Expand inline Explore a sample card on Welcome
      const expandedSamples = await browser.evalJs(`(async () => {
        const btn = [...document.querySelectorAll(".welcome .card")].find((b) => (b.textContent || "").includes("Explore a sample"));
        if (!btn) return false;
        btn.click();
        for (let i = 0; i < 60; i++) {
          if (document.querySelector(".welcome-samples a")) return true;
          await new Promise((r) => setTimeout(r, 40));
        }
        return false;
      })()`);
      assert.equal(expandedSamples, true, `${vpName}: Welcome inline samples did not expand`);
      await audit(`${vpName} Welcome+Samples`);

      // Open the first Verified bundled sample
      const openedSample = await browser.evalJs(`(async () => {
        const pick = document.querySelector(".welcome-samples a");
        if (!pick) return false;
        pick.click();
        for (let i = 0; i < 120; i++) {
          if (document.querySelector('#side [data-ctl^="tab:"]')) return true;
          await new Promise((r) => setTimeout(r, 50));
        }
        return false;
      })()`);
      assert.equal(openedSample, true, `${vpName}: opening sample did not populate sidebar tabs`);

      // Audit Edit-mode File and View popup menus (or Mobile More popup menu)
      await auditPopupMenu("#b-file", "Close file", `${vpName} File menu`);
      if (!mobile) {
        await auditPopupMenu("#b-view", "Expand entire file", `${vpName} View menu`);
      }
      if (mobile) {
        await auditPopupMenu("#b-more", "", `${vpName} More menu`, "#moremenu");
      }

      // Check Main and Memories
      await browser.evalJs(`(async () => {
        const mainBtn = [...document.querySelectorAll('#side button')].find((b) => (b.textContent || "").trim() === "Main");
        if (mainBtn) mainBtn.click();
        for (let i = 0; i < 80; i++) {
          if (typeof shownPage !== "undefined" && shownPage && shownPage.name === "main" && typeof contentKey === "function" && drawn === contentKey()) break;
          await new Promise((r) => setTimeout(r, 40));
        }
        if (typeof foldAll === "function") foldAll(false);
      })()`);
      await audit(`${vpName} Main`);

      await browser.evalJs(`(async () => {
        const memBtn = [...document.querySelectorAll('#side button')].find((b) => (b.textContent || "").includes("Memories"));
        if (memBtn) memBtn.click();
        for (let i = 0; i < 60; i++) {
          const settled = typeof contentKey === "function" ? drawn === contentKey() : true;
          if (settled && (document.querySelector('#content h1')?.textContent?.includes("Memories") || document.querySelector('#content .mem-hud, #content .mem-card'))) break;
          await new Promise((r) => setTimeout(r, 40));
        }
      })()`);
      await audit(`${vpName} Memories`);

      // Sweep tabs and check Exposure/Color White Balance grid width
      for (const tabName of ["Shooting", "Exposure/Color", "Focus", "Playback", "Setup"]) {
        const tabReady = await browser.evalJs(`(async () => {
          const btn = document.querySelector('#side [data-ctl=' + JSON.stringify("tab:" + ${JSON.stringify(tabName)}) + ']');
          if (!btn) return false;
          btn.click();
          for (let i = 0; i < 80; i++) {
            const busy = document.getElementById("busy");
            const h1 = document.querySelector("#content h1");
            const gTitle = document.querySelector("#groups .grp-title");
            const settled = typeof contentKey === "function" ? drawn === contentKey() : true;
            const titleOk = (gTitle && !document.getElementById("groups").hidden && gTitle.textContent.includes(${JSON.stringify(tabName)}))
              || (h1 && h1.textContent.includes(${JSON.stringify(tabName)}));
            if ((!busy || busy.hidden) && settled && titleOk) break;
            await new Promise((r) => setTimeout(r, 40));
          }
          if (typeof foldAll === "function") foldAll(false);
          await new Promise((r) => setTimeout(r, 100));
          return true;
        })()`);
        assert.equal(tabReady, true, `${vpName}: missing tab ${tabName}`);
        await audit(`${vpName} ${tabName}`);

        if (!mobile && tabName === "Shooting") {
          // Verify Sony 3-mode zero-shift left rail in real Chromium: auto-collapsed (< 1440px) stays compact on focus/hover,
          // AutoExpand ("auto") opens floating flyout with zero #central shift (ΔX == 0), and PinnedOpen docks wide with aligned header buttons.
          const railCheck = await browser.evalJs(`(async () => {
            const app = document.getElementById("app");
            const side = document.getElementById("side");
            const central = document.getElementById("central");
            let colBtn = side.querySelector(".rail-collapse");
            const vw = window.innerWidth;
            const autoCompact = vw < 1440;
            const initCompact = app.classList.contains("rail-compact");
            const initW = side.getBoundingClientRect().width;
            let initState = colBtn?.dataset.state || "";
            let hasSvg = Boolean(colBtn?.querySelector("svg.rail-ico"));
            let initMode = typeof webRailEffectiveMode === "function" ? webRailEffectiveMode() : "";
            const initGroupsMode = typeof webGroupsEffectiveMode === "function" ? webGroupsEffectiveMode() : "";
            const tabBtn = side.querySelector('[data-ctl="tab:Shooting"]');
            const iconKind = tabBtn?.getAttribute("data-icon") || "";
            const svgRect = tabBtn?.querySelector("svg.rail-svg")?.getBoundingClientRect();
            const compactSvgVisible = Boolean(svgRect && svgRect.width >= 14 && svgRect.height >= 14);
            const tileBg = tabBtn ? getComputedStyle(tabBtn).backgroundColor : "";
            const compactTileTinted = Boolean(tileBg && tileBg !== "rgba(0, 0, 0, 0)" && tileBg !== "transparent");
            const crumbEl = document.querySelector("#central .head-tab-crumb");
            const compactCrumbShown = crumbEl ? getComputedStyle(crumbEl).display !== "none" : false;
            const cleanText = (tabBtn?.textContent || "").trim();
            let colKbdFlyout = false, colHoverFlyout = false;
            let autoKbdFlyout = false, autoHoverFlyout = false, autoFlyShift = 999, autoHoverShift = 999, autoIconDx = 999, autoIconDy = 999;
            let autoBothOpen = false, autoSideBySideOk = false, autoHoverKeepBoth = false, autoHoverLeaveClosed = false;
            if (initCompact) {
              // 1. PinnedCollapsed (switch explicitly since default < 1440px is AutoExpand): never widens on keyboard focus or hover.
              const cLeftBefore = central.getBoundingClientRect().left;
              const colSvgBefore = side.querySelector('[data-ctl="tab:Shooting"] svg.rail-svg')?.getBoundingClientRect();
              webSetRailMode("collapsed");
              await new Promise((r) => requestAnimationFrame(r));
              colBtn = side.querySelector(".rail-collapse");
              initState = colBtn?.dataset.state || "";
              hasSvg = Boolean(colBtn?.querySelector("svg.rail-ico"));
              webRailSetKbdOpen(true);
              await new Promise((r) => requestAnimationFrame(r));
              colKbdFlyout = app.classList.contains("rail-flyout-open");
              webRailSetKbdOpen(false);
              side.dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
              await new Promise((r) => setTimeout(r, 240));
              colHoverFlyout = app.classList.contains("rail-flyout-open");
              side.dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
              await new Promise((r) => setTimeout(r, 290));
              // 2. AutoExpand: floating flyout opens side-by-side with #groups, zero #central shift (ΔX == 0), aligned icon, coupled hover keep-alive.
              const grp = document.getElementById("groups");
              webSetRailMode("auto");
              webSetGroupsMode("auto");
              await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
              const cLeftAuto = central.getBoundingClientRect().left;
              webRailSetKbdOpen(true);
              await new Promise((r) => requestAnimationFrame(r));
              autoKbdFlyout = app.classList.contains("rail-flyout-open");
              autoFlyShift = Math.abs(central.getBoundingClientRect().left - cLeftAuto);
              const flySvg = side.querySelector('[data-ctl="tab:Shooting"] svg.rail-svg')?.getBoundingClientRect();
              if (colSvgBefore && flySvg) {
                autoIconDx = Math.abs(flySvg.left - colSvgBefore.left);
                autoIconDy = Math.abs(flySvg.top - colSvgBefore.top);
              }
              webRailSetKbdOpen(false);
              await new Promise((r) => requestAnimationFrame(r));
              side.dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
              await new Promise((r) => setTimeout(r, 240));
              autoHoverFlyout = app.classList.contains("rail-flyout-open");
              autoBothOpen = autoHoverFlyout && app.classList.contains("groups-flyout-open");
              autoHoverShift = Math.abs(central.getBoundingClientRect().left - cLeftAuto);
              if (grp) {
                const sr = side.getBoundingClientRect();
                const gr = grp.getBoundingClientRect();
                autoSideBySideOk = gr.left >= sr.right - 1.5;
                side.dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
                grp.dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
                await new Promise((r) => setTimeout(r, 300));
                autoHoverKeepBoth = app.classList.contains("rail-flyout-open") && app.classList.contains("groups-flyout-open");
                grp.dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
                await new Promise((r) => setTimeout(r, 290));
                autoHoverLeaveClosed = !app.classList.contains("rail-flyout-open") && !app.classList.contains("groups-flyout-open");
              } else {
                side.dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
                await new Promise((r) => setTimeout(r, 290));
              }
              // 3. Pin Groups open and click .rail-collapse from PinnedCollapsed to pin #side open for #side-split drag below.
              webSetGroupsMode("open");
              webSetRailMode("collapsed");
              await new Promise((r) => requestAnimationFrame(r));
              side.querySelector(".rail-collapse")?.click();
              await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
            }
            const expandedCol = side.querySelector(".rail-collapse");
            const expandedPin = side.querySelector(".rail-pin");
            const expandedState = expandedCol?.dataset.state || "";
            const expandedPinned = expandedPin?.dataset.pinned || "";
            const expandedW = side.getBoundingClientRect().width;
            const expTabBtn = side.querySelector('[data-ctl="tab:Shooting"]');
            const expSvgRect = expTabBtn?.querySelector("svg.rail-svg")?.getBoundingClientRect();
            const expandedSvgVisible = Boolean(expSvgRect && expSvgRect.width >= 12 && expSvgRect.height >= 12);
            const expIconTileBg = expTabBtn?.querySelector(".ricon") ? getComputedStyle(expTabBtn.querySelector(".ricon")).backgroundColor : "";
            const expandedIconTinted = Boolean(expIconTileBg && expIconTileBg !== "rgba(0, 0, 0, 0)" && expIconTileBg !== "transparent");
            const expGnum = document.querySelector("#groups .gi .gnum");
            const expGnumBg = expGnum ? getComputedStyle(expGnum).backgroundColor : "";
            const expandedGroupBadgeTinted = Boolean(expGnumBg && expGnumBg !== "rgba(0, 0, 0, 0)" && expGnumBg !== "transparent");
            const expandedCrumbHidden = (() => {
              const c = document.querySelector("#central .head-tab-crumb");
              return !c || getComputedStyle(c).display === "none";
            })();
            const sideRect = side.getBoundingClientRect();
            const pinRect = expandedPin?.getBoundingClientRect();
            const h1Rect = side.querySelector("h1.menu-title")?.getBoundingClientRect();
            const pinTopRight = Boolean(pinRect && pinRect.right >= sideRect.right - 24 && (!h1Rect || Math.abs(pinRect.top - h1Rect.top) <= 6));
            return {
              autoCompact, initCompact, initMode, initGroupsMode, initW, initState, hasSvg, iconKind, compactSvgVisible, compactTileTinted,
              compactCrumbShown, expandedCrumbHidden, expandedSvgVisible, expandedIconTinted, expandedGroupBadgeTinted, cleanText,
              colKbdFlyout, colHoverFlyout, autoKbdFlyout, autoHoverFlyout, autoFlyShift, autoHoverShift, autoIconDx, autoIconDy,
              autoBothOpen, autoSideBySideOk, autoHoverKeepBoth, autoHoverLeaveClosed,
              expandedState, expandedPinned, expandedW, pinTopRight,
            };
          })()`);
          assert.equal(railCheck.hasSvg, true, `${vpName}: .rail-collapse must render inline SVG sidebar icon`);
          assert.equal(railCheck.iconKind, "camera-still", `${vpName}: Shooting tab missing data-icon="camera-still"`);
          assert.ok(railCheck.cleanText.startsWith("Shooting"), `${vpName}: tab textContent polluted by icon: ${railCheck.cleanText}`);
          if (railCheck.autoCompact) {
            assert.equal(railCheck.initMode, "auto", `${vpName}: default rail mode below 1440px must be AutoExpand ("auto")`);
            assert.equal(railCheck.initGroupsMode, "auto", `${vpName}: default groups mode must be AutoExpand ("auto")`);
            assert.equal(railCheck.initCompact, true, `${vpName}: expected compact rail below 1440px`);
            assert.ok(railCheck.initW >= 44 && railCheck.initW <= 60, `${vpName}: expected ~52px compact rail, got ${railCheck.initW}`);
            assert.equal(railCheck.initState, "closed", `${vpName}: collapsed icon should have data-state=closed`);
            assert.equal(railCheck.compactSvgVisible, true, `${vpName}: collapsed rail tile must display vector <svg class="rail-svg">`);
            assert.equal(railCheck.compactTileTinted, true, `${vpName}: collapsed rail tile must render non-transparent tinted fill`);
            assert.equal(railCheck.compactCrumbShown, true, `${vpName}: collapsed rail must display Tab › Subgroup header breadcrumb`);
            assert.equal(railCheck.colKbdFlyout, false, `${vpName}: PinnedCollapsed must never open flyout on keyboard focus`);
            assert.equal(railCheck.colHoverFlyout, false, `${vpName}: PinnedCollapsed must never open flyout on hover`);
            assert.equal(railCheck.autoKbdFlyout, true, `${vpName}: AutoExpand must open flyout on keyboard focus`);
            assert.equal(railCheck.autoHoverFlyout, true, `${vpName}: AutoExpand must open flyout on >=200ms hover`);
            if (vpName === "desktop") {
              assert.ok(railCheck.autoFlyShift >= 80, `${vpName}: Responsive Push (>=1100px) must slide #central right on AutoExpand keyboard expand (ΔX=${railCheck.autoFlyShift})`);
              assert.ok(railCheck.autoHoverShift >= 80, `${vpName}: Responsive Push (>=1100px) must slide #central right on AutoExpand hover expand (ΔX=${railCheck.autoHoverShift})`);
            } else {
              assert.ok(railCheck.autoFlyShift <= 1, `${vpName}: AutoExpand keyboard flyout (<1100px) must not shift #central (ΔX=${railCheck.autoFlyShift})`);
              assert.ok(railCheck.autoHoverShift <= 1, `${vpName}: AutoExpand hover flyout (<1100px) must not shift #central (ΔX=${railCheck.autoHoverShift})`);
            }
            assert.ok(railCheck.autoIconDx <= 1.5 && railCheck.autoIconDy <= 1.5, `${vpName}: AutoExpand flyout icon shifted (ΔX=${railCheck.autoIconDx}, ΔY=${railCheck.autoIconDy})`);
            assert.equal(railCheck.autoBothOpen, true, `${vpName}: AutoExpand hovering #side must hold #groups open side-by-side`);
            assert.equal(railCheck.autoSideBySideOk, true, `${vpName}: #groups must sit beside #side, not underneath it`);
            assert.equal(railCheck.autoHoverKeepBoth, true, `${vpName}: sliding hover from #side to #groups must hold both open`);
            assert.equal(railCheck.autoHoverLeaveClosed, true, `${vpName}: leaving #groups must close both flyouts after grace delay`);
          }
          assert.equal(railCheck.expandedState, "open", `${vpName}: expanded .rail-collapse should have data-state=open`);
          assert.equal(railCheck.expandedPinned, "true", `${vpName}: expanded .rail-pin should have data-pinned=true`);
          assert.equal(railCheck.expandedSvgVisible, true, `${vpName}: expanded Tabs pane must keep vector <svg class="rail-svg"> visible`);
          assert.equal(railCheck.expandedIconTinted, true, `${vpName}: expanded Tabs pane must keep color-tinted .ricon tile`);
          assert.equal(railCheck.expandedGroupBadgeTinted, true, `${vpName}: expanded Groups pane must keep tab-tinted .gnum badge`);
          assert.equal(railCheck.expandedCrumbHidden, true, `${vpName}: Tab › Subgroup header breadcrumb hides when both rails are open`);
          assert.ok(railCheck.expandedW >= 140, `${vpName}: expanded #side width expected >= 140px, got ${railCheck.expandedW}`);
          assert.equal(railCheck.pinTopRight, true, `${vpName}: .rail-pin must sit at top-right of #side header row`);

          // Verify ADR 28 4-pane layout (Tabs | Groups | Items | Detail), aligned top-right rail icons,
          // active-pane top focus bar, and full 4-pane keyboard arrow navigation.
          const kbdPane = await browser.evalJs(`(async () => {
            const app = document.getElementById("app");
            const side = document.getElementById("side");
            const grp = document.getElementById("groups");
            const central = document.getElementById("central");
            const det = document.getElementById("detail");
            const sendKey = (target, key) => target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
            const curCtl = () => side.querySelector(".mi button.on")?.getAttribute("data-ctl") || "";
            const isOpaqueBorder = (el) => {
              const c = getComputedStyle(el).borderTopColor;
              return c !== "rgba(0, 0, 0, 0)" && c !== "transparent";
            };
            const has4Panes = app.classList.contains("has-groups") && app.classList.contains("has-detail")
              && !grp.hidden && !det.hidden
              && grp.querySelectorAll(".gi button").length > 0
              && Boolean(det.querySelector(".d-title"));
            const sidePin = side.querySelector(".rail-pin");
            const grpPin = grp.querySelector(".rail-pin");
            const pinsAligned = Boolean(sidePin && grpPin && Math.abs(sidePin.getBoundingClientRect().top - grpPin.getBoundingClientRect().top) <= 2.5);
            // Focus Shooting in #side, verify top focus bar on #side
            side.querySelector('[data-ctl="tab:Shooting"]')?.focus();
            await new Promise((r) => requestAnimationFrame(r));
            const sideFocused = side.classList.contains("pane-focused") && isOpaqueBorder(side) && !isOpaqueBorder(grp) && !isOpaqueBorder(central) && !isOpaqueBorder(det);
            const waitTabSettled = async () => {
              const dl = Date.now() + 3000;
              while (Date.now() < dl) {
                if (typeof drawn !== "undefined" && typeof contentKey === "function" && drawn === contentKey()) break;
                await new Promise((r) => setTimeout(r, 25));
              }
              await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
            };
            // ArrowDown steps to next sidebar tab, ArrowUp returns to Shooting
            sendKey(document.activeElement || document, "ArrowDown");
            await waitTabSettled();
            const afterDownCtl = curCtl();
            sendKey(document.activeElement || document, "ArrowUp");
            await waitTabSettled();
            const afterUpCtl = curCtl();
            // ArrowRight moves into #groups (top focus bar switches to #groups)
            sendKey(document.activeElement || document, "ArrowRight");
            await new Promise((r) => requestAnimationFrame(r));
            const groupsFocused = grp.classList.contains("pane-focused") && isOpaqueBorder(grp) && !isOpaqueBorder(side);
            const grpBefore = grp.querySelector(".gi button.on")?.getAttribute("data-group") || "";
            sendKey(document.activeElement || grp, "ArrowDown");
            await new Promise((r) => requestAnimationFrame(r));
            const grpAfterDown = grp.querySelector(".gi button.on")?.getAttribute("data-group") || "";
            sendKey(document.activeElement || grp, "ArrowUp");
            await new Promise((r) => requestAnimationFrame(r));
            // ArrowRight moves into #central (Items)
            sendKey(document.activeElement || grp, "ArrowRight");
            await new Promise((r) => requestAnimationFrame(r));
            const centralFocused = central.classList.contains("pane-focused") && isOpaqueBorder(central) && !isOpaqueBorder(grp);
            const detBefore = det.querySelector(".d-title")?.textContent || "";
            // ArrowDown inside #central steps onto next setting row and updates #detail
            sendKey(document.activeElement || central, "ArrowDown");
            await new Promise((r) => requestAnimationFrame(r));
            const rowFocused = Boolean(central.querySelector(".row.kbd-focus"));
            const detAfterDown = det.querySelector(".d-title")?.textContent || "";
            // ArrowRight from #central row steps into #detail (top focus bar moves to #detail)
            sendKey(document.activeElement || central, "ArrowRight");
            await new Promise((r) => requestAnimationFrame(r));
            const detailFocused = det.classList.contains("pane-focused") && isOpaqueBorder(det) && !isOpaqueBorder(central);
            // ArrowLeft walks back: #detail -> #central -> #groups -> #side
            sendKey(document.activeElement || det, "ArrowLeft");
            await new Promise((r) => requestAnimationFrame(r));
            const backCentral = central.classList.contains("pane-focused");
            sendKey(document.activeElement || central, "ArrowLeft");
            await new Promise((r) => requestAnimationFrame(r));
            const backGroups = grp.classList.contains("pane-focused");
            sendKey(document.activeElement || grp, "ArrowLeft");
            await new Promise((r) => requestAnimationFrame(r));
            const backToSide = side.classList.contains("pane-focused") && !grp.classList.contains("pane-focused");
            return {
              has4Panes, pinsAligned, sideFocused, afterDownCtl, afterUpCtl,
              groupsFocused, grpBefore, grpAfterDown, centralFocused, rowFocused,
              detBefore, detAfterDown, detailFocused, backCentral, backGroups, backToSide,
            };
          })()`);
          assert.equal(kbdPane.has4Panes, true, `${vpName}: Web Editor must render all 4 panes (Tabs | Groups | Items | Detail)`);
          assert.equal(kbdPane.pinsAligned, true, `${vpName}: #side and #groups top-right sidebar icons must align on the same top baseline`);
          assert.equal(kbdPane.sideFocused, true, `${vpName}: #side must show 2px top focus bar when active`);
          assert.notEqual(kbdPane.afterDownCtl, "tab:Shooting", `${vpName}: ArrowDown in #side must step to next tab`);
          assert.equal(kbdPane.afterUpCtl, "tab:Shooting", `${vpName}: ArrowUp in #side must return to Shooting`);
          assert.equal(kbdPane.groupsFocused, true, `${vpName}: ArrowRight from #side must move .pane-focused to #groups`);
          assert.notEqual(kbdPane.grpAfterDown, kbdPane.grpBefore, `${vpName}: ArrowDown in #groups must switch active group`);
          assert.equal(kbdPane.centralFocused, true, `${vpName}: ArrowRight from #groups must move .pane-focused to #central`);
          assert.equal(kbdPane.rowFocused, true, `${vpName}: ArrowDown in #central must focus a setting row`);
          assert.notEqual(kbdPane.detAfterDown, "", `${vpName}: #detail must render selected row details`);
          assert.equal(kbdPane.detailFocused, true, `${vpName}: ArrowRight from #central row must move .pane-focused to #detail`);
          assert.equal(kbdPane.backCentral, true, `${vpName}: ArrowLeft from #detail must return to #central`);
          assert.equal(kbdPane.backGroups, true, `${vpName}: ArrowLeft from #central must return to #groups`);
          assert.equal(kbdPane.backToSide, true, `${vpName}: ArrowLeft from #groups must return to #side`);

          // Real mouse drag on #side-split
          const sideBefore = await browser.evalJs(`(() => {
            const sp = document.getElementById("side-split");
            const side = document.getElementById("side");
            if (!sp || !side || getComputedStyle(sp).display === "none") return null;
            const r = sp.getBoundingClientRect();
            const sx = r.left + r.width / 2, sy = r.top + Math.min(r.height / 2, 120);
            const hit = document.elementFromPoint(sx, sy);
            return { w: side.getBoundingClientRect().width, sx, sy, hitOk: hit === sp || sp.contains(hit) };
          })()`);
          if (sideBefore) {
            assert.equal(sideBefore.hitOk, true, `${vpName}: #side-split failed elementFromPoint hit-test`);
            await cdpDrag(sideBefore.sx, sideBefore.sy, 55);
            const sideAfter = await browser.evalJs(`({
              w: document.getElementById("side").getBoundingClientRect().width,
              docW: document.documentElement.scrollWidth,
              vw: window.innerWidth,
            })`);
            assert.ok(sideAfter.w >= sideBefore.w + 40, `${vpName}: #side-split drag did not widen #side (${sideBefore.w} -> ${sideAfter.w})`);
            assert.ok(sideAfter.docW <= sideAfter.vw + 2, `${vpName}: #side-split drag overflowed viewport`);
            await browser.evalJs(`document.getElementById("side-split").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
          }

          // Real mouse drag on #grid-head .colgrip[data-gcol="name"]
          const gridBefore = await browser.evalJs(`(() => {
            const head = document.getElementById("grid-head");
            if (!head || head.hidden || getComputedStyle(head).display === "none") return null;
            const g = head.querySelector('.colgrip[data-gcol="name"]');
            const col = head.querySelector(".colh");
            if (!g || !col) return null;
            const r = g.getBoundingClientRect();
            const gx = r.left + r.width / 2, gy = r.top + r.height / 2;
            const hit = document.elementFromPoint(gx, gy);
            return { w: col.getBoundingClientRect().width, gx, gy, hitOk: hit === g || g.contains(hit) };
          })()`);
          if (gridBefore) {
            assert.equal(gridBefore.hitOk, true, `${vpName}: #grid-head .colgrip[data-gcol="name"] failed hit-test (likely clipped)`);
            await cdpDrag(gridBefore.gx, gridBefore.gy, 50);
            const gridAfter = await browser.evalJs(`({
              w: document.querySelector("#grid-head .colh").getBoundingClientRect().width,
              docW: document.documentElement.scrollWidth,
              vw: window.innerWidth,
            })`);
            assert.ok(gridAfter.w >= gridBefore.w + 35, `${vpName}: #grid-head grip drag did not widen Setting column (${gridBefore.w} -> ${gridAfter.w})`);
            assert.ok(gridAfter.docW <= gridAfter.vw + 2, `${vpName}: #grid-head grip drag overflowed viewport`);
            await browser.evalJs(`(() => { store.remove("gh_name_w"); document.getElementById("app").style.removeProperty("--gh-name-w"); syncGridHead(); })()`);
          }
          // Click Photographer guide tabs in #detail (Detailed -> Off -> Brief)
          const guideCheck = await browser.evalJs(`(async () => {
            const detTab = document.querySelector('#detail .help-tab[data-hmode="detailed"]') || document.querySelector('#grid-head .help-tab[data-hmode="detailed"]');
            const offTab = document.querySelector('#detail .help-tab[data-hmode="off"]') || document.querySelector('#grid-head .help-tab[data-hmode="off"]');
            const briefTab = document.querySelector('#detail .help-tab[data-hmode="brief"]') || document.querySelector('#grid-head .help-tab[data-hmode="brief"]');
            if (!detTab || !offTab || !briefTab) return { present: false };
            const waitSettle = async (pred) => {
              const deadline = Date.now() + 2000;
              await new Promise((r) => setTimeout(r, 0));
              while (Date.now() < deadline) {
                const keyOk = typeof contentKey !== "function" || drawn === contentKey();
                if (keyOk && pred()) return true;
                await new Promise((r) => setTimeout(r, 25));
              }
              return false;
            };
            detTab.click();
            await waitSettle(() => (document.querySelector('#detail .help-tab[data-hmode="detailed"]')?.getAttribute("aria-selected") === "true"));
            const detSel = document.querySelector('#detail .help-tab[data-hmode="detailed"]')?.getAttribute("aria-selected");
            document.querySelector('#detail .help-tab[data-hmode="off"]')?.click();
            await waitSettle(() => (document.querySelector('#detail .help-tab[data-hmode="off"]')?.getAttribute("aria-selected") === "true") && document.querySelectorAll("#detail .ai-guide").length === 0);
            const offCount = document.querySelectorAll("#detail .ai-guide").length;
            document.querySelector('#detail .help-tab[data-hmode="brief"]')?.click();
            await waitSettle(() => (document.querySelector('#detail .help-tab[data-hmode="brief"]')?.getAttribute("aria-selected") === "true"));
            const briefSel = document.querySelector('#detail .help-tab[data-hmode="brief"]')?.getAttribute("aria-selected");
            return { present: true, detSel, offCount, briefSel };
          })()`);
          assert.equal(guideCheck.present, true, `${vpName}: missing .help-tab buttons in #detail`);
          assert.equal(guideCheck.detSel, "true", `${vpName}: Detailed tab did not activate`);
          assert.equal(guideCheck.offCount, 0, `${vpName}: Off tab left .ai-guide blocks visible in #detail`);
          assert.equal(guideCheck.briefSel, "true", `${vpName}: Brief tab did not reactivate`);
        }

        if (tabName === "Playback") {
          const copyRows = await browser.evalJs(`(() => {
            const grpBtn = document.querySelector('#groups .gi button[data-group="Edit"]') || document.querySelector('#groups .gi button[data-group="Copy"]');
            if (grpBtn && !document.getElementById("groups").hidden) grpBtn.click();
            const mdRow = [...document.querySelectorAll("#content .custom-md-row")].find((r) => /^(?:✏\\s*)?(?:Copy|Edit)\\b/i.test((r.querySelector(".name") || {}).textContent || ""));
            if (mdRow) {
              mdRow.click();
              const dTbl = document.querySelector("#detail table.pfc-tbl");
              return dTbl ? [...dTbl.querySelectorAll("tbody tr th")].map((th) => th.textContent.replace(/\\s*✏$/, "").trim()) : [];
            }
            const sum = [...document.querySelectorAll("#content summary")].find((s) => (s.textContent || "").trim().startsWith("Copy") || (s.textContent || "").trim().startsWith("Edit"));
            const det = sum?.closest("details");
            if (det) det.open = true;
            const tbl = document.querySelector("#content table.pfc-tbl");
            return tbl ? [...tbl.querySelectorAll("tbody tr th")].map((th) => th.textContent.replace(/\\s*✏$/, "").trim()) : [];
          })()`);
          if (copyRows.length > 0) {
            assert.equal(copyRows[0], "Target Group", `${vpName}: Copy block row 1 should follow definition order (got ${JSON.stringify(copyRows)})`);
            assert.ok(copyRows.includes("Still Images/Movies") && copyRows.includes("Target Img (Rating)"), `${vpName}: Copy block missing expected rows: ${JSON.stringify(copyRows)}`);
          }
        }

        if (tabName === "Exposure/Color") {
          const wbInfo = await browser.evalJs(`(() => {
            const c = document.querySelector(".wb-canvas");
            if (!c) return { present: false };
            const r = c.getBoundingClientRect();
            return { present: true, right: r.right, width: r.width, vw: window.innerWidth };
          })()`);
          if (wbInfo.present) {
            assert.ok(wbInfo.right <= wbInfo.vw + 2, `${vpName} WB canvas right=${wbInfo.right} > vw=${wbInfo.vw}`);
          }
        }
      }

      // Open Compare B using active browser session and audit Compare view
      const cmpReady = await browser.evalJs(`(async () => {
        const dl = await fetch("/api/file", {
          method: "POST",
          headers: { ...session.headers(), "Content-Type": "application/json" },
          body: JSON.stringify({ src: "a" }),
        });
        if (!dl.ok) throw new Error("download failed: " + dl.status);
        const bytes = await dl.arrayBuffer();
        const file = new File([bytes], "CHROME_B.DAT", { type: "application/octet-stream" });
        await api("open_b", { discard: true }, file);
        await refresh();
        document.getElementById("b-compare").click();
        for (let i = 0; i < 120; i++) {
          const bar = document.getElementById("bar-compare");
          const settled = typeof contentKey === "function" ? drawn === contentKey() : true;
          if (
            bar &&
            !bar.hidden &&
            settled &&
            typeof shownPage !== "undefined" &&
            shownPage &&
            shownPage.name === "compare" &&
            document.querySelector("#content .cmp-picks") &&
            document.querySelector("#content table.cmp")
          ) {
            break;
          }
          await new Promise((r) => setTimeout(r, 50));
        }
        if (typeof foldAll === "function") foldAll(false);
        return Boolean(
          !document.getElementById("bar-compare").hidden &&
          document.querySelector("#content .cmp-picks") &&
          document.querySelector("#content table.cmp")
        );
      })()`);
      assert.equal(cmpReady, true, `${vpName}: Compare mode did not become active`);
      await audit(`${vpName} Compare`);
      const pickAlign = await browser.evalJs(`(() => {
        const wraps = [...document.querySelectorAll("#content .cmp-picks .cmp-pick-btns")];
        const firstLefts = wraps.map((w) => {
          const btn = w.querySelector("button");
          return btn ? Math.round(btn.getBoundingClientRect().left * 10) / 10 : null;
        }).filter((x) => x !== null);
        const byKey = {};
        for (const btn of document.querySelectorAll("#content .cmp-picks .cmp-pick button[aria-label]")) {
          const lbl = btn.getAttribute("aria-label") || "";
          const m = lbl.match(/^(?:Base|A|B) (.+)$/);
          if (!m) continue;
          const left = Math.round(btn.getBoundingClientRect().left * 10) / 10;
          (byKey[m[1]] ||= []).push(left);
        }
        return { rows: wraps.length, firstLefts, byKey };
      })()`);
      assert.ok(pickAlign.rows >= 2, `${vpName}: expected at least 2 .cmp-pick-btns rows, got ${pickAlign.rows}`);
      const refFirst = pickAlign.firstLefts[0];
      assert.ok(
        pickAlign.firstLefts.every((x) => Math.abs(x - refFirst) <= 0.5),
        `${vpName}: Compare picker toggle rows misaligned across files: ${JSON.stringify(pickAlign)}`,
      );
      for (const [k, xs] of Object.entries(pickAlign.byKey)) {
        if (xs.length >= 2) {
          assert.ok(
            xs.every((x) => Math.abs(x - xs[0]) <= 0.5),
            `${vpName}: Compare picker button ${k} misaligned across files: ${JSON.stringify(xs)}`,
          );
        }
      }
      await auditPopupMenu("#b-cmp-menu", "Close all files", `${vpName} Compare menu`);
      if (!mobile) {
        await auditPopupMenu("#b-view", "Expand entire file", `${vpName} Compare View menu`);
      }
      await auditPopupMenu("#b-menu-a", "Close A", `${vpName} Compare A menu`);
      await auditPopupMenu("#b-menu-b", "Close B", `${vpName} Compare B menu`);
      if (!mobile) {
        const cmpGripBefore = await browser.evalJs(`(() => {
          const g = document.querySelector("#content table.cmp th .colgrip");
          if (!g) return null;
          const th = g.closest("th");
          const r = g.getBoundingClientRect();
          const tx = r.left + r.width / 2, ty = r.top + r.height / 2;
          const hit = document.elementFromPoint(tx, ty);
          return { w: th.getBoundingClientRect().width, tx, ty, hitOk: hit === g || g.contains(hit) };
        })()`);
        if (cmpGripBefore) {
          assert.equal(cmpGripBefore.hitOk, true, `${vpName}: Compare table .colgrip failed hit-test`);
          await cdpDrag(cmpGripBefore.tx, cmpGripBefore.ty, 50);
          const cmpGripAfter = await browser.evalJs(`({
            w: document.querySelector("#content table.cmp th .colgrip").closest("th").getBoundingClientRect().width,
            docW: document.documentElement.scrollWidth,
            vw: window.innerWidth,
          })`);
          assert.ok(cmpGripAfter.w >= cmpGripBefore.w + 35, `${vpName}: Compare .colgrip drag did not widen column (${cmpGripBefore.w} -> ${cmpGripAfter.w})`);
          assert.ok(cmpGripAfter.docW <= cmpGripAfter.vw + 2, `${vpName}: Compare .colgrip drag overflowed viewport`);
        }
      }

      // Switch back to Edit and open Settings -> Hack font + 130% text size
      await browser.evalJs(`(async () => {
        document.getElementById("b-edit").click();
        for (let i = 0; i < 80; i++) {
          const settled = typeof contentKey === "function" ? drawn === contentKey() : true;
          if (settled) break;
          await new Promise((r) => setTimeout(r, 40));
        }
        const sb = document.getElementById("b-settings");
        if (sb && getComputedStyle(sb).display !== "none" && !sb.hidden) sb.click();
        else openWindow("settings");
        for (let i = 0; i < 60; i++) {
          const s = document.getElementById("settings");
          if (s && !s.hidden) break;
          await new Promise((r) => setTimeout(r, 40));
        }
      })()`);
      await audit(`${vpName} Settings (Inter 100%)`);

      await browser.evalJs(`(async () => {
        const s = document.getElementById("settings");
        const pickBtn = (label) => [...s.querySelectorAll("button")].find((b) => (b.textContent || "").trim() === label);
        pickBtn("Hack")?.click();
        pickBtn("130%")?.click();
        await document.fonts.load("14px 'egui Hack'").catch(() => {});
        await new Promise((r) => setTimeout(r, 80));
      })()`);
      await audit(`${vpName} Settings (Hack 130%)`);

      if (!mobile) {
        const tofuCheck = await browser.evalJs(`(async () => {
          const checkFont = async (fontName) => {
            await document.fonts.ready;
            const glyphs = new Set(["⏷","⏶","⏵","ℹ","⚙","📷","⬇","⬆","↺","↻","⇄","↔","📂","🕓","📡","✏","✔","⚠","✖","★","▶","⏹"]);
            for (const ch of (document.body.textContent || "")) {
              const cp = ch.codePointAt(0);
              if (cp > 127 && !/\\s/.test(ch) && cp !== 0xfe0e && cp !== 0xfe0f) glyphs.add(ch);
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
            const missing = [];
            for (const ch of glyphs) {
              const s = sig(ch);
              if (!s.hasInk || (notdef.hasInk && samePixels(s.data, notdef.data))) {
                missing.push(fontName + ": " + ch + " (U+" + ch.codePointAt(0).toString(16).toUpperCase() + ")");
              }
            }
            return missing;
          };
          const hackMissing = await checkFont("Hack");
          const s = document.getElementById("settings");
          const interBtn = [...s.querySelectorAll("button")].find((b) => (b.textContent || "").trim() === "Inter");
          interBtn?.click();
          await document.fonts.load("14px 'Camset Inter'").catch(() => {});
          await new Promise((r) => setTimeout(r, 60));
          const interMissing = await checkFont("Inter");
          return [...hackMissing, ...interMissing];
        })()`);
        assert.deepEqual(tofuCheck, [], `Web UI glyphs rendered blank or .notdef in Chromium: ${tofuCheck.join(", ")}`);
      }

      await browser.evalJs(`(() => {
        const s = document.getElementById("settings");
        const pickBtn = (label) => [...s.querySelectorAll("button")].find((b) => (b.textContent || "").trim() === label);
        pickBtn("Inter")?.click();
        pickBtn("100%")?.click();
        closeWindow("settings");
      })()`);
    };

    await auditViewport("desktop", 1280, 860, false);
    await auditViewport("mobile", 390, 844, true);

    // Live --web-tls (https://) session check in real Chromium
    const bin = findEditorBinary();
    const tlsPort = await getFreePort();
    const tlsTmp = fs.mkdtempSync(path.join(os.tmpdir(), "camset-chrome-tls-"));
    const tlsCodeFile = path.join(tlsTmp, "web-code.txt");
    const tlsEnv = makeIsolatedEnv(tlsTmp, tlsCodeFile);
    let tlsLogs = "";
    let tlsExit = null;
    const tlsChild = spawn(bin, ["--headless", "--web-local", `--web-port=${tlsPort}`, "--web-tls"], {
      env: tlsEnv,
      stdio: ["ignore", "pipe", "pipe"],
    });
    tlsChild.stdout?.on("data", (d) => { tlsLogs += d.toString("utf8"); });
    tlsChild.stderr?.on("data", (d) => { tlsLogs += d.toString("utf8"); });
    const tlsExitPromise = new Promise((resolve) => {
      tlsChild.once("exit", (code, signal) => {
        tlsExit = { code, signal };
        resolve(tlsExit);
      });
    });
    try {
      const deadline = Date.now() + 20_000;
      let tlsCode = "";
      let tlsFiles = null;
      let certPem = null;
      while (Date.now() < deadline) {
        if (tlsExit) throw new Error(`camset_editor --web-tls exited early (${JSON.stringify(tlsExit)}). Logs:\n${tlsLogs}`);
        if (!tlsFiles) {
          tlsFiles = findGeneratedTlsFiles(tlsTmp);
          if (tlsFiles) certPem = fs.readFileSync(tlsFiles.certPath);
        }
        if (!tlsCode && fs.existsSync(tlsCodeFile)) tlsCode = fs.readFileSync(tlsCodeFile, "utf8").trim();
        if (tlsCode && certPem) {
          try {
            const res = await rawHttpsRequest({ port: tlsPort, ca: certPem, reqPath: "/" });
            if (res.status === 200) break;
          } catch {}
        }
        await sleep(75);
      }
      assert.ok(tlsCode && tlsFiles, `Timed out starting --web-tls for Chromium test. Logs:\n${tlsLogs}`);

      await browser.cdp("Security.setIgnoreCertificateErrors", { ignore: true });
      await browser.cdp("Emulation.setDeviceMetricsOverride", { width: 1280, height: 860, deviceScaleFactor: 1, mobile: false });
      await browser.cdp("Page.navigate", { url: `https://127.0.0.1:${tlsPort}/#code=${tlsCode}` });

      const tlsReady = await browser.evalJs(`(async () => {
        for (let i = 0; i < 120; i++) {
          const app = document.getElementById("app");
          if (app && !app.hidden && document.querySelector(".welcome")) return true;
          await new Promise((r) => setTimeout(r, 50));
        }
        return false;
      })()`);
      assert.equal(tlsReady, true, "Chromium failed to auto-login via #code= fragment over HTTPS");
      const tlsInfo = await browser.evalJs(`(async () => {
        await document.fonts.load("14px 'Camset Inter'");
        openSettings(4);
        await new Promise((r) => requestAnimationFrame(r));
        return {
          protocol: window.location.protocol,
          secure: window.isSecureContext,
          hash: window.location.hash,
          interLoaded: document.fonts.check("14px 'Camset Inter'"),
          settingsText: document.getElementById("settings")?.textContent || "",
        };
      })()`);
      assert.equal(tlsInfo.protocol, "https:");
      assert.equal(tlsInfo.secure, true);
      assert.equal(tlsInfo.hash, "", "Expected #code= fragment scrubbed after login over HTTPS");
      assert.equal(tlsInfo.interLoaded, true);
      assert.match(tlsInfo.settingsText, /Active TLS:\s*self-signed ECDSA P-256/);
    } finally {
      await stopChild(tlsChild, tlsExitPromise, () => tlsExit);
      fs.rmSync(tlsTmp, { recursive: true, force: true });
    }

    assert.deepEqual(browser.errors, [], `Uncaught browser JS exceptions: ${browser.errors.join("; ")}`);
    } finally {
      await browser.stop().catch(() => {});
    }
  } finally {
    await srv.stop();
  }
});

function rawHttpsRequest({ port, ca, method = "GET", reqPath = "/", headers = {}, body = "", rejectUnauthorized = true }) {
  return new Promise((resolve, reject) => {
    const req = https.request(
      {
        host: "127.0.0.1",
        port,
        method,
        path: reqPath,
        headers,
        ca,
        rejectUnauthorized,
        agent: false,
      },
      (res) => {
        const chunks = [];
        res.on("data", (c) => chunks.push(c));
        res.on("end", () => {
          resolve({
            status: res.statusCode ?? 0,
            headers: res.headers,
            body: Buffer.concat(chunks),
          });
        });
      },
    );
    req.on("error", reject);
    if (body) {
      req.write(body);
    }
    req.end();
  });
}

function findGeneratedTlsFiles(tmpDir) {
  const candidates = [
    path.join(tmpDir, "xdg-config", "camset_editor", "tls"),
    path.join(tmpDir, "appdata", "camset_editor", "tls"),
    path.join(tmpDir, "home", ".config", "camset_editor", "tls"),
    path.join(tmpDir, "home", "Library", "Application Support", "camset_editor", "tls"),
  ];
  for (const dir of candidates) {
    const certPath = path.join(dir, "self-signed-cert.pem");
    const keyPath = path.join(dir, "self-signed-key.pem");
    if (fs.existsSync(certPath) && fs.existsSync(keyPath)) {
      return { certPath, keyPath };
    }
  }
  return null;
}

function makeIsolatedEnv(tmpDir, codeFile) {
  const homeDir = path.join(tmpDir, "home");
  fs.mkdirSync(homeDir, { recursive: true });
  return {
    ...process.env,
    HOME: homeDir,
    USERPROFILE: homeDir,
    XDG_CONFIG_HOME: path.join(tmpDir, "xdg-config"),
    XDG_CACHE_HOME: path.join(tmpDir, "xdg-cache"),
    XDG_DATA_HOME: path.join(tmpDir, "xdg-data"),
    APPDATA: path.join(tmpDir, "appdata"),
    LOCALAPPDATA: path.join(tmpDir, "localappdata"),
    CAMSET_WEB_CODE_FILE: codeFile,
  };
}

function runExpectExit(bin, args, env, timeoutMs = 15_000) {
  return new Promise((resolve, reject) => {
    let out = "";
    const child = spawn(bin, args, { env, stdio: ["ignore", "pipe", "pipe"] });
    const timer = setTimeout(() => {
      child.kill("SIGKILL");
      reject(new Error(`Timed out waiting for ${args.join(" ")} to exit. Output:\n${out}`));
    }, timeoutMs);
    child.stdout?.on("data", (d) => {
      out += d.toString("utf8");
    });
    child.stderr?.on("data", (d) => {
      out += d.toString("utf8");
    });
    child.once("error", (err) => {
      clearTimeout(timer);
      reject(err);
    });
    child.once("exit", (code, signal) => {
      clearTimeout(timer);
      resolve({ code, signal, out });
    });
  });
}

async function stopChild(child, exitPromise, getExitInfo) {
  if (!getExitInfo()) {
    child.kill(process.platform === "win32" ? undefined : "SIGTERM");
    const stopped = await Promise.race([
      exitPromise.then(() => true),
      sleep(5_000).then(() => false),
    ]);
    if (!stopped && !getExitInfo()) {
      child.kill("SIGKILL");
      await exitPromise;
    }
  }
}

test("headless binary serves HTTPS (--web-tls and --web-tls-cert/--web-tls-key), redirects plain HTTP, and honors --web-allow-ftp", async () => {
  const bin = findEditorBinary();
  const customDir = fs.mkdtempSync(path.join(os.tmpdir(), "camset-live-custom-tls-"));
  const customCertPath = path.join(customDir, "custom-cert.pem");
  const customKeyPath = path.join(customDir, "custom-key.pem");

  try {
    // Part A: --web-tls (automatic self-signed HTTPS + HTTP->HTTPS 308 redirect)
    const port1 = await getFreePort();
    const tmpDir1 = fs.mkdtempSync(path.join(os.tmpdir(), "camset-live-tls-"));
    const codeFile1 = path.join(tmpDir1, "web-code.txt");
    const env1 = makeIsolatedEnv(tmpDir1, codeFile1);
    let logs1 = "";
    let exitInfo1 = null;
    const child1 = spawn(bin, ["--headless", "--web-local", `--web-port=${port1}`, "--web-tls"], {
      env: env1,
      stdio: ["ignore", "pipe", "pipe"],
    });
    child1.stdout?.on("data", (d) => {
      logs1 += d.toString("utf8");
    });
    child1.stderr?.on("data", (d) => {
      logs1 += d.toString("utf8");
    });
    const exitPromise1 = new Promise((resolve) => {
      child1.once("exit", (code, signal) => {
        exitInfo1 = { code, signal };
        resolve(exitInfo1);
      });
    });

    try {
      const deadline = Date.now() + 20_000;
      let accessCode1 = "";
      let tlsFiles = null;
      let certPem = null;
      while (Date.now() < deadline) {
        if (exitInfo1) {
          throw new Error(`camset_editor --web-tls exited early (${JSON.stringify(exitInfo1)}). Logs:\n${logs1}`);
        }
        if (!tlsFiles) {
          tlsFiles = findGeneratedTlsFiles(tmpDir1);
          if (tlsFiles) {
            certPem = fs.readFileSync(tlsFiles.certPath);
          }
        }
        if (!accessCode1 && fs.existsSync(codeFile1)) {
          accessCode1 = fs.readFileSync(codeFile1, "utf8").trim();
        }
        if (accessCode1 && certPem) {
          try {
            const res = await rawHttpsRequest({ port: port1, ca: certPem, reqPath: "/" });
            if (res.status === 200) {
              break;
            }
          } catch {
            // Still starting.
          }
        }
        await sleep(75);
      }
      assert.ok(accessCode1 && tlsFiles && certPem, `Timed out starting --web-tls server. Logs:\n${logs1}`);
      assert.match(logs1, new RegExp(`https://127\\.0\\.0\\.1:${port1}/#code=`));
      assert.match(logs1, /HTTPS:\s+self-signed ECDSA P-256/);
      assert.match(logs1, /Certificate:/);

      await assert.rejects(
        () => rawHttpsRequest({ port: port1, ca: undefined, reqPath: "/", rejectUnauthorized: true }),
        "untrusted HTTPS client without CA must be rejected",
      );

      for (const fontPath of ["/font-noto-emoji.ttf", "/font-icons.ttf"]) {
        const fontRes = await rawHttpsRequest({ port: port1, ca: certPem, reqPath: fontPath });
        assert.equal(fontRes.status, 200, `${fontPath} status`);
        assert.ok(fontRes.body.length > 10_000, `${fontPath} body length`);
      }

      const badOrigin = await rawHttpsRequest({
        port: port1,
        ca: certPem,
        method: "POST",
        reqPath: "/api/login",
        headers: {
          Host: `127.0.0.1:${port1}`,
          Origin: `http://127.0.0.1:${port1}`,
          "X-Camset-Code": accessCode1,
          "Content-Length": "2",
        },
        body: "{}",
      });
      assert.equal(badOrigin.status, 403, "http:// Origin must be rejected on HTTPS server");

      const login = await rawHttpsRequest({
        port: port1,
        ca: certPem,
        method: "POST",
        reqPath: "/api/login",
        headers: {
          Host: `127.0.0.1:${port1}`,
          Origin: `https://127.0.0.1:${port1}`,
          "X-Camset-Code": accessCode1,
          "Content-Length": "2",
        },
        body: "{}",
      });
      assert.equal(login.status, 200, login.body.toString("utf8"));
      const { session } = JSON.parse(login.body.toString("utf8"));
      assert.ok(session, "expected session token");

      const stateRes = await rawHttpsRequest({
        port: port1,
        ca: certPem,
        method: "POST",
        reqPath: "/api/state",
        headers: {
          Host: `127.0.0.1:${port1}`,
          Origin: `https://127.0.0.1:${port1}`,
          "X-Camset-Session": session,
          "Content-Length": "2",
        },
        body: "{}",
      });
      assert.equal(stateRes.status, 200, stateRes.body.toString("utf8"));
      const state = JSON.parse(stateRes.body.toString("utf8"));
      assert.equal(state.prefs.web_tls, true);
      assert.equal(state.prefs.web_tls_mode, "self-signed");
      assert.equal(state.ftp_allowed, true);
      assert.equal(state.web_url, `https://127.0.0.1:${port1}`);

      const redir = await rawHttpRequest({
        port: port1,
        method: "GET",
        reqPath: "/index.html?check=tls",
        headers: { Host: `127.0.0.1:${port1}` },
      });
      assert.equal(redir.status, 308);
      assert.equal(redir.headers.location, `https://127.0.0.1:${port1}/index.html`);

      fs.copyFileSync(tlsFiles.certPath, customCertPath);
      fs.copyFileSync(tlsFiles.keyPath, customKeyPath);
    } finally {
      await stopChild(child1, exitPromise1, () => exitInfo1);
      fs.rmSync(tmpDir1, { recursive: true, force: true });
    }

    // Part B: --web-tls-cert + --web-tls-key + --web-allow-ftp
    const customCertPem = fs.readFileSync(customCertPath);
    const port2 = await getFreePort();
    const tmpDir2 = fs.mkdtempSync(path.join(os.tmpdir(), "camset-live-custom-srv-"));
    const codeFile2 = path.join(tmpDir2, "web-code.txt");
    const env2 = makeIsolatedEnv(tmpDir2, codeFile2);
    let logs2 = "";
    let exitInfo2 = null;
    const child2 = spawn(
      bin,
      [
        "--headless",
        "--web-bind=0.0.0.0",
        `--web-port=${port2}`,
        `--web-tls-cert=${customCertPath}`,
        `--web-tls-key=${customKeyPath}`,
        "--web-allow-ftp",
      ],
      { env: env2, stdio: ["ignore", "pipe", "pipe"] },
    );
    child2.stdout?.on("data", (d) => {
      logs2 += d.toString("utf8");
    });
    child2.stderr?.on("data", (d) => {
      logs2 += d.toString("utf8");
    });
    const exitPromise2 = new Promise((resolve) => {
      child2.once("exit", (code, signal) => {
        exitInfo2 = { code, signal };
        resolve(exitInfo2);
      });
    });

    try {
      const deadline = Date.now() + 20_000;
      let accessCode2 = "";
      while (Date.now() < deadline) {
        if (exitInfo2) {
          throw new Error(`camset_editor custom TLS exited early (${JSON.stringify(exitInfo2)}). Logs:\n${logs2}`);
        }
        if (!accessCode2 && fs.existsSync(codeFile2)) {
          accessCode2 = fs.readFileSync(codeFile2, "utf8").trim();
        }
        if (accessCode2) {
          try {
            const res = await rawHttpsRequest({
              port: port2,
              ca: customCertPem,
              reqPath: "/",
              headers: { Host: `127.0.0.1:${port2}` },
            });
            if (res.status === 200) {
              break;
            }
          } catch {
            // Still starting.
          }
        }
        await sleep(75);
      }
      assert.ok(accessCode2, `Timed out starting custom TLS server. Logs:\n${logs2}`);

      const login2 = await rawHttpsRequest({
        port: port2,
        ca: customCertPem,
        method: "POST",
        reqPath: "/api/login",
        headers: {
          Host: `127.0.0.1:${port2}`,
          Origin: `https://127.0.0.1:${port2}`,
          "X-Camset-Code": accessCode2,
          "Content-Length": "2",
        },
        body: "{}",
      });
      assert.equal(login2.status, 200, login2.body.toString("utf8"));
      const { session: session2 } = JSON.parse(login2.body.toString("utf8"));

      const stateRes2 = await rawHttpsRequest({
        port: port2,
        ca: customCertPem,
        method: "POST",
        reqPath: "/api/state",
        headers: {
          Host: `127.0.0.1:${port2}`,
          Origin: `https://127.0.0.1:${port2}`,
          "X-Camset-Session": session2,
          "Content-Length": "2",
        },
        body: "{}",
      });
      assert.equal(stateRes2.status, 200, stateRes2.body.toString("utf8"));
      const state2 = JSON.parse(stateRes2.body.toString("utf8"));
      assert.equal(state2.prefs.web_tls, true);
      assert.equal(state2.prefs.web_tls_mode, "custom");
      assert.equal(state2.prefs.web_allow_ftp, true);
      assert.equal(state2.ftp_allowed, true);

      // Option 3 live contract: /api/prefs (expert), /api/camera_login (write-only), /api/add_definition, /api/sdk_status + /api/sdk_upload cleanup.
      const httpsPost = async (reqPath, payload, extraHeaders = {}) => {
        const bodyBuf = Buffer.isBuffer(payload) ? payload : Buffer.from(JSON.stringify(payload));
        const res = await rawHttpsRequest({
          port: port2,
          ca: customCertPem,
          method: "POST",
          reqPath,
          headers: {
            Host: `127.0.0.1:${port2}`,
            Origin: `https://127.0.0.1:${port2}`,
            "X-Camset-Session": session2,
            "Content-Type": Buffer.isBuffer(payload) ? "application/octet-stream" : "application/json",
            "Content-Length": String(bodyBuf.length),
            ...extraHeaders,
          },
          body: bodyBuf,
        });
        return { status: res.status, text: res.body.toString("utf8"), json: JSON.parse(res.body.toString("utf8")) };
      };

      const expRes = await httpsPost("/api/prefs", { name: "expert", value: true });
      assert.equal(expRes.status, 200, expRes.text);
      assert.equal(expRes.json.prefs.expert, true);

      const loginCam = await httpsPost("/api/camera_login", { user: "liveuser", password: "livepassword" });
      assert.equal(loginCam.status, 200, loginCam.text);
      assert.equal(loginCam.json.camera.login_saved, true);
      assert.ok(!loginCam.text.includes("liveuser") && !loginCam.text.includes("livepassword"), "credentials must never be echoed");

      const defBytes = fs.readFileSync(path.join(EDITOR_DIR, "definitions", "ILCE-1M2_fw4.00.json"));
      const addDef = await httpsPost("/api/add_definition", defBytes, { "X-File-Name": "ILCE-1M2_fw4.00.json" });
      assert.equal(addDef.status, 200, addDef.text);
      assert.equal(addDef.json.ok, true);

      const sdkStat = await httpsPost("/api/sdk_status", {});
      assert.equal(sdkStat.status, 200, sdkStat.text);
      assert.equal(sdkStat.json.sdk.max_upload_bytes, 256 * 1024 * 1024);

      const badZip = await httpsPost("/api/sdk_upload", Buffer.from("not a zip archive"), { "X-File-Name": "bad.zip" });
      assert.equal(badZip.status, 400, badZip.text);
      const uploadDirCandidates = [
        path.join(tmpDir2, "xdg-config", "camset_editor", "camera_link", "uploads"),
        path.join(tmpDir2, "appdata", "camset_editor", "camera_link", "uploads"),
        path.join(tmpDir2, "home", ".config", "camset_editor", "camera_link", "uploads"),
        path.join(tmpDir2, "home", "Library", "Application Support", "camset_editor", "camera_link", "uploads"),
      ];
      for (const ud of uploadDirCandidates) {
        if (fs.existsSync(ud)) {
          assert.deepEqual(fs.readdirSync(ud), [], `temp SDK upload leaked in ${ud}`);
        }
      }
    } finally {
      await stopChild(child2, exitPromise2, () => exitInfo2);
      fs.rmSync(tmpDir2, { recursive: true, force: true });
    }

    // Part C: CLI validation errors
    const tmpDir3 = fs.mkdtempSync(path.join(os.tmpdir(), "camset-live-tls-err-"));
    try {
      const env3 = makeIsolatedEnv(tmpDir3, path.join(tmpDir3, "unused.txt"));
      const missingKey = await runExpectExit(
        bin,
        ["--headless", "--web-local", `--web-tls-cert=${customCertPath}`],
        env3,
      );
      assert.equal(missingKey.code, 2, missingKey.out);
      assert.match(missingKey.out, /--web-tls-cert/);
      assert.match(missingKey.out, /--web-tls-key/);

      const badKey = await runExpectExit(
        bin,
        [
          "--headless",
          "--web-local",
          "--web-port=0",
          `--web-tls-cert=${customCertPath}`,
          `--web-tls-key=${customCertPath}`,
        ],
        env3,
      );
      assert.equal(badKey.code, 1, badKey.out);
    } finally {
      fs.rmSync(tmpDir3, { recursive: true, force: true });
    }
  } finally {
    fs.rmSync(customDir, { recursive: true, force: true });
  }
});

test("web themes use Sony orange and Main keyboard controls tiles and bottom rows", async (t) => {
  const srv = await startHeadlessServer();
  try {
    const htmlRes = await fetch(`${srv.baseUrl}/`);
    assert.equal(htmlRes.status, 200);
    const html = await htmlRes.text();
    assert.match(html, /--sel-bg:\s+var\(--if-light, #ffceb0\) var\(--if-dark, #aa3c14\);/);
    assert.match(html, /--sel-fg:\s+var\(--if-light, #7a2408\) var\(--if-dark, #ffffff\);/);
    assert.match(html, /--focus:\s+var\(--if-light, #b03812\) var\(--if-dark, #f2762e\);/);

    const themesRes = await fetch(`${srv.baseUrl}/themes.css`);
    assert.equal(themesRes.status, 200);
    const themesCss = await themesRes.text();
    assert.match(themesCss, /html\[data-theme="dark"\][\s\S]*?--sel-bg:\s*#aa3c14;[\s\S]*?--sel-fg:\s*#ffffff;[\s\S]*?--focus:\s*#f2762e;/);
    assert.match(themesCss, /html\[data-theme="light"\][\s\S]*?--sel-bg:\s*#ffceb0;[\s\S]*?--sel-fg:\s*#7a2408;[\s\S]*?--focus:\s*#b03812;/);
    assert.match(themesCss, /html\[data-theme="hc-dark"\][\s\S]*?--sel-bg:\s*#922a0c;[\s\S]*?--focus:\s*#ff9248;/);
    assert.match(themesCss, /html\[data-theme="hc-light"\][\s\S]*?--sel-bg:\s*#ffd6bc;[\s\S]*?--focus:\s*#922a0c;/);

    const chromeBin = findChromeBinary();
    if (!chromeBin) {
      t.skip("Chromium/Chrome executable not found");
      return;
    }
    const browser = await launchHeadlessChrome(chromeBin);
    try {
      await browser.cdp("Page.enable");
      await browser.cdp("Runtime.enable");
      await browser.cdp("Emulation.setDeviceMetricsOverride", { width: 1280, height: 860, deviceScaleFactor: 1, mobile: false });
      await browser.cdp("Page.navigate", { url: srv.baseUrl });
      const ok = await browser.evalJs(`(async () => {
        for (let i = 0; i < 80; i++) {
          const login = document.getElementById("login");
          if (login && !login.hidden && document.getElementById("code") && document.getElementById("login-form")) break;
          await new Promise((r) => setTimeout(r, 40));
        }
        const login = document.getElementById("login");
        if (!login || login.hidden) return { error: "login screen did not become ready" };
        document.getElementById("code").value = ${JSON.stringify(srv.accessCode)};
        document.getElementById("login-form").requestSubmit();
        for (let i = 0; i < 120; i++) {
          const app = document.getElementById("app");
          if (app && !app.hidden && document.querySelector(".welcome .card")) break;
          await new Promise((r) => setTimeout(r, 40));
        }
        const explore = [...document.querySelectorAll(".welcome .card")].find((b) => (b.textContent || "").includes("Explore a sample"));
        if (!explore) return { error: "Explore a sample card not found" };
        explore.click();
        for (let i = 0; i < 80; i++) {
          if (document.querySelector(".welcome-samples a")) break;
          await new Promise((r) => setTimeout(r, 40));
        }
        const sampleLink = document.querySelector(".welcome-samples a");
        if (!sampleLink) return { error: "sample link not found" };
        sampleLink.click();
        for (let i = 0; i < 120; i++) {
          if (document.querySelector('#side .mi button')) break;
          await new Promise((r) => setTimeout(r, 40));
        }
        const mainBtn = [...document.querySelectorAll('#side .mi button')].find((b) => b.getAttribute("data-ctl") === "main" || (b.textContent || "").includes("Main"));
        if (!mainBtn) return { error: "Main sidebar button not found" };
        mainBtn.click();
        for (let i = 0; i < 120; i++) {
          if (document.querySelector(".tiles .tile")) break;
          await new Promise((r) => setTimeout(r, 40));
        }
        const waitIdle = async () => {
          let stable = 0;
          for (let i = 0; i < 120; i++) {
            const busy = document.getElementById("busy");
            const uiIdle = (!busy || busy.hidden) && (typeof window.__camsetWebBusy !== "function" || !window.__camsetWebBusy());
            if (uiIdle) {
              stable += 1;
              if (stable >= 2) break;
            } else {
              stable = 0;
            }
            await new Promise((r) => requestAnimationFrame(() => setTimeout(r, 30)));
          }
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        };
        await waitIdle();
        document.documentElement.dataset.theme = "dark";
        const tiles = [...document.querySelectorAll(".tiles .tile")];
        const editTile = tiles.find((el) => el._tile && el._tile.edit && el._tile.edit.kind === "choice" && el._tile.edit.options && el._tile.edit.options.length >= 2 && el._tile.edit.editable !== false);
        if (!editTile) return { error: "no editable choice tile" };
        focusTile(editTile.dataset.caption);
        editTile.focus();
        setWebPaneFocus("central");
        await waitIdle();
        const focusBg = getComputedStyle(editTile).backgroundColor;

        const key = (target, k) => {
          const ev = new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true });
          target.dispatchEvent(ev);
          return ev;
        };
        const startVal = editTile._tile.edit.value;
        const startPos = editTile._tile.edit.options.findIndex(([v]) => v === startVal);
        const stepKey = startPos + 1 < editTile._tile.edit.options.length ? "]" : "[";
        const cap = editTile.dataset.caption;
        const readTile = () => [...document.querySelectorAll(".tiles .tile")].find((el) => el.dataset.caption === cap);
        const waitTileValue = async (pred) => {
          for (let i = 0; i < 80; i++) {
            await waitIdle();
            const live = readTile();
            if (live && live._tile && live._tile.edit && pred(live._tile.edit.value)) return live;
            await new Promise((r) => setTimeout(r, 30));
          }
          return readTile();
        };
        const undoKey = stepKey === "]" ? "[" : "]";
        key(editTile, stepKey);
        const afterStepTile = await waitTileValue((v) => v !== startVal);
        const steppedVal = afterStepTile._tile.edit.value;
        key(afterStepTile, undoKey);
        const restoredTile = await waitTileValue((v) => v === startVal);
        const restoredVal = restoredTile._tile.edit.value;

        key(restoredTile, "Enter");
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        const picker = document.querySelector(".tile-picker");
        const pickerOpened = !!picker;
        let pickedChanged = false;
        if (picker) {
          const optMove = startPos + 1 < restoredTile._tile.edit.options.length ? "ArrowDown" : "ArrowUp";
          key(document.activeElement, optMove);
          key(document.activeElement, "Enter");
          await waitIdle();
          const afterPick = [...document.querySelectorAll(".tiles .tile")].find((el) => el.dataset.caption === editTile.dataset.caption);
          pickedChanged = afterPick._tile.edit.value !== startVal && !document.querySelector(".tile-picker");
        }

        // Bottom row transition: ArrowDown from last tile enters .grid > .row.kbd-focus, ArrowUp returns.
        const freshTiles = [...document.querySelectorAll(".tiles .tile")];
        const lastTile = freshTiles[freshTiles.length - 1];
        focusTile(lastTile.dataset.caption);
        lastTile.focus();
        setWebPaneFocus("central");
        key(lastTile, "ArrowDown");
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        const enteredBottom = !!document.querySelector(".grid > .row.kbd-focus");
        const botRow = document.querySelector(".grid > .row.kbd-focus");
        if (botRow) key(botRow, "ArrowUp");
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        const returnedToTile = !document.querySelector(".grid > .row.kbd-focus") && !!(document.activeElement && document.activeElement.classList.contains("tile"));

        // Focusing #b-edit ("Edit") in #top and pressing ArrowDown steps #bar1 -> #bar2 -> Main tiles.
        const editBtn = document.getElementById("b-edit");
        let escapedEdit = false;
        if (editBtn) {
          editBtn.focus();
          key(editBtn, "ArrowDown");
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          const inBar2 = !!(document.activeElement && document.getElementById("bar2") && document.getElementById("bar2").contains(document.activeElement));
          if (inBar2) key(document.activeElement, "ArrowDown");
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          escapedEdit = inBar2 && document.activeElement !== editBtn && !!(document.activeElement && document.activeElement.classList.contains("tile"));
        }

        // Verify Option 1 Sony-orange 3px left accent bar + warm surface wash on BOTH odd (index 0) and even (index 1)
        // rows in .grid > .row, table.egrid.mm, and table.egrid.mem, plus neutral grey wash/bar when focus moves to #side.
        const parseRgb = (s) => {
          const m = String(s).match(/rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)/);
          if (m) return [Number(m[1]), Number(m[2]), Number(m[3])];
          const cs = String(s).match(/color\\(srgb\\s+([0-9.]+)\\s+([0-9.]+)\\s+([0-9.]+)/);
          return cs ? [Number(cs[1]) * 255, Number(cs[2]) * 255, Number(cs[3]) * 255] : [0, 0, 0];
        };
        const isWarm = (s, gap) => { const [r, , b] = parseRgb(s); return r > b + gap; };
        const isNeutralMuted = (s, active) => {
          const [r, g, b] = parseRgb(s);
          return s !== active && s !== "rgba(0, 0, 0, 0)" && s !== "transparent" && Math.abs(r - b) <= 12 && Math.abs(r - g) <= 12;
        };
        const gridRows = [...document.querySelectorAll(".grid > .row")];
        const gridChecks = [];
        if (gridRows.length >= 2) {
          for (const idx of [0, 1]) {
            clearWebRowFocus();
            setWebPaneFocus("central");
            gridRows[idx].classList.add("kbd-focus");
            const csAct = getComputedStyle(gridRows[idx]);
            const activeBg = csAct.backgroundColor;
            const activeBar = csAct.boxShadow;
            setWebPaneFocus("side");
            const csMut = getComputedStyle(gridRows[idx]);
            const mutedBg = csMut.backgroundColor;
            const mutedBar = csMut.boxShadow;
            gridChecks.push({
              idx, activeBg, activeBar, mutedBg, mutedBar,
              activeOk: isWarm(activeBg, 15) && isWarm(activeBar, 100) && activeBar.includes("inset"),
              mutedOk: isNeutralMuted(mutedBg, activeBg) && !isWarm(mutedBar, 20),
            });
          }
          clearWebRowFocus();
        }
        const tblBtn = [...document.querySelectorAll('#side .mi button')].find((b) => (b.getAttribute("data-ctl") || "") === "page:mymenu");
        const tableChecks = [];
        if (tblBtn) {
          tblBtn.click();
          for (let i = 0; i < 120; i++) {
            const rows = [...document.querySelectorAll("table.egrid.mm tbody tr")].filter((tr) => !tr.querySelector("td:only-child[colspan]") && tr.querySelector("td"));
            if (rows.length >= 2) break;
            await new Promise((r) => setTimeout(r, 40));
          }
          await waitIdle();
          const trs = [...document.querySelectorAll("table.egrid.mm tbody tr")].filter((tr) => !tr.querySelector("td:only-child[colspan]") && tr.querySelector("td"));
          for (const idx of [0, 1]) {
            if (!trs[idx]) continue;
            clearWebRowFocus();
            setWebPaneFocus("central");
            trs[idx].classList.add("kbd-focus");
            const td = trs[idx].querySelector("td:first-child");
            const csAct = getComputedStyle(td);
            const activeBg = csAct.backgroundColor;
            const activeBar = csAct.boxShadow;
            setWebPaneFocus("side");
            const csMut = getComputedStyle(td);
            const mutedBg = csMut.backgroundColor;
            const mutedBar = csMut.boxShadow;
            tableChecks.push({
              table: "mm", idx, activeBg, activeBar, mutedBg, mutedBar,
              activeOk: isWarm(activeBg, 15) && isWarm(activeBar, 100) && activeBar.includes("inset"),
              mutedOk: isNeutralMuted(mutedBg, activeBg) && !isWarm(mutedBar, 20),
            });
          }
        }
        const memBtn = [...document.querySelectorAll('#side .mi button')].find((b) => (b.getAttribute("data-ctl") || "") === "page:memories");
        if (memBtn) {
          memBtn.click();
          for (let i = 0; i < 120; i++) {
            const rows = [...document.querySelectorAll("table.egrid.mem tbody tr")].filter((tr) => !tr.querySelector("td:only-child[colspan]") && tr.querySelector("td"));
            if (rows.length >= 2) break;
            await new Promise((r) => setTimeout(r, 40));
          }
          await waitIdle();
          const trs = [...document.querySelectorAll("table.egrid.mem tbody tr")].filter((tr) => !tr.querySelector("td:only-child[colspan]") && tr.querySelector("td"));
          for (const idx of [0, 1]) {
            if (!trs[idx]) continue;
            clearWebRowFocus();
            setWebPaneFocus("central");
            trs[idx].classList.add("kbd-focus");
            const td = trs[idx].querySelector("td:first-child");
            const csAct = getComputedStyle(td);
            const activeBg = csAct.backgroundColor;
            const activeBar = csAct.boxShadow;
            setWebPaneFocus("side");
            const csMut = getComputedStyle(td);
            const mutedBg = csMut.backgroundColor;
            const mutedBar = csMut.boxShadow;
            tableChecks.push({
              table: "mem", idx, activeBg, activeBar, mutedBg, mutedBar,
              activeOk: isWarm(activeBg, 15) && isWarm(activeBar, 100) && activeBar.includes("inset"),
              mutedOk: isNeutralMuted(mutedBg, activeBg) && !isWarm(mutedBar, 20),
            });
          }
        }
        return { focusBg, startVal, steppedVal, restoredVal, pickerOpened, pickedChanged, enteredBottom, returnedToTile, escapedEdit, gridChecks, tableChecks };
      })()`);
      assert.equal(ok.error, undefined, JSON.stringify(ok));
      assert.equal(ok.focusBg, "rgb(170, 60, 20)", `expected Sony orange tile focus bg, got ${ok.focusBg}`);
      assert.notEqual(ok.steppedVal, ok.startVal, "]/[ must step Main tile value");
      assert.equal(ok.restoredVal, ok.startVal, "opposite bracket must step Main tile back");
      assert.equal(ok.pickerOpened, true, "Enter on Main tile must open .tile-picker");
      assert.equal(ok.pickedChanged, true, "Arrow + Enter in .tile-picker must apply new value and close");
      assert.equal(ok.enteredBottom, true, "ArrowDown from bottom tile row must enter bottom Main settings row");
      assert.equal(ok.returnedToTile, true, "ArrowUp from bottom row 0 must return to Main tile grid");
      assert.equal(ok.escapedEdit, true, "ArrowDown from #b-edit on Main must escape toolbar and focus a Main tile");
      assert.ok(ok.gridChecks.length >= 2, `expected at least 2 .grid > .row checks, got ${JSON.stringify(ok.gridChecks)}`);
      for (const c of ok.gridChecks) {
        assert.equal(c.activeOk, true, `grid row ${c.idx} active bg must be Sony orange, got ${c.activeBg}`);
        assert.equal(c.mutedOk, true, `grid row ${c.idx} inactive-pane bg must be neutral grey distinct from active, got ${c.mutedBg}`);
      }
      assert.ok(ok.tableChecks.length >= 2, `expected at least 2 table.egrid.mm row checks, got ${JSON.stringify(ok.tableChecks)}`);
      for (const c of ok.tableChecks) {
        assert.equal(c.activeOk, true, `table row ${c.idx} active td bg must be Sony orange, got ${c.activeBg}`);
        assert.equal(c.mutedOk, true, `table row ${c.idx} inactive-pane td bg must be neutral grey distinct from active, got ${c.mutedBg}`);
      }
    } finally {
      await browser.stop().catch(() => {});
    }
  } finally {
    await srv.stop();
  }
});

test("workstream 4: custom panels, AF split, responsive push rails, top-row roving toolbar, and popups", async (t) => {
  const srv = await startHeadlessServer();
  try {
    const chromeBin = findChromeBinary();
    if (!chromeBin) {
      t.skip("Chromium/Chrome executable not found");
      return;
    }
    const browser = await launchHeadlessChrome(chromeBin);
    try {
      await browser.cdp("Page.enable");
      await browser.cdp("Runtime.enable");
      await browser.cdp("Emulation.setDeviceMetricsOverride", { width: 1280, height: 860, deviceScaleFactor: 1, mobile: false });
      await browser.cdp("Page.navigate", { url: srv.baseUrl });
      const res = await browser.evalJs(`(async () => {
        const waitFor = async (fn, tries = 120, ms = 40) => {
          for (let i = 0; i < tries; i++) {
            const v = fn();
            if (v) return v;
            await new Promise((r) => setTimeout(r, ms));
          }
          return null;
        };
        const waitIdle = async () => {
          let stable = 0;
          for (let i = 0; i < 120; i++) {
            const busy = document.getElementById("busy");
            const uiIdle = (!busy || busy.hidden) && (typeof window.__camsetWebBusy !== "function" || !window.__camsetWebBusy());
            if (uiIdle) {
              stable += 1;
              if (stable >= 2) break;
            } else {
              stable = 0;
            }
            await new Promise((r) => requestAnimationFrame(() => setTimeout(r, 30)));
          }
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        };
        const key = (target, k, opts = {}) => {
          const ev = new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...opts });
          target.dispatchEvent(ev);
          return ev;
        };
        const parseRgb = (s) => {
          const m = String(s).match(/rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)/);
          return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : [0, 0, 0];
        };
        const isWarm = (s, gap = 35) => { const [r, , b] = parseRgb(s); return r > b + gap; };

        // Login and open a bundled verified sample (ILCE-1M2 preferred, else first).
        if (!await waitFor(() => document.getElementById("login") && !document.getElementById("login").hidden && document.getElementById("code"))) {
          return { error: "login screen not ready" };
        }
        document.getElementById("code").value = ${JSON.stringify(srv.accessCode)};
        document.getElementById("login-form").requestSubmit();
        const explore = await waitFor(() => [...document.querySelectorAll(".welcome .card")].find((b) => (b.textContent || "").includes("Explore a sample")));
        if (!explore) return { error: "Explore a sample card not found" };
        explore.click();
        const sampleLinks = await waitFor(() => {
          const ls = [...document.querySelectorAll(".welcome-samples a")];
          return ls.length ? ls : null;
        });
        if (!sampleLinks) return { error: "sample links not found" };
        (sampleLinks.find((a) => /1\\s*II|ILCE-1M2/i.test(a.textContent || "")) || sampleLinks[0]).click();
        if (!await waitFor(() => document.querySelector('#side .mi button[data-ctl^="tab:"]'))) {
          return { error: "sidebar tabs did not load" };
        }
        await waitIdle();
        document.documentElement.dataset.theme = "dark";

        // 1. Playback > Playback Target > Playback Filter Condition gating, row-by-row ArrowDown, no hidden .row > .detail stops, Space enables criterion.
        const pbTab = [...document.querySelectorAll('#side .mi button[data-ctl^="tab:"]')].find((b) => /playback/i.test(b.getAttribute("data-ctl") || ""));
        if (!pbTab) return { error: "Playback tab not found" };
        pbTab.click();
        await waitIdle();
        const pbTarget = await waitFor(() => [...document.querySelectorAll('#groups .gi button')].find((b) => /playback target/i.test(b.getAttribute("data-group") || b.textContent || "")));
        if (!pbTarget) return { error: "Playback Target group not found" };
        pbTarget.click();
        await waitIdle();
        const pfcMdRow = await waitFor(() => [...document.querySelectorAll("#central .custom-md-row")].find((el) => /playback filter condition/i.test(el.textContent || "")));
        if (pfcMdRow) {
          pfcMdRow.click();
          await waitIdle();
        } else {
          const pfcHead = await waitFor(() => [...document.querySelectorAll("#central .rowhead")].find((el) => /playback filter condition/i.test(el.textContent || "")));
          if (pfcHead && pfcHead.classList.contains("folded") && pfcHead._setFolded) {
            pfcHead._setFolded(false);
            await waitIdle();
          }
        }
        const pfcTable = await waitFor(() => document.querySelector("#detail table.pfc-tbl") || document.querySelector("#central table.pfc-tbl"));
        if (!pfcTable) return { error: "Playback Filter Condition table not rendered" };
        const pfcRows = [...pfcTable.querySelectorAll("tbody tr[data-nav-stop]")];
        const uncheckedGating = [];
        for (const tr of pfcRows) {
          const chk = tr.querySelector('input[type="checkbox"]');
          if (!chk || chk.checked) continue;
          const childSels = [...tr.querySelectorAll("select")];
          const childStars = [...tr.querySelectorAll("button.star-pill")];
          if (childSels.length || childStars.length) {
            uncheckedGating.push({
              label: (tr.textContent || "").trim().slice(0, 40),
              allSelsDisabled: childSels.every((s) => s.disabled),
              allStarsDisabled: childStars.every((b) => b.disabled),
              sels: childSels.length,
              stars: childStars.length,
            });
          }
        }
        const allStops = webCentralStops();
        const hiddenDetailStops = allStops.filter((el) => el.closest && el.closest(".row > .detail")).length;
        const stepCheck = [];
        if (pfcRows.length >= 2) {
          focusWebRow(pfcRows[0]);
          stepCheck.push({ at: 0, kbdFocus: pfcRows[0].classList.contains("kbd-focus"), rect: pfcRows[0].getClientRects().length });
          key(document.activeElement, "ArrowDown");
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          const second = document.activeElement;
          stepCheck.push({ at: 1, moved: second !== pfcRows[0], kbdFocus: !!(second && second.classList.contains("kbd-focus")), rect: second ? second.getClientRects().length : 0 });
        }
        let spaceEnabled = null;
        const targetTr = pfcRows.find((tr) => {
          const chk = tr.querySelector('input[type="checkbox"]:not(:disabled)');
          return chk && !chk.checked && (tr.querySelector("select") || tr.querySelector("button.star-pill"));
        });
        if (targetTr) {
          const navId = targetTr.getAttribute("data-nav-id");
          focusWebRow(targetTr);
          key(targetTr, " ");
          await waitIdle();
          const freshTr = document.querySelector('#detail tr[data-nav-id="' + navId + '"]') || document.querySelector('#central tr[data-nav-id="' + navId + '"]');
          const freshChk = freshTr && freshTr.querySelector('input[type="checkbox"]');
          spaceEnabled = { navId, checked: !!(freshChk && freshChk.checked) };
        }

        // 2. AF Area Registration: no duplicate inline .af-orient-inline in #central while showing table in #detail.
        const focusTab = [...document.querySelectorAll('#side .mi button[data-ctl^="tab:"]')].find((b) => /focus/i.test(b.getAttribute("data-ctl") || ""));
        let afCheck = { skipped: true };
        if (focusTab) {
          focusTab.click();
          await waitIdle();
          const grpBtns = [...document.querySelectorAll('#groups .gi button')];
          const afGrp = grpBtns.find((b) => /focus area/i.test(b.getAttribute("data-group") || b.textContent || "")) || grpBtns[0];
          if (afGrp) {
            afGrp.click();
            await waitIdle();
            const afRow = [...document.querySelectorAll('#central .grid > .row')].find((r) => /af area registration/i.test((r.querySelector(".name") || {}).textContent || ""))
              || [...document.querySelectorAll('#central .grid > .row')].find((r) => /focus area/i.test((r.querySelector(".name") || {}).textContent || ""));
            if (afRow) {
              focusWebRow(afRow);
              await waitIdle();
              afCheck = {
                skipped: false,
                rowName: (afRow.querySelector(".name") || {}).textContent || "",
                inlineCount: document.querySelectorAll("#central .af-orient-inline").length,
                detailHasOrient: !!document.querySelector("#detail .af-orient-table, #detail .af-orient"),
              };
            }
          }
        }

        // 3. Responsive Push at 1280x860: expanded left rails push #central right of #groups.
        webSetRailMode("auto");
        webSetGroupsMode("auto");
        const appEl = document.getElementById("app");
        appEl.classList.add("rail-compact", "groups-compact", "rail-flyout-open", "groups-flyout-open");
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        const grpRect = document.getElementById("groups").getBoundingClientRect();
        const cenRect = document.getElementById("central").getBoundingClientRect();
        const pushOk = cenRect.left >= grpRect.right - 1;
        appEl.classList.remove("rail-flyout-open", "groups-flyout-open");
        webSetRailMode(null);
        webSetGroupsMode(null);
        await waitIdle();

        // 4. ArrowUp from top of #side & F6 enter #top, Escape returns.
        const firstSide = document.querySelector("#side .mi button:not(:disabled)");
        let topNav = { ok: false };
        if (firstSide) {
          firstSide.click();
          await waitIdle();
          const sideTop = document.querySelector("#side .mi button:not(:disabled)");
          sideTop.focus();
          setWebPaneFocus("side");
          key(sideTop, "ArrowUp");
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          const afterUpInTop = !!(document.getElementById("top") && document.getElementById("top").contains(document.activeElement));
          const inBar2 = !!(document.getElementById("bar2") && document.getElementById("bar2").contains(document.activeElement));
          key(document.activeElement, "Escape");
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          const escReturned = document.activeElement === sideTop || !!(document.getElementById("side") && document.getElementById("side").contains(document.activeElement));

          key(sideTop, "F6");
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          const f6InBar1 = !!(document.getElementById("bar1") && document.getElementById("bar1").contains(document.activeElement));
          key(document.activeElement, "Escape");
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          const f6EscReturned = !!(document.getElementById("side") && document.getElementById("side").contains(document.activeElement));

          // Hovering AutoExpand #side while #b-edit in #top holds focus must expand visually without stealing focus.
          webSetRailMode("auto");
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          const editBtn = document.getElementById("b-edit");
          editBtn?.focus();
          const sideEl = document.getElementById("side");
          sideEl?.dispatchEvent(new MouseEvent("mouseenter", { bubbles: false }));
          await new Promise((r) => setTimeout(r, 260));
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          const hoverKeptTopFocus = document.activeElement?.id === "b-edit";
          sideEl?.dispatchEvent(new MouseEvent("mouseleave", { bubbles: false }));
          webSetRailMode(null);
          await waitIdle();

          topNav = { afterUpInTop, inBar2, escReturned, f6InBar1, f6EscReturned, hoverKeptTopFocus };
        }

        // 5. Mouse-clicking File ⏷ immediately focuses popup menu item in Sony orange and closes cleanly on Escape;
        //    also verify Compare cell click focuses .cmp-picker immediately.
        const fileBtn = document.getElementById("b-file");
        fileBtn.click();
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        const cmpMenu = document.querySelector(".cmp-menu");
        const menuFocused = !!(cmpMenu && cmpMenu.contains(document.activeElement));
        const menuFocusBg = menuFocused ? getComputedStyle(document.activeElement).backgroundColor : "";
        const menuWarm = isWarm(menuFocusBg, 40);
        if (menuFocused) key(document.activeElement, "Escape");
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        const menuClosed = !document.querySelector(".cmp-menu");

        // 5. Right-pane (#detail) keyboard entry, traversal & exit across Image Quality Settings,
        //    [role="toolbar"] (Fn Menu / Custom Key), and Interval Shoot Func. number inputs.
        const detailChecks = { iqEntered: false, iqMoved: false, iqEscReturned: false, fnToolbarDownOk: false, fnCol0LeftOk: false, ivNumHNavOk: false };
        const shootingTab = [...document.querySelectorAll('#side .mi button[data-ctl^="tab:"]')].find((b) => /shooting/i.test(b.getAttribute("data-ctl") || ""));
        if (shootingTab) {
          shootingTab.click();
          await waitIdle();
          const iqGrp = [...document.querySelectorAll("#groups .gi button")].find((b) => /image quality/i.test(b.getAttribute("data-group") || b.textContent || ""));
          if (iqGrp) {
            iqGrp.click();
            await waitIdle();
            const iqRow = [...document.querySelectorAll("#central .grid > .row")].find((r) => (r.textContent || "").includes("Image Quality Settings"));
            if (iqRow) {
              focusWebRow(iqRow);
              await waitIdle();
              key(iqRow, "ArrowRight");
              await waitIdle();
              const detEl = document.getElementById("detail");
              const a1 = document.activeElement;
              detailChecks.iqEntered = !!(detEl && detEl.contains(a1) && !a1.classList.contains("help-tab"));
              key(a1 || detEl, "ArrowDown");
              await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
              const a2 = document.activeElement;
              detailChecks.iqMoved = !!(detEl && detEl.contains(a2) && a2 !== a1);
              key(a2 || detEl, "Escape");
              await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
              detailChecks.iqEscReturned = !!(document.getElementById("central")?.contains(document.activeElement));
            }
          }
          // Interval Shoot Func. horizontal ArrowRight/ArrowLeft across <input type="number"> inside [data-nav-stop].
          const driveGrp = [...document.querySelectorAll("#groups .gi button")].find((b) => /drive|shutter|release|shooting mode/i.test(b.getAttribute("data-group") || b.textContent || ""));
          if (driveGrp) {
            driveGrp.click();
            await waitIdle();
            const ivRow = [...document.querySelectorAll("#central .grid > .row")].find((r) => (r.textContent || "").includes("Interval Shoot Func."));
            if (ivRow) {
              focusWebRow(ivRow);
              await waitIdle();
              key(ivRow, "ArrowRight");
              await waitIdle();
              const detEl = document.getElementById("detail");
              const ivStop = [...(detEl?.querySelectorAll(".d-custom-panel [data-nav-stop]") || [])].find((st) => st.querySelectorAll('input[type="number"]:not(:disabled), button:not(:disabled)').length >= 2);
              if (ivStop) {
                focusWebRow(ivStop);
                key(ivStop, "ArrowRight");
                await new Promise((r) => requestAnimationFrame(r));
                const c1 = document.activeElement;
                key(c1, "ArrowRight");
                await new Promise((r) => requestAnimationFrame(r));
                const c2 = document.activeElement;
                key(c2, "ArrowLeft");
                await new Promise((r) => requestAnimationFrame(r));
                const cBack = document.activeElement;
                detailChecks.ivNumHNavOk = !!(c1 && c2 && c2 !== c1 && ivStop.contains(c2) && cBack === c1);
                key(cBack, "Escape");
              } else {
                detailChecks.ivNumHNavOk = true;
              }
            } else {
              detailChecks.ivNumHNavOk = true;
            }
          }
        }
        const setupTab = [...document.querySelectorAll('#side .mi button[data-ctl^="tab:"]')].find((b) => /setup/i.test(b.getAttribute("data-ctl") || ""));
        if (setupTab) {
          setupTab.click();
          await waitIdle();
          const grpBtns = [...document.querySelectorAll("#groups .gi button")];
          const preferred = grpBtns.find((b) => /^(fn menu|operation customize)$/i.test((b.getAttribute("data-group") || b.textContent || "").trim()));
          const orderedGrps = preferred ? [preferred, ...grpBtns.filter((b) => b !== preferred)] : grpBtns;
          for (const gBtn of orderedGrps) {
            gBtn.click();
            await waitIdle();
            const fnRow = [...document.querySelectorAll("#central .grid > .row")].find((r) => (r.textContent || "").includes("Fn Menu Settings"));
            if (!fnRow) continue;
            focusWebRow(fnRow);
            await waitIdle();
            key(fnRow, "ArrowRight");
            await waitIdle();
            const detEl = document.getElementById("detail");
            const tbBtn = detEl && detEl.querySelector('[role="toolbar"] button.sel[tabindex="0"]');
            if (tbBtn) {
              tbBtn.focus();
              key(tbBtn, "ArrowDown");
              await new Promise((r) => requestAnimationFrame(r));
              detailChecks.fnToolbarDownOk = !!(document.activeElement && document.activeElement !== tbBtn && detEl.contains(document.activeElement));
            } else {
              detailChecks.fnToolbarDownOk = true;
            }
            const col0Tile = detEl && detEl.querySelector('button.fn-tile[data-slot="0"]');
            if (col0Tile) {
              col0Tile.focus();
              key(col0Tile, "ArrowLeft");
              await new Promise((r) => requestAnimationFrame(r));
              detailChecks.fnCol0LeftOk = !!(document.getElementById("central")?.contains(document.activeElement));
            } else {
              detailChecks.fnCol0LeftOk = true;
            }
            break;
          }
        }

        const cmpModeBtn = document.getElementById("b-compare");
        let cmpPickCheck = { skipped: true };
        if (cmpModeBtn) {
          cmpModeBtn.click();
          await waitIdle();
          const cell = await waitFor(() => document.querySelector("#content td.cmp-v.take"));
          if (cell) {
            cell.click();
            const picker = await waitFor(() => document.querySelector(".cmp-picker button, .cmp-picker input, .cmp-picker select"));
            const pBox = document.querySelector(".cmp-picker");
            const pFocused = !!(pBox && pBox.contains(document.activeElement));
            if (pBox) key(document.activeElement, "Escape");
            await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
            cmpPickCheck = { skipped: false, pFocused, pClosed: !document.querySelector(".cmp-picker") };
          }
        }

        return {
          uncheckedGating,
          hiddenDetailStops,
          stepCheck,
          spaceEnabled,
          afCheck,
          push: { grpRight: grpRect.right, cenLeft: cenRect.left, pushOk },
          topNav,
          fileMenu: { menuFocused, menuFocusBg, menuWarm, menuClosed, hasFocus: document.hasFocus(), activeTag: document.activeElement?.tagName },
          detailChecks,
          cmpPickCheck,
        };
      })()`);
      assert.equal(res.error, undefined, JSON.stringify(res));
      assert.ok(res.uncheckedGating.length >= 1, `expected at least one unchecked Playback Filter criterion, got ${JSON.stringify(res.uncheckedGating)}`);
      for (const g of res.uncheckedGating) {
        if (g.sels > 0) assert.equal(g.allSelsDisabled, true, `unchecked criterion ${g.label} selects must be disabled`);
        if (g.stars > 0) assert.equal(g.allStarsDisabled, true, `unchecked criterion ${g.label} star buttons must be disabled`);
      }
      assert.equal(res.hiddenDetailStops, 0, "webCentralStops() must skip hidden .row > .detail stops on desktop");
      assert.equal(res.stepCheck.length, 2, JSON.stringify(res.stepCheck));
      assert.equal(res.stepCheck[0].kbdFocus, true);
      assert.equal(res.stepCheck[1].moved, true);
      assert.equal(res.stepCheck[1].kbdFocus, true);
      assert.ok(res.stepCheck[1].rect > 0, "stepped stop must have visible client rects");
      if (res.spaceEnabled) {
        assert.equal(res.spaceEnabled.checked, true, `Space must toggle criterion checkbox on ${res.spaceEnabled.navId}`);
      }
      assert.equal(res.afCheck.inlineCount ?? 0, 0, `AF Area Registration must not render duplicate .af-orient-inline in #central: ${JSON.stringify(res.afCheck)}`);
      if (!res.afCheck.skipped) {
        assert.equal(res.afCheck.detailHasOrient, true, `AF Area Registration must render orientation table in #detail: ${JSON.stringify(res.afCheck)}`);
      }
      assert.equal(res.push.pushOk, true, `Responsive Push at 1280x860 must keep #central right of #groups: ${JSON.stringify(res.push)}`);
      assert.equal(res.topNav.afterUpInTop, true, `ArrowUp from top of #side must enter #top: ${JSON.stringify(res.topNav)}`);
      assert.equal(res.topNav.escReturned, true, `Escape from #top must return to #side: ${JSON.stringify(res.topNav)}`);
      assert.equal(res.topNav.f6InBar1, true, `F6 must enter #bar1: ${JSON.stringify(res.topNav)}`);
      assert.equal(res.topNav.f6EscReturned, true, `Escape after F6 must return to workspace: ${JSON.stringify(res.topNav)}`);
      assert.equal(res.topNav.hoverKeptTopFocus, true, `Hovering AutoExpand #side must not steal focus from #top (#b-edit): ${JSON.stringify(res.topNav)}`);
      assert.equal(res.fileMenu.menuFocused, true, "Clicking File menu must immediately focus menu item");
      assert.equal(res.fileMenu.menuWarm, true, `Focused File menu item must be Sony orange, got ${res.fileMenu.menuFocusBg}`);
      assert.equal(res.fileMenu.menuClosed, true, "Escape must close File menu");
      assert.equal(res.detailChecks.iqEntered, true, `ArrowRight on Image Quality Settings must focus inside #detail: ${JSON.stringify(res.detailChecks)}`);
      assert.equal(res.detailChecks.iqMoved, true, `ArrowDown inside Image Quality Settings #detail must advance focus: ${JSON.stringify(res.detailChecks)}`);
      assert.equal(res.detailChecks.iqEscReturned, true, `Escape inside Image Quality Settings #detail must return to #central: ${JSON.stringify(res.detailChecks)}`);
      assert.equal(res.detailChecks.fnToolbarDownOk, true, `ArrowDown from [role="toolbar"] inside #detail Fn Menu must move into grid: ${JSON.stringify(res.detailChecks)}`);
      assert.equal(res.detailChecks.fnCol0LeftOk, true, `ArrowLeft from col-0 Fn tile inside #detail must return to #central: ${JSON.stringify(res.detailChecks)}`);
      assert.equal(res.detailChecks.ivNumHNavOk, true, `ArrowRight/ArrowLeft must navigate inline controls in Interval Shoot Func.: ${JSON.stringify(res.detailChecks)}`);
      if (!res.cmpPickCheck.skipped) {
        assert.equal(res.cmpPickCheck.pFocused, true, "Clicking Compare cell must immediately focus .cmp-picker");
        assert.equal(res.cmpPickCheck.pClosed, true, "Escape must close .cmp-picker");
      }
    } finally {
      await browser.stop().catch(() => {});
    }
  } finally {
    await srv.stop();
  }
});

test("workstream 2: shortcuts, spaced Mac/Win tooltips, focus stability, :focus-visible CSS, Escape return, hover non-theft, and cell-pop suppression", async () => {
  const webDir = path.resolve(__dirname, "..");
  const indexHtml = fs.readFileSync(path.join(webDir, "index.html"), "utf8");

  // --- CSS & markup static contract checks (from editor/web/index.html on disk) ---
  assert.match(indexHtml, /#app\.compare #bar1 > :not\(#mode, #b-view, #b-undo, #b-redo, #b-more, \.right, \.vsep\) \{ display: none; \}/);
  assert.match(indexHtml, /id="b-undo"[^>]*data-fold="14"/);
  assert.match(indexHtml, /id="bar-compare-files"/);
  assert.match(indexHtml, /id="bar-compare-tools"/);
  assert.match(indexHtml, /:is\(\.popmenu, \.cmp-menu\) \.menu-key \{/);
  assert.match(indexHtml, /\.shortcut-tbl td:first-child \{/);
  assert.match(indexHtml, /#bar2 \.search input \{ width: clamp\(/);
  assert.match(indexHtml, /#file strong \{[^}]*text-overflow: ellipsis;/);
  assert.match(indexHtml, /#windows \{[^}]*max-height: calc\(100dvh - 80px\);[^}]*overflow-y: auto;[^}]*pointer-events: none;/);
  assert.match(indexHtml, /@media \(min-width: 761px\) and \(max-width: 960px\)/);
  assert.match(indexHtml, /\.conn-seg button:focus-visible \{ outline-offset: -2px; \}/);
  assert.match(indexHtml, /button\.cmp-head:focus-visible \{ outline-offset: -2px; \}/);
  assert.doesNotMatch(indexHtml, /#top :is\(#bar1, #bar2, #bar-compare\) :is\(button, select\):focus,/);
  assert.doesNotMatch(indexHtml, /#top :is\(#bar1, #bar2, #bar-compare\) label\.check:focus-within/);
  assert.doesNotMatch(indexHtml, /\.tile:focus-within/);
  assert.doesNotMatch(indexHtml, /#central details > summary:focus \{/);
  assert.doesNotMatch(indexHtml, /td\.cmp-v:focus,/);
  assert.match(indexHtml, /#top :is\(#bar1, #bar2, #bar-compare\) label\.check:has\(:focus-visible\)/);
  assert.match(indexHtml, /#top :is\(#bar1, #bar2, #bar-compare\):has\(:focus-visible\) button\.on:not\(:focus-visible\)/);
  assert.match(indexHtml, /\.tile:focus-visible, \.tile:has\(:focus-visible\)/);
  assert.match(indexHtml, /#central details > summary:focus-visible \{/);
  assert.match(indexHtml, /td\.cmp-v:focus-visible, td\.cmp-name:focus-visible \{/);

  // --- Runtime DOM sandbox tests against live backend with disk editor/web JS ---
  const srv = await startHeadlessServer();
  try {
    const themesRes = await fetch(`${srv.baseUrl}/js/themes.js`);
    assert.equal(themesRes.status, 200);
    const themesCode = await themesRes.text();
    const scriptNames = [
      "state.js", "api.js", "frame.js", "menu.js", "detail.js",
      "panels.js", "pages.js", "compare.js", "windows.js", "boot.js",
    ];
    const scripts = [
      { src: "/js/themes.js", code: themesCode },
      ...scriptNames.map((n) => ({
        src: `/js/${n}`,
        code: fs.readFileSync(path.join(webDir, "js", n), "utf8"),
      })),
    ];

    const vmEnv = createDomSandbox(indexHtml, srv.baseUrl, fetch);
    const { context, doc } = vmEnv;
    try {
      for (const s of scripts) {
        vm.runInContext(s.code, context, { filename: s.src });
      }
      const keyOn = (target, key, opts = {}) => {
        const ev = { type: "keydown", key, code: opts.code || "", bubbles: true, cancelable: true, ...opts };
        doc.dispatchEvent(ev);
        if (!ev.defaultPrevented && target && target.dispatchEvent) target.dispatchEvent(ev);
        return ev;
      };
      const waitCond = async (fn, ms = 5000) => {
        const end = Date.now() + ms;
        while (Date.now() < end) {
          if (fn()) return true;
          await sleep(25);
        }
        return false;
      };

      // Login on MacIntel first (onMac === true)
      doc.getElementById("code").value = srv.accessCode;
      doc.getElementById("login-form").dispatchEvent({ type: "submit" });
      assert.equal(await waitCond(() => !doc.getElementById("app").hidden && doc.getElementById("login").hidden), true, "logged in");

      // Spaced Mac initial tooltips
      assert.match(doc.getElementById("b-edit").title, /⌥ 1/);
      assert.match(doc.getElementById("b-compare").title, /⌥ 2/);
      assert.match(doc.getElementById("b-file").title, /⌃ ⌥ F/);
      assert.match(doc.getElementById("b-view").title, /⌃ ⌥ V/);
      assert.match(doc.getElementById("b-download").title, /⌘ S/);
      assert.match(doc.getElementById("b-redo").title, /⇧ ⌘ Z/);
      assert.match(doc.getElementById("b-camera").title, /⌘ K/);
      assert.match(doc.getElementById("b-read").title, /⌥ ⌘ R/);
      assert.match(doc.getElementById("b-send").title, /⌥ ⌘ W/);
      assert.match(doc.getElementById("b-settings").title, /⌘ ,/);
      assert.match(doc.getElementById("b-font-dec").title, /⌘ −/);
      assert.match(doc.getElementById("b-font-inc").title, /⌘ \+/);
      assert.match(doc.getElementById("b-swap").title, /⌘ U/);
      assert.match(doc.getElementById("b-save-all-cmp").title, /⌥ ⌘ S/);
      assert.match(doc.getElementById("b-cmp-menu").title, /⌃ ⌥ C/);
      assert.match(doc.getElementById("b-menu-base").title, /⌃ ⌥ E/);
      assert.match(doc.getElementById("b-menu-a").title, /⌃ ⌥ A/);
      assert.match(doc.getElementById("b-menu-b").title, /⌃ ⌥ B/);
      assert.deepEqual(
        vm.runInContext("JSON.stringify(cmpShortcutLabels())", context),
        JSON.stringify({ left: "⌥ ←", right: "⌥ →", prev: "⇧ F3 or ⌥ ↑", next: "F3 or ⌥ ↓" }),
      );

      // Welcome F6 / Shift+F6 / F10
      assert.equal(await waitCond(() => !!doc.querySelector(".welcome button.card")), true, "welcome cards rendered");
      const welcomeCard = doc.querySelector(".welcome button.card");
      welcomeCard.focus();
      keyOn(welcomeCard, "F6");
      assert.equal(doc.getElementById("bar1").contains(doc.activeElement), true, "F6 on Welcome moves into #bar1");
      keyOn(doc.activeElement, "F6", { shiftKey: true });
      assert.equal(doc.activeElement, welcomeCard, "Shift+F6 on Welcome returns to card");
      keyOn(welcomeCard, "F10");
      assert.equal(doc.getElementById("bar1").contains(doc.activeElement), true, "F10 enters #bar1");
      keyOn(doc.activeElement, "F10");
      assert.equal(doc.activeElement, welcomeCard, "F10 inside #top returns to workspace");

      // Open bundled sample (ILCE-1M2 preferred)
      const samples = vm.runInContext("state.samples || []", context);
      const sample = samples.find((s) => /ILCE-1M2/.test(s.model)) || samples[0];
      assert.ok(sample, "expected at least one sample");
      await vm.runInContext(`act("sample", { model: ${JSON.stringify(sample.model)}, firmware: ${JSON.stringify(sample.firmware)}, discard: true })`, context);
      assert.equal(await waitCond(() => doc.getElementById("content").children.length > 0 && !doc.getElementById("app").classList.contains("nofile")), true, "sample opened");

      // Render-loop tooltips keep shortcut hints
      assert.match(doc.getElementById("b-edit").title, /⌥ 1/);
      assert.match(doc.getElementById("b-read").title, /⌥ ⌘ R/);
      assert.match(doc.getElementById("b-send").title, /⌥ ⌘ W/);
      assert.match(doc.getElementById("b-camera").title, /⌘ K/);

      // Switch to Win/Linux formatting check
      assert.equal(vm.runInContext(`(onMac = false, fmtKey("⌥ ⌘ S", "Ctrl+Alt+S"))`, context), "Ctrl+Alt+S");
      assert.deepEqual(
        vm.runInContext("JSON.stringify(cmpShortcutLabels())", context),
        JSON.stringify({ left: "Alt+←", right: "Alt+→", prev: "Shift+F3 or Alt+↑", next: "F3 or Alt+↓" }),
      );
      vm.runInContext("onMac = true", context);

      // Settings > Keyboard shortcuts renders 2-column table with Close file note
      vm.runInContext("openSettings(0)", context);
      const scTable = doc.querySelector("#settings table.shortcut-tbl");
      assert.ok(scTable, "Settings > Keyboard shortcuts must render 2-column table");
      assert.equal(scTable.querySelectorAll("thead th").length, 2, "shortcut table must have 2 columns");
      assert.match(scTable.textContent, /File ⏷ → Close file/);
      assert.match(scTable.textContent, /⌘ W/);
      assert.match(scTable.textContent, /⌥ ⌘ R/);
      assert.match(scTable.textContent, /⌥ ⌘ W/);
      assert.match(scTable.textContent, /⌘ K/);
      vm.runInContext("closeWindow('settings')", context);

      // Menu -> window -> Escape returns focus to trigger (#b-file -> Backups… -> Esc -> #b-file)
      const bFile = doc.getElementById("b-file");
      bFile.focus();
      keyOn(bFile, "ƒ", { ctrlKey: true, altKey: true, code: "KeyF" });
      assert.ok(doc.querySelector(".cmp-menu"), "Ctrl+Opt+F opens File menu on Mac even when e.key is 'ƒ'");
      assert.ok(doc.querySelector(".cmp-menu .menu-key"), "File menu renders right-aligned .menu-key hints");
      const backupsItem = [...doc.querySelectorAll(".cmp-menu button")].find((b) => /Backups/.test(b.textContent));
      assert.ok(backupsItem, "File menu has Backups… item");
      backupsItem.click();
      assert.equal(doc.getElementById("backups").hidden, false, "Backups window opened");
      keyOn(doc.activeElement, "Escape");
      assert.equal(doc.getElementById("backups").hidden, true, "Escape closes Backups");
      assert.equal(doc.activeElement, bFile, "Escape after menu->window returns focus to #b-file");

      // Ctrl+Opt+V opens View menu when no dialog is open, and Escape closes cmpMenuBox BEFORE closing background non-modal window (#settings)
      keyOn(doc.body, "√", { ctrlKey: true, altKey: true, code: "KeyV" });
      assert.ok(doc.querySelector(".cmp-menu"), "Ctrl+Opt+V opens View menu when e.key is '√'");
      keyOn(doc.activeElement, "Escape");
      assert.equal(doc.querySelector(".cmp-menu"), null, "Escape closes View menu");
      vm.runInContext("openWindow('settings')", context);
      assert.equal(doc.getElementById("settings").hidden, false);
      doc.getElementById("b-view").click();
      assert.ok(doc.querySelector(".cmp-menu"), "Clicking View opens menu over non-modal Settings");
      keyOn(doc.activeElement, "Escape");
      assert.equal(doc.querySelector(".cmp-menu"), null, "First Escape closes View menu");
      assert.equal(doc.getElementById("settings").hidden, false, "Background Settings stays open on first Escape");
      keyOn(doc.activeElement, "Escape");
      assert.equal(doc.getElementById("settings").hidden, true, "Second Escape closes Settings");

      // Cmd/Ctrl+K toggles Camera Setup (#connect)
      keyOn(doc.body, "k", { metaKey: true, code: "KeyK" });
      assert.equal(doc.getElementById("connect").hidden, false, "Cmd+K opens Connect");
      keyOn(doc.activeElement, "k", { metaKey: true, code: "KeyK" });
      assert.equal(doc.getElementById("connect").hidden, true, "Cmd+K closes Connect");

      // Alt+1 / Alt+2 mode switching & #b-compare/#b-edit focus stability
      const bCmp = doc.getElementById("b-compare");
      bCmp.focus();
      keyOn(bCmp, " ", { code: "Space" });
      bCmp.dispatchEvent({ type: "keyup", key: " ", code: "Space" });
      assert.equal(vm.runInContext("view.mode", context), "compare");
      assert.notEqual(doc.activeElement, doc.body, "Space on #b-compare keeps focus off body");

      // Compare menu mnemonics (Ctrl+Opt+C / A / B on Mac, Alt+V on Win)
      keyOn(doc.body, "ç", { ctrlKey: true, altKey: true, code: "KeyC" });
      assert.ok(doc.querySelector(".cmp-menu"), "Ctrl+Opt+C opens Compare menu");
      keyOn(doc.activeElement, "Escape");
      keyOn(doc.body, "å", { ctrlKey: true, altKey: true, code: "KeyA" });
      assert.ok(doc.querySelector(".cmp-menu"), "Ctrl+Opt+A opens File A menu");
      keyOn(doc.activeElement, "Escape");
      vm.runInContext("onMac = false", context);
      keyOn(doc.body, "v", { altKey: true, code: "KeyV" });
      assert.ok(doc.querySelector(".cmp-menu"), "Alt+V opens View menu on Win/Linux in Compare mode");
      keyOn(doc.activeElement, "Escape");
      vm.runInContext("onMac = true", context);

      // Compare setup Clear focus fallback -> first Presets: chip, and cmpSetupRows includes [role="button"][tabindex="0"]
      assert.equal(await waitCond(() => !!doc.querySelector('.cmp-presets button[data-ctl="cmp-clear"]')), true, "Compare presets bar rendered");
      const modeGrp = doc.querySelector('.cmp-pick-mode[role="button"][tabindex="0"]');
      if (modeGrp) {
        const setupCtls = vm.runInContext("cmpSetupRows($('central')).flatMap((r) => r.ctls)", context);
        assert.equal(setupCtls.includes(modeGrp), true, "cmpSetupRows includes mode-group [role=button][tabindex=0]");
      }
      const saveOpenBtn = doc.querySelector('.cmp-save-open');
      if (saveOpenBtn && !saveOpenBtn.disabled) {
        saveOpenBtn.click();
        assert.ok(doc.querySelector(".cmp-save-in"), "Save preset form opened");
        keyOn(doc.querySelector(".cmp-save-in"), "Escape");
        assert.ok(doc.activeElement && doc.activeElement.classList.contains("cmp-save-open"), "Escape in Save preset form returns to .cmp-save-open");
      }
      const clearCmpBtn = doc.querySelector('[data-ctl="cmp-clear"]');
      if (clearCmpBtn && !clearCmpBtn.disabled) {
        clearCmpBtn.focus();
        clearCmpBtn.click();
        await waitCond(() => {
          const cb = doc.querySelector('[data-ctl="cmp-clear"]');
          return !cb || cb.disabled;
        });
        assert.notEqual(doc.activeElement, doc.body, "Clear disabling keeps focus off body");
        assert.ok(doc.activeElement && doc.activeElement.closest(".cmp-presets"), "Clear fallback focuses Presets chip");
      }

      // Switch back to Edit via Alt+1 (e.code === "Digit1", e.key === "¡")
      keyOn(doc.body, "¡", { altKey: true, code: "Digit1" });
      assert.equal(vm.runInContext("view.mode", context), "edit", "Alt+1 switches back to Edit");

      const byCtlPrefix = (rootSel, pfx) => {
        const r = doc.querySelector(rootSel) || doc;
        return [...r.querySelectorAll("[data-ctl]")].filter((n) => (n.getAttribute("data-ctl") || "").startsWith(pfx));
      };

      // #targets (Editing:) focus stability
      const tgtBtns = byCtlPrefix("#targets", "target:").filter((n) => n.tagName === "BUTTON");
      assert.ok(tgtBtns.length >= 1, "#targets buttons have stable data-ctl");
      if (tgtBtns.length >= 2) {
        tgtBtns[1].focus();
        const ctl = tgtBtns[1].getAttribute("data-ctl");
        tgtBtns[1].click();
        await sleep(50);
        assert.equal(doc.activeElement && doc.activeElement.getAttribute("data-ctl"), ctl, "target click preserves focus");
        tgtBtns[0].click();
        await sleep(50);
      }

      // #b-clear -> #search focus preservation
      const searchEl = doc.getElementById("search");
      const clearBtn = doc.getElementById("b-clear");
      searchEl.value = "iso";
      clearBtn.hidden = false;
      clearBtn.focus();
      clearBtn.click();
      assert.equal(clearBtn.hidden, true);
      assert.equal(doc.activeElement, searchEl, "#b-clear moves focus to #search before hiding");

      // .rail-collapse / .rail-pin focus preservation
      vm.runInContext("webSetRailMode('open')", context);
      const railCollapse = doc.querySelector("#side .rail-collapse");
      assert.ok(railCollapse, "rail-collapse rendered");
      railCollapse.focus();
      railCollapse.click();
      assert.notEqual(doc.activeElement, doc.body, ".rail-collapse keeps focus off body");
      assert.ok(doc.getElementById("side").contains(doc.activeElement), ".rail-collapse keeps focus in #side header");
      const railNow = doc.querySelector("#side .rail-collapse");
      if (railNow) railNow.click();

      // Hover flyout on #side does NOT steal focus from #central
      vm.runInContext("webSetRailMode('auto')", context);
      const centralEl = doc.getElementById("central");
      centralEl.focus();
      vm.runInContext("setWebPaneFocus('central')", context);
      doc.getElementById("side").dispatchEvent({ type: "mouseenter" });
      await sleep(260);
      assert.equal(doc.getElementById("app").classList.contains("rail-flyout-open"), true, "hover opens #side flyout visually");
      assert.equal(doc.activeElement, centralEl, "hover flyout on #side must not steal focus from #central");
      assert.equal(vm.runInContext("webPaneFocus", context), "central", "hover flyout on #side must not steal webPaneFocus");
      doc.getElementById("side").dispatchEvent({ type: "mouseleave" });
      await sleep(300);
      vm.runInContext("webSetRailMode('open')", context);

      // Memories bank/slot toggles keep focus off body (triggers full redraw via drawContent)
      const memTabBtn = doc.querySelector('#side .mi button[data-ctl="page:memories"]');
      if (memTabBtn) {
        memTabBtn.click();
        assert.equal(await waitCond(() => byCtlPrefix("#content", "mem-bank:").length > 0 || byCtlPrefix("#content", "mem-slot:").length > 0), true, "Memories rendered");
        const slotEls = byCtlPrefix("#content", "mem-slot:");
        const slotToClick = slotEls.find((s) => s.getAttribute("aria-pressed") !== "true") || slotEls[0];
        if (slotToClick) {
          const sCtl = slotToClick.getAttribute("data-ctl");
          slotToClick.focus();
          slotToClick.click();
          await sleep(150);
          assert.notEqual(doc.activeElement, doc.body, "Memories slot toggle keeps focus off body");
          assert.equal(doc.activeElement && doc.activeElement.getAttribute("data-ctl"), sCtl, "Memories slot toggle preserves data-ctl focus");
        }
        const bankBtns = byCtlPrefix("#content", "mem-bank:");
        const bankToClick = bankBtns.find((b) => !b.classList.contains("on")) || bankBtns[1];
        if (bankToClick) {
          const bCtl = bankToClick.getAttribute("data-ctl");
          bankToClick.focus();
          bankToClick.click();
          await sleep(150);
          assert.notEqual(doc.activeElement, doc.body, "Memories bank toggle keeps focus off body");
          assert.equal(doc.activeElement && doc.activeElement.getAttribute("data-ctl"), bCtl, "Memories bank toggle preserves data-ctl focus");
        }
      }

      // Detail controls preserve focus across drawDetailPane re-renders
      vm.runInContext(`(() => {
        const det = $("detail");
        det.hidden = false;
        $("app").classList.add("has-detail");
        const r = { key: "k_rng", name: "Gain", kind: "range", value: 2, lo: 0, hi: 3, step: 1, label: "2", editable: true, changed: false };
        drawDetailPane(r);
        const inc = det.querySelector('[data-ctl="detail-inc"]');
        inc.focus();
        drawDetailPane({ ...r, value: 3, label: "3", changed: true });
      })()`, context);
      assert.notEqual(doc.activeElement, doc.body, "Detail + hitting hi keeps focus off body");
      assert.equal(doc.activeElement && doc.activeElement.getAttribute("data-ctl"), "value", "Detail + disabled falls back to value input");
      vm.runInContext(`(() => {
        const det = $("detail");
        const r = { key: "k_rng", name: "Gain", kind: "range", value: 2, lo: 0, hi: 3, step: 1, label: "2", editable: true, changed: true };
        drawDetailPane(r);
        det.querySelector('[data-ctl="detail-revert"]').focus();
        drawDetailPane({ ...r, value: 1, label: "1", changed: false });
      })()`, context);
      assert.equal(doc.activeElement && doc.activeElement.getAttribute("data-ctl"), "value", "Detail Revert disappearing falls back to value input");
      vm.runInContext(`(() => {
        const det = $("detail");
        det.querySelector('[data-ctl="guide-brief"]').focus();
        drawDetailPane({ key: "k_rng", name: "Gain", kind: "range", value: 1, lo: 0, hi: 3, step: 1, label: "1", editable: true, changed: false });
      })()`, context);
      assert.equal(doc.activeElement && doc.activeElement.getAttribute("data-ctl"), "guide-brief", "Detail guide tab preserves focus across redraw");

      // Stationary pointer .cell-pop suppression on keydown until real pointermove
      const popSpan = doc.createElement("span");
      popSpan.setAttribute("data-full", "Very long value text that overflows");
      popSpan.textContent = "Very long…";
      doc.body.append(popSpan);
      doc.dispatchEvent({ type: "keydown", key: "ArrowDown" });
      doc.dispatchEvent({ type: "mouseover", target: popSpan });
      assert.equal(doc.querySelector(".cell-pop"), null, "keydown suppresses stationary-pointer .cell-pop");
      doc.dispatchEvent({ type: "pointermove", clientX: 40, clientY: 50 });
      doc.dispatchEvent({ type: "mouseover", target: popSpan });
      assert.ok(doc.querySelector(".cell-pop"), "real pointermove re-enables .cell-pop");
      doc.dispatchEvent({ type: "scroll" });
      assert.equal(doc.querySelector(".cell-pop"), null, "scroll hides .cell-pop");

      // Alt+Cmd+R / Alt+Cmd+W trigger #b-read / #b-send (check via greyed-out toast/hook)
      let hitRead = 0, hitSend = 0;
      doc.getElementById("b-read").addEventListener("click", () => { hitRead += 1; });
      doc.getElementById("b-send").addEventListener("click", () => { hitSend += 1; });
      vm.runInContext(`greyOut($("b-read"), "test-read-block"); greyOut($("b-send"), "test-send-block");`, context);
      keyOn(doc.body, "®", { metaKey: true, altKey: true, code: "KeyR" });
      keyOn(doc.body, "∑", { metaKey: true, altKey: true, code: "KeyW" });
      assert.equal(hitRead, 1, "Alt+Cmd+R triggers #b-read even when e.key is '®'");
      assert.equal(hitSend, 1, "Alt+Cmd+W triggers #b-send even when e.key is '∑'");

      // Pinned compact deduplicated detail header + Brief default + .help-fold collapse/restore
      vm.runInContext(`(() => {
        state.prefs.ai_help_mode = "";
        const det = $("detail");
        det.hidden = false;
        const r = { key: "k_dedup", name: "Creative Look", kind: "choice", value: 1, label: "ST", options: [[1, "ST", true, ""], [2, "PT", true, ""]], help: "Camera summary.", help_from_file: true, ai_brief: "AI dup summary.", guide: "Extended tip.", affects: "JPEG/HEIF & Movie", modes: "still image, movie, S&Q", stored: "sets", editable: true, changed: false };
        drawDetailPane(r);
      })()`, context);
      const pinHead = doc.querySelector("#detail .d-pinned-head");
      const scrollBody = doc.querySelector("#detail .d-scroll-body");
      assert.ok(pinHead && scrollBody, "Detail pane splits into .d-pinned-head and .d-scroll-body");
      assert.ok(pinHead.textContent.includes("Camera summary."), "Camera help shown in pinned head");
      assert.ok(!pinHead.textContent.includes("AI dup summary."), "AI brief must not duplicate Camera help");
      assert.ok(!pinHead.textContent.includes("Extended tip."), "Default Brief mode hides extended tip");
      assert.equal(pinHead.querySelector(".d-cur"), null, "Unedited interactive setting omits redundant Current: bar");
      assert.ok(scrollBody.querySelector("ul.dopts"), "Options render inside .d-scroll-body");
      const foldBtn = pinHead.querySelector(".help-fold");
      assert.ok(foldBtn && foldBtn.getAttribute("tabindex") === "-1", ".help-fold stays out of Tab order");
      foldBtn.click();
      await sleep(100);
      assert.equal(vm.runInContext(`aiHelpMode()`, context), "off", ".help-fold collapses guide to off");
      doc.querySelector("#detail .help-fold").click();
      await sleep(100);
      assert.equal(vm.runInContext(`aiHelpMode()`, context), "brief", ".help-fold restores previous expanded mode");

      // Custom panel inline option picker keeps title/guide pinned at top of #detail (never duplicated in middle)
      vm.runInContext(`(() => {
        const det = $("detail");
        det.hidden = false;
        const slotRow = { key: "k_ck_ael", name: "AEL Button", full_name: "Custom Key (Still): AEL Button", kind: "choice", value: 1, label: "AF-On", options: [[1, "AF-On", true, ""], [2, "AEL hold", true, ""]], help: "Assigns the AEL button.", help_from_file: true, affects: "Controls & Dials", editable: true, changed: false };
        knownRowsByKey.set(slotRow.key, slotRow);
        const btn = el("button", { type: "button", class: "slot-btn", "data-key": slotRow.key, onclick: (e) => openRowChoiceOrPicker(slotRow, e.currentTarget) }, "AEL Button");
        btn._row = slotRow;
        drawCustomPanelDetailPane({ tab: "Setup", group: "Operation Customize", label: "Custom Key/Dial Set.", guide: null, summary: null, changed: false, nodes: [btn] });
      })()`, context);
      const cpSlotBtn = doc.querySelector('#detail .d-custom-panel [data-key="k_ck_ael"]');
      assert.ok(cpSlotBtn, "Custom panel renders slot button");
      cpSlotBtn.click();
      const cpPinHead = doc.querySelector("#detail .d-pinned-head");
      const cpInline = doc.querySelector("#detail .d-inline-picker");
      assert.ok(cpPinHead && cpInline, "Inline picker opens below custom panel while keeping .d-pinned-head on top");
      assert.deepEqual([...doc.querySelector("#detail").children].map((n) => n.className), ["d-pinned-head", "d-scroll-body"], "#detail orders pinned head above scroll body");
      assert.deepEqual([...doc.querySelector("#detail .d-scroll-body").children].map((n) => n.className), ["d-sec d-custom-panel", "d-sec d-inline-picker"], "Inline picker renders strictly below .d-custom-panel at bottom");
      assert.ok(cpPinHead.textContent.includes("Custom Key (Still): AEL Button"), "Top pinned head updates to clicked option title");
      assert.ok(cpPinHead.textContent.includes("Assigns the AEL button."), "Top pinned head shows clicked option guide");
      assert.equal(cpInline.querySelector(".ai-guide"), null, "Inline picker must not render duplicate AI guide in the middle");
      assert.equal(cpInline.querySelector(".help-tabs"), null, "Inline picker must not render duplicate Guide tabs in the middle");
      assert.ok(!cpInline.textContent.includes("Current:"), "Inline picker omits redundant unedited Current: bar");
      cpInline.querySelector('button[aria-label="Close options"]').click();
      assert.ok(doc.querySelector("#detail .d-pinned-head").textContent.includes("Custom Key/Dial Set."), "Closing options restores panel title in top pinned head");

      // Memories M1 -> M2 -> M3 keyboard arrow navigation, Compare-style individual slot selection, & Space selection stability
      const waitMem = async (pred, limitMs = 2500) => {
        const deadline = Date.now() + limitMs;
        while (Date.now() < deadline) {
          if (pred()) return;
          await sleep(30);
        }
      };
      vm.runInContext(`(() => { view.mode = "edit"; view.page = "memories"; memView.bank = "dial"; memView.slots = null; memView.selected = null; redraw(); })()`, context);
      await waitMem(() => doc.querySelector('#central .mem-banks [data-ctl="mem-col:dial:3"]')?.getAttribute("aria-pressed") === "true");
      assert.equal(doc.querySelector("#central .mem-cols-bar"), null, "Temporary Columns: bar must not be rendered");
      const pickGrps = [...doc.querySelectorAll("#central .mem-banks .cmp-pick-grp")];
      assert.ok(pickGrps.length >= 1, "Shooting Mode renders Compare-style .cmp-pick-grp groups");
      const dialCol0 = doc.querySelector('#central .mem-banks [data-ctl="mem-col:dial:0"]');
      const dialCol3 = doc.querySelector('#central .mem-banks [data-ctl="mem-col:dial:3"]');
      const dialBankBtn = doc.querySelector('#central .mem-banks [data-ctl="mem-bank:dial"]');
      if (dialCol0 && dialCol3 && dialBankBtn) {
        dialCol3.click();
        await waitMem(() => doc.querySelector('#central .mem-banks [data-ctl="mem-col:dial:3"]')?.getAttribute("aria-pressed") === "false");
        doc.querySelector('#central .mem-banks [data-ctl="mem-col:dial:0"]').click();
        await waitMem(() => doc.querySelector('#central .mem-banks [data-ctl="mem-col:dial:0"]')?.getAttribute("aria-pressed") === "false");
        assert.deepEqual(Array.from(vm.runInContext(`memView.slots`, context)), [1, 2], "Toggling 3 and Live off leaves slots 1 and 2 selected individually");
        doc.querySelector('#central .mem-banks [data-ctl="mem-bank:dial"]').click();
        await waitMem(() => doc.querySelector('#central .mem-banks [data-ctl="mem-bank:dial"]')?.getAttribute("aria-pressed") === "true");
        assert.equal(vm.runInContext(`memView.slots`, context), null, "Clicking Stills: re-selects all Live, 1, 2, 3 columns");
      }
      const memBanks = [...doc.querySelectorAll("#central .mem-banks button")];
      const memCards = [...doc.querySelectorAll("#central .mem-summary .mem-card.slot")];
      if (memBanks.length >= 2 && memCards.length >= 3) {
        memBanks[0].focus();
        keyOn(memBanks[0], "ArrowRight");
        assert.equal(doc.activeElement, memBanks[1], "ArrowRight moves across Memories Shooting Mode buttons");
        keyOn(memBanks[1], "ArrowLeft");
        assert.equal(doc.activeElement, memBanks[0], "ArrowLeft moves back to Stills button");
        keyOn(memBanks[0], "ArrowDown");
        assert.equal(doc.activeElement, memCards[0], "ArrowDown moves from Shooting Mode bar to M1 card");
        keyOn(memCards[0], "ArrowRight");
        assert.equal(doc.activeElement, memCards[1], "ArrowRight moves from M1 card to M2 card");
        const m2Ctl = memCards[1].getAttribute("data-ctl");
        keyOn(memCards[1], " ");
        await sleep(180);
        assert.equal(doc.activeElement && doc.activeElement.getAttribute("data-ctl"), m2Ctl, "Space on M2 card keeps focus anchored on M2");
        const curM2 = doc.querySelector(`#central .mem-summary .mem-card.slot[data-ctl="${m2Ctl}"]`);
        keyOn(curM2, "ArrowRight");
        const m3Ctl = doc.activeElement && doc.activeElement.getAttribute("data-ctl");
        assert.equal(m3Ctl, memCards[2].getAttribute("data-ctl"), "ArrowRight moves from M2 card to M3 card");
      }
    } finally {
      vmEnv.cleanupTimers();
    }
  } finally {
    await srv.stop();
  }
});

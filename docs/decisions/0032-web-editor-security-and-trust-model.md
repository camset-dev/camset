# 32. Web Editor security and trust model

- **Date:** 2026-12-25
- **Status:** accepted
- **Area:** Product, UI & Security
- **Rule:** The Web Editor binds loopback by default, requires an ephemeral in-memory access code, checks Host/Origin, and guards credentials and FTP off-loopback.

## Context

Camset Editor serves a browser-based companion UI (`editor/src/web/server.rs`) so owners can inspect and edit settings from a phone, tablet, or second machine on the same network, or run headless (`camset_editor --headless`). Because the web server can mutate open `.DAT` files, trigger camera link operations, accept Sony SDK `.zip` uploads, and manage `FTPSET.DAT` / live FTP profiles, it needs clear, fail-closed security defaults that never expose credentials or settings accidentally on untrusted networks.

## Decision

The Web Editor enforces these security boundaries by default across desktop-hosted and headless modes (`editor/src/main.rs`, `editor/src/web/server.rs`, `editor/src/web/tls.rs`):

1. **Loopback by default:** Both `--web` and `--headless` listen on `127.0.0.1` unless the owner explicitly chooses LAN exposure (`--web-bind all` / `0.0.0.0` or the desktop Settings toggle).
2. **Ephemeral access code and bounded sessions:** Each server start generates a fresh random access code in memory (never written to disk). Wrong access codes are rate-limited per client address (`MAX_WRONG = 10` per `60 s` window, bounded by `MAX_COUNTED = 4096` tracked addresses). Authenticated sessions use `HttpOnly` cookies with a 12-hour idle expiry (`SESSION_IDLE`) and at most `MAX_SESSIONS = 64` concurrent sessions; clicking **New code**, **Sign out**, or turning the web server off revokes sessions immediately.
3. **Strict `Host` and `Origin` checks:** Requests pass `Host` and `Origin` validation to block DNS rebinding and cross-site request forgery against local or LAN listeners.
4. **Optional HTTPS (TLS):** `--web-tls` serves HTTPS using an automatically generated local self-signed ECDSA P-256 certificate in the editor's private config folder, or `--web-tls-cert <PEM>` + `--web-tls-key <PEM>` loads a custom certificate chain and private key. Plain HTTP requests arriving on a TLS port redirect permanently to HTTPS.
5. **Credential protection and transport gating:** Camera login updates (`network.json`, mode `0600` on macOS/Linux) are write-only from the Web UI and never read back or echoed to browsers. Encrypted FTP (`FTPSET.DAT` and live camera FTP) and camera login updates are allowed on loopback and over HTTPS, and blocked over plain non-loopback HTTP unless the owner explicitly passes `--web-allow-ftp` (or enables the Settings opt-in) on a trusted LAN.
6. **Bounded resources:** Request heads (`32 KiB`), JSON/file bodies (`4 MiB`), Sony SDK `.zip` uploads (`256 MiB`, streamed to an RAII `TempUpload` removed automatically on drop), concurrent connections (`64` total, `8` per IP), and read/reply deadlines are strictly capped.

## Consequences

- Running `--web` or `--headless` safely on a laptop never exposes the editor on the LAN or persists static passwords.
- Owners who want phone or tablet access over LAN either enable HTTPS (`--web-tls`) or explicitly accept plain HTTP risk on a trusted network (`--web-allow-ftp` only when FTP or login writes are needed).
- Host-only OS actions (opening local folders, proof viewer HTML, or licences page) remain restricted to the desktop window.

# Expert mode and the web page

Use **Expert mode** for low-level overrides and mapping diagnostics, or enable the **Web page** to view and edit settings from a phone or tablet on your local network.

## Expert mode

Enable **Expert mode** in **Settings > Editing & Compare** for mapping work, diagnostics, or low-level inspection. Use **All off** or **Defaults** to configure the 13 granular toggles across three groups:

| Group | Options |
| --- | --- |
| **Layout & data** | **Separate shooting-mode copies** (show and edit each mode's copy independently) · **Show every memory set in Editing and Compare** · **Show settings not on the camera's menu (off-menu & internal records)** · **Show Unmapped records and Record map pages** · **Menu state when opening a file** (`Remember last state`, `Always expanded`, or `Always collapsed`, with per-camera overrides for previously connected bodies) |
| **Mapping & diagnostics** | **Show mapping notes, record addresses, Open with…, and diagnostic logs** · **Show each setting's record number beside its name** · **Show whether each setting was proved on the camera** · **Skip camera connection popups (show live status in the bottom bar instead)** |
| **Editing overrides** *(use with care)* | **Unlock view-only, unproved, and protected settings for editing** · **Offer values not checked on the camera yet** · **Allow changing the stored number of the settings without a name yet** · **Skip pre-write camera read and change check** (opens instant confirmation; no automatic backup) · **Skip post-write read-back verification after the camera restarts** |

Outside Expert mode, you can toggle **Show raw values (number stored beside each value's name)** directly in **Settings > Appearance**, in the **View ⏷** menu, or in the Compare toolbar. Use **View ⏷** on the top bar for one-shot **Expand all in view**, **Collapse all in view**, **Expand entire file (all tabs)**, **Collapse entire file (all tabs)**, **Layout** switching, **`Photographer guide: Brief / Detailed / Off`**, **Show raw values**, **Show hidden settings**, **Unlock unverified settings**, and **Expert mode**.

!!! warning "Risk of unverified or unmapped edits"
    Settings without camera proofs—and especially **unmapped records**, which no camera menu row has explained—are edited at your own risk. The camera may reject the whole file, silently change values, or enter a restart loop ([If the camera restarts over and over](backups-and-recovery.md#if-the-camera-restarts-over-and-over)).

## Web page for phones and tablets

Enable **Settings > Camera support & web page > Web page for a phone or tablet** to serve a browser interface backed by the open desktop session. On desktop viewports it shares full 4-pane parity with the Desktop Editor (**Tabs | Groups | Items | Detail**, independent collapsible left rails with inline push and hover-to-expand, 2 px active-pane top focus bars, full keyboard arrow navigation, camera-exact **Main1** / **Main2** 4-column tile grids with double-wide tiles, and photographer-friendly detail inspectors), collapsing into a single-column flow on mobile viewports (`<= 760 px`; [decision 28](../decisions/0028-editor-compare-and-proof-viewer-share-one-menu-layout.md)). Edits appear immediately in both windows.

- Open the printed URL from a phone, tablet, or computer and enter the one-time **access code**.
- Toggle **Use HTTPS (TLS)** (automatic self-signed certificate or custom PEM chain & key) and click **↻ Restart web page** to apply port, network, or HTTPS changes while running.
- **Headless / CLI mode:** Launch `camset_editor --headless` (with optional `--web-local`, `--web-bind <ADDR>`, `--web-port <PORT>`, `--web-tls`, `--web-tls-cert <PEM>` + `--web-tls-key <PEM>`, and `--web-allow-ftp`, or `--web` to start the web server alongside the desktop window) to serve only the web page without opening a desktop window, printing the URL and one-time access code (stop with `Ctrl-C`). Both `--web` and `--headless` default to `127.0.0.1` (`--web-bind all` or `--web-bind 0.0.0.0` exposes on LAN).
- Each start generates a fresh in-memory code (never written to disk). Idle browser sessions expire after 12 hours, or immediately when you click **New code**, **Sign out**, or turn the web page off.

**Web UI controls and transport rules:**

| Scope | Controls |
| --- | --- |
| **Browser-local appearance** (kept per browser/device) | Theme, font (`Inter`, `System UI`, `Ubuntu`, `Hack`), text size (`85%–160%`), row spacing, and the **Keyboard shortcuts** reference card in **Settings > Appearance**. The desktop window keeps its own theme, font, zoom, and spacing. |
| **Shared editor & session controls** (any authenticated Web UI session) | Multi-camera **Explore a sample** picker, Draft/near-firmware unlock popups (**Edit draft anyway…** / **Edit anyway…**), menu, Compare, and **Expert mode** toggles (including the **Expert mode** master switch, **Separate shooting-mode copies**, **Mapping notes & diagnostic logs**, **Unlock unverified settings** (`Unlock view-only, unproved, and protected settings for editing`), **Offer unchecked values**, **Allow raw numeric edits**, **Show every memory set**, **Show internal/derived/split settings**, and **Show Unmapped & Record map pages**), custom `.json` definition upload (**Add definition…**), Sony Camera Remote SDK `.zip` upload and local `camset_probe` build (**Set up from Sony SDK…**), arbitrary camera IP entry, **Forget** known camera, backup/reopen preferences, **Reset display & layout defaults…**, **Reset all preferences…**, and web server configuration (port, `localhost` vs LAN, **Use HTTPS (TLS)** with automatic self-signed or custom PEM paths, **Regenerate self-signed certificate**, **New code**, **↻ Restart web page**, and **Allow FTP settings over plain HTTP**). |
| **Transport-gated secret controls** (`FTPSET.DAT` / live FTP & write-only camera login `network.json`) | Enabled automatically on `localhost` and over **HTTPS (TLS)**; blocked over plain LAN HTTP unless **Allow FTP settings over plain HTTP** (`--web-allow-ftp`) is turned on. Camera login updates from the Web UI are write-only (saved mode `0600` to `network.json` and never read back or echoed to the browser). |
| **Host desktop-only OS actions** | Opening local OS folders or standalone files on the host computer (**Open backups folder**, **Open proof viewer** when **Expert mode** is enabled and local mapping runs exist, and **Third-party licences**). |

## Securing remote access

For the full Web Editor security and trust model, see [decision 32](../decisions/0032-web-editor-security-and-trust-model.md).

!!! tip "Built-in HTTPS (TLS)"
    Enable **Use HTTPS (TLS)** in **Settings > Camera support & web page** (or pass `--web-tls`) to encrypt the access code, settings, `FTPSET.DAT` / live FTP transfers, and write-only camera login (`network.json`) updates on the wire. Accidental plain `http://` browser requests to an HTTPS port are redirected to `https://` (`308 Permanent Redirect`).

- **Automatic self-signed certificate (`--web-tls`):** Generates and caches a local 395-day ECDSA P-256 certificate covering `localhost`, this computer's host name, and its LAN IP in the editor's private `config/tls` folder. Browsers will show a one-time self-signed warning unless you trust the certificate file (shown via **Show certificate file**). Click **Regenerate self-signed certificate** after changing host name or LAN IP.
- **Corporate CA, `mkcert`, or Tailscale (`--web-tls-cert <PEM> --web-tls-key <PEM>`):** Choose **Custom certificate & key (PEM)** to load an external PEM certificate chain (`fullchain.pem` / `cert.crt`, leaf first followed by any intermediate CAs) and matching unencrypted private key (PKCS#8, EC, or RSA).
- **Plain HTTP mode:** When HTTPS is off, traffic (including the access code and settings) travels unencrypted, so encrypted FTP settings and camera login updates stay disabled off `localhost` unless explicitly allowed on a trusted LAN via **Allow FTP settings over plain HTTP** or `--web-allow-ftp`.

On an untrusted network or across the internet:

1. Turn on **Use HTTPS (TLS)** or restrict the web server to **this computer only** (`localhost`) in **Settings > Camera support & web page**.
2. Connect over an SSH tunnel or VPN:

   ```sh
   ssh -L 8642:127.0.0.1:8642 that-computer
   ```

   Then open `http://localhost:8642` (or `https://localhost:8642` when TLS is enabled) in your browser (replace `8642` if you changed the port). Never forward the web page's port on a router. On first listen, macOS or Windows may prompt for incoming firewall permission.

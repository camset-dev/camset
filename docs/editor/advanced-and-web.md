# Expert mode and the web page

Use **Expert mode** for low-level overrides and mapping diagnostics, or enable the **Web page** to view and edit settings from a phone or tablet on your local network.

## Expert mode

Enable **Expert mode** in **Settings > Editing & Compare** for mapping work, diagnostics, or low-level inspection. Use **All off** or **Defaults** to configure the 11 granular toggles across three groups:

| Group | Options |
| --- | --- |
| **Layout & data** | **Separate shooting-mode copies** (show and edit each mode's copy independently) · **Show every memory set in Editing and Compare** · **Show internal, derived, and split settings** · **Show Unmapped records and Record map pages** |
| **Mapping & diagnostics** | **Show mapping notes, record addresses, Open with…, and diagnostic logs** · **Show each setting's record number beside its name** · **Show whether each setting was proved on the camera** · **Skip camera connection popups (show live status in the bottom bar instead)** |
| **Editing overrides** *(use with care)* | **Unlock view-only, unproved, and protected settings for editing** · **Offer values not checked on the camera yet** · **Allow changing the stored number of the settings without a name yet** |

Outside Expert mode, you can toggle **Show raw values (number stored beside each value's name)** directly in **Settings > Appearance** or in the Compare toolbar.

!!! warning "Risk of unverified or unmapped edits"
    Settings without camera proofs—and especially **unmapped records**, which no camera menu row has explained—are edited at your own risk. The camera may reject the whole file, silently change values, or enter a restart loop ([If the camera restarts over and over](backups-and-recovery.md#if-the-camera-restarts-over-and-over)).

## Web page for phones and tablets

Enable **Settings > Camera support & web page > Web page for a phone or tablet** to serve a browser interface backed by the open desktop session. Edits appear immediately in both windows.

- Open the printed URL from a phone, tablet, or computer and enter the one-time **access code**.
- Toggle **Use HTTPS (TLS)** (automatic self-signed certificate or custom PEM chain & key) and click **↻ Restart web page** to apply port, network, or HTTPS changes while running.
- **Headless / CLI mode:** Launch `camset_editor --headless` (with optional `--web-local`, `--web-bind <ADDR>`, `--web-port <PORT>`, `--web-tls`, `--web-tls-cert <PEM>` + `--web-tls-key <PEM>`, and `--web-allow-ftp`, or `--web` to start the web server alongside the desktop window) to serve only the web page without opening a desktop window, printing the URL and one-time access code (stop with `Ctrl-C`). Both `--web` and `--headless` default to `127.0.0.1` (`--web-bind all` or `--web-bind 0.0.0.0` exposes on LAN).
- Each start generates a fresh in-memory code (never written to disk). Idle browser sessions expire after 12 hours, or immediately when you click **New code**, **Sign out**, or turn the web page off.

**Desktop-only vs web-toggleable controls:**

| Scope | Controls |
| --- | --- |
| **Web UI Settings** (browser-local display & view preferences) | Multi-camera **Explore a sample** picker (Verified, Partly verified, & Draft), automatic Draft/near-firmware unlock popups (**Edit draft anyway…** / **Edit anyway…**), theme, font (`Inter`, `System UI`, `Ubuntu`, `Hack`), text zoom, row density, **Show record IDs**, **Show proof status**, **Show raw values**, **Skip camera connection popups**, **Flat list**, **Show rows the file does not hold** (`Camera only`), **Search every tab**, **Compare starts with only differences**, **Compare starts with second mode memories**, Expert view visibility toggles (**Show every memory set**, **Show internal/derived/split settings**, **Show Unmapped & Record map pages**), and **Reset display & layout defaults…**. |
| **Desktop app only** (marked *(set in the desktop app)* in Web UI) | **Expert mode** master switch, **Separate shooting-mode copies**, **Mapping notes & diagnostic logs**, **Unlock view-only/unproved edits**, **Offer unchecked values**, **Allow raw numeric edits**, camera credentials (`network.json`), custom definitions, new unvisited camera IPs, backup/reopen prefs, **Reset all preferences…**, web server port/bind settings, **Use HTTPS (TLS)** and certificate mode (**Automatic self-signed certificate** vs **Custom certificate & key (PEM)**, **↻ Restart web page**), and **Allow FTP settings over plain HTTP**. |

## Securing remote access

!!! tip "Built-in HTTPS (TLS)"
    Enable **Use HTTPS (TLS)** in **Settings > Camera support & web page** (or pass `--web-tls`) to encrypt the access code, settings, and `FTPSET.DAT` / live FTP transfers on the wire. Accidental plain `http://` browser requests to an HTTPS port are redirected to `https://` (`308 Permanent Redirect`). Camera network logins (`network.json`) always remain desktop-only.

- **Automatic self-signed certificate (`--web-tls`):** Generates and caches a local 395-day ECDSA P-256 certificate covering `localhost`, this computer's host name, and its LAN IP in the editor's private `config/tls` folder. Browsers will show a one-time self-signed warning unless you trust the certificate file (shown via **Show certificate file**). Click **Regenerate self-signed certificate** after changing host name or LAN IP.
- **Corporate CA, `mkcert`, or Tailscale (`--web-tls-cert <PEM> --web-tls-key <PEM>`):** Choose **Custom certificate & key (PEM)** to load an external PEM certificate chain (`fullchain.pem` / `cert.crt`, leaf first followed by any intermediate CAs) and matching unencrypted private key (PKCS#8, EC, or RSA).
- **Plain HTTP mode:** When HTTPS is off, traffic (including the access code and settings) travels unencrypted, so encrypted FTP settings stay disabled off-loopback unless explicitly allowed on a trusted LAN via the desktop checkbox or `--web-allow-ftp`.

On an untrusted network or across the internet:

1. Turn on **Use HTTPS (TLS)** or restrict the web server to **this computer only** (`localhost`) in **Settings > Camera support & web page**.
2. Connect over an SSH tunnel or VPN:

   ```sh
   ssh -L 8642:127.0.0.1:8642 that-computer
   ```

   Then open `http://localhost:8642` (or `https://localhost:8642` when TLS is enabled) in your browser (replace `8642` if you changed the port). Never forward the web page's port on a router. On first listen, macOS or Windows may prompt for incoming firewall permission.

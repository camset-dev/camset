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
- **Headless / CLI mode:** Launch `camset_editor --headless` (with optional `--web-local`, `--web-bind <ADDR>`, and `--web-port <PORT>`, or `--web` to start the web server alongside the desktop window) to serve only the web page without opening a desktop window, printing the URL and one-time access code (stop with `Ctrl-C`). Both `--web` and `--headless` default to `127.0.0.1` (`--web-bind all` or `--web-bind 0.0.0.0` exposes on LAN).
- Each start generates a fresh in-memory code (never written to disk). Idle browser sessions expire after 12 hours, or immediately when you click **New code**, **Sign out**, or turn the web page off.

**Desktop-only vs web-toggleable controls:**

| Scope | Controls |
| --- | --- |
| **Web UI Settings** (browser-local display & view preferences) | Multi-camera **Explore a sample** picker (Verified, Partly verified, & Draft), automatic Draft/near-firmware unlock popups (**Edit draft anyway…** / **Edit anyway…**), theme, font (`Inter`, `System UI`, `Ubuntu`, `Hack`), text zoom, row density, **Show record IDs**, **Show proof status**, **Show raw values**, **Skip camera connection popups**, **Flat list**, **Show rows the file does not hold** (`Camera only`), **Search every tab**, **Compare starts with only differences**, **Compare starts with second mode memories**, Expert view visibility toggles (**Show every memory set**, **Show internal/derived/split settings**, **Show Unmapped & Record map pages**), and **Reset display & layout defaults…**. |
| **Desktop app only** (marked *(set in the desktop app)* in Web UI) | **Expert mode** master switch, **Separate shooting-mode copies**, **Mapping notes & diagnostic logs**, **Unlock view-only/unproved edits**, **Offer unchecked values**, **Allow raw numeric edits**, camera credentials (`network.json`), custom definitions, new unvisited camera IPs, backup/reopen prefs, **Reset all preferences…**, and web server port/bind settings. |

## Securing remote access

!!! warning "Plain HTTP only"
    The built-in web server speaks plain HTTP—not HTTPS. Anyone on the same Wi-Fi network (such as a café or event network) can read the access code and settings in transit.

On an untrusted network or across the internet:

1. Restrict the web server to **this computer only** (`localhost`) in **Settings > Camera support & web page**.
2. Connect over an SSH tunnel or VPN:

   ```sh
   ssh -L 8642:127.0.0.1:8642 that-computer
   ```

   Then open `http://localhost:8642` in your browser (replace `8642` if you changed the port). Never forward the web page's port on a router. On first listen, macOS or Windows may prompt for incoming firewall permission.

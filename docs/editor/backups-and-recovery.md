# Backups, files, and recovery

## Automatic backups and crash recovery

- **Never overwrites originals:** **Save As…** always prompts for a new filename, and keeps an untouched copy of every file as first opened (and of any file overwritten via Save As).
- **Camera snapshots:** Every **Write…** stores both the pre-write camera download and the file sent. Open **File > 📂 Backups…** (or **Settings > Files**) to inspect, open, or compare any kept backup against the open file.
- **Unsaved-edit recovery:** Unsaved edits are journaled automatically. After a crash or forced quit, startup offers **Open the recovered edits** or **Discard**, and errors write a redacted `crash.log` without home paths or usernames.

## What the editor keeps on this computer

The editor uses no account, sends no telemetry or crash reports, and checks for no updates.

- **Editor config folder (`camset_editor`):**
  - **macOS / Linux:** `~/.config/camset_editor` (or `$XDG_CONFIG_HOME/camset_editor`, readable by your user only)
  - **Windows:** `%APPDATA%\camset_editor`
- **Camera link folder:** `~/.config/camset` on macOS/Linux (`%USERPROFILE%\.config\camset` on Windows)

Upgrading or uninstalling the app preserves both folders; delete them manually to clear all local state and credentials.

| What | Location | Contents |
| --- | --- | --- |
| **Preferences** | `camset_editor/prefs.json` | Theme, window layout, toggles, recent file paths, web port, and known cameras (names, model, serial, MAC, IP, last seen). |
| **Originals** | `camset_editor/originals/` | Untouched first-opened copies and pre-Save-As backups (contains everything stored in the `.DAT` file). |
| **Camera copies** | `camset_editor/camera/` | Pre-write, post-write, and read snapshots shown in **File > Backups…**. |
| **Camera link log** | `camset_editor/camera/probe.log` | `camset_probe` output including IP, serial, MAC, and fingerprint. |
| **Unsaved edits** | `camset_editor/recovery/` | Active recovery journal; removed automatically after save or clean close. |
| **Crash log** | `camset_editor/crash.log` | Timestamp, version, location, and message when the editor exits on an error. |
| **Web page uploads** | `camset_editor/camera/web/` | Latest 20 files uploaded from the web UI. |
| **Your definitions** | `camset_editor/definitions/` | Custom definitions added via **Add definition…**. |
| **Help text** | `camset_editor/help/` | Optional locally extracted help JSON used in place of built-in help text. |
| **Camera logins** | `~/.config/camset/network.json` | Camera usernames and passwords by MAC plus default pair, stored in **plain text** (`chmod 600` on macOS/Linux; profile ACL on Windows). |
| **Trusted cameras** | `~/.config/camset/known_cameras.json` | Pinned SSH host-key fingerprints by MAC and IP. |

## If the camera restarts over and over

On **2026-11-01**, a settings file modified outside the camera's menus rewrote Picture Profile parameters on an ILCE-1M2 in Movie mode and caused a boot loop whenever Movie mode started.

- **What stopped it:** Running **Initialize** on the camera by hand (`MENU > Setup > Reset/Save Settings > Setting Reset > Initialize`).
- **What Initialize clears:** All memories, all tested menu settings, Wired LAN / access authentication / FTP settings, and language/date/area settings (which `CAMSET*.DAT` files never store; see the [a1 II notes](../models/ILCE-1M2_fw4.00.md)). Re-enter those by hand after resetting.
- **Restore afterwards:** Load your untouched card backup (`Save/Load Settings > Load`).
<!-- maintainer: confirm whether Stills still started during the loop and whether the camera's own file loaded back after Initialize; neither is recorded in the repository -->

**↩ Put the camera back** cannot recover from a boot loop because the restarting camera cannot accept remote link connections.

## About and reporting a problem

Open **Settings > About** (or click the version at the right end of the status bar) to check your version, use **Copy details** (copies version, OS, and known camera models with no file paths, usernames, or IP addresses), or open the repository's **Report a problem** link. Screen readers (VoiceOver, Narrator, Orca) are wired through AccessKit.

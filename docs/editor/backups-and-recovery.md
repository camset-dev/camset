# Backups, files, and recovery

Camset keeps your original camera backup untouched, saves pre-write snapshots automatically, and never sends data online.

## Automatic backups and crash recovery

- **Originals stay untouched:** **Save As…** always creates a new file and saves an untouched copy of the file you opened.
- **Pre-write snapshots:** Before every **⬆ Write…**, Camset saves the camera's current file and the file being sent. Inspect or restore them in **File > 📂 Backups…** (or **Settings > Backups & start-up**).
- **Crash recovery:** Unsaved edits are saved automatically while you work. After an unexpected quit, startup offers **Open the recovered edits** or **Discard**. Errors write a redacted `crash.log` without paths or usernames.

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
| **Help text** | `camset_editor/help/` | Optional locally saved help text used in place of built-in help text. |
| **Camera logins** | `~/.config/camset/network.json` | Camera usernames and passwords by MAC plus default pair, stored in **plain text** restricted to your user account (mode `600` on macOS/Linux; profile ACL on Windows). |
| **Trusted cameras** | `~/.config/camset/known_cameras.json` | Saved camera security fingerprints by MAC and IP. |

## If the camera restarts over and over

**Bottom line:** Never edit a `.DAT` file outside Camset Editor. If a modified file causes your camera to restart repeatedly, follow these recovery steps:

1. Turn off the camera and remove the memory card.
2. Delete or rename the modified `CAMSET*.DAT` file on the card using a computer.
3. Turn the camera back on (if the restart happens in Movie or another mode, turn the mode dial to Stills first).
4. If the camera still restarts, run **MENU > Setup > Reset/Save Settings > Setting Reset > Initialize** directly on the camera. **Note:** Initialize clears memories, all camera settings, Wired LAN/access logins, FTP profiles, and language/date/area settings.
5. Re-load an untouched card backup via **Save/Load Settings > Load**, and re-enter your language, date, network, and FTP settings by hand.

**↩ Put the camera back** cannot connect while the camera is restarting, so recovery must happen on the camera first.

## About and reporting a problem

Open **Settings > About** (or click the version at the right end of the status bar) to check your version, use **Copy details** (copies version, OS, and known camera models with no file paths, usernames, or IP addresses), or open the repository's **Report a problem** link. Screen readers (VoiceOver, Narrator, Orca) are supported.

# The camera link

Connect a Sony camera directly over USB or Wi-Fi/LAN using the local camera link program (`camset_probe`) so you can read, write, and check camera settings without moving memory cards.

## Setting up the camera helper

Standalone editor downloads (the macOS `.dmg`, Linux tarball, and Windows installer) ship only the editor app — they do not include `kit/` or Sony's Camera Remote SDK because Sony's SDK agreement forbids redistributing the SDK.

### Option 1: Set up inside Camset Editor (recommended for `.dmg` and standalone installs)

1. Open **Connect to the camera** (the **📷** button) and click **⚙ Set up from Sony SDK…**.
2. Check **1. Build tools** (macOS: Xcode Command Line Tools + CMake; Linux: C++ compiler/`build-essential` + CMake; Windows: Visual Studio C++ build tools + CMake) and click **Re-check** if you install anything.
3. Download the Camera Remote SDK zip for your OS from Sony's [Camera Remote SDK page](https://support.d-imaging.sony.co.jp/app/sdk/l/index.php) (free, subject to Sony's terms).
4. Click **Select Sony SDK zip & build…** and pick your downloaded `CrSDK_v..._<OS>.zip` (on macOS, if Safari already unzipped the download into a folder, click **Select unpacked SDK folder & build…** instead). In the Web UI, upload your downloaded `CrSDK_v..._<OS>.zip` directly from the browser (**Upload Sony SDK .zip & build**) to unpack and build `camset_probe` on the host computer.
5. Camset Editor unpacks the SDK into your local settings folder (`~/.config/camset_editor/camera_link/` on macOS/Linux, `%APPDATA%\camset_editor\camera_link\` on Windows), builds `camset_probe`, verifies it, and starts using it automatically — even across app upgrades. When a newer Editor release updates the embedded helper source code, **Connect to the camera** displays an outdated-helper notice so you can rebuild `camset_probe` in place.

### Option 2: Build from a source checkout (`kit/setup.py`)

1. Clone or download the Camset source repository, drop Sony's SDK zip into `kit/sdk/`, and run `python3 kit/setup.py` ([Quick start](../QUICKSTART.md)).
2. An editor launched from the repository finds `camset_probe` automatically. Standalone installs can also click **Choose existing camset_probe…** and pick `<camset-repo>/kit/probe/build/camset_probe` (on Windows: `<camset-repo>\kit\probe\build\Release\camset_probe.exe` or `<camset-repo>\kit\probe\build\camset_probe.exe`), keeping it inside its `build/` folder beside Sony's sibling SDK libraries (`libCr_Core.dylib` / `Contents/Frameworks/CrAdapter/` on macOS, `.so` on Linux, `.dll` on Windows).

## Connecting over USB or network

Open **Connect to the camera** (the **📷** button):

1. Choose **USB cable** or **Network (wired LAN or Wi-Fi)**.
2. Leave the camera on its shooting screen. For network connections, **unplug the USB cable**—the camera ignores network remote sessions while USB is attached.
3. Click **🔍 Search for cameras** (typically 5–15 seconds), check the **Set the camera up like this** steps, then click **Use this one**. Give the camera a custom name if helpful.

On macOS over USB, the helper automatically releases Apple's `ptpcamerad` USB lock when background apps (such as Google Drive, Photos, or Image Capture) grab the camera, and explains in plain words if a background app is still holding the USB session when **Search** finds the camera but **Read** or **Write** times out.

## Checking Wi-Fi / LAN health

When **Network (wired LAN or Wi-Fi)** is selected and a camera IP address is entered, click **Check Wi-Fi / LAN** to test reachability without modifying any camera setting or sending credentials:

- Runs a quick, read-only network reachability check and tests whether Sony's camera control service is answering (ICMP `ping` and TCP connect checks on ports `15740` and `22`).
- Also runs automatically if a network Search, Read, or Write fails so the editor can diagnose why.

| Result | What it means |
| --- | --- |
| **Strong link** | Low latency, zero packet loss, and the remote control port answered. |
| **Weak Wi-Fi** | Packet loss or high latency (`>= 100 ms`). Move closer to the router or camera. |
| **IP reachable, remote service not answering** | Ping succeeded, but ports `15740`/`22` refused or timed out. Turn **Remote Shooting On**, keep the camera on the shooting screen, and check macOS/Windows firewall & Local Network permissions. |
| **IP unreachable** | Neither ping nor TCP reached the IP. Check power, Wi-Fi/LAN connection, and IP address. |

## Login and trusted cameras

For network cameras using access authentication:

- Enter the camera's user name and password under **Camera login** and click **Save**. Credentials stay local in `network.json` ([Where the editor keeps files](backups-and-recovery.md#what-the-editor-keeps-on-this-computer)), never inside settings files. On macOS and Linux, the helper refuses a `network.json` file readable by other users (`chmod 600`). From the Web UI, camera login updates are write-only (available on `localhost`, over HTTPS, or with `--web-allow-ftp`, and never echoed back to the browser).
- **Login lookup order:** Looks up saved credentials by your camera's MAC address (detected over the camera link, your computer's network table, or `CAMSET_MAC`), or falls back to your default login pair.
- **Trusted camera verification (`known_cameras.json`):** On first successful login, the helper saves the camera's security fingerprint (SSH host-key fingerprint) by MAC and IP. If a different fingerprint appears later, login is refused and credentials are not sent. After a network reset on the camera, click **Forget** in **Known cameras** and reconnect to trust the new key.

## Writing to the camera

Press **⬆ Write…** to send the open file to the camera:

1. The editor first downloads the camera's current settings and shows every record that would change, along with any [Pre-flight safety flags](editing.md#before-you-save-or-write). If the live read fails, nothing is written.
2. Confirm **⬆ Write to camera**; leave the camera powered on and connected while it applies the file and restarts.
3. After the restart, the editor reads the settings back automatically and verifies every record. Only a clean read-back marks the write done; **↩ Put the camera back** restores the snapshot read just before writing.

**Safety blocks:** The editor refuses to write a file from a different model or firmware (without **Edit anyway…**), a built-in sample or file saved from it, or a file saved under a different video system (**NTSC vs PAL**).

**Optional Expert mode fast-write overrides:** Under **Settings > Editing & Compare > Expert mode > Editing overrides**, you can optionally skip the pre-write camera read (**Skip pre-write camera read and change check** — opens the confirmation dialog immediately with local checks, without saving a fresh backup for **↩ Put the camera back** or checking live firmware/NTSC-PAL differences) and/or skip automatic post-write read-back verification (**Skip post-write read-back verification after the camera restarts**). Both are off by default.

## FTP settings (`FTPSET.DAT` and live camera FTP)

Open **File > 📡 FTP Settings (FTPSET.DAT)…** (or drag and drop an encrypted `FTPSET.DAT` file onto the window) to inspect and edit Sony FTP transfer profiles alongside `CAMSET*.DAT`:

- **Disk files (`Open FTPSET.DAT…` / `Save Encrypted As…`):** Unlocks and saves password-encrypted Sony `FTPSET.DAT` files (`CASE` containers). Inside disk backups, camera-encrypted fields (`Host Name`, `User Name`, `Password`, `Fingerprint`) stay read-only so plain text cannot overwrite them.
- **Live camera FTP (`⬇ Read FTP from camera` / `⬆ Write FTP to camera…`):** With `camset_probe` connected over USB or network, reads all 9 FTP server slots directly from camera memory (no file on the memory card needed) and writes edits back to the camera without rebooting.
- **Server passwords:** When **Use Password** is **On**, the editor verifies that a password is entered before writing and keeps entered server passwords in memory only (never saved to disk, logs, or Web API JSON).

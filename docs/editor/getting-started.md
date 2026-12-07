# Getting started with Camset Editor

**In plain English:** Back up your camera settings to a memory card, edit them in Camset on your computer or phone, save a new `.DAT` file, and load it back onto the camera. Or open one of the built-in samples right away to explore.

To view a settings file directly in your browser with nothing to install, open the [definition viewer](../viewer/).

!!! warning "At your own risk"

    --8<-- "README.md:warning"

## From the card and back

Use the `.DAT` file your camera saves to its memory card — no cables or Sony software needed:

1. **Save a backup on the camera:** Open `MENU > Setup > Reset/Save Settings > Save/Load Settings > Save`. The camera writes `CAMSET01.DAT` (or similar) to `PRIVATE/SONY/CAMSET`. Copy an untouched copy to your computer first.
2. **Open and edit in Camset:** Click **Open…** (starts in a mounted card's `PRIVATE/SONY/CAMSET`), adjust your settings, and click **Save As…**. Camset never overwrites your original file and picks the next free name (such as `CAMSET02.DAT`).
3. **Copy back to the card:** Place the new `CAMSET*.DAT` file in `PRIVATE/SONY/CAMSET` on the card. On bodies with a 10-file limit (such as `ILCE-1M2`), the status bar warns if the folder already holds 10 files.
4. **Load on the camera:** Open `MENU > Setup > Reset/Save Settings > Save/Load Settings > Load` and choose your new file.

!!! note "Card loads vs direct writes"
    Project testing verified edited files with direct camera writes over the camera link. With `camset_probe` set up, **⬇ Read** and **⬆ Write…** transfer settings over USB or LAN ([Camera link](camera-link.md)). Always keep your untouched step-1 card backup before writing.

## The welcome screen

On startup, pick one of three ways to start (both Desktop and Web UI include the sample picker):

| Action | What it does |
| --- | --- |
| **Read from camera** | Downloads your camera's live settings over USB or network ([Camera link](camera-link.md)). |
| **Open a settings file** | Opens a `CAMSET*.DAT` file from disk or a memory card. |
| **Explore a sample** | Pick a built-in scrubbed camera sample grouped into **Verified** (`ILCE-1M2`, `ILCE-7M5`) and **Draft (view-only)** models. Never load a sample file onto a real camera. |

**Draft cameras, unchecked firmware, and automatic warnings:**

- **Draft models:** 14 bundled Sony models ship with preliminary Draft definitions that have not yet been verified option-by-option on hardware. They open **view-only** and show an automatic popup explaining what to double-check before clicking **Edit draft anyway…**.
- **Unchecked firmware on a known model:** If your camera runs a newer or older firmware than the definition, Camset opens it **view-only** using the nearest layout and pops up a notice. Click **Describe for support…** to export a clean, value-free layout JSON, or **Edit anyway…** (after backing up your camera) to unlock settings that match at the same offsets.
- **Unsupported models:** Models with no definition open **view-only** with raw inspection dimmed.

## Camera definitions

Camset Editor learns every setting name, menu location, and valid value from a per-model, per-firmware definition JSON file:

- **Built-in:** Shipped beside the app (inside the macOS bundle). Updated automatically with new app releases.
- **Yours:** Stored in `definitions/` inside your editor settings folder ([What the editor keeps on this computer](backups-and-recovery.md#what-the-editor-keeps-on-this-computer)). Your definitions override built-in ones for the same model and firmware.

Manage definitions in **Settings > Camera support & web page**:

- **Add definition…** validates a `.json` definition file and copies it into your `definitions/` folder.
- **Open folder** opens your `definitions/` directory so you can remove a custom file.
- **Reload** re-reads all definitions without restarting the editor.

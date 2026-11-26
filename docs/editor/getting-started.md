# Getting started with Camset Editor

Camset Editor opens Sony camera settings files (`CAMSET*.DAT`), displays settings under your camera's own menus, compares files and memories, and writes changes back to a card or directly to the camera.

To inspect a file in your browser with nothing to install, open the [definition viewer](../viewer/).

!!! warning "At your own risk"

    --8<-- "README.md:warning"

## From the card and back

Use the file the camera saves to its memory card — no extra cables or Sony SDK needed:

1. **Save a backup on the camera:** `MENU > Setup > Reset/Save Settings > Save/Load Settings > Save`. The camera writes a `CAMSET*.DAT` file to `PRIVATE/SONY/CAMSET` on the card. Copy it to your computer and keep it untouched as your backup.
2. **Open and edit it:** Click **Open…** (starts in a mounted card's `PRIVATE/SONY/CAMSET` folder), make your changes, and choose **Save As…**. The editor never overwrites the file you opened and suggests the next free camera filename (such as `CAMSET02.DAT`).
3. **Copy the new file to the card** in `PRIVATE/SONY/CAMSET`. Keep the camera's naming pattern (`CAMSET*.DAT`) and keep at most 10 files in that folder on the ILCE-1M2 (the status bar warns if there are more).
4. **Load it on the camera:** `MENU > Setup > Reset/Save Settings > Save/Load Settings > Load`, then select your saved file.

!!! note "Card loads vs direct writes"
    Project testing verified edited files using direct camera writes over the camera link rather than card loads. With `camset_probe` set up, **⬇ Read** and **⬆ Write…** work directly over USB or network ([Camera link](camera-link.md)). Always keep a card backup from step 1 before loading or writing an edited file.

## The welcome screen

On startup, choose one of three entry points:

| Action | What it does |
| --- | --- |
| **Read from camera** | Downloads the camera's current settings using the camera link ([Camera link](camera-link.md)). |
| **Open a settings file** | Opens an existing `CAMSET*.DAT` file from disk or a memory card. |
| **Explore a sample** | Opens a built-in scrubbed sample file for trying out the editor. Never write or load the sample (or files saved from it) onto a camera. |

**Unchecked firmware or unsupported models:**

- A file from a firmware version the editor has not checked opens **view only** (*"firmware not checked: view only"*). Use **Describe for support…** to export a redacted layout JSON without personal values, or **Edit anyway…** to unlock settings that match the nearest known layout (at your own risk).
- A file from a camera model with no definition opens **view only** with values dimmed.

## Camera definitions

Camset Editor learns every setting name, menu location, and valid value from a per-model, per-firmware definition JSON file:

- **Built-in:** Shipped beside the app (inside the macOS bundle). Updated automatically with new app releases.
- **Yours:** Stored in `definitions/` inside your editor settings folder ([What the editor keeps on this computer](backups-and-recovery.md#what-the-editor-keeps-on-this-computer)). Your definitions override built-in ones for the same model and firmware.

Manage definitions in **Settings > Camera support & web page**:

- **Add definition…** validates a `.json` definition file and copies it into your `definitions/` folder.
- **Open folder** opens your `definitions/` directory so you can remove a custom file.
- **Reload** re-reads all definitions without restarting the editor.

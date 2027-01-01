# Getting started with Camset Editor

Back up your camera settings to a memory card, edit them in Camset on your computer or phone, save a new `.DAT` file, and load it back onto the camera. Or open one of the built-in samples right away to explore.

To view a settings file directly in your browser with nothing to install, open the [browser viewer](../viewer/).

!!! warning "At your own risk"

    --8<-- "README.md:warning"

## Installing the editor

Download the latest package from the [Releases page](https://github.com/camset-dev/camset/releases):

- **macOS (Apple silicon):** Open the `.dmg` and drag **Camset Editor** into Applications. Because releases are ad-hoc signed and not notarized yet, macOS Gatekeeper reports a downloaded copy as *"damaged and can't be opened"* ("Move to Trash") until you clear its download quarantine attribute in Terminal: `xattr -dr com.apple.quarantine "/Applications/Camset Editor.app"`. If macOS still prompts on first launch, open **System Settings > Privacy & Security > Open Anyway** (macOS 14 and earlier: right-click > **Open**).
- **Linux:** Unpack the tarball and run `sh install.sh` inside the folder for a per-user install without root.
- **Windows (10 or 11, 64-bit):** Run the per-user installer `camset-editor-<version>-windows-x64-setup.exe` (no administrator rights needed; updates in place) or unpack the portable zip and run `camset_editor.exe`. Because binaries are not code-signed yet ([Code signing policy](../CODE_SIGNING_POLICY.md)), SmartScreen prompts on first run (**More info > Run anyway**).
- **Verify a download:** Every release ships `SHA256SUMS` (`shasum -a 256 -c --ignore-missing SHA256SUMS` on macOS, `sha256sum -c --ignore-missing SHA256SUMS` on Linux) and supports `gh attestation verify <file> --repo camset-dev/camset --signer-workflow camset-dev/camset/.github/workflows/editor-release.yml`.

## From the card and back

Use the `.DAT` file your camera saves to its memory card — no cables or Sony software needed:

1. **Save a backup on the camera:** Open `MENU > Setup > Reset/Save Settings > Save/Load Settings > Save`. The camera writes `CAMSET01.DAT` (or similar) to `SONY/SETTING/<MODEL>/CAMSET` or `PRIVATE/SONY/CAMSET` on the card (while **`M1`–`M4`** card presets saved via `Camera Set. Memory` write `CAMPR01N.DAT`–`CAMPR16N.DAT` or `P` one folder above in `SONY/SETTING/<MODEL>/`). Copy an untouched copy to your computer first.
2. **Open and edit in Camset:** Click **Open…** (starts automatically in a mounted card's `CAMSET` folder), adjust your settings, and click **Save As…**. When sibling `CAMPR*.DAT` card presets sit alongside `CAMSET/`, Camset attaches **`M1`–`M4`** automatically in **Memories** and **Compare**; you can also open any standalone `CAMPR*.DAT` preset file directly. Camset never overwrites an untouched `CAMSET*.DAT` backup and picks the next free name (such as `CAMSET02.DAT`), while preserving exact `CAMPRxxN.DAT` / `CAMPRxxP.DAT` names for card presets.
3. **Copy back to the card:** Place your `CAMSET*.DAT` file in the card's `CAMSET` folder (`SONY/SETTING/<MODEL>/CAMSET` or `PRIVATE/SONY/CAMSET`), and keep `CAMPR*.DAT` card presets one folder above in `SONY/SETTING/<MODEL>/`. On bodies with a 10-file limit (such as `ILCE-1M2`), the status bar warns if the `CAMSET` folder already holds 10 files.
4. **Load on the camera:** Open `MENU > Setup > Reset/Save Settings > Save/Load Settings > Load` and choose your new file.

!!! note "Card loads vs direct writes"
    Project testing verified edited files with direct camera writes over the camera link. With the camera link program (`camset_probe`) set up, **⬇ Read** and **⬆ Write…** transfer settings over USB or LAN ([Camera link](camera-link.md)). Always keep your untouched step-1 card backup before writing.

## The welcome screen

On startup, pick one of three ways to start:

| Action | What it does |
| --- | --- |
| **Read from camera** | Downloads your camera's live settings over USB or network ([Camera link](camera-link.md)). |
| **Open a settings file** | Opens a `CAMSET*.DAT` full backup (auto-attaching any sibling `CAMPR*.DAT` card presets) or a standalone `CAMPR*.DAT` memory-card preset from disk or a memory card. |
| **Explore a sample** | Toggles the **Sample cameras** list inline on the welcome screen (beside **Recent files** when present; also under **File > Samples** on desktop or **✨ Samples** in the web toolbar), grouped into **Verified**, **Partly verified**, and **Draft — view-only** models. Never load a sample file onto a real camera. |

**Draft cameras, unchecked firmware, and automatic warnings:**

- **Draft & partly verified models:** 13 bundled Sony Draft models ship with preliminary definitions that have not yet been verified option-by-option on hardware; they open **view-only** and show an automatic popup explaining what to double-check before clicking **Edit draft anyway…** (`ILCE-7RM5` fw 4.00 is partly verified: its 311 camera-proved settings edit directly while its remaining Draft settings stay view-only outside Expert mode).
- **Unchecked firmware on a known model:** If your camera runs a newer or older firmware than the definition, Camset opens it **view-only** using the nearest layout and pops up a notice. Click **Describe for support…** to export a clean layout summary file with no personal settings, or **Edit anyway…** (after backing up your camera) to unlock settings at matching positions.
- **Unsupported models & older `SON?!` cameras:** Models with no definition open **view-only** with raw byte editing disabled. Older Sony Alpha bodies whose `CAMSET01.DAT` uses Sony's earlier `SON?!` format (for example a7 III, a7R IV, or a9) are detected automatically with a plain-language message explaining that Camset supports newer `SONY!` menu-generation bodies.

## Workflow: Naming and saving backups on an SD or CFexpress card

1. **Keep the exact folder and file names:** Sony cameras only list full backups inside `SONY/SETTING/<MODEL>/CAMSET/` (or `PRIVATE/SONY/CAMSET/`) named **`CAMSET01.DAT` through `CAMSET10.DAT`**, and recall **`M1`–`M4`** card presets from `SONY/SETTING/<MODEL>/` named **`CAMPR01N.DAT`–`CAMPR16N.DAT`** (NTSC) or **`CAMPR01P.DAT`–`CAMPR16P.DAT`** (PAL). Custom filenames on the card (such as `WEDDING.DAT` or `CAMSET11.DAT`) are ignored by the camera; keep descriptive names on your computer and use the camera's exact names when copying to a card. Note that standalone `CAMPR*.DAT` card presets are loaded from the memory card via `Recall Camera Set.` rather than written over USB or network `Write to camera`.
2. **Respect the 10-file card ceiling:** Most Sony bodies read at most 10 files (`CAMSET01.DAT`–`CAMSET10.DAT`) per card. Camset automatically suggests the next free `CAMSET0N.DAT` name and warns if the card folder already holds 10 files.
3. **First `Save` vs subsequent `Save`:** Pressing **Save** (`Cmd/Ctrl+S`) for the first time on an opened backup opens **Save As…** so your untouched original file is never overwritten (an untouched snapshot is also kept in `originals/`). Subsequent **Save** presses update that new working copy in place.

## Camera definitions

Camset Editor learns every setting name, menu location, and valid value from a per-model, per-firmware definition JSON file:

- **Built-in:** Shipped beside the app (inside the macOS bundle). Updated automatically with new app releases.
- **Yours:** Stored in `definitions/` inside your editor settings folder ([What the editor keeps on this computer](backups-and-recovery.md#what-the-editor-keeps-on-this-computer)). Your definitions override built-in ones for the same model and firmware.

Manage definitions in **Settings > Camera support & web page**:

- **Add definition…** validates a `.json` definition file and copies it into your `definitions/` folder.
- **Open folder** opens your `definitions/` directory so you can remove a custom file.
- **Reload** re-reads all definitions without restarting the editor.

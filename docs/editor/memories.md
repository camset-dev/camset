# Memories

Inspect your camera's `1` / `2` / `3`, Movie, S&Q, and Time-lapse memory banks beside **Live** settings, recall or save whole memory slots with a click, and edit individual memory settings.

## Shooting-mode memory banks

Pick a **Shooting Mode:** bank at the top of the page:

- **Mode-dial memories (`Stills`, `1`–`3`):** Shown for Stills (or the dial's mapped memories).
- **Other shooting-mode banks:** Switch between **Movie**, **S&Q**, and **Time-lapse** banks when supported by the definition.
- **Multi-slot view:** Click **`Compare all slots in Compare ↗`** to open **Live** and every slot in the active bank side by side in the unified **Compare** matrix.
- **Camera-style HUD summary cards (`Mode-Dial Presets` / `<Mode> Memory Slots`):** Dial bodies label the section **`Mode-Dial Presets`** (`1`–`3`), whereas bodies without a physical `1`/`2`/`3` mode dial (such as FX2, FX3, FX30, ZV-E1, ZV-E10M2, and ILX-LR1) label it **`<Mode> Memory Slots`** / **`Memory Presets`**. Click a slot card (**`Live Settings (Baseline)`** + bank slots) to inspect its boxed **Shoot Mode** badge, 4-cell **Shutter / Aperture / ISO / EV** exposure strip, and 2-column shooting HUD grid, and compare that slot beside **Live** below.
- **`Not set up on camera` badges:** Uninitialized slots store placeholder defaults inside `CAMSET*.DAT` with an internal `Empty` flag, shown as **`Not set up on camera`** on the slot card (and **`Not set up`** in **Compare** / **Main**). Because Sony bodies ignore file-side registration flags and display *"No settings registered."* until a slot has been saved on the physical camera at least once, save to any **`Not set up on camera`** slot once on the body (`MENU > Shooting > Shooting Mode > Camera Set. Memory`) before relying on it.
- **In-file `1` / `2` / `3` slots vs card `M1`–`M4` (`CAMPR*.DAT`):** `1`, `2`, and `3` (`MR1`–`MR3` per shooting mode) live *inside* a single `CAMSET*.DAT` file, whereas **`M1`–`M4`** on Sony's `Camera Set. Memory` / `Recall Camera Set.` screen are separate 1-section preset files (**`CAMPR01N.DAT`–`CAMPR16N.DAT`** under NTSC, or **`CAMPR01P.DAT`–`CAMPR16P.DAT`** under PAL: 4 slots per shooting-mode bank) stored in `SONY/SETTING/<MODEL>/` one folder above `SONY/SETTING/<MODEL>/CAMSET/CAMSET*.DAT`. When you open `CAMSET01.DAT` from an SD or CFexpress card folder, Camset automatically discovers and attaches any sibling `M1`–`M4` preset files right inside each mode's **Shooting Mode:** bar (`Stills: Live 1 2 3 M1 M2 M3 M4`, `Movie: …`, etc.) and **Compare**—or use **`Card Presets ▾`** to attach presets from a folder or export any slot as a `CAMPR*.DAT` file.

## Editing and copying settings

- **Inspect & filter:** Filter the two-column `Live` vs. selected slot inspector with the category chips, **`Only rows that differ from Live`**, or the search box without changing what whole-memory buttons copy.
- **Edit any slot in place:** Click any editable cell to change its value directly in that memory without affecting **Live** settings.
- **Row transfer arrows (`⇄` gutters):** Click `⇄` between **Live** and the selected memory slot to copy a single setting across.
- **Whole-memory actions on each slot card:**
  - **`Load into Live`** recalls every setting kept in that memory slot into **Live** settings.
  - **`Save Live Here`** registers **Live** settings into that memory slot.

!!! note "Full-set scope"
    **`Load into Live`** and **`Save Live Here`** always copy every setting stored in the memory set—even while category chips, **`Only rows that differ from Live`**, or Search filters the table on screen.

## Workflow: Setting up `1` / `2` / `3` and card `M1`–`M4` memories from scratch

1. Register each `1` / `2` / `3` slot you plan to use once on the camera (`MENU > Shooting > Shooting Mode > Camera Set. Memory`) so no target slot shows **`Not set up on camera`**, then read from the camera or save `CAMSET01.DAT` to your card and open it in Camset.
2. Dial in your base setup in **Live**, open **Memories**, pick the **Shooting Mode** bank (**Stills**, **Movie**, **S&Q**, or **Time-lapse**), and click **`Save Live Here`** on a slot card to copy all **Live** settings into that slot—or tweak individual rows in place (for example shutter speed, AF subject, or Drive Mode).
3. To copy only *one* group into a memory slot (such as copying **Focus** changes from **Live** into `1`, `2`, and `3` without overwriting each slot's exposure), click **`Compare all slots in Compare ↗`** and use **`Copy group ▾`** on that group heading.
4. For extra card-based **`M1`–`M4`** setups, either save a slot to **`M1`–`M4`** on the camera (`MENU > Shooting > Shooting Mode > Camera Set. Memory`, which writes `CAMPR01N.DAT`–`CAMPR16N.DAT` or `P` into `SONY/SETTING/<MODEL>/`) and open your card's `CAMSET01.DAT` (or open any standalone `CAMPR*.DAT` file directly in **Edit** or **Compare**), or click **`Card Presets ▾ > Export slot to card preset`** (Web: **`Export card preset ▾`**) to export **Live** or any memory slot directly into `SONY/SETTING/<MODEL>/`.

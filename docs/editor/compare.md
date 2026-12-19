# Compare mode

Compare settings across open files, saved memory slots, and shooting modes in one unified matrix, copy changes with a click, or run a 3-way merge.

## Unified comparison matrix

Build any side-by-side comparison on the **Compare** bar using 1-click **Presets** or the column picker:

| Control | What it does | Typical use |
| --- | --- | --- |
| **Presets** | Opens common multi-column comparisons in one click: **Live vs Dial**, **Live modes (`Still · Movie · S&Q`)** (on multi-menu bodies), **All modes & memories** (or **All memories** on single-menu bodies), and **A vs B** (or **Base vs A vs B**). | Quickly diffing files, checking shooting-mode menus side by side, or inspecting every mode and memory bank at once. |
| **Column picker** | Toggle **Live** and saved memory banks (**1**, **2**, **3**) directly under each shooting mode (**Still**, **Movie**, **S&Q**, **Time-lapse**) for **File A**, **File B**, and optional **Base** without separate mode pills. | Mixing Live settings, memory slots, and shooting-mode menus from File A, File B, and optional Base in one unified matrix. |

- **Open files:** Pick **A ⏷**, **B ⏷**, and **Base ⏷** (or use **Swap A/B** to flip A and B in memory with unsaved edits preserved). Moving **File B to A** adopts File B's camera definition automatically.
- **Both File A and File B are editable in place:** Click any editable cell in A or B to change it directly, with unified Undo/Redo across both files. **Save** writes an edited working file (or fresh camera read), **Save As…** stays enabled on any valid editable open file, and **Save All** (`Alt+Cmd/Ctrl+S`) saves (or downloads in the web UI) both edited File A and File B in one action. **Base** and view-only files remain locked.
- **Navigation & folding:** Filter with **Only rows that differ**, fold or open sections with **Collapse all** / **Expand all**, step through differences with `F3` / `Shift+F3` (or `Alt+Down` / `Alt+Up`), or export a **CSV** of the comparison.
- **Column header `▾` menus:** Make any column the baseline, remove a column, or use **Copy all ▾** to copy shown rows into an editable column.

## Copying, merging, and caveats

- **Row arrows & keyboard copy:** Click the gutter arrows (`←` / `→`), use **`← Copy Left`** (`Alt+Left`) / **`Copy Right →`** (`Alt+Right`) on the selected row, or right-click a cell to copy it to any displayed editable column of File A or File B.
- **3-way merge (`Base` open):** A **Changes** column flags rows changed only in A, only in B, identically in both, or in **Conflict**. Filter by change type and use **Merge B into A** (or merge non-conflicting changes) to apply updates cleanly.
- **Model, firmware, and video-system limits:**
  - File B and Base must match File A's camera model. Another firmware opens with a warning and copies only settings kept at matching locations.
  - Comparing an **NTSC** file against a **PAL** file warns that frame-rate encodings differ.
  - Copies and merges automatically skip view-only settings and out-of-system frame-rate values, reporting the skipped count in the status bar.
  - **My Menu** placements stay editable on the **My Menu** page outside Expert mode to preserve camera page rules.

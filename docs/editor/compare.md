# Compare mode

Compare mode lets you inspect differences across multiple files, memories, or shooting modes, edit values directly in place, copy changes across, and perform 3-way merges.

## Two comparison modes

Switch between two sessions on the Compare toolbar:

| Session | What it compares | Typical use |
| --- | --- | --- |
| **Side by Side** | Any combination of **Live** settings and saved **Memories** from **File A**, **File B**, and an optional **Base** file. | Diffing two camera files, checking edits against a backup, or merging two configurations. |
| **Shooting Modes (`Still \| Movie \| S&Q`)** | Shooting-mode menus side by side within a single file (`Set:` **Live** current settings or a saved memory slot). | Spotting differences between Stills, Movie, and S&Q configurations on one camera. |

In **Side by Side**:

- Open files with **A ⏷**, **B ⏷**, and **Base ⏷** (or use **Swap A/B** to flip A and B in memory with unsaved edits preserved).
- **Both File A and File B are editable in place:** click any editable value in A or B to change it directly, with unified Undo/Redo across both files. Use **Save All** (`Alt+Cmd/Ctrl+S`) to save (or download in the web UI) both edited File A and File B in one action. **Base** and view-only files remain locked.
- **Only rows that differ** filters unchanged rows; press `F3` / `Shift+F3` (or `Alt+Down` / `Alt+Up`) to step through differences.
- **Column header `▾` menus:** Make any column the baseline, remove a column, or copy all shown rows into another editable column.

In **Shooting Modes**:

- Choose which **Set:** (`Live` or a memory slot) to compare across active mode menus.
- Toggle **Include mode-only settings** to see rows that exist in only some modes (`—` elsewhere).
- Use **Copy all ▾** or column header menus to synchronize shown settings across modes, or export a **CSV** of the comparison.

## Copying, merging, and caveats

- **Row arrows & right-click copy:** Click `←` / `→` between adjacent columns to copy a value into an editable column, or right-click a cell to copy it to any displayed editable column of File A or File B.
- **3-way merge (`Base` open):** A **Changes** column flags rows changed only in A, only in B, identically in both, or in **Conflict**. Filter by change type and use **Merge B into A** (or merge non-conflicting changes) to apply updates cleanly.
- **Model, firmware, and video-system limits:**
  - File B and Base must match File A's camera model. Another firmware opens with a warning and copies only settings kept at matching locations.
  - Comparing an **NTSC** file against a **PAL** file warns that frame-rate encodings differ.
  - Copies and merges automatically skip view-only settings and out-of-system frame-rate values, reporting the skipped count in the status bar.
  - **My Menu** placements stay editable on the **My Menu** page outside Expert mode to preserve camera page rules.

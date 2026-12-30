# Compare mode

Compare settings across open files, saved memory slots, and shooting modes in one unified matrix, copy changes with a click, or run a 3-way merge.

## Unified comparison matrix

Build any side-by-side comparison on the **Compare** bar using 1-click **Presets** or the column picker:

| Control | What it does | Typical use |
| --- | --- | --- |
| **Files & Order** | Appears when 2+ files are open: pick which open files presets apply to (**A**, **B**, **A ↔ B**, **Base ↔ A**, **Base ↔ B**, **Base ↔ A ↔ B**) and choose **Pair by slot** (`A 1 │ B 1`, default so copy arrows connect matching slots directly) or **Group by file** (`A 1, A 2 │ B 1, B 2`). | Switching between 2-way, 3-way, and single-file comparisons in one click without re-picking slots. |
| **Presets** | Opens common multi-column comparisons across the scoped files: **Live**, **`<Mode> all`** (**`Stills all`**, **`Movie all`**, …) on multi-bank memory bodies or **Live vs Dial** (or **Live vs 1–3** on dial-less bodies) on single-bank bodies, **Dial 1–3** / **Memories 1–3**, **Live modes (`Still · Movie · S&Q`)**, and **All modes & memories** (or **All memories**). Save any custom column layout and order with **`+ Save preset…`** (`★ <name>`, with `×` to delete), toggle **Solo** mode, or click **Clear**. | Quickly diffing files, checking shooting-mode menus or memory banks side by side, and recalling custom views stored in `prefs.json`. |
| **Column picker** | Aligned 2-column grid with an **`All files:`** header row (when 2+ files are open) and clickable mode labels (**Still:**, **Movie:**, **S&Q:**). Toggle individual **Live** / **1** / **2** / **3** slots per file, **`Alt/Option + Click`** (or latch **Solo**) to isolate a slot or mode, or **`Shift + Click`** to toggle it across all open files. | Mixing Live settings, memory slots, and shooting-mode menus across File A, File B, and optional Base with minimal clicks. |

- **Open files:** Pick **A ⏷**, **B ⏷**, and **Base ⏷** (or use **⇄ Swap A ↔ B**, `Cmd/Ctrl+U`, to flip A and B in memory with unsaved edits preserved). Use **Move B → A** (**Move B to File A (for Edit)**) to open File B in Edit mode with its camera definition adopted automatically.
- **Both File A and File B are editable in place:** Click any editable cell in A or B to change it directly, with unified Undo/Redo across both files. **Save** writes an edited working file (or fresh camera read), **Save As…** stays enabled on any valid editable open file, and **Save All** (`Alt+Cmd/Ctrl+S`) saves (or downloads in the web UI) both edited File A and File B in one action. **Base** and view-only files remain locked.
- **Active-only rows, dimmed dormant cells & slot badges:** Dual-slot **Image Quality Settings** rows filter automatically to active recording modes (unless **View ⏷ > Advanced / Expert > Show hidden settings** is checked). Settings that are inactive under a column's current dependencies appear dimmed with an explanation on hover. Mode-scoped columns show **`[Still]`** / **`[Movie]`** / **`[S&Q]`** chips, and unregistered memory slots show a **`Not set up`** badge.
- **Navigation, filtering & keyboard:** Filter with the **`All` | `Diffs` | `Same`** segmented switch (rows edited during the current session stay visible in **`Diffs`** until saved or reverted) and use **View ⏷ > Advanced / Expert > Show hidden settings** when needed, keep **All settings** at the bottom of Compare's left sidebar, fold or open sections with **Collapse all** / **Expand all**, move across cells in 2D with the arrow keys, step through differences with `F3` / `Shift+F3` (or `Alt+Down` / `Alt+Up`), or export a **CSV** of the comparison.
- **Matrix `Copy all ▾`, group copy & column header `▾` menus:** Use **`Copy all ▾`** on the matrix toolbar to copy shown rows, **`Copy ALL settings`** (copies across all shooting menus — Stills, Movie, and S&Q — plus whole **My Menu**, preserving per-body `Set File Name`, Movie `Title Name`, and `Exposure Std. Adjust` unless **Include file name prefix & Exposure Std. Adjust** is checked), **`Copy entire My Menu`**, or whole-memory recall/save actions. Use **`Copy group ▾`** / **`Copy section ▾`** on group headings for targeted transfers, and column header **`▾`** menus for **Make baseline**, **Move left**, **Move right**, **Remove column**, and **`Copy ALL settings to …`**.

## Copying, merging, and caveats

- **Row arrows & keyboard copy:** Click the gutter arrows (`←` / `→`), use **`← Copy Left`** (`Alt+Left`) / **`Copy Right →`** (`Alt+Right`) on the selected row, or right-click a cell to copy it to any displayed editable column of File A or File B.
- **Bidirectional 3-way merge (`Base` open):** A **Changes** column flags rows changed only in A, only in B, identically in both, or in **Conflict**. Filter by change type and run **`Merge B into A`** or **`Merge A into B`** (with conflict options taking A, B, or Base) to apply updates cleanly.
- **Model, firmware, and video-system limits:**
  - File B and Base must match File A's camera model. Another firmware opens with a warning and copies only settings kept at matching locations.
  - Comparing an **NTSC** file against a **PAL** file warns that frame-rate encodings differ.
  - Copies and merges automatically skip view-only settings and out-of-system frame-rate values, reporting the skipped count in the status bar.
  - **My Menu** cell arrows stay guarded to preserve Sony's 6-item page packing, while **`Copy all ▾` > `Copy entire My Menu`** (and **`Copy ALL settings`**) copies **My Menu** across files cleanly; copying an individual **My Menu** item appends missing entries to the bottom of the target's **My Menu** when room remains.

## Workflow: Cloning your setup to a second body or after `Initialize`

1. Save or read your source camera into **File A**, and open your second body's settings (or a fresh post-`Initialize` read/card file) as **File B** in **Compare**.
2. Open **`Copy all ▾`** on the matrix toolbar and click **`Copy ALL settings: A · Live → B · Live`**. Leave **Include file name prefix & Exposure Std. Adjust** unchecked when cloning to a B-camera so the second body keeps its own file prefix (such as `A1B`), Movie `Title Name`, and factory metering calibration (`Exposure Std. Adjust`), or check it when restoring the *same* body after `Initialize`.
3. To clone memory slots (`1`–`3` across Stills, Movie, S&Q, or Time-lapse), select those slots for A and B in the **Column picker** (with **Pair by slot** active) and copy each pair. If any slot on the target body shows **`Not set up`**, register that slot once on the target camera first (`MENU > Shooting > Shooting Mode > Camera Set. Memory`) so the body activates it.
4. Review **`Diffs`**, then **Save** / **Save As…** File B to a card or **⬆ Write…** it to the target camera.

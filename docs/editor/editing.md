# Editing settings

Click any setting to see what it does, which modes share it, and which values are checked. Unsaved edits highlight in orange, and **Revert** puts any single setting back. Hover over most options for inline help (desktop).

## Navigating menus

- **4-pane Miller-column layout & collapsible left rails:** Desktop viewports (`>= 1440 px`) display **Tabs | Groups | Items | Detail** side by side with a 2 px accent top focus bar on the active pane and drag-resizable dividers. Both **Tabs** (`Cmd/Ctrl+\`) and **Groups** (`Cmd/Ctrl+Shift+\`) have independent top-right sidebar toggles using inline push (never floating overlays), auto-collapsing on narrower screens (`1100–1439 px` compacts Tabs; `< 1100 px` compacts both), with 200 ms hover-to-expand, parent-to-child cascade when opening Tabs, and automatic proportional **Detail** resizing.
- **Full keyboard navigation:** Move across panes, mode switchers, sidebar entries, **My Menu**, and **Main** tile grids with the arrow keys. On **Main**, multi-page modes display grouped **Main1** and **Main2** sections with double-wide tiles spanning the physical 4-column grid, 2D arrow navigation by horizontal column overlap, **`MR1`–`MR3`** memory recall pills (flagging **`Not set up`** slots on hover with a **`Memories ›`** link), and a direct mode switcher whenever multiple modes (such as **S&Q** and **Time-lapse**) share a switch position.
- **Camera menu switcher:** Pick a shooting mode under **Camera menu:** (such as Stills, Movie, or S&Q / Time-lapse) to inspect that mode's exact tabs and rows. When the **Tabs** rail collapses to icons on narrower windows (`< 1440 px`), a compact mode button (`Stl` / `Mov` / `S&Q`, or **`Mode: … ▾`** when both rails are collapsed) stays at the top of the rail so you can switch shooting-mode menus without widening the window. Switching this view changes nothing inside your file.
- **Search & `← Back to search`:** Press `Cmd/Ctrl+F` to search across settings. Clicking a match jumps straight to that setting in its camera menu while keeping your query active so **`← Back to search`** returns to the remaining results (`Esc` clears search). Scope results with **All tabs** vs **This tab** (**This tab** is enabled when you start searching from a specific camera tab; on **Memories**, search filters the table in place).
- **Reviewing & reverting edits (`All edits` & `Edit history`):** Click **`All edits`** in the left sidebar (or **File ⏷ > 🕓 Edit history…**) to review every changed setting. Click any setting name to jump straight to it in its menu, **Revert** individual rows, or click **`↩ Revert all edits`** (also in **File ⏷**) to restore the whole file to its opened state.
- **All settings view:** Click **All settings** at the top of the left sidebar to see every tab and group in one continuous scrollable view. Selecting a setting or multi-slot family renders the same photographer-designed panels and **Expand all** / **Collapse all** controls in the right-hand detail pane, and narrow detail panes scroll horizontally so wide tables and matrices never clip.
- **`Camera only` rows & `Show hidden`:** Groups show the camera's own rows at the top level, including `Camera only` items that do not live inside `CAMSET*.DAT`. Toggle **Show rows the file does not hold** in **Settings > Appearance** (or **Web UI Settings**) to show or hide them. Toggling **Show hidden** acts strictly as an in-place visibility filter, preserving the camera's menu structure and combined shutter-speed fraction rows.
- **As on the camera vs Flat list:** Switch any group between **As on the camera** (exact menu tree order and nested sub-rows) and **Flat list** right from the group header or **Settings > Appearance**.
- **Photographer guide (AI):** Switch the right-hand details header tabs between **Brief**, **Detailed**, and **Off** (**Detailed** by default; also in the **View** menu and **Settings > Appearance**) to show concise summaries, extended photography guidance, or hide the AI-assisted guide. The **Affects:** scope badge indicates what each setting applies to (such as `RAW & JPEG/HEIF`, `Viewfinder only`, or `Movie`), and any local camera help file stays separate on top.
- **Nested options & multi-slot families:** Click any row with sub-pages or slots (`Picture Profile`, `Creative Look`, etc.) to open its detail editor. In **Operation Customize**, click **Compare across modes** to view Custom Key/Dial and Fn Menu slots across Stills, Movie, S&Q, and Playback together. Press **Esc** to step back, use **Compare all in table** to inspect slots side by side, and drag column dividers to resize tables (widths are saved).
- **Appearance, font, & shortcuts:** Switch themes, choose the UI **Font** (`Inter` default, `System UI`, `Ubuntu`, or `Hack`), and view platform-native keyboard shortcuts (`⌘` / `Ctrl`, `F3` / `Shift+F3`, arrows, `Esc`) in **Settings > Appearance**. Use **Reset display & layout defaults…** to reset look and layout settings, or **Reset all preferences…** (desktop) to clear preferences without touching your files, backups, or camera logins.

## Changing values

- **Checked vs view-only settings:** By default, Camset lets you edit settings checked on a real camera. Unchecked or Draft rows open **View only** (or behind **Edit draft anyway…**), with the reason shown underneath.
- **Camera-style visual editors:** Key camera panels mirror the body's own controls across Desktop and Web—including interactive 2D White Balance fine-tune grids with `C.Temp./Filter` Kelvin controls, interactive `640×480` AF frame and Custom box viewfinder canvases, horizontal gauge bars on **Creative Look** and **Picture Profile** ranges, dual-card **Image Quality Settings** and active-codec **Movie / S&Q / Time-lapse** speed readouts, **Custom Key / Dial / My Dial** tables, **DISP / Focus Area Limit / Playback Filter** checklists, and **Time Code / User Bit / Interval Shoot / BULB Timer / File Preview** cards.
- **Unnamed values:** A value labeled like `7 (no name yet)` means the file stores a stored number that has not been matched to a camera menu label yet.
- **Expert & View overrides:** Turn on **View ⏷ > Unlock unverified settings** (or **Expert mode** in **Settings > Editing & Compare**) to unlock view-only rows, unchecked values (**Offer values not checked on the camera yet**), or unmapped records while keeping pre-flight checks active ([Expert mode & web page](advanced-and-web.md)). You can also toggle **Show raw values** directly in **Settings > Appearance**.

## Linked and constrained settings

- **Shared shooting-mode copies:** Settings such as ISO, White Balance, and Picture Profile parameters can keep separate copies for stills and movie while sharing one value when linked. In a camera menu view, editing a row updates other modes that shared its starting value; the row note lists which modes will move. Use the inline **Separate per mode** checkbox (or **Expert mode**) to unlink modes—turning off a separation switch (`Different Set for Still/Mv`) prompts before applying the camera's reset behavior.
- **Paired limits kept in order:** Paired bounds such as ISO Range Limit (lower/upper) and ISO AUTO Minimum/Maximum stay ordered across all copies and memories. Moving one limit past the other pulls the paired limit with it and notes the change in the status bar; out-of-order pairs loaded from disk are flagged before saving.
- **Frame rates and video system:** NTSC and PAL frame-rate lists are filtered to match the system stored in the file header, and mismatched stored values are flagged.

## My Menu

Open **My Menu** to arrange custom pages as shown on the camera: use **Remove**, the reorder arrows, **Change…**, and **Add here…**, or right-click any setting in Edit mode to add it directly.

## Before you save or write

Choosing **Save**, **Save As…**, or **⬆ Write…** opens a pre-flight review listing any unverified or risky edits (**Save As…** stays available on any valid editable open file even before editing):

- Untested, refused, or out-of-system values (NTSC vs PAL)
- Mode copies out of step or paired limits out of order
- Raw/text/Expert-only edits or edits recovered without an original file
- Before a camera write: records already on the camera that differ from the file outside your edits

Use **Revert** on individual items or **Revert all flagged** to keep only verified changes. **Save anyway** or **⬆ Write anyway** proceeds with flagged edits at your own risk.

!!! note "Shared option lists"
    Some settings share a common option list proved on another key or slot ([decision 25](../decisions/0025-a-proof-says-when-its-list-was-lent-by-another-setting.md)). When you edit one, the pre-flight check confirms the option comes from that shared proved list and was not flagged as refused on the camera, while reminding you it was not individually tested on that control.

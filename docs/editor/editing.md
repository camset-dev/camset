# Editing settings

Click any row to inspect its description, applicable shooting modes, memory storage, and valid values. Unsaved edits appear in orange, and **Revert** restores an individual setting. Hold the pointer over most controls for inline help (not available on touch devices).

## Navigating menus

- **Camera menu switcher:** On cameras with per-mode menus (such as Stills, Movie, and S&Q / Time-lapse), pick a mode under **Camera menu:** to see that mode's exact tabs, groups, and rows. The editor opens in the mode the file was saved in; switching menus changes nothing in the file.
- **All settings view:** Click **All settings** at the top of the left menu column to display every group across every tab in one continuous view under collapsible tab headers (matching Compare mode).
- **Camera-exact resting layout & `Camera only` rows:** Groups open with the camera's own rows shown cleanly at the top level, including `Camera only` menu rows that do not live in `CAMSET*.DAT`. Toggle **Show rows the file does not hold** in **Settings > Appearance** (or **Web UI Settings**) to show or hide them.
- **Inline layout toggle:** Switch any group between **As on the camera** (exact menu tree order and nested sub-rows) and **Flat list** directly from the group bar or **Settings > Appearance**.
- **Drilling into options & families:** Click a row with nested options or a multi-slot family (`Picture Profile`, `Creative Look`, etc.) to open its inline sub-page or parameter editor. Inside **Operation Customize**, use **Compare across modes** to inspect Custom Key/Dial and Fn Menu assignments side by side across Stills, Movie, S&Q, and Playback. Press **Esc** to step back to the resting menu view. Use **Expand ⤢** to open all parameters in the main list, **Compare all** / **Compare all in table** to compare all slots side by side, and drag column dividers to resize table columns (widths are remembered across sessions on desktop and web).
- **Keyboard shortcuts:** View the full list (including arrow navigation, `F3`/`Shift+F3` next edit/difference, and `Esc`) in **Settings > Appearance**.
- **Resetting preferences:** Under **Settings > Appearance**, choose **Reset display & layout defaults…** to reset theme, zoom, column widths, and folded sections, or **Reset all preferences…** (in the desktop app) to reset preferences cleanly while keeping open/saved files, backups, and camera logins intact.

## Changing values

- **Proved vs view-only settings:** By default, you can edit only settings verified by differential proofs on the camera. Other settings show **View only** with the reason underneath.
- **Unnamed values:** A label like `7 (no name yet)` means the file holds a code that no camera menu choice wrote during mapping.
- **Expert overrides:** Enable **Expert mode** in **Settings > Editing & Compare** to unlock view-only settings, untested values (`Offer values…`), raw numbers, or unmapped records ([Expert mode & web page](advanced-and-web.md)).

## Linked and constrained settings

- **Shared shooting-mode copies:** Settings such as ISO, White Balance, and Picture Profile parameters can keep separate copies for stills and movie while sharing one value when linked. In a camera menu view, editing a row updates other modes that shared its starting value; the row note lists which modes will move. Use the inline **Separate per mode** checkbox (or **Expert mode**) to unlink modes—turning off a separation switch (`Different Set for Still/Mv`) prompts before applying the camera's reset behavior.
- **Paired limits kept in order:** Paired bounds such as ISO Range Limit (lower/upper) and ISO AUTO Minimum/Maximum stay ordered across all copies and memories. Moving one limit past the other pulls the paired limit with it and notes the change in the status bar; out-of-order pairs loaded from disk are flagged before saving.
- **Frame rates and video system:** NTSC and PAL frame-rate lists are filtered to match the system stored in the file header, and mismatched stored values are flagged.

## My Menu

Open **My Menu** to arrange custom pages as shown on the camera: use **Remove**, the reorder arrows, **Change…**, and **Add here…**, or right-click any setting in Edit mode to add it directly.

## Before you save or write

Choosing **Save As…** or **⬆ Write…** opens a pre-flight review listing any unverified or risky edits:

- Untested, refused, or out-of-system values (NTSC vs PAL)
- Mode copies out of step or paired limits out of order
- Raw/text/Expert-only edits or edits recovered without an original file
- Before a camera write: records already on the camera that differ from the file outside your edits

Use **Revert** on individual items or **Revert all flagged** to keep only verified changes. **Save anyway** or **⬆ Write anyway** proceeds with flagged edits at your own risk.

!!! note "Shared option lists"
    Some settings share a common option list proved on another key or slot ([decision 25](../decisions/0025-a-proof-says-when-its-list-was-lent-by-another-setting.md)). When you edit one, the pre-flight check confirms the option comes from that shared proved list and names no refusal, while reminding you it was not individually tested on that control.

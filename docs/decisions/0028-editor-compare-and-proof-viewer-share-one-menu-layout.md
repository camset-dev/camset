# 28. Full UI parity by default across Desktop Editor, Web Editor, Compare, and Proof Viewer

- **Date:** 2026-11-23; changed 2026-12-25
- **Status:** accepted
- **Area:** Product, UI & Security
- **Rule:** Desktop Editor, Web Editor, Compare, and Proof Viewer share full layout, visual, and interaction parity by default, with explicit exceptions only.

## Context

Camset exposes the same Sony camera menu and settings model across multiple user-facing surfaces: Desktop Editor (`editor/src/pages/`), Web Editor (`editor/web/`), Compare (`editor/src/pages/compare*.rs` and `editor/web/js/compare.js`), Local Proof Viewer (`kit/tools/proof_viewer.{py,html}`), and Public Definition Viewer (`kit/tools/viewer_public.py`).

Earlier revisions of this record listed individual features to keep in sync. That inverted the default: any feature or polish not explicitly enumerated (such as the 4-pane `Tabs | Groups | Items | Detail` layout, active-pane focus bars, or keyboard arrow navigation) silently drifted out of parity across surfaces.

## Decision

1. **Full parity by default:** Every surface shares the same architecture, visual framing, controls, filters, and keyboard interaction model by default — including:
   - The **4-pane Miller-column layout** (`Tabs | Groups | Items | Detail`) on desktop viewports, with the `Camera menu` (`Still | Movie | S&Q`) switcher in the top bar (zero vertical icon slide) and progressive Sony-style independent **3-mode zero-shift left rails** for `Tabs` and `Groups`: **`Pinned open`** (docked open inline), **`Expandable flyout`** (compact rail with floating pixel-aligned flyout on 200 ms hover or arrow-key focus over fixed tracks so neighboring panes never shift — and opening `Tabs` holds `Groups` open side-by-side right beside it without covering `Groups` or breaking hover across the pair), and **`Pinned collapsed`** (locked compact icon/badge rail with a non-shifting focus pill, never popping wide). Defaults: `>= 1440 px` both `Pinned open`; `1100–1439 px` `Tabs` `Pinned collapsed` / `Groups` `Pinned open`; `< 1100 px` both `Pinned collapsed`. Controls: `[█| ]` collapse toggle, `📌` pin toggle, right-click 3-mode menu, and `View ⏷` items, plus automatic proportional `Detail` resizing when the divider is not manually dragged.
   - **Active-pane focus framing and full keyboard navigation:** A 2 px top accent bar on the focused pane, muted selection highlights in inactive panes, and full arrow-key navigation across panes, `Camera menu` (`Stills | Movie | S&Q`) switchers, `Main` tile grids, `My Menu`, and every sidebar entry.
   - **Camera-accurate structure and filter semantics:** Exact camera labels, hierarchy, mode switchers, and master–detail split screens ([decision 30](0030-camera-menu-structure-and-order-match-the-real-camera.md)), with `Show hidden` acting strictly as an in-place visibility filter rather than flattening the layout.
2. **Explicit intentional exceptions only:** A surface may deviate from the shared model *only* where its purpose or platform requires it:

| Surface | Intentional exception | Why |
|---|---|---|
| **Proof Viewer & Public Definition Viewer** | Read-only (no settings editing/saving) and adds an evidence inspector in `Detail`: side-by-side **Action → Result** (`1. Selected in menu (before OK)` → `2. Confirmed on camera (after OK)`) storyboard, clickable parent-menu path bar, opt-in `Compare options` strip, exact cropped menu-body pixel-hash deduplication (`Same screen as …` chips), and a single flat `Audit trail` drawer. | Its purpose is inspecting camera proof evidence, not editing `CAMSET*.DAT` files. |
| **Compare** | Replaces `Groups | Items | Detail` with a multi-column side-by-side diff table and change map while keeping the shared left `Tabs` rail and mode switcher. | Comparing 2+ files/slots side by side requires tabular column alignment. |
| **Desktop Editor** | Native OS file pickers, local USB/LAN helper process management, and window chrome. | Browser security model restricts direct OS dialogs and raw USB access. |
| **Mobile viewports (`<= 760 px`)** | Collapses multi-pane columns into a single-column / accordion flow with no horizontal overflow. | Narrow touch screens cannot fit 4 concurrent panes. |

3. **Enforced on every change:** Per [decision 29](0029-every-fix-sweeps-all-cameras-and-surfaces-and-locks-in-a-check.md), UI work is not complete until every applicable surface is updated together and locked in with automated regression checks (including real-browser checks for Web Editor and Proof Viewer).

*Before 2026-12-25:* this record enumerated individual parity features (menu layout, mode switchers, `Show hidden`, collapsible rails, and focus bars) rather than stating full parity by default with an explicit exceptions table.

## Consequences

- New layout, interaction, or accessibility improvements land across Desktop Editor, Web Editor, and Proof Viewer together instead of creating recurring parity debt.
- Any deliberate difference between surfaces must be justified and recorded in the exceptions table above rather than left as accidental drift.

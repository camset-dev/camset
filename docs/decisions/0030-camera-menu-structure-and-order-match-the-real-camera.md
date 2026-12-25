# 30. Camera menu structure and order match the real camera

- **Date:** 2026-12-22
- **Status:** accepted
- **Area:** Product, UI & Security
- **Rule:** Every application surface displays tabs, groups, rows, and submenus in the exact structure and order of the physical camera's own menu.

## Context

Even after [decision 28](0028-editor-compare-and-proof-viewer-share-one-menu-layout.md) aligned the editor, Compare, and proof viewer onto one layout, real-world checks (such as `Image Quality Settings` dropping to the bottom of `Shooting > Image Quality/Rec` on the `ILCE-1M2`) exposed ordering and structural drift across both the definition pipeline and the UI surfaces:

- **Placement and writer drift:** `guide_tops()` evicted rows whose Help Guide names carry sub-item prefixes (`"Image Quality Settings: File Format"`) or stripped icon badges (`"[APS-C S35] Shooting"`), mixed and Draft reconciliation split single-level rows across hundreds of `row_at[0]` slots, OCR punctuation (`"* Accessibility"`) created duplicate ghost groups, unwalked submenus and checklists grew alphabetically instead of in walked camera order, and Stills/Help-Guide first-occurrence order leaked into `Movie` and `S&Q` without per-mode `row_places`.
- **Layout-engine cursor flushing:** `with_no_record` and `fill_sub_no_records` in both `editor/src/menu_rows.rs` and `kit/camkit/menu_rows.py` used a monotonic forward cursor that flushed intervening blocks ahead of any camera menu entry whose placed `row_at` sat out of position.
- **Per-surface drift:** Blind `seen_placed` filtering hid camera-only and hidden-only groups (such as `ILCE-7M5` `Setup > Area/Date`), Compare skipped `Line::Screen` rows and used Stills-biased ranks in multi-mode unions, the Web `Focus Area Limit` widget lacked the Desktop sort order, and the Proof Viewer put `My Menu` at the bottom instead of right after `Main` and before `Shooting`.

## Decision

1. **Physical camera menu structure is the single source of truth at every level:**
   - **Left-rail tab order:** `Main` (when present), `My Menu` (when present), the camera's own menu tabs (`Shooting`, `Exposure/Color`, `Focus`, `Playback`, `Network`, `Setup`), followed by application-only views (`Memories`, `Other`, `Not in the menus`, `Unmapped records`).
   - **Group order:** Contiguous per-tab groups in camera order, including camera-only groups whose records are unmapped or hidden outside Expert mode.
   - **Row, submenu, and within-row order:** Exact top-row order per mode (using `row_places` wherever `Movie` or `S&Q` reorders rows relative to `Stills`), walked submenu/checklist child order, and canonical within-row multi-record sub-control order.
2. **Identical hierarchy and order across all surfaces:** Desktop Editor (`As on the camera`, `All settings`, Search, `Memories`, CSV export), Web UI, Compare (single-mode and multi-mode union), Local Proof Viewer, and Public Definition Viewer share and enforce the same camera order ([decision 28](0028-editor-compare-and-proof-viewer-share-one-menu-layout.md)), never dropping unmatched, screen-pane, or mode-specific items to the bottom of a group.
3. **Locked in by fleet-wide invariants:** Per [decision 29](0029-every-fix-sweeps-all-cameras-and-surfaces-and-locks-in-a-check.md), automated tests verify monotone camera menu ordering, contiguous groups, non-shattered rows, OCR-clean group names, public-only writer idempotency across all shipped definitions, and cross-surface layout parity.

## Consequences

- Future camera mappings, Draft layers, and UI views inherit strict camera-order checks automatically; regressions fail CI before merge.
- Intentional ordering differences between `Stills`, `Movie`, and `S&Q` are recorded explicitly via `row_places` rather than flattened into a single lossy order.

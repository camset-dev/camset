# 28. Editor, Compare, and proof viewer share one menu layout

- **Date:** 2026-11-23
- **Status:** accepted
- **Rule:** The editor, Compare, and proof viewer share one menu layout and mode switchers, and a proof item opens on one confirmation screen (`after OK`).

## Context

The editor, Compare view, and proof viewer all show the camera's settings, yet drifted in structure and presentation:

- **Menu layout and mode parity:** The editor uses `camera.menus` and per-menu `row_places` to present `Stills`, `Movie`, and `S&Q` menu tabs and hierarchies, while the proof viewer grew its own flat grouping without `Stills` / `Movie` / `S&Q` mode switchers and with internal `Setting.name` strings that sometimes differ from the camera's own labels.
- **Two-pane camera screens:** Menus whose right-hand options depend on a scrollable left-hand selector (such as `Focus Area` or similar multi-selection sub-menus) cannot be represented clearly in a single flat vertical column.
- **Proof viewer confirmation vs audit frames:** For each proved option, the prover captures both a `before OK` (`option lit`) shot and an `after OK` shot so reviewers can still tell which option was chosen when the camera truncates post-OK rows. Showing both frames plus extra runs (`On the way`, `By hand`, `Changed`) side by side when clicking an item makes routine proof browsing noisy.

## Decision

1. **Parity across editor, Compare, and proof viewer:** All three views organize settings using the same camera-accurate menu tabs, groups, hierarchy, row ordering, and camera labels from `row` / `row_places`, and the proof viewer provides `Stills` / `Movie` / `S&Q` mode switchers matching the editor. Internal `Setting.name` keys remain unique identifiers where needed, while user-visible menu navigation follows the camera's menu labels.
2. **Master–detail layout for complex two-pane screens:** Multi-pane menus with a left category/slot list and right option panel (such as `Focus Area`) use an industry-standard master–detail (split-view) layout rather than flattening nested options into one column.
3. **One default confirmation screen in the proof viewer:** Clicking a setting row or option in the proof viewer opens on the single confirmation screenshot (`after OK`) by default. Supplementary audit evidence (`before OK` / `option lit`, intermediate `On the way` frames, `By hand`, `Changed`, and extra runs) remains available behind clearly labeled collapsed disclosures instead of cluttering the default view.

## Consequences

- Future UI work on `editor/` and `kit/tools/proof_viewer.{py,html}` keeps menu layout, mode switching, and labels synchronized rather than introducing view-specific trees or proof-only naming.
- Proof runs continue capturing both `before OK` and `after OK` verification frames on the camera while presenting only the single confirmation screenshot by default in the viewer.

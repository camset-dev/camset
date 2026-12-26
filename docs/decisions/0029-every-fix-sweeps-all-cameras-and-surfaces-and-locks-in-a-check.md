# 29. Every fix sweeps all cameras and surfaces and locks in a check

- **Date:** 2026-12-16
- **Status:** accepted
- **Area:** Engineering Process & Releases
- **Rule:** Every fix sweeps all camera definitions, twin implementations, UI surfaces and OS targets for the same defect, and adds a regression check.

## Context

Bugs are usually reported on one camera body, in one view, or on one operating system, while their root cause sits across sibling definitions or parallel code paths:

- **Across camera definitions:** Camset ships 16 camera definitions (camera-verified, partly verified, and preliminary Drafts). A layout, writer, layering, or mode-copy defect noticed while inspecting one body (such as `ILCE-1M2` or `ILCE-7M5`) often affects `ILCE-7RM5` or the 13 Draft definitions in the exact same way.
- **Across views, twin implementations, and platforms:** A menu, widget, or camera-link fix applied only to the Desktop Editor (`editor/src/pages/`) can leave the Web Editor (`editor/src/web/`), Compare (`editor/src/pages/compare*.rs`), the Public Definition Viewer (`kit/tools/viewer_public.py`), or the local Proof Viewer (`kit/tools/proof_viewer.py` and `kit/tools/proof_viewer.html`) out of step ([decision 28](0028-editor-compare-and-proof-viewer-share-one-menu-layout.md)); likewise, Rust `editor/src/menu_rows.rs` and Python `kit/camkit/menu_rows.py`, C++ `kit/probe/camset_probe.cpp` and `kit/link/camlink.cpp`, and macOS / Windows / Linux packaging share parallel logic.
- **Recurrence without ratcheting checks:** Fixing the immediate symptom without an automated test covering the full fleet or every shared surface lets the same class of defect return when definitions are regenerated or another camera is added.

## Decision

Every bug fix follows horizontal variant analysis (*yokoten*) across three steps before it is considered done:

1. **Sweep all camera definitions:** When a defect is found on one camera (in `data/`, `kit/writer/`, `kit/tools/layer_definition.py`, or `editor/definitions/`), check every shipped definition for the same condition and fix the shared writer/pipeline rule and affected definitions together — while holding strictly to [decision 6](0006-no-hand-made-settings-files.md) and [decision 20](0020-the-editor-holds-no-camera-facts.md) (never inventing unproved camera values or bytes where physical camera proof is required).
2. **Sweep every parallel surface, twin implementation, and OS target:**
   - **UI surfaces:** Desktop Editor, Web Editor, Compare, Public Definition Viewer, and local Proof Viewer ([decision 28](0028-editor-compare-and-proof-viewer-share-one-menu-layout.md)).
   - **Twin code paths:** Rust `editor/src/menu_rows.rs` ↔ Python `kit/camkit/menu_rows.py`, C++ `kit/probe/camset_probe.cpp` ↔ `kit/link/camlink.cpp`, and embedded vs repo-built helper sources.
   - **Operating systems:** macOS, Windows, and Linux (shortcuts, paths, process/device handling, and installers).
3. **Lock in an automated regression or fleet-wide invariant check:** Add or extend an automated test (`cargo test` and/or `pytest`) that fails without the fix. Wherever the rule applies across models or menus, write the assertion as a **fleet-wide invariant** over all shipped definitions and camera menus rather than testing only the single camera where the bug was reported.

## Consequences

- Bug fixes take slightly wider initial inspection in exchange for eliminating piecemeal "whack-a-mole" follow-up fixes across the remaining 15 cameras or sibling views.
- Fleet-wide invariant tests (`kit/tests/test_definition*.py`, `kit/tests/test_proof_viewer.py`, `editor/src/pages/menu_tests.rs`) ratchet quality upward automatically for every new camera mapping added later.

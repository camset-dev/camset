# 33. Safe editing boundaries, pre-flight checks, and Expert mode

- **Date:** 2026-12-25
- **Status:** accepted
- **Area:** Product, UI & Security
- **Rule:** The editor edits only camera-proved settings by default, verifies writes with backup and read-back, and gates riskier overrides in Expert mode.

## Context

A malformed or unproved change in a Sony `CAMSET*.DAT` file can be rejected by the camera, silently alter unrelated modes, or trigger a restart loop ([decision 6](0006-no-hand-made-settings-files.md)). At the same time, contributors and advanced owners legitimately need controlled access to off-menu records, unproved Draft settings, raw values, and fast-write options. Those two needs conflict unless conservative defaults and explicit opt-in overrides are separated cleanly.

## Decision

The Desktop Editor and Web Editor enforce one safety model across every camera ([decision 28](0028-editor-compare-and-proof-viewer-share-one-menu-layout.md)):

1. **Camera-proved editing by default:** Outside Expert mode, only settings proved on that exact model and firmware (including options from a proved shared list per [decision 25](0025-a-proof-says-when-its-list-was-lent-by-another-setting.md)) are editable. Draft definitions and files from unchecked firmware open view-only with an explicit unlock prompt (**Edit draft anyway…** / **Edit anyway…**). Unsupported models and built-in sample files can never be written to a real camera.
2. **Pre-flight review before Save and Write:** Choosing **Save**, **Save As…**, or **⬆ Write…** surfaces a pre-flight review flagging untested, refused, or out-of-system values (NTSC vs PAL), split shooting-mode copies, out-of-order paired limits, raw/Expert edits, and live camera drift outside the user's changes, with one-click **Revert** / **Revert all flagged**.
3. **Verified camera writes by default (`editor/src/camera/write.rs`):** Every write first downloads the camera's live settings, compares records, saves a pre-write backup snapshot for **↩ Put the camera back**, uploads the edited file, and reads the camera back after reboot to confirm every record matches. If the live read fails, nothing is sent.
4. **Risky overrides gated behind Expert mode:** Unproved/view-only unlocks, off-menu/internal records, unmapped records ([decision 27](0027-what-unmapped-means-and-what-stays-private.md)), raw numeric edits, unchecked values, skipping the pre-write read/backup, and skipping post-write read-back verification all default to off and live behind granular toggles under **Settings > Editing & Compare > Expert mode**.
5. **No overwrite of the source file:** **Save As…** chooses the next free `CAMSET*.DAT` name rather than overwriting an untouched card backup.

## Consequences

- Everyday photographers get guardrails that prevent accidental unproved writes, NTSC/PAL mismatches, and lost backups.
- Advanced owners and mappers keep full inspection and override capabilities through explicit, visible Expert mode toggles without weakening the defaults.

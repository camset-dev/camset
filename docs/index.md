# Camset

Camset opens Sony camera settings backup files (`CAMSET*.DAT`) so you can review every option by its camera menu name, compare slots and shooting modes, and save changes back to your card or directly to the camera.

- **Photographers:** Start with the [Editor guide](editor/getting-started.md), or open a file immediately in your browser with the zero-install [browser viewer](viewer/) (nothing leaves your computer).
- **Camera mappers & contributors:** Follow the [Quick start](QUICKSTART.md) and [Mapping playbook](REMAPPING_PLAYBOOK.md), or inspect the [File format](formats/index.md) and [Data schemas](DATA_CONTRACTS.md).

![Camset Editor: the Main page of the built-in sample, its tiles and settings, with four edits marked in orange](images/editor-main.png)

!!! warning "At your own risk"

    --8<-- "README.md:warning"

## Supported cameras

| Camera | Firmware | Status |
| --- | --- | --- |
| ILCE-1M2 (α1 II) | 4.00 | **Verified** — 2,344 settings named (2,087 proved on camera). See [ILCE-1M2 notes](models/ILCE-1M2_fw4.00.md) and [Status](STATUS.md). |
| ILCE-7M5 (α7 V) | 2.00 | **Verified** — 1,778 settings proved on camera. See [ILCE-7M5 notes](models/ILCE-7M5_fw2.00.md) and [Status](STATUS.md). |
| DSC-RX1RM3 (RX1R III) | 1.00 | **Partly verified** — 1,203 settings proved on camera (camera-only; remaining menus unmapped yet). See [DSC-RX1RM3 notes](models/DSC-RX1RM3_fw1.00.md) and [Status](STATUS.md). |
| ILCE-1 (α1) | 4.00 | **Partly verified** — 388 settings proved on camera; remaining Draft settings stay view-only outside Expert mode. See [ILCE-1 notes](models/ILCE-1_fw4.00.md) and [Status](STATUS.md). |
| ILCE-7RM5 (α7R V) | 4.00 | **Partly verified** — 311 settings proved on camera; remaining Draft settings stay view-only outside Expert mode. See [ILCE-7RM5 notes](models/ILCE-7RM5_fw4.00.md) and [Status](STATUS.md). |
| 12 Draft models (`ILCE-6700`, `ILCE-7CM2`, `ILCE-7CR`, `ILCE-7M4`, `ILCE-7SM3`, `ILCE-9M3`, `ILME-FX2`, `ILME-FX3`, `ILME-FX3A`, `ILME-FX30`, `ZV-E1`, `ZV-E10M2`) | Bundled draft firmware (see [Status](STATUS.md)) | **Draft (unverified)** — bundled with scrubbed sample files; open view-only with an automatic popup and optional **Edit draft anyway…** unlock on Desktop and Web UI. See [Status](STATUS.md) for per-camera counts. |

To add another Sony body, check SDK compatibility in [Check the body](QUICKSTART.md#check-the-body) and follow the [Mapping playbook](REMAPPING_PLAYBOOK.md).

## Get started

Download the editor from the [Releases page](https://github.com/camset-dev/camset/releases) (macOS Apple silicon `.dmg`, Linux `.tar.gz`, Windows 64-bit `.exe` installer and portable `.zip`, plus the offline [camset-viewer.html](https://github.com/camset-dev/camset/releases/latest/download/camset-viewer.html)). See [Installing the editor](editor/getting-started.md#installing-the-editor) for installation and checksum verification steps.

1. **Save a backup on the camera:** `MENU > Setup > Reset/Save Settings > Save/Load Settings > Save` writes `CAMSET*.DAT` to `PRIVATE/SONY/CAMSET`. Keep an untouched copy on your computer.
2. **Open and edit:** Compare files or memories, change settings, and **Save As…** under a new name (or use **Explore a sample** to try the editor first).
3. **Load back:** Copy the new `.DAT` file to `PRIVATE/SONY/CAMSET` and run `Save/Load Settings > Load` on the camera, or write directly via USB/network ([Camera link](editor/camera-link.md)). See [Getting started](editor/getting-started.md) for details.

**Code signing status:** Downloads are not code-signed yet while the project reapplies with SignPath Foundation ([Code signing policy](CODE_SIGNING_POLICY.md)).

## How settings are proved

The mapping kit changes one setting at a time on a connected camera, captures the menus, downloads `CAMSET*.DAT` before and after, and records which bytes moved. Proof details stay private with the camera owner; only verified names, menu positions, and option lists are published. A local [proof viewer](QUICKSTART.md#the-proof-viewer) lets mappers audit every option beside the camera's own screens:

![The proof viewer's Menu view: the Shooting tab's Image Quality/Rec group with nested rows, camera menu switcher, and the camera's own screens for JPEG/HEIF Switch](images/proof-viewer-menu.png)

To map your own camera, clone the repository, open an AI coding agent, and ask it to `"read AGENTS.md and map my camera"` (see [Map your camera](https://github.com/camset-dev/camset#map-your-camera) and [Kit architecture](KIT_PLAN.md)).

## Documentation map

- **Editor (photographers):** [Getting started](editor/getting-started.md) · [Editing](editor/editing.md) · [Memories](editor/memories.md) · [Compare](editor/compare.md) · [Camera link](editor/camera-link.md) · [Expert mode & web UI](editor/advanced-and-web.md) · [Backups & recovery](editor/backups-and-recovery.md)
- **Map a camera:** [Quick start](QUICKSTART.md) · [Mapping playbook](REMAPPING_PLAYBOOK.md) · [Windows & Linux setup](PORTING.md)
- **Reference:** [Status](STATUS.md) · [File format](formats/index.md) · [Memory map](MEMORY_MAP.md) · [Data files & schemas](DATA_CONTRACTS.md) · [ILCE-1M2 notes](models/ILCE-1M2_fw4.00.md) · [ILCE-7M5 notes](models/ILCE-7M5_fw2.00.md) · [Kit architecture](KIT_PLAN.md) · [Decisions](decisions/index.md) · [Releasing](RELEASING.md) · [Contributing](https://github.com/camset-dev/camset/blob/main/CONTRIBUTING.md)

## Version

0.7.6 (released 2027-01-01; 0.1.0 is withdrawn). See the [changelog](https://github.com/camset-dev/camset/blob/main/CHANGELOG.md).

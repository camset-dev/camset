# Camset

Camset opens Sony camera settings files (`CAMSET*.DAT`), displays settings under the camera's own menus, compares files and memories, and saves modified files back to a memory card or directly to the camera.

- **Everyday photographers:** Start with the [Editor guide](editor/getting-started.md), or open a file right now in the zero-install browser [definition viewer](viewer/) (your file stays on your computer).
- **Camera mappers & developers:** Start with the [Quick start](QUICKSTART.md) and [Mapping playbook](REMAPPING_PLAYBOOK.md), or inspect the [File format](formats/index.md) and [Data schemas](DATA_CONTRACTS.md).

![Camset Editor: the Main page of the built-in sample, its tiles and settings, with four edits marked in orange](images/editor-main.png)

!!! warning "At your own risk"

    --8<-- "README.md:warning"

## Supported cameras

| Camera | Firmware | Status |
| --- | --- | --- |
| ILCE-1M2 (a1 II) | 4.00 | Over 2,100 settings named (about 1,900 proved on camera). See [Status](STATUS.md) for exact counts. |

To add another Sony body, check SDK compatibility in [Check the body](QUICKSTART.md#check-the-body) and follow the [Mapping playbook](REMAPPING_PLAYBOOK.md).

## Get started

Download the editor from the [Releases page](https://github.com/camset-dev/camset/releases) (macOS Apple silicon `.dmg`, Linux `.tar.gz`, Windows 64-bit `.exe` installer and portable `.zip`, plus the offline [camset-viewer.html](https://github.com/camset-dev/camset/releases/latest/download/camset-viewer.html)). See [Use the editor](https://github.com/camset-dev/camset#use-the-editor) and [Check a download](https://github.com/camset-dev/camset#check-a-download) for installation and checksum/attestation verification steps.

1. **Save a backup on the camera:** `MENU > Setup > Reset/Save Settings > Save/Load Settings > Save` writes `CAMSET*.DAT` to `PRIVATE/SONY/CAMSET`. Keep an untouched copy on your computer.
2. **Open and edit:** Compare files or memories, change settings, and **Save As…** under a new name (or use **Explore a sample** to try the editor first).
3. **Load back:** Copy the new `.DAT` file to `PRIVATE/SONY/CAMSET` and run `Save/Load Settings > Load` on the camera, or write directly via USB/network ([Camera link](editor/camera-link.md)). See [Getting started](editor/getting-started.md) for details.

**Code signing status:** Downloads are not code-signed yet while the project reapplies with SignPath Foundation ([Code signing policy](CODE_SIGNING_POLICY.md)).

## How settings are proved

The mapping kit changes one setting at a time on a connected camera, captures the menus, downloads `CAMSET*.DAT` before and after, and records which bytes moved. Proof details stay private with the camera owner; only verified names, menu positions, and option lists are published. A local [proof viewer](QUICKSTART.md#the-proof-viewer) lets mappers audit every option beside the camera's own screens:

![The proof viewer's Menu view: the Playback tab, the Playback Target group's rows, and the chosen row's two values, each proved, with the camera's screen that proved the first](images/proof-viewer-menu.png)

To map your own camera, clone the repository, open an AI coding agent, and ask it to `"read AGENTS.md and map my camera"` (see [Map your camera](https://github.com/camset-dev/camset#map-your-camera) and [Kit architecture](KIT_PLAN.md)).

## Documentation map

- **Editor (photographers):** [Getting started](editor/getting-started.md) · [Editing](editor/editing.md) · [Memories](editor/memories.md) · [Compare](editor/compare.md) · [Camera link](editor/camera-link.md) · [Expert mode & web UI](editor/advanced-and-web.md) · [Backups & recovery](editor/backups-and-recovery.md)
- **Map a camera:** [Quick start](QUICKSTART.md) · [Mapping playbook](REMAPPING_PLAYBOOK.md) · [Windows & Linux setup](PORTING.md)
- **Reference:** [Status](STATUS.md) · [File format](formats/index.md) · [Memory map](MEMORY_MAP.md) · [Data files & schemas](DATA_CONTRACTS.md) · [ILCE-1M2 notes](models/ILCE-1M2_fw4.00.md) · [Kit architecture](KIT_PLAN.md) · [Decisions](decisions/index.md) · [Releasing](RELEASING.md) · [Contributing](https://github.com/camset-dev/camset/blob/main/CONTRIBUTING.md)

## Version

0.3.0 (released 2026-11-22; 0.1.0 is withdrawn). See the [changelog](https://github.com/camset-dev/camset/blob/main/CHANGELOG.md).

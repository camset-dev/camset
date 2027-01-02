# Camset

[![Release](https://img.shields.io/github/v/release/camset-dev/camset)](https://github.com/camset-dev/camset/releases) [![Downloads](https://img.shields.io/github/downloads/camset-dev/camset/total)](https://github.com/camset-dev/camset/releases) [![Editor CI](https://github.com/camset-dev/camset/actions/workflows/editor-ci.yml/badge.svg)](https://github.com/camset-dev/camset/actions/workflows/editor-ci.yml)

**Camset opens, compares, and edits Sony camera settings backup files (`CAMSET*.DAT`)** saved from `MENU > Setup > Reset/Save Settings > Save/Load Settings` — no Sony software required. It has two parts: the **Camset Editor** app (desktop + phone/tablet web UI) and the **mapping kit** that verifies settings on real cameras.

![Camset Editor: the Main page of the built-in sample, its tiles and settings, with four edits marked in orange](docs/images/editor-main.png)

To inspect a settings file in your browser with nothing to install, open the [browser viewer](https://camset-dev.github.io/camset/viewer/) (files stay local on your computer). Every release also includes an offline single-file copy, [camset-viewer.html](https://github.com/camset-dev/camset/releases/latest/download/camset-viewer.html).

## Use the editor

Download the latest release from the [Releases page](https://github.com/camset-dev/camset/releases):

- **macOS** (Apple silicon): Open the `.dmg` and drag **Camset Editor** into Applications. Because releases are ad-hoc signed and not notarized, macOS Gatekeeper reports a downloaded copy as *"damaged and can't be opened"* until you clear its download quarantine flag in Terminal: `xattr -dr com.apple.quarantine "/Applications/Camset Editor.app"` (if macOS still prompts on first launch, use **System Settings > Privacy & Security > Open Anyway**; macOS 14 and earlier: right-click > **Open**).
- **Linux:** Unpack the tarball and run `sh install.sh` inside the folder to install per-user without root.
- **Windows** (10 or 11, 64-bit): Run the per-user installer `camset-editor-<version>-windows-x64-setup.exe` (no admin rights needed; updates in place), or unpack the portable zip `camset-editor-<version>-windows-x64.zip` and run `camset_editor.exe`. Neither touches [your own files](docs/editor/backups-and-recovery.md#what-the-editor-keeps-on-this-computer). Because binaries are not code-signed yet ([code signing policy](https://camset-dev.github.io/camset/CODE_SIGNING_POLICY/)), SmartScreen prompts on first run (**More info > Run anyway**), and Smart App Control blocks unsigned apps where enabled.

**Quick start (3 steps):**
1. On the camera, run `Save/Load Settings > Save` to write `CAMSET*.DAT` into `PRIVATE/SONY/CAMSET`, and copy an untouched backup onto your computer.
2. Open the `.DAT` file in Camset Editor (or click **Explore a sample** to try any of the 16 bundled cameras), make edits, and **Save As…** under a new name.
3. Copy the new file back to `PRIVATE/SONY/CAMSET` and run `Save/Load Settings > Load` on the camera (or read/write directly over USB/network with [The camera link](docs/editor/camera-link.md)). See [Getting started](docs/editor/getting-started.md).

### Check a download

Every release includes `SHA256SUMS` with SHA-256 checksums for every package and the viewer:

- **macOS:** `shasum -a 256 -c --ignore-missing SHA256SUMS`
- **Linux:** `sha256sum -c --ignore-missing SHA256SUMS`
- **Windows (PowerShell):**

  ```powershell
  $f = "camset-editor-<version>-windows-x64-setup.exe"; (Get-FileHash $f -Algorithm SHA256).Hash -eq ((Get-Content SHA256SUMS | Where-Object { $_.EndsWith("  $f") }) -split ' ')[0]
  ```

To verify GitHub build provenance using [gh](https://cli.github.com/) (`gh auth login`):

```sh
gh attestation verify <file> --repo camset-dev/camset --signer-workflow camset-dev/camset/.github/workflows/editor-release.yml
```

Add `--source-ref refs/tags/v<version>` to pin a specific release tag.

## Warning

<!-- --8<-- [start:warning] -->
**Write edited files at your own risk.** Always keep an untouched backup saved directly by your camera on your card and computer. Unchecked edits outside Camset's verified settings can cause the camera to refuse values, change settings unexpectedly, or enter a restart loop until reset via Initialize (which also clears memories, network logins, and FTP profiles).

Camset is an independent open-source project and is not affiliated with or endorsed by Sony.
<!-- --8<-- [end:warning] -->

Recovery steps if needed: [If the camera restarts over and over](docs/editor/backups-and-recovery.md#if-the-camera-restarts-over-and-over).

## What the editor does

- Displays every setting by name under the camera's own tabs, mode menus, and sub-screens (`Camera only` rows included), with aligned aperture/shutter/ISO stop scales.
- Manages registered **Memories** by shooting mode (Stills 1–3, Movie, S&Q, Time-lapse), with `Mode-Dial Presets` cards (`Load into Live` / `Save Live Here`), a focused `Live` vs. slot inspector, and `Compare all slots in Compare ↗`.
- Compares files, memory banks, and **Shooting Modes** (`Still | Movie | S&Q`) in one unified **Compare** matrix with 1-click **Presets**, editable File A and File B, and 3-way merge (`Base`).
- Never overwrites opened files, keeps automatic originals and pre-write backups, and recovers unsaved edits after a crash.
- Reads and writes cameras directly over USB or Wi-Fi/LAN through the local camera link program (`camset_probe`), with read-only link health checks.
- Serves an optional password-protected web UI for phones and tablets over the local network.

## Supported cameras

- **Camera-verified definitions (`Verified`):** Mapped directly on a physical camera with the kit — currently
  **ILCE-1M2 (α1 II), firmware 4.00** and **ILCE-7M5 (α7 V), firmware 2.00**; settings may be edited directly (unmapped
  records appear only in Expert mode).
- **Partly verified (`mixed`):** **DSC-RX1RM3 (RX1R III), firmware 1.00** (1,203 camera-proved settings, camera-only),
  **ILCE-1 (α1), firmware 4.00** (388 settings proved on camera; remaining Draft settings stay view-only outside
  Expert mode), and **ILCE-7RM5 (α7R V), firmware 4.00** (311 settings proved on camera; remaining Draft settings stay
  view-only outside Expert mode).
- **Draft / unverified definitions (`Draft`):** Preliminary definitions not yet verified option-by-option on hardware, bundled for **ILCE-6700** (2.00), **ILCE-7CM2** (2.01), **ILCE-7CR** (2.01),
  **ILCE-7M4** (6.02), **ILCE-7SM3** (5.01), **ILCE-9M3** (4.00), **ILME-FX2** (1.01),
  **ILME-FX3** (7.02), **ILME-FX3A** (2.02), **ILME-FX30** (6.01), **ZV-E1** (2.02), and **ZV-E10M2** (1.02). Draft files open **view-only by default** and show an automatic explanation popup so you can review before clicking **Edit draft anyway…** (Desktop and Web UI).
- **Self-mapped cameras:** Load immediately via **Add definition…**; contributed definitions ship in the next release.
- **Other firmware or models:** Another firmware on a known model opens view-only using the nearest layout with an automatic popup (unlock matching fields via **Edit anyway…**); unknown models open view-only.
- **Sample `.DAT` files:** Bundled as scrubbed camera-written sample files (file name prefix `DSC`, never synthetic) alongside all 17 camera definitions (`ILCE-1M2`, `ILCE-7M5`, `DSC-RX1RM3`, `ILCE-7RM5`, `ILCE-1`, and all 12 Draft cameras) so you can explore the editor right away (never load a sample file onto a real camera; see [decision 6](docs/decisions/0006-no-hand-made-settings-files.md) and `kit/tools/make_sample.py`).

## Map your camera

To add support for another Sony camera with an AI coding agent, you need a Sony SDK-supported camera, Sony's Camera Remote SDK zip, a macOS/Linux/Windows 11 PC with USB-C, and a vision-language model ([what you need](docs/QUICKSTART.md#what-you-need), [choosing a reader](docs/QUICKSTART.md#choosing-a-reader)).

Clone the repository, start your agent, and ask it to `"read AGENTS.md and map my camera"`. Before unattended mapping batches, run `kit/tools/preflight.py` (verifies charging/external power, confirms `Auto Power OFF Temp.`, checks thermal status, and asks about headphones for audio rows) and launch `kit/tools/unattended.py` (which uses statistical reduced proving by default via `--profile reduced`, with `--profile full` optional). At the end, load your `editor/definitions/<model>_fw<fw>.json` immediately via **Settings > Camera support & web page > Add definition…**, and submit a PR ([CONTRIBUTING](CONTRIBUTING.md)). Local runs also generate a [proof viewer](docs/QUICKSTART.md#the-proof-viewer) (`kit/tools/proof_viewer.py --open`) showing each value beside its camera screenshots:

![The proof viewer's Menu view: the Shooting tab's Image Quality/Rec group with nested rows, camera menu switcher, and the camera's own screens for JPEG/HEIF Switch](docs/images/proof-viewer-menu.png)

![The proof viewer's File layout view: the file's structure, the bytes with Focus Mode (0x037b) lit, the proved share of the file, and the record's decode](docs/images/proof-viewer-layout.png)

## Develop

Requires Python 3.11–3.14 and stable Rust (`rustup.rs`). With Sony's SDK zip in `kit/sdk/`, run `python3 kit/setup.py` ([QUICKSTART](docs/QUICKSTART.md)). Without the SDK (for editor and docs development):

```sh
python3.11 -m venv .venv && .venv/bin/pip install -r kit/requirements.txt   # or python3.12 to python3.14
.venv/bin/pip install --no-deps --require-hashes -r kit/requirements-rapidocr.txt
.venv/bin/python -m pytest -n auto -q kit/tests  # kit tests (camera-run tests skip without runs/)
(cd editor && cargo test --release --locked)     # editor tests
(cd editor && cargo run --release)               # run the editor
.venv/bin/pre-commit install                     # install commit hooks
.venv/bin/pre-commit run --all-files             # run all hooks manually
.venv/bin/python kit/tools/verify_ci.py          # full local CI parity before pushing or releasing
.venv/bin/zensical serve                         # preview docs site at http://127.0.0.1:8000
```

Linux requires windowing libraries: `sudo apt-get install libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libwayland-dev`. Web JS tests require `node`. Packaging scripts live in `editor/packaging/` (`build_macos_app.sh`, `build_linux.sh`, and Windows Inno Setup rules in [RELEASING](docs/RELEASING.md#installers)); see [PORTING](docs/PORTING.md) for cross-platform setup. Every fact has one source ([decision 14](docs/decisions/0014-one-source-per-fact.md)).

## The camera helper

Camset Editor opens, compares, and saves `.DAT` files without any Sony software. Talking to a camera directly uses `camset_probe` (`kit/probe/`), which you build locally after accepting Sony's terms and dropping Sony's [Camera Remote SDK](https://support.d-imaging.sony.co.jp/app/sdk/l/index.php) zip into `kit/sdk/` (`python3 kit/setup.py`). Release packages never bundle Sony's SDK ([Sony's terms](docs/RELEASING.md#sony-camera-remote-sdk-terms)). Note Sony's SDK terms regarding camera warranty outside listed regions.

## Repository layout

| Folder | Contents |
| --- | --- |
| `editor/` | Rust/egui application and bundled `definitions/` (`<model>_fw<fw>.json` + `.DAT`; [decision 20](docs/decisions/0020-the-editor-holds-no-camera-facts.md)). |
| `kit/` | Mapping kit: scan, crawl, prove, and writer pipelines, `camkit/`, `provers/`, `tools/`, and C++ SDK tools (`link/`, `probe/`). |
| `data/` | Published per-camera findings ([what a mapping delivers](docs/DATA_CONTRACTS.md#what-a-mapping-delivers)). |
| `docs/` | Zensical documentation site (`mkdocs.yml`), Kaitai `.ksy` specs (`docs/formats/`), and architecture decisions (`docs/decisions/`). |
| `schemas/` | JSON Schemas for definitions, scopes, and data files. |
| `private/` | Git-ignored local config, private evidence, and camera backups ([decision 18](docs/decisions/0018-one-public-codebase-with-a-private-overlay.md)). |
| `runs/` | Git-ignored local logs, captured frames, and proof viewers ([Where the runs go](docs/QUICKSTART.md#where-the-runs-go)). |

## Licence

MIT ([LICENSE](LICENSE)). Editor packages include crate and font licences in `THIRD_PARTY_LICENSES.html` (`cargo about`, `editor/about.toml`).

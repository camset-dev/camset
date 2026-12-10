# Briefing for an AI agent

Camset reads, compares and edits Sony camera settings files (`CAMSET*.DAT`): the Camset Editor (`editor/`) shows
every setting in a file by name, and the mapping kit (`kit/`) proves on the camera what each record holds. The editor
knows a camera through its definition, a file the kit writes once it has mapped it; it ships with 16 camera definitions: 2 camera-verified (ILCE-1M2 fw 4.00 and ILCE-7M5 fw 2.00), 1 partly verified (ILCE-7RM5 fw 4.00), and 13 preliminary Draft definitions.

## What you will do

Map the owner's camera (the owner is the person whose camera it is, whom you work with) with the kit, and talk them through it. Check the body first, then scan its menus, crawl every
row read-only, prove each option on the camera (choose it, download the file, see which records changed; passes 1 to 3) and report:
the order is the playbook's [section 7](docs/REMAPPING_PLAYBOOK.md#7-order-of-work), and "done" is its
[section 15](docs/REMAPPING_PLAYBOOK.md#15-what-done-looks-like). The evidence (frames, downloads, `proofs.jsonl`, the
report, and the proof viewer, `kit/tools/proof_viewer.py`, which shows the owner each value beside the camera's own
screens and exists only where the kit has run) stays in `runs/`, never part of the submission. What is learned goes
into `data/<model>_fw<fw>/` ([the files and how each is made](docs/DATA_CONTRACTS.md#what-a-mapping-delivers),
[their shapes](docs/DATA_CONTRACTS.md)), with the notes the playbook's "What you deliver" names.
The last step is the camera's own definition: `kit/schema_update.py --write`,
with the owner's camera the one the kit works on, writes `editor/definitions/<model>_fw<fw>.json`
([decision 19](docs/decisions/0019-definitions-are-files-one-per-model-and-firmware.md)), never another camera's, lean:
how, when and in which run each thing was proved goes into `private/evidence/<model>_fw<fw>.json`, which stays with
the owner ([decision 16](docs/decisions/0016-the-owner-s-values-never-reach-the-schema-or-the-docs.md)); the
pre-commit hook never writes a definition. The owner then opens their files with it the same day, with no new editor:
Settings > Camera support & web page > Add definition… in the editor.

## Rules that are never broken

Each rule below is its decision record's Rule line, written here by `kit/tools/build_docs.py`; the record says why and
how the kit holds to it. They are the defaults for every camera. How an owner allows more on their own camera, what the
maintainer allowed on theirs, and the kit's own rules beside these are in the playbook's
[section 1](docs/REMAPPING_PLAYBOOK.md#1-rules-that-are-never-broken); never assume an allowance: ask the owner, and
the default is no. When a rule and progress conflict, stop and ask the owner.

<!-- the rules: written by kit/tools/build_docs.py from the records in docs/decisions/ marked "Never broken", each its record's Rule line; edit those -->

- Audio output settings (beeps, audio signals, volume, speaker, headphone and monitoring levels) are changed remotely only with headphones plugged in or explicit `--allow-audio` / `--headphones` owner consent, and the Screen Reader only as [decision 3](docs/decisions/0003-the-screen-reader-only-with-headphones-in.md) says; active flash triggers (`Test Flash`, `Modelling`) and hardware sensor, shutter or lens actions (`Cleaning Mode`, `Sensor Cleaning`, `Pixel Mapping`, `Auto Pixel Mapping`, `Anti-dust Function`, `Preset Focus/Zoom`) stay blocked remotely. Harmless menu-only settings (flash mode, wireless flash, red-eye, illuminator, tally lamps, video light, Pre-AF, Eye-Start AF, Shutter When Pwr OFF, SteadyShot, monitor brightness, Auto Power OFF Temp., cooling fan) open normally. The one picture for the Playback rows is taken only on the owner's word, which they type themselves at their own terminal to `kit/tools/take_picture.py`, never an agent for them ([decision 2](docs/decisions/0002-nothing-that-makes-sound-light-or-motion-is-changed-remotely.md)).
- The camera's Screen Reader is changed remotely only with headphones in and its volume at the lowest first, and only with the owner's word each time: turned On only so, its other settings changed with it Off, and the owner's value put back last ([decision 3](docs/decisions/0003-the-screen-reader-only-with-headphones-in.md)).
- Never format or delete a card. The one exception is a camera whose owner has written a dated owner decision in its reviewed scope (so far the maintainer's a1 II): it names the row by its path, and only a `kit/drive.py --owner --confirm` run's armed last press opens or confirms it, after the person at the terminal has typed the row's name (asked before every `--owner --confirm` run; no flag answers it; only `"unattended": true` in the decision waives it). That question stops a careless agent, not a determined one: a program driving a pseudo-terminal can answer it, so the owner types the answer themselves, and an agent never answers it for them ([decision 4](docs/decisions/0004-never-delete-or-format-the-cards.md)).
- Never Initialize, Reset Network Set. or SSID/PW Reset; a reset for a proof only the narrowest, only if the owner allows it, with their file put back after. The one exception is a camera whose owner has written a dated owner decision in its reviewed scope (so far the maintainer's a1 II): with `"link_loss": true` it lets Reset Network Set. or SSID/PW Reset be a `kit/drive.py --owner --confirm` run's last press, once the person at the terminal has typed the row's name (never an agent for them: [decision 4](docs/decisions/0004-never-delete-or-format-the-cards.md)), `RESTORE_BY_HAND.json` written before it; the run exits 6 when that press only brought up the reset's question, cancelled with MENU and the start file restored, and otherwise, unless the link still answered and the restore checked out, exits 5, and then no link opens until `kit/tools/upload_check.py` has put its start file back. Initialize never ([decision 5](docs/decisions/0005-settings-resets-for-proofs-the-narrowest-never-initialize.md)).
- No hand-made settings files: the kit, and whoever maps a camera, changes settings on the camera and watches, never by editing a file, and uploads only settings files that camera wrote, each checked by its bytes against that camera's own downloads, wherever it sits; a look-up table is no settings file, and reaches the camera only as [decision 26](docs/decisions/0026-a-user-lut-reaches-the-camera-only-through-the-kit-s-import-tool.md) says. The editor, which writes a file its user edited, is that user's: a mapping, or an agent working for an owner, never writes a file through it ([decision 6](docs/decisions/0006-no-hand-made-settings-files.md)).
- C4 only as guarded Help, on a menu or option screen whose footer draws the help button: never in Playback or with a picture displayed, where it deletes, nor on the shooting screen, where it does whatever the body assigns to it; where the body lists its operating mode, C4 also needs the camera to give one that is not Playback, and it never goes where that mode, or whether the body lists it, cannot be read; `mode` is guarded (allowed only when explicitly named), and C1-C3 and C5-C7 never ([decision 7](docs/decisions/0007-the-c4-key-only-where-it-is-safe.md)).
- No key but MENU on the shooting screen, where a key does what the body makes of it (a Custom Key, the focus frame, a dial's change to the live exposure, which no file puts back), unless the run names the key for that press: with `kit/drive.py --on-shooting KEY`, on the owner's word, or in a prover's own code where that press is its point, and then only on a body where it is known what that key does there (on another body, its owner's word first); and none but MENU with no screen read, named or not. A named key's change is not put back by the run's restore: the run names and presses the keys that undo it. A screen read as the shooting screen while the camera says it is in Playback is the playback view: there no key goes out but MENU, and the Playback button once, only to get back; never C4 or Delete ([decision 21](docs/decisions/0021-on-the-shooting-screen-no-key-but-menu-unless-it-is-named.md)).
- Language, `Date/Time Setup`, root `Area/Date/Time`, `Remote Shoot Function`, `PC Remote Function` / `PC Remote Cnct`, pairing/WPS/access-point/cloud rows, and keyboard entry screens (`Edit Device Name`, `Set Photographer`, `Set Copyright`, `Register IPTC Info`, `Server Setting`) stay by hand: no `--allow` opens them, and `--network` chooses only via a dated owner decision (never in Language or root Area/Date/Time, and with `"link_loss": true` only as `kit/drive.py --owner --confirm`'s armed last press after typing the row's name, never an agent). Transport-conflicting rows stay gated on the active link: over USB, refuse USB rows (`USB Streaming`, `Output Res/Frame Rate`, `Movie Rec During Streaming`, `USB Connection Mode`, `USB-LAN`, `Tethering`) while allowing LAN/Wi-Fi rows (`Wired LAN Connect`, `Wi-Fi Connect`, `Airplane Mode`, `Bluetooth Rmt Ctrl`, `IP Address Setting`, `FTP Function`, `Cnct. while Power OFF`, `Network Streaming`); over LAN/Wi-Fi, refuse network-dropping rows while allowing USB rows (`USB Connection Mode`, `USB Streaming`, `USB LUN Setting`, `USB Power Supply`). `NTSC/PAL Selector`, `Wi-Fi Frequency Band`, `Wake On LAN`, `Bluetooth Function`, `Wi-Fi Direct Settings`, `Area Setting`, `Daylight Savings`, `Write IPTC Info`, `Write Copyright Info`, and privacy-only read screens (`local_only`) are allowed remotely ([decision 8](docs/decisions/0008-by-hand-only-usb-language-region-and-network-identity.md)).
- A look lap, a run of `kit/drive.py` or `kit/crawl_run.py` given `--network`, may open any row to look at, no decision naming it, with up, down and MENU alone, asking local readers only and keeping no screen's text; never what never opens (a firmware update, what loads, hardware sensor/shutter/lens actions, Initialize, the Screen Reader); a row whose opening acts, or a format, delete or reset this body has not been seen to open, only by the owner's own run; a row not yet seen opened only under the first-open procedure. It chooses an option only where a dated owner decision names it. Privacy-only info screens (including the body's serial number screen) use local readers only and stay out of cloud VLMs ([decision 24](docs/decisions/0024-a-look-lap-opens-every-row-to-look-at.md)).
- Credentials are never typed, read, OCR'd, screenshotted or stored: the user name and password live only in `~/.config/camset/network.json`, which the owner writes (mode 600 on macOS and Linux), never committed, and nothing is ever typed on the camera, a keyboard or an entry screen getting MENU alone. A credentials screen (`Access Authen.`, `Wi-Fi Direct Info.`, `Password`) opens only on a look lap, MENU alone pressed there and its frames saved black, or under a dated owner decision in `kit/drive.py --owner` (frames saved black unless `"values": "logged"`, never in the console, proof viewer or packed copy). Privacy-only read screens (`Display Serial Number`, `Display Wi-Fi Info.`, `Display Wired LAN Info.`, `Disp Device Address`, `Display FTP Result`, `Disp. Copyright Info`, `Display IPTC Info`, `Privacy Notice`, `Certification Logo`) open only with local-only readers (never cloud VLM) and stay private in `runs/` ([decision 9](docs/decisions/0009-credentials-are-never-read-or-stored.md)).
- The camera is free for tests, which run without asking: the owner is asked only for physical actions (switches, dials, turning the camera, cables, opening the screen, by-hand menu actions and resets) and visual checks, and menu routes are tried first ([decision 10](docs/decisions/0010-the-camera-is-free-for-tests.md)).
- Every run starts from a known file and ends restoring it: it downloads its start file first and, at its end, uploads it, waits for the camera's restart, downloads again and checks the records match, and live state the file does not hold is put back by hand and checked; a session ends with the owner's own file back, never a run's changes left on the camera but a user LUT, which stays until the owner deletes it by hand ([decision 26](docs/decisions/0026-a-user-lut-reaches-the-camera-only-through-the-kit-s-import-tool.md)). A run is stopped with its STOP file (a file named `STOP` in the run's folder, `runs/<model>_fw<fw>/<run>/STOP`, which the run checks; `kit/camkit/runs.py` names wider ones; see the playbook's [section 10](docs/REMAPPING_PLAYBOOK.md#10-recovering-from-a-stopped-run)) or, once its link is open, one Ctrl-C, after which it cancels and restores (a second Ctrl-C stops it at once, which is not safe); a run is never killed, nor the camera disconnected, with a dialog open: a dropped session can apply it ([decision 15](docs/decisions/0015-every-run-starts-from-a-known-file-and-ends-restoring-it.md)).
- The owner's values never reach a definition, the data files or the docs, which hold names and value meanings only: two owners who map the same model and firmware get the same definition. A value a camera held, and how, when, in which run or from which state each thing was proved, stay in the mapper's private evidence; a proof whose label would reveal the owner's choice (a picker's saved function) is not planned ([decision 16](docs/decisions/0016-the-owner-s-values-never-reach-the-schema-or-the-docs.md)).
- A user LUT reaches the camera only through `kit/tools/lut_import.py`, run on the owner's word for that run, which the run carries as `--allow "Manage User LUTs"`: a `.cube` file from that clone's `private/lut/`, by Sony's documented ImportLUTFile, into user place 16, and only where the camera's own Import/Edit table was seen to show it empty since the last import, never as a settings file and never through Manage User LUTs' Import on the camera's menu, which no run opens. No settings file takes it off: it stays on the camera until the owner deletes it there by hand. On every camera the default is no, until its owner says so for the run ([decision 26](docs/decisions/0026-a-user-lut-reaches-the-camera-only-through-the-kit-s-import-tool.md)).

<!-- end of the rules -->

The kit enforces most of them itself. On a body nobody has seen, what protects is the first-open procedure (a row not
yet seen opened opens only on the owner's blank-cards statement, `RESTORE_BY_HAND.json` written before it, the settings
checked after), the check that refuses to answer a question, and the blank cards; `kit/camkit/safety/`'s never-open
list and the look lap's own lists (what never opens, what acts as it opens, a format, delete or reset) are a second
check, and its inputs never sent and confirmation check stay as they are: add the new body's names to its lists. `kit/drive.py` refuses Format,
Delete, Enter on Initialize and C4 off its screens, the one row a dated owner decision gives a `--owner` run aside,
whose armed last press `drive.py` and the camera's own check (`camkit.live`) each judge; `Link.press` refuses C4 on any screen but a menu, option, panel
or editor screen (the screen is the guard); `Link.upload` (`kit/camkit/link.py`) refuses any file whose bytes
are not one of the camera's downloads (each download's SHA-256 is kept in the camera's
`runs/<model>_fw<fw>/downloads.jsonl`), wherever it sits; `kit/tools/check_public.py` refuses a commit or pull request
that tracks `private/`, `runs/`, Sony's SDK, a settings file other than a definition's scrubbed sample or another
binary file, or that holds a MAC address, a private network address, a serial
number, an e-mail address or a home folder other than the docs' placeholders. Your name and the camera's help text
it finds only as far as your `private/` lets it ([CONTRIBUTING](CONTRIBUTING.md#what-a-contribution-must-keep) says
what to search for yourself).

## What only the person can do

- Download Sony's Camera Remote SDK under Sony's agreement and drop the zip into `kit/sdk/`, then `python3 kit/setup.py` builds the rest ([QUICKSTART](docs/QUICKSTART.md), step 1; the terms: [RELEASING](docs/RELEASING.md)). It is never committed or shared.
- Type credentials: the camera's user name and password into `~/.config/camset/network.json` ([decision 9](docs/decisions/0009-credentials-are-never-read-or-stored.md)), and a reader's API key into their own shell.
- Physical actions: the mode dial and the Still/Movie/S&Q switch, a flash, cables, headphones, turning the camera; one action per message ([playbook, section 9](docs/REMAPPING_PLAYBOOK.md#9-working-with-the-owner)).
- Put in cards that hold nothing they want kept, and answer `kit/tools/owner_statement.py cards` and `kit/tools/take_picture.py` in their own terminal; you never answer for them, nor write a statement yourself.
- Choose the vision-language model (VLM) that reads the camera's screen, and pay for it if it costs money: one on their own computer or server first (for example, a capable local VLM served via vLLM, omlx, Ollama, or LM Studio), a smaller local model next, then a paid service that offers one ([Choosing a reader](docs/QUICKSTART.md#choosing-a-reader)).

## Session intake and run options

Before running kit commands, walk a new owner (or a returning owner rechecking a body) through these four choices so the run matches their hardware, schedule, and thoroughness goal. Keep explicit defaults conservative (the default for every allowance is no).

### 1. New mapping vs. recheck

- **New model or new firmware** (`kit/tools/identify.py --camera` prints `UNKNOWN layout` or `Same model, different layout`, or only a `Draft` definition exists): follow [QUICKSTART](docs/QUICKSTART.md) steps 0 to 6, then the playbook's [section 16](docs/REMAPPING_PLAYBOOK.md#16-new-model-first-day) ("New model: first day") before Phases 1 to 6. Any existing `Draft` definition is a planning hint only, never proof ([decision 6](docs/decisions/0006-no-hand-made-settings-files.md)).
- **Recheck or incremental update** (`identify.py --camera` prints `KNOWN`, or the owner wants to re-verify rows after a firmware tweak, kit fix, or accessory change): start from the coverage ledger (`kit/tools/leads.py --write`, `kit/tools/coverage.py --todo`) so settled work is not repeated needlessly. Reuse prior settled rows with `--skip-settled` on `kit/crawl_run.py` / `kit/prove_run.py` (or target specific rows with `--rows`, `--retry-failed`, or `--redo`), then regenerate outputs in Phase 6 (`kit/pass2_report.py`, `kit/schema_update.py`, `kit/tools/coverage.py --check`). Note: a `--skip-settled` crawl skips settled rows and produces holes for `--own`, so full Phase 1 map rebuilds omit `--skip-settled`.

### 2. Attendance: unattended (remote-first) vs. interactive

- **Unattended (remote-first batching):** First run `kit/tools/preflight.py` (verifies external/charging power unless `--allow-battery`, asks the owner to confirm `Auto Power OFF Temp.` `High` vs `--keep-standard-temp` for Movie/long runs, blocks if overheating, and confirms headphones/`--allow-audio --headphones` for audio controls). Once preflight passes and one-time setup is done (English menu, lens cap on, 1080p HDMI output if using HDMI, blank test cards + `kit/tools/owner_statement.py cards`, optional `kit/tools/take_picture.py`), plan and run **every remote-capable step that needs no hands-on action** through `kit/tools/unattended.py` (`--plan`, `--plan --json`, `--dry`, delegating to `kit/tools/chain.py <chain>.toml --end <OWNER_FILE>`, starting with `preflight`, ordering `axis_walk`/`table_walk` before `pass2`/`prove_tables`, and running `unlock_prove` before `grey_harvest` -> `grey_sweep` -> `grey_sweep_modes`).
  - Never queue unattended runs in a raw shell script (`chain.py` validates pre-run state, enforces safe stopping via each run's `STOP` file, never kills open dialogs, restores `<OWNER_FILE>` at completion, and stops on exit status 5 / `RESTORE_BY_HAND.json` if manual recovery is needed; see [decision 15](docs/decisions/0015-every-run-starts-from-a-known-file-and-ends-restoring-it.md) and [section 10](docs/REMAPPING_PLAYBOOK.md#10-recovering-from-a-stopped-run)).
  - Defer all physical-only checks (`kit/tools/coverage.py --todo --needs hand`: mode dial, physical Still/Movie/S&Q switch if not menu-switchable, grip orientation, `DISP` layouts, decision 8 by-hand rows, resets, and the final editor round-trip) to a single follow-up checklist delivered one physical action per message ([section 9](docs/REMAPPING_PLAYBOOK.md#9-working-with-the-owner)).
- **Interactive:** Step phase-by-phase with the owner present, interleaving physical actions and visual checks as prompts arise.

### 3. Attached equipment and explicit per-run allowances

Ask once what hardware is attached and which optional allowances the owner wants for the session (run `kit/tools/equipment_sweep.py --list` or `--probe --equipment <category>` once coverage exists to list gated rows):

- **Hardware checklist (unlocks equipment-gated menus; does not waive safety rules):**
  - Mains / USB-PD charging power and two blank test cards left in the camera; one Playback test frame via `kit/tools/take_picture.py` if Playback rows are in scope.
  - External flash / hot-shoe accessory attached; headphones plugged in (and Screen Reader volume at its lowest setting first if checking [decision 3](docs/decisions/0003-the-screen-reader-only-with-headphones-in.md)); external mic / audio shoe; lens attached (for aperture/focus rows); vertical grip; and dual cards.
  - Both USB cable and LAN setup ready (`--link auto|lan|usb` allows batching rows that drop one link over the other).
- **Important rule boundary:** Having a flash, headphones, mic, or lens attached unlocks those menu items for reading/navigation, **never** remote firing or silent relaxation of [decision 2](docs/decisions/0002-nothing-that-makes-sound-light-or-motion-is-changed-remotely.md) (harmless menu-only settings such as flash mode, red-eye, monitor brightness, fan, Pre-AF, SteadyShot, and `Auto Power OFF Temp.` open normally, while audio requires headphones/`--allow-audio` and active flash triggers + sensor/shutter/lens actions stay blocked remotely), [decision 3](docs/decisions/0003-the-screen-reader-only-with-headphones-in.md), or [decision 8](docs/decisions/0008-by-hand-only-usb-language-region-and-network-identity.md) (Language, Date/Time, root Area/Date/Time, Remote Shoot, keyboard entry, and link-conflicting rows).
- **Optional `--allow "ROW"` grants to ask up front (default: no):** only pass `--allow "ROW"` for rows requiring explicit confirmation for that run — e.g. audio output (`--allow-audio` / `--headphones`), `Exposure Std. Adjust`, `Intelligent Auto` (`shootmode_run.py`), `Reg. Custom Shoot Set` (`customshoot_run.py`), `Camera Set. Memory` (`memreg_run.py`), `Add Item` (`mymenu_run.py`), `Picture Profile Reset` (`pp_reset_run.py`), `Custom box Reset` (`boxsize_run.py`), or `Manage User LUTs` (`kit/tools/lut_import.py`). Card actions, network resets, and credentials screens require the owner's own dated decision (`kit/drive.py --owner --confirm`) per decisions 4, 5, and 9.

### 4. Run depth and speed presets

Offer these three run presets (wall-clock estimates live in [playbook section 11](docs/REMAPPING_PLAYBOOK.md#11-time-power-and-heat)):

| Preset | Best for | Key kit flags & behavior | Output guarantees & limits |
|---|---|---|---|
| **Quick run** | Fast sanity check, firmware layout spot-check, or small row recheck | `identify.py --camera`, `coverage.py --todo`, targeted `crawl_run.py` / `prove_run.py` with `--skip-settled`, `--rows` / `--limit`, `--never-enter-grey`, `kit/provers/scale_run.py --sample`, and `prove_run.py --tables --picker-sample-k 3` | Fastest feedback; leaves unprobed rows open or inferred and is not submission-complete on its own. |
| **Reduced run (default)** | Standard unattended mapping and comprehensive recheck using linearity, stratified sampling, and inference (`unattended.py --profile reduced`) | • Scales/sliders: `kit/provers/scale_run.py` auto-samples `>6`-step scales by default (4-point boundary-value analysis + exact zero-residual collinearity, including signed `±0` scales; falls back automatically to a full sweep if non-linear or dead-zoned)<br>• Tables & pickers: `kit/prove_run.py --tables` enables stratified picker sampling by default (`--picker-sample-k 8 --picker-sample-diff`, full anchor slot, auto-escalating live on any mismatch)<br>• Brackets/flash/holds: `bracket_run.py` (12), `flashreg_run.py` (8), and `customshoot_values.py` (8) default to statistical sampling; Phase 3 `unlock_prove` -> `grey_harvest` -> `grey_sweep` -> `grey_sweep_modes` | Default unattended path. Preserves [decisions 16](docs/decisions/0016-the-owner-s-values-never-reach-the-schema-or-the-docs.md), [23](docs/decisions/0023-a-ledger-says-what-is-settled-and-a-proof-is-made-once.md), and [25](docs/decisions/0025-a-proof-says-when-its-list-was-lent-by-another-setting.md): sampled linear ranges record `"sampled"` without leaking the owner's start value, and borrowed picker values stay marked inferred rather than individually proved. |
| **Full run** | Exhaustive option-by-option proof bundle | `unattended.py --profile full` (passes `--full` / `--no-picker-sample` across provers): full `page_scan.py` and `crawl_run.py` per mode (omit `--skip-settled` on Phase 1 map crawls), exhaustive `prove_run.py`, `prove_run.py --tables --no-picker-sample`, `scale_run.py --full`, `bracket_run.py --full`, `flashreg_run.py --full`, `customshoot_values.py --full`, offline frame re-check, and Phase 6 build | Proves every reachable option value directly on the camera (`proved`). |

## Order of work

0. **Session intake** (`## Session intake and run options` above): agree on (1) **new mapping vs. recheck**, (2) **unattended (`preflight.py` + `unattended.py` / `chain.py`) vs. interactive** attendance, (3) **attached equipment & explicit `--allow` grants** (default no), and (4) **Quick / Reduced (default) / Full** preset.
1. **New model or firmware:**
   1. [docs/QUICKSTART.md](docs/QUICKSTART.md), steps 0 to 3: verify camera model, connection method, and eyes (`osd` or `hdmi`); once the person puts Sony's SDK zip into `kit/sdk/`, run `python3 kit/setup.py`, then `kit/tools/body_check.py`.
   2. Review [section 1](docs/REMAPPING_PLAYBOOK.md#1-rules-that-are-never-broken) before QUICKSTART step 4, the first command that opens the camera's link.
   3. QUICKSTART steps 4 to 6 (`identify.py --camera`, owner file backup, `selftest.py`); if not `KNOWN`, complete [section 16](docs/REMAPPING_PLAYBOOK.md#16-new-model-first-day), "New model: first day".
   4. QUICKSTART steps 7 to 9 (first proved setting), then [the playbook](docs/REMAPPING_PLAYBOOK.md) Phases 1 to 6 in execution order (**Phase 1** menus -> **Phase 2** provers, ordering `axis_walk`/`table_walk` before `pass2`/`prove_tables`, then remote special provers -> **Phase 4** other modes -> **Phase 3** grey unlock/harvest/sweep -> **Phase 5** owner physical actions -> **Phase 6** report & definition) using the chosen attendance mode and run preset; multi-stage unattended sweeps can be planned and run through `kit/tools/unattended.py` (`--plan`, `--plan --json`, `--dry`, delegating to `kit/tools/chain.py`, with explicit `--allow` flags when permitted by the owner).
2. **Recheck or incremental update (`KNOWN` camera):**
   1. Refresh local state and check what changed or remains: `kit/tools/identify.py --camera`, `kit/tools/leads.py --write`, `kit/tools/coverage.py --todo` (plus `kit/tools/equipment_sweep.py --list` if accessory-gated rows are in scope).
   2. Run targeted or `kit/tools/unattended.py` / `kit/tools/chain.py`-batched remote steps with the chosen preset (`--skip-settled` / `--rows` / `--retry-failed` / `--sample` / `--picker-sample-k` / `--picker-sample-diff`), then hand-check any remaining `--needs hand` items one action per message.
   3. Finish with Phase 6 (`pass2_report.py`, `schema_update.py --write`, `build_docs.py`, `coverage.py --write --check`) and verify the owner's original file is restored on the camera.

## Where things go

- `private/`: the person's own folder, git-ignored: their config (`private/config.json`, copied from
  `kit/config.example.json`), their camera's files, the help text read off it. Never commit it
  ([decision 18](docs/decisions/0018-one-public-codebase-with-a-private-overlay.md)).
- `runs/<model>_fw<fw>/`: local only, never versioned: the camera's frames, downloads, logs and proofs, one folder
  per camera as `data/` has (a second body never writes into the first's). `kit/tools/identify.py --camera` starts
  it; name the camera in `private/config.json` (`"camera"`) or pass `--camera <model>_fw<fw>`
  ([QUICKSTART, "Where the runs go"](docs/QUICKSTART.md#where-the-runs-go)).
- `data/<model>_fw<fw>/`: the results.
- `editor/definitions/<model>_fw<fw>.json`: the camera's definition, which `kit/schema_update.py --write` writes from
  those results and the proofs.

## Sending the results back

A pull request with the submission bundle: the `data/<model>_fw<fw>/` folder (with the coverage ledger's seen file,
never the ledger itself, which `kit/tools/coverage.py --print` prints from these files), the camera's definition
(`editor/definitions/<model>_fw<fw>.json`, as `kit/schema_update.py --write` wrote it), its record names
(`docs/formats/sony_camset_ids_<model>_fw<fw>.ksy`; [what writes them](docs/DATA_CONTRACTS.md#what-a-mapping-delivers)),
the model's page, and pasted into the description the pass-2 report's counts and conflicts and the gate line
`kit/schema_update.py` prints without `--write` ("gate: … open questions …"); never another camera's definition, and
never the evidence file (`private/evidence/`). Every commit is signed off (`git commit -s`). [CONTRIBUTING.md](CONTRIBUTING.md) says what the maintainer
checks and what a contribution must keep; [the template](.github/PULL_REQUEST_TEMPLATE.md) holds the checklist.

## Before pushing or cutting a release

- Prefer a feature branch and pull request over pushing directly to `main`, so `Kit checks`, `Editor CI`, `Docs site`, and `Sign-offs` run before merge.
- Run `.venv/bin/python kit/tools/verify_ci.py` (the full `kit/tests` suite via `-n auto`, C++ self-tests, `cargo clippy --release --locked --all-targets -- -D warnings`, `cargo test --release --locked`, `check_public.py --all`, `build_docs.py --check`, JSON Schemas, and strict Zensical build) before pushing or tagging; never rely on a partial test subset when shared code changes.
- Before pushing a `v<version>` release tag, run `.venv/bin/python kit/tools/verify_ci.py --release-check` and wait for every CI workflow on `main` to complete with success on that commit ([RELEASING](docs/RELEASING.md#cutting-a-release)).

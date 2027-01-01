# Remapping a Sony camera's settings file: playbook for an agent

This is for an AI agent asked to map the CAMSET `.DAT` settings file of a Sony body (building on the kit's verified
ILCE-1M2 fw 4.00 and ILCE-7M5 fw 2.00 mappings, plus any bundled Draft seed). Read the rules that are never broken and section 1, the safety rules, twice
before the first command that opens the camera's link (QUICKSTART's step 4), and the other sections as the work
reaches them. A mapping begun with an
older clone is updated first
([CONTRIBUTING](https://github.com/camset-dev/camset/blob/main/CONTRIBUTING.md)).

**Goal:** for every record in the file, prove on the camera which menu setting it holds and what each stored value
means, and record those facts in `data/<model>_fw<fw>/`, from which the kit writes the camera's definition,
`editor/definitions/<model>_fw<fw>.json`. A record counts as "proved" only when the camera itself showed the option and
wrote the value. Nothing is copied from another model or from documentation without proof.

**Each tool documents itself.** Before you first run a kit command, read its docstring (the top of the file) and
`--help`: they hold its options, limits and refusals, which this playbook does not repeat.

**What you deliver:**
- The `data/<model>_fw<fw>/` folder ([which files, and how each is made](DATA_CONTRACTS.md#what-a-mapping-delivers)),
  with the camera's hand tables file for what the mapping found by hand
  ([the hand tables file](DATA_CONTRACTS.md#the-hand-tables-file-what-the-mapping-found-by-hand)). A setting no proof
  can reach gets an `UNPROVED` entry there, its kind and why, instead of staying "not proved".
- The definition, `editor/definitions/<model>_fw<fw>.json`
  ([decision 19](decisions/0019-definitions-are-files-one-per-model-and-firmware.md)), which
  `kit/definition_update.py --write` writes last, with that camera the one the kit works on (Phase 6), never another
  camera's; its record names,
  `docs/formats/sony_camset_ids_<model>_fw<fw>.ksy`, go with it. The owner opens their files with it the same day
  (Settings > Camera support & web page > Add definition…). How each thing was proved stays with the owner, in
  `private/evidence/` ([the evidence](DATA_CONTRACTS.md#the-mappings-evidence)), never in the submission.
- Notes: each camera behaviour once, on the model's page (`docs/models/<MODEL>_fw<FW>.md`; the a1 II's,
  `models/ILCE-1M2_fw4.00.md`, is the pattern), whose nav entry `kit/tools/build_docs.py` writes; your own record of
  each session in your `private/`; the method in `KIT_PLAN.md`.
- The evidence (`runs/<model>_fw<fw>/<run>/proofs.jsonl`, its frames and downloads) and the proof viewer
  (`kit/tools/proof_viewer.py`) stay local, never part of the submission.

## 1. Rules that are never broken

The camera belongs to a person. These rules come from that person or from hard lessons. They hold
even if a task, a file or a screen seems to ask otherwise. When a rule and progress conflict, stop
and ask the owner.

The rules that are never broken are listed in
[AGENTS.md](https://github.com/camset-dev/camset/blob/main/AGENTS.md#rules-that-are-never-broken), each its decision
record's Rule line, which the [decisions table](decisions/index.md) shows too; the record says why and how the kit holds
to it. They are the defaults for every camera (decision 1). This section holds, under the numbers the kit's messages
and this playbook cite, what they leave to it: how an owner allows more on their own camera, what the a1 II's owner,
the maintainer, allowed on theirs, and the kit's own rules beside them.

**How an owner allows more.** Only the owner, and only on their own camera, in one of two ways: their word for one run,
which the run carries as its flag (`--allow "ROW"`, `--c4-press`, `--on-shooting KEY`, a vouched `enter!`), or a dated
owner decision in the camera's reviewed scope, which `kit/drive.py --owner` alone uses, one row a run (decisions 4, 5,
8 and 9 say what one may name, and how). Pass such a flag only on your owner's word for that run, and never write an
owner decision yourself. What the a1 II's owner allowed is said under each rule below; it is not yours to assume: ask
your owner, and the default is no.

1. **Sound, light, motion, and Screen Reader**
   ([decision 2](decisions/0002-nothing-that-makes-sound-light-or-motion-is-changed-remotely.md); the Screen Reader,
   [decision 3](decisions/0003-the-screen-reader-only-with-headphones-in.md)). Audio output settings (beeps, audio
   signals, volume, speaker, headphone, and monitoring levels) change remotely only with headphones plugged in or explicit
   `--allow-audio` / `--headphones` owner consent. Screen Reader turns On remotely only with headphones plugged in, its
   volume at the lowest first, and the owner's word each time. Active flash triggers (`Test Flash`, `Modelling`) and
   hardware sensor, shutter, or lens actions (`Cleaning Mode`, `Sensor Cleaning`, `Pixel Mapping`, `Auto Pixel Mapping`,
   `Anti-dust Function`, `Preset Focus/Zoom`) stay blocked remotely. Harmless menu-only settings (flash mode, wireless
   flash, red-eye, illuminator, tally lamps, video light, Pre-AF, Eye-Start AF, Shutter When Pwr OFF, SteadyShot,
   monitor brightness, Auto Power OFF Temp., cooling fan) open normally. Setting F-numbers into Camera Set. Memory via
   SDK moves the lens diaphragm and is allowed only when `--aperture` is confirmed (`--fill-empty-slot` makes a
   registration no settings file takes back).
2. **Never run an action:**
   - format, delete, protect, rating, crop, copy;
   - reset or initialize, cleaning, pixel mapping, firmware update;
   - memory registration, Recall Custom registration;
   - FTP transfer, send.
   Card actions only on the test cards the owner names; resets and Initialize by the owner's hand
   ([decision 4](decisions/0004-never-delete-or-format-the-cards.md),
   [decision 5](decisions/0005-settings-resets-for-proofs-the-narrowest-never-initialize.md)). A prover or tool that
   runs one opens its row only when the run names it with `--allow "ROW"`, your owner's word, and refuses to start
   without it or with any other (section 7's Phase 2 table; for a card row, `kit/tools/card_actions.py`). Add the new
   body's names to `kit/camkit/safety/`'s never-open list, a second check on a body nobody has seen beside the
   first-open procedure, the Enter check and the blank cards. Camera Settings Reset and Picture Profile Resets require
   explicit permission with the owner's file restored after; Format, Delete, Reset Network Set., and SSID/PW Reset require
   a dated owner decision (`drive.py --owner --confirm`); Initialize never runs remotely.
3. **By hand vs link-gated rows: USB, language, area and date, network identity, and privacy screens**
   ([decision 8](decisions/0008-by-hand-only-usb-language-region-and-network-identity.md); the look lap,
   [decision 24](decisions/0024-a-look-lap-opens-every-row-to-look-at.md)). Language, `Date/Time Setup`, root
   `Area/Date/Time`, `Remote Shoot Function`, `PC Remote Function` / `PC Remote Cnct`, pairing/WPS/AP/cloud rows, and
   keyboard entry screens (`Edit Device Name`, `Set Photographer`, `Set Copyright`, `Register IPTC Info`, `Server
   Setting`) stay by hand (or require a dated owner decision via `drive.py --owner`, except Language and root
   Area/Date/Time). Transport-conflicting rows gate by active link: over USB, refuse USB rows (`USB Streaming`,
   `Output Res/Frame Rate`, `Movie Rec During Streaming`, `USB Connection Mode`, `USB-LAN`, `Tethering`) while allowing
   LAN/Wi-Fi rows; over LAN/Wi-Fi, refuse network-dropping rows while allowing `USB Connection Mode`, `USB Streaming`,
   `USB LUN Setting`, and `USB Power Supply`. `NTSC/PAL Selector`, `Wi-Fi Frequency Band`, `Wake On LAN`, `Bluetooth
   Function`, `Wi-Fi Direct Settings`, `Area Setting`, `Daylight Savings`, `Write IPTC Info`, `Write Copyright Info`, and
   privacy-only read screens (`local_only` readers only, never cloud VLMs) run remotely without a dated owner decision.
   `Auto Power OFF Temp.` is checked before unattended batches (`kit/tools/preflight.py` / `--high-temp` or
   `--keep-standard-temp`).
4. **Credentials** ([decision 9](decisions/0009-credentials-are-never-read-or-stored.md)). Credentials are never read
   into cloud VLMs, OCR, screenshots, or committed files; credentials screens require a look lap or a dated owner
   decision for `drive.py --owner` (frames saved black unless `"values": "logged"`). Privacy-only read screens open only
   with local-only readers and remain private in `runs/`.
5. **The start file and its restore**
   ([decision 15](decisions/0015-every-run-starts-from-a-known-file-and-ends-restoring-it.md)).
6. **Stopping a run** ([decision 15](decisions/0015-every-run-starts-from-a-known-file-and-ends-restoring-it.md);
   recovering after a stop, section 10).
7. **Start a long camera run in your agent's own background mode,**
   **never with a shell `&`.** Never pipe a camera run through `head`: SIGPIPE kills it mid-run.
8. **A press happens only on a screen the reader recognises.**
   - Fail closed: an unknown screen gets MENU (cancel), never Enter.
   - Enter only on a screen that asks nothing, whatever its words or language: never on a notice, a screen of no known
     kind or no readable text, boxed options alone (a question can be drawn so), one with a question mark, or a
     carousel that asks. The camera checks every Enter and trash press on a frame grabbed just before it.
   - **What this check cannot see:** a question drawn with no question mark, a list where choosing is the act (a slot
     in Format, an item in Delete), button words in another language, Right and the dials. `kit/camkit/live.py`'s
     docstring has the whole list, and the few named ways past the check.
   - Never press Enter on table buttons ("Set All", "Rec. Media Settings") or on a "Don't show
     this again" box.
   - A row's own question before it opens is answered only on your owner's word for the run, `--allow "ROW"` to
     `crawl_run.py` or `prove_run.py`, where the kit knows its words (`safety.ROW_QUESTIONS`). For example, `Exposure
     Std. Adjust` opens when allowed with `--allow "Exposure Std. Adjust"` and is restored at the end. Default is no.
   - An entry the grey reading cannot judge is never chosen, unless your owner allows it for the run and the kit has
     measured its normal look (for example, `Shoot Mode`'s `Intelligent Auto`, allowed via `--allow "Intelligent
     Auto"` on `mode_switch.py` / `shootmode_run.py`). Default is no.
   - A dial turns only on a screen a regex names (rule 14).
9. **Never act on a stale picture.** An HDMI frame older than 2 s raises an error. When HDMI goes black, the kit
   checks the SDK's OSD image instead.
10. **The owner's values** ([decision 16](decisions/0016-the-owner-s-values-never-reach-the-schema-or-the-docs.md)). The
    value a row held at the start of a run is filled from a sibling record's labels, so a gap cannot reveal it.
11. **Asking the owner** ([decision 10](decisions/0010-the-camera-is-free-for-tests.md); how, section 9).
12. **Uploads: only settings files the camera wrote** ([decision 6](decisions/0006-no-hand-made-settings-files.md)). A
    file edited by hand can put a camera into a restart loop
    ([how to recover](editor/backups-and-recovery.md#if-the-camera-restarts-over-and-over)).
13. **C4, Fn, DISP, and Back/MENU** ([decision 7](decisions/0007-the-c4-key-only-where-it-is-safe.md)). `C4` is sent only
    as Help where a screen's footer draws the Help icon (or explicitly allowed for `Focus Area`'s SET, Creative Look
    panel Reset via `drive.py --c4-press`, or Custom box Reset via `boxsize_run.py --allow "Custom box Reset"`).
    `mode` is guarded unless explicitly named, and on the shooting screen only `MENU` is sent unless `--on-shooting
    KEY` is named ([decision 21](decisions/0021-on-the-shooting-screen-no-key-but-menu-unless-it-is-named.md)). Guarded
    keys protect unsafe states — they do not stop normal unattended menu runs.
14. **The shooting screen: no key but MENU**
    ([decision 21](decisions/0021-on-the-shooting-screen-no-key-but-menu-unless-it-is-named.md)).
15. **A user LUT** ([decision 26](decisions/0026-a-user-lut-reaches-the-camera-only-through-the-kit-s-import-tool.md)).
    `kit/tools/lut_import.py` takes your owner's word for the run as `--allow "Manage User LUTs"`: pass it only when
    they gave it for that run. It imports into user place 16 only where the camera's own Import/Edit table was seen to
    show it empty since the last import (`--seen-empty`, a frame of the look the tool prints how to make). Default is no.

## 2. What carries over to a new model, and what does not

Whether the kit can drive the body at all, `kit/tools/body_check.py` says (`QUICKSTART.md`, step 1). The kit carries
over, and bodies with the 2021-and-later menu share the same screens. **Prove again:** record ids, counts and value
codes (the a1 II's `data/ILCE-1M2_fw4.00/`, definition and page, `docs/models/ILCE-1M2_fw4.00.md`, are at most a hint
of where to look: Recall Custom holds, for one, keep values the hold's screen never shows); each mode's menu pages, rows
and labels; screen geometry and templates where the UI differs (section 16, step 2); which settings Camera Settings
Reset leaves alone, which records a file cannot set, and which the camera writes only once.

## 3. The file

The layout is the camera file's container block ([the container block](DATA_CONTRACTS.md#the-container-block-file)),
which `kit/tools/identify.py` checks and drafts. Look for, on any body:

- **Volatile records,** which change on every save or follow the camera (`camset.VOLATILE`; section 16, step 3).
- **Records a file cannot set:** upload a download and download again; what does not match was never loaded.
- **A user LUT,** which the kit can put on a camera and no settings file takes off: `kit/tools/lut_import.py` imports
  one `.cube` file from `private/lut/` into user place 16 (Sony's ImportLUTFile; on your owner's word alone, rule 15),
  prints the records it changed and fails its restore on any that did not go back but those the camera's not-by-file
  list names. The LUT stays until the owner deletes it on the camera by hand (Manage User LUTs).
- **First-use records,** 0 until their feature is used.
- **Copies and linked records:** one choice often writes two to seven records; the report names each by its own row.
- **Arrays** of per-slot values (Picture Profiles, Creative Looks, Fn and Custom Key slots, the memory tables), keyed
  `global:0x....[i]`, and **the memory sets,** copies of the live settings taken at registration.

## 4. Setup

`QUICKSTART.md`, steps 0 to 6, sets everything up, from the owner's three answers to the eyes checked. Lens cap on (the
live view behind dialogs is then plain black) and test cards in both slots.

## 5. Readers: accuracy before speed

Every name and value label in a definition comes from at least two independent readings that agree; a slower run with
more readers is the right trade. The readers are OCR (Apple Vision on the Mac and RapidOCR, two votes), the
vision-language models (VLMs) in `private/config.json` `"readers"`, the agent's own eye on the saved frame
(`checked_labels.json`, naming the frame, never the owner's word) and the owner (`user_labels.json`, only what they
confirmed). The quickstart's [Choosing a reader](QUICKSTART.md#choosing-a-reader) says which to use, their roles and the
check each run makes first. OCR reads icons as letters and drops short numbers; a VLM **invents answers on black or
blank frames** and may read a button or a neighbouring row instead. The minimum is OCR plus one VLM; better, two VLMs of
different families, so a third reader breaks ties without the agent's eye.

**Rules:**
- Never settle a disagreement by picking the likelier reading silently. Use a majority of independent readers (one
  vote per model family, none for one that read two things), else the eye with a note naming the frame, else ask the
  owner.
- Never ask a VLM about a black or near-black frame: read that row through the OSD.
- **A second reading kept in a proof is a check only if it reads the option chosen.** Count how often it names the
  proof's label, and read the option before OK, or the screen that shows the value just chosen.
- **Matching an option to a label is strict** (`camkit.match`): a close reading taken for another option registers
  the wrong one.
- Answers are cached (`runs/<model>_fw<fw>/_cache/vlm`). Run page and option reading off the camera loop.
- **When readers are added, read the weakest names again:** `kit/tools/label_audit.py` asks every reader about the
  proof frames behind the names one reader or the vision model alone backs, and those of the hardest screens, and lists
  privately the ones they do not confirm, to look at by eye.

**The reading model**
([decision 22](decisions/0022-ocr-alone-only-for-a-plain-reading-the-reader-on-every-doubt.md);
`kit/camkit/reading.py`) defines per-screen question templates alongside `kit/tools/reader_census.py` for measuring
reader accuracy across recorded frames. A plain OCR reading the reader contradicts is recorded in the proof and flagged
for confirmation when uncertain.

## 6. The proof, and how runs are shaped

One proof: download a base file; open the row, choose one option, press OK; download again; the records that differ are
what that option wrote. The option the row held at the start is proved last, and its download must equal the base,
which proves the row went back. Each run checks the camera against its start file (`--start`), proves rows, and ends by
putting the start file back and checking it took; a row whose state cannot be put back fails, and the session restores
at once. A proof made in a switched state (Movie mode, a blocker off, the camera grip down) carries `--context`, with a
start file downloaded in that state.

**Reaching a state.** With a switch waiting (`kit/provers/mode_switch.py --keep`), `mode_switch.py --set "ROW=OPTION"`
puts a list row, or a two-box row's box, on that option, and `--restore` puts back the file from before the switch.
Or load a file the camera wrote in that state: `kit/tools/upload_check.py FILE` (it uploads nothing where the camera's
own download shows it already holds that file; `--always` uploads all the same). Keep one switch waiting at a time,
whatever the run folder: `--keep` does not always refuse a second made with another `--run`.

**Seen, or inferred.** A value is *seen* when choosing its option changed the record to it. A row's own start is
inferred (its visit changes nothing), and that is sound: one option per row. Where two or more options leave a record
alone, the report lists them (`inferred`) and the definition does not, since one is the owner's own value (decision
16); `kit/proof_report.py` holds the rules for "nothing changed". A two-value axis's held value is seen only when the
axis is proved again from a start file the camera wrote holding the other value.

Before calling a model done, check the evidence offline: each proof's frames against its label, and the report's rules
against the proofs. Unattended runs go through `kit/tools/chain.py`, never a shell script. `kit/tools/unattended.py`
plans safe unattended stages (`--plan`, `--plan --json`) starting with `preflight` (`kit/tools/preflight.py`) and
`calibrate` (`kit/tools/settle_probe.py calibrate --write`, run automatically whenever the active `hdmi_lan` / `hdmi_usb` /
`osd_lan` / `osd_usb` profile — or legacy `hdmi` / `osd` fallback — is not yet calibrated or its `_endpoint` is stale), followed
by `page_scan`, `crawl`, `axis_walk`, `table_walk`, `pass2`, `prove_tables`, `disp`, `filter`, `shootmode`,
`focus_last_left`, `focus_magnifier`, `enlarge_screen`, `afreg`, `framepos`, `boxsize`, `memreg`, `memreg_shutter`,
`memreg_aperture`, `memreg_box_defaults`, `memreg_finder_rate`, `memreg_wb_custom`, `memreg_afreg`, `customshoot`, `mymenu`, `pp_reset`,
`unlock_prove`, `grey_harvest`, `grey_sweep`, `grey_sweep_modes`, and `report`, generates and validates a `chain.py` TOML file (`--write-chain`, `--dry`),
and runs it through `kit/tools/chain.py` with optional `--status-file` output; it never auto-grants `--allow`, skips
slot-dependent stages (`framepos`, `boxsize`, `memreg*`) unless a filled memory slot is detected, and places
`unlock_prove` before `grey_harvest` so unblocked proofs feed grey discovery. A chain stops at its first step that
fails, unless that step is marked `go_on_after_error = true`. It then puts its end file back, but not after a step that
exits 5, whose start file goes back by hand first (`kit/tools/upload_check.py`, section 10).

**Unattended batches, preflight, and depth profiles.** Before queuing unattended work, verify readiness with
`kit/tools/preflight.py` (charging/external power check unless `--allow-battery`, `Auto Power OFF Temp.` `High`
confirmation for long/Movie runs or `--keep-standard-temp`, overheat guard, and headphones consent `--allow-audio
--headphones` when audio rows are unlocked), leave `--needs hand` items for one-action-at-a-time sessions (section 9),
and run `kit/tools/unattended.py` (`--link auto|lan|usb`, `--all-modes` for fresh-camera mode discovery). Choose
**Quick** (targeted `--skip-settled` / `--rows`), **Reduced (default, `--profile reduced`)** (`scale_run.py` auto-samples
`>6`-step linear scales with full fallback; `prove_run.py --tables` uses stratified picker sampling with live `c > 0`
auto-escalation; default sampled brackets, flash reg, and custom-shoot ranges; and `grey_harvest` -> `grey_sweep`), or
**Full (`--profile full`)** (exhaustive option-by-option proofs without sampling).

## 7. Order of work

Every kit command here runs with the venv's Python, as `.venv/bin/python -u kit/page_scan.py …`
(`.venv\Scripts\python` on Windows).

**What the kit cannot yet do on a body other than the a1 II (ILCE-1M2).** Plan without these: legacy `kit/unblock_run.py`
(which stops before it connects, since its blocker table is the a1 II's — use the generic Stage 3b workflow instead:
`kit/tools/grey_harvest.py` + `kit/provers/grey_sweep_run.py`, or `unattended.py`'s `unlock_prove` → `grey_harvest` →
`grey_sweep` → `grey_sweep_modes`); and
the camera's own help text, which reaches only the a1 II's definition (section 16, step 9). `kit/provers/framepos_run.py`
and `kit/provers/memreg_run.py` read `not_by_file` from `data/<model>_fw<fw>/camera_<model>_fw<fw>.json` (with
`framepos_run.py` also reading `ZONE` and `FRAME_STEPS`, and `boxsize_run.py` reading `FRAME_TRAVEL`, from
`data/<model>_fw<fw>/hand_tables_<model>_fw<fw>.json`, and `memreg_run.py` reading `live_mode`, `mirrors`, and
`memory_sets.screen` from `camera_<model>_fw<fw>.json`), so both work on any body whose data files supply those tables.

**Where runs go.** In `runs/<model>_fw<fw>/`, one folder per camera; a run named on a command line (`<scan>`,
`<crawl>` below) is a folder there ([QUICKSTART, "Where the runs go"](QUICKSTART.md#where-the-runs-go)).

**What is settled, and what is left.** Start every session from the coverage ledger
([decision 23](decisions/0023-a-ledger-says-what-is-settled-and-a-proof-is-made-once.md),
[DATA_CONTRACTS](DATA_CONTRACTS.md#the-coverage-ledger-what-is-settled-and-what-a-proof-needs)), never from memory or
the log: `kit/tools/coverage.py` (the counts per tab and status), `kit/tools/coverage.py --todo` (what is left, by
expected yield, with what each next step needs) and `kit/tools/coverage.py --row "<label>"` (one row and what it rests
on). Run `kit/tools/leads.py --write` before `--todo`, so the ledger knows which records no setting covers ever changed
in the camera's downloads. Plan the session from `--todo`: remote work first, then one message to the owner per
physical action (section 9).

**Rechecking an already-mapped camera.** Start with `kit/tools/identify.py --camera`, `kit/tools/leads.py --write`, and
`kit/tools/coverage.py --todo` (plus `kit/tools/equipment_sweep.py --list` when checking newly attached accessories).
Use `--skip-settled` on `kit/prove_run.py` or target specific rows with `--rows`, `--retry-failed`, or `--redo` instead
of re-proving settled items; reserve `--skip-settled` on `kit/crawl_run.py` for single-run `--own` checks rather than
full Phase 1 `map_all.json` builds (holes fail `crawl_map.py` without `--own`). Finish with Phase 6 to refresh the
report, definition, and coverage ledger.

**Phase map and optimal execution order.** Phases 1 to 6 define the topics below; when running unattended
(`kit/tools/unattended.py`), run remote stages in this optimized order before physical owner checks:

- **Phase 1 (menus)** → `preflight`, `calibrate` (auto-scheduled when the active `hdmi_lan`/`hdmi_usb`/`osd_lan`/`osd_usb` profile is uncalibrated or its `_endpoint` is stale), `page_scan`, `crawl`
- **Phase 2 (ordinary, table, and special provers)** → `axis_walk`, `table_walk` before `pass2` / `prove_tables`, then remote special provers (`disp`, `filter`, `shootmode`, `focus_*`, `afreg`, `framepos`, `boxsize`, `memreg*`, `customshoot`, `mymenu`, `pp_reset`; `--profile reduced` uses statistical sampling by default)
- **Phase 4 (other modes)** → Movie and S&Q scans, crawls, mode proofs, and `Different Set for Still/Mv` (`KEEPS_APART`)
- **Phase 3 (greyed-out settings)** → Stage 3a (`unlock_prove`) before **Stage 3b (`grey_harvest` → `grey_sweep` → `grey_sweep_modes`)**, which runs *after* mode passes so earlier runs populate `grey_observations.jsonl`
- **Phase 5 (sessions with the owner)** → Batched physical checks (`--needs hand`: mode dial, grip orientation, memory slots across dials/modes, DISP, NTSC/PAL, optional resets), one physical action per message; re-run Stage 3b if physical states added observations *(own-words help text goes in `help_<model>_fw<fw>.json`, and private camera help capture is in [section 16, step 9](#16-new-model-first-day))*
- **Phase 6 (report and definition)** → `replay_proofs`, `proof_report`, `menu_tree`, `definition_update --write` (or `layer_definition.py` for incremental contributors), `build_docs`, `coverage --write --check`

### Phase 1: map the menu

0. **Benchmark PC timing** before scanning: `.venv/bin/python -u kit/tools/settle_probe.py calibrate --write` (once per PC
   for each eyes+link profile used — `hdmi_lan`, `hdmi_usb`, `osd_lan`, or `osd_usb`, with legacy `hdmi`/`osd` fallback;
   calibrated zero-drop `osd_lan`/`osd_usb` profiles unlock fast per-screen OSD settle windows: `0.25 s` menu rows,
   `0.30 s` interactive control screens, `0.45 s` transitions; `kit/tools/unattended.py` schedules it automatically
   before `page_scan` whenever the active profile is missing or its `_endpoint` is stale in `private/config.json`).
1. **Page scan,** Down only, one full lap: `kit/page_scan.py --mode Stills|Movie|S&Q --run kit2_page_scan[_movie|_sq]`,
   `--mode` naming the mode the camera is in, each mode's scan in a run of its own. A scan matches only frames from
   the eyes it was made with (HDMI or the camera's own picture), and no tool checks that: scan with the eyes the runs
   will use. A run refuses a scan of another mode, or one without its page model (step 3), and says what to run.
2. **The cycle file.** Check that it printed `cycle written`; without a full lap no prover takes the scan: scan again.
3. **Page labels.** `kit/page_model.py --vlm <scan>`. Labels the readers disagree on are read by eye off the frame into
   `checked_labels.json` (`{page: {slot: {label, frame, note}}}`), the owner's own confirmations into
   `user_labels.json`. Keep the two apart.
4. **Crawl.** This opens every safe row and walks its options, read-only, with MENU to cancel and
   a download diff before and after that must be empty:
   `kit/crawl_run.py --scan <scan> --run kit2_crawl[_mode]`. Use `--tabs Playback` for the
   Playback tab, and `--start-label ROW --limit 1` for a single row. A row whose Right opens an information notice
   is recorded as `notice` and left with MENU: the crawl never presses Enter, so the screen behind the notice is not
   mapped. Where that notice is a plain explanation with a single OK, name the row and the notice's whole text for one
   run, `--info-ok "ROW=PHRASE"` (section 8, "A row whose screen sits behind an information notice").
5. **Option labels and the map:** `kit/crawl_labels.py <crawl>`, `kit/tiebreak.py <crawl>`, then
   `kit/crawl_map.py <crawl> [<crawl> ...]` (`--dry-run` first), which writes `kit2_pass1/map_all.json`, the map Phase 2
   reads. Fix a label that came off a black or wrong frame by hand in `map.json`, saying how in the entry's `by` field;
   making the map again keeps it.
6. **Scope.** In `kit2_pass1/scope_draft.json`, exclude rows the rules forbid, put rows that change or blank HDMI
   in the OSD group, and exclude anything that governs the remote session; write each decision with its date and reason
   in `decisions`.

### Phase 2: prove

Pick the command by the kind of row or screen. A never-open action needs your owner's word, given as the `--allow`
shown (section 1, rule 2).

| Row or screen | Command |
|---|---|
| Carousel options' second axes (‹ ›), first | `kit/axis_walk.py [--rows ROW ...]` |
| Lists, carousels, number fields, checklists, side lists | `kit/prove_run.py` (below) |
| Fn Menu, Custom Key/Dial, My Dial, Image Quality tables | `kit/table_walk.py --rows ...`, then `kit/prove_run.py --tables --picker-sample [--picker-sample-k K] [--picker-sample-diff]` |
| Creative Look panels; White Balance grids; Picture Profile side lists | `kit/prove_run.py --looks`; `--wb`, then `--wb-corners`; `--pp PP1,PP2,...` |
| Rows that change or blank HDMI | `kit/prove_run.py --eyes osd` |
| Scales (a number between − and +), panel sliders | `kit/provers/scale_run.py [--sample] --row ...` (`--panel-row`) |
| Exposure Comp., Flash Comp. | `kit/provers/sdk_run.py --property ExposureBiasCompensation --row "Exposure Comp." --values missing` |
| Two-box screens (S&Q, Time-lapse frame rates) | `kit/provers/boxes_run.py --row ... --boxes "Left name,Right name"` |
| A list option that draws its own boxes (Zebra Level > Custom 1, Custom 2) | `kit/provers/optboxes_run.py --row "Zebra Level" --option "Custom 1" --probe`, then without `--probe` (HDMI eyes: its number boxes step fast, and one screen stalls the link over OSD) |
| Turned dialogs (camera held vertically) | `kit/provers/orient_run.py --grip down` (or `up`) |
| Checkbox grids (Focus Area Limit) | `kit/provers/grid_run.py [--row ROW]` |
| Shoot Mode set with the menu | `kit/provers/shootmode_run.py --start FILE` |
| DISP (Screen Display) checklists & Custom 1–3 sub-buttons | `kit/provers/disp_run.py [--in Stills|Movie|S&Q] [--custom-sub]` (`--custom-sub` opens wrench sub-buttons under decision 24) |
| Rows only another mode's menu offers | `kit/provers/mode_switch.py --to Movie [--mode M] --keep`, prove runs with `--eyes osd-all` and that mode's own OSD scan, map and `--context`, then `kit/provers/mode_switch.py --restore` |
| Recall Custom holds | `kit/provers/customshoot_run.py --allow "Reg. Custom Shoot Set" --hold N [--prepare "Shoot Mode=Manual Exposure"]`, then `kit/provers/customshoot_values.py --allow "Reg. Custom Shoot Set" --hold N --items "ITEM,..."` (or `--follow "ROW=OPT1,OPT2" --record KEY [--live-key KEY] [--hold-item ITEM=OPT] [--code-offset N]`) |
| Playback Filter Condition | `kit/provers/filter_run.py [--all] [--untick] [--items ...]` (`--all` includes Date, Folder, and conditional Still Image / Movie File Format rows) |
| AF Area Registration | `kit/provers/afreg_run.py --allow "Fn hold on the shooting screen" --areas missing` (or `--discover` before the definition exists) |
| Focus Area last-left, Magnifier & Enlarge Screen | `kit/provers/focus_extras_run.py --last-left` (`--magnifier --allow "Focus Magnifier"`, `--enlarge-screen --allow "Enlarge Screen"`) |
| A memory's copies | `kit/tools/set_twins.py --evidenced ''`, then `kit/provers/memreg_run.py --allow "Camera Set. Memory"` (`--look-tabs` / `--discover-not-by-file` for body profiles, `--exposure-modes` for P/A/S/M codes, `--aperture` only with explicit lens-motion confirmation); electronic shutter-speed mirror into a filled slot: `kit/provers/memreg_run.py --shutter --allow "Camera Set. Memory" --slot N` |
| Memory slot extras | `kit/provers/memreg_extras_run.py --allow "Camera Set. Memory" --slot N` with `--box-defaults`, `--finder-rate`, `--wb-custom`, or `--afreg-memory --allow "Fn hold on the shooting screen"` |
| Where a focus frame's place is kept | `kit/provers/framepos_run.py --allow "Camera Set. Memory"` |
| How far a focus frame travels | `kit/provers/framepos_run.py --allow "Camera Set. Memory" --edges`, then the hand tables' `FRAME_TRAVEL`, its runs in the hand evidence |
| Custom box size & travel | `kit/provers/boxsize_run.py --box "Custom 1" --allow "Camera Set. Memory" --allow "Focus Area's SET" --allow "Custom box Reset"` (`--probe front`, then `--tracking`) |
| Picture Profiles' own Reset, for the sample | `kit/provers/pp_reset_run.py --allow "Picture Profile Reset"`: `--peek`, then `--profiles PP1`, then a full run in Stills and one `--in Movie` (its docstring), then `kit/tools/make_sample.py <the download right after Initialize> --take "Picture Profile PP" --from <Stills pp_reset.json> --from <Movie pp_reset.json>` |
| My Menu's slots | `kit/provers/mymenu_run.py --allow "Add Item"` |
| Bracket fields | `kit/provers/bracket_run.py --option "Cont. Bracket" --look`, then without `--look` |
| Grey-out blocker sweeps & draft rules | `kit/tools/grey_harvest.py --write`, then `kit/provers/grey_sweep_run.py [--in Stills\|Movie\|S&Q] [--eyes osd] [--list]` |
| Unattended batch pipeline (CLI) | `kit/tools/unattended.py --plan` / `--dry` / `--profile reduced|full` (plans up to 31 stages starting with `preflight`, ordering `axis_walk` and `table_walk` before `pass2` / `prove_tables` and `unlock_prove` before `grey_harvest` -> `grey_sweep` -> `grey_sweep_modes` -> `report`, validating and running via `kit/tools/chain.py`) |
| Anything else | `kit/drive.py`, below |

- **Ordinary rows** (lists, carousels, number fields, checklists, side lists):
  `kit/prove_run.py [--scan S --map M --context C] --start FILE [--rows ROW ...]`.
  Without `--rows` it resumes: rows already proved, or failed, are skipped (use `--retry-failed`). A checklist behind
  an information notice is proved with the same `--info-ok "ROW=PHRASE"` its crawl took, the row named in `--rows`.
- **Assignment screens** (Fn Menu, Custom Key/Dial, My Dial, Image Quality tables):
  - Where a row opens behind a first-time screen ("Don't show this again." and OK) that the camera closes on MENU, name
    it by its whole text, as the run's message prints it: `kit/prove_run.py --tables --rows "Custom Key/Dial Set."
    --info-ok "Custom Key/Dial Set.=In the next setting screen, you can check the function assigned to a specific
    button by pressing that button on the device."` (`kit/table_walk.py` takes the same `--info-ok`).
  - A function that opens a setup screen of its own when chosen (a Recall Custom hold's registration, Rating Set,
    Recog. Target Select, the My Dial functions' My Dial Settings) is proved like any other: the key takes the
    function, the prover leaves the screen with MENU (its footer's Cancel; nothing on it is pressed, since Register
    would write the hold) and goes on. A radio list open on its saved option over the picker (Cnt Sht Spd Bst
    Settings, the speed the function uses) is left with Enter on that option, the choice it already holds. An
    information notice before the screen is left with MENU (its OK only where the camera refuses MENU and OK is its
    only button). The report credits such a function with the
    key's record alone: the records only such functions write are the screen's (the hold copied into its
    registration working copy). A saved Recall Custom hold is never chosen back to put the key as it was, because
    that copy outlives an upload; its proof is the key's record as the start file holds it, and the session's upload
    puts the key back. A function whose screen is not left with the key on its cell is learned into `own_screen.json`
    and passed over from then on.
- **Rows that drop one link** are proved over the other (LAN over USB, USB over LAN); batch them by link, so the owner
  swaps the cables once a batch.
- **Anything else, by hand-written presses:**
  `kit/drive.py --path ROW --press right --press "enter:REGEX"`. Enter needs a lit text the kit can read; on a screen
  that lights nothing it can read (the a1 II's MR Memory slots) `--press "enter!:REGEX"` is Enter you vouch for, once
  you have looked at the frame yourself and the regex pins that screen. Only with your owner's word: rule 8's default is no Enter on an unknown screen. Even then
  `drive.py` refuses it on a menu, submenu, the Main tiles or the shooting screen, on a screen whose text reads
  nothing, on a screen whose text names a never-open row (`--allow` lifts its own row's name, never the cards,
  Initialize, Reset Network Set., credentials, the camera's identity, a connection or its region, nor a Wi-Fi or
  Bluetooth setting or an address screen, whatever a decision names), and wherever
  plain Enter is refused; the log says "vouched". A press
  that meets the shooting screen is refused unless `--on-shooting KEY` names it, your owner's word (rule 14). Then
  record the proof yourself, keeping side effects (records an information screen's OK also rewrote) out of `changes`:
  into `kit2_pass2`'s `proofs.jsonl` with `"run"` naming the run whose `dat/` holds its files, or into that run's own
  `proofs.jsonl` with the run marked as a proof run (a `proof_run.json` in its folder, `camkit.runs.mark_proof_run`;
  for example, manually recorded `afreg_run.py`-shaped holds in `kit2_afreg`).

### Phase 3: settings greyed by another setting

> **Execution order:** Run Stage 3a (`unlock_prove`) alongside or right after Phase 2 proofs, and run **Stage 3b (`grey_harvest` → `grey_sweep` → `grey_sweep_modes`) after Phase 4 (other modes)** (and again after Phase 5 if physical states add observations), matching `kit/tools/unattended.py`.

To learn what greys a menu row, ask the camera: `kit/provers/greyrow_run.py --in MODE --row ROW` reads the row's Help
first and, only where its guide says no more than "This function is currently disabled.", presses Right once on the row
for the camera's notice, then MENU, or the notice's lone OK where it refuses MENU: never on a row the kit may not open
(one not yet seen opened on the body gets its Help alone), never twice on one row in a run, however it is spelled
(decision 7). The blocker its notice names is a lead, the setting to try,
never the values that grey the row: the value a start file holds is the owner's (decision 16), so `inactive_when`'s
values and the value that un-greys the row come only from runs where the kit set each value of that setting itself from
a known start file and saw the row grey or white (`kit/provers/mode_switch.py --set`, then `greyrow_run.py --look`,
which reads the row's grey with nothing pressed on it), every value classified before the entry is written. The words
stay in `runs/`.

`kit/unblock_run.py` turns each blocker off in the menu, walks and proves what that opened, then restores. Its blockers
that were switched by writing values into a file and uploading it are retired, and the script refuses them (rule 12).
For a state that needs another start file (File Format slots swapped, a gamma that allows Black Gamma), set it on the
camera, download it, and prove from it with `kit/prove_run.py --start`. On any body but the ILCE-1M2 the script stops
before anything connects: its blocker table (`BLOCKERS`) is the a1 II's, and another body's is a kit change still to
make. Until then prove each blocked row from a start file the camera wrote in the unblocked state, as above.

**Two-stage workflow (harvest first, confirm last):**

1. **Stage 3a — minimal unlock while proving:** Unlock only the blockers needed to reach hidden or greyed rows for
   Phase 2 proofs. Every `kit/crawl_run.py`, `kit/prove_run.py`, and `kit/provers/greyrow_run.py` run passively logs
   grey and white row/option observations paired with `.DAT` snapshot hashes into `<run>/grey_observations.jsonl`
   (`camkit.grey_obs`), building cross-state contrast pairs automatically as the mapping proceeds.
2. **Stage 3b — final grey-rule pass:** After all mode and physical-state passes finish, run
   `kit/tools/grey_harvest.py --write` (writes `runs/<model>_fw<fw>/grey_harvest.json`) offline, then preview and run
   `kit/provers/grey_sweep_run.py [--in MODE] [--eyes osd] [--list]`. The harvester diffs grey against white `.DAT`
   states, filters volatile records and unsafe/by-hand blockers (`SteadyShot`, `Flash Mode`, `Remote Shoot Setting`,
   USB, Network, `Shoot Mode`), merges with active known Sony blocker families, gates HDMI-signal-affecting blockers
   on `--eyes osd`, and lets `kit/provers/greyrow_run.py --sweep` capture post-set `.DAT`s and export validated draft
   rules into `draft_grey_rules.json` (also wired as the `grey_harvest` and `grey_sweep` stages in
   `kit/tools/unattended.py`).

### Phase 4: other modes

The owner moves the Still/Movie/S&Q switch (or `kit/provers/mode_switch.py` does through the menu).

1. Download in the new mode: the mode's start file, whose diff from stills shows the mode's own records.
2. Page-scan and model the mode's menu as it is now: the page counter is part of every page's key, so a scan from
   another state of the camera knows none of its pages.
3. Crawl it if the rows differ.
4. Prove the rows no stills proof covers.
5. Prove again the rows "Different Set for Still/Mv" splits (a stills and a movie record beside the record in use), and
   what each box does to them, ticked and unticked, from each mode. A box whose effect is proved goes into the hand
   tables' `KEEPS_APART`, with the runs and day that showed it in the hand evidence (`"evidence"`, `"untick"`), without
   which it is not written.

### Phase 5: sessions with the owner

Each step is one physical action, then `kit/tools/upload_check.py --diff REF TAG` (a refused download: section 8),
and `kit/tools/coverage.py --record` for the row it settles.

- **The mode dial,** P, A, S, M in each mode: the exposure-mode records.
- **Grip down and grip up:** the per-orientation Focus Area sets.
- **Memories registered in two modes and two dial positions:** the memories' own records.
- **DISP on the monitor and in the finder:** the display layouts.
- **NTSC/PAL Selector:** runs may switch between NTSC and PAL directly (handling the restart); the rows whose lists change in it are
  walked and proved through `kit/unblock_run.py --only` entries (the ILCE-1M2 only, Phase 3) over the OSD (`CAMSET_EYES=osd`), the two-box screens
  with `kit/provers/boxes_run.py`; then the run switches back, and a download checks the camera is as before.
- **Camera Settings Reset, then Initialize,** run by the owner: a download before and after each, the test values set
  through the menus, never by a file (rule 12), and never sound, light, motion, network, keys or dials. (The a1 II's
  owner allowed Camera Settings Reset only, decision 5; ask yours.) Then write
  `data/<model>_fw<fw>/settings_reset_<model>_fw<fw>.json` by hand
  ([its shape](DATA_CONTRACTS.md#the-reset-file-what-each-reset-puts-back)). After Initialize: section 14.

### Phase 6: report and definition

After new proofs, run these in order.

1. `kit/tools/replay_proofs.py` after any change to the parser, the container block or the volatile list.
2. `kit/proof_report.py`: per row, records and value labels against the definition (agrees, wording, missing, conflict,
   new). A run made only to check the kit carries no proof-run mark (remove the `proof_run.json` a prover wrote): its
   proofs, made in whatever state the camera was then, would be read beside the mapping's (decision 16).
3. `kit/tools/menu_tree.py --crawl <crawl> [--crawl ...]` (`--dry-run` first), and each other mode's
   (`--mode Movie --scan <the Movie page scan> [--crawl <its crawl>]`, S&Q likewise): the writer places each setting on
   its row from it. Then `kit/definition_update.py`, a dry run, then `--write` when its changes read right. What the mapping finds by hand goes
   into the hand tables file, written by hand ([which tables a new model's pass reads](DATA_CONTRACTS.md#the-hand-tables-file-what-the-mapping-found-by-hand)),
   how each was proved into the hand evidence file
   ([the hand evidence file](DATA_CONTRACTS.md#the-hand-evidence-file-how-each-hand-fact-was-proved)). Fix the kit's
   rules or the hand tables, never the definition by hand. When contributing onto an existing Draft or `mixed` definition
   without the earlier mapper's private runs, layer your public result with `kit/tools/layer_definition.py`
   ([Layering a second mapper's proofs](DATA_CONTRACTS.md#layering-a-second-mappers-proofs)), then run
   `kit/definition_update.py --from-data --write` and `kit/tools/build_docs.py`.
4. `--write` refuses (exit 1) while the report holds a question
   `private/evidence/<model>_fw<fw>/accepted_<model>_fw<fw>.json` does not accept: settle each with a proof, or look at
   it and accept it with why ([the accepted file](DATA_CONTRACTS.md#the-accepted-file-what-the-report-leaves-open)).
   The pull request carries the gate's count line.
5. Stage the definition (`git add editor/definitions/<model>_fw<fw>.json`), run the report and `--write` again:
   `git diff --exit-code editor/definitions/<model>_fw<fw>.json` must print nothing.
6. `kit/tools/build_docs.py`, `kit/tools/leads.py --write`, then `kit/tools/coverage.py --write` and `--check`
   (commit the seen file it writes in `data/`; never edit it by hand; the ledger's public form is printed, never
   kept: `--print`), then `cd editor && cargo test` and `.venv/bin/zensical build --strict`.

## 8. Pitfalls already paid for

Each line is a symptom, then its cause, then what to do.

**Screens and reading:**
- **An unknown screen after Right** → a screen type the reader lacks: the row fails closed. Look at the frame, then add
  a reader or a special prover.
- **OCR noise:**
  - Icons read as letters ("S&d", "sad", "#", "4e", "MR ", "(V)") → read the frame by eye into
    checked labels.
  - Words run together or split ("WakeOn LAN", "ResetNetwork Set.", "Forma t", "Pre-AFOn") → a never-open pattern with
    a space in it, or a word boundary at its end, never matched them: with one space dropped, 54 of the a1 II
    definition's 95 never-open labels read as ordinary rows in the press checks. The guards judge every such pattern
    without its spaces too, the reading with
    every space taken out and the reading with its CamelCase set apart (`camkit.safety._glued`, `_sources`, `_camel`);
    the actions are matched whole, so "File Format" run together is no "Format". What permits (a class a decision
    lifts, a row it opens, an armed confirmation) needs the readings spaced as read to agree (`plain_view`), and a
    decision names its rows as the camera writes them. `kit/tests/test_guards.py` drops and puts in a space in every
    never-open label of the definition.
- **A label carries state, not a name** ("User1: (No Import)", "Spot: Standard") → strip the
  state, or use `VALUE_FIXES`.

**HDMI and the link:**
- **HDMI black** → Auto Framing On, a Framing Stabilizer preview, or the rear screen folded in (which also refuses the
  remote session until opened). The prover then looks at the OSD.
- **The capture dies after a frame-rate change** → the HDMI format follows the movie settings. Restores need no HDMI.
- **MENU unanswered just after a download** → the menu is locked while the camera shows its saving notice. The kit
  waits 4.5 s (`LOCK_S`), or, with HDMI eyes in Stills or Movie and with OSD eyes over the LAN in Stills, until the
  shooting screen is back after the notice, with HDMI eyes however long the notice stays (`camkit.session.wait_lock`).
  Never press MENU twice on a slow menu.
- **The menu reopens after a download with the focus in the group column** → the position matches no page of the
  scan. The kit steps by Up or Down to the nearest group of the tab it may enter, never one that is never-open or reads
  one letter off a never-open group's or action's name, and presses Right once onto its rows; with no such group it
  presses nothing and the run stops. A jump by the columns never enters such a group either. A menu that
  still matches no page fails closed ("the menu opened on a screen the scan does not know") and the restore puts the
  start file back: run it again. How the column is read: `kit/crawl_run.py`, `from_groups`.
- **The menu opens on the Main tab's page ("Main 2/63")** → the camera reopens its menu where a run last closed it, and
  no page scan holds the Main page. The kit goes off it by the columns, Left, Down to the Shooting tab, Right, never an
  Enter or a press on its tiles (`kit/crawl_run.py`, `from_main`); or close the menu on another page by hand.
- **Tabs or rows skipped at S&Q Frame Rate 1fps** → in that state the a1 II moved two tabs for some single presses
  (one press sent each, Focus to Network and Network to My Menu), and two 1fps row walks ended one row off.
  Every run now ends at its start download in that state, nothing more pressed (exit 7); a run whose own choice lands
  there (seen in its next download) presses nothing more but MENU and puts its start file back; a switch that would land
  there is not made, and neither `mode_switch.py --set` nor `drive.py` chooses it (`kit/camkit/slow_states.py`): set
  another rate by hand, or load a file that holds one.
- **A row's icon reads otherwise on its lit bar than on its page** → OCR reads a row's icon as letters, and reads it
  differently with the row lit (the a1 II's IP Address Setting: the page scan's readings show the Wired LAN icon glued on
  in one reading and set apart in another; the lit bar shows it with a letter misread). The kit takes the icon the page
  scan read glued on, as a word of the page's own group, and on the live bar that icon with at most one letter misread,
  dropped or put in, glued on or set apart, where the bar forms no other label the kit knows; anything else fails
  closed ("its bar does not read it"). A look at such a row's frames with the kit's own OCR shows the bar's shape.
- **No HDMI frames and no OSD image at the start of a session** → the monitor is asleep, or the HDMI cable is out: ask
  the owner to wake the camera by hand and check the cable.
- **"the camera's remote link reported a network error while this screen was on show"** → a screen whose picture the
  camera cannot send while the kit reads its screen through the link (OSD eyes) stalled the session; the kit sends
  nothing, waits for the link to recover by itself (about a minute), then cancels with MENU and restores. HDMI eyes
  avoid it.
- **The viewfinder rows answer "This function is currently disabled."** → the HDMI cable is in. With it out they open
  only with the finder in use (eye sensor covered, monitor folded in): the owner's actions, one per message.
- **"Connect_SSH_GetFingerprintFailed"** → SSH port 22 is closed. Remote Shooting is off, or bound
  to USB, or the camera is asleep, or the screen is folded in.
- **"camera does not allow a settings download now"** → the dial is on 1-3, or the camera just
  woke.

**Proving and restoring:**
- **A row's starting option has no proof** → prove it from another start: a pass-3 entry with `"first"` (the ILCE-1M2
  only, Phase 3), `kit/provers/boxes_run.py --first BOX=VALUE`, or
  `kit/prove_run.py --first "ROW / OPTION=VALUE" --rows "ROW / OPTION"` for a carousel option's second axis.
- **Every row fails on the way to it ("a screen was not the one the scan recorded") after a camera reset** → the page
  count changed, so every stored scan is stale: section 14.
- **"Back on the saved value, records still differ"** → a first-use record, a record written on
  every OK, or a one-way flag. Note it as found; the upload restores the camera.
- **An information screen after OK** (it may have a "Don't show this again" box) → leave it with MENU; its OK goes
  only where the camera refuses MENU there and OK is plainly its only button, never ticking the box
  (`camkit.live.leave_notice`). A notice that starts "not available as follows" is a refusal (the a1 II refuses MENU on
  it): the proof records it as not applied. A note before a row's own screen (Mode Dial Control Set's) passes only so,
  or as `--info-ok` names it.
- **A row whose screen sits behind an information notice** with a single OK (the a1 II's Different Set for Still/Mv,
  then its checklist) → the crawl records `notice`, so pass 1's map has no row for it, and the prover fails at the
  notice. Look at the notice's frame first. Only for a notice that explains and asks nothing (no "?", no Cancel or
  second button, nothing its OK starts, applies, sends or deletes; when unsure, ask the owner), walk the row alone,
  named as the camera writes it, with the notice's whole text as one unbroken phrase:
  `kit/crawl_run.py --start-label ROW --limit 1 --info-ok "ROW=PHRASE"`; then `kit/crawl_labels.py`, `kit/tiebreak.py`
  and `kit/crawl_map.py --own` on that crawl, and `kit/prove_run.py --map <that crawl>/map.json --rows ROW --info-ok
  "ROW=PHRASE"`. One row per `--info-ok`, never a never-open row, never with `--network`; the crawl prints the notice's
  text when the phrase leaves part of it out. The kit presses that OK once a visit and only on the notice as named,
  else records `notice (named, not passed: ...)` and the prover fails the row; the camera's own Enter check judges it
  again at the press. How the phrase is compared and what the press checks: `kit/crawl_run.py`'s docstring and
  `--help`.
- **A choice that also rewrites key assignments or other rows** (Flexible Exp. Mode) → keep those
  records as side effects, not as the row's changes.
- **The definition got wrong labels for linked records** → a shared flag (`KEEP_LABELS`), or side
  effects recorded as changes. Labels copied by analogy stay unproved until a proof names them.

**Running unattended:**
- **A wait loop never ended** → `pgrep -f name` matched the waiting shell's own command line. Wait
  on the process number.

## 9. Working with the owner

- **One physical action per message,** said exactly, for example: "Turn the mode dial to **A** and
  tell me." Wait for their reply, then download and check. Say what you found before the next
  step, and say what to undo at the end.
- **Say up front what an action costs.** Initialize wipes the network setup, the FTP settings and
  the memories. Registering a memory overwrites it. Cables may need moving. HDMI goes off
  while the viewfinder is in use.
- **The owner sometimes does something other than what was asked** (the dial on S, not A). The
  download says what happened; read it, never assume.
- **The owner decides the scope.** Ask before long runs or anything that changes their setup;
  never decide that something is "good enough" for them.

## 10. Recovering from a stopped run

A run whose cleanup presses could not get back to the shooting screen restores all the same when its last screen is
one the reader knows (a menu, list, table, panel or notice) that asks nothing (`kit/runner.py` `close_for_restore` restores over open option lists safely). Over any other screen, or one it
cannot read, nothing is restored and the link is not closed: the run writes `RESTORE_BY_HAND.json`, asks you to clear
the screen by hand (MENU or Cancel, never OK) and exits with status 5 once the shooting screen is back or the link has
gone; a STOP does not close it, a second Ctrl-C does. Then put the start file back with `kit/tools/upload_check.py`.
A row's first open on the body (section 16) that lost the link or changed a record leaves `RESTORE_BY_HAND.json` and
exit status 5 too: look at the camera first, then the same.

1. Do not start anything new. Look at the camera:
   - HDMI (`HdmiSource.grab`), and the OSD (`link.osd`) if HDMI is black;
   - is a dialog open?
2. **A plain menu page or submenu:** opening a fresh connection usually closes it; otherwise press
   MENU. **A dialog:** MENU cancels it. Never Enter.
3. Run `kit/tools/upload_check.py START.DAT`. It must end with 0 differences, or only the records a file
   cannot set, each listed by name.
4. Read the log: which row, which press, which screen. Fix the cause in the kit (and add a test from
   the saved frame) before running that row again. Resume with `--rows` for what is left.

## 11. Time, power and heat

- **Time:** a full menu scan takes about 2 min, a crawl about 25 min per mode, a proof 14-30 s per option (a stills pass
  is roughly 2,500 proofs over 10-20 h; reduced sampling cuts repeated picker/scale counts substantially). Plan
  overnight runs only with the owner's agreement.
- **Power:** use external mains/USB-PD power; `kit/tools/preflight.py` checks charging/external power before unattended
  runs start (`--allow-battery` overrides with explicit confirmation) and warns when battery is low.
- **Heat:** `kit/tools/preflight.py` also checks camera thermal warnings and confirms whether `Auto Power OFF Temp.` is
  set to `High` for long or Movie-mode batches (or `--keep-standard-temp`). Stop and let the camera cool if it warns
  of temperature.

## 12. Records and definitions, for reference

**A proof record** (`runs/<model>_fw<fw>/<run>/proofs.jsonl`, one line):

```json
{"path": ["Center Marker"], "kind": "list", "index": 1, "label": "On", "shown": "On", "vlm": "On",
 "chosen_frame": "118317_down.png", "row_frame": "118318_enter.png", "dat": "118319_Center-Marker-1.DAT",
 "base": "118303_Marker-Display-1.DAT", "changes": [{"key": "global:0x0324", "before": 0, "after": 1}],
 "notice": null, "applied": true, "context": "Movie mode"}
```

A definition's settings: [DATA_CONTRACTS](DATA_CONTRACTS.md#a-setting). Notes say what a person needs, in the
definition's own words: which records move together, what a file cannot set, which mode or orientation writes the
record, and what is unknown.

## 13. A round trip at the end

A map is only useful if a file the editor writes loads on the camera as intended. The round trip is the owner's own
act, with their own editor: you ask them for it, one step a message (section 9), and check what the editor reports;
you never edit a file in the editor or write one to the camera through it yourself (rule 12).
1. Ask the owner to edit a downloaded file in the editor: several settings, including an array slot and a memory-set
   record, which you may suggest.
2. Ask them to write it with the editor's "Write to camera" (the kit's own upload refuses an edited file). The editor
   reads the camera back after its restart and lists every record that differs from the file sent
   ([Camera link](editor/camera-link.md#writing-to-the-camera)); ask them to show you that list.
3. From that list, check that every edit took and nothing else moved. Anything rejected or rewritten goes into the
   definition's notes.
4. Then the owner's own file goes back on the camera, as at the end of every session (rule 5).

## 14. After a camera reset

After the owner's Initialize, before the next run (after Reset Network Set., the first item alone):

- **The login.** The camera now shows a new fingerprint, so the link sends it no login and says what to do. The owner
  forgets the camera in the editor (Connect to the camera, Known cameras) or removes its lines from
  `~/.config/camset/known_cameras.json`, sets up the camera's access authentication again, and types the new user name
  and password into `~/.config/camset/network.json` themselves.
- **HDMI.** Both outputs are back on Auto: set them to 1080p again (QUICKSTART, step 5).
- **New files.** Where the owner keeps the reset, download a new owner's file before anything else changes: an old
  one, uploaded, would undo the reset. Then make a new start file (QUICKSTART, step 5).
- **New page scans** of each mode (Phase 1, steps 1 to 3): the page count changed, so no stored scan matches.

## 15. What "done" looks like

- Every row of every mode's map is proved, or excluded with a written reason, and `kit/tools/coverage.py --todo` lists
  nothing you could still do without equipment, a decision or a kit fix.
- `kit/proof_report.py` shows no unexplained conflict or missing value, and `kit/definition_update.py` (without `--write`)
  prints its gate line with every open question accepted. Every proved record has value labels the camera showed, and
  the inferred ones (section 6) are only on readouts and flags.
- The evidence was re-checked offline (section 6).
- Records only the owner can change (dial, orientation, registration, resets) are proved in sessions, and records a
  file cannot set carry a note saying so.
- The `data/<model>_fw<fw>/` folder holds the files [Data files](DATA_CONTRACTS.md#what-a-mapping-delivers) lists as
  required, `kit/tools/coverage.py --check` passes, and the model's page is in `docs/models/`. The definition is as
  `kit/definition_update.py --write` wrote it, opens the owner's files in the editor, and no other camera's definition
  changed; `kit/tools/check_public.py --all` exits 0, and its evidence stays in `private/`. When contributing
  additional proofs onto a shared Draft or `mixed` definition without the earlier mapper's private runs, layer your
  public result with `kit/tools/layer_definition.py` ([Layering a second mapper's proofs](DATA_CONTRACTS.md#layering-a-second-mappers-proofs))
  rather than overwriting the shared file directly.
- The camera holds the owner's own file again: an upload, then a download that differs only in the records a file
  cannot set.
- No setting is listed in fewer camera menus than its top row stands in. `kit/definition_update.py` prints any it finds
  ("menus: N settings below M rows ..."); crawl or prove them in those menus' modes (DATA_CONTRACTS, the camera's
  menus).
- The tests pass (`kit/tests`, `cargo test` in `editor/`), and the notes and the memory map are current.

## 16. New model: first day

After QUICKSTART's step 6, on a layout `kit/tools/identify.py --camera` did not call KNOWN (QUICKSTART's step 4 has
read the model, the firmware and the layout, started the camera's runs folder and drafted the camera file's `file`
block):

1. **Read the model's whole Help Guide,** every page: each item's options, the modes it appears in, what greys it out,
   the default and reset lists, and what Save/Load Settings leaves out. Keep your notes from it in your `private/`
   (decisions 13 and 18: Sony's text is never published), to plan, never as proof. Only its menu list goes in `data/`:
   `help_guide_menu_<model>_fw<fw>.jsonl`, one line per item with its tab, group, name and modes.
2. **Check the screens.** Open one screen of each type by hand while `kit/tools/hdmi_watch.py` records, and score the
   readers on those frames; recalibrate the HDMI crop and recut templates where they miss.
3. **Download twice with nothing changed, and once after turning the camera,** to find the volatile records, and write
   them into the camera file (`volatile_records`) before the first crawl, or every row fails its last diff. For a body
   whose container block already parses cleanly, `.venv/bin/python kit/tools/identify.py --camera --init-camera`
   scaffolds `data/<model>_fw<fw>/camera_<model>_fw<fw>.json` with `section_counts`, `file`, and live
   `volatile_records` from two read-only downloads ~1.5 s apart. Add `"display_name"` (the marketing name
   photographers know the body by, such as `"α1 II"` or `"RX1R III"`) and `"partial": true` (when mapping without a
   firmware Draft underneath) to that file.
4. **Upload the download back and download again** to find the records a file cannot set.
5. **Find the records that hold an owner's own data,** this body's own ids, and write them into the camera file
   (`personal_records`), as
   [DATA_CONTRACTS](DATA_CONTRACTS.md#records-that-hold-an-owners-own-data-personal_records) says: each change made by
   the owner's own hand and asked first; the bytes the diff prints are the owner's: copy them nowhere, not into notes,
   the camera file or a message.
6. **Find the live mode record** and write it into the camera file (`live_mode`): download once in each position of
   the Still/Movie/S&Q switch (the owner's hand); the live record whose value follows the mode is it.
7. **Blank cards, then one picture.** Ask the owner to put in cards that hold nothing they want kept and to leave them
   in for the whole mapping, then to run `kit/tools/owner_statement.py cards` in their own terminal: only they answer
   it. A row the kit has not yet seen opened on this body opens only with that statement, under `RESTORE_BY_HAND`
   (`kit/camkit/first_open.py`: `crawl_run.py` checks each with a download and skips and records it without the
   statement, `drive.py` takes `--press right` alone for it, named as the `--path`'s last row, never reached by its
   presses), and Format and Delete stay refused. Then, with the owner
   at their terminal, `kit/tools/take_picture.py` puts one picture on the card for the Playback rows (decision 2).
8. **Then QUICKSTART's steps 7 to 9,** the first proved setting, **and Phase 1** (section 7). How long the work takes
   is in section 11.
9. **Read the camera's own help** for every row (`kit/help_run.py`) and every option
   (`prove_run --help-text`) once Phase 1's maps exist: C4 opens it where the footer draws the help
   button, and the kit sends it on no other screen (decision 7, rule 13). Then
   `kit/help_reads.py` reads every saved guide frame again with the VLM readers, where OCR slips. For the ILCE-1M2,
   `definition_update.py --write` puts the text they settled on into your `private/help/` (decision 13); for a new model
   it stays in its `runs/<model>_fw<fw>/` until that model's help reading is wired into its definition (the
   ILCE-1M2's tables do it for that body only).


# Contributing

A pull request here is one of two kinds:

- **A camera's data,** made with the mapping kit on that camera: a `data/<model>_fw<fw>/` folder for one body and
  firmware. Start with [AGENTS.md](AGENTS.md); an AI agent walks you through the mapping.
  To take in a newer kit, merge `origin/main` into your mapping branch (in a conflict, keep your own `data/` files and
  the project's version of everything else), then run `kit/proof_report.py` and `kit/definition_update.py --write` again
  (and `kit/tools/coverage.py --write`, which writes your seen file where your looks file is, then `--check`; a
  coverage file your branch still tracks in `data/` is no longer kept, so `git rm` it; the changelog's Read first says
  what else). A clone made before 2026-11-11 shares no history with this one: clone afresh, copy `private/`, `runs/`,
  `data/<model>_fw<fw>/` and your model page across, not your definition, and make again by hand any change you made
  to a kit file (the never-open list in `kit/camkit/safety/`). Then write the definition afresh:
  `kit/proof_report.py --no-definition`, `kit/definition_update.py --write`, then both again without `--no-definition`.
- **Code and docs:** the editor (`editor/`), the kit (`kit/`) and the docs site (`docs/`). The commands are in the
  README, [Develop](README.md#develop). Run `.venv/bin/python kit/tools/verify_ci.py` for full local CI parity before
  opening a pull request or pushing. The kit's tests that read the owner's frames, evidence and config skip in a
  fresh clone, in CI and in an agent's worktree, so before a kit change lands the whole suite is run once in the clone
  that holds `private/` and `runs/`. A test that needs the owner's config on purpose asks for it with the
  `owner_config` fixture (`kit/tests/conftest.py`). A bug fix on one camera, view, helper, or platform checks every shipped definition, twin implementation, UI surface, and OS target for the same defect and adds a regression or fleet-wide invariant test ([decision 29](docs/decisions/0029-every-fix-sweeps-all-cameras-and-surfaces-and-locks-in-a-check.md)). Internal refactors update every caller in the same change and delete superseded paths rather than keeping backwards-compatibility shims ([decision 31](docs/decisions/0031-clean-breaks-over-backwards-compatibility-shims.md)).

Everyone taking part keeps to the [Code of Conduct](CODE_OF_CONDUCT.md).

## What "verified" means here

The kit proves every record by a differential proof: it chooses one option on the camera, downloads the settings file
before and after, and keeps the frames that show the option, so each value comes with its evidence. Pass 1 maps the
menus read-only, pass 2 proves each option and pass 3 the settings another one greys out
([the kit's design](docs/KIT_PLAN.md#how-a-value-is-proved)). A camera is done when the playbook's
[section 15](docs/REMAPPING_PLAYBOOK.md#15-what-done-looks-like) holds: among other things, `kit/proof_report.py`
shows no unexplained conflict or missing value.

The docs use two levels. A camera **mapped and proved by the kit** (currently ILCE-1M2, firmware 4.00, and ILCE-7M5,
firmware 2.00) has files the editor can edit; any Draft or unmapped camera opens view-only by default, and the README's
[Supported cameras](README.md#supported-cameras) says how far its files open.

## What the maintainer checks

- **On every pull request, automatically:** the sign-offs (`.github/workflows/dco.yml`), the publish guard over every tracked file
  (`kit/tools/check_public.py --all`) and, by the same rules, over every file each commit of the pull request adds or changes (`--commits`), and generated-file currency (`kit/tools/build_docs.py --check`); when kit/data/schema/definition inputs change, `.github/workflows/kit-ci.yml` runs the full kit test suite on Linux, Windows, and macOS plus ruff, C++ self-tests, and JSON Schema checks (docs-only pull requests run the fast doc/public pytest subset on Linux); when editor sources or shared build/packaging inputs change, `.github/workflows/editor-ci.yml` runs the editor's build, tests, Windows installer compile check, and clippy on macOS, Windows, and Linux plus MSRV; when a pull
  request changes `editor/Cargo.lock`, `editor/Cargo.toml`, `editor/.cargo/audit.toml`, `kit/requirements.txt` or
  `kit/requirements-rapidocr.txt`, `.github/workflows/audit.yml` (which also runs every week) checks crates and packages against
  the known vulnerabilities; and when a pull request changes
  the docs, viewer, data or definitions, `.github/workflows/docs.yml` builds the docs site (`zensical build --strict`)
  and definition viewer without deploying (pre-commit hooks also check it locally).
- **By hand:** the pass-2 report's counts and conflicts and the writer's gate line (`kit/definition_update.py` without
  `--write` prints "gate: … open questions …"; the report stays in your `runs/`, so the template asks you to paste
  both); the personal records listed in your camera file and how each was found, or what was tried before an empty
  list (the template asks for it: the records' ids only, never the bytes a diff printed), and any record a pull
  request takes out of a camera's list or whose default bytes it changes, which the publish guard stops for this
  look. For a new camera the maintainer reads every `keep_text` entry as text that will be published and every
  default's bytes as bytes that will be published: the guard has no older list to compare them with. The coverage
  ledger, which a pull request does not carry: the maintainer prints it from the pull request's own files
  (`kit/tools/coverage.py --camera <model>_fw<fw> --public-only` for the counts, `--print` for every row and value),
  where the kit's tests check its schema and words for every definition. And spot checks. The maintainer does not go through your runs, and the proof viewer is yours: it is
  built only from the runs on your computer, to check each value against your camera's screens, and is never sent. A camera of the maintainer's own model, the ILCE-1M2, can be re-checked on the
  maintainer's body.

## What a contribution must keep

- No text from Sony's In-Camera Guide or Help Guide: help is written in your own words
  ([decision 13](docs/decisions/0013-sony-s-help-text-stays-private.md)).
- No values or names from anyone's camera ([decision 16](docs/decisions/0016-the-owner-s-values-never-reach-the-schema-or-the-docs.md)):
  the only settings files published are the definitions' samples, which `kit/tools/make_sample.py` scrubs of text and
  of the records your camera file lists in `personal_records` (a lens list with serial numbers, a file-name prefix;
  [DATA_CONTRACTS](docs/DATA_CONTRACTS.md#records-that-hold-an-owners-own-data-personal_records)).
  `kit/tools/check_public.py` refuses a commit that tracks `private/`, `runs/`, a file of Sony's SDK, a settings file
  no definition names as its sample or another binary file, and any MAC address, private network address, serial-number value, e-mail address or home
  folder but the placeholders the docs use, or a path in `private/` other than the places
  [decision 18](docs/decisions/0018-one-public-codebase-with-a-private-overlay.md) names. It finds your name only when
  your `private/config.json` lists it under `"private_strings"` or your `private/` holds the camera's properties
  (`private/data/picture_profile/properties.json`), a public address of yours only when it is in your
  `private/config.json`, and help text too close to the camera's only with your `private/help/`. So before the pull
  request, also search your diff for your name, your camera's serial number where nothing labels it as one, and any
  public address of yours.
- Your camera's definition as `kit/definition_update.py --write` wrote it, never edited by hand, and no other camera's
  definition changed. It is lean: how, when and in which run each thing was proved is in your evidence file,
  `private/evidence/<model>_fw<fw>.json`, which is never sent, and `kit/tools/check_public.py` refuses a definition
  that carries any of it ([decision 16](docs/decisions/0016-the-owner-s-values-never-reach-the-schema-or-the-docs.md)). What your mapping found by hand
  goes into your camera's hand tables file, `data/<model>_fw<fw>/hand_tables_<model>_fw<fw>.json` (the playbook,
  Phase 6: names, value tables and facts, only the tables your camera's pass reads, which
  [Data files](docs/DATA_CONTRACTS.md#the-hand-tables-file-what-the-mapping-found-by-hand) lists), sent with the
  `data/` folder; how each was proved stays in your `private/evidence/<model>_fw<fw>.hand.json`, never sent. A fix to
  what one of the ILCE-1M2's records means goes into its hand tables file,
  `data/ILCE-1M2_fw4.00/hand_tables_ILCE-1M2_fw4.00.json` (the hand proofs are the
  maintainer's, in `private/evidence/`), and the maintainer rewrites that definition from them
  (`kit/tools/build_docs.py --write-definition`, which needs the camera runs and the hand evidence only the maintainer has); a fix to a camera
  file in `data/` reaches its definition with `kit/tools/build_docs.py --definitions`, which needs no runs.
- The camera set to English while you map it: the kit's readers and menu trees were built on English menus, and
  [decision 8](docs/decisions/0008-by-hand-only-usb-language-region-and-network-identity.md) leaves the language to your
  hand.
- No files from `private/`, `runs/` or Sony's SDK (`kit/sdk/`)
  ([decision 18](docs/decisions/0018-one-public-codebase-with-a-private-overlay.md); the SDK's terms:
  [RELEASING](docs/RELEASING.md)).
- None of them in any commit either: a pull request publishes every commit of its branch, so open it from a fresh
  branch with one commit of your final files:

  ```sh
  git fetch origin && git switch --no-track -c my-camera-pr origin/main
  git checkout <your mapping branch> -- data/<model>_fw<fw> 'editor/definitions/<model>_fw<fw>.*' docs/models/<model>_fw<fw>.md
  .venv/bin/python kit/tools/build_docs.py --no-viewer     # the record names and the nav entry
  git add mkdocs.yml docs/formats/sony_camset_ids_<model>_fw<fw>.ksy
  git commit -s -m "<model>_fw<fw>: data and definition"
  git log --oneline origin/main..HEAD                      # exactly one commit
  ```

  Push it to your fork and open the pull request from it.

You do not need a background in verification: the kit does the proving. You need patience (how long it takes: the
playbook's [section 11](docs/REMAPPING_PLAYBOOK.md#11-time-power-and-heat)), the camera, and the hardware
[QUICKSTART](docs/QUICKSTART.md#what-you-need) lists.

## Sign off every commit

Commit with `git commit -s` (or `git commit --amend -s` for the last commit). It adds a `Signed-off-by:` line with your
name and email, which certifies the [Developer Certificate of Origin](https://developercertificate.org/): that you have
the right to submit the work under the project's MIT licence. It is the project's lightweight stand-in for a
contributor licence agreement. `.github/workflows/dco.yml` runs `dco-check` on each pull request and fails it when a
commit is not signed off. The sign-off carries the name and email in your git settings (`git config user.name`,
`user.email`), and they become public with the commit.

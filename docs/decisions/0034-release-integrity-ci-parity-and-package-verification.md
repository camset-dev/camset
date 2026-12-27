# 34. Release integrity, CI parity, and package verification

- **Date:** 2026-12-25
- **Status:** accepted
- **Area:** Engineering Process & Releases
- **Rule:** Every release passes local CI parity, pinned locked builds, native OS package smoke tests, SHA256SUMS checks, and Sigstore provenance attestation.

## Context

Camset distributes desktop binaries across macOS, Linux, and Windows plus a single-file browser viewer (`camset-viewer.html`). Silent drift between local checks and hosted CI, unpinned build dependencies, or unverified release artifacts could ship a broken installer or an untrusted download — and macOS/Windows packaging defects (such as bundle launch or installer metadata issues) are only caught by testing the built package itself.

## Decision

Every release follows the pipeline documented in [RELEASING](../RELEASING.md) and enforced by `.github/workflows/editor-release.yml`:

1. **Full local CI parity before pushing:** Run `kit/tools/verify_ci.py --msrv` (and `--release-check` after bumping `editor/Cargo.toml`, `editor/Cargo.lock`, `CHANGELOG.md`, and `docs/index.md`) so `ruff`, full `pytest`, `kit/tools/check_public.py --all`, `kit/tools/build_docs.py --check`, `cargo test`, `cargo clippy`, `cargo about`, MSRV checks, `editor/web/tests/live_contract.test.mjs`, and `zensical build --strict` all pass locally first.
2. **Wait for green `main` before tagging:** Maintainer changes land through a Gitea pull request once all 3-OS Gitea CI checks pass, merged `fast-forward-only` (preserving commit authorship) and fast-forwarded to GitHub (`git push github main`); external contributor pull requests on GitHub remain gated by GitHub's `main` ruleset (`Editor CI`, `Kit checks`, and `Sign-offs`). Gitea's `release.yml` skips its duplicate `verify_ci.py` pass only when the tagged tree already passed all three Gitea CI OS contexts. Wait for every triggered `main` workflow (`Docs site`, `Dependency audit`) to succeed, and only then push the annotated tag `v<version>` separately.
3. **Pinned and locked release builds:** Every GitHub Action in `.github/workflows/editor-release.yml` is pinned to a full commit SHA, and every `cargo build`, `cargo test`, and `cargo about` invocation passes `--locked`. Release packages never bundle Sony's Camera Remote SDK or private data ([decision 18](0018-one-public-codebase-with-a-private-overlay.md)).
4. **Native OS package smoke tests:** Release builds and `editor-ci.yml` verify each packaged artifact directly: macOS mounts the `.dmg`, runs `codesign --verify --deep --strict`, and exercises `Camset Editor.app --headless`; Linux unpacks the tarball, runs `install.sh` with a space in `HOME`, and exercises the installed binary; Windows builds the Inno Setup installer (`ISCC.exe`) and zip, verifies version metadata, and exercises `camset_editor.exe --headless`. `kit/tools/smoke_packages.py` mirrors these checks locally.
5. **Checksums and Sigstore provenance:** The release job attaches `SHA256SUMS` covering every release file alongside `actions/attest-build-provenance` attestations (per [Code signing policy](../CODE_SIGNING_POLICY.md)). After publication, at least one download is verified with `SHA256SUMS` and `gh attestation verify --repo camset-dev/camset --signer-workflow camset-dev/camset/.github/workflows/editor-release.yml --source-ref refs/tags/v<version>`.

## Consequences

- Packaging, lockfile, and cross-platform regressions are caught before a release tag becomes public.
- Users can independently verify both byte integrity (`SHA256SUMS`) and exact source/workflow provenance via Sigstore.

# 31. Clean breaks over backwards-compatibility shims

- **Date:** 2026-12-25
- **Status:** accepted
- **Area:** Engineering Process & Releases
- **Rule:** Internal code, APIs, and UI state make clean breaks without compatibility shims; only Sony formats, ADR 11, and serde defaults keep compatibility.

## Context

Keeping dual paths, renamed-key aliases, fallback payloads, and deprecated helper wrappers around after refactoring internal code adds dead branches, obscures which path is authoritative, and multiplies the test surface without helping users. Because the Desktop Editor, Web Editor, mapping kit, and Proof Viewer live and ship together in one repository, callers can be updated atomically in the same change ([decision 29](0029-every-fix-sweeps-all-cameras-and-surfaces-and-locks-in-a-check.md)).

## Decision

Prefer clean breaks over backwards-compatibility code across all internal interfaces:

- **Update every caller and delete the old path:** When an internal Rust/Python/C++ function, Web API request or response field, browser `localStorage` or UI state key, CLI flag, or helper wrapper is renamed or replaced, migrate every caller and test in the same commit ([decision 29](0029-every-fix-sweeps-all-cameras-and-surfaces-and-locks-in-a-check.md)) and remove the old name, alias, and fallback branch immediately.
- **Fail closed rather than keeping legacy wrappers:** Do not retain deprecated fail-open convenience wrappers beside newer strict parsers or loaders.

### Explicit exceptions

Backwards compatibility is kept **only** at real external or persisted boundaries:

| Boundary | Rule |
|---|---|
| **Sony camera file formats** (`CAMSET*.DAT`, `FTPSET*.DAT`) | Always read older firmware container and record encodings produced by real Sony bodies. |
| **Camera definitions** (`editor/definitions/*.json`) | Stay additive per [decision 11](0011-the-editor-s-schema-is-the-contract-and-it-only-grows.md) so a newly mapped definition opens in an existing editor without a release, unless `definition_format` is bumped. |
| **User-persisted files** (`prefs.json`, crash-recovery journals) | Rely on standard `#[serde(default)]` (and ignoring unknown fields) so upgrading the editor never crashes on an older file, without keeping bespoke migration shims or field aliases. |
| **Existing local mapping archives** (`runs/`, `private/`) | Keep readers able to replay existing local run evidence and scope files until those archives are migrated. |

## Consequences

- Every internal code path has one canonical shape ([decision 14](0014-one-source-per-fact.md)), keeping Rust, JavaScript, Python, and C++ lean and easier to audit.
- Refactors remove old branches and obsolete compatibility tests in the same PR instead of leaving them behind indefinitely.

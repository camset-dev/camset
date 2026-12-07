# SPDX-License-Identifier: MIT
"""Export and verify deterministic camera definition bundles under open web standards.

Standards enforced:
- JSON Schema Draft 2020-12 (`definition.schema.json`, `definitions-manifest.schema.json`)
- SemVer 2.0.0 manifest versioning (`1.0.0`)
- RFC 8785 JCS canonical JSON encoding for definitions and `manifest.json`
- RFC 1952 deterministic gzip (`mtime=0`, OS=`0xFF`) for `.definition.json.gz`
- FIPS 180-4 SHA-256 and W3C Subresource Integrity (`sha256-<base64>`) digests
- Public hygiene: refuses any definition carrying non-public mapping evidence
"""
from __future__ import annotations

import argparse
import gzip
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, definitions, standards  # noqa: E402

SCHEMA_VERSION = "1.0.0"
DEFAULT_DEFINITIONS_DIR = ROOT / "editor" / "definitions"
DEFAULT_OUT_DIR = ROOT / "site" / "definitions"
DEFINITION_SCHEMA = ROOT / "schemas" / "definition.schema.json"
MANIFEST_SCHEMA = ROOT / "schemas" / "definitions-manifest.schema.json"


def _camera_meta(doc: dict) -> tuple[str, str, str, int, str]:
    """Return `(camera_id, model, firmware_version, definition_format, layout_signature)`."""
    model = str(doc["model"])
    lay = doc["layouts"][0]
    fw = str(lay["firmware"])
    fmt = int(doc["definition_format"])
    sig = str(lay["signature"])
    return f"{model}_fw{fw}", model, fw, fmt, sig


def _write_atomic_bytes(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(f".{path.name}.part")
    tmp.write_bytes(data)
    tmp.replace(path)


def export_definitions(
    definitions_dir: Path = DEFAULT_DEFINITIONS_DIR,
    out_dir: Path = DEFAULT_OUT_DIR,
    *,
    timestamp_utc: str | None = None,
) -> dict:
    """Export all camera definitions in `definitions_dir` into deterministic bundles at `out_dir`."""
    if timestamp_utc is None:
        timestamp_utc = standards.utc_now_rfc3339()
    elif not standards.is_rfc3339_utc(timestamp_utc):
        raise ValueError(f"timestamp_utc must be RFC 3339 UTC (YYYY-MM-DDTHH:MM:SSZ), got {timestamp_utc!r}")

    def_files = sorted((p for p in Path(definitions_dir).glob("*.json") if p.is_file()), key=lambda p: p.name)
    if not def_files:
        raise FileNotFoundError(f"No definition JSON files found in {definitions_dir}")

    cameras = []
    for src in def_files:
        doc = json.loads(src.read_text(encoding="utf-8"))
        issues = definitions.evidence_in_public(doc)
        if issues:
            raise ValueError(f"{src.name} is not lean for public export: {issues[0]}")
        standards.validate_draft202012(doc, DEFINITION_SCHEMA, src.name)

        cid, model, fw, fmt, sig = _camera_meta(doc)
        json_bytes = standards.canonical_json_bytes(doc)
        gz_bytes = standards.deterministic_gzip_bytes(json_bytes)
        sha_j, sri_j = standards.digest_and_sri(json_bytes)
        sha_g, sri_g = standards.digest_and_sri(gz_bytes)

        rel_json = f"{cid}/{cid}.definition.json"
        rel_gz = f"{cid}/{cid}.definition.json.gz"
        _write_atomic_bytes(Path(out_dir) / rel_json, json_bytes)
        _write_atomic_bytes(Path(out_dir) / rel_gz, gz_bytes)

        cameras.append(
            {
                "camera_id": cid,
                "model": model,
                "firmware_version": fw,
                "layout_signature": sig,
                "definition_format": fmt,
                "definition_path": rel_json,
                "sha256": sha_j,
                "integrity": sri_j,
                "size_bytes": len(json_bytes),
                "artifacts": {
                    "json": {
                        "path": rel_json,
                        "media_type": "application/json",
                        "size_bytes": len(json_bytes),
                        "sha256": sha_j,
                        "integrity": sri_j,
                    },
                    "gzip": {
                        "path": rel_gz,
                        "media_type": "application/gzip",
                        "content_encoding": "gzip",
                        "size_bytes": len(gz_bytes),
                        "sha256": sha_g,
                        "integrity": sri_g,
                    },
                },
            }
        )

    cameras.sort(key=lambda entry: entry["camera_id"])
    manifest = {
        "schema_version": SCHEMA_VERSION,
        "serialization": "rfc8785-jcs",
        "updated_utc": timestamp_utc,
        "cameras": cameras,
    }
    standards.validate_draft202012(manifest, MANIFEST_SCHEMA, "manifest.json")
    _write_atomic_bytes(Path(out_dir) / "manifest.json", standards.canonical_json_bytes(manifest))
    return manifest


def verify_definitions_export(out_dir: Path = DEFAULT_OUT_DIR) -> list[dict]:
    """Verify `manifest.json` and every definition JSON + Gzip bundle under `out_dir`."""
    manifest_path = Path(out_dir) / "manifest.json"
    if not manifest_path.is_file():
        raise FileNotFoundError(f"Missing manifest: {manifest_path}")
    manifest_bytes = manifest_path.read_bytes()
    manifest = json.loads(manifest_bytes.decode("utf-8"))
    if standards.canonical_json_bytes(manifest) != manifest_bytes:
        raise ValueError("manifest.json is not strictly RFC 8785 JCS canonical bytes")
    m_validator = standards.validate_draft202012(manifest, MANIFEST_SCHEMA, "manifest.json")

    results = []
    for ent in manifest.get("cameras", []):
        cid = ent["camera_id"]
        json_art = ent["artifacts"]["json"]
        gz_art = ent["artifacts"]["gzip"]
        json_path = Path(out_dir) / json_art["path"]
        gz_path = Path(out_dir) / gz_art["path"]
        if not json_path.is_file() or not gz_path.is_file():
            raise FileNotFoundError(f"{cid}: missing bundle file ({json_path} / {gz_path})")

        json_bytes = json_path.read_bytes()
        gz_bytes = gz_path.read_bytes()

        sha_j, sri_j = standards.digest_and_sri(json_bytes)
        if sha_j != json_art["sha256"] or sha_j != ent["sha256"]:
            raise ValueError(f"{cid}: JSON SHA-256 mismatch")
        if not standards.verify_sri(json_bytes, json_art["integrity"]) or sri_j != ent["integrity"]:
            raise ValueError(f"{cid}: JSON W3C SRI integrity mismatch")
        if len(json_bytes) != json_art["size_bytes"] or len(json_bytes) != ent["size_bytes"]:
            raise ValueError(f"{cid}: JSON byte length mismatch")

        sha_g, sri_g = standards.digest_and_sri(gz_bytes)
        if sha_g != gz_art["sha256"] or not standards.verify_sri(gz_bytes, gz_art["integrity"]):
            raise ValueError(f"{cid}: gzip digest/SRI mismatch")
        if len(gz_bytes) != gz_art["size_bytes"]:
            raise ValueError(f"{cid}: gzip byte length mismatch")
        if not standards.is_deterministic_gzip(gz_bytes):
            raise ValueError(f"{cid}: gzip header is not RFC 1952 deterministic (mtime=0, OS=0xFF)")
        if gzip.decompress(gz_bytes) != json_bytes:
            raise ValueError(f"{cid}: decompressed gzip bytes do not match JSON bundle")

        parsed = json.loads(json_bytes.decode("utf-8"))
        if standards.canonical_json_bytes(parsed) != json_bytes:
            raise ValueError(f"{cid}: definition JSON is not strictly RFC 8785 JCS canonical bytes")
        d_validator = standards.validate_draft202012(parsed, DEFINITION_SCHEMA, json_path.name)

        issues = definitions.evidence_in_public(parsed, json_bytes.decode("utf-8"))
        if issues:
            raise ValueError(f"{cid}: public hygiene check failed: {issues[0]}")

        got_cid, model, fw, fmt, sig = _camera_meta(parsed)
        if (got_cid, model, fw, fmt, sig) != (
            cid,
            ent["model"],
            ent["firmware_version"],
            ent["definition_format"],
            ent["layout_signature"],
        ):
            raise ValueError(f"{cid}: manifest metadata does not match definition contents")

        results.append(
            {
                "camera_id": cid,
                "layout_signature": sig,
                "json_bytes": len(json_bytes),
                "gzip_bytes": len(gz_bytes),
                "json_sha256": sha_j,
                "gzip_sha256": sha_g,
                "validators": [m_validator, d_validator],
            }
        )
    return results


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--definitions-dir", type=Path, default=DEFAULT_DEFINITIONS_DIR,
                    help="Directory containing lean camera definition JSON files.")
    ap.add_argument("--out", type=Path, default=DEFAULT_OUT_DIR,
                    help="Target directory for canonical JSON/gzip bundles and manifest.json.")
    ap.add_argument("--verify", action="store_true",
                    help="Verify an existing export directory against schemas, JCS, RFC 1952, and SRI.")
    ap.add_argument("--timestamp", default=None,
                    help="Explicit RFC 3339 UTC timestamp (YYYY-MM-DDTHH:MM:SSZ) for export mode.")
    args = ap.parse_args(argv)

    if args.verify:
        results = verify_definitions_export(args.out)
        print(json.dumps({"verified_cameras": len(results), "results": results}, indent=2))
        return 0

    manifest = export_definitions(args.definitions_dir, args.out, timestamp_utc=args.timestamp)
    print(json.dumps({"exported_cameras": len(manifest["cameras"]), "out": str(args.out)}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

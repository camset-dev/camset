# SPDX-License-Identifier: MIT
"""Tests for open web/data standards helpers, strict JSON Schemas, and definition bundles."""
from __future__ import annotations

import gzip
import json
from pathlib import Path
import shutil
import sys

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import export_definitions  # noqa: E402
from camkit import ROOT, standards  # noqa: E402


def test_rfc8785_jcs_vectors_and_utf16_key_order():
    """Verify RFC 8785 JCS key sorting (UTF-16 code units), finite number rules, and non-finite rejection."""
    # RFC 8785 Appendix B inspired UTF-16BE sort order: BMP before surrogate pairs (> U+FFFF),
    # and U+10000 (UTF-16 0xD800 0xDC00) sorts before U+E000 (UTF-16 0xE000).
    obj = {
        "\uE000": "bmp_private",
        "\U00010000": "non_bmp",
        "\u0061": "ascii",
        "\u00e9": "latin",
    }
    encoded = standards.canonical_json_str(obj)
    assert encoded == '{"a":"ascii","é":"latin","𐀀":"non_bmp","":"bmp_private"}'

    # RFC 8785 finite number representation (ECMAScript Number::toString)
    assert standards.jcs_number(-0.0) == "0"
    assert standards.jcs_number(0) == "0"
    assert standards.jcs_number(1.0) == "1"
    assert standards.jcs_number(-1.0) == "-1"
    assert standards.jcs_number(46.25) == "46.25"
    assert standards.jcs_number(0.00001) == "0.00001"
    assert standards.jcs_number(1e-6) == "0.000001"
    assert standards.jcs_number(1e-7) == "1e-7"
    assert standards.jcs_number(1e20) == "100000000000000000000"
    assert standards.jcs_number(1e21) == "1e+21"
    assert standards.jcs_number(5e-324) == "5e-324"

    for bad in (float("nan"), float("inf"), float("-inf")):
        with pytest.raises(ValueError, match="Non-finite"):
            standards.jcs_number(bad)

    with pytest.raises(TypeError):
        standards.jcs_number(True)  # type: ignore[arg-type]


def test_rfc1952_deterministic_gzip_and_w3c_sri():
    """Verify deterministic gzip headers (mtime=0, OS=0xFF) and W3C SRI digest checks."""
    sample = b'{"a":1,"b":"hello"}'
    gz1 = standards.deterministic_gzip_bytes(sample)
    gz2 = standards.deterministic_gzip_bytes(sample)
    assert gz1 == gz2
    assert standards.is_deterministic_gzip(gz1)
    assert gz1[4:8] == b"\x00\x00\x00\x00"
    assert gz1[9] == 0xFF
    assert gzip.decompress(gz1) == sample

    mutated = bytearray(gz1)
    mutated[9] = 0x03  # Unix OS byte violates deterministic header
    assert not standards.is_deterministic_gzip(bytes(mutated))

    # Empty bytes SHA-256 W3C SRI vector
    empty_hex, empty_sri = standards.digest_and_sri(b"")
    assert empty_hex == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    assert empty_sri == "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
    assert standards.verify_sri(b"", empty_sri)
    assert not standards.verify_sri(b"x", empty_sri)
    assert not standards.verify_sri(b"", "md5-AAAA")


def test_rfc3339_and_semver_validators():
    """Validate RFC 3339 UTC timestamps and SemVer 2.0.0 strings."""
    assert standards.is_rfc3339_utc("2026-11-27T18:00:00Z")
    assert standards.is_rfc3339_utc(standards.utc_now_rfc3339())
    for bad_ts in ("2026-11-27", "2026-13-01T00:00:00Z", "2026-11-27T18:00:00+00:00", ""):
        assert not standards.is_rfc3339_utc(bad_ts)

    for good_v in ("1.0.0", "0.3.0", "2.1.4-rc.1+build.42"):
        assert standards.is_semver(good_v)
    for bad_v in ("1.0", "v1.0.0", "01.0.0", "1.0.0.1", ""):
        assert not standards.is_semver(bad_v)


def test_all_project_schemas_strict_draft_2020_12():
    """Every JSON Schema under schemas/ uses Draft 2020-12, locks top-level props, and keeps local $ref resolution working."""
    from jsonschema import Draft202012Validator

    schema_files = sorted((ROOT / "schemas").glob("*.json"))
    assert len(schema_files) >= 14
    defn_doc = json.loads((ROOT / "schemas" / "definition.schema.json").read_text(encoding="utf-8"))
    for sp in schema_files:
        doc = json.loads(sp.read_text(encoding="utf-8"))
        assert doc.get("$schema") == "https://json-schema.org/draft/2020-12/schema", sp.name
        if sp.name == "definition.schema.json":
            # definition.schema.json references sibling camera.schema.json via relative $ref;
            # omitting $id lets check-jsonschema resolve it relative to its file:// retrieval URI.
            assert "$id" not in doc, sp.name
        else:
            assert doc.get("$id") == sp.name, sp.name
        if sp.name == "camera.schema.json":
            # camera.schema.json is extended via $ref in definition.schema.json ("menus"),
            # which locks extra keys via unevaluatedProperties: false instead of additionalProperties.
            cam_prop = defn_doc["properties"]["camera"]
            assert cam_prop.get("$ref") == "camera.schema.json"
            assert cam_prop.get("unevaluatedProperties") is False
        else:
            assert doc.get("additionalProperties") is False, sp.name
        Draft202012Validator.check_schema(doc)


def test_export_definitions_roundtrip_and_tamper_detection(tmp_path):
    """Exporting editor/definitions/ produces verifiable RFC 8785 JCS + RFC 1952 gzip + W3C SRI bundles."""
    defs_dir = tmp_path / "defs"
    defs_dir.mkdir()
    for name in ("ILCE-1_fw4.00.json", "ILCE-1M2_fw4.00.json"):
        shutil.copy2(ROOT / "editor" / "definitions" / name, defs_dir / name)

    out_dir = tmp_path / "dist_defs"
    manifest = export_definitions.export_definitions(
        defs_dir,
        out_dir,
        timestamp_utc="2026-11-27T18:00:00Z",
    )
    assert manifest["schema_version"] == "1.0.0"
    assert manifest["serialization"] == "rfc8785-jcs"
    assert manifest["updated_utc"] == "2026-11-27T18:00:00Z"
    assert [c["camera_id"] for c in manifest["cameras"]] == ["ILCE-1M2_fw4.00", "ILCE-1_fw4.00"]

    verified = export_definitions.verify_definitions_export(out_dir)
    assert len(verified) == len(manifest["cameras"])

    first = manifest["cameras"][0]
    json_path = out_dir / first["artifacts"]["json"]["path"]
    gz_path = out_dir / first["artifacts"]["gzip"]["path"]
    manifest_path = out_dir / "manifest.json"

    # Non-canonical whitespace in exported JSON fails verification
    orig_json = json_path.read_bytes()
    json_path.write_bytes(orig_json + b"\n")
    with pytest.raises(ValueError):
        export_definitions.verify_definitions_export(out_dir)
    json_path.write_bytes(orig_json)

    # Corrupting gzip OS byte fails deterministic RFC 1952 verification
    orig_gz = bytearray(gz_path.read_bytes())
    bad_gz = bytearray(orig_gz)
    bad_gz[9] = 0x03
    gz_path.write_bytes(bytes(bad_gz))
    with pytest.raises(ValueError, match="gzip"):
        export_definitions.verify_definitions_export(out_dir)
    gz_path.write_bytes(bytes(orig_gz))

    # Tampering manifest fails SRI / JCS / schema check
    orig_manifest = manifest_path.read_bytes()
    tampered = json.loads(orig_manifest.decode("utf-8"))
    tampered["cameras"][0]["integrity"] = "sha256-" + ("A" * 43) + "="
    manifest_path.write_bytes(standards.canonical_json_bytes(tampered))
    with pytest.raises(ValueError, match="SRI"):
        export_definitions.verify_definitions_export(out_dir)
    manifest_path.write_bytes(orig_manifest)
    assert len(export_definitions.verify_definitions_export(out_dir)) == len(manifest["cameras"])

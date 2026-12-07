# SPDX-License-Identifier: MIT
"""Open standards helpers for canonical serialization, digests, timestamps, and schemas.

Implements:
- RFC 8785 JSON Canonicalization Scheme (JCS): UTF-16 code-unit key ordering,
  ECMAScript finite number formatting, compact UTF-8 encoding.
- RFC 1952 deterministic gzip framing (`mtime=0`, OS byte `0xFF`, no FNAME).
- FIPS 180-4 SHA-256 digests and W3C Subresource Integrity (`sha256-<base64>`) checks.
- RFC 3339 UTC timestamps and SemVer 2.0.0 version validation.
- JSON Schema Draft 2020-12 validation wrapper.
"""
from __future__ import annotations

import base64
from datetime import UTC, datetime
from decimal import Decimal
import functools
import gzip
import hashlib
import hmac
import io
import json
import math
from pathlib import Path
import re
from typing import Any

SEMVER_RE = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)"
    r"(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*)?"
    r"(?:\+[0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*)?$"
)
RFC3339_UTC_RE = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$")

_SRI_HASHES = {
    "sha256": hashlib.sha256,
    "sha384": hashlib.sha384,
    "sha512": hashlib.sha512,
}


def jcs_number(value: int | float) -> str:
    """Format a finite JSON number per RFC 8785 §3.2.2.3 (ECMAScript Number::toString)."""
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise TypeError(f"Expected int or float, got {type(value).__name__}")
    if isinstance(value, int):
        return str(value)
    if not math.isfinite(value):
        raise ValueError(f"Non-finite float {value!r} cannot be represented in JSON / RFC 8785")
    if value == 0.0:
        return "0"

    sign = "-" if value < 0 else ""
    d = Decimal(repr(abs(value))).normalize()
    _, digits, exp = d.as_tuple()
    assert isinstance(exp, int)
    s = "".join(str(digit) for digit in digits)
    k = len(s)
    n = k + exp

    if k <= n <= 21:
        body = s + ("0" * (n - k))
    elif 0 < n <= 21:
        body = f"{s[:n]}.{s[n:]}"
    elif -6 < n <= 0:
        body = f"0.{'0' * (-n)}{s}"
    elif k == 1:
        e_sign = "+" if (n - 1) >= 0 else "-"
        body = f"{s}e{e_sign}{abs(n - 1)}"
    else:
        e_sign = "+" if (n - 1) >= 0 else "-"
        body = f"{s[0]}.{s[1:]}e{e_sign}{abs(n - 1)}"
    return sign + body


def _encode_jcs(node: Any) -> str:
    if node is None:
        return "null"
    if isinstance(node, bool):
        return "true" if node else "false"
    if isinstance(node, (int, float)):
        return jcs_number(node)
    if isinstance(node, str):
        return json.dumps(node, ensure_ascii=False)
    if isinstance(node, (list, tuple)):
        return "[" + ",".join(_encode_jcs(item) for item in node) + "]"
    if isinstance(node, dict):
        items = []
        for k, v in node.items():
            if not isinstance(k, str):
                raise TypeError(f"RFC 8785 JSON object keys must be str, got {type(k).__name__}")
            items.append((k.encode("utf-16-be"), k, v))
        items.sort(key=lambda entry: entry[0])
        return "{" + ",".join(
            f"{json.dumps(k, ensure_ascii=False)}:{_encode_jcs(v)}"
            for _, k, v in items
        ) + "}"
    raise TypeError(f"Unsupported type for RFC 8785 JCS encoding: {type(node).__name__}")


def canonical_json_str(obj: Any) -> str:
    """Serialize `obj` deterministically under RFC 8785 JCS."""
    return _encode_jcs(obj)


def canonical_json_bytes(obj: Any) -> bytes:
    """Serialize `obj` deterministically under RFC 8785 JCS as UTF-8 bytes."""
    return _encode_jcs(obj).encode("utf-8")


def deterministic_gzip_bytes(raw: bytes, level: int = 9) -> bytes:
    """Compress `raw` into RFC 1952 deterministic gzip (`mtime=0`, OS=`0xFF`, no filename)."""
    buf = io.BytesIO()
    with gzip.GzipFile(filename="", mode="wb", fileobj=buf, compresslevel=level, mtime=0) as gz:
        gz.write(raw)
    out = bytearray(buf.getvalue())
    out[9] = 0xFF
    return bytes(out)


def is_deterministic_gzip(gz_bytes: bytes) -> bool:
    """Return True if `gz_bytes` has a canonical RFC 1952 deterministic header."""
    if len(gz_bytes) < 18 or gz_bytes[:2] != b"\x1f\x8b" or gz_bytes[2] != 8:
        return False
    flg = gz_bytes[3]
    if flg & 0x08:  # FNAME set
        return False
    return gz_bytes[4:8] == b"\x00\x00\x00\x00" and gz_bytes[9] == 0xFF


def digest_and_sri(raw: bytes) -> tuple[str, str]:
    """Return `(sha256_hex, w3c_sri_sha256_base64)` for `raw` bytes."""
    digest = hashlib.sha256(raw).digest()
    return digest.hex(), "sha256-" + base64.b64encode(digest).decode("ascii")


def verify_sri(raw: bytes, integrity: str) -> bool:
    """Verify W3C Subresource Integrity token (`sha256-...`, `sha384-...`, `sha512-...`)."""
    if not isinstance(integrity, str) or "-" not in integrity:
        return False
    alg, _, b64 = integrity.partition("-")
    hasher = _SRI_HASHES.get(alg)
    if hasher is None or not b64:
        return False
    expected = f"{alg}-{base64.b64encode(hasher(raw).digest()).decode('ascii')}"
    return hmac.compare_digest(expected, integrity)


def utc_now_rfc3339() -> str:
    """Return the current UTC time formatted as RFC 3339 `YYYY-MM-DDTHH:MM:SSZ`."""
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def is_rfc3339_utc(text: str) -> bool:
    """Return True if `text` is a valid RFC 3339 UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ`)."""
    if not isinstance(text, str) or not RFC3339_UTC_RE.fullmatch(text):
        return False
    try:
        datetime.strptime(text, "%Y-%m-%dT%H:%M:%SZ")
    except ValueError:
        return False
    return True


def is_semver(text: str) -> bool:
    """Return True if `text` matches Semantic Versioning 2.0.0."""
    return isinstance(text, str) and bool(SEMVER_RE.fullmatch(text))


@functools.lru_cache(maxsize=32)
def _draft202012_validator(schema_file: Path, dir_state: tuple[tuple[str, int, int], ...]):
    from jsonschema import Draft202012Validator
    from referencing import Registry
    from referencing.jsonschema import DRAFT202012

    schema = json.loads(schema_file.read_text(encoding="utf-8"))
    resources = []
    for sibling in sorted(schema_file.parent.glob("*.json"), key=lambda p: p.name):
        doc = json.loads(sibling.read_text(encoding="utf-8"))
        res = DRAFT202012.create_resource(doc)
        resources.append((sibling.name, res))
        resources.append((sibling.as_uri(), res))
        if isinstance(doc.get("$id"), str):
            resources.append((doc["$id"], res))
    registry = Registry().with_resources(resources)
    Draft202012Validator.check_schema(schema)
    return Draft202012Validator(schema, registry=registry)


def validate_draft202012(payload: Any, schema_path: Path, label: str = "") -> str:
    """Validate `payload` against JSON Schema Draft 2020-12 at `schema_path`."""
    schema_file = Path(schema_path).resolve()
    tag = label or schema_file.name
    try:
        dir_state = tuple(
            (p.name, p.stat().st_mtime_ns, p.stat().st_size)
            for p in sorted(schema_file.parent.glob("*.json"), key=lambda p: p.name)
        )
        _draft202012_validator(schema_file, dir_state).validate(payload)
        return f"Draft202012Validator({tag})"
    except ImportError:
        schema = json.loads(schema_file.read_text(encoding="utf-8"))
        if isinstance(payload, dict):
            for key in schema.get("required", []):
                if key not in payload:
                    raise ValueError(f"{tag}: missing required key {key!r}") from None
            if schema.get("additionalProperties") is False:
                allowed = set(schema.get("properties", ()))
                extra = set(payload) - allowed
                if extra:
                    raise ValueError(f"{tag}: unexpected keys {sorted(extra)}") from None
        return f"fallback({tag})"

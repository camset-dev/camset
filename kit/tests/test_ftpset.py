# SPDX-License-Identifier: MIT
"""Unit tests for pure-Python Sony CASE (FTPSET.DAT) codec and structural inspector."""
import hashlib
import json
import struct
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, ftpset  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import ftp_inspect  # noqa: E402


def test_fips197_appendix_c3_aes256_vector():
    """Verify AES-256 single-block encryption and decryption against NIST FIPS 197 Appendix C.3."""
    key = bytes.fromhex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f")
    pt = bytes.fromhex("00112233445566778899aabbccddeeff")
    expected_ct = bytes.fromhex("8ea2b7ca516745bfeafc49904b496089")
    rkeys = ftpset._expand_key_256(key)
    ct = ftpset._aes_encrypt_block(list(pt), rkeys)
    assert ct == expected_ct
    assert ftpset._aes_decrypt_block(ct, rkeys) == pt


@pytest.mark.parametrize("size", [0, 1, 12, 16, 31, 1024, 12428])
def test_case_roundtrip_across_payload_sizes(size):
    """encrypt_case / decrypt_case preserve payloads of all sizes and randomize salt/IV."""
    pw = "AlphaOneTwo34"
    payload = bytes((i * 37 + 11) & 0xFF for i in range(size))
    blob1 = ftpset.encrypt_case(payload, pw)
    blob2 = ftpset.encrypt_case(payload, pw)
    assert blob1 != blob2
    assert ftpset.is_case_file(blob1) and ftpset.is_case_file(blob2)
    assert blob1[:4] == ftpset.CASE_MAGIC
    assert struct.unpack_from("<I", blob1, 4)[0] == ftpset.case_checksum(blob1)
    assert ftpset.decrypt_case(blob1, pw) == payload
    assert ftpset.decrypt_case(blob2, pw) == payload


def test_case_wrong_password_and_corruption_errors():
    """Wrong password raises WrongPasswordError without echoing secret; malformed headers raise CaseFormatError."""
    pw = "CorrectHorse99"
    wrong = "WrongSecret11"
    blob = ftpset.encrypt_case(b"SIPS_INNER_PAYLOAD_1234", pw)

    with pytest.raises(ftpset.WrongPasswordError) as wp_exc:
        ftpset.decrypt_case(blob, wrong)
    assert wrong not in str(wp_exc.value)
    assert pw not in str(wp_exc.value)

    # Corrupt checksum byte inside ciphertext without fixing XOR word -> checksum mismatch.
    bad_cksum = bytearray(blob)
    bad_cksum[4] ^= 0xFF
    with pytest.raises(ftpset.CaseFormatError, match="checksum mismatch"):
        ftpset.decrypt_case(bytes(bad_cksum), pw)

    # Wrong magic.
    bad_magic = b"NOPE" + blob[4:]
    with pytest.raises(ftpset.CaseFormatError, match="not a CASE container"):
        ftpset.decrypt_case(bad_magic, pw)

    # Truncated and unaligned sizes.
    with pytest.raises(ftpset.CaseFormatError, match="too short"):
        ftpset.decrypt_case(blob[:40], pw)
    with pytest.raises(ftpset.CaseFormatError, match="alignment"):
        ftpset.decrypt_case(blob + b"\x00", pw)


def test_case_deterministic_vectors_match_openssl_kdf():
    """Verify explicit salt/IV + SHA-256(password + salt) produces expected checksum and decrypts cleanly."""
    salt = bytes(range(16))
    iv = bytes(range(16, 32))
    pw = "SonyFTPTest1"
    payload = b"HELLO_FTPSET" * 4
    blob = ftpset.encrypt_case(payload, pw, salt=salt, iv=iv)
    assert blob[8:24] == salt
    assert blob[24:40] == iv
    expected_key = hashlib.sha256(pw.encode("utf-8") + salt).digest()
    assert ftpset._derive_key(pw, salt) == expected_key
    assert ftpset.decrypt_case(blob, pw) == payload


def test_summarize_inner_payload_structural_only():
    """summarize_inner_payload extracts section/record structure without exposing record value bytes."""
    # Construct a synthetic payload: 0x20 header + 1 section with 6 records + 4-byte trailer
    header = b"FTPDATA\x00" + b"\x00" * 0x18
    recs = []
    for idx in range(6):
        rid = 0x03E2 + idx
        secret_text = b"secret.example.com" if idx == 0 else b"\x01"
        size = len(secret_text)
        recs.append(struct.pack("<HHHH", rid, 0x0080, size, 1) + secret_text)
    section = struct.pack("<I", len(recs)) + b"".join(recs)
    payload = header + section + b"\x12\x34\x56\x78"

    summary = ftp_inspect.summarize_inner_payload(payload)
    assert summary["bytes"] == len(payload)
    assert summary["framing"] is not None
    assert summary["framing"]["header_len"] == 0x20
    assert summary["framing"]["trailer_bytes"] == 4
    assert summary["framing"]["record_count"] == 6
    assert summary["framing"]["sections"][0]["records"][0]["id"] == "0x03e2"
    assert "secret.example.com" not in str(summary)


def test_summarize_inner_payload_camset_parse_and_redaction():
    """camset.parse and 0x02cf framing work cleanly on SONY1 payloads while never exposing secret values."""
    block = camset.blocks()[0]
    secret = b"SECRET_FTP_HOST_OR_PASS_123"
    recs_specs = [
        (0x0198, 4, 1, b"\x00\x00\x00\x00"),
        (0x0B98, 17, 2, b"FTP1\x00".ljust(17, b"\x00") + b"FTP2\x00".ljust(17, b"\x00")),
        (0x0BA1, 257, 1, secret.ljust(257, b"\x00")),
        (0x0BAA, 4, 1, struct.pack("<I", 21)),
        (0x0BC5, 256, 1, b"PASS_SECRET_XYZ\x00".ljust(256, b"\x00")),
    ]
    buf = bytearray(0x3C)
    buf[0:5] = b"SONY1"
    model_b = b"ILCE-1M2"
    buf[0x05:0x05 + len(model_b)] = model_b
    saved_b = b"20261127_123003"
    buf[0x15:0x15 + len(saved_b)] = saved_b
    buf[0x36:0x38] = bytes([4, 0])
    buf[0x38] = 0
    buf.extend(struct.pack("<I", len(recs_specs)))
    for rid, sz, cnt, raw in recs_specs:
        buf.extend(struct.pack("<HHHH", rid, block.marker, sz, cnt))
        buf.extend(raw)
    buf.extend(b"\x00\x00\x00\x00")
    sealed = block.sealed(buf)

    summary = ftp_inspect.summarize_inner_payload(sealed)
    cp = summary["camset_parse"]
    assert summary["camset_parse_error"] is None
    assert cp is not None
    assert cp["model"] == "ILCE-1M2"
    assert cp["firmware"] == "4.00"
    assert cp["header_ok"] is True
    assert cp["trailer_ok"] is True
    assert cp["section_counts"] == [len(recs_specs)]
    assert cp["record_count"] == len(recs_specs)
    assert cp["sections"][0]["records"][2]["id"] == "0x0ba1"
    assert cp["sections"][0]["records"][2]["elem_size"] == 257
    assert summary["framing"] is not None
    assert summary["framing"]["record_count"] == len(recs_specs)

    dumped = json.dumps(summary)
    assert "SECRET_FTP_HOST_OR_PASS_123" not in dumped
    assert "PASS_SECRET_XYZ" not in dumped
    assert "FTP1" not in dumped


def _build_synthetic_sony1(recs_specs: list[tuple[int, int, int, bytes]]) -> bytes:
    block = camset.blocks()[0]
    buf = bytearray(0x3C)
    buf[0:5] = b"SONY1"
    buf[0x05:0x0D] = b"ILCE-1M2"
    buf[0x15:0x24] = b"20261127_123003"
    buf[0x36:0x38] = bytes([4, 0])
    buf[0x38] = 0
    buf.extend(struct.pack("<I", len(recs_specs)))
    for rid, sz, cnt, raw in recs_specs:
        buf.extend(struct.pack("<HHHH", rid, block.marker, sz, cnt))
        buf.extend(raw)
    buf.extend(b"\x00\x00\x00\x00")
    return block.sealed(buf)


def test_scaffold_ftp_records_schema_and_redaction():
    """scaffold_ftp_records infers kinds and passes schemas/camera.schema.json without exposing values."""
    payload = _build_synthetic_sony1([
        (0x0198, 4, 1, struct.pack("<I", 42)),
        (0x0199, 8, 2, bytes(range(16))),
        (0x03E2, 1, 1, b"\x01"),
        (0x0BA1, 32, 1, b"ftp.example.invalid\x00".ljust(32, b"\x00")),
        (0x0BC5, 32, 1, b"SECRET_FTP_PASSWORD\x00".ljust(32, b"\x00")),
    ])
    scaf = ftp_inspect.scaffold_ftp_records(payload)
    assert scaf["0x0198"] == {"name": "FTP Record 0x0198", "kind": "uint", "sensitive": False, "values": {}}
    assert scaf["0x0199"] == {"name": "FTP Record 0x0199", "kind": "bytes", "sensitive": False, "values": {}}
    assert scaf["0x03e2"] == {"name": "FTP Record 0x03e2", "kind": "flag", "sensitive": False, "values": {}}
    assert scaf["0x0ba1"] == {"name": "FTP Record 0x0ba1", "kind": "text", "sensitive": False, "values": {}}
    assert scaf["0x0bc5"] == {"name": "FTP Record 0x0bc5", "kind": "text", "sensitive": False, "values": {}}
    dumped = json.dumps(scaf)
    assert "ftp.example.invalid" not in dumped
    assert "SECRET_FTP_PASSWORD" not in dumped

    from camkit import standards
    schema_path = Path(__file__).resolve().parents[2] / "schemas" / "camera.schema.json"
    cam_doc = {"model": "ILCE-999", "section_counts": [5], "tab_colors": {"Setup": [100, 100, 100]}, "ftp_records": scaf}
    standards.validate_draft202012(cam_doc, schema_path, "scaffold_ftp")


def test_diff_ftp_records_shows_scalars_and_redacts_secrets():
    """diff_ftp_records reports integer values for scalars and strictly masks text/bytes values."""
    payload_a = _build_synthetic_sony1([
        (0x03E2, 1, 1, b"\x00"),
        (0x0BAA, 4, 1, struct.pack("<I", 21)),
        (0x0BC5, 32, 1, b"OLD_SECRET_PASS\x00".ljust(32, b"\x00")),
    ])
    payload_b = _build_synthetic_sony1([
        (0x03E2, 1, 1, b"\x01"),
        (0x0BAA, 4, 1, struct.pack("<I", 990)),
        (0x0BC5, 32, 1, b"NEW_SECRET_PASS\x00".ljust(32, b"\x00")),
    ])
    changes = ftp_inspect.diff_ftp_records(payload_a, payload_b)
    by_id = {c["id"]: c for c in changes}
    assert by_id["0x03e2"] == {"id": "0x03e2", "key": "global:0x03e2", "elem_size": 1, "elem_count": 1, "kind": "flag", "before": 0, "after": 1}
    assert by_id["0x0baa"] == {"id": "0x0baa", "key": "global:0x0baa", "elem_size": 4, "elem_count": 1, "kind": "uint", "before": 21, "after": 990}
    assert by_id["0x0bc5"] == {"id": "0x0bc5", "key": "global:0x0bc5", "elem_size": 32, "elem_count": 1, "kind": "text", "before": "<redacted>", "after": "<redacted>"}
    dumped = json.dumps(changes)
    assert "OLD_SECRET_PASS" not in dumped
    assert "NEW_SECRET_PASS" not in dumped

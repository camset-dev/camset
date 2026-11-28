# SPDX-License-Identifier: MIT
"""Sony CASE container codec for password-protected FTP transfer setting files (FTPSET.DAT).

Standards & format:
  0x00..0x04  magic b"CASE" (0x45534143 little-endian)
  0x04..0x08  XOR checksum: 32-bit little-endian XOR of magic word (0x45534143)
              and every subsequent 32-bit little-endian word from 0x08 through EOF
  0x08..0x18  16-byte random salt
  0x18..0x28  16-byte IV
  0x28..end   FIPS 197 AES-256-CBC ciphertext with RFC 5652 §6.3 (PKCS#7) padding of
              (b"SIPS" + payload)

Key derivation: FIPS 180-4 SHA-256(password_utf8 + salt), where password_utf8 is at most 256 bytes.
"""
from __future__ import annotations

import hashlib
import hmac
import secrets
import struct

CASE_MAGIC = b"CASE"
INNER_MAGIC = b"SIPS"
SALT_LEN = 16
IV_LEN = 16
HEADER_LEN = 8 + SALT_LEN + IV_LEN  # 40 bytes before ciphertext
MAX_PASSWORD_BYTES = 256


class CaseFormatError(ValueError):
    """Raised when a file is not a valid CASE container or fails structural checks."""


class WrongPasswordError(CaseFormatError):
    """Raised when decryption fails PKCS#7 padding or inner magic verification."""


# Standard FIPS 197 AES S-box and inverse S-box
_SBOX = (
    0x63, 0x7C, 0x77, 0x7B, 0xF2, 0x6B, 0x6F, 0xC5, 0x30, 0x01, 0x67, 0x2B, 0xFE, 0xD7, 0xAB, 0x76,
    0xCA, 0x82, 0xC9, 0x7D, 0xFA, 0x59, 0x47, 0xF0, 0xAD, 0xD4, 0xA2, 0xAF, 0x9C, 0xA4, 0x72, 0xC0,
    0xB7, 0xFD, 0x93, 0x26, 0x36, 0x3F, 0xF7, 0xCC, 0x34, 0xA5, 0xE5, 0xF1, 0x71, 0xD8, 0x31, 0x15,
    0x04, 0xC7, 0x23, 0xC3, 0x18, 0x96, 0x05, 0x9A, 0x07, 0x12, 0x80, 0xE2, 0xEB, 0x27, 0xB2, 0x75,
    0x09, 0x83, 0x2C, 0x1A, 0x1B, 0x6E, 0x5A, 0xA0, 0x52, 0x3B, 0xD6, 0xB3, 0x29, 0xE3, 0x2F, 0x84,
    0x53, 0xD1, 0x00, 0xED, 0x20, 0xFC, 0xB1, 0x5B, 0x6A, 0xCB, 0xBE, 0x39, 0x4A, 0x4C, 0x58, 0xCF,
    0xD0, 0xEF, 0xAA, 0xFB, 0x43, 0x4D, 0x33, 0x85, 0x45, 0xF9, 0x02, 0x7F, 0x50, 0x3C, 0x9F, 0xA8,
    0x51, 0xA3, 0x40, 0x8F, 0x92, 0x9D, 0x38, 0xF5, 0xBC, 0xB6, 0xDA, 0x21, 0x10, 0xFF, 0xF3, 0xD2,
    0xCD, 0x0C, 0x13, 0xEC, 0x5F, 0x97, 0x44, 0x17, 0xC4, 0xA7, 0x7E, 0x3D, 0x64, 0x5D, 0x19, 0x73,
    0x60, 0x81, 0x4F, 0xDC, 0x22, 0x2A, 0x90, 0x88, 0x46, 0xEE, 0xB8, 0x14, 0xDE, 0x5E, 0x0B, 0xDB,
    0xE0, 0x32, 0x3A, 0x0A, 0x49, 0x06, 0x24, 0x5C, 0xC2, 0xD3, 0xAC, 0x62, 0x91, 0x95, 0xE4, 0x79,
    0xE7, 0xC8, 0x37, 0x6D, 0x8D, 0xD5, 0x4E, 0xA9, 0x6C, 0x56, 0xF4, 0xEA, 0x65, 0x7A, 0xAE, 0x08,
    0xBA, 0x78, 0x25, 0x2E, 0x1C, 0xA6, 0xB4, 0xC6, 0xE8, 0xDD, 0x74, 0x1F, 0x4B, 0xBD, 0x8B, 0x8A,
    0x70, 0x3E, 0xB5, 0x66, 0x48, 0x03, 0xF6, 0x0E, 0x61, 0x35, 0x57, 0xB9, 0x86, 0xC1, 0x1D, 0x9E,
    0xE1, 0xF8, 0x98, 0x11, 0x69, 0xD9, 0x8E, 0x94, 0x9B, 0x1E, 0x87, 0xE9, 0xCE, 0x55, 0x28, 0xDF,
    0x8C, 0xA1, 0x89, 0x0D, 0xBF, 0xE6, 0x42, 0x68, 0x41, 0x99, 0x2D, 0x0F, 0xB0, 0x54, 0xBB, 0x16,
)

_INV_SBOX = tuple(_SBOX.index(i) for i in range(256))
_RCON = (0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1B, 0x36)


def _gf_mul(a: int, b: int) -> int:
    res = 0
    for _ in range(8):
        if b & 1:
            res ^= a
        hi = a & 0x80
        a = (a << 1) & 0xFF
        if hi:
            a ^= 0x1B
        b >>= 1
    return res


_MUL2 = tuple(_gf_mul(x, 2) for x in range(256))
_MUL3 = tuple(_gf_mul(x, 3) for x in range(256))
_MUL9 = tuple(_gf_mul(x, 9) for x in range(256))
_MUL11 = tuple(_gf_mul(x, 11) for x in range(256))
_MUL13 = tuple(_gf_mul(x, 13) for x in range(256))
_MUL14 = tuple(_gf_mul(x, 14) for x in range(256))


def _expand_key_256(key: bytes) -> tuple[bytes, ...]:
    if len(key) != 32:
        raise ValueError(f"AES-256 requires a 32-byte key, got {len(key)}")
    w = [list(key[i:i + 4]) for i in range(0, 32, 4)]
    for i in range(8, 60):
        t0, t1, t2, t3 = w[i - 1]
        if i % 8 == 0:
            t0, t1, t2, t3 = _SBOX[t1] ^ _RCON[i // 8], _SBOX[t2], _SBOX[t3], _SBOX[t0]
        elif i % 8 == 4:
            t0, t1, t2, t3 = _SBOX[t0], _SBOX[t1], _SBOX[t2], _SBOX[t3]
        p0, p1, p2, p3 = w[i - 8]
        w.append([p0 ^ t0, p1 ^ t1, p2 ^ t2, p3 ^ t3])
    return tuple(bytes(b for word in w[4 * r:4 * r + 4] for b in word) for r in range(15))


def _xor_block(a: bytes, b: bytes | bytearray) -> list[int]:
    return [x ^ y for x, y in zip(a, b, strict=True)]


def _aes_encrypt_block(block: list[int], rkeys: tuple[bytes, ...]) -> bytes:
    s0, s1, s2, s3, s4, s5, s6, s7, s8, s9, s10, s11, s12, s13, s14, s15 = _xor_block(rkeys[0], block)
    sb = _SBOX
    m2, m3 = _MUL2, _MUL3
    for rnd in range(1, 14):
        # SubBytes + ShiftRows
        a0, a4, a8, a12 = sb[s0], sb[s4], sb[s8], sb[s12]
        a1, a5, a9, a13 = sb[s5], sb[s9], sb[s13], sb[s1]
        a2, a6, a10, a14 = sb[s10], sb[s14], sb[s2], sb[s6]
        a3, a7, a11, a15 = sb[s15], sb[s3], sb[s7], sb[s11]
        # MixColumns + AddRoundKey
        rk = rkeys[rnd]
        s0 = m2[a0] ^ m3[a1] ^ a2 ^ a3 ^ rk[0]
        s1 = a0 ^ m2[a1] ^ m3[a2] ^ a3 ^ rk[1]
        s2 = a0 ^ a1 ^ m2[a2] ^ m3[a3] ^ rk[2]
        s3 = m3[a0] ^ a1 ^ a2 ^ m2[a3] ^ rk[3]

        s4 = m2[a4] ^ m3[a5] ^ a6 ^ a7 ^ rk[4]
        s5 = a4 ^ m2[a5] ^ m3[a6] ^ a7 ^ rk[5]
        s6 = a4 ^ a5 ^ m2[a6] ^ m3[a7] ^ rk[6]
        s7 = m3[a4] ^ a5 ^ a6 ^ m2[a7] ^ rk[7]

        s8 = m2[a8] ^ m3[a9] ^ a10 ^ a11 ^ rk[8]
        s9 = a8 ^ m2[a9] ^ m3[a10] ^ a11 ^ rk[9]
        s10 = a8 ^ a9 ^ m2[a10] ^ m3[a11] ^ rk[10]
        s11 = m3[a8] ^ a9 ^ a10 ^ m2[a11] ^ rk[11]

        s12 = m2[a12] ^ m3[a13] ^ a14 ^ a15 ^ rk[12]
        s13 = a12 ^ m2[a13] ^ m3[a14] ^ a15 ^ rk[13]
        s14 = a12 ^ a13 ^ m2[a14] ^ m3[a15] ^ rk[14]
        s15 = m3[a12] ^ a13 ^ a14 ^ m2[a15] ^ rk[15]

    rk = rkeys[14]
    return bytes((
        sb[s0] ^ rk[0], sb[s5] ^ rk[1], sb[s10] ^ rk[2], sb[s15] ^ rk[3],
        sb[s4] ^ rk[4], sb[s9] ^ rk[5], sb[s14] ^ rk[6], sb[s3] ^ rk[7],
        sb[s8] ^ rk[8], sb[s13] ^ rk[9], sb[s2] ^ rk[10], sb[s7] ^ rk[11],
        sb[s12] ^ rk[12], sb[s1] ^ rk[13], sb[s6] ^ rk[14], sb[s11] ^ rk[15],
    ))


def _aes_decrypt_block(block: bytes, rkeys: tuple[bytes, ...]) -> bytes:
    rk = rkeys[14]
    inv = _INV_SBOX
    s0, s1, s2, s3, s4, s5, s6, s7, s8, s9, s10, s11, s12, s13, s14, s15 = _xor_block(rk, block)
    # Round 14 inverse ShiftRows + SubBytes before loop
    s0, s4, s8, s12 = inv[s0], inv[s4], inv[s8], inv[s12]
    s1, s5, s9, s13 = inv[s13], inv[s1], inv[s5], inv[s9]
    s2, s6, s10, s14 = inv[s10], inv[s14], inv[s2], inv[s6]
    s3, s7, s11, s15 = inv[s7], inv[s11], inv[s15], inv[s3]

    m9, m11, m13, m14 = _MUL9, _MUL11, _MUL13, _MUL14
    for rnd in range(13, 0, -1):
        rk = rkeys[rnd]
        b0, b1, b2, b3 = s0 ^ rk[0], s1 ^ rk[1], s2 ^ rk[2], s3 ^ rk[3]
        b4, b5, b6, b7 = s4 ^ rk[4], s5 ^ rk[5], s6 ^ rk[6], s7 ^ rk[7]
        b8, b9, b10, b11 = s8 ^ rk[8], s9 ^ rk[9], s10 ^ rk[10], s11 ^ rk[11]
        b12, b13, b14, b15 = s12 ^ rk[12], s13 ^ rk[13], s14 ^ rk[14], s15 ^ rk[15]

        # InvMixColumns
        c0 = m14[b0] ^ m11[b1] ^ m13[b2] ^ m9[b3]
        c1 = m9[b0] ^ m14[b1] ^ m11[b2] ^ m13[b3]
        c2 = m13[b0] ^ m9[b1] ^ m14[b2] ^ m11[b3]
        c3 = m11[b0] ^ m13[b1] ^ m9[b2] ^ m14[b3]

        c4 = m14[b4] ^ m11[b5] ^ m13[b6] ^ m9[b7]
        c5 = m9[b4] ^ m14[b5] ^ m11[b6] ^ m13[b7]
        c6 = m13[b4] ^ m9[b5] ^ m14[b6] ^ m11[b7]
        c7 = m11[b4] ^ m13[b5] ^ m9[b6] ^ m14[b7]

        c8 = m14[b8] ^ m11[b9] ^ m13[b10] ^ m9[b11]
        c9 = m9[b8] ^ m14[b9] ^ m11[b10] ^ m13[b11]
        c10 = m13[b8] ^ m9[b9] ^ m14[b10] ^ m11[b11]
        c11 = m11[b8] ^ m13[b9] ^ m9[b10] ^ m14[b11]

        c12 = m14[b12] ^ m11[b13] ^ m13[b14] ^ m9[b15]
        c13 = m9[b12] ^ m14[b13] ^ m11[b14] ^ m13[b15]
        c14 = m13[b12] ^ m9[b13] ^ m14[b14] ^ m11[b15]
        c15 = m11[b12] ^ m13[b13] ^ m9[b14] ^ m14[b15]

        # InvShiftRows + InvSubBytes
        s0, s4, s8, s12 = inv[c0], inv[c4], inv[c8], inv[c12]
        s1, s5, s9, s13 = inv[c13], inv[c1], inv[c5], inv[c9]
        s2, s6, s10, s14 = inv[c10], inv[c14], inv[c2], inv[c6]
        s3, s7, s11, s15 = inv[c7], inv[c11], inv[c15], inv[c3]

    rk0 = rkeys[0]
    return bytes((
        s0 ^ rk0[0], s1 ^ rk0[1], s2 ^ rk0[2], s3 ^ rk0[3],
        s4 ^ rk0[4], s5 ^ rk0[5], s6 ^ rk0[6], s7 ^ rk0[7],
        s8 ^ rk0[8], s9 ^ rk0[9], s10 ^ rk0[10], s11 ^ rk0[11],
        s12 ^ rk0[12], s13 ^ rk0[13], s14 ^ rk0[14], s15 ^ rk0[15],
    ))


def _derive_key(password: str, salt: bytes) -> bytes:
    if len(salt) != SALT_LEN:
        raise ValueError(f"salt must be {SALT_LEN} bytes, got {len(salt)}")
    pw = password.encode("utf-8")
    if len(pw) > MAX_PASSWORD_BYTES:
        raise ValueError(f"password exceeds {MAX_PASSWORD_BYTES} bytes")
    return hashlib.sha256(pw + salt).digest()


def _cbc_encrypt(key: bytes, iv: bytes, plaintext: bytes) -> bytes:
    if len(iv) != IV_LEN:
        raise ValueError(f"IV must be {IV_LEN} bytes, got {len(iv)}")
    pad = 16 - (len(plaintext) % 16)
    padded = plaintext + bytes([pad]) * pad
    rkeys = _expand_key_256(key)
    out = bytearray()
    prev = iv
    for i in range(0, len(padded), 16):
        blk = _aes_encrypt_block(_xor_block(padded[i:i + 16], prev), rkeys)
        out.extend(blk)
        prev = blk
    return bytes(out)


def _cbc_decrypt(key: bytes, iv: bytes, ciphertext: bytes) -> bytes:
    if len(iv) != IV_LEN or len(ciphertext) == 0 or len(ciphertext) % 16 != 0:
        raise CaseFormatError("invalid ciphertext alignment or length")
    rkeys = _expand_key_256(key)
    out = bytearray()
    prev = iv
    for i in range(0, len(ciphertext), 16):
        blk = ciphertext[i:i + 16]
        dec = _aes_decrypt_block(blk, rkeys)
        out.extend(x ^ y for x, y in zip(dec, prev, strict=True))
        prev = blk
    pad = out[-1]
    bad = 0 if 1 <= pad <= 16 else 1
    expected_tail = out[-min(pad, 16):] if 1 <= pad <= 16 else b"\x00"
    if not hmac.compare_digest(expected_tail, bytes([pad]) * len(expected_tail)) or bad:
        raise WrongPasswordError("could not decrypt CASE file (wrong password or corrupt payload)")
    return bytes(out[:-pad])


def is_case_file(data: bytes) -> bool:
    """Return True if bytes start with the CASE container header and align cleanly."""
    return len(data) >= HEADER_LEN + 16 and data[:4] == CASE_MAGIC and (len(data) - HEADER_LEN) % 16 == 0


def case_checksum(data: bytes) -> int:
    """Compute the 32-bit little-endian XOR checksum over magic + [0x08..EOF)."""
    if len(data) < HEADER_LEN + 16 or len(data) % 4 != 0:
        raise CaseFormatError(f"invalid CASE length {len(data)}")
    acc = struct.unpack_from("<I", CASE_MAGIC, 0)[0]
    for off in range(8, len(data), 4):
        acc ^= struct.unpack_from("<I", data, off)[0]
    return acc


def decrypt_case(data: bytes, password: str) -> bytes:
    """Validate CASE framing + checksum and decrypt inner SIPS payload using `password`."""
    if len(data) < HEADER_LEN + 16:
        raise CaseFormatError(f"file too short for CASE container ({len(data)} bytes)")
    if data[:4] != CASE_MAGIC:
        raise CaseFormatError(f"not a CASE container (magic {data[:4]!r})")
    if len(data) % 4 != 0 or (len(data) - HEADER_LEN) % 16 != 0:
        raise CaseFormatError(f"invalid CASE payload alignment ({len(data)} bytes)")
    stored = struct.unpack_from("<I", data, 4)[0]
    calc = case_checksum(data)
    if stored != calc:
        raise CaseFormatError(f"CASE checksum mismatch (stored {stored:#010x}, expected {calc:#010x})")
    salt = data[8:24]
    iv = data[24:40]
    key = _derive_key(password, salt)
    plain = _cbc_decrypt(key, iv, data[40:])
    if not plain.startswith(INNER_MAGIC):
        raise WrongPasswordError("could not decrypt CASE file (wrong password or unexpected inner header)")
    return plain[len(INNER_MAGIC):]


def encrypt_case(payload: bytes, password: str, *, salt: bytes | None = None, iv: bytes | None = None) -> bytes:
    """Wrap `payload` with SIPS magic, encrypt as AES-256-CBC under `password`, and frame as CASE."""
    if not password:
        raise ValueError("encrypt_case requires a non-empty password")
    salt_b = secrets.token_bytes(SALT_LEN) if salt is None else bytes(salt)
    iv_b = secrets.token_bytes(IV_LEN) if iv is None else bytes(iv)
    key = _derive_key(password, salt_b)
    ct = _cbc_encrypt(key, iv_b, INNER_MAGIC + bytes(payload))
    body = bytearray(CASE_MAGIC + b"\x00\x00\x00\x00" + salt_b + iv_b + ct)
    struct.pack_into("<I", body, 4, case_checksum(bytes(body)))
    return bytes(body)

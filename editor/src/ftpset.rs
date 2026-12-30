//! Sony `FTPSET.DAT` CASE container encryption/decryption and structural editor model.
//!
//! Format (matching `kit/camkit/ftpset.py`):
//! - `0x00..0x04`: `b"CASE"`
//! - `0x04..0x08`: 32-bit little-endian XOR checksum of `b"CASE"` and every 32-bit word from `0x08..EOF`
//! - `0x08..0x18`: 16-byte random salt
//! - `0x18..0x28`: 16-byte random IV
//! - `0x28..EOF`:  AES-256-CBC ciphertext with PKCS#7 padding of `b"SIPS" + CamSet payload`
//! - Key derivation: `SHA-256(password_utf8 + salt)` (`password_utf8.len() <= 256`)

use crate::camset::CamSet;
use crate::schema::FtpRecordDef;
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

pub const CASE_MAGIC: [u8; 4] = *b"CASE";
pub const INNER_MAGIC: [u8; 4] = *b"SIPS";
pub const SALT_LEN: usize = 16;
pub const IV_LEN: usize = 16;
pub const HEADER_LEN: usize = 8 + SALT_LEN + IV_LEN;
pub const MAX_PASSWORD_BYTES: usize = 256;

/// Errors returned when reading or writing a Sony CASE container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaseError {
    TooShort,
    BadMagic,
    BadLength,
    BadChecksum,
    EmptyPassword,
    PasswordTooLong,
    WrongPassword,
}

impl fmt::Display for CaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaseError::TooShort => write!(f, "file is too short to be an encrypted FTP settings file"),
            CaseError::BadMagic => write!(f, "not a Sony CASE container"),
            CaseError::BadLength => write!(f, "encrypted payload has invalid block alignment"),
            CaseError::BadChecksum => write!(f, "container checksum failed; file may be corrupt"),
            CaseError::EmptyPassword => write!(f, "password cannot be empty"),
            CaseError::PasswordTooLong => write!(f, "password exceeds {MAX_PASSWORD_BYTES} bytes"),
            CaseError::WrongPassword => write!(f, "incorrect password or damaged encrypted FTP settings file"),
        }
    }
}

impl std::error::Error for CaseError {}

/// Return `true` if `data` starts with the CASE container header and has valid 16-byte block alignment.
pub fn is_case_file(data: &[u8]) -> bool {
    data.len() >= HEADER_LEN + 16
        && data[..4] == CASE_MAGIC
        && data.len().is_multiple_of(4)
        && (data.len() - HEADER_LEN).is_multiple_of(16)
}

/// Compute the 32-bit little-endian XOR checksum over `CASE_MAGIC` and `[0x08..EOF)`.
pub fn case_checksum(data: &[u8]) -> Result<u32, CaseError> {
    if data.len() < HEADER_LEN + 16 || !data.len().is_multiple_of(4) {
        return Err(CaseError::BadLength);
    }
    let mut acc = u32::from_le_bytes(CASE_MAGIC);
    for chunk in data[8..].as_chunks::<4>().0 {
        acc ^= u32::from_le_bytes(*chunk);
    }
    Ok(acc)
}

// --- FIPS 180-4 SHA-256 ---

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// Compute FIPS 180-4 SHA-256 digest of `data`.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_H0;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, chunk) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*chunk);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(SHA256_K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

// --- FIPS 197 AES-256-CBC ---

#[rustfmt::skip]
const SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

const INV_SBOX: [u8; 256] = {
    let mut inv = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        inv[SBOX[i] as usize] = i as u8;
        i += 1;
    }
    inv
};

const RCON: [u8; 11] = [0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

#[inline]
const fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut res = 0u8;
    let mut i = 0;
    while i < 8 {
        if (b & 1) != 0 {
            res ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1b;
        }
        b >>= 1;
        i += 1;
    }
    res
}

const fn mul_table(factor: u8) -> [u8; 256] {
    let mut t = [0u8; 256];
    let mut x = 0usize;
    while x < 256 {
        t[x] = gf_mul(x as u8, factor);
        x += 1;
    }
    t
}

const MUL2: [u8; 256] = mul_table(2);
const MUL3: [u8; 256] = mul_table(3);
const MUL9: [u8; 256] = mul_table(9);
const MUL11: [u8; 256] = mul_table(11);
const MUL13: [u8; 256] = mul_table(13);
const MUL14: [u8; 256] = mul_table(14);

struct RoundKeys([[u8; 16]; 15]);

impl Drop for RoundKeys {
    fn drop(&mut self) {
        wipe_bytes(self.0.as_flattened_mut());
    }
}

fn expand_key_256(key: &[u8; 32]) -> RoundKeys {
    let mut w = [[0u8; 4]; 60];
    for (i, chunk) in key.as_chunks::<4>().0.iter().enumerate() {
        w[i] = *chunk;
    }
    for i in 8..60 {
        let [mut t0, mut t1, mut t2, mut t3] = w[i - 1];
        if i % 8 == 0 {
            let n0 = SBOX[t1 as usize] ^ RCON[i / 8];
            let n1 = SBOX[t2 as usize];
            let n2 = SBOX[t3 as usize];
            let n3 = SBOX[t0 as usize];
            (t0, t1, t2, t3) = (n0, n1, n2, n3);
        } else if i % 8 == 4 {
            t0 = SBOX[t0 as usize];
            t1 = SBOX[t1 as usize];
            t2 = SBOX[t2 as usize];
            t3 = SBOX[t3 as usize];
        }
        let [p0, p1, p2, p3] = w[i - 8];
        w[i] = [p0 ^ t0, p1 ^ t1, p2 ^ t2, p3 ^ t3];
    }
    let mut rkeys = [[0u8; 16]; 15];
    for (r, rk) in rkeys.iter_mut().enumerate() {
        for c in 0..4 {
            rk[c * 4..c * 4 + 4].copy_from_slice(&w[4 * r + c]);
        }
    }
    wipe_bytes(w.as_flattened_mut());
    RoundKeys(rkeys)
}

fn aes_encrypt_block(block: &[u8; 16], rkeys: &RoundKeys) -> [u8; 16] {
    let rk0 = &rkeys.0[0];
    let mut s = [0u8; 16];
    for i in 0..16 {
        s[i] = block[i] ^ rk0[i];
    }
    for rk in &rkeys.0[1..14] {
        let a = [
            SBOX[s[0] as usize], SBOX[s[5] as usize], SBOX[s[10] as usize], SBOX[s[15] as usize],
            SBOX[s[4] as usize], SBOX[s[9] as usize], SBOX[s[14] as usize], SBOX[s[3] as usize],
            SBOX[s[8] as usize], SBOX[s[13] as usize], SBOX[s[2] as usize], SBOX[s[7] as usize],
            SBOX[s[12] as usize], SBOX[s[1] as usize], SBOX[s[6] as usize], SBOX[s[11] as usize],
        ];
        for c in 0..4 {
            let b = c * 4;
            let (x0, x1, x2, x3) = (a[b] as usize, a[b + 1] as usize, a[b + 2] as usize, a[b + 3] as usize);
            s[b] = MUL2[x0] ^ MUL3[x1] ^ a[b + 2] ^ a[b + 3] ^ rk[b];
            s[b + 1] = a[b] ^ MUL2[x1] ^ MUL3[x2] ^ a[b + 3] ^ rk[b + 1];
            s[b + 2] = a[b] ^ a[b + 1] ^ MUL2[x2] ^ MUL3[x3] ^ rk[b + 2];
            s[b + 3] = MUL3[x0] ^ a[b + 1] ^ a[b + 2] ^ MUL2[x3] ^ rk[b + 3];
        }
    }
    let rk14 = &rkeys.0[14];
    [
        SBOX[s[0] as usize] ^ rk14[0], SBOX[s[5] as usize] ^ rk14[1],
        SBOX[s[10] as usize] ^ rk14[2], SBOX[s[15] as usize] ^ rk14[3],
        SBOX[s[4] as usize] ^ rk14[4], SBOX[s[9] as usize] ^ rk14[5],
        SBOX[s[14] as usize] ^ rk14[6], SBOX[s[3] as usize] ^ rk14[7],
        SBOX[s[8] as usize] ^ rk14[8], SBOX[s[13] as usize] ^ rk14[9],
        SBOX[s[2] as usize] ^ rk14[10], SBOX[s[7] as usize] ^ rk14[11],
        SBOX[s[12] as usize] ^ rk14[12], SBOX[s[1] as usize] ^ rk14[13],
        SBOX[s[6] as usize] ^ rk14[14], SBOX[s[11] as usize] ^ rk14[15],
    ]
}

fn aes_decrypt_block(block: &[u8; 16], rkeys: &RoundKeys) -> [u8; 16] {
    let rk14 = &rkeys.0[14];
    let mut x = [0u8; 16];
    for i in 0..16 {
        x[i] = block[i] ^ rk14[i];
    }
    let mut s = [
        INV_SBOX[x[0] as usize], INV_SBOX[x[13] as usize], INV_SBOX[x[10] as usize], INV_SBOX[x[7] as usize],
        INV_SBOX[x[4] as usize], INV_SBOX[x[1] as usize], INV_SBOX[x[14] as usize], INV_SBOX[x[11] as usize],
        INV_SBOX[x[8] as usize], INV_SBOX[x[5] as usize], INV_SBOX[x[2] as usize], INV_SBOX[x[15] as usize],
        INV_SBOX[x[12] as usize], INV_SBOX[x[9] as usize], INV_SBOX[x[6] as usize], INV_SBOX[x[3] as usize],
    ];
    for rk in rkeys.0[1..14].iter().rev() {
        let mut c = [0u8; 16];
        for col in 0..4 {
            let b = col * 4;
            let b0 = (s[b] ^ rk[b]) as usize;
            let b1 = (s[b + 1] ^ rk[b + 1]) as usize;
            let b2 = (s[b + 2] ^ rk[b + 2]) as usize;
            let b3 = (s[b + 3] ^ rk[b + 3]) as usize;
            c[b] = MUL14[b0] ^ MUL11[b1] ^ MUL13[b2] ^ MUL9[b3];
            c[b + 1] = MUL9[b0] ^ MUL14[b1] ^ MUL11[b2] ^ MUL13[b3];
            c[b + 2] = MUL13[b0] ^ MUL9[b1] ^ MUL14[b2] ^ MUL11[b3];
            c[b + 3] = MUL11[b0] ^ MUL13[b1] ^ MUL9[b2] ^ MUL14[b3];
        }
        s = [
            INV_SBOX[c[0] as usize], INV_SBOX[c[13] as usize], INV_SBOX[c[10] as usize], INV_SBOX[c[7] as usize],
            INV_SBOX[c[4] as usize], INV_SBOX[c[1] as usize], INV_SBOX[c[14] as usize], INV_SBOX[c[11] as usize],
            INV_SBOX[c[8] as usize], INV_SBOX[c[5] as usize], INV_SBOX[c[2] as usize], INV_SBOX[c[15] as usize],
            INV_SBOX[c[12] as usize], INV_SBOX[c[9] as usize], INV_SBOX[c[6] as usize], INV_SBOX[c[3] as usize],
        ];
    }
    let rk0 = &rkeys.0[0];
    let mut out = [0u8; 16];
    for i in 0..16 {
        out[i] = s[i] ^ rk0[i];
    }
    out
}

fn derive_key(password: &str, salt: &[u8; SALT_LEN]) -> Result<[u8; 32], CaseError> {
    let pw = password.as_bytes();
    if pw.len() > MAX_PASSWORD_BYTES {
        return Err(CaseError::PasswordTooLong);
    }
    let mut buf = Vec::with_capacity(pw.len() + SALT_LEN);
    buf.extend_from_slice(pw);
    buf.extend_from_slice(salt);
    let key = sha256(&buf);
    wipe_bytes(&mut buf);
    Ok(key)
}

/// Wipe a byte slice with volatile writes so sensitive material is not kept in memory.
pub fn wipe_bytes(bytes: &mut [u8]) {
    for b in bytes {
        // SAFETY: `b` is a valid, aligned mutable reference to one byte inside `bytes`.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
}

/// Wipe a string buffer holding sensitive text (for example a password) and clear it.
pub fn wipe_string(s: &mut String) {
    // SAFETY: writing ASCII zeroes preserves valid UTF-8 before clearing to empty.
    unsafe { wipe_bytes(s.as_bytes_mut()) };
    s.clear();
}

fn cbc_encrypt(key: &[u8; 32], iv: &[u8; IV_LEN], plaintext: &[u8]) -> Vec<u8> {
    let pad = 16 - (plaintext.len() % 16);
    let mut padded = Vec::with_capacity(plaintext.len() + pad);
    padded.extend_from_slice(plaintext);
    padded.resize(plaintext.len() + pad, pad as u8);
    let rkeys = expand_key_256(key);
    let mut out = Vec::with_capacity(padded.len());
    let mut prev = *iv;
    for chunk in padded.as_chunks::<16>().0 {
        let mut x = [0u8; 16];
        for i in 0..16 {
            x[i] = chunk[i] ^ prev[i];
        }
        let blk = aes_encrypt_block(&x, &rkeys);
        wipe_bytes(&mut x);
        out.extend_from_slice(&blk);
        prev = blk;
    }
    drop(rkeys);
    wipe_bytes(&mut padded);
    out
}

fn cbc_decrypt(key: &[u8; 32], iv: &[u8; IV_LEN], ciphertext: &[u8]) -> Result<Vec<u8>, CaseError> {
    if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(16) {
        return Err(CaseError::BadLength);
    }
    let rkeys = expand_key_256(key);
    let mut out = Vec::with_capacity(ciphertext.len());
    let mut prev = *iv;
    let mut pt = [0u8; 16];
    for blk in ciphertext.as_chunks::<16>().0 {
        let mut dec = aes_decrypt_block(blk, &rkeys);
        for i in 0..16 {
            pt[i] = dec[i] ^ prev[i];
        }
        wipe_bytes(&mut dec);
        out.extend_from_slice(&pt);
        prev = *blk;
    }
    wipe_bytes(&mut pt);
    drop(rkeys);
    let Some(&last) = out.last() else {
        return Err(CaseError::WrongPassword);
    };
    let pad = last as usize;
    let valid_len = usize::from((1..=16).contains(&pad) && out.len() >= pad);
    let tail_start = out.len().saturating_sub(16);
    let mut diff = valid_len ^ 1;
    for (idx, &b) in out[tail_start..].iter().enumerate() {
        let pos_from_end = out.len() - tail_start - idx;
        let check = usize::from(pos_from_end <= pad);
        diff |= check * usize::from(b ^ last);
    }
    if diff != 0 {
        wipe_bytes(&mut out);
        return Err(CaseError::WrongPassword);
    }
    out.truncate(out.len() - pad);
    Ok(out)
}

/// Fill `N` bytes from the operating system CSPRNG. Panics if the OS CSPRNG is unavailable.
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd", target_os = "openbsd"))]
    {
        let mut ok = true;
        for chunk in out.chunks_mut(256) {
            // SAFETY: `chunk` is a writable byte slice of at most 256 bytes.
            if unsafe { libc::getentropy(chunk.as_mut_ptr().cast(), chunk.len()) } != 0 {
                ok = false;
                break;
            }
        }
        if ok {
            return out;
        }
    }
    #[cfg(target_os = "linux")]
    {
        let mut offset = 0;
        while offset < out.len() {
            // SAFETY: `out[offset..]` is a writable slice of length `out.len() - offset`.
            let n = unsafe { libc::getrandom(out[offset..].as_mut_ptr().cast(), out.len() - offset, 0) };
            if n > 0 {
                offset += n as usize;
            } else if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                break;
            }
        }
        if offset == out.len() {
            return out;
        }
    }
    #[cfg(unix)]
    {
        use std::io::Read;
        if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut out)).is_ok() {
            return out;
        }
    }
    #[cfg(windows)]
    {
        #[link(name = "bcrypt")]
        unsafe extern "system" {
            fn BCryptGenRandom(alg: *mut core::ffi::c_void, buf: *mut u8, len: u32, flags: u32) -> i32;
        }
        const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 2;
        if let Ok(len) = u32::try_from(out.len()) {
            // SAFETY: `out` is a writable stack buffer of `len` bytes.
            if unsafe { BCryptGenRandom(core::ptr::null_mut(), out.as_mut_ptr(), len, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } == 0 {
                return out;
            }
        }
    }
    panic!("operating system CSPRNG unavailable")
}

/// Generate a fresh random password for transient camera FTP transfers (never persisted or logged).
pub fn ephemeral_password() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789";
    const LIMIT: u8 = ((256 / ALPHABET.len()) * ALPHABET.len()) as u8;
    let mut pw = String::with_capacity(24);
    while pw.len() < 24 {
        let mut raw = random_bytes::<32>();
        for &b in &raw {
            if b < LIMIT {
                pw.push(ALPHABET[(b as usize) % ALPHABET.len()] as char);
                if pw.len() == 24 {
                    break;
                }
            }
        }
        wipe_bytes(&mut raw);
    }
    pw
}

/// Validate CASE framing and checksum, and decrypt the inner payload using `password`.
pub fn decrypt_case(data: &[u8], password: &str) -> Result<Vec<u8>, CaseError> {
    if data.len() > crate::schema::MAX_DAT_BYTES {
        return Err(CaseError::BadLength);
    }
    if data.len() < HEADER_LEN + 16 {
        return Err(CaseError::TooShort);
    }
    if data[..4] != CASE_MAGIC {
        return Err(CaseError::BadMagic);
    }
    if !data.len().is_multiple_of(4) || !(data.len() - HEADER_LEN).is_multiple_of(16) {
        return Err(CaseError::BadLength);
    }
    let stored = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    if stored != case_checksum(data)? {
        return Err(CaseError::BadChecksum);
    }
    let salt: [u8; SALT_LEN] = data[8..24].try_into().map_err(|_| CaseError::BadLength)?;
    let iv: [u8; IV_LEN] = data[24..40].try_into().map_err(|_| CaseError::BadLength)?;
    let mut key = derive_key(password, &salt)?;
    let res = cbc_decrypt(&key, &iv, &data[HEADER_LEN..]);
    wipe_bytes(&mut key);
    let mut plain = res?;
    if !plain.starts_with(&INNER_MAGIC) {
        wipe_bytes(&mut plain);
        return Err(CaseError::WrongPassword);
    }
    let out = plain[INNER_MAGIC.len()..].to_vec();
    wipe_bytes(&mut plain);
    Ok(out)
}

/// Wrap `payload` with `SIPS` header, encrypt with explicit `salt` and `iv`, and frame as `CASE`.
pub fn encrypt_case_with(payload: &[u8], password: &str, salt: [u8; SALT_LEN], iv: [u8; IV_LEN]) -> Result<Vec<u8>, CaseError> {
    if password.is_empty() {
        return Err(CaseError::EmptyPassword);
    }
    let mut key = derive_key(password, &salt)?;
    let mut inner = Vec::with_capacity(INNER_MAGIC.len() + payload.len());
    inner.extend_from_slice(&INNER_MAGIC);
    inner.extend_from_slice(payload);
    let ct = cbc_encrypt(&key, &iv, &inner);
    wipe_bytes(&mut key);
    wipe_bytes(&mut inner);
    let mut out = Vec::with_capacity(HEADER_LEN + ct.len());
    out.extend_from_slice(&CASE_MAGIC);
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&iv);
    out.extend_from_slice(&ct);
    let sum = case_checksum(&out)?;
    out[4..8].copy_from_slice(&sum.to_le_bytes());
    Ok(out)
}

/// Wrap `payload` with `SIPS` header, encrypt under `password` with random salt/IV, and frame as `CASE`.
pub fn encrypt_case(payload: &[u8], password: &str) -> Result<Vec<u8>, CaseError> {
    encrypt_case_with(payload, password, random_bytes::<SALT_LEN>(), random_bytes::<IV_LEN>())
}

// --- Structural FTPSET.DAT Editor Model ---

fn next_ftp_rev() -> u64 {
    static REV: AtomicU64 = AtomicU64::new(1);
    REV.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FtpSource {
    Disk,
    Camera { link: String, read_at: String },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FtpFieldKind {
    Text { max_bytes: usize, sensitive: bool },
    Uint { bytes: u16 },
    ByteFlag,
    RawBytes { bytes: u16 },
    EncryptedBlob { bytes: u16, populated: bool },
}

fn choice_valid(choices: &[(u64, String)], val: u8) -> bool {
    choices.is_empty() || choices.iter().any(|(c, _)| *c == u64::from(val))
}

fn choice_u64_valid(choices: &[(u64, String)], val: u64) -> bool {
    choices.is_empty() || choices.iter().any(|(c, _)| *c == val)
}

fn default_service_type() -> u8 {
    1
}

/// Live FTP server profile fetched/updated via Sony's `CrFTPServerSetting` API.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LiveFtpServer {
    pub server_id: u16,
    #[serde(default = "default_service_type")]
    pub service_type: u8,
    pub display_name: String,
    pub host_name: String,
    pub port: u16,
    pub user_name: String,
    pub password_exists: bool,
    #[serde(default)]
    pub password: String,
    pub passive_mode: u8,
    pub destination_dir: String,
    pub secure_protocol: u8,
    pub directory_hierarchy: u8,
    pub overwrite: u8,
    pub root_cert_error: u8,
}

impl std::fmt::Debug for LiveFtpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveFtpServer")
            .field("server_id", &self.server_id)
            .field("service_type", &self.service_type)
            .field("display_name", &self.display_name)
            .field("host_name", &self.host_name)
            .field("port", &self.port)
            .field("user_name", &if self.user_name.is_empty() { "" } else { "<redacted>" })
            .field("password_exists", &self.password_exists)
            .field("password", &if self.password.is_empty() { "" } else { "<redacted>" })
            .field("passive_mode", &self.passive_mode)
            .field("destination_dir", &self.destination_dir)
            .field("secure_protocol", &self.secure_protocol)
            .field("directory_hierarchy", &self.directory_hierarchy)
            .field("overwrite", &self.overwrite)
            .field("root_cert_error", &self.root_cert_error)
            .finish()
    }
}

impl Drop for LiveFtpServer {
    fn drop(&mut self) {
        wipe_string(&mut self.user_name);
        wipe_string(&mut self.password);
    }
}

impl LiveFtpServer {
    /// Names of fields modified relative to `orig` (passwords are never read back from the camera).
    pub fn changed_fields(&self, orig: &Self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.display_name != orig.display_name {
            out.push("display_name");
        }
        if self.host_name != orig.host_name {
            out.push("host_name");
        }
        if self.port != orig.port {
            out.push("port");
        }
        if self.destination_dir != orig.destination_dir {
            out.push("destination_dir");
        }
        if self.user_name != orig.user_name {
            out.push("user_name");
        }
        if self.password_exists != orig.password_exists {
            out.push("password_exists");
        }
        if self.password != orig.password {
            out.push("password");
        }
        if self.passive_mode != orig.passive_mode {
            out.push("passive_mode");
        }
        if self.secure_protocol != orig.secure_protocol {
            out.push("secure_protocol");
        }
        if self.directory_hierarchy != orig.directory_hierarchy {
            out.push("directory_hierarchy");
        }
        if self.overwrite != orig.overwrite {
            out.push("overwrite");
        }
        if self.root_cert_error != orig.root_cert_error {
            out.push("root_cert_error");
        }
        out
    }

    pub fn diff_count(&self, orig: &Self) -> usize {
        self.changed_fields(orig).len()
    }

    /// Validate all fields before sending to the camera via `SetFTPServerSetting`.
    pub fn validate_for_write(&self, spec: Option<&crate::schema::FtpServerSpec>) -> Result<(), String> {
        let id = self.server_id;
        if let Some(max_s) = spec.and_then(|s| s.max_servers) {
            if !(1..=max_s).contains(&id) {
                return Err(format!("Server ID {id} must be between 1 and {max_s}."));
            }
        } else if id == 0 {
            return Err(format!("Server ID {id} must be at least 1."));
        }
        for (name, val) in [
            ("Display Name", &self.display_name),
            ("Host Name", &self.host_name),
            ("Destination Directory", &self.destination_dir),
            ("User Name", &self.user_name),
            ("Password", &self.password),
        ] {
            if val.as_bytes().contains(&0) {
                return Err(format!("Server {id} {name} cannot contain NUL bytes."));
            }
        }
        let lim = spec.map(|s| &s.limits);
        if let Some(max) = lim.and_then(|l| l.display_name) {
            if self.display_name.len() > max {
                return Err(format!("Server {id} Display Name exceeds {max} bytes ({} B).", self.display_name.len()));
            }
        }
        if self.host_name.is_empty() {
            return Err(format!("Server {id} Host Name cannot be empty."));
        }
        if let Some(max) = lim.and_then(|l| l.host_name) {
            if self.host_name.len() > max {
                return Err(format!("Server {id} Host Name exceeds {max} bytes."));
            }
        }
        if self.port == 0 {
            return Err(format!("Server {id} Port No must be between 1 and 65535."));
        }
        if self.user_name.is_empty() {
            return Err(format!("Server {id} User Name cannot be empty."));
        }
        if let Some(max) = lim.and_then(|l| l.user_name) {
            if self.user_name.len() > max {
                return Err(format!("Server {id} User Name exceeds {max} bytes."));
            }
        }
        if let Some(max) = lim.and_then(|l| l.destination_dir) {
            if self.destination_dir.len() > max {
                return Err(format!("Server {id} Destination Directory exceeds {max} bytes."));
            }
        }
        if let Some(max) = lim.and_then(|l| l.password) {
            if self.password.len() > max {
                return Err(format!("Server {id} Password exceeds {max} bytes."));
            }
        }
        if self.password_exists && self.password.is_empty() {
            return Err(format!(
                "Server {id} has Use Password turned on — enter the server password before writing (the camera does not read back existing passwords)."
            ));
        }
        if let Some(sp) = spec {
            if !choice_valid(&sp.passive_mode, self.passive_mode) {
                return Err(format!("Server {id} Passive Mode value ({}) is not valid.", self.passive_mode));
            }
            if !choice_valid(&sp.secure_protocol, self.secure_protocol) {
                return Err(format!("Server {id} Secure Protocol value ({}) is not valid.", self.secure_protocol));
            }
            if !choice_valid(&sp.directory_hierarchy, self.directory_hierarchy) {
                return Err(format!(
                    "Server {id} Directory Hierarchy value ({}) is not valid.",
                    self.directory_hierarchy
                ));
            }
            if !choice_valid(&sp.overwrite, self.overwrite) {
                return Err(format!("Server {id} Same File Name value ({}) is not valid.", self.overwrite));
            }
            if !choice_valid(&sp.root_cert_error, self.root_cert_error) {
                return Err(format!(
                    "Server {id} Root Certificate Error value ({}) is not valid.",
                    self.root_cert_error
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct FtpFieldView {
    pub record_id: u16,
    pub id_hex: String,
    pub slot: usize,
    pub label: String,
    pub kind: FtpFieldKind,
    pub text: String,
    pub uint: Option<u64>,
    pub raw_hex: String,
    pub original_text: String,
    pub original_uint: Option<u64>,
    pub changed: bool,
    pub choices: Vec<(u64, String)>,
}

impl std::fmt::Debug for FtpFieldView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let is_sensitive = matches!(
            self.kind,
            FtpFieldKind::Text { sensitive: true, .. } | FtpFieldKind::EncryptedBlob { .. }
        );
        let redact_str = |s: &str| if s.is_empty() { "" } else { "<redacted>" };
        f.debug_struct("FtpFieldView")
            .field("record_id", &self.record_id)
            .field("id_hex", &self.id_hex)
            .field("slot", &self.slot)
            .field("label", &self.label)
            .field("kind", &self.kind)
            .field("text", &if is_sensitive { redact_str(&self.text) } else { &self.text })
            .field("uint", &self.uint)
            .field("raw_hex", &if is_sensitive { redact_str(&self.raw_hex) } else { &self.raw_hex })
            .field("original_text", &if is_sensitive { redact_str(&self.original_text) } else { &self.original_text })
            .field("original_uint", &self.original_uint)
            .field("changed", &self.changed)
            .field("choices", &self.choices)
            .finish()
    }
}

/// Decrypted FTP settings container in memory, supporting structural per-server, live server, and general editing.
#[derive(Clone)]
pub struct FtpDoc {
    pub path: PathBuf,
    pub source: FtpSource,
    pub original: CamSet,
    pub edited: CamSet,
    pub original_servers: Vec<LiveFtpServer>,
    pub live_servers: Vec<LiveFtpServer>,
    pub signature: String,
    pub rev: u64,
}

impl Drop for FtpDoc {
    fn drop(&mut self) {
        fn wipe_camset(c: &mut CamSet) {
            wipe_bytes(&mut c.header);
            for s in &mut c.sections {
                for v in s.values_mut() {
                    wipe_bytes(v);
                }
            }
        }
        wipe_camset(&mut self.original);
        wipe_camset(&mut self.edited);
        self.original_servers.clear();
        self.live_servers.clear();
    }
}

fn clean_nul_text(slice: &[u8]) -> Option<String> {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let prefix = &slice[..end];
    let text = std::str::from_utf8(prefix).ok()?;
    if text.chars().any(|c| c.is_control() && c != '\t') {
        return None;
    }
    // Check that unused tail after first NUL does not contain stray binary data when identifying unmapped text.
    Some(text.to_string())
}

fn is_nul_clean_for_auto_text(slice: &[u8]) -> bool {
    let Some(end) = slice.iter().position(|&b| b == 0) else {
        return clean_nul_text(slice).is_some();
    };
    clean_nul_text(slice).is_some() && slice[end..].iter().all(|&b| b == 0)
}

fn read_uint_le(slice: &[u8]) -> Option<u64> {
    match slice.len() {
        1 => Some(u64::from(slice[0])),
        2 => Some(u64::from(u16::from_le_bytes([slice[0], slice[1]]))),
        4 => Some(u64::from(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))),
        _ => None,
    }
}

fn write_uint_le(slice: &mut [u8], value: u64) -> Result<(), String> {
    match slice.len() {
        1 => {
            let v = u8::try_from(value).map_err(|_| format!("value {value} does not fit in 1 byte (0..={})", u8::MAX))?;
            slice[0] = v;
        }
        2 => {
            let v = u16::try_from(value).map_err(|_| format!("value {value} does not fit in 2 bytes (0..={})", u16::MAX))?;
            slice.copy_from_slice(&v.to_le_bytes());
        }
        4 => {
            let v = u32::try_from(value).map_err(|_| format!("value {value} does not fit in 4 bytes (0..={})", u32::MAX))?;
            slice.copy_from_slice(&v.to_le_bytes());
        }
        other => return Err(format!("cannot write an integer into a {other}-byte field")),
    }
    Ok(())
}

fn format_hex_preview(slice: &[u8]) -> String {
    let shown = slice.len().min(16);
    let mut s = slice[..shown].iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
    if slice.len() > shown {
        s.push_str(&format!(" … ({} B)", slice.len()));
    }
    s
}

impl FtpDoc {
    pub fn from_camset(path: PathBuf, source: FtpSource, set: CamSet) -> Self {
        let signature = set.layout_signature();
        Self {
            path,
            source,
            original: set.clone(),
            edited: set,
            original_servers: Vec::new(),
            live_servers: Vec::new(),
            signature,
            rev: next_ftp_rev(),
        }
    }

    /// Attach live server profiles fetched via the SDK (clearing any password fields).
    pub fn with_live_servers(mut self, mut servers: Vec<LiveFtpServer>) -> Self {
        for s in &mut servers {
            wipe_string(&mut s.password);
        }
        self.original_servers = servers.clone();
        self.live_servers = servers;
        self.rev = next_ftp_rev();
        self
    }

    pub fn has_live_servers(&self) -> bool {
        !self.live_servers.is_empty()
    }

    pub fn records(&self) -> &[crate::camset::Record] {
        self.edited.sections.first().map_or(&[], |s| s.records())
    }

    fn structural_server_count(&self) -> usize {
        let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
        for r in self.records() {
            let c = r.count as usize;
            if c >= 2 {
                *counts.entry(c).or_default() += 1;
            }
        }
        counts
            .into_iter()
            .max_by_key(|&(c, freq)| (freq, c))
            .map_or(0, |(c, _)| c)
    }

    /// Number of server profile slots (from live servers if loaded, else `spec.max_servers` or structural count).
    pub fn server_count_for(&self, spec: Option<&crate::schema::FtpServerSpec>) -> usize {
        if self.has_live_servers() {
            return self.live_servers.len();
        }
        spec.and_then(|s| s.max_servers)
            .map(usize::from)
            .filter(|&n| n > 0)
            .unwrap_or_else(|| self.structural_server_count())
    }

    /// Number of server profile slots (from live servers if loaded, else structurally across section 0).
    pub fn server_count(&self) -> usize {
        self.server_count_for(None)
    }

    fn build_field_view(
        &self,
        rec: &crate::camset::Record,
        slot: usize,
        defs: &BTreeMap<String, FtpRecordDef>,
    ) -> Option<FtpFieldView> {
        let esz = rec.elem_size as usize;
        let off = slot.checked_mul(esz)?;
        let bytes = rec.value.get(off..off + esz)?;
        let orig_bytes = self
            .original
            .sections
            .first()
            .and_then(|s| s.get(rec.id))
            .and_then(|r| r.value.get(off..off + esz))
            .unwrap_or(bytes);
        let id_hex = format!("0x{:04x}", rec.id);
        let def = defs.get(&id_hex);
        let override_kind = def.and_then(|d| d.kind.as_deref());
        let is_sensitive = def.is_some_and(|d| d.sensitive);
        let populated = bytes.iter().any(|&b| b != 0);
        let is_auto_text = rec.elem_size >= 8
            && is_nul_clean_for_auto_text(bytes)
            && is_nul_clean_for_auto_text(orig_bytes);
        let kind = match override_kind {
            Some("text") if !is_nul_clean_for_auto_text(bytes) || !is_nul_clean_for_auto_text(orig_bytes) => {
                FtpFieldKind::EncryptedBlob {
                    bytes: rec.elem_size,
                    populated,
                }
            }
            Some("text") => FtpFieldKind::Text {
                max_bytes: esz.saturating_sub(usize::from(esz > 1)),
                sensitive: is_sensitive,
            },
            Some("uint") if matches!(rec.elem_size, 1 | 2 | 4) => FtpFieldKind::Uint { bytes: rec.elem_size },
            Some("flag") if rec.elem_size == 1 => FtpFieldKind::ByteFlag,
            Some("bytes") if is_sensitive => FtpFieldKind::EncryptedBlob {
                bytes: rec.elem_size,
                populated,
            },
            Some("bytes") => FtpFieldKind::RawBytes { bytes: rec.elem_size },
            _ if is_auto_text => FtpFieldKind::Text {
                max_bytes: esz.saturating_sub(usize::from(esz > 1)),
                sensitive: is_sensitive || (def.is_none() && esz >= 64),
            },
            _ if rec.elem_size == 1 => FtpFieldKind::ByteFlag,
            _ if rec.elem_size == 2 || rec.elem_size == 4 => FtpFieldKind::Uint { bytes: rec.elem_size },
            _ => FtpFieldKind::RawBytes { bytes: rec.elem_size },
        };
        let label = match def.map(|d| d.name.as_str()).filter(|n| !n.is_empty()) {
            Some(name) => name.to_string(),
            None => match &kind {
                FtpFieldKind::Text { .. } => format!("Text field {id_hex} ({esz} B)"),
                FtpFieldKind::Uint { bytes } => format!("Integer {id_hex} (u{})", bytes * 8),
                FtpFieldKind::ByteFlag => format!("Option {id_hex} (1 B)"),
                FtpFieldKind::RawBytes { bytes } => format!("Data {id_hex} ({bytes} B)"),
                FtpFieldKind::EncryptedBlob { bytes, .. } => format!("Encrypted field {id_hex} ({bytes} B)"),
            },
        };
        let mut choices: Vec<(u64, String)> = def
            .map(|d| {
                d.values
                    .iter()
                    .filter_map(|(k, v)| k.parse::<u64>().ok().map(|n| (n, v.clone())))
                    .collect()
            })
            .unwrap_or_default();
        choices.sort_by_key(|(n, _)| *n);

        let text = match &kind {
            FtpFieldKind::Text { .. } => clean_nul_text(bytes).unwrap_or_default(),
            _ => String::new(),
        };
        let original_text = match &kind {
            FtpFieldKind::Text { .. } => clean_nul_text(orig_bytes).unwrap_or_default(),
            _ => String::new(),
        };
        let raw_hex = match &kind {
            FtpFieldKind::EncryptedBlob { .. } | FtpFieldKind::Text { sensitive: true, .. } => String::new(),
            _ => format_hex_preview(bytes),
        };
        let uint = read_uint_le(bytes);
        let original_uint = read_uint_le(orig_bytes);

        Some(FtpFieldView {
            record_id: rec.id,
            id_hex,
            slot,
            label,
            kind,
            text,
            uint,
            raw_hex,
            original_text,
            original_uint,
            changed: bytes != orig_bytes,
            choices,
        })
    }

    /// Return structured views for all fields of server profile `slot` (`0..self.structural_server_count()`).
    pub fn server_fields(&self, slot: usize, defs: &BTreeMap<String, FtpRecordDef>) -> Vec<FtpFieldView> {
        let count = self.structural_server_count();
        if count == 0 || slot >= count {
            return Vec::new();
        }
        self.records()
            .iter()
            .filter(|r| r.count as usize == count)
            .filter_map(|r| self.build_field_view(r, slot, defs))
            .collect()
    }

    /// Return structured views for general (non-per-server) FTP records in section 0.
    pub fn general_fields(&self, defs: &BTreeMap<String, FtpRecordDef>) -> Vec<FtpFieldView> {
        let count = self.structural_server_count();
        self.records()
            .iter()
            .filter(|r| r.count == 1 || (count >= 2 && (r.count as usize) != count))
            .filter_map(|r| self.build_field_view(r, 0, defs))
            .collect()
    }

    /// Short human-readable summary label for server `slot`.
    pub fn server_summary(&self, slot: usize) -> String {
        if self.has_live_servers() {
            let Some(s) = self.live_servers.get(slot) else {
                return String::new();
            };
            let name = s.display_name.trim();
            let host = s.host_name.trim();
            if !name.is_empty() {
                return if host.is_empty() { name.to_string() } else { format!("{name} •") };
            }
            if !host.is_empty() {
                return host.chars().take(24).collect();
            }
            return "(empty)".to_string();
        }
        let count = self.structural_server_count();
        if count == 0 || slot >= count {
            return String::new();
        }
        let short = self
            .records()
            .iter()
            .filter(|r| (r.count as usize) == count && (8..=32).contains(&r.elem_size))
            .find_map(|r| {
                let esz = r.elem_size as usize;
                let off = slot.checked_mul(esz)?;
                let text = clean_nul_text(r.value.get(off..off + esz)?)?;
                let t = text.trim();
                (!t.is_empty()).then(|| t.chars().take(24).collect::<String>())
            });
        if let Some(s) = short {
            return s;
        }
        self.records()
            .iter()
            .filter(|r| (r.count as usize) == count && r.elem_size >= 8)
            .find_map(|r| {
                let esz = r.elem_size as usize;
                let off = slot.checked_mul(esz)?;
                let slice = r.value.get(off..off + esz)?;
                if !is_nul_clean_for_auto_text(slice) {
                    return None;
                }
                let text = clean_nul_text(slice)?;
                let t = text.trim();
                (!t.is_empty()).then(|| t.chars().take(24).collect::<String>())
            })
            .unwrap_or_else(|| "(empty)".to_string())
    }

    /// Set a NUL-padded UTF-8 string value at `(record_id, slot)`.
    pub fn set_text(&mut self, record_id: u16, slot: usize, text: &str) -> Result<(), String> {
        if text.as_bytes().contains(&0) {
            return Err("text cannot contain NUL bytes".into());
        }
        let sec = self.edited.sections.first_mut().ok_or("FTP settings file has no records section")?;
        let rec = sec.get_mut(record_id).ok_or("record not found in FTP settings file")?;
        if slot >= rec.count as usize {
            return Err("server slot out of range".into());
        }
        let esz = rec.elem_size as usize;
        let max_bytes = esz.saturating_sub(usize::from(esz > 1));
        if text.len() > max_bytes {
            return Err(format!("text is {} bytes; maximum for this field is {max_bytes} bytes", text.len()));
        }
        let off = slot * esz;
        let dst = rec.value.get_mut(off..off + esz).ok_or("record element out of bounds")?;
        dst.fill(0);
        dst[..text.len()].copy_from_slice(text.as_bytes());
        self.rev = next_ftp_rev();
        Ok(())
    }

    /// Set an unsigned integer value (1, 2, or 4 bytes LE) at `(record_id, slot)`.
    pub fn set_uint(&mut self, record_id: u16, slot: usize, val: u64) -> Result<(), String> {
        let sec = self.edited.sections.first_mut().ok_or("FTP settings file has no records section")?;
        let rec = sec.get_mut(record_id).ok_or("record not found in FTP settings file")?;
        if slot >= rec.count as usize {
            return Err("server slot out of range".into());
        }
        let esz = rec.elem_size as usize;
        let off = slot * esz;
        let dst = rec.value.get_mut(off..off + esz).ok_or("record element out of bounds")?;
        write_uint_le(dst, val)?;
        self.rev = next_ftp_rev();
        Ok(())
    }

    /// Revert a single element `(record_id, slot)` back to its value in `self.original`.
    pub fn revert_field(&mut self, record_id: u16, slot: usize) -> bool {
        let Some(orig_rec) = self.original.sections.first().and_then(|s| s.get(record_id)) else {
            return false;
        };
        let Some(edit_rec) = self.edited.sections.first_mut().and_then(|s| s.get_mut(record_id)) else {
            return false;
        };
        let esz = edit_rec.elem_size as usize;
        let Some(off) = slot.checked_mul(esz) else { return false };
        let (Some(src), Some(dst)) = (orig_rec.value.get(off..off + esz), edit_rec.value.get_mut(off..off + esz)) else {
            return false;
        };
        if dst == src {
            return false;
        }
        dst.copy_from_slice(src);
        self.rev = next_ftp_rev();
        true
    }

    /// Update a single field of live server `slot`.
    pub fn set_live_server_field(
        &mut self,
        slot: usize,
        field: &str,
        text: Option<&str>,
        uint: Option<u64>,
        flag: Option<bool>,
        spec: Option<&crate::schema::FtpServerSpec>,
    ) -> Result<(), String> {
        let srv = self.live_servers.get_mut(slot).ok_or("server slot out of range")?;
        let check_text = |s: &str, label: &str, max_bytes: Option<usize>| -> Result<String, String> {
            if s.as_bytes().contains(&0) {
                return Err(format!("{label} cannot contain NUL bytes"));
            }
            if let Some(max) = max_bytes {
                if s.len() > max {
                    return Err(format!("{label} is {} bytes; maximum is {max} bytes", s.len()));
                }
            }
            Ok(s.to_string())
        };
        let lim = spec.map(|s| &s.limits);
        match field {
            "display_name" => srv.display_name = check_text(text.ok_or("missing text")?, "Display Name", lim.and_then(|l| l.display_name))?,
            "host_name" => srv.host_name = check_text(text.ok_or("missing text")?, "Host Name", lim.and_then(|l| l.host_name))?,
            "destination_dir" => {
                srv.destination_dir = check_text(text.ok_or("missing text")?, "Destination Directory", lim.and_then(|l| l.destination_dir))?;
            }
            "user_name" => srv.user_name = check_text(text.ok_or("missing text")?, "User Name", lim.and_then(|l| l.user_name))?,
            "password" => {
                let next = check_text(text.ok_or("missing text")?, "Password", lim.and_then(|l| l.password))?;
                wipe_string(&mut srv.password);
                srv.password = next;
            }
            "password_exists" => {
                let b = flag
                    .or_else(|| uint.map(|u| u != 0))
                    .ok_or("missing boolean value for password_exists")?;
                srv.password_exists = b;
            }
            "port" => {
                let v = uint.ok_or("missing integer value for port")?;
                srv.port = u16::try_from(v)
                    .ok()
                    .filter(|&p| p >= 1)
                    .ok_or_else(|| format!("Port No {v} must be between 1 and 65535"))?;
            }
            "passive_mode" => {
                let v = uint.ok_or("missing integer value for passive_mode")?;
                if spec.is_some_and(|sp| !choice_u64_valid(&sp.passive_mode, v)) {
                    return Err(format!("Passive Mode {v} is out of range"));
                }
                srv.passive_mode = u8::try_from(v).map_err(|_| format!("Passive Mode {v} is out of range"))?;
            }
            "secure_protocol" => {
                let v = uint.ok_or("missing integer value for secure_protocol")?;
                if spec.is_some_and(|sp| !choice_u64_valid(&sp.secure_protocol, v)) {
                    return Err(format!("Secure Protocol {v} is out of range"));
                }
                srv.secure_protocol = u8::try_from(v).map_err(|_| format!("Secure Protocol {v} is out of range"))?;
            }
            "directory_hierarchy" => {
                let v = uint.ok_or("missing integer value for directory_hierarchy")?;
                if spec.is_some_and(|sp| !choice_u64_valid(&sp.directory_hierarchy, v)) {
                    return Err(format!("Directory Hierarchy {v} is out of range"));
                }
                srv.directory_hierarchy = u8::try_from(v).map_err(|_| format!("Directory Hierarchy {v} is out of range"))?;
            }
            "overwrite" => {
                let v = uint.ok_or("missing integer value for overwrite")?;
                if spec.is_some_and(|sp| !choice_u64_valid(&sp.overwrite, v)) {
                    return Err(format!("Same File Name {v} is out of range"));
                }
                srv.overwrite = u8::try_from(v).map_err(|_| format!("Same File Name {v} is out of range"))?;
            }
            "root_cert_error" => {
                let v = uint.ok_or("missing integer value for root_cert_error")?;
                if spec.is_some_and(|sp| !choice_u64_valid(&sp.root_cert_error, v)) {
                    return Err(format!("Root Certificate Error {v} is out of range"));
                }
                srv.root_cert_error = u8::try_from(v).map_err(|_| format!("Root Certificate Error {v} is out of range"))?;
            }
            _ => return Err(format!("unknown FTP server field: {field}")),
        }
        self.rev = next_ftp_rev();
        Ok(())
    }

    /// Revert one field on live server `slot` back to `self.original_servers`.
    pub fn revert_live_server_field(&mut self, slot: usize, field: &str) -> bool {
        let (Some(orig), Some(cur)) = (self.original_servers.get(slot), self.live_servers.get_mut(slot)) else {
            return false;
        };
        let changed = match field {
            "display_name" if cur.display_name != orig.display_name => {
                cur.display_name = orig.display_name.clone();
                true
            }
            "host_name" if cur.host_name != orig.host_name => {
                cur.host_name = orig.host_name.clone();
                true
            }
            "port" if cur.port != orig.port => {
                cur.port = orig.port;
                true
            }
            "destination_dir" if cur.destination_dir != orig.destination_dir => {
                cur.destination_dir = orig.destination_dir.clone();
                true
            }
            "user_name" if cur.user_name != orig.user_name => {
                wipe_string(&mut cur.user_name);
                cur.user_name = orig.user_name.clone();
                true
            }
            "password_exists" if cur.password_exists != orig.password_exists => {
                cur.password_exists = orig.password_exists;
                true
            }
            "password" if cur.password != orig.password => {
                wipe_string(&mut cur.password);
                cur.password = orig.password.clone();
                true
            }
            "passive_mode" if cur.passive_mode != orig.passive_mode => {
                cur.passive_mode = orig.passive_mode;
                true
            }
            "secure_protocol" if cur.secure_protocol != orig.secure_protocol => {
                cur.secure_protocol = orig.secure_protocol;
                true
            }
            "directory_hierarchy" if cur.directory_hierarchy != orig.directory_hierarchy => {
                cur.directory_hierarchy = orig.directory_hierarchy;
                true
            }
            "overwrite" if cur.overwrite != orig.overwrite => {
                cur.overwrite = orig.overwrite;
                true
            }
            "root_cert_error" if cur.root_cert_error != orig.root_cert_error => {
                cur.root_cert_error = orig.root_cert_error;
                true
            }
            _ => false,
        };
        if changed {
            self.rev = next_ftp_rev();
        }
        changed
    }

    /// Revert all fields of live server `slot` back to `self.original_servers`.
    pub fn revert_live_server(&mut self, slot: usize) -> bool {
        let (Some(orig), Some(cur)) = (self.original_servers.get(slot), self.live_servers.get_mut(slot)) else {
            return false;
        };
        if cur == orig {
            return false;
        }
        cur.user_name = orig.user_name.clone();
        wipe_string(&mut cur.password);
        *cur = orig.clone();
        self.rev = next_ftp_rev();
        true
    }

    /// Return all modified live server profiles.
    pub fn changed_live_servers(&self) -> Vec<&LiveFtpServer> {
        self.live_servers
            .iter()
            .zip(&self.original_servers)
            .filter(|(cur, orig)| cur.diff_count(orig) > 0)
            .map(|(cur, _)| cur)
            .collect()
    }

    /// Number of live server slots with pending edits.
    pub fn changed_live_server_count(&self) -> usize {
        self.changed_live_servers().len()
    }

    /// Validate all edited live server profiles before sending to the camera.
    pub fn validate_changed_servers(&self, spec: Option<&crate::schema::FtpServerSpec>) -> Result<(), String> {
        for srv in self.changed_live_servers() {
            srv.validate_for_write(spec)?;
        }
        Ok(())
    }

    /// Revert all edits in this FTP document (both container records and live servers).
    pub fn revert_all(&mut self) {
        let mut changed = false;
        let records_differ = self.edited.header != self.original.header
            || self.edited.sections.len() != self.original.sections.len()
            || self.edited.sections.iter().zip(&self.original.sections).any(|(a, b)| {
                a.records().len() != b.records().len()
                    || a.records().iter().zip(b.records()).any(|(x, y)| {
                        x.id != y.id || x.elem_size != y.elem_size || x.count != y.count || x.value != y.value
                    })
            });
        if records_differ {
            for s in &mut self.edited.sections {
                for v in s.values_mut() {
                    wipe_bytes(v);
                }
            }
            self.edited = self.original.clone();
            changed = true;
        }
        if self.live_servers != self.original_servers {
            for s in &mut self.live_servers {
                wipe_string(&mut s.user_name);
                wipe_string(&mut s.password);
            }
            self.live_servers = self.original_servers.clone();
            changed = true;
        }
        if changed {
            self.rev = next_ftp_rev();
        }
    }

    /// Mark current edits as committed on the camera and wipe transient server passwords.
    pub fn commit_written(&mut self) {
        self.original = self.edited.clone();
        for s in &mut self.live_servers {
            wipe_string(&mut s.password);
        }
        self.original_servers = self.live_servers.clone();
        self.rev = next_ftp_rev();
    }

    /// Number of modified record elements compared to `self.original`.
    pub fn general_changed_count(&self) -> usize {
        let (Some(orig), Some(edit)) = (self.original.sections.first(), self.edited.sections.first()) else {
            return 0;
        };
        let mut total = 0usize;
        for (a, b) in orig.records().iter().zip(edit.records()) {
            if a.value == b.value {
                continue;
            }
            let esz = (a.elem_size as usize).max(1);
            total += a
                .value
                .chunks_exact(esz)
                .zip(b.value.chunks_exact(esz))
                .filter(|(x, y)| x != y)
                .count();
        }
        total
    }

    /// Total number of modified record elements plus modified live server fields.
    pub fn changed_count(&self) -> usize {
        let live: usize = self
            .live_servers
            .iter()
            .zip(&self.original_servers)
            .map(|(cur, orig)| cur.diff_count(orig))
            .sum();
        self.general_changed_count() + live
    }

    /// Number of modified fields belonging to server `slot`.
    pub fn slot_changed_count(&self, slot: usize) -> usize {
        if self.has_live_servers() {
            return self
                .live_servers
                .get(slot)
                .zip(self.original_servers.get(slot))
                .map_or(0, |(cur, orig)| cur.diff_count(orig));
        }
        let count = self.structural_server_count();
        if count == 0 || slot >= count {
            return 0;
        }
        let (Some(orig), Some(edit)) = (self.original.sections.first(), self.edited.sections.first()) else {
            return 0;
        };
        orig.records()
            .iter()
            .zip(edit.records())
            .filter(|(a, _)| a.count as usize == count)
            .filter(|(a, b)| {
                let esz = a.elem_size as usize;
                let Some(off) = slot.checked_mul(esz) else { return false };
                a.value.get(off..off + esz) != b.value.get(off..off + esz)
            })
            .count()
    }

    /// Serialize `self.edited`, verify `CamSet` roundtrip, encrypt as `CASE`, and verify decryption roundtrip.
    pub fn encrypt_to_bytes(&self, password: &str) -> Result<Vec<u8>, String> {
        let mut plain = self.edited.to_bytes();
        if let Err(e) = CamSet::parse(&plain, self.edited.format()) {
            wipe_bytes(&mut plain);
            return Err(format!("edited FTP settings file failed verification: {e}"));
        }
        let encrypted = match encrypt_case(&plain, password) {
            Ok(enc) => enc,
            Err(e) => {
                wipe_bytes(&mut plain);
                return Err(e.to_string());
            }
        };
        let mut decrypted = match decrypt_case(&encrypted, password) {
            Ok(dec) => dec,
            Err(e) => {
                wipe_bytes(&mut plain);
                return Err(format!("encrypted FTP settings failed verification: {e}"));
            }
        };
        let mismatch = decrypted != plain;
        wipe_bytes(&mut plain);
        wipe_bytes(&mut decrypted);
        if mismatch {
            return Err("encrypted FTP settings verification mismatch".into());
        }
        Ok(encrypted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camset::{FileFormat, Record, Section};
    use std::sync::Arc;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha256_standard_vectors() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            hex(&sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn aes256_fips197_appendix_c3_vector() {
        let key: [u8; 32] = core::array::from_fn(|i| i as u8);
        let pt: [u8; 16] = core::array::from_fn(|i| ((i as u8) << 4) | (i as u8));
        let rk = expand_key_256(&key);
        let ct = aes_encrypt_block(&pt, &rk);
        assert_eq!(hex(&ct), "8ea2b7ca516745bfeafc49904b496089");
        assert_eq!(aes_decrypt_block(&ct, &rk), pt);
    }

    #[test]
    fn case_deterministic_vector_and_errors() {
        // Known vector matching kit/camkit/ftpset.py with fixed salt & IV.
        let payload = b"HELLO-CAMSET-FTP";
        let password = "TestPassword!23";
        let salt: [u8; 16] = core::array::from_fn(|i| (i as u8) + 1);
        let iv: [u8; 16] = core::array::from_fn(|i| 0x20 + (i as u8));
        let enc = encrypt_case_with(payload, password, salt, iv).unwrap();
        assert!(is_case_file(&enc));
        assert_eq!(
            hex(&sha256(&enc)),
            "860e7b85329aa4c618e37c6290208a450fae06ecd308ff48455760bba6a49e04"
        );
        assert_eq!(&enc[0..4], b"CASE");
        assert_eq!(&enc[8..24], &salt);
        assert_eq!(&enc[24..40], &iv);
        let dec = decrypt_case(&enc, password).unwrap();
        assert_eq!(dec, payload);

        // Error paths.
        assert_eq!(decrypt_case(&enc, "wrong-password"), Err(CaseError::WrongPassword));
        let mut bad_sum = enc.clone();
        bad_sum[40] ^= 0x01;
        assert_eq!(decrypt_case(&bad_sum, password), Err(CaseError::BadChecksum));
        let mut bad_magic = enc.clone();
        bad_magic[0] = b'X';
        assert_eq!(decrypt_case(&bad_magic, password), Err(CaseError::BadMagic));
        assert_eq!(decrypt_case(&enc[..44], password), Err(CaseError::TooShort));
        assert_eq!(encrypt_case(payload, ""), Err(CaseError::EmptyPassword));
        let long_pw = "a".repeat(MAX_PASSWORD_BYTES + 1);
        assert_eq!(encrypt_case(payload, &long_pw), Err(CaseError::PasswordTooLong));
    }

    fn test_format() -> Arc<FileFormat> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions").join("ILCE-1M2_fw4.00.json");
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        Arc::new(serde_json::from_value(v["camera"]["file"].clone()).unwrap())
    }

    #[test]
    fn ftp_doc_structural_edit_and_encrypted_roundtrip() {
        let format = test_format();
        let sample = CamSet::parse(include_bytes!("../definitions/ILCE-1M2_fw4.00.DAT"), &format).unwrap();
        let mut ftp_set = sample.clone();
        let mut name_bytes = vec![0u8; 17 * 9];
        name_bytes[..7].copy_from_slice(b"Studio1");
        let mut host_bytes = vec![0u8; 257 * 9];
        host_bytes[..11].copy_from_slice(b"192.0.2.10\0");
        let mut port_bytes = vec![0u8; 4 * 9];
        port_bytes[0..4].copy_from_slice(&21u32.to_le_bytes());
        ftp_set.sections = vec![Section::new(vec![
            Record { id: 0x0b98, elem_size: 17, count: 9, value: name_bytes.into() },
            Record { id: 0x0ba1, elem_size: 257, count: 9, value: host_bytes.into() },
            Record { id: 0x0baa, elem_size: 4, count: 9, value: port_bytes.into() },
            Record { id: 0x0e38, elem_size: 1, count: 9, value: vec![1; 9].into() },
            Record { id: 0x03e2, elem_size: 1, count: 1, value: vec![0].into() },
        ])];
        let mut doc = FtpDoc::from_camset(PathBuf::from("FTPSET.DAT"), FtpSource::Disk, ftp_set);
        assert_eq!(doc.server_count(), 9);
        assert_eq!(doc.server_summary(0), "Studio1");
        assert_eq!(doc.server_summary(1), "(empty)");
        let defs = BTreeMap::new();
        let s0 = doc.server_fields(0, &defs);
        assert_eq!(s0.len(), 4);
        assert!(matches!(s0[0].kind, FtpFieldKind::Text { max_bytes: 16, sensitive: false }));
        assert!(matches!(s0[1].kind, FtpFieldKind::Text { max_bytes: 256, sensitive: true }));
        assert_eq!(s0[2].uint, Some(21));

        doc.set_text(0x0b98, 1, "BackupFTP").unwrap();
        doc.set_uint(0x0baa, 1, 2222).unwrap();
        assert_eq!(doc.server_summary(1), "BackupFTP");
        assert_eq!(doc.slot_changed_count(1), 2);
        assert_eq!(doc.changed_count(), 2);
        assert!(doc.set_text(0x0b98, 1, &"x".repeat(17)).is_err(), "enforces trailing NUL");

        let enc = doc.encrypt_to_bytes("CameraSecret99").unwrap();
        let dec = decrypt_case(&enc, "CameraSecret99").unwrap();
        let parsed = CamSet::parse(&dec, &format).unwrap();
        assert_eq!(
            parsed.sections[0].get(0x0baa).unwrap().value[4..8],
            2222u32.to_le_bytes()
        );

        assert!(doc.revert_field(0x0b98, 1));
        assert_eq!(doc.changed_count(), 1);
        doc.revert_all();
        assert_eq!(doc.changed_count(), 0);
    }

    #[test]
    fn encrypted_blob_and_live_server_edits_validate_revert_and_commit() {
        let format = test_format();
        let sample = CamSet::parse(include_bytes!("../definitions/ILCE-1M2_fw4.00.DAT"), &format).unwrap();
        let mut ftp_set = sample.clone();
        // Simulated camera-encrypted binary blob with non-UTF-8 bytes in slot 0 and zeros in slot 1.
        let mut host_blob = vec![0u8; 257 * 9];
        host_blob[0..4].copy_from_slice(&[0xff, 0xfe, 0x00, 0xa5]);
        let mut user_blob = vec![0u8; 256 * 9];
        user_blob[0..3].copy_from_slice(b"abc");
        ftp_set.sections = vec![Section::new(vec![
            Record { id: 0x0ba1, elem_size: 257, count: 9, value: host_blob.into() },
            Record { id: 0x0bbc, elem_size: 256, count: 9, value: user_blob.into() },
            Record { id: 0x03e2, elem_size: 1, count: 1, value: vec![0].into() },
        ])];

        let mut defs = BTreeMap::new();
        defs.insert(
            "0x0ba1".to_string(),
            FtpRecordDef {
                name: "Host Name".into(),
                kind: Some("text".into()), // defensive fallback even if marked text
                sensitive: true,
                values: BTreeMap::new(),
            },
        );
        defs.insert(
            "0x0bbc".to_string(),
            FtpRecordDef {
                name: "User Name".into(),
                kind: Some("bytes".into()),
                sensitive: true,
                values: BTreeMap::new(),
            },
        );

        let servers = vec![
            LiveFtpServer {
                server_id: 1,
                service_type: 1,
                display_name: "FTP1".into(),
                host_name: "192.0.2.50".into(),
                port: 21,
                user_name: "camuser".into(),
                password_exists: true,
                password: "must-be-cleared-on-attach".into(),
                passive_mode: 2,
                destination_dir: String::new(),
                secure_protocol: 1,
                directory_hierarchy: 1,
                overwrite: 1,
                root_cert_error: 2,
            },
            LiveFtpServer {
                server_id: 2,
                service_type: 1,
                display_name: "FTP2".into(),
                host_name: String::new(),
                port: 21,
                user_name: String::new(),
                password_exists: false,
                password: String::new(),
                passive_mode: 2,
                destination_dir: String::new(),
                secure_protocol: 1,
                directory_hierarchy: 1,
                overwrite: 1,
                root_cert_error: 2,
            },
        ];

        let mut doc = FtpDoc::from_camset(PathBuf::from("FTPSET.DAT"), FtpSource::Disk, ftp_set)
            .with_live_servers(servers);
        assert!(doc.has_live_servers());
        assert_eq!(doc.server_count(), 2);
        assert!(doc.live_servers[0].password.is_empty());
        assert_eq!(doc.server_summary(0), "FTP1 •");
        assert_eq!(doc.server_summary(1), "FTP2");
        assert_eq!(doc.changed_count(), 0);

        // EncryptedBlob checks: slot 0 non-UTF-8 triggers fallback on "text"; "bytes"+sensitive always gives EncryptedBlob.
        let s0 = doc.server_fields(0, &defs);
        assert_eq!(s0[0].kind, FtpFieldKind::EncryptedBlob { bytes: 257, populated: true });
        assert_eq!(s0[0].raw_hex, "");
        assert_eq!(s0[1].kind, FtpFieldKind::EncryptedBlob { bytes: 256, populated: true });
        assert_eq!(s0[1].raw_hex, "");
        let s1 = doc.server_fields(1, &defs);
        assert_eq!(s1[0].kind, FtpFieldKind::Text { max_bytes: 256, sensitive: true });
        assert_eq!(s1[1].kind, FtpFieldKind::EncryptedBlob { bytes: 256, populated: false });

        let spec = crate::schema::FtpServerSpec {
            max_servers: Some(9),
            limits: crate::schema::FtpServerLimits {
                display_name: Some(8),
                host_name: Some(255),
                destination_dir: Some(128),
                user_name: Some(64),
                password: Some(64),
            },
            passive_mode: vec![(2, "On".into()), (1, "Off".into())],
            secure_protocol: vec![(1, "Off".into()), (2, "On: FTPS".into()), (3, "On: SFTP".into())],
            directory_hierarchy: vec![(1, "Standard".into()), (2, "Same as in Camera".into())],
            overwrite: vec![(1, "Overwrite".into()), (2, "Does Not Overwrite".into())],
            root_cert_error: vec![(1, "Connect".into()), (2, "Does Not Connect".into())],
        };
        // Edit port on server 1 without re-entering password while password_exists=true -> validation error.
        doc.set_live_server_field(0, "port", None, Some(2121), None, Some(&spec)).unwrap();
        assert_eq!(doc.slot_changed_count(0), 1);
        assert_eq!(doc.changed_live_server_count(), 1);
        assert!(doc.validate_changed_servers(Some(&spec)).is_err());

        // Enter password and verify validation passes; check invalid lengths/port=0 fail.
        doc.set_live_server_field(0, "password", Some("pw123"), None, None, Some(&spec)).unwrap();
        assert!(doc.validate_changed_servers(Some(&spec)).is_ok());
        assert!(doc.set_live_server_field(0, "display_name", Some("123456789"), None, None, Some(&spec)).is_err());
        assert!(doc.set_live_server_field(0, "port", None, Some(0), None, Some(&spec)).is_err());

        // Empty host/user on server 2 fails validation.
        doc.set_live_server_field(1, "display_name", Some("SRV2"), None, None, Some(&spec)).unwrap();
        assert!(doc.validate_changed_servers(Some(&spec)).is_err());
        assert!(doc.revert_live_server(1));
        assert!(doc.validate_changed_servers(Some(&spec)).is_ok());

        // Commit clears pending edits and wipes entered password.
        doc.commit_written();
        assert_eq!(doc.changed_count(), 0);
        assert!(doc.live_servers[0].password.is_empty());
        assert_eq!(doc.live_servers[0].port, 2121);
    }

    #[test]
    fn os_csprng_and_ephemeral_password_have_expected_shape() {
        let r = random_bytes::<32>();
        assert!(r.iter().any(|&b| b != 0));
        let pw = ephemeral_password();
        assert_eq!(pw.len(), 24);
        assert!(pw.bytes().all(|b| b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789".contains(&b)));
    }

    #[test]
    fn sensitive_ftp_fields_suppress_raw_hex_and_redact_debug_output() {
        let format = test_format();
        let mut ftp_set = CamSet::parse(include_bytes!("../definitions/ILCE-1M2_fw4.00.DAT"), &format).unwrap();
        let mut pw_val = vec![0u8; 64];
        pw_val[..15].copy_from_slice(b"super_secret_pw");
        ftp_set.sections = vec![crate::camset::Section::new(vec![crate::camset::Record {
            id: 0x0ba5,
            elem_size: 64,
            count: 1,
            value: pw_val.into(),
        }])];
        let mut defs = BTreeMap::new();
        defs.insert(
            "0x0ba5".to_string(),
            FtpRecordDef {
                name: "FTP Password".into(),
                kind: Some("text".into()),
                sensitive: true,
                values: BTreeMap::new(),
            },
        );
        let doc = FtpDoc::from_camset(PathBuf::from("FTPSET.DAT"), FtpSource::Disk, ftp_set);
        let fields = doc.general_fields(&defs);
        assert_eq!(fields.len(), 1);
        assert!(fields[0].raw_hex.is_empty(), "sensitive text must not expose raw_hex");
        let dbg_field = format!("{:?}", fields[0]);
        assert!(!dbg_field.contains("super_secret_pw") && dbg_field.contains("<redacted>"), "{dbg_field}");

        let srv = LiveFtpServer {
            server_id: 1,
            service_type: 1,
            display_name: "Studio".into(),
            host_name: "192.0.2.1".into(),
            port: 21,
            user_name: "u".into(),
            password_exists: true,
            password: "live_secret_value".into(),
            passive_mode: 1,
            destination_dir: String::new(),
            secure_protocol: 1,
            directory_hierarchy: 1,
            overwrite: 1,
            root_cert_error: 2,
        };
        let dbg_srv = format!("{srv:?}");
        assert!(!dbg_srv.contains("live_secret_value") && dbg_srv.contains("<redacted>"), "{dbg_srv}");
    }

    #[test]
    fn ftpset_fuzz_adversarial_inputs_never_panic() {
        let mut rng = 0x9e37_79b9_7f4a_7c15u64;
        let mut next_u64 = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };

        let sample_payload = br#"{"servers":[{"id":1,"host":"192.0.2.5"}]}"#;
        let sealed = encrypt_case(sample_payload, "ValidPass123!").unwrap();
        assert_eq!(decrypt_case(&sealed, "ValidPass123!").unwrap(), sample_payload);
        assert!(matches!(decrypt_case(&sealed, "WrongPass"), Err(CaseError::WrongPassword)));

        // Truncations & byte-level tampering of valid CASE payload never panic.
        for cut in 0..sealed.len().min(64) {
            assert!(decrypt_case(&sealed[..cut], "ValidPass123!").is_err());
        }
        for _ in 0..200 {
            let len = (next_u64() as usize) % 256;
            let mut raw: Vec<u8> = (0..len).map(|_| (next_u64() & 0xff) as u8).collect();
            if len >= 8 && (next_u64() & 1) == 0 {
                raw[..4].copy_from_slice(&CASE_MAGIC);
            }
            let _ = decrypt_case(&raw, "ValidPass123!");
            let _ = decrypt_case(&raw, "");

            // Corrupt a random byte inside a copy of sealed.
            let mut tampered = sealed.clone();
            let pos = (next_u64() as usize) % tampered.len();
            tampered[pos] ^= 1u8.wrapping_add((next_u64() % 254) as u8);
            assert!(decrypt_case(&tampered, "ValidPass123!").is_err());
        }
    }
}

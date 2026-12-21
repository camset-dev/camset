//! Built-in pure-Rust HTTPS/TLS support (`rustls` + `rcgen` with the `ring` crypto provider).
//!
//! Supports two modes:
//! - [`WebTlsMode::SelfSigned`]: generates and caches a local ECDSA P-256 leaf certificate (valid 395 days, under the
//!   398-day Apple/Chrome browser ceiling) with Subject Alternative Names for loopback, local host names, and LAN IPs.
//! - [`WebTlsMode::Custom`]: loads an external PEM certificate chain and unencrypted private key (for corporate/internal
//!   CAs, `mkcert`, or Tailscale).

use std::collections::BTreeSet;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use rcgen::{date_time_ymd, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair};
use rustls::ServerConfig;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use serde::{Deserialize, Serialize};

const SELF_SIGNED_CERT_FILE: &str = "self-signed-cert.pem";
const SELF_SIGNED_KEY_FILE: &str = "self-signed-key.pem";
const SELF_SIGNED_META_FILE: &str = "self-signed-meta.json";
/// Reuse cached self-signed certificates until they are 360 days old (generated with a 395-day lifetime).
const SELF_SIGNED_RENEW_AFTER_SECS: u64 = 360 * 86_400;

/// Selected HTTPS/TLS mode for the embedded web server.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum WebTlsMode {
    /// Plain HTTP (no TLS).
    #[default]
    Off,
    /// Auto-generated and cached local self-signed ECDSA P-256 certificate.
    SelfSigned,
    /// External PEM certificate chain and matching private key.
    Custom { cert: PathBuf, key: PathBuf },
}

/// Ready-to-serve TLS configuration and display metadata.
pub(crate) struct LoadedTls {
    pub(crate) config: Arc<ServerConfig>,
    pub(crate) summary: String,
    pub(crate) cert_path: PathBuf,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SelfSignedMeta {
    created_unix: u64,
    sans: Vec<String>,
}

/// Private folder holding auto-generated TLS material (`0700` on Unix).
pub(crate) fn tls_dir() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir()
            .join(format!("camset_editor_test_{}", std::process::id()))
            .join("tls");
    }
    camset_editor::schema::config_dir().join("tls")
}

/// Load or generate TLS state according to `mode`.
pub(crate) fn load_tls(
    mode: &WebTlsMode,
    bound_ip: IpAddr,
    lan_ip: Option<IpAddr>,
    host_names: &[String],
    regenerate_self_signed: bool,
) -> Result<Option<LoadedTls>, String> {
    match mode {
        WebTlsMode::Off => Ok(None),
        WebTlsMode::SelfSigned => {
            load_or_generate_self_signed(bound_ip, lan_ip, host_names, regenerate_self_signed).map(Some)
        }
        WebTlsMode::Custom { cert, key } => load_custom_tls(cert, key).map(Some),
    }
}

/// Build the deduplicated list of SAN entries (loopback, DNS-safe host names, LAN IP, bound IP).
fn build_sans(bound_ip: IpAddr, lan_ip: Option<IpAddr>, host_names: &[String]) -> Vec<String> {
    let mut set = BTreeSet::new();
    set.insert("localhost".to_string());
    set.insert("127.0.0.1".to_string());
    set.insert("::1".to_string());
    for raw in host_names {
        let name = raw.trim().trim_end_matches('.').to_ascii_lowercase();
        if !name.is_empty()
            && !name.starts_with('-')
            && !name.ends_with('-')
            && !name.starts_with('.')
            && !name.ends_with('.')
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        {
            set.insert(name);
        }
    }
    if let Some(ip) = lan_ip.filter(|ip| !ip.is_unspecified()) {
        set.insert(ip.to_string());
    }
    if !bound_ip.is_unspecified() {
        set.insert(bound_ip.to_string());
    }
    set.into_iter().collect()
}

/// Convert Unix epoch days (1970-01-01 = day 0) to proleptic Gregorian `(year, month, day)`.
/// Uses Howard Hinnant's civil-from-days algorithm.
fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = y + i64::from(m <= 2);
    (year as i32, m as u8, d as u8)
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn short_sha256_fp(cert_der: &[u8]) -> String {
    let digest = camset_editor::ftpset::sha256(cert_der);
    digest[..8]
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

fn build_server_config(cert_pem: &[u8], key_pem: &[u8]) -> Result<(Arc<ServerConfig>, String), String> {
    let mut certs = Vec::new();
    for item in CertificateDer::pem_slice_iter(cert_pem) {
        let cert = item.map_err(|e| format!("could not read PEM certificate: {e}"))?;
        certs.push(cert);
    }
    if certs.is_empty() {
        return Err("the certificate file contains no PEM CERTIFICATE block.".into());
    }
    let key = PrivateKeyDer::from_pem_slice(key_pem).map_err(|e| {
        format!("could not read PEM private key (expected an unencrypted PKCS#8, EC, or RSA private key): {e}")
    })?;
    let fp = short_sha256_fp(certs[0].as_ref());
    // `ring` is used instead of `aws-lc-rs` so cross-platform builds need no CMake/NASM toolchain.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut cfg = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("could not configure TLS protocol versions: {e}"))?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|e| format!("the TLS certificate and private key do not match or are invalid: {e}"))?;
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok((Arc::new(cfg), fp))
}

/// Load a cached self-signed ECDSA P-256 certificate or generate a fresh one when missing, stale, missing SANs, or asked.
pub(crate) fn load_or_generate_self_signed(
    bound_ip: IpAddr,
    lan_ip: Option<IpAddr>,
    host_names: &[String],
    regenerate: bool,
) -> Result<LoadedTls, String> {
    let dir = tls_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create TLS folder: {e}"))?;
    let _ = crate::private_dir(&dir);

    let cert_path = dir.join(SELF_SIGNED_CERT_FILE);
    let key_path = dir.join(SELF_SIGNED_KEY_FILE);
    let meta_path = dir.join(SELF_SIGNED_META_FILE);
    let desired_sans = build_sans(bound_ip, lan_ip, host_names);
    let now_secs = unix_now_secs();

    if !regenerate && cert_path.is_file() && key_path.is_file() {
        let meta_ok = std::fs::read_to_string(&meta_path)
            .ok()
            .and_then(|s| serde_json::from_str::<SelfSignedMeta>(&s).ok())
            .is_some_and(|meta| {
                now_secs.saturating_sub(meta.created_unix) < SELF_SIGNED_RENEW_AFTER_SECS
                    && desired_sans.iter().all(|want| meta.sans.iter().any(|have| have == want))
            });
        if meta_ok {
            if let (Ok(cert_bytes), Ok(mut key_bytes)) = (std::fs::read(&cert_path), std::fs::read(&key_path)) {
                let res = build_server_config(&cert_bytes, &key_bytes);
                camset_editor::ftpset::wipe_bytes(&mut key_bytes);
                if let Ok((config, fp)) = res {
                    return Ok(LoadedTls {
                        config,
                        summary: format!("self-signed ECDSA P-256 (SHA-256 {fp})"),
                        cert_path,
                    });
                }
            }
        }
    }

    let today_days = (now_secs / 86_400) as i64;
    let (sy, sm, sd) = civil_from_days(today_days - 1);
    let (ey, em, ed) = civil_from_days(today_days + 395);

    let mut params = CertificateParams::new(desired_sans.clone())
        .map_err(|e| format!("could not prepare self-signed certificate names: {e}"))?;
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, "Camset Editor Local HTTPS");
    dn.push(DnType::OrganizationName, "Camset Editor");
    params.distinguished_name = dn;
    params.is_ca = IsCa::NoCa;
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    params.not_before = date_time_ymd(sy, sm, sd);
    params.not_after = date_time_ymd(ey, em, ed);

    let key_pair = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)
        .map_err(|e| format!("could not generate ECDSA P-256 key pair: {e}"))?;
    let cert = params
        .self_signed(&key_pair)
        .map_err(|e| format!("could not sign self-signed certificate: {e}"))?;
    let cert_pem = cert.pem();
    let mut key_pem = key_pair.serialize_pem();
    let meta = serde_json::to_string_pretty(&SelfSignedMeta {
        created_unix: now_secs,
        sans: desired_sans,
    })
    .map_err(|e| format!("could not serialize TLS metadata: {e}"))?;

    let write_cert = crate::write_private(&cert_path, &cert_pem);
    let write_key = crate::write_private(&key_path, &key_pem);
    let write_meta = crate::write_private(&meta_path, &meta);
    let built = build_server_config(cert_pem.as_bytes(), key_pem.as_bytes());
    camset_editor::ftpset::wipe_string(&mut key_pem);

    write_cert.map_err(|e| format!("could not write self-signed certificate: {e}"))?;
    write_key.map_err(|e| format!("could not write self-signed private key: {e}"))?;
    write_meta.map_err(|e| format!("could not write self-signed metadata: {e}"))?;
    let (config, fp) = built?;

    Ok(LoadedTls {
        config,
        summary: format!("self-signed ECDSA P-256 (SHA-256 {fp})"),
        cert_path,
    })
}

/// Load a user-provided PEM certificate chain and matching unencrypted private key.
pub(crate) fn load_custom_tls(cert_path: &Path, key_path: &Path) -> Result<LoadedTls, String> {
    let cert_bytes = std::fs::read(cert_path)
        .map_err(|e| format!("could not read TLS certificate file ({}): {e}", super::server::file_name_of(&cert_path.to_string_lossy())))?;
    let mut key_bytes = std::fs::read(key_path)
        .map_err(|e| format!("could not read TLS private key file ({}): {e}", super::server::file_name_of(&key_path.to_string_lossy())))?;
    let built = build_server_config(&cert_bytes, &key_bytes);
    camset_editor::ftpset::wipe_bytes(&mut key_bytes);
    let (config, fp) = built?;
    let name = super::server::file_name_of(&cert_path.to_string_lossy());
    Ok(LoadedTls {
        config,
        summary: format!("custom certificate ({name}, SHA-256 {fp})"),
        cert_path: cert_path.to_path_buf(),
    })
}

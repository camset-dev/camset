//! Observational read-only network / Wi-Fi health check for network-connected cameras.
//!
//! Sends a short ICMP ping burst (via `run_helper` / `no_console`) plus a non-destructive TCP connect probe
//! against the Sony PTP/IP control port (15740) and SSH fallback port (22) without transmitting any bytes or
//! touching camera settings or credentials.

use crate::*;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Diagnostic grade of a camera's network link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NetGrade {
    /// Zero packet loss, normal wired/Wi-Fi camera latency (< 400 ms), and remote control port accepted TCP connect.
    Good,
    /// Camera replied with packet loss or severe latency (>= 400 ms), or partial degradation.
    Weak,
    /// Host replied cleanly to ping, but the camera remote control port did not answer.
    ServiceDown,
    /// Neither ping nor the remote control port reached the camera IP.
    Unreachable,
}

impl NetGrade {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Good => "good",
            Self::Weak => "weak",
            Self::ServiceDown => "service_down",
            Self::Unreachable => "unreachable",
        }
    }
}

/// Completed network / Wi-Fi health snapshot for `ip`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NetHealth {
    pub(crate) ip: String,
    pub(crate) grade: NetGrade,
    pub(crate) sent: u32,
    pub(crate) received: u32,
    pub(crate) avg_ms: Option<f32>,
    pub(crate) ptp_open: bool,
    pub(crate) summary: String,
    pub(crate) detail: String,
}

/// Background network check running on a worker thread.
pub(crate) struct NetCheckJob {
    pub(crate) ip: String,
    pub(crate) result: Arc<Mutex<Option<NetHealth>>>,
}

const PING_PROBES: u32 = 3;
const FAST_RTT_MS: f32 = 50.0;
/// Battery-powered Sony camera Wi-Fi routinely exhibits 80–250 ms ICMP RTT due to 802.11 power-save
/// DTIM beacon intervals even with strong signal and 0% loss; only flag latency >= 400 ms as degraded.
const WEAK_RTT_MS: f32 = 400.0;
const PTP_PORT: u16 = 15740;
const SSH_PORT: u16 = 22;

fn fmt_ms(ms: f32) -> String {
    if ms < 1.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

/// Resolve the system `ping` binary by absolute path so Windows never searches CWD first.
pub(crate) fn ping_program() -> PathBuf {
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot")
            .or_else(|| std::env::var_os("WINDIR"))
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        root.join("System32").join("ping.exe")
    }
    #[cfg(not(windows))]
    {
        ["/sbin/ping", "/bin/ping", "/usr/bin/ping"]
            .into_iter()
            .map(PathBuf::from)
            .find(|p| p.is_file())
            .unwrap_or_else(|| PathBuf::from("ping"))
    }
}

/// Extract a millisecond latency token (`=4ms`, `<1ms`, `= 4.2 ms`) from one ICMP reply line.
fn extract_reply_rtt_ms(line: &str) -> Option<f32> {
    let lower = line.to_ascii_lowercase();
    let ms_idx = lower.find("ms")?;
    // Verify token after "ms" is end/space/punctuation, not part of an English word like "icmp"
    if lower[ms_idx + 2..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let prefix = lower[..ms_idx].trim_end();
    let num_rev: String = prefix.chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    if num_rev.is_empty() {
        return None;
    }
    let num_raw: String = num_rev.chars().rev().collect();
    if num_raw.matches(['.', ',']).count() > 1 {
        return None;
    }
    let num_str = num_raw.replace(',', ".");
    let val = num_str.parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0)?;
    let before = prefix[..prefix.len() - num_raw.len()].trim_end();
    if before.ends_with('<') && val <= 1.0 {
        Some(0.5)
    } else if before.ends_with('=') || before.ends_with('<') || before.ends_with(':') || before.is_empty() {
        Some(val)
    } else {
        None
    }
}

/// Parse ping stdout/stderr across macOS/BSD, Linux iputils, and Windows (including non-English MUI) into
/// `(sent, received, avg_ms)`.
pub(crate) fn parse_ping_output(out: &str, sent_default: u32) -> (u32, u32, Option<f32>) {
    let mut sent = None;
    let mut received = None;
    let mut avg_ms = None;
    let mut reply_lines: u32 = 0;
    let mut reply_rtts: Vec<f32> = Vec::new();

    for raw in out.lines() {
        let line = raw.trim();
        let lower = line.to_ascii_lowercase();

        // macOS / BSD / Linux: "3 packets transmitted, 3 packets received, 0.0% packet loss"
        // or "3 packets transmitted, 2 received, 33% packet loss"
        if lower.contains("transmitted") && lower.contains("received") {
            let parts: Vec<&str> = line.split(',').collect();
            if let Some(s) = parts.first().and_then(|p| p.split_whitespace().next()).and_then(|n| n.parse::<u32>().ok()) {
                sent = Some(s);
            }
            if let Some(r) = parts.get(1).and_then(|p| p.split_whitespace().next()).and_then(|n| n.parse::<u32>().ok()) {
                received = Some(r);
            }
        }

        // Windows English: "Packets: Sent = 3, Received = 2, Lost = 1 (33% loss),"
        if lower.contains("sent =") && lower.contains("received =") {
            if let Some(after) = lower.split("sent =").nth(1) {
                if let Some(s) = after.split(|c: char| !c.is_ascii_digit()).find(|w| !w.is_empty()).and_then(|n| n.parse::<u32>().ok()) {
                    sent = Some(s);
                }
            }
            if let Some(after) = lower.split("received =").nth(1) {
                if let Some(r) = after.split(|c: char| !c.is_ascii_digit()).find(|w| !w.is_empty()).and_then(|n| n.parse::<u32>().ok()) {
                    received = Some(r);
                }
            }
        }

        // Locale-independent per-reply lines (every OS & Windows MUI language prints `TTL=<n>` on IPv4 replies).
        if lower.contains("ttl=") {
            reply_lines = reply_lines.saturating_add(1);
            if let Some(rtt) = extract_reply_rtt_ms(line) {
                reply_rtts.push(rtt);
            }
        }

        // macOS / Linux: "round-trip min/avg/max/stddev = 2.1/4.5/8.9/1.2 ms" or "rtt min/avg/max/mdev = ..."
        if (lower.contains("min/avg/max") || lower.contains("round-trip") || lower.starts_with("rtt ")) && line.contains('=') {
            if let Some(rhs) = line.split('=').nth(1) {
                let vals = rhs.split_whitespace().next().unwrap_or("");
                let nums: Vec<&str> = vals.split('/').collect();
                if let Some(avg) = nums.get(1).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite() && *v >= 0.0) {
                    avg_ms = Some(avg);
                }
            }
        }

        // Windows English: "Minimum = 2ms, Maximum = 9ms, Average = 4ms"
        if lower.contains("average =") {
            if let Some(after) = lower.split("average =").nth(1) {
                let digits: String = after.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                if let Ok(avg) = digits.parse::<f32>() {
                    if avg.is_finite() && avg >= 0.0 {
                        avg_ms = Some(avg);
                    }
                }
            }
        }
    }

    let final_sent = sent.unwrap_or(sent_default);
    let final_received = received.unwrap_or_else(|| reply_lines.min(final_sent));
    let final_avg = avg_ms.or_else(|| {
        (!reply_rtts.is_empty()).then(|| reply_rtts.iter().sum::<f32>() / reply_rtts.len() as f32)
    });
    (final_sent, final_received, final_avg)
}

/// Convert raw ping & TCP reachability metrics into a plain-word diagnostic `NetHealth`.
pub(crate) fn grade_net_health(ip: &str, sent: u32, received: u32, avg_ms: Option<f32>, ptp_open: bool) -> NetHealth {
    let sent = sent.max(1);
    let lost = sent.saturating_sub(received);
    let high_lat = avg_ms.is_some_and(|ms| ms >= WEAK_RTT_MS);
    let weak_ping = received > 0 && (lost > 0 || high_lat);
    let stats = match (lost > 0, avg_ms) {
        (true, Some(ms)) => format!("{lost}/{sent} lost, {}", fmt_ms(ms)),
        (true, None) => format!("{lost}/{sent} lost"),
        (false, Some(ms)) => fmt_ms(ms),
        (false, None) => format!("{received}/{sent} replies"),
    };

    let weak_why = match (lost > 0, high_lat) {
        (true, true) => "packet loss and high latency",
        (true, false) => "packet loss",
        (false, true) => "high latency",
        (false, false) => "degraded link",
    };

    let (grade, summary, detail) = if received == 0 && !ptp_open {
        (
            NetGrade::Unreachable,
            format!("✖ IP unreachable ({sent}/{sent} ping packets lost)"),
            format!("Could not reach {ip} over Wi-Fi/LAN. Check Wi-Fi signal/range, wake the camera, make sure both are on the same network, and verify the IP address."),
        )
    } else if received > 0 && !ptp_open {
        if weak_ping {
            (
                NetGrade::Weak,
                format!("▲ Weak Wi-Fi ({stats}, {weak_why}) — camera remote service not answering"),
                "Signal or latency is degraded and the camera's remote control port did not answer. Move closer to the router/camera, turn network remote control on, and leave it on the shooting screen.".to_string(),
            )
        } else {
            (
                NetGrade::ServiceDown,
                format!("▲ IP reachable ({stats}), but camera remote service is not answering"),
                "The camera is on Wi-Fi/LAN, but its remote control port refused or timed out. Turn network remote control on, leave the camera on the shooting screen, and verify Local Network permission.".to_string(),
            )
        }
    } else if weak_ping {
        (
            NetGrade::Weak,
            format!("▲ Weak Wi-Fi ({stats}) — camera reachable, {weak_why}"),
            format!("The camera remote service answered, but {weak_why} may slow reads/writes or drop the connection. Move closer to the router or camera."),
        )
    } else if received > 0 {
        let lat = avg_ms.map(fmt_ms).unwrap_or_else(|| format!("{received}/{sent} replies"));
        let link_word = if avg_ms.is_some_and(|ms| ms >= FAST_RTT_MS) { "Wi-Fi ready" } else { "Strong link" };
        (
            NetGrade::Good,
            format!("● {link_word} ({lat}) — camera remote service ready"),
            "Zero packet loss and the camera remote control port answered.".to_string(),
        )
    } else {
        (
            NetGrade::Good,
            "● Camera remote service ready (TCP reachable)".to_string(),
            "ICMP ping packets did not return, but the camera remote control port answered directly.".to_string(),
        )
    };

    NetHealth {
        ip: ip.to_string(),
        grade,
        sent,
        received,
        avg_ms,
        ptp_open,
        summary,
        detail,
    }
}

/// Probe `ip` read-only using system `ping` (3 packets) + non-destructive TCP connect to ports 15740 and 22.
pub(crate) fn probe_net_health(ip_raw: &str) -> NetHealth {
    let ip = ip_raw.trim();
    let Ok(addr) = ip.parse::<IpAddr>() else {
        return NetHealth {
            ip: ip.to_string(),
            grade: NetGrade::Unreachable,
            sent: 0,
            received: 0,
            avg_ms: None,
            ptp_open: false,
            summary: "✖ Invalid IP address".into(),
            detail: "Enter a valid camera IPv4 or IPv6 address (for example 192.168.1.50).".into(),
        };
    };

    let mut cmd = std::process::Command::new(ping_program());
    #[cfg(windows)]
    cmd.args(["-n", "3", "-w", "1000", ip]);
    #[cfg(target_os = "macos")]
    cmd.args(["-c", "3", "-W", "1000", ip]).env("LC_ALL", "C").env("LANG", "C");
    #[cfg(all(unix, not(target_os = "macos")))]
    cmd.args(["-c", "3", "-W", "1", ip]).env("LC_ALL", "C").env("LANG", "C");

    let (sent, received, avg_ms) = match run_helper(&mut cmd, Duration::from_secs(6)) {
        Ok((_, text)) => parse_ping_output(&text, PING_PROBES),
        Err(_) => (PING_PROBES, 0, None),
    };

    let try_port = |port: u16, timeout_ms: u64| -> bool {
        let sa = SocketAddr::new(addr, port);
        if let Ok(stream) = TcpStream::connect_timeout(&sa, Duration::from_millis(timeout_ms)) {
            drop(stream);
            true
        } else {
            false
        }
    };
    let ptp_open = try_port(PTP_PORT, 1500) || try_port(SSH_PORT, 1000);

    grade_net_health(ip, sent, received, avg_ms, ptp_open)
}

impl App {
    /// Start a background observational network / Wi-Fi health check for `ip`.
    pub(crate) fn start_net_check(&mut self, ip: impl Into<String>) {
        if self.link_ui.net_check.is_some() {
            return;
        }
        let ip = ip.into().trim().to_string();
        if ip.is_empty() {
            return;
        }
        let result = Arc::new(Mutex::new(None));
        let into = result.clone();
        let wake_ctx = self.egui_ctx.clone();
        self.link_ui.net_check = Some(NetCheckJob { ip: ip.clone(), result });
        if let Some(ctx) = &self.egui_ctx {
            ctx.request_repaint();
        }
        if std::thread::Builder::new()
            .name("camset-net-check".into())
            .spawn(move || {
                let health = probe_net_health(&ip);
                if let Ok(mut slot) = into.lock() {
                    *slot = Some(health);
                }
                if let Some(ctx) = wake_ctx {
                    ctx.request_repaint();
                }
            })
            .is_err()
        {
            self.link_ui.net_check = None;
        }
    }

    /// Collect completed background network check if ready.
    pub(crate) fn poll_net_check(&mut self) {
        let Some(job) = &self.link_ui.net_check else { return };
        let done = job.result.lock().ok().and_then(|mut g| g.take());
        let Some(mut health) = done else { return };
        self.link_ui.net_check = None;
        if let Some(diag) = self.schema.camera.ui.as_ref().and_then(|u| u.diagnostics.as_ref()) {
            if health.grade == NetGrade::ServiceDown {
                if let Some(d) = diag.net_service_down_detail.as_deref() {
                    health.detail = d.to_string();
                }
            } else if health.grade == NetGrade::Weak && health.summary.contains("not answering") {
                if let Some(d) = diag.net_service_weak_detail.as_deref() {
                    health.detail = d.to_string();
                }
            }
        }
        // Keep only if it still matches the configured camera IP.
        if health.ip == self.prefs.camera_ip.trim() {
            self.link_ui.net_health = Some(health);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_macos_linux_and_windows_ping_outputs() {
        let mac = "\
PING 192.168.1.50 (192.168.1.50): 56 data bytes
64 bytes from 192.168.1.50: icmp_seq=0 ttl=64 time=4.123 ms
--- 192.168.1.50 ping statistics ---
3 packets transmitted, 3 packets received, 0.0% packet loss
round-trip min/avg/max/stddev = 2.100/4.250/6.800/1.900 ms
";
        assert_eq!(parse_ping_output(mac, 3), (3, 3, Some(4.25)));

        let linux = "\
--- 192.168.1.50 ping statistics ---
3 packets transmitted, 2 received, 33.3333% packet loss, time 2003ms
rtt min/avg/max/mdev = 110.200/142.500/178.900/24.100 ms
";
        assert_eq!(parse_ping_output(linux, 3), (3, 2, Some(142.5)));

        let win = "\
Ping statistics for 192.168.1.50:
    Packets: Sent = 3, Received = 2, Lost = 1 (33% loss),
Approximate round trip times in milli-seconds:
    Minimum = 2ms, Maximum = 19ms, Average = 8ms
";
        assert_eq!(parse_ping_output(win, 3), (3, 2, Some(8.0)));

        let lost = "\
3 packets transmitted, 0 packets received, 100.0% packet loss
";
        assert_eq!(parse_ping_output(lost, 3), (3, 0, None));
    }

    #[test]
    fn grades_network_health_states() {
        let good = grade_net_health("192.168.1.50", 3, 3, Some(5.4), true);
        assert_eq!(good.grade, NetGrade::Good);
        assert!(good.summary.contains("Strong link") && good.summary.contains("5 ms"));

        // Normal battery-powered camera Wi-Fi latency (e.g. 110 ms, 0/3 lost, PTP open) is Good, not Weak.
        let normal_wifi = grade_net_health("192.168.1.50", 3, 3, Some(110.0), true);
        assert_eq!(normal_wifi.grade, NetGrade::Good);
        assert!(normal_wifi.summary.contains("Wi-Fi ready (110 ms)"), "got: {}", normal_wifi.summary);
        assert!(!normal_wifi.summary.contains("latency") && !normal_wifi.summary.contains("loss"));

        // Packet loss without high latency specifically says "packet loss", not "latency".
        let weak_loss = grade_net_health("192.168.1.50", 3, 2, Some(12.0), true);
        assert_eq!(weak_loss.grade, NetGrade::Weak);
        assert!(weak_loss.summary.contains("Weak Wi-Fi") && weak_loss.summary.contains("1/3 lost") && weak_loss.summary.contains("packet loss"));
        assert!(!weak_loss.summary.contains("high latency"));

        // High latency (>= 400 ms) without packet loss specifically says "high latency", not "loss".
        let weak_lat_open = grade_net_health("192.168.1.50", 3, 3, Some(450.0), true);
        assert_eq!(weak_lat_open.grade, NetGrade::Weak);
        assert!(weak_lat_open.summary.contains("450 ms") && weak_lat_open.summary.contains("high latency"));
        assert!(!weak_lat_open.summary.contains("loss"));

        let weak_rtt = grade_net_health("192.168.1.50", 3, 3, Some(465.0), false);
        assert_eq!(weak_rtt.grade, NetGrade::Weak);
        assert!(weak_rtt.summary.contains("Weak Wi-Fi") && weak_rtt.summary.contains("465 ms"));

        let down = grade_net_health("192.168.1.50", 3, 3, Some(4.0), false);
        assert_eq!(down.grade, NetGrade::ServiceDown);
        assert!(down.summary.contains("IP reachable") && down.summary.contains("not answering"));

        let unreach = grade_net_health("192.168.1.50", 3, 0, None, false);
        assert_eq!(unreach.grade, NetGrade::Unreachable);
        assert!(unreach.summary.contains("IP unreachable") && unreach.summary.contains("3/3"));

        let tcp_only = grade_net_health("192.168.1.50", 0, 0, None, true);
        assert_eq!(tcp_only.grade, NetGrade::Good);
        assert_eq!(tcp_only.sent, 1);
        assert!(tcp_only.summary.contains("TCP reachable"));

        let sub_ms = grade_net_health("192.168.1.50", 3, 3, Some(0.4), true);
        assert_eq!(sub_ms.grade, NetGrade::Good);
        assert!(sub_ms.summary.contains("0.4 ms"));

        let no_rtt = grade_net_health("192.168.1.50", 3, 3, None, true);
        assert_eq!(no_rtt.grade, NetGrade::Good);
        assert!(no_rtt.summary.contains("3/3 replies"));

        assert_eq!(NetGrade::Good.as_str(), "good");
        assert_eq!(NetGrade::Weak.as_str(), "weak");
        assert_eq!(NetGrade::ServiceDown.as_str(), "service_down");
        assert_eq!(NetGrade::Unreachable.as_str(), "unreachable");
    }

    #[test]
    fn invalid_ip_fails_fast_and_poll_discards_stale_ip_result() {
        let bad = probe_net_health("not-an-ip");
        assert_eq!(bad.grade, NetGrade::Unreachable);
        assert!(bad.summary.contains("Invalid IP address"));

        let mut app = App::new(vec![], Prefs::default());
        app.prefs.camera_ip = "192.0.2.10".into();
        let res = Arc::new(Mutex::new(Some(grade_net_health("192.0.2.10", 3, 3, Some(2.0), true))));
        app.link_ui.net_check = Some(NetCheckJob { ip: "192.0.2.10".into(), result: res });
        app.poll_net_check();
        assert!(app.link_ui.net_check.is_none());
        assert_eq!(app.link_ui.net_health.as_ref().map(|h| h.ip.as_str()), Some("192.0.2.10"));

        // Stale reply for an older IP must be discarded if prefs.camera_ip moved on.
        app.link_ui.net_health = None;
        app.prefs.camera_ip = "192.0.2.20".into();
        let stale = Arc::new(Mutex::new(Some(grade_net_health("192.0.2.10", 3, 0, None, false))));
        app.link_ui.net_check = Some(NetCheckJob { ip: "192.0.2.10".into(), result: stale });
        app.poll_net_check();
        assert!(app.link_ui.net_check.is_none());
        assert!(app.link_ui.net_health.is_none());
    }

    #[test]
    fn parses_localized_ttl_ms_outputs_and_guards_duplicate_check() {
        let german_win = "\
Ping wird ausgeführt für 192.168.1.50 mit 32 Bytes Daten:
Antwort von 192.168.1.50: Bytes=32 Zeit=4,5ms TTL=64
Antwort von 192.168.1.50: Bytes=32 Zeit<1ms TTL=64
";
        let (sent_de, rec_de, avg_de) = parse_ping_output(german_win, 3);
        assert_eq!((sent_de, rec_de), (3, 2));
        assert!((avg_de.unwrap() - 2.5).abs() < 0.01, "avg_de={avg_de:?}");

        let japanese_win = "\
192.168.1.50 に ping を送信しています 32 バイトのデータ:
192.168.1.50 からの応答: バイト数 =32 時間 =3ms TTL=64
192.168.1.50 からの応答: バイト数 =32 時間 =5ms TTL=64
192.168.1.50 からの応答: バイト数 =32 時間 =4ms TTL=64
";
        assert_eq!(parse_ping_output(japanese_win, 3), (3, 3, Some(4.0)));

        let mut app = App::new(vec![], Prefs::default());
        let sentinel = Arc::new(Mutex::new(Some(grade_net_health("192.0.2.99", 3, 3, Some(1.0), true))));
        app.link_ui.net_check = Some(NetCheckJob { ip: "192.0.2.99".into(), result: sentinel.clone() });
        app.start_net_check("192.0.2.10");
        assert!(Arc::ptr_eq(&app.link_ui.net_check.as_ref().unwrap().result, &sentinel), "existing check must remain single-flight");
    }
}

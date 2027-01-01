//! The web page: a small HTTP server inside the editor, off until turned on in Settings, so a
//! browser on another computer, a tablet or a phone can use this editor: read the camera, change
//! settings, send them, download or open a file. It is meant for a camera far from where you sit,
//! on the network with the computer that runs the editor. The page holds nothing of its own: the
//! editor answers every request from its open file, so the window and the page show the same file
//! and the same edits.
//!
//! Every request except the page itself needs the access code shown in Settings, a new one each time
//! the page is turned on and kept in memory only. The page sends it once, to `login`, for a session
//! token it sends in a header with each request after (never in the address); a session ends after
//! 12 hours without a request, at `logout`, and when the page is turned off. A request with the code
//! itself in its header is taken too. Wrong codes are counted per client address. The server answers
//! only requests sent to its own address or this computer's name (`Host`), and refuses one a page of
//! another site sent (`Origin`), so a site in a browser on the network cannot use it. It is plain
//! HTTP: across the internet, go through a VPN or an SSH tunnel rather than opening the port on a
//! router.
//!
//! The protocol, for editor/web/app.js: `POST /api/login` with the code in `X-Camset-Code` answers
//! `{"session": <token>, "idle_hours": 12}` (401 for a wrong code, 429 while that address has sent
//! too many); every other `POST /api/<name>` carries `X-Camset-Session: <token>`, and an ended one
//! answers 401 with `"session": "ended"`; `POST /api/logout` ends the session it carries. When the
//! page is turned off or the editor quits, waiting requests answer 503 with `"closed": true`.

use super::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

mod camera_prefs;
mod compare;
mod dispatch;
mod ftp;
mod memories;
mod menu;
mod server;
#[cfg(test)]
pub(crate) mod tests;
mod tls;

pub(super) use server::{WebBind, WebServer};
pub(super) use tls::WebTlsMode;
use server::*;

/// The preferences the page may change once authenticated. Visual theme/font/zoom/density stay per-browser in the web
/// UI (`theme`, `light`, `font`, `zoom`, `density`). `web_allow_ftp` still enforces A2 (HTTPS, loopback, or existing
/// `--web-allow-ftp` opt-in).
const WEB_EDITABLE_PREFS: [&str; 26] = [
    "show_record_ids",
    "show_proof",
    "show_raw",
    "flat_list",
    "show_no_record",
    "matrix_only_diff",
    "all_memory_cols",
    "search_all_tabs",
    "expert_all_memories",
    "expert_hidden_settings",
    "expert_record_pages",
    "expert_quiet_link",
    "expert_skip_pre_write_read",
    "expert_skip_post_write_verify",
    "write_safety_seen",
    "expert",
    "expert_mode_copies",
    "expert_tech_details",
    "expert_unlock_edits",
    "allow_unobserved",
    "allow_raw_edits",
    "backup_on_save",
    "reopen_last",
    "web_at_start",
    "web_allow_ftp",
    "fold_arrow_mode",
];

/// Web server lifecycle action deferred slightly so `/api/web_server` finishes sending its reply first.
#[derive(Clone, Debug)]
pub(super) enum PendingWebAction {
    Restart,
    RegenerateSelfSigned,
    RotateCode(String),
}
/// Files sent up from the page kept in the editor's camera/web folder (the latest; one open now is never removed).
const WEB_UPLOADS_KEPT: usize = 20;
/// Search results shown at most.
const MAX_HITS: usize = 300;
/// A colour as CSS writes it, #rrggbb.
fn css_color(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// The status line as the web page is turned on, followed by its address; the page's own status line says it so.
const WEB_ON: &str = "Web page on at";
const WEB_ON_FOR_PAGE: &str = "Web page on (its address is shown in the desktop app's Settings)";

/// What the page says when a camera action needs a saved login or a fresh host-key trust.
const WEB_LOGIN_IN_DESKTOP: &str = "Save the camera's user name and password in Connect to the camera > Network address and camera login (over HTTPS, loopback, or when --web-allow-ftp is on; otherwise in the desktop app).";
const WEB_FORGET_IN_DESKTOP: &str = "Forget the camera in Connect to the camera > Known cameras to remove its saved login and trust so the next connection trusts it again.";

impl App {
    /// Resolve configured desktop preferences into a [`WebTlsMode`].
    pub(super) fn prefs_tls_mode(&self) -> Result<WebTlsMode, String> {
        if !self.prefs.web_tls {
            return Ok(WebTlsMode::Off);
        }
        if !self.prefs.web_tls_custom {
            return Ok(WebTlsMode::SelfSigned);
        }
        let cert = self.prefs.web_tls_cert.as_deref().unwrap_or("").trim();
        let key = self.prefs.web_tls_key.as_deref().unwrap_or("").trim();
        if cert.is_empty() || key.is_empty() {
            return Err("choose both a PEM certificate file and a private key file (or switch to Automatic self-signed certificate).".into());
        }
        Ok(WebTlsMode::Custom {
            cert: PathBuf::from(cert),
            key: PathBuf::from(key),
        })
    }

    /// Turn the web page on or off. Each time it is turned on it gets a new access code, kept in memory only, so every
    /// browser that had the old one, and every session, is out. It opens to the network (on this computer's address
    /// there) only when the person turns it on (`by_hand`) with "from the network" chosen; turned on as the editor
    /// starts from preferences, it is for this computer only.
    pub(super) fn web_switch(&mut self, on: bool, by_hand: bool, ctx: &egui::Context) {
        self.web_switch_full(on, by_hand, None, None, None, false, false, None, ctx);
    }

    /// Turn the web page on or off with optional explicit bind address / port / TLS / code overrides.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn web_switch_full(
        &mut self,
        on: bool,
        by_hand: bool,
        bind_override: Option<WebBind>,
        port_override: Option<u16>,
        tls_override: Option<WebTlsMode>,
        regenerate_self_signed: bool,
        print_cli: bool,
        code_override: Option<&str>,
        ctx: &egui::Context,
    ) {
        if !on {
            if let Some(cli) = &mut self.web_cli {
                cli.transport_active = false;
                cli.print_link = false;
            }
            if self.web.take().is_some() {
                self.status = "Web page off".into();
            }
            return;
        }
        if self.web.is_some() {
            return;
        }
        let bind = bind_override.unwrap_or(if by_hand && !self.prefs.web_local_only {
            WebBind::Lan
        } else {
            WebBind::Local
        });
        let port = port_override.unwrap_or_else(|| self.prefs.web_port.unwrap_or(DEFAULT_PORT));
        let tls_mode = match tls_override {
            Some(m) => m,
            None => match self.prefs_tls_mode() {
                Ok(m) => m,
                Err(why) => {
                    self.web_error = format!("The web page could not start: {why}");
                    if print_cli {
                        eprintln!("Camset Editor: {}", self.web_error);
                    }
                    self.status = self.web_error.clone();
                    return;
                }
            },
        };
        let code = code_override.map(str::to_owned).unwrap_or_else(new_code);
        match WebServer::start_with_options(port, bind, tls_mode, regenerate_self_signed, &code, ctx.clone()) {
            Ok(w) => {
                // test hook, for tests and screenshots only: CAMSET_WEB_CODE_FILE=path writes each new access code to
                // that file (readable by this user only), so a script can sign in to the page; otherwise the code is
                // kept nowhere but in memory and shown only in Settings or printed on explicit CLI --web
                if let Some(p) = std::env::var_os("CAMSET_WEB_CODE_FILE") {
                    let _ = write_private(Path::new(&p), &code);
                }
                if print_cli {
                    use std::io::Write;
                    println!("Camset Editor web page listening on {}", w.bind_addr);
                    if let Some(local) = &w.local_url {
                        println!("  Network link: {}/#code={}", w.url, w.code);
                        println!("  Local link:   {local}/#code={}", w.code);
                    } else {
                        println!("  Link:         {}/#code={}", w.url, w.code);
                    }
                    println!("  Access code:  {}", w.code);
                    if let Some(summary) = &w.tls_summary {
                        println!("  HTTPS:        {summary}");
                        if let Some(cp) = &w.tls_cert_path {
                            println!("  Certificate:  {}", cp.display());
                        }
                    }
                    if w.everyone {
                        if w.tls {
                            eprintln!("  Note: listening over HTTPS (TLS) on the local network; FTP settings and write-only camera login updates are encrypted on the wire.");
                        } else if self.prefs.web_allow_ftp || self.web_cli.as_ref().is_some_and(|c| c.allow_ftp) {
                            eprintln!("  Note: listening over plain HTTP on the local network with FTP settings and write-only camera login updates allowed (--web-allow-ftp).");
                        } else {
                            eprintln!("  Note: listening over plain HTTP on the local network; encrypted FTP settings and camera login updates stay disabled off localhost without HTTPS or --web-allow-ftp.");
                        }
                    }
                    let _ = std::io::stdout().flush();
                }
                self.status = format!("{WEB_ON} {}", w.url);
                self.web = Some(w);
                self.web_error.clear();
            }
            Err(e) => {
                let details = e.system_words().map(|w| details(self.expert_tech_details(), w)).unwrap_or_default();
                self.web_error = format!("The web page could not start: {}{details}", e.words());
                if print_cli {
                    eprintln!("Camset Editor: {}", self.web_error);
                }
                self.status = self.web_error.clone();
            }
        }
    }

    /// Answer the requests that came in since the last frame. Called every frame.
    pub(super) fn web_poll(&mut self, ctx: &egui::Context) {
        if self.web_start_pending {
            self.web_start_pending = false;
            if let Some(cli) = self.web_cli.as_mut().filter(|c| c.transport_active) {
                let (bind, port, tls, print_link) = (cli.bind, cli.port, cli.tls.clone(), cli.print_link);
                cli.print_link = false;
                self.web_switch_full(true, true, Some(bind), port, tls, false, print_link, None, ctx);
            } else {
                self.web_switch(true, false, ctx);
            }
        }
        let Some(w) = &self.web else {
            self.poll_pending_web_action(ctx);
            return;
        };
        let requests: Vec<WebRequest> = w.requests.try_iter().collect();
        for r in requests {
            if r.is_stale() {
                continue;
            }
            let reply = self.web_answer(&r);
            if let Some(w) = &mut self.web {
                w.last = Some((r.peer.clone(), local_stamp()));
            }
            let _ = r.reply.send(reply);
        }
        self.poll_pending_web_action(ctx);
    }

    /// Run a deferred web server restart / TLS regeneration / code rotation once its reply has had time to flush.
    pub(super) fn poll_pending_web_action(&mut self, ctx: &egui::Context) {
        let Some((due, _)) = &self.pending_web_action else { return };
        if Instant::now() < *due {
            ctx.request_repaint_after(due.saturating_duration_since(Instant::now()));
            return;
        }
        let (_, action) = self.pending_web_action.take().expect("checked");
        let Some(prev) = self.web.take() else { return };
        let prev_bind_ip = prev.bind_addr.ip();
        let prev_bind = WebBind::Addr(prev_bind_ip);
        let prev_port = prev.bind_addr.port();
        let prev_tls = prev.tls_mode.clone();
        let prev_code = prev.code.clone();
        let print_cli = self.web_cli.is_some();
        drop(prev);

        match action {
            PendingWebAction::RotateCode(fresh) => {
                self.web_switch_full(true, true, Some(prev_bind), Some(prev_port), Some(prev_tls.clone()), false, print_cli, Some(&fresh), ctx);
                if self.web.is_none() {
                    let err = self.web_error.clone();
                    self.web_switch_full(true, true, Some(prev_bind), Some(prev_port), Some(prev_tls), false, false, Some(&prev_code), ctx);
                    self.web_error = err;
                }
            }
            PendingWebAction::Restart | PendingWebAction::RegenerateSelfSigned => {
                let regen = matches!(action, PendingWebAction::RegenerateSelfSigned);
                if let Some(cli) = &mut self.web_cli {
                    cli.transport_active = false;
                }
                let want_bind = if self.prefs.web_local_only {
                    WebBind::Local
                } else if prev_bind_ip.is_unspecified() {
                    WebBind::Addr(prev_bind_ip)
                } else {
                    WebBind::Lan
                };
                let want_port = self.prefs.web_port.unwrap_or(DEFAULT_PORT);
                let want_tls = if regen { Some(WebTlsMode::SelfSigned) } else { None };
                self.web_switch_full(true, true, Some(want_bind), Some(want_port), want_tls, regen, print_cli, Some(&prev_code), ctx);
                if self.web.is_none() {
                    let err = self.web_error.clone();
                    self.web_switch_full(true, true, Some(prev_bind), Some(prev_port), Some(prev_tls), false, false, Some(&prev_code), ctx);
                    self.status = format!("Web page restart failed (previous listener restored): {err}");
                    self.web_error = err;
                }
            }
        }
    }

    /// The Web page section of Settings; true when a preference changed.
    pub(super) fn web_settings(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        ui.label(RichText::new("Use this editor from a browser on another computer, a tablet or a phone: read the camera, change settings and send them. For a camera far away on a network, run the editor on a computer on that network and open the page from wherever you are. The page works on the file open here, so edits show in both.").small().color(tone::weak(ui.visuals())));
        let mut on = self.web.is_some();
        let mut switch = None;
        let mut rotate_code = false;
        let mut restart_from_prefs = false;
        let mut regenerate_self_signed = false;
        let mut transport_edited = false;
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut on, "Web page on").changed() {
                switch = Some(on);
            }
            ui.label("Port:");
            let mut port = self.prefs.web_port.unwrap_or(DEFAULT_PORT);
            if crate::named(ui.add(egui::DragValue::new(&mut port).range(1024..=65535)), "Web page port").changed() {
                self.prefs.web_port = Some(port).filter(|p| *p != DEFAULT_PORT);
                transport_edited = true;
                changed = true;
            }
            if ui.radio(!self.prefs.web_local_only, "from the network").on_hover_text("Other computers and phones that can reach this one may open the page").clicked() {
                self.prefs.web_local_only = false;
                transport_edited = true;
                changed = true;
            }
            if ui.radio(self.prefs.web_local_only, "this computer only").on_hover_text("Only a browser on this computer, or one coming through an SSH tunnel to it").clicked() {
                self.prefs.web_local_only = true;
                transport_edited = true;
                changed = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut self.prefs.web_tls, "Use HTTPS (TLS)")
                .on_hover_text("Encrypt browser traffic with TLS. Automatically allows encrypted FTP settings over HTTPS; click Restart web page to apply changes while running.")
                .changed()
            {
                transport_edited = true;
                changed = true;
            }
            if self.prefs.web_tls {
                if ui.radio(!self.prefs.web_tls_custom, "Automatic self-signed certificate")
                    .on_hover_text("Generate and reuse a local ECDSA P-256 certificate covering localhost, this computer's name, and its LAN IP")
                    .clicked()
                {
                    self.prefs.web_tls_custom = false;
                    transport_edited = true;
                    changed = true;
                }
                if ui.radio(self.prefs.web_tls_custom, "Custom certificate & key (PEM)")
                    .on_hover_text("Load a PEM certificate chain and matching unencrypted private key (for corporate CAs, mkcert, or Tailscale)")
                    .clicked()
                {
                    self.prefs.web_tls_custom = true;
                    transport_edited = true;
                    changed = true;
                }
            }
        });
        if self.prefs.web_tls {
            if self.prefs.web_tls_custom {
                let mut cert_str = self.prefs.web_tls_cert.clone().unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label("Certificate:");
                    let r = crate::named(
                        ui.add(egui::TextEdit::singleline(&mut cert_str).hint_text("Path to fullchain.pem / cert.crt").desired_width(340.0)),
                        "TLS certificate path",
                    );
                    if r.changed() {
                        let t = cert_str.trim();
                        self.prefs.web_tls_cert = (!t.is_empty()).then(|| t.to_string());
                        transport_edited = true;
                        changed = true;
                    }
                    if ui.button("Choose…").clicked() {
                        self.ask_titled(ui.ctx(), DialogKind::WebTlsCert, None, Some("Choose TLS certificate (PEM)".into()));
                    }
                    if self.prefs.web_tls_cert.is_some() && ui.button("Clear").clicked() {
                        self.prefs.web_tls_cert = None;
                        transport_edited = true;
                        changed = true;
                    }
                });
                let mut key_str = self.prefs.web_tls_key.clone().unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label("Private key:");
                    let r = crate::named(
                        ui.add(egui::TextEdit::singleline(&mut key_str).hint_text("Path to privkey.pem / cert.key").desired_width(340.0)),
                        "TLS private key path",
                    );
                    if r.changed() {
                        let t = key_str.trim();
                        self.prefs.web_tls_key = (!t.is_empty()).then(|| t.to_string());
                        transport_edited = true;
                        changed = true;
                    }
                    if ui.button("Choose…").clicked() {
                        self.ask_titled(ui.ctx(), DialogKind::WebTlsKey, None, Some("Choose TLS private key (PEM)".into()));
                    }
                    if self.prefs.web_tls_key.is_some() && ui.button("Clear").clicked() {
                        self.prefs.web_tls_key = None;
                        transport_edited = true;
                        changed = true;
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Generates and reuses a local ECDSA P-256 certificate for this computer's name and LAN address.").small().color(tone::weak(ui.visuals())));
                    if ui.button("Regenerate self-signed certificate")
                        .on_hover_text("Create a fresh self-signed certificate and private key (for example after changing host name or LAN IP)")
                        .clicked()
                    {
                        regenerate_self_signed = true;
                    }
                });
            }
        }
        if transport_edited
            && let Some(cli) = &mut self.web_cli
        {
            cli.transport_active = false;
        }
        let cli_transport = self.web_cli.as_ref().filter(|c| c.transport_active);
        let running_tls = self.web.as_ref().map(|w| w.tls);
        let needs_restart = self.web.as_ref().is_some_and(|w| {
            if let Some(cli) = cli_transport {
                let want_port = match cli.port {
                    Some(0) => w.bind_addr.port(),
                    Some(p) => p,
                    None => self.prefs.web_port.unwrap_or(DEFAULT_PORT),
                };
                let want_everyone = match cli.bind {
                    WebBind::Local => false,
                    WebBind::Lan => true,
                    WebBind::Addr(ip) => !ip.is_loopback(),
                };
                let tls_diff = match &cli.tls {
                    Some(m) => *m != w.tls_mode,
                    None => self.prefs_tls_mode().map_or(true, |m| m != w.tls_mode),
                };
                want_port != w.bind_addr.port() || want_everyone != w.everyone || tls_diff
            } else {
                let want_port = self.prefs.web_port.unwrap_or(DEFAULT_PORT);
                let want_everyone = !self.prefs.web_local_only;
                let tls_diff = match self.prefs_tls_mode() {
                    Ok(m) => m != w.tls_mode,
                    Err(_) => true,
                };
                want_port != w.bind_addr.port() || want_everyone != w.everyone || tls_diff
            }
        });
        if let Some((url, local_url, bind_addr, code, last, everyone, tls_summary, tls_cert_path)) = self.web.as_ref().map(|w| {
            (
                w.url.clone(),
                w.local_url.clone(),
                w.bind_addr,
                w.code.clone(),
                w.last.clone(),
                w.everyone,
                w.tls_summary.clone(),
                w.tls_cert_path.clone(),
            )
        }) {
            let link = format!("{url}/#code={code}");
            ui.horizontal(|ui| {
                ui.label("Open");
                ui.label(RichText::new(&url).monospace().strong());
                ui.label("and enter the access code");
                ui.label(RichText::new(&code).monospace().strong());
            });
            if let Some(sum) = tls_summary {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("HTTPS: {sum}")).small().color(tone::ok(ui.visuals())));
                    if let Some(cp) = tls_cert_path
                        && ui.button("Show certificate file")
                            .on_hover_text(format!("Reveal {} in your file manager", cp.display()))
                            .clicked()
                    {
                        open_in_file_manager(&cp);
                    }
                });
            }
            if bind_addr.ip().is_unspecified() {
                ui.label(RichText::new(format!("Listening on all interfaces ({bind_addr}){}.", local_url.as_ref().map_or_else(String::new, |l| format!(" · local link: {l}")))).small().color(tone::weak(ui.visuals())));
            }
            if cli_transport.is_none() && !everyone && !self.prefs.web_local_only {
                ui.label(RichText::new("Turned on as the editor started, so for this computer only. Click Restart web page to open it to the network.").small());
            }
            if needs_restart {
                ui.label(RichText::new("⚠ Web page settings changed — click ↻ Restart web page to apply.").small().color(tone::caution(ui.visuals())));
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy link with the code").on_hover_text("The code goes after # in the link, which the browser does not send over the network; the page then removes it from the address").clicked() {
                    ui.ctx().copy_text(link);
                    self.status = "Web page link copied".into();
                }
                if ui.button("New code").on_hover_text("Every browser that has the old code, or is logged in with it, must enter the new one").clicked() {
                    rotate_code = true;
                }
                let restart_label = if needs_restart {
                    RichText::new("↻ Restart web page").strong().color(tone::caution(ui.visuals()))
                } else {
                    RichText::new("↻ Restart web page")
                };
                if ui.button(restart_label)
                    .on_hover_text("Restart the web server with the current port, network, and HTTPS settings (issues a new access code)")
                    .clicked()
                {
                    restart_from_prefs = true;
                }
            });
            ui.label(RichText::new("A new code is made each time the page is turned on; it is not kept anywhere. A browser that entered it stays logged in until 12 hours pass without its use, or the page is turned off.").small().color(tone::weak(ui.visuals())));
            match &last {
                Some((peer, at)) => ui.label(RichText::new(format!("Last used from {peer} at {}", when_words(at))).small()),
                None => ui.label(RichText::new("Not used yet").small().color(tone::weak(ui.visuals()))),
            };
        }
        if !self.web_error.is_empty() {
            ui.label(RichText::new(&self.web_error).color(tone::bad(ui.visuals())));
        }
        let showing_tls = running_tls.unwrap_or(self.prefs.web_tls);
        if showing_tls {
            ui.label(RichText::new("HTTPS (TLS) encrypts the access code, settings, and FTP transfers on the network. Anyone who can reach this computer and has the code can change the camera's settings and send them.").small().color(tone::weak(ui.visuals())));
        } else {
            ui.label(RichText::new("Anyone who can reach this computer and has the code can change the camera's settings and send them. The page is plain HTTP, so anyone on the same network can read the code as it is entered, and the settings: on a network you do not trust, or across the internet, turn on HTTPS (TLS), use a VPN or an SSH tunnel, and do not open the port on a router.").small().color(tone::caution(ui.visuals())));
        }
        if ui.checkbox(&mut self.prefs.web_at_start, "Turn the web page on when the editor starts (for this computer only)").changed() {
            changed = true;
        }
        let mut allow_ftp = self.prefs.web_allow_ftp || self.web_cli.as_ref().is_some_and(|c| c.allow_ftp);
        if ui.checkbox(&mut allow_ftp, "Allow FTP settings (FTPSET.DAT and live FTP) over plain HTTP on the local network")
            .on_hover_text("Off by default for plain HTTP off localhost. HTTPS (TLS) and localhost already allow FTP settings and write-only camera login updates automatically.")
            .changed()
        {
            self.prefs.web_allow_ftp = allow_ftp;
            if let Some(cli) = &mut self.web_cli {
                cli.allow_ftp = allow_ftp;
            }
            changed = true;
        }
        if regenerate_self_signed {
            if self.web.is_some() {
                if changed {
                    self.prefs.save();
                }
                if let Some(cli) = &mut self.web_cli {
                    cli.transport_active = false;
                }
                let prev = self.web.take();
                drop(prev);
                self.web_switch_full(true, true, None, None, Some(WebTlsMode::SelfSigned), true, false, None, ui.ctx());
            } else {
                let bind_ip = if self.prefs.web_local_only {
                    std::net::IpAddr::from([127, 0, 0, 1])
                } else {
                    server::lan_address().unwrap_or_else(|| std::net::IpAddr::from([127, 0, 0, 1]))
                };
                match tls::load_or_generate_self_signed(bind_ip, server::lan_address(), &server::host_names(), true) {
                    Ok(loaded) => {
                        self.web_error.clear();
                        self.status = format!("Generated new {}", loaded.summary);
                    }
                    Err(why) => {
                        self.web_error = format!("Could not regenerate self-signed certificate: {why}");
                        self.status = self.web_error.clone();
                    }
                }
            }
        } else if restart_from_prefs {
            if changed {
                self.prefs.save();
            }
            if let Some(cli) = &mut self.web_cli {
                cli.transport_active = false;
            }
            let prev = self.web.take();
            drop(prev);
            self.web_switch(true, true, ui.ctx());
        } else if rotate_code {
            if changed {
                self.prefs.save();
            }
            if let Some(prev) = self.web.take() {
                let bind = WebBind::Addr(prev.bind_addr.ip());
                let port = prev.bind_addr.port();
                let tls_mode = prev.tls_mode.clone();
                drop(prev);
                self.web_switch_full(true, true, Some(bind), Some(port), Some(tls_mode), false, false, None, ui.ctx());
            }
        } else if let Some(on) = switch {
            if changed {
                self.prefs.save();
            }
            if !on {
                self.web_switch(false, true, ui.ctx());
            } else if let Some(cli) = self.web_cli.clone().filter(|c| c.transport_active) {
                self.web_switch_full(true, true, Some(cli.bind), cli.port, cli.tls, false, true, None, ui.ctx());
            } else {
                self.web_switch(true, true, ui.ctx());
            }
        }
        changed
    }

    /// The true `(A, B)` documents even while `with_active_src` temporarily swaps `doc` and `compare`.
    fn true_docs(&self) -> (Option<&Doc>, Option<&Doc>) {
        if self.undo_src == Src::B {
            (self.compare.as_ref(), self.doc.as_ref())
        } else {
            (self.doc.as_ref(), self.compare.as_ref())
        }
    }

    fn parse_src_str(s: Option<&str>) -> Result<Src, WebReply> {
        match s {
            None | Some("a") => Ok(Src::A),
            Some("b") => Ok(Src::B),
            Some("base") => Ok(Src::Base),
            Some(_) => Err(WebReply::error(400, "Name file a, b or base.")),
        }
    }

    fn web_write_src(body: &Value) -> Result<Src, WebReply> {
        let s = body["src"].as_str().or_else(|| body["col"].get(0).and_then(Value::as_str));
        match Self::parse_src_str(s)? {
            Src::Base => Err(WebReply::error(409, "The base file is read-only and cannot be changed.")),
            other => Ok(other),
        }
    }

    fn shown_sections_for(&self, src: Src) -> Vec<usize> {
        let Some(c) = self.set_for(src) else { return Vec::new() };
        let n = c.sections.len().max(1);
        if self.expert_all_memories() {
            return (0..n).filter(|&s| c.has_section(s)).collect();
        }
        let body_lim = self.schema.camera.body_section_count();
        let card_start = if body_lim > 0 { body_lim } else { n };
        let menu_modes: Vec<&str> = self
            .menus()
            .iter()
            .flat_map(|m| m.modes.iter().map(String::as_str))
            .collect();
        let mut v: Vec<usize> = std::iter::once(0)
            .filter(|&s| c.has_section(s))
            .chain(self.schema.camera.dial().iter().copied().filter(|&s| s < n && c.has_section(s)))
            .chain((1..n).filter(|&s| {
                c.has_section(s)
                    && (s >= card_start
                        || self
                            .schema
                            .camera
                            .memory_mode(s)
                            .is_some_and(|mm| menu_modes.contains(&mm)))
            }))
            .collect();
        if v.is_empty() {
            v.extend((0..n).filter(|&s| c.has_section(s)));
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    pub(crate) fn web_untick_apply_for_copy(&mut self, actions: Vec<Action>, body: &Value) -> Result<(), Result<Value, String>> {
        if !actions.iter().any(|a| matches!(a, Action::For(Src::B, _))) {
            let plain: Vec<Action> = actions.into_iter().map(|a| match a { Action::For(_, x) => *x, o => o }).collect();
            return self.web_untick_apply(plain, body);
        }
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for act in actions {
            match act {
                Action::For(Src::B, inner) => b.push(*inner),
                Action::For(Src::A, inner) => a.push(*inner),
                Action::For(Src::Base, _) => {}
                other => a.push(other),
            }
        }
        let expected_rev = self.ask_rev();
        let (copied, rows_set, skipped) = (self.copy_txn.rows_copied.get(), self.copy_txn.rows_set.borrow().clone(), self.copy_txn.copy_skipped.get());
        let clear = |app: &mut Self| {
            app.copy_txn.rows_copied.take();
            app.copy_txn.rows_set.take();
            app.copy_txn.copy_skipped.take();
        };
        let plan_a = if !a.is_empty() {
            match self.web_untick_plan(a, body, Some(&expected_rev)) {
                Ok(p) => Some(p),
                Err(e) => {
                    clear(self);
                    return Err(e);
                }
            }
        } else {
            None
        };
        let plan_b = if !b.is_empty() {
            match self.with_active_src(Src::B, |app| app.web_untick_plan(b, body, Some(&expected_rev))) {
                Ok(p) => Some(p),
                Err(e) => {
                    clear(self);
                    return Err(e);
                }
            }
        } else {
            None
        };
        if let Some(p) = plan_a {
            self.web_untick_exec(p)?;
        }
        if let Some(p) = plan_b {
            if copied.is_some() {
                self.copy_txn.rows_copied.set(copied);
                *self.copy_txn.rows_set.borrow_mut() = rows_set;
                self.copy_txn.copy_skipped.set(skipped);
            }
            self.with_active_src(Src::B, |app| app.web_untick_exec(p))?;
        }
        Ok(())
    }

    /// What the page shows of the file and of the editor's switches, as a hash: it changes whenever the page should
    /// fetch what it shows again. It is asked for every few seconds, so it serialises no file: file A by the state
    /// it is in (`Doc::rev`, new at every opening and change), B and the base, never changed once open, by their
    /// path, header (time stamp and checksums included) and size.
    pub(super) fn web_rev(&self) -> String {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (
            self.prefs.expert,
            self.expert_mode_copies(),
            self.expert_all_memories(),
            self.expert_hidden_settings(),
            self.expert_record_pages(),
            self.expert_tech_details(),
            self.expert_unlock_edits(),
            self.expert_quiet_link(),
            self.expert_skip_pre_write_read(),
            self.expert_skip_post_write_verify(),
        ).hash(&mut h);
        (
            self.allow_unobserved,
            self.prefs.show_proof,
            self.show_raw,
            self.prefs.show_record_ids,
            self.allow_raw_edits,
            &self.schema.origin,
            self.schema_gen,
        ).hash(&mut h);
        self.prefs.flat_list.hash(&mut h);          // the rows' layout: as on the camera, or the flat list
        self.prefs.show_no_record.hash(&mut h);     // and whether it draws the camera's rows the file does not hold
        self.prefs.search_all_tabs.hash(&mut h);    // and the search's scope: every tab, or the one shown
        self.prefs.compare_presets.hash(&mut h);
        self.prefs.clean_ai_help_mode().slug().hash(&mut h);
        let (a, b) = self.true_docs();
        for d in [a, b].into_iter().flatten() {
            d.path.hash(&mut h);
            d.rev.hash(&mut h);
            d.unchecked_ok.hash(&mut h);
            d.draft_ok.hash(&mut h);
        }
        a.is_some().hash(&mut h);
        b.is_some().hash(&mut h);
        if let Some((p, c)) = &self.base {
            p.hash(&mut h);
            c.header.hash(&mut h);
            c.sections.iter().map(|s| s.records().len()).collect::<Vec<_>>().hash(&mut h);
        }
        self.base.is_some().hash(&mut h);
        if let Some(ftp) = &self.ftp.ftp_doc {
            ftp.path.hash(&mut h);
            ftp.rev.hash(&mut h);
        }
        self.ftp.ftp_doc.is_some().hash(&mut h);
        format!("{:x}", h.finish())
    }

    /// The state of what a page question (`web_untick`) is about, as a hash: the open files and their state (`Doc::rev`, new
    /// at every change), whether edited unchecked, the definition, Expert mode (which changes what is blocked)
    /// and the base. Unlike `web_rev` it leaves out how the page shows things (record ids, the proof line,
    /// raw values, the rows' layout), so a display preference changed meanwhile never refuses an answer.
    pub(super) fn ask_rev(&self) -> String {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.prefs.expert, self.expert_mode_copies(), self.expert_unlock_edits(), &self.schema.origin, self.schema_gen).hash(&mut h);
        let (a, b) = self.true_docs();
        for d in [a, b].into_iter().flatten() {
            (&d.path, d.rev, d.unchecked_ok, d.draft_ok).hash(&mut h);
        }
        a.is_some().hash(&mut h);
        b.is_some().hash(&mut h);
        if let Some((p, c)) = &self.base {
            p.hash(&mut h);
            c.header.hash(&mut h);
            c.sections.iter().map(|s| s.records().len()).collect::<Vec<_>>().hash(&mut h);
        }
        self.base.is_some().hash(&mut h);
        format!("{:x}", h.finish())
    }

    /// The frame of the page: the open file, the camera link, a camera job and its report, and the
    /// menu as the window's left column has it for `target` (each tab's colour, settings and edits).
    /// It is asked for every few seconds, so it names no path but file names, and nothing of the cameras
    /// (address, serial number, MAC address): those come in `camera_cards`, which Connect to the camera asks for. In the
    /// camera's menu set `target` opens on (`web_state_in`); the page's requests name their menu.
    #[cfg(test)]
    pub(super) fn web_state(&mut self, target: usize) -> Value {
        let om = self.opening_menu(target);
        self.web_state_in(target, om.as_deref())
    }

    /// `web_state` with the Menu as the camera's menu `menu` lists it (None: as before menus): its entries, their counts
    /// and edits (`edit_entries`), the sets the Editing row offers in it (`menu_sets`, each a button of its own outside
    /// Expert mode), and the menus to pick one of (`menus`: each name and hover, `menu_hover`), the one shown, the
    /// selector's words and the opening of the file the choice is kept for (`opened`). Without menus every key as before.
    /// Lightweight digest covering everything `web_state_in` emits, so idle polls can pass `since_rev` and skip
    /// recomputing `edit_lines`, `write_issues`, `web_about`, and `proof_viewer` when nothing changed.
    pub(super) fn web_poll_sig(&self, target: usize, menu: Option<&str>) -> String {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.web_rev().hash(&mut h);
        target.hash(&mut h);
        menu.hash(&mut h);
        self.status.hash(&mut h);
        std::mem::discriminant(&self.link_ui.link_state).hash(&mut h);
        self.link_ui.camera_job.is_some().hash(&mut h);
        self.link_ui.camera_report.is_some().hash(&mut h);
        self.link_ui.last_camera_report.is_some().hash(&mut h);
        self.undo.len().hash(&mut h);
        self.redo.len().hash(&mut h);
        self.defs.list.len().hash(&mut h);
        self.defs.rejected.len().hash(&mut h);
        self.schema.help_src.hash(&mut h);
        self.web.as_ref().map(|w| w.url.as_str()).hash(&mut h);
        self.cols.hash(&mut h);
        self.cmp_mem.compare_entry.hash(&mut h);
        self.prefs.matrix_only_diff.hash(&mut h);
        std::mem::discriminant(&self.cmp_mem.three_filter).hash(&mut h);
        self.prefs.theme.hash(&mut h);
        self.prefs.font.hash(&mut h);
        self.prefs.zoom.to_bits().hash(&mut h);
        self.ftp.ftp_doc.as_ref().map(|f| f.changed_count()).hash(&mut h);
        self.prefs.web_allow_ftp.hash(&mut h);
        self.prefs.web_local_only.hash(&mut h);
        self.prefs.web_port.hash(&mut h);
        self.prefs.web_tls.hash(&mut h);
        self.prefs.web_tls_custom.hash(&mut h);
        self.prefs.web_at_start.hash(&mut h);
        self.prefs.reopen_last.hash(&mut h);
        self.prefs.backup_on_save.hash(&mut h);
        self.web_error.hash(&mut h);
        self.link_ui.sdk_setup.is_busy().hash(&mut h);
        self.web_cli.as_ref().map(|c| c.allow_ftp).hash(&mut h);
        self.web.as_ref().map(|w| w.tls).hash(&mut h);
        self.recent_sig().hash(&mut h);
        format!("{:x}", h.finish())
    }

    fn recent_sig(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.prefs.recent.hash(&mut h);
        h.finish()
    }

    pub(super) fn web_state_in(&mut self, target: usize, menu: Option<&str>) -> Value {
        let compare = self.web_compare_state();
        let menu = menu.filter(|m| self.menu_named(m).is_some());
        let file = self.doc.as_ref().map(|d| {
            // the link as the helper names it ("LAN", "USB"), without the camera's address
            let (source, link, read_at, camera_name) = match &d.source {
                Source::Disk => ("disk", String::new(), String::new(), String::new()),
                Source::Sample => ("sample", String::new(), String::new(), String::new()),
                Source::Camera { link, read_at, camera_name, .. } => ("camera", link.split_whitespace().next().unwrap_or("").to_string(), self.stamp_words(read_at), camera_name.clone()),
            };
            let (badge, saved) = (self.web_badge(&d.edited, &d.signature, d.unchecked_ok), self.stamp_words(&d.edited.timestamp()));
            json!({
                "name": d.path.file_name().unwrap_or_default().to_string_lossy(),
                "source": source, "link": link, "read_at": read_at, "camera_name": camera_name,
                "model": d.edited.model(),
                "model_words": self.camset_model_words(&d.edited),
                "firmware": self.schema.checked_layout(&d.edited, &d.signature).map(|l| l.firmware.clone()),
                "video_system": d.edited.video_system().and_then(|(_, s)| s),
                "badge": badge,
                // the definition the file is read with: model, firmware, built-in or yours (and how it was picked)
                "definition": self.definition_words().map(|(text, tip)| json!({ "text": text, "tip": tip, "model": self.schema.model, "firmware": self.schema.firmware(),
                    "source": self.schema.origin.word(), "chosen": d.override_def.is_some() })),
                "saved": saved,
                "opened": d.opened,
                "editable": self.editable(),
                "can_save": self.can_save_for(Src::A),
                "can_save_as": self.can_save_as_for(Src::A),
                "send_blocked": self.send_blocked_for(Src::A),
                // why it is view only, its real cause in the window's words (`view_only_why`), else null
                "view_only": (!self.editable()).then(|| self.view_only_why(true)),
                "changes": d.changes().len(),
                // the edits are the ones the camera confirmed, not saved to the file: what the question before they would
                // be lost starts with (`on_camera_words`), else null
                "on_camera": self.edits_on_camera().then(|| Self::on_camera_words(d.changes().len())),
                "issues": self.issue_count(),
                "undo": self.undo.len(), "redo": self.redo.len(),
                "can_undo": !self.undo.is_empty(), "can_redo": !self.redo.is_empty(),
                "edit_anyway": self.offers_edit_anyway(d),
                "edit_draft": self.offers_edit_draft(d),
                "draft_editing": !self.expert_unlock_edits() && self.draft_unlocked_for_doc(d),
                "unlock": self.web_unlock_info(d),
                // the sample, or a file made from it: what the page says as it downloads it (never for a camera), else null
                "sample_words": self.is_sample_doc().then_some(SAMPLE_NOT_FOR_A_CAMERA),
            })
        });
        // [section, name, a button of its own]: the live settings and the dial memories get one, the
        // other sets (expert mode) share a list, as in the window's Editing row; in a camera's menu, outside Expert mode,
        // the live settings and the sets of that menu's shooting modes, each with a button of its own
        let in_menu = menu.is_some() && !self.expert_all_memories();
        let offered = match menu { Some(m) if in_menu => self.editing_sets_in(target, Some(m)), _ => self.shown_sections() };
        let dial = self.dial_sets();
        let targets: Vec<Value> = offered.into_iter()
            .map(|s| json!([s, self.schema.camera.target_name(s), s == 0 || dial.contains(&s) || in_menu])).collect();
        let menu_tabs = self.menu_tabs();
        // where a jump to a setting of a tab that has no entry of its own goes (`shown_view`): My Menu's page, or Other
        let mut routes = serde_json::Map::new();
        for s in &self.schema.settings {
            if !menu_tabs.contains(&s.tab) && !routes.contains_key(&s.tab) {
                routes.insert(s.tab.clone(), match self.shown_view(View::Tab(s.tab.clone())) {
                    View::MyMenu => json!({ "page": "mymenu" }),
                    _ => json!({ "page": "tab", "tab": self.menu_entry_of(&s.tab) }),
                });
            }
        }
        // the entry for what the camera's menus do not hold, while the flat list has none: the first tab, as the window
        let off = self.schema.camera.text.off_menu_name();
        if !menu_tabs.iter().any(|t| t == off) {
            if let View::Tab(first) = self.shown_view(View::Tab(off.to_string())) {
                routes.insert(off.to_string(), json!({ "page": "tab", "tab": first }));
            }
        }
        let (tabs, tab_info): (Vec<String>, Vec<Value>) = match menu {
            // in a camera's menu, the window's entries in it, from the one function its bar is built from (`edit_entries`)
            Some(m) => self.edit_entries(target, Some(m), "", false).into_iter().filter(|e| matches!(e.key, BarKey::Tab(_)))
                .map(|e| (e.label.clone(), json!({ "name": e.label, "color": e.color.map(css_color), "count": e.count, "edited": e.badge, "title": e.hover })))
                .unzip(),
            // the window's Menu tabs (`menu_tabs`: Other gathers the tabs the definition does not list), as it shows them
            None => {
                let sections = self.shown_sections();
                let edited = |s: &Setting| self.doc.as_ref().is_some_and(|d| Self::setting_changed_in(d, target, s));
                menu_tabs.iter().filter(|t| sections.iter().any(|&si| self.settings_in(si, Some(t.as_str())).next().is_some())).map(|t| {
                    let count = self.visible_count_in(target, None, Some(t.as_str()), "", false);
                    let mut changed = 0;
                    for s in self.settings_in(target, Some(t.as_str())) {
                        // My Menu's places count on its own entry (`mymenu_edits`), as in the window
                        changed += (edited(s) && !self.is_mymenu_place(s)) as usize;
                    }
                    let title = (t.as_str() == off).then(App::off_menu_hover);
                    (t.clone(), json!({ "name": t, "color": css_color(tab_color(&self.schema.camera, t)), "count": count, "edited": changed, "title": title }))
                }).unzip()
            }
        };
        let all_count: usize = tab_info.iter().filter_map(|t| t["count"].as_u64()).sum::<u64>() as usize;
        let all_edited: usize = tab_info.iter().filter_map(|t| t["edited"].as_u64()).sum::<u64>() as usize;
        let main_sets: Vec<&str> = self.schema.camera.main_tiles.as_ref().map(|m| m.0.iter().map(|s| s.name.as_str()).collect()).unwrap_or_default();
        let job = self.link_ui.camera_job.as_ref().map(|j| {
            let (title, line, progress) = j.progress();
            json!({ "title": title, "line": line, "progress": progress })
        });
        let put_back = |r: &CameraReport| self.link_ui.camera_backup.as_ref().filter(|_| r.put_back).map(|(at, _)| when_words(at));
        // as the window's report, how often it retried, and the ways on: Change connection, Switch to USB and read, Put
        // back. The link's own words (they name the camera's address, serial number and MAC address) are not in it:
        // in Expert mode `camera_report` gives them, else a line says where they are. What only the desktop app does
        // (enter the login, forget a camera so it is trusted again) is said in a line of its own, with no button.
        let expert = self.expert_tech_details();
        let report = self.link_ui.camera_report.as_ref().map(|r| {
            let cause = probe_cause(&r.probe);
            let mut lines = r.lines.clone();
            let desktop = match cause {
                Some("credentials_missing" | "credentials_rejected" | "credentials_file_open") => Some(WEB_LOGIN_IN_DESKTOP),
                Some("camera_changed") => Some(WEB_FORGET_IN_DESKTOP),
                _ => None,
            };
            if let Some(d) = desktop {
                lines.push((d.to_string(), false));
            }
            let switch_usb_hover = self.schema.camera.ui.as_ref()
                .and_then(|u| u.diagnostics.as_ref())
                .and_then(|d| d.switch_usb_hover.as_deref())
                .unwrap_or("Set the link to USB and read the camera");
            json!({ "title": r.title, "ok": r.ok, "lines": lines,
                "has_probe": expert && !r.probe.trim().is_empty(),
                "note": (!expert && !r.probe.trim().is_empty()).then_some(EXPERT_LINK_NOTE),
                "retries": if expert && r.ok { r.probe.lines().filter(|l| l.starts_with("note: connect attempt")).count() } else { 0 },
                "retry": r.retry.as_ref().is_some_and(|(k, _)| *k != JobKind::BeforeWrite), "put_back": put_back(r), "offer_usb": r.offer_usb,
                "switch_usb_hover": switch_usb_hover,
                "in_desktop": desktop })
        });
        let link_warn = matches!(self.link_ui.link_state, LinkState::Up { .. })
            && self.link_ui.last_camera_report.as_ref().is_some_and(|r| !r.ok);
        let (up, state, why) = match &self.link_ui.link_state {
            LinkState::Up { at } => (Some(true), format!("read {}", when_words(at)), None),
            LinkState::Down { why } => (Some(false), "disconnected".to_string(), Some(why.as_str())),
            LinkState::Untried => (None, "not checked".to_string(), None),
        };
        let link = match self.prefs.link.as_str() {
            "network" => "Network".to_string(),
            "usb" => "USB".to_string(),
            _ => "no link chosen".to_string(),
        };
        let page_status = self.page_status();
        let status_tone = match crate::status::classify_status(&page_status) {
            crate::status::StatusTone::Ok => "ok",
            crate::status::StatusTone::Caution => "warn",
            crate::status::StatusTone::Bad => "bad",
            crate::status::StatusTone::Neutral => "neutral",
        };
        let mut out = json!({
            "rev": self.web_rev(),
            "file": file, "targets": targets, "tabs": tabs, "job": job, "report": report,
            "link": { "text": link, "state": state, "up": up },
            "status": page_status,
            "prefs": self.web_prefs(),
            "settings_tabs": SettingsTab::ALL.iter().map(|t| [t.label(), t.subtitle()]).collect::<Vec<_>>(),
            // the editor's version in full ("0.2.0 (build 1a2b3c4)"), as the status bar's hover gives it; parts below
            "version": crate::version_words(),
            "row_hovers": self.web_row_hovers(),
            "history": self.undo.len(),
            // file names only ("path" repeats the name, for a page that shows it); open_recent takes the index
            "recent": self.prefs.recent.iter().map(|r| json!({ "name": file_name_of(r), "path": file_name_of(r) })).collect::<Vec<_>>(),
            "schemas": self.defs.list.iter().map(|s| json!({ "model": s.model, "model_words": s.model_words(), "firmwares": s.firmware(), "settings": s.settings.len(),
                "draft": s.has_unverified_draft(), "status": if s.is_unverified_draft() { "Draft" } else if s.is_mixed_draft() { "Partly verified" } else { "Verified" },
                "origin": s.origin.word(), "overridden": s.overridden,
                "src": s.origin.path().map(|p| file_name_of(&p.to_string_lossy())).unwrap_or_default(), "active": s.origin == self.schema.origin,
                "help_refused": s.help_refusals() })).collect::<Vec<_>>(),
            "dirs": { "originals": shown_path(&Self::originals_dir()), "camera": shown_path(&Self::camera_dir()) },
            "sample": !self.defs.samples().is_empty(),
            "samples": self.defs.samples().into_iter().map(|(i, _)| {
                let s = &self.defs.list[i];
                json!({
                    "model": s.model,
                    "model_words": s.model_words(),
                    "firmware": s.firmware(),
                    "draft": s.is_unverified_draft(),
                    "partly_verified": s.is_mixed_draft(),
                })
            }).collect::<Vec<_>>(),
            // the Read card's words, the Read button's hover and how long a read usually takes, the window's
            "read_sub": self.read_sub(), "read_tip": self.read_tip(""), "read_time": self.read_words(),
            // the welcome page's words, the window's
            "open_sub": self.open_hint(), "not_sony": NOT_SONY,
            "camera": self.web_camera_button(),
            "web_url": self.web.as_ref().map(|w| w.url.clone()),
            "can_undo": !self.undo.is_empty(),
            "can_redo": !self.redo.is_empty(),
            "edits": self.unsaved_for(Src::A),
            // the status bar's counter, in the window's words (`unsaved_words`)
            "edits_text": match (self.unsaved_for(Src::A), self.unsaved_for(Src::B)) {
                (a, 0) => self.unsaved_words(a),
                (0, b) => format!("B: {}", self.unsaved_words_for(Src::B, b)),
                (a, b) => format!("A: {} · B: {}", self.unsaved_words_for(Src::A, a), self.unsaved_words_for(Src::B, b)),
            },
            "target": target,
            "tab_info": tab_info,
            "routes": routes,
            // My Menu's entry under Main, as the window's: its name and colour, its hover, the places that hold an item
            // and its edits (live settings); none without My Menu in the definition
            "my_menu": self.has_mymenu_page().then(|| {
                let (label, hover) = self.mymenu_entry_words();
                let name = self.schema.camera.text.my_menu_name();
                json!({ "name": name, "label": label, "title": hover, "color": css_color(tab_color(&self.schema.camera, name)), "edited": self.mymenu_edits() })
            }),
            "main_sets": main_sets,
            // the window's pages the page does not have, named as its menu names them
            "memories": (!self.dial_sets().is_empty()).then(|| self.memories_title()),
            "known": self.schema.settings.len(),
            "definition": self.schema.origin.path().map(|p| file_name_of(&p.to_string_lossy())).unwrap_or_default(),
            // the help file by its name alone: `help_src` is "path (the file's own source line)", and that line can hold a path too
            "help_src": if self.schema.help_src.is_empty() { String::new() } else { self.schema.help_file_name() },
            "works_with": self.defs.works_with(),
            "compare": compare,
        });
        let ftp_edits = self.ftp.ftp_doc.as_ref().map_or(0, |f| f.changed_count());
        out["link"]["warn"] = json!(link_warn);
        out["link"]["why"] = json!(why);
        out["link"]["has_helper"] = json!(self.have_helper());
        out["status_tone"] = json!(status_tone);
        out["has_last_report"] = json!(self.link_ui.last_camera_report.is_some());
        out["ftp"] = self.web_ftp_summary();
        out["ftp_magic"] = json!("CASE");
        out["ftp_supported"] = json!(
            self.doc.is_none()
                || self.schema.camera.ftp_server.is_some()
                || !self.schema.camera.ftp_records.is_empty()
        );
        out["ftp_allowed"] = json!(true);
        out["ftp_disabled_why"] = Value::Null;
        out["places"] = json!(self.places());
        out["all_settings"] = json!({ "count": all_count, "edited": all_edited });
        out["copy_all_tip"] = json!(self.copy_all_tip());
        if let Some(ui) = &self.schema.camera.ui {
            if !ui.tab_icons.is_empty() {
                out["tab_icons"] = json!(ui.tab_icons);
            }
            if !ui.movie_menus.is_empty() {
                out["movie_menus"] = json!(ui.movie_menus);
            }
            if let Some(vr) = ui.video_system_row.as_deref() {
                out["video_system_row"] = json!(vr);
            }
            if let Some(nr) = &ui.no_record_notes {
                out["no_record_notes"] = json!(nr);
            }
            if !ui.also_kept_groups.is_empty() {
                out["also_kept_groups"] = json!(ui.also_kept_groups);
            }
            if let Some(wbc) = &ui.wb_ctemp {
                out["wb_ctemp"] = json!(wbc);
            }
            if !ui.screen_hidden_keys.is_empty() {
                out["screen_hidden_keys"] = json!(ui.screen_hidden_keys);
            }
        }
        if self.doc.is_some() {
            let mut best_score = 0usize;
            let mut best_row: Option<Value> = None;
            let camera_layout = self.camera_layout();
            let show_hidden = self.expert_hidden_settings();
            let show_no_rec = self.prefs.show_no_record;
            let rec_media_iq = camera_layout.then(|| self.cached_rec_media_iq()).flatten();
            for bk in self.bar_keys(false, target, menu, "", false) {
                let BarKey::Tab(tab) = bk else { continue };
                for (gname, family, rows) in self.tab_groups_in(target, menu, &tab, "", false) {
                    if family {
                        continue;
                    }
                    if camera_layout {
                        let lines = self.cached_view_lines(&tab, &gname, &rows);
                        let def_names: Vec<String> = rows.iter().map(|r| self.def_of(&r[0]).name.clone()).collect();
                        let mut li = 0usize;
                        while li < lines.len() {
                            if let Some(entry) = crate::pages::menu_view::detect_custom_entry(&lines, &rows, &def_names, rec_media_iq.as_ref(), li, self.schema.camera.ui.as_ref()) {
                                let score = entry.depth * 14 + entry.label.chars().count() * 8 + 210;
                                if score > best_score {
                                    best_score = score;
                                    best_row = Some(json!({ "depth": entry.depth, "title": entry.label, "val": "" }));
                                }
                                li = entry.block.end_li().max(li + 1);
                                continue;
                            }
                            match &lines[li] {
                                Line::NoRecord { label, depth, .. } if show_no_rec && !self.is_memory_register_label(label) => {
                                    let score = *depth * 14 + label.chars().count() * 8 + 140;
                                    if score > best_score {
                                        best_score = score;
                                        best_row = Some(json!({ "depth": depth, "title": label, "val": menu_rows::CAMERA_ONLY }));
                                    }
                                }
                                Line::Heading { label, depth, .. } => {
                                    let score = *depth * 14 + label.chars().count() * 8 + 48;
                                    if score > best_score {
                                        best_score = score;
                                        best_row = Some(json!({ "depth": depth, "title": label, "val": "" }));
                                    }
                                }
                                Line::Row { index, depth } | Line::Screen { index, depth } => {
                                    let s0 = &rows[*index][0];
                                    if !show_hidden
                                        && (self.is_af_registration_stored_data_row(s0)
                                            || self.is_internal_mode_row(s0, target))
                                    {
                                        li += 1;
                                        continue;
                                    }
                                    let is_scr = matches!(lines[li], Line::Screen { .. });
                                    let title = if is_scr {
                                        menu_rows::with_words(
                                            s0.row.last().map(String::as_str).unwrap_or(s0.name.as_str()),
                                            s0.row_words(s0.row.len().saturating_sub(1)),
                                        )
                                    } else {
                                        self.setting_title(s0)
                                    };
                                    let score = *depth * 14 + 24 + title.chars().count() * 8 + 228;
                                    if score > best_score {
                                        best_score = score;
                                        best_row = Some(json!({ "depth": depth, "title": title, "val": "" }));
                                    }
                                }
                                Line::NoRecord { .. } | Line::More | Line::Mode(_) => {}
                            }
                            li += 1;
                        }
                    } else {
                        for r in &rows {
                            let s0 = &r[0];
                            if !show_hidden && s0.not_on_camera() {
                                continue;
                            }
                            let title = Self::flat_setting_name(&gname, s0);
                            let score = title.chars().count() * 8 + 236;
                            if score > best_score {
                                best_score = score;
                                best_row = Some(json!({ "depth": 0, "title": title, "val": "" }));
                            }
                        }
                    }
                }
            }
            if let Some(br) = best_row {
                out["widest_mid_row"] = br;
            }
        }
        let body_lim = self.schema.camera.body_section_count();
        let card_cap = if body_lim > 0 {
            body_lim + self.schema.camera.total_card_preset_slots()
        } else {
            0
        };
        out["memory_modes"] = json!(self.schema.camera.modes().into_iter().map(|(m, secs)| {
            let mut all_secs = secs.to_vec();
            for s in body_lim..card_cap {
                let any_present = [Src::A, Src::B, Src::Base]
                    .into_iter()
                    .any(|src| self.src_has_section(src, s));
                if any_present && self.schema.camera.memory_mode(s) == Some(m) && !all_secs.contains(&s) {
                    all_secs.push(s);
                }
            }
            json!([m, all_secs])
        }).collect::<Vec<_>>());
        out["empty_slot_tip"] = json!(self.empty_memory_slot_tip());
        out["memory_register_path"] = json!(self.memory_register_breadcrumb());
        let ui_ref = self.schema.camera.ui.as_ref();
        out["per_body_label"] = json!(ui_ref.and_then(|u| u.per_body_label.as_deref()).unwrap_or("Include file name prefix & meter calibration"));
        out["per_body_hover"] = json!(ui_ref.and_then(|u| u.per_body_hover.as_deref()).unwrap_or("When off (recommended for B-cam cloning), Copy ALL settings preserves per-body values on the destination file."));
        // the lines All edits lists (`edit_lines`), which its entry counts, as the window's
        out["edits_b"] = json!(self.unsaved_for(Src::B));
        out["total_edits"] = json!(self.total_unsaved() + ftp_edits);
        if ftp_edits > 0 && self.total_unsaved() == 0 {
            out["edits_text"] = json!(format!("FTP: {ftp_edits} edit(s)"));
        } else if ftp_edits > 0 {
            out["edits_text"] = json!(format!("{} · FTP: {ftp_edits}", out["edits_text"].as_str().unwrap_or("")));
        }
        out["edit_lines"] = json!(self.doc.as_ref().map_or(0, |d| self.edit_lines(&d.original, &d.edited).len()));
        // help files of the open definition's name not used (another camera's), by file name and in Settings' words;
        // set apart, as the object above is as large as the json! macro takes
        out["help_refused"] = self.schema.help_refused.iter().zip(self.schema.help_refusals())
            .map(|((p, _), text)| json!({ "file": file_name_of(&p.to_string_lossy()), "text": text })).collect();
        // the version's two parts, for Settings > About and the status bar: the short version ("0.2.0") and the build's
        // commit (null for a build made outside the repository)
        out["version_short"] = json!(version_short());
        out["build"] = json!(build_hash());
        out["about"] = self.web_about();
        out["proof_viewer"] = match self.proof_viewer() {
            Some(ProofViewer::Ready { camera, .. }) => json!({ "ready": true, "camera": camera }),
            Some(ProofViewer::RunsOnly { camera }) => json!({ "ready": false, "camera": camera }),
            None => Value::Null,
        };
        // the camera's menus to pick one of, where the definition lists two or more and the rows are laid out as on the
        // camera (`menus`): each by its name with its hover (`menu_hover`: the file's own says it was saved in it), the
        // one the answer is for and the selector's words
        // the opening of the file (`opened`: this run of the editor's and its counter's, so another run's openings are
        // other ones too), whether menus are shown or not: the page keeps a choice of menu for this opening only (a file
        // opened since, while the flat list is on too, opens on its own menu, as in the window)
        out["opened"] = json!(self.primary_doc().map(|d| format!("{}:{}", std::process::id(), d.opened)));
        out["fold_scope"] = json!(self.web_fold_scope());
        out["effective_menu_open"] = json!(self.effective_menu_open_mode().slug());
        out["ai_help_mode"] = json!(self.prefs.clean_ai_help_mode().slug());
        let shown_src = if self.doc.is_some() { Src::A } else { Src::B };
        if self.set_for(shown_src).is_some() {
            let n_secs = self.n_sections_for(shown_src);
            let max_secs = [Src::A, Src::B, Src::Base]
                .into_iter()
                .map(|s| self.n_sections_for(s))
                .max()
                .unwrap_or(n_secs);
            let all_col_sets: Vec<usize> = (0..max_secs)
                .filter(|&si| {
                    [Src::A, Src::B, Src::Base]
                        .into_iter()
                        .any(|s| self.src_has_section(s, si))
                })
                .collect();
            out["n_sections"] = json!(n_secs);
            out["all_column_sets"] = json!(all_col_sets);
        }
        if let Some(m) = menu {
            out["menus"] = json!(self.menus().iter().map(|x| {
                let mut o = json!({ "name": x.name, "title": self.menu_hover(&x.name) });
                if x.display_label() != x.name {
                    o["label"] = json!(x.display_label());
                }
                o
            }).collect::<Vec<_>>());
            out["menu"] = json!(m);
            out["menus_label"] = json!(self.schema.camera.text.menus_label());
            out["menus_hover"] = json!(self.schema.camera.text.menus_hover());
            // the sets a column of Compare may show (`shown_sections`): every menu's; the picker offers this menu's
            // (`sections` in Compare's answer, `column_sets_in`, as the window's)
            out["column_sets"] = json!(self.shown_sections_for(shown_src));
        }
        out
    }

    /// Settings > About's other lines, in the window's words (`about_cards`): the system the editor runs on, whether
    /// the camera link program is there, the licence, the project's pages, and the details Copy details copies.
    fn web_about(&self) -> Value {
        let mut supported: Vec<Value> = self.defs.in_use().map(|s| {
            let note = match (&s.origin, s.overrides) {
                (Origin::User(_), true) => "yours, in place of the built-in one".to_string(),
                (Origin::User(_), false) => "added by you".to_string(),
                _ => String::new(),
            };
            let draft = s.has_unverified_draft();
            let status = if s.is_unverified_draft() { "Draft" } else if s.is_mixed_draft() { "Partly verified" } else { "Verified" };
            json!({
                "model": s.model_words(),
                "firmware": s.firmware(),
                "draft": draft,
                "status": status,
                "note": note,
            })
        }).collect();
        supported.sort_by(|a, b| a["model"].as_str().cmp(&b["model"].as_str()).then_with(|| a["firmware"].as_str().cmp(&b["firmware"].as_str())));
        json!({
            "system": format!("System: {}", system_words()),
            "helper": self.helper_words(),
            "licence": licence_words(),
            "links": ABOUT_LINKS.iter().map(|(text, url, title)| json!({ "text": text, "url": url, "title": title })).collect::<Vec<_>>(),
            "details": self.about_details(),
            "support_summary": self.defs.support_summary(),
            "supported_cameras": supported,
        })
    }

    /// Details for the Web unlock confirmation modal when `d` can be unlocked via `edit_anyway` or `edit_draft`.
    pub(super) fn web_unlock_info(&self, d: &Doc) -> Option<Value> {
        let shape_ok = |s: &Setting| s.size == 0 || shape_ok_for(&d.edited, 0, s);
        if self.offers_edit_anyway(d) {
            let mapped: Vec<&Setting> = self.schema.settings.iter().filter(|s| s.area == "global" && s.scalar && s.size > 0).collect();
            let held = mapped.iter().filter(|s| shape_ok(s)).count();
            return Some(json!({
                "kind": "unchecked",
                "model": self.schema.model,
                "firmware": d.edited.firmware(),
                "checked_firmwares": self.schema.firmwares(),
                "held": held,
                "total": mapped.len(),
            }));
        }
        if self.offers_edit_draft(d) {
            let unlockable: Vec<&Setting> = self.schema.settings.iter()
                .filter(|s| s.area == "global" && s.scalar && self.is_draft_unlockable(s, 0))
                .collect();
            let held = unlockable.iter().filter(|s| shape_ok(s)).count();
            return Some(json!({
                "kind": "draft",
                "mixed": self.schema.is_mixed_draft(),
                "model": self.schema.model,
                "firmware": self.schema.firmwares(),
                "held": held,
                "total": unlockable.len(),
                "proved": self.schema.proved(),
                "all_settings": self.schema.settings.len(),
            }));
        }
        None
    }

    /// The window's firmware badge beside a file's name (`firmware_badge`), in its words: checked,
    /// not checked with editing turned on anyway, or view only.
    fn web_badge(&self, c: &CamSet, signature: &str, unchecked_ok: bool) -> Value {
        let saved = self.stamp_words(&c.timestamp());
        // the video system the file was saved under, after the firmware, as the window's badge says it
        let (video, video_tip) = video_badge(c);
        let describe_support = self.schema.checked_layout(c, signature).filter(|_| c.checksums_ok()).is_none();
        let layout = if self.expert_tech_details() { format!(" (layout {signature})") } else { String::new() };
        let mut badge = match self.schema.checked_layout(c, signature) {
            _ if !c.checksums_ok() => json!({ "kind": "bad", "text": "⚠ file looks damaged: view only",
                "tip": format!("{} · saved {saved}\nThis settings file appears corrupted or incomplete, so it is open as view-only.", c.model()) }),
            Some(l) if self.schema.is_unverified_draft() => json!({ "kind": "warn", "text": format!("⚠ draft firmware {}{video}", l.firmware),
                "tip": format!("{} · saved {saved}{video_tip}\nThis firmware is covered by an unverified draft definition{layout}: settings stay view-only unless unlocked with \"Edit draft anyway…\".\n{}", c.model(), l.note_shown(self.expert_tech_details())).trim_end().to_string() }),
            Some(l) if self.schema.is_mixed_draft() => {
                let detail = if self.schema.has_unverified_draft() {
                    format!(
                        "This firmware is covered by a partly verified definition ({} of {} settings verified on camera{layout}): camera-verified settings can be edited; unverified settings stay view-only unless unlocked with \"Edit draft anyway…\".",
                        self.schema.proved(),
                        self.schema.settings.len()
                    )
                } else {
                    format!(
                        "This firmware is covered by a partly verified definition ({} settings verified on camera{layout}): mapped settings can be edited; remaining camera menus have not been mapped yet.",
                        self.schema.proved()
                    )
                };
                json!({ "kind": "warn", "text": format!("⚠ partly verified firmware {}{video}", l.firmware),
                    "tip": format!("{} · saved {saved}{video_tip}\n{detail}\n{}", c.model(), l.note_shown(self.expert_tech_details())).trim_end().to_string() })
            }
            Some(l) => json!({ "kind": "ok", "text": format!("✔ firmware {}{video}", l.firmware),
                "tip": format!("{} · saved {saved}{video_tip}\nThis file's firmware has been checked: every setting is known{layout}.\n{}", c.model(), l.note_shown(self.expert_tech_details())).trim_end().to_string() }),
            None if unchecked_ok => json!({ "kind": "warn", "text": format!("⚠ firmware {} not checked: editing on{video}", c.firmware()),
                "tip": format!("{} · saved {saved}{video_tip}\nThe settings this firmware keeps where the editor expects them can be changed; the others stay locked. Checked firmware: {}.", c.model(), self.schema.firmwares()) }),
            None if self.foreign_model(c).is_some() => json!({ "kind": "bad", "text": format!("⚠ {} is not supported yet: view only", c.model()),
                "tip": format!("{}\nSupported so far: {}.", self.foreign_words(&c.model()), self.defs.works_with().join(", ")) }),
            None => json!({ "kind": "bad", "text": format!("⚠ firmware not checked yet: view only{video}"),
                "tip": format!("{} · saved {saved}{video_tip}\nThis file comes from a firmware the editor has not checked yet{layout}; a firmware update can move or resize settings. Settings are shown, but editing is off so the file cannot be damaged.", c.model()) }),
        };
        if let Some(m) = badge.as_object_mut() {
            m.insert("describe_support".into(), json!(describe_support));
        }
        badge
    }
}

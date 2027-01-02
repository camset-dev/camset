//! The web page's HTTP server: the listening thread, one thread per connection, the request read with its limits, the
//! gate every request passes (`Host`, `Origin`, the access code and the sessions) and the reply written. It knows
//! nothing of the editor: a request for the editor goes to the window as a `WebRequest` and waits for its `WebReply`
//! (`App::web_answer` in web/mod.rs).

use super::*;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub(crate) const DEFAULT_PORT: u16 = 8642;
pub(crate) const PAGE: &str = include_str!("../../web/index.html");
pub(crate) const SCRIPTS: &[(&str, &str)] = &[
    ("/js/state.js", include_str!("../../web/js/state.js")),
    ("/js/api.js", include_str!("../../web/js/api.js")),
    ("/js/frame.js", include_str!("../../web/js/frame.js")),
    ("/js/menu.js", include_str!("../../web/js/menu.js")),
    ("/js/detail.js", include_str!("../../web/js/detail.js")),
    ("/js/panels.js", include_str!("../../web/js/panels.js")),
    ("/js/pages.js", include_str!("../../web/js/pages.js")),
    ("/js/compare.js", include_str!("../../web/js/compare.js")),
    ("/js/windows.js", include_str!("../../web/js/windows.js")),
    ("/js/boot.js", include_str!("../../web/js/boot.js")),
];
const ICON: &[u8] = include_bytes!("../../assets/icon.png");
/// The largest request taken (settings files are far smaller).
const MAX_BODY: usize = 4 << 20;
/// Largest Sony Camera Remote SDK `.zip` upload accepted post-authentication on `/api/sdk_upload`.
pub(crate) const MAX_SDK_UPLOAD_BODY: usize = 256 << 20;
const MAX_HEAD: usize = 32 << 10;
/// Connections open at once, in all and from one client address.
const MAX_CONNECTIONS: usize = 64;
const MAX_PER_ADDRESS: usize = 8;
/// How long a request's head may take to arrive, and then its body (an upload from a phone).
const HEAD_DEADLINE: Duration = Duration::from_secs(10);
const BODY_DEADLINE: Duration = Duration::from_secs(120);
const SDK_BODY_DEADLINE: Duration = Duration::from_secs(600);
/// How long a request waits for the editor window to answer it.
const REPLY_WAIT: Duration = Duration::from_secs(30);
/// Wrong access codes one client address may send within `WRONG_WINDOW` before its codes are refused until the
/// oldest falls out of the window. Sessions, and every other address, go on.
const MAX_WRONG: usize = 10;
const WRONG_WINDOW: Duration = Duration::from_secs(60);
/// Client addresses whose wrong codes are counted at once; past it, a code from an address not counted is refused.
const MAX_COUNTED: usize = 4096;
/// A session ends after this long without a request; at most this many are kept (the oldest is dropped).
const SESSION_IDLE: Duration = Duration::from_secs(12 * 3600);
const MAX_SESSIONS: usize = 64;

/// RAII guard for a streamed temporary upload file (e.g., `/api/sdk_upload`).
/// Removed automatically when dropped unless ownership is moved out with `take()`.
pub(crate) struct TempUpload(pub(crate) Mutex<Option<PathBuf>>);

impl TempUpload {
    pub(crate) fn new(path: PathBuf) -> Arc<Self> {
        Arc::new(Self(Mutex::new(Some(path))))
    }

    pub(crate) fn take(&self) -> Option<PathBuf> {
        self.0.lock().ok().and_then(|mut g| g.take())
    }
}

impl Drop for TempUpload {
    fn drop(&mut self) {
        if let Ok(mut g) = self.0.lock() {
            if let Some(p) = g.take() {
                let _ = std::fs::remove_file(p);
            }
        }
    }
}

/// A request for the editor, and where its answer goes.
pub(crate) struct WebRequest {
    pub(crate) name: String,
    pub(crate) body: Vec<u8>,
    /// Streamed temporary upload file path (for `/api/sdk_upload`), deleted automatically on drop.
    pub(crate) temp_upload: Option<Arc<TempUpload>>,
    /// The file name an upload came with (percent-encoded by the page).
    pub(crate) file_name: String,
    /// The page asked the person, who agreed that the request may throw away unsaved edits (a file sent up says so
    /// in a header; a JSON request with `discard: true`).
    pub(crate) discard: bool,
    pub(crate) peer: String,
    pub(crate) reply: mpsc::Sender<WebReply>,
    pub(crate) deadline: Instant,
    pub(crate) abandoned: Arc<AtomicBool>,
}

impl WebRequest {
    pub(crate) fn is_stale(&self) -> bool {
        self.abandoned.load(Ordering::Acquire) || Instant::now() >= self.deadline
    }

    #[cfg(test)]
    pub(crate) fn test_req(name: &str, body: Vec<u8>, file_name: &str, discard: bool, reply: mpsc::Sender<WebReply>) -> Self {
        WebRequest {
            name: name.into(),
            body,
            temp_upload: None,
            file_name: file_name.into(),
            discard,
            peer: "test".into(),
            reply,
            deadline: Instant::now() + REPLY_WAIT,
            abandoned: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl Drop for WebRequest {
    fn drop(&mut self) {
        camset_editor::ftpset::wipe_bytes(&mut self.body);
    }
}

pub(crate) struct WebReply {
    pub(crate) status: u16,
    pub(crate) content_type: &'static str,
    pub(crate) body: Vec<u8>,
    /// Sent as a download with this file name.
    pub(crate) download: Option<String>,
    /// Kept by the browser (the fonts, which do not change within a build); everything else is fetched each time.
    pub(crate) keep: bool,
}

impl WebReply {
    pub(crate) fn json(v: Value) -> Self {
        WebReply { status: 200, content_type: "application/json", body: v.to_string().into_bytes(), download: None, keep: false }
    }
    pub(crate) fn error(status: u16, why: &str) -> Self {
        Self::refused(status, why, Value::Null)
    }
    /// A refusal with more for the page beside its reason (`more`'s fields, when it is an object).
    pub(crate) fn refused(status: u16, why: &str, more: Value) -> Self {
        let mut body = json!({ "error": why });
        if let (Some(b), Value::Object(m)) = (body.as_object_mut(), more) {
            b.extend(m);
        }
        WebReply { status, content_type: "application/json", body: body.to_string().into_bytes(), download: None, keep: false }
    }
    /// The answer while the page is being turned off or the editor quits.
    pub(crate) fn closed() -> Self {
        Self::refused(503, "The editor has closed the web page: it was turned off, or the editor quit.", json!({ "closed": true }))
    }
    pub(crate) fn fixed(content_type: &'static str, body: &[u8]) -> Self {
        WebReply { status: 200, content_type, body: body.to_vec(), download: None, keep: false }
    }
    /// One of the fonts egui draws the window with, so the page draws its text the same way.
    pub(crate) fn font(name: &str) -> Self {
        match egui_font(name) {
            [] => WebReply::error(404, "not found"),
            bytes => WebReply { keep: true, ..WebReply::fixed("font/ttf", bytes) },
        }
    }
}

/// A font egui builds in (`FontDefinitions::default()`: "Ubuntu-Light" for text, "Hack" for
/// monospace) as the program carries it; empty when this build has no such font. Their licences are
/// in THIRD_PARTY_LICENSES.html, with the crate that carries them (epaint_default_fonts).
fn egui_font(name: &str) -> &'static [u8] {
    static FONTS: std::sync::OnceLock<std::collections::BTreeMap<String, std::sync::Arc<egui::FontData>>> =
        std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| egui::FontDefinitions::default().font_data)
        .get(name)
        .map_or(&[], |f| f.bytes())
}


/// Where the web server listens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WebBind {
    /// Loopback only (`127.0.0.1`).
    Local,
    /// This computer's detected LAN address (`lan_address()`).
    Lan,
    /// An explicit bind address (for example `0.0.0.0`, `::`, or a specific interface IP).
    Addr(IpAddr),
}

/// The server while the web page is on: the listening thread and the requests it hands over.
/// Dropping it answers the requests still waiting (`WebReply::closed`) and closes the port.
pub(crate) struct WebServer {
    /// The address to open in a browser, e.g. http://192.168.1.20:8642 or https://192.168.1.20:8642
    pub(crate) url: String,
    /// When bound to `0.0.0.0` / `::` and `url` shows a detected LAN address, the loopback address too.
    pub(crate) local_url: Option<String>,
    /// The socket address the server bound to.
    pub(crate) bind_addr: SocketAddr,
    /// The access code, as shown (ABCD-EFGH): new each time the page is turned on, never written to a file.
    pub(crate) code: String,
    /// Open to the network (on this computer's network address or all interfaces), or to this computer only.
    pub(crate) everyone: bool,
    /// True when serving HTTPS (TLS).
    pub(crate) tls: bool,
    /// Active TLS mode (`Off`, `SelfSigned`, or `Custom`).
    pub(crate) tls_mode: super::tls::WebTlsMode,
    /// Short human-readable description of the active TLS certificate.
    pub(crate) tls_summary: Option<String>,
    /// Path to the active TLS certificate file (for "Show certificate file").
    pub(crate) tls_cert_path: Option<PathBuf>,
    stop: Arc<AtomicBool>,
    gate: Arc<Gate>,
    open: Arc<AtomicUsize>,
    pub(crate) requests: mpsc::Receiver<WebRequest>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// Who sent the last request and when (local time stamp).
    pub(crate) last: Option<(String, String)>,
}

/// Why the server did not start.
#[derive(Debug)]
pub(crate) enum StartError {
    /// Open to the network asked, and this computer is on none.
    NoNetwork,
    /// The port could not be opened, and the system's own words for why.
    Port(u16, std::io::Error),
    /// TLS certificate or key could not be loaded or generated.
    Tls(String),
}

impl StartError {
    /// Why, in plain words, with what to do.
    pub(crate) fn words(&self) -> String {
        use std::io::ErrorKind as K;
        match self {
            StartError::NoNetwork => "this computer is on no network now: join one, or choose \"this computer only\".".into(),
            StartError::Port(port, e) => match e.kind() {
                K::AddrInUse => format!("another program is using port {port}: choose another port, or quit that program."),
                K::PermissionDenied => format!("this computer does not let the editor use port {port}: choose another port."),
                K::AddrNotAvailable => "this computer's network address changed as the page started: try again.".into(),
                _ => format!("port {port} could not be opened: try again, or choose another port."),
            },
            StartError::Tls(msg) => msg.clone(),
        }
    }

    /// The system's own words, for Expert mode (`details`); none for a computer on no network.
    pub(crate) fn system_words(&self) -> Option<String> {
        match self {
            StartError::NoNetwork | StartError::Tls(_) => None,
            StartError::Port(port, e) => Some(format!("port {port}: {e}")),
        }
    }
}

/// One open connection: counted in all and for its client address while it lasts.
struct SlotGuard(Arc<AtomicUsize>, Arc<Mutex<HashMap<IpAddr, usize>>>, IpAddr);
impl Drop for SlotGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
        let mut by = self.1.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = by.get_mut(&self.2) {
            *n -= 1;
            if *n == 0 {
                by.remove(&self.2);
            }
        }
    }
}

impl WebServer {
    /// Listen on `port`: on this computer's address on its network (`everyone`), or for this computer only. Each
    /// connection gets its own thread; requests for the editor wake the window (`ctx`).
    #[cfg(test)]
    pub(crate) fn start(port: u16, everyone: bool, code: &str, ctx: egui::Context) -> Result<WebServer, StartError> {
        Self::start_with(port, if everyone { WebBind::Lan } else { WebBind::Local }, code, ctx)
    }

    /// Listen on `port` using an explicit [`WebBind`] target (plain HTTP).
    #[cfg(test)]
    pub(crate) fn start_with(port: u16, bind: WebBind, code: &str, ctx: egui::Context) -> Result<WebServer, StartError> {
        Self::start_with_options(port, bind, super::tls::WebTlsMode::Off, false, code, ctx)
    }

    /// Listen on `port` using an explicit [`WebBind`] target and optional HTTPS/TLS configuration.
    pub(crate) fn start_with_options(
        port: u16,
        bind: WebBind,
        tls_mode: super::tls::WebTlsMode,
        regenerate_self_signed: bool,
        code: &str,
        ctx: egui::Context,
    ) -> Result<WebServer, StartError> {
        let host = match bind {
            WebBind::Local => IpAddr::from([127, 0, 0, 1]),
            WebBind::Lan => lan_address().ok_or(StartError::NoNetwork)?,
            WebBind::Addr(ip) => ip,
        };
        let names = host_names();
        // Validate custom PEM files before grabbing the port.
        let preloaded_custom = if matches!(tls_mode, super::tls::WebTlsMode::Custom { .. }) {
            super::tls::load_tls(&tls_mode, host, lan_address(), &names, false).map_err(StartError::Tls)?
        } else {
            None
        };
        let listener = TcpListener::bind((host, port)).map_err(|e| StartError::Port(port, e))?;
        listener.set_nonblocking(true).map_err(|e| StartError::Port(port, e))?;
        let bound = listener.local_addr().map_err(|e| StartError::Port(port, e))?;
        let loaded_tls = match preloaded_custom {
            Some(t) => Some(t),
            None => super::tls::load_tls(&tls_mode, bound.ip(), lan_address(), &names, regenerate_self_signed)
                .map_err(StartError::Tls)?,
        };
        let tls_cfg = loaded_tls.as_ref().map(|t| t.config.clone());
        let tls = loaded_tls.is_some();
        let tls_summary = loaded_tls.as_ref().map(|t| t.summary.clone());
        let tls_cert_path = loaded_tls.as_ref().map(|t| t.cert_path.clone());
        let scheme = if tls { "https" } else { "http" };
        let (url, local_url) = if bound.ip().is_unspecified() {
            let loop_url = if bound.is_ipv6() {
                format!("{scheme}://[::1]:{}", bound.port())
            } else {
                format!("{scheme}://127.0.0.1:{}", bound.port())
            };
            match lan_address() {
                Some(lan) => (format!("{scheme}://{}", SocketAddr::new(lan, bound.port())), Some(loop_url)),
                None => (loop_url, None),
            }
        } else {
            (format!("{scheme}://{}", SocketAddr::new(bound.ip(), bound.port())), None)
        };
        let everyone = !bound.ip().is_loopback();
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, requests) = mpsc::sync_channel(MAX_CONNECTIONS);
        let mut g = Gate::new_on(code, bound.ip(), bound.port());
        g.tls = tls;
        let gate = Arc::new(g);
        let open = Arc::new(AtomicUsize::new(0));
        let (stop2, gate2, open2) = (stop.clone(), gate.clone(), open.clone());
        let thread = std::thread::Builder::new()
            .name("camset-web-listener".into())
            .spawn(move || {
                let by_address = Arc::new(Mutex::new(HashMap::<IpAddr, usize>::new()));
                while !stop2.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, peer)) => {
                            // a client that holds connections open without finishing them keeps its own slots only;
                            // group IPv6 clients by /64 so multiple privacy addresses cannot exceed MAX_PER_ADDRESS
                            let ip = Gate::counted_as(peer.ip());
                            {
                                let mut by = by_address.lock().unwrap_or_else(|e| e.into_inner());
                                if open2.load(Ordering::Relaxed) >= MAX_CONNECTIONS
                                    || (!Gate::is_loopback_ip(ip) && by.get(&ip).is_some_and(|&n| n >= MAX_PER_ADDRESS))
                                {
                                    continue;
                                }
                                *by.entry(ip).or_default() += 1;
                            }
                            open2.fetch_add(1, Ordering::AcqRel);
                            let guard = SlotGuard(open2.clone(), by_address.clone(), ip);
                            let (tx, ctx, gate, tls_cfg) = (tx.clone(), ctx.clone(), gate2.clone(), tls_cfg.clone());
                            if let Err(e) = std::thread::Builder::new()
                                .name("camset-web-conn".into())
                                .spawn(move || {
                                    let _guard = guard;
                                    let _ = serve(stream, peer, &gate, &tx, &ctx, tls_cfg);
                                })
                            {
                                // Dropping `guard` immediately decrements connection counters on spawn failure.
                                let _ = e;
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(50)),
                        Err(_) => std::thread::sleep(Duration::from_millis(200)),
                    }
                }
            })
            .map_err(|e| StartError::Port(port, e))?;
        Ok(WebServer {
            url,
            local_url,
            bind_addr: bound,
            code: code.to_string(),
            everyone,
            tls,
            tls_mode,
            tls_summary,
            tls_cert_path,
            stop,
            gate,
            open,
            requests,
            thread: Some(thread),
            last: None,
        })
    }

    /// Answer every request waiting for the editor: the page is closing.
    fn say_goodbye(&self) {
        for r in self.requests.try_iter() {
            let _ = r.reply.send(WebReply::closed());
        }
    }
}

impl Drop for WebServer {
    fn drop(&mut self) {
        // goodbye: what waits for the editor, and what comes in from now on, is answered that the page has closed
        self.gate.closing.store(true, Ordering::Relaxed);
        self.say_goodbye();
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        // a moment for those answers to go out before the editor quits
        let t = Instant::now();
        while self.open.load(Ordering::Relaxed) > 0 && t.elapsed() < Duration::from_millis(500) {
            self.say_goodbye();
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// This computer's address on the network its default route goes out on (no packet is sent:
/// connecting a UDP socket only picks the route).
pub(super) fn lan_address() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified())
}

/// A new access code: eight letters and digits that cannot be mistaken for each other, as ABCD-EFGH.
pub(crate) fn new_code() -> String {
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut x = camset_editor::ftpset::random_bytes::<8>().iter().fold(0u64, |a, &b| a << 8 | u64::from(b));
    let mut out = String::new();
    for i in 0..8 {
        if i == 4 {
            out.push('-');
        }
        out.push(LETTERS[(x & 31) as usize] as char);
        x >>= 5;
    }
    out
}

/// A session token: 128 bits as hex.
fn new_token() -> String {
    camset_editor::ftpset::random_bytes::<16>().iter().map(|b| format!("{b:02x}")).collect()
}

/// Expand raw OS host names into deduplicated lowercase match forms (stripping `.local` / `.localdomain`).
fn expand_host_names(raw: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    let mut push = |s: String| {
        if !s.is_empty() && !names.contains(&s) {
            names.push(s);
        }
    };
    for entry in raw {
        let name = entry.trim().trim_end_matches('.').to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        let short = name
            .strip_suffix(".local")
            .or_else(|| name.strip_suffix(".localdomain"))
            .unwrap_or(&name)
            .to_string();
        push(name);
        if !short.is_empty() {
            push(format!("{short}.local"));
            push(short);
        }
    }
    names
}

/// Extract `LocalHostName` and `HostName` from macOS's XML `/Library/Preferences/SystemConfiguration/preferences.plist`.
#[cfg(any(target_os = "macos", test))]
fn macos_plist_host_names(xml: &str) -> Vec<String> {
    let scope = xml
        .split_once("<key>HostNames</key>")
        .and_then(|(_, rest)| rest.split_once("</dict>"))
        .map_or(xml, |(dict, _)| dict);
    let mut out = Vec::new();
    for key in ["LocalHostName", "HostName"] {
        let tag = format!("<key>{key}</key>");
        if let Some(val) = scope
            .split_once(&tag)
            .and_then(|(_, rest)| rest.split_once('<'))
            .and_then(|(_, rest)| rest.strip_prefix("string>"))
            .and_then(|rest| rest.split_once("</string>"))
            .map(|(v, _)| v.trim())
            .filter(|v| !v.is_empty() && v.len() <= 253 && v.chars().all(|c| !c.is_control()))
        {
            out.push(val.to_string());
        }
    }
    out
}

/// This computer's own names, as a browser on the network may reach it ("studio", "studio.local"), lower case.
pub(super) fn host_names() -> Vec<String> {
    let mut raw = Vec::new();
    #[cfg(unix)]
    {
        let mut buf = [0u8; 256];
        // SAFETY: gethostname writes at most buf.len() bytes into buf
        let ok = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } == 0;
        if ok {
            raw.push(String::from_utf8_lossy(&buf[..buf.iter().position(|&b| b == 0).unwrap_or(buf.len())]).to_string());
        }
    }
    #[cfg(not(unix))]
    if let Ok(n) = std::env::var("COMPUTERNAME") {
        raw.push(n);
    }
    #[cfg(target_os = "macos")]
    if let Ok(xml) = std::fs::read_to_string("/Library/Preferences/SystemConfiguration/preferences.plist") {
        raw.extend(macos_plist_host_names(&xml));
    }
    expand_host_names(&raw)
}

/// What the server thread checks before a request reaches the editor: where it was sent (`Host`), which page sent
/// it (`Origin`), and who sent it: a session, or the access code, whose wrong guesses are counted per client address.
pub(super) struct Gate {
    /// The access code as compared (`normal_code`).
    code: String,
    port: u16,
    bound: Option<IpAddr>,
    names: Vec<String>,
    sessions: Mutex<HashMap<String, Instant>>,
    wrong: Mutex<HashMap<IpAddr, Vec<Instant>>>,
    /// `SESSION_IDLE` and `WRONG_WINDOW` (shorter in the tests).
    session_idle: Duration,
    wrong_window: Duration,
    /// True when serving HTTPS (Origin must match `https://`).
    tls: bool,
    /// The page is being turned off, or the editor quits.
    closing: AtomicBool,
}

impl Gate {
    fn new(code: &str, port: u16) -> Gate {
        Gate { code: normal_code(code), port, bound: None, names: host_names(), sessions: Mutex::default(), wrong: Mutex::default(),
               session_idle: SESSION_IDLE, wrong_window: WRONG_WINDOW, tls: false, closing: AtomicBool::new(false) }
    }

    fn new_on(code: &str, bound: IpAddr, port: u16) -> Gate {
        Gate { bound: Some(bound), ..Gate::new(code, port) }
    }

    fn normal_ip(ip: IpAddr) -> IpAddr {
        match ip {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
            v4 => v4,
        }
    }

    fn local_ip(ip: IpAddr) -> bool {
        match Self::normal_ip(ip) {
            IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || (v4.octets()[0] == 100 && (v4.octets()[1] & 0xc0) == 64),
            IpAddr::V6(v6) => v6.is_unicast_link_local() || (v6.octets()[0] & 0xfe) == 0xfc,
        }
    }

    pub(crate) fn is_loopback_ip(ip: IpAddr) -> bool {
        Self::normal_ip(ip).is_loopback()
    }

    /// The request was sent to this server: to a loopback name or address (any port: an SSH tunnel may forward
    /// another), or with this server's port to this server's bound/local address or this computer's name. A site that
    /// has its own name point at this computer (DNS rebinding) sends its own name, and a public IP is refused.
    fn host_ok(&self, host: &str, peer: IpAddr) -> bool {
        let host = host.trim().to_ascii_lowercase();
        let (name, port) = match host.rsplit_once(':') {
            Some((n, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && (n.starts_with('[') || !n.contains(':')) => (n, p.parse::<u16>().ok()),
            _ => (host.as_str(), None),
        };
        let bare = name.trim_start_matches('[').trim_end_matches(']');
        let ip = bare.parse::<IpAddr>().ok().map(Self::normal_ip);
        if bare == "localhost" || ip.is_some_and(|ip| ip.is_loopback()) {
            return Self::is_loopback_ip(peer);
        }
        if self.bound.is_some_and(|b| Self::normal_ip(b).is_loopback()) {
            return false;
        }
        if !(Self::is_loopback_ip(peer) || Self::local_ip(peer)) {
            return false;
        }
        port == Some(self.port) && match ip {
            Some(ip) => match self.bound.map(Self::normal_ip).filter(|b| !b.is_unspecified()) {
                Some(bound) => ip == bound,
                None => Self::local_ip(ip),
            },
            None => self.names.iter().any(|n| n == bare),
        }
    }

    /// The client address wrong codes are counted under: its IPv6 network (the first 64 bits), so one client cannot
    /// spread its guesses over the addresses of its own network.
    fn counted_as(ip: IpAddr) -> IpAddr {
        match ip {
            IpAddr::V6(v6) if v6.to_ipv4_mapped().is_none() => {
                let s = v6.segments();
                IpAddr::from([s[0], s[1], s[2], s[3], 0, 0, 0, 0])
            }
            IpAddr::V6(v6) => IpAddr::V4(v6.to_ipv4_mapped().unwrap_or(std::net::Ipv4Addr::UNSPECIFIED)),
            v4 => v4,
        }
    }

    /// The access code given, checked: wrong ones count for the client address for `WRONG_WINDOW`; while it has sent
    /// `MAX_WRONG`, its codes are not compared at all (429). Every other address, and every session, goes on.
    fn check_code(&self, given: &str, ip: IpAddr) -> Result<(), WebReply> {
        if given.trim().is_empty() {
            return Err(WebReply::error(401, "Enter the access code shown in the editor: Settings > Camera support & web page > Web page for a phone or tablet."));
        }
        let who = Self::counted_as(ip);
        let mut wrong = self.wrong.lock().unwrap_or_else(|e| e.into_inner());
        wrong.retain(|_, times| {
            times.retain(|t| t.elapsed() < self.wrong_window);
            !times.is_empty()
        });
        let counted = wrong.contains_key(&who);
        if wrong.get(&who).is_some_and(|t| t.len() >= MAX_WRONG) || (!counted && wrong.len() >= MAX_COUNTED) {
            return Err(WebReply::error(429, "Too many wrong access codes from this device: it can try again in a minute."));
        }
        if code_ok(given, &self.code) {
            return Ok(());
        }
        wrong.entry(who).or_default().push(Instant::now());
        Err(WebReply::error(401, "That is not the access code. It is shown in the editor: Settings > Camera support & web page > Web page for a phone or tablet."))
    }

    /// Exchange the access code for a session.
    fn login(&self, code: &str, ip: IpAddr) -> WebReply {
        if let Err(r) = self.check_code(code, ip) {
            return r;
        }
        let token = new_token();
        let mut s = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        s.retain(|_, used| used.elapsed() < self.session_idle);
        while s.len() >= MAX_SESSIONS {
            let Some(oldest) = s.iter().min_by_key(|(_, used)| **used).map(|(t, _)| t.clone()) else { break };
            s.remove(&oldest);
        }
        s.insert(token.clone(), Instant::now());
        WebReply::json(json!({ "session": token, "idle_hours": self.session_idle.as_secs() / 3600 }))
    }

    /// End the session the request carries.
    fn logout(&self, token: &str) -> WebReply {
        self.sessions.lock().unwrap_or_else(|e| e.into_inner()).remove(token.trim());
        WebReply::json(json!({ "ok": true }))
    }

    /// Whether a request for the editor may go on: a session that has not ended (its time starts again), else the
    /// access code itself.
    fn admit(&self, req: &Request, ip: IpAddr) -> Result<(), WebReply> {
        let token = req.header("x-camset-session").trim();
        if !token.is_empty() {
            let mut s = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
            return match s.get_mut(token) {
                Some(used) if used.elapsed() < self.session_idle => {
                    *used = Instant::now();
                    Ok(())
                }
                _ => {
                    s.remove(token);
                    Err(WebReply::refused(401, "This page's session has ended: enter the access code again.", json!({ "session": "ended" })))
                }
            };
        }
        self.check_code(req.header("x-camset-code"), ip)
    }
}

/// A code as typed: case, spaces and dashes do not matter.
fn normal_code(c: &str) -> String {
    c.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect()
}

fn code_ok(given: &str, code: &str) -> bool {
    let given = normal_code(given);
    // compare every byte, so the time taken does not tell how much of a guess was right
    !code.is_empty() && given.len() == code.len() && given.bytes().zip(code.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|(k, _)| k == name).map_or("", |(_, v)| v.as_str())
    }
}

enum WebStream {
    Plain(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ServerConnection, TcpStream>>),
}

impl WebStream {
    fn set_read_timeout(&mut self, dur: Option<Duration>) -> std::io::Result<()> {
        match self {
            WebStream::Plain(s) => s.set_read_timeout(dur),
            WebStream::Tls(s) => s.sock.set_read_timeout(dur),
        }
    }

    fn finish(&mut self) -> std::io::Result<()> {
        match self {
            WebStream::Plain(s) => {
                s.flush()?;
                s.shutdown(std::net::Shutdown::Write)
            }
            WebStream::Tls(s) => {
                s.conn.send_close_notify();
                s.flush()?;
                s.sock.shutdown(std::net::Shutdown::Write)
            }
        }
    }
}

impl Read for WebStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            WebStream::Plain(s) => s.read(buf),
            WebStream::Tls(s) => s.read(buf),
        }
    }
}

impl Write for WebStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            WebStream::Plain(s) => s.write(buf),
            WebStream::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            WebStream::Plain(s) => s.flush(),
            WebStream::Tls(s) => s.flush(),
        }
    }
}

fn write_https_redirect(s: &mut WebStream, host: &str, path: &str) -> std::io::Result<()> {
    let clean_path = if path.starts_with('/') && !path.contains(['\r', '\n']) { path } else { "/" };
    let target = format!("https://{}{clean_path}", host.trim());
    let head = format!(
        "HTTP/1.1 308 Permanent Redirect\r\nLocation: {target}\r\nContent-Length: 0\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n"
    );
    s.write_all(head.as_bytes())?;
    s.finish()
}

fn serve(
    stream: TcpStream,
    peer: SocketAddr,
    gate: &Gate,
    tx: &mpsc::SyncSender<WebRequest>,
    ctx: &egui::Context,
    tls_cfg: Option<Arc<rustls::ServerConfig>>,
) -> std::io::Result<()> {
    // an accepted socket can inherit the listener's non-blocking mode
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let mut stream = if let Some(cfg) = tls_cfg {
        stream.set_read_timeout(Some(HEAD_DEADLINE))?;
        let mut first = [0u8; 1];
        if matches!(stream.peek(&mut first), Ok(1)) && first[0] != 0x16 {
            let mut plain = WebStream::Plain(stream);
            if let Ok((req, _, _)) = read_head(&mut plain) {
                let host = req.header("host");
                if gate.host_ok(host, peer.ip()) && matches!(req.method.as_str(), "GET" | "HEAD") {
                    return write_https_redirect(&mut plain, host, &req.path);
                }
            }
            let reply = WebReply::error(400, "This port speaks HTTPS: open https:// instead of http://.");
            return write_reply(plain, &reply);
        }
        let conn = rustls::ServerConnection::new(cfg).map_err(std::io::Error::other)?;
        WebStream::Tls(Box::new(rustls::StreamOwned::new(conn, stream)))
    } else {
        WebStream::Plain(stream)
    };
    let reply = match read_head(&mut stream) {
        Ok((mut req, extra, len)) => match check_head(&req, peer, gate, len) {
            Ready::Reply(reply) => reply,
            Ready::Api { name } => {
                if len > 0 && req.header("expect").eq_ignore_ascii_case("100-continue") {
                    stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
                    stream.flush()?;
                }
                if name == "sdk_upload" {
                    if len == 0 {
                        WebReply::error(400, "Choose a Sony SDK .zip file to upload.")
                    } else {
                        match stream_sdk_upload(&mut stream, extra, len) {
                            Ok(tmp_path) => dispatch(name, req, Some(TempUpload::new(tmp_path)), peer, gate, tx, ctx),
                            Err((status, why)) => WebReply::error(status, &why),
                        }
                    }
                } else {
                    match read_body(&mut stream, extra, len) {
                        Ok(body) => {
                            req.body = body;
                            dispatch(name, req, None, peer, gate, tx, ctx)
                        }
                        Err((status, why)) => WebReply::error(status, &why),
                    }
                }
            }
        },
        Err((status, why)) => WebReply::error(status, &why),
    };
    write_reply(stream, &reply)
}

/// Wait for the next bytes until `until` at most: a request that trickles in does not hold its connection for long.
fn read_by(s: &mut WebStream, buf: &mut [u8], until: Instant) -> Result<usize, String> {
    let left = until.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err("the request took too long to arrive".into());
    }
    s.set_read_timeout(Some(left)).map_err(|e| e.to_string())?;
    s.read(buf).map_err(|e| e.to_string())
}

fn read_head(s: &mut WebStream) -> Result<(Request, Vec<u8>, usize), (u16, String)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 16 << 10];
    let head_by = Instant::now() + HEAD_DEADLINE;
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            if i > MAX_HEAD {
                return Err((400, "request head too long".into()));
            }
            break i;
        }
        if buf.len() > MAX_HEAD {
            return Err((400, "request head too long".into()));
        }
        let n = read_by(s, &mut chunk, head_by).map_err(|e| (400, e))?;
        if n == 0 {
            return Err((400, "connection closed".into()));
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let method = first.next().unwrap_or("").to_string();
    let path = first.next().unwrap_or("/").split('?').next().unwrap_or("/").to_string();
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    let req = Request { method, path, headers, body: Vec::new() };
    if req.headers.iter().filter(|(k, _)| k == "host").count() > 1 {
        return Err((400, "duplicate Host header".into()));
    }
    if req.headers.iter().any(|(k, _)| k == "transfer-encoding") {
        return Err((400, "send the body with a Content-Length".into()));
    }
    let mut content_len: Option<usize> = None;
    for (k, v) in &req.headers {
        if k != "content-length" {
            continue;
        }
        if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
            return Err((400, "invalid Content-Length".into()));
        }
        let n = v.parse::<usize>().map_err(|_| (400, "invalid Content-Length".into()))?;
        if content_len.is_some_and(|prev| prev != n) {
            return Err((400, "conflicting Content-Length".into()));
        }
        content_len = Some(n);
    }
    let len = content_len.unwrap_or(0);
    Ok((req, buf[head_end + 4..].to_vec(), len))
}

fn open_temp_upload_file() -> Result<(PathBuf, std::fs::File), (u16, String)> {
    static NEXT_UPLOAD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let dir = crate::camera::sdk_setup::managed_camera_link_dir(&camset_editor::schema::config_dir()).join("uploads");
    std::fs::create_dir_all(&dir).map_err(|e| (500, format!("Could not prepare upload folder: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    let id = NEXT_UPLOAD.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("sdk_upload_{}_{id}.zip", std::process::id()));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        opts.mode(0o600);
    }
    let file = opts.open(&path).map_err(|e| (500, format!("Could not create temporary upload file: {e}")))?;
    Ok((path, file))
}

fn stream_sdk_upload(s: &mut WebStream, extra: Vec<u8>, len: usize) -> Result<PathBuf, (u16, String)> {
    let (path, mut file) = open_temp_upload_file()?;
    let result = (|| -> Result<(), (u16, String)> {
        let mut written = 0usize;
        if !extra.is_empty() {
            let take = extra.len().min(len);
            file.write_all(&extra[..take]).map_err(|e| (500, format!("Could not write uploaded SDK archive: {e}")))?;
            written += take;
        }
        let mut chunk = [0u8; 64 << 10];
        let body_by = Instant::now() + SDK_BODY_DEADLINE;
        while written < len {
            let want = chunk.len().min(len - written);
            let n = read_by(s, &mut chunk[..want], body_by).map_err(|e| (400, e))?;
            if n == 0 {
                return Err((400, "request cut short".into()));
            }
            file.write_all(&chunk[..n]).map_err(|e| (500, format!("Could not write uploaded SDK archive: {e}")))?;
            written += n;
        }
        file.flush().map_err(|e| (500, format!("Could not finish uploaded SDK archive: {e}")))?;
        Ok(())
    })();
    if let Err(err) = result {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return Err(err);
    }
    Ok(path)
}

fn read_body(s: &mut WebStream, mut body: Vec<u8>, len: usize) -> Result<Vec<u8>, (u16, String)> {
    if body.len() >= len {
        body.truncate(len);
        return Ok(body);
    }
    let mut chunk = [0u8; 16 << 10];
    let body_by = Instant::now() + BODY_DEADLINE;
    while body.len() < len {
        let n = read_by(s, &mut chunk, body_by).map_err(|e| (400, e))?;
        if n == 0 {
            return Err((400, "request cut short".into()));
        }
        let take = n.min(len - body.len());
        body.extend_from_slice(&chunk[..take]);
    }
    body.truncate(len);
    Ok(body)
}

enum Ready {
    Reply(WebReply),
    Api { name: String },
}

/// Check `Host`, `Origin`, route, authentication (`gate.admit`), and body-size limit before sending `100 Continue` or
/// reading a request body.
fn check_head(req: &Request, peer: SocketAddr, gate: &Gate, body_len: usize) -> Ready {
    let host = req.header("host");
    if !gate.host_ok(host, peer.ip()) {
        return Ready::Reply(WebReply::error(403, "Open the page at the address the editor shows."));
    }
    let origin = req.header("origin");
    let scheme = if gate.tls { "https" } else { "http" };
    let same_origin = origin.is_empty() || origin.eq_ignore_ascii_case(&format!("{scheme}://{}", host.trim()));
    let cross_site = req.header("sec-fetch-site").eq_ignore_ascii_case("cross-site");
    let small = body_len > 1024;
    if cross_site && (req.method == "POST" || (req.method == "GET" && req.path != "/" && req.path != "/index.html")) {
        return Ready::Reply(WebReply::error(403, "Only the editor's own page may send it requests."));
    }
    match (req.method.as_str(), req.path.as_str()) {
        ("POST", p) if p.starts_with("/api/") && !same_origin => Ready::Reply(WebReply::error(403, "Only the editor's own page may send it requests.")),
        ("POST", "/api/login") if small => Ready::Reply(WebReply::error(413, "request too large")),
        ("POST", "/api/login") => Ready::Reply(gate.login(req.header("x-camset-code"), peer.ip())),
        ("POST", "/api/logout") if small => Ready::Reply(WebReply::error(413, "request too large")),
        ("POST", "/api/logout") => Ready::Reply(gate.logout(req.header("x-camset-session"))),
        ("POST", p) if p.starts_with("/api/") => {
            if let Err(refused) = gate.admit(req, peer.ip()) {
                return Ready::Reply(refused);
            }
            if gate.closing.load(Ordering::Relaxed) {
                return Ready::Reply(WebReply::closed());
            }
            let limit = if p == "/api/sdk_upload" { MAX_SDK_UPLOAD_BODY } else { MAX_BODY };
            if body_len > limit {
                return Ready::Reply(WebReply::error(413, "request too large"));
            }
            Ready::Api { name: p["/api/".len()..].to_string() }
        }
        _ if small => Ready::Reply(WebReply::error(413, "request too large")),
        ("GET", "/" | "/index.html") => Ready::Reply(WebReply::fixed("text/html; charset=utf-8", PAGE.as_bytes())),
        ("GET", "/themes.css") => Ready::Reply(WebReply::fixed("text/css; charset=utf-8", crate::tone::web_themes_css().as_bytes())),
        ("GET", "/js/themes.js") => Ready::Reply(WebReply::fixed("text/javascript; charset=utf-8", crate::tone::web_themes_js().as_bytes())),
        ("GET", p) if SCRIPTS.iter().any(|(path, _)| *path == p) => {
            let body = SCRIPTS.iter().find(|(path, _)| *path == p).expect("checked").1;
            Ready::Reply(WebReply::fixed("text/javascript; charset=utf-8", body.as_bytes()))
        }
        ("GET", "/icon.png") => Ready::Reply(WebReply::fixed("image/png", ICON)),
        ("GET", "/font-inter.ttf") => Ready::Reply(WebReply { keep: true, ..WebReply::fixed("font/ttf", crate::INTER_REGULAR_TTF) }),
        ("GET", "/font-ubuntu.ttf") => Ready::Reply(WebReply::font("Ubuntu-Light")),
        ("GET", "/font-hack.ttf") => Ready::Reply(WebReply::font("Hack")),
        ("GET", "/font-noto-emoji.ttf") => Ready::Reply(WebReply::font("NotoEmoji-Regular")),
        ("GET", "/font-icons.ttf") => Ready::Reply(WebReply::font("emoji-icon-font")),
        ("GET", _) => Ready::Reply(WebReply::error(404, "not found")),
        _ => Ready::Reply(WebReply::error(405, "not allowed")),
    }
}

fn dispatch(name: String, req: Request, temp_upload: Option<Arc<TempUpload>>, peer: SocketAddr, gate: &Gate, tx: &mpsc::SyncSender<WebRequest>, ctx: &egui::Context) -> WebReply {
    let (reply, answer) = mpsc::channel();
    let discard = req.header("x-camset-discard") == "1";
    let deadline = Instant::now() + REPLY_WAIT;
    let abandoned = Arc::new(AtomicBool::new(false));
    let r = WebRequest {
        name,
        file_name: req.header("x-file-name").to_string(),
        discard,
        body: req.body,
        temp_upload,
        peer: peer.ip().to_string(),
        reply,
        deadline,
        abandoned: abandoned.clone(),
    };
    match tx.try_send(r) {
        Ok(()) => {}
        Err(mpsc::TrySendError::Full(_)) => {
            return WebReply::error(503, "The editor is busy with other requests. Try again in a moment.");
        }
        Err(mpsc::TrySendError::Disconnected(_)) => return WebReply::closed(),
    }
    ctx.request_repaint();
    answer.recv_timeout(REPLY_WAIT).unwrap_or_else(|_| {
        abandoned.store(true, Ordering::Release);
        if gate.closing.load(Ordering::Relaxed) { WebReply::closed() } else { WebReply::error(503, "The editor did not answer. Is its window still open?") }
    })
}

/// The page and its files are served here; API requests go to the editor once the gate lets them through. Every
/// request must be sent to this server (`Gate::host_ok`); a request for the editor that a page sent must come from
/// this server's own page (`Origin`, when present). No CORS header is ever sent, so no other site may read an answer.
#[cfg(test)]
fn route(req: Request, peer: SocketAddr, gate: &Gate, tx: &mpsc::SyncSender<WebRequest>, ctx: &egui::Context) -> WebReply {
    match check_head(&req, peer, gate, req.body.len()) {
        Ready::Reply(reply) => reply,
        Ready::Api { name } => {
            let mut req = req;
            let temp = if name == "sdk_upload" && !req.body.is_empty() {
                let Ok((p, mut f)) = open_temp_upload_file() else {
                    return WebReply::error(500, "Could not create temporary upload file.");
                };
                if f.write_all(&req.body).is_err() {
                    let _ = std::fs::remove_file(&p);
                    return WebReply::error(500, "Could not write uploaded SDK archive.");
                }
                req.body.clear();
                Some(TempUpload::new(p))
            } else {
                None
            };
            dispatch(name, req, temp, peer, gate, tx, ctx)
        }
    }
}

/// The reason phrase of a status line, for every status the server and the answers send.
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "",
    }
}

fn write_reply(mut s: WebStream, r: &WebReply) -> std::io::Result<()> {
    let reason = reason(r.status);
    let cache = if r.keep { "public, max-age=31536000" } else { "no-store" };
    let mut head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: {cache}\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\n\
         Cross-Origin-Resource-Policy: same-origin\r\n\
         Content-Security-Policy: default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\n",
        r.status, r.content_type, r.body.len()
    );
    if let Some(name) = &r.download {
        head += &format!("Content-Disposition: attachment; filename=\"{name}\"\r\n");
    }
    head += "\r\n";
    s.write_all(head.as_bytes())?;
    s.write_all(&r.body)?;
    s.finish()
}

/// Only letters, digits, dots, dashes and underscores, for a file name; dot-only names and Windows DOS device names become empty.
pub(crate) fn safe_name(name: &str) -> String {
    let out: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).take(64).collect();
    let trimmed = out.trim_end_matches(['.', ' ']).to_string();
    if trimmed.is_empty()
        || trimmed.chars().all(|c| c == '.')
        || camset_editor::schema::is_windows_reserved_stem(&trimmed)
    {
        String::new()
    } else {
        trimmed
    }
}

/// A file's name without its folders, for a reply: the page is told no path on the editor's computer. A text that
/// is not a path ("built-in") stays as it is.
pub(crate) fn file_name_of(p: &str) -> String {
    Path::new(p).file_name().map_or_else(|| p.to_string(), |n| n.to_string_lossy().to_string())
}

fn is_ipv6_token(raw: &str) -> bool {
    let bare = raw.split('%').next().unwrap_or(raw);
    (bare.contains("::") || bare.bytes().filter(|&c| c == b':').count() >= 3)
        && bare.parse::<std::net::Ipv6Addr>().is_ok()
}

/// `text` without network addresses: an IPv4 or IPv6 address reads "(its address)" and a MAC address "(its MAC address)".
/// The desktop's status line may name the camera's; the page's never does.
pub(crate) fn without_addresses(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut i, mut kept) = (0, 0);
    // a run of the characters an address is written with, not inside a longer word or number
    let edge = |j: usize| j >= b.len() || !(b[j].is_ascii_alphanumeric() || b[j] == b'.' || b[j] == b':' || b[j] == b'-');
    while i < b.len() {
        if b[i] == b'[' && (i == 0 || edge(i - 1)) {
            if let Some(rel_close) = b[i + 1..].iter().take(64).position(|&c| c == b']') {
                let close = i + 1 + rel_close;
                let inner = &text[i + 1..close];
                let mut end = close + 1;
                if b.get(end) == Some(&b':') {
                    let mut p = end + 1;
                    while p < b.len() && b[p].is_ascii_digit() {
                        p += 1;
                    }
                    if p > end + 1 {
                        end = p;
                    }
                }
                if is_ipv6_token(inner) && edge(end) {
                    out.push_str(&text[kept..i]);
                    out.push_str("(its address)");
                    kept = end;
                    i = end;
                    continue;
                }
            }
        }
        if (i == 0 || edge(i - 1)) && (b[i].is_ascii_hexdigit() || b[i] == b':') {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_hexdigit() || b[j] == b'.' || b[j] == b':' || b[j] == b'-' || b[j] == b'%') {
                j += 1;
            }
            // a sentence may end right after it
            let mut end = j;
            while end > i && matches!(b[end - 1], b'.' | b':' | b'-' | b'%') && !text[i..end].ends_with("::") {
                end -= 1;
            }
            let word = &text[i..end];
            // with or without a port after it
            let host = match word.split_once(':') {
                Some((h, port)) if !port.is_empty() && port.bytes().all(|c| c.is_ascii_digit()) && !h.contains(':') => h,
                _ => word,
            };
            let ipv4 = host.split('.').count() == 4 && host.split('.').all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|c| c.is_ascii_digit()));
            let ipv6 = is_ipv6_token(word);
            let mac = !ipv6 && [':', '-'].iter().any(|&sep| word.split(sep).count() == 6 && word.split(sep).all(|p| p.len() == 2 && p.bytes().all(|c| c.is_ascii_hexdigit())));
            if (ipv4 || ipv6 || mac) && edge(j) {
                out.push_str(&text[kept..i]);
                out.push_str(if ipv4 || ipv6 { "(its address)" } else { "(its MAC address)" });
                kept = end;
            }
            i = j.max(i + 1);
            continue;
        }
        i += 1;
    }
    out.push_str(&text[kept..]);
    out
}

/// A reply's body as JSON (Null when it is not JSON), for the tests of the server and of the answers.
#[cfg(test)]
pub(crate) fn body(r: &WebReply) -> Value {
    serde_json::from_slice(&r.body).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        let c = new_code();
        assert_eq!(c.len(), 9);
        assert_eq!(&c[4..5], "-");
        assert!(c.chars().all(|ch| ch == '-' || "ABCDEFGHJKLMNPQRSTUVWXYZ23456789".contains(ch)));
        assert_ne!(new_code(), c);
        let n = normal_code(&c);
        assert!(code_ok(&c, &n));
        assert!(code_ok(&c.to_lowercase().replace('-', " "), &n));
        assert!(!code_ok("", &n));
        assert!(!code_ok(&c[..8], &n));
        assert!(!code_ok("anything", ""));
    }

    #[test]
    fn names_and_escapes() {
        assert_eq!(percent_decode("CAM%20SET%2B1.DAT"), "CAM SET+1.DAT");
        assert_eq!(percent_decode("50%"), "50%");
        assert_eq!(safe_name("../../etc/pass wd.DAT"), ".._.._etc_pass_wd.DAT");
        assert_eq!(safe_name("."), "");
        assert_eq!(safe_name(".."), "");
        assert_eq!(safe_name("..."), "");
    }

    fn get(path: &str) -> WebReply {
        let req = Request { method: "GET".into(), path: path.into(), headers: vec![("host".into(), "127.0.0.1:8642".into())], body: Vec::new() };
        let (tx, _rx) = mpsc::sync_channel(8);
        route(req, "127.0.0.1:1".parse().unwrap(), &Gate::new("CODE-WORD", 8642), &tx, &egui::Context::default())
    }

    /// A request for the editor as a browser sends it, through the gate only (nothing answers for the editor: a
    /// request let through gets the "did not answer" 503 at once, its channel being closed).
    fn post(gate: &Gate, from: &str, path: &str, headers: &[(&str, &str)]) -> WebReply {
        let mut h: Vec<(String, String)> = vec![("host".into(), "192.168.1.20:8642".into())];
        for (k, v) in headers {
            h.retain(|(name, _)| name != k);
            h.push((k.to_string(), v.to_string()));
        }
        let req = Request { method: "POST".into(), path: path.into(), headers: h, body: b"{}".to_vec() };
        let (tx, rx) = mpsc::sync_channel(8);
        drop(rx);
        route(req, format!("{from}:50000").parse().unwrap(), gate, &tx, &egui::Context::default())
    }

    /// Only requests sent to this server are answered: to its address with its port, to this computer's name, or to
    /// a loopback name with any port (an SSH tunnel); a site's own name (DNS rebinding) is refused, and so is a
    /// request for the editor from another site's page.
    #[test]
    fn host_and_origin() {
        let lo_peer: IpAddr = "127.0.0.1".parse().unwrap();
        let lan_peer: IpAddr = "192.168.1.77".parse().unwrap();
        let mut gate = Gate::new("ABCD-EFGH", 8642);
        gate.names = vec!["studio".into(), "studio.local".into()];
        for ok in ["192.168.1.20:8642", "studio.local:8642", "STUDIO:8642", "[fe80::1]:8642"] {
            assert!(gate.host_ok(ok, lan_peer), "{ok}");
        }
        for ok in ["localhost:9000", "127.0.0.1:1234", "[::1]:8642", "localhost"] {
            assert!(gate.host_ok(ok, lo_peer), "{ok}");
            assert!(!gate.host_ok(ok, lan_peer), "remote peer must not spoof loopback {ok}");
        }
        for bad in ["", "evil.example:8642", "studio.local:8000", "192.168.1.20:80", "192.168.1.20", "studio.local", "localhost.evil.example:8642", "8.8.8.8:8642", "[2001:4860:4860::8888]:8642"] {
            assert!(!gate.host_ok(bad, lan_peer), "{bad}");
        }
        let loop_gate = Gate::new_on("ABCD-EFGH", "127.0.0.1".parse().unwrap(), 8642);
        assert!(loop_gate.host_ok("127.0.0.1:8642", lo_peer) && loop_gate.host_ok("localhost:9000", lo_peer));
        assert!(!loop_gate.host_ok("localhost:9000", lan_peer));
        assert!(!loop_gate.host_ok("192.168.1.20:8642", lan_peer) && !loop_gate.host_ok("8.8.8.8:8642", lan_peer));
        let mut lan_gate = Gate::new_on("ABCD-EFGH", "192.168.1.20".parse().unwrap(), 8642);
        lan_gate.names = vec!["studio.local".into()];
        assert!(lan_gate.host_ok("192.168.1.20:8642", lan_peer) && lan_gate.host_ok("[::ffff:192.168.1.20]:8642", lan_peer) && lan_gate.host_ok("studio.local:8642", lan_peer));
        assert!(!lan_gate.host_ok("192.168.1.77:8642", lan_peer) && !lan_gate.host_ok("8.8.8.8:8642", lan_peer));
        let all_gate = Gate::new_on("ABCD-EFGH", "0.0.0.0".parse().unwrap(), 8642);
        assert!(all_gate.host_ok("127.0.0.1:8642", lo_peer) && all_gate.host_ok("localhost:9999", lo_peer));
        assert!(!all_gate.host_ok("localhost:9999", lan_peer) && !all_gate.host_ok("127.0.0.1:8642", lan_peer));
        assert!(all_gate.host_ok("192.168.1.20:8642", lan_peer) && all_gate.host_ok("192.168.1.77:8642", lan_peer));
        assert!(!all_gate.host_ok("evil.example:8642", lan_peer) && !all_gate.host_ok("8.8.8.8:8642", lan_peer));
        assert_eq!(post(&all_gate, "192.168.1.77", "/api/state", &[("host", "localhost:8642"), ("x-camset-code", "ABCD-EFGH")]).status, 403);
        assert_eq!(post(&all_gate, "192.168.1.77", "/api/state", &[("host", "127.0.0.1:8642"), ("x-camset-code", "ABCD-EFGH")]).status, 403);
        assert_eq!(post(&gate, "192.168.1.77", "/api/state", &[("host", "evil.example:8642"), ("x-camset-code", "ABCD-EFGH")]).status, 403);
        let cross = post(&gate, "192.168.1.77", "/api/login", &[("origin", "http://evil.example"), ("x-camset-code", "ABCD-EFGH")]);
        assert_eq!(cross.status, 403);
        let own = post(&gate, "192.168.1.77", "/api/login", &[("origin", "http://192.168.1.20:8642"), ("x-camset-code", "ABCD-EFGH")]);
        assert_eq!(own.status, 200);
        assert!(gate.wrong.lock().unwrap().is_empty(), "refused before any code is looked at");
    }

    #[test]
    fn expand_host_names_handles_localdomain_and_bonjour() {
        let names = expand_host_names(&["Mac.localdomain".into(), "studio-mac".into()]);
        for want in ["mac.localdomain", "mac.local", "mac", "studio-mac", "studio-mac.local"] {
            assert!(names.iter().any(|n| n == want), "missing {want} in {names:?}");
        }
        let mut gate = Gate::new_on("ABCD-EFGH", "0.0.0.0".parse().unwrap(), 8642);
        gate.names = names;
        assert!(gate.host_ok("studio-mac.local:8642", "192.168.1.50".parse().unwrap()));
        let plist = "<plist><dict><key>System</key><dict><key>Network</key><dict><key>HostNames</key><dict>\n\t<key>LocalHostName</key>\n\t<string>studio-mac</string>\n\t<key>HostName</key>\n\t<string>studio-box.local</string>\n</dict></dict></dict></dict></plist>";
        assert_eq!(macos_plist_host_names(plist), vec!["studio-mac".to_string(), "studio-box.local".to_string()]);
    }

    /// The code is exchanged once for a session, which every later request carries; a session ends at logout, or after
    /// 12 hours unused. Wrong codes count per client address, decay after a minute, and never stop another device or
    /// a session; a request with no code at all is not counted.
    #[test]
    fn sessions_and_wrong_codes() {
        let mut gate = Gate::new("ABCD-EFGH", 8642);
        let login = post(&gate, "192.168.1.77", "/api/login", &[("x-camset-code", "abcd efgh")]);
        assert_eq!(login.status, 200);
        let token = body(&login)["session"].as_str().unwrap().to_string();
        assert_eq!((token.len(), body(&login)["idle_hours"].as_u64()), (32, Some(12)));
        let with_session = |from: &str| post(&gate, from, "/api/state", &[("x-camset-session", token.as_str())]).status;
        assert_eq!(with_session("192.168.1.77"), 503, "let through (nothing answers for the editor here)");
        // ten wrong codes from one device: that device's codes are refused; another device's, and the session, go on
        for _ in 0..MAX_WRONG {
            assert_eq!(post(&gate, "192.168.1.99", "/api/state", &[("x-camset-code", "WRONG-ONE")]).status, 401);
        }
        assert_eq!(post(&gate, "192.168.1.99", "/api/login", &[("x-camset-code", "ABCD-EFGH")]).status, 429);
        assert_eq!(post(&gate, "192.168.1.77", "/api/login", &[("x-camset-code", "ABCD-EFGH")]).status, 200);
        assert_eq!(with_session("192.168.1.99"), 503, "a session is never refused for wrong codes");
        // no code at all: refused, not counted
        assert_eq!(post(&gate, "192.168.1.60", "/api/state", &[]).status, 401);
        assert!(!gate.wrong.lock().unwrap().contains_key(&"192.168.1.60".parse::<IpAddr>().unwrap()));
        // the minute passes: the device may try again
        gate.wrong_window = Duration::ZERO;
        assert_eq!(post(&gate, "192.168.1.99", "/api/login", &[("x-camset-code", "ABCD-EFGH")]).status, 200);
        // one IPv6 network counts as one device
        assert_eq!(Gate::counted_as("2001:db8:1:2:aaaa::1".parse().unwrap()), Gate::counted_as("2001:db8:1:2:bbbb::9".parse().unwrap()));
        // logout ends the session; so does 12 hours unused
        assert_eq!(post(&gate, "192.168.1.77", "/api/logout", &[("x-camset-session", token.as_str())]).status, 200);
        let ended = post(&gate, "192.168.1.77", "/api/state", &[("x-camset-session", token.as_str())]);
        assert_eq!((ended.status, body(&ended)["session"].as_str()), (401, Some("ended")));
        let again = body(&post(&gate, "192.168.1.77", "/api/login", &[("x-camset-code", "ABCD-EFGH")]))["session"].as_str().unwrap().to_string();
        gate.session_idle = Duration::ZERO;
        assert_eq!(post(&gate, "192.168.1.77", "/api/state", &[("x-camset-session", again.as_str())]).status, 401);
        // the code itself is still taken on each request, for a page from before sessions
        assert_eq!(post(&gate, "192.168.1.77", "/api/state", &[("x-camset-code", "ABCD-EFGH")]).status, 503);
    }

    /// Every status the server and the answers send has its reason phrase on the status line: the statuses are the
    /// ones the web modules name in `WebReply::error`, `refused` and the replies they build.
    #[test]
    fn every_status_has_its_reason() {
        let sources = [
            include_str!("mod.rs"),
            include_str!("dispatch.rs"),
            include_str!("ftp.rs"),
            include_str!("menu.rs"),
            include_str!("compare.rs"),
            include_str!("memories.rs"),
            include_str!("camera_prefs.rs"),
            include_str!("tls.rs"),
            include_str!("server.rs"),
        ].concat();
        let mut sent: Vec<u16> = vec![200];
        for (i, _) in sources.match_indices("error(").chain(sources.match_indices("refused(")).chain(sources.match_indices("status: ")) {
            let at = sources[i..].find(['(', ':']).map_or(i, |k| i + k + 1);
            let digits: String = sources[at..].trim_start().chars().take_while(char::is_ascii_digit).collect();
            if let Ok(n) = digits.parse::<u16>() { if (100..600).contains(&n) { sent.push(n); } }
        }
        sent.sort_unstable();
        sent.dedup();
        assert!(sent.contains(&500) && sent.contains(&409), "{sent:?}");
        for n in sent {
            assert!(!reason(n).is_empty(), "status {n} has no reason phrase");
        }
    }

    /// A port another program holds: why the page did not start in plain words, the system's own kept for Expert mode.
    #[test]
    fn a_port_in_use_in_plain_words() {
        let first = WebServer::start(0, false, "ABCD-EFGH", egui::Context::default()).unwrap();
        let port: u16 = first.url.rsplit(':').next().unwrap().parse().unwrap();
        let e = WebServer::start(port, false, "ABCD-EFGH", egui::Context::default()).err().expect("the port is taken");
        let said = e.words();
        assert!(said.starts_with(&format!("another program is using port {port}")) && !said.contains("os error"), "{said}");
        assert!(e.system_words().is_some_and(|w| w.starts_with(&format!("port {port}: "))));
        assert!(StartError::NoNetwork.system_words().is_none() && StartError::NoNetwork.words().contains("this computer only"));
    }

    /// Turning the page off (or quitting) answers a request still waiting for the editor: the page has closed.
    #[test]
    fn goodbye_when_the_page_closes() {
        let w = WebServer::start(0, false, "ABCD-EFGH", egui::Context::default()).unwrap();
        let addr = w.url.trim_start_matches("http://").to_string();
        let client = std::thread::spawn(move || {
            let mut s = TcpStream::connect(&addr).unwrap();
            let req = format!("POST /api/state HTTP/1.1\r\nHost: {addr}\r\nX-Camset-Code: ABCD-EFGH\r\nContent-Length: 2\r\n\r\n{{}}");
            s.write_all(req.as_bytes()).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        });
        let t = Instant::now();
        while w.open.load(Ordering::Relaxed) == 0 && t.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(100));
        drop(w);
        let out = client.join().unwrap();
        assert!(out.starts_with("HTTP/1.1 503") && out.contains("\"closed\":true"), "{out}");
    }

    fn tls_roundtrip(port: u16, cert_pem: &[u8], raw_req: &str) -> String {
        use rustls_pki_types::pem::PemObject;
        use rustls_pki_types::{CertificateDer, ServerName};
        let mut roots = rustls::RootCertStore::empty();
        for cert in CertificateDer::pem_slice_iter(cert_pem) {
            roots.add(cert.unwrap()).unwrap();
        }
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let cfg = Arc::new(
            rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        );
        let server_name = ServerName::try_from("127.0.0.1".to_string()).unwrap();
        let conn = rustls::ClientConnection::new(cfg, server_name).unwrap();
        let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut tls = rustls::StreamOwned::new(conn, tcp);
        tls.write_all(raw_req.as_bytes()).unwrap();
        tls.flush().unwrap();
        let mut out = String::new();
        let _ = tls.read_to_string(&mut out);
        out
    }

    #[test]
    fn self_signed_tls_serves_https_checks_origin_and_redirects_plain_http() {
        let w = WebServer::start_with_options(
            0,
            WebBind::Local,
            super::super::tls::WebTlsMode::SelfSigned,
            true,
            "ABCD-EFGH",
            egui::Context::default(),
        )
        .unwrap();
        assert!(w.tls && w.url.starts_with("https://127.0.0.1:"));
        let port = w.bind_addr.port();
        let cert_pem = std::fs::read(w.tls_cert_path.as_ref().unwrap()).unwrap();

        let home = tls_roundtrip(port, &cert_pem, &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"));
        assert!(home.starts_with("HTTP/1.1 200"), "{home}");

        let ok_origin = tls_roundtrip(
            port,
            &cert_pem,
            &format!("POST /api/login HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://127.0.0.1:{port}\r\nX-Camset-Code: ABCD-EFGH\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"),
        );
        assert!(ok_origin.starts_with("HTTP/1.1 200"), "{ok_origin}");

        let bad_origin = tls_roundtrip(
            port,
            &cert_pem,
            &format!("POST /api/login HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nX-Camset-Code: ABCD-EFGH\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"),
        );
        assert!(bad_origin.starts_with("HTTP/1.1 403"), "{bad_origin}");

        let mut plain = TcpStream::connect(("127.0.0.1", port)).unwrap();
        plain
            .write_all(format!("GET /index.html HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").as_bytes())
            .unwrap();
        let mut redir = String::new();
        plain.read_to_string(&mut redir).unwrap();
        assert!(redir.starts_with("HTTP/1.1 308"), "{redir}");
        assert!(redir.contains(&format!("Location: https://127.0.0.1:{port}/index.html")), "{redir}");
    }

    #[test]
    fn custom_tls_cert_and_key_loads_and_rejects_mismatch() {
        let dir = std::env::temp_dir().join(format!("camset_custom_tls_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let c1 = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into(), "localhost".into()]).unwrap();
        let c2 = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into(), "localhost".into()]).unwrap();
        let cert1 = dir.join("cert1.pem");
        let key1 = dir.join("key1.pem");
        let key2 = dir.join("key2.pem");
        std::fs::write(&cert1, c1.cert.pem()).unwrap();
        std::fs::write(&key1, c1.signing_key.serialize_pem()).unwrap();
        std::fs::write(&key2, c2.signing_key.serialize_pem()).unwrap();

        let err = WebServer::start_with_options(
            0,
            WebBind::Local,
            super::super::tls::WebTlsMode::Custom { cert: cert1.clone(), key: key2 },
            false,
            "ABCD-EFGH",
            egui::Context::default(),
        )
        .err()
        .expect("mismatched key must be refused");
        assert!(matches!(err, StartError::Tls(_)) && err.words().contains("do not match"), "{}", err.words());

        let w = WebServer::start_with_options(
            0,
            WebBind::Local,
            super::super::tls::WebTlsMode::Custom { cert: cert1.clone(), key: key1 },
            false,
            "ABCD-EFGH",
            egui::Context::default(),
        )
        .unwrap();
        let reply = tls_roundtrip(
            w.bind_addr.port(),
            &std::fs::read(&cert1).unwrap(),
            &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", w.bind_addr.port()),
        );
        assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corporate_three_tier_ca_chain_custom_tls_serves_client_trusting_only_root_ca() {
        use rcgen::{
            BasicConstraints, CertificateParams, CertifiedIssuer, DistinguishedName, DnType,
            ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose,
        };
        use rustls_pki_types::pem::PemObject;
        use rustls_pki_types::{CertificateDer, ServerName};

        let dir = std::env::temp_dir().join(format!("camset_corp_pki_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut root_params = CertificateParams::default();
        root_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        root_params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        let mut root_dn = DistinguishedName::new();
        root_dn.push(DnType::CommonName, "Example Corp Root CA");
        root_params.distinguished_name = root_dn;
        let root_ca = CertifiedIssuer::self_signed(root_params, KeyPair::generate().unwrap()).unwrap();

        let mut inter_params = CertificateParams::default();
        inter_params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        inter_params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        let mut inter_dn = DistinguishedName::new();
        inter_dn.push(DnType::CommonName, "Example Corp Issuing CA");
        inter_params.distinguished_name = inter_dn;
        let inter_ca = CertifiedIssuer::signed_by(inter_params, KeyPair::generate().unwrap(), &root_ca).unwrap();

        let mut leaf_params = CertificateParams::new(vec!["localhost".into(), "127.0.0.1".into()]).unwrap();
        leaf_params.is_ca = IsCa::NoCa;
        leaf_params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        leaf_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let mut leaf_dn = DistinguishedName::new();
        leaf_dn.push(DnType::CommonName, "camset.corp.example");
        leaf_params.distinguished_name = leaf_dn;
        let leaf_key = KeyPair::generate().unwrap();
        let leaf_cert = leaf_params.signed_by(&leaf_key, &inter_ca).unwrap();

        let fullchain_path = dir.join("fullchain.pem");
        let leaf_only_path = dir.join("leaf_only.pem");
        let key_path = dir.join("leaf_key.pem");
        std::fs::write(&fullchain_path, format!("{}{}", leaf_cert.pem(), inter_ca.pem())).unwrap();
        std::fs::write(&leaf_only_path, leaf_cert.pem()).unwrap();
        std::fs::write(&key_path, leaf_key.serialize_pem()).unwrap();

        let w = WebServer::start_with_options(
            0,
            WebBind::Local,
            super::super::tls::WebTlsMode::Custom { cert: fullchain_path, key: key_path.clone() },
            false,
            "ABCD-EFGH",
            egui::Context::default(),
        )
        .unwrap();
        let reply = tls_roundtrip(
            w.bind_addr.port(),
            root_ca.pem().as_bytes(),
            &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", w.bind_addr.port()),
        );
        assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
        drop(w);

        let w_incomplete = WebServer::start_with_options(
            0,
            WebBind::Local,
            super::super::tls::WebTlsMode::Custom { cert: leaf_only_path, key: key_path },
            false,
            "ABCD-EFGH",
            egui::Context::default(),
        )
        .unwrap();
        let mut roots = rustls::RootCertStore::empty();
        for cert in CertificateDer::pem_slice_iter(root_ca.pem().as_bytes()) {
            roots.add(cert.unwrap()).unwrap();
        }
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let cfg = Arc::new(
            rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        );
        let server_name = ServerName::try_from("127.0.0.1".to_string()).unwrap();
        let conn = rustls::ClientConnection::new(cfg, server_name).unwrap();
        let tcp = TcpStream::connect(("127.0.0.1", w_incomplete.bind_addr.port())).unwrap();
        let mut tls = rustls::StreamOwned::new(conn, tcp);
        let req = format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", w_incomplete.bind_addr.port());
        let incomplete_ok = tls.write_all(req.as_bytes()).is_ok() && {
            let mut out = String::new();
            tls.read_to_string(&mut out).is_ok() && out.starts_with("HTTP/1.1 200")
        };
        assert!(!incomplete_ok, "client trusting only Root CA must reject leaf without intermediate CA");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The window's fonts are served from the program for the page, and kept by the browser.
    #[test]
    fn fonts_from_the_program() {
        assert!(crate::INTER_REGULAR_TTF.len() > 10_000, "Inter is not in the program");
        assert_eq!(&crate::INTER_REGULAR_TTF[..4], &[0, 1, 0, 0], "Inter is not a TrueType font");
        let r_inter = get("/font-inter.ttf");
        assert_eq!(
            (r_inter.status, r_inter.content_type, r_inter.keep, r_inter.body.len()),
            (200, "font/ttf", true, crate::INTER_REGULAR_TTF.len())
        );
        for (path, name) in [
            ("/font-ubuntu.ttf", "Ubuntu-Light"),
            ("/font-hack.ttf", "Hack"),
            ("/font-noto-emoji.ttf", "NotoEmoji-Regular"),
            ("/font-icons.ttf", "emoji-icon-font"),
        ] {
            let font = egui_font(name);
            assert!(font.len() > 10_000, "{name} is not in the program");
            assert_eq!(&font[..4], &[0, 1, 0, 0], "{name} is not a TrueType font");
            let r = get(path);
            assert_eq!((r.status, r.content_type, r.keep, r.body.len()), (200, "font/ttf", true, font.len()));
        }
        assert!(!get("/").keep);
        for (path, _) in SCRIPTS {
            assert!(!get(path).keep, "{path}");
        }
        assert_eq!(get("/font-other.ttf").status, 404);
    }

    /// Every non-ASCII symbol drawn by the web page, its scripts, Settings tab labels, and all bundled camera
    /// definitions exists in at least one font of each web font stack (respecting `@font-face` `unicode-range`).
    #[test]
    fn web_fonts_cover_every_non_ascii_glyph_in_web_ui() {
        use ab_glyph::Font;
        let inter = ab_glyph::FontRef::try_from_slice(crate::INTER_REGULAR_TTF).expect("Inter TTF");
        let ubuntu = ab_glyph::FontRef::try_from_slice(egui_font("Ubuntu-Light")).expect("Ubuntu TTF");
        let hack = ab_glyph::FontRef::try_from_slice(egui_font("Hack")).expect("Hack TTF");
        let noto = ab_glyph::FontRef::try_from_slice(egui_font("NotoEmoji-Regular")).expect("NotoEmoji TTF");
        let icons = ab_glyph::FontRef::try_from_slice(egui_font("emoji-icon-font")).expect("emoji-icon-font TTF");

        assert!(
            PAGE.contains(r#"font-family: "egui NotoEmoji"; src: url("/font-noto-emoji.ttf") format("truetype"); font-weight: 100 900; font-display: swap; unicode-range: U+2000-32FF, U+1F000-1FAFF;"#),
            "editor/web/index.html NotoEmoji unicode-range changed; update this test to match"
        );
        assert!(
            PAGE.contains(r#"font-family: "egui Icons"; src: url("/font-icons.ttf") format("truetype"); font-weight: 100 900; font-display: swap; unicode-range: U+2000-2BFF, U+1F000-1FAFF;"#),
            "editor/web/index.html Icons unicode-range changed; update this test to match"
        );

        let mut chars = std::collections::BTreeSet::new();
        let mut collect = |s: &str| {
            for ch in s.chars() {
                if !ch.is_ascii() && !ch.is_control() && !ch.is_whitespace() && !matches!(ch, '\u{fe0e}' | '\u{fe0f}') {
                    chars.insert(ch);
                }
            }
        };
        collect(PAGE);
        for (_, script) in SCRIPTS {
            collect(script);
        }
        for tab in crate::SettingsTab::ALL {
            collect(tab.label());
        }
        collect("\u{23f5}\u{23f6}\u{23f7}");

        fn collect_json(v: &Value, collect: &mut dyn FnMut(&str)) {
            match v {
                Value::String(s) => collect(s),
                Value::Array(arr) => {
                    for x in arr {
                        collect_json(x, collect);
                    }
                }
                Value::Object(map) => {
                    for (k, x) in map {
                        collect(k);
                        collect_json(x, collect);
                    }
                }
                _ => {}
            }
        }
        let defs_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions");
        let mut def_count = 0usize;
        for entry in std::fs::read_dir(&defs_dir).expect("definitions directory") {
            let path = entry.expect("dir entry").path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                let bytes = std::fs::read(&path).expect("read definition json");
                let val: Value = serde_json::from_slice(&bytes).expect("parse definition json");
                collect_json(&val, &mut collect);
                def_count += 1;
            }
        }
        assert!(def_count >= 16, "expected at least 16 bundled definitions, scanned {def_count}");

        let in_noto = |ch: char| {
            let u = ch as u32;
            (0x2000..=0x32FF).contains(&u) || (0x1F000..=0x1FAFF).contains(&u)
        };
        let in_icons = |ch: char| {
            let u = ch as u32;
            (0x2000..=0x2BFF).contains(&u) || (0x1F000..=0x1FAFF).contains(&u)
        };

        let stacks: [(&str, Vec<&ab_glyph::FontRef<'_>>); 3] = [
            ("inter", vec![&inter, &hack]),
            ("ubuntu", vec![&ubuntu, &inter, &hack]),
            ("hack", vec![&hack, &inter]),
        ];
        for (name, base_fonts) in stacks {
            let missing: Vec<String> = chars
                .iter()
                .filter(|&&ch| {
                    let base_has = base_fonts.iter().any(|f| f.glyph_id(ch).0 != 0);
                    let noto_has = in_noto(ch) && noto.glyph_id(ch).0 != 0;
                    let icons_has = in_icons(ch) && icons.glyph_id(ch).0 != 0;
                    !(base_has || noto_has || icons_has)
                })
                .map(|&ch| format!("{ch:?} (U+{:04X})", ch as u32))
                .collect();
            assert!(missing.is_empty(), "Web font stack '{name}' is missing glyphs: {missing:?}");
        }
    }

    #[test]
    fn themes_css_and_js_are_served() {
        let css = get("/themes.css");
        assert_eq!((css.status, css.content_type, css.keep), (200, "text/css; charset=utf-8", false));
        let css_text = std::str::from_utf8(&css.body).unwrap();
        let js = get("/js/themes.js");
        assert_eq!((js.status, js.content_type, js.keep), (200, "text/javascript; charset=utf-8", false));
        let js_text = std::str::from_utf8(&js.body).unwrap();
        assert!(js_text.contains("const THEMES = ["), "{js_text}");
        for id in crate::tone::ThemeId::ALL {
            assert!(css_text.contains(&format!("html[data-theme=\"{}\"]", id.slug())), "missing CSS rule for {}", id.slug());
            assert!(js_text.contains(&format!("\"{}\"", id.slug())), "missing JS entry for {}", id.slug());
        }
    }

    /// Unauthenticated, invalid, conflicting, or oversized-body requests are rejected from the request head alone,
    /// without waiting for a body or sending 100 Continue.
    #[test]
    fn pre_auth_and_content_length_checks() {
        let w = WebServer::start(0, false, "ABCD-EFGH", egui::Context::default()).unwrap();
        let addr = w.url.trim_start_matches("http://").to_string();
        let ask = |raw: String| -> String {
            let mut s = TcpStream::connect(&addr).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            s.write_all(raw.as_bytes()).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        };
        let unauth = ask(format!(
            "POST /api/state HTTP/1.1\r\nHost: {addr}\r\nExpect: 100-continue\r\nContent-Length: 4194304\r\n\r\n"
        ));
        assert!(unauth.starts_with("HTTP/1.1 401") && !unauth.contains("100 Continue"), "{unauth}");
        let bad_cl = ask(format!(
            "POST /api/state HTTP/1.1\r\nHost: {addr}\r\nX-Camset-Code: ABCD-EFGH\r\nContent-Length: abc\r\n\r\n"
        ));
        assert!(bad_cl.starts_with("HTTP/1.1 400"), "{bad_cl}");
        let conflict = ask(format!(
            "POST /api/state HTTP/1.1\r\nHost: {addr}\r\nX-Camset-Code: ABCD-EFGH\r\nContent-Length: 2\r\nContent-Length: 4\r\n\r\n{{}}"
        ));
        assert!(conflict.starts_with("HTTP/1.1 400"), "{conflict}");
        let too_big = ask(format!(
            "POST /api/state HTTP/1.1\r\nHost: {addr}\r\nX-Camset-Code: ABCD-EFGH\r\nExpect: 100-continue\r\nContent-Length: 5000000\r\n\r\n"
        ));
        assert!(too_big.starts_with("HTTP/1.1 413") && !too_big.contains("100 Continue"), "{too_big}");
        let big_login = ask(format!(
            "POST /api/login HTTP/1.1\r\nHost: {addr}\r\nX-Camset-Code: ABCD-EFGH\r\nContent-Length: 2048\r\n\r\n"
        ));
        assert!(big_login.starts_with("HTTP/1.1 413"), "{big_login}");
    }

    /// Binding `0.0.0.0` exposes the web page on all interfaces, marks `everyone`, accepts loopback HTTP traffic,
    /// and reports a localhost fallback when a LAN URL is shown.
    #[test]
    fn bind_all_interfaces() {
        let w = WebServer::start_with(0, WebBind::Addr(std::net::IpAddr::from([0, 0, 0, 0])), "ABCD-EFGH", egui::Context::default()).unwrap();
        assert_eq!(w.bind_addr.ip(), std::net::IpAddr::from([0, 0, 0, 0]));
        assert!(w.everyone);
        let port = w.bind_addr.port();
        assert!(w.url.ends_with(&format!(":{port}")), "{}", w.url);
        let mut s = TcpStream::connect(SocketAddr::from(([127, 0, 0, 1], port))).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        s.write_all(format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        assert!(out.starts_with("HTTP/1.1 200"), "{out}");
    }

    #[test]
    fn wave2_http_security_headers_fetch_site_ipv6_redaction_and_reserved_names() {
        let w = WebServer::start(0, false, "ABCD-EFGH", egui::Context::default()).unwrap();
        let addr = w.url.trim_start_matches("http://").to_string();
        let mut s = TcpStream::connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        s.write_all(format!("GET / HTTP/1.1\r\nHost: {addr}\r\n\r\n").as_bytes()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        assert!(out.contains("Cross-Origin-Resource-Policy: same-origin"), "{out}");

        // Sec-Fetch-Site: cross-site refused on POST and subresources, allowed on document navigation GETs.
        let gate = Gate::new("ABCD-EFGH", 8642);
        let lo_peer: IpAddr = "127.0.0.1".parse().unwrap();
        assert_eq!(post(&gate, "127.0.0.1", "/api/state", &[("host", "127.0.0.1:8642"), ("x-camset-code", "ABCD-EFGH"), ("sec-fetch-site", "cross-site")]).status, 403);
        let (tx, _rx) = mpsc::sync_channel(8);
        let cross_js = route(
            Request { method: "GET".into(), path: "/js/themes.js".into(), headers: vec![("host".into(), "127.0.0.1:8642".into()), ("sec-fetch-site".into(), "cross-site".into())], body: vec![] },
            "127.0.0.1:1".parse().unwrap(),
            &gate,
            &tx,
            &egui::Context::default(),
        );
        assert_eq!(cross_js.status, 403);
        let nav_doc = route(
            Request { method: "GET".into(), path: "/".into(), headers: vec![("host".into(), "127.0.0.1:8642".into()), ("sec-fetch-site".into(), "cross-site".into())], body: vec![] },
            "127.0.0.1:1".parse().unwrap(),
            &gate,
            &tx,
            &egui::Context::default(),
        );
        assert_eq!(nav_doc.status, 200);

        // Public peer IP is rejected by host_ok even with valid port.
        let pub_peer: IpAddr = "198.51.100.10".parse().unwrap();
        assert!(!gate.host_ok("192.168.1.20:8642", pub_peer));
        assert!(gate.host_ok("192.168.1.20:8642", "192.168.1.77".parse().unwrap()));
        let _ = lo_peer;

        // IPv6 redaction preserves timestamps like 14:05:09.
        assert_eq!(without_addresses("Connected [fe80::1]:8642 at 14:05:09"), "Connected (its address) at 14:05:09");
        assert_eq!(without_addresses("Peer 2001:db8::1 at 14:05:09"), "Peer (its address) at 14:05:09");

        // Windows reserved names rejected by safe_name.
        assert_eq!(safe_name("CON.DAT"), "");
        assert_eq!(safe_name("aux."), "");
        assert_eq!(safe_name("LPT1.txt"), "");

        // Non-POST methods on / or /api/ return 405; GET on unknown /api/ returns 404.
        let get_api = route(
            Request { method: "GET".into(), path: "/api/state".into(), headers: vec![("host".into(), "127.0.0.1:8642".into())], body: vec![] },
            "127.0.0.1:1".parse().unwrap(),
            &gate,
            &tx,
            &egui::Context::default(),
        );
        assert_eq!(get_api.status, 404);
        for (method, path) in [("PUT", "/"), ("PUT", "/api/state"), ("DELETE", "/api/state")] {
            let r = route(
                Request { method: method.into(), path: path.into(), headers: vec![("host".into(), "127.0.0.1:8642".into())], body: vec![] },
                "127.0.0.1:1".parse().unwrap(),
                &gate,
                &tx,
                &egui::Context::default(),
            );
            assert_eq!(r.status, 405, "{method} {path}");
        }
    }
}

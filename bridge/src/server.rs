//! The link to the phone: the web server, the encrypted connection, and carrying out its commands.
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::{
    Router,
    extract::{
        ConnectInfo, Request, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    serve::ListenerExt,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{
    io::AsyncWriteExt,
    sync::{mpsc, watch},
    task::JoinHandle,
    time::{sleep, timeout},
};

use crate::config::{Deck, Store};
use crate::input::{self, Button};
use crate::{focus, secure::Cipher};

const SCRIPT: &str = "text/javascript; charset=utf-8";
/// The deck and every file it loads, built into the program: path, content type, contents.
/// The apps package the same files from `web/`. A test keeps this list in step with that folder.
const WEB: &[(&str, &str, &str)] = &[
    ("/", "text/html; charset=utf-8", include_str!("../../web/index.html")),
    ("/style.css", "text/css; charset=utf-8", include_str!("../../web/style.css")),
    ("/js/link.js", SCRIPT, include_str!("../../web/js/link.js")),
    ("/shared/deck-shape.js", SCRIPT, include_str!("../../web/shared/deck-shape.js")),
    ("/js/deck.js", SCRIPT, include_str!("../../web/js/deck.js")),
    ("/js/trackpad.js", SCRIPT, include_str!("../../web/js/trackpad.js")),
    ("/js/typing.js", SCRIPT, include_str!("../../web/js/typing.js")),
    ("/js/start.js", SCRIPT, include_str!("../../web/js/start.js")),
];
/// Every message the deck may send. Anything that does not match is ignored.
#[derive(Deserialize)]
#[serde(tag = "type")]
enum Command {
    #[serde(rename = "move")]
    Move { dx: i32, dy: i32 },
    #[serde(rename = "click")]
    Click { b: Button },
    #[serde(rename = "button")]
    Button { b: Button, down: bool },
    #[serde(rename = "scroll")]
    Scroll { dy: i32 },
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "backspace")]
    Backspace { n: usize },
    #[serde(rename = "caret")]
    Caret { n: i32 },
    #[serde(rename = "key")]
    Key { key: String },
    #[serde(rename = "clipboard.pull")]
    ClipboardPull,
    #[serde(rename = "clipboard.push")]
    ClipboardPush { text: String },
    #[serde(rename = "discord")]
    Discord { action: String },
    #[serde(rename = "claude.remote")]
    ClaudeRemote,
    #[serde(rename = "ping")]
    Ping { t: f64 },
    /// Starts a file; the frames that follow on this connection are its contents.
    #[serde(rename = "file")]
    File { name: String, size: u64 },
}

/// A connected phone.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Device {
    pub id: u64,
    pub address: String,
    /// When it connected, in milliseconds since 1970.
    pub since: u64,
}

pub struct Options {
    pub store: Store,
    pub port: u16,
    /// Listen to this computer only, for testing.
    pub local_only: bool,
    /// Called when a phone connects or disconnects. It must not block.
    pub on_change: Box<dyn Fn() + Send + Sync>,
}

struct App {
    key: String,
    store: Store,
    on_change: Box<dyn Fn() + Send + Sync>,
    devices: Mutex<BTreeMap<u64, Device>>,
    /// Becomes true when the bridge stops, which ends every session.
    stopped: watch::Sender<bool>,
    /// Marked as changed when the deck may have.
    config: watch::Sender<()>,
    sessions: watch::Sender<u64>,
}

type Reply = mpsc::UnboundedSender<String>;

/// Who may connect at all: this computer and the network it is on. Never the open internet.
fn allowed(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_loopback(),
    }
}

pub fn computer_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}

/// The address this computer uses on the local network. No packet is actually sent.
pub fn lan_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

/// Answers a phone looking for this computer after its address changed. Only a holder of the key
/// can do anything with the answer.
async fn answer_searches(socket: tokio::net::UdpSocket) {
    let mut buf = [0u8; 16];
    loop {
        let Ok((n, peer)) = socket.recv_from(&mut buf).await else { continue };
        if &buf[..n] == b"playdoc?" && allowed(peer.ip()) {
            let _ = socket.send_to(b"playdoc!", peer).await;
        }
    }
}

/// A running bridge. Call `stop` to end it; dropping it leaves it running.
pub struct Bridge {
    app: Arc<App>,
    port: u16,
    server: JoinHandle<()>,
    search: Option<JoinHandle<()>>,
}

impl Bridge {
    pub async fn start(options: Options) -> Result<Self, String> {
        let Options { store, port, local_only, on_change } = options;
        let app = Arc::new(App {
            key: store.key()?,
            store,
            on_change,
            devices: Mutex::default(),
            stopped: watch::Sender::new(false),
            config: watch::Sender::new(()),
            sessions: watch::Sender::new(0),
        });
        let mut router = Router::new().route("/ws", get(upgrade));
        for &(path, kind, body) in WEB {
            router = router.route(path, get(move || async move { ([(header::CONTENT_TYPE, kind)], body) }));
        }
        let router = router.layer(middleware::from_fn(gate)).with_state(app.clone());

        let bind = if local_only { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        let in_use = |e: std::io::Error| match e.kind() {
            std::io::ErrorKind::AddrInUse => format!("Port {port} is already in use.\nIs the bridge already running?"),
            _ => format!("Cannot listen on port {port}: {e}"),
        };
        let listener = tokio::net::TcpListener::bind((bind, port)).await.map_err(in_use)?;
        let port = listener.local_addr().map_err(in_use)?.port();
        // Send every message at once instead of waiting to fill a packet.
        let listener = listener.tap_io(|stream| {
            let _ = stream.set_nodelay(true);
        });
        let search = match tokio::net::UdpSocket::bind((bind, port)).await {
            Ok(socket) => Some(tokio::spawn(answer_searches(socket))),
            Err(e) => {
                eprintln!("The phone will not be able to search for this computer: {e}");
                None
            }
        };
        let mut stopped = app.stopped.subscribe();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
                .with_graceful_shutdown(async move {
                    let _ = stopped.wait_for(|s| *s).await;
                })
                .await;
        });
        Ok(Self { app, port, server, search })
    }

    pub fn key(&self) -> &str {
        &self.app.key
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The connected phones, oldest first. A phone sending a file has two connections but counts once.
    pub fn devices(&self) -> Vec<Device> {
        let mut phones: Vec<Device> = Vec::new();
        for device in self.app.devices.lock().unwrap().values() {
            if !phones.iter().any(|p| p.address == device.address) {
                phones.push(device.clone());
            }
        }
        phones
    }

    /// Sends the deck to connected phones if it differs from what each one has.
    pub fn config_changed(&self) {
        self.app.config.send_replace(());
    }

    /// Runs until the server ends by itself, which it should never do.
    pub async fn wait(self) {
        let _ = self.server.await;
    }

    /// Ends every session, letting go of anything held down, and frees the port.
    pub async fn stop(mut self) {
        self.app.stopped.send_replace(true);
        if let Some(search) = self.search {
            search.abort();
            let _ = search.await;
        }
        let _ = timeout(Duration::from_secs(3), self.app.sessions.subscribe().wait_for(|n| *n == 0)).await;
        if timeout(Duration::from_secs(1), &mut self.server).await.is_err() {
            self.server.abort();
            let _ = self.server.await;
        }
    }
}

async fn gate(ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request, next: Next) -> Response {
    if allowed(peer.ip()) { next.run(req).await } else { StatusCode::FORBIDDEN.into_response() }
}

async fn upgrade(State(app): State<Arc<App>>, ConnectInfo(peer): ConnectInfo<SocketAddr>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(256 * 1024).on_upgrade(move |socket| session(socket, app, peer.ip().to_canonical()))
}

/// Swaps random numbers, then expects a first message that only the key holder could have written.
async fn handshake(socket: &mut WebSocket, key: &str) -> Option<Cipher> {
    let mut next = async || tokio::time::timeout(Duration::from_secs(5), socket.recv()).await.ok()?.and_then(Result::ok);
    let Message::Text(opening) = next().await? else { return None };
    let phone = serde_json::from_str::<Value>(&opening).ok()?["n"].as_str()?.to_owned();
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).ok()?;
    let mine: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let mut cipher = Cipher::for_computer(key, &phone, &mine);
    socket.send(Message::text(json!({"n": mine}).to_string())).await.ok()?;
    let Message::Binary(hello) = tokio::time::timeout(Duration::from_secs(5), socket.recv()).await.ok()??.ok()? else {
        return None;
    };
    cipher.open(&hello)?;
    Some(cipher)
}

async fn send_sealed(socket: &mut WebSocket, cipher: &mut Cipher, text: &str) -> bool {
    socket.send(Message::binary(cipher.seal(text.as_bytes()))).await.is_ok()
}

/// The deck, read afresh so edits made by hand apply when the phone reconnects.
async fn read_deck(store: &Store) -> Deck {
    let store = store.clone();
    tokio::task::spawn_blocking(move || store.deck()).await.unwrap_or_default()
}

/// Counts a session for as long as it lasts, so `stop` can wait for it.
struct Counted<'a>(&'a App);

impl<'a> Counted<'a> {
    fn new(app: &'a App) -> Self {
        app.sessions.send_modify(|n| *n += 1);
        Self(app)
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.sessions.send_modify(|n| *n -= 1);
    }
}

/// Lists a phone as connected for as long as it is.
struct Listed<'a>(&'a App, u64);

impl<'a> Listed<'a> {
    fn new(app: &'a App, address: IpAddr) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        app.devices.lock().unwrap().insert(id, Device { id, address: address.to_string(), since });
        (app.on_change)();
        Self(app, id)
    }
}

impl Drop for Listed<'_> {
    fn drop(&mut self) {
        self.0.devices.lock().unwrap().remove(&self.1);
        (self.0.on_change)();
    }
}

/// What a session has to undo when it ends.
#[derive(Default)]
struct Active {
    held: Vec<Button>,
    receiving: Option<Incoming>,
}

async fn session(mut socket: WebSocket, app: Arc<App>, address: IpAddr) {
    let _counted = Counted::new(&app);
    let mut active = Active::default();
    let mut stopped = app.stopped.subscribe();
    let stop = async {
        let _ = stopped.wait_for(|s| *s).await;
    };
    tokio::select! {
        biased;
        _ = stop => {}
        _ = talk(&mut socket, &app, address, &mut active) => {}
    }

    // Never leave a button stuck down if the phone drops mid-action.
    for b in active.held {
        input::button(b, false);
    }
    // Do not keep half a file.
    if let Some(Incoming { file, path, .. }) = active.receiving {
        drop(file);
        let _ = tokio::fs::remove_file(path).await;
    }
}

async fn talk(socket: &mut WebSocket, app: &App, address: IpAddr, active: &mut Active) {
    let Some(mut cipher) = handshake(socket, &app.key).await else {
        let _ = socket.send(Message::text(json!({"type": "denied"}).to_string())).await;
        return;
    };
    // Watch before reading, so a change made in between is not missed.
    let mut config = app.config.subscribe();
    let mut shown = read_deck(&app.store).await;
    let welcome = json!({
        "type": "welcome",
        "name": computer_name(),
        "deck": shown,
    });
    if !send_sealed(socket, &mut cipher, &welcome.to_string()).await {
        return;
    }
    let _listed = Listed::new(app, address);
    println!("Deck connected");

    let (reply, mut replies) = mpsc::unbounded_channel::<String>();
    let mut dragged = false;

    loop {
        tokio::select! {
            Some(out) = replies.recv() => {
                if !send_sealed(socket, &mut cipher, &out).await { break; }
            }
            Ok(()) = config.changed() => {
                let now = read_deck(&app.store).await;
                if now != shown {
                    shown = now;
                    let message = json!({"type": "config", "deck": shown});
                    if !send_sealed(socket, &mut cipher, &message.to_string()).await { break; }
                }
            }
            incoming = timeout(Duration::from_secs(15), socket.recv()) => {
                // The deck pings every 2 seconds, so 15 seconds of silence means it is gone.
                let Ok(Some(Ok(message))) = incoming else { break };
                let Message::Binary(sealed) = message else { continue };
                let Some(plain) = cipher.open(&sealed) else { break };
                if let Some(file) = active.receiving.as_mut() {
                    match file.write(&plain).await {
                        Ok(false) => {}
                        Ok(true) => {
                            println!("Received {}", file.path.display());
                            active.receiving = None;
                            if !send_sealed(socket, &mut cipher, r#"{"type":"saved"}"#).await { break; }
                        }
                        Err(e) => { eprintln!("Could not save the file: {e}"); break; }
                    }
                    continue;
                }
                let Ok(command) = serde_json::from_slice::<Command>(&plain) else { continue };
                match command {
                    Command::Ping { t } => {
                        if !send_sealed(socket, &mut cipher, &json!({"type": "pong", "t": t}).to_string()).await { break; }
                    }
                    Command::File { name, size } => match Incoming::start(&name, size).await {
                        Ok(file) if size > 0 => active.receiving = Some(file),
                        Ok(_) => { let _ = reply.send(r#"{"type":"saved"}"#.to_owned()); }
                        Err(e) => { eprintln!("Could not save the file: {e}"); break; }
                    },
                    Command::Move { dx, dy } => { dragged = true; input::move_by(dx, dy) }
                    Command::Click { b } => {
                        input::click(b);
                        if b == Button::Left { report_focus(reply.clone()); }
                    }
                    Command::Button { b, down } => {
                        input::button(b, down);
                        active.held.retain(|&h| h != b);
                        if down { active.held.push(b); dragged = false; }
                        else if b == Button::Left && !dragged { report_focus(reply.clone()); }
                    }
                    other => run(other, &reply),
                }
            }
        }
    }
    println!("Deck disconnected");
}

/// After a click, give the app a moment to move focus, then tell the deck if it landed in a text box.
fn report_focus(reply: Reply) {
    tokio::spawn(async move {
        sleep(Duration::from_millis(220)).await;
        let text = tokio::task::spawn_blocking(focus::is_text_field).await.unwrap_or(false);
        let _ = reply.send(json!({"type": "focus", "text": text}).to_string());
    });
}

fn toast(reply: &Reply, message: &str) {
    let _ = reply.send(json!({"type": "toast", "message": message}).to_string());
}

fn run(command: Command, reply: &Reply) {
    match command {
        Command::Scroll { dy } => input::scroll(dy),
        Command::Text { text } => input::text(&text),
        Command::Backspace { n } => input::backspace(n),
        Command::Caret { n } => input::caret(n.clamp(-5000, 5000)),
        Command::Key { key } => input::hotkey(&key),
        Command::ClipboardPull => {
            let reply = reply.clone();
            tokio::spawn(async move {
                // Ctrl+Insert copies the selection without interrupting a terminal the way Ctrl+C would.
                input::hotkey("Ctrl+Insert");
                sleep(Duration::from_millis(200)).await;
                match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                    Ok(text) => {
                        let _ = reply.send(json!({"type": "clipboard", "text": text}).to_string());
                    }
                    Err(_) => toast(&reply, "The computer's clipboard has no text"),
                }
            });
        }
        Command::ClipboardPush { text } => {
            match arboard::Clipboard::new().and_then(|mut c| c.set_text(text)) {
                Ok(()) => input::hotkey("Ctrl+V"),
                Err(_) => toast(reply, "Could not set the computer's clipboard"),
            }
        }
        Command::Discord { action } => {
            let reply = reply.clone();
            tokio::spawn(async move { discord(&action, &reply).await });
        }
        Command::ClaudeRemote => {
            let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let started = std::process::Command::new("cmd")
                // Hides only this launcher, which would otherwise flash when run from the desktop app.
                .creation_flags(CREATE_NO_WINDOW)
                .args(["/c", "start", "Claude Remote", "cmd", "/k", "claude", "remote-control"])
                .current_dir(home)
                .spawn();
            toast(reply, if started.is_ok() { "Claude remote control is starting on the computer" } else { "Could not start Claude" });
        }
        _ => {}
    }
}

/// Discord's shortcuts only work while it is in front, so bring it forward and check before pressing.
async fn discord(action: &str, reply: &Reply) {
    let in_front = || input::front_window_title().contains("Discord");
    if !in_front() {
        let _ = std::process::Command::new("explorer.exe").arg("discord://").spawn();
        for _ in 0..15 {
            sleep(Duration::from_millis(150)).await;
            if in_front() {
                break;
            }
        }
    }
    let keys = match action {
        "mute" => "Ctrl+Shift+M",
        "deafen" => "Ctrl+Shift+D",
        _ => return,
    };
    if in_front() {
        input::hotkey(keys);
    } else {
        toast(reply, "Discord did not come to the front");
    }
}

/// Keeps only a plain file name, so an upload can never be written outside the folder.
fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .take(150)
        .collect();
    let trimmed = cleaned.trim_matches(|c| c == '.' || c == ' ');
    let stem = trimmed.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    if trimmed.is_empty() { "file".into() } else if reserved { format!("_{trimmed}") } else { trimmed.into() }
}

/// Creates a new file, adding (1), (2)… rather than replacing one that exists.
async fn create_new(dir: &Path, name: &str) -> std::io::Result<(tokio::fs::File, PathBuf)> {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    for n in 0..1000 {
        let path = dir.join(if n == 0 { name.to_string() } else { format!("{stem} ({n}){ext}") });
        match tokio::fs::OpenOptions::new().write(true).create_new(true).open(&path).await {
            Ok(file) => return Ok((file, path)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// A file on its way from the phone, saved to Downloads\Playdoc.
struct Incoming {
    file: tokio::fs::File,
    path: PathBuf,
    remaining: u64,
}

impl Incoming {
    async fn start(name: &str, size: u64) -> std::io::Result<Self> {
        let home = std::env::var("USERPROFILE").map_err(std::io::Error::other)?;
        let dir = Path::new(&home).join("Downloads").join("Playdoc");
        tokio::fs::create_dir_all(&dir).await?;
        let (file, path) = create_new(&dir, &safe_name(name)).await?;
        Ok(Self { file, path, remaining: size })
    }

    /// Appends one piece and reports whether the file is now complete.
    async fn write(&mut self, piece: &[u8]) -> std::io::Result<bool> {
        let take = self.remaining.min(piece.len() as u64);
        self.file.write_all(&piece[..take as usize]).await?;
        self.remaining -= take;
        if self.remaining == 0 {
            self.file.flush().await?;
        }
        Ok(self.remaining == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_local_network_may_connect() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert!(allowed(ip("127.0.0.1")));
        assert!(allowed(ip("192.168.1.20")));
        assert!(allowed(ip("10.0.0.7")));
        assert!(!allowed(ip("8.8.8.8")));
        assert!(!allowed(ip("100.64.0.5")));
    }

    #[test]
    fn upload_names_cannot_escape_the_folder() {
        assert_eq!(safe_name("..\\..\\evil.exe"), "_.._evil.exe");
        assert_eq!(safe_name("../x"), "_x");
        assert_eq!(safe_name("..."), "file");
        assert_eq!(safe_name("CON.txt"), "_CON.txt");
        assert_eq!(safe_name("photo 1.jpg"), "photo 1.jpg");
    }

    #[test]
    fn every_file_of_the_deck_is_served() {
        fn files(dir: &Path, found: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() { files(&path, found) } else { found.push(path) }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../web");
        let mut found = Vec::new();
        files(&root, &mut found);
        assert_eq!(found.len(), WEB.len(), "web/ and the WEB list hold different files");
        for file in found {
            let name = file.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            let path = if name == "index.html" { "/".to_owned() } else { format!("/{name}") };
            let served = WEB.iter().find(|(p, ..)| *p == path).unwrap_or_else(|| panic!("{name} is not served"));
            assert_eq!(served.2, std::fs::read_to_string(&file).unwrap(), "{name}");
        }
        // every file the page asks for
        for part in WEB[0].2.split(['"']).filter(|p| p.ends_with(".js") || p.ends_with(".css")) {
            assert!(WEB.iter().any(|(p, ..)| p[1..] == *part), "index.html loads {part}, which is not served");
        }
    }

    use crate::config::tests::Temp;
    use tokio_tungstenite::tungstenite::Message as Frame;

    type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

    /// A stand-in for the phone. It must only ever ping: real commands would move the mouse of whoever runs the tests.
    struct Phone {
        socket: Socket,
        cipher: Cipher,
    }

    impl Phone {
        async fn connect(port: u16, key: &str) -> Option<Self> {
            use futures_util::SinkExt;
            let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/ws")).await.ok()?;
            socket.send(Frame::text(r#"{"n":"phone"}"#)).await.ok()?;
            let Frame::Text(answer) = Self::frame(&mut socket).await? else { return None };
            let computer = serde_json::from_str::<Value>(&answer).ok()?["n"].as_str()?.to_owned();
            let mut cipher = Cipher::for_phone(key, "phone", &computer);
            socket.send(Frame::binary(cipher.seal(br#"{"type":"hello"}"#))).await.ok()?;
            Some(Self { socket, cipher })
        }
        async fn frame(socket: &mut Socket) -> Option<Frame> {
            use futures_util::StreamExt;
            timeout(Duration::from_secs(5), socket.next()).await.expect("no answer")?.ok()
        }
        async fn receive(&mut self) -> Option<Value> {
            let Frame::Binary(sealed) = Self::frame(&mut self.socket).await? else { return None };
            serde_json::from_slice(&self.cipher.open(&sealed)?).ok()
        }
        async fn ping(&mut self) -> Option<Value> {
            use futures_util::SinkExt;
            self.socket.send(Frame::binary(self.cipher.seal(br#"{"type":"ping","t":1}"#))).await.ok()?;
            self.receive().await
        }
    }

    async fn start(store: &Store, port: u16) -> Bridge {
        let options = Options { store: store.clone(), port, local_only: true, on_change: Box::new(|| {}) };
        Bridge::start(options).await.unwrap()
    }

    #[tokio::test]
    async fn the_deck_and_its_files_load_over_http() {
        use tokio::io::AsyncReadExt;
        let temp = Temp::new();
        let bridge = start(&temp.0, 0).await;
        for &(path, kind, body) in WEB {
            let mut stream = tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, bridge.port())).await.unwrap();
            stream.write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
            let mut answer = String::new();
            timeout(Duration::from_secs(5), stream.read_to_string(&mut answer)).await.expect("no answer").unwrap();
            let (head, served) = answer.split_once("\r\n\r\n").unwrap();
            assert!(head.starts_with("HTTP/1.1 200"), "{path}: {head}");
            assert!(head.to_ascii_lowercase().contains(&format!("content-type: {kind}")), "{path}: {head}");
            assert_eq!(served, body, "{path}");
        }
        bridge.stop().await;
    }

    #[tokio::test]
    async fn a_phone_gets_the_deck_and_later_changes() {
        let temp = Temp::new();
        let bridge = start(&temp.0, 0).await;
        let mut phone = Phone::connect(bridge.port(), bridge.key()).await.unwrap();
        let welcome = phone.receive().await.unwrap();
        assert_eq!(welcome["type"], "welcome");
        assert_eq!(welcome["deck"]["keys"].as_array().unwrap().len(), 5);
        assert_eq!(phone.ping().await.unwrap()["type"], "pong");
        assert_eq!(bridge.devices().len(), 1);
        assert_eq!(bridge.devices()[0].address, "127.0.0.1");

        // Nothing is sent when nothing changed: the next message is the answer to the ping.
        bridge.config_changed();
        sleep(Duration::from_millis(200)).await;
        assert_eq!(phone.ping().await.unwrap()["type"], "pong");

        let mut deck = welcome["deck"].clone();
        deck["keys"].as_array_mut().unwrap().truncate(2);
        temp.0.save_deck(deck).unwrap();
        bridge.config_changed();
        let config = phone.receive().await.unwrap();
        assert_eq!(config["type"], "config");
        assert_eq!(config["deck"]["keys"].as_array().unwrap().len(), 2);
        bridge.stop().await;
    }

    #[tokio::test]
    async fn stopping_drops_phones_and_a_new_key_locks_them_out() {
        let temp = Temp::new();
        let bridge = start(&temp.0, 0).await;
        let (port, old) = (bridge.port(), bridge.key().to_owned());
        let mut phone = Phone::connect(port, &old).await.unwrap();
        phone.receive().await.unwrap();
        // A connection that never gets as far as a handshake must not hold up the restart.
        let _idle = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();

        let new = temp.0.new_key().unwrap();
        bridge.stop().await;
        assert!(phone.receive().await.is_none());

        let bridge = start(&temp.0, port).await;
        assert_eq!(bridge.key(), new);
        assert!(bridge.devices().is_empty());
        assert!(Phone::connect(port, &old).await.unwrap().receive().await.is_none());
        let mut phone = Phone::connect(port, &new).await.unwrap();
        assert_eq!(phone.receive().await.unwrap()["type"], "welcome");
        bridge.stop().await;
    }
}

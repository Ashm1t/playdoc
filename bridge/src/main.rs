//! Playdoc bridge: lets the paired phone control this computer.
mod focus;
mod input;

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use axum::{
    Router,
    body::Body,
    extract::{
        ConnectInfo, DefaultBodyLimit, Query, Request, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use futures_util::StreamExt;
use input::Button;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{io::AsyncWriteExt, sync::mpsc, time::sleep};

const PORT: u16 = 8787;
const DECK: &str = include_str!("../../web/index.html");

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
}

struct App {
    token: String,
    allow_lan: bool,
    failures: AtomicU32,
}

type Reply = mpsc::UnboundedSender<String>;

/// Who may connect at all: this laptop, the Tailscale network, and (only with --lan) the home network.
fn allowed(ip: IpAddr, lan: bool) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_loopback() || (a == 100 && (64..128).contains(&b)) || (lan && v4.is_private())
        }
        IpAddr::V6(v6) => v6.is_loopback(),
    }
}

fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").expect("APPDATA is not set")).join("Playdoc")
}

/// The pairing code. Created once, then reused so the phone stays paired.
fn load_token() -> std::io::Result<String> {
    let path = data_dir().join("token.txt");
    if let Ok(saved) = std::fs::read_to_string(&path) {
        if saved.trim().len() >= 10 {
            return Ok(saved.trim().to_string());
        }
    }
    // 32 symbols, none easily confused, so each random byte maps evenly.
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 10];
    getrandom::fill(&mut bytes).expect("no random numbers available");
    let token: String = bytes.iter().map(|b| ALPHABET[(b % 32) as usize] as char).collect();
    std::fs::create_dir_all(data_dir())?;
    std::fs::write(path, &token)?;
    Ok(token)
}

fn tailscale_ip() -> Option<String> {
    let out = std::process::Command::new("tailscale").args(["ip", "-4"]).output().ok()?;
    String::from_utf8(out.stdout).ok()?.lines().next().map(|s| s.trim().to_string())
}

/// The address this laptop uses on the local network. No packet is actually sent.
fn lan_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

fn print_pairing(host: &str, token: &str) {
    let link = format!("playdoc://pair?h={host}:{PORT}&t={token}");
    if let Ok(code) = qrcode::QrCode::new(&link) {
        use qrcode::render::unicode::Dense1x2;
        let art = code.render::<Dense1x2>().dark_color(Dense1x2::Light).light_color(Dense1x2::Dark).build();
        println!("{art}");
    }
    println!("In the phone app, tap SCAN and point at the code above.");
    println!("Or type   Address: {host}:{PORT}   Code: {token}\n");
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let (allow_lan, local_only) = (has("--lan"), has("--local"));

    let token = load_token().expect("could not save the pairing code");
    let app = Arc::new(App { token: token.clone(), allow_lan, failures: AtomicU32::new(0) });

    let router = Router::new()
        .route("/", get(|| async { Html(DECK) }))
        .route("/ws", get(upgrade))
        .route("/upload", post(upload).layer(DefaultBodyLimit::disable()))
        .layer(middleware::from_fn_with_state(app.clone(), gate))
        .with_state(app);

    let bind = if local_only { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
    let listener = match tokio::net::TcpListener::bind((bind, PORT)).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Cannot listen on port {PORT}: {e}\nIs the bridge already running?");
            std::process::exit(1);
        }
    };

    println!("Playdoc bridge is running. Keep this window open.\n");
    let host = if allow_lan { lan_ip() } else { tailscale_ip() };
    match host {
        _ if local_only => println!("Local test mode. Code: {token}"),
        Some(host) => print_pairing(&host, &token),
        None => println!("No Tailscale address found. Start Tailscale, or run with --lan."),
    }
    if allow_lan {
        println!("LAN MODE: traffic on your Wi-Fi is NOT encrypted. Use it only on a network you trust.");
    }

    axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
        .await
        .expect("server stopped unexpectedly");
}

async fn gate(State(app): State<Arc<App>>, ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request, next: Next) -> Response {
    if allowed(peer.ip(), app.allow_lan) {
        next.run(req).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

/// Checks the code, slowing down and then locking out repeated wrong guesses.
async fn authorised(app: &App, token: &str) -> bool {
    if app.failures.load(Ordering::Relaxed) >= 20 {
        return false;
    }
    if token == app.token {
        app.failures.store(0, Ordering::Relaxed);
        return true;
    }
    app.failures.fetch_add(1, Ordering::Relaxed);
    sleep(Duration::from_secs(1)).await;
    false
}

async fn upgrade(State(app): State<Arc<App>>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(256 * 1024).on_upgrade(move |socket| session(socket, app))
}

async fn session(mut socket: WebSocket, app: Arc<App>) {
    // The first message must be the pairing code.
    let hello = tokio::time::timeout(Duration::from_secs(5), socket.recv()).await;
    let token = match hello {
        Ok(Some(Ok(Message::Text(t)))) => serde_json::from_str::<Value>(&t)
            .ok()
            .and_then(|v| v["token"].as_str().map(str::to_owned)),
        _ => None,
    };
    if !authorised(&app, token.as_deref().unwrap_or("")).await {
        let _ = socket.send(Message::text(json!({"type": "denied"}).to_string())).await;
        return;
    }
    let _ = socket.send(Message::text(json!({"type": "welcome", "name": std::env::var("COMPUTERNAME").unwrap_or_default()}).to_string())).await;
    println!("Deck connected");

    let (reply, mut replies) = mpsc::unbounded_channel::<String>();
    let mut held: Vec<Button> = Vec::new();
    let mut dragged = false;

    loop {
        tokio::select! {
            Some(out) = replies.recv() => {
                if socket.send(Message::text(out)).await.is_err() { break; }
            }
            incoming = tokio::time::timeout(Duration::from_secs(15), socket.recv()) => {
                // The deck pings every 3 seconds, so 15 seconds of silence means it is gone.
                let Ok(Some(Ok(message))) = incoming else { break };
                let Message::Text(text) = message else { continue };
                let Ok(command) = serde_json::from_str::<Command>(&text) else { continue };
                match command {
                    Command::Move { dx, dy } => { dragged = true; input::move_by(dx, dy) }
                    Command::Click { b } => {
                        input::click(b);
                        if b == Button::Left { report_focus(reply.clone()); }
                    }
                    Command::Button { b, down } => {
                        input::button(b, down);
                        held.retain(|&h| h != b);
                        if down { held.push(b); dragged = false; }
                        else if b == Button::Left && !dragged { report_focus(reply.clone()); }
                    }
                    other => run(other, &reply),
                }
            }
        }
    }

    // Never leave a mouse button stuck down if the phone drops mid-drag.
    for b in held {
        input::button(b, false);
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
            let started = std::process::Command::new("cmd")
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

#[derive(Deserialize)]
struct Upload {
    name: String,
    token: String,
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

async fn save(body: Body, name: &str) -> std::io::Result<PathBuf> {
    let home = std::env::var("USERPROFILE").map_err(std::io::Error::other)?;
    let dir = Path::new(&home).join("Downloads").join("Playdoc");
    tokio::fs::create_dir_all(&dir).await?;
    let (mut file, path) = create_new(&dir, &safe_name(name)).await?;
    let mut stream = body.into_data_stream();
    let copied: std::io::Result<()> = async {
        while let Some(chunk) = stream.next().await {
            file.write_all(&chunk.map_err(std::io::Error::other)?).await?;
        }
        file.flush().await
    }
    .await;
    if let Err(e) = copied {
        drop(file);
        let _ = tokio::fs::remove_file(&path).await; // do not keep half a file
        return Err(e);
    }
    Ok(path)
}

async fn upload(State(app): State<Arc<App>>, Query(q): Query<Upload>, body: Body) -> Response {
    // The app's page is loaded from inside the APK, so the browser needs this header to read the answer.
    let cors = [(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")];
    if !authorised(&app, &q.token).await {
        return (StatusCode::UNAUTHORIZED, cors).into_response();
    }
    match save(body, &q.name).await {
        Ok(path) => {
            println!("Received {}", path.display());
            (cors, "saved").into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, cors, e.to_string()).into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_trusted_networks_may_connect() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert!(allowed(ip("127.0.0.1"), false));
        assert!(allowed(ip("100.64.0.5"), false));
        assert!(!allowed(ip("192.168.1.20"), false));
        assert!(allowed(ip("192.168.1.20"), true));
        assert!(!allowed(ip("8.8.8.8"), true));
    }

    #[test]
    fn upload_names_cannot_escape_the_folder() {
        assert_eq!(safe_name("..\\..\\evil.exe"), "_.._evil.exe");
        assert_eq!(safe_name("../x"), "_x");
        assert_eq!(safe_name("..."), "file");
        assert_eq!(safe_name("CON.txt"), "_CON.txt");
        assert_eq!(safe_name("photo 1.jpg"), "photo 1.jpg");
    }
}

//! The bridge as a command-line program.
use playdoc_bridge::{Bridge, Options, config::Store, lan_ip, pairing_link, port};

fn print_pairing(address: &str, key: &str) {
    if let Ok(code) = qrcode::QrCode::new(pairing_link(address, key)) {
        use qrcode::render::unicode::Dense1x2;
        let art = code.render::<Dense1x2>().dark_color(Dense1x2::Light).light_color(Dense1x2::Dark).build();
        println!("{art}");
    }
    println!("In the phone app, tap SCAN and point at the code above. Keep it private: it is the key.");
    println!("Or type   Address: {address}   Code: {key}\n");
    println!("The phone must be on the same network. If Windows asks about the firewall, allow it.");
}

#[tokio::main]
async fn main() {
    let local_only = std::env::args().any(|a| a == "--local");
    let port = port();
    let options = Options { store: Store::open(), port, local_only, on_change: Box::new(|| {}) };
    let bridge = match Bridge::start(options).await {
        Ok(bridge) => bridge,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    println!("Playdoc bridge is running. Keep this window open.\n");
    let key = bridge.key();
    match lan_ip() {
        _ if local_only => println!("Local test mode. Code: {key}"),
        Some(host) => print_pairing(&format!("{host}:{port}"), key),
        None => println!("No network found. Connect to Wi-Fi and start again."),
    }
    bridge.wait().await;
}

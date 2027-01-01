//! Playdoc bridge: lets the paired phone control this computer.
pub mod config;
mod focus;
mod input;
mod secure;
mod server;

pub use input::key_names;
pub use server::{Bridge, Device, Options, computer_name, lan_ip};

const PORT: u16 = 8787;

/// The port to use. `PLAYDOC_PORT` is only for running a second copy while testing; the phone expects the default.
pub fn port() -> u16 {
    std::env::var("PLAYDOC_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(PORT)
}

/// The link held in the pairing QR code.
pub fn pairing_link(address: &str, key: &str) -> String {
    format!("playdoc://pair?h={address}&t={key}")
}

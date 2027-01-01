//! Playdoc for the desktop: runs the bridge in the tray, and is the workbench for what the phone shows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use playdoc_bridge::config::{Deck, Plugin, PluginEntry, PluginReport, Store};
use playdoc_bridge::{Bridge, Device, Options, computer_name, lan_ip, pairing_link, port};
use serde::Serialize;
use serde_json::Value;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    running: bool,
    error: Option<String>,
    computer: String,
    address: Option<String>,
    code: String,
    qr_svg: String,
    devices: Vec<Device>,
}

/// The bridge, or why it is not running.
#[derive(Default)]
struct Link {
    bridge: Option<Bridge>,
    error: Option<String>,
    /// The status the window was last told.
    told: Option<Status>,
}

struct Desk {
    link: tokio::sync::Mutex<Link>,
    /// Locked while files are changed, so two edits cannot cross.
    store: Mutex<Store>,
    /// The plugin the user last looked at. Only that can be installed.
    inspected: Mutex<Option<(PathBuf, Plugin)>>,
}

impl Desk {
    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the deck, then passes it on to connected phones.
    async fn edit(&self, change: impl FnOnce(&Store) -> Result<Deck>) -> Result<Deck> {
        let deck = change(&self.store())?;
        if let Some(bridge) = &self.link.lock().await.bridge {
            bridge.config_changed();
        }
        Ok(deck)
    }
}

fn qr_svg(link: &str) -> String {
    use qrcode::render::svg::Color;
    qrcode::QrCode::new(link)
        .map(|code| code.render::<Color>().min_dimensions(240, 240).dark_color(Color("#000")).light_color(Color("#fff")).build())
        .unwrap_or_default()
}

fn status(link: &Link, store: &Store) -> Status {
    let (code, address, devices) = match &link.bridge {
        Some(bridge) => (bridge.key().to_owned(), lan_ip().map(|ip| format!("{ip}:{}", bridge.port())), bridge.devices()),
        None => (store.key().unwrap_or_default(), None, Vec::new()),
    };
    Status {
        running: link.bridge.is_some(),
        error: link.error.clone(),
        computer: computer_name(),
        qr_svg: address.as_ref().map(|a| qr_svg(&pairing_link(a, &code))).unwrap_or_default(),
        address,
        code,
        devices,
    }
}

/// Tells the window the status if it is different from last time.
fn tell(app: &AppHandle, link: &mut Link) -> Status {
    let now = status(link, &app.state::<Desk>().store());
    if link.told.as_ref() != Some(&now) {
        let _ = app.emit("playdoc://status", &now);
        link.told = Some(now.clone());
    }
    now
}

async fn refresh(app: AppHandle) {
    let desk = app.state::<Desk>();
    let mut link = desk.link.lock().await;
    tell(&app, &mut link);
}

/// Starts the bridge, first stopping the one that is running.
async fn restart(app: &AppHandle, link: &mut Link) -> Status {
    if let Some(bridge) = link.bridge.take() {
        bridge.stop().await;
    }
    let handle = app.clone();
    let options = Options {
        store: app.state::<Desk>().store().clone(),
        port: port(),
        // As in the command-line bridge: for testing without opening the port to the network.
        local_only: std::env::args().any(|a| a == "--local"),
        on_change: Box::new(move || {
            tauri::async_runtime::spawn(refresh(handle.clone()));
        }),
    };
    match Bridge::start(options).await {
        Ok(bridge) => (link.bridge, link.error) = (Some(bridge), None),
        Err(e) => link.error = Some(e),
    }
    tell(app, link)
}

#[tauri::command]
async fn get_status(desk: State<'_, Desk>) -> Result<Status> {
    let link = desk.link.lock().await;
    Ok(status(&link, &desk.store()))
}

#[tauri::command]
async fn restart_bridge(app: AppHandle, desk: State<'_, Desk>) -> Result<Status> {
    Ok(restart(&app, &mut *desk.link.lock().await).await)
}

#[tauri::command]
async fn reset_pairing(app: AppHandle, desk: State<'_, Desk>) -> Result<Status> {
    let mut link = desk.link.lock().await;
    desk.store().new_key()?;
    Ok(restart(&app, &mut link).await)
}

#[tauri::command]
async fn get_deck(desk: State<'_, Desk>) -> Result<Deck> {
    Ok(desk.store().deck())
}

#[tauri::command]
async fn save_deck(desk: State<'_, Desk>, deck: Value) -> Result<Deck> {
    desk.edit(|s| s.save_deck(deck)).await
}

#[tauri::command]
async fn reset_deck(desk: State<'_, Desk>) -> Result<Deck> {
    desk.edit(Store::reset_deck).await
}

#[tauri::command]
async fn list_plugins(desk: State<'_, Desk>) -> Result<Vec<PluginEntry>> {
    Ok(desk.store().plugins())
}

#[tauri::command]
async fn inspect_plugin(desk: State<'_, Desk>, path: PathBuf) -> Result<PluginReport> {
    let (plugin, report) = desk.store().inspect_plugin(&path)?;
    *desk.inspected.lock().unwrap_or_else(PoisonError::into_inner) = Some((path, plugin));
    Ok(report)
}

/// Installs what `inspect_plugin` showed, even if the file has been swapped since.
#[tauri::command]
async fn install_plugin(desk: State<'_, Desk>, path: PathBuf) -> Result<Vec<PluginEntry>> {
    let seen = desk.inspected.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let plugin = seen.filter(|(p, _)| *p == path).ok_or("Look at what the plugin does before installing it")?.1;
    desk.store().install_plugin(&plugin)
}

#[tauri::command]
async fn set_plugin_enabled(desk: State<'_, Desk>, id: String, enabled: bool) -> Result<Vec<PluginEntry>> {
    desk.store().set_plugin_enabled(&id, enabled)
}

#[tauri::command]
async fn remove_plugin(desk: State<'_, Desk>, id: String) -> Result<Vec<PluginEntry>> {
    desk.store().remove_plugin(&id)
}

#[tauri::command]
async fn apply_plugin_deck(desk: State<'_, Desk>, id: String) -> Result<Deck> {
    desk.edit(|s| s.apply_plugin_deck(&id)).await
}

#[tauri::command]
async fn export_plugin(desk: State<'_, Desk>, meta: Value, path: PathBuf) -> Result<()> {
    desk.store().export_plugin(meta, &path)
}

#[tauri::command]
fn key_names() -> Vec<String> {
    playdoc_bridge::key_names()
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Stops the bridge first, so nothing stays held down on the computer.
fn quit(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let bridge = app.state::<Desk>().link.lock().await.bridge.take();
        if let Some(bridge) = bridge {
            bridge.stop().await;
        }
        app.exit(0);
    });
}

fn setup(app: &mut tauri::App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let open = MenuItem::with_id(app, "open", "Open", true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    TrayIconBuilder::new()
        .icon(app.default_window_icon().ok_or("the app has no icon")?.clone())
        .tooltip("Playdoc")
        .menu(&Menu::with_items(app, &[&open, &exit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show(app),
            "quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show(tray.app_handle());
            }
        })
        .build(app)?;

    let app = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        {
            let desk = app.state::<Desk>();
            let mut link = desk.link.lock().await;
            restart(&app, &mut link).await;
        }
        // The computer's address changes when it joins another network, and nothing announces that.
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            refresh(app.clone()).await;
        }
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        // Must come first, so a second copy ends before it starts anything.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_dialog::init())
        .manage(Desk { link: Default::default(), store: Mutex::new(Store::open()), inspected: Mutex::default() })
        .setup(setup)
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            restart_bridge,
            reset_pairing,
            get_deck,
            save_deck,
            reset_deck,
            list_plugins,
            inspect_plugin,
            install_plugin,
            set_plugin_enabled,
            remove_plugin,
            apply_plugin_deck,
            export_plugin,
            key_names,
        ])
        .run(tauri::generate_context!())
        .expect("Playdoc could not start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_has_the_agreed_shape() {
        let dir = std::env::temp_dir().join(format!("playdoc-desktop-test-{}", std::process::id()));
        let link = Link { error: Some("port taken".into()), ..Default::default() };
        let value = serde_json::to_value(status(&link, &Store::new(dir.clone()))).unwrap();
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(value["running"], false);
        assert_eq!(value["error"], "port taken");
        assert_eq!(value["address"], Value::Null);
        assert_eq!(value["qrSvg"], "");
        assert_eq!(value["code"].as_str().unwrap().len(), 26);
        assert!(value["devices"].as_array().unwrap().is_empty());
    }

    #[test]
    fn the_pairing_code_is_drawn_as_svg() {
        assert!(qr_svg(&pairing_link("192.168.1.2:8787", "KEY")).contains("<svg"));
    }
}

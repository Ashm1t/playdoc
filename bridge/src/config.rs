//! What the phone shows: the deck, and plugins that offer other decks, as files in the data folder.
//! Plugins come from strangers, so every file is checked in full before any of it is used.
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::input;

const MAX_FILE: u64 = 1024 * 1024;
const MAX_TEXT: usize = 2000;

type Result<T> = std::result::Result<T, String>;

// ---------- formats ----------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deck {
    pub deck: u32,
    pub pointer: Pointer,
    pub keys: Vec<DeckKey>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pointer {
    pub speed: f64,
    pub scroll_speed: f64,
    pub natural_scroll: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeckKey {
    pub label: String,
    pub icon: Icon,
    pub action: Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Icon {
    Copy,
    Paste,
    File,
    Claude,
    Discord,
    Keys,
    Enter,
    Stop,
    Mute,
    Open,
    Prompt,
    Remote,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    Builtin { name: Builtin },
    Hotkey { combo: String },
    Text { text: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Builtin {
    Copy,
    Paste,
    File,
    Claude,
    Discord,
    Keyboard,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plugin {
    #[serde(rename = "playdocPlugin")]
    pub format: u32,
    #[serde(flatten)]
    pub meta: Meta,
    pub deck: Deck,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginEntry {
    #[serde(flatten)]
    pub meta: Meta,
    pub enabled: bool,
    pub has_deck: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginReport {
    #[serde(flatten)]
    pub entry: PluginEntry,
    pub keys: Vec<String>,
    pub texts: Vec<String>,
    pub changes_deck: bool,
    pub warnings: Vec<String>,
    pub installed: bool,
}

// ---------- checks ----------

/// Ids become file names, so nothing that could mean another folder or a device gets through.
pub fn check_id(id: &str) -> Result<()> {
    let plain = (1..=64).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !plain {
        return Err("An id must be 1 to 64 characters, using only a-z, 0-9 and hyphens".into());
    }
    let device = ["con", "prn", "aux", "nul"].contains(&id)
        || (id.len() == 4 && (id.starts_with("com") || id.starts_with("lpt")) && id.as_bytes()[3].is_ascii_digit());
    if device { Err(format!("\"{id}\" is a name Windows keeps for itself. Choose another id")) } else { Ok(()) }
}

/// Characters that are invisible or reverse the text around them, so what you read is not what is there.
fn misleading(c: char) -> bool {
    matches!(c, '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
}

/// A single line of text shown to people.
fn check_line(what: &str, text: &str, min: usize, max: usize) -> Result<()> {
    let length = text.chars().count();
    if length > max || length < min || (min > 0 && text.trim().is_empty()) {
        return Err(format!("{what} must be {min} to {max} characters"));
    }
    if text.chars().any(|c| c.is_control() || misleading(c)) {
        return Err(format!("{what} contains characters that cannot be shown"));
    }
    Ok(())
}

fn check_combo(combo: &str) -> Result<()> {
    if combo.is_empty() {
        return Err("Choose a key".into());
    }
    if combo.split('+').count() > 5 {
        return Err("A combination can have at most 5 keys".into());
    }
    if input::is_hotkey(combo) { Ok(()) } else { Err(format!("\"{}\" is not a key Playdoc can press", shorten(combo))) }
}

fn shorten(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(40).collect()
}

fn check_range(what: &str, value: f64, min: f64, max: f64) -> Result<()> {
    if (min..=max).contains(&value) { Ok(()) } else { Err(format!("{what} must be between {min} and {max}")) }
}

impl Default for Deck {
    fn default() -> Self {
        let key = |label: &str, icon, name| DeckKey { label: label.into(), icon, action: Action::Builtin { name } };
        Self {
            deck: 1,
            pointer: Pointer { speed: 1.0, scroll_speed: 1.0, natural_scroll: false },
            keys: vec![
                key("Copy", Icon::Copy, Builtin::Copy),
                key("Paste", Icon::Paste, Builtin::Paste),
                key("Send file", Icon::File, Builtin::File),
                key("Claude", Icon::Claude, Builtin::Claude),
                key("Discord", Icon::Discord, Builtin::Discord),
            ],
        }
    }
}

trait Check {
    fn check(&self) -> Result<()>;
}

impl Check for Deck {
    fn check(&self) -> Result<()> {
        if self.deck != 1 {
            return Err("This deck was made for a different version of Playdoc".into());
        }
        check_range("Pointer speed", self.pointer.speed, 0.25, 3.0)?;
        check_range("Scroll speed", self.pointer.scroll_speed, 0.25, 3.0)?;
        if !(1..=6).contains(&self.keys.len()) {
            return Err("A deck has 1 to 6 keys".into());
        }
        for (i, key) in self.keys.iter().enumerate() {
            let named = |e| format!("Key {}: {e}", i + 1);
            check_line("The label", &key.label, 1, 12).map_err(named)?;
            match &key.action {
                Action::Builtin { .. } => Ok(()),
                Action::Hotkey { combo } => check_combo(combo),
                Action::Text { text } if text.is_empty() => Err("Enter the text to type".into()),
                Action::Text { text } if text.chars().count() > MAX_TEXT => {
                    Err(format!("The text can be at most {MAX_TEXT} characters"))
                }
                // Other control characters would act as keys that no one was shown.
                Action::Text { text } if text.chars().any(|c| c.is_control() && c != '\n' && c != '\t') => {
                    Err("The text contains control characters".into())
                }
                Action::Text { .. } => Ok(()),
            }
            .map_err(named)?;
        }
        Ok(())
    }
}

impl Check for Meta {
    fn check(&self) -> Result<()> {
        check_id(&self.id)?;
        check_line("The plugin's name", &self.name, 1, 80)?;
        check_line("The plugin's version", &self.version, 1, 32)?;
        check_line("The author", &self.author, 0, 80)?;
        check_line("The description", &self.description.replace(['\n', '\r'], " "), 0, 1000)
    }
}

impl Check for Plugin {
    fn check(&self) -> Result<()> {
        if self.format != 1 {
            return Err("This plugin was made for a different version of Playdoc".into());
        }
        self.meta.check()?;
        self.deck.check()
    }
}

fn parse<T: DeserializeOwned + Check>(text: &str) -> Result<T> {
    let value: T = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("The file is not valid: {e}"))?;
    value.check()?;
    Ok(value)
}

/// Checks something the workbench sent.
fn accept<T: DeserializeOwned + Check>(value: serde_json::Value) -> Result<T> {
    let value: T = serde_json::from_value(value).map_err(|e| format!("This cannot be saved: {e}"))?;
    value.check()?;
    Ok(value)
}

// ---------- files ----------

fn read(path: &Path) -> Result<String> {
    let failed = |e: std::io::Error| format!("Could not read {}: {e}", path.display());
    if !std::fs::metadata(path).map_err(failed)?.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    let mut text = String::new();
    std::fs::File::open(path).map_err(failed)?.take(MAX_FILE + 1).read_to_string(&mut text).map_err(failed)?;
    if text.len() as u64 > MAX_FILE { Err("The file is larger than 1 MB".into()) } else { Ok(text) }
}

/// Replaces the file in one step, so a crash cannot leave half of it.
fn write(path: &Path, text: &str) -> Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&temporary, text))
        .and_then(|()| std::fs::rename(&temporary, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&temporary);
            format!("Could not save {}: {e}", path.display())
        })
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    write(path, &serde_json::to_string_pretty(value).map_err(|e| e.to_string())?)
}

/// Returns false if there was no such file.
fn remove(path: &Path) -> Result<bool> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("Could not delete {}: {e}", path.display())),
    }
}

/// The Playdoc data folder.
#[derive(Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// `%APPDATA%\Playdoc`
    pub fn open() -> Self {
        Self::new(PathBuf::from(std::env::var_os("APPDATA").expect("APPDATA is not set")).join("Playdoc"))
    }

    /// The pairing key, 130 random bits. Created once, then reused so the phone stays paired.
    pub fn key(&self) -> Result<String> {
        match std::fs::read_to_string(self.dir.join("key.txt")) {
            Ok(saved) if saved.trim().len() == 26 => Ok(saved.trim().to_owned()),
            _ => self.new_key(),
        }
    }

    /// Replaces the pairing key. A running bridge keeps the old one until it restarts.
    pub fn new_key(&self) -> Result<String> {
        // 32 symbols, none easily confused, so each random byte maps evenly.
        const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        let mut bytes = [0u8; 26];
        getrandom::fill(&mut bytes).map_err(|e| format!("No random numbers available: {e}"))?;
        let key: String = bytes.iter().map(|b| ALPHABET[(b % 32) as usize] as char).collect();
        write(&self.dir.join("key.txt"), &key)?;
        Ok(key)
    }

    pub fn deck(&self) -> Deck {
        let path = self.dir.join("deck.json");
        if !path.exists() {
            return Deck::default();
        }
        read(&path).and_then(|text| parse(&text)).unwrap_or_else(|e| {
            eprintln!("Using the standard deck: {e}");
            Deck::default()
        })
    }

    pub fn save_deck(&self, deck: serde_json::Value) -> Result<Deck> {
        let deck: Deck = accept(deck)?;
        write_json(&self.dir.join("deck.json"), &deck)?;
        Ok(deck)
    }

    pub fn reset_deck(&self) -> Result<Deck> {
        remove(&self.dir.join("deck.json"))?;
        Ok(Deck::default())
    }

    fn plugin_path(&self, id: &str) -> PathBuf {
        self.dir.join("plugins").join(format!("{id}.playdocplugin"))
    }

    /// Installed plugins in id order, and whether each is on.
    fn load_plugins(&self) -> Vec<(Plugin, bool)> {
        let path = self.dir.join("plugins.json");
        let disabled: Option<BTreeSet<String>> = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}')).ok(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(BTreeSet::new()),
            Err(_) => None,
        };
        // If the list is damaged, turn everything off instead of turning back on what the user had off.
        let enabled = |id: &str| disabled.as_ref().is_some_and(|off| !off.contains(id));
        let mut found = Vec::new();
        for file in std::fs::read_dir(self.dir.join("plugins")).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".playdocplugin") else { continue };
            match read(&file.path()).and_then(|text| parse::<Plugin>(&text)) {
                Ok(plugin) if plugin.meta.id == id => found.push((plugin, enabled(id))),
                Ok(_) => eprintln!("Skipping {name}: its name does not match the plugin's id"),
                // One damaged file must not stop the rest.
                Err(e) => eprintln!("Skipping {name}: {e}"),
            }
        }
        found.sort_by(|(a, _), (b, _)| a.meta.id.cmp(&b.meta.id));
        found
    }

    fn save_disabled(&self, plugins: &[(Plugin, bool)]) -> Result<()> {
        let off: Vec<&str> = plugins.iter().filter(|(_, on)| !on).map(|(p, _)| p.meta.id.as_str()).collect();
        write_json(&self.dir.join("plugins.json"), &off)
    }

    pub fn plugins(&self) -> Vec<PluginEntry> {
        self.load_plugins().into_iter().map(|(plugin, enabled)| entry(&plugin, enabled)).collect()
    }

    pub fn set_plugin_enabled(&self, id: &str, enabled: bool) -> Result<Vec<PluginEntry>> {
        check_id(id)?;
        let mut plugins = self.load_plugins();
        plugins.iter_mut().find(|(p, _)| p.meta.id == id).ok_or("That plugin is not installed")?.1 = enabled;
        self.save_disabled(&plugins)?;
        Ok(self.plugins())
    }

    pub fn remove_plugin(&self, id: &str) -> Result<Vec<PluginEntry>> {
        check_id(id)?;
        let mut plugins = self.load_plugins();
        if !remove(&self.plugin_path(id))? {
            return Err("That plugin is not installed".into());
        }
        plugins.retain(|(p, _)| p.meta.id != id);
        self.save_disabled(&plugins)?;
        Ok(self.plugins())
    }

    /// Makes an enabled plugin's deck the user's deck.
    pub fn apply_plugin_deck(&self, id: &str) -> Result<Deck> {
        check_id(id)?;
        let (plugin, on) = self.load_plugins().into_iter().find(|(p, _)| p.meta.id == id).ok_or("That plugin is not installed")?;
        if !on {
            return Err("Turn the plugin on before using its deck".into());
        }
        write_json(&self.dir.join("deck.json"), &plugin.deck)?;
        Ok(plugin.deck)
    }

    /// Reads a plugin file without installing it, and lists everything it can do.
    pub fn inspect_plugin(&self, path: &Path) -> Result<(Plugin, PluginReport)> {
        let plugin: Plugin = parse(&read(path)?)?;
        let installed = self.load_plugins().into_iter().find(|(p, _)| p.meta.id == plugin.meta.id);
        let report = report(&plugin, installed);
        Ok((plugin, report))
    }

    /// Saves an inspected plugin. Only the parts that were checked are written, never the original file.
    pub fn install_plugin(&self, plugin: &Plugin) -> Result<Vec<PluginEntry>> {
        plugin.check()?;
        write_json(&self.plugin_path(&plugin.meta.id), plugin)?;
        Ok(self.plugins())
    }

    /// Writes the user's deck as a plugin for others to install.
    pub fn export_plugin(&self, meta: serde_json::Value, path: &Path) -> Result<()> {
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("playdocplugin")) {
            return Err("The file name must end in .playdocplugin".into());
        }
        write_json(path, &Plugin { format: 1, meta: accept(meta)?, deck: self.deck() })
    }
}

fn entry(plugin: &Plugin, enabled: bool) -> PluginEntry {
    PluginEntry { meta: plugin.meta.clone(), enabled, has_deck: true }
}

fn report(plugin: &Plugin, installed: Option<(Plugin, bool)>) -> PluginReport {
    let mut keys = BTreeSet::new();
    let mut texts = Vec::new();
    let mut warnings = Vec::new();
    for key in &plugin.deck.keys {
        match &key.action {
            Action::Hotkey { combo } => {
                keys.insert(combo.clone());
            }
            Action::Text { text } => {
                if text.contains('\n') {
                    keys.insert("Enter".into());
                    warnings.push(format!("The \"{}\" key presses Enter as it types, so it can run commands", key.label));
                }
                if text.contains('\t') {
                    keys.insert("Tab".into());
                }
                if text.chars().any(misleading) {
                    warnings.push(format!("The \"{}\" key types hidden characters, so its text may not be what it seems", key.label));
                }
                texts.push(text.clone());
            }
            Action::Builtin { name } => {
                let presses: &[&str] = match name {
                    Builtin::Copy => &["Ctrl+Insert"],
                    Builtin::Paste => &["Ctrl+V"],
                    Builtin::Discord => &["Ctrl+Shift+M", "Ctrl+Shift+D"],
                    Builtin::Claude => &["Ctrl+V", "Enter", "Escape"],
                    Builtin::File | Builtin::Keyboard => &[],
                };
                keys.extend(presses.iter().map(|&k| k.to_owned()));
            }
        }
    }
    if let Some((old, _)) = &installed {
        warnings.push(format!("Replaces version {} of this plugin", old.meta.version));
    }
    PluginReport {
        entry: entry(plugin, installed.as_ref().is_none_or(|(_, on)| *on)),
        keys: keys.into_iter().collect(),
        texts,
        changes_deck: true,
        warnings,
        installed: installed.is_some(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// A data folder that is deleted afterwards.
    pub(crate) struct Temp(pub Store);

    impl Temp {
        pub(crate) fn new() -> Self {
            let mut n = [0u8; 8];
            getrandom::fill(&mut n).unwrap();
            Self(Store::new(std::env::temp_dir().join(format!("playdoc-test-{:x}", u64::from_le_bytes(n)))))
        }
        fn put(&self, name: &str, text: &str) -> PathBuf {
            let path = self.0.dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        }
        fn install(&self, plugin: &Value) -> Result<Vec<PluginEntry>> {
            let path = self.put("incoming.playdocplugin", &plugin.to_string());
            self.0.install_plugin(&self.0.inspect_plugin(&path)?.0)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0.dir);
        }
    }

    fn plugin(id: &str) -> Value {
        json!({"playdocPlugin": 1, "id": id, "name": "Test", "version": "1", "author": "", "description": "", "deck": Deck::default()})
    }

    fn deck_with(action: Value) -> Value {
        let mut deck = serde_json::to_value(Deck::default()).unwrap();
        deck["keys"] = json!([{"label": "Key", "icon": "keys", "action": action}]);
        deck
    }

    #[test]
    fn ids_cannot_leave_the_folder() {
        for bad in ["", "..", "../x", "a/b", "a\\b", "A", "a.b", "a b", "c:", "a\0", "é", "nul", "com1", "a\n", &"a".repeat(65)] {
            assert!(check_id(bad).is_err(), "{bad:?}");
        }
        for good in ["a", "my-plugin-2", "company", "com", &"a".repeat(64)] {
            assert!(check_id(good).is_ok(), "{good:?}");
        }
        let t = Temp::new();
        assert!(t.0.apply_plugin_deck("..\\x").is_err());
        assert!(t.0.remove_plugin("../plugins").is_err());
        assert!(t.0.set_plugin_enabled("../x", true).is_err());
        assert!(!t.0.dir.exists());
    }

    #[test]
    fn decks_are_checked() {
        let t = Temp::new();
        let good = [
            json!({"type": "hotkey", "combo": "Ctrl+Shift+M"}),
            json!({"type": "hotkey", "combo": "Alt+F4"}),
            json!({"type": "text", "text": "héllo\n"}),
            json!({"type": "builtin", "name": "keyboard"}),
        ];
        for action in good {
            let saved = t.0.save_deck(deck_with(action)).unwrap();
            assert_eq!(t.0.deck(), saved);
        }
        let bad = [
            json!({"type": "hotkey", "combo": "MouseLeft"}),
            json!({"type": "hotkey", "combo": "Ctrl+Nope"}),
            json!({"type": "hotkey", "combo": ""}),
            json!({"type": "hotkey", "combo": "Ctrl+"}),
            json!({"type": "hotkey", "combo": "A+B+C+D+E+F"}),
            json!({"type": "text", "text": "x".repeat(2001)}),
            json!({"type": "text", "text": "a\u{8}"}),
            json!({"type": "builtin", "name": "format"}),
            json!({"type": "run", "command": "calc"}),
        ];
        for action in bad {
            assert!(t.0.save_deck(deck_with(action.clone())).is_err(), "{action}");
        }
        for (pointer, value) in [("/pointer/speed", json!(0.2)), ("/pointer/scrollSpeed", json!(3.1)), ("/deck", json!(2)),
            ("/keys", json!([])), ("/keys/0/label", json!("")), ("/keys/0/label", json!("1234567890123")), ("/keys/0/icon", json!("skull"))]
        {
            let mut deck = serde_json::to_value(Deck::default()).unwrap();
            *deck.pointer_mut(pointer).unwrap() = value;
            assert!(t.0.save_deck(deck).is_err(), "{pointer}");
        }
        assert_eq!(t.0.reset_deck().unwrap(), Deck::default());
        assert_eq!(t.0.deck(), Deck::default());
        assert!(t.0.reset_deck().is_ok());
    }

    #[test]
    fn files_from_before_game_mode_was_removed_still_load() {
        let t = Temp::new();
        let mut deck = deck_with(json!({"type": "hotkey", "combo": "F5"}));
        deck["gameButton"] = json!(true);
        t.put("deck.json", &deck.to_string());
        assert_eq!(t.0.deck().keys.len(), 1);
        let mut old = plugin("old");
        old["deck"] = deck;
        old["doctrols"] = json!([{"id": "some-game", "doctrol": 1}]);
        assert_eq!(t.install(&old).unwrap().len(), 1);
        assert!(!std::fs::read_to_string(t.0.plugin_path("old")).unwrap().contains("some-game"));
        old.as_object_mut().unwrap().remove("deck");
        assert!(t.install(&old).is_err());
    }

    #[test]
    fn damaged_files_are_skipped() {
        let t = Temp::new();
        t.put("deck.json", "{ not json");
        t.put("plugins/bad.playdocplugin", "[]");
        t.put("plugins/huge.playdocplugin", &" ".repeat(MAX_FILE as usize + 1));
        t.put("plugins/renamed.playdocplugin", &plugin("other").to_string());
        t.put("plugins/good.playdocplugin", &format!("\u{feff}{}", plugin("good")));
        assert_eq!(t.0.deck(), Deck::default());
        let ids: Vec<_> = t.0.plugins().into_iter().map(|p| p.meta.id).collect();
        assert_eq!(ids, ["good"]);
    }

    #[test]
    fn hostile_plugins_are_refused() {
        let t = Temp::new();
        for bad in ["../../evil", "..\\evil", "C:\\evil", "", "nul"] {
            assert!(t.install(&plugin(bad)).is_err(), "{bad}");
        }
        for (field, value) in [("playdocPlugin", json!(2)), ("name", json!("abc\u{202e}def")), ("version", json!("")), ("deck", json!({}))] {
            let mut p = plugin("ok");
            p[field] = value;
            assert!(t.install(&p).is_err(), "{field}");
        }
        let huge = t.put("huge.playdocplugin", &format!("{}{}", plugin("ok"), " ".repeat(MAX_FILE as usize)));
        assert!(t.0.inspect_plugin(&huge).unwrap_err().contains("1 MB"));
        let deep = t.put("deep.playdocplugin", &"[".repeat(100_000));
        assert!(t.0.inspect_plugin(&deep).is_err());
        assert!(t.0.inspect_plugin(&t.0.dir).is_err());
        assert!(!t.0.dir.join("plugins").exists());
    }

    #[test]
    fn a_report_lists_everything_a_plugin_can_press_and_type() {
        let t = Temp::new();
        let mut p = plugin("pack");
        p["deck"] = deck_with(json!({"type": "text", "text": "calc\n"}));
        p["deck"]["keys"].as_array_mut().unwrap().extend([
            json!({"label": "Close", "icon": "stop", "action": {"type": "hotkey", "combo": "Alt+F4"}}),
            json!({"label": "Paste", "icon": "paste", "action": {"type": "builtin", "name": "paste"}}),
        ]);
        let path = t.put("p.playdocplugin", &p.to_string());
        let (parsed, report) = t.0.inspect_plugin(&path).unwrap();
        assert_eq!(report.keys, ["Alt+F4", "Ctrl+V", "Enter"]);
        assert_eq!(report.texts, ["calc\n"]);
        assert!(!report.installed);
        assert!(report.warnings.iter().any(|w| w.contains("presses Enter")));
        let flat = serde_json::to_value(&report).unwrap();
        assert_eq!((&flat["id"], &flat["changesDeck"], &flat["enabled"]), (&json!("pack"), &json!(true), &json!(true)));

        // Installing leaves the deck alone until the user picks it.
        t.0.install_plugin(&parsed).unwrap();
        assert_eq!(t.0.deck(), Deck::default());
        t.0.apply_plugin_deck("pack").unwrap();
        assert_eq!(t.0.deck().keys.len(), 3);
        assert!(t.0.inspect_plugin(&path).unwrap().1.installed);
        t.0.set_plugin_enabled("pack", false).unwrap();
        assert!(t.0.apply_plugin_deck("pack").is_err());
    }

    #[test]
    fn plugins_switch_off_and_stay_off() {
        let t = Temp::new();
        t.install(&plugin("one")).unwrap();
        t.install(&plugin("two")).unwrap();
        t.0.set_plugin_enabled("one", false).unwrap();
        t.install(&plugin("one")).unwrap();
        assert_eq!(t.0.plugins().iter().map(|p| p.enabled).collect::<Vec<_>>(), [false, true]);
        t.put("plugins.json", "oops");
        assert!(t.0.plugins().iter().all(|p| !p.enabled));
        t.0.set_plugin_enabled("two", true).unwrap();
        assert_eq!(t.0.plugins().iter().map(|p| p.enabled).collect::<Vec<_>>(), [false, true]);
        assert_eq!(t.0.remove_plugin("one").unwrap().len(), 1);
        assert!(t.0.remove_plugin("one").is_err());
        assert!(t.0.set_plugin_enabled("one", true).is_err());
    }

    #[test]
    fn an_exported_plugin_can_be_installed_elsewhere() {
        let (t, other) = (Temp::new(), Temp::new());
        let deck = t.0.save_deck(deck_with(json!({"type": "hotkey", "combo": "F5"}))).unwrap();
        let meta = json!({"id": "pack", "name": "Pack", "version": "1.0", "author": "me", "description": "two\nlines"});
        let path = t.0.dir.join("out.playdocplugin");
        assert!(t.0.export_plugin(meta.clone(), &t.0.dir.join("out.bat")).is_err());
        assert!(t.0.export_plugin(json!({"id": "../x"}), &path).is_err());
        t.0.export_plugin(meta, &path).unwrap();
        other.0.install_plugin(&other.0.inspect_plugin(&path).unwrap().0).unwrap();
        assert_eq!(other.0.apply_plugin_deck("pack").unwrap(), deck);
    }

    #[test]
    fn the_key_is_kept_until_replaced() {
        let t = Temp::new();
        let key = t.0.key().unwrap();
        assert_eq!(key.len(), 26);
        assert_eq!(t.0.key().unwrap(), key);
        assert_ne!(t.0.new_key().unwrap(), key);
        assert_ne!(t.0.key().unwrap(), key);
    }
}

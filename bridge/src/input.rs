//! Everything that pretends to be a mouse or keyboard, using the Windows `SendInput` call.
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};

fn send(inputs: &[INPUT]) {
    if !inputs.is_empty() {
        unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    }
}

fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn keyboard(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

#[derive(Clone, Copy, serde::Deserialize, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    Left,
    Right,
}

pub fn move_by(dx: i32, dy: i32) {
    send(&[mouse(dx.clamp(-4000, 4000), dy.clamp(-4000, 4000), 0, MOUSEEVENTF_MOVE)]);
}

pub fn button(which: Button, down: bool) {
    let flags = match (which, down) {
        (Button::Left, true) => MOUSEEVENTF_LEFTDOWN,
        (Button::Left, false) => MOUSEEVENTF_LEFTUP,
        (Button::Right, true) => MOUSEEVENTF_RIGHTDOWN,
        (Button::Right, false) => MOUSEEVENTF_RIGHTUP,
    };
    send(&[mouse(0, 0, 0, flags)]);
}

pub fn click(which: Button) {
    button(which, true);
    button(which, false);
}

/// `dy` is finger travel in pixels. 120 wheel units make one notch.
pub fn scroll(dy: i32) {
    send(&[mouse(0, 0, dy.clamp(-500, 500) * 4, MOUSEEVENTF_WHEEL)]);
}

/// Arrow and navigation keys must be flagged "extended", or NumLock can change their meaning.
fn key_flags(vk: VIRTUAL_KEY) -> KEYBD_EVENT_FLAGS {
    if [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_INSERT, VK_DELETE, VK_HOME, VK_END].contains(&vk) {
        KEYEVENTF_EXTENDEDKEY
    } else {
        KEYBD_EVENT_FLAGS(0)
    }
}

fn tap(vk: VIRTUAL_KEY, times: usize) {
    let mut inputs = Vec::new();
    for _ in 0..times.min(5000) {
        inputs.push(keyboard(vk, 0, key_flags(vk)));
        inputs.push(keyboard(vk, 0, key_flags(vk) | KEYEVENTF_KEYUP));
    }
    send(&inputs);
}

pub fn backspace(n: usize) {
    tap(VK_BACK, n);
}

/// Move the text cursor: negative goes left, positive goes right.
pub fn caret(n: i32) {
    tap(if n < 0 { VK_LEFT } else { VK_RIGHT }, n.unsigned_abs() as usize);
}

/// Types any text, including emoji and other scripts, independent of the keyboard layout.
pub fn text(s: &str) {
    for (i, line) in s.chars().take(20_000).collect::<String>().split('\n').enumerate() {
        if i > 0 {
            tap(VK_RETURN, 1);
        }
        let mut inputs = Vec::new();
        for unit in line.encode_utf16() {
            inputs.push(keyboard(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE));
            inputs.push(keyboard(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
        send(&inputs);
    }
}

fn virtual_key(name: &str) -> Option<VIRTUAL_KEY> {
    Some(match name {
        "Ctrl" => VK_CONTROL,
        "Shift" => VK_SHIFT,
        "Alt" => VK_MENU,
        "Enter" => VK_RETURN,
        "Escape" => VK_ESCAPE,
        "Tab" => VK_TAB,
        "Insert" => VK_INSERT,
        "ArrowUp" => VK_UP,
        "ArrowDown" => VK_DOWN,
        "ArrowLeft" => VK_LEFT,
        "ArrowRight" => VK_RIGHT,
        "Space" => VK_SPACE,
        "CapsLock" => VK_CAPITAL,
        _ => match name.as_bytes() {
            [c] if c.is_ascii_alphanumeric() => VIRTUAL_KEY(c.to_ascii_uppercase() as u16),
            [b'F', number @ ..] => {
                let n: u16 = std::str::from_utf8(number).ok()?.parse().ok()?;
                (1..=12).contains(&n).then(|| VIRTUAL_KEY(VK_F1.0 + n - 1))?
            }
            _ => return None,
        },
    })
}

/// Every name that can be used in a combination.
pub fn key_names() -> Vec<String> {
    let named = ["Ctrl", "Shift", "Alt", "Space", "Enter", "Escape", "Tab", "CapsLock", "Insert"];
    let arrows = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"];
    let own = |names: &[&str]| names.iter().map(|&n| n.to_owned()).collect::<Vec<_>>();
    let mut all = own(&named);
    all.extend(own(&arrows));
    all.extend(('A'..='Z').chain('0'..='9').map(String::from));
    all.extend((1..=12).map(|n| format!("F{n}")));
    all
}

/// Whether every part of a combination such as "Ctrl+Shift+M" is a known name.
pub fn is_hotkey(combo: &str) -> bool {
    parse(combo).is_some()
}

fn parse(combo: &str) -> Option<Vec<VIRTUAL_KEY>> {
    combo.split('+').map(virtual_key).collect()
}

/// Presses a combination such as "Ctrl+Shift+M", then releases it in reverse order.
pub fn hotkey(combo: &str) {
    let Some(keys) = parse(combo) else { return };
    let down = keys.iter().map(|&k| keyboard(k, 0, key_flags(k)));
    let up = keys.iter().rev().map(|&k| keyboard(k, 0, key_flags(k) | KEYEVENTF_KEYUP));
    send(&down.chain(up).collect::<Vec<_>>());
}

/// Title of the window that would receive keystrokes right now.
pub fn front_window_title() -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(GetForegroundWindow(), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combinations() {
        assert_eq!(parse("Ctrl+Shift+M"), Some(vec![VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'M' as u16)]));
        assert_eq!(parse("Enter"), Some(vec![VK_RETURN]));
        assert_eq!(parse("F"), Some(vec![VIRTUAL_KEY(b'F' as u16)]));
        assert_eq!(parse("F12"), Some(vec![VK_F12]));
        for bad in ["Ctrl+Nope", "F0", "F13", "F+1+", "", "MouseLeft"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn every_listed_name_works() {
        for name in key_names() {
            assert!(is_hotkey(&name), "{name}");
        }
    }
}

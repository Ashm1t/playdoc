<p align="center"><img src="assets/logo.png" alt="Playdoc" width="100%"></p>

# Playdoc

**Your phone, turned into a red control deck for your Windows computer.**
Trackpad, mouse buttons, keyboard, clipboard, file transfer and shortcut keys, on one curved panel.

Version 1.1 controls one computer. That is the beginning, not the plan's end.

## The deck

<p align="center"><img src="docs/screens/controls.png" alt="Landscape control deck" width="100%"></p>

<p align="center"><img src="docs/screens/typing.png" alt="Portrait typing canvas" width="300"></p>

Click a text box on your computer and a keyboard button appears. Tap it and the phone turns upright into a typing canvas.
You can edit what you wrote, drag on the canvas to keep moving the mouse, and use the
Left and Right buttons above the keyboard to click. Clicking starts a fresh canvas.

## Get started

1. Download `Playdoc.apk` and `Playdoc-desktop.exe` from the [latest release](../../releases/latest).
2. Install the APK on your phone (Android 11 or newer). Allow installs from your browser or file manager when asked.
3. Put the computer and phone on the same Wi-Fi network (a phone hotspot works too).
4. Run `Playdoc-desktop.exe`. Windows may warn that it is unsigned (**More info**, then **Run anyway**). Allow it through the firewall, on public networks too if your Wi-Fi is marked public.
5. In the app, tap **Scan code** and point at the QR code on the Connect screen.

No account or other app is needed. The status line shows the delay to your computer in milliseconds.
If the computer's address changes, the Android app finds it again by itself.

**Stuck on "Connecting"?** Check the firewall prompt, and that your router does not isolate Wi-Fi devices from each other (guest networks often do).

**iPhone (iOS 17 or newer, experimental):** download `Playdoc.ipa` and install it with [Sideloadly](https://sideloadly.io/) or [AltStore](https://altstore.io/) using your Apple ID.
Trust the profile under **Settings > General > VPN & Device Management**, and turn on Developer Mode if asked.
With a free Apple ID it has to be reinstalled every 7 days. It has been launched in the iOS Simulator, not yet tried on a real iPhone.

## Desktop app

`Playdoc-desktop.exe` runs the link to your phone and is where you set it up. Closing the window leaves it in the tray.

- **Connect:** the QR code, connected phones, and pairing reset.
- **Deck:** up to six home keys (built-in actions, hotkeys or text), pointer and scroll speed. Saved changes reach the phone at once.
- **Plugins:** share your deck as a single file, or install someone else's. A plugin holds data only, never a program, and shows every key it can press and text it can type before you install it.

It needs the Microsoft Edge WebView2 runtime, which Windows 11 already has. `playdoc-bridge.exe` is the same link as a console program, without the window.

## Controls

| Do this | Result |
|---|---|
| Drag | Move the pointer |
| Tap / two-finger tap | Left / right click |
| Two-finger drag | Scroll |
| Tap, then drag | Click and drag |
| Hold **Left**, drag with the other thumb | Click and drag |
| Click a text box, then tap the floating keyboard button | Typing canvas |
| Round icon on the canvas, or Back | Return to the deck |
| Tap the name at the top left | Pairing screen |

| Key | What it does |
|---|---|
| Copy / Paste | Moves clipboard text between computer and phone |
| Send file | Saves to `Downloads\Playdoc` on the computer |
| Discord | Mute, deafen, open (uses Discord's default shortcuts) |
| Claude | Paste context, start Claude Code remote control |

## Security

A paired phone has **full control** of your computer, so keep the QR code private.

- Every message is encrypted (AES-256-GCM) with a key carried in the QR code, with fresh session keys on each connection.
- Only devices on your local network are accepted.
- To unpair every phone, use **Reset pairing** in the desktop app.

## Limits in 1.1

- Windows only on the computer side.
- Both devices must be on the same network.
- Programs running as administrator, and UAC prompts, ignore input from the bridge.
- Some apps do not report their text boxes, so no keyboard button appears. **Claude > Prompt** opens the keyboard anywhere.
- Enter at the end of the text sends the line and clears the canvas.
- Playdoc does not start with Windows and cannot wake a sleeping computer.

## Build it yourself

```powershell
# Desktop app (Rust, needs the Tauri CLI: cargo install tauri-cli)
cd desktop\src-tauri
cargo tauri build --no-bundle

# Console bridge
cd ..\..\bridge
cargo build --release

# App (JDK 17 and the Android SDK)
cd ..\android
.\gradlew assembleRelease
```

| Folder | Contents |
|---|---|
| `bridge/` | The link to the phone, in Rust: a library and a console program |
| `desktop/` | The desktop app (Tauri) |
| `web/` | The deck interface, shared by the apps and the bridge: `index.html`, `style.css`, one script per part in `js/` |
| `web/shared/` | The icons and deck geometry, also used by the desktop app |
| `android/` | The native Android shell |
| `ios/` | The iPhone shell, built on macOS with `bash ios/build.sh` |
| `assets/` | Logo and icon |

## Where this is going

- macOS support
- Bluetooth
- Recognising devices through the camera
- Controlling more than one computer, and things that are not computers

## License

[GNU General Public License v3.0](LICENSE).
Copyright (C) 2026 ashm1t.
This program comes with no warranty.

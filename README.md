<p align="center"><img src="assets/logo.png" alt="Playdoc" width="100%"></p>

# Playdoc

**Your phone, turned into a red control deck for your Windows computer.**
Trackpad, mouse buttons, keyboard, clipboard, file transfer and shortcut keys, on one curved panel.

Version 1.0 controls one computer. That is the beginning, not the plan's end.

## The deck

<p align="center"><img src="docs/screens/controls.png" alt="Landscape control deck" width="100%"></p>

<p align="center"><img src="docs/screens/typing.png" alt="Portrait typing canvas" width="300"></p>

Click a text box on your computer and the phone turns upright into a typing canvas.
You can edit what you wrote, drag on the canvas to keep moving the mouse, and use the
Left and Right buttons above the keyboard to click. Clicking starts a fresh canvas.

## Get started

1. Download `Playdoc.apk` and `playdoc-bridge.exe` from the [latest release](../../releases/latest).
2. Install the APK on your phone (Android 11 or newer). Allow installs from your browser or file manager when asked.
3. Put the computer and phone on the same [Tailscale](https://tailscale.com/) network.
4. Run `playdoc-bridge.exe`. Windows may warn that it is unsigned (**More info**, then **Run anyway**). Allow it through the firewall.
5. In the app, tap **Scan code** and point at the QR code in the bridge window.

**iPhone (iOS 17 or newer, experimental):** download `Playdoc.ipa` and install it with [Sideloadly](https://sideloadly.io/) or [AltStore](https://altstore.io/) using your Apple ID.
Trust the profile under **Settings > General > VPN & Device Management**, and turn on Developer Mode if asked.
With a free Apple ID it has to be reinstalled every 7 days. It has been launched in the iOS Simulator, not yet tried on a real iPhone.

**Without Tailscale:** run `playdoc-bridge.exe --lan` with both devices on the same Wi-Fi.
That traffic is **not encrypted**, so use it only on a network you trust.

**Stuck on "Connecting"?** If your Tailscale network has access rules, the phone must be allowed to reach the computer on TCP port `8787`.

## Controls

| Do this | Result |
|---|---|
| Drag | Move the pointer |
| Tap / two-finger tap | Left / right click |
| Two-finger drag | Scroll |
| Tap, then drag | Click and drag |
| Hold **Left**, drag with the other thumb | Click and drag |
| Click a text box, or press **Keys** | Typing canvas |
| Round icon on the canvas, or Back | Return to the deck |
| Tap the name at the top left | Pairing screen |

| Key | What it does |
|---|---|
| Copy / Paste | Moves clipboard text between computer and phone |
| Send file | Saves to `Downloads\Playdoc` on the computer |
| Discord | Mute, deafen, open (uses Discord's default shortcuts) |
| Claude | Paste context, start Claude Code remote control |

## Security

A paired phone has **full control** of your computer, so treat the pairing code like a password.

- By default only this computer and your Tailscale network can connect.
- `--lan` also accepts your local network, without encryption.
- To unpair every phone, delete `%APPDATA%\Playdoc\token.txt` and restart the bridge.

## Limits in 1.0

- Windows only on the computer side.
- Programs running as administrator, and UAC prompts, ignore input from the bridge.
- Some apps do not report their text boxes. Use the **Keys** button there.
- Enter at the end of the text sends the line and clears the canvas.
- The bridge does not start with Windows and cannot wake a sleeping computer.

## Build it yourself

```powershell
# Bridge (Rust)
cd bridge
cargo build --release

# App (JDK 17 and the Android SDK)
cd ..\android
.\gradlew assembleRelease
```

| Folder | Contents |
|---|---|
| `bridge/` | The Windows bridge, in Rust |
| `web/` | The deck interface, shared by the app and the bridge |
| `android/` | The native Android shell |
| `ios/` | The iPhone shell, built on macOS with `bash ios/build.sh` |
| `assets/` | Logo and icon |

## Where this is going

- Encrypted direct connection on Wi-Fi, no third-party network needed
- Bluetooth
- Recognising devices through the camera
- Controlling more than one computer, and things that are not computers

## License

[GNU General Public License v3.0](LICENSE).
Copyright (C) 2026 ashm1t.
This program comes with no warranty.

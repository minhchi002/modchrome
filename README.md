# 🌊 Hydro Chrome Theme

**A cinematic Chrome theming system with live video wallpaper, glassmorphic New Tab, and frame color presets.**

Native Rust daemon renders D3D11 video overlays on Chrome windows. Chrome MV3 extension provides a custom New Tab with animated boot sequence, voice notifications, and a built-in Theme Studio.

---

## ✨ Features

- **Live Video Wallpaper** — Hardware-decoded video rendered via `Direct3D 11 + DirectComposition + MediaFoundation` as a transparent overlay on Chrome's window. Smart Glow filter keeps text readable.
- **Glassmorphic New Tab** — Clock, greeting, search composer, speed dial shortcuts, and Sketch Bloom Reveal animation with Zero Live Blur pre-baked canvas textures.
- **Starfield Boot HUD** — Interactive 6-stage boot sequence on first browser session launch with SFX and voice.
- **Chrome Frame Themes** — Theme color packages for each preset (Furina/Sunny, Gemini-chan, WLOP Cosmic, Sasuke, Obsidian).
- **Voice Notifications** — Download completion announcements via custom voice clips.
- **Theme Studio** — In-extension modal (`Ctrl+Shift+H`) to switch presets, manage media, control overlay, and import/export config.
- **DWM Border Coloring** — Native Windows accent border synced with the active theme.
- **Auto-pause** — Video overlay pauses when Chrome is minimized or unfocused.
- **EcoQoS** — Daemon runs at Below Normal priority with Windows EcoQoS for minimal resource impact.

---

## 🎨 Theme Presets

| Preset | Accent | Style |
|--------|--------|-------|
| **One Piece Sunny** | Ocean Cyan & Solar Amber | Thousand Sunny live MP4 + ornament glass |
| **Furina Live** | Ocean Blue | Hydro Focalors live MP4 |
| **Gemini-chan Live** | Violet & Neon Pink | Snowy violet live MP4 + Tawa voice |
| **WLOP Cosmic** | Starlight Amber & Cyan | Cosmic Violin 2K + filigree ornament |
| **Sasuke Sharingan** | Crimson & Violet | Mangekyou & Rinnegan live MP4 |
| **Midnight Obsidian** | Soft Violet & Cyan | Pure CSS gradient (zero media decode) |

---

## 📦 Project Structure

```
├── assets/                     # Bundled media
│   ├── videos/                 # Live wallpaper MP4s
│   ├── images/                 # Posters, wallpapers, icons
│   ├── voice/                  # Tawa voice clips
│   ├── fonts/                  # Mali woff2
│   └── svg/                    # Decorative SVGs
├── bin/                        # Pre-built native daemon binary
│   └── HydroChromeDaemon.exe
├── extension/                  # Chrome MV3 Extension
│   ├── manifest.json
│   ├── newtab.html / newtab.js # Custom New Tab + Studio UI
│   ├── newtab.css              # Zero-blur liquid glass styles
│   ├── popup.html / popup.js   # Action popup quick-switcher
│   ├── background.js           # Service worker (daemon + voice bridge)
│   ├── sketch_boot.js          # Sketch Bloom Reveal + Boot HUD engine
│   ├── themes.js               # Theme registry & color tokens
│   ├── content.js / css        # Scrollbar theming, dark/fullscreen telemetry
│   ├── offscreen.html / js       # Audio playback document
│   └── icons/
├── frame-themes/               # Chrome frame color themes (5 presets)
│   ├── hydro-furina/
│   ├── hydro-gemini/
│   ├── hydro-cosmic/
│   ├── hydro-sasuke/
│   └── hydro-obsidian/
├── rust-daemon/                # Native Rust overlay daemon
│   ├── Cargo.toml
│   ├── build.rs                # HLSL shader compilation
│   └── src/
│       ├── main.rs             # Entrypoint, Chrome launcher, watchdog
│       ├── config.rs           # Config management, media catalog
│       ├── http_server.rs      # HTTP API (port 47821)
│       └── overlay.rs          # D3D11 + DirectComposition renderer
├── scripts/                    # Installer & extension identity
│   ├── install-win.ps1
│   ├── uninstall-win.ps1
│   └── com.hydro.chrome.theme.json
├── INSTALL.bat                 # 1-Click Windows setup
├── LAUNCH_HYDRO_CHROME.bat     # Launch Chrome with Glass Frame + Daemon
└── UNINSTALL.bat               # Restore shortcuts & unregister Native Host
```

---

## 🔧 Building

### Rust Daemon (Windows only)
Pre-built binary is already included in `bin/HydroChromeDaemon.exe`. To rebuild from source:
```powershell
cd rust-daemon
cargo build --release
# Binary -> target/release/HydroChromeDaemon.exe
Copy-Item target\release\HydroChromeDaemon.exe ..\bin\HydroChromeDaemon.exe -Force
```
Requires **Rust 1.85+** (edition 2024) with `x86_64-pc-windows-gnu` or `x86_64-pc-windows-msvc`.

---

## 🚀 Installation (Windows)

1. Run **`INSTALL.bat`** (registers the Chrome Native Messaging Host in `HKCU`, backs up & patches shortcuts, and starts the daemon).
2. Open Chrome and navigate to `chrome://extensions`.
3. Enable **Developer mode** (top-right toggle).
4. Click **Load unpacked** → select the **`extension/`** folder.
5. *(Optional)* Click **Load unpacked** → select a folder inside **`frame-themes/`** (e.g. `frame-themes/hydro-furina`) for synced top-bar colors.
6. Launch Chrome via **`LAUNCH_HYDRO_CHROME.bat`** or your patched desktop shortcut, open a New Tab, and press **`Ctrl+Shift+H`** (or click **⚙ Studio**) to customize!

---

## 🔌 Daemon HTTP API

The daemon listens on `http://127.0.0.1:47821` with these endpoints:

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/ping`, `/health` | GET | Health & overlay status |
| `/config` | GET / POST | Read / patch theme configuration |
| `/user_media_list` | GET | List uploaded media in `user_media/` |
| `/assets/*`, `/user_media/*` | GET | Serve media with HTTP Range support |
| `/upload?name=...` | POST | Upload media (BLAKE3 deduplicated) |
| `/delete_media` | POST | Delete user media by URL/name |
| `/tab_state` | POST | Receive tab dark/fullscreen/New Tab telemetry |
| `/action` | POST | Execute `{"cmd":"refresh_overlay"}` or `{"cmd":"shutdown"}` |

---

## ⚙️ Tech Stack

- **Rust** — Native daemon with zero-cost abstractions
- **Direct3D 11 + DirectComposition** — Hardware video overlay
- **MediaFoundation** — Hardware-decoded video playback
- **Chrome MV3** — Modern extension architecture
- **Canvas 2D** — Sketch Bloom Reveal (Canny edge + 8-seed bloom)
- **Web Audio** — Voice notification playback via Offscreen API

---

## 📄 License

MIT

---

## 🤝 Contributing

PRs welcome! Ideas for contribution:
- macOS/Linux overlay support
- New theme presets
- Additional boot sequences
- Custom shader effects

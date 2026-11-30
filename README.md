# 🌊 Hydro Chrome Theme

**A cinematic Chrome theming system with live video wallpaper, glassmorphic New Tab, and frame color presets.**

Native Rust daemon renders D3D11 video overlays on Chrome windows. Chrome MV3 extension provides a custom New Tab with animated boot sequence, voice notifications, and a built-in Theme Studio.

---

## ✨ Features

- **Live Video Wallpaper** — Hardware-decoded video rendered via `Direct3D 11 + DirectComposition + MediaFoundation` as a transparent overlay on Chrome's window. Smart Glow filter keeps text readable.
- **Glassmorphic New Tab** — Clock, greeting, search composer, speed dial shortcuts, and Sketch Bloom Reveal animation.
- **Starfield Boot HUD** — Interactive 6-stage boot sequence on first launch with SFX and voice.
- **Chrome Frame Themes** — CRX color packages for each preset (Furina, Gemini, WLOP Cosmic, Sasuke, Obsidian).
- **Voice Notifications** — Task completion announcements via custom voice clips.
- **Theme Studio** — In-extension modal to switch presets, manage media, control overlay, and import/export config.
- **DWM Border Coloring** — Native Windows accent border synced with the active theme.
- **Auto-pause** — Video overlay pauses when Chrome is minimized or unfocused.
- **EcoQoS** — Daemon runs at Below Normal priority with Windows EcoQoS for minimal resource impact.

---

## 🎨 Theme Presets

| Preset | Accent | Style |
|--------|--------|-------|
| **Hydro Furina** | Ocean Blue | Calm waters, anime aesthetic |
| **Gemini-chan** | Neon Pink-Purple | Cyberpunk, vibrant glow |
| **WLOP Cosmic** | Starlight Cyan | Ethereal, celestial art |
| **Sasuke** | Crimson-Violet | Dark, Sharingan energy |
| **Obsidian** | Deep Black-Violet | Minimal, stealth |

---

## 📦 Project Structure

```
├── assets/                     # Bundled media
│   ├── videos/                 # Live wallpaper MP4s
│   ├── images/                 # Posters, wallpapers, icons
│   ├── voice/                  # Tawa voice clips
│   ├── fonts/                  # Mali woff2
│   └── svg/                    # Decorative SVGs
├── extension/                  # Chrome MV3 Extension
│   ├── manifest.json
│   ├── background.js           # Service worker (daemon bridge)
│   ├── newtab.css              # New Tab glassmorphic styles
│   ├── sketch_boot.js          # Bloom reveal + Boot HUD engine
│   ├── themes.js               # Theme registry & color tokens
│   ├── content.js/css          # Scrollbar theming, dark detection
│   ├── offscreen.html/js       # Audio playback document
│   └── icons/
├── rust-daemon/                # Native Rust overlay daemon
│   ├── Cargo.toml
│   ├── build.rs                # HLSL shader compilation
│   └── src/
│       ├── main.rs             # Entrypoint, Chrome launcher, watchdog
│       ├── config.rs           # Config management, media catalog
│       ├── http_server.rs      # HTTP API (port 47821)
│       └── overlay.rs          # D3D11 + DirectComposition renderer
├── frame-themes/               # CRX Chrome frame color themes
│   ├── hydro-furina/
│   ├── hydro-gemini/
│   ├── hydro-cosmic/
│   └── hydro-sasuke/
├── scripts/                    # Installer & identity
├── bin/                        # Pre-built daemon binary
├── user_media/                 # User-added media files
└── backup/                     # Config backups
```

---

## 🔧 Building

### Rust Daemon (Windows only)
```powershell
cd rust-daemon
cargo build --release
# Binary → target/release/HydroChromeDaemon.exe
cp target/release/HydroChromeDaemon.exe ../bin/
```
Requires **Rust 1.75+** with `x86_64-pc-windows-gnu` or `x86_64-pc-windows-msvc`.

### Chrome Extension
1. Open `chrome://extensions`
2. Enable **Developer mode**
3. Click **Load unpacked** → select the `extension/` folder

---

## 🚀 Installation

1. Build or download `HydroChromeDaemon.exe` to `bin/`.
2. Run the install script to register the Native Messaging Host.
3. Load the extension unpacked in Chrome.
4. Launch Chrome with enhanced features:
   ```
   chrome.exe --enable-features=kGlassFrame,kDesktopGlowUp,kGlassExpandOnHoverEnabled
   ```
5. Open a New Tab — the boot sequence plays, then the glassmorphic UI appears.

---

## 🔌 Daemon HTTP API

The daemon listens on `http://127.0.0.1:47821` with these endpoints:

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/ping` | GET | Health check |
| `/config` | GET/PUT | Read/write theme configuration |
| `/assets/*` | GET | Serve media files (videos, images, voice) |
| `/upload` | POST | Upload custom media |
| `/tab_state` | POST | Receive tab focus/fullscreen telemetry |
| `/action/*` | POST | Trigger overlay actions |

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

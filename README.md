# Neon Island

A lightweight, native-feeling Dynamic Island desktop companion for Windows 11 built with **Rust**, **Tauri 2**, **Win32 / WinRT / WASAPI / COM WMI APIs**, **React**, **TypeScript**, and **Framer Motion**.

## Highlights

- **Genuine Windows 11 Desktop Overlay**
  - Frameless, transparent, always-on-top overlay using `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST` and DWM corner/border suppression so it never steals keyboard focus or appears in Alt-Tab/taskbar.
  - Atomic Win32 cursor hit-testing (`ClientToScreen` + `GetCursorPos`) toggles `WS_EX_TRANSPARENT` click-through outside the exact capsule bounds.
  - Multi-monitor enumeration, Per-Monitor DPI scaling, drag-to-reposition via grip handle with magnetic center snap, and smart fullscreen hiding.
- **Media & Music**
  - **Windows GSMTC + Juice WRLD API (`juicewrldapi.com`)**: System-wide media detection (Spotify, Chrome/Edge/Firefox/YouTube, Apple Music, VLC) plus built-in 999 Radio shuffle & 2,800+ song catalog search (`Released`, `Unreleased`, `Sessions`).
  - **Live Synced Lyrics**: Parses LRC timestamps (`[m:ss.xx]`) for live scrolling lyrics in the capsule and Media panel with click-to-seek.
  - **Real WASAPI Audio Spectrum**: Native Windows WASAPI loopback analyzer driving live frequency-reactive equalizer bars (auto-sleeps when silent).
  - **Adaptive Album Art Glow**: Extracts the dominant color from active album art to subtly tint the capsule bloom and progress bar.
- **Controls, Privacy & Hardware**
  - **Animated Volume & Screen Brightness Bar**: Native Core Audio (`IAudioEndpointVolume`) master volume/mute, COM WMI (`WmiSetBrightness`) + DXVA2 brightness sliders, mouse-wheel step, and automatic hardware-key HUD pill.
  - **Mic / Camera Privacy Dots + 1-Click Mic Mute**: iPhone-style glowing orange (mic) and green (camera) indicators via Windows ConsentStore plus instant mic mute.
  - **Bluetooth Battery Pill**: Native Win32 Bluetooth + SetupAPI battery level detection with connection toast.
  - **Quick Snip & Eyedropper Color Picker**: Launch Windows Snipping Tool or pick any screen pixel (`Alt+Shift+C`) to copy `#RRGGBB` with a live color swatch toast.
- **Productivity Shelf & Hotkeys**
  - **Drop Zone File Shelf**: Drag files onto Neon Island to pin them in a floating shelf for quick open/reveal.
  - **Clipboard History Shelf**: 10-item deduplicated clipboard history with 1-click re-copy.
  - **Live Browser Download Watcher**: Monitors `%USERPROFILE%\Downloads` for active `.crdownload` / `.part` downloads with speed and 1-click open when complete.
  - **Quick Notes Scratchpad**: Auto-saved local scratchpad inside the island.
  - **Global Hotkeys**: `Alt+Space` (toggle island), `Alt+Shift+P` (play/pause), `Alt+Shift+N` (next track), `Alt+Shift+F` (focus timer), `Alt+Shift+C` (color picker).
- **System, Weather, Calendar & Focus**
  - **System & GPU Telemetry**: CPU, RAM, Network Up/Down, Battery, and GPU utilization/temperature (NVIDIA `nvidia-smi` + native Windows PDH GPU counters for Intel/AMD).
  - **Weather (Open-Meteo)**: Current conditions, feels-like, H/L, humidity, wind, and 6-hour forecast with local disk cache.
  - **Calendar & Agenda**: Live clock, date, next-event countdown, local events, and `.ics` import.
  - **Focus Timer & Ambient Noise**: Pomodoro timer paired with a built-in Web Audio procedural soundboard (Rain, Brown Noise, Lo-Fi Vinyl Crackle, Deep Drone).

## Running & Building

### Prerequisites
- Windows 11 (64-bit) with WebView2 Runtime (built into Windows 11)
- Node.js 20+ & npm
- Rust (`rustup`) — `x86_64-pc-windows-msvc` (with Visual Studio C++ & Windows SDK) or `x86_64-pc-windows-gnu` (with MinGW-W64 `gcc`)

### Setup & Commands

```powershell
# 1. Install frontend dependencies
npm install

# 2. Run frontend unit tests & production build
npm test
npm run build

# 3. Run Rust unit tests
cargo test --manifest-path src-tauri\Cargo.toml

# 4. Build standalone release binary (embeds dist/ via custom-protocol)
cargo build --release --features custom-protocol --manifest-path src-tauri\Cargo.toml
```

> **Note for MinGW / GNU toolchain users:** If building with `+stable-x86_64-pc-windows-gnu`, copy `WebView2Loader.dll` from `src-tauri\target\release\build\webview2-com-sys-*\out\x64\` next to `neon-island.exe`, and build from a space-free path (or 8.3 short path) so GNU `windres` handles paths cleanly.

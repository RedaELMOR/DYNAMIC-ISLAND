# Neon Island

A lightweight, native-feeling Dynamic Island desktop companion for Windows 11 built with **Rust**, **Tauri 2**, **Win32 / WinRT APIs**, **React**, **TypeScript**, and **Framer Motion**.

## Highlights

- **Genuine Windows 11 Desktop Overlay**
  - Frameless, transparent, always-on-top overlay anchored at the top center of the chosen display.
  - Uses `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST` and DWM corner/border suppression so it never appears in Alt-Tab/taskbar and never steals keyboard focus.
  - Dynamic Win32 cursor hit-testing toggles click-through (`WS_EX_TRANSPARENT`) automatically outside the live capsule bounds.
  - Multi-monitor enumeration, Per-Monitor DPI scaling awareness, horizontal drag-to-reposition with magnetic snap-to-center, and automatic fullscreen hiding (`SHQueryUserNotificationState` + foreground rect detection).
- **Modular Feature Providers**
  - **Media (Windows GSMTC + Juice WRLD API)**: System-wide media detection (Spotify, Chrome/Edge/YouTube, Apple Music, VLC, Media Player) with album artwork, scrubbable timeline, previous/play-pause/next controls, and GPU-composited audio visualizer — plus a built-in **Juice WRLD API** (`juicewrldapi.com`) direct audio streamer with 999 Radio shuffle, catalog search, category filters (`Released`, `Unreleased`, `Sessions`), seeking, and volume controls.
  - **PC Volume & Screen Brightness Bar**: Native Windows Core Audio (`IAudioEndpointVolume`) master volume/mute control and COM WMI (`WmiMonitorBrightnessMethods`) + DXVA2 brightness control, featuring spring-animated draggable/scrollable pill bars in the `Controls` tab and an automatic compact HUD pill when hardware volume/brightness keys are pressed.
  - **Weather (Open-Meteo)**: Current temperature, feels-like, condition glyphs, high/low, humidity, wind speed, and 6-hour forecast with local disk caching and resilient offline fallback (no API key required).
  - **System Monitoring**: Selective low-overhead CPU & RAM telemetry with live SVG sparklines, real-time network upload/download throughput, and Win32 battery/charging status with low-battery alerts.
  - **Notifications**: Windows `UserNotificationListener` integration (when permitted by Windows privacy settings), plus app grouping, deduplication, privacy mode, dismissal, and instant test banner previews.
  - **Calendar & Time**: Live clock, formatted date, next-event countdown, upcoming agenda, local event creation, and `.ics` file import.
  - **Contextual Activities**: Built-in Pomodoro / Focus timer (shrinks into an active countdown chip in idle mode) and zero-overhead clipboard sequence toast.
- **Persistent Settings & System Tray**
  - Dedicated frameless dark Settings window accessible from the island gear button or system tray.
  - Atomic JSON persistence under `%APPDATA%\NeonIsland\` (`settings.json`, `weather_cache.json`, `calendar_events.json`).
  - Windows Startup toggle via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

## Architecture

```text
src-tauri/src/
├── core/
│   ├── config.rs         # Settings schema & sanitization
│   ├── events.rs         # Typed Tokio broadcast + Tauri event bus
│   └── state.rs          # Shared runtime snapshot & hit-test rect state
├── persistence/
│   └── store.rs          # Atomic JSON persistence
├── windows_api/
│   ├── overlay.rs        # Win32 overlay styles, multi-monitor, DPI, cursor hit-testing
│   ├── fullscreen.rs     # Fullscreen application detection
│   ├── startup.rs        # Registry startup registration
│   └── clipboard.rs      # Sequence-number clipboard toast watcher
└── providers/
    ├── media.rs          # Windows GSMTC worker + album art cache
    ├── system.rs         # Selective sysinfo + Win32 battery status
    ├── weather.rs        # Open-Meteo geocoding, forecast & disk cache
    ├── notifications.rs  # WinRT listener + grouping/dedup/privacy engine
    ├── calendar.rs       # Local events + .ics parser + countdown engine
    └── focus.rs          # Focus/Pomodoro session controller

src/
├── api/tauri.ts          # Typed IPC bridge & event subscriptions
├── state/useIslandStore.ts
├── components/
│   ├── Island.tsx        # 7-state animated capsule shell
│   ├── SettingsApp.tsx   # Dedicated Settings window
│   └── panels/           # Media, Weather, System, Calendar, Focus panels
└── styles/               # Obsidian design tokens, island & settings CSS
```

## Running & Building

### Prerequisites
- Windows 11 (64-bit) with WebView2 Runtime (built into Windows 11)
- Node.js 20+ & npm
- Rust (`rustup`) — either `x86_64-pc-windows-msvc` (with Visual Studio C++ & Windows SDK) or `x86_64-pc-windows-gnu` (with MinGW-W64 `gcc`)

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


import { useEffect, useState } from "react";
import {
  Bell,
  Calendar,
  CloudSun,
  Gauge,
  LayoutGrid,
  Monitor,
  Palette,
  RotateCcw,
  Sliders,
  Trash2,
  X,
} from "lucide-react";
import {
  addCalendarEvent,
  closeSettingsWindow,
  deleteCalendarEvent,
  getInitialSnapshot,
  importIcsText,
  listAvailableMonitors,
  refreshWeather,
  resetSettings,
  sendTestNotification,
  subscribeIslandEvents,
  updateSettings,
} from "../api/tauri";
import { DEFAULT_SETTINGS } from "../state/useIslandStore";
import type { AppSettings, CalendarSnapshot, MonitorInfo } from "../types/island";
import { formatEventTime } from "../utils/format";

type Section =
  | "general"
  | "appearance"
  | "display"
  | "modules"
  | "weather"
  | "calendar"
  | "notifications";

const ACCENT_PRESETS = [
  { name: "Electric Violet", hex: "#9B7BFF" },
  { name: "Cyan", hex: "#61DFFF" },
  { name: "Emerald", hex: "#65E6AD" },
  { name: "Amber", hex: "#FFB86C" },
  { name: "Rose", hex: "#FF6B9D" },
];

function Toggle({
  checked,
  onChange,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      className={`toggle ${checked ? "on" : ""}`}
      onClick={() => onChange(!checked)}
    >
      <span className="toggle-knob" />
    </button>
  );
}

export function SettingsApp() {
  const [section, setSection] = useState<Section>("general");
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [calendar, setCalendar] = useState<CalendarSnapshot>({
    events: [],
    nextEvent: null,
    countdownLabel: null,
    minutesUntilNext: null,
  });
  const [notifAccess, setNotifAccess] = useState<string>("checking");
  const [statusMsg, setStatusMsg] = useState<string>("");

  // Quick calendar event form
  const [evTitle, setEvTitle] = useState("");
  const [evTime, setEvTime] = useState(() => {
    const d = new Date(Date.now() + 30 * 60000);
    const pad = (n: number) => n.toString().padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
  });
  const [evLocation, setEvLocation] = useState("");

  useEffect(() => {
    getInitialSnapshot()
      .then((snap) => {
        setSettings(snap.settings);
        setCalendar(snap.calendar);
        setNotifAccess(snap.notificationAccess);
      })
      .catch(() => {});

    listAvailableMonitors()
      .then(setMonitors)
      .catch(() => {});

    let unlisteners: Array<() => void> = [];
    subscribeIslandEvents({
      onSettings: (s) => setSettings(s),
      onCalendar: (c) => setCalendar(c),
    }).then((fns) => {
      unlisteners = fns;
    });

    return () => unlisteners.forEach((fn) => fn());
  }, []);

  useEffect(() => {
    document.documentElement.style.setProperty("--accent", settings.accentColor);
  }, [settings.accentColor]);

  const apply = (updater: (prev: AppSettings) => AppSettings) => {
    const next = updater(settings);
    setSettings(next);
    updateSettings(next)
      .then((saved) => setSettings(saved))
      .catch((err) => setStatusMsg(String(err)));
  };

  const handleReset = () => {
    resetSettings()
      .then((saved) => {
        setSettings(saved);
        setStatusMsg("Defaults restored");
        window.setTimeout(() => setStatusMsg(""), 2500);
      })
      .catch(() => {});
  };

  const handleAddEvent = async () => {
    if (!evTitle.trim()) return;
    const dt = new Date(evTime);
    if (Number.isNaN(dt.getTime())) return;
    try {
      const updated = await addCalendarEvent({
        title: evTitle.trim(),
        startIso: dt.toISOString(),
        location: evLocation.trim() || undefined,
        color: settings.accentColor,
      });
      setCalendar(updated);
      setEvTitle("");
      setEvLocation("");
    } catch (err) {
      setStatusMsg(String(err));
    }
  };

  const handleIcsUpload = async (file: File | null) => {
    if (!file) return;
    const text = await file.text();
    try {
      const updated = await importIcsText(text);
      setCalendar(updated);
      setStatusMsg(`Imported events from ${file.name}`);
      window.setTimeout(() => setStatusMsg(""), 3000);
    } catch (err) {
      setStatusMsg(String(err));
    }
  };

  const navItems: Array<{ id: Section; label: string; icon: typeof Sliders }> = [
    { id: "general", label: "General", icon: Sliders },
    { id: "appearance", label: "Appearance", icon: Palette },
    { id: "display", label: "Position & Display", icon: Monitor },
    { id: "modules", label: "Modules & Metrics", icon: LayoutGrid },
    { id: "weather", label: "Weather", icon: CloudSun },
    { id: "calendar", label: "Calendar", icon: Calendar },
    { id: "notifications", label: "Notifications & Perf", icon: Gauge },
  ];

  return (
    <div className="settings-window">
      <div className="settings-titlebar" data-tauri-drag-region>
        <div className="settings-brand">
          <span className="brand-pill-glyph" />
          <span>Neon Island Settings</span>
          {statusMsg && <span className="status-badge ok">{statusMsg}</span>}
        </div>
        <div className="titlebar-controls">
          <button
            className="icon-btn"
            onClick={() => closeSettingsWindow().catch(() => {})}
            title="Close Settings"
          >
            <X size={15} />
          </button>
        </div>
      </div>

      <div className="settings-layout">
        <aside className="settings-sidebar">
          {navItems.map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                className={`nav-item ${section === item.id ? "active" : ""}`}
                onClick={() => setSection(item.id)}
              >
                <Icon size={15} />
                <span>{item.label}</span>
              </button>
            );
          })}

          <div className="nav-footer">
            <button className="action-secondary" onClick={handleReset} style={{ fontSize: 11.5 }}>
              <RotateCcw size={13} />
              Reset Defaults
            </button>
          </div>
        </aside>

        <main className="settings-content">
          {section === "general" && (
            <>
              <div className="section-heading">
                <h2>General</h2>
                <p>Startup lifecycle, visibility, and clock preferences.</p>
              </div>
              <div className="setting-card">
                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Start with Windows</span>
                    <span className="setting-desc">
                      Automatically launch Neon Island when you sign in to Windows 11.
                    </span>
                  </div>
                  <Toggle
                    checked={settings.startWithWindows}
                    onChange={(v) => apply((s) => ({ ...s, startWithWindows: v }))}
                  />
                </div>
                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Launch minimized to tray</span>
                    <span className="setting-desc">
                      Start silently in the system tray until toggled on.
                    </span>
                  </div>
                  <Toggle
                    checked={settings.launchMinimized}
                    onChange={(v) => apply((s) => ({ ...s, launchMinimized: v }))}
                  />
                </div>
                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">24-hour clock</span>
                    <span className="setting-desc">Format capsule and agenda timestamps in 24h mode.</span>
                  </div>
                  <Toggle
                    checked={settings.use24hClock}
                    onChange={(v) => apply((s) => ({ ...s, use24hClock: v }))}
                  />
                </div>
              </div>
            </>
          )}

          {section === "appearance" && (
            <>
              <div className="section-heading">
                <h2>Appearance</h2>
                <p>Tune dark surface tone, restrained neon accents, and animation physics.</p>
              </div>
              <div className="setting-card">
                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Surface theme</span>
                    <span className="setting-desc">Choose the dark capsule material tint.</span>
                  </div>
                  <div className="segmented">
                    {(["obsidian", "midnight", "carbon"] as const).map((t) => (
                      <button
                        key={t}
                        className={`seg-btn ${settings.theme === t ? "active" : ""}`}
                        onClick={() => apply((s) => ({ ...s, theme: t }))}
                      >
                        {t.charAt(0).toUpperCase() + t.slice(1)}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Accent color</span>
                    <span className="setting-desc">Used sparingly for status dots, active equalizer, and focus ring.</span>
                  </div>
                  <div className="swatch-row">
                    {ACCENT_PRESETS.map((p) => (
                      <button
                        key={p.hex}
                        className={`swatch ${settings.accentColor.toLowerCase() === p.hex.toLowerCase() ? "active" : ""}`}
                        style={{ background: p.hex }}
                        title={p.name}
                        onClick={() => apply((s) => ({ ...s, accentColor: p.hex }))}
                      />
                    ))}
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Animation intensity</span>
                    <span className="setting-desc">Control spring bounce when morphing between states.</span>
                  </div>
                  <div className="segmented">
                    {(["fluid", "subtle", "reduced"] as const).map((level) => (
                      <button
                        key={level}
                        className={`seg-btn ${settings.animationIntensity === level ? "active" : ""}`}
                        onClick={() => apply((s) => ({ ...s, animationIntensity: level }))}
                      >
                        {level.charAt(0).toUpperCase() + level.slice(1)}
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            </>
          )}

          {section === "display" && (
            <>
              <div className="section-heading">
                <h2>Position & Display</h2>
                <p>Configure monitor target, idle dimensions, and fullscreen behavior.</p>
              </div>
              <div className="setting-card">
                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Target display</span>
                    <span className="setting-desc">Select which monitor hosts Neon Island.</span>
                  </div>
                  <select
                    className="select-input"
                    value={settings.monitorIndex}
                    onChange={(e) =>
                      apply((s) => ({ ...s, monitorIndex: Number(e.target.value) }))
                    }
                  >
                    {monitors.length === 0 ? (
                      <option value={0}>Primary Display</option>
                    ) : (
                      monitors.map((m) => (
                        <option key={m.index} value={m.index}>
                          {m.name} — {m.width}×{m.height} ({Math.round(m.scaleFactor * 100)}%)
                        </option>
                      ))
                    )}
                  </select>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Idle capsule width</span>
                    <span className="setting-desc">Compact resting pill width in logical pixels.</span>
                  </div>
                  <div className="slider-control">
                    <input
                      type="range"
                      min={168}
                      max={320}
                      value={settings.idleWidth}
                      onChange={(e) =>
                        apply((s) => ({ ...s, idleWidth: Number(e.target.value) }))
                      }
                    />
                    <span className="slider-val tabular">{settings.idleWidth}px</span>
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Idle capsule height</span>
                    <span className="setting-desc">Compact resting pill height in logical pixels.</span>
                  </div>
                  <div className="slider-control">
                    <input
                      type="range"
                      min={30}
                      max={48}
                      value={settings.idleHeight}
                      onChange={(e) =>
                        apply((s) => ({ ...s, idleHeight: Number(e.target.value) }))
                      }
                    />
                    <span className="slider-val tabular">{settings.idleHeight}px</span>
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Vertical offset from top</span>
                    <span className="setting-desc">Distance from the top edge of the monitor work area.</span>
                  </div>
                  <div className="slider-control">
                    <input
                      type="range"
                      min={0}
                      max={64}
                      value={settings.verticalOffset}
                      onChange={(e) =>
                        apply((s) => ({ ...s, verticalOffset: Number(e.target.value) }))
                      }
                    />
                    <span className="slider-val tabular">{settings.verticalOffset}px</span>
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Horizontal offset</span>
                    <span className="setting-desc">Fine-tune left/right offset (0 = dead center).</span>
                  </div>
                  <div className="slider-control">
                    <input
                      type="range"
                      min={-400}
                      max={400}
                      step={4}
                      value={settings.horizontalOffset}
                      onChange={(e) =>
                        apply((s) => ({ ...s, horizontalOffset: Number(e.target.value) }))
                      }
                    />
                    <span className="slider-val tabular">{settings.horizontalOffset}px</span>
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Auto-hide in fullscreen apps</span>
                    <span className="setting-desc">
                      Automatically hide the overlay when games or fullscreen videos occupy this monitor.
                    </span>
                  </div>
                  <Toggle
                    checked={settings.hideInFullscreen}
                    onChange={(v) => apply((s) => ({ ...s, hideInFullscreen: v }))}
                  />
                </div>
              </div>
            </>
          )}

          {section === "modules" && (
            <>
              <div className="section-heading">
                <h2>Modules & System Metrics</h2>
                <p>Enable or disable individual feature providers and visible hardware counters.</p>
              </div>
              <div className="setting-card">
                {(
                  [
                    ["media", "Media & GSMTC", "Track info, album art, and playback controls"],
                    ["juiceWrld", "Juice WRLD API Player", "Stream released, unreleased, and session tracks from juicewrldapi.com"],
                    ["lyrics", "Synced Lyrics", "Live scrolling timestamps for Juice WRLD tracks"],
                    ["audioVisualizer", "Real WASAPI Audio Spectrum", "Live frequency bars reacting to system audio"],
                    ["adaptiveGlow", "Adaptive Album Art Glow", "Tint island bloom & progress bar to match cover art"],
                    ["controls", "Volume, Brightness & Tools", "Animated sliders, mic mute, color picker, and screen snip"],
                    ["shelf", "Drop Zone Shelf, Clipboard & Notes", "Pin dropped files, 10-item clipboard history, and scratchpad"],
                    ["downloads", "Live Browser Download Watcher", "Show active browser downloads and open when finished"],
                    ["bluetooth", "Bluetooth Battery Pill", "Show battery level and connection toast for Bluetooth devices"],
                    ["privacyDots", "Mic & Camera Privacy Dots", "iPhone-style orange/green dots when mic or webcam is active"],
                    ["hotkeys", "Global Hotkeys", "Alt+Space (toggle), Alt+Shift+P/N (media), F (focus), C (color)"],
                    ["weather", "Weather", "Current conditions and 6-hour forecast"],
                    ["system", "System Monitor", "CPU, RAM, GPU, network throughput, and battery"],
                    ["gpuTelemetry", "GPU Telemetry", "Live GPU utilization and temperature (NVIDIA & Intel/AMD PDH)"],
                    ["notifications", "Notifications", "Temporary notification previews in the island"],
                    ["calendar", "Calendar & Agenda", "Live countdown and upcoming schedule"],
                    ["focus", "Focus Timer & Ambient Noise", "Pomodoro timer with built-in rain/brown/vinyl/drone audio"],
                    ["clipboardToast", "Clipboard Activity Toast", "Subtle confirmation when copying to clipboard"],
                  ] as const
                ).map(([key, label, desc]) => (
                  <div className="setting-row" key={key}>
                    <div className="setting-info">
                      <span className="setting-label">{label}</span>
                      <span className="setting-desc">{desc}</span>
                    </div>
                    <Toggle
                      checked={settings.modules[key]}
                      onChange={(v) =>
                        apply((s) => ({ ...s, modules: { ...s.modules, [key]: v } }))
                      }
                    />
                  </div>
                ))}
              </div>

              <div className="setting-card">
                {(
                  [
                    ["cpu", "CPU Utilization"],
                    ["ram", "RAM Utilization"],
                    ["gpu", "GPU Utilization & Temp"],
                    ["network", "Network Up / Down Speed"],
                    ["battery", "Battery & Charging Status"],
                  ] as const
                ).map(([key, label]) => (
                  <div className="setting-row" key={key}>
                    <div className="setting-info">
                      <span className="setting-label">{label}</span>
                    </div>
                    <Toggle
                      checked={settings.systemMetrics[key]}
                      onChange={(v) =>
                        apply((s) => ({
                          ...s,
                          systemMetrics: { ...s.systemMetrics, [key]: v },
                        }))
                      }
                    />
                  </div>
                ))}
              </div>
            </>
          )}

          {section === "weather" && (
            <>
              <div className="section-heading">
                <h2>Weather</h2>
                <p>Powered by Open-Meteo with local disk caching and resilient offline fallback.</p>
              </div>
              <div className="setting-card">
                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Auto-detect location</span>
                    <span className="setting-desc">Resolve city automatically by IP when available.</span>
                  </div>
                  <Toggle
                    checked={settings.weather.autoDetect}
                    onChange={(v) =>
                      apply((s) => ({ ...s, weather: { ...s.weather, autoDetect: v } }))
                    }
                  />
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Fallback / manual city</span>
                    <span className="setting-desc">Used when auto-detect is disabled or unavailable.</span>
                  </div>
                  <input
                    className="text-input"
                    value={settings.weather.locationQuery}
                    onChange={(e) =>
                      apply((s) => ({
                        ...s,
                        weather: { ...s.weather, locationQuery: e.target.value },
                      }))
                    }
                    placeholder="e.g. Paris, Tokyo, New York"
                  />
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Temperature unit</span>
                  </div>
                  <div className="segmented">
                    {(["celsius", "fahrenheit"] as const).map((u) => (
                      <button
                        key={u}
                        className={`seg-btn ${settings.weather.unit === u ? "active" : ""}`}
                        onClick={() =>
                          apply((s) => ({ ...s, weather: { ...s.weather, unit: u } }))
                        }
                      >
                        {u === "celsius" ? "°C" : "°F"}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Refresh interval</span>
                  </div>
                  <div className="slider-control">
                    <input
                      type="range"
                      min={5}
                      max={60}
                      step={5}
                      value={settings.weather.refreshIntervalMins}
                      onChange={(e) =>
                        apply((s) => ({
                          ...s,
                          weather: { ...s.weather, refreshIntervalMins: Number(e.target.value) },
                        }))
                      }
                    />
                    <span className="slider-val tabular">{settings.weather.refreshIntervalMins}m</span>
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Force refresh now</span>
                  </div>
                  <button
                    className="action-secondary"
                    onClick={() => {
                      refreshWeather().catch(() => {});
                      setStatusMsg("Weather refresh triggered");
                      window.setTimeout(() => setStatusMsg(""), 2000);
                    }}
                  >
                    Refresh Weather
                  </button>
                </div>
              </div>
            </>
          )}

          {section === "calendar" && (
            <>
              <div className="section-heading">
                <h2>Calendar & Agenda</h2>
                <p>Add upcoming events or import standard iCalendar (.ics) schedules.</p>
              </div>
              <div className="setting-card" style={{ padding: 14 }}>
                <div className="inline-form">
                  <input
                    className="text-input"
                    style={{ flex: 1 }}
                    placeholder="Event title (e.g. Sprint Standup)"
                    value={evTitle}
                    onChange={(e) => setEvTitle(e.target.value)}
                  />
                  <input
                    className="text-input"
                    type="datetime-local"
                    value={evTime}
                    onChange={(e) => setEvTime(e.target.value)}
                  />
                  <input
                    className="text-input"
                    placeholder="Location (optional)"
                    value={evLocation}
                    onChange={(e) => setEvLocation(e.target.value)}
                  />
                  <button className="action-primary" style={{ flex: "none" }} onClick={handleAddEvent}>
                    Add Event
                  </button>
                </div>

                <div style={{ marginTop: 12, display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                  <span className="setting-desc">Import events from a .ics calendar file</span>
                  <label className="action-secondary" style={{ cursor: "pointer", fontSize: 11.5 }}>
                    Import .ics
                    <input
                      type="file"
                      accept=".ics,text/calendar"
                      style={{ display: "none" }}
                      onChange={(e) => handleIcsUpload(e.target.files?.[0] ?? null)}
                    />
                  </label>
                </div>
              </div>

              <div className="setting-card">
                {calendar.events.length === 0 ? (
                  <div className="setting-row">
                    <span className="setting-desc">No scheduled events yet.</span>
                  </div>
                ) : (
                  calendar.events.map((ev) => (
                    <div className="setting-row" key={ev.id}>
                      <div className="setting-info">
                        <span className="setting-label">{ev.title}</span>
                        <span className="setting-desc">
                          {new Date(ev.startIso).toLocaleDateString()} ·{" "}
                          {formatEventTime(ev.startIso, settings.use24hClock)}
                          {ev.location ? ` · ${ev.location}` : ""}
                        </span>
                      </div>
                      <button
                        className="icon-btn"
                        onClick={() => deleteCalendarEvent(ev.id).then(setCalendar).catch(() => {})}
                        title="Delete event"
                      >
                        <Trash2 size={14} />
                      </button>
                    </div>
                  ))
                )}
              </div>
            </>
          )}

          {section === "notifications" && (
            <>
              <div className="section-heading">
                <h2>Notifications & Performance</h2>
                <p>Configure notification previews, privacy mode, and background resource limits.</p>
              </div>
              <div className="setting-card">
                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Windows Notification Listener</span>
                    <span className="setting-desc">
                      System listener permission status (Windows 11 Settings → Privacy → Notifications).
                    </span>
                  </div>
                  <span className={`status-badge ${notifAccess === "allowed" ? "ok" : ""}`}>
                    {notifAccess}
                  </span>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Privacy mode</span>
                    <span className="setting-desc">Hide notification message body in the island banner.</span>
                  </div>
                  <Toggle
                    checked={settings.notifications.privacyMode}
                    onChange={(v) =>
                      apply((s) => ({
                        ...s,
                        notifications: { ...s.notifications, privacyMode: v },
                      }))
                    }
                  />
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Group by application</span>
                    <span className="setting-desc">Combine consecutive alerts from the same app.</span>
                  </div>
                  <Toggle
                    checked={settings.notifications.groupByApp}
                    onChange={(v) =>
                      apply((s) => ({
                        ...s,
                        notifications: { ...s.notifications, groupByApp: v },
                      }))
                    }
                  />
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Banner display duration</span>
                  </div>
                  <div className="slider-control">
                    <input
                      type="range"
                      min={2}
                      max={15}
                      value={settings.notifications.durationSecs}
                      onChange={(e) =>
                        apply((s) => ({
                          ...s,
                          notifications: {
                            ...s.notifications,
                            durationSecs: Number(e.target.value),
                          },
                        }))
                      }
                    />
                    <span className="slider-val tabular">{settings.notifications.durationSecs}s</span>
                  </div>
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Preview notification banner</span>
                  </div>
                  <button
                    className="action-secondary"
                    onClick={() => sendTestNotification().catch(() => {})}
                  >
                    <Bell size={13} />
                    Send Test Notification
                  </button>
                </div>
              </div>

              <div className="setting-card">
                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">Performance mode</span>
                    <span className="setting-desc">
                      Reduces spring animations, pauses equalizer motion, and lowers background refresh cadence.
                    </span>
                  </div>
                  <Toggle
                    checked={settings.performanceMode}
                    onChange={(v) => apply((s) => ({ ...s, performanceMode: v }))}
                  />
                </div>

                <div className="setting-row">
                  <div className="setting-info">
                    <span className="setting-label">System monitor refresh interval</span>
                  </div>
                  <div className="slider-control">
                    <input
                      type="range"
                      min={1}
                      max={10}
                      value={settings.systemRefreshSecs}
                      onChange={(e) =>
                        apply((s) => ({ ...s, systemRefreshSecs: Number(e.target.value) }))
                      }
                    />
                    <span className="slider-val tabular">{settings.systemRefreshSecs}s</span>
                  </div>
                </div>
              </div>
            </>
          )}
        </main>
      </div>
    </div>
  );
}

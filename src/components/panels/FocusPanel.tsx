import { useState } from "react";
import { BellRing, CloudRain, Disc, Pause, Play, RotateCcw, Sparkles, Volume2, Waves } from "lucide-react";
import { focusPause, focusReset, focusStart, sendTestNotification } from "../../api/tauri";
import type { FocusSnapshot } from "../../types/island";
import { ambientAudio, type AmbientMode } from "../../utils/ambientAudio";
import { formatCountdown } from "../../utils/format";

interface Props {
  focus: FocusSnapshot;
  accentColor: string;
}

const PRESETS = [
  { mins: 25, label: "25m Focus" },
  { mins: 15, label: "15m Sprint" },
  { mins: 5, label: "5m Break" },
];

const AMBIENT_MODES: Array<{ id: AmbientMode; label: string; icon: typeof CloudRain }> = [
  { id: "rain", label: "Rain", icon: CloudRain },
  { id: "brown", label: "Brown", icon: Waves },
  { id: "lofi", label: "Vinyl", icon: Disc },
  { id: "drone", label: "Drone", icon: Sparkles },
];

export function FocusPanel({ focus, accentColor }: Props) {
  const [ambient, setAmbient] = useState<AmbientMode>("off");
  const [ambientVol, setAmbientVol] = useState(0.35);

  const radius = 44;
  const circumference = 2 * Math.PI * radius;
  const progress =
    focus.totalSecs > 0 ? Math.max(0, Math.min(1, focus.remainingSecs / focus.totalSecs)) : 1;
  const offset = circumference * (1 - progress);

  const toggleAmbient = (target: AmbientMode) => {
    const next: AmbientMode = ambient === target ? "off" : target;
    setAmbient(next);
    ambientAudio.setMode(next);
  };

  return (
    <div className="focus-panel">
      <div className="focus-ring-wrap" style={{ width: 106, height: 106 }}>
        <svg width="106" height="106" viewBox="0 0 106 106">
          <circle
            cx="53"
            cy="53"
            r={radius}
            fill="none"
            stroke="rgba(255,255,255,0.08)"
            strokeWidth="5"
          />
          <circle
            cx="53"
            cy="53"
            r={radius}
            fill="none"
            stroke={focus.mode === "break" ? "#65E6AD" : accentColor}
            strokeWidth="5"
            strokeLinecap="round"
            strokeDasharray={circumference}
            strokeDashoffset={offset}
            transform="rotate(-90 53 53)"
            style={{ transition: "stroke-dashoffset 320ms linear" }}
          />
        </svg>
        <div className="focus-ring-center">
          <span className="focus-digits tabular" style={{ fontSize: 19 }}>
            {formatCountdown(focus.remainingSecs)}
          </span>
          <span className="focus-mode-label">{focus.mode}</span>
        </div>
      </div>

      <div className="focus-side">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <span style={{ fontSize: 12.5, fontWeight: 600 }}>{focus.label}</span>
          <span className="banner-badge">{focus.completedSessions} done</span>
        </div>

        <div className="preset-row">
          {PRESETS.map((p) => (
            <button
              key={p.mins}
              className={`preset-btn ${focus.totalSecs === p.mins * 60 ? "active" : ""}`}
              onClick={() => focusStart(p.mins, p.label).catch(() => {})}
            >
              {p.mins}m
            </button>
          ))}
        </div>

        <div className="focus-actions">
          <button
            className="action-primary"
            style={{ padding: "6px 10px" }}
            onClick={() =>
              focus.running ? focusPause().catch(() => {}) : focusStart().catch(() => {})
            }
          >
            {focus.running ? <Pause size={12} /> : <Play size={12} />}
            {focus.running ? "Pause" : focus.active ? "Resume" : "Start Focus"}
          </button>
          <button
            className="action-secondary"
            style={{ padding: "6px 9px" }}
            onClick={() => focusReset().catch(() => {})}
            title="Reset timer"
          >
            <RotateCcw size={12} />
          </button>
          <button
            className="action-secondary"
            style={{ padding: "6px 9px" }}
            onClick={() => sendTestNotification().catch(() => {})}
            title="Test notification banner"
          >
            <BellRing size={12} />
          </button>
        </div>

        <div className="ambient-bar">
          {AMBIENT_MODES.map((m) => {
            const Icon = m.icon;
            return (
              <button
                key={m.id}
                className={`ambient-chip ${ambient === m.id ? "active" : ""}`}
                onClick={() => toggleAmbient(m.id)}
                title={`Toggle ${m.label} ambient focus sound`}
              >
                <Icon size={11} />
                <span>{m.label}</span>
              </button>
            );
          })}
          {ambient !== "off" && (
            <div className="ambient-vol">
              <Volume2 size={11} color="#9295A3" />
              <input
                type="range"
                className="mini-volume"
                style={{ width: 42 }}
                min={0.05}
                max={0.85}
                step={0.05}
                value={ambientVol}
                onChange={(e) => {
                  const v = Number(e.target.value);
                  setAmbientVol(v);
                  ambientAudio.setVolume(v);
                }}
                aria-label="Ambient sound volume"
              />
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

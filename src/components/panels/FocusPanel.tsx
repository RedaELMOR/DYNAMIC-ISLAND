import { BellRing, Pause, Play, RotateCcw } from "lucide-react";
import { focusPause, focusReset, focusStart, sendTestNotification } from "../../api/tauri";
import type { FocusSnapshot } from "../../types/island";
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

export function FocusPanel({ focus, accentColor }: Props) {
  const radius = 48;
  const circumference = 2 * Math.PI * radius;
  const progress =
    focus.totalSecs > 0 ? Math.max(0, Math.min(1, focus.remainingSecs / focus.totalSecs)) : 1;
  const offset = circumference * (1 - progress);

  return (
    <div className="focus-panel">
      <div className="focus-ring-wrap">
        <svg width="114" height="114" viewBox="0 0 114 114">
          <circle
            cx="57"
            cy="57"
            r={radius}
            fill="none"
            stroke="rgba(255,255,255,0.08)"
            strokeWidth="5"
          />
          <circle
            cx="57"
            cy="57"
            r={radius}
            fill="none"
            stroke={focus.mode === "break" ? "#65E6AD" : accentColor}
            strokeWidth="5"
            strokeLinecap="round"
            strokeDasharray={circumference}
            strokeDashoffset={offset}
            transform="rotate(-90 57 57)"
            style={{ transition: "stroke-dashoffset 320ms linear" }}
          />
        </svg>
        <div className="focus-ring-center">
          <span className="focus-digits tabular">{formatCountdown(focus.remainingSecs)}</span>
          <span className="focus-mode-label">{focus.mode}</span>
        </div>
      </div>

      <div className="focus-side">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <span style={{ fontSize: 13, fontWeight: 600 }}>{focus.label}</span>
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
            onClick={() =>
              focus.running ? focusPause().catch(() => {}) : focusStart().catch(() => {})
            }
          >
            {focus.running ? <Pause size={13} /> : <Play size={13} />}
            {focus.running ? "Pause" : focus.active ? "Resume" : "Start Focus"}
          </button>
          <button
            className="action-secondary"
            onClick={() => focusReset().catch(() => {})}
            title="Reset timer"
          >
            <RotateCcw size={13} />
          </button>
          <button
            className="action-secondary"
            onClick={() => sendTestNotification().catch(() => {})}
            title="Test notification banner"
          >
            <BellRing size={13} />
          </button>
        </div>
      </div>
    </div>
  );
}

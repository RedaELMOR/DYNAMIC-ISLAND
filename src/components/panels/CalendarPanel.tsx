import { CalendarDays, Plus, Trash2 } from "lucide-react";
import { deleteCalendarEvent, openSettingsWindow } from "../../api/tauri";
import type { CalendarSnapshot } from "../../types/island";
import { formatClock, formatDateLong, formatEventTime } from "../../utils/format";

interface Props {
  calendar: CalendarSnapshot;
  now: Date;
  use24h: boolean;
}

export function CalendarPanel({ calendar, now, use24h }: Props) {
  return (
    <div className="calendar-panel">
      <div className="cal-header">
        <div>
          <div className="cal-clock tabular">{formatClock(now, use24h)}</div>
          <div className="cal-date">{formatDateLong(now)}</div>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          {calendar.countdownLabel && calendar.nextEvent && (
            <span className="banner-badge" style={{ color: "#61DFFF" }}>
              Next {calendar.countdownLabel}
            </span>
          )}
          <button
            className="action-secondary"
            style={{ padding: "5px 9px", fontSize: 11 }}
            onClick={() => openSettingsWindow().catch(() => {})}
            title="Manage calendar events"
          >
            <Plus size={12} />
            Manage
          </button>
        </div>
      </div>

      {calendar.events.length === 0 ? (
        <div className="empty-state" style={{ padding: "8px 0" }}>
          <CalendarDays size={20} opacity={0.45} />
          <div>No upcoming events — add one or import .ics in Settings</div>
        </div>
      ) : (
        <div className="agenda-list">
          {calendar.events.slice(0, 4).map((ev) => (
            <div className="agenda-item" key={ev.id}>
              <span className="agenda-dot" style={{ background: ev.color }} />
              <span className="agenda-title truncate">{ev.title}</span>
              <span className="agenda-time tabular">{formatEventTime(ev.startIso, use24h)}</span>
              <button
                className="icon-btn"
                style={{ width: 20, height: 20 }}
                onClick={() => deleteCalendarEvent(ev.id).catch(() => {})}
                title="Remove event"
              >
                <Trash2 size={11} />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

use std::sync::Arc;
use std::time::Duration;
use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use crate::core::events::AppEvent;
use crate::core::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    pub id: String,
    pub title: String,
    pub start_iso: String,
    pub end_iso: Option<String>,
    pub location: Option<String>,
    pub color: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CalendarSnapshot {
    pub events: Vec<CalendarEvent>,
    pub next_event: Option<CalendarEvent>,
    pub countdown_label: Option<String>,
    pub minutes_until_next: Option<i64>,
}

impl CalendarSnapshot {
    pub fn from_events(mut events: Vec<CalendarEvent>) -> Self {
        events.sort_by(|a, b| a.start_iso.cmp(&b.start_iso));
        let now = Local::now();

        let next_event = events
            .iter()
            .find(|ev| {
                DateTime::parse_from_rfc3339(&ev.start_iso)
                    .map(|dt| dt.with_timezone(&Local) > now - chrono::Duration::minutes(15))
                    .unwrap_or(false)
            })
            .cloned();

        let (minutes_until_next, countdown_label) = match &next_event {
            Some(ev) => match DateTime::parse_from_rfc3339(&ev.start_iso) {
                Ok(dt) => {
                    let diff_mins = (dt.with_timezone(&Local) - now).num_minutes();
                    let label = if diff_mins <= 0 {
                        "Now".to_string()
                    } else if diff_mins < 60 {
                        format!("in {}m", diff_mins)
                    } else if diff_mins < 1440 {
                        let h = diff_mins / 60;
                        let m = diff_mins % 60;
                        if m == 0 {
                            format!("in {}h", h)
                        } else {
                            format!("in {}h {}m", h, m)
                        }
                    } else {
                        let d = diff_mins / 1440;
                        format!("in {}d", d)
                    };
                    (Some(diff_mins), Some(label))
                }
                Err(_) => (None, None),
            },
            None => (None, None),
        };

        Self {
            events,
            next_event,
            countdown_label,
            minutes_until_next,
        }
    }
}

pub fn add_calendar_event(
    state: &Arc<AppState>,
    title: String,
    start_iso: String,
    location: Option<String>,
    color: Option<String>,
) -> Result<CalendarSnapshot, String> {
    if title.trim().is_empty() {
        return Err("Event title cannot be empty".to_string());
    }
    DateTime::parse_from_rfc3339(&start_iso).map_err(|_| "Invalid ISO timestamp".to_string())?;

    let mut events = state.calendar.read().unwrap().events.clone();
    events.push(CalendarEvent {
        id: format!("evt-{}", Utc::now().timestamp_millis()),
        title: title.trim().to_string(),
        start_iso,
        end_iso: None,
        location: location.filter(|s| !s.trim().is_empty()),
        color: color.unwrap_or_else(|| "#9B7BFF".to_string()),
        source: "local".to_string(),
    });

    state.storage.save_calendar_events(&events)?;
    let snap = CalendarSnapshot::from_events(events);
    *state.calendar.write().unwrap() = snap.clone();
    state.event_bus.publish(AppEvent::CalendarUpdated(snap.clone()));
    Ok(snap)
}

pub fn delete_calendar_event(state: &Arc<AppState>, id: &str) -> Result<CalendarSnapshot, String> {
    let mut events = state.calendar.read().unwrap().events.clone();
    events.retain(|e| e.id != id);
    state.storage.save_calendar_events(&events)?;
    let snap = CalendarSnapshot::from_events(events);
    *state.calendar.write().unwrap() = snap.clone();
    state.event_bus.publish(AppEvent::CalendarUpdated(snap.clone()));
    Ok(snap)
}

pub fn parse_ics_events(ics_content: &str) -> Vec<CalendarEvent> {
    let mut events = Vec::new();
    let mut in_event = false;
    let mut summary = String::new();
    let mut dtstart = String::new();
    let mut location: Option<String> = None;

    for raw_line in ics_content.lines() {
        let line = raw_line.trim();
        if line == "BEGIN:VEVENT" {
            in_event = true;
            summary.clear();
            dtstart.clear();
            location = None;
        } else if line == "END:VEVENT" {
            if in_event && !summary.is_empty() {
                if let Some(iso) = parse_ics_datetime(&dtstart) {
                    events.push(CalendarEvent {
                        id: format!("ics-{}-{}", events.len(), Utc::now().timestamp_millis()),
                        title: summary.clone(),
                        start_iso: iso,
                        end_iso: None,
                        location: location.clone(),
                        color: "#61DFFF".to_string(),
                        source: "ics".to_string(),
                    });
                }
            }
            in_event = false;
        } else if in_event {
            if let Some(val) = line.strip_prefix("SUMMARY:") {
                summary = val.to_string();
            } else if let Some(val) = line.strip_prefix("LOCATION:") {
                location = Some(val.to_string());
            } else if line.starts_with("DTSTART") {
                if let Some((_, val)) = line.split_once(':') {
                    dtstart = val.to_string();
                }
            }
        }
    }
    events
}

fn parse_ics_datetime(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if let Some(utc_str) = trimmed.strip_suffix('Z') {
        let naive = NaiveDateTime::parse_from_str(utc_str, "%Y%m%dT%H%M%S").ok()?;
        let dt = Utc.from_utc_datetime(&naive).with_timezone(&Local);
        return Some(dt.to_rfc3339());
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, "%Y%m%dT%H%M%S") {
        let dt = Local.from_local_datetime(&naive).single()?;
        return Some(dt.to_rfc3339());
    }
    None
}

pub fn start_calendar_provider(state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let events = state.calendar.read().unwrap().events.clone();
            let snap = CalendarSnapshot::from_events(events);
            *state.calendar.write().unwrap() = snap.clone();
            state.event_bus.publish(AppEvent::CalendarUpdated(snap));
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

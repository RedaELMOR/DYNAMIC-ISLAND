use std::fs;
use std::path::PathBuf;
use serde::{de::DeserializeOwned, Serialize};
use tracing::warn;

use crate::core::config::AppSettings;
use crate::providers::calendar::CalendarEvent;
use crate::providers::weather::WeatherSnapshot;
use crate::windows_api::tools::ShelfFile;

pub struct Storage {
    base_dir: PathBuf,
}

impl Storage {
    pub fn new() -> Self {
        let base_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("NeonIsland");
        let _ = fs::create_dir_all(&base_dir);
        Self { base_dir }
    }

    pub fn base_dir(&self) -> &PathBuf {
        &self.base_dir
    }

    fn read_json<T: DeserializeOwned>(&self, filename: &str) -> Option<T> {
        let path = self.base_dir.join(filename);
        let raw = fs::read_to_string(path).ok()?;
        let clean = raw.trim_start_matches('\u{feff}');
        serde_json::from_str(clean).ok()
    }

    fn write_json_atomic<T: Serialize>(&self, filename: &str, data: &T) -> Result<(), String> {
        let path = self.base_dir.join(filename);
        let tmp = self.base_dir.join(format!("{}.tmp", filename));
        let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        if let Err(err) = fs::rename(&tmp, &path) {
            warn!("atomic rename failed, falling back to direct write: {}", err);
            fs::write(&path, fs::read(&tmp).unwrap_or_default()).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&tmp);
        }
        Ok(())
    }

    pub fn load_settings(&self) -> AppSettings {
        self.read_json::<AppSettings>("settings.json")
            .map(AppSettings::sanitized)
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        self.write_json_atomic("settings.json", settings)
    }

    pub fn load_weather_cache(&self) -> Option<WeatherSnapshot> {
        self.read_json("weather_cache.json")
    }

    pub fn save_weather_cache(&self, weather: &WeatherSnapshot) -> Result<(), String> {
        self.write_json_atomic("weather_cache.json", weather)
    }

    pub fn load_calendar_events(&self) -> Vec<CalendarEvent> {
        self.read_json("calendar_events.json").unwrap_or_default()
    }

    pub fn save_calendar_events(&self, events: &[CalendarEvent]) -> Result<(), String> {
        self.write_json_atomic("calendar_events.json", &events)
    }

    pub fn load_shelf_files(&self) -> Vec<ShelfFile> {
        self.read_json("shelf.json").unwrap_or_default()
    }

    pub fn save_shelf_files(&self, files: &[ShelfFile]) -> Result<(), String> {
        self.write_json_atomic("shelf.json", &files)
    }

    pub fn load_notes(&self) -> String {
        self.read_json::<String>("notes.json").unwrap_or_default()
    }

    pub fn save_notes(&self, text: &str) -> Result<(), String> {
        self.write_json_atomic("notes.json", &text)
    }
}

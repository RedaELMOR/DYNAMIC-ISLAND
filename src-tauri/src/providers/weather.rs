use std::sync::Arc;
use std::time::Duration;
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use tracing::{debug, warn};

use crate::core::events::AppEvent;
use crate::core::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HourlyForecastPoint {
    pub hour_label: String,
    pub temperature: f64,
    pub condition_code: u16,
    pub condition_icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherSnapshot {
    pub available: bool,
    pub location: String,
    pub temperature: f64,
    pub feels_like: f64,
    pub high: f64,
    pub low: f64,
    pub humidity: u8,
    pub wind_speed: f64,
    pub unit: String,
    pub condition: String,
    pub condition_icon: String,
    pub condition_code: u16,
    pub hourly: Vec<HourlyForecastPoint>,
    pub updated_at_iso: String,
    pub error: Option<String>,
}

impl Default for WeatherSnapshot {
    fn default() -> Self {
        Self {
            available: false,
            location: "Locating...".to_string(),
            temperature: 0.0,
            feels_like: 0.0,
            high: 0.0,
            low: 0.0,
            humidity: 0,
            wind_speed: 0.0,
            unit: "celsius".to_string(),
            condition: "Unavailable".to_string(),
            condition_icon: "cloud".to_string(),
            condition_code: 3,
            hourly: Vec::new(),
            updated_at_iso: String::new(),
            error: None,
        }
    }
}

#[derive(Deserialize)]
struct IpLocationResp {
    city: Option<String>,
    lat: Option<f64>,
    lon: Option<f64>,
}

#[derive(Deserialize)]
struct GeoResponse {
    results: Option<Vec<GeoPlace>>,
}

#[derive(Deserialize)]
struct GeoPlace {
    name: String,
    country_code: Option<String>,
    latitude: f64,
    longitude: f64,
}

#[derive(Deserialize)]
struct ForecastResponse {
    current: ForecastCurrent,
    hourly: ForecastHourly,
    daily: ForecastDaily,
}

#[derive(Deserialize)]
struct ForecastCurrent {
    temperature_2m: f64,
    apparent_temperature: f64,
    relative_humidity_2m: f64,
    weather_code: u16,
    wind_speed_10m: f64,
}

#[derive(Deserialize)]
struct ForecastHourly {
    time: Vec<String>,
    temperature_2m: Vec<f64>,
    weather_code: Vec<u16>,
}

#[derive(Deserialize)]
struct ForecastDaily {
    temperature_2m_max: Vec<f64>,
    temperature_2m_min: Vec<f64>,
}

pub fn wmo_condition(code: u16) -> (&'static str, &'static str) {
    match code {
        0 => ("Clear Sky", "sun"),
        1 => ("Mostly Clear", "sun"),
        2 => ("Partly Cloudy", "cloud-sun"),
        3 => ("Overcast", "cloud"),
        45 | 48 => ("Foggy", "fog"),
        51 | 53 | 55 => ("Drizzle", "drizzle"),
        56 | 57 => ("Freezing Drizzle", "drizzle"),
        61 | 63 | 65 => ("Rain", "rain"),
        66 | 67 => ("Freezing Rain", "rain"),
        71 | 73 | 75 | 77 => ("Snow", "snow"),
        80 | 81 | 82 => ("Showers", "rain"),
        85 | 86 => ("Snow Showers", "snow"),
        95 => ("Thunderstorm", "storm"),
        96 | 99 => ("Severe Storm", "storm"),
        _ => ("Cloudy", "cloud"),
    }
}

async fn resolve_coordinates(
    client: &Client,
    query: &str,
    auto_detect: bool,
) -> Result<(f64, f64, String), String> {
    if auto_detect {
        if let Ok(resp) = client
            .get("http://ip-api.com/json/?fields=city,lat,lon")
            .send()
            .await
        {
            if let Ok(geo) = resp.json::<IpLocationResp>().await {
                if let (Some(lat), Some(lon)) = (geo.lat, geo.lon) {
                    let city = geo.city.unwrap_or_else(|| "Current Location".to_string());
                    return Ok((lat, lon, city));
                }
            }
        }
    }

    let trimmed = query.trim();
    let city_query = if trimmed.is_empty() {
        "San Francisco"
    } else {
        trimmed
    };

    let resp = client
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[("name", city_query), ("count", "1"), ("language", "en")])
        .send()
        .await
        .map_err(|e| format!("Geocoding request failed: {}", e))?;

    let geo: GeoResponse = resp
        .json()
        .await
        .map_err(|e| format!("Geocoding parse failed: {}", e))?;

    let place = geo
        .results
        .and_then(|mut r| r.drain(..).next())
        .ok_or_else(|| format!("Location '{}' not found", city_query))?;

    let label = match place.country_code {
        Some(cc) if !cc.is_empty() => format!("{}, {}", place.name, cc),
        _ => place.name,
    };

    Ok((place.latitude, place.longitude, label))
}

async fn fetch_weather(
    client: &Client,
    location_query: &str,
    unit: &str,
    auto_detect: bool,
) -> Result<WeatherSnapshot, String> {
    let (lat, lon, location_name) = resolve_coordinates(client, location_query, auto_detect).await?;
    let temp_unit = if unit == "fahrenheit" {
        "fahrenheit"
    } else {
        "celsius"
    };

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m&hourly=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&temperature_unit={}&forecast_days=2&timezone=auto",
        lat, lon, temp_unit
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Weather request failed: {}", e))?;

    let data: ForecastResponse = resp
        .json()
        .await
        .map_err(|e| format!("Weather parse failed: {}", e))?;

    let (cond_text, cond_icon) = wmo_condition(data.current.weather_code);
    let high = data
        .daily
        .temperature_2m_max
        .first()
        .copied()
        .unwrap_or(data.current.temperature_2m);
    let low = data
        .daily
        .temperature_2m_min
        .first()
        .copied()
        .unwrap_or(data.current.temperature_2m);

    // Pick next 6 hours starting from current local hour
    let now_hour = chrono::Local::now().format("%Y-%m-%dT%H").to_string();
    let start_idx = data
        .hourly
        .time
        .iter()
        .position(|t| t.as_str() >= now_hour.as_str())
        .unwrap_or(0);

    let mut hourly = Vec::with_capacity(6);
    for idx in start_idx..(start_idx + 6).min(data.hourly.time.len()) {
        let raw_time = &data.hourly.time[idx];
        let hour_part = raw_time.split('T').nth(1).unwrap_or("00:00");
        let code = *data.hourly.weather_code.get(idx).unwrap_or(&3);
        let (_, icon) = wmo_condition(code);
        hourly.push(HourlyForecastPoint {
            hour_label: hour_part.to_string(),
            temperature: data
                .hourly
                .temperature_2m
                .get(idx)
                .copied()
                .unwrap_or(data.current.temperature_2m)
                .round(),
            condition_code: code,
            condition_icon: icon.to_string(),
        });
    }

    Ok(WeatherSnapshot {
        available: true,
        location: location_name,
        temperature: data.current.temperature_2m.round(),
        feels_like: data.current.apparent_temperature.round(),
        high: high.round(),
        low: low.round(),
        humidity: data.current.relative_humidity_2m.round().clamp(0.0, 100.0) as u8,
        wind_speed: (data.current.wind_speed_10m * 10.0).round() / 10.0,
        unit: temp_unit.to_string(),
        condition: cond_text.to_string(),
        condition_icon: cond_icon.to_string(),
        condition_code: data.current.weather_code,
        hourly,
        updated_at_iso: Utc::now().to_rfc3339(),
        error: None,
    })
}

pub fn start_weather_provider(state: Arc<AppState>) -> Arc<Notify> {
    let refresh_trigger = Arc::new(Notify::new());
    let trigger_clone = refresh_trigger.clone();

    tauri::async_runtime::spawn(async move {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent("NeonIsland/1.0")
            .build()
            .unwrap_or_else(|_| Client::new());

        loop {
            let (enabled, cfg) = {
                let s = state.settings.read().unwrap();
                (s.modules.weather, s.weather.clone())
            };

            if enabled {
                match fetch_weather(&client, &cfg.location_query, &cfg.unit, cfg.auto_detect).await {
                    Ok(snap) => {
                        debug!("weather refreshed for {}", snap.location);
                        let _ = state.storage.save_weather_cache(&snap);
                        *state.weather.write().unwrap() = snap.clone();
                        state.event_bus.publish(AppEvent::WeatherUpdated(snap));
                    }
                    Err(err) => {
                        warn!("weather fetch error: {}", err);
                        let mut fallback = state.weather.read().unwrap().clone();
                        fallback.error = Some(err);
                        *state.weather.write().unwrap() = fallback.clone();
                        state.event_bus.publish(AppEvent::WeatherUpdated(fallback));
                    }
                }
            }

            let wait_mins = cfg.refresh_interval_mins.clamp(5, 120);
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(wait_mins * 60)) => {}
                _ = trigger_clone.notified() => {}
            }
        }
    });

    refresh_trigger
}

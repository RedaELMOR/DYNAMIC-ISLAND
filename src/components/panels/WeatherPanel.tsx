import { Droplets, RefreshCw, Wind } from "lucide-react";
import { refreshWeather } from "../../api/tauri";
import type { WeatherSnapshot } from "../../types/island";
import { formatTemp } from "../../utils/format";
import { WeatherGlyph } from "../WeatherGlyph";

interface Props {
  weather: WeatherSnapshot;
}

export function WeatherPanel({ weather }: Props) {
  if (!weather.available) {
    return (
      <div className="empty-state">
        <WeatherGlyph icon="cloud" size={26} />
        <div>{weather.error ? "Weather offline (using cache when available)" : "Fetching weather..."}</div>
        <button
          className="action-secondary"
          onClick={() => refreshWeather().catch(() => {})}
          style={{ marginTop: 4, padding: "5px 10px", fontSize: 11 }}
        >
          <RefreshCw size={12} />
          Retry
        </button>
      </div>
    );
  }

  return (
    <div className="weather-panel">
      <div className="weather-hero">
        <div className="weather-temp-group">
          <WeatherGlyph icon={weather.conditionIcon} size={34} />
          <div className="weather-temp tabular">
            {formatTemp(weather.temperature, weather.unit)}
          </div>
          <div className="weather-summary">
            <div className="weather-loc truncate">{weather.location}</div>
            <div className="weather-cond">
              {weather.condition} · H:{Math.round(weather.high)}° L:{Math.round(weather.low)}°
            </div>
          </div>
        </div>

        <div className="weather-pills">
          <span className="compact-chip tabular">
            <Droplets size={11} color="#61DFFF" /> {weather.humidity}%
          </span>
          <span className="compact-chip tabular">
            <Wind size={11} color="#9295A3" /> {weather.windSpeed} km/h
          </span>
          <button
            className="icon-btn"
            style={{ width: 22, height: 22 }}
            onClick={() => refreshWeather().catch(() => {})}
            title="Refresh weather"
          >
            <RefreshCw size={11} />
          </button>
        </div>
      </div>

      {weather.hourly.length > 0 && (
        <div className="hourly-strip">
          {weather.hourly.slice(0, 6).map((pt) => (
            <div className="hourly-cell" key={pt.hourLabel}>
              <span className="hourly-time tabular">{pt.hourLabel}</span>
              <WeatherGlyph icon={pt.conditionIcon} size={14} />
              <span className="hourly-temp tabular">{Math.round(pt.temperature)}°</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

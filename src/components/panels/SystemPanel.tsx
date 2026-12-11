import {
  ArrowDown,
  ArrowUp,
  Battery,
  BatteryCharging,
  Cpu,
  Flame,
  MemoryStick,
  Wifi,
} from "lucide-react";
import type { SystemMetricsVisibility, SystemSnapshot } from "../../types/island";
import { formatThroughput } from "../../utils/format";
import { Sparkline } from "../Sparkline";

interface Props {
  system: SystemSnapshot;
  visible: SystemMetricsVisibility;
  gpuEnabled: boolean;
}

export function SystemPanel({ system, visible, gpuEnabled }: Props) {
  const showGpu = gpuEnabled && visible.gpu && system.gpu.available;
  const anyVisible = visible.cpu || visible.ram || showGpu || visible.network || visible.battery;
  if (!anyVisible) {
    return <div className="empty-state">All system metrics are hidden in Settings.</div>;
  }

  return (
    <div className="system-grid-v2">
      <div className="system-top-row">
        {visible.cpu && (
          <div className="metric-card">
            <div className="metric-head">
              <span className="compact-chip">
                <Cpu size={12} color="#9B7BFF" /> CPU
              </span>
              <span className="metric-val tabular">{system.cpuPercent.toFixed(0)}%</span>
            </div>
            <Sparkline data={system.cpuHistory} color="#9B7BFF" id="cpuSpark" />
          </div>
        )}

        {visible.ram && (
          <div className="metric-card">
            <div className="metric-head">
              <span className="compact-chip">
                <MemoryStick size={12} color="#61DFFF" /> RAM
              </span>
              <span className="metric-val tabular">{system.ramPercent.toFixed(0)}%</span>
            </div>
            <div className="metric-sub tabular">
              {system.ramUsedGb.toFixed(1)}/{system.ramTotalGb.toFixed(0)} GB
            </div>
            <Sparkline data={system.ramHistory} color="#61DFFF" id="ramSpark" />
          </div>
        )}

        {showGpu && (
          <div className="metric-card">
            <div className="metric-head">
              <span className="compact-chip">
                <Flame size={12} color="#FFB86C" /> GPU
              </span>
              <span className="metric-val tabular">{system.gpu.percent.toFixed(0)}%</span>
            </div>
            <div className="metric-sub truncate" title={system.gpu.name}>
              {system.gpu.tempC !== null
                ? `${Math.round(system.gpu.tempC)}°C · ${system.gpu.name}`
                : system.gpu.name}
            </div>
            <Sparkline data={system.gpuHistory} color="#FFB86C" id="gpuSpark" />
          </div>
        )}
      </div>

      <div className="system-bottom-row">
        {visible.network && (
          <div className="metric-card compact-card">
            <span className="compact-chip">
              <Wifi size={12} color="#65E6AD" /> Net
            </span>
            <div style={{ display: "flex", gap: 10 }}>
              <span className="compact-chip tabular">
                <ArrowDown size={11} color="#65E6AD" />
                <strong>{formatThroughput(system.netDownKbps)}</strong>
              </span>
              <span className="compact-chip tabular">
                <ArrowUp size={11} color="#9B7BFF" />
                <strong>{formatThroughput(system.netUpKbps)}</strong>
              </span>
            </div>
          </div>
        )}

        {visible.battery && (
          <div className="metric-card compact-card">
            <span className="compact-chip">
              {system.battery.isCharging ? (
                <BatteryCharging size={12} color="#65E6AD" />
              ) : (
                <Battery size={12} color={system.battery.percent <= 20 ? "#FFB86C" : "#65E6AD"} />
              )}
              <strong>{system.battery.present ? `${system.battery.percent}%` : "AC"}</strong>
            </span>
            <span className="metric-sub">
              {!system.battery.present
                ? "Desktop"
                : system.battery.isCharging
                  ? "Charging"
                  : system.battery.remainingMins
                    ? `${Math.floor(system.battery.remainingMins / 60)}h ${system.battery.remainingMins % 60}m`
                    : "Battery"}
            </span>
          </div>
        )}
      </div>
    </div>
  );
}

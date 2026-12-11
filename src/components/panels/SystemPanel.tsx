import { ArrowDown, ArrowUp, Battery, BatteryCharging, Cpu, MemoryStick, Wifi } from "lucide-react";
import type { SystemMetricsVisibility, SystemSnapshot } from "../../types/island";
import { formatThroughput } from "../../utils/format";
import { Sparkline } from "../Sparkline";

interface Props {
  system: SystemSnapshot;
  visible: SystemMetricsVisibility;
}

export function SystemPanel({ system, visible }: Props) {
  const anyVisible = visible.cpu || visible.ram || visible.network || visible.battery;
  if (!anyVisible) {
    return <div className="empty-state">All system metrics are hidden in Settings.</div>;
  }

  return (
    <div className="system-grid">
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
            {system.ramUsedGb.toFixed(1)} / {system.ramTotalGb.toFixed(1)} GB
          </div>
          <Sparkline data={system.ramHistory} color="#61DFFF" id="ramSpark" />
        </div>
      )}

      {visible.network && (
        <div className="metric-card">
          <div className="metric-head">
            <span className="compact-chip">
              <Wifi size={12} color="#65E6AD" /> Network
            </span>
          </div>
          <div style={{ display: "flex", justifyContent: "space-between", gap: 6 }}>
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
        <div className="metric-card">
          <div className="metric-head">
            <span className="compact-chip">
              {system.battery.isCharging ? (
                <BatteryCharging size={12} color="#65E6AD" />
              ) : (
                <Battery size={12} color={system.battery.percent <= 20 ? "#FFB86C" : "#65E6AD"} />
              )}
              Power
            </span>
            <span className="metric-val tabular">
              {system.battery.present ? `${system.battery.percent}%` : "AC"}
            </span>
          </div>
          <div className="metric-sub">
            {!system.battery.present
              ? "Desktop Power"
              : system.battery.isCharging
                ? "Charging"
                : system.battery.remainingMins
                  ? `${Math.floor(system.battery.remainingMins / 60)}h ${system.battery.remainingMins % 60}m left`
                  : "On Battery"}
          </div>
        </div>
      )}
    </div>
  );
}

import { useEffect, useRef, useState, type PointerEvent, type WheelEvent } from "react";
import { motion } from "framer-motion";
import {
  Bluetooth,
  Camera,
  Mic,
  MicOff,
  Pipette,
  Scissors,
  Sun,
  Volume1,
  Volume2,
  VolumeX,
} from "lucide-react";
import {
  setScreenBrightness,
  setSystemVolume,
  startColorPicker,
  toggleMicMute,
  toggleSystemMute,
  triggerSnip,
} from "../../api/tauri";
import type {
  BluetoothSnapshot,
  ControlsSnapshot,
  PrivacySnapshot,
} from "../../types/island";

interface Props {
  controls: ControlsSnapshot;
  bluetooth: BluetoothSnapshot;
  privacy: PrivacySnapshot;
  reducedMotion: boolean;
  onCollapse?: () => void;
}

const BRIGHTNESS_PRESETS = [25, 50, 75, 100];

export function ControlsPanel({
  controls,
  bluetooth,
  privacy,
  reducedMotion,
  onCollapse,
}: Props) {
  const [localVol, setLocalVol] = useState(controls.volume);
  const [localBright, setLocalBright] = useState(controls.brightness);
  const draggingVolRef = useRef(false);
  const draggingBrightRef = useRef(false);

  useEffect(() => {
    if (!draggingVolRef.current) setLocalVol(controls.volume);
  }, [controls.volume]);

  useEffect(() => {
    if (!draggingBrightRef.current) setLocalBright(controls.brightness);
  }, [controls.brightness]);

  const computePercent = (e: PointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = (e.clientX - rect.left) / Math.max(1, rect.width);
    return Math.round(Math.max(0, Math.min(1, ratio)) * 100);
  };

  const applyVolume = (pct: number) => {
    const clamped = Math.max(0, Math.min(100, Math.round(pct)));
    setLocalVol(clamped);
    setSystemVolume(clamped).catch(() => {});
  };

  const applyBrightness = (pct: number) => {
    const clamped = Math.max(0, Math.min(100, Math.round(pct)));
    setLocalBright(clamped);
    setScreenBrightness(clamped).catch(() => {});
  };

  const handleVolDown = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    draggingVolRef.current = true;
    applyVolume(computePercent(e));
  };

  const handleVolMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!draggingVolRef.current) return;
    applyVolume(computePercent(e));
  };

  const handleVolUp = () => {
    draggingVolRef.current = false;
  };

  const handleVolWheel = (e: WheelEvent<HTMLDivElement>) => {
    e.preventDefault();
    applyVolume(localVol + (e.deltaY < 0 ? 5 : -5));
  };

  const handleBrightDown = (e: PointerEvent<HTMLDivElement>) => {
    if (!controls.brightnessAvailable) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    draggingBrightRef.current = true;
    applyBrightness(computePercent(e));
  };

  const handleBrightMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!draggingBrightRef.current) return;
    applyBrightness(computePercent(e));
  };

  const handleBrightUp = () => {
    draggingBrightRef.current = false;
  };

  const handleBrightWheel = (e: WheelEvent<HTMLDivElement>) => {
    if (!controls.brightnessAvailable) return;
    e.preventDefault();
    applyBrightness(localBright + (e.deltaY < 0 ? 5 : -5));
  };

  const volDisplayPct = controls.muted ? 0 : localVol;
  const VolumeIcon =
    controls.muted || localVol === 0
      ? VolumeX
      : localVol < 45
        ? Volume1
        : Volume2;

  const barTransition = reducedMotion
    ? { duration: 0.08 }
    : { type: "spring" as const, stiffness: 480, damping: 36, mass: 0.5 };

  return (
    <div className="controls-panel">
      <div className="control-block">
        <div className="control-label-row">
          <span className="control-caption">PC Volume</span>
          <span className="control-percent tabular">
            {controls.muted ? "Muted" : `${localVol}%`}
          </span>
        </div>

        <div className="control-row">
          <button
            className={`control-icon-btn ${controls.muted ? "muted" : ""}`}
            onClick={() => toggleSystemMute().catch(() => {})}
            title={controls.muted ? "Unmute" : "Mute"}
          >
            <VolumeIcon size={15} />
          </button>

          <div
            className="control-bar-shell"
            role="slider"
            aria-label="PC Volume"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={volDisplayPct}
            onPointerDown={handleVolDown}
            onPointerMove={handleVolMove}
            onPointerUp={handleVolUp}
            onPointerCancel={handleVolUp}
            onWheel={handleVolWheel}
          >
            <motion.div
              className={`control-bar-fill volume ${controls.muted ? "is-muted" : ""}`}
              initial={false}
              animate={{ width: `${volDisplayPct}%` }}
              transition={barTransition}
            >
              <span className="control-bar-edge" />
            </motion.div>
          </div>
        </div>
      </div>

      <div className="control-block">
        <div className="control-label-row">
          <span className="control-caption">Screen Brightness</span>
          <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
            {controls.brightnessAvailable &&
              BRIGHTNESS_PRESETS.map((p) => (
                <button
                  key={p}
                  className={`mini-preset-chip tabular ${Math.abs(localBright - p) <= 3 ? "active" : ""}`}
                  onClick={() => applyBrightness(p)}
                >
                  {p}%
                </button>
              ))}
            <span className="control-percent tabular">
              {controls.brightnessAvailable ? `${localBright}%` : "N/A"}
            </span>
          </div>
        </div>

        <div className="control-row">
          <div className="control-icon-btn sun" aria-hidden="true">
            <motion.div
              animate={reducedMotion ? false : { rotate: localBright * 1.8 }}
              transition={barTransition}
              style={{ display: "flex", alignItems: "center", justifyContent: "center" }}
            >
              <Sun size={15} />
            </motion.div>
          </div>

          <div
            className={`control-bar-shell ${!controls.brightnessAvailable ? "disabled" : ""}`}
            role="slider"
            aria-label="Screen Brightness"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={localBright}
            onPointerDown={handleBrightDown}
            onPointerMove={handleBrightMove}
            onPointerUp={handleBrightUp}
            onPointerCancel={handleBrightUp}
            onWheel={handleBrightWheel}
          >
            <motion.div
              className="control-bar-fill brightness"
              initial={false}
              animate={{ width: `${controls.brightnessAvailable ? localBright : 0}%` }}
              transition={barTransition}
            >
              <span className="control-bar-edge" />
            </motion.div>
          </div>
        </div>
      </div>

      <div className="quick-tools-strip">
        <button
          className={`quick-tool-pill ${controls.micMuted ? "danger" : privacy.micActive ? "warn" : ""}`}
          onClick={() => toggleMicMute().catch(() => {})}
          title={
            privacy.micActive
              ? `Mic in use by ${privacy.micApps.join(", ")}`
              : "Toggle default microphone mute"
          }
        >
          {controls.micMuted ? <MicOff size={12} /> : <Mic size={12} />}
          <span>{controls.micMuted ? "Mic Muted" : privacy.micActive ? "Mic Live" : "Mic On"}</span>
        </button>

        {privacy.camActive && (
          <span className="quick-tool-pill live-cam" title={`Camera: ${privacy.camApps.join(", ")}`}>
            <Camera size={12} />
            <span>Cam Live</span>
          </span>
        )}

        <button
          className="quick-tool-pill"
          onClick={() => {
            onCollapse?.();
            startColorPicker().catch(() => {});
          }}
          title="Pick pixel HEX color anywhere on screen (Alt+Shift+C)"
        >
          <Pipette size={12} />
          <span>Color</span>
        </button>

        <button
          className="quick-tool-pill"
          onClick={() => {
            onCollapse?.();
            triggerSnip().catch(() => {});
          }}
          title="Launch Windows Snipping Tool"
        >
          <Scissors size={12} />
          <span>Snip</span>
        </button>

        {bluetooth.devices.slice(0, 1).map((dev) => (
          <span className="quick-tool-pill bt" key={dev.id} title={`${dev.name} connected`}>
            <Bluetooth size={11} />
            <span className="truncate" style={{ maxWidth: 92 }}>
              {dev.name}
            </span>
            {dev.battery !== null && <strong className="tabular">{dev.battery}%</strong>}
          </span>
        ))}
      </div>
    </div>
  );
}

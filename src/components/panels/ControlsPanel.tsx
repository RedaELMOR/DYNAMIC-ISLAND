import { useEffect, useRef, useState, type PointerEvent, type WheelEvent } from "react";
import { motion } from "framer-motion";
import { Sun, Volume1, Volume2, VolumeX } from "lucide-react";
import {
  setScreenBrightness,
  setSystemVolume,
  toggleSystemMute,
} from "../../api/tauri";
import type { ControlsSnapshot } from "../../types/island";

interface Props {
  controls: ControlsSnapshot;
  reducedMotion: boolean;
}

const BRIGHTNESS_PRESETS = [25, 50, 75, 100];

export function ControlsPanel({ controls, reducedMotion }: Props) {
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
    const delta = e.deltaY < 0 ? 5 : -5;
    applyVolume(localVol + delta);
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
    const delta = e.deltaY < 0 ? 5 : -5;
    applyBrightness(localBright + delta);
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
            <VolumeIcon size={16} />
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
          <span className="control-percent tabular">
            {controls.brightnessAvailable ? `${localBright}%` : "External / N/A"}
          </span>
        </div>

        <div className="control-row">
          <div className="control-icon-btn sun" aria-hidden="true">
            <motion.div
              animate={reducedMotion ? false : { rotate: localBright * 1.8 }}
              transition={barTransition}
              style={{ display: "flex", alignItems: "center", justifyContent: "center" }}
            >
              <Sun size={16} />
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

        {controls.brightnessAvailable && (
          <div className="preset-chip-row">
            {BRIGHTNESS_PRESETS.map((p) => (
              <button
                key={p}
                className={`mini-preset-chip tabular ${Math.abs(localBright - p) <= 3 ? "active" : ""}`}
                onClick={() => applyBrightness(p)}
              >
                {p}%
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

interface Props {
  playing: boolean;
  reduced?: boolean;
  spectrum?: number[];
  bars?: 4 | 6 | 8;
}

export function AudioVisualizer({
  playing,
  reduced = false,
  spectrum,
  bars = 6,
}: Props) {
  const hasLiveSignal =
    !reduced &&
    Array.isArray(spectrum) &&
    spectrum.length >= 8 &&
    spectrum.some((v) => v > 0.03);

  if (hasLiveSignal && spectrum) {
    const levels =
      bars === 8
        ? spectrum.slice(0, 8)
        : bars === 6
          ? [
              spectrum[0],
              (spectrum[1] + spectrum[2]) * 0.5,
              spectrum[3],
              spectrum[4],
              (spectrum[5] + spectrum[6]) * 0.5,
              spectrum[7],
            ]
          : [
              (spectrum[0] + spectrum[1]) * 0.5,
              (spectrum[2] + spectrum[3]) * 0.5,
              (spectrum[4] + spectrum[5]) * 0.5,
              (spectrum[6] + spectrum[7]) * 0.5,
            ];

    return (
      <div className="eq-bars live" aria-hidden="true">
        {levels.map((lvl, idx) => {
          const scale = Math.max(0.2, Math.min(1, lvl * 1.2));
          return (
            <span
              key={idx}
              className="eq-bar-live"
              style={{ transform: `scaleY(${scale.toFixed(3)})` }}
            />
          );
        })}
      </div>
    );
  }

  const paused = !playing || reduced;
  return (
    <div className={`eq-bars ${paused ? "paused" : ""}`} aria-hidden="true">
      {Array.from({ length: bars }).map((_, idx) => (
        <span key={idx} className="eq-bar" />
      ))}
    </div>
  );
}

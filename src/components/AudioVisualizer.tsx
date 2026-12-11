interface Props {
  playing: boolean;
  reduced?: boolean;
}

export function AudioVisualizer({ playing, reduced = false }: Props) {
  const paused = !playing || reduced;
  return (
    <div className={`eq-bars ${paused ? "paused" : ""}`} aria-hidden="true">
      <span className="eq-bar" />
      <span className="eq-bar" />
      <span className="eq-bar" />
      <span className="eq-bar" />
    </div>
  );
}

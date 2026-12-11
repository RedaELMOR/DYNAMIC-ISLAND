export function formatClock(date: Date, use24h: boolean): string {
  return date.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hour12: !use24h,
  });
}

export function formatDateLong(date: Date): string {
  return date.toLocaleDateString([], {
    weekday: "short",
    month: "short",
    day: "numeric",
  });
}

export function formatDuration(totalSecs: number): string {
  const clamped = Math.max(0, Math.floor(totalSecs));
  const mins = Math.floor(clamped / 60);
  const secs = clamped % 60;
  return `${mins}:${secs.toString().padStart(2, "0")}`;
}

export function formatCountdown(totalSecs: number): string {
  const clamped = Math.max(0, Math.floor(totalSecs));
  const mins = Math.floor(clamped / 60);
  const secs = clamped % 60;
  return `${mins.toString().padStart(2, "0")}:${secs.toString().padStart(2, "0")}`;
}

export function formatThroughput(kbps: number): string {
  if (kbps >= 1024) {
    return `${(kbps / 1024).toFixed(1)} MB/s`;
  }
  return `${Math.round(kbps)} KB/s`;
}

export function formatTemp(value: number, unit: string): string {
  const symbol = unit === "fahrenheit" ? "°F" : "°";
  return `${Math.round(value)}${symbol}`;
}

export function formatEventTime(iso: string, use24h: boolean): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hour12: !use24h,
  });
}

export function getSpringTransition(intensity: string, performanceMode: boolean) {
  if (performanceMode || intensity === "reduced") {
    return { duration: 0.14, ease: [0.25, 0.1, 0.25, 1] as const };
  }
  if (intensity === "subtle") {
    return {
      type: "spring" as const,
      stiffness: 420,
      damping: 36,
      mass: 0.85,
    };
  }
  return {
    type: "spring" as const,
    stiffness: 380,
    damping: 30,
    mass: 0.78,
  };
}

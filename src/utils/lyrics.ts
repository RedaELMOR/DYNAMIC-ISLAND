export interface LyricLine {
  timeSecs: number;
  text: string;
}

const TIMESTAMP_RE = /\[(\d{1,2}):(\d{2})(?:\.(\d{1,3}))?\]/g;

export function parseSyncedLyrics(raw: string | null | undefined): LyricLine[] {
  if (!raw) return [];
  const parsed: LyricLine[] = [];

  for (const rawLine of raw.split(/\r?\n/)) {
    TIMESTAMP_RE.lastIndex = 0;
    const matches = [...rawLine.matchAll(TIMESTAMP_RE)];
    if (matches.length === 0) continue;

    const text = rawLine.replace(TIMESTAMP_RE, "").trim();
    if (!text) continue;

    for (const m of matches) {
      const mins = Number(m[1]);
      const secs = Number(m[2]);
      const fracRaw = m[3] ?? "0";
      const frac = Number(fracRaw) / Math.pow(10, fracRaw.length);
      const timeSecs = mins * 60 + secs + frac;
      if (Number.isFinite(timeSecs)) {
        parsed.push({ timeSecs, text });
      }
    }
  }

  parsed.sort((a, b) => a.timeSecs - b.timeSecs);
  return parsed;
}

export function findActiveLyricIndex(lines: LyricLine[], currentSecs: number): number {
  if (lines.length === 0) return -1;
  let active = -1;
  for (let i = 0; i < lines.length; i++) {
    if (lines[i].timeSecs <= currentSecs + 0.25) {
      active = i;
    } else {
      break;
    }
  }
  return active;
}

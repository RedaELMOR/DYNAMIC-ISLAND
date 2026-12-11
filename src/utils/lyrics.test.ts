import { describe, expect, it } from "vitest";
import { findActiveLyricIndex, parseSyncedLyrics } from "./lyrics";

describe("synced lyrics parser", () => {
  it("parses LRC timestamps and finds active line", () => {
    const sample = `[0:09.80] First line\n[0:15.50] Second line\n[1:02.00] Chorus`;
    const lines = parseSyncedLyrics(sample);
    expect(lines).toHaveLength(3);
    expect(lines[0].timeSecs).toBeCloseTo(9.8, 2);
    expect(lines[2].timeSecs).toBeCloseTo(62.0, 2);
    expect(findActiveLyricIndex(lines, 16.0)).toBe(1);
    expect(findActiveLyricIndex(lines, 65.0)).toBe(2);
  });
});

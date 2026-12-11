import { describe, expect, it } from "vitest";
import {
  formatCountdown,
  formatDuration,
  formatTemp,
  formatThroughput,
  getSpringTransition,
} from "./format";

describe("format utilities", () => {
  it("formats media durations cleanly", () => {
    expect(formatDuration(0)).toBe("0:00");
    expect(formatDuration(65)).toBe("1:05");
    expect(formatDuration(249.8)).toBe("4:09");
  });

  it("formats focus countdowns with leading zeroes", () => {
    expect(formatCountdown(1500)).toBe("25:00");
    expect(formatCountdown(9)).toBe("00:09");
  });

  it("formats network throughput across KB/s and MB/s", () => {
    expect(formatThroughput(420)).toBe("420 KB/s");
    expect(formatThroughput(2048)).toBe("2.0 MB/s");
  });

  it("formats temperatures for Celsius and Fahrenheit", () => {
    expect(formatTemp(21.6, "celsius")).toBe("22°");
    expect(formatTemp(71.2, "fahrenheit")).toBe("71°F");
  });

  it("switches to fast easing in performance mode", () => {
    const tr = getSpringTransition("fluid", true);
    expect("duration" in tr).toBe(true);
  });
});

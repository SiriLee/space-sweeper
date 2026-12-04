import { describe, expect, it } from "vitest";
import {
  formatBytes,
  formatDateTime,
  formatDuration,
  formatNumber,
  formatPercent,
} from "./format";

describe("formatBytes", () => {
  it("formats binary units with one decimal maximum", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(1023)).toBe("1,023 B");
    expect(formatBytes(1024)).toBe("1 KB");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(3.2 * 1024 ** 3)).toBe("3.2 GB");
    expect(formatBytes(1024 ** 4)).toBe("1 TB");
  });

  it("does not show a trailing .0 for whole values", () => {
    expect(formatBytes(2 * 1024 ** 3)).toBe("2 GB");
  });

  it("uses locale grouping for large numbers", () => {
    expect(formatBytes(12_288)).toBe("12 KB");
    expect(formatNumber(12345, "en-US")).toBe("12,345");
    expect(formatNumber(12345, "zh-CN")).toBe("12,345");
  });

  it("treats negative and non-finite values as zero", () => {
    expect(formatBytes(-5)).toBe("0 B");
    expect(formatBytes(Number.NaN)).toBe("0 B");
  });
});

describe("formatPercent", () => {
  it("formats ratios with locale percent formatting", () => {
    expect(formatPercent(0)).toBe("0%");
    expect(formatPercent(0.869)).toBe("87%");
    expect(formatPercent(0.869, "en-US", 1)).toBe("86.9%");
    expect(formatPercent(1.5)).toBe("100%");
  });
});

describe("formatDuration", () => {
  it("formats sub-minute durations with one decimal below ten", () => {
    expect(formatDuration(0, "en-US")).toBe("0s");
    expect(formatDuration(1500, "en-US")).toBe("1.5s");
    expect(formatDuration(12_000, "en-US")).toBe("12s");
    expect(formatDuration(1500, "zh-CN")).toBe("1.5秒");
  });

  it("formats minutes and hours with padded seconds", () => {
    expect(formatDuration(65_000, "en-US")).toBe("1m 05s");
    expect(formatDuration(65_000, "zh-CN")).toBe("1分钟 05秒");
    expect(formatDuration(3_723_000, "en-US")).toBe("1h 02m");
    expect(formatDuration(3_723_000, "zh-CN")).toBe("1小时 02分钟");
  });

  it("clamps negative durations", () => {
    expect(formatDuration(-100, "en-US")).toBe("0s");
  });
});

describe("formatDateTime", () => {
  it("falls back to the input when the value is invalid", () => {
    expect(formatDateTime("not-a-date")).toBe("not-a-date");
  });

  it("formats valid ISO timestamps", () => {
    const formatted = formatDateTime("2026-04-01T12:00:00.000Z", "en-US");
    expect(formatted).not.toBe("2026-04-01T12:00:00.000Z");
    expect(formatted.length).toBeGreaterThan(6);
  });
});

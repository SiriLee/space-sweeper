import { describe, expect, it } from "vitest";
import type { VolumeInfo } from "../types";
import { summarizeVolumes } from "./volumes";

const volumes: VolumeInfo[] = [
  {
    id: "C:",
    mountPoint: "C:\\",
    totalBytes: 1000,
    freeBytes: 250,
    isSystem: true,
    kind: "fixed",
  },
  {
    id: "D:",
    mountPoint: "D:\\",
    totalBytes: 2000,
    freeBytes: 500,
    isSystem: false,
    kind: "fixed",
  },
  {
    id: "E:",
    mountPoint: "E:\\",
    totalBytes: 1000,
    freeBytes: 1000,
    isSystem: false,
    kind: "fixed",
  },
];

describe("summarizeVolumes", () => {
  it("separates the system volume from aggregated other volumes", () => {
    const summary = summarizeVolumes(volumes);
    expect(summary.system?.usedBytes).toBe(750);
    expect(summary.system?.usedRatio).toBe(0.75);
    expect(summary.others?.totalBytes).toBe(3000);
    expect(summary.others?.freeBytes).toBe(1500);
    expect(summary.others?.usedBytes).toBe(1500);
  });

  it("returns null when a category is missing", () => {
    expect(summarizeVolumes([])).toEqual({ system: null, others: null });
    expect(summarizeVolumes([volumes[0]]).others).toBeNull();
  });
});

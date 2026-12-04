import type { VolumeInfo } from "../types";

export interface DiskSummary {
  id: string;
  label: string;
  mountPoint: string;
  totalBytes: number;
  freeBytes: number;
  usedBytes: number;
  usedRatio: number;
}

function summarize(volumes: VolumeInfo[], id: string, label: string): DiskSummary | null {
  if (volumes.length === 0) return null;
  const totalBytes = volumes.reduce((sum, volume) => sum + volume.totalBytes, 0);
  const freeBytes = volumes.reduce((sum, volume) => sum + volume.freeBytes, 0);
  const usedBytes = Math.max(0, totalBytes - freeBytes);
  return {
    id,
    label,
    mountPoint: volumes.map((volume) => volume.mountPoint).join(", "),
    totalBytes,
    freeBytes,
    usedBytes,
    usedRatio: totalBytes > 0 ? usedBytes / totalBytes : 0,
  };
}

export function summarizeVolumes(volumes: readonly VolumeInfo[]): {
  system: DiskSummary | null;
  others: DiskSummary | null;
} {
  const systemVolumes = volumes.filter((volume) => volume.isSystem);
  const otherVolumes = volumes.filter((volume) => !volume.isSystem);
  return {
    system: summarize(systemVolumes, "system", systemVolumes[0]?.label ?? ""),
    others: summarize(otherVolumes, "others", ""),
  };
}

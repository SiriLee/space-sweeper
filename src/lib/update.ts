import type { UpdateProgress } from "../types";

/** Percentage for a determinate update download, or null when the size is unknown. */
export function updatePercent(progress: UpdateProgress | null | undefined): number | null {
  if (!progress?.total || progress.total <= 0) return null;
  return Math.min(100, Math.max(0, Math.round((progress.downloaded / progress.total) * 100)));
}

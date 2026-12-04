import type { Settings } from "../types";

export const DEFAULT_SETTINGS: Settings = {
  language: "system",
  theme: "system",
  keepHistory: true,
  showSkipped: true,
};

export function mergeSettings(partial: Partial<Settings> | null | undefined): Settings {
  return { ...DEFAULT_SETTINGS, ...(partial ?? {}) };
}

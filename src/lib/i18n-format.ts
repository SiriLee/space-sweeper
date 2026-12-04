import type { TFunction } from "i18next";
import { formatNumber } from "./format";

export type CountUnit = "files" | "items" | "rules" | "folders" | "links" | "days";

/**
 * Picks the explicit singular/plural key and interpolates a locale-formatted
 * number. The count itself is not passed to i18next so that the number can be
 * grouped by Intl while the suffix remains under our control.
 */
export function countLabel(
  t: TFunction,
  locale: string,
  unit: CountUnit,
  count: number,
): string {
  const suffix = count === 1 ? "one" : "other";
  return t(`units.${unit}_${suffix}`, { value: formatNumber(count, locale), lng: locale });
}

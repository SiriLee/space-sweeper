const BYTE_UNITS = ["B", "KB", "MB", "GB", "TB"] as const;

const numberFormats = new Map<string, Intl.NumberFormat>();

function numberFormat(locale: string, options: Intl.NumberFormatOptions): Intl.NumberFormat {
  const key = `${locale}:${JSON.stringify(options)}`;
  const existing = numberFormats.get(key);
  if (existing) return existing;
  const formatter = new Intl.NumberFormat(locale, options);
  numberFormats.set(key, formatter);
  return formatter;
}

export function formatNumber(
  value: number,
  locale = "en-US",
  options: Intl.NumberFormatOptions = {},
): string {
  if (!Number.isFinite(value)) return "0";
  return numberFormat(locale, options).format(value);
}

/** Formats a byte count with binary units (1 KB = 1024 B), one decimal maximum. */
export function formatBytes(bytes: number, locale = "en-US"): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < BYTE_UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const formatted = formatNumber(value, locale, {
    minimumFractionDigits: 0,
    maximumFractionDigits: 1,
  });
  return `${formatted} ${BYTE_UNITS[unit]}`;
}

/** Formats a 0..1 ratio as a percentage. */
export function formatPercent(ratio: number, locale = "en-US", digits = 0): string {
  const safe = Number.isFinite(ratio) ? Math.min(1, Math.max(0, ratio)) : 0;
  return new Intl.NumberFormat(locale, {
    style: "percent",
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(safe);
}

/** Compact locale-aware duration used for scan and cleanup timings. */
export function formatDuration(ms: number, locale = "en-US"): string {
  const totalSeconds = Math.max(0, Number.isFinite(ms) ? ms : 0) / 1000;

  // Use Intl rather than hardcoded language branches so units localize
  // correctly (zh: 秒/分钟/小时; en: s/m/h).
  const unit = (
    value: number,
    name: "second" | "minute" | "hour",
    options: Intl.NumberFormatOptions = {},
  ) =>
    new Intl.NumberFormat(locale, {
      style: "unit",
      unit: name,
      unitDisplay: "narrow",
      maximumFractionDigits: 1,
      ...options,
    }).format(value);

  if (totalSeconds < 60) {
    const rounded =
      totalSeconds < 10 ? Math.round(totalSeconds * 10) / 10 : Math.round(totalSeconds);
    return unit(rounded, "second");
  }

  const totalWhole = Math.round(totalSeconds);
  const hours = Math.floor(totalWhole / 3600);
  const minutes = Math.floor((totalWhole % 3600) / 60);
  const seconds = totalWhole % 60;
  const pad = { minimumIntegerDigits: 2, useGrouping: false } as const;

  if (hours > 0) {
    return `${unit(hours, "hour", { maximumFractionDigits: 0 })} ${unit(minutes, "minute", pad)}`;
  }
  return `${unit(minutes, "minute", { maximumFractionDigits: 0 })} ${unit(seconds, "second", pad)}`;
}

export function formatDateTime(iso: string, locale = "en-US"): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  try {
    return new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(date);
  } catch {
    return date.toLocaleString();
  }
}

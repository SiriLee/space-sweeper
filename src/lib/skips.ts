import type { ScanReport } from "../types";

export interface SkipSummaryRow {
  key: "denied" | "protected" | "reparse" | "unscanned" | "running";
  labelKey: string;
  count: number;
}

export function summarizeSkips(report: ScanReport): {
  rows: SkipSummaryRow[];
  total: number;
} {
  const rows: SkipSummaryRow[] = [
    { key: "denied", labelKey: "ignored.denied", count: report.totals.denied },
    { key: "protected", labelKey: "ignored.protected", count: report.totals.protectedSkipped },
    { key: "reparse", labelKey: "ignored.reparse", count: report.totals.reparseSkipped },
    { key: "unscanned", labelKey: "ignored.unscanned", count: report.totals.unscannedRules },
    {
      key: "running",
      labelKey: "ignored.running",
      count: report.rules.filter((rule) => rule.ownerRunning).length,
    },
  ];
  return {
    rows: rows.filter((row) => row.count > 0),
    total: rows.reduce((sum, row) => sum + Math.max(0, row.count), 0),
  };
}

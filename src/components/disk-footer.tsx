import { ChevronRight, HardDrive } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes, formatNumber, formatPercent } from "../lib/format";
import { summarizeSkips } from "../lib/skips";
import { summarizeVolumes, type DiskSummary } from "../lib/volumes";
import { useAppStore } from "../store/app";
import { ScanDetailsSheet } from "./scan-details-sheet";
import { Progress } from "./ui/progress";

function DiskSummaryItem({
  label,
  disk,
  locale,
}: {
  label: string;
  disk: DiskSummary;
  locale: string;
}) {
  const { t } = useTranslation();
  return (
    <div className="flex min-w-[230px] flex-1 items-center gap-2.5">
      <HardDrive className="h-3 w-3 shrink-0 text-subtle" />
      <span className="shrink-0 text-muted">{label}</span>
      <Progress
        className="max-w-[76px] flex-1"
        value={disk.usedRatio * 100}
        tone="auto"
        size="sm"
        aria-label={label}
      />
      <span className="tabular shrink-0 text-subtle">
        {formatBytes(disk.freeBytes, locale)} {t("idle.free")}
      </span>
      <span className="tabular hidden shrink-0 text-subtle/80 sm:inline">
        {formatPercent(disk.usedRatio, locale)} · {t("idle.total", { size: formatBytes(disk.totalBytes, locale) })}
      </span>
    </div>
  );
}

export function DiskFooter() {
  const { t, i18n } = useTranslation();
  const report = useAppStore((state) => state.report);
  const context = useAppStore((state) => state.context);
  const [detailsOpen, setDetailsOpen] = useState(false);
  const locale = i18n.language;

  const disks = useMemo(
    () => summarizeVolumes(report?.volumes ?? context?.volumes ?? []),
    [report?.volumes, context?.volumes],
  );
  const skipped = report ? summarizeSkips(report) : { rows: [], total: 0 };
  const warnings = report?.warnings.length ?? 0;
  const running = report ? report.rules.filter((rule) => rule.ownerRunning).length : 0;

  if (!disks.system && !disks.others) return null;

  const detailsLabel =
    skipped.total > 0
      ? t("footer.ignored", { value: formatNumber(skipped.total, locale) })
      : warnings > 0
        ? t("footer.warnings", { value: formatNumber(warnings, locale) })
        : running > 0
          ? t("footer.running", { value: formatNumber(running, locale) })
          : t("footer.details");

  return (
    <footer className="relative z-10 shrink-0 border-t border-border bg-bg/90 backdrop-blur">
      <div className="mx-auto flex w-full max-w-[960px] flex-wrap items-center gap-x-6 gap-y-2 px-6 py-2.5 text-[11px]">
        {disks.system ? (
          <DiskSummaryItem label={t("footer.systemDisk")} disk={disks.system} locale={locale} />
        ) : null}
        {disks.others ? (
          <DiskSummaryItem label={t("footer.otherDisks")} disk={disks.others} locale={locale} />
        ) : null}

        <button
          type="button"
          onClick={() => setDetailsOpen(true)}
          className="ml-auto -mr-1 inline-flex items-center gap-0.5 rounded-md px-1.5 py-1 text-subtle transition-colors hover:bg-surface-subtle hover:text-fg"
        >
          {detailsLabel}
          <ChevronRight className="h-3 w-3" />
        </button>
      </div>
      <ScanDetailsSheet open={detailsOpen} onOpenChange={setDetailsOpen} />
    </footer>
  );
}

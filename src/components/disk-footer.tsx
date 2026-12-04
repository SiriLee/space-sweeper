import { ChevronRight, HardDrive } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes, formatNumber, formatPercent } from "../lib/format";
import { summarizeVolumes } from "../lib/volumes";
import { summarizeSkips } from "../lib/skips";
import { useAppStore } from "../store/app";
import { IgnoredSheet } from "./ignored-sheet";
import { Progress } from "./ui/progress";

function DiskBar({
  label,
  used,
  total,
  free,
  ratio,
  locale,
}: {
  label: string;
  used: number;
  total: number;
  free: number;
  ratio: number;
  locale: string;
}) {
  const { t } = useTranslation();
  return (
    <div className="min-w-[220px] flex-1">
      <div className="mb-1.5 flex items-baseline justify-between gap-2">
        <span className="flex items-center gap-1.5 text-[11px] font-medium text-muted">
          <HardDrive className="h-3 w-3 text-subtle" />
          {label}
        </span>
        <span className="tabular text-[10.5px] text-subtle">
          {formatPercent(ratio, locale)} · {t("footer.free", { size: formatBytes(free, locale) })}
        </span>
      </div>
      <Progress value={ratio * 100} tone="auto" size="sm" aria-label={label} />
      <div className="mt-1.5 flex justify-between text-[10px] text-subtle">
        <span>{t("footer.used")}</span>
        <span className="tabular">
          {formatBytes(used, locale)} {t("footer.of", { size: formatBytes(total, locale) })}
        </span>
      </div>
    </div>
  );
}

export function DiskFooter() {
  const { t, i18n } = useTranslation();
  const report = useAppStore((state) => state.report);
  const context = useAppStore((state) => state.context);
  const showSkipped = useAppStore((state) => state.settings.showSkipped);
  const [ignoredOpen, setIgnoredOpen] = useState(false);
  const locale = i18n.language;

  const disks = useMemo(
    () => summarizeVolumes(report?.volumes ?? context?.volumes ?? []),
    [report?.volumes, context?.volumes],
  );
  const skipped = report ? summarizeSkips(report) : { rows: [], total: 0 };
  const warnings = report?.warnings.length ?? 0;
  const showSkipButton = showSkipped || warnings > 0;

  if (!disks.system && !disks.others) return null;

  return (
    <footer className="relative z-10 shrink-0 border-t border-border bg-surface/85 backdrop-blur">
      <div className="mx-auto flex w-full max-w-[1040px] flex-wrap items-center gap-x-8 gap-y-3 px-5 py-3.5 sm:px-8">
        {disks.system ? (
          <DiskBar
            label={t("footer.systemDisk")}
            used={disks.system.usedBytes}
            total={disks.system.totalBytes}
            free={disks.system.freeBytes}
            ratio={disks.system.usedRatio}
            locale={locale}
          />
        ) : null}
        {disks.others ? (
          <DiskBar
            label={t("footer.otherDisks")}
            used={disks.others.usedBytes}
            total={disks.others.totalBytes}
            free={disks.others.freeBytes}
            ratio={disks.others.usedRatio}
            locale={locale}
          />
        ) : null}

        {showSkipButton ? (
          <div className="ml-auto flex items-center gap-2">
            <button
              type="button"
              onClick={() => setIgnoredOpen(true)}
              className="inline-flex items-center gap-0.5 rounded-badge px-2 py-1 text-[11px] font-medium text-muted transition-colors hover:bg-surface-subtle hover:text-fg"
            >
              {showSkipped
                ? t("footer.ignored", { value: formatNumber(skipped.total, locale) })
                : t("footer.warnings", { value: formatNumber(warnings, locale) })}
              <ChevronRight className="h-3.5 w-3.5" />
            </button>
          </div>
        ) : null}
      </div>
      <IgnoredSheet open={ignoredOpen} onOpenChange={setIgnoredOpen} />
    </footer>
  );
}

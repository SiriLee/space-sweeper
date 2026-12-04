import { AlertTriangle, Check, FileWarning, RefreshCw } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes, formatDuration, formatNumber } from "../lib/format";
import { useAppStore } from "../store/app";
import { Button } from "../components/ui/button";

function StatCard({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-card border border-border bg-surface px-4 py-3.5 shadow-card">
      <div className="text-[10px] font-semibold uppercase tracking-[0.12em] text-subtle">{label}</div>
      <div className="tabular mt-1 text-[19px] font-semibold tracking-tight">{value}</div>
    </div>
  );
}

export function SummaryView() {
  const { t, i18n } = useTranslation();
  const report = useAppStore((state) => state.cleanReport);
  const goIdle = useAppStore((state) => state.goIdle);
  const startScan = useAppStore((state) => state.startScan);
  const [samplesOpen, setSamplesOpen] = useState(false);
  const locale = i18n.language;

  if (!report) return null;

  const samples = samplesOpen ? report.samples.slice(0, 20) : report.samples.slice(0, 5);

  return (
    <div className="pb-12 pt-10">
      <div className="flex flex-col items-center text-center">
        <div className="grid h-14 w-14 place-items-center rounded-full bg-emerald-soft text-emerald">
          <Check className="h-7 w-7" strokeWidth={2.5} />
        </div>
        <h1 className="mt-4 text-[24px] font-semibold tracking-tight">{t("summary.title")}</h1>
        <p className="mt-1 text-[12.5px] text-muted">{t("summary.subtitle")}</p>
        <div className="tabular mt-5 text-[clamp(42px,7.5vw,56px)] font-semibold leading-none tracking-[-0.04em] text-emerald">
          {formatBytes(report.totals.freedBytes, locale)}
        </div>
        <p className="mt-2 text-[12px] text-muted">
          {t("summary.freedOfSelected", {
            freed: formatBytes(report.totals.freedBytes, locale),
            selected: formatBytes(report.totals.selectedBytes, locale),
          })}
        </p>
      </div>

      {report.cancelled ? (
        <div className="mx-auto mt-6 flex max-w-[680px] items-start gap-3 rounded-card border border-amber/20 bg-amber-soft px-4 py-3 text-[12.5px]">
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber" />
          <span className="text-muted">{t("summary.cancelled")}</span>
        </div>
      ) : null}

      <div className="mx-auto mt-7 grid max-w-[760px] grid-cols-2 gap-3 sm:grid-cols-4">
        <StatCard label={t("summary.removed")} value={formatNumber(report.totals.removedFiles, locale)} />
        <StatCard label={t("summary.skipped")} value={formatNumber(report.totals.skipped, locale)} />
        <StatCard label={t("summary.failed")} value={formatNumber(report.totals.failed, locale)} />
        <StatCard label={t("summary.duration")} value={formatDuration(report.durationMs, locale)} />
      </div>

      <div className="mx-auto mt-5 max-w-[760px] rounded-card border border-border bg-surface p-5 shadow-card">
        <h2 className="text-[12px] font-semibold uppercase tracking-[0.14em] text-subtle">
          {t("summary.reasons")}
        </h2>
        {report.skips.length === 0 ? (
          <p className="mt-3 flex items-center gap-2 text-[12px] text-emerald">
            <Check className="h-4 w-4" />
            {t("summary.noFailures")}
          </p>
        ) : (
          <ul className="mt-3 divide-y divide-border/70">
            {report.skips.map((skip) => (
              <li key={skip.code} className="flex items-center justify-between gap-4 py-2.5">
                <span className="text-[12.5px] text-muted">
                  {t(`skip.${skip.code}`, { defaultValue: skip.code })}
                </span>
                <span className="tabular text-[12px] text-subtle">
                  {formatNumber(skip.count, locale)} · {formatBytes(skip.bytes, locale)}
                </span>
              </li>
            ))}
          </ul>
        )}

        {report.samples.length > 0 ? (
          <div className="mt-4 border-t border-border/70 pt-3.5">
            <div className="flex items-center justify-between gap-3">
              <h3 className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.12em] text-subtle">
                <FileWarning className="h-3.5 w-3.5" />
                {t("summary.samples")}
              </h3>
              {report.samples.length > 5 ? (
                <button
                  type="button"
                  className="text-[11px] font-medium text-primary hover:opacity-80"
                  onClick={() => setSamplesOpen((value) => !value)}
                >
                  {samplesOpen ? t("summary.hideSamples") : t("summary.showSamples")}
                </button>
              ) : null}
            </div>
            <ul className="mt-2 space-y-1">
              {samples.map((sample) => (
                <li
                  key={`${sample.code}-${sample.path}`}
                  className="flex items-start gap-2 text-[11px] text-subtle"
                >
                  <span className="mt-[5px] h-1.5 w-1.5 shrink-0 rounded-full bg-amber" />
                  <code className="min-w-0 truncate" title={sample.path}>
                    {sample.path}
                  </code>
                </li>
              ))}
            </ul>
          </div>
        ) : null}
      </div>

      <div className="mx-auto mt-7 flex max-w-[760px] flex-wrap items-center justify-center gap-2">
        <Button size="lg" onClick={goIdle} className="px-7">
          {t("summary.done")}
        </Button>
        <Button variant="ghost" size="lg" onClick={() => void startScan()}>
          <RefreshCw className="h-4 w-4" />
          {t("summary.again")}
        </Button>
      </div>
    </div>
  );
}

import { Check, RefreshCw } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../components/ui/button";
import { formatBytes, formatDuration, formatNumber } from "../lib/format";
import { useAppStore } from "../store/app";

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <div className="text-[11px] text-subtle">{label}</div>
      <div className="tabular mt-1 text-[15px] font-medium">{value}</div>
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
  const freedLabel = formatBytes(report.totals.freedBytes, locale);
  const selectedLabel = formatBytes(report.totals.selectedBytes, locale);

  return (
    <div className="mx-auto w-full max-w-[680px] pb-16 pt-12">
      <div className="flex flex-col items-center text-center">
        <div className="grid h-10 w-10 place-items-center rounded-full bg-primary-soft text-primary">
          <Check className="h-5 w-5" strokeWidth={2.4} />
        </div>
        <h1 className="mt-3 text-[20px] font-semibold tracking-[-0.01em]">{t("summary.title")}</h1>
        <div className="mt-4 flex flex-wrap items-baseline justify-center gap-x-2 gap-y-1">
          <span className="tabular text-[clamp(36px,6vw,46px)] font-semibold leading-none tracking-[-0.035em]">
            {freedLabel}
          </span>
          {freedLabel !== selectedLabel ? (
            <span className="tabular text-[12px] text-subtle">
              {t("summary.ofSelected", { selected: selectedLabel })}
            </span>
          ) : null}
        </div>
        {report.cancelled ? (
          <p className="mt-2 text-[11.5px] text-amber">{t("summary.cancelled")}</p>
        ) : null}
      </div>

      <div className="mt-8 grid grid-cols-2 gap-y-5 border-y border-border py-4 sm:grid-cols-4">
        <Stat label={t("summary.removed")} value={formatNumber(report.totals.removedFiles, locale)} />
        <Stat label={t("summary.skipped")} value={formatNumber(report.totals.skipped, locale)} />
        <Stat label={t("summary.failed")} value={formatNumber(report.totals.failed, locale)} />
        <Stat label={t("summary.duration")} value={formatDuration(report.durationMs, locale)} />
      </div>

      <section className="mt-6">
        <h2 className="text-[11.5px] text-subtle">{t("summary.reasons")}</h2>
        {report.skips.length === 0 ? (
          <p className="mt-2 flex items-center gap-1.5 text-[12px] text-muted">
            <Check className="h-3.5 w-3.5 text-primary" />
            {t("summary.noFailures")}
          </p>
        ) : (
          <ul className="mt-1 divide-y divide-border">
            {report.skips.map((skip) => (
              <li key={skip.code} className="flex items-center justify-between gap-4 py-2">
                <span className="text-[12px] text-muted">
                  {t(`skip.${skip.code}`, { defaultValue: skip.code })}
                </span>
                <span className="tabular text-[11.5px] text-subtle">
                  {formatNumber(skip.count, locale)} · {formatBytes(skip.bytes, locale)}
                </span>
              </li>
            ))}
          </ul>
        )}

        {report.samples.length > 0 ? (
          <div className="mt-4 border-t border-border pt-3">
            <div className="flex items-center justify-between gap-3">
              <h3 className="text-[11.5px] text-subtle">{t("summary.samples")}</h3>
              {report.samples.length > 5 ? (
                <button
                  type="button"
                  className="text-[11px] text-muted transition-colors hover:text-fg"
                  onClick={() => setSamplesOpen((value) => !value)}
                >
                  {samplesOpen ? t("summary.hideSamples") : t("summary.showSamples")}
                </button>
              ) : null}
            </div>
            <ul className="mt-1.5 space-y-0.5">
              {samples.map((sample) => (
                <li key={`${sample.code}-${sample.path}`} className="flex items-start gap-1.5">
                  <span className="mt-[7px] h-1 w-1 shrink-0 rounded-full bg-subtle/70" />
                  <code
                    className="min-w-0 truncate font-mono text-[10.5px] text-subtle"
                    title={sample.path}
                  >
                    {sample.path}
                  </code>
                </li>
              ))}
            </ul>
          </div>
        ) : null}
      </section>

      <div className="mt-8 flex flex-wrap items-center justify-center gap-2">
        <Button size="lg" onClick={goIdle}>
          {t("summary.done")}
        </Button>
        <Button variant="ghost" size="lg" onClick={() => void startScan()}>
          <RefreshCw className="h-3.5 w-3.5" />
          {t("summary.again")}
        </Button>
      </div>
    </div>
  );
}

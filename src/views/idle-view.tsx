import { HardDrive, Search, ShieldCheck, Sparkles } from "lucide-react";
import { useTranslation } from "react-i18next";
import { formatBytes, formatDateTime, formatPercent } from "../lib/format";
import { summarizeVolumes } from "../lib/volumes";
import { useAppStore } from "../store/app";
import { Button } from "../components/ui/button";
import { Progress } from "../components/ui/progress";

export function IdleView() {
  const { t, i18n } = useTranslation();
  const context = useAppStore((state) => state.context);
  const lastScan = useAppStore((state) => state.lastScan);
  const startScan = useAppStore((state) => state.startScan);
  const locale = i18n.language;
  const disks = summarizeVolumes(context?.volumes ?? []);
  const system = disks.system;

  return (
    <div className="pb-10 pt-8 sm:pt-12">
      <div className="mx-auto flex max-w-[700px] flex-col items-center text-center">
        <div className="mb-5 grid h-14 w-14 place-items-center rounded-[18px] bg-[linear-gradient(135deg,#0b6bcb_0%,#38bdf8_100%)] text-white shadow-[0_18px_38px_-18px_rgba(11,107,203,0.85)]">
          <Sparkles className="h-6 w-6" />
        </div>
        <h1 className="text-[clamp(30px,4.4vw,46px)] font-semibold leading-[1.08] tracking-[-0.035em]">
          {t("idle.title")}
        </h1>
        <p className="mt-3 max-w-[560px] text-[13.5px] leading-6 text-muted">
          {t("idle.subtitle")}
        </p>
        <div className="mt-7">
          <Button size="lg" onClick={() => void startScan()} className="h-12 px-7 text-[15px]">
            <Search className="h-[18px] w-[18px]" />
            {lastScan ? t("idle.scanAgain") : t("idle.scanCta")}
          </Button>
        </div>
        <p className="mt-4 flex items-center gap-1.5 text-[11.5px] text-subtle">
          <ShieldCheck className="h-3.5 w-3.5" />
          {t("idle.manualNote")}
        </p>
      </div>

      <div className="mx-auto mt-12 grid max-w-[900px] gap-4 md:grid-cols-[1.45fr_1fr]">
        <section className="rounded-card border border-border bg-surface p-5 shadow-card sm:p-6">
          <div className="flex items-start justify-between gap-3">
            <div>
              <div className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.14em] text-subtle">
                <HardDrive className="h-3.5 w-3.5" />
                {t("idle.systemDisk")}
              </div>
              <div className="mt-2 flex items-baseline gap-1.5">
                <span className="tabular text-[30px] font-semibold leading-none tracking-tight">
                  {system ? formatBytes(system.freeBytes, locale) : "—"}
                </span>
                <span className="text-[12px] text-muted">{t("idle.free")}</span>
              </div>
            </div>
            {system ? (
              <span className="tabular text-[11.5px] font-medium text-muted">
                {formatPercent(system.usedRatio, locale)} {t("idle.used")}
              </span>
            ) : null}
          </div>

          {system ? (
            <>
              <Progress
                className="mt-5"
                value={system.usedRatio * 100}
                tone="auto"
                aria-label={t("idle.systemDisk")}
              />
              <div className="mt-2.5 flex items-center justify-between text-[11px] text-subtle">
                <span>{system.mountPoint}</span>
                <span className="tabular">
                  {t("idle.total", { size: formatBytes(system.totalBytes, locale) })}
                </span>
              </div>
            </>
          ) : (
            <p className="mt-4 text-[12px] text-subtle">{t("common.unknown")}</p>
          )}
        </section>

        <section className="rounded-card border border-border bg-surface p-5 shadow-card sm:p-6">
          <div className="text-[11px] font-semibold uppercase tracking-[0.14em] text-subtle">
            {t("settings.ruleCountLabel")}
          </div>
          <div className="tabular mt-2 text-[30px] font-semibold leading-none tracking-tight">
            {context?.ruleCount ?? 0}
          </div>
          <div className="mt-1 text-[11.5px] text-muted">
            {t("settings.ruleset", { version: context?.rulesetVersion ?? "—" })}
          </div>
          <div className="mt-5 border-t border-border/80 pt-3.5 text-[11.5px] leading-5 text-subtle">
            {lastScan ? (
              <>
                <div>{t("idle.lastScan", { time: formatDateTime(lastScan.scannedAt, locale) })}</div>
                <div className="text-muted">
                  {t("idle.lastFound", { size: formatBytes(lastScan.bytes, locale) })}
                </div>
              </>
            ) : (
              <div>{t("idle.neverScanned")}</div>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}

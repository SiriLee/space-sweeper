import { Clock, HardDrive, Search } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "../components/ui/button";
import { Progress } from "../components/ui/progress";
import { formatBytes, formatDateTime, formatPercent } from "../lib/format";
import { summarizeVolumes } from "../lib/volumes";
import { useAppStore } from "../store/app";

export function IdleView() {
  const { t, i18n } = useTranslation();
  const context = useAppStore((state) => state.context);
  const lastScan = useAppStore((state) => state.lastScan);
  const startScan = useAppStore((state) => state.startScan);
  const locale = i18n.language;
  const disks = summarizeVolumes(context?.volumes ?? []);
  const system = disks.system;
  const others = disks.others;

  return (
    <div className="flex min-h-[calc(100dvh-3.5rem)] flex-col justify-center pb-20 pt-10">
      <div className="mx-auto w-full max-w-[600px]">
        <h1 className="text-[24px] font-semibold tracking-[-0.02em]">{t("idle.title")}</h1>
        <p className="mt-1 text-[13px] text-muted">{t("idle.subtitle")}</p>

        <section className="mt-8 rounded-panel border border-border bg-surface p-6 shadow-card">
          <div className="flex items-center gap-2 text-[12.5px]">
            <HardDrive className="h-3.5 w-3.5 text-subtle" />
            <span className="font-medium">{t("idle.systemDisk")}</span>
            {system ? <span className="text-subtle">{system.mountPoint}</span> : null}
            {system ? (
              <span className="tabular ml-auto text-[11.5px] text-subtle">
                {formatPercent(system.usedRatio, locale)} {t("idle.used")}
              </span>
            ) : null}
          </div>

          {system ? (
            <>
              <div className="mt-3 flex flex-wrap items-baseline gap-x-2 gap-y-1">
                <span className="tabular text-[38px] font-semibold leading-none tracking-[-0.03em]">
                  {formatBytes(system.freeBytes, locale)}
                </span>
                <span className="text-[12.5px] text-muted">{t("idle.free")}</span>
                <span className="tabular ml-auto text-[11.5px] text-subtle">
                  {t("idle.total", { size: formatBytes(system.totalBytes, locale) })}
                </span>
              </div>
              <Progress
                className="mt-4"
                value={system.usedRatio * 100}
                tone="auto"
                size="sm"
                aria-label={t("idle.systemDisk")}
              />
            </>
          ) : (
            <p className="mt-4 text-[12.5px] text-subtle">{t("common.unknown")}</p>
          )}

          {others ? (
            <div className="mt-4 flex flex-wrap items-baseline gap-x-2 gap-y-1 border-t border-border pt-3 text-[11.5px] text-subtle">
              <span>{t("idle.otherDisks")}</span>
              <span className="tabular">
                {formatBytes(others.freeBytes, locale)} {t("idle.free")}
              </span>
              <span className="tabular ml-auto">
                {t("idle.total", { size: formatBytes(others.totalBytes, locale) })}
              </span>
            </div>
          ) : null}

          <div className="mt-4 flex flex-wrap items-center gap-x-2 gap-y-1 border-t border-border pt-3 text-[11.5px] text-subtle">
            {lastScan ? (
              <>
                <Clock className="h-3 w-3" />
                <span>{t("idle.lastScan", { time: formatDateTime(lastScan.scannedAt, locale) })}</span>
                <span aria-hidden="true">·</span>
                <span>{t("idle.lastFound", { size: formatBytes(lastScan.bytes, locale) })}</span>
              </>
            ) : (
              <span>{t("idle.neverScanned")}</span>
            )}
          </div>
        </section>

        <div className="mt-6 flex flex-wrap items-center gap-x-4 gap-y-2">
          <Button size="lg" onClick={() => void startScan()}>
            <Search className="h-4 w-4" />
            {lastScan ? t("idle.scanAgain") : t("idle.scanCta")}
          </Button>
          <span className="text-[11.5px] text-subtle">{t("idle.manualNote")}</span>
        </div>
      </div>
    </div>
  );
}

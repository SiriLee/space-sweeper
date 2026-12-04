import { LoaderCircle, SearchX, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes, formatDuration, formatNumber, formatPercent } from "../lib/format";
import { useAppStore } from "../store/app";
import { ConfirmDialog } from "../components/confirm-dialog";
import { Button } from "../components/ui/button";
import { Progress } from "../components/ui/progress";

function Metric({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-xl border border-border/80 bg-surface-subtle/60 px-3 py-2.5">
      <div className="text-[10px] uppercase tracking-[0.12em] text-subtle">{label}</div>
      <div className="tabular mt-1 text-[16px] font-semibold">{value}</div>
    </div>
  );
}

export function ScanningView() {
  const { t, i18n } = useTranslation();
  const progress = useAppStore((state) => state.progress);
  const cancelScan = useAppStore((state) => state.cancelScan);
  const cancelling = useAppStore((state) => state.cancelling);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const locale = i18n.language;

  const total = progress?.rulesTotal ?? 0;
  const done = progress?.rulesDone ?? 0;
  const ratio = total > 0 ? done / total : 0;
  const currentRule = progress?.currentRuleId
    ? t(`rules.${progress.currentRuleId}`, { defaultValue: progress.currentRuleId })
    : null;

  return (
    <div className="mx-auto flex max-w-[620px] flex-col items-center pb-10 pt-16 sm:pt-20">
      <div className="grid h-14 w-14 place-items-center rounded-[18px] bg-primary-soft text-primary">
        <LoaderCircle className="h-6 w-6 animate-spin [animation-duration:1.6s]" />
      </div>
      <h1 className="mt-4 text-[24px] font-semibold tracking-tight">{t("scan.title")}</h1>
      <p className="mt-1 text-[12.5px] text-muted">
        {progress ? t(`scan.phase.${progress.phase}`) : t("scan.phase.resolving")}
      </p>

      <div className="mt-8 w-full rounded-card border border-border bg-surface p-5 shadow-card sm:p-6">
        <div className="flex items-baseline justify-between gap-3 text-[12px]">
          <span className="font-medium text-muted">
            {t("scan.progress", { done: formatNumber(done, locale), total: formatNumber(total, locale) })}
          </span>
          <span className="tabular font-semibold">{formatPercent(ratio, locale)}</span>
        </div>
        <Progress className="mt-2.5" value={ratio * 100} aria-label={t("scan.title")} />

        <div className="mt-5 grid grid-cols-2 gap-3">
          <Metric
            label={t("scan.discovered")}
            value={formatBytes(progress?.bytesFound ?? 0, locale)}
          />
          <Metric
            label={t("scan.filesLabel")}
            value={formatNumber(progress?.filesFound ?? 0, locale)}
          />
        </div>

        <div className="mt-4 min-h-5 truncate text-[11.5px] text-subtle">
          {currentRule ? t("scan.current", { rule: currentRule }) : "\u00A0"}
        </div>
      </div>

      <div className="mt-5 flex items-center gap-4">
        <span className="tabular text-[11.5px] text-subtle">
          {t("scan.elapsed", { time: formatDuration(progress?.elapsedMs ?? 0, locale) })}
        </span>
        <Button
          variant="secondary"
          size="sm"
          onClick={() => setConfirmOpen(true)}
          disabled={cancelling}
        >
          <X className="h-3.5 w-3.5" />
          {cancelling ? t("scan.cancelling") : t("scan.cancel")}
        </Button>
      </div>

      <p className="mt-6 flex items-center gap-1.5 text-[11px] text-subtle">
        <SearchX className="h-3.5 w-3.5" />
        {t("idle.manualNote")}
      </p>

      <ConfirmDialog
        open={confirmOpen}
        onOpenChange={setConfirmOpen}
        title={t("scan.cancelConfirmTitle")}
        body={t("scan.cancelConfirmBody")}
        confirmLabel={t("scan.cancel")}
        cancelLabel={t("scan.keepScanning")}
        busy={cancelling}
        onConfirm={() => {
          void cancelScan();
          setConfirmOpen(false);
        }}
      />
    </div>
  );
}

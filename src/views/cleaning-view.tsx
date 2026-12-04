import { LoaderCircle, ShieldCheck, X } from "lucide-react";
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

export function CleaningView() {
  const { t, i18n } = useTranslation();
  const progress = useAppStore((state) => state.cleanProgress);
  const cancelClean = useAppStore((state) => state.cancelClean);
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
      <div className="grid h-14 w-14 place-items-center rounded-[18px] bg-emerald-soft text-emerald">
        <LoaderCircle className="h-6 w-6 animate-spin [animation-duration:1.6s]" />
      </div>
      <h1 className="mt-4 text-[24px] font-semibold tracking-tight">{t("cleaning.title")}</h1>
      <p className="mt-1 max-w-sm text-center text-[12.5px] text-muted">{t("cleaning.subtitle")}</p>

      <div className="mt-8 w-full rounded-card border border-border bg-surface p-5 shadow-card sm:p-6">
        <div className="flex items-baseline justify-between gap-3 text-[12px]">
          <span className="font-medium text-muted">
            {t("cleaning.progress", {
              done: formatNumber(done, locale),
              total: formatNumber(total, locale),
            })}
          </span>
          <span className="tabular font-semibold">{formatPercent(ratio, locale)}</span>
        </div>
        <Progress className="mt-2.5" value={ratio * 100} tone="emerald" aria-label={t("cleaning.title")} />

        <div className="mt-5 grid grid-cols-2 gap-3">
          <Metric
            label={t("cleaning.removedLabel")}
            value={formatNumber(progress?.removedFiles ?? 0, locale)}
          />
          <Metric
            label={t("cleaning.freedLabel")}
            value={formatBytes(progress?.freedBytes ?? 0, locale)}
          />
        </div>

        <div className="mt-4 min-h-5 truncate text-[11.5px] text-subtle">
          {currentRule ? t("cleaning.current", { rule: currentRule }) : "\u00A0"}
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
          {cancelling ? t("cleaning.cancelling") : t("cleaning.cancel")}
        </Button>
      </div>

      <p className="mt-6 flex items-center gap-1.5 text-[11px] text-subtle">
        <ShieldCheck className="h-3.5 w-3.5" />
        {t("clean.permanent")}
      </p>

      <ConfirmDialog
        open={confirmOpen}
        onOpenChange={setConfirmOpen}
        title={t("cleaning.cancelConfirmTitle")}
        body={t("cleaning.cancelConfirmBody")}
        confirmLabel={t("cleaning.cancel")}
        cancelLabel={t("cleaning.keep")}
        busy={cancelling}
        onConfirm={() => {
          void cancelClean();
          setConfirmOpen(false);
        }}
      />
    </div>
  );
}

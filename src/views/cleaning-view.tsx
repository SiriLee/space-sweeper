import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ConfirmDialog } from "../components/confirm-dialog";
import { ProgressView } from "../components/progress-view";
import { formatBytes, formatDuration, formatNumber, formatPercent } from "../lib/format";
import { useAppStore } from "../store/app";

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
    <>
      <ProgressView
        title={t("cleaning.title")}
        phaseLabel={t("cleaning.subtitle")}
        progressLabel={t("cleaning.progress", {
          done: formatNumber(done, locale),
          total: formatNumber(total, locale),
        })}
        percentLabel={formatPercent(ratio, locale)}
        value={ratio * 100}
        facts={[
          { label: t("cleaning.removedLabel"), value: formatNumber(progress?.removedFiles ?? 0, locale) },
          { label: t("cleaning.freedLabel"), value: formatBytes(progress?.freedBytes ?? 0, locale) },
        ]}
        current={currentRule}
        elapsed={t("scan.elapsed", { time: formatDuration(progress?.elapsedMs ?? 0, locale) })}
        cancelLabel={t("cleaning.cancel")}
        cancellingLabel={t("cleaning.cancelling")}
        cancelling={cancelling}
        onCancel={() => setConfirmOpen(true)}
      />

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
    </>
  );
}

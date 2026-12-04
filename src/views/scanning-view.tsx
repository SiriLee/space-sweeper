import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ConfirmDialog } from "../components/confirm-dialog";
import { ProgressView } from "../components/progress-view";
import { formatBytes, formatDuration, formatNumber, formatPercent } from "../lib/format";
import { useAppStore } from "../store/app";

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
    <>
      <ProgressView
        title={t("scan.title")}
        phaseLabel={progress ? t(`scan.phase.${progress.phase}`) : t("scan.phase.resolving")}
        progressLabel={t("scan.progress", {
          done: formatNumber(done, locale),
          total: formatNumber(total, locale),
        })}
        percentLabel={formatPercent(ratio, locale)}
        value={ratio * 100}
        facts={[
          { label: t("scan.discovered"), value: formatBytes(progress?.bytesFound ?? 0, locale) },
          { label: t("scan.filesLabel"), value: formatNumber(progress?.filesFound ?? 0, locale) },
        ]}
        current={currentRule}
        elapsed={t("scan.elapsed", { time: formatDuration(progress?.elapsedMs ?? 0, locale) })}
        cancelLabel={t("scan.cancel")}
        cancellingLabel={t("scan.cancelling")}
        cancelling={cancelling}
        onCancel={() => setConfirmOpen(true)}
      />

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
    </>
  );
}

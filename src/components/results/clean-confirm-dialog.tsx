import { AlertTriangle, LoaderCircle, ShieldAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { formatBytes, formatNumber } from "../../lib/format";
import { countLabel } from "../../lib/i18n-format";
import { selectionTotals } from "../../lib/selection";
import { useAppStore } from "../../store/app";
import { Button } from "../ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "../ui/dialog";

export function CleanConfirmDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t, i18n } = useTranslation();
  const report = useAppStore((state) => state.report);
  const selection = useAppStore((state) => state.selection);
  const startClean = useAppStore((state) => state.startClean);
  const startingClean = useAppStore((state) => state.startingClean);
  const locale = i18n.language;

  if (!report) return null;

  const totals = selectionTotals(report.rules, selection);
  const skippedRunning = report.rules.filter(
    (rule) => rule.ownerRunning && !selection.has(rule.ruleId),
  ).length;
  const skippedAdmin = report.rules.filter(
    (rule) =>
      rule.requiresAdmin &&
      !report.elevated &&
      !selection.has(rule.ruleId) &&
      (rule.bytes > 0 || rule.state === "unscanned"),
  ).length;
  const hasRecycle = report.rules.some(
    (rule) => selection.has(rule.ruleId) && rule.executor === "api_recycle",
  );
  const optInSelected = report.rules.filter(
    (rule) => selection.has(rule.ruleId) && rule.optIn,
  ).length;

  async function confirm() {
    await startClean();
    onOpenChange(false);
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="w-[min(92vw,480px)]">
        <DialogHeader>
          <DialogTitle>{t("clean.dialogTitle")}</DialogTitle>
          <DialogDescription>
            {t("clean.dialogBody", {
              files: countLabel(t, locale, "files", totals.files),
              size: formatBytes(totals.bytes, locale),
            })}
          </DialogDescription>
        </DialogHeader>

        <div className="grid grid-cols-3 gap-2 rounded-btn border border-border bg-surface-subtle p-3">
          <div>
            <div className="text-[10.5px] uppercase tracking-wide text-subtle">{t("clean.size")}</div>
            <div className="tabular mt-0.5 text-[14px] font-semibold text-emerald">
              {formatBytes(totals.bytes, locale)}
            </div>
          </div>
          <div>
            <div className="text-[10.5px] uppercase tracking-wide text-subtle">{t("clean.files")}</div>
            <div className="tabular mt-0.5 text-[14px] font-semibold">
              {formatNumber(totals.files, locale)}
            </div>
          </div>
          <div>
            <div className="text-[10.5px] uppercase tracking-wide text-subtle">{t("clean.rules")}</div>
            <div className="tabular mt-0.5 text-[14px] font-semibold">
              {formatNumber(totals.rules, locale)}
            </div>
          </div>
        </div>

        <ul className="mt-4 space-y-2 text-[12px] leading-5">
          <li className="flex gap-2 text-danger">
            <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
            <span>{t("clean.permanent")}</span>
          </li>
          {skippedRunning > 0 ? (
            <li className="flex gap-2 text-muted">
              <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>{t("clean.runningNote", { count: skippedRunning })}</span>
            </li>
          ) : null}
          {skippedAdmin > 0 ? (
            <li className="flex gap-2 text-muted">
              <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>{t("clean.adminNote", { count: skippedAdmin })}</span>
            </li>
          ) : null}
          {optInSelected > 0 ? (
            <li className="flex gap-2 text-amber">
              <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>{t("clean.optInNote", { count: optInSelected })}</span>
            </li>
          ) : null}
          {hasRecycle ? (
            <li className="flex gap-2 text-muted">
              <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>{t("clean.recycleNote")}</span>
            </li>
          ) : null}
        </ul>

        <DialogFooter>
          <Button variant="secondary" onClick={() => onOpenChange(false)} disabled={startingClean}>
            {t("clean.cancel")}
          </Button>
          <Button variant="success" onClick={() => void confirm()} disabled={startingClean}>
            {startingClean ? <LoaderCircle className="h-4 w-4 animate-spin" /> : null}
            {startingClean ? t("clean.confirming") : t("clean.confirm")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

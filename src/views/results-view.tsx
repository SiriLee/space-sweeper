import { Check, RefreshCw } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { CleanConfirmDialog } from "../components/results/clean-confirm-dialog";
import { PackRow } from "../components/results/pack-row";
import { Button } from "../components/ui/button";
import { formatBytes, formatDuration } from "../lib/format";
import { countLabel } from "../lib/i18n-format";
import { groupByPack, isRuleCleanable, selectionTotals } from "../lib/selection";
import { useAppStore } from "../store/app";

export function ResultsView() {
  const { t, i18n } = useTranslation();
  const report = useAppStore((state) => state.report);
  const selection = useAppStore((state) => state.selection);
  const expanded = useAppStore((state) => state.expanded);
  const startScan = useAppStore((state) => state.startScan);
  const selectAll = useAppStore((state) => state.selectAll);
  const clearSelection = useAppStore((state) => state.clearSelection);
  const toggleRule = useAppStore((state) => state.toggleRule);
  const togglePack = useAppStore((state) => state.togglePack);
  const setPackExpanded = useAppStore((state) => state.setPackExpanded);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const locale = i18n.language;

  const groups = useMemo(() => (report ? groupByPack(report.rules) : []), [report]);
  const totals = report?.totals;
  const selected = report
    ? selectionTotals(report.rules, selection)
    : { rules: 0, bytes: 0, files: 0 };

  if (!report || !totals) return null;

  const hasAnyContent = totals.bytes > 0;
  const selectedEverything =
    selected.rules > 0 &&
    groups.every((group) =>
      group.rules
        .filter((rule) => isRuleCleanable(rule, report.elevated))
        .every((rule) => selection.has(rule.ruleId)),
    );

  return (
    <div className="pb-10">
      <section className="flex flex-col gap-5 pb-7 pt-8 sm:flex-row sm:items-end sm:justify-between">
        <div className="min-w-0">
          <p className="text-[11.5px] text-subtle">{t("results.reclaimable")}</p>
          <div className="mt-1.5 flex flex-wrap items-baseline gap-x-2 gap-y-1">
            <span className="tabular text-[clamp(36px,6vw,46px)] font-semibold leading-none tracking-[-0.035em]">
              {formatBytes(selected.bytes, locale)}
            </span>
            <span className="tabular text-[12px] text-subtle">
              {t("results.ofTotal", { total: formatBytes(totals.bytes, locale) })}
            </span>
          </div>
          <p className="mt-2.5 text-[11.5px] text-subtle">
            {t("results.scanSummary", {
              rules: countLabel(t, locale, "rules", totals.hitRules),
              files: countLabel(t, locale, "files", totals.files),
            })}
            <span aria-hidden="true" className="mx-1.5">
              ·
            </span>
            {t("results.scanTime", { time: formatDuration(report.durationMs, locale) })}
          </p>
          {report.cancelled ? (
            <p className="mt-1.5 text-[11.5px] text-amber">{t("results.cancelledBody")}</p>
          ) : null}
        </div>

        <div className="flex shrink-0 items-center gap-2 sm:pb-0.5">
          <Button variant="ghost" size="md" onClick={() => void startScan()}>
            <RefreshCw className="h-3.5 w-3.5" />
            {t("results.rescan")}
          </Button>
          <Button
            size="lg"
            disabled={selected.rules === 0}
            onClick={() => setConfirmOpen(true)}
            title={selected.rules === 0 ? t("results.cleanDisabled") : undefined}
          >
            {t("results.clean")}
          </Button>
        </div>
      </section>

      {!hasAnyContent ? (
        <div className="mt-2 flex flex-col items-center rounded-panel border border-border bg-surface px-6 py-14 text-center">
          <div className="grid h-10 w-10 place-items-center rounded-full bg-primary-soft text-primary">
            <Check className="h-5 w-5" />
          </div>
          <h2 className="mt-3 text-[16px] font-semibold">{t("results.nothingFound")}</h2>
          <p className="mt-1 max-w-sm text-[12px] text-subtle">{t("results.nothingFoundHint")}</p>
        </div>
      ) : (
        <>
          <div className="mb-2.5 flex items-center justify-between gap-3 px-0.5">
            <span className="text-[11.5px] text-subtle">{t("results.breakdown")}</span>
            <button
              type="button"
              onClick={() => (selectedEverything ? clearSelection() : selectAll())}
              className="text-[11.5px] text-muted transition-colors hover:text-fg"
            >
              {selectedEverything ? t("results.clearSelection") : t("results.selectAll")}
            </button>
          </div>

          <div className="overflow-hidden rounded-panel border border-border bg-surface">
            {groups.map((group) => (
              <PackRow
                key={group.pack}
                group={group}
                selection={selection}
                elevated={report.elevated}
                expanded={expanded.has(group.pack)}
                onToggleExpanded={() => setPackExpanded(group.pack, !expanded.has(group.pack))}
                onTogglePack={() => togglePack(group.pack)}
                onToggleRule={toggleRule}
              />
            ))}
          </div>
        </>
      )}

      <CleanConfirmDialog open={confirmOpen} onOpenChange={setConfirmOpen} />
    </div>
  );
}

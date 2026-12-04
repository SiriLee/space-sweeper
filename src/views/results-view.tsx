import { AlertTriangle, Info, RefreshCw, ShieldAlert, Sparkles, TriangleAlert } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "../lib/utils";
import { formatBytes, formatDuration } from "../lib/format";
import { countLabel } from "../lib/i18n-format";
import {
  groupByPack,
  isRuleCleanable,
  ownerProcessNames,
  selectionTotals,
} from "../lib/selection";
import { useAppStore } from "../store/app";
import { ElevateButton } from "../components/elevate-button";
import { CleanConfirmDialog } from "../components/results/clean-confirm-dialog";
import { PackRow } from "../components/results/pack-row";
import { Button } from "../components/ui/button";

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
  const runningNames = report ? ownerProcessNames(report.rules) : [];
  const hasAdminIssue = report
    ? report.rules.some(
        (rule) => rule.requiresAdmin && !report.elevated && rule.state === "unscanned",
      )
    : false;

  if (!report || !totals) return null;

  const hasAnyContent = totals.bytes > 0;
  const selectedEverything =
    groups.every((group) => {
      const selectable = group.rules.filter((rule) => isRuleCleanable(rule, report.elevated));
      return selectable.every((rule) => selection.has(rule.ruleId));
    }) && selected.rules > 0;

  return (
    <div className="pb-8">
      <section className="flex flex-col gap-5 pb-6 pt-7 sm:flex-row sm:items-end sm:justify-between">
        <div className="min-w-0">
          <p className="text-[11px] font-semibold uppercase tracking-[0.18em] text-subtle">
            {t("results.reclaimable")}
          </p>
          <div className="mt-1.5 truncate text-[clamp(40px,7.2vw,52px)] font-semibold leading-none tracking-[-0.035em] text-primary tabular">
            {formatBytes(totals.bytes, locale)}
          </div>
          <p className="mt-3 text-[12.5px] text-muted">
            {t("results.selectedOfTotal", {
              selected: formatBytes(selected.bytes, locale),
              total: formatBytes(totals.bytes, locale),
            })}
            <span className="mx-2 text-border">·</span>
            {t("results.scanSummary", {
              rules: countLabel(t, locale, "rules", totals.hitRules),
              files: countLabel(t, locale, "files", totals.files),
            })}
            <span className="mx-2 text-border">·</span>
            {t("results.scanTime", { time: formatDuration(report.durationMs, locale) })}
          </p>
        </div>

        <div className="flex shrink-0 items-center gap-2 sm:pb-0.5">
          <Button variant="ghost" size="md" onClick={() => void startScan()}>
            <RefreshCw className="h-4 w-4" />
            {t("results.rescan")}
          </Button>
          <Button
            variant="success"
            size="lg"
            pill
            disabled={selected.rules === 0}
            onClick={() => setConfirmOpen(true)}
            title={selected.rules === 0 ? t("results.cleanDisabled") : undefined}
          >
            <Sparkles className="h-4 w-4" />
            {selected.bytes > 0
              ? t("results.cleanSelected", { size: formatBytes(selected.bytes, locale) })
              : t("results.clean")}
          </Button>
        </div>
      </section>

      {report.cancelled ? (
        <div className="mb-3 flex items-start gap-3 rounded-card border border-amber/20 bg-amber-soft px-4 py-3">
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber" />
          <div className="min-w-0 text-[12.5px]">
            <div className="font-semibold text-amber">{t("results.cancelledTitle")}</div>
            <p className="mt-0.5 text-muted">{t("results.cancelledBody")}</p>
          </div>
        </div>
      ) : null}

      {hasAdminIssue ? (
        <div className="mb-3 flex flex-col gap-3 rounded-card border border-amber/20 bg-amber-soft px-4 py-3 sm:flex-row sm:items-center">
          <ShieldAlert className="hidden h-5 w-5 shrink-0 text-amber sm:block" />
          <div className="min-w-0 flex-1 text-[12.5px]">
            <div className="font-semibold text-amber">{t("results.adminBannerTitle")}</div>
            <p className="mt-0.5 text-muted">{t("results.adminBannerBody")}</p>
          </div>
          <ElevateButton />
        </div>
      ) : null}

      {runningNames.length > 0 ? (
        <div className="mb-3 flex items-start gap-2.5 rounded-card border border-border bg-surface px-4 py-3 text-[12px] text-muted">
          <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-primary" />
          <span>{t("results.ownerHint", { name: runningNames.join(", ") })}</span>
        </div>
      ) : null}

      {report.warnings.length > 0 ? (
        <details className="mb-3 rounded-card border border-amber/20 bg-amber-soft px-4 py-3 text-[12px] text-muted">
          <summary className="flex cursor-pointer items-center gap-2 font-medium text-amber">
            <TriangleAlert className="h-4 w-4 shrink-0" />
            {t("results.warningsTitle", { count: report.warnings.length })}
          </summary>
          <ul className="mt-2 space-y-1.5 pl-6">
            {report.warnings.map((warning, index) => (
              <li key={`${warning.code}-${index}`}>
                {t(`ignored.warnings.${warning.code}`, {
                  defaultValue: t("ignored.warnings.unknown"),
                  count: warning.ruleIds.length,
                })}
                {warning.ruleIds.length > 0 ? (
                  <span className="ml-1 text-subtle">({warning.ruleIds.join(", ")})</span>
                ) : null}
              </li>
            ))}
          </ul>
        </details>
      ) : null}

      {!hasAnyContent ? (
        <div className="mb-4 rounded-card border border-border bg-surface px-6 py-8 text-center shadow-card">
          <div className="mx-auto grid h-12 w-12 place-items-center rounded-full bg-emerald-soft text-emerald">
            <Sparkles className="h-6 w-6" />
          </div>
          <h2 className="mt-3 text-[18px] font-semibold">{t("results.nothingFound")}</h2>
          <p className="mx-auto mt-1 max-w-md text-[12.5px] text-muted">
            {t("results.nothingFoundHint")}
          </p>
        </div>
      ) : null}

      <div className="mb-2 flex items-center justify-between gap-3 px-1">
        <span className="text-[11px] font-semibold uppercase tracking-[0.16em] text-subtle">
          {t("results.breakdown")}
        </span>
        <button
          type="button"
          onClick={() => (selectedEverything ? clearSelection() : selectAll())}
          className={cn(
            "text-[11.5px] font-medium text-primary transition-opacity hover:opacity-80",
            selectedEverything && "text-muted",
          )}
        >
          {selectedEverything ? t("results.clearSelection") : t("results.selectAll")}
        </button>
      </div>

      <div className="overflow-hidden rounded-card border border-border bg-surface shadow-card">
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

      <CleanConfirmDialog open={confirmOpen} onOpenChange={setConfirmOpen} />
    </div>
  );
}

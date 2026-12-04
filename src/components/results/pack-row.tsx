import { ChevronDown } from "lucide-react";
import { useTranslation } from "react-i18next";
import { countLabel } from "../../lib/i18n-format";
import { formatBytes } from "../../lib/format";
import { packSelection, type PackGroup } from "../../lib/selection";
import { cn } from "../../lib/utils";
import { PackIcon } from "../pack-icon";
import { Badge } from "../ui/badge";
import { Checkbox } from "../ui/checkbox";
import { RuleRow } from "./rule-row";

export function PackRow({
  group,
  selection,
  elevated,
  expanded,
  onToggleExpanded,
  onTogglePack,
  onToggleRule,
}: {
  group: PackGroup;
  selection: ReadonlySet<string>;
  elevated: boolean;
  expanded: boolean;
  onToggleExpanded: () => void;
  onTogglePack: () => void;
  onToggleRule: (ruleId: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const summary = packSelection(group.rules, selection, group.pack, elevated);
  const hasRunning = group.rules.some((rule) => rule.ownerRunning);
  const hasCancelled = group.rules.some((rule) => rule.error === "cancelled");
  const hasPartial = group.rules.some(
    (rule) => !rule.error && rule.denied > 0 && rule.state !== "unscanned",
  );
  const hasUnscanned = group.rules.some((rule) => !rule.error && rule.state === "unscanned");
  const hasOptIn = group.rules.some((rule) => rule.optIn && rule.bytes > 0);
  const checked: boolean | "indeterminate" =
    summary.state === "all" ? true : summary.state === "partial" ? "indeterminate" : false;

  // One status badge at most: pack rows summarize, rule rows explain.
  const badge = hasRunning
    ? { label: t("badges.running"), tone: "amber" as const }
    : hasCancelled
      ? { label: t("badges.cancelled"), tone: "neutral" as const }
      : hasUnscanned && group.bytes === 0
        ? { label: t("badges.unscanned"), tone: "neutral" as const }
        : hasOptIn
          ? { label: t("category.optIn"), tone: "amber" as const }
          : hasPartial
            ? { label: t("badges.partial"), tone: "neutral" as const }
            : null;

  return (
    <div className="border-b border-border last:border-b-0">
      <div className="flex min-h-[64px] items-center gap-3 px-4 py-3 transition-colors hover:bg-surface-subtle/40">
        <Checkbox
          checked={checked}
          disabled={summary.selectableCount === 0}
          onCheckedChange={() => onTogglePack()}
          aria-label={`${t(`packs.${group.pack}`)} — ${t("category.selectAll")}`}
          className="shrink-0"
        />

        <PackIcon pack={group.pack} />

        <button
          type="button"
          onClick={onToggleExpanded}
          className="flex min-w-0 flex-1 items-center gap-3 rounded-md text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/35"
          aria-expanded={expanded}
          aria-controls={`pack-panel-${group.pack}`}
        >
          <span className="min-w-0 flex-1">
            <span className="flex flex-wrap items-center gap-1.5">
              <span className="text-[13.5px] font-medium text-fg">
                {t(`packs.${group.pack}`)}
              </span>
              {badge ? <Badge tone={badge.tone}>{badge.label}</Badge> : null}
            </span>
            <span className="mt-0.5 block text-[11px] text-subtle">
              {group.rules.length === 0
                ? t("category.noRules")
                : `${countLabel(t, locale, "files", group.files)} · ${countLabel(
                    t,
                    locale,
                    "items",
                    group.rules.length,
                  )}`}
            </span>
          </span>

          <span className="shrink-0">
            {group.bytes > 0 ? (
              <span className="tabular text-[13px] font-medium">
                {formatBytes(group.bytes, locale)}
              </span>
            ) : (
              <span className="text-[11.5px] text-subtle">
                {hasPartial ? t("category.partialClean") : t("category.clean")}
              </span>
            )}
          </span>

          <ChevronDown
            className={cn(
              "h-3.5 w-3.5 shrink-0 text-subtle transition-transform duration-200",
              expanded ? "rotate-180" : "rotate-0",
            )}
          />
        </button>
      </div>

      {expanded ? (
        <div
          id={`pack-panel-${group.pack}`}
          className="border-t border-border bg-surface-subtle/50 px-4 pb-2 pt-1"
        >
          {group.domains.length === 0 ? (
            <p className="py-4 text-[12px] text-subtle">{t("category.noRules")}</p>
          ) : (
            group.domains.map((domain) => (
              <section key={domain.domain} className="pt-2.5">
                <h4 className="mb-0.5 px-1 text-[10.5px] font-medium uppercase tracking-[0.08em] text-subtle">
                  {t(`domains.${domain.domain}`, { defaultValue: domain.domain })}
                </h4>
                <ul>
                  {domain.rules.map((rule) => (
                    <RuleRow
                      key={rule.ruleId}
                      rule={rule}
                      selected={selection.has(rule.ruleId)}
                      elevated={elevated}
                      onToggle={() => onToggleRule(rule.ruleId)}
                    />
                  ))}
                </ul>
              </section>
            ))
          )}
        </div>
      ) : null}
    </div>
  );
}

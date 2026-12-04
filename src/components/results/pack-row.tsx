import { ChevronDown } from "lucide-react";
import { useTranslation } from "react-i18next";
import { formatBytes } from "../../lib/format";
import { countLabel } from "../../lib/i18n-format";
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
  const hasUnscanned = group.rules.some(
    (rule) => !rule.error && rule.state === "unscanned",
  );
  const hasOptIn = group.rules.some((rule) => rule.optIn && rule.bytes > 0);
  const checked: boolean | "indeterminate" =
    summary.state === "all"
      ? true
      : summary.state === "partial"
        ? "indeterminate"
        : false;

  return (
    <div className="border-b border-border last:border-b-0">
      <div className="flex min-h-[84px] items-center gap-3 px-4 py-4 sm:gap-4 sm:px-5">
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
          className="flex min-w-0 flex-1 items-center gap-3 text-left focus-visible:outline-none"
          aria-expanded={expanded}
          aria-controls={`pack-panel-${group.pack}`}
        >
          <span className="min-w-0 flex-1">
            <span className="flex flex-wrap items-center gap-1.5">
              <span className="text-[14.5px] font-semibold tracking-tight text-fg">
                {t(`packs.${group.pack}`)}
              </span>
              {hasRunning ? (
                <Badge tone="amber">{t("badges.running")}</Badge>
              ) : null}
              {hasCancelled ? (
                <Badge tone="neutral">{t("badges.cancelled")}</Badge>
              ) : null}
              {hasOptIn ? (
                <Badge tone="amber">{t("category.optIn")}</Badge>
              ) : null}
              {hasPartial ? (
                <Badge tone="neutral">{t("badges.partial")}</Badge>
              ) : null}
              {hasUnscanned && group.bytes === 0 ? (
                <Badge tone="red">{t("badges.unscanned")}</Badge>
              ) : null}
            </span>
            <span className="mt-1 block text-[11.5px] text-subtle">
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

          <span className="shrink-0 text-right">
            <span
              className={cn(
                "tabular block text-[14px] font-semibold",
                group.bytes > 0 ? "text-fg" : "text-subtle",
              )}
            >
              {group.bytes > 0
                ? formatBytes(group.bytes, locale)
                : hasPartial
                  ? t("category.partialClean")
                  : t("category.clean")}
            </span>
          </span>
        </button>

        <button
          type="button"
          onClick={onToggleExpanded}
          disabled={group.rules.length === 0}
          aria-expanded={expanded}
          aria-controls={`pack-panel-${group.pack}`}
          aria-label={expanded ? t("category.collapse") : t("category.expand")}
          className="grid h-8 w-8 shrink-0 place-items-center rounded-full text-subtle transition-colors hover:bg-surface-subtle hover:text-fg disabled:opacity-30"
        >
          <ChevronDown
            className={cn(
              "h-4 w-4 transition-transform duration-200",
              expanded ? "rotate-180" : "rotate-0",
            )}
          />
        </button>
      </div>

      {expanded ? (
        <div
          id={`pack-panel-${group.pack}`}
          className="border-t border-border/70 bg-surface-subtle/45 px-4 pb-2 pt-1 sm:px-5"
        >
          {group.domains.length === 0 ? (
            <p className="py-4 text-[12px] text-subtle">{t("category.noRules")}</p>
          ) : (
            group.domains.map((domain) => (
              <section key={domain.domain} className="pt-2.5">
                <h4 className="mb-1 text-[10.5px] font-semibold uppercase tracking-[0.14em] text-subtle">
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

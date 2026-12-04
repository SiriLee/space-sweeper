import { Info } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes, formatDateTime, formatNumber } from "../../lib/format";
import { countLabel } from "../../lib/i18n-format";
import { isRuleCleanable } from "../../lib/selection";
import { cn } from "../../lib/utils";
import type { RuleScan } from "../../types";
import { Badge, type BadgeProps } from "../ui/badge";
import { Checkbox } from "../ui/checkbox";
import { Tooltip, TooltipContent, TooltipTrigger } from "../ui/tooltip";

interface BadgeSpec {
  key: string;
  label: string;
  tone: NonNullable<BadgeProps["tone"]>;
}

function PathStateDot({ state }: { state: RuleScan["resolved"][number]["state"] }) {
  const color =
    state === "ok"
      ? "bg-primary"
      : state === "partial"
        ? "bg-amber"
        : state === "denied"
          ? "bg-danger"
          : "bg-subtle";
  return <span className={cn("mt-[6px] h-1 w-1 shrink-0 rounded-full", color)} />;
}

export function RuleRow({
  rule,
  selected,
  elevated,
  onToggle,
}: {
  rule: RuleScan;
  selected: boolean;
  elevated: boolean;
  onToggle: () => void;
}) {
  const { t, i18n } = useTranslation();
  const [detailsOpen, setDetailsOpen] = useState(false);
  const locale = i18n.language;
  const cleanable = isRuleCleanable(rule, elevated);
  const badges: BadgeSpec[] = [];

  const cancelled = rule.error === "cancelled";
  if (rule.ownerRunning) {
    badges.push({ key: "running", label: t("badges.running"), tone: "amber" });
  }
  if (rule.state === "hit" && rule.requiresAdmin && !elevated) {
    badges.push({ key: "admin", label: t("badges.admin"), tone: "amber" });
  }
  if (rule.denied > 0 && rule.state !== "unscanned" && !cancelled) {
    badges.push({ key: "partial", label: t("badges.partial"), tone: "neutral" });
  }
  if (rule.executor === "api_recycle") {
    badges.push({ key: "recycle", label: t("badges.recycle"), tone: "blue" });
  }
  if (rule.optIn) {
    badges.push({ key: "optIn", label: t("badges.optIn"), tone: "amber" });
  }

  const disabledReason = cancelled
    ? t("rule.cancelled")
    : rule.ownerRunning
      ? t("rule.ownerRunning", { name: rule.ownerRunning })
      : rule.state === "unscanned"
        ? t("rule.unscanned")
        : rule.requiresAdmin && !elevated
          ? t("rule.requiresAdmin")
          : rule.state === "absent"
            ? t("rule.absent")
            : rule.state === "empty" && rule.denied > 0
              ? t("rule.partialEmpty")
              : rule.state === "empty"
                ? t("rule.empty")
                : rule.state === "hit" && rule.bytes <= 0
                  ? t("rule.empty")
                  : null;

  const checkbox = (
    <Checkbox
      checked={selected}
      disabled={!cleanable}
      onCheckedChange={() => onToggle()}
      aria-label={t(`rules.${rule.ruleId}`, { defaultValue: rule.ruleId })}
      className="mt-[3px]"
    />
  );

  const stateLabel = cancelled
    ? t("state.cancelled")
    : rule.state === "empty" && rule.denied > 0
      ? t("state.emptyPartial")
      : rule.state === "empty"
        ? "—"
        : t(`state.${rule.state}`, { defaultValue: rule.state });

  const facts = [
    t("rule.age", { age: countLabel(t, locale, "days", rule.ageDays) }),
    countLabel(t, locale, "files", rule.files),
  ];
  if (rule.emptyDirs > 0) facts.push(countLabel(t, locale, "folders", rule.emptyDirs));
  if (rule.denied > 0) facts.push(t("rule.denied", { value: formatNumber(rule.denied, locale) }));
  if (rule.protectedSkipped > 0) {
    facts.push(t("rule.protected", { value: formatNumber(rule.protectedSkipped, locale) }));
  }
  if (rule.reparseSkipped > 0) {
    facts.push(t("rule.linksSkipped", { links: countLabel(t, locale, "links", rule.reparseSkipped) }));
  }

  return (
    <li className="border-b border-border/60 last:border-b-0">
      <div className="group/rule flex items-start gap-2.5 py-2 pr-1">
        {disabledReason ? (
          <Tooltip>
            <TooltipTrigger asChild>
              <span className="inline-flex shrink-0">{checkbox}</span>
            </TooltipTrigger>
            <TooltipContent>{disabledReason}</TooltipContent>
          </Tooltip>
        ) : (
          checkbox
        )}

        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-1.5">
            <span
              className={cn(
                "text-[12.5px] font-medium leading-5",
                cleanable ? "text-fg" : "text-muted",
              )}
            >
              {t(`rules.${rule.ruleId}`, { defaultValue: rule.ruleId })}
            </span>
            {badges.map((badge) => (
              <Badge key={badge.key} tone={badge.tone}>
                {badge.label}
              </Badge>
            ))}
          </div>
          {rule.state === "hit" && rule.files > 0 ? (
            <p className="mt-0.5 text-[11px] text-subtle">
              {countLabel(t, locale, "files", rule.files)}
              {rule.emptyDirs > 0
                ? ` · ${countLabel(t, locale, "folders", rule.emptyDirs)}`
                : ""}
            </p>
          ) : null}
        </div>

        <div className="shrink-0 pt-px text-right">
          {rule.state === "hit" && rule.bytes > 0 ? (
            <div className="tabular text-[12.5px] font-medium">{formatBytes(rule.bytes, locale)}</div>
          ) : (
            <div className="text-[11px] text-subtle">{stateLabel}</div>
          )}
        </div>

        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              onClick={() => setDetailsOpen((value) => !value)}
              aria-expanded={detailsOpen}
              aria-label={detailsOpen ? t("rule.hideDetails") : t("rule.details")}
              className={cn(
                "-mr-1 grid h-6 w-6 shrink-0 place-items-center rounded-md text-subtle transition-[opacity,background-color,color] hover:bg-surface hover:text-fg focus-visible:opacity-100 group-hover/rule:opacity-100",
                detailsOpen ? "opacity-100" : "opacity-0",
              )}
            >
              <Info
                className={cn(
                  "h-3.5 w-3.5 transition-colors duration-150",
                  detailsOpen ? "text-primary" : "",
                )}
              />
            </button>
          </TooltipTrigger>
          <TooltipContent>{detailsOpen ? t("rule.hideDetails") : t("rule.details")}</TooltipContent>
        </Tooltip>
      </div>

      {detailsOpen ? (
        <div className="mb-2 ml-6 rounded-lg border border-border/70 bg-surface px-3 py-2.5">
          {rule.optIn ? (
            <p className="mb-1.5 flex items-start gap-1.5 text-[11px] leading-5 text-amber">
              <Info className="mt-0.5 h-3 w-3 shrink-0" />
              {t("rule.optIn")}
            </p>
          ) : null}
          <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5 text-[11px] text-subtle">
            {facts.map((fact, index) => (
              <span key={`${index}-${fact}`}>{fact}</span>
            ))}
            {rule.newestWrite ? (
              <span>
                {t("rule.newestWrite", {
                  time: formatDateTime(rule.newestWrite, locale),
                })}
              </span>
            ) : null}
          </div>

          {rule.resolved.length > 0 ? (
            <div className="mt-2 border-t border-border/70 pt-2">
              <ul className="space-y-0.5">
                {rule.resolved.slice(0, 5).map((path) => (
                  <li key={`${path.pattern}|${path.path}`} className="flex items-start gap-1.5">
                    <PathStateDot state={path.state} />
                    <code
                      className="min-w-0 truncate font-mono text-[10.5px] text-muted"
                      title={`${path.pattern} → ${path.path}`}
                    >
                      {path.path}
                    </code>
                  </li>
                ))}
              </ul>
              {rule.resolved.length > 5 ? (
                <p className="mt-1 text-[10.5px] text-subtle">
                  {t("rule.pathsMore", { count: rule.resolved.length - 5 })}
                </p>
              ) : null}
            </div>
          ) : null}
        </div>
      ) : null}
    </li>
  );
}

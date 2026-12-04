import { Check, ShieldAlert, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { formatNumber } from "../lib/format";
import { ownerProcessNames } from "../lib/selection";
import { summarizeSkips } from "../lib/skips";
import { useAppStore } from "../store/app";
import { ElevateButton } from "./elevate-button";
import { Sheet } from "./ui/sheet";

function Section({
  icon,
  title,
  children,
}: {
  icon: ReactNode;
  title: string;
  children: ReactNode;
}) {
  return (
    <section>
      <h3 className="mb-1.5 flex items-center gap-1.5 text-[11px] font-medium text-subtle">
        {icon}
        {title}
      </h3>
      {children}
    </section>
  );
}

/**
 * One quiet drawer for everything that did not fit into the main result:
 * permission limits, running apps, scan warnings and skip counts. Keeping it at
 * the footer edge removes the stack of warning banners from the content area.
 */
export function ScanDetailsSheet({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t, i18n } = useTranslation();
  const report = useAppStore((state) => state.report);
  const locale = i18n.language;
  const summary = report ? summarizeSkips(report) : { rows: [], total: 0 };
  const runningNames = report ? ownerProcessNames(report.rules) : [];
  const hasAdminIssue = report
    ? report.rules.some(
        (rule) => rule.requiresAdmin && !report.elevated && rule.state === "unscanned",
      )
    : false;
  const hasAnyDetail =
    (report?.warnings.length ?? 0) > 0 ||
    summary.rows.length > 0 ||
    runningNames.length > 0 ||
    hasAdminIssue;

  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      title={t("footer.details")}
      description={t("ignored.subtitle")}
    >
      {!report || !hasAnyDetail ? (
        <div className="flex flex-col items-center justify-center gap-3 py-20 text-center">
          <span className="grid h-10 w-10 place-items-center rounded-full bg-primary-soft text-primary">
            <Check className="h-5 w-5" />
          </span>
          <p className="text-[12.5px] text-muted">{t("ignored.empty")}</p>
        </div>
      ) : (
        <div className="space-y-6">
          {hasAdminIssue ? (
            <Section
              icon={<ShieldAlert className="h-3.5 w-3.5" />}
              title={t("ignored.permission")}
            >
              <p className="text-[12px] leading-5 text-muted">{t("results.adminBannerBody")}</p>
              <ElevateButton variant="secondary" size="sm" label={t("results.adminBannerAction")} />
            </Section>
          ) : null}

          {runningNames.length > 0 ? (
            <Section icon={<TriangleAlert className="h-3.5 w-3.5" />} title={t("ignored.runningTitle")}>
              <p className="text-[12px] leading-5 text-muted">
                {t("results.ownerHint", { name: runningNames.join(", ") })}
              </p>
            </Section>
          ) : null}

          {report.warnings.length > 0 ? (
            <Section
              icon={<TriangleAlert className="h-3.5 w-3.5" />}
              title={t("ignored.warningsTitle")}
            >
              <ul className="space-y-2">
                {report.warnings.map((warning, index) => (
                  <li
                    key={`${warning.code}-${index}`}
                    className="text-[12px] leading-5 text-muted"
                  >
                    {t(`ignored.warnings.${warning.code}`, {
                      defaultValue: t("ignored.warnings.unknown"),
                      count: warning.ruleIds.length,
                    })}
                    {warning.ruleIds.length > 0 ? (
                      <span className="ml-1 text-[10.5px] text-subtle">
                        {warning.ruleIds.join(", ")}
                      </span>
                    ) : null}
                  </li>
                ))}
              </ul>
            </Section>
          ) : null}

          {summary.rows.length > 0 ? (
            <Section icon={<ShieldAlert className="h-3.5 w-3.5" />} title={t("ignored.skipped")}>
              <ul className="divide-y divide-border">
                {summary.rows.map((row) => (
                  <li key={row.key} className="flex items-center justify-between gap-4 py-2.5">
                    <span className="text-[12px] text-muted">{t(row.labelKey)}</span>
                    <span className="tabular text-[12px] font-medium">
                      {formatNumber(row.count, locale)}
                    </span>
                  </li>
                ))}
              </ul>
            </Section>
          ) : null}
        </div>
      )}
    </Sheet>
  );
}

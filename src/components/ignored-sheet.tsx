import { ShieldCheck, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { summarizeSkips } from "../lib/skips";
import { formatNumber } from "../lib/format";
import { useAppStore } from "../store/app";
import { Sheet } from "./ui/sheet";

export function IgnoredSheet({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t, i18n } = useTranslation();
  const report = useAppStore((state) => state.report);
  const summary = report ? summarizeSkips(report) : { rows: [], total: 0 };
  const locale = i18n.language;

  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      title={t("ignored.title")}
      description={t("ignored.subtitle")}
    >
      {report && report.warnings.length > 0 ? (
        <section className="mt-5 rounded-btn border border-amber/20 bg-amber-soft p-3.5">
          <h3 className="mb-2 flex items-center gap-1.5 text-[12px] font-semibold text-amber">
            <TriangleAlert className="h-3.5 w-3.5" />
            {t("ignored.warningsTitle")}
          </h3>
          <ul className="space-y-1.5 text-[11.5px] text-muted">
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
        </section>
      ) : null}

      {summary.rows.length === 0 ? (
        <div className="flex flex-col items-center justify-center gap-3 py-16 text-center">
          <span className="grid h-12 w-12 place-items-center rounded-full bg-emerald-soft text-emerald">
            <ShieldCheck className="h-6 w-6" />
          </span>
          <p className="text-[13px] text-muted">{t("ignored.empty")}</p>
        </div>
      ) : (
        <ul className="divide-y divide-border">
          {summary.rows.map((row) => (
            <li key={row.key} className="flex items-center justify-between gap-4 py-3.5">
              <span className="text-[13px] text-muted">{t(row.labelKey)}</span>
              <span className="tabular text-[13px] font-semibold">
                {formatNumber(row.count, locale)}
              </span>
            </li>
          ))}
        </ul>
      )}
    </Sheet>
  );
}

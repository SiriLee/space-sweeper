import { LoaderCircle, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "./ui/button";
import { Progress } from "./ui/progress";

export interface ProgressFact {
  label: string;
  value: string;
}

/**
 * Shared progress layout for scanning and cleaning. Both flows show the same
 * facts (rule progress, discovered/freed numbers, current rule, elapsed time),
 * so the visual hierarchy lives here instead of being duplicated per phase.
 */
export function ProgressView({
  title,
  phaseLabel,
  progressLabel,
  percentLabel,
  value,
  facts,
  current,
  elapsed,
  cancelLabel,
  cancellingLabel,
  cancelling,
  onCancel,
}: {
  title: string;
  phaseLabel: string;
  progressLabel: string;
  percentLabel: string;
  value: number;
  facts: ProgressFact[];
  current?: string | null;
  elapsed: string;
  cancelLabel: string;
  cancellingLabel: string;
  cancelling: boolean;
  onCancel: () => void;
}) {
  const { t } = useTranslation();

  return (
    <div className="mx-auto w-full max-w-[520px] pb-16 pt-20">
      <div className="flex items-center gap-2.5">
        <LoaderCircle className="h-4 w-4 animate-spin text-primary [animation-duration:1.4s]" />
        <h1 className="text-[20px] font-semibold tracking-[-0.01em]">{title}</h1>
      </div>
      <p className="mt-1 pl-[26px] text-[12px] text-muted">{phaseLabel}</p>

      <div className="mt-9">
        <div className="flex items-baseline justify-between gap-4 text-[11.5px]">
          <span className="text-muted">{progressLabel}</span>
          <span className="tabular font-medium">{percentLabel}</span>
        </div>
        <Progress className="mt-2" value={value} aria-label={title} />
      </div>

      <div className="mt-5 flex flex-wrap items-center gap-x-2 gap-y-1 text-[12px] text-subtle">
        {facts.map((fact, index) => (
          <span key={fact.label} className="inline-flex items-baseline gap-1.5">
            {index > 0 ? <span aria-hidden="true">·</span> : null}
            <span>{fact.label}</span>
            <span className="tabular font-medium text-fg">{fact.value}</span>
          </span>
        ))}
      </div>

      <div className="mt-2 min-h-[18px] truncate text-[11.5px] text-subtle" title={current ?? undefined}>
        {current ? t("scan.current", { rule: current }) : "\u00A0"}
      </div>

      <div className="mt-8 flex flex-wrap items-center gap-x-4 gap-y-2">
        <span className="tabular text-[11.5px] text-subtle">{elapsed}</span>
        <Button variant="secondary" size="sm" onClick={onCancel} disabled={cancelling}>
          <X className="h-3.5 w-3.5" />
          {cancelling ? cancellingLabel : cancelLabel}
        </Button>
      </div>
    </div>
  );
}

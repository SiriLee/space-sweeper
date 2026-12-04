import { ArrowDownToLine, LoaderCircle, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { updatePercent } from "../lib/update";
import { cn } from "../lib/utils";
import { useAppStore } from "../store/app";
import { Button } from "./ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "./ui/tooltip";

/**
 * Quiet update entry point in the header. It only appears when there is a
 * release to act on, and it replaces the old full-width banner so the main
 * content never moves when a background check finds an update.
 */
export function UpdateIndicator() {
  const { t } = useTranslation();
  const status = useAppStore((state) => state.updateStatus);
  const info = useAppStore((state) => state.updateInfo);
  const progress = useAppStore((state) => state.updateProgress);
  const updateError = useAppStore((state) => state.updateError);
  const phase = useAppStore((state) => state.phase);
  const installed = useAppStore((state) => state.context?.installed ?? true);
  const promptUpdate = useAppStore((state) => state.promptUpdate);

  if (!info) return null;
  if (!installed) return null;
  if (
    status !== "available" &&
    status !== "downloading" &&
    status !== "installing" &&
    status !== "failed"
  ) {
    return null;
  }

  const percent = updatePercent(progress);
  const phaseBusy = phase === "scanning" || phase === "cleaning";
  const disabled = phaseBusy;

  let label: string;
  let tooltip: string;
  if (status === "downloading") {
    label = percent === null ? t("update.downloadingShort") : t("update.percentShort", { percent });
    tooltip = percent === null ? t("update.downloading") : t("update.percent", { percent });
  } else if (status === "installing") {
    label = t("update.installingShort");
    tooltip = t("update.installing");
  } else if (status === "failed") {
    label = t("update.failedShort");
    tooltip = updateError?.detail ?? updateError?.message ?? t("update.installFailed");
  } else {
    label = t("update.action");
    tooltip = t("update.available", { version: info.version });
  }

  if (disabled) tooltip = t("update.busyHint");

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          variant="ghost"
          size="sm"
          onClick={promptUpdate}
          disabled={disabled}
          aria-label={tooltip}
          className={cn(
            "gap-1.5 px-2.5 text-[11.5px] font-medium",
            status === "failed"
              ? "text-amber hover:bg-amber-soft"
              : "text-primary hover:bg-primary-soft",
          )}
        >
          {status === "downloading" || status === "installing" ? (
            <LoaderCircle className="h-3.5 w-3.5 animate-spin" />
          ) : status === "failed" ? (
            <TriangleAlert className="h-3.5 w-3.5" />
          ) : (
            <ArrowDownToLine className="h-3.5 w-3.5" />
          )}
          <span className="tabular min-w-[2.25rem] text-left">{label}</span>
        </Button>
      </TooltipTrigger>
      <TooltipContent>{tooltip}</TooltipContent>
    </Tooltip>
  );
}

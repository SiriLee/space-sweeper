import { Download, LoaderCircle, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "../store/app";
import { Button } from "./ui/button";
import { Progress } from "./ui/progress";

/**
 * Persistent, dismissible strip shown under the header when a release is
 * announced. It never appears for a silent startup check that failed, and it
 * is the only place that advertises an update while the user is not in the
 * settings sheet.
 */
export function UpdateBanner() {
  const { t } = useTranslation();
  const info = useAppStore((state) => state.updateInfo);
  const status = useAppStore((state) => state.updateStatus);
  const progress = useAppStore((state) => state.updateProgress);
  const phase = useAppStore((state) => state.phase);
  const dismissed = useAppStore((state) => state.updateBannerDismissed);
  const promptUpdate = useAppStore((state) => state.promptUpdate);
  const dismissBanner = useAppStore((state) => state.dismissUpdateBanner);

  if (!info || dismissed) return null;
  if (status !== "available" && status !== "downloading" && status !== "installing" && status !== "failed") {
    return null;
  }

  const busy = phase === "scanning" || phase === "cleaning";
  const percent =
    progress?.total && progress.total > 0
      ? Math.min(100, Math.round((progress.downloaded / progress.total) * 100))
      : null;

  let label: string;
  switch (status) {
    case "downloading":
      label = percent === null ? t("update.downloading") : t("update.percent", { percent });
      break;
    case "installing":
      label = t("update.installing");
      break;
    case "failed":
      label = t("update.installFailed");
      break;
    default:
      label = t("update.available", { version: info.version });
  }

  return (
    <div className="shrink-0 border-b border-border bg-surface-subtle/70">
      <div className="mx-auto flex w-full max-w-[960px] flex-wrap items-center gap-x-3 gap-y-1.5 px-6 py-2">
        <span className="inline-flex items-center gap-1.5 text-[12px] font-medium">
          {status === "downloading" || status === "installing" ? (
            <LoaderCircle className="h-3.5 w-3.5 animate-spin text-primary" />
          ) : status === "failed" ? (
            <TriangleAlert className="h-3.5 w-3.5 text-amber" />
          ) : (
            <Download className="h-3.5 w-3.5 text-primary" />
          )}
          {label}
        </span>

        {status === "downloading" && percent !== null ? (
          <Progress value={percent} size="sm" className="w-40" />
        ) : null}

        <span className="ml-auto flex items-center gap-1.5">
          {busy ? (
            <span className="text-[11px] text-subtle">{t("update.busyHint")}</span>
          ) : status === "available" || status === "failed" ? (
            <Button size="sm" variant="secondary" onClick={promptUpdate}>
              {status === "failed" ? t("common.retry") : t("update.install")}
            </Button>
          ) : null}
          {status === "available" ? (
            <Button size="sm" variant="ghost" onClick={dismissBanner}>
              {t("update.later")}
            </Button>
          ) : null}
        </span>
      </div>
    </div>
  );
}

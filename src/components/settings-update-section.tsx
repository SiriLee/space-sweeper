import { LoaderCircle, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { updatePercent } from "../lib/update";
import { useAppStore } from "../store/app";
import { Button } from "./ui/button";
import { Progress } from "./ui/progress";
import { SettingsSection } from "./settings-section";

/**
 * Update controls live in a fixed-height row: the status text and the action
 * slot keep the same footprint for every state, so checking or downloading
 * never moves the surrounding settings.
 */
export function SettingsUpdateSection({ onBeforeInstall }: { onBeforeInstall?: () => void }) {
  const { t } = useTranslation();
  const status = useAppStore((state) => state.updateStatus);
  const info = useAppStore((state) => state.updateInfo);
  const progress = useAppStore((state) => state.updateProgress);
  const error = useAppStore((state) => state.updateError);
  const phase = useAppStore((state) => state.phase);
  const checkUpdate = useAppStore((state) => state.checkUpdate);
  const promptUpdate = useAppStore((state) => state.promptUpdate);
  const installed = useAppStore((state) => state.context?.installed ?? true);

  // A copy outside the registered installation cannot self-update: the
  // installer would target the default directory and leave a second install.
  if (!installed) {
    return (
      <SettingsSection icon={<RefreshCw className="h-3.5 w-3.5" />} title={t("settings.updates")}>
        <p className="text-[12px] leading-5 text-muted">{t("update.notInstalled")}</p>
      </SettingsSection>
    );
  }

  const percent = updatePercent(progress);
  const phaseBusy = phase === "scanning" || phase === "cleaning";
  const inProgress = status === "downloading" || status === "installing";
  const checking = status === "checking";
  const canInstall = status === "available" || (status === "failed" && info !== null);
  const errorDetail = status === "failed" ? (error?.detail ?? error?.message ?? null) : null;

  let label: string;
  switch (status) {
    case "checking":
      label = t("update.checking");
      break;
    case "up-to-date":
      label = t("update.upToDate");
      break;
    case "available":
      label = t("update.available", { version: info?.version ?? "" });
      break;
    case "downloading":
      label = percent === null ? t("update.downloading") : t("update.percent", { percent });
      break;
    case "installing":
      label = t("update.installingShort");
      break;
    case "failed":
      label = info ? t("update.installFailed") : t("update.checkFailed");
      break;
    default:
      label = t("update.notChecked");
  }

  return (
    <SettingsSection icon={<RefreshCw className="h-3.5 w-3.5" />} title={t("settings.updates")}>
      <div className="flex min-h-8 items-center justify-between gap-3">
        <div className="min-w-0 flex-1">
          <div className="truncate text-[12.5px] font-medium text-fg" title={errorDetail ?? undefined}>
            {label}
          </div>
        </div>

        <div className="grid h-8 min-w-8 shrink-0 place-items-center">
          {checking || inProgress ? (
            <LoaderCircle className="h-4 w-4 animate-spin text-subtle" />
          ) : canInstall ? (
            <Button
              size="sm"
              onClick={() => {
                onBeforeInstall?.();
                promptUpdate();
              }}
              disabled={phaseBusy}
              title={phaseBusy ? t("update.busyHint") : undefined}
            >
              {t("update.install")}
            </Button>
          ) : (
            <Button
              variant="secondary"
              size="sm"
              onClick={() => void checkUpdate()}
              disabled={checking}
            >
              {status === "failed" ? t("common.retry") : t("update.checkNow")}
            </Button>
          )}
        </div>
      </div>

      <div className="mt-1.5 h-1">
        {inProgress ? (
          <Progress
            size="sm"
            value={status === "installing" ? 100 : (percent ?? 0)}
            aria-label={label}
          />
        ) : null}
      </div>
    </SettingsSection>
  );
}

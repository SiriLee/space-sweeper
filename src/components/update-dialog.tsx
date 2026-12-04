import { useTranslation } from "react-i18next";
import { updatePercent } from "../lib/update";
import { useAppStore } from "../store/app";
import { Button } from "./ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./ui/dialog";
import { Progress } from "./ui/progress";

/**
 * Confirmation for installing an update. Installing closes the app on Windows,
 * so the user must opt in explicitly rather than having it happen from a
 * background check.
 */
export function UpdateDialog() {
  const { t } = useTranslation();
  const open = useAppStore((state) => state.updatePromptOpen);
  const info = useAppStore((state) => state.updateInfo);
  const status = useAppStore((state) => state.updateStatus);
  const progress = useAppStore((state) => state.updateProgress);
  const phase = useAppStore((state) => state.phase);
  const closePrompt = useAppStore((state) => state.closeUpdatePrompt);
  const installUpdate = useAppStore((state) => state.installUpdate);

  if (!info) return null;

  const busy = status === "downloading" || status === "installing";
  const phaseBusy = phase === "scanning" || phase === "cleaning";
  const percent = updatePercent(progress);

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) closePrompt();
      }}
    >
      <DialogContent className="w-[min(92vw,520px)]">
        <DialogHeader>
          <DialogTitle>
            {t("update.confirmTitle", { version: info.version })}
          </DialogTitle>
          <DialogDescription>{t("update.confirmBody")}</DialogDescription>
        </DialogHeader>

        {busy ? (
          <div className="rounded-btn border border-border bg-surface-subtle p-3">
            <div className="flex items-baseline justify-between gap-3 text-[11.5px]">
              <span className="text-muted">
                {status === "installing" ? t("update.installing") : t("update.downloading")}
              </span>
              <span className="tabular font-medium">{percent === null ? "—" : `${percent}%`}</span>
            </div>
            <Progress
              className="mt-2"
              value={status === "installing" ? 100 : (percent ?? 0)}
              aria-label={
                status === "installing" ? t("update.installingShort") : t("update.downloadingShort")
              }
            />
          </div>
        ) : info.notes ? (
          <div className="space-y-1.5">
            <div className="text-[11px] font-medium text-subtle">
              {t("update.notesLabel")}
            </div>
            <div className="max-h-44 overflow-y-auto whitespace-pre-wrap rounded-md border border-border bg-surface-subtle p-3 text-[11.5px] leading-5 text-muted">
              {info.notes}
            </div>
          </div>
        ) : null}

        <DialogFooter>
          <Button variant="ghost" onClick={closePrompt} disabled={busy}>
            {t("common.cancel")}
          </Button>
          <Button
            onClick={() => void installUpdate()}
            disabled={busy || phaseBusy}
            title={phaseBusy ? t("update.busyHint") : undefined}
          >
            {busy
              ? status === "installing"
                ? t("update.installingShort")
                : t("update.downloadingShort")
              : t("update.install")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

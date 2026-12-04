import { useTranslation } from "react-i18next";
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
  const closePrompt = useAppStore((state) => state.closeUpdatePrompt);
  const installUpdate = useAppStore((state) => state.installUpdate);

  if (!info) return null;

  const busy = status === "downloading" || status === "installing";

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

        {info.notes ? (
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
          <Button onClick={() => void installUpdate()} disabled={busy}>
            {t("update.install")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

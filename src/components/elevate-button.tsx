import { ShieldAlert } from "lucide-react";
import type { TFunction } from "i18next";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { backend, toAppError } from "../lib/backend";
import { Button, type ButtonProps } from "./ui/button";

function errorMessage(t: TFunction, error: unknown): string {
  const appError = toAppError(error);
  return t(`errors.${appError.code}`, {
    defaultValue: t("errors.unknown"),
    detail: appError.detail ?? "",
  });
}

export function ElevateButton({
  label,
  variant = "secondary",
  size = "sm",
}: {
  label?: string;
  variant?: ButtonProps["variant"];
  size?: ButtonProps["size"];
}) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);

  async function elevate() {
    if (busy) return;
    setBusy(true);
    try {
      await backend.relaunchElevated();
    } catch (error) {
      toast.error(t("toast.elevateFailed", { message: errorMessage(t, error) }));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Button variant={variant} size={size} onClick={() => void elevate()} disabled={busy}>
      <ShieldAlert className="h-3.5 w-3.5" />
      {label ?? t("results.adminBannerAction")}
    </Button>
  );
}

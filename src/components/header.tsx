import { Languages, Settings, ShieldAlert, ShieldCheck } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { toast } from "sonner";
import { backend, toAppError } from "../lib/backend";
import { resolveLanguage } from "../locales";
import { useAppStore } from "../store/app";
import { BrandMark } from "./brand-mark";
import { Button } from "./ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "./ui/tooltip";

function errorMessage(t: TFunction, error: unknown): string {
  const appError = toAppError(error);
  return t(`errors.${appError.code}`, {
    defaultValue: t("errors.unknown"),
    detail: appError.detail ?? "",
  });
}

export function Header({ onOpenSettings }: { onOpenSettings: () => void }) {
  const { t } = useTranslation();
  const context = useAppStore((state) => state.context);
  const settings = useAppStore((state) => state.settings);
  const updateSettings = useAppStore((state) => state.updateSettings);
  const [elevating, setElevating] = useState(false);
  const elevated = context?.elevated ?? false;
  const language = resolveLanguage(settings.language);

  async function requestElevation() {
    if (elevated || elevating) return;
    setElevating(true);
    try {
      await backend.relaunchElevated();
    } catch (error) {
      const message = errorMessage(t, error);
      toast.error(t("toast.elevateFailed", { message }));
    } finally {
      setElevating(false);
    }
  }

  async function toggleLanguage() {
    const next = language === "zh-CN" ? "en-US" : "zh-CN";
    await updateSettings({ language: next });
  }

  return (
    <header className="relative z-20 shrink-0">
      <div className="mx-auto flex h-14 w-full max-w-[960px] items-center gap-2.5 px-6">
        <BrandMark size={26} decorative />
        <span className="text-[13.5px] font-semibold tracking-[-0.01em]">
          {t("header.appName")}
        </span>

        <div className="ml-auto flex items-center gap-0.5">
          <Tooltip>
            <TooltipTrigger asChild>
              {elevated ? (
                <span className="inline-flex items-center gap-1.5 px-2.5 text-[11.5px] text-subtle">
                  <ShieldCheck className="h-3.5 w-3.5 text-primary" />
                  {t("header.admin")}
                </span>
              ) : (
                <button
                  type="button"
                  onClick={requestElevation}
                  disabled={elevating}
                  className="inline-flex h-8 items-center gap-1.5 rounded-btn px-2.5 text-[11.5px] text-muted transition-colors hover:bg-surface-subtle hover:text-fg disabled:opacity-60"
                >
                  <ShieldAlert className="h-3.5 w-3.5" />
                  {t("header.standard")}
                </button>
              )}
            </TooltipTrigger>
            <TooltipContent>
              {elevated ? t("header.admin") : t("header.elevate")}
            </TooltipContent>
          </Tooltip>

          <span aria-hidden="true" className="mx-1 h-4 w-px bg-border" />

          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="sm"
                className="gap-1.5 px-2.5"
                onClick={toggleLanguage}
                aria-label={t("header.language")}
              >
                <Languages className="h-4 w-4" />
                <span className="text-[11.5px] font-medium">
                  {language === "zh-CN" ? "中" : "EN"}
                </span>
              </Button>
            </TooltipTrigger>
            <TooltipContent>{t("header.language")}</TooltipContent>
          </Tooltip>

          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                onClick={onOpenSettings}
                aria-label={t("header.settings")}
              >
                <Settings className="h-4 w-4" />
              </Button>
            </TooltipTrigger>
            <TooltipContent>{t("header.settings")}</TooltipContent>
          </Tooltip>
        </div>
      </div>
    </header>
  );
}

import { Languages, Settings, ShieldAlert, ShieldCheck, Sparkles } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { toast } from "sonner";
import { backend, toAppError } from "../lib/backend";
import { resolveLanguage } from "../locales";
import { useAppStore } from "../store/app";
import { Badge } from "./ui/badge";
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
      <div className="mx-auto flex h-16 w-full max-w-[1040px] items-center gap-3 px-5 sm:px-8">
        <div className="flex min-w-0 items-center gap-3">
          <div className="grid h-9 w-9 shrink-0 place-items-center rounded-[12px] bg-[linear-gradient(135deg,#0b6bcb_0%,#38bdf8_100%)] text-white shadow-[0_8px_18px_-10px_rgba(11,107,203,0.9)]">
            <Sparkles className="h-[18px] w-[18px]" strokeWidth={2} />
          </div>
          <div className="min-w-0">
            <div className="truncate text-[14px] font-semibold tracking-tight">
              {t("header.appName")}
            </div>
            <div className="hidden truncate text-[11px] text-subtle sm:block">
              {t("app.tagline")}
            </div>
          </div>
        </div>

        <div className="ml-auto flex items-center gap-1.5">
          <Tooltip>
            <TooltipTrigger asChild>
              {elevated ? (
                <span className="inline-flex">
                  <Badge tone="green" className="gap-1.5 px-2.5 py-1">
                    <ShieldCheck className="h-3.5 w-3.5" />
                    {t("header.admin")}
                  </Badge>
                </span>
              ) : (
                <button
                  type="button"
                  onClick={requestElevation}
                  disabled={elevating}
                  className="inline-flex items-center gap-1.5 rounded-badge border border-amber/20 bg-amber-soft px-2.5 py-1 text-[11px] font-medium text-amber transition-colors hover:brightness-95 disabled:opacity-60"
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
                <span className="text-[11px] font-semibold tracking-wide">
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
                <Settings className="h-[18px] w-[18px]" />
              </Button>
            </TooltipTrigger>
            <TooltipContent>{t("header.settings")}</TooltipContent>
          </Tooltip>
        </div>
      </div>
    </header>
  );
}

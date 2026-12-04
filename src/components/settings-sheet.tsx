import {
  FolderOpen,
  Languages,
  LoaderCircle,
  Monitor,
  Moon,
  Palette,
  ShieldAlert,
  ShieldCheck,
  Sun,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { toast } from "sonner";
import { backend, toAppError } from "../lib/backend";
import { useAppStore } from "../store/app";
import type { Settings } from "../types";
import { Button } from "./ui/button";
import { Sheet } from "./ui/sheet";
import { Switch } from "./ui/switch";

const LANGUAGE_OPTIONS = [
  { value: "system", labelKey: "settings.languageSystem" },
  { value: "zh-CN", labelKey: "settings.languageZh" },
  { value: "en-US", labelKey: "settings.languageEn" },
] as const;

const THEME_OPTIONS = [
  { value: "system", labelKey: "settings.themeSystem", Icon: Monitor },
  { value: "light", labelKey: "settings.themeLight", Icon: Sun },
  { value: "dark", labelKey: "settings.themeDark", Icon: Moon },
] as const;

function errorMessage(t: TFunction, error: unknown): string {
  const appError = toAppError(error);
  return t(`errors.${appError.code}`, {
    defaultValue: t("errors.unknown"),
    detail: appError.detail ?? "",
  });
}

function Section({
  icon,
  title,
  children,
}: {
  icon: ReactNode;
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="border-b border-border py-4 first:pt-0 last:border-b-0 last:pb-0">
      <h3 className="mb-2 flex items-center gap-1.5 text-[11px] font-medium text-subtle">
        {icon}
        {title}
      </h3>
      {children}
    </section>
  );
}

function Segmented({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: readonly { value: string; labelKey: string; Icon?: LucideIcon }[];
  onChange: (value: string) => void;
}) {
  const { t } = useTranslation();
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className="grid grid-cols-3 gap-0.5 rounded-btn border border-border bg-surface-subtle p-0.5"
    >
      {options.map((option) => {
        const active = option.value === value;
        const Icon = option.Icon;
        return (
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={active}
            onClick={() => onChange(option.value)}
            className={
              "inline-flex h-7 items-center justify-center gap-1.5 rounded-[7px] text-[11.5px] font-medium transition-colors " +
              (active ? "bg-surface text-fg shadow-[0_1px_2px_rgb(10_24_20/0.08)]" : "text-muted hover:text-fg")
            }
          >
            {Icon ? <Icon className="h-3.5 w-3.5" /> : null}
            {t(option.labelKey)}
          </button>
        );
      })}
    </div>
  );
}

export function SettingsSheet({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useTranslation();
  const context = useAppStore((state) => state.context);
  const settings = useAppStore((state) => state.settings);
  const updateSettings = useAppStore((state) => state.updateSettings);
  const updateStatus = useAppStore((state) => state.updateStatus);
  const updateInfo = useAppStore((state) => state.updateInfo);
  const updateProgress = useAppStore((state) => state.updateProgress);
  const updateError = useAppStore((state) => state.updateError);
  const checkUpdate = useAppStore((state) => state.checkUpdate);
  const promptUpdate = useAppStore((state) => state.promptUpdate);
  const phase = useAppStore((state) => state.phase);
  const [busyAction, setBusyAction] = useState<string | null>(null);

  async function save(patch: Partial<Settings>) {
    await updateSettings(patch);
  }

  async function handleOpenLogs() {
    setBusyAction("logs");
    try {
      await backend.openLogsDir();
      toast.success(t("toast.logsOpened"));
    } catch (error) {
      toast.error(errorMessage(t, error));
    } finally {
      setBusyAction(null);
    }
  }

  async function handleElevate() {
    setBusyAction("elevate");
    try {
      await backend.relaunchElevated();
    } catch (error) {
      toast.error(t("toast.elevateFailed", { message: errorMessage(t, error) }));
    } finally {
      setBusyAction(null);
    }
  }

  const elevated = context?.elevated ?? false;

  const updateBusy = phase === "scanning" || phase === "cleaning";
  const updatePercent =
    updateProgress?.total && updateProgress.total > 0
      ? Math.min(100, Math.round((updateProgress.downloaded / updateProgress.total) * 100))
      : null;

  let updateLabel: string;
  switch (updateStatus) {
    case "checking":
      updateLabel = t("update.checking");
      break;
    case "up-to-date":
      updateLabel = t("update.upToDate");
      break;
    case "available":
      updateLabel = t("update.available", { version: updateInfo?.version ?? "" });
      break;
    case "downloading":
      updateLabel =
        updatePercent === null ? t("update.downloading") : t("update.percent", { percent: updatePercent });
      break;
    case "installing":
      updateLabel = t("update.installing");
      break;
    case "failed":
      updateLabel = updateInfo ? t("update.installFailed") : t("update.checkFailed");
      break;
    default:
      updateLabel = t("update.notChecked");
  }

  const updateInProgress = updateStatus === "downloading" || updateStatus === "installing";
  const updateCanInstall = updateStatus === "available" || (updateStatus === "failed" && updateInfo !== null);

  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      title={t("settings.title")}
      description={t("settings.subtitle")}
      footer={
        <Button variant="secondary" className="w-full" onClick={() => onOpenChange(false)}>
          {t("settings.close")}
        </Button>
      }
    >
      <div>
        <Section icon={<Languages className="h-3.5 w-3.5" />} title={t("settings.language")}>
          <Segmented
            label={t("settings.language")}
            value={settings.language}
            options={LANGUAGE_OPTIONS}
            onChange={(value) => void save({ language: value })}
          />
        </Section>

        <Section icon={<Palette className="h-3.5 w-3.5" />} title={t("settings.theme")}>
          <Segmented
            label={t("settings.theme")}
            value={settings.theme}
            options={THEME_OPTIONS}
            onChange={(value) => void save({ theme: value })}
          />
        </Section>

        <Section icon={<Monitor className="h-3.5 w-3.5" />} title={t("settings.behavior")}>
          <div className="space-y-3.5">
            <div className="flex items-start justify-between gap-4">
              <div className="min-w-0">
                <div className="text-[12.5px] font-medium">{t("settings.keepHistory")}</div>
                <p className="mt-0.5 text-[11px] leading-4 text-subtle">
                  {t("settings.keepHistoryHint")}
                </p>
              </div>
              <Switch
                checked={settings.keepHistory}
                onCheckedChange={(checked) => void save({ keepHistory: checked })}
                aria-label={t("settings.keepHistory")}
              />
            </div>
            <div className="flex items-start justify-between gap-4">
              <div className="min-w-0">
                <div className="text-[12.5px] font-medium">{t("settings.showSkipped")}</div>
                <p className="mt-0.5 text-[11px] leading-4 text-subtle">
                  {t("settings.showSkippedHint")}
                </p>
              </div>
              <Switch
                checked={settings.showSkipped}
                onCheckedChange={(checked) => void save({ showSkipped: checked })}
                aria-label={t("settings.showSkipped")}
              />
            </div>
          </div>
        </Section>

        <Section icon={<ShieldCheck className="h-3.5 w-3.5" />} title={t("settings.elevation")}>
          <div className="flex items-center justify-between gap-4">
            <div className="min-w-0">
              <div className="flex items-center gap-1.5 text-[12.5px] font-medium">
                {elevated ? (
                  <>
                    <ShieldCheck className="h-3.5 w-3.5 text-primary" />
                    {t("header.admin")}
                  </>
                ) : (
                  <>
                    <ShieldAlert className="h-3.5 w-3.5 text-subtle" />
                    {t("header.standard")}
                  </>
                )}
              </div>
              {!elevated ? (
                <p className="mt-0.5 text-[11px] leading-4 text-subtle">
                  {t("settings.elevationHint")}
                </p>
              ) : null}
            </div>
            {!elevated ? (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => void handleElevate()}
                disabled={busyAction === "elevate"}
              >
                {t("settings.elevate")}
              </Button>
            ) : null}
          </div>
        </Section>

        <Section icon={<FolderOpen className="h-3.5 w-3.5" />} title={t("settings.about")}>
          <dl className="space-y-2 text-[12px]">
            <div className="flex items-center justify-between gap-3">
              <dt className="text-subtle">{t("settings.versionLabel")}</dt>
              <dd className="tabular font-medium">{context?.appVersion ?? "—"}</dd>
            </div>
            <div className="flex items-center justify-between gap-3">
              <dt className="text-subtle">{t("settings.rulesetLabel")}</dt>
              <dd className="tabular font-medium">{context?.rulesetVersion ?? "—"}</dd>
            </div>
            <div className="flex items-center justify-between gap-3">
              <dt className="text-subtle">{t("settings.ruleCountLabel")}</dt>
              <dd className="tabular font-medium">{context?.ruleCount ?? 0}</dd>
            </div>
            <div className="flex items-center justify-between gap-3">
              <dt className="text-subtle">{t("settings.updates")}</dt>
              <dd className="flex items-center gap-2">
                <span
                  className="text-[11px] text-muted"
                  title={updateError?.detail ?? updateError?.message}
                >
                  {updateLabel}
                </span>
                {updateInProgress || updateStatus === "checking" ? (
                  <LoaderCircle className="h-3.5 w-3.5 animate-spin text-subtle" />
                ) : updateCanInstall ? (
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={promptUpdate}
                    disabled={updateBusy}
                    title={updateBusy ? t("update.busyHint") : undefined}
                  >
                    {t("update.install")}
                  </Button>
                ) : (
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => void checkUpdate()}
                  >
                    {updateStatus === "failed" ? t("common.retry") : t("update.checkNow")}
                  </Button>
                )}
              </dd>
            </div>
            <div className="space-y-1 pt-1">
              <dt className="text-subtle">{t("settings.logs")}</dt>
              <dd className="flex items-center gap-2">
                <code
                  className="min-w-0 flex-1 truncate rounded-md bg-surface-subtle px-2 py-1 font-mono text-[10.5px] text-muted"
                  title={context?.logsDir}
                >
                  {context?.logsDir ?? "—"}
                </code>
                <Button
                  variant="secondary"
                  size="sm"
                  className="shrink-0"
                  onClick={() => void handleOpenLogs()}
                  disabled={busyAction === "logs"}
                >
                  {t("settings.openLogs")}
                </Button>
              </dd>
            </div>
          </dl>
          <p className="mt-2 text-[10.5px] leading-4 text-subtle">{t("settings.updateHint")}</p>
        </Section>
      </div>
    </Sheet>
  );
}

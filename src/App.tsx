import { LoaderCircle } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Toaster, toast } from "sonner";
import { Header } from "./components/header";
import { DiskFooter } from "./components/disk-footer";
import { SettingsSheet } from "./components/settings-sheet";
import { UpdateBanner } from "./components/update-banner";
import { UpdateDialog } from "./components/update-dialog";
import { TooltipProvider } from "./components/ui/tooltip";
import { applyLanguage } from "./locales";
import { applyTheme, resolveTheme, watchSystemTheme, type ResolvedTheme } from "./lib/theme";
import { useAppStore } from "./store/app";
import { CleaningView } from "./views/cleaning-view";
import { IdleView } from "./views/idle-view";
import { ResultsView } from "./views/results-view";
import { ScanningView } from "./views/scanning-view";
import { SummaryView } from "./views/summary-view";

export default function App() {
  const { t } = useTranslation();
  const ready = useAppStore((state) => state.ready);
  const phase = useAppStore((state) => state.phase);
  const report = useAppStore((state) => state.report);
  const settings = useAppStore((state) => state.settings);
  const error = useAppStore((state) => state.error);
  const init = useAppStore((state) => state.init);
  const clearError = useAppStore((state) => state.clearError);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [resolvedTheme, setResolvedTheme] = useState<ResolvedTheme>(() =>
    resolveTheme(settings.theme),
  );

  useEffect(() => {
    void init();
  }, [init]);

  useEffect(() => {
    const apply = () => setResolvedTheme(applyTheme(settings.theme));
    apply();
    return settings.theme === "system" ? watchSystemTheme(apply) : () => {};
  }, [settings.theme]);

  useEffect(() => {
    applyLanguage(settings.language);
  }, [settings.language]);

  useEffect(() => {
    document.title = t("app.windowTitle");
  }, [t]);

  useEffect(() => {
    if (!error) return;
    const message = t(`errors.${error.code}`, {
      defaultValue: t("errors.unknown"),
      detail: error.detail ?? "",
    });
    toast.error(message);
    clearError();
  }, [error, t, clearError]);

  const showFooter = Boolean(report) && (phase === "results" || phase === "cleaning");

  return (
    <TooltipProvider delayDuration={220} skipDelayDuration={120}>
      <div className="flex h-dvh min-h-[640px] flex-col overflow-hidden bg-bg text-fg">
        <Header onOpenSettings={() => setSettingsOpen(true)} />
        {ready ? <UpdateBanner /> : null}

        <main className="min-h-0 flex-1 overflow-y-auto">
          {!ready ? (
            <div className="flex h-full items-center justify-center text-muted">
              <LoaderCircle className="h-6 w-6 animate-spin" />
            </div>
          ) : (
            <div className="mx-auto w-full max-w-[960px] px-6">
              {phase === "idle" ? <IdleView /> : null}
              {phase === "scanning" ? <ScanningView /> : null}
              {phase === "results" ? <ResultsView /> : null}
              {phase === "cleaning" ? <CleaningView /> : null}
              {phase === "summary" ? <SummaryView /> : null}
            </div>
          )}
        </main>

        {showFooter ? <DiskFooter /> : null}

        <SettingsSheet open={settingsOpen} onOpenChange={setSettingsOpen} />
        <UpdateDialog />
        <Toaster
          theme={resolvedTheme}
          position="bottom-right"
          offset={72}
          toastOptions={{
            style: {
              borderRadius: "10px",
              border: "1px solid var(--ss-border)",
              background: "var(--ss-surface)",
              color: "var(--ss-fg)",
              fontFamily: "inherit",
              fontSize: "12.5px",
            },
          }}
        />
      </div>
    </TooltipProvider>
  );
}

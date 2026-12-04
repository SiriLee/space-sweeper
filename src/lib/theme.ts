export type ResolvedTheme = "light" | "dark";

export function resolveTheme(setting: string | undefined): ResolvedTheme {
  if (setting === "dark") return "dark";
  if (setting === "light") return "light";
  if (typeof window !== "undefined" && window.matchMedia("(prefers-color-scheme: dark)").matches) {
    return "dark";
  }
  return "light";
}

export function applyTheme(setting: string | undefined): ResolvedTheme {
  if (typeof document === "undefined") return resolveTheme(setting);
  const resolved = resolveTheme(setting);
  const root = document.documentElement;
  root.dataset.theme = resolved;
  root.style.colorScheme = resolved;
  const meta = document.querySelector('meta[name="color-scheme"]');
  if (meta) meta.setAttribute("content", resolved);
  return resolved;
}

export function watchSystemTheme(callback: () => void): () => void {
  if (typeof window === "undefined") return () => {};
  const query = window.matchMedia("(prefers-color-scheme: dark)");
  query.addEventListener("change", callback);
  return () => query.removeEventListener("change", callback);
}

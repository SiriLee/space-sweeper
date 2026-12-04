import { mockBackend } from "./mock";
import { tauriBackend } from "./tauri";
import type { Backend } from "./types";

function detectTauri(): boolean {
  return (
    typeof window !== "undefined" &&
    Object.prototype.hasOwnProperty.call(window, "__TAURI_INTERNALS__")
  );
}

export const isTauri = detectTauri();

/**
 * Components import this singleton only. They never touch @tauri-apps/api.
 */
export const backend: Backend = isTauri ? tauriBackend : mockBackend;

export type { Backend, Unlisten } from "./types";
export { toAppError } from "./types";

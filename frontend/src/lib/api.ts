import { invoke } from "@tauri-apps/api/core";

export interface AppInfo {
  version: string;
  uptimeSeconds: number;
}

export interface Settings {
  closeToTray: boolean;
  startMinimized: boolean;
  autostart: boolean;
}

export interface Metrics {
  cpuPercent: number;
  memoryBytes: number;
  coreMemoryBytes: number;
  processCount: number;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (view: Settings) => invoke<Settings>("save_settings", { view }),
  getMetrics: () => invoke<Metrics>("get_metrics"),
};

/** Команди повертають помилку як { code, message } з готовим текстом для користувача. */
export function errorText(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    return String(error.message);
  }
  return "Невідома помилка. Подробиці є в журналі програми.";
}

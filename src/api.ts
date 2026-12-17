import { invoke } from "@tauri-apps/api/core";
import type { AppInfo, NewTask, Priority, RecurrenceOutcome, Settings, Snapshot, ThirdPartyNotices } from "./types";

/** Rust 명령 얇은 래퍼. 오류는 문자열로 온다. */
export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  setUiLanguage: (lang: string) => invoke<void>("set_ui_language", { lang }),
  getSnapshot: () => invoke<Snapshot>("get_snapshot"),
  refresh: () => invoke<Snapshot>("refresh"),
  toggleTask: (id: string, done: boolean) => invoke<RecurrenceOutcome>("toggle_task", { id, done }),
  setDue: (id: string, date: string | null, time: string | null) => invoke<void>("set_due", { id, date, time }),
  updateTask: (id: string, text: string | null, priority: Priority | null) => invoke<void>("update_task", { id, text, priority }),
  deleteTask: (id: string) => invoke<void>("delete_task", { id }),
  addTask: (task: NewTask) => invoke<string>("add_task", { task }),
  openTask: (id: string) => invoke<void>("open_task", { id }),
  detectVaults: () => invoke<string[]>("detect_vaults"),
  pickFolder: () => invoke<string | null>("pick_folder"),
  testNotification: () => invoke<void>("test_notification"),
  appInfo: () => invoke<AppInfo>("app_info"),
  thirdPartyLicenses: async () => JSON.parse(await invoke<string>("third_party_licenses")) as ThirdPartyNotices,
  hideWindow: () => invoke<void>("hide_window"),
  quitApp: () => invoke<void>("quit_app"),
};

export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}

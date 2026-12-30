import { invoke } from "@tauri-apps/api/core";
import type { InspectionDocument, InspectionSummary, Inventory, LiveSample, Settings } from "./model";

export interface AppInfo {
  version: string;
  data_dir: string;
  platform_supported: boolean;
}

/** Every rejected command arrives as this error. `code` matches `CoreError::code` in Rust. */
export class AppError extends Error {
  constructor(
    readonly code: string,
    message: string,
  ) {
    super(message);
  }
}

export function toAppError(error: unknown): AppError {
  if (error instanceof AppError) return error;
  if (typeof error === "object" && error !== null && "code" in error && "message" in error) {
    return new AppError(String(error.code), String(error.message));
  }
  return new AppError("internal", error instanceof Error ? error.message : String(error));
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toAppError(error);
  }
}

export const api = {
  appInfo: () => call<AppInfo>("app_info"),
  inventory: (refresh: boolean) => call<Inventory>("get_inventory", { refresh }),
  liveSample: () => call<LiveSample>("live_sample"),
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<Settings>("save_settings", { settings }),
  getDraft: () => call<unknown>("get_draft"),
  saveDraft: (draft: unknown) => call<null>("save_draft", { draft }),
  backupDatabase: (path: string) => call<null>("backup_database", { path }),
  restoreDatabase: (path: string) => call<null>("restore_database", { path }),
  listInspections: () => call<InspectionSummary[]>("list_inspections"),
  getInspection: (id: string) => call<InspectionDocument>("get_inspection", { id }),
  deleteInspection: (id: string) => call<null>("delete_inspection", { id }),
};

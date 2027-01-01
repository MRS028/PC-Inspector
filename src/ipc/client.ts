import { invoke, type Channel } from "@tauri-apps/api/core";
import type {
  BenchmarkConfig,
  BenchmarkKind,
  BenchmarkProgress,
  BenchmarkRun,
  DiagnosticResult,
  InspectionDocument,
  InspectionInput,
  InspectionSummary,
  Inventory,
  Language,
  LiveSample,
  PrivacyOptions,
  ReportDetail,
  ReportFormat,
  Settings,
  UpdateInfo,
  UpgradeAdvice,
} from "./model";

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
  inventory: (refresh: boolean, language: Language) => call<Inventory>("get_inventory", { refresh, language }),
  liveSample: () => call<LiveSample>("live_sample"),
  runDiagnostics: (language: Language) => call<DiagnosticResult[]>("run_diagnostics", { language }),
  restartElevated: () => call<null>("restart_elevated"),
  openMemoryDiagnostic: () => call<null>("open_memory_diagnostic"),
  createBatteryReport: (path: string) => call<null>("create_battery_report", { path }),
  benchmarkDefaults: () => call<BenchmarkConfig>("benchmark_defaults"),
  runBenchmark: (kind: BenchmarkKind, config: BenchmarkConfig, onProgress: Channel<BenchmarkProgress>) =>
    call<BenchmarkRun>("run_benchmark", { kind, config, onProgress }),
  cancelBenchmark: () => call<null>("cancel_benchmark"),
  listBenchmarks: () => call<BenchmarkRun[]>("list_benchmarks"),
  clearBenchmarks: () => call<number>("clear_benchmarks"),
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<Settings>("save_settings", { settings }),
  getDraft: () => call<unknown>("get_draft"),
  saveDraft: (draft: unknown) => call<null>("save_draft", { draft }),
  backupDatabase: (path: string) => call<null>("backup_database", { path }),
  restoreDatabase: (path: string) => call<null>("restore_database", { path }),
  listInspections: () => call<InspectionSummary[]>("list_inspections"),
  getInspection: (id: string) => call<InspectionDocument>("get_inspection", { id }),
  currentDocument: (input: InspectionInput, language: Language) =>
    call<InspectionDocument>("current_document", { input, language }),
  saveInspection: (input: InspectionInput) => call<string>("save_inspection", { input }),
  upgradeAdvice: (language: Language) => call<UpgradeAdvice[]>("upgrade_advice", { language }),
  exportReport: (
    id: string,
    file: { format: ReportFormat; detail: ReportDetail; language: Language; privacy: PrivacyOptions; path: string },
  ) => call<null>("export_report", { id, ...file }),
  previewReport: (id: string, language: Language) => call<string>("preview_report", { id, language }),
  importReport: (path: string) => call<string>("import_report", { path }),
  checkUpdate: () => call<UpdateInfo | null>("check_update"),
  installUpdate: (onProgress: Channel<number>) => call<null>("install_update", { onProgress }),
  cancelUpdate: () => call<null>("cancel_update"),
  deleteInspection: (id: string) => call<null>("delete_inspection", { id }),
};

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
  LiveSample,
  PrivacyOptions,
  ReportFormat,
  Settings,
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
  inventory: (refresh: boolean) => call<Inventory>("get_inventory", { refresh }),
  liveSample: () => call<LiveSample>("live_sample"),
  runDiagnostics: () => call<DiagnosticResult[]>("run_diagnostics"),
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
  currentDocument: (input: InspectionInput) => call<InspectionDocument>("current_document", { input }),
  saveInspection: (input: InspectionInput) => call<string>("save_inspection", { input }),
  upgradeAdvice: () => call<UpgradeAdvice[]>("upgrade_advice"),
  exportReport: (id: string, format: ReportFormat, privacy: PrivacyOptions, path: string) =>
    call<null>("export_report", { id, format, privacy, path }),
  previewReport: (id: string) => call<string>("preview_report", { id }),
  importReport: (path: string) => call<string>("import_report", { path }),
  deleteInspection: (id: string) => call<null>("delete_inspection", { id }),
};

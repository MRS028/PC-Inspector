import { Channel } from "@tauri-apps/api/core";
import { create } from "zustand";
import { api, toAppError } from "@/ipc/client";
import type { BenchmarkConfig, BenchmarkKind, BenchmarkProgress, BenchmarkRun, BenchmarkStep } from "@/ipc/model";
import type { Text } from "./i18n";
import { notifyError } from "./notifications";

export const BENCHMARKS: { kind: BenchmarkKind; title: Text; about: Text }[] = [
  {
    kind: "cpu_single",
    title: "Processor, one thread",
    about: "How fast one core is. Decides how responsive most programs feel.",
  },
  {
    kind: "cpu_multi",
    title: "Processor, all threads",
    about: "All cores together. Matters for compiling, rendering and encoding.",
  },
  { kind: "memory", title: "Memory", about: "Read, write and copy speed, and the time one access takes." },
  {
    kind: "storage_sequential",
    title: "Storage, large files",
    about: "Writes one temporary file, reads it back and deletes it.",
  },
  {
    kind: "storage_random",
    title: "Storage, small accesses",
    about: "Many 4 KiB accesses in one temporary file, as in program starts.",
  },
];

export const STEPS: Record<BenchmarkStep, Text> = {
  cpu_single: "Calculating on one thread",
  cpu_multi: "Calculating on all threads",
  memory_write: "Writing memory",
  memory_read: "Reading memory",
  memory_copy: "Copying memory",
  memory_latency: "Measuring access time",
  storage_write: "Writing the test file",
  storage_read: "Reading the test file",
  storage_random_write: "Writing small blocks",
  storage_random_read: "Reading small blocks",
};

interface State {
  /** The benchmark in progress. Lives outside the page, so leaving the page does not lose it. */
  running?: BenchmarkKind;
  progress?: BenchmarkProgress;
  /** A test that cannot run is reported and does not stop the others. Cancelling stops all of them. */
  start: (
    kinds: BenchmarkKind[],
    config: (kind: BenchmarkKind) => BenchmarkConfig,
    onResult: () => void,
  ) => Promise<void>;
}

export const useBenchmarks = create<State>((set, get) => ({
  start: async (kinds, config, onResult) => {
    if (get().running) return;
    try {
      for (const kind of kinds) {
        const channel = new Channel<BenchmarkProgress>();
        channel.onmessage = (progress) => {
          if (get().running === kind) set({ progress });
        };
        set({ running: kind, progress: undefined });
        try {
          await api.runBenchmark(kind, config(kind), channel);
          onResult();
        } catch (error) {
          if (toAppError(error).code === "cancelled") return;
          notifyError(error);
        }
      }
    } finally {
      set({ running: undefined, progress: undefined });
    }
  },
}));

/** Only runs with the same suite version, settings and processor can be compared. */
export const comparable = (a: BenchmarkRun, b: BenchmarkRun) =>
  a.kind === b.kind && a.suite_version === b.suite_version && a.config === b.config && a.cpu_model === b.cpu_model;

/** Change in percent, positive when `run` is better than `earlier`. */
export function change(run: BenchmarkRun, earlier: BenchmarkRun | undefined, id: string): number | undefined {
  const now = run.metrics.find((m) => m.id === id);
  const before = earlier?.metrics.find((m) => m.id === id);
  if (!now || !before || before.value <= 0 || now.value <= 0) return undefined;
  const ratio = now.higher_is_better ? now.value / before.value : before.value / now.value;
  return (ratio - 1) * 100;
}

/** The most recent earlier run that is comparable. `runs` is sorted newest first. */
export const previous = (runs: BenchmarkRun[], run: BenchmarkRun) =>
  runs.slice(runs.indexOf(run) + 1).find((r) => comparable(r, run));

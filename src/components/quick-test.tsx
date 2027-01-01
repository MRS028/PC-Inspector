import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Play, RotateCcw, Square } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/controls";
import { api } from "@/ipc/client";
import type { BenchmarkConfig, BenchmarkKind } from "@/ipc/model";
import { STEPS, useBenchmarks } from "@/lib/benchmarks";
import { dateTime } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { useCurrentDocument, useRescan } from "@/lib/inventory";
import { notifyError } from "@/lib/notifications";

/** Short runs that still answer the question. Less than 10 seconds of load would not show whether the speed is held. */
const QUICK: [BenchmarkKind, Partial<BenchmarkConfig>][] = [
  ["cpu_multi", { seconds: 10 }],
  ["memory", { seconds: 2 }],
  ["storage_sequential", { seconds: 3, storage_mib: 512 }],
  ["storage_random", { seconds: 2, storage_mib: 256 }],
];
const KINDS = QUICK.map(([kind]) => kind);

/** Reads the hardware again and measures it. Everything the easy check needs, with one click. */
export function QuickTest() {
  const t = useT();
  const client = useQueryClient();
  const rescan = useRescan();
  const defaults = useQuery({ queryKey: ["benchmark-defaults"], queryFn: api.benchmarkDefaults, staleTime: Infinity });
  const { data } = useCurrentDocument();
  const { running, progress, start } = useBenchmarks();
  const [reading, setReading] = useState(false);
  const config = defaults.data;
  const last = data?.benchmarks
    .filter((b) => KINDS.includes(b.kind))
    .map((b) => b.at)
    .sort()
    .at(-1);

  const run = async () => {
    if (!config) return;
    setReading(true);
    await rescan().catch(notifyError);
    setReading(false);
    await start(
      KINDS,
      (kind) => ({ ...config, ...QUICK.find(([k]) => k === kind)?.[1] }),
      () => {
        void client.invalidateQueries({ queryKey: ["benchmarks"] });
        void client.invalidateQueries({ queryKey: ["evaluation", "document"] });
      },
    );
  };

  if (reading || running) {
    const done = running ? Math.max(KINDS.indexOf(running), 0) + (progress?.fraction ?? 0) : 0;
    const step = reading ? t("Reading hardware. This takes a few seconds.") : progress && t(STEPS[progress.step]);
    return (
      <section className="rounded-lg border border-accent/30 bg-accent-soft px-5 py-5">
        <div className="mb-3 flex items-center justify-between gap-4">
          <div>
            <h2 className="text-lg font-semibold">{t("Testing this computer")}</h2>
            <p aria-live="polite" className="min-h-5 text-muted">
              {step}
            </p>
          </div>
          {running && (
            <Button onClick={() => void api.cancelBenchmark().catch(notifyError)}>
              <Square />
              {t("Stop")}
            </Button>
          )}
        </div>
        <Progress value={(done / KINDS.length) * 100} label={t("Testing this computer")} />
      </section>
    );
  }
  return (
    <section className="flex flex-wrap items-center justify-between gap-4 rounded-lg border border-accent/30 bg-accent-soft px-5 py-5">
      <div className="max-w-[56ch]">
        <h2 className="text-lg font-semibold">
          {last ? t("Last tested: {time}", { time: dateTime(last) }) : t("Test this computer with one click")}
        </h2>
        <p className="text-muted">
          {t(
            "Takes about a minute. The computer gets warm, and temporary files are written and deleted. Your own files are not touched. Connect the charger first.",
          )}
        </p>
      </div>
      <Button
        variant={last ? "outline" : "primary"}
        className="h-11 px-6 text-base"
        disabled={!config}
        onClick={() => void run()}
      >
        {last ? <RotateCcw /> : <Play />}
        {t(last ? "Test again" : "Start the test")}
      </Button>
    </section>
  );
}

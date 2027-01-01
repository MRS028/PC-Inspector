import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ChevronDown, FolderOpen, Play, Square } from "lucide-react";
import { useState } from "react";
import { EmptyState, ErrorState, PageTitle, Panel } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Field, Input, Progress } from "@/components/ui/controls";
import { Confirm } from "@/components/ui/dialog";
import { api } from "@/ipc/client";
import type { BenchmarkConfig, BenchmarkKind, BenchmarkRun } from "@/ipc/model";
import { BENCHMARKS, change, previous, STEPS, useBenchmarks } from "@/lib/benchmarks";
import { cn } from "@/lib/cn";
import { pickFolder } from "@/lib/files";
import { celsius, dateTime, decimal, percent } from "@/lib/format";
import { useT, type Text } from "@/lib/i18n";
import { useDiagnostics, useInventory } from "@/lib/inventory";
import { notifyError } from "@/lib/notifications";
import { valueOf } from "@/lib/reading";

const amount = (value: number) => decimal(value, value < 100 ? 1 : 0);
const isStorage = (kind: BenchmarkKind) => kind.startsWith("storage");

export function BenchmarksPage() {
  const t = useT();
  const client = useQueryClient();
  const defaults = useQuery({ queryKey: ["benchmark-defaults"], queryFn: api.benchmarkDefaults, staleTime: Infinity });
  const history = useQuery({ queryKey: ["benchmarks"], queryFn: api.listBenchmarks });
  const [edited, setEdited] = useState<BenchmarkConfig>();
  const [asking, setAsking] = useState<BenchmarkKind[]>();
  const [clearing, setClearing] = useState(false);
  const { running, start } = useBenchmarks();
  const config = edited ?? defaults.data;
  const runs = history.data ?? [];
  const failure = defaults.error ?? history.error;

  const clear = async () => {
    try {
      await api.clearBenchmarks();
      await client.invalidateQueries({ queryKey: ["benchmarks"] });
    } catch (error) {
      notifyError(error);
    }
  };

  return (
    <>
      <PageTitle
        title={t("Benchmarks")}
        lead={t(
          "Results are only comparable with the same settings and benchmark version, so other results are never put side by side.",
        )}
        actions={
          <Button
            variant="primary"
            disabled={!config || running !== undefined}
            onClick={() => setAsking(BENCHMARKS.map((b) => b.kind))}
          >
            <Play />
            {t("Run all")}
          </Button>
        }
      />
      {failure && <ErrorState error={failure} />}
      <div className="space-y-5">
        <ul className="divide-y rounded-lg border bg-panel">
          {BENCHMARKS.map((b) => (
            <li key={b.kind} className="flex flex-wrap items-center gap-x-8 gap-y-3 px-4 py-3.5">
              <div className="min-w-64 flex-1">
                <p className="font-semibold">{t(b.title)}</p>
                <p className="text-muted">{t(b.about)}</p>
              </div>
              {running === b.kind ? (
                <RunningState />
              ) : (
                <>
                  <Latest runs={runs} kind={b.kind} />
                  <Button disabled={!config || running !== undefined} onClick={() => setAsking([b.kind])}>
                    <Play />
                    {t("Run")}
                  </Button>
                </>
              )}
            </li>
          ))}
        </ul>
        {config && <Limits config={config} onChange={setEdited} disabled={running !== undefined} />}
        <Panel
          title={t("History")}
          action={
            runs.length > 0 && (
              <Button size="sm" onClick={() => setClearing(true)}>
                {t("Clear history")}
              </Button>
            )
          }
        >
          {runs.length === 0 ? (
            <EmptyState
              title={t("No results yet")}
              body={t("Run a benchmark, and its result stays here on this computer.")}
            />
          ) : (
            <History runs={runs} />
          )}
        </Panel>
      </div>
      <Confirm
        open={clearing}
        onClose={() => setClearing(false)}
        onConfirm={() => void clear()}
        title={t("Clear the benchmark history?")}
        description={t("All stored results are deleted. Saved inspections keep their own copy.")}
        action={t("Clear history")}
        danger
      />
      {asking && config && (
        <StartDialog
          kinds={asking}
          config={config}
          onClose={() => setAsking(undefined)}
          onStart={() =>
            void start(
              asking,
              () => config,
              () => {
                void client.invalidateQueries({ queryKey: ["benchmarks"] });
                void client.invalidateQueries({ queryKey: ["evaluation", "document"] });
              },
            )
          }
        />
      )}
    </>
  );
}

function RunningState() {
  const t = useT();
  const progress = useBenchmarks((s) => s.progress);
  const label = progress ? t(STEPS[progress.step]) : t("Preparing");
  return (
    <div className="flex min-w-80 flex-1 items-center gap-4">
      <div className="flex-1">
        <div className="mb-1.5 flex justify-between gap-3">
          <span>{label}</span>
          <span className="text-muted tabular-nums">
            {t("{n} s elapsed", { n: Math.floor((progress?.elapsed_ms ?? 0) / 1000) })}
          </span>
        </div>
        <Progress value={(progress?.fraction ?? 0) * 100} label={label} />
      </div>
      <Button onClick={() => void api.cancelBenchmark().catch(notifyError)}>
        <Square />
        {t("Stop")}
      </Button>
    </div>
  );
}

function Latest({ runs, kind }: { runs: BenchmarkRun[]; kind: BenchmarkKind }) {
  const t = useT();
  const run = runs.find((r) => r.kind === kind);
  if (!run) return <span className="text-muted">{t("Not run yet")}</span>;
  const earlier = previous(runs, run);
  return (
    <dl className="flex flex-wrap gap-x-8 gap-y-2">
      {run.metrics.map((m) => (
        <div key={m.id}>
          <dt className="text-[13px] text-muted">{m.label}</dt>
          <dd className="text-base font-semibold tabular-nums">
            {amount(m.value)} <span className="text-[13px] font-normal text-muted">{m.unit}</span>
            <Change value={change(run, earlier, m.id)} />
          </dd>
        </div>
      ))}
    </dl>
  );
}

/** Differences below 3% are normal variation and are not coloured. */
function Change({ value }: { value: number | undefined }) {
  const t = useT();
  if (value === undefined) return null;
  const tone = Math.abs(value) < 3 ? "text-muted" : value > 0 ? "text-good" : "text-warn";
  const text =
    Math.abs(value) < 0.05 ? t("same") : t(value > 0 ? "{n} better" : "{n} worse", { n: percent(Math.abs(value), 1) });
  return <span className={cn("ml-2 text-[13px] font-medium", tone)}>{text}</span>;
}

function Limits(props: { config: BenchmarkConfig; onChange: (config: BenchmarkConfig) => void; disabled: boolean }) {
  const t = useT();
  const { config } = props;
  const inventory = useInventory();
  const processors = valueOf(valueOf(inventory.data?.cpu)?.logical_processors);
  const numbers: {
    key: "seconds" | "threads" | "memory_mib" | "storage_mib";
    label: Text;
    hint: Text;
    min: number;
    max: number;
  }[] = [
    {
      key: "seconds",
      label: "Seconds per test",
      hint: "From 10 seconds on, a drop caused by heat is measured too.",
      min: 1,
      max: 60,
    },
    { key: "threads", label: "Threads", hint: "0 uses every logical processor.", min: 0, max: processors ?? 1024 },
    {
      key: "memory_mib",
      label: "Memory limit (MiB)",
      hint: "Must be larger than the processor cache.",
      min: 64,
      max: 4096,
    },
    {
      key: "storage_mib",
      label: "Test file (MiB)",
      hint: "At least 2 GiB of the drive always stay free.",
      min: 64,
      max: 16384,
    },
  ];
  const choose = async () => {
    const folder = await pickFolder();
    if (folder) props.onChange({ ...config, storage_dir: folder });
  };
  return (
    <details className="group rounded-lg border bg-panel">
      <summary className="flex cursor-pointer list-none items-center justify-between px-4 py-3 font-semibold">
        {t("Length and limits")}
        <ChevronDown className="size-4 text-muted transition-transform group-open:rotate-180" />
      </summary>
      <fieldset disabled={props.disabled} className="grid grid-cols-1 gap-5 border-t p-4 sm:grid-cols-2 lg:grid-cols-4">
        {numbers.map((n) => (
          <Field key={n.key} label={t(n.label)} hint={t(n.hint)}>
            <Input
              type="number"
              min={n.min}
              max={n.max}
              value={config[n.key]}
              onChange={(e) => {
                const value = e.target.valueAsNumber;
                if (Number.isInteger(value) && value >= 0) props.onChange({ ...config, [n.key]: value });
              }}
            />
          </Field>
        ))}
        <div className="sm:col-span-2 lg:col-span-4">
          <p className="font-medium">{t("Folder for the test file")}</p>
          <div className="mt-1.5 flex flex-wrap items-center gap-3">
            <Button size="sm" onClick={() => void choose().catch(notifyError)}>
              <FolderOpen />
              {t("Choose folder")}
            </Button>
            <span className="min-w-0 break-all text-muted">
              {config.storage_dir ??
                t("Your temporary folder on the Windows drive. Choose a folder on another drive to test that drive.")}
            </span>
          </div>
        </div>
      </fieldset>
    </details>
  );
}

function StartDialog(props: {
  kinds: BenchmarkKind[];
  config: BenchmarkConfig;
  onClose: () => void;
  onStart: () => void;
}) {
  const t = useT();
  const { config, kinds } = props;
  const inventory = useInventory();
  const diagnostics = useDiagnostics();
  const storage = kinds.filter(isStorage).length;
  const onBattery = valueOf(inventory.data?.batteries)?.some((b) => valueOf(b.state) === "discharging");
  const badDrive = diagnostics.data?.some((d) => d.category === "storage" && d.status === "critical");
  const steps = kinds.reduce((n, k) => n + (k === "memory" ? 4 : k === "storage_random" ? 2 : 1), 0);
  const notes = [
    t("The computer gets warm and loud, and other programs become slow. Measuring takes about {n} seconds.", {
      n: steps * config.seconds,
    }),
    storage > 0 &&
      t(
        "About {n} MiB or more is written to a new temporary file, which is then deleted. Your files are not touched.",
        { n: storage * config.storage_mib },
      ),
    storage > 0 &&
      badDrive &&
      t("A drive in this computer reports damage. Back up its data before you put load on it."),
    onBattery && t("The computer runs on battery, which usually lowers the results. Connect the charger first."),
  ].filter((n): n is string => typeof n === "string");
  return (
    <Confirm
      open
      onClose={props.onClose}
      onConfirm={props.onStart}
      title={kinds.length > 1 ? t("Run all benchmarks?") : t("Run this benchmark?")}
      description={notes.join(" ")}
      action={t("Start")}
    />
  );
}

function History({ runs }: { runs: BenchmarkRun[] }) {
  const t = useT();
  const [all, setAll] = useState(false);
  const shown = all ? runs : runs.slice(0, 10);
  return (
    <div className="-m-4 overflow-x-auto">
      <table className="w-full text-left">
        <thead className="border-b text-[13px] text-muted">
          <tr className="[&>th]:px-4 [&>th]:py-2 [&>th]:font-medium">
            <th>{t("Date")}</th>
            <th>{t("Benchmark")}</th>
            <th>{t("Result")}</th>
            <th>{t("Settings")}</th>
            <th>{t("Firmware temperature")}</th>
          </tr>
        </thead>
        <tbody className="divide-y">
          {shown.map((run) => {
            const earlier = previous(runs, run);
            const title = BENCHMARKS.find((b) => b.kind === run.kind)?.title;
            return (
              <tr key={run.id} className="align-top [&>td]:px-4 [&>td]:py-2.5">
                <td className="whitespace-nowrap">{dateTime(run.at)}</td>
                <td>{title && t(title)}</td>
                <td>
                  {run.metrics.map((m) => (
                    <p key={m.id} className="whitespace-nowrap tabular-nums">
                      <span className="text-muted">{m.label}</span> {amount(m.value)} {m.unit}
                      <Change value={change(run, earlier, m.id)} />
                    </p>
                  ))}
                </td>
                <td className="text-muted">
                  {run.config}, {t("version {n}", { n: run.suite_version })}
                </td>
                <td className="whitespace-nowrap">
                  {run.temperature_start_c != null && run.temperature_end_c != null
                    ? `${celsius(run.temperature_start_c)} – ${celsius(run.temperature_end_c)}`
                    : t("Unavailable")}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {!all && runs.length > shown.length && (
        <div className="border-t p-3 text-center">
          <Button size="sm" onClick={() => setAll(true)}>
            {t("Show all {n} results", { n: runs.length })}
          </Button>
        </div>
      )}
    </div>
  );
}

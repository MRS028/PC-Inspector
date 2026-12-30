import type { BenchmarkKind, DriveHealth, InspectionDocument } from "@/ipc/model";
import { BENCHMARKS } from "./benchmarks";
import { bytes, count, decimal, decimalBytes, megahertz, percent } from "./format";
import type { Text } from "./i18n";
import { valueOf } from "./reading";

export interface Row {
  label: Text | { text: string };
  /** `undefined` means the value is not known for this computer. */
  values: (string | undefined)[];
  /** Only for measured values where more or less is plainly better. */
  best: boolean[];
  note?: Text;
}
export interface Group {
  title: Text;
  rows: Row[];
}

type Docs = InspectionDocument[];
type Direction = "more" | "less";

/** Marks the best value, but only if at least two computers have one and they differ. */
export function best(values: (number | undefined)[], direction: Direction): boolean[] {
  const known = values.filter((v): v is number => v !== undefined);
  if (known.length < 2 || new Set(known).size === 1) return values.map(() => false);
  const target = direction === "more" ? Math.max(...known) : Math.min(...known);
  return values.map((v) => v === target);
}

export const differs = (row: Row) => new Set(row.values).size > 1;

function text(label: Text, docs: Docs, read: (d: InspectionDocument) => string | undefined): Row {
  return { label, values: docs.map(read), best: docs.map(() => false) };
}

function measured(
  label: Text,
  docs: Docs,
  read: (d: InspectionDocument) => number | undefined,
  format: (v: number) => string,
  direction: Direction,
): Row {
  const values = docs.map(read);
  return { label, values: values.map((v) => (v === undefined ? undefined : format(v))), best: best(values, direction) };
}

const join = (parts: (string | undefined)[], separator = ", ") =>
  parts.filter((p) => p !== undefined && p !== "").join(separator) || undefined;

const cpu = (d: InspectionDocument) => valueOf(d.inventory.cpu);
const memory = (d: InspectionDocument) => valueOf(d.inventory.memory);
const battery = (d: InspectionDocument) => valueOf(d.inventory.batteries)?.[0];
const drives = (d: InspectionDocument) => valueOf(d.inventory.storage)?.drives;

/** The highest value over all drives, because the worst drive decides. */
function worst(d: InspectionDocument, read: (h: DriveHealth) => number | undefined): number | undefined {
  const known = (drives(d) ?? []).flatMap((x) => {
    const health = valueOf(x.health);
    return (health && read(health)) ?? [];
  });
  return known.length > 0 ? Math.max(...known) : undefined;
}

export function compare(docs: Docs): Group[] {
  return [
    {
      title: "Processor",
      rows: [
        text("Model", docs, (d) => valueOf(cpu(d)?.model)),
        text("Generation", docs, (d) => valueOf(cpu(d)?.generation)),
        text("Cores and threads", docs, (d) => {
          const [cores, threads] = [valueOf(cpu(d)?.physical_cores), valueOf(cpu(d)?.logical_processors)];
          return cores && threads ? `${cores} / ${threads}` : undefined;
        }),
        text("Maximum clock", docs, (d) => {
          const mhz = valueOf(cpu(d)?.max_mhz);
          return mhz === undefined ? undefined : megahertz(mhz);
        }),
      ],
    },
    {
      title: "Graphics",
      rows: [
        text("Model", docs, (d) => join((valueOf(d.inventory.gpus) ?? []).map((g) => g.model))),
        text("Dedicated memory", docs, (d) =>
          join(
            (valueOf(d.inventory.gpus) ?? []).map((g) => {
              const size = valueOf(g.dedicated_bytes);
              return size === undefined ? undefined : bytes(size);
            }),
          ),
        ),
      ],
    },
    {
      title: "Memory",
      rows: [
        measured("Installed", docs, (d) => valueOf(memory(d)?.installed_bytes), bytes, "more"),
        text("Type and speed", docs, (d) => {
          const module = valueOf(memory(d)?.modules)?.[0];
          const speed = valueOf(module?.configured_mts);
          return join([valueOf(module?.memory_type), speed === undefined ? undefined : `${count(speed)} MT/s`], " ");
        }),
        text("Slots in use", docs, (d) => {
          const [used, total] = [valueOf(memory(d)?.slots_populated), valueOf(memory(d)?.slots_total)];
          return used !== undefined && total !== undefined ? `${used} / ${total}` : undefined;
        }),
      ],
    },
    {
      title: "Storage",
      rows: [
        text("Drives", docs, (d) =>
          join(
            (drives(d) ?? []).map((x) => {
              const size = valueOf(x.capacity_bytes);
              return join([size === undefined ? undefined : decimalBytes(size), valueOf(x.model)], " ");
            }),
          ),
        ),
        measured(
          "Rated life used (worst drive)",
          docs,
          (d) => worst(d, (h) => valueOf(h.percentage_used)),
          percent,
          "less",
        ),
        measured(
          "Damaged sectors (worst drive)",
          docs,
          (d) => worst(d, (h) => valueOf(h.reallocated_sectors) ?? valueOf(h.media_errors)),
          count,
          "less",
        ),
        measured(
          "Power-on hours (oldest drive)",
          docs,
          (d) => worst(d, (h) => valueOf(h.power_on_hours)),
          count,
          "less",
        ),
      ],
    },
    {
      title: "Battery",
      rows: [
        measured(
          "Capacity left",
          docs,
          (d) => valueOf(battery(d)?.health_percent),
          (v) => percent(v, 1),
          "more",
        ),
        measured("Charge cycles", docs, (d) => valueOf(battery(d)?.cycle_count), count, "less"),
        text("Design capacity", docs, (d) => {
          const mwh = valueOf(battery(d)?.design_mwh);
          return mwh === undefined ? undefined : `${decimal(mwh / 1000)} Wh`;
        }),
      ],
    },
    {
      title: "Display",
      rows: [
        text("Resolution", docs, (d) =>
          join(
            (valueOf(d.inventory.displays) ?? []).map((x) => {
              const [w, h, hz] = [valueOf(x.width), valueOf(x.height), valueOf(x.refresh_hz)];
              return w && h ? `${w} × ${h}${hz ? ` @ ${decimal(hz, 0)} Hz` : ""}` : undefined;
            }),
          ),
        ),
      ],
    },
    {
      title: "Condition",
      rows: [
        measured(
          "Critical findings",
          docs,
          (d) => d.diagnostics.filter((r) => r.status === "critical").length,
          count,
          "less",
        ),
        measured("Warnings", docs, (d) => d.diagnostics.filter((r) => r.status === "warning").length, count, "less"),
        measured("Physical problems noted", docs, physicalProblems, count, "less"),
        text("Score and coverage", docs, (d) => {
          const a = d.assessment;
          if (!a) return undefined;
          return a.score == null ? undefined : `${a.score} / 100 (${percent(a.coverage_percent)})`;
        }),
      ],
    },
    { title: "Benchmarks", rows: BENCHMARKS.flatMap((b) => benchmarkRows(docs, b.kind)) },
  ];
}

/** Unknown when no check was done, because zero would look like a good result. */
function physicalProblems(d: InspectionDocument): number | undefined {
  const done = d.physical.filter((c) => c.status !== "not_tested");
  return done.length === 0 ? undefined : done.filter((c) => c.status === "concern" || c.status === "failed").length;
}

function benchmarkRows(docs: Docs, kind: BenchmarkKind): Row[] {
  const runs = docs.map((d) => d.benchmarks.find((b) => b.kind === kind));
  const known = runs.filter((r) => r !== undefined);
  const first = known[0];
  if (!first) return [];
  const same = known.every((r) => r.suite_version === first.suite_version && r.config === first.config);
  return first.metrics.map((m) => {
    const values = runs.map((r) => r?.metrics.find((x) => x.id === m.id)?.value);
    return {
      label: { text: m.label },
      values: values.map((v) => (v === undefined ? undefined : `${decimal(v, v < 100 ? 1 : 0)} ${m.unit}`)),
      best: same ? best(values, m.higher_is_better ? "more" : "less") : values.map(() => false),
      ...(same ? {} : { note: "Different settings or benchmark version, not comparable" as const }),
    };
  });
}

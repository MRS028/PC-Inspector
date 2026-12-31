import { RefreshCw } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router";
import { ErrorState, Loading, MissingSection, Panel, StatusBadge, Value } from "@/components/common";
import { LiveChart } from "@/components/live-chart";
import { CoverageBar, Meter } from "@/components/meter";
import { Button } from "@/components/ui/button";
import type { BatteryInfo, Inventory, LiveSample, Reading, StorageInfo } from "@/ipc/model";
import { useDraft } from "@/lib/draft";
import { bytes, celsius, decimalBytes, duration, megahertz, percent } from "@/lib/format";
import { useHistory, useRecordHistory } from "@/lib/history";
import { useT, type Text } from "@/lib/i18n";
import { useDiagnostics, useInventory, useLive, useRescan } from "@/lib/inventory";
import { notifyError } from "@/lib/notifications";
import { coverage, valueOf } from "@/lib/reading";

export function OverviewPage() {
  const t = useT();
  const inventory = useInventory();
  const live = useLive();
  useRecordHistory(live.data);
  if (inventory.error) return <ErrorState error={inventory.error} onRetry={() => void inventory.refetch()} />;
  if (!inventory.data) return <Loading text={t("Reading hardware. This takes a few seconds.")} />;
  return (
    <div className="space-y-5">
      <Identity inventory={inventory.data} live={live.data} />
      <GuideInvitation />
      <Components inventory={inventory.data} />
      <Attention />
      {live.error ? <ErrorState error={live.error} /> : <LivePanels sample={live.data} />}
      <div className="grid gap-5 lg:grid-cols-[3fr_2fr]">
        <StoragePanel storage={inventory.data.storage} />
        <BatteryPanel batteries={inventory.data.batteries} />
      </div>
    </div>
  );
}

function GuideInvitation() {
  const t = useT();
  const step = useDraft((s) => s.draft.step);
  return (
    <section className="flex flex-wrap items-center justify-between gap-4 rounded-lg border border-accent/30 bg-accent-soft px-5 py-4">
      <div>
        <h2 className="text-base font-semibold">{t("Thinking of buying this computer?")}</h2>
        <p className="text-muted">{t("Four short steps to see whether this computer is worth its price.")}</p>
      </div>
      <Button asChild variant="primary" className="h-11 px-5 text-base">
        <Link to="/guide">{t(step > 0 ? "Continue the easy check" : "Start the easy check")}</Link>
      </Button>
    </section>
  );
}

export function deviceName(inventory: Inventory): string | undefined {
  const system = valueOf(inventory.system);
  const parts = [valueOf(system?.manufacturer), valueOf(system?.model)].filter(Boolean);
  return parts.length > 0 ? parts.join(" ") : undefined;
}

function Identity({ inventory, live }: { inventory: Inventory; live: LiveSample | undefined }) {
  const t = useT();
  const rescan = useRescan();
  const [scanning, setScanning] = useState(false);
  const os = valueOf(inventory.os);
  const system = valueOf(inventory.system);
  const run = async () => {
    setScanning(true);
    await rescan().catch(notifyError);
    setScanning(false);
  };
  return (
    <div className="flex flex-wrap items-start justify-between gap-4">
      <div className="min-w-0">
        <h1 className="selectable text-[28px] leading-tight font-semibold tracking-tight">
          {deviceName(inventory) ?? t("Unidentified computer")}
        </h1>
        <div className="mt-1.5 flex flex-wrap gap-x-5 gap-y-1 text-muted">
          {system && <Value reading={system.hostname} />}
          {os && (
            <span>
              <Value reading={os.edition} /> <Value reading={os.version} />
            </span>
          )}
          {live && valueOf(live.uptime_seconds) !== undefined && (
            <span>{t("Running for {time}", { time: duration(valueOf(live.uptime_seconds) ?? 0) })}</span>
          )}
        </div>
      </div>
      <Button onClick={run} disabled={scanning}>
        <RefreshCw className={scanning ? "animate-spin" : undefined} />
        {t("Read again")}
      </Button>
    </div>
  );
}

function Components({ inventory }: { inventory: Inventory }) {
  const t = useT();
  const gpus = valueOf(inventory.gpus);
  const memory = valueOf(inventory.memory);
  const drives = valueOf(inventory.storage)?.drives;
  const board = valueOf(inventory.board);
  const cpu = valueOf(inventory.cpu);
  const items: { part: string; title: Text; text: string | undefined; data: unknown }[] = [
    { part: "cpu", title: "Processor", text: valueOf(cpu?.model), data: inventory.cpu },
    { part: "gpu", title: "Graphics", text: gpus?.map((g) => g.model).join(", "), data: inventory.gpus },
    {
      part: "memory",
      title: "Memory",
      text: [
        bytes(valueOf(memory?.installed_bytes) ?? valueOf(memory?.usable_bytes) ?? 0),
        valueOf(valueOf(memory?.modules)?.[0]?.memory_type),
      ]
        .filter((v) => v && v !== "0 B")
        .join(" "),
      data: inventory.memory,
    },
    {
      part: "storage",
      title: "Storage",
      text: drives?.map((d) => `${decimalBytes(valueOf(d.capacity_bytes) ?? 0)} ${valueOf(d.model) ?? ""}`).join(", "),
      data: inventory.storage,
    },
    {
      part: "board",
      title: "Motherboard",
      text: [valueOf(board?.product), valueOf(board?.bios_version)].filter(Boolean).join(", BIOS "),
      data: inventory.board,
    },
  ];
  return (
    <section aria-label={t("Components")} className="overflow-hidden rounded-lg border bg-panel">
      <div className="grid divide-x md:grid-cols-5">
        {items.map(({ part, title, text, data }) => {
          const { read, total } = coverage(data);
          return (
            <Link key={part} to={`/hardware?part=${part}`} className="flex min-w-0 flex-col p-4 hover:bg-raised">
              <span className="text-muted">{t(title)}</span>
              <span className="mt-0.5 mb-4 line-clamp-3 font-semibold break-words" title={text}>
                {text ?? t("Unavailable")}
              </span>
              <span className="mt-auto">
                <CoverageBar read={read} total={total} label={t("{read} of {total} details read", { read, total })} />
                <span className="mt-1.5 block text-[13px] text-muted">
                  {t("{read} of {total} details read", { read, total })}
                </span>
              </span>
            </Link>
          );
        })}
      </div>
    </section>
  );
}

/** Findings that need a look, or a plain statement that there are none. */
function Attention() {
  const t = useT();
  const { data, error } = useDiagnostics();
  if (error) return <ErrorState error={error} />;
  if (!data) return null;
  const rank = { critical: 0, warning: 1 } as const;
  const findings = data
    .filter((d) => d.status === "critical" || d.status === "warning")
    .sort((a, b) => rank[a.status as keyof typeof rank] - rank[b.status as keyof typeof rank]);
  const open = data.filter((d) => d.status !== "passed").length - findings.length;
  return (
    <Panel
      title={
        findings.length > 0
          ? t("Needs attention: {n}", { n: findings.length })
          : open < data.length
            ? t("No problem found in what could be checked")
            : t("Nothing could be checked")
      }
      action={
        <Link to="/diagnostics" className="font-medium text-accent hover:underline">
          {t("All diagnostics")}
        </Link>
      }
    >
      <ul className="divide-y [&>li]:py-2.5 [&>li]:first:pt-0 [&>li]:last:pb-0">
        {findings.map((f) => (
          <li key={f.id} className="flex items-start gap-3">
            <StatusBadge status={f.status} />
            <p className="selectable min-w-0">
              <span className="font-medium">{f.title}.</span> <span className="text-muted">{f.summary}</span>
            </p>
          </li>
        ))}
        {open > 0 && (
          <li className="text-muted">{t("{n} more checks gave no answer on this computer.", { n: open })}</li>
        )}
      </ul>
    </Panel>
  );
}

function LivePanels({ sample }: { sample: LiveSample | undefined }) {
  const t = useT();
  const points = useHistory((s) => s.points);
  if (!sample) return <div className="h-52 animate-pulse rounded-lg border bg-panel" />;
  const used = sample.memory_used_bytes;
  const total = valueOf(sample.memory_total_bytes);
  return (
    <div className="grid gap-5 md:grid-cols-2 xl:grid-cols-3">
      <LivePanel
        title={t("Processor use")}
        value={sample.cpu_percent}
        color="var(--series-1)"
        data={points.map((p) => ({ time: p.time, value: p.cpu }))}
        facts={[
          [t("Clock"), <Value key="c" reading={sample.cpu_mhz} format={megahertz} />],
          [t("Temperature"), <Value key="t" reading={sample.cpu_temperature_c} format={celsius} />],
        ]}
      />
      <LivePanel
        title={t("Memory use")}
        value={used.state === "available" && total ? { ...used, value: (used.value / total) * 100 } : used}
        color="var(--series-2)"
        data={points.map((p) => ({ time: p.time, value: p.memory }))}
        facts={[
          [t("In use"), <Value key="u" reading={used} format={bytes} />],
          [t("Usable"), <Value key="a" reading={sample.memory_total_bytes} format={bytes} />],
        ]}
      />
      {sample.gpus.map((g) => (
        <LivePanel
          key={g.id}
          title={sample.gpus.length > 1 ? g.model : t("Graphics use")}
          value={g.utilization_percent}
          color="var(--series-3)"
          data={points.map((p) => ({ time: p.time, value: p.gpu[g.id] }))}
          facts={[
            [t("Clock"), <Value key="c" reading={g.core_mhz} format={megahertz} />],
            [t("Temperature"), <Value key="t" reading={g.temperature_c} format={celsius} />],
          ]}
        />
      ))}
    </div>
  );
}

function LivePanel(props: {
  title: string;
  value: Reading<number>;
  color: string;
  data: { time: number; value: number | undefined }[];
  facts: [string, React.ReactNode][];
}) {
  const known = props.value.state === "available";
  return (
    <section className="flex flex-col rounded-lg border bg-panel p-4">
      <div className="flex items-baseline justify-between gap-3">
        <h2 className="truncate font-semibold">{props.title}</h2>
        <span className={known ? "text-xl font-semibold tabular-nums" : undefined}>
          <Value reading={props.value} format={(v) => percent(v)} />
        </span>
      </div>
      <div className="my-3">
        {known ? (
          <LiveChart data={props.data} color={props.color} label={props.title} />
        ) : (
          <div className="hatched h-24 rounded" />
        )}
      </div>
      <dl className="mt-auto grid grid-cols-2 gap-4">
        {props.facts.map(([label, value]) => (
          <div key={label}>
            <dt className="text-[13px] text-muted">{label}</dt>
            <dd className="font-medium tabular-nums">{value}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

function StoragePanel({ storage }: { storage: Reading<StorageInfo> }) {
  const t = useT();
  return (
    <Panel title={t("Disk space")}>
      {storage.state !== "available" ? (
        <MissingSection reason={storage.reason} />
      ) : (
        <ul className="space-y-4">
          {storage.value.volumes.map((v) => {
            const total = valueOf(v.total_bytes);
            const free = valueOf(v.free_bytes);
            const known = total !== undefined && free !== undefined && total > 0;
            const share = known ? ((total - free) / total) * 100 : 0;
            return (
              <li key={v.mount}>
                <div className="mb-1.5 flex justify-between gap-4">
                  <span className="truncate font-medium">
                    {v.mount} <span className="font-normal text-muted">{valueOf(v.label)}</span>
                  </span>
                  {known ? (
                    <span className="shrink-0 text-muted tabular-nums">
                      {t("{free} free of {total}", { free: bytes(free), total: bytes(total) })}
                    </span>
                  ) : (
                    <Value reading={v.total_bytes} />
                  )}
                </div>
                {known && (
                  <Meter value={share} tone={share > 90 ? "warn" : "accent"} label={`${v.mount} ${percent(share)}`} />
                )}
              </li>
            );
          })}
        </ul>
      )}
    </Panel>
  );
}

function BatteryPanel({ batteries }: { batteries: Reading<BatteryInfo[]> }) {
  const t = useT();
  const states: Record<string, Text> = {
    charging: "Charging",
    discharging: "On battery",
    idle: "Not charging",
    critical: "Critical",
  };
  return (
    <Panel title={t("Battery")}>
      {batteries.state !== "available" ? (
        <MissingSection reason={batteries.reason} />
      ) : batteries.value.length === 0 ? (
        <p className="text-muted">{t("No battery is installed. This is normal for a desktop computer.")}</p>
      ) : (
        batteries.value.map((b, i) => (
          <dl key={i} className="grid grid-cols-2 gap-x-6 gap-y-3">
            {(
              [
                [t("Capacity left"), <Value key="h" reading={b.health_percent} format={(v) => percent(v)} />],
                [t("Charge"), <Value key="c" reading={b.charge_percent} format={(v) => percent(v)} />],
                [t("Charge cycles"), <Value key="y" reading={b.cycle_count} />],
                [t("State"), <Value key="s" reading={b.state} format={(s) => t(states[s] ?? "Unknown")} />],
              ] as const
            ).map(([label, value]) => (
              <div key={label}>
                <dt className="text-[13px] text-muted">{label}</dt>
                <dd className="font-semibold">{value}</dd>
              </div>
            ))}
          </dl>
        ))
      )}
    </Panel>
  );
}

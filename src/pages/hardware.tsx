import { useState, type ReactNode } from "react";
import { useSearchParams } from "react-router";
import {
  ErrorState,
  Loading,
  MissingSection,
  PageTitle,
  Panel,
  SecretValue,
  SpecList,
  Tag,
  Value,
} from "@/components/common";
import { Meter } from "@/components/meter";
import { Button } from "@/components/ui/button";
import { Tabs } from "@/components/ui/controls";
import type { Drive, DriveHealth, DriveKind, Inventory, NetworkKind, Reading } from "@/ipc/model";
import {
  bytes,
  celsius,
  count,
  date,
  dateTime,
  decimal,
  decimalBytes,
  linkSpeed,
  megahertz,
  percent,
} from "@/lib/format";
import { useT } from "@/lib/i18n";
import { useInventory, useLive } from "@/lib/inventory";
import { valueOf } from "@/lib/reading";

const PARTS = ["cpu", "gpu", "memory", "board", "storage", "display", "battery", "network", "os"] as const;
type Part = (typeof PARTS)[number];

export function HardwarePage() {
  const t = useT();
  const [params, setParams] = useSearchParams();
  const requested = params.get("part") as Part;
  const part = PARTS.includes(requested) ? requested : "cpu";
  const { data, error, refetch } = useInventory();
  const labels: Record<Part, string> = {
    cpu: t("Processor"),
    gpu: t("Graphics"),
    memory: t("Memory"),
    board: t("Motherboard"),
    storage: t("Storage"),
    display: t("Display"),
    battery: t("Battery"),
    network: t("Network"),
    os: t("Windows"),
  };
  return (
    <>
      <PageTitle
        title={t("Hardware")}
        lead={t("Point at a value to see where it came from. Hatched values were not revealed by this computer.")}
      />
      {error && <ErrorState error={error} onRetry={() => void refetch()} />}
      {!data && !error && <Loading text={t("Reading hardware. This takes a few seconds.")} />}
      {data && (
        <Tabs
          value={part}
          onChange={(p) => setParams({ part: p }, { replace: true })}
          tabs={PARTS.map((id) => ({ id, label: labels[id] }))}
        >
          <div className="space-y-5">
            <Section part={part} inventory={data} />
          </div>
        </Tabs>
      )}
    </>
  );
}

function Section({ part, inventory }: { part: Part; inventory: Inventory }) {
  switch (part) {
    case "cpu":
      return <Cpu inventory={inventory} />;
    case "gpu":
      return <Gpu inventory={inventory} />;
    case "memory":
      return <Memory inventory={inventory} />;
    case "board":
      return <Board inventory={inventory} />;
    case "storage":
      return <Storage inventory={inventory} />;
    case "display":
      return <Displays inventory={inventory} />;
    case "battery":
      return <Batteries inventory={inventory} />;
    case "network":
      return <Network inventory={inventory} />;
    case "os":
      return <Os inventory={inventory} />;
  }
}

function When<T>({ reading, children }: { reading: Reading<T>; children: (value: T) => ReactNode }) {
  return reading.state === "available" ? children(reading.value) : <MissingSection reason={reading.reason} />;
}

const kilobytes = (kb: number) => (kb >= 1024 ? `${decimal(kb / 1024)} MB` : `${kb} KB`);

function Cpu({ inventory }: { inventory: Inventory }) {
  const t = useT();
  const live = useLive().data;
  return (
    <When reading={inventory.cpu}>
      {(c) => (
        <>
          <Panel title={valueOf(c.model) ?? t("Processor")}>
            <SpecList
              rows={[
                [t("Manufacturer"), <Value reading={c.vendor} />],
                [t("Family"), <Value reading={c.family} />],
                [t("Generation"), <Value reading={c.generation} />],
                [t("Architecture"), <Value reading={c.architecture} />],
                [t("Physical cores"), <Value reading={c.physical_cores} />],
                [t("Logical processors"), <Value reading={c.logical_processors} />],
                [t("Base clock"), <Value reading={c.base_mhz} format={megahertz} />],
                [t("Maximum clock"), <Value reading={c.max_mhz} format={megahertz} />],
                ...(live
                  ? ([
                      [t("Current clock"), <Value reading={live.cpu_mhz} format={megahertz} />],
                      [t("Temperature"), <Value reading={live.cpu_temperature_c} format={celsius} />],
                    ] as [string, ReactNode][])
                  : []),
                [t("Socket"), <Value reading={c.socket} />],
                [t("Rated power (TDP)"), <Value reading={c.tdp_watts} format={(w) => `${w} W`} />],
                [t("Identifier"), <Value reading={c.signature} />],
              ]}
            />
          </Panel>
          <div className="grid gap-5 lg:grid-cols-2">
            <Panel title={t("Cache")}>
              <SpecList
                rows={[
                  [t("Level 1 data"), <Value reading={c.l1_data_kb} format={kilobytes} />],
                  [t("Level 1 instruction"), <Value reading={c.l1_instruction_kb} format={kilobytes} />],
                  [t("Level 2"), <Value reading={c.l2_kb} format={kilobytes} />],
                  [t("Level 3"), <Value reading={c.l3_kb} format={kilobytes} />],
                ]}
              />
            </Panel>
            <Panel title={t("Features")}>
              <SpecList
                rows={[
                  [t("Virtualization supported"), <Value reading={c.virtualization_supported} />],
                  [t("Virtualization enabled"), <Value reading={c.virtualization_enabled} />],
                ]}
              />
              <div className="mt-3 flex flex-wrap gap-1.5">
                {(valueOf(c.instruction_sets) ?? []).map((s) => (
                  <Tag key={s} text={s} />
                ))}
              </div>
            </Panel>
          </div>
        </>
      )}
    </When>
  );
}

function Gpu({ inventory }: { inventory: Inventory }) {
  const t = useT();
  const live = useLive().data;
  const kinds = { integrated: t("Integrated"), dedicated: t("Dedicated"), software: t("Software") };
  return (
    <When reading={inventory.gpus}>
      {(gpus) =>
        gpus.length === 0 ? (
          <MissingSection reason={t("Windows reports no graphics adapter.")} />
        ) : (
          gpus.map((g) => {
            const now = live?.gpus.find((l) => l.id === g.id);
            return (
              <Panel key={g.id} title={g.model}>
                <SpecList
                  rows={[
                    [t("Manufacturer"), <Value reading={g.vendor} />],
                    [t("Type"), <Value reading={g.kind} format={(k) => kinds[k]} />],
                    [t("Dedicated memory"), <Value reading={g.dedicated_bytes} format={bytes} />],
                    [t("Shared memory"), <Value reading={g.shared_bytes} format={bytes} />],
                    [t("Driver version"), <Value reading={g.driver_version} />],
                    [t("Driver date"), <Value reading={g.driver_date} format={date} />],
                    ...(now
                      ? ([
                          [t("Current use"), <Value reading={now.utilization_percent} format={(v) => percent(v)} />],
                          [t("Dedicated memory in use"), <Value reading={now.dedicated_used_bytes} format={bytes} />],
                          [t("Temperature"), <Value reading={now.temperature_c} format={celsius} />],
                          [t("Core clock"), <Value reading={now.core_mhz} format={megahertz} />],
                          [t("Memory clock"), <Value reading={now.memory_mhz} format={megahertz} />],
                        ] as [string, ReactNode][])
                      : []),
                  ]}
                />
              </Panel>
            );
          })
        )
      }
    </When>
  );
}

function Memory({ inventory }: { inventory: Inventory }) {
  const t = useT();
  const live = useLive().data;
  const speed = (v: number) => `${count(v)} MT/s`;
  return (
    <When reading={inventory.memory}>
      {(m) => (
        <>
          <Panel title={t("Summary")}>
            <SpecList
              rows={[
                [t("Installed"), <Value reading={m.installed_bytes} format={bytes} />],
                [t("Usable by Windows"), <Value reading={m.usable_bytes} format={bytes} />],
                ...(live
                  ? ([[t("In use now"), <Value reading={live.memory_used_bytes} format={bytes} />]] as [
                      string,
                      ReactNode,
                    ][])
                  : []),
                [t("Slots in use"), <Value reading={m.slots_populated} />],
                [t("Slots in total"), <Value reading={m.slots_total} />],
                [t("Maximum supported"), <Value reading={m.max_capacity_bytes} format={bytes} />],
              ]}
            />
          </Panel>
          <When reading={m.modules}>
            {(modules) => (
              <div className="grid gap-5 lg:grid-cols-2">
                {modules.map((d) => (
                  <Panel key={d.slot} title={d.slot}>
                    <dl className="divide-y">
                      <Row label={t("Capacity")} value={<Value reading={d.capacity_bytes} format={bytes} />} />
                      <Row label={t("Type")} value={<Value reading={d.memory_type} />} />
                      <Row label={t("Form factor")} value={<Value reading={d.form_factor} />} />
                      <Row label={t("Manufacturer")} value={<Value reading={d.manufacturer} />} />
                      <Row label={t("Part number")} value={<Value reading={d.part_number} />} />
                      <Row label={t("Configured speed")} value={<Value reading={d.configured_mts} format={speed} />} />
                      <Row label={t("Rated speed")} value={<Value reading={d.rated_mts} format={speed} />} />
                      <Row label={t("Serial number")} value={<SecretValue reading={d.serial} />} />
                    </dl>
                  </Panel>
                ))}
              </div>
            )}
          </When>
          <p className="text-[13px] text-muted">
            {t(
              "Speeds are the values recorded by the firmware, not a measurement. Use the memory benchmark to measure.",
            )}
          </p>
        </>
      )}
    </When>
  );
}

function Row({ label, value }: { label: string; value: ReactNode }) {
  return (
    <div className="flex items-baseline justify-between gap-4 py-2">
      <dt className="shrink-0 text-muted">{label}</dt>
      <dd className="min-w-0 text-right font-medium">{value}</dd>
    </div>
  );
}

function Board({ inventory }: { inventory: Inventory }) {
  const t = useT();
  return (
    <When reading={inventory.board}>
      {(b) => (
        <>
          <Panel title={t("Motherboard")}>
            <SpecList
              rows={[
                [t("Manufacturer"), <Value reading={b.manufacturer} />],
                [t("Model"), <Value reading={b.product} />],
                [t("Revision"), <Value reading={b.version} />],
                [t("Chipset"), <Value reading={b.chipset} />],
                [t("Serial number"), <SecretValue reading={b.serial} />],
              ]}
            />
          </Panel>
          <Panel title={t("Firmware and security")}>
            <SpecList
              rows={[
                [t("BIOS manufacturer"), <Value reading={b.bios_vendor} />],
                [t("BIOS version"), <Value reading={b.bios_version} />],
                [t("BIOS date"), <Value reading={b.bios_date} />],
                [t("UEFI mode"), <Value reading={b.uefi} />],
                [t("Secure Boot on"), <Value reading={b.secure_boot} />],
                [t("TPM version"), <Value reading={b.tpm_version} />],
              ]}
            />
          </Panel>
          <Panel title={t("Expansion slots")}>
            <When reading={b.expansion_slots}>
              {(slots) => (
                <ul className="divide-y">
                  {slots.map((s, i) => (
                    <li key={i} className="flex justify-between gap-4 py-2">
                      <span className="font-medium">{s.name}</span>
                      <span className="text-muted">
                        {s.kind}, <Value reading={s.in_use} format={(u) => t(u ? "in use" : "free")} />
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </When>
          </Panel>
        </>
      )}
    </When>
  );
}

export const DRIVE_KIND: Record<DriveKind, string> = {
  hdd: "Hard disk (HDD)",
  sata_ssd: "SATA SSD",
  nvme_ssd: "NVMe SSD",
  ssd: "SSD",
  usb: "USB drive",
  memory_card: "Memory card",
  virtual: "Virtual drive",
  other: "Other",
};

function Storage({ inventory }: { inventory: Inventory }) {
  const t = useT();
  return (
    <When reading={inventory.storage}>
      {({ drives, volumes }) => (
        <>
          {drives.length === 0 && <MissingSection reason={t("Windows reports no physical drive.")} />}
          {drives.map((d) => (
            <DrivePanel key={d.index} drive={d} />
          ))}
          <Panel title={t("Volumes")}>
            <p className="mb-3 text-muted">{t("Free space on a volume says nothing about the health of the drive.")}</p>
            <ul className="divide-y">
              {volumes.map((v) => {
                const total = valueOf(v.total_bytes);
                const free = valueOf(v.free_bytes);
                const index = valueOf(v.drive_index);
                return (
                  <li key={v.mount} className="grid grid-cols-[1fr_auto_10rem] items-center gap-6 py-2.5">
                    <span>
                      <span className="font-medium">{v.mount}</span>{" "}
                      <span className="text-muted">
                        {[
                          valueOf(v.label),
                          valueOf(v.file_system),
                          index === undefined ? undefined : t("on drive {n}", { n: index }),
                        ]
                          .filter(Boolean)
                          .join(", ")}
                      </span>
                    </span>
                    <span className="text-muted tabular-nums">
                      {total !== undefined && free !== undefined ? (
                        t("{free} free of {total}", { free: bytes(free), total: bytes(total) })
                      ) : (
                        <Value reading={v.total_bytes} />
                      )}
                    </span>
                    {total !== undefined && free !== undefined && total > 0 && (
                      <Meter value={((total - free) / total) * 100} label={v.mount} />
                    )}
                  </li>
                );
              })}
            </ul>
          </Panel>
        </>
      )}
    </When>
  );
}

function DrivePanel({ drive: d }: { drive: Drive }) {
  const t = useT();
  return (
    <Panel title={valueOf(d.model) ?? t("Drive {n}", { n: d.index })}>
      <SpecList
        rows={[
          [t("Type"), <Value reading={d.kind} format={(k) => DRIVE_KIND[k]} />],
          [t("Capacity"), <Value reading={d.capacity_bytes} format={decimalBytes} />],
          [t("Manufacturer"), <Value reading={d.vendor} />],
          [t("Interface"), <Value reading={d.interface} />],
          [t("Firmware"), <Value reading={d.firmware} />],
          [t("Serial number"), <SecretValue reading={d.serial} />],
          [
            t("Partitions"),
            <Value
              reading={d.partitions}
              format={(p) => p.map((x) => `${x.kind} ${bytes(x.size_bytes)}`).join(", ")}
            />,
          ],
        ]}
      />
      <h3 className="mt-5 mb-1 font-semibold">{t("Device health data")}</h3>
      <When reading={d.health}>{(h) => <Health health={h} />}</When>
    </Panel>
  );
}

function Health({ health: h }: { health: DriveHealth }) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const pct = (v: number) => percent(v);
  return (
    <>
      <SpecList
        rows={[
          [
            t("Drive's own verdict"),
            <Value
              reading={h.self_assessment_ok}
              format={(ok) => t(ok ? "No failure predicted" : "Failure predicted")}
            />,
          ],
          [
            t("Critical warnings"),
            <Value reading={h.warnings} format={(w) => (w.length === 0 ? t("None") : w.join(", "))} />,
          ],
          [t("Temperature"), <Value reading={h.temperature_c} format={celsius} />],
          [t("Power-on time"), <Value reading={h.power_on_hours} format={(v) => t("{n} hours", { n: count(v) })} />],
          [t("Power cycles"), <Value reading={h.power_cycles} format={count} />],
          [t("Total written"), <Value reading={h.host_writes_bytes} format={decimalBytes} />],
          [t("Rated life used"), <Value reading={h.percentage_used} format={pct} />],
          [t("Spare blocks left"), <Value reading={h.available_spare} format={pct} />],
          [t("Media errors"), <Value reading={h.media_errors} format={count} />],
          [t("Unsafe shutdowns"), <Value reading={h.unsafe_shutdowns} format={count} />],
          [t("Reallocated sectors"), <Value reading={h.reallocated_sectors} format={count} />],
          [t("Pending sectors"), <Value reading={h.pending_sectors} format={count} />],
        ]}
      />
      {h.attributes.length > 0 && (
        <>
          <Button size="sm" className="mt-3" onClick={() => setOpen(!open)} aria-expanded={open}>
            {t(open ? "Hide SMART attributes" : "Show SMART attributes")}
          </Button>
          {open && (
            <table className="selectable mt-3 w-full text-left tabular-nums">
              <thead className="text-muted">
                <tr className="border-b [&_th]:py-1.5 [&_th]:font-medium">
                  <th>ID</th>
                  <th>{t("Attribute")}</th>
                  <th className="text-right">{t("Current")}</th>
                  <th className="text-right">{t("Worst")}</th>
                  <th className="text-right">{t("Threshold")}</th>
                  <th className="text-right">{t("Raw value")}</th>
                </tr>
              </thead>
              <tbody>
                {h.attributes.map((a) => (
                  <tr key={a.id} className="border-b last:border-b-0 [&_td]:py-1.5">
                    <td>{a.id}</td>
                    <td>{a.name}</td>
                    <td className="text-right">{a.current}</td>
                    <td className="text-right">{a.worst}</td>
                    <td className="text-right">{a.threshold ?? t("Unknown")}</td>
                    <td className="text-right">{a.raw}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </>
      )}
    </>
  );
}

function Displays({ inventory }: { inventory: Inventory }) {
  const t = useT();
  return (
    <When reading={inventory.displays}>
      {(displays) =>
        displays.length === 0 ? (
          <MissingSection reason={t("Windows reports no active display.")} />
        ) : (
          displays.map((d, i) => (
            <Panel key={i} title={valueOf(d.name) ?? t("Display {n}", { n: i + 1 })}>
              <SpecList
                rows={[
                  [t("Manufacturer"), <Value reading={d.manufacturer} />],
                  [t("Built-in"), <Value reading={d.internal} />],
                  [t("Active resolution"), <Pair width={d.width} height={d.height} />],
                  [t("Native resolution"), <Pair width={d.native_width} height={d.native_height} />],
                  [t("Refresh rate"), <Value reading={d.refresh_hz} format={(v) => `${decimal(v, 2)} Hz`} />],
                  [t("Screen size"), <Value reading={d.diagonal_inches} format={(v) => `${decimal(v)}″`} />],
                  [
                    t("Color depth"),
                    <Value reading={d.bits_per_channel} format={(v) => t("{n} bits per channel", { n: v })} />,
                  ],
                  [t("HDR supported"), <Value reading={d.hdr_supported} />],
                  [t("HDR on"), <Value reading={d.hdr_enabled} />],
                  [t("Connection"), <Value reading={d.connection} />],
                  [t("Year of manufacture"), <Value reading={d.manufacture_year} />],
                  [t("Serial number"), <SecretValue reading={d.serial} />],
                ]}
              />
            </Panel>
          ))
        )
      }
    </When>
  );
}

function Pair({ width, height }: { width: Reading<number>; height: Reading<number> }) {
  const h = valueOf(height);
  return <Value reading={width} format={(w) => `${w} × ${h ?? "?"}`} />;
}

function Batteries({ inventory }: { inventory: Inventory }) {
  const t = useT();
  const mwh = (v: number) => `${decimal(v / 1000)} Wh`;
  return (
    <When reading={inventory.batteries}>
      {(batteries) =>
        batteries.length === 0 ? (
          <MissingSection reason={t("No battery is installed. This is normal for a desktop computer.")} />
        ) : (
          batteries.map((b, i) => (
            <Panel key={i} title={valueOf(b.model) ?? t("Battery")}>
              <SpecList
                rows={[
                  [t("Manufacturer"), <Value reading={b.manufacturer} />],
                  [t("Chemistry"), <Value reading={b.chemistry} />],
                  [t("Design capacity"), <Value reading={b.design_mwh} format={mwh} />],
                  [t("Full charge capacity"), <Value reading={b.full_charge_mwh} format={mwh} />],
                  [t("Capacity left"), <Value reading={b.health_percent} format={(v) => percent(v, 1)} />],
                  [t("Charge"), <Value reading={b.charge_percent} format={(v) => percent(v)} />],
                  [t("Charge cycles"), <Value reading={b.cycle_count} />],
                  [t("Voltage"), <Value reading={b.voltage_mv} format={(v) => `${decimal(v / 1000, 2)} V`} />],
                  [t("Temperature"), <Value reading={b.temperature_c} format={celsius} />],
                  [t("Serial number"), <SecretValue reading={b.serial} />],
                ]}
              />
            </Panel>
          ))
        )
      }
    </When>
  );
}

const NETWORK_KIND: Record<NetworkKind, string> = {
  ethernet: "Ethernet",
  wi_fi: "Wi-Fi",
  bluetooth: "Bluetooth",
  cellular: "Cellular",
  other: "Other",
};

function Network({ inventory }: { inventory: Inventory }) {
  const t = useT();
  return (
    <When reading={inventory.network}>
      {(adapters) =>
        adapters.length === 0 ? (
          <MissingSection reason={t("Windows reports no physical network adapter.")} />
        ) : (
          adapters.map((n) => (
            <Panel
              key={n.name}
              title={n.model}
              action={
                <Tag
                  text={t(n.connected ? "Connected" : "Not connected")}
                  className={n.connected ? "bg-good-soft text-good" : undefined}
                />
              }
            >
              <SpecList
                rows={[
                  [t("Name"), n.name],
                  [t("Type"), NETWORK_KIND[n.kind]],
                  [t("Manufacturer"), <Value reading={n.manufacturer} />],
                  [t("Driver version"), <Value reading={n.driver_version} />],
                  [t("Link speed"), <Value reading={n.link_bps} format={linkSpeed} />],
                  [t("MAC address"), <SecretValue reading={n.mac} />],
                  ["IPv4", <SecretValue reading={n.ipv4} />],
                  ["IPv6", <SecretValue reading={n.ipv6} />],
                ]}
              />
            </Panel>
          ))
        )
      }
    </When>
  );
}

function Os({ inventory }: { inventory: Inventory }) {
  const t = useT();
  const system = valueOf(inventory.system);
  const board = valueOf(inventory.board);
  return (
    <When reading={inventory.os}>
      {(o) => (
        <Panel title={t("Windows")}>
          <SpecList
            rows={[
              [t("Edition"), <Value reading={o.edition} />],
              [t("Version"), <Value reading={o.version} />],
              [t("Build"), <Value reading={o.build} />],
              [t("Architecture"), <Value reading={o.architecture} />],
              [t("Installed"), <Value reading={o.installed_at} format={dateTime} />],
              [t("Last start"), <Value reading={o.booted_at} format={dateTime} />],
              ...(system
                ? ([[t("Computer name"), <SecretValue reading={system.hostname} />]] as [string, ReactNode][])
                : []),
              ...(board
                ? ([
                    [t("Secure Boot on"), <Value reading={board.secure_boot} />],
                    [t("TPM version"), <Value reading={board.tpm_version} />],
                  ] as [string, ReactNode][])
                : []),
            ]}
          />
        </Panel>
      )}
    </When>
  );
}

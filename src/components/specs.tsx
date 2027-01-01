import { ArrowRight } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router";
import { MissingSection, Panel, SpecList, Value } from "@/components/common";
import type { Inventory, NetworkKind, Reading } from "@/ipc/model";
import { bytes, celsius, count, decimal, decimalBytes, linkSpeed, megahertz, percent } from "@/lib/format";
import { useT, type Text } from "@/lib/i18n";
import { DRIVE_KIND } from "@/lib/inventory";
import { valueOf } from "@/lib/reading";

type Rows = [label: string, value: ReactNode][];

/** One part of the computer, with a link to everything that is known about it. */
function Part(props: { part: string; title: Text; name?: string; children: ReactNode }) {
  const t = useT();
  return (
    <section className="py-5 first:pt-0 last:pb-0">
      <div className="mb-1 flex items-baseline justify-between gap-4">
        <h3 className="min-w-0">
          <span className="text-muted">{t(props.title)}</span>
          {props.name && <span className="selectable ml-3 text-base font-semibold break-words">{props.name}</span>}
        </h3>
        <Link
          to={`/hardware?part=${props.part}`}
          aria-label={`${t("All details")}: ${t(props.title)}`}
          className="flex shrink-0 items-center gap-1 font-medium text-accent hover:underline [&_svg]:size-3.5"
        >
          {t("All details")}
          <ArrowRight />
        </Link>
      </div>
      {props.children}
    </section>
  );
}

/** The values of a part, or the reason why there are none. */
function rows<T>(reading: Reading<T>, list: (value: T) => Rows) {
  return reading.state === "available" ? (
    <SpecList rows={list(reading.value)} />
  ) : (
    <MissingSection reason={reading.reason} />
  );
}

/** What is inside the computer, on one page: the values that decide what it is worth. */
export function Specifications({ inventory: inv }: { inventory: Inventory }) {
  const t = useT();
  const gpuKind = { integrated: t("Integrated"), dedicated: t("Dedicated"), software: t("Software") };
  const os = valueOf(inv.os);
  const board = valueOf(inv.board);
  const wireless = (kind: NetworkKind) => valueOf(inv.network)?.find((a) => a.kind === kind);
  const wifi = wireless("wi_fi");
  const bluetooth = wireless("bluetooth");
  return (
    <Panel title={t("Inside this computer")}>
      <div className="divide-y">
        <Part part="cpu" title="Processor" name={valueOf(valueOf(inv.cpu)?.model)}>
          {rows(inv.cpu, (c) => [
            [t("Generation"), <Value reading={c.generation} />],
            [t("Physical cores"), <Value reading={c.physical_cores} />],
            [t("Logical processors"), <Value reading={c.logical_processors} />],
            [t("Base clock"), <Value reading={c.base_mhz} format={megahertz} />],
            [t("Maximum clock"), <Value reading={c.max_mhz} format={megahertz} />],
            [t("Level 3"), <Value reading={c.l3_kb} format={(kb) => bytes(kb * 1024)} />],
          ])}
        </Part>
        <Part part="memory" title="Memory">
          {rows(inv.memory, (m) => [
            [t("Installed"), <Value reading={m.installed_bytes} format={bytes} />],
            [t("Usable by Windows"), <Value reading={m.usable_bytes} format={bytes} />],
            [t("Slots in use"), <Value reading={m.slots_populated} />],
            [t("Slots in total"), <Value reading={m.slots_total} />],
            [t("Maximum supported"), <Value reading={m.max_capacity_bytes} format={bytes} />],
            ...(valueOf(m.modules) ?? []).map((d): Rows[number] => [
              d.slot,
              <>
                <Value reading={d.capacity_bytes} format={bytes} /> <Value reading={d.memory_type} />{" "}
                <Value reading={d.configured_mts} format={(v) => `${count(v)} MT/s`} />
              </>,
            ]),
          ])}
        </Part>
        {valueOf(inv.storage)?.drives.map((d) => (
          <Part key={d.index} part="storage" title="Storage" name={valueOf(d.model)}>
            <SpecList
              rows={[
                [t("Type"), <Value reading={d.kind} format={(k) => DRIVE_KIND[k]} />],
                [t("Capacity"), <Value reading={d.capacity_bytes} format={decimalBytes} />],
              ]}
            />
            {rows(d.health, (h) => [
              [t("Rated life used"), <Value reading={h.percentage_used} format={(v) => percent(v)} />],
              [
                t("Power-on time"),
                <Value reading={h.power_on_hours} format={(v) => t("{n} hours", { n: count(v) })} />,
              ],
              [t("Total written"), <Value reading={h.host_writes_bytes} format={decimalBytes} />],
              [t("Power cycles"), <Value reading={h.power_cycles} format={count} />],
              [t("Temperature"), <Value reading={h.temperature_c} format={celsius} />],
            ])}
          </Part>
        )) ?? (
          <Part part="storage" title="Storage">
            {rows(inv.storage, () => [])}
          </Part>
        )}
        {valueOf(inv.gpus)?.map((g) => (
          <Part key={g.id} part="gpu" title="Graphics" name={g.model}>
            <SpecList
              rows={[
                [t("Type"), <Value reading={g.kind} format={(k) => gpuKind[k]} />],
                [t("Dedicated memory"), <Value reading={g.dedicated_bytes} format={bytes} />],
                [t("Driver version"), <Value reading={g.driver_version} />],
              ]}
            />
          </Part>
        )) ?? (
          <Part part="gpu" title="Graphics">
            {rows(inv.gpus, () => [])}
          </Part>
        )}
        {(valueOf(inv.displays) ?? []).map((d, i) => (
          <Part key={i} part="display" title="Display" name={valueOf(d.name)}>
            <SpecList
              rows={[
                [t("Screen size"), <Value reading={d.diagonal_inches} format={(v) => `${decimal(v)}″`} />],
                [
                  t("Native resolution"),
                  <Value reading={d.native_width} format={(w) => `${w} × ${valueOf(d.native_height) ?? "?"}`} />,
                ],
                [t("Refresh rate"), <Value reading={d.refresh_hz} format={(v) => `${decimal(v, 2)} Hz`} />],
                [t("Year of manufacture"), <Value reading={d.manufacture_year} />],
              ]}
            />
          </Part>
        ))}
        {(valueOf(inv.batteries) ?? []).map((b, i) => (
          <Part key={i} part="battery" title="Battery" name={valueOf(b.model)}>
            <SpecList
              rows={[
                [t("Capacity left"), <Value reading={b.health_percent} format={(v) => percent(v)} />],
                [t("Charge cycles"), <Value reading={b.cycle_count} />],
                [t("Design capacity"), <Value reading={b.design_mwh} format={wattHours} />],
                [t("Full charge capacity"), <Value reading={b.full_charge_mwh} format={wattHours} />],
              ]}
            />
          </Part>
        ))}
        <Part
          part="board"
          title="Motherboard"
          name={[valueOf(board?.manufacturer), valueOf(board?.product)].filter(Boolean).join(" ")}
        >
          {rows(inv.board, (b) => [
            [t("BIOS version"), <Value reading={b.bios_version} />],
            [t("BIOS date"), <Value reading={b.bios_date} />],
            [t("TPM version"), <Value reading={b.tpm_version} />],
            [t("Secure Boot on"), <Value reading={b.secure_boot} />],
          ])}
        </Part>
        <Part part="os" title="Windows" name={valueOf(os?.edition)}>
          {rows(inv.os, (o) => [
            [t("Version"), <Value reading={o.version} />],
            [t("Build"), <Value reading={o.build} />],
          ])}
        </Part>
        <Part part="network" title="Network">
          {rows(inv.network, () => [
            ["Wi-Fi", wifi?.model ?? t("Not present")],
            ["Bluetooth", bluetooth?.model ?? t("Not present")],
            ...(wifi?.connected
              ? ([[t("Link speed"), <Value reading={wifi.link_bps} format={linkSpeed} />]] as Rows)
              : []),
          ])}
        </Part>
      </div>
    </Panel>
  );
}

const wattHours = (mwh: number) => `${decimal(mwh / 1000)} Wh`;

import { useMemo } from "react";
import type { Inventory, Reading } from "@/ipc/model";
import { NAV } from "@/pages/routes";
import { decimalBytes } from "./format";
import { translate, useLanguage } from "./i18n";
import { useInventory } from "./inventory";

export interface SearchEntry {
  path: string;
  title: string;
  detail: string;
}

const value = <T>(reading: Reading<T> | undefined) => (reading?.state === "available" ? reading.value : undefined);

export function hardwareEntries(inventory: Inventory): SearchEntry[] {
  const out: SearchEntry[] = [];
  const add = (tab: string, title: string | undefined, detail: string) => {
    if (title) out.push({ path: `/hardware?part=${tab}`, title, detail });
  };
  add("cpu", value(value(inventory.cpu)?.model), "CPU");
  for (const g of value(inventory.gpus) ?? []) add("gpu", g.model, "GPU");
  for (const m of value(value(inventory.memory)?.modules) ?? [])
    add("memory", value(m.part_number) ?? value(m.manufacturer), `RAM ${m.slot}`);
  const board = value(inventory.board);
  add("board", value(board?.product), "Motherboard");
  add("board", value(board?.bios_version), "BIOS");
  for (const d of value(inventory.storage)?.drives ?? [])
    add("storage", value(d.model), `Drive ${d.index} ${decimalBytes(value(d.capacity_bytes) ?? 0)}`);
  for (const d of value(inventory.displays) ?? []) add("display", value(d.name), "Display");
  for (const b of value(inventory.batteries) ?? []) add("battery", value(b.model), "Battery");
  for (const n of value(inventory.network) ?? []) add("network", n.model, `Network ${n.name}`);
  add("os", value(value(inventory.os)?.edition), "Operating system");
  return out;
}

export function useSearchIndex(): SearchEntry[] {
  const language = useLanguage((s) => s.language);
  const { data } = useInventory();
  return useMemo(() => {
    const pages = NAV.flatMap(({ group, routes }) =>
      routes.map((r) => ({ path: r.path, title: translate(language, r.title), detail: translate(language, group) })),
    );
    return [...pages, ...(data ? hardwareEntries(data) : [])];
  }, [data, language]);
}

import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { BenchmarkRun } from "@/ipc/model";
import { change, comparable, previous } from "@/lib/benchmarks";
import { bn } from "@/lib/bn";
import { best, compare, differs } from "@/lib/compare";
import { fileName } from "@/lib/files";
import { bytes, dateTime, decimalBytes, duration, linkSpeed, megahertz } from "@/lib/format";
import { translate } from "@/lib/i18n";
import { PHYSICAL_ITEMS } from "@/lib/physical";
import { coverage } from "@/lib/reading";
import { hardwareEntries } from "@/lib/search";
import { available, inspection, inventory, missing } from "./data";

const run = (value: number, extra: Partial<BenchmarkRun> = {}): BenchmarkRun => ({
  id: String(value),
  at: "2026-01-01T00:00:00Z",
  suite_version: 1,
  kind: "memory",
  config: "a",
  metrics: [
    { id: "read", label: "Read", value, unit: "MB/s", higher_is_better: true },
    { id: "latency", label: "Latency", value, unit: "ns", higher_is_better: false },
  ],
  elapsed_ms: 1,
  temperature_start_c: null,
  temperature_end_c: null,
  cpu_model: "cpu",
  ...extra,
});

describe("format", () => {
  it("uses the unit system that users see elsewhere", () => {
    expect(bytes(17179869184)).toBe("16 GB");
    expect(decimalBytes(512110190592)).toBe("512 GB");
    expect(decimalBytes(2000398934016)).toBe("2 TB");
    expect(megahertz(4850)).toBe("4.85 GHz");
    expect(linkSpeed(2.5e9)).toBe("2.5 Gbps");
    expect(duration(93600)).toBe("1 d 2 h");
  });
  it("shows a damaged date as it is", () => {
    expect(dateTime("nonsense")).toBe("nonsense");
  });
});

describe("coverage", () => {
  it("counts fields and never counts a missing value as read", () => {
    expect(coverage(available({ a: available(1), b: missing(), c: available([]) }))).toEqual({ read: 2, total: 3 });
    expect(coverage(missing())).toEqual({ read: 0, total: 1 });
  });
  it("is zero for a computer that reveals nothing", () => {
    expect(coverage(inventory("minimal").cpu).read).toBe(0);
  });
});

describe("benchmarks", () => {
  it("compares only equal version, settings and processor", () => {
    expect(comparable(run(1), run(2))).toBe(true);
    for (const other of [{ suite_version: 2 }, { config: "b" }, { cpu_model: "x" }, { kind: "cpu_multi" as const }]) {
      expect(comparable(run(1), run(1, other))).toBe(false);
    }
  });
  it("skips runs that are not comparable", () => {
    const [now, foreign, old] = [run(3), run(2, { config: "b" }), run(1)];
    expect(previous([now, foreign, old], now)).toBe(old);
    expect(previous([now, foreign], now)).toBeUndefined();
  });
  it("reports an improvement as positive in both directions", () => {
    expect(change(run(110), run(100), "read")).toBeCloseTo(10);
    expect(change(run(50), run(100), "latency")).toBeCloseTo(100);
    expect(change(run(1), undefined, "read")).toBeUndefined();
    expect(change(run(1), run(0), "read")).toBeUndefined();
  });
});

describe("compare", () => {
  it("marks a best value only when there is a real difference", () => {
    expect(best([1, 2, undefined], "more")).toEqual([false, true, false]);
    expect(best([1, 2], "less")).toEqual([true, false]);
    expect(best([2, 2], "more")).toEqual([false, false]);
    expect(best([2, undefined], "more")).toEqual([false, false]);
  });
  it("never declares a winner by model, generation, cores or clock", () => {
    const other = { ...inspection(), inventory: inventory("desktop") };
    const cpu = compare([inspection(), other]).find((g) => g.title === "Processor");
    expect(cpu?.rows.some(differs)).toBe(true);
    expect(cpu?.rows.flatMap((r) => r.best)).not.toContain(true);
  });
  it("does not rank benchmarks with different settings", () => {
    const a = { ...inspection(), benchmarks: [run(1)] };
    const rows = (config: string) =>
      compare([a, { ...inspection(), benchmarks: [run(2, { config, cpu_model: "other" })] }]).at(-1)?.rows;
    expect(rows("b")?.[0]?.best).toEqual([false, false]);
    expect(rows("b")?.[0]?.note).toBeDefined();
    expect(rows("a")?.[0]?.best).toEqual([false, true]);
  });
  it("keeps unknown values unknown", () => {
    const groups = compare([inspection("document-minimal")]);
    for (const group of groups.filter((g) => g.title !== "Condition")) {
      for (const row of group.rows) expect(row.values, group.title).toEqual([undefined]);
    }
    const physical = groups.flatMap((g) => g.rows).find((r) => r.label === "Physical problems noted");
    expect(physical?.values).toEqual([undefined]);
  });
});

describe("files", () => {
  it("makes names that Windows accepts", () => {
    expect(fileName('a<b>:"/\\|?*c. ')).toBe("a b c");
    expect(fileName("ল্যাপটপ ১")).toBe("ল্যাপটপ ১");
    expect(fileName("...")).toBe("inspection");
  });
});

describe("search", () => {
  it("finds every part of a computer", () => {
    const entries = hardwareEntries(inventory("desktop"));
    expect(entries.filter((e) => e.detail === "GPU")).toHaveLength(2);
    expect(entries.some((e) => e.title.includes("5800X"))).toBe(true);
    expect(hardwareEntries(inventory("minimal"))).toEqual([]);
  });
});

describe("translations", () => {
  it("keep the placeholders of the English text", () => {
    const names = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
    for (const [english, bengali] of Object.entries(bn)) {
      expect(names(bengali), english).toEqual(names(english));
      expect(bengali.trim(), english).not.toBe("");
    }
  });
  it("fills placeholders", () => {
    expect(translate("en", "Needs attention: {n}", { n: 2 })).toBe("Needs attention: 2");
    expect(translate("bn", "Needs attention: {n}", { n: 2 })).toContain("2");
  });
});

describe("agreement with the Rust side", () => {
  it("lists the same physical checks in the same order", () => {
    const source = readFileSync("src-tauri/core/src/assessment.rs", "utf8");
    const list = source.slice(source.indexOf("PHYSICAL_ITEMS: ["), source.indexOf("];"));
    const rust = [...list.matchAll(/\("(\w+)", "/g)].map((m) => m[1]);
    expect(PHYSICAL_ITEMS.flatMap((g) => g.items.map((i) => i.id))).toEqual(rust);
  });
  it("calls only commands that are registered", () => {
    const registered = readFileSync("src-tauri/src/lib.rs", "utf8");
    const client = readFileSync("src/ipc/client.ts", "utf8");
    const used = [...client.matchAll(/call<[^(]*>\(\s*"(\w+)"/g)].map((m) => m[1]);
    expect(used.length).toBeGreaterThan(20);
    for (const command of used) expect(registered, command).toMatch(new RegExp(`::${command},`));
  });
});

describe("offline", () => {
  it("has no network access in the user interface", () => {
    const files = readdirSync("src", { recursive: true, encoding: "utf8" }).filter((f) => /\.(tsx?|css)$/.test(f));
    for (const file of files) {
      const text = readFileSync(`src/${file}`, "utf8");
      expect(text, file).not.toMatch(
        /\bfetch\(|XMLHttpRequest|WebSocket|EventSource|sendBeacon|@import\s+url|src=["']https?:/,
      );
    }
  });
});

describe("app configuration", () => {
  it("does not freeze prototypes, which stops the chart library and leaves the window empty", () => {
    const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")) as {
      app: { security: { freezePrototype?: boolean } };
    };
    expect(config.app.security.freezePrototype ?? false).toBe(false);
  });
});

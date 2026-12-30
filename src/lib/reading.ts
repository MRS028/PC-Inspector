import type { Reading } from "@/ipc/model";

export const valueOf = <T>(reading: Reading<T> | undefined): T | undefined =>
  reading?.state === "available" ? reading.value : undefined;

export interface Coverage {
  read: number;
  total: number;
}

const isReading = (value: object): value is Reading<unknown> =>
  "state" in value && ("reason" in value || "value" in value);

/** Counts how many individual fields below `node` could be read. */
export function coverage(node: unknown): Coverage {
  if (Array.isArray(node)) {
    return node.map(coverage).reduce(sum, { read: 0, total: 0 });
  }
  if (typeof node !== "object" || node === null) return { read: 0, total: 0 };
  if (isReading(node)) {
    if (node.state !== "available") return { read: 0, total: 1 };
    const inner = coverage(node.value);
    return inner.total > 0 ? inner : { read: 1, total: 1 };
  }
  return Object.values(node).map(coverage).reduce(sum, { read: 0, total: 0 });
}

const sum = (a: Coverage, b: Coverage): Coverage => ({ read: a.read + b.read, total: a.total + b.total });

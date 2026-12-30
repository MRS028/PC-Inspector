import { useEffect } from "react";
import { create } from "zustand";
import type { LiveSample } from "@/ipc/model";
import { valueOf } from "./reading";

export interface Point {
  time: number;
  cpu?: number;
  memory?: number;
  gpu: Record<string, number | undefined>;
}

const LIMIT = 90;

export const useHistory = create<{ points: Point[] }>(() => ({ points: [] }));

export function toPoint(sample: LiveSample): Point {
  const used = valueOf(sample.memory_used_bytes);
  const total = valueOf(sample.memory_total_bytes);
  return {
    time: new Date(sample.at).getTime(),
    cpu: valueOf(sample.cpu_percent),
    memory: used !== undefined && total ? (used / total) * 100 : undefined,
    gpu: Object.fromEntries(sample.gpus.map((g) => [g.id, valueOf(g.utilization_percent)])),
  };
}

export function useRecordHistory(sample: LiveSample | undefined) {
  useEffect(() => {
    if (!sample) return;
    const point = toPoint(sample);
    useHistory.setState(({ points }) =>
      points.at(-1)?.time === point.time ? { points } : { points: [...points, point].slice(-LIMIT) },
    );
  }, [sample]);
}

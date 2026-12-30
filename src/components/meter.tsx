import { cn } from "@/lib/cn";

/** Filled: known amount. The caller picks the tone from a stated rule, never from taste. */
export function Meter({
  value,
  tone = "accent",
  label,
}: {
  value: number;
  tone?: "accent" | "warn" | "bad";
  label: string;
}) {
  const clamped = Math.min(100, Math.max(0, value));
  return (
    <div
      role="meter"
      aria-label={label}
      aria-valuenow={clamped}
      aria-valuemin={0}
      aria-valuemax={100}
      className="h-2 overflow-hidden rounded-full bg-raised"
    >
      <div
        className={cn("h-full rounded-full", { accent: "bg-accent", warn: "bg-warn", bad: "bg-bad" }[tone])}
        style={{ width: `${clamped}%` }}
      />
    </div>
  );
}

/** Filled part: fields that were read. Hatched part: fields this computer did not reveal. */
export function CoverageBar({ read, total, label }: { read: number; total: number; label: string }) {
  const share = total === 0 ? 0 : (read / total) * 100;
  return (
    <div
      role="img"
      aria-label={label}
      className="hatched flex h-2 overflow-hidden rounded-xs border border-transparent"
    >
      <div className="h-full bg-accent" style={{ width: `${share}%` }} />
    </div>
  );
}

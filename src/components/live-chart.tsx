import { useId } from "react";
import { Area, AreaChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { percent } from "@/lib/format";

export interface Sample {
  time: number;
  value: number | undefined;
}

const clock = (time: number) => new Date(time).toLocaleTimeString("en-GB");

/** Utilisation over time on a fixed 0 to 100 scale, so charts next to each other can be compared. */
export function LiveChart({ data, color, label }: { data: Sample[]; color: string; label: string }) {
  const id = useId();
  return (
    <div className="h-24" role="img" aria-label={`${label}: ${percent(data.at(-1)?.value ?? 0)}`}>
      <ResponsiveContainer width="100%" height="100%">
        <AreaChart data={data} margin={{ top: 4, right: 0, bottom: 0, left: 0 }}>
          <defs>
            <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor={color} stopOpacity={0.28} />
              <stop offset="100%" stopColor={color} stopOpacity={0.04} />
            </linearGradient>
          </defs>
          <XAxis dataKey="time" type="number" domain={["dataMin", "dataMax"]} hide />
          <YAxis domain={[0, 100]} hide />
          <Tooltip
            isAnimationActive={false}
            cursor={{ stroke: "var(--muted)", strokeWidth: 1 }}
            content={({ active, payload }) => {
              const point = payload[0]?.payload as Sample | undefined;
              if (!active || point?.value === undefined) return null;
              return (
                <div className="rounded-md border bg-panel px-2.5 py-1.5 text-[13px] shadow-lg">
                  <span className="font-semibold">{percent(point.value)}</span>{" "}
                  <span className="text-muted">{clock(point.time)}</span>
                </div>
              );
            }}
          />
          <Area
            type="monotone"
            dataKey="value"
            stroke={color}
            strokeWidth={2}
            fill={`url(#${id})`}
            isAnimationActive={false}
            connectNulls={false}
          />
        </AreaChart>
      </ResponsiveContainer>
    </div>
  );
}

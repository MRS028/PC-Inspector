import {
  CircleAlert,
  CircleCheck,
  CircleDashed,
  CircleHelp,
  CircleSlash,
  OctagonAlert,
  TriangleAlert,
} from "lucide-react";
import { useState, type ReactNode } from "react";
import { toAppError } from "@/ipc/client";
import type { Reading, Status } from "@/ipc/model";
import { cn } from "@/lib/cn";
import { useT, type Text } from "@/lib/i18n";
import { useSettings } from "@/lib/settings";
import { Button } from "./ui/button";
import { Tooltip } from "./ui/controls";

export function Panel(props: { title?: string; action?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={cn("rounded-lg border bg-panel", props.className)}>
      {props.title && (
        <header className="flex min-h-12 items-center justify-between gap-3 border-b px-4 py-2">
          <h2 className="font-semibold">{props.title}</h2>
          {props.action}
        </header>
      )}
      <div className="p-4">{props.children}</div>
    </section>
  );
}

export function PageTitle({ title, lead, actions }: { title: string; lead?: string; actions?: ReactNode }) {
  return (
    <div className="mb-5 flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">{title}</h1>
        {lead && <p className="mt-1 max-w-[70ch] text-muted">{lead}</p>}
      </div>
      {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
    </div>
  );
}

const ABSENT: Record<string, Text> = {
  unavailable: "Unavailable",
  not_supported: "Not supported",
  needs_admin: "Needs administrator",
};

/** Shows a value with its source on hover, or states plainly that there is none and why. */
export function Value<T>({ reading, format }: { reading: Reading<T>; format?: (value: T) => string }) {
  const t = useT();
  if (reading.state === "available") {
    const text = format
      ? format(reading.value)
      : typeof reading.value === "boolean"
        ? t(reading.value ? "Yes" : "No")
        : String(reading.value);
    return (
      <Tooltip text={t("Source: {source}", { source: reading.source })}>
        <span className="selectable break-words">{text}</span>
      </Tooltip>
    );
  }
  return (
    <Tooltip text={reading.reason}>
      <span tabIndex={0} className="hatched inline-block rounded-sm px-1 text-muted">
        <span className="bg-panel px-1">{t(ABSENT[reading.state] ?? "Unavailable")}</span>
      </span>
    </Tooltip>
  );
}

/** Serial numbers and addresses. Masked unless the user chose to show identifiers. */
export function SecretValue({ reading }: { reading: Reading<string> | Reading<string[]> }) {
  const t = useT();
  const { settings } = useSettings();
  const [revealed, setRevealed] = useState(false);
  if (reading.state !== "available") return <Value reading={reading} />;
  const text = Array.isArray(reading.value) ? reading.value.join(", ") : reading.value;
  if (settings?.show_identifiers || revealed) return <span className="selectable break-all">{text}</span>;
  return (
    <button type="button" onClick={() => setRevealed(true)} className="text-accent underline-offset-2 hover:underline">
      {t("Show")}
    </button>
  );
}

export function SpecList({ rows }: { rows: [label: string, value: ReactNode][] }) {
  return (
    <dl className="grid grid-cols-1 gap-x-10 lg:grid-cols-2">
      {rows.map(([label, value]) => (
        <div key={label} className="flex items-baseline justify-between gap-4 border-b py-2 last:border-b-0">
          <dt className="shrink-0 text-muted">{label}</dt>
          <dd className="min-w-0 text-right font-medium">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

const STATUS: Record<Status, { text: Text; icon: typeof CircleCheck; className: string }> = {
  passed: { text: "Passed", icon: CircleCheck, className: "bg-good-soft text-good" },
  warning: { text: "Warning", icon: TriangleAlert, className: "bg-warn-soft text-warn" },
  critical: { text: "Critical", icon: OctagonAlert, className: "bg-bad-soft text-bad" },
  not_tested: { text: "Not tested", icon: CircleDashed, className: "bg-raised text-muted" },
  unsupported: { text: "Unsupported", icon: CircleSlash, className: "bg-raised text-muted" },
  unknown: { text: "Unknown", icon: CircleHelp, className: "bg-raised text-muted" },
};

export function StatusBadge({ status }: { status: Status }) {
  const t = useT();
  const { text, icon: Icon, className } = STATUS[status];
  return <Tag className={className} icon={<Icon />} text={t(text)} />;
}

export function Tag({ text, icon, className }: { text: string; icon?: ReactNode; className?: string }) {
  return (
    <span
      className={cn(
        "inline-flex shrink-0 items-center gap-1.5 rounded-md bg-raised px-2 py-0.5 text-[13px] font-medium whitespace-nowrap [&_svg]:size-3.5",
        className,
      )}
    >
      {icon}
      {text}
    </span>
  );
}

export function ErrorState({ error, onRetry }: { error: unknown; onRetry?: () => void }) {
  const t = useT();
  return (
    <div role="alert" className="flex items-start gap-3 rounded-lg border border-bad/40 bg-bad-soft p-4">
      <CircleAlert className="mt-0.5 size-5 shrink-0 text-bad" />
      <div className="min-w-0 flex-1">
        <p className="selectable font-medium">{toAppError(error).message}</p>
        {onRetry && (
          <Button size="sm" className="mt-3" onClick={onRetry}>
            {t("Try again")}
          </Button>
        )}
      </div>
    </div>
  );
}

export function EmptyState({ title, body, action }: { title: string; body: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center rounded-lg border border-dashed px-6 py-14 text-center">
      <p className="font-semibold">{title}</p>
      <p className="mt-1 max-w-[52ch] text-muted">{body}</p>
      {action && <div className="mt-4">{action}</div>}
    </div>
  );
}

export function Loading({ text }: { text: string }) {
  return (
    <div role="status" className="space-y-3">
      <p className="text-muted">{text}</p>
      <div className="h-24 animate-pulse rounded-lg border bg-panel" />
      <div className="h-48 animate-pulse rounded-lg border bg-panel" />
    </div>
  );
}

/** Explains missing data for a whole section. */
export function MissingSection({ reason }: { reason: string }) {
  return (
    <div className="hatched rounded-lg border p-3">
      <p className="rounded bg-panel px-3 py-2 text-muted">{reason}</p>
    </div>
  );
}

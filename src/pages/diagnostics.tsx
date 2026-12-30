import { useQueryClient } from "@tanstack/react-query";
import { Battery, ChevronRight, CircuitBoard, Cpu, HardDrive, MemoryStick, Monitor, RefreshCw } from "lucide-react";
import { useState } from "react";
import { ErrorState, Loading, PageTitle, StatusBadge } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/dialog";
import { api } from "@/ipc/client";
import type { DiagnosticCategory, DiagnosticResult, Status } from "@/ipc/model";
import { cn } from "@/lib/cn";
import { pickTarget, stamp } from "@/lib/files";
import { dateTime } from "@/lib/format";
import { useT, type Text } from "@/lib/i18n";
import { useDiagnostics, useInventory } from "@/lib/inventory";
import { notify, notifyError } from "@/lib/notifications";

const CATEGORIES: { id: DiagnosticCategory; title: Text; icon: typeof Cpu }[] = [
  { id: "storage", title: "Storage", icon: HardDrive },
  { id: "battery", title: "Battery", icon: Battery },
  { id: "memory", title: "Memory", icon: MemoryStick },
  { id: "cpu", title: "Processor", icon: Cpu },
  { id: "gpu", title: "Graphics", icon: Monitor },
  { id: "system", title: "System", icon: CircuitBoard },
];
const ORDER: Status[] = ["critical", "warning", "passed", "not_tested", "unknown", "unsupported"];

export function DiagnosticsPage() {
  const t = useT();
  const client = useQueryClient();
  const { data, error, isFetching, refetch } = useDiagnostics();
  const inventory = useInventory();
  const [elevating, setElevating] = useState(false);
  const locked = data?.some((d) => d.category === "storage" && d.status === "not_tested") ?? false;
  const run = async () => {
    client.setQueryData(["inventory"], await api.inventory(true));
    await refetch();
  };
  return (
    <>
      <PageTitle
        title={t("Diagnostics")}
        lead={t(
          "Each result lists its evidence and what it cannot tell you. Passed means that no problem is recorded.",
        )}
        actions={
          <Button variant="primary" disabled={isFetching} onClick={() => void run().catch(notifyError)}>
            <RefreshCw className={isFetching ? "animate-spin" : undefined} />
            {t("Run again")}
          </Button>
        }
      />
      {error && <ErrorState error={error} onRetry={() => void refetch()} />}
      {!data && !error && <Loading text={t("Checking this computer")} />}
      {data && (
        <div className="space-y-6">
          <div className="flex flex-wrap gap-2">
            {ORDER.map((s) => [s, data.filter((d) => d.status === s).length] as const)
              .filter(([, n]) => n > 0)
              .map(([s, n]) => (
                <span key={s} className="flex items-center gap-2 rounded-lg border bg-panel py-1.5 pr-3 pl-2">
                  <StatusBadge status={s} />
                  <span className="font-semibold tabular-nums">{n}</span>
                </span>
              ))}
          </div>
          {locked && inventory.data?.elevated === false && (
            <div className="flex flex-wrap items-center justify-between gap-4 rounded-lg border bg-accent-soft px-4 py-3">
              <p className="max-w-[70ch]">
                {t("Windows shows the health of SATA drives to administrators only. Everything else has been checked.")}
              </p>
              <Button onClick={() => setElevating(true)}>{t("Restart as administrator")}</Button>
            </div>
          )}
          {CATEGORIES.map(({ id, title, icon: Icon }) => {
            const results = data.filter((d) => d.category === id);
            if (results.length === 0) return null;
            return (
              <section key={id}>
                <h2 className="mb-2 flex items-center gap-2 font-semibold">
                  <Icon className="size-4.5 text-muted" />
                  {t(title)}
                </h2>
                <ul className="divide-y rounded-lg border bg-panel">
                  {results.map((r) => (
                    <Result key={r.id} result={r} />
                  ))}
                </ul>
              </section>
            );
          })}
        </div>
      )}
      <Confirm
        open={elevating}
        onClose={() => setElevating(false)}
        onConfirm={() => void api.restartElevated().catch(notifyError)}
        title={t("Restart as administrator?")}
        description={t(
          "PC Inspect closes and opens again with more rights, used only to read SATA drive health. Windows asks you to confirm. Your results so far are kept.",
        )}
        action={t("Restart as administrator")}
      />
    </>
  );
}

function Result({ result: r }: { result: DiagnosticResult }) {
  const t = useT();
  const [open, setOpen] = useState(r.status === "critical" || r.status === "warning");
  return (
    <li>
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex w-full items-start gap-3 px-4 py-3 text-left hover:bg-raised"
      >
        <ChevronRight className={cn("mt-0.5 size-4 shrink-0 text-muted transition-transform", open && "rotate-90")} />
        <span className="min-w-0 flex-1">
          <span className="block font-medium">{r.title}</span>
          <span className="block text-muted">{r.summary}</span>
        </span>
        <StatusBadge status={r.status} />
      </button>
      {open && (
        <div className="space-y-3 px-4 pb-4 pl-11">
          {r.facts.length > 0 && (
            <dl className="selectable grid grid-cols-[repeat(auto-fill,minmax(12rem,1fr))] gap-x-6 gap-y-2">
              {r.facts.map((f) => (
                <div key={f.label}>
                  <dt className="text-[13px] text-muted">{f.label}</dt>
                  <dd className="font-medium break-words">{f.value}</dd>
                </div>
              ))}
            </dl>
          )}
          <p className="max-w-[75ch] text-[13px]">
            <span className="font-medium">{t("Limits of this check:")}</span>{" "}
            <span className="text-muted">{r.limitations}</span>
          </p>
          <p className="text-[13px] text-muted">{t("Checked {time}", { time: dateTime(r.at) })}</p>
          {r.id === "memory.test" && <MemoryTestButton />}
          {/^battery\.\d+\.capacity$/.test(r.id) && <BatteryReportButton />}
        </div>
      )}
    </li>
  );
}

function MemoryTestButton() {
  const t = useT();
  const [asking, setAsking] = useState(false);
  return (
    <>
      <Button size="sm" onClick={() => setAsking(true)}>
        {t("Open Windows Memory Diagnostic")}
      </Button>
      <Confirm
        open={asking}
        onClose={() => setAsking(false)}
        onConfirm={() => void api.openMemoryDiagnostic().catch(notifyError)}
        title={t("Open Windows Memory Diagnostic?")}
        description={t(
          "Windows lets you choose when to restart. Save open work first. The result appears here after the restart.",
        )}
        action={t("Open Windows Memory Diagnostic")}
      />
    </>
  );
}

function BatteryReportButton() {
  const t = useT();
  const create = async () => {
    try {
      const path = await pickTarget(`battery-report-${stamp()}.html`, "HTML", "html");
      if (!path) return;
      await api.createBatteryReport(path);
      notify("good", t("Battery report saved"), path);
    } catch (error) {
      notifyError(error);
    }
  };
  return (
    <Button size="sm" onClick={create}>
      {t("Save Windows battery report")}
    </Button>
  );
}

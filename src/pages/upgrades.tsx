import { useQuery } from "@tanstack/react-query";
import { BatteryCharging, CircuitBoard, Cpu, HardDrive, MemoryStick, Monitor } from "lucide-react";
import { ErrorState, Loading, PageTitle, Tag } from "@/components/common";
import { api } from "@/ipc/client";
import type { Outlook, UpgradeAdvice, UpgradePart } from "@/ipc/model";
import { useLanguage, useT, type Text } from "@/lib/i18n";

const PARTS: Record<UpgradePart, { title: Text; icon: typeof CircuitBoard }> = {
  memory: { title: "Memory", icon: MemoryStick },
  storage: { title: "Storage", icon: HardDrive },
  graphics: { title: "Graphics", icon: Monitor },
  processor: { title: "Processor", icon: Cpu },
  battery: { title: "Battery", icon: BatteryCharging },
};
const OUTLOOK: Record<Outlook, { text: Text; className: string }> = {
  possible: { text: "Possible", className: "bg-good-soft text-good" },
  limited: { text: "With limits", className: "bg-warn-soft text-warn" },
  not_possible: { text: "Not possible", className: "bg-raised text-muted" },
  unknown: { text: "Not known", className: "bg-raised text-muted" },
};

export function UpgradesPage() {
  const t = useT();
  const language = useLanguage((s) => s.language);
  const { data, error, refetch } = useQuery({
    queryKey: ["evaluation", "upgrades", language],
    queryFn: () => api.upgradeAdvice(language),
    staleTime: Infinity,
  });
  return (
    <>
      <PageTitle
        title={t("Upgrade advisor")}
        lead={t("Every statement names its evidence. Where the evidence is not enough, the answer is Not known.")}
      />
      {error && <ErrorState error={error} onRetry={() => void refetch()} />}
      {!data && !error && <Loading text={t("Reading")} />}
      <div className="space-y-4">
        {data?.map((a) => (
          <Advice key={a.part} advice={a} />
        ))}
      </div>
    </>
  );
}

function Advice({ advice: a }: { advice: UpgradeAdvice }) {
  const t = useT();
  const { title, icon: Icon } = PARTS[a.part];
  return (
    <section className="rounded-lg border bg-panel p-4">
      <header className="flex items-center gap-2.5">
        <Icon className="size-5 text-muted" />
        <h2 className="font-semibold">{t(title)}</h2>
        <Tag text={t(OUTLOOK[a.outlook].text)} className={OUTLOOK[a.outlook].className} />
      </header>
      <p className="selectable mt-2 max-w-[80ch] text-base">{a.summary}</p>
      <div className="mt-4 grid grid-cols-1 gap-x-10 gap-y-4 lg:grid-cols-2">
        {a.evidence.length > 0 && (
          <div>
            <h3 className="mb-1.5 text-[13px] font-medium text-muted">{t("Evidence")}</h3>
            <ul className="selectable space-y-2">
              {a.evidence.map((e, i) => (
                <li key={i}>
                  {e.text}
                  <span className="block text-[13px] text-muted">{e.source}</span>
                  {e.url && <span className="block text-[13px] break-all text-muted">{e.url}</span>}
                </li>
              ))}
            </ul>
          </div>
        )}
        {a.cautions.length > 0 && (
          <div>
            <h3 className="mb-1.5 text-[13px] font-medium text-muted">{t("Check before you buy the part")}</h3>
            <ul className="list-disc space-y-2 pl-4 marker:text-muted">
              {a.cautions.map((c) => (
                <li key={c}>{c}</li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </section>
  );
}

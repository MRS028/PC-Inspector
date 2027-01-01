import { BatteryMedium, CircleHelp, Gauge, HardDrive, Laptop, ShieldAlert, type LucideIcon } from "lucide-react";
import { Tag, StatusBadge } from "@/components/common";
import type {
  Area,
  Assessment,
  AreaScore,
  ClaimResult,
  FitLevel,
  Risk,
  Status,
  TestResult,
  UpgradePart,
  UseFit,
  Verdict,
} from "@/ipc/model";
import { cn } from "@/lib/cn";
import { useT, type Text } from "@/lib/i18n";
import { USAGES } from "./offer";

export const AREAS: Record<Area, { title: Text; icon: LucideIcon }> = {
  storage: { title: "Drive condition", icon: HardDrive },
  battery: { title: "Battery condition", icon: BatteryMedium },
  stability: { title: "Errors and stability", icon: ShieldAlert },
  physical: { title: "Physical condition", icon: Laptop },
  suitability: { title: "Fit for the use", icon: Gauge },
};
export const VERDICTS: Record<Verdict, { text: Text; className: string }> = {
  no_concerns_found: { text: "No concerns found", className: "border-good/40 bg-good-soft" },
  check_concerns: { text: "Check these points", className: "border-warn/40 bg-warn-soft" },
  serious_concerns: { text: "Serious concerns", className: "border-bad/40 bg-bad-soft" },
  not_enough_information: { text: "Not enough information", className: "" },
};
const UNKNOWN = { text: "Not known", className: "bg-raised text-muted" } as const;
const PLAIN: Partial<Record<Status, { text: Text; className: string }>> = {
  passed: { text: "Good", className: "bg-good-soft text-good" },
  warning: { text: "Careful", className: "bg-warn-soft text-warn" },
  critical: { text: "Problem", className: "bg-bad-soft text-bad" },
  not_tested: { text: "Not tested", className: "bg-raised text-muted" },
};
const FIT: Record<FitLevel, { text: Text; className: string }> = {
  recommended: { text: "Good", className: "bg-good-soft text-good" },
  minimum: { text: "Enough", className: "bg-accent-soft text-accent" },
  below: { text: "Too weak", className: "bg-bad-soft text-bad" },
  unknown: UNKNOWN,
};

/** What this computer reached next to what a healthy one reaches. */
export function ResultTable({ results }: { results: TestResult[] }) {
  const t = useT();
  return (
    <table className="w-full text-left">
      <thead className="text-[13px] text-muted">
        <tr>
          <th className="pb-2 font-normal">{t("Test")}</th>
          <th className="pb-2 font-normal">{t("This computer")}</th>
          <th className="pb-2 font-normal">{t("Should be")}</th>
          <th className="pb-2 font-normal">{t("Result")}</th>
        </tr>
      </thead>
      <tbody className="selectable divide-y border-t">
        {results.map((r) => {
          const { text, className } = PLAIN[r.status] ?? UNKNOWN;
          return (
            <tr key={r.id} className="[&>td]:py-2.5 [&>td]:pr-4 [&>td]:align-top">
              <td className="break-words">{r.title}</td>
              <td className="font-semibold tabular-nums">{r.found}</td>
              <td className="text-muted tabular-nums">{r.expected}</td>
              <td>
                <Tag text={t(text)} className={className} />
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

/** Every kind of use with the parts that limit it, so nobody has to choose one first. */
export function UseList({ uses }: { uses: UseFit[] }) {
  const t = useT();
  const names = new Map(USAGES);
  return (
    <ul className="divide-y">
      {uses.map((u) => {
        const name = names.get(u.usage);
        return (
          <li key={u.usage} className="flex items-start justify-between gap-4 py-2.5 first:pt-0 last:pb-0">
            <div className="min-w-0">
              <p className="font-semibold">{name && t(name)}</p>
              {u.limits
                .filter((l) => l.level === u.level)
                .map((l) => (
                  <p key={l.component} className="text-[13px] text-muted">
                    {l.component}: {l.found}.{" "}
                    {t("At least {min}, better {good}", { min: l.minimum, good: l.recommended })}
                  </p>
                ))}
            </div>
            <Tag text={t(FIT[u.level].text)} className={FIT[u.level].className} />
          </li>
        );
      })}
    </ul>
  );
}

/** One line for each area, in words that need no technical knowledge. */
export function AreaList({ areas }: { areas: AreaScore[] }) {
  const t = useT();
  return (
    <ul className="divide-y">
      {areas.map((a) => {
        const { title, icon: Icon } = AREAS[a.area];
        const { text, className } = PLAIN[a.status] ?? UNKNOWN;
        return (
          <li key={a.area} className="flex items-center gap-4 py-3 first:pt-0 last:pb-0">
            <Icon className="size-6 shrink-0 text-muted" strokeWidth={1.6} />
            <div className="min-w-0 flex-1">
              <p className="font-semibold">{t(title)}</p>
              <p className="text-muted">{a.plain}</p>
            </div>
            <Tag text={t(text)} className={className} />
          </li>
        );
      })}
    </ul>
  );
}

/** Meaning and advice first; the technical finding stays below them. */
export function RiskList({ risks }: { risks: Risk[] }) {
  const t = useT();
  return (
    <ul className="divide-y">
      {risks.map((r, i) => (
        <li key={i} className="grid gap-x-4 gap-y-2 py-3.5 first:pt-0 last:pb-0 sm:grid-cols-[6.5rem_minmax(0,1fr)]">
          <div>
            <StatusBadge status={r.status} />
          </div>
          <div className="selectable min-w-0 space-y-1">
            <p className="font-semibold">{r.title}</p>
            {r.meaning && <p>{r.meaning}</p>}
            {r.action && (
              <p>
                <span className="font-medium text-accent">{t("What to do:")}</span> {r.action}
              </p>
            )}
            <p className="text-[13px] text-muted">{r.text}</p>
          </div>
        </li>
      ))}
    </ul>
  );
}

const PARTS: Record<UpgradePart, Text> = {
  processor: "Processor",
  memory: "Memory",
  storage: "SSD",
  graphics: "Graphics",
  battery: "Battery",
};
const CLAIM: Record<ClaimResult, { text: Text; className: string }> = {
  matches: { text: "Matches", className: "bg-good-soft text-good" },
  differs: { text: "Different", className: "bg-bad-soft text-bad" },
  unknown: UNKNOWN,
};

export function ClaimTable({ claims }: { claims: Assessment["claims"] }) {
  const t = useT();
  return (
    <table className="w-full text-left">
      <thead className="text-[13px] text-muted">
        <tr>
          <th className="pb-2 font-normal">{t("Part")}</th>
          <th className="pb-2 font-normal">{t("The seller says")}</th>
          <th className="pb-2 font-normal">{t("The computer reports")}</th>
          <th className="pb-2 font-normal">{t("Result")}</th>
        </tr>
      </thead>
      <tbody className="selectable divide-y border-t">
        {claims.map((c) => (
          <tr key={c.part} className="[&>td]:py-2.5 [&>td]:pr-4 [&>td]:align-top">
            <td className="font-medium">{t(PARTS[c.part])}</td>
            <td className="break-words">{c.claimed}</td>
            <td className="break-words">{c.found}</td>
            <td>
              <Tag text={t(CLAIM[c.result].text)} className={CLAIM[c.result].className} />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function QuestionList({ questions }: { questions: string[] }) {
  return (
    <ul className="selectable space-y-2.5">
      {questions.map((q) => (
        <li key={q} className="flex gap-3">
          <CircleHelp className="mt-0.5 size-4 shrink-0 text-accent" />
          <span>{q}</span>
        </li>
      ))}
    </ul>
  );
}

/** `simple` leaves out the score, which says little without the page that explains it. */
export function VerdictCard({ assessment: a, simple }: { assessment: Assessment; simple?: boolean }) {
  const t = useT();
  const verdict = VERDICTS[a.verdict];
  return (
    <section className={cn("rounded-lg border bg-panel p-5", verdict.className)}>
      <div className="flex flex-wrap items-start justify-between gap-x-8 gap-y-4">
        <div className="min-w-0 flex-1 basis-80">
          <h2 className={cn("font-semibold tracking-tight", simple ? "text-[26px] leading-tight" : "text-xl")}>
            {t(verdict.text)}
          </h2>
          <p className="mt-1 max-w-[60ch] text-base">{a.headline}</p>
        </div>
        <dl className="flex gap-8 text-right">
          {!simple && (
            <div>
              <dt className="text-[13px]">{t("Score")}</dt>
              <dd className="text-2xl font-semibold tabular-nums">{a.score ?? "–"}</dd>
            </div>
          )}
          <div>
            <dt className="text-[13px]">{t("Judged")}</dt>
            <dd className="text-2xl font-semibold tabular-nums">{a.coverage_percent}%</dd>
          </div>
        </dl>
      </div>
      <p className="mt-4 max-w-[85ch] text-[13px]">{a.disclaimer}</p>
    </section>
  );
}

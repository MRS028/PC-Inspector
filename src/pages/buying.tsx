import { Link } from "react-router";
import { ErrorState, Loading, PageTitle, Panel, Tag } from "@/components/common";
import { ClaimFields, ConditionField, PriceFields, USAGES, useDeal } from "@/components/offer";
import { AREAS, ClaimTable, QuestionList, RiskList, VerdictCard } from "@/components/result";
import { Button } from "@/components/ui/button";
import { Field, Input, Select, Textarea } from "@/components/ui/controls";
import type { AreaScore, Assessment, FitLevel } from "@/ipc/model";
import { useDraft } from "@/lib/draft";
import { percent } from "@/lib/format";
import { useT, type Text } from "@/lib/i18n";
import { useCurrentDocument } from "@/lib/inventory";

const FIT: Record<FitLevel, { text: Text; className: string }> = {
  recommended: { text: "Good", className: "bg-good-soft text-good" },
  minimum: { text: "Enough", className: "bg-warn-soft text-warn" },
  below: { text: "Too little", className: "bg-bad-soft text-bad" },
  unknown: { text: "Not known", className: "bg-raised text-muted" },
};

export function BuyingPage() {
  const t = useT();
  const { data, error, refetch } = useCurrentDocument();
  return (
    <>
      <PageTitle
        title={t("Buying assistant")}
        lead={t(
          "Combines the readings, the physical check, benchmarks and what you enter here. Fixed rules, all shown below.",
        )}
        actions={
          <Button asChild>
            <Link to="/reports">{t("Save or export")}</Link>
          </Button>
        }
      />
      <div className="grid grid-cols-1 items-start gap-5 xl:grid-cols-[20rem_minmax(0,1fr)]">
        <DealForm />
        <div className="min-w-0 space-y-5">
          {error && <ErrorState error={error} onRetry={() => void refetch()} />}
          {!data && !error && <Loading text={t("Checking this computer")} />}
          {data?.assessment && <Result assessment={data.assessment} />}
        </div>
      </div>
    </>
  );
}

function DealForm() {
  const t = useT();
  const { draft, change } = useDraft();
  const { deal, set } = useDeal();
  return (
    <div className="space-y-5">
      <Panel title={t("The offer")}>
        <div className="space-y-4">
          <Field label={t("Name of this inspection")}>
            <Input value={draft.label} maxLength={120} onChange={(e) => change({ label: e.target.value })} />
          </Field>
          <Field label={t("Intended use")}>
            <Select
              label={t("Intended use")}
              value={deal.usage}
              onChange={(usage) => set({ usage })}
              options={USAGES.map(([value, label]) => ({ value, label: t(label) }))}
            />
          </Field>
          <ConditionField />
          <PriceFields />
          <Field label={t("Notes about this computer")}>
            <Textarea value={draft.notes} maxLength={5000} onChange={(e) => change({ notes: e.target.value })} />
          </Field>
        </div>
      </Panel>
      <Panel title={t("What did the seller say?")}>
        <div className="space-y-4">
          <ClaimFields />
        </div>
      </Panel>
    </div>
  );
}

function Result({ assessment: a }: { assessment: Assessment }) {
  const t = useT();
  return (
    <>
      <VerdictCard assessment={a} />

      {a.claims.length > 0 && (
        <Panel title={t("What the seller said")}>
          <ClaimTable claims={a.claims} />
        </Panel>
      )}

      {a.risks.length > 0 && (
        <Panel title={t("Possible risks")}>
          <RiskList risks={a.risks} />
        </Panel>
      )}

      <Panel title={t("How the score is made")}>
        <p className="mb-4 max-w-[80ch] text-muted">
          {t(
            "Each area starts at 100 and loses points only for the reasons listed. The score is the average, weighted by the share of each area and by how much of it could be judged. What was not checked costs no points, it lowers the judged part.",
          )}
        </p>
        <ul className="space-y-4">
          {a.areas.map((area) => (
            <AreaRow key={area.area} area={area} />
          ))}
        </ul>
      </Panel>

      <div className="grid grid-cols-1 items-start gap-5 lg:grid-cols-2">
        <Panel title={t("Fit for the use")}>
          <ul className="space-y-3">
            {a.fit.map((f) => (
              <li key={f.component} className="flex items-start justify-between gap-4">
                <div>
                  <p className="font-medium">
                    {f.component}: {f.found}
                  </p>
                  <p className="text-[13px] text-muted">
                    {t("At least {min}, better {good}", { min: f.minimum, good: f.recommended })}
                  </p>
                </div>
                <Tag text={t(FIT[f.level].text)} className={FIT[f.level].className} />
              </li>
            ))}
          </ul>
        </Panel>
        <Panel title={t("Price")}>
          {a.price.difference_percent != null && (
            <p className="text-2xl font-semibold tabular-nums">
              {a.price.difference_percent > 0 ? "+" : ""}
              {percent(a.price.difference_percent)}
            </p>
          )}
          <p className="text-muted">{a.price.text}</p>
        </Panel>
      </div>

      {a.performance.length > 0 && (
        <Panel title={t("Measured performance")}>
          <ul className="selectable space-y-1.5">
            {a.performance.map((p) => (
              <li key={p}>{p}</li>
            ))}
          </ul>
          <p className="mt-3 text-[13px] text-muted">
            {t("There is no built-in ranking. Compare with another inspection made with the same settings.")}
          </p>
        </Panel>
      )}

      {a.missing.length > 0 && (
        <Panel title={t("Still missing")}>
          <ul className="list-disc space-y-1.5 pl-4 marker:text-muted">
            {a.missing.map((m) => (
              <li key={m}>{m}</li>
            ))}
          </ul>
        </Panel>
      )}

      <Panel title={t("Ask the seller")}>
        <QuestionList questions={a.questions} />
      </Panel>

      <Panel title={t("Before you pay")}>
        <ol className="list-decimal space-y-1.5 pl-5 marker:text-muted">
          {a.checklist.map((c) => (
            <li key={c}>{c}</li>
          ))}
        </ol>
      </Panel>
    </>
  );
}

function AreaRow({ area: a }: { area: AreaScore }) {
  const t = useT();
  return (
    <li>
      <div className="flex items-baseline justify-between gap-4">
        <span className="font-medium">
          {t(AREAS[a.area].title)}{" "}
          <span className="font-normal text-muted">{t("{n}% of the score", { n: a.weight })}</span>
        </span>
        <span className="font-semibold tabular-nums">{a.score ?? t("Not judged")}</span>
      </div>
      <div className="hatched mt-1.5 h-2 overflow-hidden rounded-full" aria-hidden>
        <div className="h-full bg-panel" style={{ width: `${a.evidence * 100}%` }}>
          <div className="h-full bg-raised">
            <div className="h-full rounded-r-full bg-accent" style={{ width: `${a.score ?? 0}%` }} />
          </div>
        </div>
      </div>
      <p className="mt-1 text-[13px] text-muted">{a.basis}</p>
      {a.deductions.length > 0 && (
        <ul className="mt-1 space-y-1">
          {a.deductions.map((d, i) => (
            <li key={i} className="flex gap-3">
              <span className="w-8 shrink-0 font-medium tabular-nums">−{d.points}</span>
              <span>{d.reason}</span>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

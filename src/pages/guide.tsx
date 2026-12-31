import { useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, ArrowRight, Check, FileDown } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link } from "react-router";
import { CheckBody, PHYSICAL_STATUS } from "@/components/check";
import { ErrorState, Loading, PageTitle, Panel } from "@/components/common";
import { ClaimFields, ConditionField, PriceFields, USAGES, useDeal } from "@/components/offer";
import { AreaList, ClaimTable, QuestionList, RiskList, VerdictCard } from "@/components/result";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/controls";
import { Confirm } from "@/components/ui/dialog";
import { api } from "@/ipc/client";
import type { Assessment } from "@/ipc/model";
import { cn } from "@/lib/cn";
import { toInput, useDraft } from "@/lib/draft";
import { fileName, pickTarget, stamp } from "@/lib/files";
import { useLanguage, useT, type Text } from "@/lib/i18n";
import { useCurrentDocument, useDiagnostics, useInventory } from "@/lib/inventory";
import { notify, notifyError } from "@/lib/notifications";
import { PHYSICAL_COUNT, PHYSICAL_ITEMS } from "@/lib/physical";
import { useSettings } from "@/lib/settings";
import { deviceName } from "./overview";

const STEPS: { title: Text; lead: Text }[] = [
  {
    title: "Your need",
    lead: "Say what the computer is for and what the seller told you. You can leave out what you do not know.",
  },
  { title: "Automatic check", lead: "PC Inspect has read the computer itself. You do not have to do anything here." },
  { title: "Look and try", lead: "Software cannot feel a loose hinge. Try each part and press what you found." },
  { title: "Result", lead: "What was found, what it means for you, and what to ask before you pay." },
];

/** The whole inspection in four steps, for people who buy a computer and do not repair them. */
export function GuidePage() {
  const t = useT();
  const { draft, change, reset } = useDraft();
  const [confirming, setConfirming] = useState(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const step = Math.min(Math.max(Math.trunc(draft.step) || 0, 0), STEPS.length - 1);
  const go = (next: number) => {
    change({ step: next });
    heading.current?.scrollIntoView({ block: "center" });
  };
  const current = STEPS[step] ?? STEPS[0];
  if (!current) return null;
  return (
    <div className="mx-auto max-w-[860px]">
      <PageTitle
        title={t("Easy check")}
        lead={t("Four short steps to see whether this computer is worth its price.")}
        actions={<Button onClick={() => setConfirming(true)}>{t("Start new inspection")}</Button>}
      />
      <ol className="mb-6 grid grid-cols-4 gap-2">
        {STEPS.map((s, i) => (
          <li key={s.title}>
            <button
              type="button"
              aria-current={i === step ? "step" : undefined}
              onClick={() => go(i)}
              className={cn(
                "w-full border-t-[3px] pt-2 text-left",
                i <= step ? "border-accent" : "border-border",
                i === step ? "font-semibold" : "text-muted hover:text-foreground",
              )}
            >
              <span className="mr-1.5 tabular-nums">{i + 1}.</span>
              {t(s.title)}
            </button>
          </li>
        ))}
      </ol>
      <h2 ref={heading} className="text-xl font-semibold tracking-tight">
        {t(current.title)}
      </h2>
      <p className="mt-1 mb-5 max-w-[70ch] text-muted">{t(current.lead)}</p>
      {step === 0 && <NeedStep />}
      {step === 1 && <AutomaticStep />}
      {step === 2 && <TryStep onFinished={() => go(3)} />}
      {step === 3 && <ResultStep />}
      <div className="mt-6 flex justify-between">
        {step > 0 ? (
          <Button onClick={() => go(step - 1)}>
            <ArrowLeft />
            {t("Back")}
          </Button>
        ) : (
          <span />
        )}
        {step < STEPS.length - 1 && (
          <Button variant="primary" className="h-11 px-6 text-base" onClick={() => go(step + 1)}>
            {t(step === 2 ? "Show the result" : "Next step")}
            <ArrowRight />
          </Button>
        )}
      </div>
      <Confirm
        open={confirming}
        onClose={() => setConfirming(false)}
        onConfirm={reset}
        title={t("Start new inspection?")}
        description={t(
          "Physical check results, notes and buying details entered so far will be cleared. Saved reports stay.",
        )}
        action={t("Start new inspection")}
        danger
      />
    </div>
  );
}

function NeedStep() {
  const t = useT();
  const { deal, set } = useDeal();
  return (
    <div className="space-y-5">
      <Panel title={t("What will you use it for?")}>
        <div className="grid grid-cols-2 gap-2.5 lg:grid-cols-4" role="group" aria-label={t("Intended use")}>
          {USAGES.map(([usage, label]) => {
            const selected = deal.usage === usage;
            return (
              <button
                key={usage}
                type="button"
                aria-pressed={selected}
                onClick={() => set({ usage })}
                className={cn(
                  "flex min-h-14 items-center justify-between gap-2 rounded-md border px-3.5 py-2 text-left font-medium",
                  selected ? "border-accent bg-accent-soft text-accent" : "hover:bg-raised",
                )}
              >
                {t(label)}
                {selected && <Check className="size-4 shrink-0" />}
              </button>
            );
          })}
        </div>
      </Panel>
      <div className="grid items-start gap-5 lg:grid-cols-2">
        <Panel title={t("What did the seller say?")}>
          <div className="space-y-4">
            <p className="text-muted">{t("PC Inspect compares it with what is really inside.")}</p>
            <ClaimFields />
          </div>
        </Panel>
        <Panel title={t("The offer")}>
          <div className="space-y-4">
            <ConditionField />
            <PriceFields />
          </div>
        </Panel>
      </div>
    </div>
  );
}

/** Runs its content once the assessment is there. */
function WithAssessment({ children }: { children: (assessment: Assessment) => React.ReactNode }) {
  const t = useT();
  const { data, error, refetch } = useCurrentDocument();
  if (error) return <ErrorState error={error} onRetry={() => void refetch()} />;
  if (!data) return <Loading text={t("Checking this computer")} />;
  return data.assessment ? children(data.assessment) : null;
}

function AutomaticStep() {
  const t = useT();
  const inventory = useInventory();
  const diagnostics = useDiagnostics();
  const [asking, setAsking] = useState(false);
  const locked = diagnostics.data?.some((d) => d.category === "storage" && d.status === "not_tested") ?? false;
  return (
    <WithAssessment>
      {(a) => (
        <div className="space-y-5">
          <Panel title={(inventory.data && deviceName(inventory.data)) ?? t("Unidentified computer")}>
            <AreaList areas={a.areas.filter((x) => x.area !== "physical")} />
          </Panel>
          {locked && inventory.data?.elevated === false && (
            <div className="flex flex-wrap items-center justify-between gap-4 rounded-lg border bg-accent-soft px-4 py-3">
              <p className="max-w-[60ch]">
                {t("One drive shows its health to administrators only. Allow this to see whether the drive is good.")}
              </p>
              <Button onClick={() => setAsking(true)}>{t("Restart as administrator")}</Button>
            </div>
          )}
          {a.claims.length > 0 && (
            <Panel title={t("What the seller said")}>
              <ClaimTable claims={a.claims} />
            </Panel>
          )}
          <Panel title={t("Enough for your use?")}>
            <ul className="space-y-2">
              {a.fit.map((f) => (
                <li key={f.component} className="flex flex-wrap justify-between gap-x-4">
                  <span>
                    {f.component}: <span className="font-semibold">{f.found}</span>
                  </span>
                  <span className="text-muted">
                    {t("At least {min}, better {good}", { min: f.minimum, good: f.recommended })}
                  </span>
                </li>
              ))}
            </ul>
          </Panel>
          <Confirm
            open={asking}
            onClose={() => setAsking(false)}
            onConfirm={() => void api.restartElevated().catch(notifyError)}
            title={t("Restart as administrator?")}
            description={t(
              "PC Inspect closes and opens again with more rights, used only to read SATA drive health. Windows asks you to confirm. Your results so far are kept.",
            )}
            action={t("Restart as administrator")}
          />
        </div>
      )}
    </WithAssessment>
  );
}

/** Parts that are expensive to repair or used all day come first, because many people stop early. */
const FIRST = [
  "keyboard",
  "dead_pixels",
  "charging_port",
  "usb_ports",
  "hinges",
  "touchpad",
  "body",
  "speakers",
  "wifi",
];
const rank = (id: string) => (FIRST.includes(id) ? FIRST.indexOf(id) : FIRST.length);
const ITEMS = PHYSICAL_ITEMS.flatMap((g) => g.items).sort((a, b) => rank(a.id) - rank(b.id));

function TryStep({ onFinished }: { onFinished: () => void }) {
  const t = useT();
  const checks = useDraft((s) => s.draft.checks);
  const isOpen = (id: string) => (checks[id]?.status ?? "not_tested") === "not_tested";
  const [index, setIndex] = useState(() => {
    const first = ITEMS.findIndex((i) => isOpen(i.id));
    return Math.max(first, 0);
  });
  // The answer stays visible for a moment before the next part appears.
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const move = (to: number) => {
    clearTimeout(timer.current);
    if (to >= ITEMS.length) onFinished();
    else setIndex(Math.max(0, to));
  };
  const item = ITEMS[index];
  if (!item) return null;
  const done = ITEMS.filter((i) => !isOpen(i.id)).length;
  return (
    <div className="space-y-4">
      <div className="flex items-center gap-4">
        <Progress value={(done / PHYSICAL_COUNT) * 100} label={t("Checks done")} />
        <span className="shrink-0 text-muted tabular-nums">
          {t("{done} of {total} done", { done, total: PHYSICAL_COUNT })}
        </span>
      </div>
      <section className="rounded-lg border bg-panel p-5">
        <h3 className="mb-2 text-lg font-semibold">{t(item.title)}</h3>
        <CheckBody
          key={item.id}
          item={item}
          check={checks[item.id]}
          large
          onChosen={() => {
            clearTimeout(timer.current);
            timer.current = setTimeout(() => move(index + 1), 450);
          }}
        />
        <div className="mt-5 flex justify-between border-t pt-4">
          <Button variant="ghost" disabled={index === 0} onClick={() => move(index - 1)}>
            <ArrowLeft />
            {t("Previous part")}
          </Button>
          <Button variant="ghost" onClick={() => move(index + 1)}>
            {t(isOpen(item.id) ? "Skip" : "Next part")}
            <ArrowRight />
          </Button>
        </div>
      </section>
      <ul className="flex flex-wrap gap-1.5" aria-label={t("All parts")}>
        {ITEMS.map((i, n) => {
          const { icon: Icon, className } = PHYSICAL_STATUS[checks[i.id]?.status ?? "not_tested"];
          return (
            <li key={i.id}>
              <button
                type="button"
                aria-current={n === index ? "true" : undefined}
                onClick={() => move(n)}
                className={cn(
                  "flex h-8 items-center gap-1.5 rounded-md border px-2.5 text-[13px] [&_svg]:size-3.5",
                  className,
                  n === index ? "border-accent" : "border-transparent",
                )}
              >
                <Icon />
                {t(i.title)}
              </button>
            </li>
          );
        })}
      </ul>
      <p className="text-[13px] text-muted">
        {t("You can stop at any time. What you skip is shown as not checked and never as good.")}
      </p>
    </div>
  );
}

function ResultStep() {
  const t = useT();
  return (
    <WithAssessment>
      {(a) => (
        <div className="space-y-5">
          <VerdictCard assessment={a} simple />
          <SaveOnePage />
          <Panel title={t("At a glance")}>
            <AreaList areas={a.areas} />
          </Panel>
          {a.claims.length > 0 && (
            <Panel title={t("What the seller said")}>
              <ClaimTable claims={a.claims} />
            </Panel>
          )}
          {a.risks.length > 0 && (
            <Panel title={t("Look at these points")}>
              <RiskList risks={a.risks} />
            </Panel>
          )}
          <Panel title={t("Price")}>
            <p>{a.price.text}</p>
          </Panel>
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
          <p className="text-muted">
            {t("Want to know how the score is made?")}{" "}
            <Link to="/buying" className="font-medium text-accent hover:underline">
              {t("See every detail")}
            </Link>
          </p>
        </div>
      )}
    </WithAssessment>
  );
}

/** Saves the inspection, then writes its short report. */
function SaveOnePage() {
  const t = useT();
  const client = useQueryClient();
  const { settings } = useSettings();
  const { data } = useInventory();
  const draft = useDraft((s) => s.draft);
  const language = useLanguage((s) => s.language);
  const [busy, setBusy] = useState(false);
  const save = async () => {
    if (!settings) return;
    setBusy(true);
    try {
      const name = draft.label || (data && deviceName(data)) || "PC";
      const path = await pickTarget(`${fileName(name)} ${stamp()}.pdf`, "PDF", "pdf");
      if (!path) return;
      const id = await api.saveInspection(toInput(draft));
      await client.invalidateQueries({ queryKey: ["inspections"] });
      await api.exportReport(id, { format: "pdf", detail: "summary", language, privacy: settings.privacy, path });
      notify("good", t("Report saved"), path);
    } catch (error) {
      notifyError(error);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="flex flex-wrap items-center justify-between gap-4 rounded-lg border bg-panel px-5 py-4">
      <p className="max-w-[52ch] text-muted">
        {t("Save the result on one page, to show it to your family or to a technician. It is also kept under Reports.")}
      </p>
      <Button variant="primary" className="h-11 px-5" disabled={busy || !settings} onClick={() => void save()}>
        <FileDown />
        {t(busy ? "Saving" : "Save one page (PDF)")}
      </Button>
    </div>
  );
}

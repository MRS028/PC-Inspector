import { useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, ArrowRight, FileDown } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link } from "react-router";
import { CheckBody, PHYSICAL_STATUS } from "@/components/check";
import { ErrorState, Loading, PageTitle, Panel } from "@/components/common";
import { QuickTest } from "@/components/quick-test";
import { ClaimTable, QuestionList, ResultTable, RiskList, UseList, VerdictCard } from "@/components/result";
import { Specifications } from "@/components/specs";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/controls";
import { Confirm } from "@/components/ui/dialog";
import { api } from "@/ipc/client";
import { cn } from "@/lib/cn";
import { toInput, useDraft } from "@/lib/draft";
import { fileName, pickTarget, stamp } from "@/lib/files";
import { useLanguage, useT } from "@/lib/i18n";
import { useCurrentDocument, useDiagnostics, useInventory } from "@/lib/inventory";
import { notify, notifyError } from "@/lib/notifications";
import { PHYSICAL_COUNT, PHYSICAL_ITEMS } from "@/lib/physical";
import { useSettings } from "@/lib/settings";
import { deviceName } from "./overview";

/** Tests the computer with one click and shows the results. Nothing has to be entered. */
export function GuidePage() {
  const t = useT();
  const inventory = useInventory();
  const document = useCurrentDocument();
  const error = inventory.error ?? document.error;
  const a = document.data?.assessment;
  return (
    <div className="mx-auto max-w-[860px]">
      <PageTitle
        title={t("Easy check")}
        lead={t("One click tests this computer and compares the results with what is normal.")}
      />
      <div className="space-y-5">
        <QuickTest />
        {error ? (
          <ErrorState
            error={error}
            onRetry={() => {
              void inventory.refetch();
              void document.refetch();
            }}
          />
        ) : !a || !inventory.data ? (
          <Loading text={t("Checking this computer")} />
        ) : (
          <>
            <VerdictCard assessment={a} simple />
            <Panel title={t("Test results")}>
              <ResultTable results={a.results} />
              <AdministratorHint />
            </Panel>
            {a.risks.length > 0 && (
              <Panel title={t("Look at these points")}>
                <RiskList risks={a.risks} />
              </Panel>
            )}
            <Panel title={t("What it is good for")}>
              <UseList uses={a.uses} />
            </Panel>
            <Specifications inventory={inventory.data} />
            <HandCheck />
            {a.claims.length > 0 && (
              <Panel title={t("What the seller said")}>
                <ClaimTable claims={a.claims} />
              </Panel>
            )}
            <SaveOnePage />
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
              {t("Want to check the price or what the seller said?")}{" "}
              <Link to="/buying" className="font-medium text-accent hover:underline">
                {t("Open the buying assistant")}
              </Link>
            </p>
          </>
        )}
      </div>
    </div>
  );
}

/** Only when the health of a drive is hidden from standard users. */
function AdministratorHint() {
  const t = useT();
  const inventory = useInventory();
  const diagnostics = useDiagnostics();
  const [asking, setAsking] = useState(false);
  const locked = diagnostics.data?.some((d) => d.category === "storage" && d.status === "not_tested") ?? false;
  if (!locked || inventory.data?.elevated !== false) return null;
  return (
    <div className="mt-4 flex flex-wrap items-center justify-between gap-4 rounded-lg bg-accent-soft px-4 py-3">
      <p className="max-w-[60ch]">
        {t("One drive shows its health to administrators only. Allow this to see whether the drive is good.")}
      </p>
      <Button onClick={() => setAsking(true)}>{t("Restart as administrator")}</Button>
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
  );
}

/** Optional, and closed at first: the results above do not wait for it. */
function HandCheck() {
  const t = useT();
  const { draft, reset } = useDraft();
  const [open, setOpen] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const done = Object.values(draft.checks).filter((c) => c && c.status !== "not_tested").length;
  return (
    <Panel title={t("Try by hand (optional)")}>
      <div className="flex flex-wrap items-center justify-between gap-4">
        <p className="max-w-[52ch] text-muted">
          {t(
            "Software cannot feel a loose hinge or see a scratch. Try the keyboard, screen and ports if you have time.",
          )}
        </p>
        <div className="flex gap-2">
          {done > 0 && (
            <Button variant="ghost" onClick={() => setConfirming(true)}>
              {t("Start new inspection")}
            </Button>
          )}
          <Button aria-expanded={open} onClick={() => setOpen(!open)}>
            {t(open ? "Close" : "Try the parts")}
          </Button>
        </div>
      </div>
      {open && (
        <div className="mt-5">
          <TryParts onFinished={() => setOpen(false)} />
        </div>
      )}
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
    </Panel>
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

function TryParts({ onFinished }: { onFinished: () => void }) {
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

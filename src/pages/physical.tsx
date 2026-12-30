import { AnimatePresence, motion } from "motion/react";
import { Bot, Check, ChevronRight, CircleDashed, Minus, TriangleAlert, UserRound, X } from "lucide-react";
import { useState } from "react";
import { AssistTool } from "@/components/assist";
import { PageTitle, Tag } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Field, Input, Progress, Textarea } from "@/components/ui/controls";
import { Confirm } from "@/components/ui/dialog";
import type { PhysicalCheck, PhysicalStatus } from "@/ipc/model";
import { cn } from "@/lib/cn";
import { useDraft } from "@/lib/draft";
import { useT, type Text } from "@/lib/i18n";
import { PHYSICAL_COUNT, PHYSICAL_ITEMS, type PhysicalItem } from "@/lib/physical";

export const PHYSICAL_STATUS: Record<PhysicalStatus, { text: Text; icon: typeof Check; className: string }> = {
  passed: { text: "Good", icon: Check, className: "bg-good-soft text-good" },
  concern: { text: "Concern", icon: TriangleAlert, className: "bg-warn-soft text-warn" },
  failed: { text: "Not working", icon: X, className: "bg-bad-soft text-bad" },
  not_applicable: { text: "Not present", icon: Minus, className: "bg-raised text-muted" },
  not_tested: { text: "Not tested", icon: CircleDashed, className: "bg-raised text-muted" },
};
const CHOICES: PhysicalStatus[] = ["passed", "concern", "failed", "not_applicable"];

export function PhysicalPage() {
  const t = useT();
  const { draft, change, reset } = useDraft();
  const [open, setOpen] = useState<string | null>("dead_pixels");
  const [confirming, setConfirming] = useState(false);
  const done = Object.values(draft.checks).filter((c) => c && c.status !== "not_tested").length;
  return (
    <>
      <PageTitle
        title={t("Physical check")}
        lead={t(
          "Software cannot see cracks, loose ports or worn keys. Go through this list with the computer in front of you.",
        )}
        actions={<Button onClick={() => setConfirming(true)}>{t("Start new inspection")}</Button>}
      />
      <div className="mb-5 flex items-center gap-4">
        <Progress value={(done / PHYSICAL_COUNT) * 100} label={t("Checks done")} />
        <span className="shrink-0 text-muted tabular-nums">
          {t("{done} of {total} done", { done, total: PHYSICAL_COUNT })}
        </span>
      </div>
      <div className="space-y-6">
        {PHYSICAL_ITEMS.map(({ group, items }) => (
          <section key={group}>
            <h2 className="mb-2 font-semibold">{t(group)}</h2>
            <ul className="divide-y rounded-lg border bg-panel">
              {items.map((item) => (
                <Item
                  key={item.id}
                  item={item}
                  check={draft.checks[item.id]}
                  open={open === item.id}
                  onToggle={() => setOpen(open === item.id ? null : item.id)}
                />
              ))}
            </ul>
          </section>
        ))}
        <Field label={t("Notes about this computer")}>
          <Textarea value={draft.notes} maxLength={5000} onChange={(e) => change({ notes: e.target.value })} />
        </Field>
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
    </>
  );
}

function Item(props: { item: PhysicalItem; check: PhysicalCheck | undefined; open: boolean; onToggle: () => void }) {
  const t = useT();
  const setCheck = useDraft((s) => s.setCheck);
  const { item, check, open } = props;
  const status = PHYSICAL_STATUS[check?.status ?? "not_tested"];
  const Icon = status.icon;
  return (
    <li>
      <button
        type="button"
        aria-expanded={open}
        onClick={props.onToggle}
        className="flex w-full items-center gap-3 px-4 py-3 text-left hover:bg-raised"
      >
        <ChevronRight className={cn("size-4 shrink-0 text-muted transition-transform", open && "rotate-90")} />
        <span className="font-medium">{t(item.title)}</span>
        {check?.note && !open && <span className="min-w-0 truncate text-muted">{check.note}</span>}
        <span className="ml-auto flex shrink-0 items-center gap-2">
          {check && check.status !== "not_tested" && (
            <span className="flex items-center gap-1 text-[13px] text-muted">
              {check.basis === "automated" ? <Bot className="size-3.5" /> : <UserRound className="size-3.5" />}
              {t(check.basis === "automated" ? "Detected" : "Confirmed by you")}
            </span>
          )}
          <Tag text={t(status.text)} icon={<Icon />} className={status.className} />
        </span>
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: "auto", opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={{ duration: 0.18 }}
            className="overflow-hidden"
          >
            <div className="space-y-4 px-4 pt-1 pb-5 pl-11">
              <p className="max-w-[70ch] text-muted">{t(item.guide)}</p>
              {item.assist && (
                <AssistTool
                  kind={item.assist}
                  itemId={item.id}
                  onAutomatic={(s, note) => setCheck({ id: item.id, status: s, basis: "automated", note })}
                />
              )}
              <div className="flex flex-wrap items-center gap-2" role="group" aria-label={t("Your result")}>
                {CHOICES.map((c) => {
                  const choice = PHYSICAL_STATUS[c];
                  const selected = check?.status === c;
                  return (
                    <Button
                      key={c}
                      size="sm"
                      aria-pressed={selected}
                      className={cn(selected && choice.className, selected && "border-current")}
                      onClick={() =>
                        setCheck({
                          id: item.id,
                          status: selected ? "not_tested" : c,
                          basis: "user_confirmed",
                          note: check?.basis === "user_confirmed" ? check.note : "",
                        })
                      }
                    >
                      <choice.icon />
                      {t(choice.text)}
                    </Button>
                  );
                })}
              </div>
              <Input
                aria-label={t("Note")}
                placeholder={t("Add a note")}
                maxLength={500}
                value={check?.note ?? ""}
                onChange={(e) =>
                  setCheck({
                    id: item.id,
                    status: check?.status ?? "not_tested",
                    basis: check?.basis ?? "user_confirmed",
                    note: e.target.value,
                  })
                }
              />
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </li>
  );
}

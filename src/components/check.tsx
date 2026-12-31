import { Check, CircleDashed, Minus, TriangleAlert, X } from "lucide-react";
import { AssistTool } from "@/components/assist";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/controls";
import type { PhysicalCheck, PhysicalStatus } from "@/ipc/model";
import { cn } from "@/lib/cn";
import { useDraft } from "@/lib/draft";
import { useT, type Text } from "@/lib/i18n";
import type { PhysicalItem } from "@/lib/physical";

export const PHYSICAL_STATUS: Record<PhysicalStatus, { text: Text; icon: typeof Check; className: string }> = {
  passed: { text: "Good", icon: Check, className: "bg-good-soft text-good" },
  concern: { text: "Concern", icon: TriangleAlert, className: "bg-warn-soft text-warn" },
  failed: { text: "Not working", icon: X, className: "bg-bad-soft text-bad" },
  not_applicable: { text: "Not present", icon: Minus, className: "bg-raised text-muted" },
  not_tested: { text: "Not tested", icon: CircleDashed, className: "bg-raised text-muted" },
};
const CHOICES: PhysicalStatus[] = ["passed", "concern", "failed", "not_applicable"];

/** Guide, tool, answer and note of one physical check. `onChosen` runs when an answer was given, not when it was taken back. */
export function CheckBody(props: {
  item: PhysicalItem;
  check: PhysicalCheck | undefined;
  large?: boolean;
  onChosen?: () => void;
}) {
  const t = useT();
  const setCheck = useDraft((s) => s.setCheck);
  const { item, check, large, onChosen } = props;
  return (
    <div className="space-y-4">
      <p className={cn("max-w-[70ch]", large ? "text-base" : "text-muted")}>{t(item.guide)}</p>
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
              size={large ? "md" : "sm"}
              aria-pressed={selected}
              className={cn(large && "h-11 px-5 text-base", selected && choice.className, selected && "border-current")}
              onClick={() => {
                setCheck({
                  id: item.id,
                  status: selected ? "not_tested" : c,
                  basis: "user_confirmed",
                  note: check?.basis === "user_confirmed" ? check.note : "",
                });
                if (!selected) onChosen?.();
              }}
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
  );
}

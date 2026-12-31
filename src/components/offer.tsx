import { Field, Input, Select } from "@/components/ui/controls";
import type { Claims, Condition, Deal, Usage } from "@/ipc/model";
import { useDraft } from "@/lib/draft";
import { useT, type Text } from "@/lib/i18n";

export const USAGES: [Usage, Text][] = [
  ["everyday", "Everyday use"],
  ["education", "General education"],
  ["office", "Office and productivity"],
  ["web_development", "Web development"],
  ["programming", "Programming"],
  ["gaming", "Gaming"],
  ["video_editing", "Video editing"],
  ["ai_ml", "AI and machine learning"],
];
const CONDITIONS: [Condition, Text][] = [
  ["used", "Used"],
  ["refurbished", "Refurbished"],
  ["new", "New"],
];

export function useDeal() {
  const { draft, change } = useDraft();
  const { deal } = draft;
  const set = (part: Partial<Deal>) => change({ deal: { ...deal, ...part } });
  return { deal, set };
}

/** A number field that is empty when nothing is known. Zero stays zero. */
function NumberInput(props: { value: number | null; max: number; onChange: (value: number | null) => void }) {
  return (
    <Input
      type="number"
      min={0}
      max={props.max}
      value={props.value ?? ""}
      onChange={(e) => {
        const value = e.target.valueAsNumber;
        props.onChange(Number.isFinite(value) && value >= 0 ? Math.min(value, props.max) : null);
      }}
    />
  );
}

export function ConditionField() {
  const t = useT();
  const { deal, set } = useDeal();
  return (
    <Field label={t("Sold as")}>
      <Select
        label={t("Sold as")}
        value={deal.condition}
        onChange={(condition) => set({ condition })}
        options={CONDITIONS.map(([value, label]) => ({ value, label: t(label) }))}
      />
    </Field>
  );
}

export function PriceFields() {
  const t = useT();
  const { deal, set } = useDeal();
  return (
    <>
      <div className="grid grid-cols-[1fr_5rem] gap-3">
        <Field label={t("Asking price")}>
          <NumberInput value={deal.price} max={1e12} onChange={(price) => set({ price })} />
        </Field>
        <Field label={t("Currency")}>
          <Input value={deal.currency} maxLength={8} onChange={(e) => set({ currency: e.target.value })} />
        </Field>
      </div>
      <Field label={t("Usual local price")} hint={t("What the same model in the same condition costs near you.")}>
        <NumberInput value={deal.reference_price} max={1e12} onChange={(reference_price) => set({ reference_price })} />
      </Field>
      <Field label={t("Warranty in months")} hint={t("0 for none. Leave empty if you do not know.")}>
        <NumberInput
          value={deal.warranty_months}
          max={240}
          onChange={(months) => set({ warranty_months: months === null ? null : Math.round(months) })}
        />
      </Field>
    </>
  );
}

export function ClaimFields() {
  const t = useT();
  const { deal, set } = useDeal();
  const claim = (part: Partial<Claims>) => set({ claims: { ...deal.claims, ...part } });
  const whole = (value: number | null) => (value === null ? null : Math.round(value));
  return (
    <>
      <Field label={t("Processor")}>
        <Input
          value={deal.claims.processor}
          maxLength={80}
          placeholder="Core i5 11th gen"
          onChange={(e) => claim({ processor: e.target.value })}
        />
      </Field>
      <Field label={t("Graphics card")}>
        <Input
          value={deal.claims.graphics}
          maxLength={80}
          placeholder="GTX 1650"
          onChange={(e) => claim({ graphics: e.target.value })}
        />
      </Field>
      <Field label={t("Memory (RAM) in GB")}>
        <NumberInput value={deal.claims.memory_gb} max={10_000} onChange={(v) => claim({ memory_gb: whole(v) })} />
      </Field>
      <Field label={t("SSD in GB")} hint={t("1 TB is 1000 GB.")}>
        <NumberInput value={deal.claims.ssd_gb} max={1_000_000} onChange={(v) => claim({ ssd_gb: whole(v) })} />
      </Field>
    </>
  );
}

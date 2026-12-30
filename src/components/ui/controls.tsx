import { Check, ChevronDown } from "lucide-react";
import { Select as S, Switch as W, Tabs as T, Tooltip as Tip, Progress as P } from "radix-ui";
import type { ComponentProps, ReactNode } from "react";
import { cn } from "@/lib/cn";

const field = "w-full rounded-md border bg-panel px-3 text-sm placeholder:text-muted/80 disabled:opacity-50";

export const Input = ({ className, ...props }: ComponentProps<"input">) => (
  <input className={cn(field, "h-9", className)} {...props} />
);

export const Textarea = ({ className, ...props }: ComponentProps<"textarea">) => (
  <textarea className={cn(field, "min-h-20 py-2", className)} {...props} />
);

export function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="flex flex-col gap-1.5">
      <span className="font-medium">{label}</span>
      {children}
      {hint && <span className="text-[13px] text-muted">{hint}</span>}
    </label>
  );
}

export function Select<V extends string>(props: {
  value: V | undefined;
  onChange: (value: V) => void;
  options: readonly { value: V; label: string }[];
  label: string;
  placeholder?: string;
  className?: string;
}) {
  return (
    <S.Root value={props.value ?? ""} onValueChange={(v) => props.onChange(v as V)}>
      <S.Trigger
        aria-label={props.label}
        className={cn(field, "flex h-9 items-center justify-between gap-2 text-left", props.className)}
      >
        <span className="truncate">
          <S.Value placeholder={props.placeholder} />
        </span>
        <ChevronDown className="size-4 shrink-0 text-muted" />
      </S.Trigger>
      <S.Portal>
        <S.Content
          position="popper"
          sideOffset={4}
          className="z-50 max-h-80 min-w-(--radix-select-trigger-width) overflow-hidden rounded-md border bg-panel shadow-lg"
        >
          <S.Viewport className="p-1">
            {props.options.map((o) => (
              <S.Item
                key={o.value}
                value={o.value}
                className="flex cursor-pointer items-center justify-between gap-6 rounded px-2.5 py-1.5 outline-none data-highlighted:bg-accent-soft"
              >
                <S.ItemText>{o.label}</S.ItemText>
                <S.ItemIndicator>
                  <Check className="size-4 text-accent" />
                </S.ItemIndicator>
              </S.Item>
            ))}
          </S.Viewport>
        </S.Content>
      </S.Portal>
    </S.Root>
  );
}

export function SwitchRow(props: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (value: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <label className="flex items-center justify-between gap-6 py-2.5">
      <span>
        <span className="block font-medium">{props.label}</span>
        {props.hint && <span className="block text-[13px] text-muted">{props.hint}</span>}
      </span>
      <W.Root
        checked={props.checked}
        onCheckedChange={props.onChange}
        disabled={props.disabled}
        className="h-6 w-10 shrink-0 rounded-full border bg-raised p-0.5 transition-colors data-[state=checked]:border-accent data-[state=checked]:bg-accent"
      >
        <W.Thumb className="block size-4.5 rounded-full bg-muted transition-transform data-[state=checked]:translate-x-4 data-[state=checked]:bg-accent-foreground" />
      </W.Root>
    </label>
  );
}

export function Tabs(props: {
  value: string;
  onChange: (value: string) => void;
  tabs: { id: string; label: string; icon?: ReactNode }[];
  children: ReactNode;
}) {
  return (
    <T.Root value={props.value} onValueChange={props.onChange}>
      <T.List className="mb-5 flex flex-wrap gap-x-1 border-b">
        {props.tabs.map((t) => (
          <T.Trigger
            key={t.id}
            value={t.id}
            className="-mb-px flex items-center gap-2 border-b-2 border-transparent px-3 py-2 font-medium text-muted hover:text-foreground data-[state=active]:border-accent data-[state=active]:text-foreground [&_svg]:size-4"
          >
            {t.icon}
            {t.label}
          </T.Trigger>
        ))}
      </T.List>
      <T.Content value={props.value} tabIndex={-1} className="outline-none">
        {props.children}
      </T.Content>
    </T.Root>
  );
}

export const TooltipProvider = Tip.Provider;

export function Tooltip({ text, children }: { text: string; children: ReactNode }) {
  return (
    <Tip.Root>
      <Tip.Trigger asChild>{children}</Tip.Trigger>
      <Tip.Portal>
        <Tip.Content
          sideOffset={6}
          collisionPadding={12}
          className="z-50 max-w-72 rounded-md bg-foreground px-2.5 py-1.5 text-[13px] text-background shadow-lg"
        >
          {text}
        </Tip.Content>
      </Tip.Portal>
    </Tip.Root>
  );
}

export function Progress({ value, label }: { value: number; label: string }) {
  const clamped = Math.min(100, Math.max(0, value));
  return (
    <P.Root value={clamped} aria-label={label} className="h-2 w-full overflow-hidden rounded-full bg-raised">
      <P.Indicator className="h-full bg-accent transition-[width] duration-300" style={{ width: `${clamped}%` }} />
    </P.Root>
  );
}

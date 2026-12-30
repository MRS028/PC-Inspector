import { X } from "lucide-react";
import { Dialog as D } from "radix-ui";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { useT } from "@/lib/i18n";
import { Button } from "./button";

export function Dialog(props: {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  children?: ReactNode;
  footer?: ReactNode;
  className?: string;
}) {
  const t = useT();
  return (
    <D.Root open={props.open} onOpenChange={(open) => !open && props.onClose()}>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-40 bg-black/45 data-[state=open]:animate-in data-[state=open]:fade-in-0" />
        <D.Content
          {...(props.description ? {} : { "aria-describedby": undefined })}
          className={cn(
            "fixed top-1/2 left-1/2 z-50 flex max-h-[86vh] w-[calc(100vw-3rem)] max-w-lg -translate-1/2 flex-col rounded-xl border bg-panel shadow-2xl data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:zoom-in-98",
            props.className,
          )}
        >
          <div className="flex items-start justify-between gap-4 px-5 pt-4 pb-3">
            <div>
              <D.Title className="text-base font-semibold">{props.title}</D.Title>
              {props.description && <D.Description className="mt-1 text-muted">{props.description}</D.Description>}
            </div>
            <D.Close asChild>
              <Button variant="ghost" size="icon" className="-mt-1 -mr-2" aria-label={t("Close")}>
                <X />
              </Button>
            </D.Close>
          </div>
          {props.children && <div className="min-h-0 overflow-y-auto px-5 pb-5">{props.children}</div>}
          {props.footer && <div className="flex justify-end gap-2 border-t px-5 py-3">{props.footer}</div>}
        </D.Content>
      </D.Portal>
    </D.Root>
  );
}

export function Confirm(props: {
  open: boolean;
  onClose: () => void;
  onConfirm: () => void;
  title: string;
  description: string;
  action: string;
  danger?: boolean;
}) {
  const t = useT();
  return (
    <Dialog
      open={props.open}
      onClose={props.onClose}
      title={props.title}
      description={props.description}
      footer={
        <>
          <Button onClick={props.onClose}>{t("Cancel")}</Button>
          <Button
            variant={props.danger ? "danger" : "primary"}
            onClick={() => {
              props.onClose();
              props.onConfirm();
            }}
          >
            {props.action}
          </Button>
        </>
      }
    />
  );
}

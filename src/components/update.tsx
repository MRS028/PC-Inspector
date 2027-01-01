import { CircleArrowUp } from "lucide-react";
import { useState } from "react";
import { bytes, date } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { cancelUpdate, installUpdate, useInstall, useUpdateCheck } from "@/lib/updates";
import { Meter } from "./meter";
import { Button } from "./ui/button";
import { Tooltip } from "./ui/controls";
import { Dialog } from "./ui/dialog";

/** Always in the header. It becomes active when a newer version can be installed. */
export function UpdateButton() {
  const t = useT();
  const { data, online, automatic } = useUpdateCheck();
  const [open, setOpen] = useState(false);
  const active = data && online;
  const reason = !automatic
    ? t("Automatic update check is off. You can check in Settings.")
    : !online
      ? t("No internet connection. The button becomes active when there is a newer version.")
      : t("No newer version has been found. The button becomes active when there is one.");
  return (
    <>
      {active ? (
        <Button variant="primary" onClick={() => setOpen(true)}>
          <CircleArrowUp />
          {t("Update")}
        </Button>
      ) : (
        <Tooltip text={reason}>
          <span tabIndex={0}>
            <Button variant="ghost" disabled>
              <CircleArrowUp />
              {t("Update")}
            </Button>
          </span>
        </Tooltip>
      )}
      <UpdateDialog open={open} onClose={() => setOpen(false)} />
    </>
  );
}

export function UpdateDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const t = useT();
  const { data, online } = useUpdateCheck();
  const { progress, error } = useInstall();
  if (!data) return null;
  const busy = progress !== null;
  return (
    <Dialog
      open={open}
      // While it runs, only the Cancel button ends it.
      onClose={() => !busy && onClose()}
      title={t("Version {version} is available", { version: data.version })}
      description={`${date(data.published_at)} · ${bytes(data.size_bytes)}`}
      footer={
        busy ? (
          <Button onClick={cancelUpdate} disabled={progress === 100}>
            {t("Cancel")}
          </Button>
        ) : (
          <>
            <Button onClick={onClose}>{t("Later")}</Button>
            <Button variant="primary" disabled={!online} onClick={() => void installUpdate()}>
              {t("Update now")}
            </Button>
          </>
        )
      }
    >
      <Notes text={data.notes} />
      <div className="mt-4 space-y-2" aria-live="polite">
        {busy ? (
          <>
            <p className="font-medium">
              {progress === 100 ? t("Installing. PC Inspect will restart.") : t("Downloading: {n}%", { n: progress })}
            </p>
            <Meter value={progress} label={t("Download progress")} />
          </>
        ) : (
          <p className="text-muted">
            {t("PC Inspect downloads the new version from GitHub and restarts. Your settings and inspections stay.")}
          </p>
        )}
        {!busy && !online && <p className="text-warn">{t("No internet connection.")}</p>}
        {error && (
          <p role="alert" className="break-words text-bad">
            {error}
          </p>
        )}
      </div>
    </Dialog>
  );
}

/** Release notes use only headings, lists and wrapped lines of Markdown. Anything else appears as it is written. */
function Notes({ text }: { text: string }) {
  const blocks: { kind: "heading" | "item" | "text"; text: string }[] = [];
  let open = false;
  for (const line of text.split("\n")) {
    const content = line.trim();
    const last = blocks.at(-1);
    if (!content) open = false;
    else if (/^#+ /.test(content)) {
      blocks.push({ kind: "heading", text: content.replace(/^#+ /, "") });
      open = false;
    } else if (content.startsWith("- ")) {
      blocks.push({ kind: "item", text: content.slice(2) });
      open = true;
    } else if (open && last) last.text += ` ${content}`;
    else {
      blocks.push({ kind: "text", text: content });
      open = true;
    }
  }
  return (
    <div lang="en" className="max-h-64 overflow-y-auto rounded-md border bg-raised px-4 py-3">
      {blocks.map((b, i) =>
        b.kind === "heading" ? (
          <p key={i} className="mt-3 mb-1 font-semibold first:mt-0">
            {b.text}
          </p>
        ) : (
          <p key={i} className={b.kind === "item" ? "ml-4 list-item list-disc" : undefined}>
            {b.text}
          </p>
        ),
      )}
    </div>
  );
}

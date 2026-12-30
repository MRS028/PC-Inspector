import { useQueries } from "@tanstack/react-query";
import { Trophy, X } from "lucide-react";
import { useState } from "react";
import { EmptyState, ErrorState, Loading, PageTitle } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Select, SwitchRow } from "@/components/ui/controls";
import type { InspectionDocument } from "@/ipc/model";
import { cn } from "@/lib/cn";
import { compare, differs } from "@/lib/compare";
import { date } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { savedInspection, useCurrentDocument, useSavedInspections } from "@/lib/inventory";

const CURRENT = "current";
const LIMIT = 4;

export function ComparePage() {
  const t = useT();
  const saved = useSavedInspections();
  const current = useCurrentDocument();
  const [ids, setIds] = useState<string[]>([CURRENT]);
  const [onlyDifferences, setOnlyDifferences] = useState(false);
  // An inspection can be deleted on the Reports page while it is selected here.
  const chosen = ids.filter((id) => id === CURRENT || saved.data?.some((s) => s.id === id));
  const loaded = useQueries({ queries: chosen.filter((id) => id !== CURRENT).map(savedInspection) });
  const documents = chosen
    .map((id) => (id === CURRENT ? current.data : loaded.find((q) => q.data?.id === id)?.data))
    .filter((d): d is InspectionDocument => d !== undefined);
  const failure = saved.error ?? current.error ?? loaded.find((q) => q.error)?.error;
  const options = [
    { value: CURRENT, label: t("This computer") },
    ...(saved.data ?? []).map((s) => ({ value: s.id, label: `${s.label || s.device}, ${date(s.created_at)}` })),
  ].filter((o) => !chosen.includes(o.value));
  const waiting = documents.length < chosen.length;

  return (
    <>
      <PageTitle
        title={t("Compare")}
        lead={t(
          "Puts this computer next to saved and imported inspections. A mark appears only on measured values where more or less is plainly better. A larger model number proves nothing.",
        )}
      />
      {failure && <ErrorState error={failure} />}
      <div className="mb-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex flex-wrap items-center gap-3">
          {options.length > 0 && chosen.length < LIMIT && (
            <Select
              label={t("Add a computer")}
              placeholder={t("Add a computer")}
              value={undefined}
              options={options}
              onChange={(id) => setIds([...chosen, id])}
              className="w-72"
            />
          )}
        </div>
        <SwitchRow label={t("Show differences only")} checked={onlyDifferences} onChange={setOnlyDifferences} />
      </div>
      {saved.data?.length === 0 && (
        <div className="mb-5">
          <EmptyState
            title={t("Nothing to compare with yet")}
            body={t(
              "Save an inspection on the Reports page, or import one from another computer. It then appears here.",
            )}
          />
        </div>
      )}
      {waiting && !failure && <Loading text={t("Reading")} />}
      {!waiting && documents.length > 0 && (
        <Table
          documents={documents}
          onlyDifferences={onlyDifferences && documents.length > 1}
          onRemove={(index) => setIds(chosen.filter((_, i) => i !== index))}
        />
      )}
    </>
  );
}

function Table(props: {
  documents: InspectionDocument[];
  onlyDifferences: boolean;
  onRemove: (index: number) => void;
}) {
  const t = useT();
  const { documents } = props;
  const groups = compare(documents)
    .map((g) => ({ ...g, rows: props.onlyDifferences ? g.rows.filter(differs) : g.rows }))
    .filter((g) => g.rows.length > 0);
  return (
    <div className="overflow-x-auto rounded-lg border bg-panel">
      <table className="w-full min-w-160 table-fixed text-left">
        <thead className="border-b">
          <tr>
            <th className="w-52 px-4 py-3" />
            {documents.map((d, i) => (
              <th key={i} className="px-4 py-3 align-top">
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <p className="font-semibold break-words">{d.label || name(d) || t("This computer")}</p>
                    <p className="text-[13px] font-normal text-muted">{date(d.created_at)}</p>
                  </div>
                  {documents.length > 1 && (
                    <Button variant="ghost" size="icon" aria-label={t("Remove")} onClick={() => props.onRemove(i)}>
                      <X />
                    </Button>
                  )}
                </div>
              </th>
            ))}
          </tr>
        </thead>
        {groups.map((g) => (
          <tbody key={g.title} className="border-b last:border-b-0">
            <tr>
              <th colSpan={documents.length + 1} className="px-4 pt-4 pb-1 font-semibold">
                {t(g.title)}
              </th>
            </tr>
            {g.rows.map((row, r) => (
              <tr key={r} className="align-top last:[&>*]:pb-4 [&>*]:px-4 [&>*]:py-1.5">
                <th className="font-normal text-muted">
                  {typeof row.label === "string" ? t(row.label) : row.label.text}
                  {row.note && <span className="block text-[13px]">{t(row.note)}</span>}
                </th>
                {row.values.map((v, i) => (
                  <td key={i} className={cn("break-words", documents.length > 1 && differs(row) && "font-medium")}>
                    {v ?? <span className="font-normal text-muted">{t("Unavailable")}</span>}
                    {row.best[i] && (
                      <Trophy aria-label={t("Best measured value")} className="ml-1.5 inline size-3.5 text-good" />
                    )}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        ))}
      </table>
    </div>
  );
}

function name(d: InspectionDocument) {
  const system = d.inventory.system;
  return system.state === "available" && system.value.model.state === "available"
    ? system.value.model.value
    : undefined;
}

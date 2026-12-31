import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Download, Eye, FileInput, Save, Trash2 } from "lucide-react";
import { useState } from "react";
import { EmptyState, ErrorState, Loading, PageTitle, Panel, Tag } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Field, Input, Select, SwitchRow } from "@/components/ui/controls";
import { Confirm, Dialog } from "@/components/ui/dialog";
import { api } from "@/ipc/client";
import type { InspectionSummary, Language, PrivacyOptions, ReportDetail, ReportFormat } from "@/ipc/model";
import { toInput, useDraft } from "@/lib/draft";
import { fileName, pickFile, pickTarget } from "@/lib/files";
import { bytes, dateTime } from "@/lib/format";
import { useLanguage, useT, type Text } from "@/lib/i18n";
import { useCurrentDocument, useSavedInspections } from "@/lib/inventory";
import { notify, notifyError } from "@/lib/notifications";
import { useSettings } from "@/lib/settings";

const FORMATS: { format: ReportFormat; name: string; about: Text }[] = [
  { format: "pdf", name: "PDF", about: "For printing and sending" },
  { format: "html", name: "HTML", about: "Opens in any browser, one file" },
  { format: "json", name: "JSON", about: "For importing into PC Inspect, always complete" },
];
const PRIVACY: { key: keyof PrivacyOptions; label: Text }[] = [
  { key: "include_serials", label: "Serial numbers" },
  { key: "include_mac", label: "MAC addresses" },
  { key: "include_ip", label: "IP addresses" },
  { key: "include_hostname", label: "Computer name and drive labels" },
];

export function ReportsPage() {
  const t = useT();
  const client = useQueryClient();
  const saved = useSavedInspections();
  const { draft, change } = useDraft();
  const current = useCurrentDocument();
  const [saving, setSaving] = useState(false);
  const [exporting, setExporting] = useState<InspectionSummary>();
  const [viewing, setViewing] = useState<InspectionSummary>();
  const [deleting, setDeleting] = useState<InspectionSummary>();
  const refresh = () => client.invalidateQueries({ queryKey: ["inspections"] });

  const save = async () => {
    setSaving(true);
    try {
      await api.saveInspection(toInput(draft));
      await refresh();
      notify("good", t("Inspection saved"));
    } catch (error) {
      notifyError(error);
    } finally {
      setSaving(false);
    }
  };
  const importFile = async () => {
    try {
      const path = await pickFile("PC Inspect", ["json"]);
      if (!path) return;
      await api.importReport(path);
      await refresh();
      notify("good", t("Report imported"));
    } catch (error) {
      notifyError(error);
    }
  };
  const remove = async (id: string) => {
    try {
      await api.deleteInspection(id);
      await refresh();
    } catch (error) {
      notifyError(error);
    }
  };

  return (
    <>
      <PageTitle
        title={t("Reports")}
        lead={t(
          "Save the state of this computer, then export it as a file. Everything stays on this computer until you share a file yourself.",
        )}
        actions={
          <Button onClick={() => void importFile()}>
            <FileInput />
            {t("Import a report")}
          </Button>
        }
      />
      <div className="space-y-5">
        <Panel title={t("This computer")}>
          <div className="flex flex-wrap items-end gap-4">
            <div className="min-w-64 flex-1">
              <Field label={t("Name of this inspection")}>
                <Input value={draft.label} maxLength={120} onChange={(e) => change({ label: e.target.value })} />
              </Field>
            </div>
            <Button variant="primary" disabled={saving} onClick={() => void save()}>
              <Save />
              {t(saving ? "Saving" : "Save inspection")}
            </Button>
          </div>
          {current.data?.assessment && (
            <p className="mt-3 text-muted">
              {t("Contains the hardware, {n} diagnostic results, {p} physical checks and {b} benchmarks.", {
                n: current.data.diagnostics.length,
                p: current.data.physical.length,
                b: current.data.benchmarks.length,
              })}
            </p>
          )}
        </Panel>
        {saved.error && <ErrorState error={saved.error} onRetry={() => void saved.refetch()} />}
        {saved.isPending && <Loading text={t("Reading")} />}
        {saved.data?.length === 0 && (
          <EmptyState
            title={t("No saved inspections")}
            body={t("Save this computer above, or import a JSON report that was made on another one.")}
          />
        )}
        {saved.data && saved.data.length > 0 && (
          <ul className="divide-y rounded-lg border bg-panel">
            {saved.data.map((s) => (
              <li key={s.id} className="flex flex-wrap items-center gap-x-6 gap-y-3 px-4 py-3">
                <div className="min-w-56 flex-1">
                  <p className="flex items-center gap-2 font-medium">
                    <span className="min-w-0 break-words">{s.label || s.device}</span>
                    {s.imported && <Tag text={t("Imported")} />}
                  </p>
                  <p className="text-muted">
                    {s.label ? `${s.device}, ` : ""}
                    {dateTime(s.created_at)}, {bytes(s.size_bytes)}
                  </p>
                </div>
                <div className="flex gap-2">
                  <Button size="sm" onClick={() => setViewing(s)}>
                    <Eye />
                    {t("View")}
                  </Button>
                  <Button size="sm" onClick={() => setExporting(s)}>
                    <Download />
                    {t("Export")}
                  </Button>
                  <Button size="sm" aria-label={t("Delete")} onClick={() => setDeleting(s)}>
                    <Trash2 />
                  </Button>
                </div>
              </li>
            ))}
          </ul>
        )}
      </div>
      {viewing && <Viewer inspection={viewing} onClose={() => setViewing(undefined)} />}
      {exporting && <ExportDialog inspection={exporting} onClose={() => setExporting(undefined)} />}
      <Confirm
        open={deleting !== undefined}
        onClose={() => setDeleting(undefined)}
        onConfirm={() => deleting && void remove(deleting.id)}
        title={t("Delete this inspection?")}
        description={t("It is removed from this computer. Exported files stay where they are.")}
        action={t("Delete")}
        danger
      />
    </>
  );
}

function Viewer({ inspection, onClose }: { inspection: InspectionSummary; onClose: () => void }) {
  const t = useT();
  const language = useLanguage((s) => s.language);
  const { data, error } = useQuery({
    queryKey: ["preview", inspection.id, language],
    queryFn: () => api.previewReport(inspection.id, language),
    gcTime: 0,
  });
  return (
    <Dialog open onClose={onClose} title={inspection.label || inspection.device} className="max-w-5xl">
      {error && <ErrorState error={error} />}
      {!data && !error && <Loading text={t("Reading")} />}
      {/* The empty sandbox blocks scripts, forms and navigation, also for imported reports. */}
      {data && (
        <iframe sandbox="" srcDoc={data} title={t("Report")} className="h-[70vh] w-full rounded-md border bg-white" />
      )}
    </Dialog>
  );
}

function ExportDialog({ inspection, onClose }: { inspection: InspectionSummary; onClose: () => void }) {
  const t = useT();
  const { settings } = useSettings();
  const interfaceLanguage = useLanguage((s) => s.language);
  const [language, setLanguage] = useState<Language>(interfaceLanguage);
  const [detail, setDetail] = useState<ReportDetail>("full");
  const [edited, setEdited] = useState<PrivacyOptions>();
  const [busy, setBusy] = useState<ReportFormat>();
  const privacy = edited ?? settings?.privacy;

  const run = async (format: ReportFormat, name: string) => {
    if (!privacy) return;
    try {
      const target = `${fileName(inspection.label || inspection.device)} ${inspection.created_at.slice(0, 10)}.${format}`;
      const path = await pickTarget(target, name, format);
      if (!path) return;
      setBusy(format);
      await api.exportReport(inspection.id, { format, detail, language, privacy, path });
      notify("good", t("Report saved"), path);
      onClose();
    } catch (error) {
      notifyError(error);
    } finally {
      setBusy(undefined);
    }
  };
  return (
    <Dialog open onClose={onClose} title={t("Export report")} description={inspection.label || inspection.device}>
      <h3 className="font-medium">{t("Include in the file")}</h3>
      <p className="text-[13px] text-muted">
        {t("These details can identify the computer or its owner. They are left out unless you switch them on.")}
      </p>
      {privacy && (
        <div className="mt-1 mb-4 divide-y">
          {PRIVACY.map(({ key, label }) => (
            <SwitchRow
              key={key}
              label={t(label)}
              checked={privacy[key]}
              onChange={(value) => setEdited({ ...privacy, [key]: value })}
            />
          ))}
        </div>
      )}
      <div className="mb-4 grid grid-cols-2 gap-3">
        <Field label={t("Length")}>
          <Select
            label={t("Length")}
            value={detail}
            onChange={setDetail}
            options={[
              { value: "full", label: t("Complete report") },
              { value: "summary", label: t("One page") },
            ]}
          />
        </Field>
        <Field label={t("Language")}>
          <Select
            label={t("Language")}
            value={language}
            onChange={setLanguage}
            options={[
              { value: "en", label: "English" },
              { value: "bn", label: "বাংলা" },
            ]}
          />
        </Field>
      </div>
      <div className="grid grid-cols-3 gap-3">
        {FORMATS.map((f) => (
          <button
            key={f.format}
            type="button"
            disabled={busy !== undefined || !privacy}
            onClick={() => void run(f.format, f.name)}
            className="rounded-lg border bg-panel p-3 text-left hover:border-accent hover:bg-accent-soft disabled:opacity-50"
          >
            <span className="block font-semibold">{busy === f.format ? t("Saving") : f.name}</span>
            <span className="block text-[13px] text-muted">{t(f.about)}</span>
          </button>
        ))}
      </div>
    </Dialog>
  );
}

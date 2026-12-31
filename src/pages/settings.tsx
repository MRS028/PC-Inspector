import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Database, Info, Lock, Palette } from "lucide-react";
import { useState } from "react";
import { ErrorState, Loading, PageTitle, Panel, SpecList, Value } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Field, Input, Select, SwitchRow, Tabs } from "@/components/ui/controls";
import { Confirm } from "@/components/ui/dialog";
import { api } from "@/ipc/client";
import type { Settings } from "@/ipc/model";
import { pickFile, pickTarget, stamp } from "@/lib/files";
import { celsius } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { useLive } from "@/lib/inventory";
import licences from "@/lib/licences.json";
import { notify, notifyError } from "@/lib/notifications";
import { useSettings } from "@/lib/settings";

type Update = (change: Partial<Settings>) => void;

export function SettingsPage() {
  const t = useT();
  const { settings, error, update } = useSettings();
  const [tab, setTab] = useState("general");
  if (error) return <ErrorState error={error} />;
  if (!settings) return <Loading text={t("Loading settings")} />;
  return (
    <>
      <PageTitle title={t("Settings")} />
      <Tabs
        value={tab}
        onChange={setTab}
        tabs={[
          { id: "general", label: t("General"), icon: <Palette /> },
          { id: "privacy", label: t("Privacy and reports"), icon: <Lock /> },
          { id: "data", label: t("Data"), icon: <Database /> },
          { id: "about", label: t("About"), icon: <Info /> },
        ]}
      >
        <div className="max-w-2xl space-y-5">
          {tab === "general" && <General settings={settings} update={update} />}
          {tab === "privacy" && <Privacy settings={settings} update={update} />}
          {tab === "data" && <Data />}
          {tab === "about" && <About />}
        </div>
      </Tabs>
    </>
  );
}

function General({ settings, update }: { settings: Settings; update: Update }) {
  const t = useT();
  return (
    <>
      <Panel title={t("Appearance")}>
        <div className="grid grid-cols-2 gap-4">
          <Field label={t("Theme")}>
            <Select
              label={t("Theme")}
              value={settings.theme}
              onChange={(theme) => update({ theme })}
              options={[
                { value: "system", label: t("Same as Windows") },
                { value: "light", label: t("Light") },
                { value: "dark", label: t("Dark") },
              ]}
            />
          </Field>
          <Field label={t("Language")}>
            <Select
              label={t("Language")}
              value={settings.language}
              onChange={(language) => update({ language })}
              options={[
                { value: "en", label: "English" },
                { value: "bn", label: "বাংলা" },
              ]}
            />
          </Field>
        </div>
        <p className="mt-3 text-[13px] text-muted">
          {t("Technical details, diagnostic findings and reports are in English.")}
        </p>
      </Panel>
      <Panel title={t("Hardware monitoring")}>
        <SwitchRow
          label={t("Update live values")}
          hint={t("Only while a screen that shows them is open.")}
          checked={settings.live_monitoring}
          onChange={(live_monitoring) => update({ live_monitoring })}
        />
        <div className="mt-2 max-w-60">
          <Field label={t("Refresh interval")}>
            <Select
              label={t("Refresh interval")}
              value={String(settings.refresh_ms)}
              onChange={(v) => update({ refresh_ms: Number(v) })}
              options={[1000, 2000, 5000, 10000, 30000].map((ms) => ({
                value: String(ms),
                label: t("{n} seconds", { n: ms / 1000 }),
              }))}
            />
          </Field>
        </div>
      </Panel>
      <CpuTemperature settings={settings} update={update} />
    </>
  );
}

/** Off by default. Switching it on needs a confirmation, because it involves a driver of another project. */
function CpuTemperature({ settings, update }: { settings: Settings; update: Update }) {
  const t = useT();
  const [asking, setAsking] = useState(false);
  const [elevating, setElevating] = useState(false);
  return (
    <Panel title={t("Processor temperature")}>
      <SwitchRow
        label={t("Read it through the PawnIO driver")}
        hint={t("Windows does not show the processor temperature itself. PC Inspect never installs a driver.")}
        checked={settings.cpu_temperature}
        onChange={(on) => (on ? setAsking(true) : update({ cpu_temperature: false }))}
      />
      {settings.cpu_temperature && <CpuTemperatureState onElevate={() => setElevating(true)} />}
      <Confirm
        open={asking}
        onClose={() => setAsking(false)}
        onConfirm={() => update({ cpu_temperature: true })}
        title={t("Read the processor temperature?")}
        description={t(
          "This needs PawnIO, a free, signed driver of another project that works deep inside Windows. You install it yourself from pawnio.eu and can remove it in Windows Settings. Do not install it on a computer that is not yours without the owner's permission. Some games with anti-cheat may refuse to start while it is installed.",
        )}
        action={t("Turn on")}
      />
      <Confirm
        open={elevating}
        onClose={() => setElevating(false)}
        onConfirm={() => void api.restartElevated().catch(notifyError)}
        title={t("Restart as administrator?")}
        description={t(
          "PC Inspect closes and opens again with more rights, used to read the processor temperature and SATA drive health. Windows asks you to confirm.",
        )}
        action={t("Restart as administrator")}
      />
    </Panel>
  );
}

function CpuTemperatureState({ onElevate }: { onElevate: () => void }) {
  const t = useT();
  const { data, error } = useLive();
  if (error) return <ErrorState error={error} />;
  if (!data) return <Loading text={t("Reading the sensor")} />;
  const reading = data.cpu_temperature_c;
  return (
    <div className="mt-2 border-t pt-3">
      <SpecList rows={[[t("Temperature now"), <Value key="t" reading={reading} format={celsius} />]]} />
      {reading.state !== "available" && <p className="mt-2 text-[13px] text-muted">{reading.reason}</p>}
      {reading.state === "needs_admin" && (
        <Button className="mt-3" onClick={onElevate}>
          {t("Restart as administrator")}
        </Button>
      )}
    </div>
  );
}

function Privacy({ settings, update }: { settings: Settings; update: Update }) {
  const t = useT();
  const privacy = (change: Partial<Settings["privacy"]>) => update({ privacy: { ...settings.privacy, ...change } });
  const report = (change: Partial<Settings["report"]>) => update({ report: { ...settings.report, ...change } });
  return (
    <>
      <Panel title={t("On screen")}>
        <SwitchRow
          label={t("Show serial numbers and addresses")}
          hint={t("Off hides them behind a mask, useful when others can see the screen.")}
          checked={settings.show_identifiers}
          onChange={(show_identifiers) => update({ show_identifiers })}
        />
      </Panel>
      <Panel title={t("Include in exported reports")}>
        <div className="divide-y">
          <SwitchRow
            label={t("Serial numbers")}
            checked={settings.privacy.include_serials}
            onChange={(include_serials) => privacy({ include_serials })}
          />
          <SwitchRow
            label={t("MAC addresses")}
            checked={settings.privacy.include_mac}
            onChange={(include_mac) => privacy({ include_mac })}
          />
          <SwitchRow
            label={t("IP addresses")}
            checked={settings.privacy.include_ip}
            onChange={(include_ip) => privacy({ include_ip })}
          />
          <SwitchRow
            label={t("Computer name and drive labels")}
            checked={settings.privacy.include_hostname}
            onChange={(include_hostname) => privacy({ include_hostname })}
          />
        </div>
      </Panel>
      <Panel title={t("Report contents")}>
        <div className="grid grid-cols-2 gap-4">
          <TextSetting
            label={t("Business name")}
            value={settings.report.business_name}
            save={(business_name) => report({ business_name })}
          />
          <TextSetting
            label={t("Inspector")}
            value={settings.report.inspector_name}
            save={(inspector_name) => report({ inspector_name })}
          />
        </div>
        <div className="mt-3 divide-y">
          <SwitchRow
            label={t("Benchmark results")}
            checked={settings.report.include_benchmarks}
            onChange={(include_benchmarks) => report({ include_benchmarks })}
          />
          <SwitchRow
            label={t("Full SMART attribute tables")}
            checked={settings.report.include_smart_attributes}
            onChange={(include_smart_attributes) => report({ include_smart_attributes })}
          />
        </div>
      </Panel>
    </>
  );
}

function TextSetting({ label, value, save }: { label: string; value: string; save: (value: string) => void }) {
  const [text, setText] = useState(value);
  return (
    <Field label={label}>
      <Input
        value={text}
        maxLength={120}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => text !== value && save(text)}
      />
    </Field>
  );
}

function Data() {
  const t = useT();
  const client = useQueryClient();
  const info = useQuery({ queryKey: ["app-info"], queryFn: api.appInfo, staleTime: Infinity });
  const [source, setSource] = useState<string | null>(null);
  const backup = async () => {
    try {
      const path = await pickTarget(`pc-inspect-backup-${stamp()}.db`, "PC Inspect backup", "db");
      if (!path) return;
      await api.backupDatabase(path);
      notify("good", t("Backup saved"), path);
    } catch (error) {
      notifyError(error);
    }
  };
  const restore = async (path: string) => {
    try {
      await api.restoreDatabase(path);
      await client.invalidateQueries();
      notify("good", t("Backup restored"));
    } catch (error) {
      notifyError(error);
    }
  };
  return (
    <>
      <Panel title={t("Backup")}>
        <p className="max-w-[62ch] text-muted">
          {t(
            "A backup holds settings, saved inspections and benchmark history in one file. It can contain serial numbers.",
          )}
        </p>
        <div className="mt-4 flex gap-2">
          <Button onClick={backup}>{t("Save backup")}</Button>
          <Button onClick={async () => setSource(await pickFile("PC Inspect backup", ["db"]))}>
            {t("Restore backup")}
          </Button>
        </div>
      </Panel>
      <Panel title={t("Stored on this computer")}>
        <p className="selectable break-all text-muted">{info.data?.data_dir}</p>
      </Panel>
      <Confirm
        open={source !== null}
        onClose={() => setSource(null)}
        onConfirm={() => source && void restore(source)}
        title={t("Restore this backup?")}
        description={t("Current settings, inspections and benchmark history will be replaced.")}
        action={t("Restore backup")}
        danger
      />
    </>
  );
}

function About() {
  const t = useT();
  const info = useQuery({ queryKey: ["app-info"], queryFn: api.appInfo, staleTime: Infinity });
  return (
    <>
      <Panel title="PC Inspect">
        <SpecList
          rows={[
            [t("Version"), info.data?.version ?? ""],
            [t("Licence"), "MIT"],
          ]}
        />
        <p className="mt-3 max-w-[62ch] text-muted">
          {t("PC Inspect works without internet access and never sends data anywhere.")}{" "}
          {t("Software inspection cannot replace a complete physical inspection or professional hardware testing.")}
        </p>
      </Panel>
      <Panel title={t("Open-source licences")}>
        <ul className="max-h-96 divide-y overflow-y-auto">
          {licences.map((l) => (
            <li key={`${l.name}${l.version}`} className="flex justify-between gap-4 py-1.5">
              <span className="selectable min-w-0 truncate">
                {l.name} <span className="text-muted">{l.version}</span>
              </span>
              <span className="shrink-0 text-muted">{l.licence}</span>
            </li>
          ))}
        </ul>
      </Panel>
    </>
  );
}

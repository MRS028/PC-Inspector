import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "@/App";
import type { InspectionDocument, Inventory, LiveSample, Settings } from "@/ipc/model";
import { useNotifications } from "@/lib/notifications";
import { inspection, inventory, missing } from "./data";

const settings: Settings = {
  theme: "light",
  language: "en",
  live_monitoring: false,
  refresh_ms: 2000,
  cpu_temperature: false,
  show_identifiers: false,
  privacy: { include_serials: false, include_mac: false, include_ip: false, include_hostname: false },
  report: { business_name: "", inspector_name: "", include_benchmarks: true, include_smart_attributes: true },
};
const live: LiveSample = {
  at: "2026-01-01T00:00:00Z",
  uptime_seconds: missing(),
  cpu_percent: missing(),
  cpu_mhz: missing(),
  cpu_temperature_c: missing(),
  cpu_limit_percent: missing(),
  memory_used_bytes: missing(),
  memory_total_bytes: missing(),
  gpus: [],
  thermal_zones: missing(),
  battery_percent: missing(),
};

const calls = vi.fn<(command: string, args: unknown) => void>();

function start(path: string, computer: Inventory, document: InspectionDocument, extra: Record<string, unknown> = {}) {
  const answers: Record<string, unknown> = {
    app_info: { version: "0.1.0", data_dir: "C:\\data", platform_supported: true },
    get_settings: settings,
    get_inventory: computer,
    live_sample: live,
    run_diagnostics: document.diagnostics,
    current_document: document,
    upgrade_advice: document.assessment?.upgrades,
    benchmark_defaults: { seconds: 5, threads: 0, memory_mib: 256, storage_mib: 1024, storage_dir: null },
    list_benchmarks: [],
    list_inspections: [],
    get_draft: null,
    ...extra,
  };
  mockIPC((command, args) => {
    calls(command, args);
    const answer = answers[command];
    // Commands reject with a plain object, not with an Error.
    // eslint-disable-next-line @typescript-eslint/only-throw-error
    if (answer instanceof Error) throw { code: "internal", message: answer.message };
    return answer ?? null;
  });
  window.location.hash = path;
  render(<App />);
}

const PAGES: [path: string, title: RegExp][] = [
  ["/hardware", /^Hardware$/],
  ["/diagnostics", /^Diagnostics$/],
  ["/physical", /^Physical check$/],
  ["/benchmarks", /^Benchmarks$/],
  ["/buying", /^Buying assistant$/],
  ["/upgrades", /^Upgrade advisor$/],
  ["/compare", /^Compare$/],
  ["/reports", /^Reports$/],
  ["/settings", /^Settings$/],
];

beforeEach(() => {
  calls.mockClear();
  useNotifications.setState({ items: [] });
});
afterEach(clearMocks);

describe.each([
  ["a laptop", inventory("laptop"), inspection()],
  ["a computer that reveals nothing", inventory("minimal"), inspection("document-minimal")],
])("every page works with %s", (_, computer, document) => {
  it.each(PAGES)("%s", async (path, title) => {
    start(path, computer, document);
    expect(await screen.findByRole("heading", { level: 1, name: title })).toBeTruthy();
    // Without a failure message of the page or of a command.
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("overview", () => {
  it("shows findings of the diagnostics", async () => {
    start("/", inventory("laptop"), inspection());
    expect(await screen.findByText(/ThinkPad T14/)).toBeTruthy();
    expect(await screen.findByText(/^Needs attention: \d+$/)).toBeTruthy();
  });
  it("shows an error instead of hiding it, and offers another try", async () => {
    start("/", inventory("laptop"), inspection(), { get_inventory: new Error("The driver stopped.") });
    expect((await screen.findAllByText("The driver stopped.")).length).toBeGreaterThan(0);
    expect(screen.getAllByRole("button", { name: "Try again" }).length).toBeGreaterThan(0);
  });
});

describe("diagnostics", () => {
  it("explains limits and asks before it restarts with more rights", async () => {
    const document = inspection();
    const first = document.diagnostics.find((d) => d.category === "storage");
    if (first) first.status = "not_tested";
    start("/diagnostics", { ...inventory("laptop"), elevated: false }, document);
    await userEvent.click(await screen.findByRole("button", { name: "Restart as administrator" }));
    expect(calls).not.toHaveBeenCalledWith("restart_elevated", expect.anything());
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Restart as administrator" }));
    expect(calls).toHaveBeenCalledWith("restart_elevated", expect.anything());
    expect(screen.getAllByText("Limits of this check:").length).toBeGreaterThan(0);
  });
});

describe("benchmarks", () => {
  it("warns first and starts only after a confirmation", async () => {
    start("/benchmarks", inventory("laptop"), inspection());
    const button = await screen.findByRole("button", { name: "Run all" });
    await waitFor(() => expect(button).toHaveProperty("disabled", false));
    await userEvent.click(button);
    expect(calls.mock.calls.some(([c]) => c === "run_benchmark")).toBe(false);
    const dialog = await screen.findByRole("dialog");
    expect(dialog.textContent).toContain("gets warm");
    expect(dialog.textContent).toContain("Your files are not touched");
    await userEvent.click(within(dialog).getByRole("button", { name: "Start" }));
    await waitFor(() => expect(calls.mock.calls.filter(([c]) => c === "run_benchmark")).toHaveLength(5));
  });
});

describe("buying assistant", () => {
  it("sends what was entered and shows how the score is made", async () => {
    start("/buying", inventory("laptop"), inspection());
    expect(await screen.findByText("How the score is made")).toBeTruthy();
    expect(screen.getByText(/cannot replace a complete physical inspection/)).toBeTruthy();
    await userEvent.type(screen.getByLabelText("Asking price"), "45000");
    await waitFor(() => {
      const inputs = calls.mock.calls.filter(([c]) => c === "current_document").map(([, a]) => JSON.stringify(a));
      expect(inputs.at(-1)).toContain('"price":45000');
    });
  });
});

describe("reports", () => {
  it("leaves identifiers out of an export by default", async () => {
    const list = [
      { id: "1", created_at: "2026-01-01T00:00:00Z", label: "Shop", imported: false, device: "PC", size_bytes: 10 },
    ];
    start("/reports", inventory("laptop"), inspection(), {
      list_inspections: list,
      "plugin:dialog|save": "C:\\out.pdf",
    });
    await userEvent.click(await screen.findByRole("button", { name: "Export" }));
    const dialog = await screen.findByRole("dialog");
    for (const choice of within(dialog).getAllByRole("switch"))
      expect(choice.getAttribute("aria-checked")).toBe("false");
    await userEvent.click(within(dialog).getByRole("button", { name: /^PDF/ }));
    await waitFor(() =>
      expect(calls).toHaveBeenCalledWith("export_report", {
        id: "1",
        format: "pdf",
        path: "C:\\out.pdf",
        privacy: settings.privacy,
      }),
    );
  });
  it("shows why an import was refused", async () => {
    start("/reports", inventory("laptop"), inspection(), {
      "plugin:dialog|open": "C:\\x.json",
      import_report: new Error("The file is not a PC Inspect report."),
    });
    await userEvent.click(await screen.findByRole("button", { name: "Import a report" }));
    expect(await screen.findByText(/not a PC Inspect report/)).toBeTruthy();
  });
  it("shows a saved report without letting it run anything", async () => {
    const list = [
      { id: "1", created_at: "2026-01-01T00:00:00Z", label: "Shop", imported: true, device: "PC", size_bytes: 10 },
    ];
    start("/reports", inventory("laptop"), inspection(), { list_inspections: list, preview_report: "<p>x</p>" });
    await userEvent.click(await screen.findByRole("button", { name: "View" }));
    const frame = await screen.findByTitle("Report");
    expect(frame.getAttribute("sandbox")).toBe("");
  });
});

describe("settings", () => {
  it("switches the language of the whole interface", async () => {
    start("/buying", inventory("laptop"), inspection(), { get_settings: { ...settings, language: "bn" } });
    expect(await screen.findByRole("heading", { level: 1, name: "কেনার সহায়ক" })).toBeTruthy();
  });
  it("reads the processor temperature only after a confirmation", async () => {
    start("/settings", inventory("laptop"), inspection());
    const row = await screen.findByRole("switch", { name: /PawnIO/ });
    expect(row.getAttribute("aria-checked")).toBe("false");
    await userEvent.click(row);
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(calls).not.toHaveBeenCalledWith("save_settings", expect.anything());
    await userEvent.click(row);
    await userEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Turn on" }));
    expect(calls).toHaveBeenCalledWith("save_settings", { settings: { ...settings, cpu_temperature: true } });
  });
  it("says why there is no processor temperature and offers the needed rights", async () => {
    const reading = { state: "needs_admin", reason: "Only for administrators." };
    start("/settings", inventory("laptop"), inspection(), {
      get_settings: { ...settings, cpu_temperature: true },
      live_sample: { ...live, cpu_temperature_c: reading },
    });
    expect(await screen.findByText("Only for administrators.")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Restart as administrator" }));
    expect(calls).not.toHaveBeenCalledWith("restart_elevated", expect.anything());
  });
});

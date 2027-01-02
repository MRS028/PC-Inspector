import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "@/App";
import type { InspectionDocument, Inventory, LiveSample, Settings, UpdateInfo } from "@/ipc/model";
import { EMPTY_DRAFT, useDraft } from "@/lib/draft";
import { useNotifications } from "@/lib/notifications";
import { PHYSICAL_ITEMS } from "@/lib/physical";
import { useInstall } from "@/lib/updates";
import { inspection, inventory, missing } from "./data";

const settings: Settings = {
  theme: "light",
  language: "en",
  live_monitoring: false,
  refresh_ms: 2000,
  show_identifiers: false,
  check_updates: true,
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
  ["/guide", /^Easy check$/],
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
  useDraft.setState({ draft: EMPTY_DRAFT, loaded: false });
});
afterEach(clearMocks);

describe.each([
  ["a laptop", inventory("laptop"), inspection()],
  ["a computer that reveals nothing", inventory("minimal"), inspection("current-minimal")],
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

describe("easy check", () => {
  const ran = () => calls.mock.calls.filter(([c]) => c === "run_benchmark").map(([, a]) => a as RunArguments);
  interface RunArguments {
    kind: string;
    config: { seconds: number };
  }

  it("shows results, uses and details without asking for anything", async () => {
    const document = inspection();
    start("/guide", inventory("laptop"), document);
    await screen.findByRole("heading", { level: 2, name: "Test results" });
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByRole("spinbutton")).toBeNull();
    const row = screen.getByRole("row", { name: /^Battery capacity left/ });
    expect(row.textContent).toContain("80% or more");
    expect(within(row).getByText("Careful")).toBeTruthy();
    // Speed tests are open until somebody runs them, and never shown as good.
    expect(
      within(screen.getByRole("row", { name: /^Drive speed, large files/ })).getAllByText("Not tested"),
    ).toHaveLength(2);
    expect(screen.getByText("Video editing").closest("li")?.textContent).toContain("Dedicated graphics memory");
    expect(screen.getByRole("link", { name: "All details: Processor" }).getAttribute("href")).toBe(
      "#/hardware?part=cpu",
    );
    expect(screen.getByText("SAMSUNG MZVLB512HBJQ-000L7")).toBeTruthy();
    expect(screen.getAllByText("What to do:").length).toBeGreaterThan(0);
    expect(screen.getByText(document.assessment?.questions[0] ?? "missing")).toBeTruthy();
    expect(ran()).toHaveLength(0);
  });
  it("reads the hardware again and measures with one click", async () => {
    start("/guide", inventory("laptop"), inspection());
    const button = await screen.findByRole("button", { name: "Start the test" });
    await waitFor(() => expect(button).toHaveProperty("disabled", false));
    await userEvent.click(button);
    await waitFor(() => expect(ran()).toHaveLength(4));
    expect(calls).toHaveBeenCalledWith("get_inventory", { refresh: true, language: "en" });
    expect(ran().map((r) => r.kind)).toEqual(["cpu_multi", "memory", "storage_sequential", "storage_random"]);
    // A shorter run would not show whether the processor keeps its speed.
    expect(ran()[0]?.config.seconds).toBe(10);
    expect(await screen.findByRole("button", { name: "Start the test" })).toBeTruthy();
  });
  it("reports a test that cannot run and goes on with the others", async () => {
    start("/guide", inventory("laptop"), inspection(), { run_benchmark: new Error("Only 1 GiB is free.") });
    const button = await screen.findByRole("button", { name: "Start the test" });
    await waitFor(() => expect(button).toHaveProperty("disabled", false));
    await userEvent.click(button);
    await waitFor(() => expect(ran()).toHaveLength(4));
    expect((await screen.findAllByText("Only 1 GiB is free.")).length).toBeGreaterThan(0);
  });
  it("offers the parts to try by hand, moves on after an answer and leaves a skipped part unchecked", async () => {
    start("/guide", inventory("laptop"), inspection());
    await userEvent.click(await screen.findByRole("button", { name: "Try the parts" }));
    const [first, second, third] = ["keyboard", "dead_pixels", "charging_port"].map((id) =>
      PHYSICAL_ITEMS.flatMap((g) => g.items).find((i) => i.id === id),
    );
    await screen.findByRole("heading", { level: 3, name: first?.title });
    await userEvent.click(screen.getByRole("button", { name: "Good" }));
    await screen.findByRole("heading", { level: 3, name: second?.title });
    await userEvent.click(screen.getByRole("button", { name: "Skip" }));
    await screen.findByRole("heading", { level: 3, name: third?.title });
    const { checks } = useDraft.getState().draft;
    expect(checks[first?.id ?? ""]?.status).toBe("passed");
    expect(checks[second?.id ?? ""]).toBeUndefined();
  });
  it("saves one page without identifiers", async () => {
    start("/guide", inventory("laptop"), inspection(), { save_inspection: "7", "plugin:dialog|save": "C:\\one.pdf" });
    await userEvent.click(await screen.findByRole("button", { name: "Save one page (PDF)" }));
    await waitFor(() =>
      expect(calls).toHaveBeenCalledWith("export_report", {
        id: "7",
        format: "pdf",
        detail: "summary",
        language: "en",
        path: "C:\\one.pdf",
        privacy: settings.privacy,
      }),
    );
  });
  it("saves nothing when the file dialog is closed", async () => {
    start("/guide", inventory("laptop"), inspection());
    await userEvent.click(await screen.findByRole("button", { name: "Save one page (PDF)" }));
    await waitFor(() => expect(calls.mock.calls.some(([c]) => c === "plugin:dialog|save")).toBe(true));
    expect(calls.mock.calls.some(([c]) => c === "save_inspection")).toBe(false);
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
        detail: "full",
        language: "en",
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

describe("updates", () => {
  const release: UpdateInfo = {
    version: "9.1.0",
    published_at: "2027-01-01T00:00:00Z",
    notes: "### Added\n\n- A long line\n  that goes on",
    size_bytes: 21_000_000,
  };
  const checks = () => calls.mock.calls.filter(([c]) => c === "check_update").length;
  const connect = (online: boolean) => {
    vi.spyOn(navigator, "onLine", "get").mockReturnValue(online);
    act(() => void window.dispatchEvent(new Event(online ? "online" : "offline")));
  };
  const hidden = () => screen.queryByRole("button", { name: "Update" }) === null;
  const button = () => screen.findByRole("button", { name: "Update" });
  afterEach(() => {
    vi.restoreAllMocks();
    useInstall.setState({ progress: null, error: null });
  });

  it("shows the button when a connection appears and installs after a confirmation", async () => {
    connect(false);
    start("/", inventory("laptop"), inspection(), { check_update: release });
    await screen.findByText(/ThinkPad T14/);
    expect(hidden()).toBe(true);
    expect(checks()).toBe(0);
    connect(true);
    await userEvent.click(await button());
    const dialog = await screen.findByRole("dialog", { name: "Version 9.1.0 is available" });
    expect(within(dialog).getByText("A long line that goes on")).toBeTruthy();
    expect(calls.mock.calls.some(([c]) => c === "install_update")).toBe(false);
    await userEvent.click(within(dialog).getByRole("button", { name: "Update now" }));
    expect(calls.mock.calls.some(([c]) => c === "install_update")).toBe(true);
  });
  it("has no button without a newer version", async () => {
    start("/", inventory("laptop"), inspection());
    await waitFor(() => expect(checks()).toBe(1));
    await screen.findByText(/ThinkPad T14/);
    expect(hidden()).toBe(true);
  });
  it("has no button and stays quiet when GitHub cannot be reached", async () => {
    start("/", inventory("laptop"), inspection(), { check_update: new Error("GitHub could not be reached.") });
    await waitFor(() => expect(checks()).toBe(1));
    expect(hidden()).toBe(true);
    expect(screen.queryByText("GitHub could not be reached.")).toBeNull();
  });
  it("shows why an update failed and allows another try", async () => {
    start("/", inventory("laptop"), inspection(), {
      check_update: release,
      install_update: new Error("The download does not match."),
    });
    await userEvent.click(await button());
    await userEvent.click(await screen.findByRole("button", { name: "Update now" }));
    expect(await screen.findByText("The download does not match.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Update now" })).toBeTruthy();
  });
  it("asks nobody when it is switched off, except by hand", async () => {
    start("/settings", inventory("laptop"), inspection(), { get_settings: { ...settings, check_updates: false } });
    await userEvent.click(await screen.findByRole("tab", { name: "About" }));
    expect(checks()).toBe(0);
    await userEvent.click(await screen.findByRole("button", { name: "Check now" }));
    expect(await screen.findByText("No newer version has been found.")).toBeTruthy();
    expect(checks()).toBe(1);
  });
});

describe("settings", () => {
  it("names the author and shows the whole licence", async () => {
    start("/settings", inventory("laptop"), inspection());
    await userEvent.click(await screen.findByRole("tab", { name: "About" }));
    expect(await screen.findByText("© 2026-2027 Md. Rifat Sheikh")).toBeTruthy();
    expect(screen.getByText(/GNU GENERAL PUBLIC LICENSE\s+Version 3, 29 June 2007/)).toBeTruthy();
    expect(screen.getByText(/Additional terms under section 7/)).toBeTruthy();
  });
  it("changes the language from every page and asks for the texts again", async () => {
    start("/", inventory("laptop"), inspection(), { save_settings: { ...settings, language: "bn" } });
    await userEvent.click(await screen.findByRole("button", { name: "বাংলা" }));
    expect(await screen.findByRole("button", { name: "English" })).toBeTruthy();
    await waitFor(() => expect(calls).toHaveBeenCalledWith("run_diagnostics", { language: "bn" }));
  });
  it("switches the language of the whole interface", async () => {
    start("/buying", inventory("laptop"), inspection(), { get_settings: { ...settings, language: "bn" } });
    expect(await screen.findByRole("heading", { level: 1, name: "কেনার সহায়ক" })).toBeTruthy();
  });
});

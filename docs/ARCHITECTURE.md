# Architecture

## Layers

```
React pages and components        src/pages, src/components
        |  typed hooks
Frontend logic                    src/lib (formatting, i18n, stores), src/ipc (typed client)
        |  Tauri IPC, JSON
IPC commands                      src-tauri/src/commands (thin: validate, call core, map errors)
        |  plain Rust calls
Core engine                       src-tauri/core (crate `inspect-core`, no Tauri dependency)
   |- model         shared data types, Reading<T>
   |- hardware      collectors, Windows only behind cfg(windows)
   |- parse         SMBIOS, EDID, NVMe, ATA SMART, CPU name parsers: pure functions
   |- diagnostics   rules over collected facts: pure
   |- assessment    buying assistant, scoring: pure
   |- upgrade       upgrade advisor: pure
   |- compare       side-by-side comparison: pure
   |- benchmark     portable workloads
   |- report        privacy filter, JSON, HTML, PDF
   `- storage_db    SQLite
```

Dependencies point downwards only. React never touches hardware; the core never knows about Tauri.

## Folder structure

```
pc-inspect/
  src/                  React application
    components/ui/      shadcn/ui style primitives
    components/         shared application components
    pages/              one folder or file per screen
    ipc/                typed command client and TypeScript model
    lib/                formatting, i18n, stores
  src-tauri/
    core/               inspect-core crate and its tests
    src/                Tauri shell: commands, state, logging
    capabilities/       IPC permissions
  tests/                frontend tests and fixtures (never bundled)
  docs/  scripts/  .github/workflows/
```

## Decisions

### ADR-1 A separate core crate
All logic lives in `inspect-core`. It compiles on any OS, so parsers, rules, reports and the database are tested in
seconds without a webview or a Windows machine. A `probe` example prints the full inventory as JSON, for
troubleshooting on real hardware.

### ADR-2 Every value is a `Reading<T>`
A field is `available { value, source }`, `unavailable { reason }`, `not_supported { reason }` or
`needs_admin { reason }`. The compiler therefore prevents a missing value from turning into `0`, and the UI can always
say where a number came from. Rules treat a missing value as *Unknown*, never as a pass.

### ADR-3 Native APIs before WMI, no PowerShell parsing
SMBIOS tables, DXGI, D3DKMT, SetupAPI, display configuration, battery IOCTLs, storage IOCTLs, IP Helper, TBS, PDH and
the event log cover the specification without administrator rights in most cases, start faster than WMI and are typed.
WMI is not used: every value it would add is available from one of these interfaces.
Functions missing on some Windows builds are resolved at run time so the application still starts there.

### ADR-4 No bundled kernel driver
Reading CPU package temperature needs ring 0 access. WinRing0, the driver used by many tools, exposes unrestricted
hardware access, has known CVEs (CVE-2020-14979, CVE-2021-41285) and is flagged by Microsoft Defender. Installing a
kernel driver on a seller's computer is not acceptable for this product. CPU temperature is therefore not read by
default. ADR-9 adds a way that the user can choose. ACPI thermal zones, which need no driver, are shown separately
under their own name.

Reading the values of a running LibreHardwareMonitor was evaluated and rejected: its WMI provider was removed in
version 0.9.5, and versions that still have it (0.9.4 and older) install the flagged driver.
GPU, NVMe and (with administrator rights) SATA temperatures need no driver.

### ADR-5 Reports are typeset in process
PDF is produced by the Typst library with embedded Noto Sans and Noto Sans Bengali. It shapes complex scripts
correctly, gives the same document on every computer and is testable without a browser. Report data is passed as JSON
values, never interpolated into markup, so notes cannot inject content. Cost: a larger binary.

### ADR-6 SQLite only
Settings, inspections and benchmark history share one SQLite file (bundled engine). A second store
(`tauri-plugin-store`) would add a dependency and a second backup path for no benefit.

### ADR-7 Rules, not an opaque score
Diagnostics and assessments are lists of findings with a rule id, evidence and limitation. The optional score is a
weighted sum over the areas that have evidence. Each area's weight, points and deductions are shown, together with
coverage: how much of the total weight could be evaluated at all.

### ADR-8 Collection model
Static inventory is collected once per launch on worker threads, cached and refreshed on demand. One failing collector
does not affect the others. Live values are sampled only while a screen that shows them is visible, at the configured
interval, by cheap counters only.

### ADR-9 Processor temperature through a driver the user installed
Status: accepted after 0.1.0; refines ADR-4, which still holds: PC Inspect contains, downloads, installs and starts no
driver.

[PawnIO](https://pawnio.eu) replaced WinRing0 in LibreHardwareMonitor and Fan Control. It runs only small modules
signed by its author, and each module offers a few fixed functions instead of free hardware access. When the user has
installed it and switched the setting on, PC Inspect loads one module and reads two registers (Intel: 0x1A2 and 0x1B1)
or one (AMD: SMN 0x59800).

- **Off by default.** Switching it on shows what the driver is and warns about computers that belong to others.
- **Read only.** The AMD module also has a function that writes some registers. PC Inspect never calls it.
- **Administrator rights** are needed, because the driver answers only administrators by default. PC Inspect asks
  before it restarts with them.
- **Licences.** The driver is GPL-2.0 with an exception for programs that use it through its device interface. The two
  modules are LGPL-2.1, included unmodified with their licence and origin in `src-tauri/core/assets/pawnio`.
- **Remaining risks.** Any kernel driver adds attack surface to the computer. Versions before 2.1.0 were blocked by
  the FACEIT anti-cheat, and other anti-cheat software may object too. Users should install the newest version.
- **Not covered.** AMD processors before Ryzen, Intel processors without a package sensor, and computers with several
  processors, where only one of them is read.

## Errors and logging
Core errors are a `thiserror` enum; the IPC layer maps them to `{ code, message }`. Logs are local rolling files with
structured fields. Serial numbers, addresses and hostnames are not logged.

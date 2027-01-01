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
   |- claims        what the seller said against the hardware: pure
   |- explain       meaning, advice and question for each finding: pure
   |- locale        Bengali texts of the core, from data/bn.json
   |- upgrade       upgrade advisor: pure
   |- compare       side-by-side comparison: pure
   |- benchmark     portable workloads
   |- report        privacy filter, JSON, HTML, PDF
   |- update        newest release, download, replacing the program: the only network access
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
kernel driver on a seller's computer is not acceptable for this product. CPU temperature is therefore reported as not supported, with this explanation. ACPI
thermal zones, which need no driver, are shown separately under their own name.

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

### ADR-10 English in storage, translation on display
Status: accepted after 0.1.0.

The core writes every text in English, and saved inspections and JSON reports stay in English. `locale` translates the
finished sentence when it is shown or typeset, by matching it against the templates in `data/bn.json`. Rules stay free
of language code, old reports appear in the chosen language, and a report from one computer can be read on another.
Cost: a changed English sentence loses its translation. A test reads the source and fails when a text has none; at run
time a text without a translation appears in English.

### ADR-11 Updates with the portable package
Status: accepted after 0.2.0. Replaces the earlier rule that the program never connects.

The Release workflow adds `update.json` (version, notes, size, SHA-256) to each release. The program reads it from the
fixed address of the newest release, which has no hourly limit like the GitHub API. It then downloads the portable zip,
compares the checksum, renames the running program file to `.old`, puts the new one in its place and restarts. The old
file is deleted at the next start.

- The installer is not used: it is about 300 MB because it carries WebView2, and the zip is about 20 MB. The program file
  is the same in both. For an installed copy the version in the Windows list of programs is corrected too. A later version
  that needs more files beside the program has to extend `update::install`.
- WinHTTP, part of Windows, makes the connection, so there is no HTTP library to ship, and the proxy settings and
  certificates of the computer apply.
- The Tauri updater was considered. It adds a signature by a separate key, but it runs the large installer, does not
  serve the portable program, and a lost key ends updates for every installed copy. Without it, an update is as
  trustworthy as the GitHub repository, like a download by hand.

## Errors and logging
Core errors are a `thiserror` enum; the IPC layer maps them to `{ code, message }`. Logs are local rolling files with
structured fields. Serial numbers, addresses and hostnames are not logged.

# Feature specification

PC Inspect is an offline-first Windows desktop application for inspecting, diagnosing, benchmarking,
comparing and evaluating PCs before purchase. This is the condensed product specification; every item is
a requirement unless marked otherwise.

## Non-negotiable rules

1. **Offline.** No cloud API, account, telemetry, analytics, remote asset, CDN, remote font, licence check or
   silent connection attempt. All data is stored locally.
2. **Honest.** Never fabricate, guess or hardcode a hardware value. A value that cannot be read is shown as
   *Unavailable*, *Not supported* or *Needs administrator*, with the reason. No mock data in live views.
3. **Careful wording.** A SMART "PASSED" flag alone never yields "healthy". No component is called defective
   without evidence. No device is called a guaranteed safe purchase. A score must expose its calculation.
4. **Private.** Serial numbers, MAC addresses, IP addresses and hostnames are excluded from shared reports by
   default and never logged. No passwords, cookies, documents or unrelated data are ever read.
5. **Least privilege.** Ordinary information needs no administrator rights. Elevation is explicit and by consent.
6. **Open source.** GPL-3.0 licence, buildable from a clean clone.

## Target

Windows 11 x64 and Windows 10 x64 (1809 or later). Desktops and laptops, zero or more dedicated GPUs, any number
of drives.

## Modules

| | Module | Scope |
|---|---|---|
| A | Dashboard | Identity, live CPU / RAM / GPU utilisation, temperatures, storage and battery health, configurable refresh |
| B | Hardware Explorer | CPU, GPU, RAM, motherboard, storage, display, battery, network, operating system |
| C | Diagnostics | Tests for CPU, GPU, memory, storage, battery and system; statuses Passed / Warning / Critical / Not tested / Unsupported / Unknown, each with evidence, timestamp and limitations |
| D | Physical inspection | Assisted display, keyboard, touchpad, speaker, microphone and webcam tests plus manual checklist; automated and user-confirmed results are kept distinct; notes |
| E | Benchmarks | CPU single / multi thread, memory, storage sequential and random; configurable, cancellable, non-destructive, versioned, with history |
| F | Comparison | Current system, saved inspections and imported reports side by side |
| G | Buying assistant | Price, condition, usage profile, warranty and all evidence into an explainable assessment for 8 usage profiles |
| H | Upgrade advisor | RAM, storage, CPU, GPU options with the evidence for each claim |
| I | Reports | PDF, HTML, JSON export; validated JSON import; privacy options; history |
| J | Settings | Theme, language, refresh interval, privacy, report preferences, database, backup / restore, about, licences |

## Delivery phases

1 Research and architecture · 2 Foundation · 3 UI · 4 Hardware collection · 5 Diagnostics · 6 Benchmarks ·
7 Buying assistant · 8 Reports · 9 Testing and optimisation · 10 Release preparation.
Every step is committed to git. Status is tracked in [ROADMAP.md](ROADMAP.md).

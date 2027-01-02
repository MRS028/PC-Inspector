# PC Inspect

A Windows program that works offline and helps you judge a computer before you buy it. It reads the hardware, checks its health,
measures its speed, guides you through a physical check, and writes a report.

![Buying assistant](docs/images/buying.png)

*The pictures show test data, not a real computer.*

## What it does

- **Easy check**: one click tests the computer and puts every result next to the normal value. Shows what the computer is
  good for and what is inside, and says in plain words what each finding means and what to ask the seller. Nothing to
  type in.
- **Hardware**: processor, graphics, memory modules, motherboard, drives, displays, battery, network, Windows.
- **Diagnostics**: SMART and NVMe health, battery wear, recorded hardware errors, device problems, memory settings.
- **Physical check**: 17 points, with tools for screen, keyboard, touchpad, sound, camera and wireless.
- **Benchmarks**: processor, memory and storage, with limits you set.
- **Buying assistant**: risks, missing information, price and fit for your use, with a score whose every point is explained.
- **Compare** up to 4 computers, and an **upgrade advisor** that cites its evidence.
- **Reports** as PDF, HTML and JSON, complete or on one page. English and Bengali interface and reports.
- **Update button** that appears only when there is an internet connection and a newer release.

## What it promises

- **Works offline.** No account and no telemetry. The only connection is the update check, which asks GitHub for the newest
  version and sends nothing about the computer. It can be switched off.
- **No invented values.** What cannot be read is shown as missing, with the reason.
- **Private.** Reports leave out serial numbers, addresses, the computer name and drive labels unless you add them.
- **No driver.** Starts without administrator rights.

It cannot replace a physical inspection or professional testing, and no result is a guarantee. In particular, Windows
offers no safe way to read the processor temperature. See [all limitations](docs/HARDWARE_LIMITATIONS.md).

![Overview](docs/images/overview.png)

## Install

Download the installer or the portable package from the [Releases](../../releases) page. Windows 11 x64, or Windows 10
x64 version 1809 or newer.

> **The files are not digitally signed**, so Windows SmartScreen can warn you. Compare the SHA-256 checksum first:
> [installation guide](docs/INSTALLATION.md).

## Build

```
npm ci
npm run tauri build
```

Tools and details: [docs/BUILDING.md](docs/BUILDING.md).

## Documentation

| | |
|---|---|
| [Architecture](docs/ARCHITECTURE.md) | structure and decisions |
| [Diagnostic rules](docs/DIAGNOSTIC_RULES.md) | every threshold and its reason |
| [Assessment](docs/ASSESSMENT_METHODOLOGY.md) | how the score is calculated |
| [Benchmarks](docs/BENCHMARK_METHODOLOGY.md) | what is measured, and when results compare |
| [Security model](docs/SECURITY_MODEL.md) | risks and controls |
| [Dependencies](docs/DEPENDENCIES.md) | purpose and licences |
| [Releasing](docs/RELEASING.md) | steps for maintainers |

[Contributing](CONTRIBUTING.md) · [Security policy](SECURITY.md) · [Changelog](CHANGELOG.md)

## Licence

Copyright (C) 2026-2027 Md. Rifat Sheikh. [GNU General Public License, version 3](LICENSE), with the additional terms in
[NOTICE](NOTICE).

- You may use, study, share and change the program.
- Who publishes a copy or a changed version must keep the author's name and the licence, and give the complete source code
  under the same licence.
- The name "PC Inspect" and the logo are not included. A changed version needs its own: [name and logo policy](TRADEMARKS.md).

Versions up to 0.4.0 were released under the MIT License. Licences of the included software are in
`THIRD-PARTY-LICENSES.txt` beside the program.

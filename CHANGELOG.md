# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Optional processor temperature. Off by default; it uses the separate PawnIO driver, which you install yourself. PC
  Inspect still contains and installs no driver. Intel with a package sensor, and AMD Ryzen or newer.

## [0.1.0] - Unreleased

### Added

- Overview with live processor, memory and graphics use.
- Hardware pages for processor, graphics, memory, motherboard, storage, displays, battery, network and Windows. Every
  value names its source, and every missing value names the reason.
- Diagnostics with documented rules, evidence and limits for each result.
- Physical check with 17 points and tools for screen, keyboard, touchpad, sound, camera and wireless.
- Benchmarks for processor, memory and storage with limits, cancellation and history.
- Buying assistant with an explained score for 8 kinds of use, comparison of up to 4 computers, and upgrade advice
  that cites its evidence.
- Reports as PDF, HTML and JSON. Serial numbers, MAC and IP addresses, computer name and drive labels are left out by
  default. JSON reports can be imported on another computer.
- English and Bengali interface, light and dark theme, backup and restore.

### Known limitations

- Processor temperature is not available, because Windows offers no safe interface for it.
- Findings, limits and reports are in English; the rest of the interface is also available in Bengali.
- There is no graphics benchmark.
- The files are not digitally signed.

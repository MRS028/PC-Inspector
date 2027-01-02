# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [0.4.1] - 2027-01-02

### Changed

- New licence: GNU General Public License, version 3, instead of MIT. Who publishes a copy must keep the author's name and
  give the source code. Versions up to 0.4.0 stay under MIT.
- The name and the logo have their own [policy](https://github.com/MRS028/PC-Inspector/blob/main/TRADEMARKS.md).
- The author, the licence and its full text are shown under Settings, About.

## [0.4.0] - 2027-01-01

### Added

- Easy check: one click tests processor, memory and drive in about a minute. Every result stands next to the value that is
  normal, with a clear mark: good, careful or problem.
- Easy check: what the computer is good for, from everyday use to gaming and AI, without choosing anything first.
- Easy check: the details of all parts on the same page, with a link to everything that is known about each part.
- A drive or memory that is much slower than normal is listed as a finding.
- Test results and suitable uses in the complete report.

### Changed

- The easy check asks for nothing. Trying the parts by hand is optional, and what the seller said and the price are
  entered in the Buying assistant.
- The update button is visible only when a newer version can be installed.
- Assessment methodology version 3. The score formula is the same.
- A benchmark that cannot run no longer stops the ones after it.

### Known limitations

- The speed limits are low on purpose and find only clear problems. They do not rank computers.
- Benchmark names and error messages are in English.
- Processor temperature is not available, because Windows offers no safe interface for it.
- There is no graphics benchmark.
- The files are not digitally signed.

## [0.3.0] - 2027-01-01

### Added

- Update button in the header. It becomes active when there is an internet connection and a newer release. One click
  downloads the new version (about 20 MB), checks it, replaces the program and starts it again. Works for the installed
  and the portable program.
- Settings, About: switch for the automatic check, and a button to check now.

### Changed

- PC Inspect now makes one kind of connection: to GitHub, for updates. Nothing about the computer is sent, and everything
  else works without internet as before.

### Known limitations

- Versions 0.1.0 and 0.2.0 have no update button. Install this version over them by hand once.
- Benchmark results, error messages and names of parts are in English.
- Processor temperature is not available, because Windows offers no safe interface for it.
- There is no graphics benchmark.
- The files are not digitally signed.

## [0.2.0] - 2026-12-31

### Added

- Easy check: the whole inspection in four short steps, written for people who buy a computer and do not repair them.
- What each finding means, what to do about it, and which questions to ask the seller.
- Comparison of what the seller said about processor, memory, SSD and graphics with what the computer reports.
- One-page report next to the complete one. Reports as PDF and HTML in English or Bengali.
- Findings, limits, reasons for missing values and advice in Bengali, and a language switch in the header.

### Changed

- Assessment methodology version 2: a difference from what the seller said is listed as a finding. The score formula is
  the same.

### Known limitations

- Benchmark results, error messages and names of parts are in English.
- Processor temperature is not available, because Windows offers no safe interface for it.
- There is no graphics benchmark.
- The files are not digitally signed.

## [0.1.0] - 2026-12-31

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

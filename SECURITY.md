# Security policy

## Supported versions

Only the newest release receives fixes.

## Reporting a vulnerability

Please do not open a public issue. Use **Report a vulnerability** on the Security tab of this repository. Describe the
version, the steps and the effect. You get an answer as soon as a maintainer has read it; this is a volunteer project
without a guaranteed time.

## What is in scope

- Network traffic caused by PC Inspect.
- Identifiers in an exported report although they were switched off, or in the log file.
- Code execution or file access through an imported report or through names reported by hardware.
- Writing to a disk outside the temporary benchmark file, the application data folder and files the user chose.
- Rights gained without the Windows confirmation.

The design is described in [docs/SECURITY_MODEL.md](docs/SECURITY_MODEL.md).

## Known facts

- Releases are not digitally signed. Check the SHA-256 checksum.
- WebView2 is a Windows component that Microsoft updates on its own schedule.

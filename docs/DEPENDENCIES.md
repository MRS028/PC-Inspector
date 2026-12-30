# Dependency selection and licences

Versions were checked against crates.io and npm on 2026-12-30. Exact versions are pinned by `Cargo.lock` and
`package-lock.json`.

## Rust

| Crate | Purpose | Licence |
|---|---|---|
| tauri 2, tauri-build | desktop shell | MIT or Apache-2.0 |
| tauri-plugin-dialog | native open / save dialogs | MIT or Apache-2.0 |
| tauri-plugin-single-instance | one running instance | MIT or Apache-2.0 |
| windows | Win32, DXGI, D3DKMT bindings | MIT or Apache-2.0 |
| wmi | LibreHardwareMonitor sensors | MIT or Apache-2.0 |
| raw-cpuid | CPUID decoding | MIT |
| rusqlite (bundled SQLite) | database | MIT; SQLite is public domain |
| typst, typst-pdf | PDF typesetting | Apache-2.0 |
| serde, serde_json, thiserror, uuid | data, errors, ids | MIT or Apache-2.0 |
| chrono, tracing, tracing-subscriber, tracing-appender | time, logging | MIT (chrono also Apache-2.0) |

## Frontend

| Package | Purpose | Licence |
|---|---|---|
| react, react-dom, react-router | UI and routing | MIT |
| @tauri-apps/api, plugin-dialog | IPC | MIT or Apache-2.0 |
| @tanstack/react-query, zustand | server state, UI state | MIT |
| tailwindcss, radix-ui, tailwind-merge, clsx | shadcn/ui foundation | MIT |
| class-variance-authority | component variants | Apache-2.0 |
| lucide-react | icons | ISC |
| recharts, motion (Framer Motion) | charts, transitions | MIT |
| @fontsource-variable fonts | bundled fonts | OFL-1.1 |
| vite, vitest, typescript, eslint, typescript-eslint | tooling, not shipped | MIT / Apache-2.0 |

TypeScript is held at 6.0 because typescript-eslint 8.79 supports `<6.1`.

## Licence implications

- All of the above are compatible with distributing PC Inspect under MIT. Apache-2.0 and OFL notices must be kept;
  the application lists them under Settings, Open-source licences.
- Fonts embedded in PDF files are Noto Sans and Noto Sans Bengali (OFL-1.1), which permits embedding.
- **LibreHardwareMonitor** is MPL-2.0. It is not bundled, linked or copied. PC Inspect only reads the WMI values that a
  separately installed copy publishes.
- **WebView2 Runtime** is a proprietary Microsoft component, part of Windows 11 and current Windows 10. The offline
  installer variant redistributes Microsoft's installer under its licence.

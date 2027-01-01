# Building

## Tools

- Windows 10 or 11 x64
- [Node.js](https://nodejs.org/) 22 or newer
- [Rust](https://rustup.rs/) stable, 1.92 or newer, with the `x86_64-pc-windows-msvc` toolchain
- Visual Studio Build Tools with **Desktop development with C++**
- WebView2 Runtime, already part of current Windows

The first build downloads packages and the tools for the installer. The finished program uses the network only for updates.

## Commands

```
npm ci
npm run tauri dev      # start with live reload
npm run tauri build    # program and installer
```

### Error: `dlltool could not create import library`

Rust uses its GNU toolchain, and the `dlltool` of MinGW cannot handle a space in the path, as in `PC Inspector`. Use
the Visual C++ toolchain, which releases use too:

```
rustup toolchain install stable-x86_64-pc-windows-msvc
rustup override set stable-x86_64-pc-windows-msvc
```

Without the Visual Studio Build Tools, a build folder whose path has no space also works for a test build. In
PowerShell: `$env:CARGO_TARGET_DIR = "C:\pc-inspect-target"`, then build again. The results are then in that folder.

### Duration

The first Rust build takes several minutes, because the PDF typesetter is large.

| Result | Path |
|---|---|
| Installer | `src-tauri/target/release/bundle/nsis/` |
| Program | `src-tauri/target/release/pc-inspect.exe` |

## Checks

```
npm run lint
npm test
cd src-tauri
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

After a change of the Rust model run `npm run types`. After a change of dependencies run `npm run licences`.

## Other systems

`src-tauri/core` and its tests also run on Linux and macOS. The collectors exist for Windows only; elsewhere every
hardware value is "Not supported". A Windows program can be cross-compiled for a quick test with
`npx tauri build --target x86_64-pc-windows-gnu`; it needs `WebView2Loader.dll` beside it. Releases are always built on
Windows.

## Helper programs

| Command in `src-tauri` | Purpose |
|---|---|
| `cargo run -p inspect-core --example probe` | everything that can be read, as JSON |
| `cargo run -p inspect-core --example evaluate -- inventory.json` | diagnostics, assessment and upgrades for a saved inventory |
| `cargo run -p inspect-core --example update -- copy-of-program.exe` | finds, downloads and installs the newest release into that file (Windows) |
| `cargo run -p inspect-core --example report -- document.json folder` | all report formats |

# Contributing

Thank you for helping. Bug reports from unusual hardware are especially useful.

## Rules of the project

1. **No invented data.** A value that cannot be read is a `Reading` with a reason. Never use 0, an empty text or a
   guess in its place.
2. **No network access, except for updates.** Only `core/src/update` may connect, and only to the releases of this
   repository. No telemetry, remote font or remote script. A test searches the interface for it.
3. **Careful words.** A finding says what the evidence shows. It never promises that hardware is healthy or that a
   purchase is safe.
4. **No identifiers in logs**, tests, issues or pull requests.
5. **No kernel driver and no destructive disk access.** Raw devices are opened for queries only.
6. New dependencies need a reason, a licence compatible with GPL-3.0 and an entry in [docs/DEPENDENCIES.md](docs/DEPENDENCIES.md).

## Licence of contributions

PC Inspect is under the [GNU General Public License, version 3](LICENSE), with the additional terms in [NOTICE](NOTICE).
By sending a contribution you agree that it is published under the same terms, and confirm that you have the right to do so.

## Workflow

1. Set up the tools: [docs/BUILDING.md](docs/BUILDING.md).
2. Create a branch and make one change per pull request.
3. Run the checks:

   ```
   npm run format:check && npm run lint && npm run build && npm test
   cd src-tauri
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

4. Add a line to [CHANGELOG.md](CHANGELOG.md) when users notice the change.

## Common tasks

| Task | Where |
|---|---|
| Add a hardware value | `core/src/model.rs`, the collector in `core/src/hardware/`, then `npm run types` and `src/pages/hardware.tsx` |
| Change a diagnostic rule | `core/src/diagnostics.rs` and [docs/DIAGNOSTIC_RULES.md](docs/DIAGNOSTIC_RULES.md) |
| Change the score | `core/src/assessment.rs`, raise `METHODOLOGY_VERSION`, and [docs/ASSESSMENT_METHODOLOGY.md](docs/ASSESSMENT_METHODOLOGY.md) |
| Change a benchmark | `core/src/benchmark/`, raise `SUITE_VERSION`, and [docs/BENCHMARK_METHODOLOGY.md](docs/BENCHMARK_METHODOLOGY.md) |
| Add a processor socket | `core/data/platforms.json` with a manufacturer page and the date you checked it |
| Add text to the interface | the English text is the key; add the Bengali text in `src/lib/bn.ts`. Texts of the core: `src-tauri/core/data/bn.json` |

`core/` means `src-tauri/core/`.

## Reporting a hardware problem

Run `cargo run -p inspect-core --example probe` in `src-tauri`, or export a JSON report with all identifiers switched
off. Read the file before you attach it.

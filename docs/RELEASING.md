# Releasing

1. Choose the version by [Semantic Versioning](https://semver.org/). Set it in `package.json` (then run
   `npm install --package-lock-only`) and in `src-tauri/Cargo.toml` under `[workspace.package]`.
2. Move the entries in `CHANGELOG.md` under the version and set the date.
3. Run `npm run licences` and all checks of [BUILDING.md](BUILDING.md).
4. Check the notes: `node scripts/release-notes.mjs v0.1.0`.
5. Try the program on a real laptop and a real desktop. Automatic tests cannot see real sensors.
6. Commit, tag and push:

   ```
   git tag -a v0.1.0 -m "PC Inspect 0.1.0"
   git push origin main v0.1.0
   ```

7. The Release workflow builds a **draft** with the installer, the portable zip, `SHA256SUMS.txt` and the notes. GitHub
   adds the source code. Install it once, then publish the draft.

Without a computer at hand, the tag can also be made on the website: **Releases > Draft a new release**, type the new tag,
choose `main` and publish. The workflow then adds the files and the notes to that release. It is public without files
until the build has finished.

If the build did not start or stopped for a reason outside the code, start it again under **Actions > Release > Run
workflow** and choose the tag. This works for tags made after this option was added.

## Signing

Releases are unsigned. If a certificate becomes available, set `bundle.windows.signCommand` in `tauri.conf.json`, and
only then change the warnings in `README.md`, `docs/INSTALLATION.md` and `scripts/release-notes.mjs`.

// Checks that a tag matches the version everywhere and writes the notes of that version:
// node scripts/release-notes.mjs v0.1.0 release-notes.md
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const [tag, target] = process.argv.slice(2);
const fail = (message) => {
  console.error(message);
  process.exit(1);
};
if (!/^v\d+\.\d+\.\d+(-[\w.]+)?$/.test(tag ?? "")) fail("Usage: release-notes.mjs v<major>.<minor>.<patch> [file]");
const version = tag.slice(1);
const inPackage = JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version;
const inCargo = /^\[workspace\.package\][^[]*?^version = "([^"]+)"/ms.exec(
  readFileSync(join(root, "src-tauri", "Cargo.toml"), "utf8"),
)?.[1];
if (inPackage !== version) fail(`package.json has version ${inPackage}, the tag has ${version}.`);
if (inCargo !== version) fail(`Cargo.toml has version ${inCargo}, the tag has ${version}.`);

const lines = readFileSync(join(root, "CHANGELOG.md"), "utf8").split(/\r?\n/);
const start = lines.findIndex((l) => l.startsWith(`## [${version}]`));
if (start < 0) fail(`CHANGELOG.md has no section for ${version}.`);
const length = lines.slice(start + 1).findIndex((l) => l.startsWith("## ["));
const body = lines
  .slice(start + 1, length < 0 ? undefined : start + 1 + length)
  .join("\n")
  .trim();
const notes = `${body}

## Before you install

The files are **not digitally signed**. Windows SmartScreen can therefore show "Windows protected your PC". Compare the
SHA-256 checksum with \`SHA256SUMS.txt\` before you choose "More info" and "Run anyway":

\`\`\`powershell
Get-FileHash .\\PC-Inspect-${version}-x64-setup.exe -Algorithm SHA256
\`\`\`

The checksum shows that the download is complete and the same as this release. It does not replace a signature.
`;
if (target) writeFileSync(target, notes);
else console.log(notes);

// Lists every shipped dependency in src/lib/licences.json and collects the full licence texts in
// src-tauri/resources/THIRD-PARTY-LICENSES.txt, which is part of every release.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const lock = JSON.parse(readFileSync(join(root, "package-lock.json"), "utf8"));
const npm = Object.entries(lock.packages)
  .filter(([path, p]) => path && !p.dev && !p.devOptional && !p.optional)
  .map(([path, p]) => ({
    name: path.split("node_modules/").pop(),
    version: p.version,
    licence: p.license ?? "see package",
    folder: join(root, path),
  }));

const metadata = JSON.parse(
  execFileSync(
    "cargo",
    ["metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"],
    { cwd: join(root, "src-tauri"), encoding: "utf8", maxBuffer: 1 << 28 },
  ),
);
const packages = new Map(metadata.packages.map((p) => [p.id, p]));
const nodes = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));
const shipped = new Set();
const visit = (id) => {
  if (shipped.has(id)) return;
  shipped.add(id);
  for (const dep of nodes.get(id).deps) {
    // Build scripts and test tools are not part of the program.
    if (dep.dep_kinds.some((k) => k.kind === null)) visit(dep.pkg);
  }
};
metadata.workspace_members.forEach(visit);
const rust = [...shipped]
  .map((id) => packages.get(id))
  .filter((p) => p.source !== null)
  .map((p) => ({
    name: p.name,
    version: p.version,
    licence: p.license ?? "see package",
    folder: dirname(p.manifest_path),
  }));

const assets = [
  {
    name: "Noto Sans, Noto Sans Bengali (report fonts)",
    version: "",
    licence: "OFL-1.1",
    folder: join(root, "src-tauri", "core", "assets", "fonts"),
  },
  {
    name: "PawnIO modules IntelMSR and AMDFamily17 (source: github.com/namazso/PawnIO.Modules)",
    version: "",
    licence: "LGPL-2.1",
    folder: join(root, "src-tauri", "core", "assets", "pawnio"),
  },
];
const byName = (a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0);
const list = [...new Map([...npm, ...rust, ...assets].map((l) => [`${l.name}@${l.version}`, l])).values()].sort(byName);

const summary = list.map(({ name, version, licence }) => ({ name, version, licence }));
writeFileSync(join(root, "src", "lib", "licences.json"), JSON.stringify(summary, null, 1) + "\n");

// Equal texts are printed once, after the names of all packages that use them.
const texts = new Map();
const without = [];
for (const item of list) {
  const label = `${item.name} ${item.version} (${item.licence})`;
  const files = existsSync(item.folder)
    ? readdirSync(item.folder, { withFileTypes: true }).filter(
        (f) => f.isFile() && /^(licen[cs]e|copying|notice|copyright|unlicense|ofl)/i.test(f.name),
      )
    : [];
  if (files.length === 0) without.push(label);
  for (const file of files) {
    const text = readFileSync(join(item.folder, file.name), "utf8").replace(/\r\n/g, "\n").trim();
    const users = texts.get(text) ?? new Set();
    texts.set(text, users.add(label));
  }
}
const line = "=".repeat(80);
const parts = [...texts].map(([text, users]) => `${line}\n${[...users].join("\n")}\n${line}\n\n${text}\n`);
const head =
  "PC Inspect contains the following software. The licence texts are copied from the packages.\n\n" +
  `Packages that name their licence without including its text:\n${without.map((w) => `  ${w}`).join("\n")}\n`;
const folder = join(root, "src-tauri", "resources");
mkdirSync(folder, { recursive: true });
writeFileSync(join(folder, "THIRD-PARTY-LICENSES.txt"), `${head}\n${parts.join("\n")}`);
console.log(`${list.length} dependencies, ${texts.size} licence texts, ${without.length} without a text`);

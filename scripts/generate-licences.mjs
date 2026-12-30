// Lists every shipped dependency and its licence in src/lib/licences.json.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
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
  }));

const tree = execFileSync(
  "cargo",
  ["tree", "--target", "x86_64-pc-windows-msvc", "-e", "normal", "--prefix", "none", "--no-dedupe", "-f", "{p}|{l}"],
  { cwd: join(root, "src-tauri"), encoding: "utf8", maxBuffer: 1 << 26 },
);
const rust = tree
  .split("\n")
  .filter((line) => line && !line.includes("(/") && !line.includes(":\\"))
  .map((line) => {
    const [pkg, licence] = line.split("|");
    const [name, version] = pkg.split(" ");
    return { name, version: version.slice(1), licence: licence || "see package" };
  });
const assets = [{ name: "Noto Sans, Noto Sans Bengali (report fonts)", version: "", licence: "OFL-1.1" }];
const unique = new Map([...npm, ...rust, ...assets].map((l) => [`${l.name}@${l.version}`, l]));
const list = [...unique.values()].sort((a, b) => a.name.localeCompare(b.name));
writeFileSync(join(root, "src", "lib", "licences.json"), JSON.stringify(list, null, 1) + "\n");
console.log(`${list.length} dependencies`);

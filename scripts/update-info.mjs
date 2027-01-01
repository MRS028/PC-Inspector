// Writes update.json, which the update button of the program reads from the newest release:
// node scripts/update-info.mjs v0.1.0 folder-with-the-portable-zip release-notes.md
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [tag, folder, notes] = process.argv.slice(2);
const version = tag.replace(/^v/, "");
const file = readFileSync(join(folder, `PC-Inspect-${version}-x64-portable.zip`));
const info = {
  version,
  published_at: new Date().toISOString(),
  // The part about checking a download by hand does not concern an update inside the program.
  notes: readFileSync(notes, "utf8").split("\n## Before you install")[0].trim(),
  size_bytes: file.length,
  sha256: createHash("sha256").update(file).digest("hex"),
};
writeFileSync(join(folder, "update.json"), JSON.stringify(info, null, 2) + "\n");

// Generates src/ipc/model.ts from the Rust model, so both sides always agree.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = mkdtempSync(join(tmpdir(), "pc-inspect-types-"));
try {
  execFileSync("cargo", ["test", "-q", "-p", "inspect-core", "--lib", "export_bindings"], {
    cwd: join(root, "src-tauri"),
    env: { ...process.env, TS_RS_EXPORT_DIR: out, TS_RS_LARGE_INT: "number" },
    stdio: "inherit",
  });
  copyFileSync(join(out, "model.ts"), join(root, "src", "ipc", "model.ts"));
} finally {
  rmSync(out, { recursive: true, force: true });
}

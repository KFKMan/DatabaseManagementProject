/**
 * Build the self-contained TechMart executable.
 *
 * Steps:
 *   1. build the SvelteKit app as a static SPA (this needs Deno only at build
 *      time, never on the end user's machine);
 *   2. copy `frontend/build` into the server's rust-embed directory;
 *   3. compile the Rust binary with the UI and SQLite inside it.
 *
 * Usage:
 *   deno task standalone
 *   deno task standalone --target x86_64-unknown-linux-musl
 *
 * The resulting binary is `backend/target/release/dbm-server` (or the
 * target-specific directory, with `.exe` on Windows).
 */

import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const frontend = join(root, "frontend");
const backend = join(root, "backend");
const webAssets = join(backend, "crates/server/assets/web");
const frontendBuild = join(frontend, "build");

function run(
  command: string,
  args: string[],
  cwd: string,
  env?: Record<string, string>,
) {
  const result = new Deno.Command(command, {
    args,
    cwd,
    env,
    stdout: "inherit",
    stderr: "inherit",
  }).outputSync();
  if (!result.success) {
    throw new Error(
      `${command} ${args.join(" ")} failed with exit code ${result.code}`,
    );
  }
}

async function copyDir(source: string, destination: string): Promise<void> {
  await Deno.mkdir(destination, { recursive: true });
  for await (const entry of Deno.readDir(source)) {
    const from = join(source, entry.name);
    const to = join(destination, entry.name);
    if (entry.isDirectory) {
      await copyDir(from, to);
    } else {
      await Deno.copyFile(from, to);
    }
  }
}

async function emptyDir(path: string): Promise<void> {
  await Deno.mkdir(path, { recursive: true });
  for await (const entry of Deno.readDir(path)) {
    await Deno.remove(join(path, entry.name), { recursive: true });
  }
}

// ---- 1. static frontend ----------------------------------------------------
console.log("→ building static SvelteKit frontend");
run(Deno.execPath(), ["task", "build"], frontend, { STATIC_EMBED: "1" });

const index = join(frontendBuild, "index.html");
if (!(await Deno.stat(index)).isFile) {
  throw new Error(`frontend build did not produce ${index}`);
}

// ---- 2. stage assets for rust-embed ---------------------------------------
console.log(`→ embedding frontend into ${webAssets}`);
await emptyDir(webAssets);
// Keep the tracked marker so the Cargo embed directory exists on a clean
// checkout even after this local staging step.
await Deno.writeTextFile(join(webAssets, ".gitkeep"), "");
await copyDir(frontendBuild, webAssets);

// ---- 3. release binary ----------------------------------------------------
const targetIndex = Deno.args.indexOf("--target");
const target = targetIndex >= 0 ? Deno.args[targetIndex + 1] : undefined;
const cargoArgs = ["build", "--release", "--locked", "-p", "server"];
if (target) cargoArgs.push("--target", target);

console.log(`→ compiling server${target ? ` for ${target}` : ""}`);
run("cargo", cargoArgs, backend);

const outputDir = target
  ? join(backend, "target", target, "release")
  : join(backend, "target", "release");
// The suffix follows the *target*, not the host: a Windows build can be
// cross-compiled on Linux.
const targetIsWindows = target
  ? target.includes("windows")
  : Deno.build.os === "windows";
const binary = join(
  outputDir,
  targetIsWindows ? "dbm-server.exe" : "dbm-server",
);
await Deno.stat(binary);
console.log(`\n✔ self-contained binary: ${binary}`);
console.log(
  "  Run it and open http://localhost:8080 — SQLite is created automatically.",
);

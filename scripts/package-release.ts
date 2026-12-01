/**
 * Package an already-built standalone binary for GitHub Releases.
 *
 * Usage:
 *   deno run -A scripts/package-release.ts --target x86_64-unknown-linux-musl --version v1.0.0
 *
 * Each archive contains only the executable, the licence and a short run
 * guide. There is no installer, Node runtime, Deno runtime or system SQLite
 * requirement: the binary embeds both the SQLite engine and the SvelteKit UI.
 */

import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const backend = join(root, "backend");

function argument(name: string, fallback?: string): string {
  const index = Deno.args.indexOf(`--${name}`);
  if (index >= 0 && Deno.args[index + 1]) return Deno.args[index + 1];
  if (fallback !== undefined) return fallback;
  throw new Error(`missing --${name}`);
}

const target = argument("target", "x86_64-unknown-linux-gnu");
const version = argument("version", "dev");
const outDir = join(root, argument("out", "dist"));

const platform = (() => {
  const match: Record<string, string> = {
    "x86_64-unknown-linux-musl": "linux-x86_64",
    "x86_64-unknown-linux-gnu": "linux-x86_64",
    "aarch64-unknown-linux-musl": "linux-aarch64",
    "x86_64-apple-darwin": "macos-x86_64",
    "aarch64-apple-darwin": "macos-aarch64",
    "x86_64-pc-windows-msvc": "windows-x86_64",
    "aarch64-pc-windows-msvc": "windows-aarch64",
    // GNU ABI builds are produced on Linux with mingw-w64; they only need the
    // msvcrt.dll that ships with every Windows installation.
    "x86_64-pc-windows-gnu": "windows-x86_64",
    "aarch64-pc-windows-gnullvm": "windows-aarch64",
  };
  return match[target] ?? target;
})();

const isWindows = target.includes("windows");
const binaryName = isWindows ? "dbm-server.exe" : "dbm-server";
// A host build (`cargo build --release`) lands in target/release; CI's
// explicit cross-target builds land in target/<triple>/release.
const binaryCandidates = [
  join(backend, "target", target, "release", binaryName),
  join(backend, "target", "release", binaryName),
];
const binary = binaryCandidates.find((candidate) => {
  try {
    return Deno.statSync(candidate).isFile;
  } catch {
    return false;
  }
});
if (!binary) {
  throw new Error(
    `binary not found:\n  ${
      binaryCandidates.join("\n  ")
    }\nRun: deno task standalone --target ${target}`,
  );
}
const packageName = `techmart-${version}-${platform}`;
const stage = join(outDir, packageName);
const archive = isWindows
  ? join(outDir, `${packageName}.zip`)
  : join(outDir, `${packageName}.tar.gz`);

await Deno.remove(stage, { recursive: true }).catch(() => {});
await Deno.mkdir(stage, { recursive: true });
await Deno.copyFile(binary, join(stage, binaryName));
await Deno.copyFile(join(root, "LICENSE"), join(stage, "LICENSE"));

// RUN.txt is read by whoever extracts the archive, so it only mentions the
// platform it ships with: the macOS quarantine hint is noise in a Windows zip.
const os = platform.startsWith("windows")
  ? "windows"
  : platform.startsWith("macos")
  ? "macos"
  : "linux";

const platformSteps: Record<typeof os, string> = {
  windows: `1. Extract this archive.
2. Double-click dbm-server.exe (or run it from a terminal).
3. Open http://localhost:8080 in your browser.`,
  macos: `1. Extract this archive.
2. Run ./dbm-server
3. Open http://localhost:8080 in your browser.`,
  linux: `1. Extract this archive.
2. Run ./dbm-server (if the executable bit was lost while extracting:
   chmod +x dbm-server)
3. Open http://localhost:8080 in your browser.`,
};

const platformNote: Record<typeof os, string> = {
  windows: `Windows note: this build is not code-signed, so SmartScreen may report an
unknown publisher — choose "More info" then "Run anyway". The server listens on
127.0.0.1 only, so Windows Firewall does not prompt; set HOST=0.0.0.0 to reach
it from another device.`,
  macos: `macOS note: this is an unsigned community build; the first time, right-click the
binary and choose Open, or run:
  xattr -d com.apple.quarantine ./dbm-server`,
  linux: `Linux note: the binary is statically linked against musl, so it runs on any
distribution regardless of the installed glibc version.`,
};

await Deno.writeTextFile(
  join(stage, "RUN.txt"),
  `TechMart — standalone release ${version}
================================================

${platformSteps[os]}

The server listens on http://127.0.0.1:8080 and on the first start creates
data/techmart.db next to the working directory, applies the migrations and
seeds the demo catalogue. No Node.js, Deno, npm, PostgreSQL or system SQLite
installation is required: the web UI and the SQLite engine are inside the
binary. Delete the data directory to start again from the demo data.

Command line:
  dbm-server --help       all options
  dbm-server --version    print the version (also reported by /api/health)
  dbm-server --open       open the UI in the default browser

Environment variables:
  PORT=8080
  HOST=127.0.0.1           bind address; 0.0.0.0 allows LAN access
  DATABASE_URL=sqlite://data/techmart.db?mode=rwc
  DB_AUTO_MIGRATE=true
  LOG_FILE=techmart.log    also append the logs to a file
  RUST_LOG=info

${platformNote[os]}
`,
);

if (isWindows && Deno.build.os === "windows") {
  const command = [
    "-NoProfile",
    "-NonInteractive",
    "-Command",
    `Compress-Archive -Path '${stage}\\*' -DestinationPath '${archive}' -Force`,
  ];
  const result = new Deno.Command("powershell.exe", {
    args: command,
    stdout: "inherit",
    stderr: "inherit",
  }).outputSync();
  if (!result.success) throw new Error("Compress-Archive failed");
} else if (isWindows) {
  // Cross-compiled Windows build on Linux/macOS: no PowerShell available.
  // `zip -l` keeps CRLF out of RUN.txt but leaves the original line endings;
  // the archive is only meant to be extracted on Windows either way.
  const result = new Deno.Command("zip", {
    args: ["-q", "-r", "-X", archive, packageName],
    cwd: outDir,
    stdout: "inherit",
    stderr: "inherit",
  }).outputSync();
  if (!result.success) throw new Error("zip failed");
} else {
  const result = new Deno.Command("tar", {
    args: ["-czf", archive, "-C", outDir, packageName],
    stdout: "inherit",
    stderr: "inherit",
  }).outputSync();
  if (!result.success) throw new Error("tar failed");
}

const bytes = await Deno.readFile(archive);
const digest = await crypto.subtle.digest("SHA-256", bytes);
const hash = Array.from(new Uint8Array(digest))
  .map((byte) => byte.toString(16).padStart(2, "0"))
  .join("");
const checksum = `${hash}  ${basename(archive)}\n`;
await Deno.writeTextFile(`${archive}.sha256`, checksum);

console.log(`✔ ${archive}`);
console.log(`  sha256 ${hash}`);

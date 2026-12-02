// Regenerate the SVG diagrams committed under docs/diagrams/.
// The PDF build uses those SVGs, so Graphviz is only needed when a diagram changes.
// Run: deno task report:diagrams

import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");
const diagrams = join(root, "docs", "diagrams");

const sources = [
  "architecture.dot",
  "er-chen.dot",
  "eer.dot",
  "relational.dot",
  "order-lifecycle.dot",
];

let dotVersion = "";
try {
  const probe = await new Deno.Command("dot", { args: ["-V"] }).output();
  dotVersion = new TextDecoder().decode(probe.stderr).trim();
} catch {
  console.error(
    "Graphviz `dot` was not found.\n" +
      "Install Graphviz, or use the committed SVGs without regenerating them.\n" +
      "  Debian/Ubuntu: sudo apt install graphviz\n" +
      "  macOS:         brew install graphviz\n" +
      "  Windows:       winget install Graphviz.Graphviz",
  );
  Deno.exit(1);
}

console.log(`Using ${dotVersion.replace(/^dot - /, "Graphviz ")}`);

for (const source of sources) {
  const input = join(diagrams, source);
  const output = input.replace(/\.dot$/, ".svg");
  const result = await new Deno.Command("dot", {
    args: ["-Tsvg", input, "-o", output],
    stdout: "piped",
    stderr: "piped",
  }).output();

  if (!result.success) {
    console.error(`dot failed for ${relative(root, input)}:`);
    console.error(new TextDecoder().decode(result.stderr));
    Deno.exit(1);
  }
  console.log(`wrote ${relative(root, output)}`);
}

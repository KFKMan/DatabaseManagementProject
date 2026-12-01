// Build REPORT.pdf from docs/REPORT.md.
//
// The Markdown stays the single source of truth. This script:
//   1. inlines local images as data URIs (screenshots + committed SVG diagrams),
//   2. renders the Markdown to print HTML with the stylesheet next to this file,
//   3. prints it with the Chromium that Playwright already installs for E2E,
//   4. stamps a footer and page numbers with pdf-lib, then writes REPORT.pdf.
//
// Run from the repository root:
//   deno task report
//
// Flags:
//   --input <path>    Markdown source (default: docs/REPORT.md)
//   --output <path>   PDF destination (default: REPORT.pdf)
//   --html            also write docs/report/report.html for debugging

import { marked } from "marked";
import { PDFDocument, StandardFonts, rgb } from "pdf-lib";
import { chromium } from "playwright";
import { dirname, extname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");
const docsDir = join(root, "docs");

const argv = Deno.args;
const flag = (name: string, fallback: string): string => {
  const index = argv.indexOf(name);
  if (index === -1) return fallback;
  const value = argv[index + 1];
  if (!value || value.startsWith("--")) {
    throw new Error(`${name} needs a path`);
  }
  return value;
};

const inputPath = resolve(root, flag("--input", "docs/REPORT.md"));
const outputPath = resolve(root, flag("--output", "REPORT.pdf"));
const writeHtml = argv.includes("--html");

const escapeHtml = (value: string): string =>
  value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

const MIME: Record<string, string> = {
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".svg": "image/svg+xml",
  ".webp": "image/webp",
};

/** Resolve an image reference from docs/REPORT.md to a self-contained data URI. */
const inlineImage = (src: string): string => {
  if (/^https?:/.test(src)) {
    throw new Error(
      `Remote image ${src} is not supported: the report must build offline.`,
    );
  }
  const path = isAbsolute(src) ? src : resolve(docsDir, src);
  const extension = extname(path).toLowerCase();
  const mime = MIME[extension];
  if (!mime) {
    throw new Error(`Unsupported image type "${extension}" for ${src}`);
  }
  let bytes: Uint8Array;
  try {
    bytes = Deno.readFileSync(path);
  } catch {
    throw new Error(
      `Missing report image: ${src} (looked in ${relative(root, path)}).\n` +
        "Run `deno task report:diagrams` if a diagram SVG is absent.",
    );
  }
  const base64 = bytes.toBase64();
  return `data:${mime};base64,${base64}`;
};

/** Turn each standalone Markdown image into a captioned <figure>. */
const replaceImages = (markdown: string): string => {
  // `[ \t]*` instead of `\s*`: consuming the newline after an image would glue
  // the generated </figure> to the next heading and marked would print it raw.
  const imageLine =
    /^!\[([^\]]*)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)[ \t]*$/gm;

  return markdown.replace(
    imageLine,
    (_match, alt: string, src: string, title: string | undefined) => {
      const caption = (title || alt).trim();
      // UI screenshots are capped a little lower than diagrams so the first one
      // still fits under the section heading instead of leaving a blank page.
      const kind = /(^|\/)screenshots\//.test(src) ? " class=\"screenshot\"" : "";
      return [
        "<figure>",
        `<img${kind} src="${inlineImage(src)}" alt="${escapeHtml(alt)}" loading="eager">`,
        caption ? `<figcaption>${escapeHtml(caption)}</figcaption>` : "",
        "</figure>",
        "",
      ].join("\n");
    },
  );
};

const renderMarkdown = (markdown: string): string =>
  marked.parse(markdown, { gfm: true, async: false }) as string;

const markdown = await Deno.readTextFile(inputPath);
const coverSeparator = markdown.indexOf("\n---\n");
if (coverSeparator === -1) {
  throw new Error(
    "docs/REPORT.md must contain a `---` line after the cover block.",
  );
}

const coverMarkdown = markdown.slice(0, coverSeparator).trim();
const bodyMarkdown = markdown
  .slice(coverSeparator + 5)
  .replaceAll("<!-- page: landscape -->", '<div class="landscape">')
  .replaceAll("<!-- /page -->", "</div>")
  .trim();

const coverHtml = renderMarkdown(replaceImages(coverMarkdown));
const bodyHtml = renderMarkdown(replaceImages(bodyMarkdown));

// A remote or unconverted image would silently print as a broken icon.
const relativeImage = bodyHtml.match(/<img[^>]+src="(?!data:)/);
if (relativeImage) {
  throw new Error(
    "An image was not inlined; put each image on its own Markdown line.",
  );
}

const css = await Deno.readTextFile(join(here, "report.css"));
const documentHtml = `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>TechMart Retail Information System — Course Project Report</title>
  <meta name="author" content="Kaan Faruk Kınalı">
  <style>${css}</style>
</head>
<body>
  <main>
    <section class="cover">${coverHtml}</section>
    <section class="content">${bodyHtml}</section>
  </main>
</body>
</html>`;

if (writeHtml) {
  const debugPath = join(here, "report.html");
  await Deno.writeTextFile(debugPath, documentHtml);
  console.log(`wrote ${relative(root, debugPath)}`);
}

console.log(`Rendering ${relative(root, inputPath)} …`);

let browser;
try {
  browser = await chromium.launch({ headless: true });
} catch (error) {
  console.error(
    "\nChromium could not start. Install the browser once with:\n" +
      "  cd frontend && deno task test:e2e:install\n",
  );
  throw error;
}

let rawPdf: Uint8Array;
try {
  const page = await browser.newPage();
  await page.setContent(documentHtml, { waitUntil: "load" });
  await page.emulateMedia({ media: "print" });
  await page.evaluate(async () => {
    await document.fonts.ready;
    await Promise.all(
      Array.from(document.images).map((image) =>
        image.complete
          ? Promise.resolve()
          : new Promise<void>((resolve) => {
              image.addEventListener("load", () => resolve(), { once: true });
              image.addEventListener("error", () => resolve(), { once: true });
            }),
      ),
    );
  });

  rawPdf = await page.pdf({
    preferCSSPageSize: true,
    printBackground: true,
  });
} finally {
  await browser.close();
}

// Stamp a quiet footer on every page except the cover. Doing it here instead of
// Chromium's header/footer template keeps the cover clean and lets the page
// numbers follow the actual PDF pages (including the landscape EER page).
const pdf = await PDFDocument.load(rawPdf);
const font = await pdf.embedFont(StandardFonts.Helvetica);
const pages = pdf.getPages();
const total = pages.length;
const pointsPerMm = 72 / 25.4;

pages.forEach((page, index) => {
  if (index === 0) return;

  const width = page.getWidth();
  const left = 17 * pointsPerMm;
  const right = width - 17 * pointsPerMm;
  const lineY = 12.4 * pointsPerMm;
  const textY = 8.6 * pointsPerMm;
  const grey = rgb(0.42, 0.47, 0.55);
  const rule = rgb(0.88, 0.91, 0.94);

  page.drawLine({
    start: { x: left, y: lineY },
    end: { x: right, y: lineY },
    thickness: 0.4,
    color: rule,
  });
  page.drawText("TechMart - Database Management Course Project", {
    x: left,
    y: textY,
    size: 7.6,
    font,
    color: grey,
  });

  const label = `${index + 1} / ${total}`;
  page.drawText(label, {
    x: right - font.widthOfTextAtSize(label, 7.6),
    y: textY,
    size: 7.6,
    font,
    color: grey,
  });
});

pdf.setTitle("TechMart Retail Information System — Course Project Report");
pdf.setAuthor("Kaan Faruk Kınalı");
pdf.setSubject("Database Management course project: design, implementation and verification");
pdf.setKeywords([
  "PostgreSQL",
  "database design",
  "EER",
  "Rust",
  "Axum",
  "SeaORM",
  "SvelteKit",
]);
pdf.setCreator("docs/report/build.ts");
pdf.setProducer("Deno + Playwright + pdf-lib");
pdf.setCreationDate(new Date());
pdf.setModificationDate(new Date());

const bytes = await pdf.save();
await Deno.writeFile(outputPath, bytes);

const sizeMb = (bytes.byteLength / (1024 * 1024)).toFixed(2);
console.log(
  `wrote ${relative(root, outputPath)} — ${total} pages, ${sizeMb} MB`,
);

// Build REPORT.pdf from docs/REPORT.md.
//
// The Markdown stays the single source of truth. This script:
//   1. inlines local images as data URIs (screenshots + committed SVG diagrams),
//   2. numbers every figure and table caption per chapter ("Figure 4.1", "Table 9.2"),
//   3. renders the cover, the table of contents and every chapter with the
//      Chromium that Playwright already installs for E2E,
//   4. merges them, writes the real page number of every chapter into the
//      contents page, stamps a footer and writes REPORT.pdf.
//
// Rendering each chapter on its own makes the contents page exact: every
// chapter starts on a fresh page, so its page number is simply the sum of the
// pages before it — no guessed layout, no second text-extraction pass.
//
// Run from the repository root:
//   deno task report
//
// Flags:
//   --input <path>    Markdown source (default: docs/REPORT.md)
//   --output <path>   PDF destination (default: REPORT.pdf)
//   --html            also write docs/report/report.html for debugging

import { marked } from "marked";
import { PDFDocument, rgb, StandardFonts } from "pdf-lib";
import { type Browser, chromium } from "playwright";
import {
  dirname,
  extname,
  isAbsolute,
  join,
  relative,
  resolve,
} from "node:path";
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
  // An optional `{width=88%}` after the image keeps one wide diagram inside the
  // page without shrinking every other figure.
  const imageLine =
    /^!\[([^\]]*)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)(?:\{([^}]*)\})?[ \t]*$/gm;

  return markdown.replace(
    imageLine,
    (
      _match,
      alt: string,
      src: string,
      title: string | undefined,
      attributes: string | undefined,
    ) => {
      const caption = (title || alt).trim();
      const kind = /(^|\/)screenshots\//.test(src) ? ' class="screenshot"' : "";
      const width = attributes?.match(/width=([\d.]+%)/)?.[1];
      const style = width ? ` style="width:${width}"` : "";
      return [
        "<figure>",
        `<img${kind}${style} src="${inlineImage(src)}" alt="${
          escapeHtml(alt)
        }" loading="eager">`,
        caption ? `<figcaption>${escapeHtml(caption)}</figcaption>` : "",
        "</figure>",
        "",
      ].join("\n");
    },
  );
};

/**
 * Markdown has no table caption syntax, so a paragraph that starts with
 * `Table — ` becomes the numbered caption of the table that follows it.
 */
const replaceTableCaptions = (markdown: string): string =>
  markdown.replace(
    /^Table\s+—\s+(.+)$/gm,
    (_match, caption: string) =>
      `<p class="table-caption">${escapeHtml(caption.trim())}</p>`,
  );

const renderMarkdown = (markdown: string): string =>
  marked.parse(markdown, { gfm: true, async: false }) as string;

type CaptionEntry = {
  kind: "figure" | "table";
  label: string;
  caption: string;
  id: string;
};

/**
 * Prefix figures and tables with their chapter-relative number, give every
 * caption a stable id and collect the entries for the lists of figures/tables.
 */
const numberCaptions = (
  html: string,
  chapter: string,
): { html: string; entries: CaptionEntry[] } => {
  const entries: CaptionEntry[] = [];

  const withFigures = html.replace(
    /<figure>([\s\S]*?)<\/figure>/g,
    (_match, inner: string) => {
      const index = entries.filter((entry) => entry.kind === "figure").length +
        1;
      const label = `Figure ${chapter}.${index}`;
      const id = `fig-${chapter}-${index}`;
      const caption =
        inner.match(/<figcaption>([\s\S]*?)<\/figcaption>/)?.[1] ??
          "";
      const body = inner.replace(
        /<figcaption>[\s\S]*?<\/figcaption>/,
        caption
          ? `<figcaption><span class="caption-label">${label}</span>${caption}</figcaption>`
          : "",
      );
      entries.push({ kind: "figure", label, caption, id });
      return `<figure id="${id}">${body}</figure>`;
    },
  );

  const withTables = withFigures.replace(
    /<p class="table-caption">([\s\S]*?)<\/p>/g,
    (_match, caption: string) => {
      const index = entries.filter((entry) => entry.kind === "table").length +
        1;
      const label = `Table ${chapter}.${index}`;
      const id = `tab-${chapter}-${index}`;
      entries.push({ kind: "table", label, caption, id });
      return `<p class="table-caption" id="${id}"><span class="caption-label">${label}</span>${caption}</p>`;
    },
  );

  return { html: withTables, entries };
};

type Chapter = {
  /** "4" for a numbered chapter, "A" for an appendix — used in captions. */
  key: string;
  /** The heading text below "## ", e.g. "4. Database design". */
  heading: string;
  markdown: string;
};

type Rendered = {
  html: string;
  pdf: Uint8Array;
  pages: number;
};

const css = await Deno.readTextFile(join(here, "report.css"));

const htmlDocument = (body: string): string =>
  `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>TechMart Retail Information System — Course Project Report</title>
  <meta name="author" content="Kaan Faruk Kınalı">
  <style>${css}</style>
</head>
<body>
${body}
</body>
</html>`;

const markdown = await Deno.readTextFile(inputPath);
const coverSeparator = markdown.indexOf("\n---\n");
if (coverSeparator === -1) {
  throw new Error(
    "docs/REPORT.md must contain a `---` line after the cover block.",
  );
}

const coverMarkdown = markdown.slice(0, coverSeparator).trim();
const bodyMarkdown = markdown.slice(coverSeparator + 5).trim();

// Split the body into chapters (`## 1. Title`) and appendices
// (`## Appendix A. Title`). Each one is rendered on its own page so the
// contents page can state its exact page number.
const chapters: Chapter[] = [];
const heading = /^## (?:(\d+)\.|Appendix ([A-Z])\.) (.+)$/gm;
const headings = [...bodyMarkdown.matchAll(heading)];
if (headings.length === 0) {
  throw new Error("docs/REPORT.md contains no `## <n>. <title>` chapters.");
}
headings.forEach((match, index) => {
  const start = match.index ?? 0;
  const end = index + 1 < headings.length
    ? (headings[index + 1].index ?? bodyMarkdown.length)
    : bodyMarkdown.length;
  const key = match[1] ?? `Appendix ${match[2]}`;
  chapters.push({
    key,
    heading: (match[0] as string).replace(/^## /, ""),
    markdown: bodyMarkdown.slice(start, end).trim(),
  });
});

if (bodyMarkdown.slice(0, headings[0].index ?? 0).trim().length > 0) {
  throw new Error(
    "Content before the first chapter would lose its page number; move it into a chapter.",
  );
}

const chapterHtml = (
  chapter: Chapter,
): { html: string; entries: CaptionEntry[] } => {
  // Captions use the bare number: "Figure 4.1" or "Table A.1".
  const captionKey = chapter.key.startsWith("Appendix ")
    ? chapter.key.slice("Appendix ".length)
    : chapter.key;
  const numbered = numberCaptions(
    renderMarkdown(
      replaceTableCaptions(replaceImages(chapter.markdown)),
    ),
    captionKey,
  );
  return {
    html:
      `<section class="chapter" data-chapter="${captionKey}">\n${numbered.html}\n</section>`,
    entries: numbered.entries,
  };
};

const coverHtml = `<section class="cover">\n${
  renderMarkdown(replaceTableCaptions(coverMarkdown))
}\n</section>`;

const chapterBodies = chapters.map((chapter) => {
  const rendered = chapterHtml(chapter);
  return { chapter, html: rendered.html, entries: rendered.entries };
});

const tocHtml = (
  pages: Map<string, number>,
  front: Array<{ label: string; page: string }>,
): string => {
  const frontEntries = front
    .map((entry) =>
      `    <li><span class="toc-entry">${
        escapeHtml(entry.label)
      }</span><span class="toc-dots"></span><span class="toc-page">${entry.page}</span></li>`
    )
    .join("\n");
  const entries = chapters
    .map((chapter) => {
      const page = pages.get(chapter.key) ?? 0;
      return `    <li><span class="toc-entry">${
        escapeHtml(chapter.heading)
      }</span><span class="toc-dots"></span><span class="toc-page">${page}</span></li>`;
    })
    .join("\n");
  const separator = front.length > 0
    ? '    <li class="toc-separator"></li>\n'
    : "";
  return `<section class="toc">\n  <h2 class="toc-title">Contents</h2>\n  <ul class="toc-list">\n${frontEntries}\n${separator}${entries}\n  </ul>\n</section>`;
};

// A remote or unconverted image would silently print as a broken icon.
for (const { html } of chapterBodies) {
  if (/<img[^>]+src="(?!data:)/.test(html)) {
    throw new Error(
      "An image was not inlined; put each image on its own Markdown line.",
    );
  }
}

let browser: Browser;
try {
  browser = await chromium.launch({ headless: true });
} catch (error) {
  console.error(
    "\nChromium could not start. Install the browser once with:\n" +
      "  cd frontend && deno task test:e2e:install\n",
  );
  throw error;
}

const render = async (html: string, cutAtId?: string): Promise<Rendered> => {
  const page = await browser.newPage();
  try {
    await page.setContent(htmlDocument(html), { waitUntil: "load" });
    await page.emulateMedia({ media: "print" });
    // Runs in the page: wait for the embedded fonts and every image, otherwise
    // Chromium can print a page before its data-URI figures are decoded.
    await page.evaluate(async () => {
      type ReportImage = {
        complete: boolean;
        addEventListener: (
          type: string,
          listener: () => void,
          options?: { once?: boolean },
        ) => void;
      };
      // No DOM lib is loaded in this project, so describe what is used.
      const page = (globalThis as unknown as {
        document: {
          fonts: { ready: Promise<unknown> };
          images: ArrayLike<ReportImage>;
        };
      }).document;

      await page.fonts.ready;
      await Promise.all(
        Array.from(page.images).map((image) =>
          image.complete ? Promise.resolve() : new Promise<void>((resolve) => {
            image.addEventListener("load", () => resolve(), { once: true });
            image.addEventListener("error", () => resolve(), { once: true });
          })
        ),
      );
    });
    if (cutAtId) {
      // Hide everything that follows the caption. The content before it keeps
      // its layout, so the page count tells us exactly which page the figure
      // or table caption is printed on.
      await page.evaluate((id: string) => {
        type DomNode = {
          tagName: string;
          style: { display: string };
          nextElementSibling: DomNode | null;
          parentElement: DomNode | null;
        };
        const doc = (globalThis as unknown as {
          document: { getElementById(value: string): DomNode | null };
        }).document;
        let node = doc.getElementById(id);
        while (node && node.tagName !== "BODY") {
          let sibling = node.nextElementSibling;
          while (sibling) {
            sibling.style.display = "none";
            sibling = sibling.nextElementSibling;
          }
          node = node.parentElement;
        }
      }, cutAtId);
    }
    const pdf = await page.pdf({
      preferCSSPageSize: true,
      printBackground: true,
    });
    const loaded = await PDFDocument.load(pdf);
    return { html, pdf, pages: loaded.getPageCount() };
  } finally {
    await page.close();
  }
};

const renderedCover = await render(coverHtml);
if (renderedCover.pages !== 1) {
  throw new Error(
    `The cover must be one page, but it rendered ${renderedCover.pages}. ` +
      "Shorten the cover block in docs/REPORT.md.",
  );
}

const renderedChapters: Rendered[] = [];
for (const { chapter, html } of chapterBodies) {
  console.log(`Rendering ${chapter.heading} …`);
  renderedChapters.push(await render(html));
}

// Body page numbers start at 1 on the first chapter page.
const chapterPages = new Map<string, number>();
let nextPage = 1;
chapters.forEach((chapter, index) => {
  chapterPages.set(chapter.key, nextPage);
  nextPage += renderedChapters[index].pages;
});

const roman = (value: number): string => {
  const table: Array<[number, string]> = [
    [10, "x"],
    [9, "ix"],
    [5, "v"],
    [4, "iv"],
    [1, "i"],
  ];
  let remaining = value;
  let label = "";
  for (const [amount, digits] of table) {
    while (remaining >= amount) {
      label += digits;
      remaining -= amount;
    }
  }
  return label;
};

// Locate every figure and table caption by re-rendering its chapter with the
// following content hidden: the page count of that cut document is the page
// the caption is printed on.
const entryPages = new Map<string, number>();
for (const { chapter, html, entries } of chapterBodies) {
  if (entries.length === 0) continue;
  const start = chapterPages.get(chapter.key) ?? 1;
  for (const entry of entries) {
    const cut = await render(html, entry.id);
    entryPages.set(entry.id, start + cut.pages - 1);
  }
}

const allEntries = chapterBodies.flatMap(({ entries }) =>
  entries.map((entry) => ({ ...entry, page: entryPages.get(entry.id) ?? 0 }))
);

const lofHtml = (title: string, kind: "figure" | "table"): string => {
  const items = allEntries
    .filter((entry) => entry.kind === kind)
    .map((entry) =>
      `    <li><span class="lof-label">${entry.label}</span><span class="lof-caption">${entry.caption}</span><span class="lof-page">${entry.page}</span></li>`
    )
    .join("\n");
  return `<section class="toc">\n  <h2 class="toc-title">${title}</h2>\n  <ul class="lof-list">\n${items}\n  </ul>\n</section>`;
};

const renderedLof = await render(lofHtml("List of Figures", "figure"));
const renderedLot = await render(lofHtml("List of Tables", "table"));

// The contents page also lists the two front-matter lists, whose roman page
// numbers depend on the contents page count; re-render if that count changes.
let tocPages = 1;
let renderedToc = await render(tocHtml(chapterPages, []));
tocPages = renderedToc.pages;
for (let attempt = 0; attempt < 3; attempt += 1) {
  const lofStart = 1 + tocPages;
  const lotStart = lofStart + renderedLof.pages;
  const candidate = await render(
    tocHtml(chapterPages, [
      { label: "List of Figures", page: roman(lofStart) },
      { label: "List of Tables", page: roman(lotStart) },
    ]),
  );
  if (candidate.pages === tocPages) {
    renderedToc = candidate;
    break;
  }
  tocPages = candidate.pages;
}

if (writeHtml) {
  const debugPath = join(here, "report.html");
  const debug = htmlDocument(
    [
      renderedCover.html,
      renderedToc.html,
      renderedLof.html,
      renderedLot.html,
      ...renderedChapters.map((c) => c.html),
    ]
      .join("\n"),
  );
  await Deno.writeTextFile(debugPath, debug);
  console.log(`wrote ${relative(root, debugPath)}`);
}

// Merge cover + contents + chapters, then number the pages. While merging,
// remember which pages belong to which chapter for the running headers.
const pdf = await PDFDocument.create();
const chapterRanges: Array<{ heading: string; start: number; count: number }> =
  [];
let mergedPages = 0;
const frontParts = [renderedCover, renderedToc, renderedLof, renderedLot];
for (const part of frontParts) {
  const source = await PDFDocument.load(part.pdf);
  const copied = await pdf.copyPages(source, source.getPageIndices());
  copied.forEach((page) => pdf.addPage(page));
  mergedPages += copied.length;
}
const frontPages = tocPages + renderedLof.pages + renderedLot.pages;
chapterBodies.forEach(({ chapter }, index) => {
  chapterRanges.push({
    heading: chapter.heading,
    start: mergedPages,
    count: renderedChapters[index].pages,
  });
  mergedPages += renderedChapters[index].pages;
});
for (const part of renderedChapters) {
  const source = await PDFDocument.load(part.pdf);
  const copied = await pdf.copyPages(source, source.getPageIndices());
  copied.forEach((page) => pdf.addPage(page));
}

const font = await pdf.embedFont(StandardFonts.TimesRoman);
const headerFont = await pdf.embedFont(StandardFonts.TimesRomanItalic);
const pages = pdf.getPages();
const total = pages.length;
const bodyTotal = total - 1 - frontPages;
const pointsPerMm = 72 / 25.4;

pages.forEach((page, index) => {
  if (index === 0) return;

  const width = page.getWidth();
  const left = 22 * pointsPerMm;
  const right = width - 22 * pointsPerMm;
  const lineY = 15 * pointsPerMm;
  const textY = 11.6 * pointsPerMm;
  const grey = rgb(0.2, 0.2, 0.2);
  const rule = rgb(0.45, 0.45, 0.45);

  page.drawLine({
    start: { x: left, y: lineY },
    end: { x: right, y: lineY },
    thickness: 0.35,
    color: rule,
  });

  const footer = "TechMart Retail Information System — Course Project Report";
  page.drawText(footer, {
    x: left,
    y: textY,
    size: 9,
    font,
    color: grey,
  });

  const label = index <= frontPages
    ? roman(index)
    : `${index - frontPages} / ${bodyTotal}`;
  page.drawText(label, {
    x: right - font.widthOfTextAtSize(label, 9),
    y: textY,
    size: 9,
    font,
    color: grey,
  });

  // Running header: the chapter title on continuation pages only, so the
  // first page of every chapter starts with its own heading.
  const range = chapterRanges.find(
    (entry) => index >= entry.start && index < entry.start + entry.count,
  );
  if (range && index > range.start) {
    const header = range.heading;
    const size = 8.5;
    const headerY = page.getHeight() - 12 * pointsPerMm;
    page.drawText(header, {
      x: right - headerFont.widthOfTextAtSize(header, size),
      y: headerY,
      size,
      font: headerFont,
      color: rgb(0.25, 0.25, 0.25),
    });
    page.drawLine({
      start: { x: left, y: headerY - 2 * pointsPerMm },
      end: { x: right, y: headerY - 2 * pointsPerMm },
      thickness: 0.3,
      color: rule,
    });
  }
});

await browser.close();

pdf.setTitle("TechMart Retail Information System — Course Project Report");
pdf.setAuthor("Kaan Faruk Kınalı");
pdf.setSubject(
  "Database Management course project: design, implementation and verification",
);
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
  `wrote ${relative(root, outputPath)} — ${total} pages ` +
    `(${tocPages} contents), ${sizeMb} MB`,
);

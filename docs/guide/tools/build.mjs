// The guide as one HTML page and as one PDF, built from the Markdown in
// docs/guide/ into target/guide/, which git ignores.
//
//   cargo xtask guide build
//
// The HTML holds everything (pictures, clips, fonts), so it works offline and
// can be handed on as one file. It follows the system's light or dark theme,
// with the colours of Branding/palette.json. The PDF is the same page printed
// by the browser, light, with each clip as a still and its steps in words.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

import { marked } from "marked";
import { chromium } from "playwright-core";

import { ROOT } from "./lib/screens.mjs";

const GUIDE = path.join(ROOT, "docs/guide");
const TOOLS = path.join(GUIDE, "tools");
const OUT = path.join(ROOT, "target/guide");
const REPOSITORY = "https://github.com/engrmnaveed/GameStudio16x/blob/main/";

/** The pages, in the order they are read. A page that is not named here stops the build. */
const PAGES = [
  "README.md",
  "quick-start.md",
  "see-the-game-run.md",
  "what-is-wrong.md",
  "does-it-still-work.md",
  "why-did-the-game-do-that.md",
  "work-with-your-agent.md",
  "review-what-changed.md",
  "the-engine.md",
  "how-it-works.md",
  "questions.md",
];

const idOf = (page) => (page === "README.md" ? "guide" : page.replace(/\.md$/, ""));

/** The anchor GitHub gives a heading. */
const slug = (text) =>
  text
    .replace(/<[^>]*>/g, "")
    .replace(/&#39;|&quot;|&amp;|&lt;|&gt;/g, "")
    .toLowerCase()
    .replace(/[^\p{L}\p{N} _-]/gu, "")
    .trim()
    .replaceAll(" ", "-");

const escape = (text) => text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

const TYPES = { ".png": "image/png", ".gif": "image/gif", ".svg": "image/svg+xml", ".woff2": "font/woff2" };

function dataUri(file) {
  const type = TYPES[path.extname(file)];
  if (!type) throw new Error(`no type for ${file}`);
  return `data:${type};base64,${fs.readFileSync(file).toString("base64")}`;
}

/** The numbered steps of a clip's caption file. */
function stepsOf(name) {
  const text = fs.readFileSync(path.join(GUIDE, `clips/${name}.txt`), "utf8");
  return text
    .split(/\r?\n/)
    .filter((line) => /^\d+\. /.test(line))
    .map((line) => line.replace(/^\d+\. /, ""));
}

/** One page of Markdown as a section of the HTML. */
function section(page) {
  let text = fs.readFileSync(path.join(GUIDE, page), "utf8").replaceAll("\r\n", "\n");
  // The links to the next page at the foot are for reading on GitHub.
  text = text.replace(/\n---\n+(Next:|\[Guide\])[\s\S]*$/, "\n");

  // A clip's words are shown under the clip instead of linking to the file.
  const words = /\s*\[What happens, in words\]\(clips\/([a-z-]+)\.txt\)\./;
  for (let found = words.exec(text); found; found = words.exec(text)) {
    const [link, name] = found;
    text = text.slice(0, found.index) + text.slice(found.index + link.length);
    const after = text.indexOf("\n\n", found.index);
    const at = after < 0 ? text.length : after;
    const list = `<ol>${stepsOf(name).map((step) => `<li>${escape(step)}</li>`).join("")}</ol>`;
    const block =
      `\n\n<details class="on-screen"><summary>What happens, in words</summary>${list}</details>` +
      `<div class="on-paper steps"><p>What happens in the clip:</p>${list}</div>`;
    text = text.slice(0, at) + block + text.slice(at);
  }

  let html = marked.parse(text, { gfm: true });
  const id = idOf(page);

  // Anchors as GitHub makes them, with the page's name before them.
  html = html.replace(/<h([1-6])>([\s\S]*?)<\/h\1>/g, (_, level, inner) => {
    const anchor = level === "1" ? id : `${id}--${slug(inner)}`;
    // A page's title is one level below the guide's own.
    const down = Math.min(Number(level) + 1, 6);
    return `<h${down} id="${anchor}">${inner}</h${down}>`;
  });

  // Links: to another page, to an anchor of this one, or out to the repository.
  html = html.replace(/\bhref="([^"]*)"/g, (all, target) => {
    if (/^[a-z]+:/i.test(target)) return all;
    const [file, anchor] = target.split("#");
    if (file === "") return `href="#${id}--${anchor}"`;
    if (PAGES.includes(file)) return `href="#${anchor ? `${idOf(file)}--${anchor}` : idOf(file)}"`;
    const inRepository = path.posix.normalize(path.posix.join("docs/guide", file));
    return `href="${REPOSITORY}${inRepository}${anchor ? `#${anchor}` : ""}"`;
  });

  // A clip plays on screen, stands still for a reader who asked for less motion, and is a still on paper.
  html = html.replace(/<img src="clips\/([a-z-]+)\.gif" alt="([^"]*)"\s*\/?>/g, (_, name, alt) => {
    const still = `clips/${name}.png`;
    return (
      `<picture class="on-screen"><source media="(prefers-reduced-motion: reduce)" srcset="${still}">` +
      `<img src="clips/${name}.gif" alt="${alt}"></picture><img class="on-paper" src="${still}" alt="${alt}">`
    );
  });

  // Every picture inside the file.
  html = html.replace(/\b(src|srcset)="([^"]*)"/g, (all, attribute, target) => {
    if (target.startsWith("data:")) return all;
    return `${attribute}="${dataUri(path.join(GUIDE, target))}"`;
  });

  // A picture and the line of italic under it are one figure.
  html = html.replace(
    /(<p>(?:<picture[\s\S]*?<\/picture>|<img[^>]*>)(?:<img[^>]*>)?<\/p>|<picture>[\s\S]*?<\/picture>)\s*<p><em>([\s\S]*?)<\/em><\/p>/g,
    (_, picture, caption) => `<figure>${picture.replace(/^<p>|<\/p>$/g, "")}<figcaption>${caption}</figcaption></figure>`,
  );

  return `<section class="page" id="page-${id}">\n${html}</section>`;
}

function colours(theme) {
  return Object.entries(theme)
    .map(([name, value]) => `--${name.replaceAll("_", "-")}: ${value};`)
    .join(" ");
}

function style() {
  const palette = JSON.parse(fs.readFileSync(path.join(ROOT, "Branding/palette.json"), "utf8"));
  const font = (file) => dataUri(path.join(TOOLS, "node_modules", file));
  const face = (family, weight, file) =>
    `@font-face { font-family: "${family}"; font-weight: ${weight}; font-display: swap; src: url("${font(file)}") format("woff2"); }`;
  return `
${face("Inter", "100 900", "@fontsource-variable/inter/files/inter-latin-wght-normal.woff2")}
${face("IBM Plex Mono", "400", "@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-400-normal.woff2")}
${face("IBM Plex Mono", "500", "@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-500-normal.woff2")}
:root { color-scheme: light; ${colours(palette.light)} }
@media screen and (prefers-color-scheme: dark) { :root { color-scheme: dark; ${colours(palette.dark)} } }
* { box-sizing: border-box; }
body { margin: 0; background: var(--ground); color: var(--text); font: 15px/1.65 "Inter", system-ui, sans-serif; }
code, pre { font-family: "IBM Plex Mono", ui-monospace, monospace; font-size: 0.9em; }
code { background: var(--surface); border: 1px solid var(--line); border-radius: 4px; padding: 0 0.3em; overflow-wrap: anywhere; }
pre { background: var(--surface); border: 1px solid var(--line); border-radius: 8px; padding: 12px 16px; overflow-x: auto; }
pre code { background: none; border: 0; padding: 0; }
a { color: var(--accent); }
h1, h2, h3, h4 { line-height: 1.25; margin: 1.6em 0 0.5em; }
img { display: block; max-width: 100%; height: auto; border-radius: 8px; border: 1px solid var(--line); }
figure { margin: 1.4em 0; }
figcaption { color: var(--text-muted); font-size: 13px; font-style: italic; margin-top: 8px; }
table { border-collapse: collapse; width: 100%; margin: 1em 0; }
th, td { border: 1px solid var(--line); padding: 6px 10px; text-align: left; vertical-align: top; overflow-wrap: anywhere; }
th { background: var(--surface); }
blockquote { margin: 1em 0; padding: 4px 16px; background: var(--surface); border-left: 3px solid var(--line-strong); border-radius: 6px; }
details { color: var(--text-muted); font-size: 13px; margin: -0.6em 0 1.4em; }
summary { cursor: pointer; }
.on-paper { display: none; }
.layout { display: grid; grid-template-columns: 240px minmax(0, 1fr); gap: 40px; max-width: 1180px; margin: 0 auto; padding: 32px 24px 80px; }
nav.side { position: sticky; top: 24px; align-self: start; font-size: 14px; }
nav.side ol { list-style: none; padding: 0; margin: 16px 0 0; }
nav.side li { margin: 4px 0; }
nav.side img { border: 0; }
main { min-width: 0; max-width: 860px; }
.page + .page { border-top: 1px solid var(--line); margin-top: 48px; padding-top: 8px; }
.cover { display: none; }
@media screen and (max-width: 820px) {
  .layout { grid-template-columns: minmax(0, 1fr); gap: 0; padding: 16px; }
  nav.side { position: static; }
}
@media print {
  body { font-size: 10.5pt; line-height: 1.55; background: #fff; }
  .layout { display: block; padding: 0; max-width: none; }
  nav.side, .on-screen { display: none !important; }
  .on-paper { display: block; }
  main { max-width: none; }
  .cover { display: block; break-after: page; }
  .cover img { border: 0; width: 130mm; margin: 22mm 0 10mm; }
  .cover ol { columns: 2; font-size: 12pt; line-height: 2; }
  .page { break-before: page; }
  #page-guide { break-before: auto; }
  .page + .page { border-top: 0; margin: 0; padding: 0; }
  p, ul, ol, blockquote { max-width: 200mm; }
  h2, h3, h4 { break-after: avoid; }
  figure, pre, table, tr, blockquote, .steps { break-inside: avoid; }
  figure { margin: 0.8em 0; }
  figure img { max-width: 100%; max-height: 102mm; width: auto; }
  .steps { break-before: avoid; color: var(--text-muted); font-size: 9.5pt; margin: -0.4em 0 1.2em; }
  .steps p { margin: 0; }
  a { text-decoration: none; }
}
`;
}

function commit() {
  const found = spawnSync("git", ["rev-parse", "--short", "HEAD"], { cwd: ROOT, encoding: "utf8" });
  return found.status === 0 ? found.stdout.trim() : "unknown";
}

function html() {
  const inGuide = fs.readdirSync(GUIDE).filter((name) => name.endsWith(".md"));
  const unlisted = inGuide.filter((name) => !PAGES.includes(name));
  if (unlisted.length > 0) throw new Error(`Add these pages to PAGES in build.mjs: ${unlisted.join(", ")}`);

  const sections = PAGES.map(section);
  const titles = PAGES.map((page) => {
    const title = /^# (.+)$/m.exec(fs.readFileSync(path.join(GUIDE, page), "utf8"));
    return [idOf(page), page === "README.md" ? "Start here" : (title?.[1] ?? page)];
  });
  const contents = titles.map(([id, title]) => `<li><a href="#${id}">${escape(title)}</a></li>`).join("");
  const lockup = dataUri(path.join(ROOT, "Branding/Lockup.svg"));
  const page = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark">
<title>GameStudio16x user guide</title>
<style>${style()}</style>
</head>
<body>
<div class="cover">
<img src="${lockup}" alt="GameStudio16x by 16X Brains">
<h1>User guide</h1>
<p>Version 0.1, being accepted. Built from commit <code>${commit()}</code>.</p>
<ol>${contents}</ol>
</div>
<div class="layout">
<nav class="side" aria-label="Pages"><img src="${lockup}" alt="GameStudio16x by 16X Brains"><ol>${contents}</ol></nav>
<main>
${sections.join("\n")}
</main>
</div>
</body>
</html>
`;

  // Every link inside the page must lead to something on it.
  const ids = new Set([...page.matchAll(/\bid="([^"]+)"/g)].map((match) => match[1]));
  const lost = [...page.matchAll(/\bhref="#([^"]+)"/g)].map((match) => match[1]).filter((anchor) => !ids.has(anchor));
  if (lost.length > 0) throw new Error(`Links lead to anchors the guide does not have: ${[...new Set(lost)].join(", ")}`);
  return page;
}

async function main() {
  const page = html();
  fs.mkdirSync(OUT, { recursive: true });
  const file = path.join(OUT, "index.html");
  fs.writeFileSync(file, page);

  const pdf = path.join(OUT, "GameStudio16x-guide.pdf");
  let browser;
  try {
    browser = await chromium.launch();
  } catch (error) {
    if (String(error).includes("Executable doesn't exist")) {
      throw new Error("The browser is missing: run `npx playwright-core install chromium-headless-shell` in docs/guide/tools.");
    }
    throw error;
  }
  try {
    const tab = await browser.newPage({ colorScheme: "light" });
    // The page is on its own: nothing may be fetched while it is printed.
    await tab.route(/^https?:/, (route) => route.abort());
    await tab.goto(pathToFileURL(file).href);
    await tab.emulateMedia({ media: "print", colorScheme: "light" });
    await tab.evaluate(() => document.fonts.ready.then(() => true));
    await tab.pdf({
      path: pdf,
      format: "A4",
      landscape: true,
      printBackground: true,
      outline: true,
      tagged: true,
      displayHeaderFooter: true,
      headerTemplate: "<span></span>",
      footerTemplate:
        '<div style="font:8px Helvetica,Arial,sans-serif;width:100%;padding:0 15mm;display:flex;justify-content:space-between;color:#4A5A70">' +
        "<span>GameStudio16x user guide · 16X Brains</span>" +
        '<span><span class="pageNumber"></span> / <span class="totalPages"></span></span></div>',
      margin: { top: "12mm", bottom: "15mm", left: "15mm", right: "15mm" },
    });
  } finally {
    await browser.close();
  }
  for (const made of [file, pdf]) {
    console.log(`guide: ${path.relative(ROOT, made)} ${fs.statSync(made).size} bytes`);
  }
}

main().catch((error) => {
  console.error(`guide: ${error.message}`);
  process.exit(1);
});

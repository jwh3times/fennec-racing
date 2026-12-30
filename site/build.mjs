import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { withVerifiedKit } from "../scripts/brand.mjs";
import kit from "../assets/brand/kit.json" with { type: "json" };

const assets = [
  "identity/master-dark.svg", "icons/master/favicon.ico", "tokens.css",
  "media/chase.png", "media/relative.png", "media/distribution.svg",
  ...Object.keys(kit.files).filter(name => name.startsWith("fonts/")),
];

const pages = {
  "index.html": "Fennec Racing — Insights and Overlays for iRacing",
  "insights.html": "Demo lap — Fennec Insights",
  "download.html": "Windows downloads — Fennec Overlays",
  "support.html": "Support and FAQ — Fennec Racing",
  "migration.html": "Migration guide — Fennec Racing",
  "404.html": "Page not found — Fennec Racing",
};

function renderPages() {
  const layout = readFileSync(path.join(import.meta.dirname, "layout.html"), "utf8");
  const rendered = new Map();
  for (const [name, title] of Object.entries(pages)) {
    const main = readFileSync(path.join(import.meta.dirname, name), "utf8").trim();
    rendered.set(name, layout.replace("{{title}}", title).replace("{{main}}", () => main));
  }
  return rendered;
}

// PRs can check the preview's local references without distributing the archive.
// Media is pinned by the archive digest only, outside the hashed brand bundle.
function checkSite() {
  for (const name of assets) {
    if (!name.startsWith("media/") && !Object.hasOwn(kit.files, name)) {
      throw new Error(`Missing brand asset: ${name}`);
    }
  }
  const files = renderPages();
  readFileSync(path.join(import.meta.dirname, "_headers"));
  files.set("site.css", readFileSync(path.join(import.meta.dirname, "site.css"), "utf8"));
  for (const [name, content] of files) {
    for (const [, link] of content.matchAll(/(?:href=|src=|url\()["']?([^"'\s)]+)/g)) {
      const url = new URL(link, "https://preview.invalid/" + name);
      if (url.origin !== "https://preview.invalid") continue;
      const fragment = url.hash.slice(1);
      const target = url.pathname.slice(1) || "index.html";
      if (assets.includes(target)) continue;
      const page = files.get(target) ?? files.get(target + ".html");
      if (!page || (fragment && !page.includes(`id="${fragment}"`))) {
        throw new Error(`${name}: broken reference ${link}`);
      }
    }
  }
}

function buildSite(output) {
  const archive = process.env.FENNEC_BRAND_KIT;
  if (!archive) throw new Error("Set FENNEC_BRAND_KIT to the approved ZIP");
  withVerifiedKit(archive, directory => {
    // A fresh root prevents leftover files from becoming public.
    mkdirSync(output);
    for (const name of assets) {
      const target = path.join(output, name);
      mkdirSync(path.dirname(target), { recursive: true });
      copyFileSync(path.join(directory, name), target);
    }
    for (const name of ["site.css", "_headers"]) {
      copyFileSync(path.join(import.meta.dirname, name), path.join(output, name));
    }
    for (const [name, html] of renderPages()) {
      writeFileSync(path.join(output, name), html);
    }
  });
}

if (process.argv[2] === "--check") checkSite();
else buildSite(path.join(import.meta.dirname, "public"));

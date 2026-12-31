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
  "overlays.html": "Relative on track — Fennec Overlays",
  "download.html": "Windows downloads — Fennec Overlays",
  "support.html": "Support and FAQ — Fennec Racing",
  "migration.html": "Migration guide — Fennec Racing",
  "404.html": "Page not found — Fennec Racing",
};

function buttons(installer, portable) {
  return `<div class="actions">
    <a class="button lime" href="${installer}">Windows installer ↓</a>
    <a class="button" href="${portable}">Portable ZIP ↓</a>
  </div>`;
}

export async function renderPages(reference, directory) {
  const layout = readFileSync(path.join(import.meta.dirname, "layout.html"), "utf8");
  const rendered = new Map();
  let downloads = "<p>This preview has no verified installer or portable ZIP yet.</p>";
  let actions = "";
  if (reference) {
    const { selectedDownloads } = await import("../scripts/rehearsal.mjs");
    const { links, sums, version, description, signature, key } = selectedDownloads(reference, directory);
    rendered.set("release-key.txt", key);
    rendered.set("release.json", description);
    rendered.set("release.json.sig", signature);
    rendered.set("SHA256SUMS.txt", sums);
    rendered.set("_redirects", `/download/installer ${links.installer} 302
/download/portable ${links.portable} 302
`);
    downloads = `<h2>Version ${version}</h2>
      ${buttons(links.installer, links.portable)}
      <div class="proof">
        <a href="/SHA256SUMS.txt" download>SHA256SUMS.txt</a>
        <a href="/release.json" download>release.json</a>
        <a href="/release.json.sig" download>release.json.sig</a>
        <a href="/release-key.txt" download>release-key.txt</a>
      </div>`;
    actions = `<p>Version ${version} · Windows x64</p>
      ${buttons("/download/installer", "/download/portable")}`;
  }
  for (const [name, title] of Object.entries(pages)) {
    const main = readFileSync(path.join(import.meta.dirname, name), "utf8").trim()
      .replace("{{downloads}}", downloads).replace("{{actions}}", actions);
    rendered.set(name, layout.replace("{{title}}", title).replace("{{main}}", () => main));
  }
  return rendered;
}

// PRs can check the preview's local references without distributing the archive.
// Media is pinned by the archive digest only, outside the hashed brand bundle.
function checkSite(files) {
  for (const name of assets) {
    if (!name.startsWith("media/") && !Object.hasOwn(kit.files, name)) {
      throw new Error(`Missing brand asset: ${name}`);
    }
  }
  readFileSync(path.join(import.meta.dirname, "_headers"));
  const css = readFileSync(path.join(import.meta.dirname, "site.css"), "utf8");
  for (const [name, content] of [...files, ["site.css", css]]) {
    if (!name.endsWith(".html") && name !== "site.css") continue;
    for (const [, link] of content.matchAll(/(?:href=|src=|url\()["']?([^"'\s)]+)/g)) {
      const url = new URL(link, "https://preview.invalid/" + name);
      if (url.origin !== "https://preview.invalid") continue;
      const fragment = url.hash.slice(1);
      const target = url.pathname.slice(1) || "index.html";
      if (assets.includes(target) || target === "site.css" || files.get("_redirects")?.includes("/" + target + " ")) continue;
      const page = files.get(target) ?? files.get(target + ".html");
      if (!page || (fragment && !page.includes(`id="${fragment}"`))) {
        throw new Error(`${name}: broken reference ${link}`);
      }
    }
  }
}

function buildSite(output, files) {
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
    for (const [name, html] of files) {
      writeFileSync(path.join(output, name), html);
    }
  });
}

if (import.meta.main) {
  const files = await renderPages(process.env.FENNEC_RELEASE_KEY);
  checkSite(files);
  if (process.argv[2] !== "--check") buildSite(path.join(import.meta.dirname, "public"), files);
}

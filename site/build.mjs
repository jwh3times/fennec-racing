import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { withVerifiedKit } from "../scripts/brand.mjs";
import kit from "../assets/brand/kit.json" with { type: "json" };

const assets = [
  "identity/master-dark.svg", "icons/master/favicon.ico", "tokens.css",
  "media/chase.png", "media/relative.png", "media/distribution.svg",
  "campaign/github-preview.png", "campaign/social.png",
  ...Object.keys(kit.files).filter(name => name.startsWith("fonts/")),
];

const origin = "https://fennecracing.com";
const descriptions = {
  "index.html": "Compare your weekly lap times with the iRacing field before you race. See live gaps to nearby drivers on track.",
  "insights.html": "Try a sample lap and see how many drivers you beat with Fennec Insights.",
  "overlays.html": "See live gaps to nearby drivers in iRacing with Fennec Overlays for Windows.",
  "download.html": "Find Windows installation instructions and verify your Fennec Overlays download.",
  "support.html": "Get help with Fennec Racing setup, accounts, privacy and security.",
  "migration.html": "Keep your layouts and account access when moving to Fennec Racing.",
  "404.html": "Find help and updated links for Fennec Racing.",
};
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

export async function renderPages(reference, directory, { candidate = false } = {}) {
  if (candidate && !reference) throw new Error("A site candidate requires an independent release key");
  const layout = readFileSync(path.join(import.meta.dirname, "layout.html"), "utf8");
  const rendered = new Map();
  const headers = readFileSync(path.join(import.meta.dirname, "_headers"), "utf8");
  rendered.set("_headers", candidate ? headers : headers.trimEnd() + "\n  X-Robots-Tag: noindex\n");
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
  const locations = [];
  for (const [name, title] of Object.entries(pages)) {
    const main = readFileSync(path.join(import.meta.dirname, name), "utf8").trim()
      .replace("{{downloads}}", downloads).replace("{{actions}}", actions);
    let discovery = "";
    if (name !== "404.html") {
      const url = origin + "/" + (name === "index.html" ? "" : name.slice(0, -5));
      locations.push(`  <url><loc>${url}</loc></url>`);
      const overlays = name === "overlays.html" || name === "download.html";
      const image = overlays ? "social" : "github-preview";
      const alt = overlays ? "Fennec Overlays showing nearby drivers and gaps on track" : "Fennec Racing tools for iRacing, Insights and Overlays";
      discovery = `<link rel="canonical" href="${url}">
  <meta property="og:type" content="website">
  <meta property="og:title" content="${title}">
  <meta property="og:description" content="${descriptions[name]}">
  <meta property="og:url" content="${url}">
  <meta property="og:image" content="${origin}/campaign/${image}.png">
  <meta property="og:image:alt" content="${alt}">
  <meta name="twitter:card" content="summary_large_image">`;
    }
    const robots = candidate && name !== "404.html" ? "" : '<meta name="robots" content="noindex">';
    rendered.set(name, layout.replace("{{robots}}", robots)
      .replace("{{title}}", title).replace("{{description}}", descriptions[name])
      .replace("{{discovery}}", discovery).replace("{{main}}", () => main));
  }
  rendered.set("sitemap.xml", `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${locations.join("\n")}
</urlset>
`);
  // Let crawlers see the preview's noindex header. Never announce a preview hostname.
  rendered.set("robots.txt", `User-agent: *\nAllow: /\nSitemap: ${origin}/sitemap.xml\n`);
  return rendered;
}

// PRs can check the preview's local references without distributing the archive.
// Media is pinned by the archive digest only, outside the hashed brand bundle.
function checkSite(files) {
  for (const name of assets) {
    if (!/^(media|campaign)\//.test(name) && !Object.hasOwn(kit.files, name)) {
      throw new Error(`Missing brand asset: ${name}`);
    }
  }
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
    copyFileSync(path.join(import.meta.dirname, "site.css"), path.join(output, "site.css"));
    for (const [name, html] of files) {
      writeFileSync(path.join(output, name), html);
    }
  });
}

if (import.meta.main) {
  const args = process.argv.slice(2);
  if (args.some(arg => !["--check", "--candidate"].includes(arg))) throw new Error("Expected --check or --candidate");
  const candidate = args.includes("--candidate");
  const files = await renderPages(process.env.FENNEC_RELEASE_KEY, undefined, { candidate });
  checkSite(files);
  if (!args.includes("--check")) buildSite(path.join(import.meta.dirname, candidate ? "candidate" : "public"), files);
}

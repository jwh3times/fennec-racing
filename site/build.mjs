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
};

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
    const layout = readFileSync(path.join(import.meta.dirname, "layout.html"), "utf8");
    for (const [name, title] of Object.entries(pages)) {
      const main = readFileSync(path.join(import.meta.dirname, name), "utf8").trim();
      const html = layout.replace("{{title}}", title).replace("{{main}}", () => main);
      writeFileSync(path.join(output, name), html);
    }
  });
}

buildSite(path.join(import.meta.dirname, "public"));

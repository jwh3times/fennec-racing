import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

function ci(command, input) {
  return spawnSync(process.execPath, ["scripts/ci.mjs", command], { input, encoding: "utf8" });
}

test("routing selects affected jobs from NUL-delimited Git paths", () => {
  const both = ["overlays", "insights"];
  for (const [paths, expected] of [
    [["products/overlays/Cargo.lock"], ["overlays"]],
    [["products/insights/web/package-lock.json"], ["insights"]],
    [["products/insights/Directory.Packages.props"], ["insights"]],
    [["products/insights/docs/design/driver-acceptance-and-rollout.md"], ["insights"]],
    [["products/overlays/old.rs", "products/insights/new.cs"], both],
    [["products/overlays/src/a\nfile.rs"], ["overlays"]],
    [["scripts/product.mjs"], both],
    [[".github/workflows/ci.yml"], both],
    [["unexpected/file"], both],
    [[], both],
    [["assets/brand/kit.json"], [...both, "site"]],
    [["site/site.css", "products/insights/src/api.cs"], ["insights", "site"]],
    [["scripts/brand.mjs", "products/overlays/Cargo.toml"], [...both, "site"]],
    [["site/index.html"], ["site"]],
    [["docs/adr/new.md", "products/insights/README.md"], []],
    [[".agents/skills/example/run.mjs", "skills-lock.json", "AGENTS.md"], []],
  ]) {
    const result = ci("plan", paths.map(name => name + "\0").join(""));
    assert.equal(result.status, 0, result.stderr);
    const flags = Object.fromEntries(result.stdout.trim().split(/\r?\n/).map(line => line.split("=")));
    assert.deepEqual(flags, {
      overlays: String(expected.includes("overlays")),
      insights: String(expected.includes("insights")),
      site: String(expected.includes("site")),
    }, paths.join(", "));
  }
});

test("site routing includes the signed download inputs and skips unrelated product edits", () => {
  for (const file of ["scripts/rehearsal.mjs", "products/overlays/packaging/packages.mjs",
    "site/wrangler.jsonc", "site/_headers", "assets/brand/kit.json", "scripts/brand.mjs"]) {
    const result = ci("plan", file + "\0");
    assert.match(result.stdout, /^site=true$/m, file);
  }
  assert.match(ci("plan", "site/README.md\0products/overlays/Cargo.toml\0").stdout, /^site=false$/m);
});

test("brand routing honors declared outputs and rejects unknown consumers", t => {
  const cwd = mkdtempSync(path.join(tmpdir(), "ci-brand-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  for (const file of ["scripts/ci.mjs", "assets/brand/kit.json"]) cpSync(file, path.join(cwd, file));
  function plan(consumers) {
    writeFileSync(path.join(cwd, "assets/brand/kit.json"), JSON.stringify({ consumers }));
    return spawnSync(process.execPath, ["scripts/ci.mjs", "plan"], {
      cwd, encoding: "utf8", input: "assets/brand/kit.json\0",
    });
  }
  assert.match(plan(["insights", "site"]).stdout, /insights=true/);
  for (const invalid of [undefined, [], ["unknown"]]) assert.equal(plan(invalid).status, 1);
});

test("site discovery uses only public page URLs and keeps previews out of search", async () => {
  const { renderPages } = await import("../site/build.mjs");
  const files = await renderPages();
  const origin = "https://fennecracing.com";
  const paths = ["/", "/insights", "/overlays", "/download", "/support", "/migration"];
  assert.deepEqual(Array.from(files.get("sitemap.xml").matchAll(/<loc>(.*?)<\/loc>/g), m => m[1]),
    paths.map(route => origin + route));
  assert.match(files.get("robots.txt"), /^User-agent: \*\nAllow: \/\nSitemap: https:\/\/fennecracing\.com\/sitemap\.xml\n$/);
  for (const route of paths) {
    const html = files.get(route === "/" ? "index.html" : route.slice(1) + ".html");
    assert.ok(html.includes(`<link rel="canonical" href="${origin}${route}">`));
    assert.ok(html.includes(`<meta property="og:url" content="${origin}${route}">`));
    assert.ok(html.includes(`<meta property="og:image" content="${origin}/media/chase.png">`));
    assert.doesNotMatch(html, /\/campaign\/|undefined/);
    assert.match(html, /name="robots" content="noindex"/);
  }
  assert.doesNotMatch(files.get("404.html"), /canonical|og:url/);
  assert.match(files.get("404.html"), /noindex/);
});

test("site rehearsal refuses an unsigned preview when downloads are required", () => {
  const result = spawnSync(process.execPath, ["site/build.mjs", "--check", "--require-downloads"], {
    encoding: "utf8", env: { ...process.env, FENNEC_RELEASE_KEY: "" },
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /requires an independent release key/);
});

test("site check validates local links without the private kit or public output", t => {
  const cwd = mkdtempSync(path.join(tmpdir(), "ci-site-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  for (const file of ["site", "scripts/brand.mjs", "assets/brand/kit.json"]) {
    cpSync(file, path.join(cwd, file), { recursive: true, filter: src => path.basename(src) !== "public" });
  }
  const check = () => spawnSync(process.execPath, ["site/build.mjs", "--check"], {
    cwd, encoding: "utf8", env: { ...process.env, FENNEC_BRAND_KIT: "" },
  });
  const result = check();
  assert.equal(result.status, 0, result.stderr);
  assert.equal(existsSync(path.join(cwd, "site/public")), false);
  const page = path.join(cwd, "site/index.html");
  const original = readFileSync(page, "utf8");
  for (const link of ["/missing", "/download#missing", "/icons/missing.ico", "missing.html"]) {
    writeFileSync(page, original + `<a href="${link}">Example</a>`);
    const broken = check();
    assert.equal(broken.status, 1);
    assert.ok(broken.stderr.includes(link), broken.stderr);
  }
  writeFileSync(page, original);
  rmSync(path.join(cwd, "site/_headers"));
  assert.match(check().stderr, /_headers/);
});

test("workflow reports one read-only gate on every pull request", () => {
  const yaml = readFileSync(".github/workflows/ci.yml", "utf8");
  assert.match(yaml, /^on: pull_request$/m);
  assert.match(yaml, /^permissions:\n  contents: read\n\n/m);
  assert.doesNotMatch(yaml, /secrets\b|id-token:|: write|environment:|continue-on-error|pull_request_target/);
  const sections = yaml.split(/^  (\w+):\n/m);
  const jobs = Object.fromEntries(sections.flatMap((key, i) => i % 2 ? [[key, sections[i + 1]]] : []));
  assert.match(jobs.plan, /git diff --no-renames --name-only -z .*node scripts\/ci.mjs plan/);
  for (const check of ["vitest run --coverage", "prettier --check .", "line-rate", "branch-rate",
    "driver-privacy-contract.py collect", "npm run test:e2e"]) {
    assert.ok(jobs.insights.includes(check), check);
  }
  for (const job of ["overlays", "insights", "site"]) {
    assert.ok(jobs[job].includes(`if: needs.plan.outputs.${job} == 'true'`));
    assert.ok(jobs.plan.includes(`${job}: \${{ steps.scope.outputs.${job} }}`));
  }
  assert.match(jobs.gate, /needs: \[plan, overlays, insights, site\]\n    if: always\(\)/);
  assert.match(jobs.gate, /toJSON\(needs\)/);
  assert.match(jobs.gate, /node scripts\/ci.mjs gate/);
  for (const job of Object.values(jobs)) assert.match(job, /persist-credentials: false/);
});

test("gate accepts only successful checks and intentional skips", () => {
  const needs = {
    plan: { result: "success", outputs: { overlays: "true", insights: "false", site: "false" } },
    overlays: { result: "success" },
    insights: { result: "skipped" },
    site: { result: "skipped" },
  };
  const gate = jobs => ci("gate", JSON.stringify(jobs));
  assert.equal(gate(needs).status, 0);
  const docs = structuredClone(needs);
  docs.plan.outputs.overlays = "false";
  docs.overlays.result = "skipped";
  assert.equal(gate(docs).status, 0);
  assert.equal(gate({ ...docs, insights: { result: "success" } }).status, 1);
  for (const result of ["failure", "cancelled", "skipped", undefined]) {
    for (const job of ["plan", "overlays"]) {
      assert.equal(gate({ ...needs, [job]: { ...needs[job], result } }).status, 1);
    }
  }
  assert.equal(gate({ ...needs, site: { result: "failure" } }).status, 1);
  delete needs.plan.outputs.insights;
  assert.equal(gate(needs).status, 1);
});

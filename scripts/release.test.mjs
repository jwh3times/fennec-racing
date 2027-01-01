import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

const cli = path.resolve("scripts/release.mjs");
const overlays = "products/overlays";
const insights = "products/insights";
const note = text => "### Changed\n\n- " + text + "\n";

function fixture(t) {
  const cwd = mkdtempSync(path.join(tmpdir(), "release-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const git = (...args) => execFileSync("git", args, { cwd, encoding: "utf8" }).trim();
  git("init", "-q", "-b", "main");
  git("config", "user.name", "Fixture");
  git("config", "user.email", "fixture@example.org");
  git("config", "commit.gpgsign", "false");
  git("config", "core.autocrlf", "false");
  git("config", "tag.gpgsign", "false");
  function commit(files, title = "Change") {
    for (const [file, body] of Object.entries(files)) {
      mkdirSync(path.dirname(path.join(cwd, file)), { recursive: true });
      writeFileSync(path.join(cwd, file), body);
    }
    git("add", ".");
    git("commit", "-qm", title);
    return git("rev-parse", "HEAD");
  }
  const base = commit({ [overlays + "/import.rs"]: "baseline", [insights + "/api.cs"]: "old" });
  const run = (...args) => spawnSync(process.execPath, [cli, ...args], { cwd, encoding: "utf8" });
  function plan(...args) {
    const result = run("plan", base, ...args);
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout);
  }
  return { cwd, git, commit, base, run, plan };
}

test("deployment selects only the current Insights merge and preserves its ledger version", t => {
  const { base, run, commit } = fixture(t);
  const select = () => {
    const result = run("insights", base);
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  commit({ [insights + "/api.cs"]: "first", [insights + "/changelog.d/a.md"]: note("API") });
  commit({ [overlays + "/app.rs"]: "only", [overlays + "/changelog.d/b.md"]: note("App") });
  assert.equal(select(), "");
  const sha = commit({ [insights + "/api.cs"]: "second", [insights + "/changelog.d/c.md"]: note("Update") });
  assert.equal(select(), "version=0.1.1\nsha=" + sha);
});

test("Compose fallback covers only the verified Insights manifest", t => {
  const { base, commit, run, plan } = fixture(t);
  const file = insights + "/docker-compose.yml";
  const bot = "dependabot[bot]";
  const bump = commit({ [file]: "image: postgres:19-alpine" }, "Bump postgres");
  const check = run("check", base, bump, bot);
  assert.equal(check.status, 0, check.stderr);
  const releases = plan(bump);
  assert.deepEqual(releases.map(r => r.tag), ["insights/v0.1.0"]);
  assert.match(releases[0].notes, /Bump .*postgres/);
  assert.match(run("check", base, bump, "human").stderr, /insights needs a fragment/);
  assert.match(run("plan", base).stderr, /insights needs a fragment/);

  let parent = bump;
  for (const path of [insights + "/nested/docker-compose.yml", overlays + "/docker-compose.yml",
    insights + "/docker-compose.yml.bak", insights + "/other.yml"]) {
    const head = commit({ [path]: "other" });
    assert.match(run("check", parent, head, bot).stderr, /needs a fragment/, path);
    parent = head;
  }
  const mixed = commit({ [file]: "changed", [insights + "/api.cs"]: "changed" });
  assert.match(run("check", parent, mixed, bot).stderr, /insights needs a fragment/);
});

test("history isolates products across the baseline and first-parent merges", t => {
  const { git, commit, plan } = fixture(t);
  git("tag", "v0.1.90");
  git("tag", "other/v0.1.99");
  commit({ "site/index.html": "", "scripts/shared.mjs": "", [overlays + "/README.md"]: "" });
  git("switch", "-qc", "topic");
  commit({ [overlays + "/app.rs"]: "first" });
  commit({ [overlays + "/changelog.d/one.md"]: note("Overlay only") });
  git("switch", "-q", "main");
  git("merge", "--no-ff", "-qm", "Merge topic", "topic");
  const merge = git("rev-parse", "HEAD");
  const both = commit({
    [overlays + "/app.rs"]: "second", [overlays + "/changelog.d/two.md"]: note("New timer"),
    [insights + "/api.cs"]: "new", [insights + "/changelog.d/two.md"]: note("New API"),
  });
  commit({ [insights + "/release-line"]: "1.0", [insights + "/changelog.d/major.md"]: note("Major") });
  const releases = plan();
  assert.deepEqual(releases.map(r => r.tag), [
    "overlays/v0.1.0", "overlays/v0.1.1", "insights/v0.1.0", "insights/v1.0.0",
  ]);
  assert.equal(releases[0].sha, merge);
  assert.equal(releases[2].sha, both);
  assert.match(releases[2].notes, /New API/);
  assert.doesNotMatch(releases[2].notes, /timer/);
});

test("scope requires valid new notes or a verified dependency merge for that product", t => {
  const { commit, base, run, plan } = fixture(t);
  const docs = commit({ [insights + "/help.md"]: "Docs" });
  const dep = commit({ [overlays + "/Cargo.lock"]: "locked" }, "Bump wheel to 2");
  assert.match(run("plan", base).stderr, /overlays needs a fragment/);
  const verified = [docs, dep];
  const [release] = plan(...verified);
  assert.equal(release.tag, "overlays/v0.1.0");
  assert.match(release.notes, /Bump .*wheel/);
  assert.equal(plan(...verified).length, 1);
  const both = commit({
    [overlays + "/app.rs"]: "", [insights + "/new.cs"]: "",
    [overlays + "/changelog.d/one.md"]: note("Only overlays"),
  });
  assert.match(run("plan", base, ...verified).stderr, /insights needs a fragment/);
  assert.match(run("check", dep, both, "human").stderr, /insights needs a fragment/);
  assert.equal(run("check", docs, dep, "dependabot[bot]").status, 0);
  const bad = commit({ [insights + "/bad.cs"]: "", [insights + "/changelog.d/bad.md"]: "oops" });
  assert.match(run("check", both, bad, "human").stderr, /Invalid fragment/);
  const orphan = commit({ [overlays + "/changelog.d/stray.md"]: note("Stray") });
  assert.match(run("check", bad, orphan, "human").stderr, /unaffected/);
});

test("publication repairs interrupted assets without retagging or deploying again", async t => {
  const { cwd, git, commit, base } = fixture(t);
  const first = commit({
    [overlays + "/app.rs"]: "v1", [overlays + "/changelog.d/start.md"]: note("App"),
    [insights + "/api.cs"]: "v1", [insights + "/changelog.d/start.md"]: note("API"),
  });
  const { publish } = await import("./release.mjs");
  const uploaded = new Map();
  const deployments = [];
  let interrupt = true;
  function target(filename) {
    return {
      assets: () => [filename],
      has: (r, name) => uploaded.has(r.tag + "/" + name),
      upload(r, name, notes) {
        if (interrupt && name === "app.zip") throw new Error("Interrupted");
        const key = r.tag + "/" + name;
        assert.ok(!uploaded.has(key), "duplicate upload");
        uploaded.set(key, notes);
      },
    };
  }
  const publishers = {
    overlays: target("app.zip"),
    insights: {
      ...target("api.tar"),
      deployed: r => deployments.includes(r.sha),
      deploy: r => deployments.push(r.sha),
    },
  };
  const run = () => publish(cwd, base, [], publishers);
  await assert.rejects(run(), /Interrupted/);
  assert.deepEqual(deployments, [first]);
  const original = git("rev-parse", "overlays/v0.1.0");
  assert.equal(git("rev-parse", "overlays/v0.1.0^{}"), first);
  assert.match(uploaded.get("overlays/v0.1.0/CHANGELOG.md"), /App/);
  interrupt = false;
  await run();
  assert.ok(uploaded.has("overlays/v0.1.0/app.zip"));
  uploaded.delete("insights/v0.1.0/api.tar");
  commit({ [overlays + "/app.rs"]: "v2", [overlays + "/changelog.d/two.md"]: note("Next") });
  await run();
  assert.ok(uploaded.has("insights/v0.1.0/api.tar"));
  assert.deepEqual(deployments, [first]);
  assert.equal(git("rev-parse", "overlays/v0.1.0"), original);
  assert.equal(git("tag", "--list"), "insights/v0.1.0\noverlays/v0.1.0\noverlays/v0.1.1");
});

test("serialization rejects overlap and refuses inconsistent product tags before writing", async t => {
  const { cwd, git, commit, base } = fixture(t);
  commit({
    "assets/brand/kit.json": JSON.stringify({ consumers: ["overlays"] }),
    [overlays + "/changelog.d/brand.md"]: note("Brand"),
  });
  const { publish } = await import("./release.mjs");
  const run = () => publish(cwd, base, [], { overlays: {
    assets: async () => {
      await assert.rejects(run(), /EEXIST/);
      return ["app.zip"];
    },
    has: () => true,
  } });
  git("tag", "overlays/v0.1.7", base);
  await assert.rejects(run(), /Unexpected tag/);
  assert.equal(git("tag"), "overlays/v0.1.7");
  git("tag", "-d", "overlays/v0.1.7");
  git("tag", "overlays/v0.1.0", base);
  await assert.rejects(run(), /Conflicting tag/);
  git("tag", "-d", "overlays/v0.1.0");
  await run();
  assert.equal(git("tag"), "overlays/v0.1.0");
});

test("lines start at zero point one and advance explicitly without rollback", t => {
  const { base, run, commit, plan } = fixture(t);
  const bump = (line, id) => commit({
    [overlays + "/release-line"]: line, [overlays + "/changelog.d/" + id + ".md"]: note(id),
  });
  bump("0.1", "first");
  bump("0.2", "minor");
  assert.deepEqual(plan().map(r => r.version), ["0.1.0", "0.2.0"]);
  bump("0.1", "rollback");
  assert.match(run("plan", base).stderr, /Invalid release line/);
  assert.match(run("plan", "0".repeat(40)).stderr, /Baseline outside/);
});

test("rehearsal publishes staged bytes and records the exact Insights deployment", t => {
  const { cwd, commit, run, base } = fixture(t);
  const sha = commit({ [insights + "/api.cs"]: "api", [insights + "/changelog.d/api.md"]: note("API") });
  const tag = "insights/v0.1.0";
  const root = path.join(cwd, ".git", "rehearsal");
  const input = path.join(root, "staged", tag, sha);
  mkdirSync(input, { recursive: true });
  writeFileSync(path.join(input, "api.tar"), "built bytes");
  const publish = () => run("publish", base, path.resolve("scripts/rehearsal.mjs"));
  const result = publish();
  assert.equal(result.status, 0, result.stderr);
  const output = path.join(root, "published", tag);
  const asset = path.join(output, "api.tar");
  assert.equal(readFileSync(asset, "utf8"), "built bytes");
  assert.match(readFileSync(path.join(output, "CHANGELOG.md"), "utf8"), /0\.1\.0/);
  const receipt = path.join(output, "deployment.json");
  assert.deepEqual(JSON.parse(readFileSync(receipt)), { version: "0.1.0", sha });
  rmSync(asset);
  assert.equal(publish().status, 0);
  assert.equal(readFileSync(asset, "utf8"), "built bytes");
});

test("preflight excludes documentation and rejects mixed dependency exemptions and invalid lines", t => {
  const { base, commit, run } = fixture(t);
  const docs = commit({ [insights + "/docs/testing/baseline.json"]: "{}" });
  const first = commit({ [overlays + "/release-line"]: "0.1", [overlays + "/changelog.d/a.md"]: note("A") });
  const minor = commit({ [overlays + "/release-line"]: "0.2", [overlays + "/changelog.d/b.md"]: note("B") });
  const rollback = commit({ [overlays + "/release-line"]: "0.1", [overlays + "/changelog.d/c.md"]: note("C") });
  const mixed = commit({ [overlays + "/Cargo.lock"]: "bump", [insights + "/api.cs"]: "source" });
  const check = (from, to, author = "human") => run("check", from, to, author, base);
  const mixedResult = check(rollback, mixed, "dependabot[bot]");
  const rollbackResult = check(minor, rollback);
  assert.deepEqual([check(base, docs).status, check(first, minor).status,
    rollbackResult.status, mixedResult.status], [0, 0, 1, 1]);
  assert.match(rollbackResult.stderr, /Invalid release line/);
  assert.match(mixedResult.stderr, /insights needs a fragment/);
});

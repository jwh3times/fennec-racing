import assert from "node:assert/strict";
import { execFileSync, fork, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import {
  copyFileSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmdirSync, rmSync, statSync,
  symlinkSync, unlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

const cli = path.resolve("scripts/release.mjs");
const adapter = path.resolve("scripts/rehearsal.mjs");
const repository = "https://github.com/jwh3times/fennec-racing";
const installer = "FennecRacing.Overlays-win-Setup.exe";
const portable = "FennecRacing.Overlays-win-Portable.zip";

function artifacts(version) {
  return {
    [installer]: "synthetic setup " + version,
    [portable]: "synthetic ZIP " + version,
    ["FennecRacing.Overlays-" + version + "-full.nupkg"]: "synthetic package " + version,
  };
}

function fixture(t) {
  const scratch = mkdtempSync(path.join(tmpdir(), "release-isolation-"));
  t.after(() => rmSync(scratch, { recursive: true, force: true }));
  const cwd = path.join(scratch, "repo");
  mkdirSync(cwd);
  const date = "2026-01-01T00:00:00Z";
  // A hook can pass an absolute Git directory or index that overrides cwd.
  const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !/^GIT_/i.test(key)));
  env.GIT_CONFIG_GLOBAL = path.join(scratch, "gitconfig");
  env.GIT_CONFIG_NOSYSTEM = "1";
  env.GIT_AUTHOR_DATE = env.GIT_COMMITTER_DATE = date;
  const git = (...args) => execFileSync("git", args, { cwd, env, encoding: "utf8" }).trim();
  git("init", "-q", "-b", "main");
  git("config", "user.name", "Fixture");
  git("config", "user.email", "fixture@example.org");
  git("config", "commit.gpgSign", "false");
  git("config", "tag.gpgSign", "false");
  git("config", "core.autocrlf", "false");
  const root = path.join(cwd, ".git/rehearsal");
  const published = tag => path.join(root, "published", tag);
  const pointers = () => JSON.parse(readFileSync(path.join(root, "downloads.json"), "utf8"));

  // The independent reference and the throwaway signing key stay outside Git.
  const key = path.join(scratch, "promotion");
  const reference = path.join(scratch, "release-key.txt");
  execFileSync("ssh-keygen", ["-q", "-t", "ed25519", "-C", "fixture", "-N", "", "-f", key]);
  writeFileSync(reference, "fennec-racing " + readFileSync(key + ".pub", "utf8"));
  function sign(tag, description) {
    const body = JSON.stringify(description);
    writeFileSync(path.join(published(tag), "release.json"), body);
    const signature = execFileSync("ssh-keygen",
      ["-q", "-Y", "sign", "-f", key, "-n", "fennec-overlays-release"], { input: body });
    writeFileSync(path.join(published(tag), "release.json.sig"), signature);
  }
  const select = tag => spawnSync(process.execPath, [adapter, "downloads", tag, reference],
    { cwd, env, encoding: "utf8" });
  function offer(release) {
    const dir = published(release.tag);
    mkdirSync(dir, { recursive: true });
    for (const [name, bytes] of Object.entries(artifacts(release.version))) writeFileSync(path.join(dir, name), bytes);
    sign(release.tag, release);
    const result = select(release.tag);
    assert.equal(result.status, 0, result.stderr);
  }
  return { cwd, env, git, root, published, pointers, sign, select, reference, offer };
}

function manifest(version) {
  const tag = "overlays/v" + version;
  const downloads = { installer, portable, package: "FennecRacing.Overlays-" + version + "-full.nupkg" };
  return {
    repository, product: "overlays", package: "FennecRacing.Overlays", tag, version,
    channel: "win", os: "windows", arch: "x86_64", publisher: null, promoted: "2026-01-01T00:00:00Z",
    files: Object.entries(downloads).map(([kind, name]) => {
      const bytes = artifacts(version)[name];
      return { kind, name, url: repository + "/releases/download/" + tag + "/" + name,
        size: bytes.length, sha256: createHash("sha256").update(bytes).digest("hex") };
    }),
  };
}

test("site candidate restores signed download pointers without exposing the preview to search", async t => {
  const { renderPages } = await import("../site/build.mjs");
  const { root, reference, offer, select } = fixture(t);
  const candidate = () => renderPages(reference, root, { candidate: true });
  await assert.rejects(() => renderPages(undefined, root, { candidate: true }), /release key/i);
  const first = manifest("0.1.0");
  offer(first);
  const previous = await candidate();
  assert.doesNotMatch(previous.get("_headers"), /X-Robots-Tag/i);
  assert.match(previous.get("_headers"), /Content-Security-Policy/);
  assert.doesNotMatch(previous.get("index.html"), /noindex/);
  assert.match(previous.get("404.html"), /noindex/);
  offer(manifest("0.2.0"));
  const next = await candidate();
  assert.match(next.get("_redirects"), /overlays\/v0\.2\.0\//);
  assert.deepEqual(next.get("index.html"), previous.get("index.html"));
  assert.equal(select(first.tag).status, 0);
  assert.deepEqual(await candidate(), previous);
  const preview = await renderPages(reference, root);
  assert.match(preview.get("_headers"), /X-Robots-Tag: noindex/);
  assert.match(preview.get("index.html"), /noindex/);
  assert.equal(preview.get("_redirects"), previous.get("_redirects"));
});

test("site renders matching no-script and dynamic downloads only after verification", async t => {
  const { renderPages } = await import("../site/build.mjs");
  const { root, reference, published, offer, select } = fixture(t);
  const render = () => renderPages(reference, root);
  const preview = await renderPages();
  assert.match(preview.get("overlays.html"), /relative.png/);
  assert.match(preview.get("download.html"), /no verified installer/);
  assert.ok(!preview.has("_redirects"));
  await assert.rejects(render, /downloads.json/);
  offer(manifest("0.1.0"));
  for (const version of ["0.2.0", "0.1.0"]) {
    const release = manifest(version);
    const dir = published(release.tag);
    offer(release);
    const pages = await render();
    const page = pages.get("download.html");
    assert.doesNotMatch(page, /<script|\.nupkg|updates\.fennecracing/);
    assert.match(page, /unsigned/);
    for (const file of release.files.slice(0, 2)) {
      assert.ok(page.includes('href="' + file.url + '"'));
      assert.ok(pages.get("overlays.html").includes('href="/download/' + file.kind + '"'));
      assert.ok(pages.get("_redirects").includes("/download/" + file.kind + " " + file.url + " 302"));
      assert.ok(pages.get("SHA256SUMS.txt").includes(file.sha256 + "  " + file.name));
    }
    for (const name of ["release.json", "release.json.sig"]) {
      assert.deepEqual(pages.get(name), readFileSync(path.join(dir, name)));
    }
    assert.equal(pages.get("release-key.txt").trim(), readFileSync(reference, "utf8").trim().replace(" fixture", ""));
    assert.equal(select("insights/v" + version).status, 1);
    assert.deepEqual(await render(), pages);
    const trusted = readFileSync(reference);
    writeFileSync(reference, trusted + "extra line");
    await assert.rejects(render, /independent Overlays release key/);
    writeFileSync(reference, trusted);
    writeFileSync(path.join(dir, portable), "broken");
    await assert.rejects(render, /Unverified portable/);
    writeFileSync(path.join(dir, portable), artifacts(version)[portable]);
    writeFileSync(path.join(root, "verified-" + version + ".txt"), "mismatch");
    await assert.rejects(render, /Changed artifacts/);
  }
});

test("rollback accepts a replacement signature only for the original three files", t => {
  const { root, published, pointers, offer, select, reference } = fixture(t);
  const first = manifest("0.1.0");
  const next = manifest("0.1.1");
  offer(first);
  offer(next);
  const pin = path.join(root, "verified-0.1.0.txt");
  const newest = path.join(root, "newest-version.txt");
  // Retry an interrupted advance after the new pin reached disk but before the version did.
  assert.equal(select(first.tag).status, 0);
  writeFileSync(newest, first.version);
  assert.equal(select(next.tag).status, 0);
  assert.equal(readFileSync(newest, "utf8"), next.version);
  assert.equal(pointers().tag, next.tag);
  unlinkSync(newest);
  assert.equal(select(next.tag).status, 1);
  assert.equal(pointers().tag, next.tag);
  writeFileSync(newest, next.version);
  const sums = readFileSync(pin);
  unlinkSync(pin);
  assert.equal(select(first.tag).status, 1);
  assert.equal(pointers().tag, next.tag);
  unlinkSync(path.join(root, "downloads.json"));
  assert.equal(select(first.tag).status, 1);
  assert.throws(() => readFileSync(pin), { code: "ENOENT" });
  assert.equal(select(next.tag).status, 0);
  writeFileSync(pin, sums);
  const replacement = fixture(t);
  const originalKey = readFileSync(reference);
  copyFileSync(replacement.reference, reference);
  assert.equal(select(first.tag).status, 1);
  mkdirSync(replacement.published(first.tag), { recursive: true });
  function resign(description) {
    replacement.sign(first.tag, description);
    for (const name of ["release.json", "release.json.sig"]) {
      copyFileSync(path.join(replacement.published(first.tag), name), path.join(published(first.tag), name));
    }
  }
  for (const file of first.files) {
    const local = path.join(published(first.tag), file.name);
    const changed = structuredClone(first);
    writeFileSync(local, "x".repeat(file.size));
    changed.files.find(f => f.kind === file.kind).sha256 = createHash("sha256").update(readFileSync(local)).digest("hex");
    resign(changed);
    assert.equal(select(first.tag).status, 1, file.kind);
    assert.equal(pointers().tag, next.tag);
    writeFileSync(local, artifacts(first.version)[file.name]);
  }
  resign({ ...first, promoted: "2026-02-01T00:00:00Z" });
  assert.equal(select(first.tag).status, 0);
  assert.equal(pointers().tag, first.tag);
  const latest = path.join(root, "verified-0.1.1.txt");
  assert.equal(readFileSync(newest, "utf8"), next.version);
  unlinkSync(latest);
  writeFileSync(reference, originalKey);
  assert.equal(select(next.tag).status, 1);
  assert.equal(pointers().tag, first.tag);
  copyFileSync(replacement.reference, reference);
  unlinkSync(pin);
  assert.equal(select(first.tag).status, 1);
});

test("download links change together only for verified Overlays files", t => {
  const { published, pointers, sign, select } = fixture(t);
  const first = manifest("0.1.0");
  const next = manifest("0.1.1");
  for (const release of [first, next]) {
    const dir = published(release.tag);
    mkdirSync(dir, { recursive: true });
    for (const [name, bytes] of Object.entries(artifacts(release.version))) writeFileSync(path.join(dir, name), bytes);
  }
  sign(first.tag, first);
  const result = select(first.tag);
  assert.equal(result.status, 0, result.stderr);
  const previous = { tag: first.tag, installer: first.files[0].url, portable: first.files[1].url };
  assert.deepEqual(pointers(), previous);
  const wrongProduct = select("insights/v0.1.1");
  assert.match(wrongProduct.stderr, /Expected an Overlays tag/);
  assert.deepEqual(pointers(), previous);

  // Even a complete, internally consistent older package must match the requested version.
  const stale = structuredClone(next.files);
  const oldPackage = first.files.find(file => file.kind === "package");
  const index = stale.findIndex(file => file.kind === "package");
  stale[index] = { ...oldPackage, url: oldPackage.url.replace(first.tag, next.tag) };
  writeFileSync(path.join(published(next.tag), oldPackage.name), artifacts(first.version)[oldPackage.name]);
  for (const change of [
    { product: "insights" }, { tag: "insights/v0.1.1" }, { version: first.version, files: stale },
    { repository: "https://example.org" }, { package: "other" }, { arch: "aarch64" },
    { channel: "test" }, { os: "linux" }, { files: [...next.files, next.files[0]] },
  ]) {
    sign(next.tag, { ...next, ...change });
    assert.equal(select(next.tag).status, 1, JSON.stringify(change));
    assert.deepEqual(pointers(), previous);
  }
  for (const change of [
    { name: installer }, { url: first.files[1].url }, { kind: "installer" },
    { size: 0 }, { sha256: first.files[0].sha256 },
  ]) {
    const changed = structuredClone(next);
    Object.assign(changed.files[1], change);
    sign(next.tag, changed);
    assert.equal(select(next.tag).status, 1, JSON.stringify(change));
    assert.deepEqual(pointers(), previous);
  }
  sign(next.tag, first);
  writeFileSync(path.join(published(next.tag), "release.json"), JSON.stringify(next));
  assert.equal(select(next.tag).status, 1, "signature covers a different release");
  assert.deepEqual(pointers(), previous);
  sign(next.tag, next);
  const setup = path.join(published(next.tag), installer);
  writeFileSync(setup, artifacts(first.version)[installer]);
  assert.equal(select(next.tag).status, 1, "same length, wrong bytes");
  assert.deepEqual(pointers(), previous);

  // Match the link's reported size so a size mismatch cannot mask a missing file-type check.
  unlinkSync(setup);
  if (process.platform === "win32") {
    // Junctions need no special privileges. Reject the link before trying to hash a directory.
    symlinkSync(published(first.tag), setup, "junction");
  } else {
    const target = path.join(published(next.tag), "linked-setup");
    writeFileSync(target, artifacts(next.version)[installer]);
    symlinkSync(target, setup);
  }
  const linked = structuredClone(next);
  linked.files.find(file => file.kind === "installer").size = lstatSync(setup).size;
  sign(next.tag, linked);
  const rejected = select(next.tag);
  assert.equal(rejected.status, 1);
  assert.match(rejected.stderr, /Unverified installer for overlays\/v0\.1\.1/);
  assert.deepEqual(pointers(), previous);
  unlinkSync(setup);
  writeFileSync(setup, artifacts(next.version)[installer]);
  sign(next.tag, next);
  const accepted = select(next.tag);
  assert.equal(accepted.status, 0, accepted.stderr);
  assert.deepEqual(pointers(), { tag: next.tag, installer: next.files[0].url, portable: next.files[1].url });
});

function history(t, { git, cwd, root }) {
  git("commit", "--allow-empty", "-qm", "Baseline");
  const base = git("rev-parse", "HEAD");
  const expected = [];
  const write = (filename, contents) => {
    mkdirSync(path.dirname(filename), { recursive: true });
    writeFileSync(filename, contents);
  };
  // Prepare topics independently so two of them can start at the same main.
  function topic(name, versions, extra) {
    git("switch", "-qc", name);
    if (extra) write(path.join(cwd, extra), name);
    for (const product of Object.keys(versions)) {
      const dir = path.join(cwd, "products", product);
      write(path.join(dir, "source"), name);
      write(path.join(dir, "changelog.d", name + ".md"), "### Changed\n\n- " + product + " " + name + "\n");
    }
    git("add", ".");
    git("commit", "-qm", name);
    git("switch", "-q", "main");
    return () => {
      git("merge", "--no-ff", "-qm", "Merge " + name, name);
      const sha = git("rev-parse", "HEAD");
      t.diagnostic(name + " " + sha);
      for (const [product, version] of Object.entries(versions)) {
        const tag = product + "/v" + version;
        const notes = "## [" + version + "] - 2026-01-01\n\n### Changed\n\n- " + product + " " + name + "\n";
        expected.push({ product, version, tag, sha, notes });
        const stage = path.join(root, "staged", tag, sha);
        const assets = product === "insights" ? { "api.tar": sha } : artifacts(version);
        for (const [file, bytes] of Object.entries(assets)) write(path.join(stage, file), bytes);
      }
      return sha;
    };
  }
  return { base, expected, topic };
}

test("publication catches up concurrent merges after a stopped upload without moving verified links", async t => {
  const repo = fixture(t);
  const { cwd, env, git, root, published, sign, select, pointers } = repo;
  const { base, expected, topic } = history(t, repo);
  const publish = () => execFileSync(process.execPath, [cli, "publish", base, adapter], { cwd, env });
  const receipt = version => path.join(published("insights/v" + version), "deployment.json");
  const saved = new Map();
  function remember(file) {
    saved.set(file, [readFileSync(file, "utf8"), statSync(file).mtimeMs]);
  }
  function unchanged() {
    for (const [file, state] of saved) {
      assert.deepEqual([readFileSync(file, "utf8"), statSync(file).mtimeMs], state, file);
    }
  }

  topic("combined", { overlays: "0.1.0", insights: "0.1.0" })();
  publish();
  const first = manifest("0.1.0");
  sign(first.tag, first);
  const result = select(first.tag);
  assert.equal(result.status, 0, result.stderr);
  remember(path.join(root, "downloads.json"));
  remember(receipt("0.1.0"));

  for (const product of ["overlays", "insights"]) {
    for (const build of [1, 2]) {
      topic(product + "-" + build, { [product]: "0.1." + build })();
      publish();
      unchanged();
      if (product === "insights") remember(receipt("0.1." + build));
    }
  }
  const tags = git("show-ref", "--tags");
  for (const [name, file] of [["site", "site/index.html"], ["docs", "products/insights/guide.md"],
    ["tooling", "scripts/shared.mjs"]]) {
    topic(name, {}, file)();
    publish();
    assert.equal(git("show-ref", "--tags"), tags);
    unchanged();
  }

  const mergeOverlay = topic("windows", { overlays: "0.1.3" });
  const mergeInsights = topic("web", { insights: "0.1.3" });
  const interrupted = mergeOverlay();
  const paused = path.resolve("scripts/fixtures/paused-upload.mjs");
  const child = fork(cli, ["publish", base, paused], { cwd, env });
  const exited = once(child, "exit");
  try {
    const [partial] = await Promise.race([
      once(child, "message", { signal: AbortSignal.timeout(30000) }),
      exited.then(() => { throw new Error("Publisher exited before the first asset"); }),
    ]);
    assert.equal(partial.tag, "overlays/v0.1.3");
    remember(path.join(published(partial.tag), partial.name));
    mergeInsights();
    const competing = spawnSync(process.execPath, [cli, "publish", base, adapter], { cwd, env, encoding: "utf8" });
    assert.equal(competing.status, 1);
    assert.match(competing.stderr, /EEXIST.*release\.lock/);
    unchanged();
  } finally {
    child.kill();
    await exited;
  }
  // Only this fixture's publisher owned the lock and its exit is confirmed.
  rmdirSync(path.join(cwd, ".git/release.lock"));
  const tag = "overlays/v0.1.3";
  const object = git("rev-parse", tag);
  assert.equal(git("rev-parse", tag + "^{}"), interrupted);
  assert.equal(readdirSync(published(tag)).length, 2, "notes and one asset survived");
  publish();
  assert.equal(git("rev-parse", tag), object);
  remember(receipt("0.1.3"));
  publish();
  unchanged();
  assert.equal(pointers().tag, first.tag);

  const plan = execFileSync(process.execPath, [cli, "plan", base], { cwd, env, encoding: "utf8" });
  assert.deepEqual(JSON.parse(plan), expected);
  assert.deepEqual(git("tag").split("\n"), expected.map(r => r.tag).sort());
  for (const release of expected) {
    const { tag, sha, version, product, notes } = release;
    const folder = published(tag);
    assert.equal(git("rev-parse", tag + "^{}"), sha);
    assert.equal(readFileSync(path.join(folder, "CHANGELOG.md"), "utf8"), notes);
    const stage = path.join(root, "staged", tag, sha);
    for (const name of readdirSync(stage)) {
      assert.deepEqual(readFileSync(path.join(folder, name)), readFileSync(path.join(stage, name)));
    }
    if (product === "insights") assert.deepEqual(JSON.parse(readFileSync(receipt(version))), { sha, version });
  }
});

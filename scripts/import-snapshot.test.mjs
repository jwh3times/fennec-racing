import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

const script = path.join(import.meta.dirname, "import-snapshot.mjs");
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const binary = Buffer.from([255, 0, 13, 10, 128]);
const attributes = "*.bin binary\n*.txt -text\n*.sh text eol=lf\n";
const text = "one\r\ntwo\n";
const git = (cwd, ...args) => execFileSync("git", args, { cwd, encoding: "utf8" }).trim();
const json = file => JSON.parse(readFileSync(file));

function fixture(t) {
  const root = mkdtempSync(path.join(tmpdir(), "import test "));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const source = path.join(root, "source");
  const plan = path.join(root, "plan.json");
  mkdirSync(source);
  git(source, "init", "-q");
  writeFileSync(path.join(source, ".gitattributes"), attributes);
  writeFileSync(path.join(source, "sample.bin"), binary);
  writeFileSync(path.join(source, "notes file.txt"), text);
  writeFileSync(path.join(source, "hook.sh"), "#!/bin/sh\n");
  function commit() {
    git(source, "-c", "core.autocrlf=false", "add", "-A");
    git(source, "update-index", "--chmod=+x", "hook.sh");
    git(source, "-c", "user.name=Test", "-c", "user.email=test@example.org",
      "-c", "commit.gpgsign=false", "commit", "-qm", "fixture");
    return git(source, "rev-parse", "HEAD");
  }
  const first = commit();
  function pin(commit, rules = []) {
    writeFileSync(plan, JSON.stringify({ insights: { commit, rules } }));
  }
  pin(first);
  function run(action, output, ...args) {
    return spawnSync(process.execPath, [script, action, "insights", source, output, ...args, plan],
      { encoding: "utf8", windowsHide: true });
  }
  return { root, source, first, commit, pin, run, out: path.join(root, "out") };
}

function ok(result) {
  assert.equal(result.status, 0, result.stderr);
}

test("snapshot preserves pinned bytes and executable index without source history", t => {
  const { source, run, out, first } = fixture(t);
  writeFileSync(path.join(source, "sample.bin"), "dirty");
  writeFileSync(path.join(source, "untracked"), "private");
  ok(run("create", out));
  const tree = path.join(out, "tree");
  const prefix = "products/insights/";
  assert.deepEqual(readFileSync(path.join(tree, prefix, "sample.bin")), binary);
  assert.equal(readFileSync(path.join(tree, prefix, "notes file.txt"), "utf8"), text);
  assert.match(git(tree, "ls-files", "-s", prefix + "hook.sh"), /^100755 /);
  assert.equal(git(tree, "rev-list", "--all"), "");
  assert.equal(spawnSync("git", ["cat-file", "-e", first], { cwd: tree }).status, 1);
  const manifest = json(path.join(out, "manifest.json"));
  assert.equal(manifest.commit, first);
  assert.equal(manifest.files.length, 4);
  const notes = manifest.files.find(file => file.path === "notes file.txt");
  assert.equal(notes.sha256, hash(text));
  assert.equal(notes.endings, "mixed");
  assert.equal(manifest.files.find(file => file.path === "hook.sh").attributes.eol, "lf");
  assert.equal(manifest.files.find(file => file.path === "sample.bin").binary, true);
  ok(run("check", out));
});

test("snapshot rejects staged mode or content changes and extra or missing files", t => {
  const { run, out } = fixture(t);
  ok(run("create", out));
  const tree = path.join(out, "tree");
  const hook = "products/insights/hook.sh";
  git(tree, "update-index", "--chmod=-x", hook);
  assert.match(run("check", out).stderr, /index drift/);
  git(tree, "update-index", "--chmod=+x", hook);
  const file = path.join(tree, "products/insights/notes file.txt");
  writeFileSync(file, "one\ntwo\n");
  assert.match(run("check", out).stderr, /content drift/);
  git(tree, "add", "--", "products/insights/notes file.txt");
  writeFileSync(file, text);
  assert.match(run("check", out).stderr, /index drift/);
  git(tree, "add", "--", "products/insights/notes file.txt");
  ok(run("check", out));
  const extra = path.join(tree, "unexpected");
  writeFileSync(extra, "not tracked");
  rmSync(file);
  const result = run("check", out);
  assert.match(result.stderr, /unexpected file/);
  assert.doesNotMatch(result.stderr, /notes file\.txt/);
  const report = readdirSync(out).find(name => result.stderr.includes(name) && name.endsWith(".json"));
  assert.ok(report, "expected a private drift report");
  assert.deepEqual(json(path.join(out, report)).map(d => d.path).sort(),
    ["products/insights/notes file.txt", "unexpected"]);
  rmSync(extra);
  assert.match(run("check", out).stderr, /missing file/);
  assert.notEqual(run("create", out).status, 0);
});

test("snapshot accounts for exclusions, moves and explicit LF normalization", t => {
  const { run, out, first, pin } = fixture(t);
  const rules = [
    { path: "sample.bin", sha256: hash(binary), exclude: true, reason: "shared artwork" },
    { path: "notes file.txt", sha256: hash(text), to: "docs/notes.txt", transform: "lf", reason: "docs" },
  ];
  pin(first, rules);
  ok(run("create", out));
  const tree = path.join(out, "tree");
  assert.equal(readFileSync(path.join(tree, "products/insights/docs/notes.txt"), "utf8"), "one\ntwo\n");
  assert.equal(git(tree, "ls-files", "*sample.bin", "*notes file.txt"), "");
  const manifest = json(path.join(out, "manifest.json"));
  assert.deepEqual(manifest.rules, rules);
  assert.equal(manifest.files.find(f => f.path === "sample.bin").destination, null);
  assert.equal(manifest.files.find(f => f.path === "notes file.txt").outputSha256, hash("one\ntwo\n"));
  writeFileSync(path.join(out, "manifest.json"), "{}");
  assert.match(run("check", out).stderr, /manifest drift/);
});

test("snapshot refuses unsafe or stale exceptions before export", t => {
  const { run, first, pin, out } = fixture(t);
  const rule = { path: "sample.bin", sha256: hash(binary), reason: "reviewed" };
  for (const [change, error] of [
    [{ to: "../escape" }, /unsafe snapshot path/],
    [{ to: "HOOK.sh" }, /destination collision/],
    [{ transform: "lf" }, /binary transformation/],
    [{ exclude: true, sha256: hash("older") }, /stale rule/],
    [{ exclude: true, path: "gone" }, /unused rule/],
    [{ exclude: true, reason: "" }, /invalid rule/],
  ]) {
    pin(first, [{ ...rule, ...change }]);
    assert.match(run("create", out).stderr, error);
  }
});

test("snapshot blocks changed checkout rules even with identical file bytes", t => {
  const { first, pin, run, out } = fixture(t);
  pin(first, [{ path: ".gitattributes", sha256: hash(attributes),
    reason: "replace attributes", exclude: true }]);
  assert.match(run("create", out).stderr, /attribute drift/);
});

test("snapshot checks checkout filters and working tree encoding independently", t => {
  const { source, root, run, pin, commit } = fixture(t);
  for (const attr of ["filter=custom", "working-tree-encoding=UTF-8"]) {
    const rule = "*.sh " + attr + "\n";
    writeFileSync(path.join(source, ".gitattributes"), rule);
    pin(commit(), [{ path: ".gitattributes", sha256: hash(rule), exclude: true, reason: "shared" }]);
    assert.match(run("create", path.join(root, attr)).stderr, /attribute drift/);
  }
});

test("snapshot detects a later source change until the reviewed pin is reconciled", t => {
  const { source, root, out, first, pin, commit, run } = fixture(t);
  ok(run("create", out));
  const original = readFileSync(path.join(out, "manifest.json"));
  const copy = path.join(root, "copy");
  ok(run("create", copy));
  assert.deepEqual(readFileSync(path.join(copy, "manifest.json")), original);
  writeFileSync(path.join(source, "notes file.txt"), "later\n");
  rmSync(path.join(source, "sample.bin"));
  writeFileSync(path.join(source, "new"), "new file");
  const next = commit();
  const report = path.join(root, "changes.json");
  const result = run("delta", report, next);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /source changed/);
  assert.doesNotMatch(result.stderr, /notes file/);
  const delta = json(report);
  assert.equal(delta.from, first);
  assert.equal(delta.to, next);
  assert.deepEqual(delta.changes.map(c => c.path).sort(), ["new", "notes file.txt", "sample.bin"]);
  pin(next);
  assert.match(run("check", out).stderr, /manifest drift/);
  const fresh = path.join(root, "fresh");
  ok(run("create", fresh));
  ok(run("check", fresh));
  ok(run("delta", path.join(root, "clear.json"), next));
  assert.equal(readFileSync(path.join(fresh, "tree/products/insights/notes file.txt"), "utf8"), "later\n");
  assert.deepEqual(readFileSync(path.join(out, "manifest.json")), original);
});

test("snapshot keeps inventories outside checkouts and hides source paths on failure", t => {
  const { source, run, pin, out, commit } = fixture(t);
  assert.match(run("create", path.join(source, "private-output")).stderr, /outside/);
  const nested = path.join(source, "nested");
  mkdirSync(nested);
  writeFileSync(path.join(nested, "partial"), "one path");
  pin(commit());
  const partial = spawnSync(process.execPath, [script, "create", "insights", nested, out,
    path.join(source, "../plan.json")], { encoding: "utf8" });
  assert.match(partial.stderr, /source root/);
  pin("HEAD");
  assert.match(run("create", out).stderr, /full commit pin/);
  pin("0".repeat(40));
  const failed = run("create", out);
  assert.equal(failed.status, 1);
  assert.doesNotMatch(failed.stderr, /import test|git cat-file|fatal:/);
});

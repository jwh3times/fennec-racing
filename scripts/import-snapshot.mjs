import { execFileSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import path from "node:path";

const digest = bytes => createHash("sha256").update(bytes).digest("hex");
const json = value => JSON.stringify(value, null, 2) + "\n";

class ImportError extends Error {}

function requireThat(condition, message) {
  if (!condition) throw new ImportError(message);
}

// Inherited hook variables must never redirect writes to another checkout's index.
const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !/^GIT_/i.test(key)));
env.GIT_ATTR_NOSYSTEM = "1";

function git(cwd, args, input) {
  return execFileSync("git", ["--no-replace-objects", "-c", "core.attributesFile=",
    "-c", "core.hooksPath=/dev/null", ...args], {
    cwd, env, input, windowsHide: true, stdio: "pipe", maxBuffer: 256 * 1024 * 1024,
  });
}

function records(buffer) {
  const text = new TextDecoder("utf-8", { fatal: true }).decode(buffer);
  return text.split("\0").filter(Boolean);
}

function validate(name) {
  requireThat(!/[\\:\x00-\x1f"]/.test(name) && name.split("/").every(part =>
    part && !/[. ]$/.test(part) && !/^\.git$/i.test(part)), "unsafe snapshot path");
}

function endings(bytes) {
  const forms = new Set(bytes.toString("latin1").match(/\r\n|\r|\n/g));
  if (forms.size > 1) return "mixed";
  return forms.has("\r\n") ? "crlf" : forms.has("\n") ? "lf" : forms.has("\r") ? "cr" : "none";
}

function attributes(repo, revision, names) {
  const keys = ["text", "eol", "binary", "diff", "filter", "working-tree-encoding", "ident", "crlf"];
  const values = git(repo, ["check-attr", revision, "-z", "--stdin", ...keys],
    names.join("\0") + "\0").toString().split("\0");
  let cursor = 0;
  return names.map(name => Object.fromEntries(keys.map(key => {
    const [file, attribute, value] = values.slice(cursor, cursor + 3);
    cursor += 3;
    requireThat(file === name && attribute === key && value !== undefined, "invalid Git attributes");
    return [attribute, value];
  })));
}

function inventory(repo, commit) {
  requireThat(/^[a-f0-9]{40}$/.test(commit) &&
    git(repo, ["cat-file", "-t", commit]).toString().trim() === "commit", "expected a full commit pin");
  const rows = records(git(repo, ["ls-tree", "-rz", "--full-tree", commit])).map(row => {
    const meta = row.slice(0, row.indexOf("\t"));
    const name = row.slice(meta.length + 1);
    const [mode, type, oid] = meta.split(" ");
    requireThat(type === "blob" && ["100644", "100755"].includes(mode), "unsupported Git mode");
    validate(name);
    return { path: name, mode, oid };
  });
  requireThat(rows.length > 0, "empty source tree");
  const attrs = attributes(repo, "--source=" + commit, rows.map(row => row.path));
  // Read raw objects in one process. Never apply checkout filters or export-ignore.
  const batch = git(repo, ["cat-file", "--batch"], rows.map(row => row.oid).join("\n") + "\n");
  let cursor = 0;
  return rows.map(({ path, mode, oid }, i) => {
    const end = batch.indexOf(10, cursor);
    const [id, type, length] = batch.toString("ascii", cursor, end).split(" ");
    requireThat(id === oid && type === "blob", "missing source blob");
    const bytes = batch.subarray(end + 1, end + 1 + Number(length));
    cursor = end + 2 + bytes.length;
    const attr = attrs[i];
    const binary = attr.binary === "set" || bytes.subarray(0, 8000).includes(0);
    return { path, mode, sha256: digest(bytes), binary, endings: binary ? null : endings(bytes),
      attributes: attr, bytes };
  });
}

function applyRules(product, source, rules) {
  const pending = new Map();
  for (const rule of rules) {
    const keys = ["path", "sha256", "reason", "exclude", "to", "transform"];
    requireThat(Object.keys(rule).every(key => keys.includes(key)) &&
      typeof rule.reason === "string" && rule.reason.trim() && !pending.has(rule.path) &&
      (rule.exclude === true ? !("to" in rule || "transform" in rule) :
        !("exclude" in rule) && (rule.to || rule.transform) &&
        (!("transform" in rule) || rule.transform === "lf")), "invalid rule");
    pending.set(rule.path, rule);
  }
  const targets = new Set();
  const files = source.map(file => {
    const rule = pending.get(file.path);
    if (rule) {
      requireThat(file.sha256 === rule.sha256, "stale rule");
      pending.delete(file.path);
    }
    if (rule?.exclude) return { ...file, destination: null };
    const name = rule?.to ?? file.path;
    validate(name);
    const key = name.toLowerCase();
    requireThat(!targets.has(key), "destination collision");
    targets.add(key);
    let bytes = file.bytes;
    if (rule?.transform === "lf") {
      requireThat(!file.binary, "binary transformation");
      const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
      bytes = Buffer.from(text.replace(/\r\n?/g, "\n"));
    }
    return { ...file, destination: "products/" + product + "/" + name,
      bytes, outputSha256: digest(bytes) };
  });
  requireThat(!pending.size, "unused rule");
  return files;
}

function stage(tree, files) {
  mkdirSync(tree);
  git(tree, ["init", "-q", "--object-format=sha1"]);
  for (const { destination, mode, bytes } of files) {
    const target = path.join(tree, destination);
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, bytes, { flag: "wx", mode: parseInt(mode, 8) });
  }
  // Record modes explicitly even when core.filemode is false on Windows.
  const ids = git(tree, ["hash-object", "-w", "--no-filters", "--stdin-paths"],
    files.map(f => f.destination).join("\n") + "\n").toString().trim().split("\n");
  const entries = files.map((f, i) => f.mode + " " + ids[i] + "\t" + f.destination + "\0");
  git(tree, ["update-index", "-z", "--index-info"], entries.join(""));
}

function verifyTree(tree, files) {
  const drift = [];
  const report = (path, reason) => drift.push({ path, reason });
  const expected = new Map(files.map(file => [file.destination, file]));
  function visit(prefix) {
    for (const entry of readdirSync(path.join(tree, prefix), { withFileTypes: true })) {
      const name = prefix + entry.name;
      if (name === ".git" && entry.isDirectory()) continue;
      if (entry.isDirectory()) {
        visit(name + "/");
        continue;
      }
      const file = expected.get(name);
      if (!file || !entry.isFile()) {
        report(name, "unexpected file");
        continue;
      }
      const target = path.join(tree, name);
      if (!readFileSync(target).equals(file.bytes)) report(name, "content drift");
      if (process.platform !== "win32") {
        if (Boolean(lstatSync(target).mode & 0o100) !== (file.mode === "100755")) report(name, "mode drift");
      }
      expected.delete(name);
    }
  }
  requireThat(lstatSync(tree).isDirectory() && lstatSync(path.join(tree, ".git")).isDirectory(),
    "missing snapshot index");
  visit("");
  for (const name of expected.keys()) report(name, "missing file");
  const staged = new Map(records(git(tree, ["ls-files", "--stage", "-z"])).map(row => {
    const tab = row.indexOf("\t");
    return [row.slice(tab + 1), row.slice(0, tab)];
  }));
  const attrs = attributes(tree, "--cached", files.map(f => f.destination));
  files.forEach(({ destination, mode, bytes, attributes }, i) => {
    const oid = createHash("sha1").update("blob " + bytes.length + "\0").update(bytes).digest("hex");
    if (staged.get(destination) !== mode + " " + oid + " 0") report(destination, "index drift");
    staged.delete(destination);
    if (json(attrs[i]) !== json(attributes)) report(destination, "attribute drift");
  });
  for (const name of staged.keys()) report(name, "unexpected index entry");
  if (drift.length) {
    const name = "drift-" + randomUUID() + ".json";
    writeFileSync(path.join(path.dirname(tree), name), json(drift), { flag: "wx", mode: 0o600 });
    const reasons = [...new Set(drift.map(d => d.reason))];
    throw new ImportError(reasons.join(", ") + " — see " + name);
  }
}

function privateOutput(output) {
  let dir = realpathSync(path.dirname(path.resolve(output)));
  while (true) {
    requireThat(!existsSync(path.join(dir, ".git")), "keep output outside Git checkouts");
    if (dir === path.dirname(dir)) return;
    dir = path.dirname(dir);
  }
}

function metadata({ bytes, ...entry }) {
  return entry;
}

function delta(repo, product, from, to, output) {
  const byPath = commit => new Map(inventory(repo, commit).map(f => [f.path, metadata(f)]));
  const before = byPath(from);
  const after = byPath(to);
  const changes = [];
  for (const path of new Set([...before.keys(), ...after.keys()])) {
    const old = before.get(path) ?? null;
    const current = after.get(path) ?? null;
    if (json(old) !== json(current)) changes.push({ path, before: old, after: current });
  }
  writeFileSync(output, json({ product, from, to, changes }), { mode: 0o600, flag: "wx" });
  requireThat(from === to, "source changed (" + changes.length + " paths), review the private report");
  console.log(product, "pin current");
}

function main([action, product, repo, output, ...args]) {
  const candidate = action === "delta" ? args.shift() : null;
  requireThat(["create", "check", "delta"].includes(action) && ["insights", "overlays"].includes(product)
    && output && args.length <= 1, "expected create|check|delta PRODUCT SOURCE OUTPUT [CANDIDATE for delta] [PLAN]");
  privateOutput(output);
  requireThat(!git(repo, ["rev-parse", "--show-prefix"]).toString().trim(), "expected source root");
  const localAttrs = git(repo, ["rev-parse", "--path-format=absolute", "--git-path", "info/attributes"]);
  requireThat(!existsSync(localAttrs.toString().trim()), "use a clean source without local attributes");
  const plan = args[0] ?? path.join(import.meta.dirname, "import-pins.json");
  const { commit, rules } = JSON.parse(readFileSync(plan))[product];
  if (action === "delta") return delta(repo, product, commit, candidate, output);
  const entries = applyRules(product, inventory(repo, commit), rules);
  const files = entries.filter(file => file.destination);
  requireThat(files.length, "empty snapshot");
  const manifest = json({ product, commit, rules, files: entries.map(metadata) });
  const evidence = path.join(output, "manifest.json");
  const tree = path.join(output, "tree");
  if (action === "create") {
    requireThat(!existsSync(output), "destination exists, choose a new directory");
    mkdirSync(output, { mode: 0o700 });
    stage(tree, files);
    writeFileSync(evidence, manifest, { flag: "wx" });
  }
  requireThat(lstatSync(output).isDirectory() && lstatSync(evidence).isFile() &&
    readFileSync(evidence, "utf8") === manifest, "manifest drift");
  verifyTree(tree, files);
  console.log(product, commit, files.length, "files verified");
}

try {
  main(process.argv.slice(2));
} catch (error) {
  console.error("snapshot:", error instanceof ImportError ? error.message :
    "operation failed, check Git objects, plan and filesystem access (" + (error.code ?? "unknown") + ")");
  process.exitCode = 1;
}

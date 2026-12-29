import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { lstatSync, readFileSync } from "node:fs";

// Include split wordmarks, crate and storage prefixes, and the old tape trailer.
// A plain substring search for the short codename also matches "reopen".
function legacy(text) {
  return /apex(?:[ ._/-]|<[^>]*>)*racer|apex-e2e|race[ ._-]*engineer/i.test(text)
    || /legacyreo|reoindex|(?:^|[^a-z0-9])(?:reo(?![a-z])|ar_)/i.test(text)
    || /(?:^|[^a-zA-Z0-9])[Rr]eo[A-Z]/.test(text);
}

const manifest = "scripts/legacy-identifiers.json";
const groups = JSON.parse(readFileSync(manifest, "utf8"));
const exceptions = new Map();
for (const [reason, paths] of Object.entries(groups)) {
  for (const [path, digest] of Object.entries(paths)) {
    if (!reason.trim() || exceptions.has(path)) {
      console.error("Expected one reason for", path);
      process.exitCode = 1;
    }
    exceptions.set(path, { digest, reason });
  }
}

const inventory = [];
const files = execFileSync("git", [
  "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", ".", ":(exclude)private", ":(exclude)" + manifest,
], { encoding: "utf8" }).split("\0").filter(Boolean);

for (const file of files) {
  if (!lstatSync(file, { throwIfNoEntry: false })?.isFile()) continue;
  const data = readFileSync(file);
  const lines = data.includes(0) ? [] : data.toString().split(/\r?\n/);
  const hits = lines.flatMap((line, i) => legacy(line) ? [i + 1] : []);
  if (!legacy(file) && !hits.length) continue;
  const digest = "sha256:" + createHash("sha256").update(hits.map(n => lines[n - 1]).join("\n")).digest("hex");
  const entry = exceptions.get(file);
  exceptions.delete(file);
  inventory.push({ path: file, lines: hits, digest, reason: entry?.reason });
  if (digest !== entry?.digest) {
    console.error("Unreviewed legacy identifier:", file, hits.slice(0, 10).join(","));
    process.exitCode = 1;
  }
}
for (const file of exceptions.keys()) {
  console.error("Stale exception:", file);
  process.exitCode = 1;
}
if (process.argv.includes("--inventory")) console.log(JSON.stringify(inventory));

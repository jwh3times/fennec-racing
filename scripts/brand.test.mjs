import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

const script = path.join(import.meta.dirname, "brand.mjs");

function run(...args) {
  return spawnSync(process.execPath, [script, ...args], { encoding: "utf8", windowsHide: true });
}

test("brand check rejects missing files without writing them", (t) => {
  const root = mkdtempSync(path.join(tmpdir(), "empty-brand-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const result = run("--check", root);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /missing: Pursuit\.svg/);
  assert.equal(existsSync(path.join(root, "Pursuit.svg")), false);
});

test("brand import rejects the wrong archive before creating output", (t) => {
  const root = mkdtempSync(path.join(tmpdir(), "brand-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const zip = path.join(root, "earlier.zip");
  const out = path.join(root, "source");
  writeFileSync(zip, "wrong revision");
  const result = run("--import", zip, out);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /archive SHA-256 mismatch/);
  assert.equal(existsSync(out), false);
});

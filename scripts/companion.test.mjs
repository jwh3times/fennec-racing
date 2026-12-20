import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

test("a public-only checkout can sync without Git branch guessing", () => {
  const root = mkdtempSync(path.join(tmpdir(), "companion-sync-"));
  const git = (...args) =>
    execFileSync("git", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  try {
    git("init", "-q", "-b", "main", "origin");
    git("-C", "origin", "-c", "user.name=test", "-c", "user.email=test@example.com",
      "-c", "commit.gpgsign=false", "commit", "--allow-empty", "-qm", "initial");
    git("clone", "-q", "origin", "work");
    git("-C", "work", "switch", "-qc", "topic");
    git("-C", "work", "branch", "-d", "main");
    git("-C", "work", "config", "checkout.guess", "false");
    assert.equal(git("-C", "work", "config", "checkout.guess"), "false");
    // Run the installed CLI one level below the fixture root without dirtying its tree.
    const script = path.join(root, "work", ".git", "sync-main.mjs");
    copyFileSync(path.join(import.meta.dirname, "sync-main.mjs"), script);
    const output = execFileSync(process.execPath, [script], { encoding: "utf8" });
    assert.match(output, /not installed at private/);
    assert.equal(git("-C", "work", "branch", "--show-current"), "main");
    assert.equal(git("-C", "work", "rev-parse", "HEAD"), git("-C", "origin", "rev-parse", "HEAD"));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

function fixture(t, products, fail = "", missing) {
  const root = mkdtempSync(path.join(tmpdir(), "suite tools "));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const bin = path.join(root, "tools");
  const cli = path.join(root, "scripts/product.mjs");
  const log = path.join(root, "calls");
  mkdirSync(bin);
  mkdirSync(path.dirname(cli));
  copyFileSync(path.join(import.meta.dirname, "product.mjs"), cli);
  for (const product of products) {
    const dir = path.join(root, "products", product);
    mkdirSync(dir, { recursive: true });
    if (product === "insights") {
      mkdirSync(path.join(dir, "web"));
      writeFileSync(path.join(dir, "web/package.json"), "{}");
      writeFileSync(path.join(dir, "global.json"), "{}");
    } else {
      writeFileSync(path.join(dir, "Cargo.toml"), "");
    }
  }
  if (missing) rmSync(path.join(root, "products", missing));
  // Only fixture tools are on PATH. A stray invocation cannot reach the real SDKs.
  writeFileSync(path.join(bin, "record.cjs"), `
    const fs = require("node:fs");
    const path = require("node:path");
    const command = process.argv.slice(2).join(" ");
    const cwd = path.relative(process.env.FIXTURE, process.cwd()).split(path.sep).join("/");
    fs.appendFileSync(process.env.LOG_FILE, cwd + " " + command + "\\n");
    if (command === process.env.FAIL_ON) process.exit(17);
  `);
  const tools = [];
  if (products.includes("overlays")) tools.push("cargo");
  if (products.includes("insights")) tools.push("dotnet", "npm");
  for (const tool of tools) {
    const windows = process.platform === "win32";
    const wrapper = windows
      ? `@"%NODE_EXE%" "%~dp0record.cjs" ${tool} %*\r\n`
      : `#!/bin/sh\nexec "$NODE_EXE" "$FIXTURE/tools/record.cjs" ${tool} "$@"\n`;
    writeFileSync(path.join(bin, windows ? tool + ".cmd" : tool), wrapper, { mode: 0o755 });
  }
  return (...args) => {
    const env = { ...process.env, NODE_EXE: process.execPath, FIXTURE: root, LOG_FILE: log, FAIL_ON: fail };
    for (const key of Object.keys(env)) if (key.toUpperCase() === "PATH") delete env[key];
    env.PATH = bin;
    const result = spawnSync(process.execPath, [cli, ...args], { cwd: bin, env, encoding: "utf8" });
    const calls = existsSync(log) ? readFileSync(log, "utf8").trim().split("\n") : [];
    rmSync(log, { force: true });
    return { ...result, calls };
  };
}

test("Overlays builds independently from its own Rust workspace", t => {
  const run = fixture(t, ["overlays"]);
  const result = run("build", "overlays");
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.calls, ["products/overlays cargo build --workspace --release --locked"]);
});

test("Insights builds and tests its backend and web client without Rust", t => {
  const run = fixture(t, ["insights"]);
  const build = run("build", "insights");
  assert.equal(build.status, 0, build.stderr);
  assert.deepEqual(build.calls, [
    "products/insights dotnet build --configuration Release",
    "products/insights/web npm run build",
  ]);
  const tests = run("test", "insights");
  assert.equal(tests.status, 0, tests.stderr);
  assert.deepEqual(tests.calls, ["products/insights dotnet test", "products/insights/web npm run test"]);
});

test("Combined validation runs each native check in order", t => {
  const run = fixture(t, ["overlays", "insights"]);
  const result = run("validate", "both");
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.calls, [
    "products/overlays cargo fmt --all --check",
    "products/overlays cargo clippy --workspace --all-targets --locked -- -D warnings",
    "products/insights dotnet build --configuration Release",
    "products/insights/web npm run lint",
    "products/insights/web npm run format:check",
  ]);
});

test("Failure preserves the native exit code and stops before the next product", t => {
  const run = fixture(t, ["overlays", "insights"], "cargo test --workspace --locked");
  const result = run("test", "both");
  assert.equal(result.status, 17, result.stderr);
  assert.deepEqual(result.calls, ["products/overlays cargo test --workspace --locked"]);
});

test("Missing manifests stop both products before the first command", t => {
  for (const missing of ["overlays/Cargo.toml", "insights/global.json", "insights/web/package.json"]) {
    const run = fixture(t, ["overlays", "insights"], "", missing);
    const result = run("build", "both");
    assert.equal(result.status, 1);
    assert.ok(result.stderr.includes(missing));
    assert.deepEqual(result.calls, []);
  }
});

test("Backend failure skips the web build even with both tools installed", t => {
  const run = fixture(t, ["insights"], "dotnet build --configuration Release");
  const result = run("build", "insights");
  assert.equal(result.status, 17, result.stderr);
  assert.deepEqual(result.calls, ["products/insights dotnet build --configuration Release"]);
});

test("Invalid arguments print usage without starting native tools", t => {
  const run = fixture(t, ["overlays", "insights"]);
  for (const args of [[], ["build"], ["build", "constructor"], ["toString", "both"],
    ["build", "../overlays"], ["test", "insights", "extra"]]) {
    const result = run(...args);
    assert.equal(result.status, 2);
    assert.match(result.stderr, /Usage: node scripts\/product.mjs/);
    assert.deepEqual(result.calls, []);
  }
});

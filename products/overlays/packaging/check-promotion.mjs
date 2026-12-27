#!/usr/bin/env node
// Checks that the release `pack.mjs` built can be promoted: that fennec-promote accepts Velopack's
// real files, that an installed copy is then offered exactly that package, and that a driver can
// check the approval.
//
//   node packaging/check-promotion.mjs
//
// Every key is made for the run and deleted after it. It works in a scratch folder: it installs
// nothing, publishes nothing and leaves the packed files alone.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { ID, INSTALLER, PORTABLE, SUMS, release, root, sha256 } from "./packages.mjs";

const PROMOTE = path.join(root, "target", "release", "fennec-promote.exe");
const REHEARSAL = path.join(root, "target", "release", "update-rehearsal.exe");
const VERSION = readFileSync(path.join(root, "VERSION"), "utf8").trim();
const PACKAGE = `${ID}-${VERSION}-full.nupkg`;
const FILES = [INSTALLER, PORTABLE, PACKAGE, SUMS];

const step = text => console.log(`ok: ${text}`);

function main(scratch) {
  const at = name => path.join(scratch, name);
  const run = (command, args, options) => spawnSync(command, args, {
    cwd: scratch, encoding: "utf8", windowsHide: true, ...options,
  });
  const succeed = (command, args, options) => {
    const result = run(command, args, options);
    assert.equal(result.status, 0, `${args[0]}: ${result.error?.message ?? result.stderr}`);
    return result.stdout;
  };

  mkdirSync(at("release"));
  for (const file of FILES) copyFileSync(path.join(release, file), path.join(at("release"), file));
  for (const key of ["root.key", "promotion.key", "online.key"]) succeed(PROMOTE, ["make-key", key]);
  mkdirSync(at("safe"));
  copyFileSync(at("root.key"), at("safe/root.key"));
  succeed(PROMOTE, [
    "make-root", "--feed", "feed", "--root-key", "root.key", "--backup", "safe/root.key",
    "--promotion-key", "promotion.key.pub", "--online-key", "online.key.pub",
    "--reference", "release-key.txt",
  ]);
  copyFileSync(at("feed/metadata/1.root.json"), at("root.json"));
  // From here on nothing needs the root key.
  rmSync(at("root.key"));
  rmSync(at("safe"), { recursive: true });

  const feed = ["--feed", "feed", "--root", "root.json"];
  const promote = [
    "promote", VERSION, "--release", "release", ...feed, "--key", "promotion.key",
  ];
  const digest = sha256(path.join(release, PACKAGE));
  const refused = run(PROMOTE, promote);
  assert.notEqual(refused.status, 0, "it signed without an approval");
  assert.match(refused.stderr, new RegExp(digest));
  succeed(PROMOTE, [...promote, "--approve", digest]);
  step(`${VERSION} is promoted once the package is named, and not before`);

  succeed(PROMOTE, ["publish", ...feed, "--key", "online.key"]);
  assert.match(succeed(PROMOTE, ["check", ...feed]), new RegExp(`^${VERSION}  ${digest}$`, "m"));
  const pc = at("pc");
  const stage = ["stage", at("feed"), pc, at("install"), "0.0.1"];
  assert.equal(succeed(REHEARSAL, stage).trim(), VERSION);
  assert.equal(sha256(path.join(pc, "staged", PACKAGE)), digest);
  step("an older installed copy is offered exactly that package");

  const command = readFileSync(at("release/INSTALL.md"), "utf8")
    .split("\n").find(line => line.includes("ssh-keygen"));
  copyFileSync(at("release-key.txt"), at("release/release-key.txt"));
  const verify = () => run(
    "powershell", ["-NoProfile", "-NonInteractive", "-Command", `${command}; exit $LASTEXITCODE`],
    { cwd: at("release") },
  );
  assert.equal(verify().status, 0, "the approval's signature isn't believed");
  const approval = JSON.parse(readFileSync(at("release/release.json"), "utf8"));
  assert.deepEqual(
    approval.files.map(file => [file.name, file.sha256]),
    [INSTALLER, PORTABLE, PACKAGE].map(name => [name, sha256(path.join(release, name))]),
  );
  writeFileSync(at("release/release.json"), JSON.stringify({ ...approval, version: "9.9.9" }));
  assert.notEqual(verify().status, 0, "a changed approval is believed");
  step("a driver can check the approval with the instructions it comes with");
}

const missing = [PROMOTE, REHEARSAL, ...FILES.map(file => path.join(release, file))]
  .find(file => !existsSync(file));
if (missing) {
  console.error(`${missing} is missing. Build the release, then run node packaging/pack.mjs.`);
  process.exitCode = 1;
} else {
  const scratch = mkdtempSync(path.join(tmpdir(), "fennec-promotion-check-"));
  try {
    main(scratch);
    console.log("This release can be promoted.");
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  } finally {
    rmSync(scratch, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

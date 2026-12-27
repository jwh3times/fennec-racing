#!/usr/bin/env node
// Checks that the release `pack.mjs` built can be promoted: that fennec-promote accepts Velopack's
// real files, that an installed copy is then offered exactly that package, and that a driver can
// check who approved it.
//
//   node packaging/check-promotion.mjs
//
// Every key is made for the run and deleted after it. A release says whose approvals its copies
// believe, so its files are packed again to believe these keys. It works in a scratch folder: it
// installs nothing, publishes nothing and leaves the packed files alone.

import assert from "node:assert/strict";
import {
  copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import {
  CHECKED, FEED, ID, INSTALLER, PORTABLE, SOURCE, SUMS, release, root, sha256, writeSums,
} from "./packages.mjs";
import { run, step, succeed } from "./this-pc.mjs";
import { repack } from "./vpk.mjs";

const PROMOTE = path.join(root, "target", "release", "fennec-promote.exe");
const REHEARSAL = path.join(root, "target", "release", "update-rehearsal.exe");
const VERSION = readFileSync(path.join(root, "VERSION"), "utf8").trim();
const PACKAGE = `${ID}-${VERSION}-full.nupkg`;
const FILES = [INSTALLER, PORTABLE, PACKAGE, SUMS];

async function main(scratch) {
  const at = name => path.join(scratch, name);
  const here = { cwd: scratch };
  const promotion = args => succeed(PROMOTE, args, here);

  for (const key of ["root.key", "promotion.key", "online.key"]) promotion(["make-key", key]);
  mkdirSync(at("safe"));
  copyFileSync(at("root.key"), at("safe/root.key"));
  promotion([
    "make-root", "--feed", "feed", "--root-key", "root.key", "--backup", "safe/root.key",
    "--promotion-key", "promotion.key.pub", "--online-key", "online.key.pub",
    "--reference", "release-key.txt",
  ]);
  copyFileSync(at("feed/metadata/1.root.json"), at("root.json"));
  // From here on nothing needs the root key.
  rmSync(at("root.key"));
  rmSync(at("safe"), { recursive: true });

  const source = JSON.stringify({ feed: FEED, root: readFileSync(at("root.json"), "utf8") });
  const packed = await repack(at("packed"), VERSION, { [SOURCE]: source });
  writeSums(packed, VERSION);
  mkdirSync(at("release"));
  for (const file of FILES) copyFileSync(path.join(packed, file), at(`release/${file}`));

  const feed = ["--feed", "feed", "--root", "root.json"];
  const promote = [
    "promote", VERSION, "--release", "release", ...feed, "--key", "promotion.key",
  ];
  const approval = sha256(path.join(packed, SUMS));
  // This is about the signing, so it doesn't wait for check-update.mjs to pass.
  writeFileSync(at(`release/${CHECKED}`), `${approval}  ${SUMS}\n`);
  const refused = run(PROMOTE, promote, here);
  assert.notEqual(refused.status, 0, "it signed without an approval");
  assert.match(refused.stderr, new RegExp(approval));
  promotion([...promote, "--approve", approval]);
  step(`${VERSION} is promoted once its files are named, and not before`);

  const digest = sha256(path.join(packed, PACKAGE));
  promotion(["publish", ...feed, "--key", "online.key"]);
  assert.match(promotion(["check", ...feed]), new RegExp(`^${VERSION}  ${digest}$`, "m"));
  const pc = at("pc");
  const stage = ["stage", at("feed"), pc, at("install"), "0.0.1"];
  assert.equal(succeed(REHEARSAL, stage, here).trim(), VERSION);
  assert.equal(sha256(path.join(pc, "staged", PACKAGE)), digest);
  step("an older installed copy is offered exactly that package");

  const command = readFileSync(at("release/INSTALL.md"), "utf8")
    .split("\n").find(line => line.includes("ssh-keygen"));
  copyFileSync(at("release-key.txt"), at("release/release-key.txt"));
  const verify = () => run(
    "powershell", ["-NoProfile", "-NonInteractive", "-Command", `${command}; exit $LASTEXITCODE`],
    { cwd: at("release") },
  );
  assert.equal(verify().status, 0, "the description's signature isn't believed");
  const described = JSON.parse(readFileSync(at("release/release.json"), "utf8"));
  assert.deepEqual(
    described.files.map(file => [file.name, file.sha256]),
    [INSTALLER, PORTABLE, PACKAGE].map(name => [name, sha256(path.join(packed, name))]),
  );
  writeFileSync(at("release/release.json"), JSON.stringify({ ...described, version: "9.9.9" }));
  assert.notEqual(verify().status, 0, "a changed description is believed");
  step("a driver can check who approved it with the instructions it comes with");
}

const missing = [PROMOTE, REHEARSAL, path.join(release, PORTABLE)]
  .find(file => !existsSync(file));
if (missing) {
  console.error(`${missing} is missing. Build the release, then run node packaging/pack.mjs.`);
  process.exitCode = 1;
} else {
  const scratch = mkdtempSync(path.join(tmpdir(), "fennec-promotion-check-"));
  try {
    await main(scratch);
    console.log("Packed with the real root, this release can be promoted.");
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  } finally {
    rmSync(scratch, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

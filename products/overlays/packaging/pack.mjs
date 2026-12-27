#!/usr/bin/env node
// Packs the release build with Velopack: the per-user installer, the portable ZIP, the full
// package updates will use, and their checksums. Windows only.
//
//   cargo build --workspace --release --locked
//   node packaging/pack.mjs
//
// Needs the .NET SDK, for the `vpk` version pinned in dotnet-tools.json. Dependabot doesn't watch
// that pin, so check it by hand. Everything is written to target/packaging/. Nothing is signed or
// published.

import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";

import { notices } from "./notices.mjs";
import {
  APP, CLI, DOCUMENTS, FEED, ID, INSTALLER, NOTICES, PORTABLE, ROOT, SOURCE, SUMS, packaging,
  release, root, sha256,
} from "./packages.mjs";
import { vpkPack } from "./vpk.mjs";

const app = path.join(packaging, "app");

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, ...options });
  if (result.status !== 0) {
    const why = result.error?.message ?? result.stderr ?? "";
    throw new Error(`${command} ${args[0]} failed (${result.status}). ${why}`.trim());
  }
  return result.stdout;
}

/** Checks a built program is this version, and starts on a PC with nothing else installed. */
function checkProgram(built, version) {
  if (!existsSync(built)) throw new Error(`${built} is missing. Build the release first.`);
  const reported = run(built, ["--version"]).trim();
  const expected = `${path.parse(built).name} ${version}`;
  if (reported !== expected) {
    throw new Error(`${built} reports "${reported}", not "${expected}". Build it again.`);
  }
  const runtime = /(vcruntime|msvcp)\d+\w*\.dll/i.exec(readFileSync(built, "latin1"));
  if (runtime) {
    throw new Error(
      `${built} needs ${runtime[0]}, which many PCs don't have. Build it from products/overlays, ` +
      "where .cargo/config.toml links the C runtime in.",
    );
  }
}

function pack() {
  const version = readFileSync(path.join(root, "VERSION"), "utf8").trim();
  rmSync(packaging, { recursive: true, force: true });
  mkdirSync(app, { recursive: true });

  for (const program of [APP, CLI]) {
    const built = path.join(root, "target", "release", program);
    checkProgram(built, version);
    copyFileSync(built, path.join(app, program));
  }
  for (const [name, file] of Object.entries(DOCUMENTS)) copyFileSync(file, path.join(app, name));
  writeFileSync(path.join(app, NOTICES), notices());

  if (existsSync(ROOT)) {
    const source = { feed: FEED, root: readFileSync(ROOT, "utf8") };
    writeFileSync(path.join(app, SOURCE), JSON.stringify(source));
  } else {
    console.warn(`${ROOT} doesn't exist, so this build can't update itself or be promoted.`);
  }

  run("dotnet", ["tool", "restore"], { cwd: import.meta.dirname, stdio: "inherit" });
  run("dotnet", vpkPack(app, version, release), { cwd: import.meta.dirname, stdio: "inherit" });

  const sums = [INSTALLER, PORTABLE, `${ID}-${version}-full.nupkg`]
    .map(file => `${sha256(path.join(release, file))}  ${file}\n`)
    .join("");
  writeFileSync(path.join(release, SUMS), sums);
  console.log(`\nPacked ${version} in ${release}:\n${sums}`);
}

try {
  pack();
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}

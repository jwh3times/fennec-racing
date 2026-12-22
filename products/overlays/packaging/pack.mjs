#!/usr/bin/env node
// Packs the release build with Velopack: the per-user installer, the portable ZIP, the full
// package updates will use, and their checksums. Windows only.
//
//   cargo build --workspace --release --locked
//   node packaging/pack.mjs
//
// Needs the .NET SDK, for the `vpk` version pinned in dotnet-tools.json. Everything is written to
// target/packaging/. Nothing is signed or published.

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const packaging = path.join(root, "target", "packaging");
const app = path.join(packaging, "app");
const release = path.join(packaging, "release");

// Permanent: an installed copy only ever updates to packages with the same ID.
const ID = "FennecRacing.Overlays";
const PROGRAMS = ["fennec-overlays.exe", "fennec-cli.exe"];

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, ...options });
  if (result.status !== 0) {
    const why = result.error?.message ?? result.stderr ?? "";
    throw new Error(`${command} ${args[0]} failed (${result.status}). ${why}`.trim());
  }
  return result.stdout;
}

function pack() {
  const version = readFileSync(path.join(root, "VERSION"), "utf8").trim();
  rmSync(packaging, { recursive: true, force: true });
  mkdirSync(app, { recursive: true });

  for (const program of PROGRAMS) {
    const built = path.join(root, "target", "release", program);
    if (!existsSync(built)) throw new Error(`${built} is missing. Build the release first.`);
    const reported = run(built, ["--version"]).trim();
    const expected = `${path.parse(program).name} ${version}`;
    if (reported !== expected) {
      throw new Error(`${program} reports "${reported}", not "${expected}". Build it again.`);
    }
    copyFileSync(built, path.join(app, program));
  }
  for (const file of ["LICENSE", "README.md"]) {
    copyFileSync(path.join(root, file), path.join(app, file));
  }

  const vpk = { cwd: import.meta.dirname, stdio: "inherit" };
  run("dotnet", ["tool", "restore"], vpk);
  run("dotnet", [
    "vpk", "--yes", "--skip-updates", "--legacyConsole", "pack",
    "--packId", ID,
    "--packVersion", version,
    "--packTitle", "Fennec Overlays",
    "--packAuthors", "Fennec Racing",
    "--packDir", app,
    "--mainExe", PROGRAMS[0],
    "--icon", path.join(root, "assets", "brand", "favicon.ico"),
    "--runtime", "win-x64",
    // Updates use full packages only.
    "--delta", "None",
    "--outputDir", release,
  ], vpk);

  const files = [
    `${ID}-win-Setup.exe`,
    `${ID}-win-Portable.zip`,
    `${ID}-${version}-full.nupkg`,
  ];
  const sums = files.map(file => {
    const hash = createHash("sha256").update(readFileSync(path.join(release, file)));
    return `${hash.digest("hex")}  ${file}\n`;
  });
  writeFileSync(path.join(release, "SHA256SUMS.txt"), sums.join(""));
  console.log(`\nPacked ${version} in ${release}:\n${sums.join("")}`);
}

try {
  pack();
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}

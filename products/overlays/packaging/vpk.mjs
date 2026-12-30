// How Velopack packs Fennec Overlays, for the release and for the update check.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";

import { overlaysIcon } from "./icon.mjs";
import { APP, ID, PORTABLE, TITLE, release } from "./packages.mjs";
import { unzip } from "./this-pc.mjs";

/** The `dotnet` arguments that pack `folder` as `version`. Run them from this folder. */
export function vpkPack(folder, version, output) {
  const icon = overlaysIcon();
  assert(readFileSync(path.join(folder, APP)).includes(icon),
    "Build the app with FENNEC_BRAND_KIT before packing it.");
  const iconPath = path.join(path.dirname(folder), "overlays.ico");
  writeFileSync(iconPath, icon);
  return [
    "vpk", "--yes", "--skip-updates", "--legacyConsole", "pack",
    "--packId", ID,
    "--packVersion", version,
    "--packTitle", TITLE,
    "--packAuthors", "Fennec Racing",
    "--packDir", folder,
    "--mainExe", APP,
    "--icon", iconPath,
    "--runtime", "win-x64",
    // Updates use full packages only.
    "--delta", "None",
    "--outputDir", output,
  ];
}

/**
 * Packs the release's files again in a new folder, as `version`, with some of the app's files
 * added or replaced. Returns the folder the packages are in.
 */
export async function repack(folder, version, files) {
  const unpacked = path.join(folder, "portable");
  mkdirSync(unpacked, { recursive: true });
  unzip(path.join(release, PORTABLE), unpacked);
  const app = path.join(unpacked, "current");
  rmSync(path.join(app, "sq.version"));
  for (const [name, contents] of Object.entries(files)) {
    writeFileSync(path.join(app, name), contents);
  }
  const output = path.join(folder, "release");
  const packing = spawn("dotnet", vpkPack(app, version, output), {
    cwd: import.meta.dirname, stdio: ["ignore", "ignore", "inherit"], windowsHide: true,
  });
  const [status] = await once(packing, "close");
  assert.equal(status, 0, `vpk couldn't pack ${folder}`);
  return output;
}

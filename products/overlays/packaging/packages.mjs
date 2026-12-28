// What `pack.mjs` makes, and the `check-*.mjs` scripts check.

import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

export const root = path.resolve(import.meta.dirname, "..");
export const packaging = path.join(root, "target", "packaging");
export const release = path.join(packaging, "release");

/** The maintainer's program, and the one that plays the feed and the app. Neither ships. */
export const PROMOTE = path.join(root, "target", "release", "fennec-promote.exe");
export const REHEARSAL = path.join(root, "target", "release", "update-rehearsal.exe");

// Permanent: an installed copy only ever updates to packages with the same ID.
export const ID = "FennecRacing.Overlays";
export const TITLE = "Fennec Overlays";
export const APP = "fennec-overlays.exe";
export const CLI = "fennec-cli.exe";

export const INSTALLER = `${ID}-win-Setup.exe`;
export const PORTABLE = `${ID}-win-Portable.zip`;
export const SUMS = "SHA256SUMS.txt";
/** What `check-update.mjs` leaves beside the files it passed, for `fennec-promote`. */
export const CHECKED = "UPDATE-CHECK.txt";

/** The feed installed copies read, and the file beside the app that says so. */
export const FEED = "https://updates.fennecracing.com/overlays/";
export const SOURCE = "update-feed.json";
/** The root that says whose approvals to believe. It doesn't exist before the launch. */
export const ROOT = path.join(root, "data", "root.json");

/** The licenses of what the programs are built with, which `pack.mjs` gathers. */
export const NOTICES = "THIRD-PARTY-NOTICES.txt";

/** Writes the checksums of a release's three files beside them, and returns them. */
export function writeSums(folder, version) {
  const sums = [INSTALLER, PORTABLE, `${ID}-${version}-full.nupkg`]
    .map(file => `${sha256(path.join(folder, file))}  ${file}\n`)
    .join("");
  writeFileSync(path.join(folder, SUMS), sums);
  return sums;
}

/** The files packed beside the programs, by the name each has there. */
export const DOCUMENTS = {
  "LICENSE": path.join(root, "LICENSE"),
  "README.md": path.join(root, "README.md"),
  "VELOPACK-LICENSE.txt": path.join(import.meta.dirname, "VELOPACK-LICENSE.txt"),
};

export function sha256(file) {
  return createHash("sha256").update(readFileSync(file)).digest("hex");
}

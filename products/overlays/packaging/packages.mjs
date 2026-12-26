// What `pack.mjs` makes, and `check-installer.mjs` and `check-update.mjs` check.

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import path from "node:path";

export const root = path.resolve(import.meta.dirname, "..");
export const packaging = path.join(root, "target", "packaging");
export const release = path.join(packaging, "release");

// Permanent: an installed copy only ever updates to packages with the same ID.
export const ID = "FennecRacing.Overlays";
export const TITLE = "Fennec Overlays";
export const APP = "fennec-overlays.exe";
export const CLI = "fennec-cli.exe";

export const INSTALLER = `${ID}-win-Setup.exe`;
export const PORTABLE = `${ID}-win-Portable.zip`;
export const SUMS = "SHA256SUMS.txt";

/** The files packed beside the programs, by the name each has there. */
export const DOCUMENTS = {
  "LICENSE": path.join(root, "LICENSE"),
  "README.md": path.join(root, "README.md"),
  "VELOPACK-LICENSE.txt": path.join(import.meta.dirname, "VELOPACK-LICENSE.txt"),
};

export function sha256(file) {
  return createHash("sha256").update(readFileSync(file)).digest("hex");
}

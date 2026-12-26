// How Velopack packs Fennec Overlays, for the release and for the update check.

import path from "node:path";

import { APP, ID, TITLE, root } from "./packages.mjs";

/** The `dotnet` arguments that pack `folder` as `version`. Run them from this folder. */
export function vpkPack(folder, version, output, ...options) {
  return [
    "vpk", "--yes", "--skip-updates", "--legacyConsole", "pack",
    "--packId", ID,
    "--packVersion", version,
    "--packTitle", TITLE,
    "--packAuthors", "Fennec Racing",
    "--packDir", folder,
    "--mainExe", APP,
    "--icon", path.join(root, "assets", "brand", "favicon.ico"),
    "--runtime", "win-x64",
    // Updates use full packages only.
    "--delta", "None",
    "--outputDir", output,
    ...options,
  ];
}

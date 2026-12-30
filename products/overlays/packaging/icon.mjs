import { writeFileSync } from "node:fs";
import { readVerified, withVerifiedKit } from "../../../scripts/brand.mjs";

// Use the kit's exact ICO, including the hand-drawn 16 and 20 pixel frames.
export function overlaysIcon() {
  const archive = process.env.FENNEC_BRAND_KIT;
  if (!archive) {
    throw new Error("Set FENNEC_BRAND_KIT to the approved ZIP's absolute path.");
  }
  return withVerifiedKit(archive, directory => readVerified(directory, "icons/overlays/favicon.ico"));
}

if (import.meta.main) writeFileSync(process.argv[2], overlaysIcon());

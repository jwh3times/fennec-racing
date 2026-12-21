// Local publication target for isolated migration rehearsals. No network or credentials.
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, renameSync, writeFileSync } from "node:fs";
import path from "node:path";

const common = execFileSync("git", ["rev-parse", "--path-format=absolute", "--git-common-dir"],
  { encoding: "utf8" }).trim();
const root = path.join(common, "rehearsal");
const staged = r => path.join(root, "staged", r.tag, r.sha);
const output = (r, name) => path.join(root, "published", r.tag, name);

function store(release, name, body) {
  const destination = output(release, name);
  mkdirSync(path.dirname(destination), { recursive: true });
  const temporary = path.join(root, release.product + ".upload");
  if (body === undefined) copyFileSync(path.join(staged(release), name), temporary);
  else writeFileSync(temporary, body);
  renameSync(temporary, destination);
}

export const overlays = {
  assets(release) {
    const files = readdirSync(staged(release), { withFileTypes: true });
    if (!files.length || files.some(f => !f.isFile() || /^(CHANGELOG\.md|deployment\.json)$/i.test(f.name))) {
      throw new Error("Expected staged product files for " + release.tag);
    }
    return files.map(f => f.name);
  },
  has: (release, name) => existsSync(output(release, name)),
  upload: store,
};

export const insights = {
  ...overlays,
  deployed: release => existsSync(output(release, "deployment.json")),
  deploy: release => store(release, "deployment.json",
    JSON.stringify({ version: release.version, sha: release.sha })),
};

// Local publication target for isolated migration rehearsals. No network or credentials.
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { ID, INSTALLER, PORTABLE, sha256 } from "../products/overlays/packaging/packages.mjs";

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

// Promotion is a separate, explicit step. Publishing a prerelease never moves these links.
function verify(tag, reference, directory) {
  if (!/^overlays\/v\d+\.\d+\.\d+$/.test(tag)) throw new Error("Expected an Overlays tag");
  const folder = path.join(directory, "published", tag);
  const description = readFileSync(path.join(folder, "release.json"));
  const signature = readFileSync(path.join(folder, "release.json.sig"));
  const match = readFileSync(reference, "utf8").trim().match(/^(fennec-racing ssh-ed25519 [A-Za-z0-9+/]{68})(?: [^\r\n]*)?$/);
  if (!match) throw new Error("Expected an independent Overlays release key");
  const key = match[1] + "\n";
  // Verify exactly the bytes the site will serve. Never publish key comments.
  const scratch = mkdtempSync(path.join(tmpdir(), "verify-download-"));
  try {
    writeFileSync(path.join(scratch, "key"), key);
    writeFileSync(path.join(scratch, "signature"), signature);
    execFileSync("ssh-keygen", [
      "-Y", "verify", "-f", "key", "-I", "fennec-racing", "-n", "fennec-overlays-release",
      "-s", "signature",
    ], { cwd: scratch, input: description });
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
  const release = JSON.parse(description);
  const repository = "https://github.com/jwh3times/fennec-racing";
  if (release.repository !== repository || release.product !== "overlays" || release.package !== ID ||
      release.tag !== tag || release.version !== tag.slice("overlays/v".length) ||
      release.channel !== "win" || release.os !== "windows" || release.arch !== "x86_64") {
    throw new Error("Unexpected Overlays release for " + tag);
  }
  const base = repository + "/releases/download/" + tag + "/";
  const expected = { installer: INSTALLER, portable: PORTABLE, package: ID + "-" + release.version + "-full.nupkg" };
  let sums = "";
  if (release.files.length !== 3) throw new Error("Expected three artifacts");
  for (const [kind, name] of Object.entries(expected)) {
    const file = release.files.find(entry => entry.kind === kind);
    const local = path.join(folder, name);
    const stat = lstatSync(local);
    if (file?.name !== name || file.url !== base + name || !stat.isFile() ||
        file.size !== stat.size || file.sha256 !== sha256(local)) {
      throw new Error("Unverified " + kind + " for " + tag);
    }
    sums += file.sha256 + "  " + name + "\n";
  }
  const links = { tag, installer: base + INSTALLER, portable: base + PORTABLE };
  const pin = path.join(directory, "verified-" + release.version + ".txt");
  return { links, pin, sums, description, signature, key, version: release.version };
}

function checkPin({ pin, sums, links }) {
  if (readFileSync(pin, "utf8") !== sums) throw new Error("Changed artifacts for " + links.tag);
}

export function selectedDownloads(reference, directory = root) {
  const { tag } = JSON.parse(readFileSync(path.join(directory, "downloads.json")));
  const verified = verify(tag, reference, directory);
  checkPin(verified);
  return verified;
}

function downloads(tag, reference) {
  const verified = verify(tag, reference, root);
  const { links, pin, sums } = verified;
  // Keep the first approved bytes for every tag, independent of signing key and date.
  const pointer = path.join(root, "downloads.json");
  // Rolling back the pointer must never roll back the record of the newest approval.
  const newest = path.join(root, "newest-version.txt");
  const previous = existsSync(pointer) || existsSync(newest) ? readFileSync(newest, "utf8") : null;
  const advance = previous === null || previous.localeCompare(verified.version, "en", { numeric: true }) < 0;
  if (advance && !existsSync(pin)) writeFileSync(pin, sums, { flag: "wx" });
  checkPin(verified);
  const temporary = path.join(root, randomUUID() + ".json");
  if (advance) {
    writeFileSync(temporary, verified.version);
    renameSync(temporary, newest);
  }
  writeFileSync(temporary, JSON.stringify(links));
  renameSync(temporary, pointer);
}

if (import.meta.main) {
  const [command, tag, reference] = process.argv.slice(2);
  if (command !== "downloads" || !reference) throw new Error("Expected downloads <tag> <release-key.txt>");
  downloads(tag, reference);
}

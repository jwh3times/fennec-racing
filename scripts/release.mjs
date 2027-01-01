import { execFileSync } from "node:child_process";
import { mkdirSync, rmdirSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { isFragmentPath, parseFragment } from "./check-changelog.mjs";
import { computeNextVersion } from "./next-version.mjs";
import { brandInput, privacyContract } from "./ci.mjs";
import { mergeCategories, prTitleEntry, renderSection } from "./stamp-changelog.mjs";

const products = ["overlays", "insights"];
// Last unified-gate merge, after both snapshot imports.
const baseline = "c6f9bb36f26f606747e9c0dfdbaf173a9cee7d22";
function repository(cwd) {
  return (...args) => execFileSync("git", args, { cwd, encoding: "utf8" }).trimEnd();
}

function changes(git, parent, sha) {
  const fields = git("diff", "--name-status", "--no-renames", "-z", parent, sha, "--").split("\0");
  const files = new Map();
  for (let i = 0; i < fields.length - 1; i += 2) files.set(fields[i + 1], fields[i]);
  return files;
}

const manifest = /\/(Cargo\.(toml|lock)|package(-lock)?\.json|Directory\.Packages\.props|[^/]+\.csproj|([^/]+\.)?Dockerfile)$/;

function dependencyManifest(file) {
  return file === "products/insights/docker-compose.yml" || manifest.test(file);
}

function entries(git, parent, sha, dependency) {
  const files = changes(git, parent, sha);
  const paths = [...files.keys()];
  const brand = paths.some(brandInput);
  const consumers = brand ? JSON.parse(git("show", sha + ":assets/brand/kit.json")).consumers : [];
  const result = new Map();
  for (const product of products) {
    const prefix = `products/${product}/`;
    const local = paths.filter(file => file.startsWith(prefix));
    const sources = local.filter(file => file === privacyContract ||
      (!file.endsWith(".md") && !file.startsWith(prefix + "docs/") && !file.startsWith(prefix + "changelog.d/")));
    const affected = consumers.includes(product) || sources.length > 0;
    const fragments = local.filter(file => files.get(file) === "A" && isFragmentPath(file.slice(prefix.length)));
    if (!affected) {
      if (fragments.length) throw new Error("Fragment for unaffected " + product);
      continue;
    }
    const parsed = fragments.map(file => {
      const { errors, categories } = parseFragment(git("show", sha + ":" + file));
      if (errors.length || !categories.size) throw new Error("Invalid fragment " + file + ": " + errors.join(" "));
      return categories;
    });
    if (!parsed.length) {
      if (consumers.includes(product) || !sources.every(dependencyManifest) || !dependency()) {
        throw new Error(product + " needs a fragment");
      }
      const title = prTitleEntry(git("log", "-1", "--format=%B", sha));
      parsed.push(new Map([["Changed", [title]]]));
    }
    const file = prefix + "release-line";
    const line = files.has(file) ? git("show", sha + ":" + file) : undefined;
    result.set(product, { categories: mergeCategories(parsed), line });
  }
  return result;
}

function nextVersion(releases, product, line) {
  const tags = releases.filter(r => r.product === product).map(r => "v" + r.version);
  const previous = tags.at(-1)?.slice(1).split(".").slice(0, 2).join(".") ?? "0.1";
  if (line !== undefined) {
    const [major, minor] = line.split(".").map(Number);
    const [oldMajor, oldMinor] = previous.split(".").map(Number);
    if ((!tags.length && line !== "0.1") || major < oldMajor ||
        (major === oldMajor && minor < oldMinor)) {
      throw new Error("Invalid release line for " + product + ": " + line);
    }
  }
  return computeNextVersion((line ?? previous) + ".0", tags);
}

function history(git, base, isDependency, head = "HEAD") {
  const commits = git("rev-list", "--first-parent", head).split("\n");
  const end = commits.indexOf(base);
  if (end < 0) throw new Error("Baseline outside first-parent history");
  const releases = [];
  for (let i = end - 1; i >= 0; i--) {
    const sha = commits[i];
    const changes = entries(git, commits[i + 1], sha, () => isDependency(sha));
    for (const [product, { categories, line }] of changes) {
      const version = nextVersion(releases, product, line);
      const date = git("log", "-1", "--format=%cs", sha);
      const notes = renderSection({ version, date, categories });
      releases.push({ product, sha, version, tag: product + "/v" + version, notes });
    }
  }
  return releases;
}

async function deliver(target, releases) {
  for (const release of releases) {
    const files = await target.assets(release);
    for (const name of ["CHANGELOG.md", ...files]) {
      if (!await target.has(release, name)) {
        await target.upload(release, name, name === "CHANGELOG.md" ? release.notes : undefined);
      }
    }
    if (release.product === "insights" && !await target.deployed(release)) {
      await target.deploy(release);
    }
  }
}

// Reconcile the whole ledger, including already tagged but incomplete releases.
export async function publish(cwd, base, dependencies, publishers) {
  const git = repository(cwd);
  const lock = path.join(git("rev-parse", "--path-format=absolute", "--git-common-dir"), "release.lock");
  mkdirSync(lock);
  try {
    const releases = history(git, base, sha => dependencies.includes(sha));
    const pending = new Map(releases.map(r => [r.tag, r.sha]));
    for (const tag of git("tag", "--list", "overlays/v*", "insights/v*").split("\n")) {
      if (!/\/v\d+\.\d+\.\d+$/.test(tag)) continue;
      if (!pending.has(tag)) throw new Error("Unexpected tag " + tag);
      if (git("rev-parse", "refs/tags/" + tag + "^{}") !== pending.get(tag)) {
        throw new Error("Conflicting tag " + tag);
      }
      pending.delete(tag);
    }
    for (const [tag, sha] of pending) {
      git("tag", "-a", tag, sha, "-m", "Release " + tag);
    }
    const outcomes = await Promise.allSettled(products.map(product =>
      deliver(publishers[product], releases.filter(r => r.product === product))));
    for (const outcome of outcomes) if (outcome.status === "rejected") throw outcome.reason;
  } finally {
    rmdirSync(lock);
  }
}

// Only ask GitHub when the coordinator needs the dependency-only exception.
function mergedByDependabot(sha) {
  const pulls = JSON.parse(execFileSync("gh", ["api",
    "repos/jwh3times/fennec-racing/commits/" + sha + "/pulls"], { encoding: "utf8" }));
  return pulls.some(pr => pr.merged_at && pr.merge_commit_sha === sha &&
    pr.base.ref === "main" && pr.user.login === "dependabot[bot]");
}

if (import.meta.main) {
  const git = repository(process.cwd());
  const [command, base = baseline, ...args] = process.argv.slice(2);
  if (command === "check") {
    const [head, author, start = baseline] = args;
    const candidate = entries(git, git("merge-base", base, head), head, () => author === "dependabot[bot]");
    // Only reconstruct lines here. Publication independently verifies the dependency list.
    for (const [product, { line }] of candidate) {
      if (line === undefined) continue;
      const prior = history(git, start, () => true, base);
      nextVersion(prior, product, line);
    }
  } else if (command === "insights") {
    const head = git("rev-parse", "HEAD");
    const release = history(git, base, mergedByDependabot).find(r => r.sha === head && r.product === "insights");
    if (release) console.log("version=" + release.version + "\nsha=" + head);
  } else if (command === "plan") {
    console.log(JSON.stringify(history(git, base, sha => args.includes(sha))));
  } else if (command === "publish") {
    const [adapter, ...dependencies] = args;
    await publish(process.cwd(), base, dependencies, await import(pathToFileURL(adapter)));
  } else throw new Error("Expected check, insights, plan or publish");
}

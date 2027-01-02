#!/usr/bin/env node
// CI's `overlays` job checks that VERSION matches [workspace.package].version in Cargo.toml.
// Run these commands from `products/overlays/`.
//
//   node scripts/check-cargo-version.mjs                  # fails when the two differ
//   node scripts/check-cargo-version.mjs --set <x.y.z>    # writes <x.y.z> to both
//
// Until an Overlays release workflow automates these steps, run `--set` by hand with the full
// version, then run `cargo update --workspace` to refresh the workspace versions in Cargo.lock.
// The suite's scripts/release.mjs reads major.minor changes from products/overlays/release-line.

import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

export const repositoryRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;

// The span of the `version = "..."` value inside `[workspace.package]`, or null when the section
// or its version key is absent. Offsets index into `toml` as given, so a replacement keeps every
// other byte (line endings included) as it was.
export function findWorkspaceVersion(toml) {
  const header = /^\[workspace\.package\][ \t]*$/m.exec(toml);
  if (!header) return null;
  const start = header.index + header[0].length;
  const next = /^\[/m.exec(toml.slice(start));
  const body = toml.slice(start, next ? start + next.index : undefined);
  const key = /^version[ \t]*=[ \t]*"([^"\r\n]*)"/m.exec(body);
  if (!key) return null;
  const valueStart = start + key.index + key[0].indexOf('"') + 1;
  return { value: key[1], start: valueStart, end: valueStart + key[1].length };
}

export function setWorkspaceVersion(toml, version) {
  const found = findWorkspaceVersion(toml);
  if (!found) throw new Error("Cargo.toml has no version in [workspace.package].");
  return toml.slice(0, found.start) + version + toml.slice(found.end);
}

export function check(root = repositoryRoot) {
  const declared = readFileSync(path.join(root, "VERSION"), "utf8").trim();
  const found = findWorkspaceVersion(readFileSync(path.join(root, "Cargo.toml"), "utf8"));
  if (!found) return { ok: false, message: "Cargo.toml has no version in [workspace.package]." };
  if (found.value !== declared) {
    return {
      ok: false,
      message:
        `Cargo.toml's workspace version is ${found.value}, but VERSION is ${declared}. ` +
        `Run: node scripts/check-cargo-version.mjs --set ${declared} && cargo update --workspace`,
    };
  }
  return { ok: true, message: `Cargo.toml's workspace version matches VERSION (${declared}).` };
}

export function set(version, root = repositoryRoot) {
  if (!SEMVER.test(version)) throw new Error(`"${version}" is not a plain major.minor.build SemVer.`);
  const cargo = path.join(root, "Cargo.toml");
  writeFileSync(cargo, setWorkspaceVersion(readFileSync(cargo, "utf8"), version));
  writeFileSync(path.join(root, "VERSION"), `${version}\n`);
}

export function main(argv, root = repositoryRoot) {
  if (argv[0] === "--set") {
    if (argv.length !== 2) throw new Error("Usage: node scripts/check-cargo-version.mjs --set <x.y.z>");
    set(argv[1], root);
    console.log(`VERSION and Cargo.toml's workspace version are now ${argv[1]}.`);
    return 0;
  }
  if (argv.length > 0) throw new Error(`Unknown arguments: ${argv.join(" ")}`);
  const result = check(root);
  (result.ok ? console.log : console.error)(result.message);
  return result.ok ? 0 : 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}

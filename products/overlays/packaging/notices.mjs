// The licenses of the crates built into the programs we ship, which their authors ask to go with
// every copy.

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import path from "node:path";

import { APP, CLI, root } from "./packages.mjs";

/** The packages that make the programs we ship. */
const PROGRAMS = [APP, CLI].map(program => path.parse(program).name);

/** Libraries in other languages that a crate carries, with licenses of their own. */
const INSIDE = ["aws-lc", "zstd"];

function metadata() {
  const result = spawnSync("cargo", [
    "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc",
  ], { cwd: root, encoding: "utf8", windowsHide: true, maxBuffer: 1 << 28 });
  if (result.status !== 0) throw new Error(`cargo metadata failed. ${result.stderr}`);
  return JSON.parse(result.stdout);
}

/** Every crate from elsewhere that the programs are built from, build tools left out. */
function crates() {
  const { packages, resolve } = metadata();
  const nodes = new Map(resolve.nodes.map(node => [node.id, node]));
  const found = new Set();
  const waiting = packages.filter(each => PROGRAMS.includes(each.name)).map(each => each.id);
  while (waiting.length > 0) {
    const id = waiting.pop();
    if (found.has(id)) continue;
    found.add(id);
    for (const { pkg, dep_kinds: kinds } of nodes.get(id).deps) {
      if (kinds.some(({ kind }) => kind === null)) waiting.push(pkg);
    }
  }
  return packages.filter(each => found.has(each.id) && each.source);
}

function licenseFiles(crate) {
  const folder = path.dirname(crate.manifest_path);
  return [folder, ...INSIDE.map(name => path.join(folder, name))]
    .filter(existsSync)
    .flatMap(where => readdirSync(where, { withFileTypes: true })
      .filter(file => file.isFile() && /^(licen[cs]e|copying|notice|unlicense)/i.test(file.name))
      .map(file => path.join(where, file.name)));
}

/** The text of the notices. The crates that share a license's exact text share its entry. */
export function notices() {
  const texts = new Map();
  const lines = [];
  for (const crate of crates()) {
    const name = `${crate.name} ${crate.version}`;
    if (!crate.license) throw new Error(`${name} doesn't say what its license is.`);
    lines.push(`${name}: ${crate.license}. ${crate.repository ?? ""}`.trim());
    for (const file of licenseFiles(crate)) {
      const text = readFileSync(file, "utf8").replaceAll("\r\n", "\n").trim();
      texts.set(text, [...(texts.get(text) ?? []), name]);
    }
  }
  const rule = "=".repeat(80);
  return [
    "Fennec Overlays is built with the crates below, each under the license it names. The full",
    "texts follow, as their authors ship them.",
    "",
    ...lines.sort(),
    ...[...texts].flatMap(([text, names]) => [
      "", rule, [...new Set(names)].sort().join(", "), rule, "", text,
    ]),
    "",
  ].join("\n");
}

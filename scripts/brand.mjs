import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import kit from "../assets/brand/kit.json" with { type: "json" };

function digest(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function writeTree(output, files) {
  // Refuse to overlay a stale bundle or replace unrelated files.
  mkdirSync(output);
  for (const [name, bytes] of files) {
    const file = path.join(output, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, bytes, { flag: "wx" });
  }
}

function verified(name, bytes) {
  if (digest(bytes) !== kit.files[name]) throw new Error(`asset drift: ${name}`);
  return bytes;
}

export function readVerified(directory, name) {
  return verified(name, readFileSync(path.join(directory, name)));
}

function generated(name) {
  return name.endsWith(".ico") || name === "tokens.css";
}

export function withVerifiedKit(input, consume) {
  const archive = readFileSync(input);
  if (digest(archive) !== kit.archiveSha256) throw new Error("archive SHA-256 mismatch");
  const temp = mkdtempSync(path.join(tmpdir(), "pursuit-"));
  try {
    // Extract only after verifying the exact bytes supplied to the unpacker.
    writeFileSync(path.join(temp, "kit.zip"), archive);
    const windows = process.platform === "win32";
    // Git Bash puts GNU tar ahead of Windows' ZIP-capable bsdtar.
    const extractor = windows ? path.join(process.env.SystemRoot, "System32", "tar.exe") : "unzip";
    execFileSync(extractor, windows ? ["-xf", "kit.zip"] : ["-q", "kit.zip"],
      { cwd: temp, windowsHide: true });
    return consume(path.join(temp, "Kit"));
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

function importKit(input, output) {
  withVerifiedKit(input, (directory) => {
    const files = new Map();
    for (const name of Object.keys(kit.files)) {
      const bytes = readVerified(directory, name);
      if (!generated(name)) files.set(name, bytes);
    }
    writeTree(output, files);
  });
}

// Preserve the pixel cuts. Windows ICO entries contain the original PNG bytes.
function makeIcon(files, product) {
  const sizes = [16, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256];
  const header = Buffer.alloc(6 + sizes.length * 16);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(sizes.length, 4);
  let offset = header.length;
  const frames = sizes.map((size, index) => {
    const frame = files.get(`icons/${product}/${size}.png`);
    const entry = 6 + index * 16;
    header[entry] = header[entry + 1] = size === 256 ? 0 : size;
    header.writeUInt16LE(1, entry + 4);
    header.writeUInt16LE(32, entry + 6);
    header.writeUInt32LE(frame.length, entry + 8);
    header.writeUInt32LE(offset, entry + 12);
    offset += frame.length;
    return frame;
  });
  return Buffer.concat([header, ...frames]);
}

function makeStyles(tokens) {
  const keys = ["background", "surface", "text", "secondary", "suiteMark", "brand", "insights", "overlays", "onAccent"];
  function theme(selector, colors) {
    const properties = keys.map((key) =>
      `  --fr-${key === "suiteMark" ? "suite-mark" : key}: ${colors[key]};`);
    return [selector + " {", ...properties, "}", ""].join("\n");
  }
  return theme(":root", tokens.dark) + theme('[data-theme="light"]', tokens.light) + "\n";
}

function build(source) {
  const files = new Map();
  for (const name of Object.keys(kit.files)) {
    if (generated(name)) continue;
    files.set(name, readVerified(source, name));
  }
  for (const product of ["master", "insights", "overlays"]) {
    const name = `icons/${product}/favicon.ico`;
    files.set(name, verified(name, makeIcon(files, product)));
  }
  files.set("tokens.css", verified("tokens.css", makeStyles(JSON.parse(files.get("tokens.json")))));
  return files;
}

function check(directory) {
  const missing = new Set(Object.keys(kit.files));
  function visit(prefix) {
    for (const entry of readdirSync(path.join(directory, prefix), { withFileTypes: true })) {
      const name = prefix + entry.name;
      if (entry.isDirectory()) {
        visit(name + "/");
      } else {
        if (!entry.isFile() || !missing.delete(name)) throw new Error(`unexpected: ${name}`);
        readVerified(directory, name);
      }
    }
  }
  visit("");
  if (missing.size) throw new Error(`missing: ${[...missing].join(", ")}`);
  console.log(`Verified ${Object.keys(kit.files).length} brand files.`);
}

function main([command, first, second, ...extra]) {
  if (first && !extra.length) {
    if (command === "--import" && second) return importKit(first, second);
    if (command === "--build" && second) return writeTree(second, build(first));
    if (command === "--check" && !second) return check(first);
  }
  throw new Error("expected --import ZIP NEW_SOURCE, --build SOURCE NEW_BUNDLE or --check BUNDLE");
}

try {
  if (import.meta.main) main(process.argv.slice(2));
} catch (error) {
  console.error(`brand: ${error.message}`);
  process.exitCode = 1;
}

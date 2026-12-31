import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { vpkPack } from "../../products/overlays/packaging/vpk.mjs";

const script = path.resolve(import.meta.dirname, "../../scripts/brand.mjs");

function run(...args) {
  execFileSync(process.execPath, [script, ...args], { windowsHide: true, stdio: "pipe" });
}

test("Overlays setup requires the approved tray icon in the app", (t) => {
  const archive = process.env.FENNEC_BRAND_KIT;
  assert.ok(archive, "Set FENNEC_BRAND_KIT to the approved ZIP");
  const root = mkdtempSync(path.join(tmpdir(), "overlays-setup-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const source = path.join(root, "source");
  const bundle = path.join(root, "bundle");
  run("--import", archive, source);
  run("--build", source, bundle);
  const app = path.join(bundle, "fennec-overlays.exe");
  const pack = () => vpkPack(bundle, "0.1.0", path.join(root, "output"));
  writeFileSync(app, "app with no tray icon");
  assert.throws(pack, /Build the app with FENNEC_BRAND_KIT/);
  const icon = readFileSync(path.join(bundle, "icons/overlays/favicon.ico"));
  appendFileSync(app, icon);
  const args = pack();
  assert.ok(args.includes("--icon"));
  assert.deepEqual(readFileSync(args[args.indexOf("--icon") + 1]), icon);
  try {
    delete process.env.FENNEC_BRAND_KIT;
    assert.throws(pack, /Set FENNEC_BRAND_KIT/);
  } finally {
    process.env.FENNEC_BRAND_KIT = archive;
  }
});

test("approved kit builds identical bundles and detects drift", (t) => {
  assert.ok(process.env.FENNEC_BRAND_KIT, "Set FENNEC_BRAND_KIT to the approved ZIP");
  const root = mkdtempSync(path.join(tmpdir(), "brand-proof-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const source = path.join(root, "source");
  const first = path.join(root, "first");
  const second = path.join(root, "second");
  run("--import", process.env.FENNEC_BRAND_KIT, source);
  assert.equal(existsSync(path.join(source, "tokens.css")), false);
  assert.equal(existsSync(path.join(source, "icons/master/favicon.ico")), false);
  writeFileSync(path.join(source, "system.ttf"), "excluded");
  for (const output of [first, second]) {
    run("--build", source, output);
    run("--check", output);
  }
  const files = readdirSync(first, { recursive: true, withFileTypes: true }).filter(f => f.isFile());
  assert.equal(files.length, 135);
  for (const file of files) {
    const name = path.relative(first, path.join(file.parentPath, file.name));
    assert.deepEqual(readFileSync(path.join(first, name)), readFileSync(path.join(second, name)), name);
  }
  for (const [product, color] of [["insights", "#00E0FF"], ["overlays", "#D1FF38"]]) {
    const icons = path.join(first, "icons", product);
    for (const cut of ["small.svg", "small-20.svg", "app.svg"]) {
      const svg = readFileSync(path.join(icons, cut), "utf8");
      assert.ok(svg.includes("#0B1119") && svg.includes(color), product + "/" + cut);
    }
    const ico = readFileSync(path.join(icons, "favicon.ico"));
    assert.equal(ico.readUInt16LE(4), 11);
    assert.equal(ico[6], 16);
    assert.equal(ico[22], 20);
  }
  for (const family of ["barlow-condensed", "dm-mono", "inter"]) {
    const dir = path.join(first, "fonts", family);
    assert.equal(readdirSync(dir).filter(name => name.endsWith(".woff2")).length, 1);
    assert.match(readFileSync(path.join(dir, "OFL.txt"), "utf8"), /^Copyright .*SIL Open Font License, Version 1\.1/s);
  }
  assert.throws(() => run("--build", source, root), /EEXIST/);
  appendFileSync(path.join(first, "tokens.css"), " ");
  assert.throws(() => run("--check", first), /asset drift: tokens\.css/);
  rmSync(path.join(second, "fonts/inter/OFL.txt"));
  assert.throws(() => run("--check", second), /missing: fonts\/inter\/OFL\.txt/);
  writeFileSync(path.join(second, "system.ttf"), "excluded");
  assert.throws(() => run("--check", second), /unexpected: system\.ttf/);
  appendFileSync(path.join(source, "Pursuit.svg"), " ");
  assert.throws(() => run("--build", source, path.join(root, "bad")), /asset drift: Pursuit\.svg/);
});

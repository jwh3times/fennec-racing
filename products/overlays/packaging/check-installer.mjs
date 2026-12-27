#!/usr/bin/env node
// Checks the packages `pack.mjs` built by using them on this PC as a driver would: install, copy
// Race Engineer Overlays' settings, uninstall, install again, and run the portable ZIP.
//
//   node packaging/check-installer.mjs
//
// It installs to the real per-user folder and removes it again, so it refuses to start if Fennec
// Overlays is already installed, or while an overlay runs. The app only ever sees scratch settings
// and log folders. Run it without administrator rights: that is part of the check.

import assert from "node:assert/strict";
import {
  cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import {
  CLI, DOCUMENTS, NOTICES, PORTABLE, SUMS, TITLE, release, root, sha256,
} from "./packages.mjs";
import {
  app, cleanUp, install, installed, refuseUnlessClear, registered, run, step, uninstall, unzip, wait,
} from "./this-pc.mjs";

const fixtures = path.join(root, "apps", "fennec-overlays", "fixtures");

const LAYOUT = readFileSync(path.join(fixtures, "layout-v1.toml"), "utf8");
const THEME = readFileSync(path.join(fixtures, "theme-v1.toml"), "utf8");

const read = file => readFileSync(file, "utf8");

/** A PC's settings folders, with what Race Engineer Overlays left in them. */
class Driver {
  constructor(folder) {
    this.appdata = path.join(folder, "Roaming");
    this.local = path.join(folder, "Local");
    this.old = path.join(this.appdata, "reo");
    this.settings = path.join(this.appdata, "Fennec Racing", "Overlays");
    this.log = path.join(this.local, "Fennec Racing", "Overlays", "logs", "fennec-overlays.log");
    mkdirSync(this.old, { recursive: true });
    mkdirSync(this.local, { recursive: true });
    writeFileSync(path.join(this.old, "layout.toml"), LAYOUT);
    writeFileSync(path.join(this.old, "theme.toml"), THEME);
    this.env = { ...process.env, APPDATA: this.appdata, LOCALAPPDATA: this.local };
  }

  /** Starts the app far enough to find its settings. A missing tape stops it there. */
  start(app) {
    const result = run(app, ["--tape", "missing.fennec-tape"], { env: this.env });
    assert.match(result.stderr, /opening missing\.fennec-tape/, "it didn't get to its settings");
  }

  /** Starts the app through the ZIP's launcher, which doesn't wait for it. */
  launch(launcher) {
    run(launcher, ["--tape", "missing.fennec-tape"], { env: this.env });
    const reached = () => existsSync(this.log) && read(this.log).includes("missing.fennec-tape");
    assert.ok(wait(reached), `${launcher} didn't start the app`);
  }

  check(layout) {
    assert.equal(read(path.join(this.settings, "layout.toml")), layout);
    assert.equal(read(path.join(this.settings, "theme.toml")), THEME);
    assert.equal(read(path.join(this.old, "layout.toml")), LAYOUT, "the original changed");
    assert.equal(read(path.join(this.old, "theme.toml")), THEME, "the original changed");
    assert.ok(existsSync(this.log), "no log");
  }
}

function main() {
  refuseUnlessClear();
  const scratch = mkdtempSync(path.join(tmpdir(), "fennec-installer-"));
  let mayBeInstalled = false;
  const driver = new Driver(path.join(scratch, "installer"));
  try {
    for (const line of read(path.join(release, SUMS)).trim().split("\n")) {
      const [hash, file] = line.split("  ");
      assert.equal(sha256(path.join(release, file)), hash, file);
    }
    step("the checksums match");

    mayBeInstalled = true;
    install(driver.env);
    assert.ok(!registered("HKLM"), "it registered for every user");
    assert.ok(!existsSync(driver.settings), "installing opened the settings");
    step("it installs for this user without administrator rights");

    driver.start(app);
    driver.check(LAYOUT);
    step("the first start copies the old layout and theme");

    const moved = LAYOUT.replace("scale = 1.25", "scale = 1.5");
    assert.notEqual(moved, LAYOUT);
    writeFileSync(path.join(driver.settings, "layout.toml"), moved);
    uninstall(driver.env);
    mayBeInstalled = false;
    driver.check(moved);
    step("uninstalling removes the app and leaves the settings, the originals and the log");

    mayBeInstalled = true;
    install(driver.env);
    driver.start(app);
    driver.check(moved);
    step("installing again keeps the driver's changes");
    uninstall(driver.env);
    mayBeInstalled = false;

    const zip = path.join(scratch, "zip");
    mkdirSync(zip);
    unzip(path.join(release, PORTABLE), zip);
    for (const file of [CLI, NOTICES, ...Object.keys(DOCUMENTS)]) {
      assert.ok(existsSync(path.join(zip, "current", file)), file);
    }
    const portable = new Driver(path.join(scratch, "portable"));
    // Any folder will do, whatever its name.
    const moveTo = path.join(scratch, "Sim racing Zürich");
    cpSync(zip, moveTo, { recursive: true });
    portable.launch(path.join(moveTo, `${TITLE}.exe`));
    portable.check(LAYOUT);
    assert.ok(!registered("HKCU") && !existsSync(installed), "the ZIP installed something");
    step("the portable ZIP runs from any folder and copies the old settings too");
  } finally {
    if (mayBeInstalled) cleanUp(driver.env);
    rmSync(scratch, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

try {
  if (!existsSync(release) || readdirSync(release).length === 0) {
    throw new Error("Nothing to check. Run node packaging/pack.mjs first.");
  }
  main();
  console.log("The installer and the portable ZIP work.");
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}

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
import { spawnSync } from "node:child_process";
import {
  cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import {
  APP, CLI, DOCUMENTS, ID, INSTALLER, PORTABLE, SUMS, TITLE, release, root, sha256,
} from "./packages.mjs";

const fixtures = path.join(root, "apps", "fennec-overlays", "fixtures");
const system = path.join(process.env.SystemRoot, "System32");

const installed = path.join(process.env.LOCALAPPDATA, ID);
const app = path.join(installed, "current", APP);
const UNINSTALL = String.raw`Software\Microsoft\Windows\CurrentVersion\Uninstall` + `\\${ID}`;

const LAYOUT = readFileSync(path.join(fixtures, "layout-v1.toml"), "utf8");
const THEME = readFileSync(path.join(fixtures, "theme-v1.toml"), "utf8");

const read = file => readFileSync(file, "utf8");
const step = text => console.log(`- ${text}`);

/** Waits up to ten seconds for `done`, and returns whether it came. */
function wait(done) {
  for (let tries = 0; tries < 40 && !done(); tries++) {
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 250);
  }
  return done();
}

function run(command, args, options = {}) {
  return spawnSync(command, args, {
    encoding: "utf8", windowsHide: true, timeout: 60_000, ...options,
  });
}

function succeed(command, args, options) {
  const result = run(command, args, options);
  assert.equal(result.status, 0, `${command} ${args.join(" ")}: ${result.stderr || result.error}`);
  return result.stdout;
}

const registered = hive =>
  run(path.join(system, "reg.exe"), ["query", `${hive}\\${UNINSTALL}`]).status === 0;

/** What each Fennec Overlays shortcut on the driver's desktop and Start menu starts. */
function shortcuts() {
  const script = `
    $shell = New-Object -ComObject WScript.Shell
    foreach ($folder in 'Desktop', 'Programs') {
      $link = Join-Path ([Environment]::GetFolderPath($folder)) '${TITLE}.lnk'
      if (Test-Path -LiteralPath $link) { $shell.CreateShortcut($link).TargetPath }
    }`;
  const powershell = path.join(system, "WindowsPowerShell", "v1.0", "powershell.exe");
  return succeed(powershell, ["-NoProfile", "-Command", script]).split(/\r?\n/).filter(Boolean);
}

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

function install(driver) {
  succeed(path.join(release, INSTALLER), ["--silent"], { env: driver.env });
  assert.ok(existsSync(app));
  assert.ok(registered("HKCU"), "Windows' list of installed apps doesn't have it");
  const targets = shortcuts();
  assert.equal(targets.length, 2, "a shortcut is missing");
  for (const target of targets) assert.equal(target.toLowerCase(), app.toLowerCase());
}

function uninstall(driver) {
  succeed(path.join(installed, "Update.exe"), ["--silent", "uninstall"], { env: driver.env });
  // The uninstaller deletes itself a moment after it finishes.
  assert.ok(wait(() => !existsSync(installed)), `${installed} is left`);
  assert.ok(!registered("HKCU"), "Windows still lists it as installed");
  assert.deepEqual(shortcuts(), []);
}

function refuseUnlessClear() {
  const tasks = succeed(path.join(system, "tasklist.exe"), ["/fo", "csv", "/nh"]);
  assert.doesNotMatch(tasks, /"(fennec-overlays|reo-app)\.exe"/i, "Quit the running overlay first.");
  assert.ok(
    !existsSync(installed) && !registered("HKCU") && shortcuts().length === 0,
    "Fennec Overlays is installed on this PC. Uninstall it first.",
  );
  const groups = succeed(path.join(system, "whoami.exe"), ["/groups"]);
  assert.doesNotMatch(groups, /S-1-16-(12288|16384)/, "Run this without administrator rights.");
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
    install(driver);
    assert.ok(!registered("HKLM"), "it registered for every user");
    assert.ok(!existsSync(driver.settings), "installing opened the settings");
    step("it installs for this user without administrator rights");

    driver.start(app);
    driver.check(LAYOUT);
    step("the first start copies the old layout and theme");

    const moved = LAYOUT.replace("scale = 1.25", "scale = 1.5");
    assert.notEqual(moved, LAYOUT);
    writeFileSync(path.join(driver.settings, "layout.toml"), moved);
    uninstall(driver);
    mayBeInstalled = false;
    driver.check(moved);
    step("uninstalling removes the app and leaves the settings, the originals and the log");

    mayBeInstalled = true;
    install(driver);
    driver.start(app);
    driver.check(moved);
    step("installing again keeps the driver's changes");
    uninstall(driver);
    mayBeInstalled = false;

    const zip = path.join(scratch, "zip");
    mkdirSync(zip);
    succeed(path.join(system, "tar.exe"), [
      "-xf", path.join(release, PORTABLE), "-C", zip,
    ]);
    for (const file of [CLI, ...Object.keys(DOCUMENTS)]) {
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
    if (mayBeInstalled && existsSync(path.join(installed, "Update.exe"))) {
      run(path.join(installed, "Update.exe"), ["--silent", "uninstall"], { env: driver.env });
    }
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

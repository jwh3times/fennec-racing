// What the packaging checks do to this PC: run programs, and install, find and uninstall the real
// per-user copy of Fennec Overlays.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";

import { APP, ID, INSTALLER, TITLE, release } from "./packages.mjs";

const system = path.join(process.env.SystemRoot, "System32");
const UNINSTALL = String.raw`Software\Microsoft\Windows\CurrentVersion\Uninstall` + `\\${ID}`;

/** Where Setup installs, and the app there. */
export const installed = path.join(process.env.LOCALAPPDATA, ID);
export const app = path.join(installed, "current", APP);

export const step = text => console.log(`- ${text}`);

export function sleep(milliseconds) {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, milliseconds);
}

/** Waits up to `seconds` for `done`, and returns whether it came. */
export function wait(done, seconds = 10) {
  for (let tries = 0; tries < seconds * 5 && !done(); tries++) sleep(200);
  return done();
}

export function run(command, args, options = {}) {
  return spawnSync(command, args, {
    encoding: "utf8", windowsHide: true, timeout: 60_000, ...options,
  });
}

export function succeed(command, args, options) {
  const result = run(command, args, options);
  assert.equal(result.status, 0, `${command} ${args.join(" ")}: ${result.stderr || result.error}`);
  return result.stdout;
}

export function powershell(script) {
  const program = path.join(system, "WindowsPowerShell", "v1.0", "powershell.exe");
  return succeed(program, ["-NoProfile", "-Command", script]).split(/\r?\n/).filter(Boolean);
}

/** Unpacks a ZIP, or a package, into a folder that exists. */
export function unzip(file, folder) {
  succeed(path.join(system, "tar.exe"), ["-xf", file, "-C", folder]);
}

/** The names of the files in a ZIP. */
export function listed(file) {
  return succeed(path.join(system, "tar.exe"), ["-tf", file]).split(/\r?\n/).filter(Boolean);
}

/** The names of the programs running on this PC. `tasklist` can take a minute on a busy one. */
function programs() {
  return powershell("(Get-Process).Name");
}

/** What Windows' list of installed apps says about Fennec Overlays, or null. */
export function registered(hive) {
  const query = run(path.join(system, "reg.exe"), ["query", `${hive}\\${UNINSTALL}`]);
  return query.status === 0 ? query.stdout : null;
}

/** What each Fennec Overlays shortcut on the driver's desktop and Start menu starts. */
function shortcuts() {
  return powershell(`
    $shell = New-Object -ComObject WScript.Shell
    foreach ($folder in 'Desktop', 'Programs') {
      $link = Join-Path ([Environment]::GetFolderPath($folder)) '${TITLE}.lnk'
      if (Test-Path -LiteralPath $link) { $shell.CreateShortcut($link).TargetPath }
    }`);
}

/** Checks that the real install is where Windows and the shortcuts say. */
export function checkInstalled() {
  assert.ok(existsSync(app));
  assert.ok(registered("HKCU"), "Windows' list of installed apps doesn't have it");
  const targets = shortcuts();
  assert.equal(targets.length, 2, "a shortcut is missing");
  for (const target of targets) assert.equal(target.toLowerCase(), app.toLowerCase());
}

/** Runs a release's Setup, which `env` keeps away from the driver's settings. */
export function install(env, folder = release) {
  succeed(path.join(folder, INSTALLER), ["--silent"], { env });
  checkInstalled();
}

export function uninstall(env) {
  succeed(path.join(installed, "Update.exe"), ["--silent", "uninstall"], { env });
  // The uninstaller deletes itself a moment after it finishes.
  assert.ok(wait(() => !existsSync(installed)), `${installed} is left`);
  assert.ok(!registered("HKCU"), "Windows still lists it as installed");
  assert.deepEqual(shortcuts(), []);
}

/** Removes the real install after a failed check. */
export function cleanUp(env) {
  const updater = path.join(installed, "Update.exe");
  if (existsSync(updater)) run(updater, ["--silent", "uninstall"], { env });
}

export function refuseDuringASession() {
  assert.ok(
    !programs().some(name => /^iRacingSim/i.test(name)),
    "Leave iRacing first: nothing updates during a session.",
  );
}

export function refuseUnlessClear() {
  assert.ok(
    !programs().some(name => /^(fennec-overlays|reo-app)$/i.test(name)),
    "Quit the running overlay first.",
  );
  assert.ok(
    !existsSync(installed) && !registered("HKCU") && shortcuts().length === 0,
    "Fennec Overlays is installed on this PC. Uninstall it first.",
  );
  const groups = succeed(path.join(system, "whoami.exe"), ["/groups"]);
  assert.doesNotMatch(groups, /S-1-16-(12288|16384)/, "Run this without administrator rights.");
}

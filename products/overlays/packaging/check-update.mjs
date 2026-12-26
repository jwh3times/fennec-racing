#!/usr/bin/env node
// Checks on this PC that an update installs the approved package and nothing else, with Velopack's
// real updater and the packages `pack.mjs` built.
//
//   node packaging/check-update.mjs
//
// The approvals are signed with throwaway keys, by the update-rehearsal program, which also plays
// the app that hands the package over. Most of it runs on copies of the portable ZIP in a scratch
// folder. The last part installs to the real per-user folder, updates that and removes it again, so
// like check-installer.mjs it refuses to start if Fennec Overlays is installed or running.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import {
  copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { APP, ID, PORTABLE, TITLE, packaging, release, root, sha256 } from "./packages.mjs";
import {
  app, checkInstalled, cleanUp, install, installed, powershell, refuseUnlessClear, registered, run,
  sleep, step, succeed, uninstall, unzip, wait,
} from "./this-pc.mjs";
import { vpkPack } from "./vpk.mjs";

const REHEARSAL = path.join(root, "target", "release", "update-rehearsal.exe");
const VERSION = readFileSync(path.join(root, "VERSION"), "utf8").trim();
const [major, minor] = VERSION.split(".").map(Number);
const NEXT = `${major}.${minor + 1}.0`;
const PACKAGE = `${ID}-${NEXT}-full.nupkg`;
/** Long enough for an updater that shouldn't have started to install something. */
const SETTLE = 3_000;

/** Every file under a folder, by its path there, with its digest. */
function contents(folder) {
  const files = readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter(entry => entry.isFile())
    .map(entry => path.join(entry.parentPath, entry.name));
  return Object.fromEntries(files.sort().map(file => [path.relative(folder, file), sha256(file)]));
}

/** Packs this build as the next version, with a file that tells the packages apart. */
function pack(scratch, name) {
  const folder = path.join(scratch, name, "app");
  mkdirSync(folder, { recursive: true });
  for (const file of readdirSync(path.join(packaging, "app"))) {
    copyFileSync(path.join(packaging, "app", file), path.join(folder, file));
  }
  writeFileSync(path.join(folder, "which.txt"), name);
  const output = path.join(scratch, name, "release");
  succeed("dotnet", vpkPack(folder, NEXT, output), { cwd: import.meta.dirname });
  return path.join(output, PACKAGE);
}

/** What `current` holds once a package is installed. */
function whenInstalled(scratch, file) {
  const folder = path.join(scratch, "unpacked");
  mkdirSync(folder);
  unzip(file, folder);
  const files = contents(path.join(folder, "lib", "app"));
  for (const name of Object.keys(files)) {
    // The updater leaves out its own copy and the launcher.
    if (name.endsWith("Squirrel.exe") || name.endsWith("_ExecutionStub.exe")) delete files[name];
  }
  files["sq.version"] = sha256(path.join(folder, `${ID}.nuspec`));
  return files;
}

/** An installed copy, the feed it updates from, and the app's folders on its PC. */
class Install {
  constructor(folder, where) {
    this.feed = path.join(folder, "feed");
    this.pc = path.join(folder, "José Müller");
    this.where = where ?? path.join(folder, "Sim racing Zürich");
    this.staged = path.join(this.pc, "staged", PACKAGE);
    this.log = path.join(this.pc, "update.log");
    const local = path.join(folder, "Local");
    this.appLog = path.join(local, "Fennec Racing", "Overlays", "logs", "fennec-overlays.log");
    this.env = { ...process.env, APPDATA: path.join(folder, "Roaming"), LOCALAPPDATA: local };
    for (const made of [this.feed, this.pc, this.env.APPDATA, local]) {
      mkdirSync(made, { recursive: true });
    }
  }

  static portable(folder) {
    const copy = new Install(folder);
    mkdirSync(copy.where);
    unzip(path.join(release, PORTABLE), copy.where);
    return copy;
  }

  approve(file) {
    succeed(REHEARSAL, ["promote", this.feed, file, NEXT]);
    succeed(REHEARSAL, ["publish", this.feed]);
  }

  arguments(command, ...options) {
    return [command, this.feed, this.pc, this.where, VERSION, ...options];
  }

  stage() {
    assert.equal(succeed(REHEARSAL, this.arguments("stage"), { env: this.env }).trim(), NEXT);
  }

  get current() {
    return path.join(this.where, "current");
  }

  /** The version Velopack has recorded, or null while it swaps the folder. */
  get version() {
    try {
      const nuspec = readFileSync(path.join(this.current, "sq.version"), "utf8");
      return /<version>(.+?)<\/version>/.exec(nuspec)[1];
    } catch {
      return null;
    }
  }

  /**
   * Hands the staged package over from an app that is still running, then lets the app exit. All the
   * while, something else keeps trying to put `other` in the package's place.
   */
  async update(other, ...options) {
    const running = spawn(REHEARSAL, this.arguments("install", "--linger", ...options), {
      env: this.env, stdio: ["pipe", "pipe", "inherit"], windowsHide: true,
    });
    const exited = once(running, "close");
    const [answer] = await Promise.race([
      once(running.stdout, "data"),
      exited.then(() => ["the app exited"]),
    ]);
    assert.equal(String(answer).trim(), NEXT);

    let refused = 0;
    const replace = () => {
      try {
        writeFileSync(this.staged, other);
        return true;
      } catch (error) {
        assert.match(error.code, /^(EBUSY|EPERM|EACCES)$/);
        refused++;
        return false;
      }
    };
    assert.ok(!replace(), "the package could be changed while the app ran");
    sleep(1_000);
    assert.equal(this.version, VERSION, "it was installed while the app ran");
    running.stdin.end();
    await exited;
    const deadline = Date.now() + 30_000;
    while (!replace()) {
      assert.ok(Date.now() < deadline, `the updater didn't finish:\n${this.report()}`);
      sleep(10);
    }
    assert.equal(this.version, NEXT, `it wasn't installed:\n${this.report()}`);
    // Elsewhere, no log means the updater never ran.
    assert.ok(existsSync(this.log), "the updater wrote no log");
    return refused;
  }

  report() {
    return existsSync(this.log) ? readFileSync(this.log, "utf8") : "the updater wrote no log";
  }
}

async function main() {
  refuseUnlessClear();
  const scratch = mkdtempSync(path.join(tmpdir(), "fennec-update-check-"));
  const portable = name => {
    mkdirSync(path.join(scratch, name));
    return Install.portable(path.join(scratch, name));
  };
  let real;
  try {
    const approved = pack(scratch, "approved");
    const changed = pack(scratch, "changed");
    const other = readFileSync(changed);
    const expected = whenInstalled(scratch, approved);
    step(`packed ${NEXT} twice, once to approve and once to swap in`);

    const control = portable("control");
    const updater = path.join(control.where, "Update.exe");
    succeed(updater, ["apply", "--silent", "--norestart", "--package", changed], {
      env: control.env,
    });
    assert.equal(readFileSync(path.join(control.current, "which.txt"), "utf8"), "changed");
    step("on its own, Velopack's updater installs a package nobody approved");

    const updated = portable("updated");
    updated.approve(approved);
    updated.stage();
    const refused = await updated.update(other);
    assert.deepEqual(contents(updated.current), expected);
    step(`the approved package is installed, file for file, after ${refused} refused swaps`);

    const refusals = {
      "a package changed after staging": [
        copy => writeFileSync(copy.staged, other), /^Error: Changed\(/,
      ],
      "a withdrawn package": [
        copy => {
          succeed(REHEARSAL, ["withdraw", copy.feed, PACKAGE]);
          succeed(REHEARSAL, ["publish", copy.feed]);
        },
        null,
      ],
      "an expired approval": [
        copy => succeed(REHEARSAL, ["publish", copy.feed, "0"]), /^Error: Unconfirmed\(/,
      ],
    };
    const untouched = [];
    for (const [what, [change, error]] of Object.entries(refusals)) {
      const copy = portable(`refused-${untouched.length}`);
      copy.approve(approved);
      copy.stage();
      change(copy);
      const before = contents(copy.where);
      const result = run(REHEARSAL, copy.arguments("install"), { env: copy.env });
      if (error) assert.match(result.stderr, error, what);
      else assert.equal(result.stdout.trim(), "none", what);
      assert.equal(result.status, error ? 1 : 0, what);
      untouched.push([what, copy, before]);
    }

    // Velopack's own library would install a package it finds here when the app starts.
    const started = portable("started");
    started.approve(approved);
    started.stage();
    mkdirSync(path.join(started.where, "packages"), { recursive: true });
    copyFileSync(approved, path.join(started.where, "packages", PACKAGE));
    const before = contents(started.where);
    run(path.join(started.where, `${TITLE}.exe`), ["--tape", "missing.fennec-tape"], {
      env: started.env,
    });
    assert.ok(wait(() => existsSync(started.appLog)), "the app didn't start");
    untouched.push(["starting the app with a package waiting", started, before]);

    sleep(SETTLE);
    for (const [what, copy, before] of untouched) {
      assert.deepEqual(contents(copy.where), before, what);
      assert.ok(!existsSync(copy.log), `${what}: the updater ran`);
      step(`${what} installs nothing`);
    }

    const folder = path.join(scratch, "real");
    mkdirSync(folder);
    real = new Install(folder, installed);
    install(real.env);
    real.approve(approved);
    real.stage();
    await real.update(other, "--restart");
    assert.deepEqual(contents(real.current), expected);
    checkInstalled();
    assert.match(registered("HKCU"), new RegExp(`DisplayVersion\\s+REG_SZ\\s+${NEXT}\\s`));
    step("a real install is updated too, with its shortcuts and its entry in Windows' list");

    const running = () => powershell(
      `Get-Process ${path.parse(APP).name} -ErrorAction SilentlyContinue |
        Where-Object Path -eq '${app}' | ForEach-Object Id; exit 0`,
    );
    assert.ok(wait(() => running().length > 0), "the new version didn't start");
    assert.ok(wait(() => existsSync(real.appLog)), "the new version wrote no log");
    for (const id of running()) process.kill(Number(id));
    step("the new version starts afterwards");

    uninstall(real.env);
    real = undefined;
    step("and uninstalls");
  } finally {
    if (real) cleanUp(real.env);
    rmSync(scratch, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

try {
  for (const needed of [path.join(release, PORTABLE), REHEARSAL]) {
    if (!existsSync(needed)) {
      throw new Error(`${needed} is missing. Build the release, then run node packaging/pack.mjs.`);
    }
  }
  await main();
  console.log("Only the approved package is installed.");
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}

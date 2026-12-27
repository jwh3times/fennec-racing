#!/usr/bin/env node
// Checks on this PC that an update installs the approved package and nothing else, with Velopack's
// real updater and the packages `pack.mjs` built.
//
//   node packaging/check-update.mjs
//
// The approvals are signed with throwaway keys, by the update-rehearsal program. That also plays the
// app in the cases that need a package swapped at an exact moment. In the rest the app updates
// itself, from a feed on this PC. Most of it runs on copies of the portable ZIP in a scratch folder.
// The last part installs to the real per-user folder, updates that and removes it again, so like
// check-installer.mjs it refuses to start if Fennec Overlays is installed or running. A widget is
// drawn on the desktop now and then.
//
// A release that updates itself has to pass this before fennec-promote will promote it. When it
// does, UPDATE-CHECK.txt is left beside the files. To check a release built elsewhere, put its files
// in target/packaging/release/ first.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import {
  copyFileSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync,
  rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import {
  APP, CHECKED, ID, PORTABLE, SOURCE, SUMS, TITLE, release, root, sha256,
} from "./packages.mjs";
import {
  checkInstalled, cleanUp, install, installed, listed, powershell, programs, refuseUnlessClear,
  registered, run, sleep, step, succeed, uninstall, unzip, wait,
} from "./this-pc.mjs";
import { repack } from "./vpk.mjs";

const REHEARSAL = path.join(root, "target", "release", "update-rehearsal.exe");
const VERSION = readFileSync(path.join(root, "VERSION"), "utf8").trim();
const [major, minor] = VERSION.split(".").map(Number);
const NEXT = `${major}.${minor + 1}.0`;
const PACKAGE = `${ID}-${NEXT}-full.nupkg`;
/** Long enough for an updater that shouldn't have started to install something. */
const SETTLE = 3_000;
/**
 * A synthetic session of four seconds, played slowly enough to last twenty, that starts after some
 * seconds. The app logs every two what it has drawn.
 */
const session = after => [
  "--tape", path.join(root, "crates", "tape", "tests", "fixtures", "reo-tape-v1.bin"),
  "--speed", "0.2", "--tape-after", String(after), "--counters", "2",
];

/** Waits up to `seconds` for something that has to happen. `problem` says what is wrong if not. */
function until(problem, done, seconds = 30) {
  if (!wait(done, seconds)) assert.fail(problem());
}

/** Approves a package in the feed kept in a folder. */
function approve(feed, file) {
  succeed(REHEARSAL, ["promote", feed, file, NEXT]);
  succeed(REHEARSAL, ["publish", feed]);
}

/** Every file under a folder, by its path there, with its digest. */
function contents(folder) {
  const files = readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter(entry => entry.isFile())
    .map(entry => path.join(entry.parentPath, entry.name));
  return Object.fromEntries(files.sort().map(file => [path.relative(folder, file), sha256(file)]));
}

/**
 * Packs the release's files again as the next version, with a file that tells the packages apart and
 * the feed it updates from.
 */
async function pack(scratch, name, source) {
  const files = { "which.txt": name, [SOURCE]: source };
  return path.join(await repack(path.join(scratch, name), NEXT, files), PACKAGE);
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

/** The web server of a feed that approves nothing yet. */
class Feed {
  constructor(folder) {
    this.folder = path.join(folder, "feed");
    this.log = path.join(folder, "requests.log");
    mkdirSync(this.folder, { recursive: true });
    succeed(REHEARSAL, ["publish", this.folder]);
    this.serve(0);
    const root = readFileSync(path.join(this.folder, "metadata", "1.root.json"), "utf8");
    this.source = JSON.stringify({ feed: this.url, root });
  }

  serve(port, ...options) {
    this.server = spawn(REHEARSAL, ["serve", this.folder, String(port), ...options], {
      stdio: ["pipe", openSync(this.log, "w"), "inherit"], windowsHide: true,
    });
    until(() => "the feed isn't served", () => readFileSync(this.log, "utf8").includes("\n"));
    this.url = readFileSync(this.log, "utf8").split("\n")[0].trim();
  }

  /** What copies have asked for since it was last served. */
  get requests() {
    return readFileSync(this.log, "utf8").trim().split("\n").slice(1);
  }

  goOffline() {
    this.server.kill();
  }

  comeBack(...options) {
    this.serve(new URL(this.url).port, ...options);
  }

  approve(file) {
    approve(this.folder, file);
  }

  /** Where it keeps the package it approves. */
  get package() {
    const folder = path.join(this.folder, "targets");
    return path.join(folder, readdirSync(folder).find(name => name.endsWith(PACKAGE)));
  }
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
    this.appFolder = path.join(local, "Fennec Racing", "Overlays");
    this.appLog = path.join(this.appFolder, "logs", "fennec-overlays.log");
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

  /** The process IDs of the app running from this copy. */
  running() {
    const exe = path.join(this.current, APP).replaceAll("'", "''");
    return powershell(
      `Get-Process ${path.parse(APP).name} -ErrorAction SilentlyContinue |
        Where-Object Path -eq '${exe}' | ForEach-Object Id; exit 0`,
    ).map(Number);
  }

  /** What the app has logged since it last started. */
  get logged() {
    return existsSync(this.appLog) ? readFileSync(this.appLog, "utf8") : "";
  }

  /** Starts the app and waits until it has logged `expected`. It has to be running still. */
  start(expected, args = []) {
    rmSync(this.appLog, { force: true });
    spawn(path.join(this.current, APP), args, { env: this.env, stdio: "ignore" });
    until(() => `it didn't log ${expected}:\n${this.logged}`, () => expected.test(this.logged));
    assert.equal(this.running().length, 1, `it stopped:\n${this.logged}`);
  }

  /**
   * How many frames the app has drawn, but for its first counters line, which has the blank one it
   * starts with. A session draws one as it starts and one as it ends, and the others are widgets
   * that changed. How many reached the screen isn't counted: none do while the monitors sleep.
   */
  get drawn() {
    const lines = this.logged.split("\n").filter(line => line.includes("presented/shown")).slice(1);
    const frames = lines.flatMap(line => [...line.matchAll(/ (\d+)\/\d+[,;]/g)]);
    return frames.reduce((sum, [, presented]) => sum + Number(presented), 0);
  }

  /** Waits until the app has drawn a widget that changes, in a session that has started. */
  draws(seconds = 30) {
    until(() => `it drew only ${this.drawn} frames:\n${this.logged}`, () => this.drawn > 2, seconds);
  }

  /** Starts the app, and checks that it draws a widget once `problem` has been logged. */
  drawsAfter(problem, seconds) {
    this.start(problem, session(seconds));
    assert.equal(this.drawn, 0, "the session started before that");
    this.draws(seconds + 30);
    this.stop();
  }

  /** Ends the app as Windows shutting down does, with no chance to do anything more. */
  stop() {
    for (const id of this.running()) process.kill(id);
    until(() => "the app is still running", () => this.running().length === 0);
  }

  /** The package the app itself has downloaded. */
  get downloaded() {
    return path.join(this.appFolder, "updates", "staged", PACKAGE);
  }

  approve(file) {
    approve(this.feed, file);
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

/** Lets the app update itself, on a portable copy, while everything goes wrong. */
function troubles(copy, feed, approved, other) {
  writeFileSync(path.join(copy.current, SOURCE), feed.source);
  copy.start(/there is no update/);
  copy.stop();
  step("with nothing approved, the app checks and carries on");

  feed.approve(approved);
  feed.goOffline();
  feed.comeBack("--cut");
  copy.drawsAfter(/the update check failed/, 15);
  assert.deepEqual(readdirSync(path.dirname(copy.downloaded)), []);
  step("a download that is cut off leaves nothing, and the widget is drawn after it");

  feed.goOffline();
  feed.comeBack();
  copy.start(/is ready, and installs at the next start/);
  assert.equal(sha256(copy.downloaded), sha256(approved));
  assert.equal(copy.version, VERSION);
  copy.stop();
  step("the app downloads an approved update by itself, and leaves it for the next start");

  feed.goOffline();
  copy.drawsAfter(/the update check failed/, 30);
  assert.equal(copy.version, VERSION);
  step("offline, the update that is waiting isn't installed, and the widget is drawn");

  feed.comeBack();
  writeFileSync(copy.downloaded, other);
  const served = feed.package;
  writeFileSync(served, other);
  copy.drawsAfter(/changed after it was downloaded[^]*the update check failed/, 15);
  assert.equal(copy.version, VERSION);
  assert.deepEqual(readdirSync(path.dirname(copy.downloaded)), []);
  step("a changed package and a changed feed install nothing, and the widget is drawn");

  copyFileSync(approved, served);
  copy.start(/is ready, and installs at the next start/);
  copy.stop();
  return feed.requests.length;
}

/** Lets the app update the real install, from its first check to the next version running. */
function upgrade(real, feed, expected) {
  writeFileSync(path.join(real.current, SOURCE), feed.source);
  real.start(/is ready, and installs at the next start/);
  real.stop();
  const first = real.logged;
  spawn(path.join(real.current, APP), [], { env: real.env, stdio: "ignore" });
  until(() => `it wasn't installed:\n${real.logged}`, () => real.version === NEXT);
  until(() => `the new version didn't start:\n${real.logged}`, () => real.logged !== first
    && /there is no update/.test(real.logged));
  assert.equal(real.running().length, 1);
  assert.deepEqual(contents(real.current), expected);
  checkInstalled();
  assert.match(registered("HKCU"), new RegExp(`DisplayVersion\\s+REG_SZ\\s+${NEXT}\\s`));
  step(`a real install updates itself to ${NEXT} and starts it, with its shortcuts and its entry`);
  real.stop();

  feed.goOffline();
  real.start(/the update check failed/);
  real.stop();
  step("the new version starts and runs offline");
}

/** Checks that the files are the ones the checksums name, because the record names only those. */
function checkSums() {
  const lines = readFileSync(path.join(release, SUMS), "utf8").trim().split(/\r?\n/);
  for (const line of lines) {
    const [digest, name] = line.split("  ");
    assert.equal(sha256(path.join(release, name)), digest, `${name} isn't the file in ${SUMS}`);
  }
}

async function main() {
  refuseUnlessClear();
  assert.ok(
    !programs().some(name => /^iRacingSim/i.test(name)),
    "Leave iRacing first: nothing updates during a session.",
  );
  const scratch = mkdtempSync(path.join(tmpdir(), "fennec-update-check-"));
  const portable = name => {
    mkdirSync(path.join(scratch, name));
    return Install.portable(path.join(scratch, name));
  };
  let real;
  let driven;
  let feed;
  try {
    feed = new Feed(path.join(scratch, "served"));
    const [approved, changed] = await Promise.all(
      ["approved", "changed"].map(name => pack(scratch, name, feed.source)),
    );
    const other = readFileSync(changed);
    const expected = whenInstalled(scratch, approved);
    step(`packed ${NEXT} twice, once to approve and once to swap in`);

    driven = portable("driven");
    const asked = troubles(driven, feed, approved, other);
    // It goes on while the cases below run, which don't start the app.
    driven.start(/monitor/, session(0));
    const started = Date.now();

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

    driven.draws();
    assert.equal(feed.requests.length, asked, "it asked the feed for something during the session");
    assert.equal(driven.version, VERSION);
    driven.stop();
    const seconds = Math.round((Date.now() - started) / 1_000);
    step(`during a session of ${seconds} s the widget is drawn, and the update waits`);
    driven = undefined;

    // Velopack's own library would install a package it finds here when the app starts.
    const opened = portable("started");
    opened.approve(approved);
    opened.stage();
    mkdirSync(path.join(opened.where, "packages"), { recursive: true });
    copyFileSync(approved, path.join(opened.where, "packages", PACKAGE));
    const before = contents(opened.where);
    run(path.join(opened.where, `${TITLE}.exe`), ["--tape", "missing.fennec-tape"], {
      env: opened.env,
    });
    assert.ok(wait(() => existsSync(opened.appLog)), "the app didn't start");
    untouched.push(["starting the app with a package waiting", opened, before]);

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
    upgrade(real, feed, expected);

    uninstall(real.env);
    real = undefined;
    step("and uninstalls");
  } finally {
    feed?.goOffline();
    driven?.stop();
    if (real) {
      real.stop();
      cleanUp(real.env);
    }
    rmSync(scratch, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

try {
  for (const needed of [path.join(release, PORTABLE), REHEARSAL]) {
    if (!existsSync(needed)) {
      throw new Error(`${needed} is missing. Build the release, then run node packaging/pack.mjs.`);
    }
  }
  const record = path.join(release, CHECKED);
  rmSync(record, { force: true });
  checkSums();
  // Whether the release says where its updates come from.
  const updatesItself = listed(path.join(release, PORTABLE)).includes(`current/${SOURCE}`);
  await main();
  console.log("Only the approved package is installed.");
  if (updatesItself) {
    writeFileSync(record, `${sha256(path.join(release, SUMS))}  ${SUMS}\n`);
    console.log(`${record} says so to fennec-promote.`);
  } else {
    console.log(`This build has no ${SOURCE}, so it can't update itself or be promoted.`);
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}

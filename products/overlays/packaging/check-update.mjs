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
  copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { Copy, Server, session } from "./copies.mjs";
import {
  CHECKED, ID, PORTABLE, REHEARSAL, SOURCE, SUMS, TITLE, release, root, sha256,
} from "./packages.mjs";
import {
  checkInstalled, cleanUp, install, installed, listed, refuseDuringASession, refuseUnlessClear,
  registered, run, sleep, step, succeed, uninstall, unzip, wait,
} from "./this-pc.mjs";
import { repack } from "./vpk.mjs";

const VERSION = readFileSync(path.join(root, "VERSION"), "utf8").trim();
const [major, minor] = VERSION.split(".").map(Number);
const NEXT = `${major}.${minor + 1}.0`;
const PACKAGE = `${ID}-${NEXT}-full.nupkg`;
/** Long enough for an updater that shouldn't have started to install something. */
const SETTLE = 3_000;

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
class Feed extends Server {
  constructor(folder) {
    const feed = path.join(folder, "feed");
    mkdirSync(feed, { recursive: true });
    succeed(REHEARSAL, ["publish", feed]);
    super(feed, path.join(folder, "requests.log"));
    const root = readFileSync(path.join(feed, "metadata", "1.root.json"), "utf8");
    this.source = JSON.stringify({ feed: this.url, root });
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

/**
 * An installed copy that the update-rehearsal program can play too, with a feed and folders of its
 * own for that.
 */
class Install extends Copy {
  constructor(folder, where = path.join(folder, "Sim racing Zürich")) {
    super(folder, where);
    this.feed = path.join(folder, "feed");
    this.pc = path.join(folder, "José Müller");
    this.staged = path.join(this.pc, "staged", PACKAGE);
    this.log = path.join(this.pc, "update.log");
    for (const made of [this.feed, this.pc]) mkdirSync(made);
  }

  static portable(folder) {
    const copy = new Install(folder);
    copy.unpack(path.join(release, PORTABLE));
    return copy;
  }

  /** The package the app itself has downloaded. */
  get download() {
    return path.join(this.downloads, PACKAGE);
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
  assert.deepEqual(copy.downloaded, []);
  step("a download that is cut off leaves nothing, and the widget is drawn after it");

  feed.goOffline();
  feed.comeBack();
  copy.start(/is ready, and installs at the next start/);
  assert.equal(sha256(copy.download), sha256(approved));
  assert.equal(copy.version, VERSION);
  copy.stop();
  step("the app downloads an approved update by itself, and leaves it for the next start");

  feed.goOffline();
  copy.drawsAfter(/the update check failed/, 30);
  assert.equal(copy.version, VERSION);
  step("offline, the update that is waiting isn't installed, and the widget is drawn");

  feed.comeBack();
  writeFileSync(copy.download, other);
  const served = feed.package;
  writeFileSync(served, other);
  copy.drawsAfter(/changed after it was downloaded[^]*the update check failed/, 15);
  assert.equal(copy.version, VERSION);
  assert.deepEqual(copy.downloaded, []);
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
  real.startsAs(NEXT);
  assert.match(real.logged, /there is no update/);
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
  refuseDuringASession();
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
        copy => writeFileSync(copy.staged, other), /^Error: Changed \{/,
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

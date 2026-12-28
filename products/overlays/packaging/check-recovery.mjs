#!/usr/bin/env node
// Rehearses recovering from a bad release on this PC, as docs/recovering-from-a-bad-release.md says
// to: with fennec-promote, the packages `pack.mjs` built, Velopack's real installer and updater, and
// throwaway keys.
//
//   node packaging/check-recovery.mjs
//
// A bad version goes out. The feed is suspended, the version is withdrawn, every key is replaced and
// the last good version is the download again. One driver installs that over the bad one. Then a
// higher version corrects it for everyone, and last the root key is lost.
//
// The release's files are packed again as each version, and the copies read a feed on this PC. It
// installs to the real per-user folder and removes it again, so like check-installer.mjs it refuses
// to start if Fennec Overlays is installed or running. A widget is drawn on the desktop once.

import assert from "node:assert/strict";
import {
  copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { Copy, Server, session } from "./copies.mjs";
import {
  CHECKED, FEED, ID, PORTABLE, PROMOTE, REHEARSAL, SOURCE, SUMS, release, root, sha256, writeSums,
} from "./packages.mjs";
import {
  checkInstalled, cleanUp, install, installed, refuseDuringASession, refuseUnlessClear, registered,
  run, step, succeed, uninstall,
} from "./this-pc.mjs";
import { repack } from "./vpk.mjs";

const GOOD = readFileSync(path.join(root, "VERSION"), "utf8").trim();
const [major, minor] = GOOD.split(".").map(Number);
const BAD = `${major}.${minor + 1}.0`;
const FIXED = `${major}.${minor + 2}.0`;
const NO_UPDATE = /there is no update/;
const READY = /is ready, and installs at the next start/;

const packageOf = version => `${ID}-${version}-full.nupkg`;

/** The maintainer's folder: the keys, the feed, the roots and each release. */
class Desk {
  constructor(folder) {
    this.folder = folder;
    mkdirSync(this.at("safe"), { recursive: true });
    /** The files of the keys in use, and the newest root. */
    this.keys = {};
    this.makeKeys("first", ["root", "promotion", "online"]);
    this.root = "1.root.json";
    this.command([
      "make-root", "--feed", "feed", "--root-key", this.keys.root,
      "--backup", `safe/${this.keys.root}`, "--promotion-key", `${this.keys.promotion}.pub`,
      "--online-key", `${this.keys.online}.pub`, "--reference", "release-key.txt",
    ]);
  }

  at(name) {
    return path.join(this.folder, name);
  }

  command(args) {
    return succeed(PROMOTE, args, { cwd: this.folder });
  }

  makeKeys(which, roles) {
    for (const role of roles) {
      const key = `${which}-${role}.key`;
      this.command(["make-key", key]);
      if (role === "root") copyFileSync(this.at(key), this.at(`safe/${key}`));
      this.keys[role] = key;
    }
  }

  rootFile(name = this.root) {
    return `feed/metadata/${name}`;
  }

  rootText(name) {
    return readFileSync(this.at(this.rootFile(name)), "utf8");
  }

  signing(role) {
    return ["--feed", "feed", "--root", this.rootFile(), "--key", this.keys[role]];
  }

  /** Runs a command that has to refuse, and returns why. */
  refused(args) {
    const { status, stderr } = run(PROMOTE, args, { cwd: this.folder });
    assert.notEqual(status, 0, `${args[0]} wasn't refused`);
    return stderr.trim();
  }

  /**
   * Has the new promotion key sign what `oldKey` approved, which it does only once the maintainer
   * has read what that is and named it.
   */
  signAgain(oldKey, oldRoot) {
    const renew = ["renew", ...this.signing("promotion"), "--previous-root", this.rootFile(oldRoot)];
    const listed = this.refused(renew);
    assert.match(listed, new RegExp(packageOf(GOOD)));
    assert.doesNotMatch(listed, new RegExp(packageOf(BAD)));
    const [, digest] = readFileSync(this.at(`${oldKey}.last`), "utf8").trim().split(" ");
    assert.match(listed, new RegExp(`--approve ${digest}`));
    this.command([...renew, "--approve", digest]);
  }

  /**
   * Publishes with a new online key, which it does only once the maintainer has confirmed that this
   * is the newest feed.
   */
  publishFirst() {
    const why = this.refused(["publish", ...this.signing("online")]);
    assert.match(why, /\.last is missing/);
    writeFileSync(this.at(`${this.keys.online}.last`), why.split(/\r?\n/).at(-1));
    this.publish();
  }

  /** Packs the release's files again as `version`, which ships the newest root. */
  async pack(version) {
    const source = JSON.stringify({ feed: FEED, root: this.rootText() });
    const files = { "which.txt": version, [SOURCE]: source };
    const packed = await repack(this.at(version), version, files);
    writeSums(packed, version);
    // This is about recovering, so it doesn't wait for check-update.mjs to pass.
    const digest = sha256(path.join(packed, SUMS));
    writeFileSync(path.join(packed, CHECKED), `${digest}  ${SUMS}\n`);
    return packed;
  }

  promote(version, folder) {
    this.command([
      "promote", version, "--release", folder, ...this.signing("promotion"),
      "--approve", sha256(path.join(folder, SUMS)),
    ]);
  }

  publish() {
    this.command(["publish", ...this.signing("online")]);
  }

  /** Whether the promotion key in `reference` signed the description of a download. */
  describes(folder, reference) {
    const verify = run("ssh-keygen", [
      "-Y", "verify", "-I", "fennec-racing", "-n", "fennec-overlays-release",
      "-f", this.at(reference), "-s", path.join(folder, "release.json.sig"),
    ], { input: readFileSync(path.join(folder, "release.json")) });
    return verify.status === 0;
  }
}

/** Replaces every key, as after a theft, and has the new ones sign what was approved. */
function replaceEveryKey(desk) {
  const [oldRoot, old] = [desk.root, { ...desk.keys }];
  desk.makeKeys("second", ["root", "promotion", "online"]);
  desk.command([
    "change-root", "--feed", "feed", "--root", desk.rootFile(), "--root-key", old.root,
    "--new-root-key", desk.keys.root, "--backup", `safe/${desk.keys.root}`,
    "--promotion-key", `${desk.keys.promotion}.pub`, "--reference", "second-release-key.txt",
    "--online-key", `${desk.keys.online}.pub`,
  ]);
  desk.root = "2.root.json";
  desk.signAgain(old.promotion, oldRoot);
  desk.publishFirst();
}

async function main() {
  refuseUnlessClear();
  refuseDuringASession();
  const scratch = mkdtempSync(path.join(tmpdir(), "fennec-recovery-check-"));
  let server;
  let real;
  let waiting;
  try {
    const desk = new Desk(path.join(scratch, "desk"));
    const [good, bad] = await Promise.all([GOOD, BAD].map(version => desk.pack(version)));
    desk.promote(GOOD, good);
    desk.publish();
    server = new Server(desk.at("feed"), path.join(scratch, "requests.log"));
    const first = desk.rootText();

    // One driver installs the bad version, and another has only downloaded it.
    mkdirSync(path.join(scratch, "real"));
    real = new Copy(path.join(scratch, "real"), installed);
    install(real.env, good);
    mkdirSync(path.join(scratch, "waiting"));
    waiting = new Copy(path.join(scratch, "waiting"), path.join(scratch, "waiting", "app"));
    waiting.unpack(path.join(good, PORTABLE));
    for (const copy of [real, waiting]) copy.updateFrom(server.url, first);
    desk.promote(BAD, bad);
    desk.publish();
    for (const copy of [real, waiting]) {
      copy.start(READY);
      copy.stop();
      assert.deepEqual(copy.downloaded, [packageOf(BAD)]);
    }
    real.startsAs(BAD);
    real.stop();
    real.updateFrom(server.url, first);
    step(`${BAD} is promoted; one driver has installed it, and another has downloaded it`);

    const timestamp = desk.at("feed/metadata/timestamp.json");
    renameSync(timestamp, desk.at("timestamp.json"));
    waiting.start(/the update check failed/);
    waiting.stop();
    assert.equal(waiting.version, GOOD);
    assert.deepEqual(waiting.downloaded, [packageOf(BAD)]);
    renameSync(desk.at("timestamp.json"), timestamp);
    step("with the feed suspended, what was downloaded isn't installed, and the app runs");

    desk.command(["withdraw", BAD, ...desk.signing("promotion")]);
    desk.publish();
    waiting.start(NO_UPDATE);
    waiting.stop();
    assert.equal(waiting.version, GOOD);
    assert.deepEqual(waiting.downloaded, []);
    real.start(NO_UPDATE);
    real.stop();
    assert.equal(real.version, BAD);
    step("once it is withdrawn, what was downloaded is deleted; where it is installed, it runs on");

    replaceEveryKey(desk);
    for (const copy of [real, waiting]) {
      copy.start(NO_UPDATE);
      copy.stop();
    }
    step("every key is replaced, and both copies follow to the new ones");

    desk.promote(GOOD, good);
    desk.publish();
    assert.ok(desk.describes(good, "second-release-key.txt"));
    assert.ok(!desk.describes(good, "release-key.txt"));
    step(`${GOOD} is the download again, signed with the new promotion key`);

    // As if the bad version had saved the driver's layout in a format of its own.
    const newer = "version = 2\n# What the bad version saved.\n";
    const settings = name => path.join(real.settings, name);
    writeFileSync(settings("layout.toml"), newer);
    const theme = readFileSync(settings("theme.toml"), "utf8");
    install(real.env, good);
    assert.equal(real.version, GOOD);
    assert.match(registered("HKCU"), new RegExp(`DisplayVersion\\s+REG_SZ\\s+${GOOD}\\s`));
    real.updateFrom(server.url, first);
    real.start(/layout\.toml is from a newer version[^]*there is no update/, session(15));
    real.draws(120);
    real.stop();
    assert.equal(readFileSync(settings("layout.version-2.toml"), "utf8"), newer);
    assert.match(readFileSync(settings("layout.toml"), "utf8"), /^version = 1$/m);
    assert.equal(readFileSync(settings("theme.toml"), "utf8"), theme);
    step(`installing ${GOOD} over ${BAD} keeps the newer layout aside, and the widget is drawn`);

    const fixed = await desk.pack(FIXED);
    desk.promote(FIXED, fixed);
    desk.publish();
    for (const copy of [real, waiting]) {
      copy.start(READY);
      copy.stop();
      copy.startsAs(FIXED);
      copy.stop();
      assert.equal(readFileSync(path.join(copy.current, "which.txt"), "utf8"), FIXED);
      copy.updateFrom(server.url, desk.rootText());
    }
    checkInstalled();
    assert.equal(readFileSync(settings("layout.version-2.toml"), "utf8"), newer);
    step(`both copies update themselves to ${FIXED}, and the layout is still aside`);

    desk.makeKeys("third", ["root"]);
    desk.command([
      "make-root", "--feed", "feed", "--replaces", desk.rootFile(), "--root-key", desk.keys.root,
      "--backup", `safe/${desk.keys.root}`, "--promotion-key", `${desk.keys.promotion}.pub`,
      "--online-key", `${desk.keys.online}.pub`, "--reference", "second-release-key.txt",
    ]);
    desk.root = "4.root.json";
    desk.publish();
    // As a release that ships the new root leaves it.
    real.updateFrom(server.url, desk.rootText());
    for (const copy of [real, waiting]) {
      copy.start(NO_UPDATE);
      copy.stop();
    }
    step("with the root key lost, one feed serves copies with the old root and with the new one");

    uninstall(real.env);
    assert.equal(readFileSync(settings("layout.version-2.toml"), "utf8"), newer);
    real = undefined;
    step("and it uninstalls, leaving the settings");
  } finally {
    server?.goOffline();
    waiting?.stop();
    if (real) {
      real.stop();
      cleanUp(real.env);
    }
    rmSync(scratch, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
}

try {
  for (const needed of [path.join(release, PORTABLE), PROMOTE, REHEARSAL]) {
    if (!existsSync(needed)) {
      throw new Error(`${needed} is missing. Build the release, then run node packaging/pack.mjs.`);
    }
  }
  await main();
  console.log("A bad release can be withdrawn and recovered from.");
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}

// A feed served on this PC and a copy of the packed app that updates from it, for the checks that
// let the app update itself.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import {
  existsSync, mkdirSync, openSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from "node:fs";
import path from "node:path";

import { APP, SOURCE, root } from "./packages.mjs";
import { powershell, unzip, wait } from "./this-pc.mjs";

export const REHEARSAL = path.join(root, "target", "release", "update-rehearsal.exe");

/**
 * A synthetic session of four seconds, played slowly enough to last twenty, that starts after some
 * seconds. The app logs every two what it has drawn.
 */
export const session = after => [
  "--tape", path.join(root, "crates", "tape", "tests", "fixtures", "reo-tape-v1.bin"),
  "--speed", "0.2", "--tape-after", String(after), "--counters", "2",
];

/**
 * Waits up to `seconds` for something that has to happen, by default long enough for a busy PC.
 * `problem` says what is wrong if not.
 */
export function until(problem, done, seconds = 120) {
  if (!wait(done, seconds)) assert.fail(problem());
}

/** The web server of the feed in a folder, which logs what it is asked for in `log`. */
export class Server {
  constructor(folder, log) {
    this.folder = folder;
    this.log = log;
    this.serve(0);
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
}

/** A copy of the app in the folder `where`, and its driver's own folders inside `folder`. */
export class Copy {
  constructor(folder, where) {
    this.where = where;
    this.current = path.join(where, "current");
    const local = path.join(folder, "Local");
    const roaming = path.join(folder, "Roaming");
    this.settings = path.join(roaming, "Fennec Racing", "Overlays");
    this.appFolder = path.join(local, "Fennec Racing", "Overlays");
    this.appLog = path.join(this.appFolder, "logs", "fennec-overlays.log");
    /** Where the app keeps what it has downloaded. */
    this.downloads = path.join(this.appFolder, "updates", "staged");
    this.env = { ...process.env, APPDATA: roaming, LOCALAPPDATA: local };
    for (const made of [roaming, local]) mkdirSync(made, { recursive: true });
  }

  /** Unpacks the portable ZIP into its folder, which is new. */
  unpack(zip) {
    mkdirSync(this.where);
    unzip(zip, this.where);
  }

  /** Has it update from `url`, believing `trusted`, as if it shipped that way. */
  updateFrom(url, trusted) {
    writeFileSync(path.join(this.current, SOURCE), JSON.stringify({ feed: url, root: trusted }));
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

  /** The names of what the app has downloaded. */
  get downloaded() {
    return existsSync(this.downloads) ? readdirSync(this.downloads) : [];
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

  /** Starts the app, which installs what it downloaded and starts again as `next`. */
  startsAs(next) {
    rmSync(this.appLog, { force: true });
    spawn(path.join(this.current, APP), [], { env: this.env, stdio: "ignore" });
    until(() => `it wasn't installed:\n${this.logged}`, () => this.version === next);
    // The app that installed it logs why it restarts, and the new one starts a new log.
    const check = /there is no update|the update check failed/;
    until(() => `the new version didn't start:\n${this.logged}`, () => check.test(this.logged));
    assert.equal(this.running().length, 1);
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
}

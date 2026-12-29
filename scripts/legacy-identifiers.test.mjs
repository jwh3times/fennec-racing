import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const command = fileURLToPath(new URL("./legacy-identifiers.mjs", import.meta.url));

function fixture(t) {
  const cwd = mkdtempSync(path.join(tmpdir(), "identifier-audit-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  execFileSync("git", ["init", "-q"], { cwd });
  function write(file, contents) {
    mkdirSync(path.dirname(path.join(cwd, file)), { recursive: true });
    writeFileSync(path.join(cwd, file), contents);
  }
  write("scripts/legacy-identifiers.json", "{}");
  return {
    cwd,
    write,
    track: () => execFileSync("git", ["add", "."], { cwd }),
    run: (...args) => spawnSync(process.execPath, [command, ...args], { cwd, encoding: "utf8" }),
  };
}

test("rejects old identifiers in source, commands, docs and filenames", t => {
  const repo = fixture(t);
  repo.write("products/insights/api.cs", "namespace ApexRacers.Api;");
  repo.write("products/overlays/cli.rs", "use reo_model::Lap;");
  repo.write("docs/guide.md", "Start Race Engineer Overlays");
  repo.write("old/reo-app.exe", Buffer.from([0, 1]));
  repo.track();
  repo.write("tools/run.sh", "cargo run -p reo-cli");
  repo.write("site/config", "https://apex-racers.example");
  repo.write("web/db.ts", "get('ar_theme')");
  const result = repo.run();
  assert.equal(result.status, 1);
  for (const file of ["api.cs", "cli.rs", "guide.md", "reo-app.exe", "run.sh", "site/config", "db.ts"])
    assert.ok(result.stderr.includes(file), result.stderr);
});

test("checks symlink names without reading their targets", t => {
  const repo = fixture(t);
  const link = path.join(repo.cwd, "tools/reo");
  repo.write("tools/reo/example", "");
  repo.track();
  rmSync(link, { recursive: true });
  repo.write("private/example", "ApexRacers");
  // Windows junctions can be created without symlink privileges.
  symlinkSync(path.join(repo.cwd, "private"), link, "junction");
  const result = repo.run("--inventory");
  assert.equal(result.status, 1, result.stderr);
  const records = JSON.parse(result.stdout);
  assert.equal(records.length, 1);
  const [record] = records;
  assert.equal(record.path, "tools/reo");
  assert.deepEqual(record.lines, []);
});

test("limits each exception to its reviewed path and matching lines", t => {
  const repo = fixture(t);
  repo.write("reader.rs", "read(\"REOINDEX\");\n");
  const [record] = JSON.parse(repo.run("--inventory").stdout);
  assert.equal(record.path, "reader.rs");
  assert.match(record.digest, /^sha256:[0-9a-f]{64}$/);
  assert.deepEqual(record.lines, [1]);
  repo.write("scripts/legacy-identifiers.json", JSON.stringify({
    "Verify historical tapes": { "reader.rs": record.digest },
  }));
  repo.write("reader.rs", "// unrelated\r\nread(\"REOINDEX\");\r\n");
  assert.equal(repo.run().status, 0);
  repo.write("reader.rs", "write(\"REOINDEX\");");
  assert.match(repo.run().stderr, /reader\.rs/);
  repo.write("reader.rs", "read(\"REOINDEX\");\nread(\"REOINDEX\");");
  repo.write("other.rs", "read(\"REOINDEX\");");
  const result = repo.run();
  assert.equal(result.status, 1);
  assert.match(result.stderr, /reader\.rs/);
  assert.match(result.stderr, /other\.rs/);
});

test("rejects stale or unexplained exceptions", t => {
  const repo = fixture(t);
  repo.write("guide.md", "APEX<b>//</b>RACERS\napex-e2e\nREO_APP\nar_token\nReoTape\nLegacyReo");
  const [record] = JSON.parse(repo.run("--inventory").stdout);
  assert.deepEqual(record.lines, [1, 2, 3, 4, 5, 6]);
  const paths = { "guide.md": record.digest };
  repo.write("scripts/legacy-identifiers.json", JSON.stringify({ " ": paths }));
  assert.equal(repo.run().status, 1);
  repo.write("scripts/legacy-identifiers.json", JSON.stringify({ "Old artwork": paths, "Tape fixture": paths }));
  assert.equal(repo.run().status, 1);
  repo.write("scripts/legacy-identifiers.json", JSON.stringify({ "Old artwork": paths }));
  repo.write("guide.md", "Fennec Racing");
  assert.match(repo.run().stderr, /Stale exception: guide.md/);
});

test("keeps private, ignored and binary content out of the inventory", t => {
  const repo = fixture(t);
  repo.write("private/notes", "ApexRacers");
  repo.write(".gitignore", "generated/\n");
  repo.write("generated/output", "reo-cli");
  repo.write("binary", Buffer.from("\0REO-TAPE"));
  repo.write("normal.txt", "reopen, reorder, stereo, Apex GT3, car_number");
  const result = repo.run("--inventory");
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), []);
});

test("the checkout contains only reviewed legacy identifiers", () => {
  const result = spawnSync(process.execPath, [command], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
});

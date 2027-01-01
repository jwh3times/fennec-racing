import { execFileSync, spawnSync } from "node:child_process";
import { randomBytes, randomUUID } from "node:crypto";
import { appendFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { deploy } from "./insights-deployment.mjs";
import { authorize } from "./insights-identity.mjs";

const head = execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim();
const env = process.env;
let release;
if (env.GITHUB_ACTIONS === "true") {
  if (env.GITHUB_SHA !== head || env.RELEASE_SHA !== head) throw new Error("Unexpected deployment revision");
  await authorize(head);
  release = { sha: head, version: env.RELEASE_VERSION };
} else if (process.argv[2] === "--local") {
  const selection = execFileSync(process.execPath, ["scripts/release.mjs", "insights"], { encoding: "utf8" });
  if (!selection) process.exit(0);
  release = Object.fromEntries(selection.trim().split("\n").map(line => line.split("=")));
} else throw new Error("Use --local for an isolated rehearsal outside Actions");

const id = "insights-" + randomUUID();
const db = id + "-db";
const api = id + "-api";
const worker = id + "-worker";
const docker = (...args) => execFileSync("docker", args, { encoding: "utf8" }).trim();

function build(file) {
  const input = execFileSync("git", ["archive", head + ":products/insights"], { maxBuffer: 100_000_000 });
  return execFileSync("docker", ["build", "-q", "-f", file, "-"], {
    input, encoding: "utf8", stdio: ["pipe", "pipe", "inherit"],
  }).trim();
}

async function probe(...args) {
  for (let i = 0; i < 45; i++) {
    const result = spawnSync("docker", ["exec", db, ...args], { encoding: "utf8", timeout: 5000 });
    if (result.status === 0 && result.stdout.trim() === "Healthy") return true;
    await sleep(1000);
  }
  return false;
}

// A single Docker name per role fences duplicate starts. Both owners use the
// same validated build to exercise changing authority independently of versions.
function isolatedTarget(images) {
  const signingKey = randomBytes(64).toString("base64");
  function owner(name) {
    return docker("ps", "-a", "--filter", "name=^/" + name + "$", "--format", '{{.Label "publisher"}}') || null;
  }
  return {
    status: () => ({ publisher: owner(api), writer: owner(worker) }),
    disable: () => docker("rm", "-f", api),
    drain: () => docker("rm", worker),
    publish(publisher) {
      docker("run", "-d", "--name", api, "--network", id, "--label", "publisher=" + publisher,
        "-e", "ASPNETCORE_ENVIRONMENT=Development", "-e", "JWT_SIGNING_KEY=" + signingKey,
        "-e", "DATABASE_CONNECTION_STRING=Host=" + db + ";Database=postgres;Username=postgres;Password=fixture",
        images.api);
    },
    ready: () => probe("wget", "-qO-", "-T", "2", "http://" + api + ":8080/ready"),
    ingest(publisher) {
      const result = docker("run", "--name", worker, "--network", "none", "--label", "publisher=" + publisher,
        images.worker, "--fixture");
      if (result !== "Synthetic active seasons: 501,503") throw new Error("Worker fixture failed");
    },
  };
}

const images = { api: build("Dockerfile"), worker: build("ingestion.Dockerfile") };
docker("network", "create", "--internal", id);
try {
  docker("run", "-d", "--name", db, "--network", id, "-e", "POSTGRES_PASSWORD=fixture",
    "-e", "PGPASSWORD=fixture", "postgres:18-alpine");
  if (!await probe("psql", "-h", "127.0.0.1", "-U", "postgres", "-Atc", "SELECT 'Healthy'")) {
    throw new Error("Database unavailable");
  }
  const receipt = await deploy(isolatedTarget(images), release, head);
  const record = JSON.stringify({ ...receipt, images });
  console.log(record);
  if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, "Insights rehearsal\n\n    " + record + "\n");
} finally {
  for (const name of [worker, api, db]) {
    spawnSync("docker", ["rm", "-fv", name], { stdio: "ignore" });
  }
  docker("network", "rm", id);
}

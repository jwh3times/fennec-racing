import assert from "node:assert/strict";
import test from "node:test";
import { handover, deploy } from "./insights-deployment.mjs";

test("deployment records the validated release only after readiness and a complete round trip", async () => {
  const sha = "1".repeat(40);
  let publisher = null, writer = null;
  const target = {
    async status() { return { publisher, writer }; },
    async disable() { publisher = null; },
    async drain() { writer = null; },
    async publish(owner) { publisher = owner; },
    async ready() { return true; },
    async ingest(owner) { writer = owner; },
  };
  const release = { version: "0.1.20", sha };
  await assert.rejects(deploy(target, release, "2".repeat(40)), /release/);
  await assert.rejects(deploy(target, { ...release, sha: "invalid" }, "invalid"), /release/);
  await assert.rejects(deploy(target, { sha, version: "latest" }, sha), /release/);
  assert.equal(publisher, null);
  assert.deepEqual(await deploy(target, release, sha), {
    version: "0.1.20", sha, ready: true, publishers: ["original", "suite", "original", "suite"],
  });
  assert.equal(writer, "suite");
});

test("handover and reversal drain outgoing authority and withhold ingestion on failed readiness", async () => {
  const events = [];
  let publisher = "original", writer = "original", healthy = true;
  const target = {
    async status() { return { publisher, writer }; },
    async disable() { events.push("disable " + publisher); publisher = null; },
    async drain() { events.push("drain " + writer); writer = null; },
    async publish(owner) { events.push("publish " + owner); publisher = owner; },
    async ready() { return healthy; },
    async ingest(owner) { events.push("ingest " + owner); writer = owner; },
  };
  await handover(target, "original", "suite");
  await handover(target, "suite", "original");
  assert.deepEqual(events, [
    "disable original", "drain original", "publish suite", "ingest suite",
    "disable suite", "drain suite", "publish original", "ingest original",
  ]);
  healthy = false;
  await assert.rejects(handover(target, "original", "suite"), /readiness/);
  assert.deepEqual(await target.status(), { publisher: null, writer: null });
  assert.equal(events.filter(e => e.startsWith("ingest")).length, 2);
  publisher = "original";
  writer = "suite";
  await assert.rejects(handover(target, "original", "suite"), /authority/);
  writer = "original";
  target.drain = async () => {};
  await assert.rejects(handover(target, "original", "suite"), /drain/);
  assert.equal(publisher, null);
  writer = null;
  healthy = true;
  target.ingest = async () => {};
  await assert.rejects(handover(target, null, "suite"), /authority/);
});

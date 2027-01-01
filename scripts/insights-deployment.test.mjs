import assert from "node:assert/strict";
import test from "node:test";
import { handover, deploy, fencedTarget } from "./insights-deployment.mjs";

test("retired publishers cannot deploy or run ingestion after either transfer", async () => {
  const calls = [];
  let healthy = false;
  const target = fencedTarget({
    publish: owner => calls.push("publish " + owner),
    ingest: owner => calls.push("ingest " + owner),
    disable() {}, drain() {}, ready: () => healthy,
  });
  assert.throws(() => target.grant(null), /authority/);
  await assert.rejects(target.publish(null), /retired/);
  await assert.rejects(target.ingest(null), /retired/);
  target.grant("original");
  await assert.rejects(target.ingest(null), /retired/);
  assert.throws(() => target.grant("suite"), /authority/);
  await assert.rejects(target.ingest("original"), /retired/);
  assert.equal(await target.ready(), false);
  await assert.rejects(target.ingest("original"), /retired/);
  await target.disable();
  healthy = true;
  await handover(target, null, "original");
  for (const [from, to] of [["original", "suite"], ["suite", "original"]]) {
    await handover(target, from, to);
    await assert.rejects(target.publish(from), /retired/);
    await assert.rejects(target.ingest(from), /retired/);
  }
  await target.disable();
  await assert.rejects(target.ingest("original"), /retired/);
  assert.throws(() => target.grant("suite"), /authority/);
  assert.deepEqual(calls, ["publish original", "ingest original", "publish suite",
    "ingest suite", "publish original", "ingest original"]);
});

test("deployment records the validated release only after readiness and a complete round trip", async () => {
  const sha = "1".repeat(40);
  const target = fencedTarget({
    disable() {}, drain() {}, publish() {}, ready: () => true, ingest() {},
  });
  const release = { version: "0.1.20", sha };
  await assert.rejects(deploy(target, release, "2".repeat(40)), /release/);
  await assert.rejects(deploy(target, { ...release, sha: "invalid" }, "invalid"), /release/);
  await assert.rejects(deploy(target, { sha, version: "latest" }, sha), /release/);
  assert.equal(target.status().publisher, null);
  assert.deepEqual(await deploy(target, release, sha), {
    version: "0.1.20", sha, ready: true, publishers: ["original", "suite", "original", "suite"],
  });
  assert.equal(target.status().writer, "suite");
});

test("handover and reversal drain outgoing authority and withhold ingestion on failed readiness", async () => {
  const events = [];
  let publisher = "original", writer = "original", healthy = true;
  const target = {
    grant() {},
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

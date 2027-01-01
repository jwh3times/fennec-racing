// Each rehearsal runs in one serialized process. Keep authority separate
// from the containers, especially while the one-shot worker is idle.
export function fencedTarget(runtime) {
  let publisher = null;
  let writer = null;
  return {
    status: () => ({ publisher, writer }),
    grant(owner) {
      if (!owner || publisher || writer) throw new Error("Conflicting deployment authority");
      publisher = owner;
    },
    async disable() {
      publisher = null;
      await runtime.disable();
    },
    async drain() {
      await runtime.drain();
      writer = null;
    },
    async publish(owner) {
      if (!publisher || owner !== publisher) throw new Error("Denied retired publisher");
      await runtime.publish(owner);
    },
    async ready() {
      if (!await runtime.ready()) return false;
      writer = publisher;
      return true;
    },
    async ingest(owner) {
      if (!publisher || owner !== publisher || owner !== writer) throw new Error("Denied retired writer");
      await runtime.ingest(owner);
    },
  };
}

export async function deploy(target, { version, sha }, head) {
  if (!/^\d+\.\d+\.\d+$/.test(version) || !/^[a-f0-9]{40}$/.test(sha) || sha !== head) {
    throw new Error("Invalid Insights release");
  }
  const publishers = [];
  for (const owner of ["original", "suite", "original", "suite"]) {
    await handover(target, publishers.at(-1) ?? null, owner);
    publishers.push(owner);
  }
  return { version, sha, ready: true, publishers };
}

export async function handover(target, outgoing, incoming) {
  const before = await target.status();
  if (before.publisher !== outgoing || before.writer !== outgoing || outgoing === incoming) {
    throw new Error("Unexpected deployment authority");
  }
  if (outgoing) {
    await target.disable();
    await target.drain();
    const stopped = await target.status();
    if (stopped.publisher || stopped.writer) throw new Error("Failed to drain outgoing deployment");
  }
  target.grant(incoming);
  await target.publish(incoming);
  if (!await target.ready()) {
    await target.disable();
    throw new Error("API readiness failed");
  }
  await target.ingest(incoming);
  const after = await target.status();
  if (after.publisher !== incoming || after.writer !== incoming) throw new Error("Missing deployment authority");
}

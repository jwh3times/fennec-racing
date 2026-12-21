import { readFileSync } from "node:fs";
import kit from "../assets/brand/kit.json" with { type: "json" };

const jobs = ["overlays", "insights", "site"];

function affected(file) {
  // The Driver Privacy Contract pins this document's digest.
  if (file === "products/insights/docs/design/driver-acceptance-and-rollout.md") return ["insights"];
  if (file.endsWith(".md") || /^(\.agents|\.claude|\.codex)\//.test(file) ||
      file === "skills-lock.json") return [];
  if (file.startsWith("products/overlays/")) return ["overlays"];
  if (file.startsWith("products/insights/")) return ["insights"];
  if (file.startsWith("site/")) return ["site"];
  if (file.startsWith("assets/brand/") || /^scripts\/brand(\.test)?\.mjs$/.test(file)) {
    if (!Array.isArray(kit.consumers) || !kit.consumers.length ||
        !kit.consumers.every(name => jobs.includes(name))) {
      throw new Error("Declare affected brand consumers in assets/brand/kit.json");
    }
    return kit.consumers;
  }
  return ["overlays", "insights"];
}

const input = readFileSync(0, "utf8");
if (process.argv[2] === "plan") {
  const selected = new Set(input.replace(/\0$/, "").split("\0").flatMap(affected));
  for (const job of jobs) console.log(`${job}=${selected.has(job)}`);
} else if (process.argv[2] === "gate") {
  const needs = JSON.parse(input);
  if (needs.plan.result !== "success") throw new Error("Suite checks or routing failed");
  for (const job of jobs) {
    const selected = needs.plan.outputs[job];
    const result = needs[job].result;
    if ((selected === "true" && result === "success") ||
        (selected === "false" && result === "skipped")) continue;
    throw new Error(`${job}: selected=${selected}, result=${result}`);
  }
} else {
  throw new Error("Expected plan or gate");
}

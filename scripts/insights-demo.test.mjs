import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

test("Insights offers synthetic comparisons before sign-in", () => {
  const page = readFileSync(new URL("../site/insights.html", import.meta.url), "utf8");
  assert.match(page, /Synthetic data/);
  assert.doesNotMatch(page, /<(script|iframe|form)\b/i);
  assert.match(page, /href="https:\/\/insights\.fennecracing\.com\/dashboard"/);
  assert.equal(page.match(/type="radio" name="lap"/g)?.length, 3);
  assert.match(page, /1:42\.220 is faster than 92 of 100/);
  assert.match(page, /1:43\.220 is faster than 68 of 100/);
  assert.match(page, /1:44\.220 is faster than 30 of 100/);
});

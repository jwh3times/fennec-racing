import assert from "node:assert/strict";
import test from "node:test";
import { preview } from "./domain-routing.mjs";
import { rememberDestination, signInDestination } from "../products/insights/web/src/utils/signInDestination.ts";

const legacy = "https://apexracers.gg";
const site = "https://fennecracing.com";
const www = "https://www.fennecracing.com";
const app = "https://insights.fennecracing.com";
const evidence = { neverActive: true, noRecords: true, noOutstanding: true };
const now = Date.parse("2030-01-01");
const certificates = Object.fromEntries([legacy, site, www, app].map(origin => [origin, {
  authorized: true, subjectaltname: "DNS:" + new URL(origin).hostname,
  valid_from: "2029-01-01", valid_to: "2031-01-01",
}]));
const ready = { now, certificates, evidence, phase: "temporary" };
const page = (url, method = "GET") => new Request(url, { method, headers: { accept: "text/html" } });

test("public redirects make one hop and only become permanent after validation", () => {
  for (const [phase, status] of [["temporary", 302], ["validated", 301]]) {
    const { route } = preview({ ...ready, phase });
    for (const [source, target] of [
      [www + "/download", site + "/download"],
      [www + "/", site + "/"],
      [legacy + "/", site + "/insights#"],
    ]) {
      const response = route(page(source));
      assert.equal(response.status, status);
      assert.equal(response.headers.get("location"), target);
      assert.equal(route(page(target)), null);
    }
  }
});

test("bookmarks keep only app queries through sign-in and stay temporary", () => {
  const { route } = preview({ ...ready, phase: "validated" });
  const pages = [
    "login", "terms", "privacy", "series", "cars", "tracks", "dashboard", "my-laps",
    "telemetry", "profile", "support", "settings", "analytics", "progression",
    "recommendations", "races", "leaderboards", "compare", "live", "admin", "cars/1",
    "tracks/2", "cars/%31", "races/345", "series/7/schedule", "series/7/standings", "series/7/weeks/0",
    "series/7/weeks/0/strategy", "series/7/weeks/0/cars/1/percentile", "Settings/",
    "support?topic=laps", "recommendations?seriesId=7&raceWeekIndex=0",
  ];
  for (const path of pages) {
    const junk = "token=x&next=https://example.org&seriesId=bad&topic=//example.org&raceWeekIndex=-1";
    const result = route(page(legacy + "/" + path + (path.includes("?") ? "&" : "?") + junk));
    assert.equal(result.status, 302);
    const target = result.headers.get("location");
    assert.equal(target, app + "/" + path + "#");
    assert.equal(route(page(target)), null);
    assert.equal(signInDestination(rememberDestination(new URL(target))), "/" + path);
  }
  const mixed = route(page(legacy + "/login?seriesId=1&topic=laps&raceWeekIndex=2"));
  assert.equal(mixed.headers.get("location"), app + "/login#");
});

test("only document reads move and unknown bookmarks recover without echoing input", async () => {
  const { route } = preview(ready);
  for (const host of [www, legacy]) {
    for (const path of [
      "/reset-password", "/VERIFY-email/", "/cancel-deletion", "/forgot-password",
      "/api", "/API/auth/callback", "/auth/callback", "/callback", "/oauth/callback",
      "/%61pi/auth", "/%72eset-password", "/icons/icon", "/fonts/font", "/api%2Fauth", "/bad%zz",
      "/%2561pi/auth",
      "/assets/chunk", "/theme-bootstrap.js", "/fonts/font.woff2", "/favicon.ico",
    ]) assert.equal(route(page(host + path + "?token=example")), null, path);
    assert.equal(route(page(host + "/login", "POST")), null);
    assert.equal(route(new Request(host + "/login")), null);
    assert.equal(route(new Request(host + "/login", {
      headers: { accept: "text/html", "sec-fetch-dest": "empty" },
    })), null);
    assert.equal(route(page(host + "/login", "HEAD")).status, 302);
  }
  for (const path of [
    "/missing", "/missing%20page", "/cars/abc", "/cars%2F1", "//other", "/series/4/weeks/2/extra",
  ]) {
    const response = route(page(legacy + path + "?token=example"));
    assert.equal(response.status, 404);
    assert.match(response.headers.get("content-type"), /text\/html/);
    assert.equal(response.headers.get("referrer-policy"), "no-referrer");
    const html = await response.text();
    assert.match(html, /Fennec Insights/);
    assert.ok(html.includes(app + "/login"));
    assert.ok(html.includes(site + "/insights"));
    assert.ok(!html.includes("example"));
  }
  assert.equal(await route(page(legacy + "/missing", "HEAD")).text(), "");
});

test("switch blocks on uncertain consent or invalid certificate evidence", () => {
  for (const key of Object.keys(evidence)) {
    for (const value of [false, undefined, "yes"]) {
      assert.throws(() => preview({ ...ready, evidence: { ...evidence, [key]: value } }), /consent/);
    }
  }
  for (const host of [legacy, site, www, app]) {
    for (const invalid of [
      { authorized: false }, { subjectaltname: "DNS:wrong.invalid" },
      { valid_from: "2030-01-02" }, { valid_to: "2030-01-01" }, { valid_to: "bad" },
    ]) {
      const broken = { ...certificates, [host]: { ...certificates[host], ...invalid } };
      assert.throws(() => preview({ ...ready, certificates: broken }), /certificate/);
    }
  }
});

test("restoring callbacks and restoring page routing are independent", () => {
  const oldCallback = legacy + "/api/auth/callback";
  const newCallback = app + "/api/auth/callback";
  const switched = preview({ ...ready, callbackOrigin: app });
  assert.equal(switched.callback, newCallback);
  assert.equal(switched.APP_BASE_URL, app);
  assert.equal(switched.route(page(newCallback)), null);
  const callbacksBack = preview({ ...ready, callbackOrigin: legacy });
  assert.equal(callbacksBack.callback, oldCallback);
  assert.equal(callbacksBack.route(page(oldCallback)), null);
  assert.equal(callbacksBack.route(page(legacy + "/login")).status, 302);
  const routesBack = preview({ phase: "original", callbackOrigin: app });
  assert.equal(routesBack.callback, newCallback);
  assert.equal(routesBack.route(page(legacy + "/login")), null);
  assert.equal(routesBack.route(page(www + "/")), null);
  assert.equal(routesBack.APP_BASE_URL, legacy);
  assert.equal(preview().callback, oldCallback);
  assert.throws(() => preview({ ...ready, phase: "unknown" }), /phase/);
  assert.throws(() => preview({ ...ready, callbackOrigin: site }), /callback/);
});

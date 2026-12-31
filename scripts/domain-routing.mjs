import { checkServerIdentity } from "node:tls";

const legacy = "https://apexracers.gg";
const site = "https://fennecracing.com";
const www = "https://www.fennecracing.com";
const app = "https://insights.fennecracing.com";

// Match App.tsx, including the router's case and trailing slash tolerance.
const pages = new Set([
  "/login", "/terms", "/privacy", "/series", "/cars", "/tracks", "/dashboard",
  "/my-laps", "/telemetry", "/profile", "/support", "/settings", "/analytics",
  "/progression", "/recommendations", "/races", "/leaderboards", "/compare", "/live", "/admin",
]);
const detail = /^\/(?:cars|tracks|races)\/\d+$/;
const series = /^\/series\/\d+\/(?:schedule|standings|weeks\/\d+(?:\/strategy|\/cars\/\d+\/percentile)?)$/;

function bookmark(url, path) {
  const target = new URL(app + url.pathname);
  if (path === "/recommendations") {
    for (const key of ["seriesId", "raceWeekIndex"]) {
      const value = url.searchParams.get(key);
      if (/^\d+$/.test(value)) target.searchParams.set(key, value);
    }
  }
  const topic = url.searchParams.get("topic");
  if (path === "/support" && topic && /^[a-z-]+$/.test(topic)) target.searchParams.set("topic", topic);
  return target.href;
}

function staysLocal(request, pathname) {
  if (!["GET", "HEAD"].includes(request.method)) return true;
  const dest = request.headers.get("sec-fetch-dest");
  if (dest ? dest !== "document" : !request.headers.get("accept")?.includes("text/html")) return true;
  return /^\/(api|assets|fonts|icons|reset-password|verify-email|cancel-deletion|forgot-password)(\/|$)/i.test(pathname)
    || /\/callback(\/|$)/i.test(pathname)
    || /\.[^/]+$/.test(pathname)
    || pathname.includes("%");
}

function recovery(method) {
  const body = `<!doctype html><html lang="en"><meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>Page not found | Fennec Insights</title>
    <main><h1>Fennec Insights</h1><p>We couldn't find this ApexRacers page.</p>
    <p><a href="${app}/login">Sign in to Insights</a> or
    <a href="${site}/insights">explore lap comparisons</a>.</p></main></html>`;
  return new Response(method === "HEAD" ? null : body, {
    status: 404,
    headers: { "content-type": "text/html; charset=utf-8", "referrer-policy": "no-referrer" },
  });
}

// Offline rehearsal. A null response means the original host still handles the request.
export function preview({
  phase = "original", callbackOrigin = legacy, evidence, certificates, now = Date.now(),
} = {}) {
  if (callbackOrigin !== legacy && callbackOrigin !== app) throw new Error("Unknown callback origin");
  const callback = callbackOrigin + "/api/auth/callback";
  if (phase === "original") return { callback, APP_BASE_URL: legacy, route: () => null };
  if (!["temporary", "validated"].includes(phase)) throw new Error("Unknown routing phase");
  for (const key of ["neverActive", "noRecords", "noOutstanding"]) {
    if (evidence?.[key] !== true) throw new Error("Stop for consent review");
  }
  for (const origin of [legacy, site, www, app]) {
    const cert = certificates?.[origin];
    if (cert?.authorized !== true || !(Date.parse(cert.valid_from) <= now && now < Date.parse(cert.valid_to))
        || checkServerIdentity(new URL(origin).hostname, cert)) {
      throw new Error("Check certificate for " + origin);
    }
  }
  const status = phase === "validated" ? 301 : 302;
  function route(request) {
    const url = new URL(request.url);
    const { origin } = url;
    // Classify the spelling the app sees, but keep the original escape sequences in Location.
    let pathname;
    try {
      pathname = decodeURIComponent(url.pathname);
    } catch {
      return null;
    }
    if (staysLocal(request, pathname)) return null;
    if (origin === www) return Response.redirect(site + url.pathname, status);
    if (origin !== legacy) return null;
    // React Router keeps an escaped slash inside its segment.
    if (/%2f/i.test(url.pathname)) return recovery(request.method);
    // Explicit empty fragments prevent inheritance across the change of domain.
    if (pathname === "/") return Response.redirect(site + "/insights#", status);
    const path = pathname.toLowerCase().replace(/\/$/, "");
    if (pages.has(path) || detail.test(path) || series.test(path)) {
      return Response.redirect(bookmark(url, path) + "#", 302);
    }
    return recovery(request.method);
  }
  return { callback, APP_BASE_URL: app, route };
}

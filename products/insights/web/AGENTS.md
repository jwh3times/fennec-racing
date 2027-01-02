# Frontend architecture (`web/`)

Part of the agent guide: the root `AGENTS.md` holds the ground rules, development flow, commands and
testing rules; this file holds the frontend architecture, and loads when work touches `web/`. Edit
this file, not `web/CLAUDE.md`. The [pinned frontend brief][frontend] uses the names from
before the [changes since the import](../IMPORT.md#changes-since-the-import).

[frontend]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/.claude/agents/react-frontend.md

The typed API client is `web/src/services/api.ts`, built on the HTTP core in
`web/src/services/http.ts`'s `createHttpClient(...).request<T>(path, init)` (attaches auth headers,
retries once after silent refresh on 401, maps RFC-7807 errors, throws typed `IRacingNotLinkedError`
and `AccountPendingDeletionError` on their two `409` codes). Add endpoints by calling `request` with `{ method, json }` or `{ method, body }`, plus
an optional `AbortSignal` for cancellable reads — don't reintroduce per-verb helpers. `api.ts` response
types must stay in sync with `ResponseDtos.cs`.

See the [pinned frontend brief][frontend] for `AuthContext`, the 401 interceptor, feature flags,
design tokens and [read-only page resources][resources]. Follow its [Vitest rules][testing].

[resources]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/.claude/agents/react-frontend.md#read-only-page-resources
[testing]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/.claude/agents/react-frontend.md#testing

**Design system:** all sizing is fluid via `clamp()` utility classes in `web/src/index.css` (not
Tailwind breakpoints); use those classes for new UI. Primary accent is **cyan** —
`text/bg/border-primary-container` for all accent use; never hardcode the old greens (`#00FF88`,
`#00e479`, green RGBA glows). `primary-fixed-dim` is the allowed dim-accent token. See the
[class catalog][styling] and the [standard card pattern][cards] for `card-shadow` and `scan-texture`.

[styling]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/.claude/agents/react-frontend.md#styling
[cards]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/.claude/agents/react-frontend.md#standard-card-pattern

## Routing (`web/src/App.tsx`)

Two tiers. **Public** (no AppShell): `/`, `/login`, `/forgot-password`, `/reset-password`,
`/verify-email`, `/cancel-deletion` (the emailed account-deletion cancel link), `/terms`, `/privacy`. Every other route renders inside `AppShell` (Sidebar + TopNav +
Footer); `web/src/App.tsx` is the route list.

- **`RequireAuth`** (wraps the signed-in routes): unauthenticated → `/login`, with the page asked for
  kept in the history entry (`utils/signInDestination`), never in the URL. Signing in, or cancelling
  a pending deletion there, opens that page, or `/dashboard` without one. A deliberate sign-out
  navigates to `/login` itself, or the guard would remember the page it was on.
- **Emailed-link pages** (`/reset-password`, `/verify-email`, `/cancel-deletion`, and
  `/forgot-password`): every `<Link>` out of them sets `reloadDocument`, so the server answers the
  next page and an address change can redirect it without the link's token. A page that follows its
  link on load goes through `features/auth/followOnce`, because the routes remount when the
  signed-in User changes, and the API refuses a second request that overlaps the first.
- **`AdminGuard`** (wraps `/admin`): unauthenticated → `/login`; authed non-admin → `/dashboard`.
- **`RequireFlag`** (wraps iRacing-dependent routes): renders nothing while feature flags for the
  current guest/user/role owner are unresolved, then renders the child when the route's surface is
  available or `ComingSoonPage` otherwise. Auth-independent. `<RequireFlag surface="catalog" />`
  (Series, Schedule, Cars, Tracks) opens under `iracing-live` or `iracing-demo`; a bare
  `<RequireFlag />` is a legacy Driver surface and opens only under Demo, because the server refuses
  those routes under Real provenance (#590). `useIracingSurface()` owns that decision for the guard,
  navigation, alerts, Dashboard, Profile and the series links (`utils/seriesLink`).

## Components, contexts, utilities

- **Components** (`web/src/components/`): `Sidebar` / `TopNav` (nav filtered by the iRacing
  surface via shared `visibleNav`: catalog entries under either flag, Driver entries under Demo
  only), `NotificationsBell` (client-derived alerts via pure
  `deriveAlerts`), `DemoBanner` (shows while `iracing-demo` on), `Footer`, and the SVG charts
  `Sparkline` / `LapTraceChart` / `IRatingCompareChart` (each returns `null` below its minimum data
  points — guard the wrapper) and the `PercentileBadge` ring (always renders its `topSharePercent`).
  `ResourceView` renders a read-only page resource's shared non-data states (loading, error,
  not-linked) and nothing once data arrives, so the page keeps its own data layout; its exported
  `NotLinkedCard` is the no-Claimed-Identity card (a caller-supplied reason plus a link to
  Settings), which `DashboardPage` also renders directly. `CalculationSource` is the controlled
  picker for `PaceSourceContext`'s Lap Evidence Selection: Race Laps only, or Race Laps blended with
  Uploaded Laps, either all of them or only the Sim Session Types the User picks.
  `LoadingIndicator` renders every data-loading message (`ResourceView`'s included): a static,
  full-contrast label in an `<output>` beside a decorative pulsing dot. Other in-progress text, such
  as a button's pending label (`Saving…`) or the telemetry drop zone's heading, stays plain text
  that never pulses. Never put `animate-pulse` on text; a guard test in `LoadingIndicator.test.tsx`
  allows it only on the listed text-free elements (#671).
  `DriverDisclosure` supplies bounded protected personal/shared cards and own-User withdrawal;
  positive protected output remains limited to the controlled synthetic topology.
- **Contexts** (`web/src/context/`): `AuthContext` (signed-in user, login/logout, `alertsEnabled` — a
  thin React binding over the session module, which owns the token pair, claims, persistence, and
  silent refresh), `ThemeContext` (auto/light/dark, persists via `PUT /api/auth/theme`),
  `FeatureFlagContext` (`useFeatureFlags()` exposes `isEnabled` + owner-specific `ready`;
  `useFeatureFlag(key)` handles one key; `useIracingSurface()` owns the provenance and its catalog/Driver surfaces), and
  `PaceSourceContext` (the app-lifetime official-only vs. Uploaded-Lap evidence choice; resets when
  the signed-in User changes).
- **Utilities** (`web/src/utils/`): import the shared `formatLapTime`, `topShareLabel` /
  `percentileLabel` / `expectedPercentileLabel`, `fieldSizeMessage`, `deriveAlerts`, `breadcrumbs`, `raceWeekNumber` / `raceWeekLabel`, `splitLabel`, `unrepresentedEntriesNote`,
  `lapEvidenceLabel` / `lapEvidenceDescription` / `isUploadedEvidence`, `seriesWeekPath`,
  `rememberDestination` / `signInDestination` (the page to open after signing in),
  `deletionDateLabel` / `DELETION_GRACE_DAYS` (an account's deletion due date and grace period) — **don't**
  re-inline these in pages. `raceWeekNumber(index)` / `raceWeekLabel(index)` convert the zero-based
  Race Week Index the API/router carry into the one-based Race Week Number drivers read (`GLOSSARY.md`
  is the canonical definition of both terms); convert only at the display boundary and keep passing
  the original index to `api.ts` calls and route params.

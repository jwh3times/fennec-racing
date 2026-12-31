# Fennec Insights

This [migration snapshot](IMPORT.md) builds and runs as Fennec Insights. Emails, page
branding and some guides still carry ApexRacers names.
Run commands from `products/insights/` unless indicated. The [glossary](GLOSSARY.md)
defines the domain terms. Use isolated synthetic data for local tests.

Lap time percentile tracking and car recommendations for iRacing weekly series. Fennec Insights aggregates iRacing lap time data and shows where you rank by percentile against the full field — so you can pick the car where you are most competitive.

Driver authorization is being integrated. Eligible Demo views remain available, but legacy Real
Driver workflows and telemetry upload/lap routes return unavailable; account, catalog, series and
schedule routes retain independent access. Catalog detail omits private upload overlays. See the
[lifecycle implementation boundary](docs/research/driver-lifecycle-admission-spine.md).

Existing databases must use the forward-only lifecycle migration: it preserves unverified claim
values under a renamed physical column and creates empty authorization tables. Stop old writers
before applying it; an old binary/schema is not a supported recovery path. Ordinary startup has no
usable provider-ownership adapter, selects the independent journal only from complete
`INDEPENDENT_JOURNAL_*` configuration ([adapter](docs/research/independent-journal-adapter.md)),
and stored claims do not grant access. Without that journal (local Compose and CI), Field
Exclusions can't be applied and Real Field statistics stay unavailable; Demo is unaffected.

The current migration also moves legacy Uploaded Laps to `QuarantinedUploadedLaps`, preserving
their original rows and dates while blocking older binary readers on the upgraded schema.
[Migration/restore evidence](docs/research/driver-migration-restore.md) documents the forward-only
chain and physical snapshot rehearsals. Restored primary state alone cannot authorize activation;
independently current enforcement and release history remain required.

## Repo structure

| Path                             | Description                                              |
| -------------------------------- | -------------------------------------------------------- |
| `src/Fennec.Insights.Core/`      | Domain models shared across all projects                 |
| `src/Fennec.Insights.Data/`      | EF Core DbContext, entity configurations, and migrations |
| `src/Fennec.Insights.Api/`       | ASP.NET Core Web API (controllers, services, auth)       |
| `src/Fennec.Insights.Ingestion/` | Background worker that pulls data from the iRacing API   |
| `src/Fennec.Insights.Seeder/`    | CLI tool that seeds synthetic lap time data (idempotent) |
| `src/Fennec.Insights.Tests/`     | xUnit unit and PostgreSQL integration tests              |
| `web/`                           | Vite + React + TypeScript frontend                       |
| `docs/`                          | Public product, roadmap, and documentation-index pages   |

## Prerequisites

- [.NET 10 SDK](https://dotnet.microsoft.com/download)
- [Node.js 26+](https://nodejs.org/)
- Git with read access to the [original repository](https://github.com/jwh3times/apexracers)
  for the [legacy API restore test](IMPORT.md#verify-independently).
- Docker with Compose: either [Docker Desktop](https://www.docker.com/products/docker-desktop/) or
  [Docker Engine](https://docs.docker.com/engine/install/) plus the
  [Compose plugin](https://docs.docker.com/compose/install/linux/) (the native Engine setup is
  validated on Fedora/Linux). Keep the engine running for the full backend test suite.
- iRacing OAuth credentials are optional; see [iRacing OAuth credentials](#iracing-oauth-credentials).

## Local development setup

### 1. Clone and configure environment

```bash
cd products/insights  # from the Fennec Racing checkout
cp .env.example .env
```

Open `.env` and fill in local values before running the API. `JWT_SIGNING_KEY` is
required and must be **at least 32 bytes** — generate one with
`openssl rand -base64 48`. Live iRacing and email credentials are optional for most
local development.

### 2. Start the database

```bash
docker compose up -d postgres pgadmin
```

PostgreSQL will be available on `localhost:5432`. pgAdmin is available at `http://localhost:5050` (login: `admin@fennecracing.com` / `admin`).

The local database and role are both `fennec_insights`. PostgreSQL creates them only on an empty
volume, so a volume from before the rename still holds `apexracers`. With the old names in `.env`
the containers can still use it, but commands run on the host and the browser tests expect the new
ones. Removing the volume starts fresh and deletes its data.

### 3. Apply database migrations

Install the EF Core CLI tool if you haven't already (`dotnet tool install --global dotnet-ef`), then:

```bash
dotnet ef database update --project src/Fennec.Insights.Data --startup-project src/Fennec.Insights.Api
```

### 4. Run the API

```bash
dotnet run --project src/Fennec.Insights.Api
```

The API starts on `http://localhost:5000`. In Development, the Scalar API reference is available at
`http://localhost:5000/scalar/v1`, backed by the OpenAPI document at
`http://localhost:5000/openapi/v1.json`.

Startup admin seeding uses `ADMIN_SEED_EMAILS`, a comma-separated list of addresses. A matching
account must already have a confirmed email before it can be promoted — which now happens as part
of ordinary sign-up, since registration emails a confirmation link and the account cannot sign in
until it is followed. Existing Admin memberships are preserved. Maintainer bootstrap steps live in
the private companion's deployment runbook.

### 5. Run the frontend

```bash
cd web
npm ci
npm run dev
```

The dev server starts on `http://localhost:5173`. All `/api` requests are proxied to the API automatically.

`http://localhost:5173/` serves the public marketing landing page (no login required). The authenticated app starts at `/dashboard` — register or log in to access it.

Registering does not sign you in: the API emails a confirmation link and the account stays inactive
until it is followed. Locally the email lands in the mail drop described under
[Transactional email](#transactional-email) rather than a real inbox — open the `verify-email` link
from the JSON file there, then sign in. Registration answers the same way whether or not the address
already has an account, so a stale acknowledgement is not a sign anything went wrong; if you never
receive the link for an address you own, request a password reset instead, which also confirms it.

### 6. Seed the database (optional)

Return to `products/insights/` in a separate terminal.
Use the fully synthetic catalog in an isolated local database. The seeder applies pending migrations first:

```bash
dotnet run --project src/Fennec.Insights.Seeder -- --ci --demo
```

The seeder is idempotent — safe to run multiple times.

After a completed Demo teardown, ordinary seeders stay fenced against reopening the old preview.
Start a fresh synthetic collection explicitly, then verify it before enabling Demo:

```bash
dotnet run --project src/Fennec.Insights.Seeder -- --new-preview --ci --demo
```

Keep Demo disabled during purge and reseeding. Controlled
synthetic Driver grants must first be unlinked and their response writers drained through the
lifecycle; the purge refuses to erase an active association directly.

Before enabling the `iracing-demo` feature flag in an environment (or after purging the demo dataset
with `src/Fennec.Insights.Data/Seeds/purge_demo_data.sql`), run the mechanical verification gate instead of
eyeballing the DB:

```bash
dotnet run --project src/Fennec.Insights.Seeder -- --verify-demo      # exit 0 iff the demo surface is fully seeded
dotnet run --project src/Fennec.Insights.Seeder -- --verify-teardown  # exit 0 iff no demo data remains (post-purge)
```

Both print one `[PASS]`/`[FAIL]` line per check (cache-key family, recent-race links, cache freshness, synthetic races,
BoP/weather, the `iracing-demo` flag row) and exit non-zero on any failure — CI/deploy scripts can gate
on the exit code. `--demo` runs `--verify-demo` automatically at the end of seeding and fails the run if
it doesn't pass. Recent Races is built from the Demo Driver's persisted synthetic results; verification
also requires a nonempty recent-race cache whose links resolve to persisted Subsessions. Rerun `--demo`
to replace an older cache containing broken race links.

Demo and Real evidence use explicit provenance namespaces; expiry and numeric IDs do not
identify origin. Demo misses stay offline, and Real acquisition requires Demo teardown.
Existing databases require a controlled Demo reseed after the provenance migration; legacy
copies remain unavailable pending reconciliation. Read the
[migration and verification evidence](docs/research/demo-acquisition-provenance.md) before
changing caches, seeding, teardown or recovery.

Migration `20261005162541_EvidenceCopyFencing` requires Demo disabled and physically purged before
it applies. Stop old API, ingestion and seeder writers before deployment; after migration, deploy
only the new writers, seed a fresh Demo dataset and verify it before restoring Demo. Existing
Real/Unknown copies receive no inferred purpose. Read the
[writer inventory and copy-fence evidence](docs/research/driver-copy-writer-inventory.md) for the
forward-only cutover, expiry/dependency checks and limits on backup/log-retention claims.

### 7. Run the ingestion worker (optional)

For migration rehearsals, keep the scheduled worker paused. Use the
[isolated ingestion check](IMPORT.md#isolated-ingestion-check) to run the
active-season filter once on synthetic data without credentials.

The following command starts the scheduled worker outside the rehearsal.

```bash
dotnet run --project src/Fennec.Insights.Ingestion
```

The scheduled worker needs all four `IRACING_*` settings to start. Real acquisition is currently closed, so
each run stops before its first iRacing call and persists nothing (see `src/AGENTS.md`, "iRacing
data ingestion"). Use the Seeder for local data.

## Ports

All ports used across the project's config files (`docker-compose.yml`, `Dockerfile`, `launchSettings.json`, `vite.config.ts`, the Playwright configs, and the `.env` files):

| Port   | Service                  | Defined in                                                                                          | Notes                                                                   |
| ------ | ------------------------ | --------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `5432` | PostgreSQL               | `docker-compose.yml` (`${POSTGRES_PORT:-5432}:5432`), `launchSettings.json`, `.env`                 | Host port; override with `POSTGRES_PORT`                                |
| `5050` | pgAdmin (host)           | `docker-compose.yml` (`${PGADMIN_PORT:-5050}:80`)                                                   | Host port; override with `PGADMIN_PORT`                                 |
| `8080` | API (Docker)             | `docker-compose.yml` (`${API_PORT:-8080}:8080`), `Dockerfile` (`EXPOSE`), `.env`, `web/.env.docker` | Host port; override with `API_PORT`. Container always listens on `8080` |
| `5000` | API (local `dotnet run`) | `launchSettings.json`, `vite.config.ts` (proxy fallback)                                            | Default when running the API directly                                   |
| `5173` | Vite dev server          | `vite.config.ts` (`server.port`, `strictPort`)                                                      | Fails if the port is taken; the API's `ViteDev` CORS origin expects it  |
| `4173` | Vite preview             | `vite.config.ts` (`preview.port`, `strictPort`)                                                     | `npm run preview`; fails if the port is taken                           |
| `8185` | Privacy test host        | `web/playwright.privacy.config.ts`, `src/Fennec.Insights.Tests/References/BrowserFixture.cs`        | Synthetic browser/privacy rehearsal only                                |
| `8186` | BrowserDemoHost          | `web/playwright.privacy.config.ts`, `src/Fennec.Insights.Tests/References/BrowserDemoHost.cs`       | Synthetic browser/privacy rehearsal only                                |
| `443`  | API (cloud deployment)   | `web/.env.cloud`                                                                                    | Configure with the maintainer-provided cloud API base URL.              |

The ingestion worker (`ingestion.Dockerfile`) exposes no port — it is a background worker with no HTTP listener.

### Running alongside other local projects

The local host ports above are this project's allocation: slot 0 of a shared scheme (Vite `5173`,
preview `4173`, Postgres `5432`, test/e2e Postgres `5433`/`5434` reserved, pgAdmin `5050`, API
container `8080`), plus the fixed ports `5000`, `8185` and `8186`. Any new local port (a stub,
inspector or extra test host) takes the lowest unused number in the private block `41000`–`41099`.

Every Docker host port is parameterized (`${VAR:-default}`), so only the host-side
mapping ever moves — container ports, the Dockerfile, and the deployed Azure image
are untouched. To shift Fennec Insights off its defaults when another local stack holds
one of them, set `POSTGRES_PORT` / `API_PORT` / `PGADMIN_PORT` in `.env`.

Request flow by mode (the frontend always talks to Vite on `5173`, which proxies `/api` onward):

```text
LOCAL   (npm run dev / dev:all)   :5173 ──/api──▶ :5000 (dotnet API) ──▶ :5432 (Postgres)
DOCKER  (npm run dev:docker)      :5173 ──/api──▶ :8080 (API container) ──▶ :5432 (Postgres)
                                                  pgAdmin → :5050 → (container :80)
CLOUD   (npm run dev:cloud)       :5173 --/api--> :443  configured cloud API host
```

## iRacing OAuth credentials

iRacing issues OAuth clients (`IRACING_CLIENT_ID`, `IRACING_CLIENT_SECRET`) through its
[client registration](https://oauth.iracing.com/oauth2/book/client_registration.html) process. That
page currently says the creation of new client IDs is paused. The ingestion worker and the API's
on-demand fetches both use the Password Limited flow, which also needs a dedicated iRacing account
(`IRACING_USERNAME`, `IRACING_PASSWORD`). Neither host can collect real data yet, with or without
credentials (see `src/AGENTS.md`).

## Transactional email

Account emails are sent through the configured email provider when `ACS_CONNECTION_STRING` is
set: account confirmation, the notice that someone tried to register an address that already has a
confirmed account, password reset, the suspicious sign-in notice, email-change verification and
the notice sent to the old address, and the account-deletion request and its cancellation. The API
uses `APP_BASE_URL` to build account links. Azure mail defaults to
`noreply@fennecracing.com`. An explicit `ACS_SENDER_ADDRESS` overrides the sender.
Replies go to `support@fennecracing.com` in either case. When
`ACS_CONNECTION_STRING` is absent and no local mail drop is configured, the API
logs a warning that the message was withheld. It omits the subject and link
because account links carry credentials.

Run `dotnet test --filter-class Fennec.Insights.Tests.Services.AcsEmailSenderTests`
to check the request serialized by the Azure SDK with a local HTTP handler.
This check needs no Azure credentials and sends no mail.

To follow a reset or confirmation link locally, set `DEV_MAIL_DROP_PATH` to a directory and the
API writes each outbound email there as JSON instead of sending it. `docker compose up` does this
already, dropping mail into `TestResults/mail/` in the product root; the E2E suite reads both links
back out of the same directory. The drop is Development-only — the API refuses to start with
`DEV_MAIL_DROP_PATH` set in any other environment, because the files hold live account links in
cleartext.

The API container runs as a non-root user; on a Linux Docker Engine host (see Prerequisites) the
bind-mounted `TestResults/mail/` keeps the host directory's ownership, so the container's write can
fail silently there and the drop simply stays empty. See the comment on that mount in
`docker-compose.yml` for the fix. Docker Desktop is unaffected.

## Contributing & support

Contributions are welcome — see [CONTRIBUTING.md](../../CONTRIBUTING.md) for the workflow and quality
gates, [docs/](docs/README.md) for public project docs, and [AGENTS.md](AGENTS.md) (with [src/AGENTS.md](src/AGENTS.md) and [web/AGENTS.md](web/AGENTS.md)) for the architectural conventions PRs are expected to follow. By
participating you agree to the [Code of Conduct](../../CODE_OF_CONDUCT.md). For help, bug reports, and
feature requests, see [SUPPORT.md](../../SUPPORT.md); report vulnerabilities privately per
[SECURITY.md](../../SECURITY.md).

## License

This project is licensed under the GNU Affero General Public License v3.0. See [LICENSE](LICENSE) for details.

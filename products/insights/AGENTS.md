# Fennec Insights

Read the [suite instructions](../../AGENTS.md), [glossary](GLOSSARY.md),
[verification guide](docs/agents/verification.md) and relevant [decisions](docs/adr/).
Use [backend](src/AGENTS.md) and [web](web/AGENTS.md) guidance in those trees.
All product paths and commands below start in `products/insights/`. Workflow names
and CI requirements describe the pinned source repository. The suite owns shared
agent setup, policy and release settings. See the [import record](IMPORT.md).

## Ground rules

Check iRacing field shapes against the pinned SDK and approved documentation.
Avoid inferring wire formats from demos. Keep live data, identities and credentials
out of this checkout. Use synthetic catalogs and the local PostgreSQL and Azurite
test fixtures. Keep scheduled ingestion paused and avoid cloud targets during rehearsal.
Use the [isolated ingestion check](IMPORT.md#isolated-ingestion-check) for the worker.

## Commands

Run `dotnet build --configuration Release` and `dotnet test` here. For a focused
run use `dotnet test --filter-class Fennec.Insights.Tests.Models.FieldPercentileTests`.
Docker must be running. The restore fixture needs Git and network access to
the [original source](https://github.com/jwh3times/apexracers).

For coverage from Git Bash, use the product settings and an explicit results directory.

```bash
dotnet test --project src/Fennec.Insights.Tests/Fennec.Insights.Tests.csproj \
  --configuration Release --coverage --coverage-output coverage.cobertura.xml \
  --coverage-output-format cobertura --coverage-settings "$PWD/coverage.runsettings" \
  --report-xunit-trx --report-xunit-trx-filename backend-tests.trx \
  --results-directory "$PWD/TestResults"
```

In `web/` use `npm ci`, `npm run build`, `npm run lint`, `npx prettier --check .`
and `npm run test`. See [web setup](web/README.md) for browser tests.

## Architecture

### Projects

```text
Core  ← no deps          Data  ← EF Core, Npgsql, Azure.Storage.Blobs (references Core)
Api / Ingestion / Seeder ← reference Core + Data (Api and Ingestion never reference each other)
Tests ← xUnit on Microsoft Testing Platform v2 (references Api + Ingestion + Seeder + Core + Data)
```

The test executable uses `xunit.v3.mtp-v2` on Microsoft Testing Platform v2, selected for this product by
`global.json`. Use the current Visual Studio MTP Test Explorer or the current VS Code C# Dev Kit for
IDE discovery/debugging; older VSTest-only environments are unsupported. The coverage command above
writes `TestResults/backend-tests.trx` and `TestResults/coverage.cobertura.xml`.

> **Coverage note:** because Tests references Ingestion and Seeder, both assemblies are in the coverage
> denominator. Microsoft code coverage reads `coverage.runsettings`, which excludes the ingestion
> `Worker` / `Program` I/O shells while their
> decision, mapping, and persistence modules stay covered; it also excludes seeder orchestration/data
> (`Program`, `CiCatalogSeeder`, `CiCatalog`, `Demo.DemoCacheSeeder`) while pure logic like
> `SyntheticLaps` and `Verification.DemoSeedVerifier` stays covered and tested.

Package versions are centrally managed in `Directory.Packages.props` — **never** add `Version="…"` to a
`.csproj`; use `dotnet add package`. `CentralPackageTransitivePinningEnabled=true` is intentional.

See the pinned [API brief][api] for .NET, EF Core and authentication patterns and the
[PostgreSQL brief][postgres] for schemas, indexes and queries. The pinned briefs use the names
from before the [changes since the import](IMPORT.md#changes-since-the-import).

[api]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/.claude/agents/dotnet-api.md
[postgres]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/.claude/agents/postgres-specialist.md

### Backend architecture — `src/AGENTS.md`

The API request flow, Driver lifecycle/privacy/publication boundaries, error handling and middleware,
controllers, services, Core models, iRacing ingestion, and the persist-vs-cache data-source strategy
live in `src/AGENTS.md` (Claude Code loads it through `src/CLAUDE.md` when work touches `src/`).
**Read it before changing anything under `src/`.**

### Frontend architecture — `web/AGENTS.md`

The typed API client, design system, routing guards, and shared components/contexts/utilities live
in `web/AGENTS.md` (loaded through `web/CLAUDE.md`). **Read it before changing anything under `web/`.**

---

## Testing & coverage

Both stacks enforce **85%** coverage. See the pinned [backend test rules][backend-tests]
and [frontend test rules][frontend-tests] for the full procedures.

[backend-tests]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/.claude/agents/dotnet-api.md#tests
[frontend-tests]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/.claude/agents/react-frontend.md#testing

- **Frontend (Vitest):** thresholds (statements/branches/functions/lines) in `vite.config.ts`; CI also
  runs `npx prettier --check .` (the `Format` job — unformatted files block deploy) and `npm run lint`
  (the `Lint` job, Oxlint correctness rules — a required status check) from `web/`.
  Run: `cd web && npx vitest run --coverage`.
- **Backend (.NET, xUnit in `src/Fennec.Insights.Tests/`):** 85% **line and branch** (CI gates both —
  `irongut/CodeCoverageSummary` for line, a `branch-rate` step for branch). Test services + `Core`
  helpers directly; controllers are excluded. Use the native Microsoft Testing Platform test,
  class-filter, and Cobertura commands under [Commands](#commands). Inspect the report with
  `reportgenerator` when needed.
  For Driver publication/drain transport work, read `docs/research/driver-publication-drain-rehearsal.md`
  before extending the dedicated two-process synthetic rehearsal or interpreting its evidence.
- **E2E + accessibility (Playwright):** tests live in `web/e2e/`; run with `npm run test:e2e` against the
  full stack at `http://localhost:8080`. The suite includes axe-core WCAG 2.1 A/AA audits across public
  and authenticated pages (zero-violation gate, `web/e2e/a11y.spec.ts`). A non-blocking per-PR CI workflow
  (`.github/workflows/e2e.yml`) runs the suite. E2E tests are excluded from Vitest coverage.
  See the [Playwright and accessibility instructions][frontend-tests].
- **Browser privacy and restore rehearsals:** `web/playwright.privacy.config.ts` runs the built SPA
  against dedicated synthetic hosts after ordinary E2E; build the solution in Release first. Actual PostgreSQL snapshot/legacy-binary
  tests live in `src/Fennec.Insights.Tests/Restore/` and require the pinned legacy Git commit documented in
  `docs/research/driver-migration-restore.md`; the fixture fetches only the legacy pin. These establish local
  implementation evidence, not production restore or backup certification.
- **Workflow supply chain:** every `uses:` step across `.github/workflows/` (including
  `irongut/CodeCoverageSummary` above) is pinned to a full commit SHA with a trailing `# vX.Y.Z`
  comment rather than a mutable tag — GHSA-j6j2-8f7p-qv9r; the deploy jobs hold `id-token: write`
  against production, and `version.yml`'s job holds the release GitHub App's ruleset-bypass token.
  `.github/dependabot.yml`'s `github-actions` ecosystem reads that trailing comment to keep pins
  current. See the [pinned workflow review rule][review].
- **Test DB providers:** `Helpers/DbContextFactory.Create()` gives the fast tests a fresh **in-memory
  SQLite** database. It validates relational SQL translation and column constraints; `Foreign Keys=False`
  deliberately permits minimal partial fixtures. SQLite does **not** validate production foreign keys,
  schemas, max-length enforcement, or migration fidelity. Tests that depend on Npgsql translation,
  PostgreSQL transactions, or production relational constraints join `PostgreSqlCollection` and use
  `PostgreSqlFixture`: one shared pinned `postgres:18.0-alpine` container, a unique database per test
  (dropped before the collection's next test starts, #568), and `EnsureCreated` against the current
  EF model. That mandatory collection covers the production
  `DateTimeOffset` queries — including Uploaded Lap Race Week scoping (`RecordedAt >= start && RecordedAt
  < end`), which SQLite fails to translate at runtime rather than at compile time — and refresh-token/auth
  persistence invariants, so a running Docker engine is
  required for the full `dotnet test` / coverage commands. The independent-journal tests also need
  it: `IClassFixture<AzuriteFixture>` starts one pinned `azurite:3.37.0` blob emulator per test class
  and a fresh container pair per test (`docs/research/independent-journal-adapter.md`). **Order/project by entity columns before
  constructing a DTO** — ordering by a positional-record DTO property doesn't translate on Npgsql or
  SQLite.

---

## General principles

- Prefer clarity over cleverness.
- Introduce patterns when complexity demands them, not preemptively.
- Each class has one clear responsibility.
- `// TODO:` stubs are fine during scaffolding — always describe what needs implementing.

[review]: https://github.com/jwh3times/apexracers/blob/a152fe3d409ddf8d43109faeef7ebdf701d623df/.claude/agents/code-reviewer.md#security-checks-both

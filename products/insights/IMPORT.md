# Fennec Insights import

This rehearsal uses [ApexRacers at a152fe3](https://github.com/jwh3times/apexracers/tree/a152fe3d409ddf8d43109faeef7ebdf701d623df).
The original repository owns releases and deployments until cutover. Its names
remain in the page branding, emails, some guides and historical records; the solution, binaries
and sign-in identifiers were [renamed after the import](#changes-since-the-import). Read its workflow
and infrastructure references in that context. Keep local test data synthetic.

## Reproduce the selection

Use the [snapshot procedure](../../docs/import-snapshots.md) with the
[Insights pin](../../scripts/import-pins.json). Two unmodified imports checked
1,357 tracked entries each, including the executable hook. Both manifest SHA-256
digests were `8bb6a7809bf92741f3eac38a7c5f5502382d98e87b80e903f0719175ab9384ef`.

For a second pass, traverse the raw manifest in order. For each match append
a rule with keys `path`, `sha256`, `reason` and then `exclude` set to true,
or `to` for the single move. Use source paths and digests and the exact reasons
below. Retain all other entries unchanged, including the product verification
guide, solution checkout attributes, central package versions and web lockfile.

| Paths relative to source | Reason | Action |
| --- | --- | --- |
| `CONTEXT.md` | `product glossary` | Move to `GLOSSARY.md` |
| `.agents/`, `.claude/`, `.codex/`, `.github/`, `docs/agents/` except `verification.md` | `suite configuration and policy` | Exclude |
| Root `CLAUDE.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `SUPPORT.md`, `skills-lock.json`, `package.json`, `.mcp.json` | `suite configuration and policy` | Exclude |
| `scripts/deploy-ingestion*.mjs` | `source deployment` | Exclude |
| Other `.mjs` files under `scripts/` | `suite scripts` | Exclude |
| `infra/.gitkeep` | `empty placeholder` | Exclude |

Two independent runs selected 987 files and excluded 370. The selected manifest
SHA-256 was `ff8d659cd9e8433222e0a8c7ed6b74877c6df1ae6572009edd6c1065f7e6d031`.
In the scratch tree, `git write-tree --prefix=products/insights/` yielded
`294584dda1efbafd7167654d68fe074a296c2f45`. Keep this intermediate tree and
its inventories outside the suite. Compare each path, blob and mode from
`git ls-files --stage products/insights` in both roots against the changes below.

## Adaptations before committing

- Remove local paths and operator links from the guides, writer inventory,
  API and seeder comments. Make paths relative in the historical
  `backend-async-411.json` and `coverage-preservation-408.json` reports.
  Their measurements are historical. The files have new byte digests.
- Link the [glossary](GLOSSARY.md) from suite and product docs and update XML
  comment references. Route contribution, security and agent policy to the suite.
  Link historical automation to the original source. Preserve numbered ADRs,
  research, the [license](LICENSE) and [notices](THIRD_PARTY_NOTICES.md).
  Keep the reviewed `FieldPercentile.cs` byte-identical for catalog admission.
  Its historical `CONTEXT.md` means the Insights glossary. Refresh the privacy
  matrix source digest for the follow-up link relocation only. All matrix
  rows and the catalog review receipt remain unchanged.
- Nest all 309 dated sections under “Before Fennec Racing” in the
  [changelog](CHANGELOG.md). Keep version comparisons pointed at the source.
- Trim trailing blank lines in `DemoTransitionTests.cs`. The restore fixture
  in `LegacyApiProcess.cs` fetches only the pinned historical commit into
  a temporary bare repository and archives it there. Clear read-only Git
  objects before Windows cleanup. Measure Git init, fetch and archive separately.
  The real legacy API and assertions stay intact.

## Changes since the import

Dependency updates are not listed.

- For [suite issue #36](https://github.com/jwh3times/fennec-racing/issues/36), the independent
  journal reads two [record formats](docs/research/independent-journal-adapter.md#record-formats)
  and `INDEPENDENT_JOURNAL_RECORD_FORMAT` chooses the one it writes. The default is the only
  format the source build reads. The change is in `JournalCodec.cs`, `BlobDriverJournal.cs` and
  `IndependentJournalRegistration.cs`.
- The same issue adds `JournalCompatibilityTests`, `ApexRacersAccountLinkTests` and
  `IdentityRenameRollbackTests`. Keep the frozen `apexracers-journal-v1.json` as it is on a
  refresh. The account deletion and Field Exclusion HTTP tests now share `SyntheticAccounts`, the
  migration restore test seeds through `LegacyRestoreDataset.SeedAsync`, and `OrdinaryApiHost`
  also accepts `fennec_insights_test_` databases.
- For [suite issue #54](https://github.com/jwh3times/fennec-racing/issues/54),
  `IdentityRenameRollbackTests` uses `PrimarySnapshot` to exercise
  [rollback on a restored database](docs/research/driver-migration-restore.md#database-and-role-rename).
- For [suite issue #37](https://github.com/jwh3times/fennec-racing/issues/37), the solution, the six
  projects and their folders, namespaces and assemblies changed from `ApexRacers` to
  `Fennec.Insights`. On a refresh, apply the same replacement to the incoming source before
  comparing it: `ApexRacers.<project>` becomes `Fennec.Insights.<project>` for Api, Core, Data,
  Ingestion, Seeder and Tests, in paths and text, and `ApexRacers.sln` becomes
  `Fennec.Insights.sln`. Leave the source projects that `LegacyApiProcess.cs` builds, links to the original repository, the changelog and the records in
  `docs/testing/` other than the privacy matrix. Leave passages about a past run too: the
  reproduction command in `percentile-history-ownership.md`, the scenario record paths in
  `atomic-publication-reservations.md`, the report identity in `backend-async-coverage-drift.md`
  and the input path in `backend-fixture-cost.md`.
- That replacement misses names written another way. Change these by hand: the patterns in
  `coverage.runsettings`, the namespace prefix in `MappedEvidenceContract.cs`, the joined paths in
  `driver-privacy-contract.py`, and the recorded method names that
  `probe-product-coverage-preservation.py` maps to the current ones.
- The catalog review receipt keeps its original paths and digests. `CatalogAdmission.cs` and
  `driver-privacy-contract.py` undo the rename on `using` and `namespace` lines before comparing, so
  the four reviewed files must otherwise stay byte-identical.
- The same issue renames the local and CI database and role to `fennec_insights`, the API reference
  title, the telemetry role name, the pgAdmin sign-in email, the `X-Fennec-Insights-Driver-Evidence-Namespace` header, the
  `FENNEC_INSIGHTS_*` test variables and `AddInsightsDataProtection`. It adds
  `CatalogAdmissionTests`, `MappedEvidenceContractTests` and `TelemetryIdentityTests`.
- For [suite issue #38](https://github.com/jwh3times/fennec-racing/issues/38), sign-in and browser
  storage take these names. Apply them to the incoming source on a refresh:

  | What | ApexRacers | Fennec Insights |
  | --- | --- | --- |
  | Token issuer and audience | `ApexRacers.Api`, `ApexRacers.Web` | `Fennec.Insights.Api`, `Fennec.Insights.Web` |
  | Data Protection application | `ApexRacers` | `Fennec.Insights` |
  | Device cookie | `__Host-apexracers_device` | `__Host-fennec_insights_device` |
  | Device cookie in Development | `apexracers_device` | `fennec_insights_device` |
  | IndexedDB database | `apexracers` | `fennec-insights` |
  | Browser storage keys | `ar_*` | `fennec_insights_*` |
  | Withdrawal signal between tabs | `apexracers-driver-disclosure` | `fennec-insights-driver-disclosure` |

  A deployment that sets `JWT_ISSUER` or `JWT_AUDIENCE` keeps what it sets, so clear them or
  change them with the build. Nothing the browser kept is carried over: everyone signs in again
  with the password they have, and the sidebar and alert choices start at their defaults. The theme
  comes back with the account.
- Each page load deletes what ApexRacers kept in the browser at that address: its session database
  and its preferences, but not an unconfirmed consent withdrawal. An ApexRacers tab still open
  holds the database's deletion back until it closes. The old device cookie expires by itself.
- The database doesn't tell the two builds' refresh tokens apart, so the API still accepts the one an
  open ApexRacers tab holds, and renews it. The production handover ends those sessions
  ([suite issue #69](https://github.com/jwh3times/fennec-racing/issues/69)). Delete the rows of
  `RefreshTokens` rather than revoking them: a revoked token presented again counts as reuse and
  ends that User's new sessions too, while a deleted one is only refused.
- Three places keep the old names on purpose. `AccountLinkProtection.cs` opens links an ApexRacers
  build emailed, `driverDisclosure.ts` honours a consent withdrawal ApexRacers left unconfirmed in
  the browser, and `apexRacersLeftovers.ts` clears the rest. Keep the literal names in their tests
  too: `apexRacersLeftovers.test.ts`, `ApexRacersAccountLinks.cs`,
  `AccountLinkProtectionTests.cs`, `InsightsAccountLinkTests.cs`, `InsightsSignInIdentityTests.cs`,
  `driverDisclosure.test.ts`, `DriverDisclosure.test.tsx` and `web/e2e/identity.spec.ts`.
- Sending traffic back to the old address while this build serves it keeps accounts, everything
  written and the emailed links. What a browser keeps belongs to one address, so Users sign in
  again there, and a withdrawal left unconfirmed at the new address isn't retried from the old one.
- Going back to an ApexRacers build loses more: it can't open links this build emailed, so those
  Users ask for a new one or, for a pending deletion, cancel by signing in. Everyone signs in again
  because the production handover deletes every refresh token. In browsers that opened this
  build, `apexRacersLeftovers.ts` also requests deletion of the ApexRacers sign-in database.
  ApexRacers pages, including open tabs, don't see a withdrawal started in this build until
  the server has recorded it.
- For [suite issue #52](https://github.com/jwh3times/fennec-racing/issues/52), signing in opens the
  page a signed-out User asked for (`signInDestination.ts`, `App.tsx`, `LoginPage.tsx` and
  `SettingsPage.tsx`), and links out of the emailed-link pages load from the server. The redirect
  in the [offline rehearsal](../../CONTRIBUTING.md#rehearsing-domain-changes) for
  [suite issue #61](https://github.com/jwh3times/fennec-racing/issues/61) relies on that
  to move a User to the new address without the link's token. It redirects only page loads,
  leaves emailed-link pages alone and preserves recognized bookmark paths with only the
  query parameters listed in the rehearsal guide. The old address keeps
  serving the API and the static files: the content security policy blocks scripts and styles that
  redirect to another address, which would leave the emailed-link pages blank.
- The same issue sends the web app's page with `Cache-Control: no-cache` (`Program.cs`,
  `WebAppPageCachingTests`), so a browser asks the server for each page load and meets the redirect.
  ApexRacers sent no such header. Serve this build at the old address for a while before the
  switch, or a browser may go on reusing the sign-in page it cached there.
- The same issue makes `VerifyEmailPage.tsx` follow its link once per page load through
  `followOnce.ts`, which `followCancelLink.ts` now shares. A browser that still held a session
  could send two overlapping requests and report a link that worked as invalid. It adds
  `web/e2e/address-change.spec.ts` and extends the two account link test classes to both
  addresses.
- For the mail rehearsal, check the effective `ACS_SENDER_ADDRESS` before switching.
  An explicit deployment value takes precedence over the new Fennec default.
  Verify the sender and the support reply address with the
  [local mail check](README.md#transactional-email). Retain the prior sender
  setting for rollback.
- Set `APP_BASE_URL` to the new address at the switch: without it, emails still link to
  `https://apexracers.gg`.
- For [suite issue #53](https://github.com/jwh3times/fennec-racing/issues/53), a consent withdrawal
  the browser kept but can't read is settled only by a personal withdrawal, which the Dashboard now
  offers. A withdrawal the browser can't store is still sent, retrying an older one no longer
  replaces a newer one from another tab, and each User on a shared page keeps their own unconfirmed
  one (`driverDisclosure.ts`, `DriverDisclosure.tsx`). It adds `DriverWithdrawalRecoveryHttpTests` and three browser privacy
  cases, one of which shows the limit: a withdrawal that never left the old address is unknown at the
  new one. See
  [finishing an interrupted withdrawal](docs/research/driver-browser-validity.md#finishing-an-interrupted-withdrawal).

- For [suite issue #39](https://github.com/jwh3times/fennec-racing/issues/39),
  disposable databases and fixture directories use the Insights name. Keep
  their creation sites, loopback checks, snapshot guards and the legacy build
  exclusion in `coverage.runsettings` together. The shorter `life`, `ref` and
  `excl` prefixes leave room for the full 32-character suffix within PostgreSQL's
  63-byte limit. Only the rename and rollback rehearsal still needs the old
  database and role names, including the matching check in `OrdinaryApiHost`.
  The pinned API, recorded coverage, privacy receipts and journal records
  still need their original identities. See the [suite audit](../../CONTRIBUTING.md#checking-legacy-identifiers)
  before accepting differences on refresh.

## Isolated ingestion check

For [suite issue #54](https://github.com/jwh3times/fennec-racing/issues/54),
build from `products/insights/` and run the local image once without networking.

```sh
docker build -f ingestion.Dockerfile -t fennec-insights-ingestion:fixture-54-local .
docker run --rm --network none --read-only fennec-insights-ingestion:fixture-54-local --fixture
```

Expect `Synthetic active seasons: 501,503` and exit 0. The command shares the
worker's active-season filter and skips the scheduler, database, vault and
iRacing client. Extra arguments or live worker settings cause exit 2.
Keep the scheduled worker paused. This check covers neither persistence nor
permission to collect Real data.

For an approved telemetry rehearsal, run the same command with network access
to a disposable Application Insights resource. Pass its connection string
through the process environment as `FENNEC_FIXTURE_TELEMETRY`. Keep
`APPLICATIONINSIGHTS_CONNECTION_STRING` and all live settings unset.
Leave the rehearsal variable unset for normal startup. Its presence requires
`--fixture`, and a blank value skips export.

Check `AppTraces` for one `Synthetic ingestion fixture completed` message
under the `Fennec.Insights.Ingestion` role. Verify the alert independently
at an isolated receiver. Exit 0 confirms only that the fixture completed.

## Verify independently

Use an isolated checkout with no Overlays directory. For a staged import,
export `products/insights/` and `scripts/product.mjs` from the index to two
empty local directories. Use Node 26, the .NET 10 SDK selected by `global.json`,
Docker for PostgreSQL and Azurite, and Git with read access to GitHub for the
[legacy restore test](docs/research/driver-migration-restore.md). No application
credentials or live database are needed. Install with `npm ci` in each `web/`.

1. From the first `products/insights/` run `dotnet build --configuration Release`
   and `dotnet test`. In `web/` run `npm run build`, `npm run test` and
   `npx prettier --check .`.
2. From the second suite root run `node scripts/product.mjs build insights`,
   `node scripts/product.mjs validate insights` and `node scripts/product.mjs test insights`.
   Compare executed test counts with the native runs.
3. In a Linux Git checkout with the product tracked, run
   `python3 -m unittest discover -s scripts -p '*_tests.py'` from the product.
   Research probes rely on POSIX path separators, executable scripts and SIGTERM.
4. For the [browser privacy cases](web/README.md), use the first build with Chromium
   installed. In `web/` run `npx playwright test --config playwright.privacy.config.ts`.
   The fixture starts isolated hosts and exercises the built application.
5. In a separate Git checkout containing the suite except `products/overlays/`,
   run `node scripts/check-docs.mjs`. Inspect every diagnostic. Only suite links
   and doc map entries targeting absent Overlays files are expected. Require
   zero Insights errors and a clean check in the full suite checkout.
6. Run [backend coverage](AGENTS.md#commands) and `npx vitest run --coverage`
   in the web directory for frontend coverage. Compare the affected restore
   test's coverage with the pinned source whenever changing the harness.
   Run `npm run test:e2e` in `web/` with the [local synthetic stack](web/README.md).
   Deployment rehearsals remain separate from these workspace checks.

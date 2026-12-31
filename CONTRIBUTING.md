# Contributing to Fennec Racing

[@jwh3times](https://github.com/jwh3times) reviews both products and shared
tooling. See [CODEOWNERS](.github/CODEOWNERS), [Support](SUPPORT.md) and
[the code of conduct](CODE_OF_CONDUCT.md). Report vulnerabilities
[privately](SECURITY.md). Use synthetic examples in issues, tests and screenshots.

Until cutover, submit product changes in
[Overlays](https://github.com/jwh3times/RaceEngineerOverlays/blob/main/CONTRIBUTING.md)
or [Insights](https://github.com/jwh3times/apexracers/blob/main/CONTRIBUTING.md).
Follow the local AGENTS.md and release process there. This repository owns
suite decisions, tooling and [snapshot imports](docs/import-snapshots.md).

## Running the suite tools

The root Node 26 scripts need no package installation. The
[release isolation tests](docs/agents/releases.md#rehearse-isolation-and-recovery)
require Git and an OpenSSH client with `ssh-keygen -Y` signing and verification. The
[Overlays](products/overlays/IMPORT.md) and [Insights](products/insights/IMPORT.md)
rehearsals support all three actions. Run
`node --test scripts/product.test.mjs` for both products with temporary workspaces.

Choose one action and one target. For example, run
`node scripts/product.mjs build overlays`, `node scripts/product.mjs test insights`
or `node scripts/product.mjs validate both`. Each action accepts all three targets.
The CLI checks the selected manifests first, runs Overlays before Insights
when both are selected and stops at the first failure. Set up only the
toolchains you select. Keep dependencies and lockfiles local to each product.

You can also run the same commands directly from these directories.

| Directory | Build | Test | Validate |
| --- | --- | --- | --- |
| `products/overlays` | `cargo build --workspace --release --locked` | `cargo test --workspace --locked` | `cargo fmt --all --check` then `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| `products/insights` | `dotnet build --configuration Release` | `dotnet test` | `dotnet build --configuration Release` |
| `products/insights/web` | `npm run build` | `npm run test` | `npm run lint` then `npm run format:check` |

Validation is a quick local check. Keep the product-specific checks below
and the native CI gates for changes in those products.

### Rehearsing domain changes

Run `node --test scripts/domain-routing.test.mjs` offline. The
[preview](scripts/domain-routing.mjs) takes synthetic certificate and consent
evidence. Its `route(request)` returns a redirect, a recovery page or `null`
when the origin should serve the request. It never contacts a host or changes
DNS, the Worker, Azure or provider settings. The tests pass redirected bookmarks
through the app's sign-in helpers. Use the
[browser scenarios](products/insights/web/e2e/address-change.spec.ts) separately
to check actual sign-in and outstanding email actions against the test stack.

1. Before an approved switch, serve the build from #69 on the old host long
   enough for cached sign-in pages to refresh. Verify `Cache-Control: no-cache`.
   Check real certificate chains, hostnames and validity for both site hosts
   and both app hosts. Save the prior routing and callback settings separately.
2. Immediately before switching, privately review deployed consent behavior,
   history, records and pending requests for both scopes. A database check
   misses browser-only requests. Omit legacy withdrawal recovery only if real
   consent was never active and no real records or outstanding operations exist.
   Stop for maintainer review on any uncertainty or contradiction.
3. Start with `temporary` (302). Set and read back
   `APP_BASE_URL=https://insights.fennecracing.com`. Verify new emails, existing
   actions and same-origin assets, API and callback exclusions and single-hop
   redirects. Only numeric recommendation parameters and support topic slugs
   travel with app bookmarks. Leave the unfinished provider integration disabled.
4. Rehearse rollback with `original` and restore the previous email base.
   Restore callback configuration independently (`callbackOrigin` in the
   preview). Verify both addresses again without undoing account writes.
5. Only after stabilization and validation use `validated` (301) for the
   public www and old homepage redirects. Keep app redirects temporary.
   Retain the old domain and renew its certificates for at least 12 months
   after switching and while practical thereafter. Review renewal annually.

### Checking legacy identifiers

Run `node scripts/legacy-identifiers.mjs` at the suite root. The root Node tests
run this check on every PR. It scans Git paths and text in tracked and new
non-ignored files, including commands, docs and fixtures. It skips the private
checkout, the exception list itself, symlink targets and binary contents.

Use `node scripts/legacy-identifiers.mjs --inventory` to list paths, matching
line numbers, digests and the reason for each reviewed exception. Each entry in
`scripts/legacy-identifiers.json` covers one path and a `sha256:` digest of its
matching lines in order, joined with LF. A path-only match uses the empty input. Moving
unrelated lines needs no update. Changing a match or adding another occurrence
requires review, even in a historical file.

Prefer removing the old name. For a required exception, review each matching
line and place just that path and digest under a reason that explains why it
stays and when to remove it. Remove stale entries with the last reference.
See the [recording and profile readers](products/overlays/IMPORT.md#compatibility-names)
and [Insights migration record](products/insights/IMPORT.md). The frozen app
and email branding entries track work still due before publication. Recheck
those surfaces in the running products during the publication review.

### Pull request checks

Use **Unified CI** as the single required check. Every PR runs the root checks.
CI scans proposed commits with Gitleaks and checks the repository controls.
For workflow, Dependabot or security checker changes, also run the
[Python checks](SECURITY.md#repository-control-rehearsal) locally.
The selected product jobs audit Cargo for Overlays and npm and NuGet for Insights.
Include a new [release fragment](docs/agents/releases.md#release-inputs) for each
product the change releases. Shared tooling alone needs no fragment.
Product code and lockfiles select their native jobs. Changes spanning products,
shared tooling and unknown paths run both. Markdown and agent configuration
alone skip native jobs, except for the source document pinned by the Insights
Driver Privacy Contract. To inspect the selection locally in Bash, run
`git diff --no-renames --name-only -z origin/main...HEAD -- | node scripts/ci.mjs plan`.

Brand changes select the consumers declared in `assets/brand/kit.json`. Update
that list when another product starts using the kit. Site changes and edits to
the download verifier (`scripts/rehearsal.mjs`) or artifact names
(`products/overlays/packaging/packages.mjs`) run the
[offline site check](site/README.md#check-without-the-zip).
Keep the [full kit verification](assets/brand/README.md) and
[preview checks](site/README.md) local. PR jobs never deploy or release.

### Fennec Overlays

Use Windows and the Rust toolchain in `rust-toolchain.toml` with rustfmt,
Clippy and the checked-in Cargo.lock. Check the windowless executable's
`--version` output through a pipe. Preserve account-free, non-admin operation.
[Packing the installer and the ZIP](products/overlays/README.md#packing-the-installer-and-the-zip)
also needs the .NET SDK. CI doesn't run it.

Copy validated data out of shared memory. Keep the adapter boundary at
`crates/model`, use SI units and represent missing values with `None`.
Avoid per-tick allocation. Use synthetic fixtures and keep recordings out of Git.

### Fennec Insights

Use the .NET 10 SDK selected by `global.json`, Microsoft.Testing.Platform
and Docker for PostgreSQL and Azurite tests. The restore test uses Git to
fetch a pinned historical API from GitHub into a temporary repository.
Manage versions in
`Directory.Packages.props`. Include EF migrations and their model snapshot
together. Keep measured backend line and branch coverage each at or above 85%.

In `web/`, use Node 26 and `npm ci` with its own package-lock.json.
Run `npx prettier --check .` and `npx vitest run --coverage` (85% thresholds).
Run `npm run test:e2e` with the local application and Playwright browsers.
Check keyboard navigation and accessible labels. Refresh visual baselines
through the Linux workflow.

## Submitting a change

Follow [AGENTS.md](AGENTS.md) and the [development flow](docs/agents/dev-flow.md).
Start code changes from a ready issue unless exempt. Use a branch like
`feat/31-suite-tooling`, conventional commits and the
[pull request template](.github/PULL_REQUEST_TEMPLATE.md). Open the description
with `Closes #N` or `Part of #N` when linking a public issue. Omit the issue line
for exempt work without an issue and keep private references out.
Run the [repository checks](docs/agents/open-pr.md) and the affected product
checks. Include test results, documentation and release notes as applicable.

Contributions carry the same [AGPL-3.0-only license](LICENSE) as the suite.
For Overlays contributions, sign off commits with `git commit -s` to certify
the [Developer Certificate of Origin](https://developercertificate.org/).
Retain copyright and license notices. Check dependency licenses and update
[third-party notices](THIRD_PARTY_NOTICES.md) when adding bundled work.

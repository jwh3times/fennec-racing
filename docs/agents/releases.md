# Releases

## Scheme

none

The coordinator runs in isolated clones for migration rehearsal. The original repositories
still own production releases. PR checks have no publication authority.

## Release inputs

Add a new `products/<product>/changelog.d/<slug>.md` for each affected product. Use
a category such as `### Changed`, a blank line and a bullet describing the user-visible change.
Keep names unique because rehearsal reads added files from history. The unified gate checks
the PR diff. Documentation, site and shared tooling changes alone do not qualify. The pinned
Insights privacy contract and declared brand consumers follow the product rules.

Each product starts at 0.1.0. For an explicit later change, commit a higher major.minor
line such as `0.2` in `products/<product>/release-line` with its fragment. The build resets
to zero on a new line. Only a verified Dependabot PR can substitute its title for a fragment,
and only for products where it changes exclusively dependency manifests, lockfiles,
Dockerfiles or the configured Insights Compose file (`products/insights/docker-compose.yml`).

## Isolated publication

Use a disposable full clone with a Git identity and validated main checked out. Never push
its tags. The default baseline is the unified gate merge after planning and both imports.

1. Run `node scripts/release.mjs plan` to print the full first-parent ledger. For a fixture
   or dependency merges, run `node scripts/release.mjs plan <baseline-sha> [dependabot-sha ...]`.
   Supply only full merge SHAs verified against the PR author in GitHub. Use the same list
   on every retry. The default baseline is `c6f9bb36f26f606747e9c0dfdbaf173a9cee7d22`.
2. Stage each validated build's files directly under `.git/rehearsal/staged/<tag>/<sha>/`.
   Keep these inputs immutable and available for repair. For example, the first Overlays
   tag is `overlays/v0.1.0`, with the installer, portable ZIP, full package and
   `SHA256SUMS.txt` that `products/overlays/packaging/pack.mjs` makes. Reserve `CHANGELOG.md` and `deployment.json` for the coordinator.
3. Run `node scripts/release.mjs publish <baseline-sha> scripts/rehearsal.mjs [dependabot-sha ...]`.
   Check the local tags and `.git/rehearsal/published/<tag>/` for the release notes, assets
   and Insights deployment receipt. This simulates deployment locally. A publisher module
   executes as trusted code, so use only the reviewed adapter.
4. Retry the same command after a failure. The coordinator checks tag targets, uploads
   missing files and skips recorded deployments. Concurrent invocations sharing a Git
   directory fail while the lock is held. After a hard stop, verify no coordinator is
   running before removing the empty `release.lock` directory in the common Git directory.

A published Overlays release is a prerelease. Installed copies are offered it only after the
maintainer [promotes those same files](../../products/overlays/docs/promoting-a-release.md).

## Isolated Insights deployment

The [main workflow](../../.github/workflows/main.yml) can run a disposable
deployment on a GitHub-hosted runner. It never pushes tags, connects to Azure
or starts scheduled ingestion. Before enabling it, create an empty
`insights-rehearsal` environment with only the **branch** main allowed and
admin bypass disabled. Keep it free of secrets and production trust. Verify
the effective restrictions independently, then set the repository variable
`INSIGHTS_REHEARSAL_ENABLED` to `true`. Remove it to stop selection on future
pushes. Cancel or drain pending runs separately.

After repository verification, `node scripts/release.mjs insights` reconstructs
the ledger from full history, checking dependency exceptions against merged
PRs. It prints `version` and `sha` only for an Insights release at HEAD.
Empty output skips native validation, tests and deployment in this workflow.
Only the following serialized deployment job can request an ID token. It
checks GitHub's signature, validity window, issuer, Azure exchange audience,
immutable environment subject, owner and repository IDs, workflow, event,
main ref and revision. Inspect the run summary for version, SHA, image IDs
and ownership sequence. The deployment group queues up to 100 pending jobs.
Rerun a failed or canceled rehearsal at its exact
revision if evidence is missing. This target has no persistent deployment.

Locally, on a qualifying merge with full history, authenticated GitHub CLI
and Linux Docker, run `node scripts/deploy-insights.mjs --local`. This uses
the same tracked inputs and disposable target without requesting OIDC.
An Overlays-only merge produces no deployment. Each transfer removes the
outgoing publisher's authority before stopping the API and draining the
worker slot. One process controls both permissions in this disposable
target. The API must return `Healthy` from `/ready` against disposable
PostgreSQL 18 before the single offline worker may run. Both owners use
the same binaries. The fixture proves scheduling order only and never
writes ingestion data.

### Production handover and reversal

Keep the original repository authoritative until separate approval. Before
handover, record the current images, deployment configuration, restore point,
journal position and rollback compatibility privately. Verify the actual
production token claims and Azure federation, permissions and denial from
other environments independently as described in [security](../../SECURITY.md).

1. Disable the outgoing publisher and revoke its deployment access. Drain
   queued and in-flight releases. Pause its worker trigger, wait for active
   runs to finish and verify no writer retains access. Stop on ambiguity.
2. Grant only the incoming publisher access to its intended target. Deploy
   the validated version and SHA, compare running image digests and require
   readiness. Verify catalog, demo, account and privacy behavior before
   authorizing one writer. Observe ingestion and errors for at least 30
   healthy minutes before proceeding.
3. On failure keep ingestion paused. With recovery approval, repeat step 1
   against the replacement **before** restoring original access. Restore
   compatible images and routing against current data, preserving newer
   writes, withdrawals and deletions. Repeat step 2 and record the outcome.

## Rehearse isolation and recovery

Run `node --test scripts/release-isolation.test.mjs` from the suite root with Node 26,
Git and OpenSSH (`ssh-keygen -Y`). The test creates disposable repositories with no remote,
synthetic assets and a throwaway signing key. It prints the fixture merge commits. Keep
the expected and observed results in the migration evidence record.

The first combined merge starts both products at `0.1.0`. Two Overlays merges and then
two Insights merges take each to `0.1.2`. Site, docs and shared tooling merges leave
both there. Two branches start from that same commit. While the first upload is paused,
the second branch merges and a competing publisher must stop. After the interrupted
process exits, the test removes its abandoned lock and retries. Both products reach
`0.1.3` on their own merges. The test checks tag targets, changelogs, uploaded bytes,
deployment receipts and the original download links.

To check downloads separately in the disposable clone, place the promoted
`release.json` and `release.json.sig` beside the three published Overlays files.
Use the independent key reference from the rehearsal. For example, run
`node scripts/rehearsal.mjs downloads overlays/v0.1.0 /path/to/release-key.txt`.
Only a verified signature, matching release metadata and matching local files let the
command replace both links in `.git/rehearsal/downloads.json`. Keep the accompanying
`newest-version.txt` and `verified-<version>.txt` files. The former tracks the highest
approval even during rollback. The latter record the original three artifact hashes so
that a later signature can approve only the same files for that tag. The command
doesn't fetch the URLs, build the site, publish the feed or deploy anything.
See the [download preview](../../site/README.md#preview-a-promoted-release) for the
separate build and rollback steps.

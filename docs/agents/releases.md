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

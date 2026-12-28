# Merging

Use the [repository controls](../../SECURITY.md#live-verification-at-cutover) as the
checklist for a merge. Resolve review threads and check that **Unified CI** passed
on the current PR head. The [PR workflow](../../.github/workflows/ci.yml) runs on
pull requests. When the gate reports a failed product job, read that job's first
failure. A skipped product job gives no test result for that product.

## Dependency pull requests

Review each group with `/dependabot` using the [dependency settings](dependabot.md).
The maintainer names the PRs to merge before `/land` runs. A passing check or an
approving review alone does not authorize a merge.

During the [release rehearsal](releases.md), a verified Dependabot PR can use its
title as a product's release note only when its changes for that product stay within
the dependency files listed there.

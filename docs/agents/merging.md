# Merging

Use the [repository controls](../../SECURITY.md#live-verification-at-cutover) as the
checklist for a merge. Resolve review threads and check that **Unified CI** passed
on the current PR head. The [PR workflow](../../.github/workflows/ci.yml) runs on
pull requests. When the gate reports a failed product job, read that job's first
failure. A skipped product job gives no test result for that product.

## Delivery runs

A delivery run's grant covers the pull requests it opens.

The grant applies only to the tickets the maintainer selected for that run.
Pull requests touching [held paths](delivery.md) stay open for maintainer review. The same review and
Unified CI requirements apply throughout the run.

After each push to `main`, [Main verification](../../.github/workflows/main.yml)
checks repository controls, agent settings, documentation and script tests on
the merged commit. When the [Insights rehearsal](releases.md#isolated-insights-deployment)
is enabled and the commit qualifies, the workflow also validates and tests
Insights, then runs the disposable deployment. Wait for the whole workflow
to pass before starting the next ticket.

## Dependency pull requests

Review each group with `/dependabot` using the [dependency settings](dependabot.md).
The maintainer names the PRs to merge before `/land` runs. A passing check or an
approving review alone does not authorize a merge.

During the [release rehearsal](releases.md), a verified Dependabot PR can use its
title as a product's release note only when its changes for that product stay within
the dependency files listed there.

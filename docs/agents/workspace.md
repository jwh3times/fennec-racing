# Workspace

## Private companion

`private/` — optional independent Git checkout. discover: First verify that `private/` and
`private/.git/` are real directories, neither linked nor redirected. Only then read
`git -C private remote get-url origin` locally. In a plain subdirectory Git can return
the outer repository's origin.
Use the owner's authenticated access without logging remote URLs. Public builds, tests and
contributor workflows must work without this checkout.

## Sync with main

Run `node scripts/sync-main.mjs` after checking each installed checkout. The helper skips
an absent companion. After preflight it attempts both updates in sequence, even if the
first update fails. Either checkout can advance on its own.

1. Check the outer checkout and, when installed, the companion from their respective roots.
   Require independent clean checkouts on `main` with no pending operations. Stop on a
   detached HEAD, another branch, a linked companion or a non-Git directory at `private/`.
2. Run `git fetch --prune origin` and `git merge-base --is-ancestor main origin/main`
   in each. Stop before syncing either checkout if any command fails. Keep the companion's
   output private.
3. Run the helper once from the outer root. Verify each checkout with
   `git rev-list --left-right --count HEAD...origin/main` and `git status --porcelain`.
   Expect two zero counts and no changes. If a remote moved or a step failed, inspect
   both states before retrying. Never reset one tree to compensate for a partial update.

## Companion restore command

none

Maintainers clone the private repository separately using its authenticated address.
If the checkout is absent, defer confidential work until access is restored.

## Companion commit checks

- Follow the companion's own guidance and update its document map with new records.
- Check the exact staged tree with a fully redacted secret scan. Keep results private.
  Check sanitization before committing any new or changed capture.

## Safe-to-remove paths

none

## Never-remove paths

- `private/` and its contents, including the separate Git history and untracked files.
- Never include this checkout in a Docker context, release package, CI artifact or site
  upload. Package tracked files or explicitly selected build output. Never upload the
  workspace recursively.

## Dev stack

none

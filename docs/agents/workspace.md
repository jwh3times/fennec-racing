# Workspace

## Private companion

`private/` — optional independent Git checkout. discover: `git -C private remote get-url origin`.
Use the owner's authenticated access without logging remote URLs. Public builds, tests and
contributor workflows must work without this checkout.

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

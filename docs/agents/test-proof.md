# Test proof

## Test commands

- Run the repository scripts from the root with Node 26. Tests use `node:test` and need
  no dependencies or setup for `scripts/*.test.mjs`. Run one file with `node --test <file>` or select one test with
  `node --test --test-name-pattern='<name>' <file>` using a regex-escaped name.
  The runner reports the count on its `ℹ tests N` line.
- For `node --test assets/brand/verify.mjs`, set `FENNEC_BRAND_KIT` to the absolute path
  of the [approved ZIP](../../assets/brand/README.md). Use Windows system tar or Unix unzip.
  Confirm a green baseline before interpreting any proof failures.

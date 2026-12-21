# Test proof

## Test commands

- On Windows, from `products/overlays/`, use the pinned toolchain and
  `cargo test --workspace --locked`. For one test use
  `cargo test --locked -p <package> --test <target> <full-name> -- --exact`
  (use `--lib` or `--bin <name>` for unit tests). Count passed and failed tests
  in each Cargo result. Use `node --test scripts/check-cargo-version.test.mjs`
  in the same directory with the Node filter below for product version tests.

- Run the repository scripts from the root with Node 26. Tests use `node:test` and need
  no dependencies or setup for `scripts/*.test.mjs`. Run one file with `node --test <file>` or select one test with
  `node --test --test-name-pattern='<name>' <file>` using a regex-escaped name.
  The runner reports the count on its `ℹ tests N` line.
- For `node --test assets/brand/verify.mjs`, set `FENNEC_BRAND_KIT` to the absolute path
  of the [approved ZIP](../../assets/brand/README.md). Use Windows system tar or Unix unzip.
  Confirm a green baseline before interpreting any proof failures.

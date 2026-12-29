# Test proof

## Test commands

- For the [repository controls](../../SECURITY.md#repository-control-rehearsal), install
  PyYAML 6.0.3 in a Python 3 environment. From the root use
  `python -B -m unittest discover -s scripts -p test_security.py -k <test_name>`.
  Omit the filter for all controls. Check the `Ran N tests` count.

- In `products/insights/` use `dotnet test --filter-method <fully-qualified-method>`
  or `--filter-class <fully-qualified-class>`. Verify the Microsoft.Testing.Platform
  summary counts. Docker is required for PostgreSQL and Azurite. The migration
  restore test needs GitHub access to archive the pinned legacy API in isolation.
  Run research probes on Linux using `python3 -m unittest discover -s scripts -p '*_tests.py'`.
- In `products/insights/web/` run `npm ci` before creating the scratch worktree.
  Link `products/insights/web/node_modules` into it. Use `npx vitest run <file> -t "<name>"`
  with the bare test name or suite names joined by ` > `. Check Vitest's executed count.
  Browser tests require a separate, isolated seeded stack. See the
  [frontend guide](../../products/insights/web/README.md).

- On Windows, from `products/overlays/`, use the pinned toolchain and
  `cargo test --workspace --locked`. For one test use
  `cargo test --locked -p <package> --test <target> <full-name> -- --exact`
  (use `--lib` or `--bin <name>` for unit tests). Count passed and failed tests
  in each Cargo result. Use `node --test scripts/check-cargo-version.test.mjs`
  in the same directory with the Node filter below for product version tests.

- Run the repository scripts from the root with Node 26 and Git. The `node:test` suite
  needs no npm install. Release isolation tests also need OpenSSH with `ssh-keygen -Y`
  signing and verification. Run one file with `node --test <file>` or select one test with
  `node --test --test-name-pattern='<name>' <file>` using a regex-escaped name.
  The runner reports the count on its `ℹ tests N` line.
- For `node --test assets/brand/verify.mjs`, set `FENNEC_BRAND_KIT` to the absolute path
  of the [approved ZIP](../../assets/brand/README.md). Use Windows system tar or Unix unzip.
  Confirm a green baseline before interpreting any proof failures.

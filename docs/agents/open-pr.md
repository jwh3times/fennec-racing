# Open PR

## Fast checks

Run from the repository root with Node 26, in order.

- `node scripts/sync-agents.mjs --check` (regenerate with `node scripts/sync-agents.mjs`).
- `node scripts/check-skills.mjs` (reinstall the locked skills if they differ).
- `node scripts/lint-agent-neutrality.mjs` (correct the authored source and regenerate).
- `node scripts/check-docs.mjs` (repair links and the doc map).
- `node --test "scripts/*.test.mjs"` when scripts, their tests or brand assets change.
- For Overlays changes run `node products/overlays/scripts/check-cargo-version.mjs`
  and `node --test products/overlays/scripts/check-cargo-version.test.mjs`.
  On Windows run `node scripts/product.mjs validate overlays` and
  `node scripts/product.mjs test overlays` for Rust, data or embedded icon changes.
- For brand pipeline changes run `node --test assets/brand/verify.mjs` with the
  [approved external kit](../../assets/brand/README.md).

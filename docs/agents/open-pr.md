# Open PR

## Fast checks

Run from the repository root with Node 26, in order.

- `node scripts/sync-agents.mjs --check` (regenerate with `node scripts/sync-agents.mjs`).
- `node scripts/check-skills.mjs` (reinstall the locked skills if they differ).
- `node scripts/lint-agent-neutrality.mjs` (correct the authored source and regenerate).
- `node scripts/check-docs.mjs` (repair links and the doc map).
- For workflow, Dependabot or security checker changes run
  `python -B scripts/security.py check` and
  `python -B -m unittest discover -s scripts -p test_security.py` with
  [PyYAML installed](../../SECURITY.md#repository-control-rehearsal).
- `node --test "scripts/*.test.mjs"` when scripts, their tests or brand assets change.
- For Overlays changes run `node products/overlays/scripts/check-cargo-version.mjs`
  and `node --test products/overlays/scripts/check-cargo-version.test.mjs`.
  On Windows run `node scripts/product.mjs validate overlays` and
  `node scripts/product.mjs test overlays` for Rust, data or embedded icon changes.
- For Insights application changes run `node scripts/product.mjs validate insights`
  after `npm ci` in `products/insights/web/`. For web changes also run
  `npm run test` and `npx prettier --check .` there. For backend changes run
  affected test classes from `products/insights/` as in [test proof](test-proof.md).
  Run the full [Insights checks](../../products/insights/IMPORT.md) during import verification.
- For brand pipeline changes run `node --test assets/brand/verify.mjs` with the
  [approved external kit](../../assets/brand/README.md).

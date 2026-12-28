# Docs

## Doc map

- `products/insights/README.md`, `products/insights/IMPORT.md` and
  `products/insights/GLOSSARY.md` cover setup, pin reconciliation and domain terms.
  Review when the product, source pin or terminology changes.
- `products/insights/AGENTS.md`, `products/insights/src/AGENTS.md`,
  `products/insights/web/AGENTS.md`, `products/insights/src/CLAUDE.md`,
  `products/insights/web/CLAUDE.md` and `products/insights/docs/agents/verification.md`
  guide work on the backend and client. Update with architecture and test procedures.
- `products/insights/CHANGELOG.md`, `products/insights/changelog.d/*.md`
  and `products/insights/THIRD_PARTY_NOTICES.md` preserve release history and attribution.
- `products/insights/docs/*.md`, `products/insights/docs/design/*.md`,
  `products/insights/docs/adr/*.md` and `products/insights/docs/research/*.md`
  describe behavior and decisions. Preserve original numbering and evidence.
- `products/insights/web/README.md`, `products/insights/web/public/README.md` and
  `products/insights/web/public/licenses/README.md` cover the SPA and its assets.
  Update alongside frontend setup, assets and license notices.
- `products/insights/scripts/async-coverage-minimal/README.md` and
  `products/insights/scripts/async-coverage-probe/UPSTREAM.md` describe the
  coverage reproductions. Revisit when their inputs change.

- `products/overlays/README.md`, `products/overlays/AGENTS.md` and
  `products/overlays/IMPORT.md` cover use, native checks and snapshot provenance.
  Review when the toolchain, setup or pin changes.
- `products/overlays/GLOSSARY.md` defines product terms. Update with domain changes.
- `products/overlays/CHANGELOG.md`, `products/overlays/changelog.d/*.md`
  cover release history and fragments. Preserve the pre-migration entries.
- `products/overlays/docs/ARCHITECTURE.md` records the native architecture and budgets.
  Review when crate boundaries or performance goals change.
- `products/overlays/docs/promoting-a-release.md` is the maintainer's procedure for keys, approvals
  and the update feed. Update with `apps/fennec-promote`.
- `products/overlays/docs/recovering-from-a-bad-release.md` is the maintainer's procedure for
  withdrawing a release and for stolen or lost keys. Update with `apps/fennec-promote` and
  `crates/update`.
- `products/overlays/docs/verifying-a-download.md` tells a driver how to check a first install.
  Update with the signature format, the key reference or where it is published.
- `products/overlays/docs/adr/*.md`, `products/overlays/docs/research/*.md` preserve
  numbered product decisions and dated research. Add new records for later findings.

- `CONTRIBUTING.md` covers ownership, native commands and product checks. Update
  alongside toolchains, repository policy and delegation changes.
- `SECURITY.md`, `SUPPORT.md` and `CODE_OF_CONDUCT.md` cover reporting channels and
  commitments. Verify delivery before a contact change.
- `THIRD_PARTY_NOTICES.md` records attribution. Update for license and asset changes.
- `.github/PULL_REQUEST_TEMPLATE.md` guides review. Update with issue forms and PR rules.
- `.claude/agents/*.md` contains the specialist instructions. Update on changes
  to those responsibilities and regenerate the Codex copies.

- `docs/import-snapshots.md` covers private product rehearsals. Update when the
  import commands, manifest or reconciliation procedure change.

- `site/README.md` covers the local Worker preview. Update when site inputs,
  routes, build commands or verification steps change.

- `assets/brand/README.md` covers the approved kit, redistribution and bundle checks.
  Update when the manifest, asset commands or rights change.

- `README.md`: what Fennec Racing and its two products are, and what this repository holds
  before the cutover. Update when a product is renamed or moves here, or when the
  repository's role changes.
- `AGENTS.md`: what applies to every change here: what this is, the commands, the flow and the
  shared skills. Its marked blocks are written by `scripts/sync-agents.mjs`. Update when a command
  or the repository's role changes.
- `CLAUDE.md`: points Claude Code at `AGENTS.md`. `frozen`.
- `GLOSSARY-MAP.md`: where each product's glossary lives and how their terms relate. Update when a
  glossary moves or a shared term's meaning
  differs between the products.
- `docs/adr/*.md`: the decisions behind the move and the brand, one per file. Add one for a
  decision that is hard to reverse, surprising without context and the result of a real trade-off;
  never edit an accepted one to say something else.
- `docs/agents/*.md`: the settings the shared skills read, one topic per file
  (`.agents/skills/open-pr/settings/README.md`). Update when a fact they record changes.

## Drift probes

- Compare the commands in `AGENTS.md` and the fast checks with the scripts in `scripts/`
  and the runtime in `.nvmrc`.
- Check product locations and glossary links against `GLOSSARY-MAP.md` and the current
  repository layout. Check the release scheme against the workflows present.

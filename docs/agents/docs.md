# Docs

## Doc map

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
  glossary moves (at the cutover, to `products/<product>/GLOSSARY.md`) or a shared term's meaning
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

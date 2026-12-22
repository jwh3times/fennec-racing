# Guard

The commands and paths `scripts/guard.mjs` stops here, on top of the rules it applies everywhere.
Each `##` heading is one setting, defined in `.agents/skills/open-pr/settings/guard.md`.

## Deny commands

- `^((npx|bunx|npm exec|pnpm (dlx|exec))( -y| --yes)? )?skills(@\S+)? update\b` — it leaves `.claude/skills/` linked to its source instead of
  copied. Re-run the install commands in the `shared-skills` block of `AGENTS.md` instead.
- `^(docker compose|docker-compose)\b.*\sdown\b.*\s(-[a-zA-Z]*v[a-zA-Z]*|--volumes)\b` — preserve seeded database volumes.
- `^((npx|pnpm exec) )?playwright test\b.*\s(--update-snapshots|-u)\b` — use the Insights Linux baseline workflow.
- `^npm (run|run-script) test:e2e\S*\s.*\s(--update-snapshots|-u)\b` — local snapshots cannot replace Linux baselines.
- `^node\b.*(^|\s|[\\/])deploy-ingestion\.mjs\b` — ingestion deployment belongs to its workflow.

## Ask commands

- `^git add\b.*\.(fennec-tape|irdt|lmudt|reo-tape)\b` — recordings can contain identities and car setups.
- `^(docker compose|docker-compose)\b.*\s(stop|down|kill)\b` — a running database may be intentional.
- `^docker (volume (rm|prune)|system prune\b.*\s--volumes)\b` — pruning can remove seeded data.

## Protected paths

- `^private/` — the optional companion is an independent checkout. Preserve the directory
  and everything inside it during workspace cleanup.
- `^tapes/` — recordings cannot be recreated.
- `^products/overlays/tapes/` — protect recordings even when a parent directory is removed.
- `(^|/)\.env(\.local|\.[^/]+\.local)?$` — local credentials and settings.
- `(^|/)[^/]*\.secrets\.json$` — local secrets.
- `(^|/)\.claude/settings\.local\.json$` — personal permissions.
- `(^|/)docker-compose\.override\.yml$` — local service overrides.

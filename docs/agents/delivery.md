# Delivery

Review these paths when moving infrastructure, access controls or release tooling.
The [merging guide](merging.md) describes the checks required for every merge.

## Held paths

none

## Always held paths

- `(^|/)migrations/` — Database changes can outlive a rollback.
- `(^|/)(infra|infrastructure|deploy|deployment|terraform|k8s|helm)/|\.(bicep|bicepparam|tf|tfvars)$` — Infrastructure changes can replace live resources or alter access.
- `(^|/)(wrangler\.(toml|jsonc?)|appsettings(\.[^.]+)?\.json|_headers|_redirects|(?:docker-)?compose(\.[^.]+)?\.ya?ml)$` — Service configuration controls routing, security headers and runtime connections.
- `(^|/)(\.env(\..*)?|secrets?|credentials?|keys?|\.npmrc|\.pypirc)(/|$)|\.(pem|pfx|p12|key)$` — Inspect credential and trust material before any merge.
- `^\.github/(workflows/|actions/|CODEOWNERS$)|^scripts/(security\.py|ci\.mjs)$` — Changes can alter CI permissions, checks and review ownership.
- `^products/insights/src/Fennec\.Insights\.(Api|Core|Data|Ingestion)/(.*/)?(Program|[^/]*(Auth|Access|Admin|Identity|Token|Permission|Role|Security|Password)[^/]*)\.cs$` — Review server access rules, identity handling and startup configuration.
- `^products/overlays/(apps/fennec-promote/|crates/update/|packaging/)|^scripts/(release|rehearsal)\.mjs$` — Publishing a signed update or replacing release artifacts can affect installed clients.

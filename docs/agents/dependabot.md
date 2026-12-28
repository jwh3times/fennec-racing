# Dependabot

## Resolution

Use the product directories in [Dependabot's configuration](../../.github/dependabot.yml)
and the toolchains in [PR CI](../../.github/workflows/ci.yml).

- In `products/overlays` on Windows, use the Rust toolchain in `rust-toolchain.toml`
  (1.100). Run `cargo fetch --locked` and compare the resolved versions in `Cargo.lock`
  with the PR description. The workspace validation, tests and release build in
  [the product runner](../../scripts/product.mjs) use `--locked`.
- In `products/insights`, use .NET SDK 10.0.x with `global.json`. Run
  `dotnet restore Fennec.Insights.sln -p:NuGetAudit=true -p:NuGetAuditMode=all -p:NuGetAuditLevel=high -warnaserror:NU1900,NU1903,NU1904,NU1905`.
- In `products/insights/web`, use Node 26 from the root `.nvmrc`. Run
  `npm audit --audit-level=high` and `npm ci`.

## Grounding facts

The [PR workflow](../../.github/workflows/ci.yml) runs Overlays on Windows and Insights
on Ubuntu with PostgreSQL 18. The workflow selects jobs by path. Check which jobs ran
before using a green result as evidence for a product.

The [Dependabot configuration](../../.github/dependabot.yml) groups updates by ecosystem.
It defers selected .NET package and image majors for the framework upgrade and the
PostgreSQL Compose major for the hosting and data migration decisions.

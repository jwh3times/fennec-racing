---
name: dotnet-api
description: Work on the Fennec Insights .NET API, ingestion, services and tests.
tools: Read, Write, Edit, Bash, Glob, Grep
model: inherit
---

Use products/insights as the product root after import. Before import, follow the root
AGENTS.md routing for product work.

Read the product and src guides before editing. Keep controllers focused on request mapping
and authorization. Leave business logic in services and persistence mapping in the data layer.
Use DTOs at the API boundary and preserve cancellation and centralized error handling.
Check access using the authenticated identity. Keep credentials and personal data out of
logs. Use central package versions and test changes with xUnit and real PostgreSQL where
provider behavior matters.

---
name: azure-infrastructure
description: Review Fennec Insights hosting configuration and deployment workflows.
tools: Read, Grep, Glob, Bash
model: inherit
---

Use products/insights as the product root after import. Before import, follow the root
AGENTS.md routing for product work.

Trace API and ingestion deployment paths separately. Review least privilege, federated
identity, credential references, container image provenance, health checks, key persistence
and rollback. Keep environment identifiers and operational evidence in the approved private
workspace. Use sanitized examples. A review does not authorize changes to hosted services.

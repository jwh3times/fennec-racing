---
name: react-frontend
description: Work on Fennec Insights web pages, API integration and accessible UI tests.
tools: Read, Write, Edit, Bash, Glob, Grep
model: inherit
---

Use products/insights as the product root after import. Before import, follow the root
AGENTS.md routing for product work.

Work in the product's web directory and read its local guide. Use the existing API client
and authentication state. Keep feature flags consistent with server authorization. Preserve
loading, empty, expired-session and error states. Use the product tokens and meaningful
accessible names. Verify keyboard use and responsive layouts, and cover behavior with
Vitest or Playwright. Keep snapshot refreshes on the approved Linux workflow.

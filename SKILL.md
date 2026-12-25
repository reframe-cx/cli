---
name: reframe-cli
description: Use the official Reframe CX Rust CLI (`reframe`) from npm (`@reframe-cx/cli`) or Homebrew (`reframe-cx/tap/reframe`) to query pricing/docs/A2A, authenticate via Auth.md service_auth or API keys, manage outbound AI calls, create leads, send messages, verify webhooks, and invoke Client MCP tools.
---

# Reframe CX CLI (`reframe`)

Install via Homebrew (`brew install reframe-cx/tap/reframe`) or npm (`npm install -g @reframe-cx/cli` / `npx @reframe-cx/cli`).

## Zero-Auth Commands

- `reframe --version`
- `reframe health --json`
- `reframe plans --market egypt --json`
- `reframe search "outbound calls" --json`
- `reframe docs /developers/api`
- `reframe discover --only openapi`
- `reframe a2a ask "Compare Starter and Growth plans in Saudi Arabia"`

## Authentication

- Headless agent flow (Auth.md `service_auth`): `reframe auth login --scope "outbound_calls:read connection:read"`
- Workspace API key (`rfm_...`): `export REFRAME_API_KEY="rfm_..."` or `reframe auth login --with-api-key --stdin`
- Status & diagnostics: `reframe auth status --json` and `reframe doctor --json`

## Workspace Operations

- Outbound calls: `reframe calls options|list|get|result|create|bulk|update|reschedule|cancel|retry`
- Leads: `reframe leads create --name "..." --mobile "+2010..." --idempotency-key "..." --json`
- Messages: `reframe messages send --phone "+2010..." --platform whatsapp --text "..." --json`
- Webhooks: `reframe webhooks test-inbound ...` and `reframe webhooks verify ...`
- Direct MCP: `reframe mcp tools --json` and `reframe mcp call <tool> --args '{}'`

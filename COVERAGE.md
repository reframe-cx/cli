# Reframe CX Official CLI (`reframe`) — Feature & Full App Coverage Matrix

**Package:** `@reframe-cx/cli` (npm) · `reframe-cx/tap/reframe` (Homebrew) · `github.com/reframe-cx/cli` (MIT)  
**Binary:** `reframe` (`reframe --version`)  
**Language:** Rust (`edition = "2024"`, pure-Rust TLS via `rustls`)  
**Last updated:** 2026-12-25

This document is the canonical inventory of:

1. Every feature and command shipped in `reframe` v0.1.0.
2. Full Reframe CX application coverage — mapping every live public API, MCP tool, A2A skill, Auth.md flow, and dashboard domain to its CLI status (`Covered`, `Partial`, or `Planned — Needs Public API`).

---

## 1. CLI Core Capabilities & Agent-First Design

| Capability                                                           | Status               | Details                                                                                                                                              |
| :------------------------------------------------------------------- | :------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------- |
| Native static binary (`reframe`)                                     | **Shipped (v0.1.0)** | Rust binary compiled for macOS (`arm64`, `x64`), Linux (`x64`/`arm64`, `gnu` & `musl`), Windows (`x64`, `arm64`)                                     |
| `reframe --version` / `-V` & `reframe version`                       | **Shipped (v0.1.0)** | Semver output (`reframe 0.1.0`) plus structured build/endpoint metadata (`reframe version --json`)                                                   |
| Structured output (`--json`, `--output auto\|human\|json\|markdown`) | **Shipped (v0.1.0)** | Human tables/prose on interactive TTY; automatic compact JSON when piped/non-TTY or when `--json` is passed                                          |
| Deterministic exit codes                                             | **Shipped (v0.1.0)** | `0` ok · `1` runtime · `2` validation/usage (400/422) · `3` auth/scope (401/403) · `4` not found (404) · `5` conflict (409) · `6` rate limited (429) |
| RFC 9457 `application/problem+json` diagnostics                      | **Shipped (v0.1.0)** | Surfaces `title`, `code`, `detail`, `hint`, `docs_url`, `field_errors`, and bulk `index` on `stderr`                                                 |
| IETF `RateLimit` / `Retry-After` awareness                           | **Shipped (v0.1.0)** | Sends `API-Version: v1`, parses `RateLimit` / `RateLimit-Policy` / `Retry-After`, prints clear retry guidance                                        |
| Multi-profile & environment overrides                                | **Shipped (v0.1.0)** | `--profile <name>`, `REFRAME_API_KEY`, `REFRAME_TOKEN`, `REFRAME_SITE_URL`, `REFRAME_API_URL`, `REFRAME_MCP_URL`, `REFRAME_OUTPUT`                   |
| Secure credential storage                                            | **Shipped (v0.1.0)** | `0600` credential store in XDG config dir (`~/.config/reframe/credentials.json`), secret redaction, never persists `claim_token`                     |
| Automatic `jwt-bearer` token refresh                                 | **Shipped (v0.1.0)** | Automatically exchanges stored Auth.md `identity_assertion` when `rfaccess_` access token nears expiry                                               |
| Mutation safety (`--dry-run`, `--confirm` / `--yes`)                 | **Shipped (v0.1.0)** | `--dry-run` inspects exact HTTP/MCP payloads without side effects; `--confirm` guards live call creation & workspace switching                       |
| JSON stdin piping (`--file -`)                                       | **Shipped (v0.1.0)** | Agents and shell pipelines can pipe JSON into `calls create`, `calls bulk`, `leads create`, `messages send`, `webhooks`, and `mcp call`              |
| Shell completions                                                    | **Shipped (v0.1.0)** | `reframe completions <bash\|zsh\|fish\|powershell>` generated via `clap_complete`                                                                    |
| Local diagnostics (`reframe doctor`)                                 | **Shipped (v0.1.0)** | Verifies public API health, MCP health, stored auth state, and active workspace/channel readiness                                                    |

---

## 2. Complete Command Surface (`v0.1.0`)

### 2.1 Zero-Auth Public, Discovery & A2A Commands (`https://reframe.cx`)

| Command                                                | Backing Surface                                                                                                                                            | Auth     | Status      |
| :----------------------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------------- | :------- | :---------- |
| `reframe --version` / `reframe version`                | Local metadata                                                                                                                                             | None     | **Shipped** |
| `reframe health`                                       | `GET /api/v1/health`                                                                                                                                       | None     | **Shipped** |
| `reframe plans [--market ...] [--billing ...]`         | `GET /api/v1/plans`                                                                                                                                        | None     | **Shipped** |
| `reframe search <query> [--limit N] [--locale en\|ar]` | `GET /.well-known/search`                                                                                                                                  | None     | **Shipped** |
| `reframe docs [path]`                                  | `GET /<path>` (`Accept: text/markdown`) / `/llms.txt`                                                                                                      | None     | **Shipped** |
| `reframe discover [--only ...]`                        | `/.well-known/api-catalog`, `ard.json`, `openapi.json`, `mcp/server-card.json`, `agent-card.json`, `oauth-authorization-server`, `agent-skills/index.json` | None     | **Shipped** |
| `reframe a2a card`                                     | `GET /.well-known/agent-card.json`                                                                                                                         | None     | **Shipped** |
| `reframe a2a ask <message> [--skill ...]`              | `POST /api/v1/a2a` (`SendMessage` JSON-RPC 2.0)                                                                                                            | None     | **Shipped** |
| `reframe doctor`                                       | Public health + MCP health + local auth status                                                                                                             | Optional | **Shipped** |
| `reframe completions <shell>`                          | Local (`clap_complete`)                                                                                                                                    | None     | **Shipped** |

### 2.2 Authentication & Workspace Connection (`https://reframe.cx/api/agent-auth/*` & MCP)

| Command                                                               | Backing Surface                                                                                          | Auth                             | Status      |
| :-------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------- | :------------------------------- | :---------- |
| `reframe auth login`                                                  | Auth.md `service_auth`: `POST /api/agent-auth/identity` → `/claim` → `POST /api/agent-auth/oauth2/token` | User approves 6-digit code       | **Shipped** |
| `reframe auth login --with-api-key`                                   | Stores `rfm_...` key for profile (prompt/stdin/env)                                                      | Workspace API key                | **Shipped** |
| `reframe auth status`                                                 | Local profile + MCP `get_client_mcp_status`                                                              | `rfaccess_` or `rfm_`            | **Shipped** |
| `reframe auth refresh`                                                | `POST /api/agent-auth/oauth2/token` (`jwt-bearer` grant)                                                 | `identity_assertion`             | **Shipped** |
| `reframe auth logout`                                                 | `POST /api/agent-auth/oauth2/revoke` (RFC 7009) + local delete                                           | Stored credentials               | **Shipped** |
| `reframe auth profiles`                                               | Lists configured profiles                                                                                | None                             | **Shipped** |
| `reframe workspace status`                                            | MCP `get_client_mcp_status`                                                                              | `rfaccess_` or `rfm_`            | **Shipped** |
| `reframe workspace settings`                                          | MCP `get_connection_settings`                                                                            | `rfaccess_` (`connection:read`)  | **Shipped** |
| `reframe workspace use --workspace-id ... --channel-id ... --confirm` | MCP `update_connection_settings`                                                                         | `rfaccess_` (`connection:write`) | **Shipped** |

### 2.3 Outbound Calls (`https://a.reframe.cx/v1/outbound-calls*` & `https://mcp.reframe.cx/client`)

| Command                                                          | Backing Surface                                                                                             | Auth                  | Status      |
| :--------------------------------------------------------------- | :---------------------------------------------------------------------------------------------------------- | :-------------------- | :---------- |
| `reframe calls options`                                          | MCP `get_outbound_call_options`                                                                             | `rfaccess_` or `rfm_` | **Shipped** |
| `reframe calls list [--status ...] [--search ...] [--limit ...]` | MCP `list_outbound_calls`                                                                                   | `rfaccess_` or `rfm_` | **Shipped** |
| `reframe calls get [--job-id ... \| --phone ...]`                | MCP `get_outbound_call_status`                                                                              | `rfaccess_` or `rfm_` | **Shipped** |
| `reframe calls result <job_id>`                                  | MCP `get_outbound_call_result`                                                                              | `rfaccess_` or `rfm_` | **Shipped** |
| `reframe calls create`                                           | REST `POST /v1/outbound-calls` (with `rfm_`) or MCP `create_outbound_call` (with `rfaccess_` + `--confirm`) | `rfm_` or `rfaccess_` | **Shipped** |
| `reframe calls bulk --file <path\|->`                            | REST `POST /v1/outbound-calls/bulk` (1–50 calls atomic)                                                     | `rfm_`                | **Shipped** |
| `reframe calls update <job_id>`                                  | MCP `update_outbound_call_context`                                                                          | `rfaccess_` or `rfm_` | **Shipped** |
| `reframe calls reschedule <job_id> --scheduled-for ...`          | MCP `reschedule_outbound_call`                                                                              | `rfaccess_` or `rfm_` | **Shipped** |
| `reframe calls cancel <job_id> [--reason ...]`                   | MCP `cancel_outbound_call`                                                                                  | `rfaccess_` or `rfm_` | **Shipped** |
| `reframe calls retry <job_id>`                                   | MCP `retry_outbound_call`                                                                                   | `rfaccess_` or `rfm_` | **Shipped** |

### 2.4 Leads, Messaging, Webhooks & Generic MCP

| Command                                                | Backing Surface                                                                            | Auth                  | Status      |
| :----------------------------------------------------- | :----------------------------------------------------------------------------------------- | :-------------------- | :---------- |
| `reframe leads create`                                 | REST `POST /v1/leads`                                                                      | `rfm_`                | **Shipped** |
| `reframe messages send`                                | REST `POST /v1/messages`                                                                   | `rfm_`                | **Shipped** |
| `reframe webhooks test-inbound --token ...`            | REST `POST /v1/webhooks/inbound/<token>` (header or HMAC-SHA256, optional `?dry_run=true`) | Webhook secret        | **Shipped** |
| `reframe webhooks verify --secret ... --signature ...` | Offline HMAC-SHA256 verification for Reframe outbound webhooks                             | None (local)          | **Shipped** |
| `reframe mcp tools`                                    | Streamable HTTP `tools/list` (`https://mcp.reframe.cx/client`)                             | `rfaccess_` or `rfm_` | **Shipped** |
| `reframe mcp call <tool> [--args ...]`                 | Streamable HTTP `tools/call` (`https://mcp.reframe.cx/client`)                             | `rfaccess_` or `rfm_` | **Shipped** |

---

## 3. Full Reframe CX App Coverage Matrix

Mapping every domain in the Reframe CX platform (`apps/web`, `packages/backend`, `apps/client-mcp`) to CLI coverage:

| Reframe App Domain                      | Live External API / Protocol Today                                                                                          | CLI Status                          | Commands in v0.1.0                                                                  | Roadmap Gap (Backend API Needed for Full CRUD)                                                               |
| :-------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------- | :---------------------------------- | :---------------------------------------------------------------------------------- | :----------------------------------------------------------------------------------------------------------- |
| **Public Pricing, Docs & Discovery**    | `/api/v1/health`, `/api/v1/plans`, `/.well-known/*`, `/llms.txt`, Markdown twins, `/api/v1/a2a`                             | **100% Covered**                    | `health`, `plans`, `search`, `docs`, `discover`, `a2a card\|ask`                    | None                                                                                                         |
| **Agent Auth & OAuth Connections**      | `/api/agent-auth/*` (`service_auth`, `jwt-bearer`, `revoke`), MCP `get/update_connection_settings`, `get_client_mcp_status` | **100% Covered**                    | `auth login\|status\|refresh\|logout\|profiles`, `workspace status\|settings\|use`  | Optional local loopback OAuth PKCE browser login if desired later                                            |
| **Outbound AI Phone Calls**             | REST `POST /v1/outbound-calls`, `/v1/outbound-calls/bulk` + 9 Client MCP lifecycle tools                                    | **100% Covered**                    | `calls options\|list\|get\|result\|create\|bulk\|update\|reschedule\|cancel\|retry` | Outbound retry-policy CRUD & campaign management (`outbound-calls/campaigns`) have no public `/v1/*` API yet |
| **Leads & Lead Intake**                 | REST `POST /v1/leads`, `POST /v1/webhooks/inbound/<token>`                                                                  | **Partial (Create + Inbound Test)** | `leads create`, `webhooks test-inbound`                                             | `GET/PATCH /v1/leads`, pipeline stage transitions, drafts, and CSV import need public `/v1/leads*` endpoints |
| **Unified Outbound Messaging**          | REST `POST /v1/messages` (WhatsApp, SMS, Email, Webchat, Messenger, Instagram)                                              | **Partial (Send)**                  | `messages send`                                                                     | Message delivery status lookup (`GET /v1/messages/:id`) needs a public `/v1` read endpoint                   |
| **Webhooks (Inbound & Outbound)**       | `POST /v1/webhooks/inbound/<token>` + outbound HMAC-SHA256 signing                                                          | **Partial (Test & Verify)**         | `webhooks test-inbound`, `webhooks verify`                                          | Managing webhook subscriptions & delivery logs needs `/v1/webhooks` CRUD endpoints                           |
| **Client MCP Tooling**                  | Streamable HTTP `https://mcp.reframe.cx/client` (all 12 tools)                                                              | **100% Covered**                    | Dedicated commands + generic `mcp tools` / `mcp call`                               | Automatically inherits any new tool added to `client-mcp` via `reframe mcp call`                             |
| **AI Agents & Prompt Config**           | Read-only via MCP `get_outbound_call_options`                                                                               | **Partial (List/Inspect)**          | `calls options`                                                                     | Full agent CRUD, version publishing, voice/model config, and preview testing need `/v1/agents` API           |
| **Channels & Phone Numbers**            | Read-only outbound readiness via MCP `get_outbound_call_options` & `get_connection_settings`                                | **Partial (List/Inspect)**          | `calls options`, `workspace settings`                                               | Channel provisioning, phone requests, WhatsApp/Meta/Email OAuth setup live in dashboard only                 |
| **Contacts & CRM**                      | Implicit contact creation/linking via `POST /v1/leads` & `POST /v1/messages`                                                | **Planned**                         | —                                                                                   | Needs `/v1/contacts` list/get/update/block endpoints                                                         |
| **Conversations & Inbox**               | Dashboard/Convex only                                                                                                       | **Planned**                         | —                                                                                   | Needs `/v1/conversations` list/get/messages/handoff endpoints                                                |
| **Bookings & Cal.com / Dentalore**      | Dashboard + internal voice MCP only                                                                                         | **Planned**                         | —                                                                                   | Needs `/v1/bookings` list/get/create/reschedule/cancel endpoints                                             |
| **Knowledge Base**                      | Dashboard/Convex only                                                                                                       | **Planned**                         | —                                                                                   | Needs `/v1/knowledge-base` upload/sync/search/delete endpoints                                               |
| **Orders & Menu**                       | Dashboard/Convex only                                                                                                       | **Planned**                         | —                                                                                   | Needs `/v1/orders` & `/v1/menu` endpoints                                                                    |
| **Outbound Campaigns**                  | Dashboard/Convex only                                                                                                       | **Planned**                         | —                                                                                   | Needs `/v1/campaigns` create/start/pause/status endpoints                                                    |
| **Analytics, Billing & Usage**          | Dashboard/Convex only (public plans via `/api/v1/plans`)                                                                    | **Planned**                         | `plans` (public catalog only)                                                       | Needs `/v1/usage` & `/v1/analytics` endpoints                                                                |
| **Team, API Keys & Workspace Settings** | Dashboard/Convex only                                                                                                       | **Planned**                         | —                                                                                   | Needs `/v1/api-keys`, `/v1/team`, `/v1/escalation` endpoints                                                 |

---

## 4. Distribution & Publishing Channels

| Channel                 | Package / Formula                                                    | Install Command                                           | Verification Command |
| :---------------------- | :------------------------------------------------------------------- | :-------------------------------------------------------- | :------------------- |
| **npm**                 | `@reframe-cx/cli` (+ 8 `@reframe-cx/cli-*` optional binary packages) | `npm install -g @reframe-cx/cli` or `npx @reframe-cx/cli` | `reframe --version`  |
| **Homebrew**            | `reframe-cx/tap/reframe` (`github.com/reframe-cx/homebrew-tap`)      | `brew install reframe-cx/tap/reframe`                     | `reframe --version`  |
| **GitHub Releases**     | `github.com/reframe-cx/cli` (public mirror)                          | Download `.tar.gz`/`.zip` + verify `SHA256SUMS.txt`       | `reframe --version`  |
| **Cargo (from source)** | `reframe-cli` crate                                                  | `cargo install --git https://github.com/reframe-cx/cli`   | `reframe --version`  |

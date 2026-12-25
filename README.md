# Reframe CX CLI (`reframe`)

Official command-line interface for **[Reframe CX](https://reframe.cx)** — the Arabic and English AI receptionist platform for calls, WhatsApp, messaging, leads, and bookings.

Built in Rust for zero-dependency startup, deterministic exit codes, and agent-friendly JSON output.

## Install

### Homebrew (macOS & Linux)

```bash
brew install reframe-cx/tap/reframe
```

### npm / npx (macOS, Linux & Windows)

```bash
npm install -g @reframe-cx/cli
# or run without installing:
npx @reframe-cx/cli --version
```

### Verify

```bash
reframe --version
reframe health
reframe plans --market egypt
```

## Quick Start

### 1. Zero-Auth Public Commands

```bash
reframe health
reframe plans --market saudiArabia --billing yearly
reframe search "webhook signature"
reframe docs /developers/api
reframe a2a ask "Compare Starter and Growth plans in Egypt"
reframe discover
```

### 2. Authenticate

**Option A — Auth.md `service_auth` (recommended for agents & interactive CLI):**

```bash
reframe auth login --scope "outbound_calls:read outbound_calls:write connection:read"
```

Open the printed `/claim` link, enter the 6-digit code, and select your workspace. Access tokens refresh automatically via RFC 7523 `jwt-bearer`.

**Option B — Workspace API Key (`rfm_...`, required for REST `/v1/*` leads, messages, and bulk calls):**

```bash
reframe auth login --with-api-key
# or via environment variable:
export REFRAME_API_KEY="rfm_..."
```

### 3. Script Calls, Leads, Messages, Webhooks & MCP

```bash
# Discover available agents and outbound phone lines
reframe calls options

# Queue an outbound AI phone call (preview first with --dry-run)
reframe calls create \
  --agent-id YOUR_AGENT_ID \
  --channel-id YOUR_CHANNEL_ID \
  --phone +201012345678 \
  --objective "Confirm tomorrow's 3pm dental appointment" \
  --idempotency-key appt-1042

# Monitor & manage outbound call lifecycle
reframe calls list --status queue
reframe calls get --job-id JOB_ID
reframe calls result JOB_ID
reframe calls reschedule JOB_ID --scheduled-for 2026-12-26T14:00:00+02:00 --timezone Africa/Cairo
reframe calls cancel JOB_ID --reason "Customer rescheduled"

# Create a lead
reframe leads create --name "Sara Ali" --mobile "+201012345678" --company "Nile Dental" --meta utm_source=cli

# Send an outbound message
reframe messages send --phone "+201012345678" --platform whatsapp --text "Your appointment is confirmed."

# Verify an outbound Reframe webhook signature offline
reframe webhooks verify --secret "$WEBHOOK_SECRET" --signature "$X_REFRAME_SIGNATURE" --file payload.json

# Call any Client MCP tool directly
reframe mcp tools
reframe mcp call get_outbound_call_options --args '{}'
```

## Agent & Scripting Ergonomics

- **Auto JSON mode:** Pass `--json` (or pipe stdout) for compact machine-readable JSON.
- **RFC 9457 error diagnostics:** Structured errors print to `stderr` with `code`, `detail`, `hint`, `field_errors`, and bulk `index`.
- **Exit codes:** `0` success · `1` runtime · `2` validation/usage · `3` auth/scope · `4` not found · `5` conflict · `6` rate limited.
- **Dry-run safety:** Pass `--dry-run` on any mutating command to inspect the exact payload without executing it.

See [COVERAGE.md](./COVERAGE.md) for the complete command & Reframe CX application coverage matrix.

## License

MIT © Reframe CX, Inc.

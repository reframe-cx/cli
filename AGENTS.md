# AGENTS.md — Using `reframe` CLI as an AI Agent

Use the official `reframe` CLI (`@reframe-cx/cli` / `reframe-cx/tap/reframe`) to interact with Reframe CX reliably from shell tools.

## Rules for Autonomous Agents

1. **Always pass `--json`** (or pipe stdout) to guarantee deterministic JSON responses on `stdout` and structured RFC 9457 error objects on `stderr`.
2. **Inspect before mutating:**
   - Run `reframe calls options --json` before calling `reframe calls create` to confirm valid `agent_id` and ready `channel_id`.
   - Use `--dry-run` to inspect payloads before placing calls.
   - Require explicit human confirmation before passing `--confirm` on `reframe calls create` (MCP) or `reframe workspace use`.
3. **Never log or persist secrets:**
   - Use `reframe auth login --no-poll --json` if presenting a `/claim` URL + 6-digit `user_code` to a human, or `reframe auth login` in an interactive terminal.
   - Pass API keys via `REFRAME_API_KEY` environment variable rather than CLI flags.
4. **Use idempotency keys:** Always pass `--idempotency-key <unique-key>` on `reframe calls create`, `reframe calls bulk`, and `reframe leads create` so retries are safe.
5. **Handle exit codes:**
   - `0`: success
   - `2`: validation error (fix arguments / `field_errors`)
   - `3`: unauthorized / missing scope (re-authenticate or request required scope)
   - `4`: resource not found
   - `5`: conflict (e.g. active call already exists or blocked contact)
   - `6`: rate limited (wait `retry_after_seconds` before retrying)

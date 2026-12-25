use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::json;
use tempfile::TempDir;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn reframe_cmd(cfg_dir: &TempDir) -> Command {
    let mut cmd = Command::cargo_bin("reframe").expect("reframe binary");
    cmd.env("REFRAME_CONFIG_DIR", cfg_dir.path());
    cmd.env_remove("REFRAME_API_KEY");
    cmd.env_remove("REFRAME_TOKEN");
    cmd
}

#[test]
fn version_flag_prints_binary_and_semver() {
    let tmp = TempDir::new().unwrap();
    reframe_cmd(&tmp)
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::starts_with("reframe 0.1.0"));
}

#[test]
fn version_subcommand_outputs_json() {
    let tmp = TempDir::new().unwrap();
    let assert = reframe_cmd(&tmp)
        .args(["version", "--json"])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let val: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["name"], "reframe");
    assert_eq!(val["version"], "0.1.0");
    assert_eq!(val["api_version"], "v1");
}

#[test]
fn completions_generates_zsh_script() {
    let tmp = TempDir::new().unwrap();
    reframe_cmd(&tmp)
        .args(["completions", "zsh"])
        .assert()
        .success()
        .stdout(predicate::str::contains("#compdef reframe"));
}

#[test]
fn webhooks_verify_valid_and_invalid_hmac() {
    let tmp = TempDir::new().unwrap();
    let payload_path = tmp.path().join("event.json");
    let raw = r#"{"event_id":"evt_1","event_type":"call.completed"}"#;
    std::fs::write(&payload_path, raw).unwrap();

    let sig = reframe_cli::commands::webhooks::compute_hmac_sha256_hex(
        b"whsec_test_secret",
        raw.as_bytes(),
    )
    .unwrap();

    reframe_cmd(&tmp)
        .args([
            "webhooks",
            "verify",
            "--secret",
            "whsec_test_secret",
            "--signature",
            &sig,
            "--file",
            payload_path.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"valid\":true"));

    reframe_cmd(&tmp)
        .args([
            "webhooks",
            "verify",
            "--secret",
            "whsec_test_secret",
            "--signature",
            "0000000000000000000000000000000000000000000000000000000000000000",
            "--file",
            payload_path.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .code(2);
}

#[tokio::test]
async fn public_health_plans_search_and_a2a() {
    let server = MockServer::start().await;
    let tmp = TempDir::new().unwrap();

    Mock::given(method("GET"))
        .and(path("/api/v1/health"))
        .and(header("x-api-version", "v1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "service": "reframe-api",
            "version": "v1",
            "status": "operational"
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v1/plans"))
        .and(query_param("market", "egypt"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "pricingUrl": "https://reframe.cx/pricing",
            "annualDiscountPercent": 20,
            "markets": [{
                "market": "egypt",
                "currency": "EGP",
                "starter": { "name": "Starter", "monthly": 2900, "yearly": 27840, "includedMinutes": 500, "extraMinute": 5 },
                "growth": { "name": "Growth", "monthly": 5900, "yearly": 56640, "includedMinutes": 1200, "extraMinute": 4.5 }
            }],
            "freeTrial": { "creditCardRequired": false, "url": "https://reframe.cx/sign-up" }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/v1/a2a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "task": {
                    "id": "task_1",
                    "status": {
                        "state": "TASK_STATE_COMPLETED",
                        "message": {
                            "parts": [{ "text": "# Reframe CX Pricing Plans", "mediaType": "text/markdown" }]
                        }
                    }
                }
            }
        })))
        .mount(&server)
        .await;

    reframe_cmd(&tmp)
        .args(["--site-url", &server.uri(), "health", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\":\"operational\""));

    reframe_cmd(&tmp)
        .args([
            "--site-url",
            &server.uri(),
            "plans",
            "--market",
            "egypt",
            "--json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"currency\":\"EGP\""));

    reframe_cmd(&tmp)
        .args([
            "--site-url",
            &server.uri(),
            "a2a",
            "ask",
            "Pricing in Egypt",
            "--output",
            "human",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("# Reframe CX Pricing Plans"));
}

#[tokio::test]
async fn rest_calls_leads_messages_and_rfc9457_exit_codes() {
    let server = MockServer::start().await;
    let tmp = TempDir::new().unwrap();

    // Store API key via stdin
    reframe_cmd(&tmp)
        .args(["auth", "login", "--with-api-key", "--stdin", "--json"])
        .write_stdin("rfm_test_key_0123456789abcdef\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("\"auth_kind\":\"api_key\""));

    // Outbound call create -> 202
    Mock::given(method("POST"))
        .and(path("/v1/outbound-calls"))
        .and(header("x-api-key", "rfm_test_key_0123456789abcdef"))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({
            "job_id": "job_123",
            "phone": "+201012345678",
            "status": "queued",
            "scheduled_for": null,
            "dashboard_url": "/dashboard/ws_1/outbound-calls/job_123",
            "idempotent": false
        })))
        .mount(&server)
        .await;

    reframe_cmd(&tmp)
        .args([
            "--api-url",
            &server.uri(),
            "calls",
            "create",
            "--agent-id",
            "ag_1",
            "--channel-id",
            "ch_1",
            "--phone",
            "+201012345678",
            "--objective",
            "Confirm appointment",
            "--json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"job_id\":\"job_123\""));

    // Lead create -> 201
    Mock::given(method("POST"))
        .and(path("/v1/leads"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "lead_id": "lead_42",
            "reference_number": "LD-2026-00042",
            "status": "new",
            "contact_id": "cnt_1",
            "dashboard_url": "/dashboard/ws_1/leads/lead_42",
            "idempotent": false,
            "outbound_call_job_id": null
        })))
        .mount(&server)
        .await;

    reframe_cmd(&tmp)
        .args([
            "--api-url",
            &server.uri(),
            "leads",
            "create",
            "--name",
            "Sara Ali",
            "--mobile",
            "+201012345678",
            "--meta",
            "utm_source=cli",
            "--json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"lead_id\":\"lead_42\""));

    // Message send -> 202
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({
            "messageId": "msg_99",
            "contactId": "cnt_1",
            "channelId": "ch_wa",
            "platform": "whatsapp",
            "status": "queued",
            "createdAt": 1796292000000_i64
        })))
        .mount(&server)
        .await;

    reframe_cmd(&tmp)
        .args([
            "--api-url",
            &server.uri(),
            "messages",
            "send",
            "--phone",
            "+201012345678",
            "--platform",
            "whatsapp",
            "--text",
            "Hello from CLI",
            "--json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"messageId\":\"msg_99\""));

    // Conflict (409) -> exit code 5
    Mock::given(method("POST"))
        .and(path("/v1/outbound-calls/bulk"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "type": "https://reframe.cx/developers/api#errors-conflict",
            "title": "Outbound call conflict",
            "status": 409,
            "code": "conflict",
            "detail": "An active outbound call already exists",
            "hint": "Wait until the current call finishes.",
            "index": 0
        })))
        .mount(&server)
        .await;

    let bulk_file = tmp.path().join("bulk.json");
    std::fs::write(
        &bulk_file,
        r#"{"calls":[{"agent_id":"ag_1","channel_id":"ch_1","phone":"+201012345678","objective":"Test"}]}"#,
    )
    .unwrap();

    reframe_cmd(&tmp)
        .args([
            "--api-url",
            &server.uri(),
            "calls",
            "bulk",
            "--file",
            bulk_file.to_str().unwrap(),
            "--json",
        ])
        .assert()
        .code(5)
        .stderr(predicate::str::contains("\"code\":\"conflict\""));
}

#[tokio::test]
async fn service_auth_no_poll_and_mcp_tool_call() {
    let server = MockServer::start().await;
    let tmp = TempDir::new().unwrap();

    Mock::given(method("POST"))
        .and(path("/api/agent-auth/identity"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": "agreg_test",
            "type": "service_auth",
            "claim_token": "clm_secret_do_not_leak",
            "claim_token_expires": "2026-12-26T12:00:00.000Z",
            "scope": "outbound_calls:read connection:read",
            "claim": {
                "user_code": "482931",
                "verification_uri": "https://reframe.cx/claim?claim_attempt_token=att_1",
                "expires_in": 600,
                "interval": 5
            }
        })))
        .mount(&server)
        .await;

    let out = reframe_cmd(&tmp)
        .args([
            "--site-url",
            &server.uri(),
            "auth",
            "login",
            "--no-poll",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(stdout.contains("\"user_code\":\"482931\""));
    // Verify claim_token is never printed or persisted
    assert!(!stdout.contains("clm_secret_do_not_leak"));
    assert!(!tmp.path().join("credentials.json").exists());

    // Streamable HTTP MCP mock
    Mock::given(method("POST"))
        .and(path("/client"))
        .and(header("authorization", "Bearer rfaccess_demo"))
        .respond_with(|req: &wiremock::Request| {
            let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
            let id = body.get("id").cloned().unwrap_or(json!(null));
            let method_name = body.get("method").and_then(|v| v.as_str()).unwrap_or("");
            match method_name {
                "initialize" => ResponseTemplate::new(200)
                    .insert_header("mcp-session-id", "sess_42")
                    .set_body_json(json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": { "protocolVersion": "2025-11-25", "capabilities": { "tools": {} } }
                    })),
                "notifications/initialized" => ResponseTemplate::new(202),
                "tools/call" => ResponseTemplate::new(200).set_body_json(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "structuredContent": {
                            "calls": [{
                                "job_id": "job_mcp_1",
                                "status": "queued",
                                "phone": "+201012345678",
                                "contact_name": "Omar",
                                "objective": "Follow up"
                            }]
                        }
                    }
                })),
                _ => ResponseTemplate::new(400),
            }
        })
        .mount(&server)
        .await;

    reframe_cmd(&tmp)
        .args([
            "--mcp-url",
            &format!("{}/client", server.uri()),
            "--token",
            "rfaccess_demo",
            "calls",
            "list",
            "--json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"job_id\":\"job_mcp_1\""));
}

#[test]
fn clap_command_tree_is_valid() {
    use clap::CommandFactory;
    reframe_cli::cli::Cli::command().debug_assert();
}

#[test]
fn dry_run_and_confirm_safety_guards() {
    let tmp = TempDir::new().unwrap();

    // Workspace use without --confirm fails with validation exit code 2
    reframe_cmd(&tmp)
        .args([
            "--token",
            "rfaccess_demo",
            "workspace",
            "use",
            "--workspace-id",
            "ws_1",
            "--channel-id",
            "ch_1",
            "--json",
        ])
        .assert()
        .code(2);

    // Dry-run call create prints payload without requiring network
    reframe_cmd(&tmp)
        .args([
            "calls",
            "create",
            "--via",
            "rest",
            "--agent-id",
            "ag_1",
            "--channel-id",
            "ch_1",
            "--phone",
            "+201012345678",
            "--objective",
            "Dry run test",
            "--scheduled-for",
            "2026-12-26T14:00:00Z",
            "--dry-run",
            "--json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"dry_run\":true"))
        .stdout(predicate::str::contains("\"scheduled_for\":"));
}

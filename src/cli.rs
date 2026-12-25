use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

use crate::config::{
    DEFAULT_API_URL, DEFAULT_MCP_URL, DEFAULT_PROFILE, DEFAULT_SITE_URL, RuntimeConfig,
};
use crate::error::AppError;
use crate::output::OutputFormat;

#[derive(Debug, Parser)]
#[command(
    name = "reframe",
    version,
    about = "Official CLI for Reframe CX — script AI receptionist pricing, outbound calls, leads, messaging, webhooks, and MCP tools.",
    long_about = "Official CLI for Reframe CX (https://reframe.cx).\n\nSupports zero-auth public APIs (pricing, health, search, Markdown docs, A2A), Auth.md service_auth device login, workspace API keys (rfm_*), REST v1 endpoints, and all Client MCP outbound-call lifecycle tools.",
    propagate_version = true
)]
pub struct Cli {
    /// Output format (auto switches to compact JSON when piped/non-TTY)
    #[arg(
        short = 'o',
        long,
        global = true,
        env = "REFRAME_OUTPUT",
        default_value = "auto"
    )]
    pub output: OutputFormat,

    /// Shorthand for --output json
    #[arg(long, global = true)]
    pub json: bool,

    /// Named credential profile
    #[arg(long, global = true, env = "REFRAME_PROFILE", default_value = DEFAULT_PROFILE)]
    pub profile: String,

    /// Public Reframe CX site & zero-auth API base URL
    #[arg(long, global = true, env = "REFRAME_SITE_URL", default_value = DEFAULT_SITE_URL)]
    pub site_url: String,

    /// Authenticated workspace REST API base URL
    #[arg(long, global = true, env = "REFRAME_API_URL", default_value = DEFAULT_API_URL)]
    pub api_url: String,

    /// Streamable HTTP Client MCP endpoint URL
    #[arg(long, global = true, env = "REFRAME_MCP_URL", default_value = DEFAULT_MCP_URL)]
    pub mcp_url: String,

    /// Workspace API key override (prefer REFRAME_API_KEY env var or `reframe auth login --api-key`)
    #[arg(long, global = true, env = "REFRAME_API_KEY", hide_env_values = true)]
    pub api_key: Option<String>,

    /// OAuth / service_auth bearer token override (rfaccess_...)
    #[arg(long, global = true, env = "REFRAME_TOKEN", hide_env_values = true)]
    pub token: Option<String>,

    /// Print resolved request payload without executing mutating requests
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Explicitly confirm call placement or workspace default changes
    #[arg(long, alias = "yes", global = true)]
    pub confirm: bool,

    /// Reduce non-essential status output
    #[arg(short = 'q', long, global = true)]
    pub quiet: bool,

    /// Print extra diagnostic detail to stderr
    #[arg(short = 'v', long, global = true)]
    pub verbose: bool,

    /// Disable ANSI colors in terminal output
    #[arg(long, global = true)]
    pub no_color: bool,

    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    pub fn effective_output(&self) -> OutputFormat {
        self.output.resolve(self.json)
    }

    pub fn runtime_config(&self) -> Result<RuntimeConfig, AppError> {
        Ok(RuntimeConfig {
            profile: self.profile.trim().to_string(),
            site_url: RuntimeConfig::trim_url(&self.site_url),
            api_url: RuntimeConfig::trim_url(&self.api_url),
            mcp_url: RuntimeConfig::trim_url(&self.mcp_url),
            api_key_override: self.api_key.clone(),
            token_override: self.token.clone(),
            dry_run: self.dry_run,
            confirm: self.confirm,
            quiet: self.quiet,
            verbose: self.verbose,
            no_color: self.no_color || std::env::var_os("NO_COLOR").is_some(),
            config_dir: RuntimeConfig::resolve_config_dir()?,
        })
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Show detailed CLI version and active endpoint metadata
    Version,

    /// Check Reframe CX public API operational health (zero-auth)
    Health,

    /// List regional pricing plans, included minutes, and trial terms (zero-auth)
    Plans(PlansArgs),

    /// Search Reframe CX product, channel, and developer docs (zero-auth)
    Search(SearchArgs),

    /// Fetch Markdown documentation or /llms.txt (zero-auth)
    Docs(DocsArgs),

    /// Inspect /.well-known discovery documents (API catalog, ARD, OpenAPI, MCP, A2A, OAuth, Skills)
    Discover(DiscoverArgs),

    /// Interact with Reframe CX's public Agent2Agent (A2A) JSON-RPC endpoint
    A2a(A2aArgs),

    /// Run connectivity, auth, and workspace readiness diagnostics
    Doctor,

    /// Authenticate with Reframe CX (Auth.md service_auth or workspace API key)
    Auth(AuthArgs),

    /// Inspect or switch connected workspace and default outbound channel
    Workspace(WorkspaceArgs),

    /// Create, schedule, list, inspect, update, reschedule, cancel, or retry outbound AI calls
    Calls(CallsArgs),

    /// Create and deduplicate workspace leads
    Leads(LeadsArgs),

    /// Send unified outbound messages (WhatsApp, SMS, email, webchat, Messenger, Instagram)
    Messages(MessagesArgs),

    /// Test inbound lead webhooks and verify outbound HMAC-SHA256 signatures
    Webhooks(WebhooksArgs),

    /// Inspect and invoke Streamable HTTP Client MCP tools directly
    Mcp(McpArgs),

    /// Generate shell completion scripts (bash, zsh, fish, powershell)
    Completions(CompletionsArgs),
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum PricingMarketArg {
    #[value(name = "egypt")]
    Egypt,
    #[value(name = "saudiArabia", alias = "saudi", alias = "ksa")]
    SaudiArabia,
    #[value(name = "uae")]
    Uae,
    #[value(name = "global")]
    Global,
}

impl PricingMarketArg {
    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::Egypt => "egypt",
            Self::SaudiArabia => "saudiArabia",
            Self::Uae => "uae",
            Self::Global => "global",
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum BillingArg {
    Monthly,
    Yearly,
}

impl BillingArg {
    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
        }
    }
}

#[derive(Debug, Args)]
pub struct PlansArgs {
    /// Filter by regional pricing market
    #[arg(long)]
    pub market: Option<PricingMarketArg>,

    /// Highlight monthly or yearly billing interval
    #[arg(long)]
    pub billing: Option<BillingArg>,
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// Keywords or natural-language search query
    pub query: Vec<String>,

    /// Maximum number of results (1-20)
    #[arg(long)]
    pub limit: Option<u8>,

    /// Preferred locale (en or ar)
    #[arg(long)]
    pub locale: Option<String>,
}

#[derive(Debug, Args)]
pub struct DocsArgs {
    /// Site path (e.g. /developers/api, /mcp, /pricing, /auth.md, /llms.txt)
    #[arg(default_value = "/llms.txt")]
    pub path: String,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum DiscoverTarget {
    All,
    ApiCatalog,
    Ard,
    Openapi,
    Mcp,
    A2a,
    Oauth,
    Skills,
}

#[derive(Debug, Args)]
pub struct DiscoverArgs {
    /// Specific discovery document to fetch (defaults to a summary of all)
    #[arg(long, default_value = "all")]
    pub only: DiscoverTarget,
}

#[derive(Debug, Args)]
pub struct A2aArgs {
    #[command(subcommand)]
    pub command: A2aCommand,
}

#[derive(Debug, Subcommand)]
pub enum A2aCommand {
    /// Fetch the public A2A Agent Card (/.well-known/agent-card.json)
    Card,

    /// Send a synchronous JSON-RPC SendMessage query to /api/v1/a2a
    Ask(A2aAskArgs),
}

#[derive(Debug, Args)]
pub struct A2aAskArgs {
    /// Prompt text to send to the Reframe CX A2A agent
    pub message: Vec<String>,

    /// Optional explicit skill ID (pricing-lookup, site-and-docs-search, integration-and-auth-discovery)
    #[arg(long)]
    pub skill: Option<String>,

    /// Optional pricing market hint
    #[arg(long)]
    pub market: Option<PricingMarketArg>,

    /// Optional billing hint
    #[arg(long)]
    pub billing: Option<BillingArg>,

    /// Optional locale hint (en or ar)
    #[arg(long)]
    pub locale: Option<String>,
}

#[derive(Debug, Args)]
pub struct AuthArgs {
    #[command(subcommand)]
    pub command: AuthCommand,
}

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Sign in with Auth.md service_auth (default) or store a workspace API key (--api-key)
    Login(AuthLoginArgs),

    /// Inspect current authentication state and verify workspace access
    Status,

    /// Refresh the access token using the stored service_auth identity_assertion
    Refresh,

    /// Revoke remote service_auth credentials (RFC 7009) and clear local profile
    Logout,

    /// List locally configured profiles
    Profiles,
}

#[derive(Debug, Args)]
pub struct AuthLoginArgs {
    /// Store a workspace API key (rfm_...) instead of running service_auth claim login
    #[arg(long = "with-api-key")]
    pub use_api_key: bool,

    /// Read API key from stdin (for scripts/CI with --api-key)
    #[arg(long)]
    pub stdin: bool,

    /// Space-separated scopes for service_auth (defaults to read-only: outbound_calls:read connection:read)
    #[arg(long)]
    pub scope: Option<String>,

    /// Optional Reframe account email hint for /claim
    #[arg(long)]
    pub login_hint: Option<String>,

    /// Friendly client name displayed on the /claim approval page
    #[arg(long, default_value = "Reframe CLI")]
    pub name: String,

    /// Start registration and print verification_uri + user_code without polling (agent handoff mode)
    #[arg(long)]
    pub no_poll: bool,

    /// Maximum seconds to wait for user approval before timing out
    #[arg(long, default_value_t = 600)]
    pub timeout_seconds: u64,
}

#[derive(Debug, Args)]
pub struct WorkspaceArgs {
    #[command(subcommand)]
    pub command: WorkspaceCommand,
}

#[derive(Debug, Subcommand)]
pub enum WorkspaceCommand {
    /// Check authenticated workspace ID, token type, scopes, and settings link
    Status,

    /// Show connected workspace, default outbound channel, and available options
    Settings,

    /// Switch connected workspace and default outbound phone line (requires --confirm)
    Use(WorkspaceUseArgs),
}

#[derive(Debug, Args)]
pub struct WorkspaceUseArgs {
    /// Target Reframe workspace ID
    #[arg(long)]
    pub workspace_id: String,

    /// Default outbound-ready phone channel ID
    #[arg(long)]
    pub channel_id: String,
}

#[derive(Debug, Args)]
pub struct CallsArgs {
    #[command(subcommand)]
    pub command: CallsCommand,
}

#[derive(Debug, Subcommand)]
pub enum CallsCommand {
    /// List available AI agents and ready outbound phone channels
    Options(CallsOptionsArgs),

    /// List outbound call jobs (queue, scheduled, history, or raw status)
    List(CallsListArgs),

    /// Check live status of an outbound call by job ID or phone number
    Get(CallsGetArgs),

    /// Retrieve call outcome, summary, structured analysis, and transcript (if scoped)
    Result(CallsResultArgs),

    /// Queue or schedule a single outbound AI phone call (REST with API key, or MCP with --confirm)
    Create(Box<CallsCreateArgs>),

    /// Atomically queue or schedule 1 to 50 outbound calls from JSON file or stdin (`-`)
    Bulk(CallsBulkArgs),

    /// Edit objective, notes, required questions, or success criteria on a pending call
    Update(CallsUpdateArgs),

    /// Move a pending outbound call to a new future time
    Reschedule(CallsRescheduleArgs),

    /// Cancel a scheduled, queued, or retry-scheduled outbound call
    Cancel(CallsCancelArgs),

    /// Retry a failed or retry-scheduled outbound call immediately
    Retry(CallsRetryArgs),
}

#[derive(Debug, Args)]
pub struct CallsOptionsArgs {
    /// Optional workspace ID guard
    #[arg(long)]
    pub workspace_id: Option<String>,
}

#[derive(Debug, Args)]
pub struct CallsListArgs {
    /// Queue view or raw status (scheduled, queue, history, queued, dispatching, dialing, in_progress, retry_scheduled, completed, failed, cancelled)
    #[arg(long)]
    pub status: Option<String>,

    /// Filter by phone number or contact name
    #[arg(long)]
    pub search: Option<String>,

    /// Maximum number of calls to return (1-100)
    #[arg(long)]
    pub limit: Option<u8>,
}

#[derive(Debug, Args)]
pub struct CallsGetArgs {
    /// Outbound call job ID
    #[arg(long)]
    pub job_id: Option<String>,

    /// Destination phone number in E.164 format (when job_id is unknown)
    #[arg(long)]
    pub phone: Option<String>,

    /// Optional raw status filter when querying by phone
    #[arg(long)]
    pub status_filter: Option<String>,
}

#[derive(Debug, Args)]
pub struct CallsResultArgs {
    /// Outbound call job ID
    pub job_id: String,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CallTransport {
    Auto,
    Rest,
    Mcp,
}

#[derive(Debug, Args)]
pub struct CallsCreateArgs {
    /// Transport backend (auto uses REST for rfm_ API keys when channel_id is set, or MCP for OAuth/service_auth)
    #[arg(long, default_value = "auto")]
    pub via: CallTransport,

    /// Read full JSON request body from a file or `-` for stdin
    #[arg(long)]
    pub file: Option<String>,

    /// Active Reframe AI agent ID
    #[arg(long)]
    pub agent_id: Option<String>,

    /// Outbound-enabled phone channel ID (optional for MCP if connection default is set)
    #[arg(long)]
    pub channel_id: Option<String>,

    /// Destination phone number in E.164 format (e.g. +201012345678)
    #[arg(long)]
    pub phone: Option<String>,

    /// Existing Reframe contact ID
    #[arg(long)]
    pub contact_id: Option<String>,

    /// Existing Reframe lead ID
    #[arg(long)]
    pub lead_id: Option<String>,

    /// Optional display name for the callee
    #[arg(long)]
    pub contact_name: Option<String>,

    /// Clear business objective / goal for the AI agent
    #[arg(long, alias = "goal")]
    pub objective: Option<String>,

    /// Extra instructions or context notes
    #[arg(long)]
    pub notes: Option<String>,

    /// Questions the agent should try to answer (MCP transport; repeatable)
    #[arg(long = "required-question")]
    pub required_questions: Vec<String>,

    /// Criteria for a successful call outcome (MCP transport)
    #[arg(long)]
    pub success_criteria: Option<String>,

    /// Optional schedule time as Unix ms or RFC 3339 timestamp (e.g. 2026-12-26T14:00:00+02:00)
    #[arg(long)]
    pub scheduled_for: Option<String>,

    /// Optional IANA timezone (e.g. Africa/Cairo)
    #[arg(long)]
    pub timezone: Option<String>,

    /// Deduplication key so retries safely replay the same job
    #[arg(long)]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Args)]
pub struct CallsBulkArgs {
    /// Path to JSON file containing `{"calls":[...]}` (or a bare JSON array), or `-` for stdin
    #[arg(long)]
    pub file: String,
}

#[derive(Debug, Args)]
pub struct CallsUpdateArgs {
    /// Outbound call job ID
    pub job_id: String,

    /// Updated business objective / goal
    #[arg(long, alias = "goal")]
    pub objective: Option<String>,

    /// Updated context notes
    #[arg(long)]
    pub notes: Option<String>,

    /// Updated required questions (repeatable)
    #[arg(long = "required-question")]
    pub required_questions: Vec<String>,

    /// Updated success criteria
    #[arg(long)]
    pub success_criteria: Option<String>,
}

#[derive(Debug, Args)]
pub struct CallsRescheduleArgs {
    /// Outbound call job ID
    pub job_id: String,

    /// Future scheduled time (Unix ms or RFC 3339 timestamp)
    #[arg(long)]
    pub scheduled_for: String,

    /// Optional IANA timezone
    #[arg(long)]
    pub timezone: Option<String>,
}

#[derive(Debug, Args)]
pub struct CallsCancelArgs {
    /// Outbound call job ID
    pub job_id: String,

    /// Optional cancellation reason
    #[arg(long)]
    pub reason: Option<String>,
}

#[derive(Debug, Args)]
pub struct CallsRetryArgs {
    /// Outbound call job ID
    pub job_id: String,
}

#[derive(Debug, Args)]
pub struct LeadsArgs {
    #[command(subcommand)]
    pub command: LeadsCommand,
}

#[derive(Debug, Subcommand)]
pub enum LeadsCommand {
    /// Create a workspace lead and link its canonical contact (POST /v1/leads)
    Create(LeadsCreateArgs),
}

#[derive(Debug, Args)]
pub struct LeadsCreateArgs {
    /// Read full JSON request body from a file or `-` for stdin
    #[arg(long)]
    pub file: Option<String>,

    /// Full name of the lead
    #[arg(long = "name", alias = "caller-name")]
    pub caller_name: Option<String>,

    /// Mobile/phone number (E.164 or national with --country)
    #[arg(long)]
    pub mobile: Option<String>,

    /// Email address
    #[arg(long)]
    pub email: Option<String>,

    /// Company or clinic name
    #[arg(long)]
    pub company: Option<String>,

    /// City or location
    #[arg(long)]
    pub city: Option<String>,

    /// Requested product, service, or procedure
    #[arg(long)]
    pub service_interest: Option<String>,

    /// Free-text requirements summary
    #[arg(long)]
    pub requirements: Option<String>,

    /// Requested callback window
    #[arg(long)]
    pub preferred_callback_time: Option<String>,

    /// Urgency label (e.g. low, medium, high)
    #[arg(long)]
    pub urgency: Option<String>,

    /// Mark whether the lead asked about pricing
    #[arg(long)]
    pub pricing_asked: Option<bool>,

    /// Mark whether the lead requested a callback
    #[arg(long)]
    pub callback_requested: Option<bool>,

    /// Additional operator notes
    #[arg(long)]
    pub special_notes: Option<String>,

    /// Workspace lead pipeline stage key
    #[arg(long)]
    pub stage_key: Option<String>,

    /// Assigned workspace user ID
    #[arg(long)]
    pub owner_user_id: Option<String>,

    /// Assigned workspace team ID
    #[arg(long)]
    pub assigned_team_id: Option<String>,

    /// 2-letter ISO country code for national phone numbers (e.g. EG, SA, AE)
    #[arg(long = "country", alias = "default-phone-country")]
    pub default_phone_country: Option<String>,

    /// External CRM record ID
    #[arg(long)]
    pub external_id: Option<String>,

    /// 8-128 character deduplication key for idempotent retries
    #[arg(long)]
    pub idempotency_key: Option<String>,

    /// Key=value scalar metadata (repeatable, e.g. --meta utm_source=meta_ads)
    #[arg(long = "meta")]
    pub metadata: Vec<String>,
}

#[derive(Debug, Args)]
pub struct MessagesArgs {
    #[command(subcommand)]
    pub command: MessagesCommand,
}

#[derive(Debug, Subcommand)]
pub enum MessagesCommand {
    /// Send a unified outbound message (POST /v1/messages)
    Send(MessagesSendArgs),
}

#[derive(Debug, Args)]
pub struct MessagesSendArgs {
    /// Read full JSON request body from a file or `-` for stdin
    #[arg(long)]
    pub file: Option<String>,

    /// Recipient phone in E.164 format
    #[arg(long)]
    pub phone: Option<String>,

    /// Recipient email address
    #[arg(long)]
    pub email: Option<String>,

    /// Existing Reframe contact ID
    #[arg(long)]
    pub contact_id: Option<String>,

    /// Specific workspace channel ID
    #[arg(long)]
    pub channel_id: Option<String>,

    /// Delivery platform (whatsapp, sms, email, voice, webchat, messenger, instagram)
    #[arg(long)]
    pub platform: Option<String>,

    /// Plain text message body
    #[arg(long)]
    pub text: Option<String>,

    /// Approved template ID (for template payloads)
    #[arg(long)]
    pub template_id: Option<String>,

    /// Template variable substitution key=value (repeatable)
    #[arg(long = "var")]
    pub template_vars: Vec<String>,

    /// Media asset URL (for media payloads)
    #[arg(long)]
    pub media_url: Option<String>,

    /// Optional caption for media payloads
    #[arg(long)]
    pub caption: Option<String>,

    /// Optional external correlation ID
    #[arg(long)]
    pub external_id: Option<String>,

    /// Optional scalar metadata key=value (repeatable)
    #[arg(long = "meta")]
    pub metadata: Vec<String>,
}

#[derive(Debug, Args)]
pub struct WebhooksArgs {
    #[command(subcommand)]
    pub command: WebhooksCommand,
}

#[derive(Debug, Subcommand)]
pub enum WebhooksCommand {
    /// Send a payload to a Reframe inbound lead webhook (POST /v1/webhooks/inbound/<token>)
    TestInbound(WebhooksTestInboundArgs),

    /// Verify a Reframe outbound webhook HMAC-SHA256 signature locally (offline)
    Verify(WebhooksVerifyArgs),
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum InboundAuthMode {
    Header,
    Hmac,
    None,
}

#[derive(Debug, Args)]
pub struct WebhooksTestInboundArgs {
    /// Inbound webhook token from Settings -> Webhooks
    #[arg(long)]
    pub token: String,

    /// JSON payload file path or `-` for stdin
    #[arg(long)]
    pub file: String,

    /// Authentication mode configured on the inbound webhook
    #[arg(long, default_value = "header")]
    pub auth_mode: InboundAuthMode,

    /// Shared secret (sent in header or used for HMAC-SHA256 signing)
    #[arg(long, env = "REFRAME_WEBHOOK_SECRET", hide_env_values = true)]
    pub secret: Option<String>,

    /// Custom header name (defaults to X-Webhook-Secret for header mode, X-Signature-256 for hmac)
    #[arg(long)]
    pub header_name: Option<String>,

    /// Pass ?dry_run=true so Reframe captures a sample and returns mapped_fields without creating a lead
    #[arg(long)]
    pub sample: bool,
}

#[derive(Debug, Args)]
pub struct WebhooksVerifyArgs {
    /// Outbound webhook signing secret
    #[arg(long, env = "REFRAME_WEBHOOK_SECRET", hide_env_values = true)]
    pub secret: String,

    /// Signature header value from `x-reframe-signature` (raw hex or `sha256=<hex>`)
    #[arg(long)]
    pub signature: String,

    /// Raw request body file path or `-` for stdin
    #[arg(long)]
    pub file: String,
}

#[derive(Debug, Args)]
pub struct McpArgs {
    #[command(subcommand)]
    pub command: McpCommand,
}

#[derive(Debug, Subcommand)]
pub enum McpCommand {
    /// List all tools exposed by the authenticated Reframe Client MCP server
    Tools,

    /// Invoke any Reframe Client MCP tool directly with JSON arguments
    Call(McpCallArgs),
}

#[derive(Debug, Args)]
pub struct McpCallArgs {
    /// Exact MCP tool name (e.g. get_outbound_call_options, list_outbound_calls)
    pub tool: String,

    /// JSON object string, `@path/to/file.json`, or `-` for stdin
    #[arg(long, default_value = "{}")]
    pub args: String,
}

#[derive(Debug, Args)]
pub struct CompletionsArgs {
    /// Target shell
    pub shell: Shell,
}

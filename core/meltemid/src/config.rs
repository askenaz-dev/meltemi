// SPDX-License-Identifier: Apache-2.0

//! Minimal configuration (design D13).
//!
//! Precedence, low to high: built-in defaults < user config
//! (`<config_dir>/config.toml`) < project config
//! (`<project_root>/.meltemi/config.toml`) < `MELTEMI_*` environment
//! variables. CLI flags (highest) are applied by the binaries, not here.
//!
//! Fase 0 needed only the agent command; `catalogo-flota` adds the catalog
//! selection (`agent.id`), the registry override (`fleet.registry`) and the
//! user-declared agents (`[[fleet.custom]]`). The shape stays small.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

/// How long an escalated permission request waits for a human decision
/// (espera-humana D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitPolicy {
    /// No deadline: wait as long as at least one client is connected.
    WhileConnected,
    /// Wait at most this many seconds, then deny audited as `timeout`.
    Bounded(u64),
}

/// Environment override for the agent command (a full command line, parsed
/// with shell-words semantics by the ACP layer).
pub const ENV_AGENT_COMMAND: &str = "MELTEMI_AGENT_COMMAND";

/// Environment override for the fleet registry snapshot: a path to a local
/// registry TOML that replaces the embedded one (see `fleet`).
pub const ENV_FLEET_REGISTRY: &str = "MELTEMI_FLEET_REGISTRY";

/// An agent declared by the user outside the registry (`[[fleet.custom]]`).
/// It joins the fleet catalog with source `custom` and participates in
/// detection and selection like any entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomAgent {
    /// User-chosen catalog id, selectable via `agent.id`.
    pub id: String,
    /// Human-readable name shown in the catalog.
    pub name: String,
    /// Launch command (program first); the program is what detection probes.
    pub command: Vec<String>,
}

/// Which file declares a launch profile (flota-en-arbol design D8). It decides
/// what a surface may do to it: only a profile of the managed store is renamed
/// or removed from one; the others are changed in the file that holds them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ProfileOrigin {
    /// The daemon-owned store, written by `subscription/link`.
    Managed,
    /// The user's own `config.toml`, written by hand.
    #[default]
    User,
    /// A project's `.meltemi/config.toml`, which travels with the repository.
    Project,
}

/// A launch profile (`[[fleet.profile]]`, flota-multiproveedor): a catalog
/// agent run under a selected authentication context. The `env` overlay
/// redirects which account the official binary authenticates as (e.g.
/// `HOME`/`XDG_CONFIG_HOME`) — Meltemi never reads the credential itself (§2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FleetProfile {
    /// Profile name, selectable per session. It is the identifier: session
    /// records cite it and it names the directory the provider's CLI signed in
    /// to, so it never changes once a profile exists.
    pub name: String,
    /// The free name a person gave it (`label`, flota-en-arbol design D4).
    /// Shown, never used as a path; absent means the profile is called by its
    /// identifier, which is what every profile written before this key is.
    pub label: Option<String>,
    /// The file that declares it. A later file overriding an earlier one by
    /// name takes the profile, and its origin, whole.
    pub origin: ProfileOrigin,
    /// The catalog id of the underlying agent to launch.
    pub agent: String,
    /// Environment overlay applied to the binary's subprocess (`${VAR}`
    /// references resolved at launch; never a plaintext secret).
    pub env: Vec<(String, String)>,
    /// The model this profile runs by default, verbatim and opaque.
    ///
    /// "Profile = agent + account + model" is what turns "docs on the cheap
    /// model" into a choice made once instead of a ritual per session. What a
    /// session declares explicitly overrides it; a profile that declares
    /// nothing imposes nothing (modelo-y-esfuerzo-por-sesion design D4).
    pub model: Option<String>,
    /// The effort this profile runs by default, on the same terms.
    pub effort: Option<String>,
}

impl FleetProfile {
    /// The name a surface shows: the free name, or the identifier when the
    /// profile declares none.
    #[must_use]
    pub fn display_name(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }
}

/// One MCP server the user declared once, to inject into compatible agents
/// (mcp-passthrough D1). Sensitive values live as `$VAR` references, never
/// literals — Meltemi references the user's environment, never stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerConfig {
    /// Human-readable server name (the injection is audited by name).
    pub name: String,
    /// The transport.
    pub transport: McpTransport,
}

/// An MCP server transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpTransport {
    /// A local process speaking MCP over stdio.
    Stdio {
        command: String,
        args: Vec<String>,
        /// Environment entries as `(NAME, "$VAR")` references.
        env: Vec<(String, String)>,
    },
    /// A remote MCP server over HTTP.
    Http { url: String },
}

/// Resolved daemon configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// User-owned delegation limits, read once for each coordinator.
    pub lead: LeadLimits,
    /// The agent command line, e.g. `["npx", "-y", "some-acp-agent"]`.
    /// Takes precedence over [`Config::agent_id`] when both are set.
    pub agent_command: Option<Vec<String>>,
    /// A fleet catalog id selecting the agent (`[agent] id`). With neither
    /// this nor a command set, requesting a session yields error 2000
    /// (`agent_command_not_configured`).
    pub agent_id: Option<String>,
    /// Local file replacing the embedded fleet registry snapshot.
    pub fleet_registry: Option<PathBuf>,
    /// User-declared agents joining the fleet catalog, in declaration order
    /// (user config first, project config after; same id overrides).
    pub fleet_custom: Vec<CustomAgent>,
    /// Declared MCP servers to inject into compatible agents; project overrides
    /// global by name (mcp-passthrough D1).
    pub mcp_servers: Vec<McpServerConfig>,
    /// Hygiene diagnostics for MCP declarations with plaintext-secret-looking
    /// values; never carry the value itself.
    pub mcp_diagnostics: Vec<String>,
    /// Launch profiles joining the catalog (`[[fleet.profile]]`); project
    /// overrides global by name (flota-multiproveedor).
    pub fleet_profiles: Vec<FleetProfile>,
    /// Hygiene diagnostics for profiles with plaintext-secret-looking env
    /// values; never carry the value itself.
    pub fleet_diagnostics: Vec<String>,
    /// `[permissions] wait`: escalation policy of interactive flows. `None`
    /// keeps the default (wait while a client is connected).
    pub permission_wait: Option<WaitPolicy>,
    /// `[permissions] implement-wait`: policy of autonomous implement turns.
    /// `None` keeps the default (bounded 30 s, the pre-existing value).
    pub implement_wait: Option<WaitPolicy>,
    /// `[permissions] no-client-grace`: seconds a pending request survives
    /// with no client connected before the constitutional deny (§3). `None`
    /// keeps the default (30).
    pub no_client_grace: Option<u64>,
    /// `[permissions] project-reads = "ask"`: reading and searching inside the
    /// project ask too (permisos-sin-ruido D4).
    pub project_reads_ask: bool,
    /// `[permissions] internal-tools = "ask"`: a tool that only organises the
    /// agent's own work asks too (herramientas-internas-del-agente D4).
    pub internal_tools_ask: bool,
    /// Diagnostics for invalid `[permissions]` values (default kept).
    pub permission_diagnostics: Vec<String>,
    /// `[sessions] idle-timeout`: seconds a session waits for its next
    /// instruction, holding its agent subprocess, before ending. `None` keeps
    /// the default (900 = fifteen minutes).
    pub idle_timeout: Option<u64>,
    /// `[sessions] max-idle`: how many sessions may wait at once. `None` keeps
    /// the default (3). Reaching it closes the OLDEST wait, never refuses a new
    /// session.
    pub max_idle_sessions: Option<usize>,
    /// `[identity]`: which mesh to read the user's identity from, and where to
    /// send a machine to sign in. `None` means identity is off, which is the
    /// default and not an error (identidad-propia design D5).
    ///
    /// User scope only. A table in a project's configuration is ignored with a
    /// diagnostic, because identity belongs to the person and the machine and a
    /// `login-server` in a versioned file would be committed.
    pub identity: Option<IdentityConfig>,
    /// Diagnostics for `[identity]`: an unknown mesh, a login server that is not
    /// an `https` URL, or a table found where it does not belong.
    pub identity_diagnostics: Vec<String>,
    /// `[sessions] lever-wait`: seconds the agent may take to answer each lever
    /// set on what it announces, before the session is refused without a
    /// prompt. `None` keeps the default (30) (modelo-por-opcion-anunciada D3).
    pub lever_wait: Option<u64>,
    /// Diagnostics for invalid `[sessions]` values (default kept).
    pub session_diagnostics: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "kebab-case")]
pub struct LeadLimits {
    pub(crate) depth: usize,
    pub(crate) parallel: usize,
    pub(crate) attempts: usize,
}

impl Default for LeadLimits {
    fn default() -> Self {
        Self {
            depth: 1,
            parallel: 2,
            attempts: 3,
        }
    }
}

impl LeadLimits {
    fn read(value: Option<&toml::Value>) -> Self {
        let defaults = Self::default();
        let bounded = |field, fallback, upper| {
            value
                .and_then(|value| value.get(field))
                .and_then(toml::Value::as_integer)
                .and_then(|n| usize::try_from(n).ok())
                .map_or(fallback, |n| n.clamp(1, upper))
        };
        Self {
            depth: bounded("depth", defaults.depth, 3),
            parallel: bounded("parallel", defaults.parallel, 8),
            attempts: bounded("attempts", defaults.attempts, 8),
        }
    }
}

impl Config {
    /// The wait policy of interactive flows (propose, SDD cycle, direct).
    pub fn interactive_wait(&self) -> WaitPolicy {
        self.permission_wait.unwrap_or(WaitPolicy::WhileConnected)
    }

    /// The wait policy of autonomous implement turns: bounded by default so
    /// an unattended pipeline never stalls silently.
    pub fn autonomous_wait(&self) -> WaitPolicy {
        self.implement_wait.unwrap_or(WaitPolicy::Bounded(30))
    }

    /// How long a pending request survives with no client connected before
    /// the constitutional deny fires (absorbs a tunnel blip).
    pub fn no_client_grace(&self) -> Duration {
        Duration::from_secs(self.no_client_grace.unwrap_or(30))
    }

    /// How long a session waits for its next instruction before ending.
    ///
    /// The default is deliberately conservative because the resource is real:
    /// a waiting session holds a live agent subprocess, which is memory and a
    /// process of the user's provider. Fifteen minutes is long enough to think
    /// and short enough that a forgotten window does not become a leak
    /// (sesion-que-espera design D4).
    pub fn idle_timeout(&self) -> Duration {
        Duration::from_secs(self.idle_timeout.unwrap_or(900))
    }

    /// How many sessions may wait at once.
    pub fn max_idle_sessions(&self) -> usize {
        self.max_idle_sessions.unwrap_or(3)
    }

    /// How long the agent may take to answer each lever set on what it
    /// announces. Bounded because the first prompt waits on it, and a session
    /// that never starts is worse than one refused with a reason.
    pub fn lever_wait(&self) -> Duration {
        self.lever_wait
            .map_or(crate::lever_options::LEVER_WAIT, Duration::from_secs)
    }
}

/// Which mesh answers for identity, and how to reach its login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityConfig {
    /// The mesh the user runs. One accepted value today; anything else is
    /// refused with a remedy rather than tried, because a client Meltemi cannot
    /// read is a client whose output it would guess at.
    pub mesh: String,
    /// The login server the linking gesture names, when the user runs their own.
    pub login_server: Option<String>,
    /// The client binary, by name or by path. `None` means the mesh's usual
    /// name, resolved on the PATH like any other tool.
    pub command: Option<String>,
}

/// The only mesh this build knows how to read.
///
/// A list of one, and a refusal for anything else. Accepting an unknown name
/// would mean running an unknown binary and parsing whatever it printed, which
/// is the failure the whole change is built to avoid.
pub const KNOWN_MESHES: &[&str] = &["tailscale"];

#[derive(Debug, Default, Deserialize)]
struct RawIdentity {
    #[serde(default)]
    mesh: Option<String>,
    #[serde(default, rename = "login-server")]
    login_server: Option<String>,
    #[serde(default)]
    command: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawConfig {
    lead: Option<toml::Value>,
    #[serde(default)]
    agent: RawAgent,
    #[serde(default)]
    fleet: RawFleet,
    #[serde(default)]
    mcp: RawMcp,
    #[serde(default)]
    permissions: RawPermissions,
    #[serde(default)]
    sessions: RawSessions,
    #[serde(default)]
    identity: RawIdentity,
    /// The switch of the agent's internal tools, as [`internal_tools_in`] read
    /// it from the file. Apart from the typed reading on purpose: whatever it
    /// holds, it must not take the rest of the file with it.
    #[serde(skip)]
    internal_tools: Vec<InternalToolsSwitch>,
}

/// One place where a file sets the switch of the agent's internal tools, or
/// means to.
#[derive(Debug)]
struct InternalToolsSwitch {
    /// The table and the key, as written.
    written: String,
    /// What it holds, of whatever type.
    value: toml::Value,
    /// Whether it is not the setting's own spelling: `internal-tool`,
    /// `internalTools`, or the right key under `[permission]`.
    misnamed: bool,
}

/// Every place of a configuration file that sets the switch of the agent's
/// internal tools: `internal-tools` under `[permissions]`, `internal_tools` as
/// its alias, and the spellings that are plainly meant for it. Those are read
/// too, because this is the one switch that takes a grant back: a key nobody
/// reads would leave the grant on for somebody who wrote that they do not want
/// it.
fn internal_tools_in(file: &toml::Table) -> Vec<InternalToolsSwitch> {
    let bare = |name: &str| -> String {
        name.chars()
            .filter(|c| !matches!(c, '-' | '_'))
            .flat_map(char::to_lowercase)
            .collect()
    };
    let mut found = Vec::new();
    for table in ["permissions", "permission"] {
        let Some(toml::Value::Table(settings)) = file.get(table) else {
            continue;
        };
        for (key, value) in settings {
            if !matches!(bare(key).as_str(), "internaltools" | "internaltool") {
                continue;
            }
            let own = table == "permissions"
                && matches!(key.as_str(), "internal-tools" | "internal_tools");
            found.push(InternalToolsSwitch {
                written: format!("[{table}] {key}"),
                value: value.clone(),
                misnamed: !own,
            });
        }
    }
    found
}

impl RawConfig {
    /// The `[identity]` values, borrowed, so the caller reads them without
    /// consuming the rest of the file.
    fn identity_ref(&self) -> (&Option<String>, &Option<String>, &Option<String>) {
        (
            &self.identity.mesh,
            &self.identity.login_server,
            &self.identity.command,
        )
    }

    /// Whether this file says anything at all about identity.
    fn declares_identity(&self) -> bool {
        self.identity.mesh.is_some()
            || self.identity.login_server.is_some()
            || self.identity.command.is_some()
    }
}

#[derive(Debug, Default, Deserialize)]
struct RawSessions {
    /// Non-negative seconds (0 = do not wait at all: a turn ends its session,
    /// which is the behaviour before sesion-que-espera).
    #[serde(default, rename = "idle-timeout")]
    idle_timeout: Option<i64>,
    /// Non-negative count (0 = do not keep any session waiting).
    #[serde(default, rename = "max-idle")]
    max_idle: Option<i64>,
    /// Positive seconds: zero would refuse every lever before the agent could
    /// answer it.
    #[serde(default, rename = "lever-wait")]
    lever_wait: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
struct RawPermissions {
    /// `"while-connected"` or a positive number of seconds.
    #[serde(default)]
    wait: Option<WaitSpec>,
    /// Same shape, for autonomous implement turns.
    #[serde(default, rename = "implement-wait")]
    implement_wait: Option<WaitSpec>,
    /// Non-negative seconds (0 = the constitutional deny fires immediately
    /// when the last client disconnects).
    #[serde(default, rename = "no-client-grace")]
    no_client_grace: Option<i64>,
    /// `"allow"` (the default) or `"ask"`.
    #[serde(default, rename = "project-reads", alias = "project_reads")]
    project_reads: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum WaitSpec {
    Seconds(i64),
    Mode(String),
}

/// Parses one wait value; an invalid one keeps the default and leaves a
/// diagnostic with the remedy (never a panic).
fn parse_wait(spec: WaitSpec, key: &str, diagnostics: &mut Vec<String>) -> Option<WaitPolicy> {
    match spec {
        WaitSpec::Mode(mode) if mode == "while-connected" => Some(WaitPolicy::WhileConnected),
        WaitSpec::Mode(other) => {
            diagnostics.push(format!(
                "permissions.{key} `{other}` is not recognized; use \"while-connected\" \
                 or a positive number of seconds (default kept)"
            ));
            None
        }
        WaitSpec::Seconds(n) if n >= 1 => Some(WaitPolicy::Bounded(n as u64)),
        WaitSpec::Seconds(n) => {
            diagnostics.push(format!(
                "permissions.{key} `{n}` must be a positive number of seconds (default kept)"
            ));
            None
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct RawMcp {
    #[serde(default)]
    servers: Vec<RawMcpServer>,
}

#[derive(Debug, Deserialize)]
struct RawMcpServer {
    name: String,
    /// stdio transport.
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: std::collections::BTreeMap<String, String>,
    /// http transport.
    #[serde(default)]
    url: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawAgent {
    /// The agent command, either as a single string (`"npx -y agent"`) or an
    /// explicit argv array (`["npx", "-y", "agent"]`).
    #[serde(default)]
    command: Option<CommandSpec>,
    /// A fleet catalog id, the declarative alternative to `command`.
    #[serde(default)]
    id: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawFleet {
    /// Path to a local registry TOML replacing the embedded snapshot.
    #[serde(default)]
    registry: Option<String>,
    /// User-declared agents.
    #[serde(default)]
    custom: Vec<RawCustomAgent>,
    /// Launch profiles (flota-multiproveedor).
    #[serde(default)]
    profile: Vec<RawFleetProfile>,
}

#[derive(Debug, Deserialize)]
struct RawFleetProfile {
    name: String,
    /// The free name shown for the profile; the identifier stays `name`.
    #[serde(default)]
    label: Option<String>,
    agent: String,
    #[serde(default)]
    env: std::collections::BTreeMap<String, String>,
    /// The provider's own model name. Read as a string and never validated:
    /// what accepts or rejects it is the agent (design D1).
    #[serde(default)]
    model: Option<String>,
    /// The provider's own effort level, on the same terms.
    #[serde(default)]
    effort: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawCustomAgent {
    id: String,
    /// Defaults to the id when omitted.
    #[serde(default)]
    name: Option<String>,
    command: CommandSpec,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum CommandSpec {
    Line(String),
    Argv(Vec<String>),
}

impl CommandSpec {
    fn into_argv(self) -> Option<Vec<String>> {
        let argv = match self {
            CommandSpec::Line(line) => split_command_line(&line),
            CommandSpec::Argv(argv) => argv,
        };
        if argv.is_empty() { None } else { Some(argv) }
    }
}

/// Splits a command line into arguments honoring double and single quotes.
/// Deliberately small: full shell parsing is not a Fase 0 goal.
fn split_command_line(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_arg = false;
    let mut quote: Option<char> = None;
    for ch in line.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => match ch {
                '"' | '\'' => {
                    in_arg = true;
                    quote = Some(ch);
                }
                c if c.is_whitespace() => {
                    if in_arg {
                        args.push(std::mem::take(&mut current));
                        in_arg = false;
                    }
                }
                c => {
                    in_arg = true;
                    current.push(c);
                }
            },
        }
    }
    if in_arg {
        args.push(current);
    }
    args
}

impl Config {
    /// Loads and merges configuration from all sources, honoring precedence.
    ///
    /// `config_dir` is the user config directory; `project_root` is the target
    /// repository root (its `.meltemi/config.toml` overrides the user file).
    pub fn load(config_dir: &Path, project_root: Option<&Path>) -> Self {
        let mut config = Config::default();

        // Linked subscriptions load FIRST (vincular-suscripciones D2): they are
        // ordinary profile blocks in the daemon-owned store, and loading them
        // before the user's config means the merge-by-name below lets anything
        // written by hand win over a homonymous link.
        if let Some(raw) = read_config_file(&crate::subscriptions::store_path(config_dir)) {
            config.apply_from(raw, ProfileOrigin::Managed);
        }
        if let Some(raw) = read_config_file(&config_dir.join("config.toml")) {
            config.apply_identity(raw.identity_ref());
            config.lead = LeadLimits::read(raw.lead.as_ref());
            config.apply(raw);
        }
        if let Some(root) = project_root
            && let Some(raw) = read_config_file(&root.join(".meltemi").join("config.toml"))
        {
            // `[identity]` is NOT applied from a project. Said rather than
            // silently dropped: a user who wrote it there deserves to know why
            // nothing happened (design D5).
            if raw.declares_identity() {
                config.identity_diagnostics.push(
                    "[identity] in a project's .meltemi/config.toml is ignored: identity \
                     belongs to the person and the machine, and a login-server in a versioned \
                     file would be committed — move the table to your user config.toml"
                        .to_string(),
                );
            }
            config.apply_from(raw, ProfileOrigin::Project);
        }
        config.apply_env();
        config
    }

    /// Reads `[identity]` from a user-scope file.
    ///
    /// Every refusal keeps the default — identity off — and says why with a
    /// remedy, which is the house discipline: a bad value must not stop the
    /// daemon from starting.
    fn apply_identity(&mut self, raw: (&Option<String>, &Option<String>, &Option<String>)) {
        let (mesh, login_server, command) = raw;
        let Some(mesh) = mesh else {
            if login_server.is_some() || command.is_some() {
                self.identity_diagnostics.push(
                    "[identity] has no `mesh`, so identity stays off: name the mesh you run \
                     (today: tailscale)"
                        .to_string(),
                );
            }
            return;
        };
        let mesh = mesh.trim().to_lowercase();
        if !KNOWN_MESHES.contains(&mesh.as_str()) {
            self.identity_diagnostics.push(format!(
                "[identity] mesh `{mesh}` is not one this build can read, so identity stays \
                 off: this build reads {} — a mesh it cannot read is a binary whose output it \
                 would have to guess at",
                KNOWN_MESHES.join(", ")
            ));
            return;
        }
        let login_server = match login_server {
            Some(url) if !url.trim().is_empty() => {
                let url = url.trim();
                if !url.starts_with("https://") {
                    self.identity_diagnostics.push(format!(
                        "[identity] login-server `{url}` is not an https URL, so identity stays \
                         off: a login sent over plain http is a login anyone on the way can read"
                    ));
                    return;
                }
                Some(url.to_string())
            }
            _ => None,
        };
        let command = command
            .as_deref()
            .map(str::trim)
            .filter(|command| !command.is_empty())
            .map(str::to_string);
        self.identity = Some(IdentityConfig {
            mesh,
            login_server,
            command,
        });
    }

    /// Applies a file the user wrote by hand: their own `config.toml`.
    fn apply(&mut self, raw: RawConfig) {
        self.apply_from(raw, ProfileOrigin::User);
    }

    /// Applies one file over what is already loaded. `origin` says which file
    /// it is, for the launch profiles it declares.
    fn apply_from(&mut self, raw: RawConfig, origin: ProfileOrigin) {
        if let Some(spec) = raw.permissions.wait
            && let Some(policy) = parse_wait(spec, "wait", &mut self.permission_diagnostics)
        {
            self.permission_wait = Some(policy);
        }
        if let Some(spec) = raw.permissions.implement_wait
            && let Some(policy) =
                parse_wait(spec, "implement-wait", &mut self.permission_diagnostics)
        {
            self.implement_wait = Some(policy);
        }
        // Either file can ask for more and neither can ask for less: a project's
        // configuration arrives with the repository, and it does not undo what
        // the user decided for their machine.
        match raw.permissions.project_reads.as_deref() {
            None | Some("allow") => {}
            Some("ask") => self.project_reads_ask = true,
            Some(other) => self.permission_diagnostics.push(format!(
                "permissions.project-reads `{other}` is not recognized; use \"allow\" or \"ask\" \
                 (default kept)"
            )),
        }
        // The one switch that takes a grant back fails closed: whoever does not
        // want this grant takes it back, on their machine or for everybody who
        // opens the project, and no file gives it to somebody who asked to be
        // asked. Only the grant's own word, `"allow"`, leaves it on. `"ask"`
        // in any case asks; so does every other value, a text or not, and it
        // is said: somebody who wrote `false`, `"never"` or `"deny"` there did
        // not mean to keep the grant.
        for switch in &raw.internal_tools {
            let said = switch.value.as_str();
            if switch.misnamed {
                self.permission_diagnostics.push(format!(
                    "`{}` is not a setting; write `internal-tools` under `[permissions]`. It was \
                     read as that setting meanwhile",
                    switch.written
                ));
            } else if !said.is_some_and(|said| said == "allow" || said.eq_ignore_ascii_case("ask"))
            {
                self.permission_diagnostics.push(format!(
                    "permissions.internal-tools `{}` is not recognized; use \"allow\" or \"ask\". \
                     It was read as \"ask\": only \"allow\" keeps the agent's internal tools \
                     from asking",
                    switch.value
                ));
            }
            if said != Some("allow") {
                self.internal_tools_ask = true;
            }
        }
        if let Some(grace) = raw.permissions.no_client_grace {
            if grace >= 0 {
                self.no_client_grace = Some(grace as u64);
            } else {
                self.permission_diagnostics.push(format!(
                    "permissions.no-client-grace `{grace}` must be zero or more seconds \
                     (default kept)"
                ));
            }
        }
        if let Some(seconds) = raw.sessions.idle_timeout {
            if seconds >= 0 {
                self.idle_timeout = Some(seconds as u64);
            } else {
                self.session_diagnostics.push(format!(
                    "sessions.idle-timeout `{seconds}` must be zero or more seconds                      (default kept)"
                ));
            }
        }
        if let Some(count) = raw.sessions.max_idle {
            if count >= 0 {
                self.max_idle_sessions = Some(count as usize);
            } else {
                self.session_diagnostics.push(format!(
                    "sessions.max-idle `{count}` must be zero or more (default kept)"
                ));
            }
        }
        if let Some(seconds) = raw.sessions.lever_wait {
            if seconds >= 1 {
                self.lever_wait = Some(seconds as u64);
            } else {
                self.session_diagnostics.push(format!(
                    "sessions.lever-wait `{seconds}` must be one second or more (default kept)"
                ));
            }
        }
        if let Some(command) = raw.agent.command.and_then(CommandSpec::into_argv) {
            self.agent_command = Some(command);
        }
        if let Some(id) = raw.agent.id.filter(|id| !id.trim().is_empty()) {
            self.agent_id = Some(id);
        }
        if let Some(registry) = raw.fleet.registry.filter(|p| !p.trim().is_empty()) {
            self.fleet_registry = Some(PathBuf::from(registry));
        }
        for custom in raw.fleet.custom {
            if custom.id.trim().is_empty() {
                tracing::warn!("ignoring fleet.custom entry with an empty id");
                continue;
            }
            let Some(command) = custom.command.into_argv() else {
                tracing::warn!(id = %custom.id, "ignoring fleet.custom entry with an empty command");
                continue;
            };
            let agent = CustomAgent {
                name: custom.name.unwrap_or_else(|| custom.id.clone()),
                id: custom.id,
                command,
            };
            match self.fleet_custom.iter_mut().find(|c| c.id == agent.id) {
                Some(existing) => *existing = agent,
                None => self.fleet_custom.push(agent),
            }
        }
        for raw in raw.mcp.servers {
            // Hygiene lint: flag plaintext-secret-looking values with a remedy,
            // never copying the value into the diagnostic (D1).
            for (key, value) in &raw.env {
                if looks_like_plaintext_secret(value) {
                    self.mcp_diagnostics.push(format!(
                        "mcp server `{}` env `{key}` looks like a plaintext secret; \
                         reference an environment variable instead (e.g. `\"$MY_TOKEN\"`)",
                        raw.name
                    ));
                }
            }
            let transport = if let Some(command) = raw.command {
                McpTransport::Stdio {
                    command,
                    args: raw.args,
                    env: raw.env.into_iter().collect(),
                }
            } else if let Some(url) = raw.url {
                if looks_like_plaintext_secret(&url) {
                    self.mcp_diagnostics.push(format!(
                        "mcp server `{}` url embeds what looks like a secret; \
                         reference an environment variable instead",
                        raw.name
                    ));
                }
                McpTransport::Http { url }
            } else {
                tracing::warn!(name = %raw.name, "mcp server has neither command nor url; ignored");
                continue;
            };
            let server = McpServerConfig {
                name: raw.name,
                transport,
            };
            // Project overrides global by name.
            match self.mcp_servers.iter_mut().find(|s| s.name == server.name) {
                Some(existing) => *existing = server,
                None => self.mcp_servers.push(server),
            }
        }
        for raw in raw.fleet.profile {
            if raw.name.trim().is_empty() || raw.agent.trim().is_empty() {
                tracing::warn!("ignoring fleet.profile with an empty name or agent");
                continue;
            }
            // Hygiene lint: a plaintext-secret-looking env value REFUSES the
            // profile (never launch with a bare secret); the remedy names the
            // `${VAR}` form, never the value itself (§2, reuse of mcp-passthrough).
            let mut refused = false;
            for (key, value) in &raw.env {
                if looks_like_plaintext_secret(value) {
                    self.fleet_diagnostics.push(format!(
                        "fleet profile `{}` env `{key}` looks like a plaintext secret; \
                         reference an environment variable instead (e.g. `\"${{MY_TOKEN}}\"`)",
                        raw.name
                    ));
                    refused = true;
                }
            }
            if refused {
                continue;
            }
            // A free name the store would refuse is dropped and said, never
            // repaired: the profile keeps resolving under its identifier.
            let label = match raw.label.as_deref().map(crate::subscriptions::clean_label) {
                Some(Ok(label)) => Some(label),
                Some(Err(_)) => {
                    self.fleet_diagnostics.push(format!(
                        "fleet profile `{}` declares a `label` that is empty, longer than {} \
                         characters or holds a control character; it is shown by its name instead",
                        raw.name,
                        crate::subscriptions::LABEL_MAX_CHARS
                    ));
                    None
                }
                None => None,
            };
            let profile = FleetProfile {
                name: raw.name,
                label,
                origin,
                agent: raw.agent,
                env: raw.env.into_iter().collect(),
                // An empty string is not a choice: it would travel to the agent
                // as though the user had picked something.
                model: raw.model.filter(|m| !m.trim().is_empty()),
                effort: raw.effort.filter(|e| !e.trim().is_empty()),
            };
            match self
                .fleet_profiles
                .iter_mut()
                .find(|p| p.name == profile.name)
            {
                Some(existing) => *existing = profile,
                None => self.fleet_profiles.push(profile),
            }
        }

        // Duplicate-context lens (vincular-suscripciones D6): two profiles of
        // the same agent resolving to the same context value are one
        // subscription under two names — legal, but almost always a silent
        // mistake, so it is said out loud and both keep resolving.
        for i in 0..self.fleet_profiles.len() {
            for j in (i + 1)..self.fleet_profiles.len() {
                let (a, b) = (&self.fleet_profiles[i], &self.fleet_profiles[j]);
                if a.agent != b.agent {
                    continue;
                }
                let shared = a.env.iter().any(|(ak, av)| {
                    !av.trim().is_empty()
                        && b.env.iter().any(|(bk, bv)| {
                            ak == bk && crate::mcp::resolve_ref(av) == crate::mcp::resolve_ref(bv)
                        })
                });
                if shared {
                    let line = format!(
                        "fleet profiles `{}` and `{}` resolve the same context for `{}`:                          they are one subscription under two names",
                        a.name, b.name, a.agent
                    );
                    if !self.fleet_diagnostics.contains(&line) {
                        self.fleet_diagnostics.push(line);
                    }
                }
            }
        }
    }

    fn apply_env(&mut self) {
        if let Ok(line) = std::env::var(ENV_AGENT_COMMAND) {
            let argv = split_command_line(&line);
            if !argv.is_empty() {
                self.agent_command = Some(argv);
            }
        }
        if let Ok(path) = std::env::var(ENV_FLEET_REGISTRY)
            && !path.trim().is_empty()
        {
            self.fleet_registry = Some(PathBuf::from(path));
        }
    }
}

/// Whether a config value looks like a plaintext secret rather than an
/// environment reference: it is not a `$VAR`/`${VAR}` reference and either is a
/// long opaque token or contains an obvious credential marker.
pub fn looks_like_plaintext_secret(value: &str) -> bool {
    let v = value.trim();
    if v.is_empty() || v.starts_with('$') {
        return false; // an env reference is exactly what we want
    }
    // A long, opaque, high-entropy-looking token. A value carrying a path
    // separator is a PATH, not an opaque credential: a Linux context dir
    // (`/home/u/.local/share/...`) fits the token alphabet end to end, and
    // refusing it would silently kill every linked subscription on the one
    // platform whose default paths fit (vincular-suscripciones D4). A real
    // token without separators still lands exactly where it always did.
    let opaque = v.len() >= 20
        && !v.contains('/')
        && !v.contains('\\')
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+' | '='));
    // A common credential prefix carried literally.
    let prefixed = ["sk-", "ghp_", "xoxb-", "AKIA", "Bearer ", "AIza"]
        .iter()
        .any(|p| v.starts_with(p));
    opaque || prefixed
}

fn read_config_file(path: &Path) -> Option<RawConfig> {
    let contents = std::fs::read_to_string(path).ok()?;
    match toml::from_str::<RawConfig>(&contents) {
        Ok(mut raw) => {
            if let Ok(file) = contents.parse::<toml::Table>() {
                raw.internal_tools = internal_tools_in(&file);
            }
            Some(raw)
        }
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "ignoring invalid config file");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_splitting_handles_quotes() {
        assert_eq!(split_command_line("npx -y agent"), ["npx", "-y", "agent"]);
        assert_eq!(
            split_command_line(r#"cmd "two words" 'single q'"#),
            ["cmd", "two words", "single q"]
        );
        assert!(split_command_line("   ").is_empty());
    }

    #[test]
    fn project_config_overrides_user_config() {
        let dir = std::env::temp_dir().join(format!("meltemi-cfg-{}", std::process::id()));
        let user_dir = dir.join("user");
        let project_root = dir.join("project");
        std::fs::create_dir_all(&user_dir).unwrap();
        std::fs::create_dir_all(project_root.join(".meltemi")).unwrap();
        std::fs::write(
            user_dir.join("config.toml"),
            "[agent]\ncommand = \"user-agent --flag\"\n",
        )
        .unwrap();
        std::fs::write(
            project_root.join(".meltemi").join("config.toml"),
            "[agent]\ncommand = [\"project-agent\", \"run\"]\n",
        )
        .unwrap();

        // SAFETY: single-threaded test; no other thread reads the env here.
        unsafe {
            std::env::remove_var(ENV_AGENT_COMMAND);
        }
        let config = Config::load(&user_dir, Some(&project_root));
        assert_eq!(
            config.agent_command.as_deref(),
            Some(["project-agent".to_string(), "run".to_string()].as_slice())
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn fleet_keys_and_agent_id_parse_and_merge() {
        let dir = std::env::temp_dir().join(format!("meltemi-cfg-fleet-{}", std::process::id()));
        let user_dir = dir.join("user");
        let project_root = dir.join("project");
        std::fs::create_dir_all(&user_dir).unwrap();
        std::fs::create_dir_all(project_root.join(".meltemi")).unwrap();
        std::fs::write(
            user_dir.join("config.toml"),
            "[agent]\nid = \"user-choice\"\n\n\
             [[fleet.custom]]\nid = \"mine\"\ncommand = \"my-agent --acp\"\n\n\
             [[fleet.custom]]\nid = \"other\"\nname = \"Other\"\ncommand = [\"other-agent\"]\n",
        )
        .unwrap();
        std::fs::write(
            project_root.join(".meltemi").join("config.toml"),
            "[agent]\nid = \"project-choice\"\n\n\
             [fleet]\nregistry = \"reg.toml\"\n\n\
             [[fleet.custom]]\nid = \"mine\"\nname = \"Mine v2\"\ncommand = \"my-agent-v2\"\n",
        )
        .unwrap();

        // SAFETY: single-threaded test; no other thread reads the env here.
        unsafe {
            std::env::remove_var(ENV_AGENT_COMMAND);
            std::env::remove_var(ENV_FLEET_REGISTRY);
        }
        let config = Config::load(&user_dir, Some(&project_root));
        // Project id overrides the user id; no command is set.
        assert_eq!(config.agent_command, None);
        assert_eq!(config.agent_id.as_deref(), Some("project-choice"));
        assert_eq!(
            config.fleet_registry.as_deref(),
            Some(Path::new("reg.toml"))
        );
        // Custom agents merge by id: the project redefines `mine`; `other`
        // survives from the user config untouched.
        assert_eq!(config.fleet_custom.len(), 2);
        let mine = config.fleet_custom.iter().find(|c| c.id == "mine").unwrap();
        assert_eq!(mine.name, "Mine v2");
        assert_eq!(mine.command, vec!["my-agent-v2".to_string()]);
        let other = config
            .fleet_custom
            .iter()
            .find(|c| c.id == "other")
            .unwrap();
        assert_eq!(other.name, "Other");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_linked_subscription_loads_first_so_hand_written_config_wins() {
        // Scenario: Lo escrito a mano gana y no se desvincula por superficie
        // (the merge half: the store loads before config.toml, and the
        // merge-by-name rule makes the later, hand-written profile win).
        let dir = std::env::temp_dir().join(format!("meltemi-cfg-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            crate::subscriptions::store_path(&dir),
            "[[fleet.profile]]
name = \"work\"
agent = \"provider-a\"
env = { PROVIDER_CONTEXT_DIR = 'C:/ctx/linked' }
",
        )
        .unwrap();
        std::fs::write(
            dir.join("config.toml"),
            "[[fleet.profile]]
name = \"work\"
agent = \"provider-b\"
env = { PROVIDER_CONTEXT_DIR = 'C:/ctx/manual' }
",
        )
        .unwrap();
        let config = Config::load(&dir, None);
        let work: Vec<_> = config
            .fleet_profiles
            .iter()
            .filter(|p| p.name == "work")
            .collect();
        assert_eq!(work.len(), 1, "merged by name, not appended");
        assert_eq!(work[0].agent, "provider-b", "the hand-written profile wins");
        assert_eq!(work[0].env[0].1, "C:/ctx/manual");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hand_written_profile_may_declare_its_free_name() {
        // Scenario: Un cliente anterior sigue vinculando con el identificador
        // (the reading half: a profile without `label` is called by its name).
        let mut config = Config::default();
        config.apply(
            toml::from_str(
                "[[fleet.profile]]\nname = \"team-b\"\nlabel = \"Equipo \\\"B\\\" 🚀\"\nagent = \"provider-a\"\n\n\
                 [[fleet.profile]]\nname = \"plain\"\nagent = \"provider-a\"\n\n\
                 [[fleet.profile]]\nname = \"broken\"\nlabel = \"two\\nlines\"\nagent = \"provider-a\"\n",
            )
            .unwrap(),
        );
        let by_name = |name: &str| {
            config
                .fleet_profiles
                .iter()
                .find(|p| p.name == name)
                .unwrap_or_else(|| panic!("{name} is kept"))
        };
        assert_eq!(by_name("team-b").display_name(), "Equipo \"B\" 🚀");
        assert_eq!(by_name("plain").label, None);
        assert_eq!(by_name("plain").display_name(), "plain");
        // A line break is refused as a name, and the profile is not lost for it.
        assert_eq!(by_name("broken").display_name(), "broken");
        assert!(
            config
                .fleet_diagnostics
                .iter()
                .any(|d| d.contains("`broken`") && d.contains("label")),
            "{:?}",
            config.fleet_diagnostics
        );
    }

    #[test]
    fn each_profile_remembers_the_file_that_declares_it() {
        // Scenario: La que declara un proyecto no se confunde con la del usuario
        let dir = std::env::temp_dir().join(format!("meltemi-cfg-origin-{}", std::process::id()));
        let project = dir.join("repo");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(project.join(".meltemi")).unwrap();
        std::fs::write(
            crate::subscriptions::store_path(&dir),
            "[[fleet.profile]]\nname = \"linked\"\nagent = \"provider-a\"\n\n\
             [[fleet.profile]]\nname = \"shadowed\"\nagent = \"provider-a\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("config.toml"),
            "[[fleet.profile]]\nname = \"mine\"\nagent = \"provider-a\"\n\n\
             [[fleet.profile]]\nname = \"shadowed\"\nagent = \"provider-b\"\n",
        )
        .unwrap();
        std::fs::write(
            project.join(".meltemi").join("config.toml"),
            "[[fleet.profile]]\nname = \"team\"\nlabel = \"Equipo B\"\nagent = \"provider-a\"\n",
        )
        .unwrap();

        let origin_of = |config: &Config, name: &str| {
            config
                .fleet_profiles
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.origin)
        };
        let with_project = Config::load(&dir, Some(&project));
        assert_eq!(
            origin_of(&with_project, "linked"),
            Some(ProfileOrigin::Managed)
        );
        assert_eq!(origin_of(&with_project, "mine"), Some(ProfileOrigin::User));
        assert_eq!(
            origin_of(&with_project, "team"),
            Some(ProfileOrigin::Project)
        );
        // The hand-written homonym wins whole: it is the user's now.
        assert_eq!(
            origin_of(&with_project, "shadowed"),
            Some(ProfileOrigin::User)
        );

        // Without the project its profile is simply not there.
        let without = Config::load(&dir, None);
        assert_eq!(origin_of(&without, "team"), None);
        assert_eq!(origin_of(&without, "linked"), Some(ProfileOrigin::Managed));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_context_path_is_not_a_plaintext_secret() {
        // Scenario: La ruta de contexto no es un secreto
        // The three platforms' default context paths all survive the lens; a
        // real token without separators still trips it.
        for path in [
            "/home/u/.local/share/meltemi/subscriptions/personal",
            r"C:\Users\u\AppData\Roaming\meltemi\data\subscriptions\personal",
            "/Users/u/Library/Application Support/meltemi/subscriptions/personal",
        ] {
            assert!(
                !looks_like_plaintext_secret(path),
                "a path is not an opaque credential: {path}"
            );
        }
        assert!(
            looks_like_plaintext_secret("sk-abcdefghijklmnopqrstuvwxyz12"),
            "a prefixed token still trips"
        );
        assert!(
            looks_like_plaintext_secret("abcdefghijklmnopqrstuvwx1234"),
            "an opaque separator-less token still trips"
        );

        // And a linked-shaped profile RESOLVES instead of being refused.
        let mut config = Config::default();
        config.apply(
            toml::from_str(
                "[[fleet.profile]]\nname = \"personal\"\nagent = \"provider-a\"\nenv = { PROVIDER_CONTEXT_DIR = '/home/u/.local/share/meltemi/subscriptions/personal' }\n",
            )
            .unwrap(),
        );
        assert_eq!(
            config.fleet_profiles.len(),
            1,
            "{:?}",
            config.fleet_diagnostics
        );
        assert!(config.fleet_diagnostics.is_empty());
    }

    #[test]
    fn two_profiles_on_one_context_are_called_one_subscription() {
        // Scenario: Mismo contexto dos veces se advierte
        let mut config = Config::default();
        config.apply(
            toml::from_str(
                "[[fleet.profile]]\nname = \"work\"\nagent = \"provider-a\"\nenv = { CTX = '/home/u/ctx/shared' }\n\n[[fleet.profile]]\nname = \"spare\"\nagent = \"provider-a\"\nenv = { CTX = '/home/u/ctx/shared' }\n\n[[fleet.profile]]\nname = \"other\"\nagent = \"provider-b\"\nenv = { CTX = '/home/u/ctx/shared' }\n",
            )
            .unwrap(),
        );
        // The duplicate is diagnosed by name, and BOTH keep resolving.
        assert!(
            config.fleet_diagnostics.iter().any(|d| d.contains("`work`")
                && d.contains("`spare`")
                && d.contains("one subscription")),
            "{:?}",
            config.fleet_diagnostics
        );
        assert_eq!(config.fleet_profiles.len(), 3, "nothing is refused");
        // A different agent on the same path is NOT the same subscription.
        assert!(
            !config
                .fleet_diagnostics
                .iter()
                .any(|d| d.contains("`other`")),
            "{:?}",
            config.fleet_diagnostics
        );
    }

    #[test]
    fn fleet_profiles_merge_and_refuse_plaintext_secrets() {
        // Scenario: Secreto en claro rehusado por higiene
        // flota-multiproveedor: a clean profile is kept; a profile whose env
        // looks like a plaintext secret is REFUSED with a ${VAR} remedy (never
        // the value).
        let dir = std::env::temp_dir().join(format!("meltemi-prof-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("config.toml"),
            "[[fleet.profile]]\nname = \"work\"\nagent = \"gemini-cli\"\nenv = { HOME = \"${WORK_HOME}\" }\n\n\
             [[fleet.profile]]\nname = \"leaky\"\nagent = \"gemini-cli\"\nenv = { TOKEN = \"sk-abcdefghijklmnopqrstuvwxyz\" }\n",
        )
        .unwrap();
        let config = Config::load(&dir, None);
        // The clean profile survives; the secret-looking one is refused.
        assert_eq!(
            config.fleet_profiles.len(),
            1,
            "only the clean profile is kept"
        );
        assert_eq!(config.fleet_profiles[0].name, "work");
        assert!(
            config
                .fleet_diagnostics
                .iter()
                .any(|d| d.contains("leaky") && d.contains("${")),
            "the remedy names the ${{VAR}} form: {:?}",
            config.fleet_diagnostics
        );
        assert!(
            !config
                .fleet_diagnostics
                .iter()
                .any(|d| d.contains("sk-abcdefghij")),
            "the value never appears in a diagnostic"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn custom_name_defaults_to_its_id() {
        let dir = std::env::temp_dir().join(format!("meltemi-cfg-name-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("config.toml"),
            "[[fleet.custom]]\nid = \"bare\"\ncommand = \"bare-agent\"\n",
        )
        .unwrap();
        // SAFETY: single-threaded test.
        unsafe {
            std::env::remove_var(ENV_AGENT_COMMAND);
            std::env::remove_var(ENV_FLEET_REGISTRY);
        }
        let config = Config::load(&dir, None);
        assert_eq!(config.fleet_custom[0].name, "bare");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mcp_servers_merge_by_name_and_lint_secrets() {
        // Scenarios: Servidor declarado una vez; Nombre repetido por ámbito;
        // Secreto en claro detectado (mcp-passthrough).
        let dir = std::env::temp_dir().join(format!("meltemi-mcp-{}", std::process::id()));
        let user_dir = dir.join("user");
        let project_root = dir.join("project");
        std::fs::create_dir_all(&user_dir).unwrap();
        std::fs::create_dir_all(project_root.join(".meltemi")).unwrap();
        std::fs::write(
            user_dir.join("config.toml"),
            "[[mcp.servers]]\nname = \"fs\"\ncommand = \"user-fs\"\n\n\
             [[mcp.servers]]\nname = \"leaky\"\ncommand = \"x\"\n[mcp.servers.env]\nTOKEN = \"sk-abcdefghijklmnopqrstuvwxyz\"\n",
        )
        .unwrap();
        std::fs::write(
            project_root.join(".meltemi").join("config.toml"),
            "[[mcp.servers]]\nname = \"fs\"\ncommand = \"project-fs\"\n[mcp.servers.env]\nKEY = \"$MY_KEY\"\n",
        )
        .unwrap();
        // SAFETY: single-threaded test.
        unsafe {
            std::env::remove_var(ENV_AGENT_COMMAND);
        }
        let config = Config::load(&user_dir, Some(&project_root));

        // Project overrides the user's `fs` by name; `leaky` survives.
        let fs = config.mcp_servers.iter().find(|s| s.name == "fs").unwrap();
        match &fs.transport {
            McpTransport::Stdio { command, env, .. } => {
                assert_eq!(command, "project-fs", "project wins by name");
                assert_eq!(
                    env[0],
                    ("KEY".into(), "$MY_KEY".into()),
                    "env is a reference"
                );
            }
            _ => panic!("stdio"),
        }
        // The plaintext token was flagged, and its value never entered the
        // diagnostic text.
        assert!(
            config
                .mcp_diagnostics
                .iter()
                .any(|d| d.contains("leaky") && d.contains("plaintext")),
            "the plaintext secret is flagged: {:?}",
            config.mcp_diagnostics
        );
        assert!(
            !config
                .mcp_diagnostics
                .iter()
                .any(|d| d.contains("sk-abcdefghijklmnop")),
            "the secret value must never appear in a diagnostic"
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn secret_detector_positives_and_negatives() {
        assert!(looks_like_plaintext_secret("sk-1234567890abcdef1234"));
        assert!(looks_like_plaintext_secret("ghp_aaaaaaaaaaaaaaaaaaaa"));
        assert!(looks_like_plaintext_secret("AKIAIOSFODNN7EXAMPLE"));
        assert!(looks_like_plaintext_secret(
            "a-very-long-opaque-token-value-1234"
        ));
        // References and short/obvious non-secrets are not flagged.
        assert!(!looks_like_plaintext_secret("$MY_TOKEN"));
        assert!(!looks_like_plaintext_secret("${MY_TOKEN}"));
        assert!(!looks_like_plaintext_secret("./local/path"));
        assert!(!looks_like_plaintext_secret("short"));
    }

    #[test]
    fn defaults_to_no_command() {
        let empty = std::env::temp_dir().join(format!("meltemi-empty-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        // SAFETY: single-threaded test.
        unsafe {
            std::env::remove_var(ENV_AGENT_COMMAND);
        }
        let config = Config::load(&empty, None);
        assert_eq!(config.agent_command, None);
        std::fs::remove_dir_all(&empty).ok();
    }
}

#[cfg(test)]
mod espera_humana_tests {
    use super::*;

    /// Each call gets a directory of its own. Named by the content's length,
    /// two tests running in parallel that parsed strings of equal length —
    /// `""` twice — shared one directory, and one deleted it while the other
    /// was writing (verbos-del-agent-boss 4.2).
    fn parse(toml: &str) -> Config {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "meltemi-cfg-wait-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), toml).unwrap();
        let config = Config::load(&dir, None);
        std::fs::remove_dir_all(&dir).ok();
        config
    }

    #[test]
    fn defaults_wait_for_the_human_and_bound_implement() {
        let config = parse("");
        assert_eq!(config.interactive_wait(), WaitPolicy::WhileConnected);
        assert_eq!(config.autonomous_wait(), WaitPolicy::Bounded(30));
        assert_eq!(config.no_client_grace(), Duration::from_secs(30));
        assert!(config.permission_diagnostics.is_empty());
    }

    #[test]
    fn bounded_and_mode_values_parse() {
        let config = parse(
            "[permissions]\nwait = 300\nimplement-wait = \"while-connected\"\nno-client-grace = 0\n",
        );
        assert_eq!(config.interactive_wait(), WaitPolicy::Bounded(300));
        assert_eq!(config.autonomous_wait(), WaitPolicy::WhileConnected);
        assert_eq!(config.no_client_grace(), Duration::ZERO);
        assert!(config.permission_diagnostics.is_empty());
    }

    #[test]
    fn reading_the_project_can_be_made_to_ask_and_not_to_stop_asking() {
        assert!(!parse("").project_reads_ask);
        assert!(parse("[permissions]\nproject-reads = \"ask\"\n").project_reads_ask);
        let odd = parse("[permissions]\nproject-reads = \"never\"\n");
        assert!(!odd.project_reads_ask);
        assert_eq!(odd.permission_diagnostics.len(), 1);
        // The user asks, the project says not to: it still asks.
        let mut both = parse("[permissions]\nproject-reads = \"ask\"\n");
        both.apply(toml::from_str("[permissions]\nproject-reads = \"allow\"\n").expect("parses"));
        assert!(both.project_reads_ask);
    }

    /// The configuration as the daemon loads it for a project: the user's file
    /// and the project's, each as it is on disk.
    fn loaded(user: &str, project: &str) -> Config {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "meltemi-cfg-both-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let (home, root) = (dir.join("home"), dir.join("project"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(root.join(".meltemi")).unwrap();
        std::fs::write(home.join("config.toml"), user).unwrap();
        std::fs::write(root.join(".meltemi").join("config.toml"), project).unwrap();
        let config = Config::load(&home, Some(&root));
        std::fs::remove_dir_all(&dir).ok();
        config
    }

    #[test]
    fn the_agents_internal_tools_can_be_made_to_ask_and_not_to_stop_asking() {
        // Scenario: Pedir que las internas pregunten devuelve la pregunta
        const ASK: &str = "[permissions]\ninternal-tools = \"ask\"\n";
        const ALLOW: &str = "[permissions]\ninternal-tools = \"allow\"\n";
        // Nobody asks: it does not.
        for (user, project) in [("", ""), (ALLOW, ""), ("", ALLOW), (ALLOW, ALLOW)] {
            let config = loaded(user, project);
            assert!(!config.internal_tools_ask, "{user:?} {project:?}");
            assert!(config.permission_diagnostics.is_empty());
        }
        // The user's file asks, whatever the project's says: a project's
        // configuration arrives with the repository, and it does not undo what
        // the user decided for their machine.
        for project in ["", ALLOW] {
            assert!(loaded(ASK, project).internal_tools_ask, "{project:?}");
        }
        // The project's file asks, for everybody who opens it.
        for user in ["", ALLOW] {
            assert!(loaded(user, ASK).internal_tools_ask, "{user:?}");
        }
        assert!(loaded(ASK, ASK).internal_tools_ask);

        // It is its own switch: the one for reads says nothing of it.
        let reads = parse("[permissions]\nproject-reads = \"ask\"\n");
        assert!(reads.project_reads_ask && !reads.internal_tools_ask);
        assert!(!parse(ASK).project_reads_ask);
    }

    #[test]
    fn the_switch_of_internal_tools_fails_closed() {
        // Scenario: Pedir que las internas pregunten devuelve la pregunta
        // Scenario: Solo allow deja la concesión puesta
        //
        // It is the one switch that takes a grant back, so only the grant's
        // own word leaves the grant on. Everything else asks, in either file.
        let written = |value: &str| format!("[permissions]\ninternal-tools = {value}\n");
        // `ask`, however it is cased: asked, and nothing to say about it.
        for value in ["\"ask\"", "\"Ask\"", "\"ASK\""] {
            for (user, project) in [
                (written(value), String::new()),
                (String::new(), written(value)),
            ] {
                let config = loaded(&user, &project);
                assert!(config.internal_tools_ask, "{value}");
                assert!(config.permission_diagnostics.is_empty(), "{value}");
            }
        }
        // Any other value, a text or not: asked, and said.
        for value in [
            "\"never\"",
            "\"deny\"",
            "\"prompt\"",
            "\"manual\"",
            "\"ask \"",
            "\"\"",
            "\"true\"",
            "\"Allow\"",
            "\"ALLOW\"",
            "\"allow \"",
            "false",
            "true",
            "0",
            "1",
            "[\"allow\"]",
            "{ value = \"allow\" }",
        ] {
            for (user, project) in [
                (written(value), String::new()),
                (String::new(), written(value)),
            ] {
                let config = loaded(&user, &project);
                assert!(config.internal_tools_ask, "{value}");
                assert_eq!(config.permission_diagnostics.len(), 1, "{value}");
                assert!(
                    config.permission_diagnostics[0].contains("internal-tools"),
                    "{value}: {:?}",
                    config.permission_diagnostics
                );
            }
        }
        // A value that is not a text does not take the rest of the file with
        // it: the user's other request to be asked is still read.
        let config = loaded(
            "[permissions]\nproject-reads = \"ask\"\ninternal-tools = false\nwait = 45\n",
            "",
        );
        assert!(config.project_reads_ask && config.internal_tools_ask);
        assert_eq!(config.interactive_wait(), WaitPolicy::Bounded(45));

        // The key with an underscore is the same setting, and asks in silence.
        let alias = loaded("[permissions]\ninternal_tools = \"ask\"\n", "");
        assert!(alias.internal_tools_ask && alias.permission_diagnostics.is_empty());
        assert!(!loaded("[permissions]\ninternal_tools = \"allow\"\n", "").internal_tools_ask);
        // A spelling that is plainly meant for it is read as it, and said.
        for text in [
            "[permissions]\ninternal-tool = \"ask\"\n",
            "[permissions]\ninternalTools = \"ask\"\n",
            "[permission]\ninternal-tools = \"ask\"\n",
            "[permission]\ninternal_tools = \"never\"\n",
        ] {
            for (user, project) in [(text, ""), ("", text)] {
                let config = loaded(user, project);
                assert!(config.internal_tools_ask, "{text}");
                assert_eq!(config.permission_diagnostics.len(), 1, "{text}");
                assert!(
                    config.permission_diagnostics[0].contains("is not a setting"),
                    "{text}: {:?}",
                    config.permission_diagnostics
                );
            }
        }
        // Misnamed and saying `allow`: said, and it does not ask for more than
        // was written.
        let misnamed = loaded("[permission]\ninternal-tools = \"allow\"\n", "");
        assert!(!misnamed.internal_tools_ask);
        assert_eq!(misnamed.permission_diagnostics.len(), 1);

        // No file takes the question back from another, whatever it holds.
        const ASK: &str = "[permissions]\ninternal-tools = \"ask\"\n";
        for other in [written("\"allow\""), written("false"), String::new()] {
            assert!(loaded(ASK, &other).internal_tools_ask, "{other}");
            assert!(loaded(&other, ASK).internal_tools_ask, "{other}");
        }
        // The switch for reads keeps reading an unknown value as before, and
        // takes the same underscore.
        let reads = loaded("[permissions]\nproject_reads = \"ask\"\n", "");
        assert!(reads.project_reads_ask);
        let odd = loaded("[permissions]\nproject-reads = \"never\"\n", "");
        assert!(!odd.project_reads_ask && odd.permission_diagnostics.len() == 1);
    }

    #[test]
    fn invalid_values_keep_defaults_with_a_diagnostic() {
        let config =
            parse("[permissions]\nwait = \"forever\"\nimplement-wait = 0\nno-client-grace = -5\n");
        assert_eq!(config.interactive_wait(), WaitPolicy::WhileConnected);
        assert_eq!(config.autonomous_wait(), WaitPolicy::Bounded(30));
        assert_eq!(config.no_client_grace(), Duration::from_secs(30));
        assert_eq!(
            config.permission_diagnostics.len(),
            3,
            "{:?}",
            config.permission_diagnostics
        );
    }

    #[test]
    fn the_lever_wait_is_bounded_and_positive() {
        // Thirty seconds by default (modelo-por-opcion-anunciada D3); a
        // project may shorten it, but never to nothing: zero would refuse
        // every lever before the agent could answer it.
        assert_eq!(parse("").lever_wait(), Duration::from_secs(30));
        let shortened = parse("[sessions]\nlever-wait = 2\n");
        assert_eq!(shortened.lever_wait(), Duration::from_secs(2));
        assert!(shortened.session_diagnostics.is_empty());
        let zero = parse("[sessions]\nlever-wait = 0\n");
        assert_eq!(zero.lever_wait(), Duration::from_secs(30));
        assert_eq!(
            zero.session_diagnostics.len(),
            1,
            "{:?}",
            zero.session_diagnostics
        );
    }

    /// A user config directory holding `content`, and a project root holding
    /// `project` when given.
    fn identity_dirs(tag: &str, user: &str, project: Option<&str>) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "meltemi-identity-config-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let user_dir = base.join("user");
        let root = base.join("repo");
        std::fs::create_dir_all(&user_dir).expect("user dir");
        std::fs::create_dir_all(root.join(".meltemi")).expect("project dir");
        std::fs::write(user_dir.join("config.toml"), user).expect("user file");
        if let Some(project) = project {
            std::fs::write(root.join(".meltemi").join("config.toml"), project)
                .expect("project file");
        }
        (user_dir, root)
    }

    #[test]
    fn identity_is_off_by_default_and_read_only_from_the_user_scope() {
        // Off is the default, and a file that says nothing about identity leaves
        // it off without complaining.
        let (user, root) = identity_dirs("default", "[agent]\n", None);
        let config = Config::load(&user, Some(&root));
        assert!(config.identity.is_none());
        assert!(config.identity_diagnostics.is_empty());

        // The user's own table is read.
        let (user, root) = identity_dirs(
            "user",
            "[identity]\nmesh = \"tailscale\"\nlogin-server = \"https://headscale.example\"\n",
            None,
        );
        let config = Config::load(&user, Some(&root));
        let identity = config.identity.expect("the user's table is read");
        assert_eq!(identity.mesh, "tailscale");
        assert_eq!(
            identity.login_server.as_deref(),
            Some("https://headscale.example")
        );
        assert!(config.identity_diagnostics.is_empty());
    }

    #[test]
    fn a_projects_identity_table_is_ignored_and_says_why() {
        // The boundary that matters: a versioned file must not decide this. And
        // it is said rather than silently dropped, because somebody wrote it
        // there on purpose and deserves to know why nothing happened.
        let (user, root) = identity_dirs(
            "project",
            "[agent]\n",
            Some(
                "[identity]\nmesh = \"tailscale\"\nlogin-server = \"https://elsewhere.example\"\n",
            ),
        );
        let config = Config::load(&user, Some(&root));
        assert!(
            config.identity.is_none(),
            "a project does not turn identity on"
        );
        let said = config.identity_diagnostics.join(" ");
        assert!(said.contains("is ignored"), "{said}");
        assert!(
            said.contains("would be committed"),
            "the reason travels with it: {said}"
        );
        assert!(said.contains("user config.toml"), "and the remedy: {said}");

        // And it does not override a user table either.
        let (user, root) = identity_dirs(
            "both",
            "[identity]\nmesh = \"tailscale\"\nlogin-server = \"https://mine.example\"\n",
            Some("[identity]\nmesh = \"tailscale\"\nlogin-server = \"https://theirs.example\"\n"),
        );
        let config = Config::load(&user, Some(&root));
        assert_eq!(
            config
                .identity
                .expect("the user's table")
                .login_server
                .as_deref(),
            Some("https://mine.example"),
            "the project's value never wins here, whatever the usual precedence is"
        );
    }

    #[test]
    fn every_bad_identity_value_keeps_the_default_and_names_a_remedy() {
        // The house discipline: a bad value must not stop the daemon, and the
        // diagnostic must say what to do.
        let cases = [
            (
                "unknown-mesh",
                "[identity]\nmesh = \"zerotier\"\n",
                "not one this build can read",
            ),
            (
                "plain-http",
                "[identity]\nmesh = \"tailscale\"\nlogin-server = \"http://headscale.example\"\n",
                "not an https URL",
            ),
            (
                "no-mesh",
                "[identity]\nlogin-server = \"https://headscale.example\"\n",
                "has no `mesh`",
            ),
        ];
        for (tag, content, expected) in cases {
            let (user, root) = identity_dirs(tag, content, None);
            let config = Config::load(&user, Some(&root));
            assert!(
                config.identity.is_none(),
                "{tag}: a refused value leaves identity off"
            );
            let said = config.identity_diagnostics.join(" ");
            assert!(said.contains(expected), "{tag}: {said}");
        }
    }
}

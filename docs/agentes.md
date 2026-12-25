<!-- SPDX-License-Identifier: Apache-2.0 -->
# Agents: what to install, how detection works, how to configure

[Español](es/agentes.md)

Meltemi does not ship agents and never will: it drives the official binaries
you already have, with the authentication each of them manages on its own
(constitution §2, "fair play"). This page tells you, per agent, **what you
install**, **what Meltemi looks for**, and **what to do when the Fleet view
says something is missing**.

Start with `meltemi fleet`. A `ready` result means the required executable layers were found;
it does not sign the agent in or prove that its selected model is available.

## The two layers of a level-2 agent

Meltemi pilots agents over the Agent Client Protocol (ACP). Some CLIs speak ACP
themselves (**level 1**); others are driven through an ACP **adapter**
(**level 2**). That means a level-2 entry has two layers, and both must be
present:

| Layer | What it is | Who authenticates |
|---|---|---|
| `cli` | The provider's own official CLI, as you install it | The CLI, with your own account |
| `adapter` | The ACP bridge Meltemi actually launches | Nothing — it delegates to the CLI |

So "the provider CLI is installed but the Fleet says not detected" is not a
bug: the pilot point is the adapter. The Fleet view names which layer is
missing and what to do about it; **Meltemi never runs an installer for you**
(constitution §3: no silent external effects).

### The adapter layer travels with Meltemi

For the level-2 entries of the catalog, the adapter is **Meltemi's own** and
ships in Meltemi's installers, beside the daemon. There is nothing to install
for it and no third-party package involved: install Meltemi, install the
provider's official CLI, and the entry is `ready`.

Those adapters pilot the provider's official binary as a subprocess and nothing
else. They link no HTTP client and no TLS stack, they listen on no port, and
they never read, store or forward your credentials — the official CLI
authenticates itself, exactly as it does when you run it by hand (constitution
§2).

If the Fleet reports such a layer missing, your Meltemi installation is
incomplete: **reinstall or repair Meltemi**. You will not be given a package
manager command for it, because there is no package to install — and Meltemi
will not invent one.

Detection reports where it found each layer, so a binary you never installed
says where it came from. In the surfaces you will see `bundled with Meltemi`
next to a pilot binary found beside the daemon.

Composed states you will see:

| State | Meaning |
|---|---|
| `ready` | The pilot point is present (and the official CLI too, when the entry declares one) |
| `adapter_missing` | Your official CLI is installed; the ACP adapter is not. For a bundled adapter, reinstall or repair Meltemi |
| `cli_missing` | The adapter is installed; the official CLI is not |
| `not_detected` | Neither layer was found |
| `not_launchable` | Something is installed, but only as a script shim that cannot be launched (see Windows below) |

## Integration levels

| Level | Mechanism | What you get |
|---|---|---|
| 1 | Native ACP over stdio | Sessions, events and permission requests that the agent exposes through ACP |
| 2 | ACP adapter | Agent features exposed through an adapter; see each entry's restrictions |
| 3 | Structured headless mode | Catalogued, but not launched by this release (`level_not_pilotable`) |
| 4 | Artifacts only | Context projection: the agent reads your specs from the repository |

A level describes the configured integration. It does not guarantee that every tool an agent
uses asks Meltemi for permission. Read the entry's restrictions and inspect the effective session.

## The catalog

### gemini-cli — Gemini CLI

- Level 1 (native ACP). MCP passthrough: yes.
- Meltemi looks for: `gemini`
- Install: see the provider's own documentation.

### copilot-cli — GitHub Copilot CLI

- Level 1 (native ACP).
- Meltemi looks for: `copilot`

### cursor-cli — Cursor CLI

- Level 1 (native ACP).
- Meltemi looks for: `agent`

### kiro-cli — Kiro CLI

- Level 1 (native ACP).
- Meltemi looks for: `kiro-cli`

### kilo-code — Kilo Code

- Level 1 (native ACP).
- Meltemi looks for: `kilo`

### opencode — OpenCode

- Level 1 (native ACP), launched as `opencode acp`.
- Meltemi looks for: `opencode`
- **Launched so that it asks.** On its own, OpenCode edits files, runs commands
  and goes to the network without asking, and what it does not ask never
  reaches the permission proxy. Meltemi launches it with
  `OPENCODE_CONFIG_CONTENT` set to an inline configuration that puts `edit`,
  `bash`, `webfetch`, `websearch`, `task` and `external_directory` on `ask`,
  so each of those comes to you as a permission request. Reading, searching and
  listing inside the project still do not ask: they change nothing and leave no
  machine.
- If you already set `OPENCODE_CONFIG_CONTENT` yourself, in your environment or
  in a profile's `env`, yours wins and Meltemi adds nothing to it. To keep
  OpenCode governed, add this to your own value:

  ```json
  {"permission":{"edit":"ask","bash":"ask","webfetch":"ask","websearch":"ask","task":"ask","external_directory":"ask"}}
  ```

  A literal `agent.command` gets none of this either: what you wrote is
  launched as you wrote it.
- Your own model — on your machine, behind one endpoint for many providers, or
  through an aggregator — goes through OpenCode's own configuration: the
  verified recipes and their profiles are in [the local-models guide](local-models.md).

### claude-code — Claude Code

- Level 2 (Meltemi's own ACP adapter). MCP passthrough: yes.
- Layers: official CLI `claude`, adapter `meltemi-claude-acp`
- Install the CLI: `npm i -g @anthropic-ai/claude-code`
- The adapter: nothing to install — `meltemi-claude-acp` travels in Meltemi's
  installers, beside the daemon. If it is missing, reinstall or repair your
  Meltemi installation.
- **Legal status: grey.** Meltemi's adapter pilots the official CLI with the
  session you already signed into — the safe path, never the provider's agent
  SDK. It stays grey because the provider has published no position on
  third-party orchestration of that CLI; if one appears, the note will cite it.
  Meltemi shows this note in the Fleet view instead of hiding it.
- Permission rules: each request carries the tool's input and the file it
  names, so a rule by command or by path decides it without asking you. A rule
  that allows a command does not allow another command chained, piped or
  redirected after it; that one still asks.
- Claude Code protects some paths of its own, such as `.claude/`, and asks a
  second time about a call you already allowed. The adapter answers that second
  question with your decision when the call, the tool and its arguments are the
  same; if anything differs, you are asked.
- Internal tools: `ToolSearch` and `EnterPlanMode`, measured with Claude Code 2.1.336. They only
  organise the CLI's own work, so outside `manual` they go through without asking and the
  conversation says so. The adapter declares one internal only by its exact name and only with the
  arguments it was measured with: `ToolSearch` with a `query` of tool names or plain words and, at
  most, `max_results`; `EnterPlanMode` with none. Everything else asks as before: a tool of an MCP
  server, whatever it is called; `ExitPlanMode`, which presents a plan to approve; `Agent`, `Skill`
  and `AskUserQuestion`; and any tool a later version of the CLI adds. The adapter still relays
  every call to the permission proxy and answers none on its own. See
  [how much a session decides on its own](sesion-libre.md#how-much-a-session-decides-on-its-own).
- Per-session levers by launch flag: `model`, `effort`. Choose either or both when starting Claude Code.

### codex-cli — Codex CLI

- Level 2 (Meltemi's own ACP adapter).
- Layers: official CLI `codex`, adapter `meltemi-codex-acp`
- Install the CLI: `npm i -g @openai/codex`
- The adapter: nothing to install — `meltemi-codex-acp` travels in Meltemi's
  installers, beside the daemon. If it is missing, reinstall or repair your
  Meltemi installation.
- Legal status: tolerated — the adapter drives the CLI's own documented
  app-server mode, published by the provider for third-party clients, and the
  CLI authenticates itself.
- Minimum CLI version: **0.156.1**, the version the adapter was verified
  against. An older CLI is refused with the remedy to update it to 0.156.1 or
  newer (`npm i -g @openai/codex`). A newer one below 1.0.0 opens, and the
  session says before its first turn that it runs on a version newer than the
  verified one; the Fleet shows the version the verified level was measured
  against. From 1.0.0 on, the session is refused until Meltemi is updated.
- The gate Meltemi asks for: on every thread, approval policy `untrusted`, a
  `read-only` sandbox without network, and every approval sent to Meltemi's
  permission proxy. If Codex answers with anything else — because its own
  `config.toml`, a profile or a managed requirements file overrides it — the
  session is refused and the remedy names those settings. A Codex whose remote
  control is on is refused too: another client could answer its approvals.
- What that gate does not cover, and the session says so as it opens: commands
  Codex trusts as read-only, which run inside its read-only sandbox; the
  provider's own web search; and calls to MCP servers from Codex's own
  configuration that Codex does not submit for approval. Each of those servers
  is named in the session when Codex starts it.
- Permission rules: an approval carries the command, or the files of a change,
  as the session showed them, so a rule by command or by path decides it. A
  change of several files is decided for all of them or for none. A network
  access or input to a running terminal does not carry the command: those ask
  you.
- The name Meltemi uses: the adapter introduces itself to the CLI as
  `meltemi-codex-acp`, and the CLI reports that name to the provider's backend
  as the `originator` of its requests. Meltemi never presents itself as one of
  the provider's own clients. The CLI labels the threads it opens with a
  `source` of its own choosing; Meltemi does not set it.
- Per-session levers by launch flag: `model`, `effort` (see
  [model and effort per session](#model-and-effort-per-session)).

### aider — Aider

- Level 3 (structured headless), not launched by this release (`level_not_pilotable`).
- Meltemi looks for: `aider`

### antigravity — Antigravity

- Level 4 (artifacts only): Meltemi projects your context into `AGENTS.md` and
  the agent reads it. Nothing is piloted.
- Meltemi looks for: `agy`

## Verification limits

The catalog describes the integration Meltemi launches. It is not a live test of the provider's
current service, account or model. Run the official CLI in the same project when authentication,
quota or model selection fails, then reopen the Fleet and try a small session.

Meltemi's tests cover its own adapters and protocol behavior. The recorded real-agent runs are
historical evidence rather than a guarantee about a newer CLI. OpenCode's permission overlay has
not yet been checked in a live manual run; verify its effective permission behavior before
trusting it with changes. An agent that does not submit a permission request cannot be stopped
by Meltemi's approval proxy at that point.

The mode that [stops asking](sesion-libre.md#working-with-no-questions) answers the requests an
agent sends. It does not turn off the agent's own safeguards, and it sees nothing an agent does
without asking. Codex keeps its own sandbox: a command the sandbox refuses can come back as a
request to run outside it, and the mode grants that request like any other. How the two combine has
not been measured with a real session yet.

## Working with several agents on desktop

Open a conversation, open **Session** in [its panel](sesion-libre.md#the-sessions-panel) and
select **Add agent**. Each agent works in the same project folder with its own instructions,
history and permissions. Coordinate edits to the same files. The **Tasks** tab lists the agents of
the work, paused ones included, and opens each conversation. Each participant is one
conversation, however many times it was resumed: the desktop saves their IDs together in its UI
state, and a group saved with the ID of an older stretch opens its conversation. **Pause** closes
the selected agent's process; the conversation stays and resumes when you write.

**Change configuration** opens another conversation with editable launch settings. Write the context
you want the new agent to receive. Claude Code uses launch flags for model and effort
(verified with 2.1.336). With Codex, choose from the models and effort levels returned by
the CLI between turns. A change applies to the next turn and can affect cache use and cost.
A model outside the returned list can stay active without offering an effort selector.

## How a paused conversation continues

What writing into a paused conversation does depends on what its agent can do, and Meltemi says it
before you send (see [free sessions](sesion-libre.md)):

| The agent | Writing into a pause |
|---|---|
| Announces session load, and a stretch of the conversation opened a session of it | Resumes: the agent loads its own session and remembers |
| Never got to open a session | Tries again, as the first time |
| Does not announce session load, or refused to load it | Continues with a report: a new session of the same agent, told what was done |

Claude Code announces session load. The Codex adapter does not yet, so a conversation with Codex
continues with a report until it does. A session that a flow of the method opened is continued from
its flow. Meltemi keeps the agent's session ID as soon as the agent answers, so a conversation can
be resumed after a failed turn, a crash or a restart of the daemon. The model and the effort are
asked of the agent again when a stretch opens, and the rules made for the conversation keep
applying while the daemon runs.

## Model and effort per session

A session can ask for a model and an effort: `--model` and `--effort` on
`meltemi session`, the model and effort chips in the desktop composer, or the
`model` and `effort` of a configuration written by hand. Meltemi keeps no catalog of models
(constitution §5): the words are the provider's, and each one reaches the agent
by the way that agent actually has.

1. **A launch flag its entry declares.** The registry's `levers` field lists what
   an entry's adapter reads from the environment Meltemi composes for it:
   Both `meltemi-codex-acp` and `meltemi-claude-acp` take `model` and `effort`. The daemon passes the value through. The Codex adapter checks explicit effort against the selected model when its CLI advertises levels. A lever the entry does not declare is refused before
   anything is created (error 2006), naming the agent and the lever.
2. **The option the agent announces.** An entry that declares no levers — every
   native ACP agent, and any literal `agent.command`, whatever its binary is
   called — takes them through the options the agent announces when the session
   opens: the one option of category `model` for the model, the one of category
   `thought_level` for the effort. Meltemi sets the model first, then the effort
   against what the model left on offer, all **before the first prompt**, and
   sends the prompt only if the agent's last answer holds exactly what was asked
   and its mode did not move.
3. **Otherwise it is refused, and no prompt is sent.** No option of the
   category, or more than one; a value the agent did not announce (a toggle takes
   only `true` or `false`, the agent's own words); an answer that keeps another
   value or moves the mode; no answer within `[sessions] lever-wait` seconds (30
   by default). The session ends as `lever_refused`, the verb answers error 2007
   with the lever, what was asked, the reason and what the agent announced or
   left — twenty values at most, and how many more — and every surface says it
   in words. A prompt carries your repository, so it goes only to the model you
   chose.

Cancelling while a lever is being set ends the session without a prompt. The
history lists what governed, and a refused lever is never listed as the model a
session ran with. `propose`, `explore`, `plan`, `constitution`, `dispatch` and
`implement` apply a configuration's levers the same way, before they create anything.

The category is the key, deliberately: ACP presents it as interface data, but
nothing else tells "the model" apart without guessing by id or by value. An
agent that announces its selector without a category, or under two, is refused
with the options it did announce; set the one you mean by its id in a live
session with `meltemi set-option <session> <option-id> <value>`.

How long the agent may take to answer each lever is `lever-wait`, in seconds,
under `[sessions]` in the project's `.meltemi/config.toml` or your user config;
one second is the least it accepts.

## Where detection looks

For every layer, in order:

1. Each directory of `PATH`, by binary name.
2. The entry's well-known candidate paths (`~/` expands to your home).
3. For a layer that ships with Meltemi, the directory of the running daemon.

The order matters, and it is the one you would want: a copy you installed
yourself always outranks the copy that came in the box. If you build an adapter
from this repository and put it on your `PATH`, that is the one Meltemi runs,
and the Fleet tells you so rather than leaving you to guess between two files
with the same name.

Nothing is ever executed to detect it — detection is pure filesystem probing,
and it re-runs on every `fleet/list`, so installing an agent and refreshing the
view is enough.

### Windows

Installers ship `.exe`; npm and nvm shims are `.cmd` (sometimes `.bat`), and
those are the extensions a launch may target. The same shims often also exist
as `.ps1`, which **cannot** be launched directly by the OS: Meltemi reports a
`.ps1`-only find as evidence of an installation with the state
`not_launchable`, instead of handing the launcher a path that will fail.

If your agent shows `not_launchable`, reinstall it so its executable shim is
present (a global npm install normally drops both).

#### Ending an agent

Meltemi launches agents inside a process scope. Cancelling a session ends the launched agent and
its child processes. On Windows this includes the `.cmd` shim and the process it launches; a
failure to establish the process scope refuses the launch.

Use Meltemi's session cancellation control rather than closing an arbitrary child process. A
lost connection and a cancelled session are different states; inspect the session result and log.

### macOS and Linux

A layer counts as found when the file exists and carries an execute bit.

If an agent you installed shows as not detected:

1. Check that its directory is on `PATH` for the process that started the
   daemon — a shell profile that only exports `PATH` for interactive shells is
   the most common cause. `meltemi status` reports the daemon's endpoint; the
   daemon inherits the environment of whoever launched it.
2. Check the execute bit: `ls -l $(command -v <binary>)`. A file without it is
   reported as not detected, not as broken.
3. If the tool lives outside `PATH` (a version manager, a per-project install),
   point at it explicitly with `agent.command` in the project configuration
   instead of moving files around.
4. A symbolic link is followed, so a link into a version manager's shim
   directory works as well as a real binary.

## Lead Agent

In the desktop composer, open a Git project and select **Lead Agent**. Choose a
Claude Code configuration for the coordinator. In the instruction, name the Claude
Code or Codex configurations to use for specific tasks. The coordinator can send two
workers at a time, each in its own worktree based on the starting commit.
The **Tasks** tab of the session's panel shows questions, approvals waiting for
you, and each worker with its state, its agent, its branch and its result. It
opens each worker's session and lets you stop one worker, or the coordinator and
its workers. The session's header counts what is still running and leads to the
tab. The launcher lists active coordinators across projects. In the TUI
session view, use the left and right arrows to select a worker and Enter to open it.

In user config, `[lead]` accepts `depth = 1` (up to 3), `parallel = 2`
(up to 8 per coordinator), and `attempts = 3` (up to 8 per task). Claude Code
workers can delegate within the configured depth. Give the coordinator a change,
a task from `tasks.md`, and optional `capability/requirement` references
to record in the commit.

For worktree setup, declare `[worktree-setup]` in a committed
`.meltemi/config.toml`. Use `command` for an argument vector and `copy`
for Git-ignored relative paths. Inspect and approve the exact plan under
**Worktree setup**, or get the plan and its fingerprint with
`meltemi lead setup <project>`. Approval is bound to the commit. Setup
records its stages and the exit code if the command fails.

Run `meltemi lead list`, `meltemi lead status <project> <session-id>` or
`meltemi lead stop <project> <session-id>` for the same controls from a terminal.

## Several configurations of one agent

A **configuration** is what a session runs an agent with: the folder its CLI
signed in to. Every installed agent has one that nobody created, the
**default** — the folder its CLI uses when it is told no other. You add another
to run the same agent under another account: the one for work, a personal one.

The Fleet shows them as a tree. Each installed agent is a row, and under it are
its configurations, the default first. The agents that are not installed are
gathered at the end, folded, each with how to install it. `meltemi fleet` and
the Fleet view of the interactive shell draw the same tree in text.

### From Meltemi (recommended)

Where the registry declares an entry's **authentication-context variable**,
adding a configuration is one gesture from any surface:

```
meltemi link claude-code Cuenta del trabajo
```

— or **Fleet → Add configuration** on the agent's row, or the `link` verb in
the interactive shell. The name is yours: capitals, spaces and accents are
welcome. From it Meltemi derives an **identifier** — lowercase letters, digits
and hyphens, here `cuenta-del-trabajo` — which names the folder and is what a
session and a script use. Every surface shows it before anything exists: the
desktop under the name field, the shell in its capture field, and the CLI with
`--dry-run`. `--id` lets a script fix the identifier itself.

Adding one writes a launch profile whose env pins that variable to a fresh,
empty directory under Meltemi's data dir, and answers with the **command to
sign in**, to run once — the provider's official binary authenticates itself
there; Meltemi never runs the login, never reads the directory, and never
deletes it (removing a configuration leaves it behind, named).

Renaming changes the name and nothing else:

```
meltemi rename cuenta-del-trabajo Cliente A
```

The identifier stays `cuenta-del-trabajo`, and so does the folder the CLI
signed in to. Sessions record the identifier, so the ones that already ran show
the new name.

The variables are registry data, verified against the real CLIs:

| Entry | Variable | Command to sign in | Verified |
|---|---|---|---|
| `claude-code` | `CLAUDE_CONFIG_DIR` | `claude auth login --claudeai` | 2026-08-08: an empty context answers logged-out while the default stays logged in |
| `codex-cli` | `CODEX_HOME` | `codex login` | 2026-08-08, same probe |

The configurations created from Meltemi live in `subscriptions.toml` beside
your `config.toml`, machine-managed and loaded first — so one you write by hand
under the same identifier **wins**, and neither `rename` nor `unlink` touches a
hand-written one: the Fleet says it is written by hand and names its file. Two
configurations of one agent cannot share a name, whatever the case. Two that
resolve the same context are diagnosed out loud: that is one account under two
names.

### By hand

Where the registry declares no variable for an agent, **Add configuration**
asks for the directory environment variable its provider documents. Meltemi
creates a context directory and shows the shell command to select it. Sign in
from that terminal with the provider's CLI. This needs a provider that supports
a separate authentication directory, and it is asked for in the desktop only:
from a terminal, write the configuration yourself.

A configuration can also be written in a file, as a launch profile. It lets you
run several accounts of the same provider — two Claude accounts, work and
personal — by redirecting the **authentication context** of the official
binary. Meltemi never reads, stores or forwards credentials; the binary
authenticates itself with whatever context it is given.

In `.meltemi/config.toml`:

```toml
[[fleet.profile]]
name = "claude-personal"
label = "Personal"
agent = "claude-code"
env = { CLAUDE_CONFIG_DIR = "${CLAUDE_PERSONAL_DIR}" }

[[fleet.profile]]
name = "claude-work"
label = "Cuenta del trabajo"
agent = "claude-code"
env = { CLAUDE_CONFIG_DIR = "${CLAUDE_WORK_DIR}" }
```

`name` is the identifier and `label`, which is optional, the name shown; without
it a configuration is shown by its identifier. Set `CLAUDE_PERSONAL_DIR` and
`CLAUDE_WORK_DIR` to the full paths of the separate agent configuration
directories before starting the daemon. Values accept **whole-value** `${VAR}`
references, resolved from the daemon's environment at launch time. A reference
embedded in a longer path is not expanded. A value that looks like a plaintext
secret is refused.

These appear in the Fleet under the agent they launch, marked as written by
hand, and you choose one per session — so one project can run
`claude-personal` and `claude-work` at the same time, in separate worktrees.

## Declaring an agent Meltemi does not know

```toml
[[fleet.custom]]
id = "my-agent"
name = "My Agent"
command = ["/usr/local/bin/my-agent", "acp"]
```

A custom entry is declared to speak ACP — that is what the daemon pilots.

## Using a third-party ACP adapter instead

The catalog ships Meltemi's own adapters and no longer points at anyone else's.
That is a change of recommendation, not a prohibition: third-party ACP adapters
exist, they are open source, and Meltemi pilots one exactly like any other
entry the moment you declare it. Nothing in the daemon treats it differently
for not being ours.

Install the adapter however its publisher documents, then declare it and select
it:

```toml
[[fleet.custom]]
id = "vendor-acp-community"
name = "Vendor ACP (third-party adapter)"
command = ["vendor-acp", "--acp"]

[agent]
id = "vendor-acp-community"
```

A one-off is shorter: `agent.command = ["vendor-acp", "--acp"]` in the project
configuration pins the literal command and skips the catalog entirely.

What you should weigh before doing it, said plainly rather than sold either
way:

- **The status and the note are the entry's, not the adapter's.** The legal
  status Meltemi shows for `claude-code` and `codex-cli` describes *the path
  Meltemi ships*. A third-party adapter is a different path with its own terms,
  and Meltemi has no note to show you about it — read the adapter's own
  license and the provider's terms yourself.
- **Some adapters drive a provider's agent SDK rather than its official
  binary.** Where a provider's terms restrict which clients may use a consumer
  subscription, that distinction is the whole question. Meltemi's own adapters
  pilot the official binary with the session you already signed into, which is
  why the catalog takes that route.
- **The layer stops travelling with Meltemi.** Its versions, its updates and
  its supply chain become yours to follow.

Meltemi does not claim any provider blesses its own route either: the Fleet
shows each entry's status and note as the registry declares them, and if a
provider ever publishes a position, the note will be updated **with its
source** rather than with an assumption.

## When something still does not work

- The Fleet view refreshes detection on every query: install, then reopen it.
- The exact command Meltemi shows is data from the registry; run it yourself.
- An id whose pilot layer is missing is refused at launch with a diagnosis
  naming the layer, never degraded silently to another provider.
- Authentication problems belong to the agent's own binary: Meltemi shows its
  error verbatim rather than interpreting it.

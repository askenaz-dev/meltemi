<!-- SPDX-License-Identifier: Apache-2.0 -->
# Questions and troubleshooting

[Español](es/faq.md)

What people ask first, and what took the longest to find out. Each answer
links the guide that has the detail. Something not here? Open an issue with
the question template.

## Where do I start when something is wrong?

With the diagnosis:

```
meltemi doctor
```

It says what is installed, what answers and what is missing — the client and
the daemon and whether their versions match, the endpoint, your folders and
configuration, every agent that is ready or half installed with what to do,
`git` and `ssh`, and the last errors of the daemon's log — each with what to do
about it. It never starts a daemon and never runs an agent, and it exits `14`
when something fails. The desktop app has the same report in **Settings →
About → Diagnosis**, and the terminal UI under the palette's `doctor`. Nothing is sent
anywhere: paste it into an issue only if you choose to, after reading it.

If the client and the daemon report different versions, an old daemon is still
running: `meltemi stop`, and the next command starts the installed one.

## The fleet says my agent is not launchable

On Windows, an agent installed through npm leaves small launcher scripts next
to each other: a `.cmd` the system can run and a `.ps1` it cannot run directly.
When only the `.ps1` is there, the fleet says `not_launchable` instead of
handing the launcher a path that will fail. Reinstall the agent globally so
its `.cmd` shim exists. See the [agents guide](agentes.md#windows).

## The fleet says a layer is missing

Some agents are two layers: the official CLI and an adapter that speaks the
Agent Client Protocol. The row names the missing layer and the exact command
that installs it. Meltemi's own adapters travel in its installers, beside the
daemon; if one of them is missing, repair the Meltemi installation. See the
[agents guide](agentes.md).

## The command line denies every permission

A command run without a terminal — from a script, a pipe or CI — has nobody to
ask, so every request is denied with the agent's own rejection, and stderr
says so. In a terminal you are asked. To grant without a human, write a rule
in your global `permissions.toml`, or in `.meltemi/permissions.toml` of the
project and accept it on this machine with `meltemi projects accept`: an
`allow` a repository brings grants nothing until you do. Pressing `r` at a
question writes the project's rule for you, already accepted. See
[free sessions](sesion-libre.md#rules-a-repository-brings).

## I keep being asked for the same command

Press `s` when it is asked to allow it until the session ends, or `r` to write
the rule in the project. On the desktop and on the phone they are **Allow in
this session** and **Always…**. Meltemi stops asking at once. A rule that allows
a command does not allow another command chained, piped, redirected or substituted after it
(`;`, `&&`, `|`, `>`, `$(…)`), so those still ask. A deny rule reaches them all.

## An autonomous session still asks

Autonomy covers the project's files. A command, the network and an MCP tool ask
until a rule of yours allows them, and so does everything outside the project and
every file that governs the agent, such as `.git/` or `.claude/`. The
[table](sesion-libre.md#how-much-a-session-decides-on-its-own) says what each
mode lets through. To stop being asked for one task, there is a mode for it,
[no questions](sesion-libre.md#working-with-no-questions): you turn it on by
hand, for a turn or for the session, and it tells you what it granted when it
ends.

## The agent edited files without asking me

Meltemi decides only what an agent asks through its permission channel. Tools
that the agent runs without submitting a request do not pass through that
decision. The [agents guide](agentes.md) explains each integration's limits.
Inspect the session log and the agent's own configuration before continuing.

## Is the terminal governed?

No, and on purpose. The **Terminal** of the session's panel is your own shell, running in the
desktop app as you. What you type there does not go through Meltemi's permissions and is not kept
in the session's log, and the agent and the daemon cannot read it or write to it. What the agent
runs still goes through the permission proxy. [Free sessions](sesion-libre.md#your-terminal) has
the detail.

## The session ended without saying anything

A turn in which the agent neither wrote nor used a tool is reported as an
empty turn, and the command line exits with code `15`, instead of passing for
a success. It usually means the agent's own CLI could not work: signed out,
out of quota, or a model it does not offer. Run the agent's own CLI once, by
hand, in the same project. The exit codes are listed in the
[CLI reference](referencia-cli.md#exit-codes).

## A notice left before I could read it

It is still there. Every notice leaves the corner by itself, and the status bar keeps the last
fifty in **Notices**, which `b` also opens. A failure or a permission that timed out stays
counted as unseen until you look. To give yourself more time, choose fifteen or twenty seconds,
or **Until I close them**, in **Settings › Notices**. Resting the pointer on a notice stops its
clock while you read. [Free sessions](sesion-libre.md#notices) has the detail.

## How do I use Meltemi from another machine?

The daemon never opens a network port. Remote use rides your own SSH: a tunnel
to the daemon's local socket, or `meltemi bridge` run over `ssh`, which also
reaches a Windows daemon, whose named pipe no SSH forward can reach. The
[remote access guide](en/acceso-remoto.md) has both, and the commands to approve
and follow a session from a phone.

## The installer warns that it is not signed

The MSI and the DMG carry no platform signature yet. Check the download first —
`sha256sum --check --ignore-missing SHA256SUMS` and
`gh attestation verify <file> --repo askenaz-dev/meltemi` (see
[releases and verification](release.md)) — and then:

- **Windows**: SmartScreen says it protected your PC. Choose *More info*, then
  *Run anyway*.
- **macOS**: Gatekeeper refuses to open it. Control-click the app and choose
  *Open*, or open it from *System Settings → Privacy & Security → Open Anyway*.

The Debian package and the core archives are not affected.

## Where are my data and my logs?

In the per-user folders of your operating system: session logs (append-only
JSONL), the daemon's own logs and the index of projects in the data folder;
settings and permission rules in the configuration folder. The paths of each
platform are in the [platform notes](plataformas.md#data-paths). Meltemi keeps these records
locally and sends no telemetry; the agents you launch use their own provider connections.

## What does Meltemi send over the network?

Nothing of its own. The daemon opens no port and makes no request; agents use
the network their own CLIs use. Their built-in tools and their own MCP servers
may have permission paths outside Meltemi's proxy; see [agents](agentes.md).

<!-- SPDX-License-Identifier: Apache-2.0 -->
# Free sessions and permissions

[Español](es/sesion-libre.md)

Start a free session when you want an agent to work on your project without creating a change or
specification first. Choose the project and agent, send an instruction, and follow the work. The
session uses the same permission policy and append-only log as the other agent flows.

## Start from the desktop or terminal

The desktop home view is a composer. Select the project and agent or launch profile, keep the
workflow on **Free**, write the instruction and send. The conversation shows the session, agent
updates and permission requests. Another instruction goes to the same session while it remains
available; sending an instruction does not cancel the running turn.

```bash
meltemi session "tidy up the error handling in the parser"
meltemi session "same, but on another checkout" /path/to/project
meltemi session "..." --agent codex-cli
```

The CLI waits for that turn and exits with its outcome. It prints the session id, restore point
or reason one was unavailable, and any denied-permission warning. Desktop sessions can wait for
further turns; the one-shot CLI command does not keep that conversation open after its turn.

In the TUI use the `session` command from the palette. `direct` sends another instruction from
the selected session's detail. You can also use:

```bash
meltemi direct <session> "add a test for the error case"
meltemi watch <session>
meltemi log <session>
```

A direction can be queued behind a running turn, or continue a paused conversation as described
in [a conversation that goes on](#a-conversation-that-goes-on). `watch` follows the log; Ctrl+C stops
following without cancelling the session. Use `meltemi cancel <session>` to cancel it.

## Where the agent works

A free session runs on your **project root**, including your working changes. It does not
create an isolated worktree. Use [the SDD task workflow](metodo-sdd.md) when you want tasks run
in managed worktrees. Review the agent's changes before committing or discarding work.

The session is listed with your other sessions. The log records prompts, reported tool calls,
permission decisions and turn results. The selected agent's own permission behavior still
matters: Meltemi can decide only the requests that reach its proxy. Read [agents](agentes.md).

## The restore point

Before the first turn, a Git repository with history receives one snapshot. Meltemi prints its
reference, under `refs/meltemi/checkpoints/free/`, and lists it with `meltemi checkpoints` under
the `free` group. Taking the snapshot does not move your branch or change your Git index.

A free-session checkpoint is **not offered as a whole-tree revert**. The ordinary checkpoint
revert is restricted to worktrees Meltemi manages, so it refuses your project root. To recover a
particular file, inspect the snapshot and use Git's own path-based restore deliberately:

```
git restore --source refs/meltemi/checkpoints/free/<session>-<agent> -- <path>
```

This replaces the selected path. Preserve any later changes you want before using it.

The session can still start when no snapshot is available:

| Cause | What you see | Next step |
|---|---|---|
| The folder is not a Git repository | `no restore point: this root is not a git repository` | Initialize Git if you want version history |
| The repository has no commits | `no restore point: this repository has no history yet` | Make a first commit when ready |

## The session's panel

A session opens as its conversation, with the composer under it. Beside it, on demand, the desktop
shows a panel with tabs. Open it with the **+** at the end of the session's header, with a chord,
or from the **View** menu or the palette. It never opens by itself, and each conversation remembers
the tabs it had.

| Tab | What it shows | Chord |
|---|---|---|
| **Changes** | The files that changed in the session's folder since its restore point | `Ctrl+Shift+D` |
| **Files** | The project's tree, a search and a reader that only reads | `Ctrl+Shift+F` |
| **Terminal** | Your own shell, in the session's folder | `` Ctrl+` `` |
| **Log** | Every event of the session as it was recorded, counted | `Ctrl+Shift+L` |
| **Tasks** | What runs besides the turn: a coordinator's workers, the other agents of the work and the messages that wait | |
| **Session** | **Add agent**, **Change profile**, the Forge profile and the session's details | |

`Ctrl+Alt+B` shows and hides the panel. On macOS use `Cmd` in place of `Ctrl`. A chord opens its
tab and takes the focus there. Press it again to go back to the composer. The tab stays open, and
you close it with its **x**.

**Changes** compares the folder with the snapshot Meltemi took before the first turn. It says
since when, and it includes what you changed in the folder since then: the two cannot be told
apart. Each file has a sign and a word (`A` added, `M` modified, `D` deleted, `R` renamed) and its
lines added and removed. Choose a file to read its diff. From there you can open it in your
editor, take its path to the composer with **Mention**, or copy it. Nothing is staged or
committed. The list refreshes when the agent finishes editing a file and when you select
**Refresh**. A command the agent runs in a shell does not refresh it.

Without a restore point there is no diff. The tab then lists the files the agent wrote to, as the
log names them, and says why, for example that the folder is not a Git repository or that the
repository has no commit yet. A diff that is too large shows only its beginning and says so. A
binary file, and a file whose name says it usually holds secrets, show no content.

In **Files**, a path in a tool's row of the conversation opens there when the file is inside the
project. To edit, select **Open in the Editor** or **Open with…**.

The header of the session counts what **Tasks** lists and leads to it. A message you send while a
turn runs waits there until the turn ends. It cannot be taken back from the queue yet.

### Your terminal

**Terminal** opens your own shell in the session's folder: `pwsh` if it is installed and otherwise
Windows PowerShell, or the shell `SHELL` names on macOS and Linux. To use another one, write its
full path in **Settings › Tools › Terminal shell**. A project can never choose it for you.
`` Ctrl+` `` opens the terminal and, pressed again, takes you back to the composer. The **Terminal** entry
of the **+** opens another one, up to four per window.

The terminal is yours, not the agent's. What you type does not go through Meltemi's permissions
and is not kept in the session's log, and neither the agent nor the daemon can read it or write to
it. Nothing it shows is saved to disk. To bring something into the conversation, select it and
choose **Send to the composer**: it lands there as a quote, and nothing is sent until you send it.

Inside the terminal every key is the shell's, Esc and the digits included, except `` Ctrl+` `` and
`Ctrl+Alt+B`. Copy with `Ctrl+Shift+C` and paste with `Ctrl+Shift+V`, or `Cmd+C` and `Cmd+V` on
macOS. A paste with a line break is shown before it is written, because the shell would run it at
once. A program in the terminal cannot write to your clipboard. A link opens in your browser with
`Ctrl`+click, or `Cmd`+click on macOS.

Hiding the panel leaves the shell running. The tab's **x** ends the shell and whatever it started,
and asks first when something is running. Closing Meltemi with terminals open asks too. On Windows
the terminal reads for a screen reader when one is running; on macOS and Linux turn that on in
**Settings › Tools**. The phone has no terminal.

Drag the panel's left edge to change its width, or focus it and use the arrow keys, Home and End.
The conversation always keeps its minimum width. In a narrow window the panel opens over the
conversation, with the composer still in view. **Back to the conversation** or Esc closes it.

In the terminal, `meltemi changes <session>` prints the same list and `--diff` the same diffs. In
the terminal UI press `c` in a session. On the Android companion, the **+** of an open session
offers Changes, Log and Tasks, each as a full screen with its way back. From the phone you can stop
a worker after confirming, and nothing else in those screens changes anything.

## Choose the agent, model and effort

Use `--agent <id|profile>` or the agent chip in the desktop composer. Without a selection,
Meltemi uses the project's configured agent; if none is configured, it reports available
candidates and asks the surface to offer a choice.

```bash
meltemi session "..." --agent opencode --model anthropic/claude-haiku-4-5
meltemi session "..." --agent codex-cli --model <model> --effort high
```

Model and effort names belong to the provider. Meltemi passes them through the agent's declared
launch control or the session option it announces. Unsupported values are refused before the
first prompt rather than silently replaced. See [agent controls](agentes.md#model-and-effort-per-session).

## How much a session decides on its own

The autonomy of a session is separate from choosing Free, Propose or Explore. Choose it when you
start (`--mode manual|semi|autonomous|full` in the CLI) and change it while the session is live: in
the desktop composer, in the Android session view, with `m` in the interactive shell, or with
`meltemi autonomy <session> manual|semi|autonomous|full|rules`.

| What the agent asks | Asks everything (`manual`) | Your rules (no mode) | Edits on its own (`semi`) | Autonomous (`autonomous`) | No questions (`full`) |
|---|---|---|---|---|---|
| Read or search in the project | asks | goes through | goes through | goes through | goes through |
| A tool of the agent that only organises its own work | asks | goes through | goes through | goes through | goes through |
| Edit in the project | asks | asks | goes through | goes through | goes through |
| Delete or move in the project, with a restore point | asks | asks | asks | goes through | goes through |
| A command, the network or an MCP tool **with** a rule of yours | asks | goes through | goes through | goes through | goes through |
| The same **without** a rule | asks | asks | asks | asks | goes through |
| Anything outside the project, without a rule | asks | asks | asks | asks | goes through |
| Files that govern the agent, without a rule that names them | asks | asks | asks | asks | goes through |
| Meltemi's own rules, configuration and session records | asks | asks | asks | asks | asks |
| A question the agent puts to you | waits | waits | waits | waits | waits |
| Something you denied in writing | denied | denied | denied | denied | denied |

- A written `deny` wins in every mode.
- Inside the project means where the path really leads, after `..` and links. A path that cannot be
  resolved is not inside, and one on another machine is not even opened to find out.
- **Files that govern the agent** are the ones that run later or change what it may do: `.git`,
  `.claude`, `.codex`, `.cursor`, `.gemini`, `.vscode`, `.idea`, `.husky`, `.cargo`,
  `.devcontainer`, `.mcp.json`, `.npmrc`, `.envrc` and similar, and Meltemi's own constitution and
  harness. No rule and no mode grants a change to Meltemi's `permissions.toml` and `config.toml`,
  to the folder of your user configuration, which holds what you accepted of each project's rules,
  or to the folder where the daemon keeps the logs of your sessions.
- Reading asks for files that usually hold secrets, such as `.env`, `.npmrc`, `*.pem` or SSH keys,
  when the agent names them, also with a pattern. A search over the tree can still pass through them. To be asked about
  every read, put `project-reads = "ask"` under `[permissions]` in your configuration or the
  project's; either one is enough.
- **A tool that only organises the agent's own work** is one of the agent's internal tools: looking
  up which tools it has, or entering the mode in which it plans and does not edit. It runs no
  command and names no file, so it goes through, and the conversation says "not asked: an internal
  tool of Claude Code". Which tools these are is a short closed list in Meltemi's own adapter,
  [one per agent](agentes.md#claude-code--claude-code). A tool that is not on it asks like any
  other, and so does one that is on it with arguments nobody measured, or with a word that names
  something in your project's folder. It holds only when the adapter that travels with Meltemi
  pilots the agent: no other agent's word about its own tools is taken. `manual` still asks, and
  the question says that it is an internal tool. To be asked about these in every mode, put
  `internal-tools = "ask"` under `[permissions]` in your configuration or the project's; either one
  is enough, and only `"allow"` leaves them unasked. `meltemi rules <session>` says, as its last
  line, what a session does with them and why.
- A command can write anywhere, and Meltemi does not interpret the shell. That is why a command
  asks, needs a rule of its own, or runs under `full`.

### Working with no questions

`full` is for a task you want done without being interrupted. For the stretch you choose, Meltemi
answers the agent's requests in your place: commands, the network, files outside the project and
the files that govern the agent all go through. Nothing is skipped: every call still reaches the
permission proxy and is written to the session's log as granted by the mode.

- **It is turned on by hand, behind a warning.** In the desktop and on Android it is the last entry
  of the autonomy list, and choosing it only opens the warning. Enter never turns it on. On the
  phone the yes takes a second press. In the CLI, `meltemi autonomy <session> full` prints the
  warning and asks; only `y` is a yes. Where there is no terminal to ask in, it takes `--yes`, and
  without it the command changes nothing and exits `17`.
- **You choose until when.** `--until turn` (the default) ends it with the turn in flight, however
  that turn ends; what is queued behind it runs in the mode the session had. `--until session`
  lasts until you leave the mode or the session ends.
- **It is never a default.** No configuration file, profile or recipe turns it on, a session that
  continues a conversation starts without it, and a lane does not start in it.
- **Stopping stops it.** When you interrupt the turn or cancel the session, the mode stops granting
  at that moment. If you asked for the whole session, it is back for the next turn.
- **What it still asks about.** Meltemi's rules and configuration files, the daemon's own records,
  a path it cannot place, and a write of files that does not say which. And a question the agent
  puts to you still waits for you.
- **A written `deny` still denies.** A `deny` of a command is tried at the start of the line and of
  each command chained in it. An alias, a variable or `sh -c` still gets round it: a `deny` is a
  belt, not a guarantee.
- **It keeps granting if you close the window.** The mode belongs to the session, not to the app.
- **It gives an account.** When it ends, the conversation says how many calls it granted and of
  what kind, and names the files that change what the agent may do: `.claude/settings.json`, a git
  hook, an MCP configuration. Read that list: a file written there runs later, when nobody is
  looking.

The restore point undoes what changed inside the project. It does not undo what left it: a
package published, a push, a file deleted elsewhere.

## Answer a permission request

With stdin and stderr attached to a terminal, the CLI asks on stderr and keeps stdout available
for `--json`. It shows the tool, title and input the agent reported, plus that agent's options:

```
permission requested by session 3f2c9a
  tool     execute
  title    Bash: cargo test
  content  {"command":"cargo test","description":"Run the tests"}
  1 Allow once  (allow once)
  2 Reject  (reject once)
  d deny   Ctrl+C stop the session
```

- A digit chooses that option. Enter chooses nothing. An option that stops the agent asking for
  similar requests requires another `y` confirmation.
- `d` or Esc denies using the agent's rejection, or cancels when no rejection is offered.
- `s`, when offered, approves and remembers a rule until the session ends.
- `r`, when offered, approves and writes a rule in the project's `.meltemi/permissions.toml`,
  which your team shares. `y` confirms it.
- Ctrl+C cancels the session; the command exits `13`.

The desktop and Android ask with the same four answers, in the same order: **Allow once**, **Allow
in this session**, **Always…**, which shows the file before writing, and **Reject**. They show the
command, or the lines that would change. In the desktop, the digits answer only while the question
has the focus; ↑ from an empty composer takes you to it.

## What a rule allows

The rule the daemon offers is the same on every surface. A command is remembered as it is, and one
more word makes it another command. Editing a file remembers its folder for the session, and that
one file for the project. **Always…** can widen either, and offers "everything that starts with"
only for programs and verbs that say what they do, such as `cargo test` or `npm run lint`.

- A rule governs at once: in the live sessions it reaches, and for the requests already waiting that
  it matches. A rule of yours also counts in `semi` and `autonomous`.
- In the rules file, `exact = true` beside `command-prefix` takes that command and no more words.
  Without it the rule takes its arguments too, but never another command chained, piped, redirected
  or substituted after it. `npm run test` does not allow `npm run test-deploy`.
- None is offered for a request without a command or a path, for a tool of unknown kind, such as any
  MCP tool, for `.meltemi/`, or while the session asks about everything. From a task worktree, only the rule of the session is offered.
- `meltemi rules <session>` lists what governs a live session, and `meltemi forget <session>
  <number>` takes back one of its own. The desktop does both from the autonomy control. A rule in a
  file is edited in its file.
- The session's log records who made each rule, when, and whether it could be written.

With the agent's own "allow for this session", the agent stops asking, and those calls never reach
Meltemi's permissions.

Keys typed before a readable question, or pasted together, do not answer it. Expired or already
decided requests are withdrawn. In a script or pipe, unresolved requests are denied rather than
waiting for input. Configure explicit permission rules in your user configuration, or in the
project's `.meltemi/permissions.toml` and accept them on this machine, when unattended work needs
them.

## Rules a repository brings

A project keeps its rules in `.meltemi/permissions.toml`, inside the repository, so whoever writes
the repository writes them. On your machine, an `allow` rule of that file governs only once you
accept it here. A `deny` governs always: restricting needs nobody's yes. Your own rules, in your
configuration, and the rules of a session need no acceptance.

- **Until you accept a rule, you work the same.** The session opens and the agent works; you are
  only asked more. A request that a rule of the project would have granted says so: "A rule of
  this project would allow it. It does not govern because you have not accepted it on this
  computer."
- **A rule is accepted for what it says**: its effect, tool, command prefix, `exact` and path
  prefix, exactly. A rule that changes in any of them is another rule and waits again; one that
  only moves in the file, or gains a comment, asks nothing. One that leaves the file is forgotten
  the next time you accept or leave.
- **You accept what you saw.** The list carries a fingerprint of what it showed. If the file
  changes between looking and accepting, after a `git pull` for instance, nothing is accepted and
  you are asked to look again.
- **The acceptance lives in your configuration**, under `accepted-rules/`, one file per project
  folder. It never travels with the repository or to another machine. Moving the project, or
  opening another copy of it, asks again; a task worktree uses the acceptance of its project. No
  rule and no mode grants writing that folder: an agent that could would accept its own rules.
- **What you create is yours.** A rule you make from a request with **Always…** is accepted on
  this machine in the same step. If the acceptance cannot be kept, the rule governs the live
  sessions and the answer says that the next session will ask for it.
- **An accepted rule of the project weighs more than your rules for every project**, as before:
  accepting one that allows what your global file denies lifts that `deny` in this project.

Where to review them:

- **Desktop**: Permissions shows a section for each project whose file brings rules that wait, and
  for the project you work in: the rules in words with their file, those that wait with **Accept
  all**, **Review one by one** and **Leave unaccepted**, those accepted here with **Withdraw**,
  the restrictions, and what the file no longer has. A rule that names no command and no path is
  marked `!`, and accepting it with the others asks a confirmation that names it. The autonomy
  menu of the composer counts the rules that wait, and a notice names a project that brings rules
  nobody saw yet. Leaving them unaccepted silences that notice until a rule is new.
- **Terminal**: the palette's `project rules` (`reglas del proyecto`) lists them with their state
  as a symbol and a word (`○ waiting`, `✓ accepted`, `✕ denies`). `a` accepts those that wait,
  after a confirmation; Enter accepts the selected one, `d` leaves it and `r` withdraws an accepted
  one. In the tray, `g` goes to the rules of the selected request's project.
- **CLI**: `meltemi projects rules [root]` numbers them and ends with the fingerprint.
  `meltemi projects accept <root> <fingerprint> [<n>…]` accepts the numbered ones, or all that
  wait; with a fingerprint that no longer matches it accepts nothing and exits `12`.
  `meltemi projects withdraw <root> <n>…` takes an acceptance back. `meltemi rules <session>` says
  how many wait.
- **Android**: the request says that a rule of the project would allow it and that rules are
  accepted on the computer. The phone decides the request, and accepts no rule of the repository.

### What you see after updating

The rules already in your projects' files appear unaccepted, once per project: nothing tells a
rule you wrote apart from one that arrived with a `git pull`. Until you accept them, what they
granted asks. Open Permissions, or run `meltemi projects rules` in each project, and accept the
ones you recognise; a rule you no longer want can stay unaccepted.

## A conversation that goes on

A conversation is what lasts. When its agent's process stops — the wait ran out, no window was
connected, you paused it, Meltemi closed, or the agent failed — the conversation is **paused**,
never finished: `‖ paused` on the desktop and the phone, `= paused` in an ASCII terminal, and
`▲ failed` when the pause is a failure. Its history stays one thread, with a line at each pause
that says since when, why and how it went on. The composer stays where it is.

Writing into a paused conversation continues it in the same tab, and Meltemi says what will happen
before you send:

- **Resume.** The agent loads its own session and remembers.
- **Try again.** The agent never got to start, so nothing is lost by starting over.
- **Continue with a report.** The agent cannot load its session, so a new session of the same agent
  starts with a report of what was done, composed by Meltemi from its own log. The agent does not
  remember: it is told. On the desktop you can read and edit the report before sending, or send
  without it; on the phone and in the terminal it is read and not edited.

A message that was accepted and never sent says **not sent** and why, and can be sent again or
edited while nothing was sent after it. A failure is said in words by its cause, with the agent's
own text one gesture away. The autonomy of the next stretch is chosen in the pause, and raising it
asks first. **Pause** closes the process of a conversation that waits for you; writing resumes it.

```bash
meltemi conversations
meltemi continue <conversation>
meltemi continue <conversation> "keep going" --mode manual
meltemi continue --last --report
meltemi log <session> --thread
```

`continue` without an instruction says what one would do and opens nothing. Any stretch's id names
its conversation. In the terminal UI the footer over a paused conversation says what Enter does;
`i` reads the report, `d` shows what the agent said of a failure, and `r` sends again what did not
go out.

## Notices

Notices float in a corner of the desktop window, outside the view. One that arrives or leaves
moves nothing, and none sits over the composer or over a question that waits. Each one leaves by
itself. It says what it is with an icon and a word, and it never takes the focus from what you are
writing.

- **What raises one.** A session you are not looking at that waits for your decision, a turn that
  finished, a session that ended or stopped on its own, a permission that timed out, a new
  version, and the result of something you just did. The session in front raises none for its own
  question or its own turn. However many permissions a session asks for, it has one notice, with
  the count.
- **How long it stays.** Ten seconds, or fifteen, or twenty, or until you close it. A confirmation
  such as "Copied" always takes six. Resting the pointer or the focus on a notice stops every
  clock, and leaving restarts them.
- **Where it leads.** A notice that names a session opens it, on its question when one waits. No
  notice allows or rejects a permission. That is decided where you can see what you approve.
- **What left is kept.** The status bar has a tray, **Notices**, with the last fifty of this run.
  A failure, a permission that was lost and something that still waits stay counted there as
  unseen until you open the tray or the session they name. Open it with `b` or from the palette.
  Closing the app empties it.
- **With Meltemi behind another window.** A small window of Meltemi's own appears in the same
  corner of the screen and lives as long. It does not take the focus from the application you are
  using. Following it brings Meltemi to the front on the session that waits. It names the agent and
  the project, never the session's title, the instruction or the answer. It closes when you come
  back.

Choose the corner, the life, what raises a notice and how Meltemi speaks outside its window in
**Settings › Notices**. **Try a notice** shows one with what you chose. You can use the system's
notification instead of Meltemi's window. Then your system decides the corner and the duration,
and selecting the notification does not open the session. On Linux under Wayland an application
cannot place a window of its own, so Meltemi uses the system's notification there.

In the terminal UI a notice takes the alert line for ten seconds and then waits in a list. `b` or
the palette's `notices` opens it, and the footer counts the ones you have not seen. To change that
life, set it in seconds in your user `config.toml`. With `0` a notice stays on the line until you
open the list:

```toml
[notices]
life-seconds = 20
```

The Android companion shows the same notices at the top of the screen. You choose how long they
stay in its settings.

## Continue with a change

The desktop composer also offers **Propose** and **Explore**:

| Workflow | CLI command | Result |
|---|---|---|
| Free | `meltemi session` | Work on the project root with the session controls above |
| Propose | `meltemi propose` | Create a change proposal and ask the agent to draft it |
| Explore | `meltemi explore` | Explore the topic without the method writing into the tree |

The workflow choice does not approve a proposal or alter your project's constitution. Use
[the SDD method](metodo-sdd.md) for reviewed tasks and [the CLI reference](referencia-cli.md)
for all command arguments and exit codes.

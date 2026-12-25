<!-- SPDX-License-Identifier: Apache-2.0 -->
# Referencia de CLI

[English](../referencia-cli.md)

La interfaz de comandos de `meltemi`. La gramática siguiente reproduce la salida real de
`meltemi help`, que el cliente imprime en inglés. Se conserva tal cual para que los nombres,
opciones y argumentos coincidan con lo que puedes ejecutar. Las explicaciones de uso están en
[primeros pasos](quickstart.md), [sesiones libres](sesion-libre.md) y [el método SDD](metodo-sdd.md).

## Gramática

```
meltemi — spec-driven control plane for coding agents

USAGE:
    meltemi [--json] <subcommand> [args]
    meltemi                       launch the interactive interface

SUBCOMMANDS:
    status              show daemon version, uptime and active sessions
    propose <idea> [project-root] [--agent <id|profile>]
                        scaffold a change proposal and delegate it to an agent
    forge profiles [project-root]
    forge session <id>
    forge drawing <id> <input|output>
    forge capture <id> <input|output> <file> <diagram> [revision]
                        inspect a session or its saved drawing with the IDE daemon
    fleet               list the fleet as a tree: each installed agent with its
                        level, its state and its configurations, then the
                        agents that are not installed, with how to install them
    link <agent> <name…> [--id <identifier>] [--dry-run]
                        add a configuration to a catalog agent. The name is
                        free: capitals and spaces are welcome, in several words
                        or in quotes. Its identifier is derived from it and
                        printed with how to sign in. `--id` fixes the
                        identifier; `--dry-run` prints the one it would get
                        and creates nothing
    rename <identifier> <name…>
                        give a configuration another name; its identifier and
                        the folder its CLI signed in to do not change
    unlink <identifier> remove a configuration; the folder its CLI signed in to
                        is not deleted
    project             regenerate the projected context (AGENTS.md, ...)
    session <instruction> [project-root] [--agent <id|profile>] [--mode <mode>]
            [--model <name>] [--effort <level>] [--forge-profile <id|lock> | --forge-installation <id>]
                        start a free session on that project: no change, no
                        spec and no gate, and nothing of the government
                        relaxed — the fleet resolves the agent, permissions go
                        through the proxy, the log is append-only, and a
                        restore point is taken before the first turn (or its
                        absence is declared with the remedy that fits).
                        It WAITS for the turn and prints its outcome; the
                        session ends with it. Staying between turns is what the
                        desktop surface does, and it needs the event stream this
                        command has no way to read.
                        `--mode manual|semi|autonomous` says how much the
                        session decides on its own; absent, your permission
                        rules decide exactly as they always did. In each of
                        them an explicit deny of yours prevails and anything
                        irreversible escalates.
                        `--mode full [--until turn|session] [--yes]` starts it
                        with no questions, on the terms `autonomy` gives: it
                        asks first, and without a terminal it takes `--yes`.
                        `--model` and `--effort` are the PROVIDER's own words,
                        never checked against a catalog of ours: each travels
                        as the launch flag the agent's entry declares, else by
                        the option the agent announces, set and confirmed
                        before the first prompt. A lever the agent does not
                        take is refused by name, and no prompt is sent; the
                        output says the model and effort that governed
    sessions [root] [--follow]
                        list agent sessions (active and historical); with
                        --follow, write each change of state as it happens,
                        one record per line, until Ctrl+C or the daemon goes
    explore <topic> [--agent <id|profile>]
                        deliberate with the agent without writing
    plan <change>       refine design and sequence a change's tasks
    constitution        create or edit the project constitution
    review <change>     review a change's spec deltas as a checklist
    worktrees           list the worktrees Meltemi manages for a project
    assign <change> <task> <agents>
                        create an isolated worktree per agent from a common
                        base (comma-separate agents to race them on one task)
    race <change> <task>
                        show each competitor's diff against the common base
    dispatch <change> <task> <agent|profile>
                        run one competitor's turn over its worktree with that
                        agent's own binary (checkpoint -> turn -> commit); the
                        task is never ticked
    apply-edit <file> [<change> <task> <agent>] [confirm]
                        apply a human edit read from stdin through the daemon,
                        onto the project tree or a managed worktree; traceable
                        (human_edit). A running session or in-flight turn on
                        the tree demands the trailing `confirm` (soft lock)
    checkpoints [change]
                        list pre-task checkpoints (ref, moment, irreversibles)
    revert <change> <task> <agent> [confirm]
                        revert a task's worktree to its checkpoint; without the
                        trailing `confirm` it previews the scope (what won't undo)
    commit <change> <task> <agent> <title> [confirm]
                        the atomic per-task commit with traceability trailers;
                        without `confirm` it previews the message and diff
    verify <change>     the per-requirement verification checklist of a change
    archive <change> [confirm]
                        fold a verified change's deltas into the living truth
    projects            list the projects Meltemi has been pointed at
    projects register <path>
                        add a directory to that list: the daemon checks it
                        exists, canonicalizes it and creates nothing inside it
    projects forget <path>
                        drop it from the listing and nothing else — no file, no
                        session and no log is touched, and it comes back the
                        moment the project is used or registered again
    projects rules [root]
                        the rules the project's .meltemi/permissions.toml
                        brings, numbered, each in words with where it stands:
                        `waiting` (an allow nobody accepted on this machine:
                        it grants nothing), `accepted` or `always` (a deny,
                        which needs nobody's yes). `!` marks one that names no
                        command and no path. Ends with the fingerprint of what
                        it listed. A repository's allow rules govern only once
                        accepted here
    projects accept <root> <fingerprint> [<n>...]
                        accept the numbered rules that wait, or every one that
                        waits, with the fingerprint `projects rules` printed:
                        they govern at once in the project's live sessions. If
                        the file changed since it was listed nothing is
                        accepted and the command exits 12: list them again
    projects withdraw <root> <n>...
                        take back the acceptance of the numbered rules: they
                        wait again, from the next request on
    usage [day|week|month|total] [--project <root>|--all] [--since <ts>] [--until <ts>]
                        local usage accounting folded from the session records;
                        tokens only where the agent's official output reports
                        them, never estimated; the context and the cost an
                        agent reports over ACP are shown as its own figures,
                        summed per currency and never converted (`--all`
                        spans every project)
    changes             list changes (active and archived) with their state
    changes <session> [--diff [path]]
                        what changed in the folder of that session since its
                        restore point, whoever changed it: one line per file
                        with how it differs (A added, M modified, D deleted, R
                        renamed) and its lines added and removed. `--diff`
                        prints the diff of every file instead, or of the one
                        named. It only reads: nothing in the folder, its index,
                        its branches or its stash changes. What it is compared
                        with goes to stderr, and so does what was not printed:
                        a diff cut at the daemon's bound, a binary file, a file
                        whose name says it holds secrets. A session with no
                        restore point says so on stderr and lists the files its
                        log says the agent touched (`?`), with no diff. Under
                        `--json` the output is the daemon's answer
    show <change>       show a change: its artifacts and per-capability deltas
    workspace <change> [--branch <branch>|--unique]
                        the change's workshop: its own branch (the bare change
                        name) and a managed worktree from the default branch
                        tip; asking again re-encounters, never fails.
                        `--branch` mounts a chosen branch (naming it is
                        consent), `--unique` mints a suffixed workshop that
                        never collides — one or the other, not both
    land <change> [--branch <branch>] [confirm]
                        land the workshop branch on the default branch with a
                        --no-ff merge; without the trailing `confirm` it
                        previews the commits and files that would land. A
                        conflicted merge is aborted — the default branch stays
                        intact and the conflict is yours to resolve in git
    specs [capability]  list living-truth capabilities, or show one
    validate [change]   validate a change or the living truth (exit 14 on findings)
    implement <change> <agent> [plan]
                        deploy the agent over the change's tasks.md task by task
                        (checkpoint → turn → commit → tick); `plan` previews
    direct <session> <instruction>
                        steer an existing session: queue the instruction as an
                        active session's next turn; on a paused conversation it
                        does what `continue` does with an instruction
    conversations [project-root]
                        one entry per conversation, every stretch of it under
                        one id: how it stands, its stretches, and for a paused
                        one why it paused and what an instruction would do
    continue <conversation>|--last [instruction] [--mode <mode>]
             [--report | --report-file <path> | --no-report]
                        any stretch id names its conversation; `--last` is the
                        most recent of the project. Without an instruction it
                        says what one would do (resume, try again, or continue
                        with a report) and why it is paused, and changes
                        nothing. With one it continues the conversation, waits
                        for the turn and says first which of the three
                        happened. `--mode` is the autonomy of the new stretch.
                        `--report` prints the hand-off report and sends
                        nothing; `--report-file` sends that file's text as the
                        report; `--no-report` continues with none
    set-option <session> <option-id> <value>
                        set one of the options the AGENT announced for a live
                        session, without relaunching it; the option ids and
                        their values are the agent's, never a list of ours
    autonomy <session> manual|semi|autonomous|rules
                        change how much a live session decides on its own, from
                        its next request on; what was waiting and the new mode
                        grants goes through. `rules` is your rules alone
    autonomy <session> full [--until turn|session] [--yes]
                        no questions: the session grants everything but what you
                        denied in writing, Meltemi's own rules and configuration
                        files, and what the agent asks you. Every call stays in
                        its log. It lasts until the turn ends (`--until turn`,
                        the default) or for the whole session, and nothing
                        inherits it. With a terminal it prints what it does and
                        asks: only `y` is a yes, and Enter keeps the mode (exit
                        13). Without one it takes `--yes`, and without that it
                        changes nothing and exits 17. Any other mode leaves it
                        at once, with what it granted
    rules <session>     what governs a live session: its autonomy — until when,
                        when it is `full` — every rule that reaches it, with
                        its file, whether the agent's internal tools pass
                        without asking or ask, and why, and how many rules of
                        the project wait for acceptance and govern nothing
    forget <session> <number>
                        take back a rule of the session, by the number `rules`
                        gives it; one written in a file is edited in its file
    watch <session> [--thread]
                        follow a live session: each record of it as it happens,
                        one JSON object per line, until the session ends —
                        records only `log` has if this reader falls behind.
                        `--thread` follows its conversation, and every stretch
                        that opens after, until Ctrl+C. Ctrl+C stops following;
                        the session keeps running
    log <session> [--thread]
                        the session's append-only record as it is: one JSON
                        object per line, from its first record to now;
                        `--thread` prints every stretch of its conversation, in
                        order
    cancel <session>    cancel a live session, as the interactive `x` does: the
                        agent closes its turn and the session ends; says
                        whether it was still running when answered
    permissions         the permission requests waiting for a decision: id,
                        session, tool, title, how long each has waited, when it
                        expires, the options its agent offered, and whether it
                        is an internal tool of the agent
    approve <request> [--option <option-id>] [--remember session|project]
                        decide ONE waiting request with an option its agent
                        offered: its one-time approval when it offered exactly
                        one; `--option` names another of its approvals, and
                        naming it is consent. A request no longer waiting is
                        not decided (exit 12): the first decision wins.
                        `--remember` also makes the rule the daemon offers for
                        it — until the session ends, or written in the project —
                        and decides nothing when there is none
    deny <request> [--option <option-id>]
                        decide ONE waiting request with the agent's rejection,
                        or cancel it when the agent offered none; `--option`
                        names one of its rejections. Nothing decides in bulk
    harness [--agent <id>]
                        the harness that applies: every piece with the layer it
                        comes from, plus what is covered or unreadable and why
    machines            the machines you configured, with the one in use marked.
                        Reading only: each run of this CLI resolves its own
                        endpoint, so there is nobody here to switch
    identity            who you are on your OWN mesh, which machines it knows
                        and whether each is online. Meltemi reads your mesh
                        client; it has no accounts and issues no identity
    identity-link [--hostname <name>] [--exec]
                        print the gesture that links THIS machine to your mesh;
                        `--exec` runs your own client, which opens your browser
                        so you sign in with your own provider
    tunnel [user@host] [--exec]
                        compose the `ssh` command that reverse-forwards this
                        daemon's endpoint to a remote host; `--exec` runs it
    bridge              pump this daemon's local endpoint over stdio: the last
                        metre of remote access (`ssh <pc> meltemi bridge` is a
                        complete channel, named pipes included)
    stop                request an orderly daemon shutdown
    doctor              what is installed, what answers and what is missing,
                        each with what to do; never starts a daemon and never
                        runs an agent. Exits 14 when a row fails. Nothing is
                        sent anywhere: copy what you choose
    update [--check | --yes]
                        what Meltemi installed here, its version and the latest
                        release of each piece; asks only the public releases,
                        through the system's curl, and sends nothing of yours.
                        `--check` only looks and exits 16 when something is
                        newer. Without it, applies what Meltemi can apply after
                        asking (`--yes` skips that question); the core waits for
                        a person before ending live sessions. Exits 13 when
                        nothing was confirmed
    version             print the client version
    lead start <project> <claude-profile> <instruction>
                        start a Lead Agent for a Git project
    lead list           list active coordinators across projects
    lead setup <project> [trust <fingerprint> | revoke]
                        inspect or approve the project's committed worktree setup
    lead status <project> <session-id>
    lead stop <project> <session-id> [coordinator-only]
                        inspect or stop the coordinator and its workers
    help                print this help

PERMISSIONS:
    When stdin and stderr are a terminal, each permission an agent asks for
    is asked on stderr — never on stdout — with what the agent sent (tool,
    title, command, path, content) and the agent's own options by number.
    `d` or Esc denies with the agent's rejection. `s` allows and remembers
    it until the session ends; `r` allows and writes the rule in the project,
    confirmed with `y`. Both are offered only when a rule can be made, and
    govern at once. Ctrl+C cancels the session and the command exits 13. A
    key counts only once the question could be read: keys typed before it,
    and keys arriving together, answer nothing. A question that expires or
    is decided elsewhere is withdrawn with its reason.
    Without a terminal every request is denied with the agent's rejection;
    to grant without a human, write a rule in your global permissions.toml,
    or in .meltemi/permissions.toml and accept it on this machine with
    `meltemi projects accept`: a repository's allow rules grant nothing until
    then. No flag grants a permission on its own. The
    one way to stop being asked is the mode `full`, named in the command;
    where no terminal can ask, `--yes` stands for the answer to its warning.
    A request that waits in the daemon's queue — one opened by the desktop
    surface or the interactive shell — can be decided from any other shell,
    a script or `ssh <pc>` with no terminal: `meltemi permissions` lists
    them and `meltemi approve|deny <request>` decides one of them.

GLOBAL FLAGS:
    --json              emit machine-readable JSON on stdout
    --yaml              emit machine-readable YAML on stdout (one of --json/--yaml)
    --no-color          render without colour (also NO_COLOR, TERM=dumb, or a
                        non-terminal stdout)
    -h, --help          print this help
    -V, --version       print the client version
```

## Códigos de salida

- `0` — éxito: el comando completó su propósito.
- `1` — error interno inesperado.
- `2` — uso incorrecto: subcomando u opciones desconocidos, o falta un argumento.
- `10` — no se pudo contactar o iniciar el daemon.
- `11` — error del contrato o protocolo al responder el daemon.
- `12` — decisión rechazada por la política del proxy de permisos; incluye una petición que
  dejó de estar pendiente porque otra decisión llegó primero.
- `13` — operación cancelada.
- `14` — validación completada con hallazgos; no es un error interno.
- `15` — turno vacío: el agente terminó sin decir ni hacer nada.
- `16` — hay versiones nuevas: `update --check` encontró una versión más nueva de una pieza
  instalada; no es un error.
- `17` — sin confirmar: se pidió el modo `full` sin un terminal donde confirmarlo y sin `--yes`; no
  se cambió nada.

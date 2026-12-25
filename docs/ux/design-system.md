<!-- SPDX-License-Identifier: Apache-2.0 -->
# Design system — desktop surface

Tokens and rules for the Meltemi desktop client (`desktop/`, Tauri webview).

> **Normative source: `design-system/`** — the maintainer's design system
> (Meltemi Design System, UI Kit Desktop, Compañero móvil). This document
> records the same decisions in the form the code consumes
> (`desktop/ui/src/app.css`); on any conflict, `design-system/` wins and this
> document is corrected (gui-clase-mundial design D11).

Derived from brand V2 (`brand/README.md`). The same tokens are reused by the
phase-3 mobile companion without a redesign. The transversal rule inherited
from the terminal surface applies everywhere: **every state is encoded as
symbol + word; color is never the only carrier of meaning.**

## Brand palette

| Token | Value | Source |
|---|---|---|
| `--mel-aegean` | `#2563EB` | brand V2 gradient start (Aegean blue) |
| `--mel-wind` | `#22D3EE` | brand V2 gradient end (wind cyan) |

The gradient (aegean → wind, lower-left → upper-right) is reserved for brand
marks: the app icon and the onboarding lockup. UI chrome never paints the
gradient; interactive accents use the solid tokens below. Per brand rules: no
glow, no shadows-as-decoration, no circular containers around the mark.

**One exception, and only one** (`compositor-que-trabaja`, 2026-08-09): the
**working indicator** may wear the gradient. It is not chrome — it is *the*
state signal of this product, the one moment where the interface says an agent
is working right now, and the brand's own image is what it says: the wind
running along the edge while the sails work. Nothing else in the surface may
claim this exception; a second thing wearing the gradient makes both of them
decoration.

## Color tokens

Semantic tokens as CSS custom properties; both themes ship from day one and
follow the OS, with a config override. All text/background pairs meet WCAG AA
(≥ 4.5:1 normal text, ≥ 3:1 large text and UI glyphs).

| Token | Light | Dark | Role |
|---|---|---|---|
| `--bg` | `#F8FAFC` | `#10141C` | window background |
| `--surface` | `#FFFFFF` | `#171D28` | cards, panels, trays |
| `--surface-2` | `#EEF2F7` | `#222B3A` | nested panels, table stripes |
| `--text` | `#0F172A` | `#E2E8F0` | primary text |
| `--text-muted` | `#475569` | `#ACB8CC` | secondary text, hints |
| `--border` | `#CBD5E1` | `#354155` | hairlines, dividers |
| `--accent` | `#2563EB` | `#60A5FA` | interactive, links, selection |
| `--focus` | `#1D4ED8` | `#22D3EE` | focus ring (see Focus) |
| `--ok` | `#15803D` | `#4ADE80` | success, active session |
| `--warn` | `#B45309` | `#FBBF24` | pending permission, degraded |
| `--danger` | `#B91C1C` | `#F87171` | daemon down, errors, destructive |
| `--info` | `#0E7490` | `#67E8F9` | notices, streaming activity |

Structural and tint tokens formalized by gui-clase-mundial (they were already
used de facto by the mockup):

| Token | Light | Dark | Role |
|---|---|---|---|
| `--panel` | `#F1F5F9` | `#141923` | structural chrome: sidebar, status bar, drawer |
| `--hair` | `#E2E8F0` | `#222B3A` | inner divider, fainter than `--border` |
| `--text-faint` | `#64748B` | `#8695AC` | third text level: column headers, binary paths, metadata |
| `--tint-ok` | `#DCFCE7` | `#0F2E22` | faint pill background for a correct state |
| `--tint-warn` | `#FEF3C7` | `#3A2A12` | the pending-permission counter, the chrome's one always-visible signal |
| `--tint-danger` | `#FEE2E2` | `#3B1618` | inline session-error notices, short of the full-width banner |
| `--tint-info` | `#CFFAFE` | `#0C3A45` | streaming activity and informational notices |
| `--touch-min` | `44px` | `44px` | the mobile companion's minimum touch target |

The person's terminal in the side panel (`terminal-en-el-panel`, 2026-12-24)
draws on `--bg` with `--text`, and its cursor is `--text` over `--bg`. The
sixteen colours a program may ask for are tokens of their own, in both themes
and in both overrides of Settings. Red, green, yellow, blue and cyan are the
interface's meaning colours (`--danger`, `--ok`, `--warn`, `--accent`,
`--info`); the rest complete the family. The emulator keeps every colour at a
contrast of at least 4.5:1 against `--bg`, darkening or lightening the one a
program asks for until it reads, so the bright colours of a light theme stay
legible.

| Token | Light | Dark | Role |
|---|---|---|---|
| `--term-selection` | `rgb(37 99 235 / 0.22)` | `rgb(96 165 250 / 0.3)` | selected text |
| `--term-black` | `#0F172A` | `#222B3A` | ANSI black |
| `--term-red` | `#B91C1C` | `#F87171` | ANSI red, as `--danger` |
| `--term-green` | `#15803D` | `#4ADE80` | ANSI green, as `--ok` |
| `--term-yellow` | `#B45309` | `#FBBF24` | ANSI yellow, as `--warn` |
| `--term-blue` | `#2563EB` | `#60A5FA` | ANSI blue, as `--accent` |
| `--term-magenta` | `#A21CAF` | `#E879F9` | ANSI magenta |
| `--term-cyan` | `#0E7490` | `#67E8F9` | ANSI cyan, as `--info` |
| `--term-white` | `#CBD5E1` | `#E2E8F0` | ANSI white |
| `--term-bright-black` | `#64748B` | `#8695AC` | ANSI bright black, as `--text-faint` |
| `--term-bright-red` | `#DC2626` | `#FCA5A5` | ANSI bright red |
| `--term-bright-green` | `#16A34A` | `#86EFAC` | ANSI bright green |
| `--term-bright-yellow` | `#A16207` | `#FDE68A` | ANSI bright yellow |
| `--term-bright-blue` | `#1D4ED8` | `#93C5FD` | ANSI bright blue |
| `--term-bright-magenta` | `#C026D3` | `#F0ABFC` | ANSI bright magenta |
| `--term-bright-cyan` | `#0891B2` | `#A5F3FC` | ANSI bright cyan |
| `--term-bright-white` | `#E2E8F0` | `#FFFFFF` | ANSI bright white |

## Shell architecture

Three persistent zones (gui-clase-mundial; reference mockup
`docs/ux/mockups/shell-clase-mundial.html`):

- **Sidebar** (`--panel`, 216–264 px): active project on top (switchable), views
  with icon, label and live counters (sessions, pending permissions), Settings
  at the bottom. It is the visible form of the keymap, not its replacement:
  1–4, `:`/`Ctrl+K`, `a`, `?` and Esc keep working.
- **Top bar**: view title and meta, the palette's visible search affordance
  with its shortcut, and the solid blue primary action ("New session").
- **Status bar** (`--panel`): connection state, current project and the session/permission summary. Technical connection details stay in diagnostics.

A detail **drawer** (268 px, `--panel`) opens from a selected row without
losing the list; Esc closes the drawer before acting on the view and gives the
keyboard back to the row it was opened from.

Inside each project node of the sidebar, sessions are grouped into four buckets
in signal order — waiting on your decision, ready for your instruction, working,
stopped — each with glyph, word and count, and an empty one is not drawn
(`sesiones-en-la-barra`, 2026-09-15). The bar also lists the open session tabs
in a section of its own: the same set, the same order and the same close as the
strip, which remains the way to every tab when the bar is folded to its rail.

### The session's side panel

The session screen is the conversation, with its composer under it, and on
demand a **side panel** to its right (`paneles-a-un-gesto`, 2026-12-24). The
panel is born closed and opens only by a gesture: the `+` at the end of the
session's header, a chord, the View menu or the palette. Nothing opens it by
itself.

- **Tabs.** Changes, Files, Log, Tasks and Session, each with an icon and a
  name, in one strip that never scrolls: a tab gives up its name before its
  icon. A tab stays mounted while it is open. The `+` moves to the end of the
  strip while the panel is open. An entry whose capability the installation
  lacks is not drawn; the side chat has its place in the list and arrives
  with a change of its own.
- **The terminal** (`terminal-en-el-panel`). Each terminal is a tab: "Terminal",
  then "Terminal 2", up to four per window. Its head names the session's
  folder in `--font-mono`, says when the shell ended, and while text is
  selected offers "Send to the composer" and "Copy". The first terminal says
  once, on a `--tint-info` line, that it is the person's and not governed. Its
  text is `--font-mono` at `--fs-dense`, so it follows the text scale. A paste
  with a line break is shown in the standard confirmation, its lines in
  `--font-mono` on `--bg`, before it is written. The terminal outlives its
  view: hiding the panel leaves the shell running.
- **Measures.** Default width 420 px, minimum 320 px, at most 60 % of the
  session's area and never past what leaves the conversation 420 px. One width
  for the whole application, kept when the edge is released. The panel's left
  edge is a separator with a name and a declared value: it moves with the
  pointer, with the arrows by 16 px, and with Home and End to its two ends.
- **Over the conversation.** Where the area is under 740 px the panel takes
  the conversation's room and nothing else: the header and the composer stay,
  so a question that waits is never under it. It offers "Back to the
  conversation" and Esc closes it. The sidebar is never folded on its behalf.
- **Memory.** Each conversation keeps its tabs, the one in front and whether
  the panel shows, for the fifty most recent conversations.
- **The header is one row**: who the session is and how it stands, and to the
  right the search, the count of what runs besides the turn and the `+`.
  Everything else is in the Session tab. Nothing sits between the header and
  the conversation.
- **Notices** keep their corner over the panel as over the conversation.

A list in the panel says each state with a sign and a word: `A` added, `M`
modified, `D` deleted, `R` renamed and `?` touched for a changed file, and the
session's own glyphs for a worker. A figure nobody counted is never shown as
zero.

The Android companion has no room for two columns. A session open on the phone
has a `+` in its header that offers Changes, Log and Tasks, each as a sheet
that takes the screen, with its way back to the session as it was. Files and
the terminal are not on the phone.

## Elevation and density

Settings groups eight destinations under Preferences, Workspace and Application.
Notices is one of them, after the account (`avisos-que-se-van`, 2026-12-24).
The vertical tab list uses the arrow keys, Home and End. At 1040 px and below
a native selector replaces the list. Hidden panels stay mounted to retain
drafts and diagnostic results. Appearance offers three theme previews,
two languages, three text sizes and two densities. Meltemi account opens
the identity service in the browser. Fleet manages the configurations of each
agent and Connections manages machines.

| Token | Value | Use |
|---|---|---|
| `--row-h` | 40 / 32 px | standard / compact minimum row height |
| `--cell-pad` | 12 / 8 px | standard / compact table cell padding |
| `--panel-pad` | 16–28 / 14 px | standard / compact panel padding |
| `--radius-control` | 6 px | buttons, inputs |
| `--radius-panel` | 10 px | panels, cards |
| `--shadow-overlay` | one level | overlays only — nothing else floats |

Hairlines are 1 px `--hair` inside a surface and `--border` at its edge. Pills
(`.pill`) **are** rounded (9 px) because they are labels, not controls; there
are no pill buttons. Counters use `min-width`, never `width`, so i18n
expansion cannot clip them. One solid button per zone; the brand gradient is
reserved for the shell's primary action.

**Hard rule** (design system): the permission tray and the signal banners
never animate their layout — nothing moves under the cursor while a permission
is being decided.

### Notices

Every notice floats in a corner and leaves by itself (`avisos-que-se-van`,
2026-12-24). It is an overlay, so it wears `--shadow-overlay`, and it is
outside the flow of the view: arriving or leaving moves nothing else.

- **Where.** The bottom right corner by default, the top right as a choice.
  At the bottom the region ends above the composer of the session in front, or
  above the status bar when the view has none. It never covers the composer
  nor a question that waits; with no room that covers neither, it is not
  shown and the notice is read in the tray. 360 px wide at most, and the width
  there is under 600 px. On the phone it spans the width at the top.
- **How many.** Three at most. The rest is a counter, "+2 more", that opens
  the tray.
- **How long.** Ten seconds, or fifteen, or twenty, or until closed; six for
  the confirmation of something the person just did. The pointer or the focus
  on any notice stops every clock, and leaving restarts them. There is no
  countdown.
- **What it says.** Its class with an icon and a word, then its words, who and
  where, and when. The tone is a 3 px leading edge of `--warn`, `--danger`,
  `--info`, `--ok` or `--accent`, never a wash, and never the only carrier.
- **What it does.** It leads to what it names and decides nothing: no notice
  carries "Allow" or "Reject". It never takes the focus; a failure or
  something lost is `role="alert"` inside an `aria-live="polite"` region.
- **The tray.** A bell in the status bar, with the count of what left the
  corner unseen on `--tint-warn`. It lists the last fifty of the run, the most
  recent first. Opening it makes them seen; a failure, an expiry and what
  still waits are not seen for having left the corner.
- **Outside the window.** A popup of the app's own in the same corner of the
  screen, one surface with a hairline between its notices, each headed by the
  product's name. It names the agent and the project, never a session's title.
- **No motion.** A notice arrives and leaves at once, here as in the tray.

### A permission request

One component asks, in the composer, in the tray and on the phone
(`PermissionAsk.svelte`), so what a person learns on one works on the others:

- **What it would do, in words**, then the thing itself: the command, or the
  lines that change, in a box that scrolls inside itself and never grows the
  composer.
- **A fixed order**: allow once, allow in this session, always…, reject. The
  agent's own extra options live inside *always…*. A question of the agent keeps
  its own list.
- **The button says what it grants.** "Allow `src/cart/` in this session", never
  "don't ask again".
- **One gesture for what ends with the session, two for what writes a file.** The
  second step names the file.
- **No key decides by accident.** The question never takes the focus from who is
  writing, digits count only with the focus on it, and nothing counts in its first
  half second.
- `--warn` marks a file that governs the agent, always with its sentence.
- **An internal tool says what it is.** A tool of the agent's that only
  organises its own work reaches a person only in `manual`, or where the
  configuration asks. Then the title reads "Claude Code wants to use an internal
  tool", and a sentence under it says what that means: it does not touch files,
  run commands or reach the network. The words come from the daemon's mark on
  the waiting entry, never from the request's own title, and such a request
  offers no rule to remember.
- **What passed without asking says why, in the daemon's own place.** A call
  granted for being internal reads "not asked: an internal tool of Claude Code"
  where a contained read reads "not asked: reading the project". On the phone
  that line is an element of its own under the call, with the check icon, and a
  reason the agent gives for a failure is said after "failed:". Nothing the
  agent writes, a title or a reason, can be read as that line.

- **A rule of the project that waits says so.** When a rule of the project's
  file, which nobody accepted on this computer, would have granted the request,
  the question says it under the change, in the muted caption tone: "A rule of
  this project would allow it. It does not govern because you have not accepted
  it on this computer", with a link that leads to the rules. On the phone the
  sentence ends in "It is accepted on the computer." and there is no link.

The autonomy of a session is always visible in its composer, says in words what
each mode lets through, and is changed there. Raising it on the phone asks for a
second tap; lowering it never does.

### The rules a project brings

A project's `allow` rules govern only once a person accepts them on this
computer (`reglas-de-un-repositorio-ajeno`, 2026-12-24). They are reviewed in a
section of Permissions per project (`ProjectRules.svelte`):

- **Each rule in words**, with the same words as the button that makes one:
  "Allows running `npm test` and nothing else", "Allows editing everything in
  `src/`". No identifier of the contract is drawn. The file is named once, in
  the section's heading.
- **Four groups in a fixed order**: those that wait, those accepted here, the
  restrictions, which always govern, and the accepted ones the file no longer
  has. A rule nobody saw yet carries the `new` pill.
- **A rule that names no command and no path** carries `!`, a 3 px `--warn`
  leading edge on `--tint-warn` and its sentence, never the colour alone.
  "Accept all" asks a confirmation that names it, with the focus on Cancel.
- **Three ways out** for what waits, one solid: accept all, review one by one
  (which puts Accept and Leave on each rule) and leave unaccepted. An accepted
  rule offers Withdraw.
- **What was seen is what is accepted.** When the file changed, the section says
  so on a `--tint-warn` line with a `--warn` edge, as an alert, and is read
  again; nothing figures as accepted by that gesture.
- **The closing sentence** says that working without accepting only asks more,
  and that an accepted rule of the project weighs more than the user's rules for
  every project.
- The autonomy menu says how many wait, with a way to them, and a notice of the
  waiting class names a project that brings rules nobody saw. Its action reads
  "Review". The phone has no section and no notice of these.

In the terminal the states are a symbol with its ASCII twin and a word: `○`
(`o`) waiting, `✓` (`v`) accepted, `✕` (`x`) denies, and `!` on the broad rule
with its sentence. In the tray, a request a waiting rule would have granted says
it on a line of its own, with `g` to reach the rules.

### The mode that stops asking

One mode grants what the others leave to a person, and it is the one thing in
the shell that is said in `--danger` without being an error
(`modo-sin-preguntas` D7). It is drawn so that nobody turns it on by reflex and
nobody forgets that it is on.

- **Offered apart.** It is the last entry of the autonomy list, under a rule,
  and its name ends in an ellipsis: choosing it opens a warning and changes
  nothing.
- **The warning** (`FullModeDialog.svelte`) says in words what the agent will do
  without asking and what stays the same, and lets the person choose until when:
  this turn, which is the choice made, or the whole session. The focus starts on
  Cancel. **Enter never turns the mode on**, wherever the focus is: it closes
  the warning. A press in the first half second does not count. On the phone the
  yes takes a second press on the same control, which then names the mode.
- **Always in sight while it lasts**, with a symbol, the word and the reach:
  the composer's chip (`--danger` on `--tint-danger`, the warning icon, "No
  questions · this turn") with an edge of the same tone on the composer's frame;
  the warning icon, with its name for a screen reader, on the session's row in
  the sidebar and on its tab; a segment in the status bar that leads to the
  session and is never dropped when the bar narrows; and "granted · no
  questions" on every call it granted. The colour is never the only carrier.
- **Nothing about it moves.** No pulse, no fade, no slide: a warning that
  animates is read as decoration, and this one has to be read as a fact.
- **Leaving is one gesture.** While the mode is on, the first entry of the list
  is the way back to the mode the session had, and no entry of the list asks.
- **The account.** When the mode ends, the conversation says in one line how
  many calls it granted and of what kind, names the files that change what the
  agent may do, and leads to where the stretch began.

In the terminal the same mode is the glyph `△`, with the ASCII twin `/!\`, and
its word.

An internal tool that waits is, in the terminal's tray, the glyph `◇` with the
ASCII twin `<>` and the words "internal tool". The mark goes before the kind and
the title, which are the agent's to write, and both are drawn with the mark's
glyph escaped: a title cannot draw the mark for itself.

### A tree of rows

The Fleet is a tree that is also a table: agents, and under each its
configurations, in three columns — name, state, actions (`flota-en-arbol` D1).
It is the pattern for any list of this surface whose rows hang from other rows.

- **A `treegrid`, on a table.** Every row says its level, its place among its
  sisters and, when it has rows under it, whether it is open (`aria-level`,
  `aria-posinset`, `aria-setsize`, `aria-expanded`). A row that belongs to
  another says whose it is in its accessible name; the indent only accompanies.
- **One tab stop**: the row the keyboard is on, and its own controls. `↓` and
  `↑` walk the rows in sight, `→` unfolds and then goes to the first child, `←`
  folds and then goes to the parent, `Home` and `End` go to the ends, `Enter`
  opens the row's detail, and `Tab` goes through the row's controls and leaves
  the tree. The walk is `treegrid.ts`, which knows nothing of the fleet.
- **The focus is drawn on the cells**, as an inset ring of `--focus`: an
  outline on a table row is not painted by every webview.
- **The mark that folds is for the pointer.** It is not a control and not a tab
  stop; the row itself says whether it is open.
- **What is born open and what is born folded.** What the person has is born
  open. What they do not have is gathered in a group that says how many it holds
  and is born folded — unless it is all there is to show. What the person folds
  is kept with the other preferences.
- **Fixed columns.** A name is cut with an ellipsis, a state wraps and the
  actions wrap inside their cell, so nothing leaves the view when the drawer
  opens beside the tree in the smallest window.
- **An empty state is a sentence and an action**, and an empty list is a wait
  until the daemon has answered: «the catalog brings no agent» is said only
  when the daemon said so.

In the terminal the same tree is drawn in text, with `├` and `└` for the
branches and the ASCII twins `|-` and `` `- ``, and one line for what is folded
that names the key that unfolds it.

### Technical detail

A detail drawer leads with what the person came for, in words, and folds the
rest (`flota-en-arbol` D7).

- **A sentence first**: how Meltemi handles the agent; what a configuration has
  and where it inherits what it has not.
- **A section that folds**, born folded and titled «Detalle técnico», for paths,
  identifiers, origins and protocol support. What the person has to act on — a
  remedy, its command, a legal note — is never inside it.
- **A label over its value**, so an identifier or a variable has the whole
  width of the drawer and is not cut in two.
- **A path reads whole and breaks only after one of its separators.** It is
  laid out in pieces that end at a separator, each a unit; nothing is inserted
  into the text, and a button copies it.
- **A form says what is wrong beside the field**, with a symbol and a sentence,
  tied to the field for a screen reader. Its button is never born disabled — it
  answers the press — and what was written stays.

## Entity identity

Each agent shows an **initials avatar** whose tone is stable for its id: the
ten known fleet entries use the assignments in `design-system/`, and any other
id (custom agents, profiles) hashes deterministically into the same palette
(FNV-1a → index). Same agent, same color, in every view and every session —
no state, no configuration (`desktop/ui/src/lib/agents.ts`).

## Iconography

Own line icons (`desktop/ui/src/lib/icons.ts`): 24×24 viewBox, 1.5 px stroke,
rounded terminals, geometry echoing the mark. Inline SVG only — no icon font,
no platform emoji, nothing remote. Any icon carrying state is paired with a
visible or accessible label.

## Status vocabulary

Shared with the TUI so both surfaces speak one language. Each status renders
glyph + label (localized); the glyph has an ASCII twin (TUI rule) and the
desktop uses the same shapes in its iconography. Two rows were added by
`sesiones-en-la-barra` (2026-09-15), when the bar started heading a bucket for
each of them, two by `identidad-propia` (2026-10-01), three by `flota-en-arbol`
(2026-12-24), when the fleet became a tree whose every agent says its state, and
the pause by `conversacion-que-continua` (2026-12-24).

A **conversation** with no process is paused, never ended: a stretch ends, the
conversation pauses, and writing into it continues it. It is said with its own
row; a pause that is a failure (a start, a turn or a process that failed) uses
the error row with the word "failed". Between two stretches of a thread, a
separator (`role="separator"`) says since when it was paused, why, and how it
went on.

Presence is about a **machine of the user's mesh**, not about a session, and it
is read-only: a machine being online says nothing about being able to do anything
to it, and Meltemi offers nothing that would. Its two shapes are the ones already
learned for filled-is-here and hollow-is-not, with their own names in the glyph
table so neither meaning drifts when the other changes.

| Status | Glyph | ASCII twin | Color token |
|---|---|---|---|
| starting / connecting | `◌` | `~` | `--info` |
| active / streaming | `▸` | `>` | `--ok` |
| waiting_permission | `●` + count + word | `!` | `--warn` |
| waiting_instruction | `❯` | `>` | `--text-muted` |
| ended / done | `■` | `x` | `--text-muted` |
| interrupted (stopped) | `■` | `x` | `--text-muted` |
| error / unreachable | `▲` | `!` | `--danger` |
| paused (a conversation with no process) | `‖` | `=` | `--text-muted` |
| mesh machine online | `●` + word | `*` | `--ok` |
| mesh machine offline | `○` + word | `o` | `--text-faint` |
| fleet agent ready | `●` + word | `*` | `--ok` |
| fleet agent to fix (adapter missing, not launchable) | `▲` + word | `!` | `--warn` |
| fleet agent not installed | `○` + word | `o` | `--text-faint` |

## Signal priority

Visual weight follows the daemon signal order and never inverts it:

1. **Daemon unreachable** — full-width persistent banner (`--danger`), above all content.
   It is the state of the application, not a notice: it has no life and stays while it lasts.
2. **Permission pending** — tray indicator: symbol + counter + word, always visible in the chrome.
3. **Session error / unexpected end** — a line in the conversation of the affected session, and
   a notice in the corner when that session is not the one in front.
4. **Streaming** — passive activity glyph; never a popup.

A lower-priority signal never occludes a higher one. A notice is below all of
the first three in weight: it floats in a corner, leaves by itself and never
sits over where a permission is decided. What must not be lost is not kept on
screen; it is kept in the tray of notices, counted as unseen until somebody
looks (`avisos-que-se-van`, 2026-12-24).

## Typography

- UI: `Inter, "Segoe UI", "SF Pro Text", Roboto, system-ui, sans-serif`.
  Inter is preferred, never required (the brand wordmark is outlined; no font
  dependency ships with the app).
- Code, transcripts, diffs: `"Cascadia Mono", "SF Mono", "JetBrains Mono",
  Consolas, monospace`.
- Scale (rem): 0.75 (caption) / 0.8125 (dense table) / 0.875 (body, default) /
  1.0 (section) / 1.25 (view title). Line height 1.45 body, 1.3 dense.
- Body text is never lighter than 400; dense tables use tabular numerals
  (`font-variant-numeric: tabular-nums`).

## Spacing, density, shape

- 4 px base unit; scale: 4 / 8 / 12 / 16 / 24 / 32.
- Standard and compact spacing follow the table above. Text scales independently.
- Controls have 6 px corners and panels use 10 px. The chat composer has a 16 px radius.
- Elevation: 1 px `--border` hairlines; a single soft shadow level for
  overlays only (`0 4px 16px rgb(0 0 0 / 0.18)`); nothing else floats.

## Focus and keyboard

- Focus ring: 2 px solid `--focus` with 2 px offset, on **every** focusable
  element, always visible when navigating by keyboard (`:focus-visible`).
- Focus is additionally marked by shape where rows/panels are selected
  (leading `▸` marker), so selection survives monochrome and high contrast.
- Full keyboard operation is a requirement (`gui-shell` spec); pointer-only
  affordances (hover menus without keyboard path) are forbidden.
- High contrast: honor `prefers-contrast` / forced-colors mode — in
  forced-colors, rely on system colors and the symbol+word rule.
- In a composer, `Enter` sends and `Shift+Enter` adds a line. With a turn in
  flight `Enter` queues behind it: the key is pressed out of habit, and
  interrupting costs the turn's work. `Ctrl/Cmd+Enter` dispatches now and
  `Ctrl/Cmd+Shift+Enter` queues. An `Enter` that accepts an input-method
  composition sends nothing. Each control carries its key in a `kbd` beside its
  label, and with a turn in flight no control is named "Send"
  (`pulido-de-la-sesion`, 2026-12-18; it replaces the rule of
  `sesiones-en-la-barra`, where a bare `Enter` was a line break).
- The session's side panel has chords that work from anywhere in the session,
  the composer included: `Ctrl+Shift+D` Changes, `Ctrl+Shift+F` Files,
  `Ctrl+Shift+L` Log, and `Ctrl+Alt+B` shows and hides the panel (`Cmd` in
  place of `Ctrl` on macOS). A chord opens its tab and gives it the focus;
  pressed again with the focus in that tab it gives the focus back to the
  composer and closes nothing. A tab is closed with its `x` or with `Delete`
  on it. The `+` menu is walked with the arrows, `Enter` takes an entry and
  `Esc` closes it and returns the focus to the control. Inside the panel the
  shell's single-key shortcuts do not act, as they do not inside a field
  (`paneles-a-un-gesto`, 2026-12-24).
- In the person's terminal every key is the shell's, Esc, the digits, Tab,
  `Ctrl+K`, `Ctrl+P`, F10 and the panel's other chords included. Only two
  reach the shell of the application: `` Ctrl+` ``, which opens the terminal and,
  pressed with the focus in it, gives the focus back to the composer, and
  `Ctrl+Alt+B`, which hides the panel. `` Ctrl+` `` is the way out, so the focus is
  never trapped. Copy is `Ctrl+Shift+C` and paste `Ctrl+Shift+V`, `Cmd+C` and
  `Cmd+V` on macOS; `Ctrl+C` is the shell's interrupt. A link opens only with
  `Ctrl`+click, `Cmd`+click on macOS (`terminal-en-el-panel`, 2026-12-24).
- The terminal's focus ring is drawn around the whole terminal, 2 px of
  `--focus` inset by 2 px, while the focus is anywhere inside it, and never on
  the emulator's hidden keyboard surface.

## Motion

- Durations come from tokens, never from literals: `--dur-1` (120 ms,
  arrival), `--dur-2` (160 ms, state change), `--dur-pulse` (1.2 s, skeleton),
  `--dur-ambient` (2.4 s, the ambient ring) and `--dur-mark` (600 ms, the
  mark's outline, once), all with `--ease-out` except the ring's linear turn.
- Opacity/transform only, with one named exception: the mark's outline
  (class H) is drawn with `stroke-dashoffset`, which is paint and not layout.
  Never height, position or background color.
- `prefers-reduced-motion: reduce` suppresses every non-essential animation
  (spinners become static glyphs with a textual "working…" label). Each file
  that animates withdraws its own animation in its own reduced-motion branch;
  the global kill-switch in `app.css` is a backstop, not the design.
- Never animate the permission tray, a permission card, the notices, the
  signal banners or the sidebar: they arrive still. Opening, closing and
  resizing the session's side panel, and its `+` menu, change the layout at
  once.
- The terminal's cursor blinks as the emulator draws it, the one blink in the
  interface: a terminal whose cursor stands still reads as a program that
  stopped. Under `prefers-reduced-motion: reduce` it does not blink, and it
  stops the moment the preference changes. Nothing else in the terminal moves.

### Motion vocabulary

Every animation belongs to a class, and the named animations are a closed list
—`composer-wind`, `arrive`, `skeleton-pulse`, `mark-draw`— that
`desktop/tests/scenarios_shell.rs` enforces: a name outside it, a body that
animates anything else, a literal duration or a file without its reduced-motion
branch fails the build (`senales-de-vida`, 2026-09-26).

| Class | Where it applies | Duration | Without motion |
| --- | --- | --- | --- |
| A ambient | the composer ring; one per view | `--dur-ambient` | removed; the accent frame carries the state |
| B arrival | new transcript items (turns, system lines, empty turns — never a permission card) and the palette as it opens | `--dur-1` | appears at once |
| C state change | the glyph of a status badge when its state changes | `--dur-2` | changes at once |
| D skeleton | waiting for data, only past 150 ms; opacity pulse, never a sweeping gradient | `--dur-pulse` | still bars and the visible "loading…" text |
| E flow | streamed text arrives as it arrives, with no typing effect; a fixed, non-blinking cursor marks its edge | — | the same |
| F tools | reserved for `herramientas-a-la-vista` | — | — |
| G terminal | the TUI header spinner, braille with an ASCII twin of its own cycle, armed only while a session works | ~100 ms per frame | the ASCII twin |
| H brand | the mark's outline, drawn once in the welcome | `--dur-mark`, once | already drawn |
| I window | hidden until the interface exists, capped at 500 ms | — | the same |

Arrival does not apply to switching views: views mount by branch, several have
no single root to carry the class without breaking their height, and the tray
is one of them.

### Ambient working indicator

A class of its own, added because the rule above is about *transitions* and
this is not one (`compositor-que-trabaja`, 2026-08-09). An ambient indicator
says an agent is working right now, and it may run a slow loop — 2–3 s — for as
long as that is true. Its constraints, which are what keep it from becoming a
licence to animate:

- **One per view.** Two ambient loops on one screen are decoration, not signal.
- **Transform or opacity only, and never layout.** Nothing may move because
  something is working.
- **It runs only while an agent works**, and stops when the session is waiting
  on the user: waiting is not working, and an indicator that keeps moving while
  the agent is stopped lies about who has to act next.
- **Under `prefers-reduced-motion` it is removed, not frozen.** The global
  kill-switch shortens durations; it does not clear a painted background, so an
  animation left to it stays visible, stopped, in an arbitrary position — a
  state nobody designed and nobody asked to see. The indicator withdraws and
  its static equivalent, with a word, carries the state.

## Cross-webview CSS budget

Target engines: WebView2 (Chromium), WKWebView (Safari), WebKitGTK. Keep to
the conservative intersection: flexbox, grid, custom properties, `:focus-visible`,
`prefers-*` media queries. Avoid: `backdrop-filter` as a load-bearing effect,
subgrid, scroll-driven animations, exotic selectors. Fonts, images and styles
are bundled — the webview never loads remote content (CSP).

## Iconography and app icon

- Line icons, 1.5 px stroke, rounded terminals matching the mark's geometry;
  every icon that conveys state is paired with a visible or accessible label.
- App/launcher icon: `brand/meltemi-app-icon.svg` (512 px PNG export already
  in `brand/`); tray/taskbar monochrome variants use the mono marks.

## Internationalization

- ES and EN from day one; every visible string goes through the message
  catalog (lint-enforced). Layouts tolerate +30 % text expansion; no text
  baked into images; dates/numbers via `Intl` with the app locale.

// SPDX-License-Identifier: Apache-2.0
// The conversational fold (lanzador-conversacional design D4). Pure functions
// over the event log, so the grammar is testable without a window: node --test
// with Node's native type stripping, no test framework dependency.

import assert from "node:assert/strict";
import { test } from "node:test";
import { fold, openPermissions, type FoldEvent } from "../src/lib/conversation.ts";

let seq = 0;
function event(type: string, payload: unknown): FoldEvent {
  seq += 1;
  return { id: seq, ts: "2026-07-31T10:00:00Z", type, payload };
}

/** An ACP agent message chunk, the level 1/2 shape. */
function chunk(text: string): FoldEvent {
  return event("agent_update", {
    update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text } },
  });
}

test("Un turno se pliega de prompt a cierre", () => {
  const items = fold([
    event("prompt_sent", { text: "arregla el build" }),
    chunk("mirando "),
    chunk("el build…"),
    event("turn_completed", { stopReason: "completed" }),
  ]);

  assert.equal(items.length, 2);
  assert.equal(items[0].kind, "human");
  assert.equal(items[1].kind, "agent");
  if (items[0].kind !== "human" || items[1].kind !== "agent") return;
  assert.equal(items[0].text, "arregla el build");
  assert.equal(items[0].pending, false);
  // Chunks accumulate into one turn rather than one bubble per chunk.
  assert.deepEqual(items[1].parts, [{ kind: "text", text: "mirando el build…" }]);
  // The closing reason is shown, not swallowed.
  assert.equal(items[1].closed, true);
  assert.equal(items[1].stopReason, "completed");
});

test("La instruccion encolada se muestra pendiente hasta su prompt", () => {
  const queued = fold([event("instruction_queued", { instruction: "y corre los tests" })]);
  assert.equal(queued.length, 1);
  assert.equal(queued[0].kind === "human" && queued[0].pending, true);

  // When the queue drains, the very same bubble becomes the sent prompt: two
  // bubbles for one instruction would read as two instructions.
  const dispatched = fold([
    event("instruction_queued", { instruction: "y corre los tests" }),
    event("prompt_sent", { text: "y corre los tests" }),
  ]);
  assert.equal(dispatched.length, 1);
  assert.equal(dispatched[0].kind === "human" && dispatched[0].pending, false);
});

test("El pensamiento no se mezcla con la respuesta", () => {
  const items = fold([
    event("prompt_sent", { text: "hola" }),
    event("agent_update", {
      update: { sessionUpdate: "agent_thought_chunk", content: { type: "text", text: "dudo…" } },
    }),
    chunk("hola a ti"),
  ]);

  const turn = items[1];
  assert.equal(turn.kind, "agent");
  if (turn.kind !== "agent") return;
  assert.deepEqual(turn.parts, [
    { kind: "thought", text: "dudo…" },
    { kind: "text", text: "hola a ti" },
  ]);
});

test("Evento no clasificable cae a la vista, no al olvido", () => {
  const items = fold([
    event("prompt_sent", { text: "hola" }),
    // A type the fold has no grammar for.
    event("moon_phase_reported", { detail: "waxing" }),
    // And an `agent_update` whose shape it does not recognize: it must NOT be
    // swallowed into the prose, because folding what we do not understand into
    // the answer is inventing.
    event("agent_update", { update: { sessionUpdate: "something_new", weird: true } }),
  ]);

  assert.equal(items.length, 3);
  assert.equal(items[1].kind, "system");
  assert.equal(items[1].kind === "system" && items[1].type, "moon_phase_reported");
  assert.equal(items[2].kind, "system");
  assert.equal(items[2].kind === "system" && items[2].type, "agent_update");
});

test("Las tres formas de actualizacion del agente se leen como prosa", () => {
  // Level 1/2 (ACP), a level-3 line the daemon mapped, and a raw string for a
  // line it could not map: all three are the agent talking.
  const items = fold([
    chunk("uno "),
    event("agent_update", { update: { type: "text", text: "dos " } }),
    event("agent_update", { update: "tres" }),
  ]);

  assert.equal(items.length, 1);
  assert.equal(items[0].kind, "agent");
  assert.equal(items[0].kind === "agent" && items[0].parts.length, 1);
  assert.equal(
    items[0].kind === "agent" && items[0].parts[0].kind === "text" && items[0].parts[0].text,
    "uno dos tres",
  );
});

test("Una llamada a herramienta se actualiza en su sitio", () => {
  const items = fold([
    event("agent_update", {
      update: { sessionUpdate: "tool_call", toolCallId: "t1", title: "grep", status: "pending" },
    }),
    event("agent_update", {
      update: { sessionUpdate: "tool_call_update", toolCallId: "t1", status: "completed" },
    }),
  ]);

  const turn = items[0];
  assert.equal(turn.kind, "agent");
  if (turn.kind !== "agent") return;
  assert.equal(turn.parts.length, 1);
  assert.deepEqual(turn.parts[0], {
    kind: "tool",
    toolCallId: "t1",
    title: "grep",
    status: "completed",
  });
});

test("Una peticion de permiso se pliega a tarjeta y su decision la resuelve", () => {
  const items = fold([
    event("permission_requested", {
      request: {
        toolCall: { toolCallId: "c1", title: "write src/main.rs" },
        options: [{ optionId: "allow", name: "Allow" }],
      },
    }),
    event("permission_decided", {
      outcome: { outcome: "selected", optionId: "allow" },
      decidedBy: "client",
      denied: false,
    }),
  ]);

  assert.equal(items.length, 1);
  const card = items[0];
  assert.equal(card.kind, "permission");
  if (card.kind !== "permission") return;
  assert.equal(card.title, "write src/main.rs");
  assert.deepEqual(card.decided, { by: "client", denied: false, rule: null });
});

test("El conmutador no pierde nada", () => {
  // The property the switch rests on: the conversation accounts for EVERY event
  // handed in, exactly once. The operator log renders them one to one, so if
  // this holds the two readings show the same set and the counter is the same
  // number in both.
  const feed = [
    event("session_started", { sessionId: "s1" }),
    event("agent_resolved", { binary: "mock-agent" }),
    event("prompt_sent", { text: "hola" }),
    event("agent_update", {
      update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "hey" } },
    }),
    event("permission_requested", { request: { toolCall: { title: "rm -rf" }, options: [] } }),
    event("permission_decided", { outcome: {}, decidedBy: "timeout", denied: true }),
    event("usage_reported", { source: "official" }),
    event("turn_completed", { stopReason: "completed" }),
    event("session_ended", {}),
  ];

  const accounted = fold(feed).flatMap((item) => item.eventIds);
  assert.equal(accounted.length, feed.length, "every event is accounted for exactly once");
  assert.deepEqual(
    [...accounted].sort((a, b) => a - b),
    feed.map((one) => one.id),
    "and they are the very events handed in, none invented",
  );
});

test("Conmutar entre conversación y log de operador", () => {
  // Ordering is the other half of "nothing is lost": the reading is in arrival
  // order, so switching lenses never reorders the session's history.
  const feed = [
    event("prompt_sent", { text: "uno" }),
    event("mystery_event", { detail: "?" }),
    event("prompt_sent", { text: "dos" }),
  ];
  const ids = fold(feed).flatMap((item) => item.eventIds);
  assert.deepEqual(ids, feed.map((one) => one.id));
});

test("El turno vacío se lee en la conversación", () => {
  // As the daemon logs it (turno-vacio-es-error): the prompt, what describes
  // the session, the verdict, and the close that keeps the agent's reason.
  const items = fold([
    event("prompt_sent", { text: "arregla el build" }),
    event("agent_update", {
      update: { sessionUpdate: "available_commands_update", availableCommands: [] },
    }),
    event("turn_empty", { stopReason: "completed" }),
    event("turn_completed", { stopReason: "completed" }),
  ]);
  const empty = items.filter((item) => item.kind === "empty");
  assert.equal(empty.length, 1, "the verdict is its own item");
  if (empty[0].kind !== "empty") return;
  assert.equal(empty[0].stopReason, "completed");
  assert.equal(
    items.some((item) => item.kind === "system" && item.type === "turn_empty"),
    false,
    "and not a neutral system line",
  );
  // Nothing is dropped: every event is accounted for exactly once.
  const accounted = items.flatMap((item) => item.eventIds).sort((a, b) => a - b);
  assert.equal(new Set(accounted).size, 4);
});

test("La conversación dice la palanca rehusada", () => {
  // As the daemon logs a lever refused at open (modelo-por-opcion-anunciada):
  // what the agent announced, the refusal, and the session's own ending — and
  // no prompt, because none went out.
  const values = Array.from({ length: 25 }, (_, n) => `provider/model-${n}`);
  const items = fold([
    event("config_options_announced", { options: [] }),
    event("lever_refused", {
      lever: "model",
      requested: "ollama/qwen",
      reason: "not_a_value",
      values,
      more: 292,
    }),
    event("session_ended", { reason: "lever_refused" }),
  ]);
  const refused = items.filter((item) => item.kind === "lever");
  assert.equal(refused.length, 1, "the refusal is its own item");
  if (refused[0].kind !== "lever") return;
  assert.equal(refused[0].lever, "model");
  assert.equal(refused[0].requested, "ollama/qwen");
  assert.equal(refused[0].reason, "not_a_value");
  // Bounded to twenty, and the rest counted: five over the list, plus what the
  // daemon already left out.
  assert.equal(refused[0].announced.length, 20);
  assert.equal(refused[0].more, 297);
  assert.equal(
    items.some((item) => item.kind === "human"),
    false,
    "no prompt went out, so none is shown",
  );
  // The ending is a pause, said by the view in words: nothing ends, the
  // conversation pauses (conversacion-que-continua D3).
  const ended = items.find((item) => item.kind === "pause");
  assert.ok(ended && ended.kind === "pause" && ended.reason === "start_failed",
    "the ending is its own line, a pause whose agent did not start");
  // Nothing is dropped: every event is accounted for exactly once.
  const accounted = items.flatMap((item) => item.eventIds).sort((a, b) => a - b);
  assert.equal(new Set(accounted).size, 3);

  // Options stand in for values when that is what the agent named.
  const twins = fold([
    event("lever_refused", {
      lever: "model",
      requested: "slow",
      reason: "ambiguous",
      options: [
        { id: "model", name: "Model", category: "model" },
        { id: "model-backup", name: "Backup", category: "model" },
      ],
    }),
  ]);
  if (twins[0].kind !== "lever") return assert.fail("a lever item");
  assert.deepEqual(twins[0].announced, ["model (Model)", "model-backup (Backup)"]);
});

test("Un turno con salida no muestra el aviso", () => {
  const items = fold([
    event("prompt_sent", { text: "arregla el build" }),
    chunk("listo"),
    event("turn_completed", { stopReason: "completed" }),
  ]);
  assert.equal(
    items.some((item) => item.kind === "empty"),
    false,
  );
});

// ---- conversacion-en-calma --------------------------------------------------

const call = (toolCallId: string, title: string) =>
  event("agent_update", {
    update: { sessionUpdate: "tool_call", toolCallId, title, status: "in_progress" },
  });
const finished = (toolCallId: string, status = "completed", content?: unknown) =>
  event("agent_update", {
    update: { sessionUpdate: "tool_call_update", toolCallId, status, content },
  });
const asks = (toolCallId: string, title: string) =>
  event("permission_requested", {
    request: { toolCall: { toolCallId, title }, options: [{ optionId: "once", name: "Once" }] },
  });
const byRule = () =>
  event("permission_decided", {
    outcome: { outcome: "selected", optionId: "once" },
    decidedBy: "rule",
    denied: false,
    rule: { effect: "allow", tool: "read", pathPrefix: "docs", scope: "project" },
  });

function accountsFor(feed: FoldEvent[]) {
  const accounted = fold(feed).flatMap((item) => item.eventIds);
  assert.deepEqual(
    [...accounted].sort((a, b) => a - b),
    feed.map((one) => one.id),
    "every event comes out once, and none is invented",
  );
}

test("Una herramienta con permiso sigue siendo una fila", () => {
  // The order a real session logs: the call, its permission, the next call before
  // the first one ends, and the ends by id alone.
  const feed = [
    event("prompt_sent", { text: "revisa el diagrama" }),
    call("t1", "Read: docs/a.md"),
    asks("t1", "Read: docs/a.md"),
    byRule(),
    call("t2", "ToolSearch"),
    finished("t1"),
    asks("t2", "ToolSearch"),
    byRule(),
    finished("t2"),
    chunk("listo"),
    event("turn_completed", { stopReason: "completed" }),
  ];
  const items = fold(feed);
  assert.deepEqual(
    items.map((item) => item.kind),
    ["human", "agent"],
    "one turn, not one piece per permission",
  );
  const turn = items[1];
  if (turn.kind !== "agent") return;
  assert.deepEqual(
    turn.parts.map((part) => (part.kind === "tool" ? [part.title, part.status] : part.kind)),
    [["Read: docs/a.md", "completed"], ["ToolSearch", "completed"], "text"],
  );
  assert.equal(turn.stopReason, "completed");
  accountsFor(feed);
});

test("Un permiso decidido por una regla ocupa una linea", () => {
  const items = fold([call("t1", "Read: docs/a.md"), asks("t1", "Read: docs/a.md"), byRule()]);
  assert.equal(items.length, 1);
  const tool = items[0].kind === "agent" ? items[0].parts[0] : null;
  assert.deepEqual(tool?.kind === "tool" && tool.permission?.decided, {
    by: "rule",
    denied: false,
    rule: { scope: "project", tool: "read", commandPrefix: null, pathPrefix: "docs" },
  });
  assert.equal(openPermissions(items).length, 0);
});

test("the rule made with a decision is read with it, recorded before or after", () => {
  const rule = { effect: "allow", scope: "session", tool: "edit", pathPrefix: "notes/" };
  const added = (saved = true) => event("permission_rule_added", { rule, requestId: "r", saved });
  const decided = () => event("permission_decided", { decidedBy: "client", denied: false });
  for (const order of [[added, decided], [decided, added]]) {
    const feed = [call("t1", "Edit: notes/a.md"), asks("t1", "Edit: notes/a.md"),
      ...order.map((next) => next())];
    const items = fold(feed);
    assert.equal(items.length, 1, "it draws no line of its own");
    const tool = items[0].kind === "agent" ? items[0].parts[0] : null;
    const made = tool?.kind === "tool" ? tool.permission?.made : null;
    assert.equal(made?.pathPrefix, "notes/");
    assert.equal(made?.scope, "session");
    accountsFor(feed);
  }
  // One that was lost is worth a line.
  const lost = fold([call("t1", "Edit: a"), asks("t1", "Edit: a"), decided(), added(false)]);
  assert.ok(lost.some((item) => item.kind === "system" && item.type === "permission_rule_added"));
});

test("Un permiso pendiente ofrece sus opciones", () => {
  const attached = fold([call("t1", "Edit: a.md"), asks("t1", "Edit: a.md")]);
  assert.deepEqual(openPermissions(attached).map((one) => one.options), [
    [{ optionId: "once", name: "Once" }],
  ]);
  // With no call in view it stands on its own, where it was asked.
  const alone = fold([chunk("voy a "), asks("unseen", "Edit: a.md")]);
  assert.deepEqual(alone.map((item) => item.kind), ["agent", "permission"]);
  assert.equal(openPermissions(alone).length, 1);
});

test("El fallo dice su motivo", () => {
  const items = fold([
    call("t1", "Bash: rm -rf /"),
    finished("t1", "failed", [{ type: "content", content: { type: "text", text: "denied by\nrule" } }]),
  ]);
  const tool = items[0].kind === "agent" ? items[0].parts[0] : null;
  assert.equal(tool?.kind === "tool" && tool.reason, "denied by rule");
});

test("Un id repetido en otro turno es otra llamada", () => {
  const feed = [
    event("prompt_sent", { text: "uno" }),
    call("t1", "Read: a.md"),
    finished("t1"),
    event("turn_completed", { stopReason: "completed" }),
    event("prompt_sent", { text: "dos" }),
    call("t1", "Read: b.md"),
    finished("t1", "failed"),
  ];
  const tools = fold(feed).flatMap((item) => (item.kind === "agent" ? item.parts : []));
  assert.deepEqual(
    tools.map((part) => part.kind === "tool" && [part.title, part.status]),
    [["Read: a.md", "completed"], ["Read: b.md", "failed"]],
  );
  accountsFor(feed);
});

test("La apertura de la sesion ocupa una linea", () => {
  const feed = [
    event("session_started", { sessionId: "s1" }),
    event("agent_resolved", { binary: "agent" }),
    event("checkpoint_created", { gitRef: "refs/x" }),
    event("agent_process", { pid: 1 }),
    event("prompt_sent", { text: "hola" }),
    chunk("uno "),
    // What the agent says about itself mid-turn does not cut the turn.
    event("agent_update", { update: { sessionUpdate: "usage_update", used: 1, size: 2 } }),
    chunk("dos"),
    event("error", { kind: "x", detail: "boom" }),
  ];
  const items = fold(feed);
  assert.deepEqual(
    items.map((item) => item.kind),
    ["facts", "system", "human", "agent", "failure"],
  );
  assert.equal(items[0].kind === "facts" && items[0].lines.length, 4);
  assert.deepEqual(items[3].kind === "agent" && items[3].parts, [{ kind: "text", text: "uno dos" }]);
  accountsFor(feed);
});

test("Un error nunca se pliega", () => {
  const items = fold([
    event("session_started", {}),
    event("mcp_not_delivered", { reason: "no support" }),
    event("error", { detail: "boom" }),
    event("session_ended", { reason: "completed" }),
  ]);
  assert.deepEqual(
    items.map((item) => (item.kind === "system" ? item.type : item.kind)),
    ["facts", "mcp_not_delivered", "failure", "pause"],
  );
});

test("El cierre alcanza al turno que una tarjeta partio", () => {
  const feed = [
    event("prompt_sent", { text: "hola" }),
    chunk("voy"),
    asks("unseen", "rm"),
    byRule(),
    chunk("hecho"),
    event("turn_completed", { stopReason: "completed" }),
  ];
  const turns = fold(feed).filter((item) => item.kind === "agent");
  assert.deepEqual(
    turns.map((turn) => turn.kind === "agent" && [turn.closed, turn.stopReason]),
    [[true, null], [true, "completed"]],
  );
  accountsFor(feed);
});

// Scenario: Pensar sin texto no pinta líneas
test("a fragment with nothing in it is counted and draws nothing", () => {
  const thought = (text: string) =>
    event("agent_update", {
      update: { sessionUpdate: "agent_thought_chunk", content: { type: "text", text } },
    });
  // The order of the owner's recording: the agent thinks in silence before it
  // calls a tool, and again before it answers.
  const feed = [
    event("prompt_sent", { text: "Crea 3 agentes" }),
    thought(""),
    thought(""),
    event("agent_update", {
      update: { sessionUpdate: "tool_call", toolCallId: "t1", title: "Glob: *.md", status: "in_progress" },
    }),
    thought(""),
    event("permission_requested", {
      request: { toolCall: { toolCallId: "t1", title: "Glob: *.md" }, options: [] },
    }),
    event("permission_decided", { decidedBy: "client", denied: false }),
    thought(""),
    chunk("uno"),
    chunk("\n\n"),
    chunk("dos"),
  ];
  const items = fold(feed);

  assert.deepEqual(items.map((item) => item.kind), ["human", "agent"], "no line of its own");
  const turn = items[1];
  if (turn.kind !== "agent") return;
  assert.deepEqual(turn.parts.map((part) => part.kind), ["tool", "text"], "and no split turn");
  assert.ok(turn.parts[0].kind === "tool" && turn.parts[0].permission?.decided);
  assert.ok(
    turn.parts[1].kind === "text" && turn.parts[1].text === "uno\n\ndos",
    "a break between two fragments belongs to the prose",
  );
  assert.deepEqual(
    items.flatMap((item) => item.eventIds).sort((a, b) => a - b),
    feed.map((one) => one.id),
    "every event is still accounted for, once",
  );
});

test("silence before the first word leaves the wait as it was", () => {
  const items = fold([
    event("prompt_sent", { text: "hola" }),
    event("agent_update", {
      update: { sessionUpdate: "agent_thought_chunk", content: { type: "text", text: "" } },
    }),
  ]);
  assert.deepEqual(items.map((item) => item.kind), ["human"]);
});

test("a fragment that is not text is told by what it is, without its content", () => {
  const [, line] = fold([
    event("prompt_sent", { text: "hola" }),
    event("agent_update", {
      update: { sessionUpdate: "agent_message_chunk", content: { type: "image", data: "iVBORw0KGgo=" } },
    }),
  ]);
  assert.ok(line.kind === "system" && line.text === "image");
});

// paneles-a-un-gesto D4: a tool row names the file it acts on, so that the
// person can read it beside the conversation.
test("Una llamada a herramienta conserva el archivo sobre el que actúa", () => {
  const items = fold([
    event("agent_update", {
      update: {
        sessionUpdate: "tool_call",
        toolCallId: "t1",
        title: "Edit: /work/shop/src/cart/total.ts",
        status: "in_progress",
        locations: [{ path: "/work/shop/src/cart/total.ts", line: 12 }, { path: "/work/shop/b.ts" }],
      },
    }),
    // The update that says how it ended says nothing of where: it is kept.
    event("agent_update", {
      update: { sessionUpdate: "tool_call_update", toolCallId: "t1", status: "completed" },
    }),
    // A call that names no place has none, and none is guessed from its title.
    event("agent_update", {
      update: { sessionUpdate: "tool_call", toolCallId: "t2", title: "Bash: npm test", status: "completed" },
    }),
    event("agent_update", {
      update: { sessionUpdate: "tool_call", toolCallId: "t3", title: "Read", status: "completed", locations: [{}, "x"] },
    }),
  ]);
  const turn = items[0];
  assert.equal(turn.kind, "agent");
  if (turn.kind !== "agent") return;
  const [first, second, third] = turn.parts;
  assert.equal(first.kind === "tool" && first.path, "/work/shop/src/cart/total.ts");
  assert.equal(first.kind === "tool" && first.status, "completed");
  assert.equal(second.kind === "tool" && "path" in second, false);
  assert.equal(third.kind === "tool" && "path" in third, false);
});

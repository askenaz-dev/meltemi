// SPDX-License-Identifier: Apache-2.0
// The fold that turns a session's event log into a conversation
// (lanzador-conversacional design D4). It is a READING of the log and never a
// second source: every event handed in comes out somewhere — as a turn, as a
// card, or as a neutral system line in its own position — and nothing is
// invented that the log does not carry.

import type { DecidingRule } from "./event-words.ts";
import { failureOf, phaseOf, type Failure, type FailurePhase } from "./failure-words.ts";
import { continuityOf, pauseOfEnding, type Continuity, type PauseReason } from "./pause-words.ts";

/** One event of the transcript, as the surface holds it. */
export interface FoldEvent {
  id: number;
  ts: string;
  type: string;
  payload: unknown;
}

export interface AgentText {
  kind: "text";
  text: string;
}
export interface AgentThought {
  kind: "thought";
  text: string;
}
export interface AgentTool {
  kind: "tool";
  toolCallId: string;
  title: string;
  status: string | null;
  /** Why it failed, in the agent's words, when it failed and said so. */
  reason?: string;
  /** The file it acts on, when the agent said where: the first of the call's
      locations, as the agent wrote it. */
  path?: string;
  /** The permission this call asked for, read with it and not apart. */
  permission?: Permission;
}
export interface AgentPlan {
  kind: "plan";
  entries: string[];
}

export type AgentPart = AgentText | AgentThought | AgentTool | AgentPlan;

/**
 * Every item carries the ids of the events it accounts for, so "the reading
 * omits nothing" is a property that can be checked rather than promised: the
 * union of these is exactly the set of events handed in, each exactly once.
 */
interface Accounted {
  eventIds: number[];
}

export interface HumanTurn extends Accounted {
  kind: "human";
  id: number;
  ts: string;
  text: string;
  /** Queued and not yet dispatched: shown as pending, never as attended. */
  pending: boolean;
  /** The id the log gave the instruction when it was accepted. */
  instructionId?: string;
  /**
   * Accepted and never sent: its stretch ended first, and the reason is the
   * pause that ending left (conversacion-que-continua D6). Nothing sends it on
   * its own.
   */
  unsent?: { reason: PauseReason };
  /** The hand-off report that travelled at the head of its prompt (D9). */
  handoff?: string;
}

/**
 * A stretch failed: said by the class and the phase the daemon recorded, with
 * the agent's own text kept apart (conversacion-que-continua D7).
 */
export interface FailureItem extends Accounted {
  kind: "failure";
  id: number;
  ts: string;
  failure: Failure;
}

/**
 * Where a stretch ended and the conversation paused, and how the next one
 * continued it, when one did. Drawn from the `session_ended` of one stretch and
 * the `session_started` of the next; the log has no line of its own for it
 * (conversacion-que-continua D2).
 */
export interface PauseItem extends Accounted {
  kind: "pause";
  id: number;
  ts: string;
  /** When it paused. */
  since: string;
  reason: PauseReason;
  /** A crash that took a turn in flight with it. */
  lostTurn: boolean;
  /** For a wait that ran out: how long it waited, as the log says. */
  idleMinutes: number | null;
  /** The stretch that continued it, when one did. */
  continued: {
    ts: string;
    continuity: Continuity | null;
    model: string | null;
    effort: string | null;
  } | null;
}

export interface AgentTurn extends Accounted {
  kind: "agent";
  id: number;
  ts: string;
  parts: AgentPart[];
  /** The stop reason of `turn_completed`, shown rather than swallowed. */
  stopReason: string | null;
  closed: boolean;
}

export interface Permission {
  id: number;
  /** What the agent asked to do, in the tool call's own words. */
  title: string;
  options: { optionId: string; name: string; kind?: string }[];
  /** Filled by a later `permission_decided`; until then the card is live. */
  decided: { by: string; denied: boolean | null; rule: DecidingRule | null } | null;
  /** The rule the person made while deciding it. */
  made?: DecidingRule;
}

/** A permission with no tool call in view to be read with. */
export interface PermissionCard extends Accounted, Permission {
  kind: "permission";
  ts: string;
}

export interface SystemLine extends Accounted {
  kind: "system";
  id: number;
  ts: string;
  type: string;
  text: string;
  payload: unknown;
}

/**
 * What describes the session rather than happens in it: which binary, which
 * process, which servers, what the agent announces about itself. One item
 * gathers them, so none of them splits a turn (conversacion-en-calma D3).
 */
export interface SessionFacts extends Accounted {
  kind: "facts";
  id: number;
  ts: string;
  lines: SystemLine[];
}

/**
 * A turn the agent closed as finished having said and done nothing
 * (turno-vacio-es-error design D5). Its own item, not a neutral system line:
 * the conversation says it as a state of the turn, with a word and a remedy.
 */
export interface EmptyTurn extends Accounted {
  kind: "empty";
  id: number;
  ts: string;
  /** The stop reason the agent reported, which the verdict never changes. */
  stopReason: string | null;
}

/**
 * A lever refused as the session opened, before any prompt
 * (modelo-por-opcion-anunciada design D4). Its own item, like the empty turn:
 * the conversation says it in words — the lever, what was asked, why, and what
 * the agent announced or left — and never as the contract's identifiers.
 */
export interface LeverRefused extends Accounted {
  kind: "lever";
  id: number;
  ts: string;
  /** `model` or `effort`, as the contract names them. */
  lever: string;
  /** What was asked for, verbatim. */
  requested: string;
  /** The contract's reason; the surface puts it in words. */
  reason: string;
  /** What the agent announced for it — its values, else its options by id —
   *  at most {@link LEVER_LISTED}. */
  announced: string[];
  /** How many more it announced than are listed. */
  more: number;
  /** What the agent left instead: the value it kept, or the mode it moved to. */
  left: string | null;
}

/** How many announced values or options a refused lever lists. */
export const LEVER_LISTED = 20;

export type ConversationItem =
  | HumanTurn
  | AgentTurn
  | PermissionCard
  | EmptyTurn
  | LeverRefused
  | SessionFacts
  | FailureItem
  | PauseItem
  | SystemLine;

/**
 * Whether an instruction that was not sent may still be sent again: nothing
 * was sent after it (conversacion-que-continua D6). An older one is history.
 */
export function canResend(items: ConversationItem[], item: HumanTurn): boolean {
  if (!item.unsent) return false;
  const at = items.indexOf(item);
  if (at < 0) return false;
  return !items
    .slice(at + 1)
    .some((later) => later.kind === "human" && !later.pending && !later.unsent);
}

/** The events that close an agent turn. `turn_completed` carries its reason. */
const CLOSERS = new Set(["turn_completed", "session_cancelled", "session_ended", "error"]);

/** Events that are facts of the session. Never an error, an ending, something
 *  not delivered, a restore point, or a type nobody knows. */
const FACTS = new Set([
  "session_started",
  "agent_resolved",
  "agent_process",
  "mcp_injected",
  "config_options_announced",
  "levers_applied",
]);

/** The same, among what an agent says about itself through `agent_update`. */
const FACT_UPDATES = new Set([
  "session_info_update",
  "available_commands_update",
  "config_option_update",
  "current_mode_update",
  "usage_update",
]);

function record(value: unknown): Record<string, unknown> {
  return value && typeof value === "object" ? (value as Record<string, unknown>) : {};
}

function str(value: unknown): string | null {
  return typeof value === "string" && value.trim() !== "" ? value : null;
}

/** A short, flat rendering of any payload, for the neutral system line. */
export function flatten(payload: unknown): string {
  if (payload === undefined || payload === null) return "";
  if (typeof payload !== "object") return String(payload);
  const fields = record(payload);
  for (const key of ["text", "message", "instruction", "detail", "reason", "title", "file"]) {
    const value = str(fields[key]);
    if (value) return value.replaceAll(/\s+/g, " ").trim();
  }
  return JSON.stringify(payload);
}

/** The first words of a tool call's content, flat. */
function saidText(content: unknown): string | null {
  for (const block of Array.isArray(content) ? content : []) {
    const said = str(record(record(block).content).text);
    if (said) return said.replaceAll(/\s+/g, " ").trim();
  }
  return null;
}

function ruleOf(value: unknown): DecidingRule | null {
  if (!value) return null;
  const rule = record(value);
  return {
    scope: str(rule.scope),
    tool: str(rule.tool),
    commandPrefix: str(rule.commandPrefix),
    pathPrefix: str(rule.pathPrefix),
  };
}

/** Every permission still waiting for a decision, in order. */
export function openPermissions(items: ConversationItem[]): Permission[] {
  return items.flatMap((item) => {
    if (item.kind === "permission") return item.decided ? [] : [item];
    if (item.kind !== "agent") return [];
    return item.parts.flatMap((part) =>
      part.kind === "tool" && part.permission && !part.permission.decided ? [part.permission] : [],
    );
  });
}

/**
 * Classifies one `agent_update`. The three shapes the contract can deliver are
 * all handled: an ACP update (level 1/2), a level-3 line the daemon mapped to
 * `{type: "text" | "message"}`, and a raw string for a line it could not map.
 * Anything else returns null and is rendered in place as a system line —
 * folding an update we do not understand into the prose would be inventing.
 */
export function classifyUpdate(payload: unknown): AgentPart | null {
  const update = record(payload).update;
  if (typeof update === "string") {
    return update.trim() ? { kind: "text", text: update } : null;
  }
  const fields = record(update);

  const sessionUpdate = str(fields.sessionUpdate);
  if (sessionUpdate === "agent_message_chunk" || sessionUpdate === "agent_thought_chunk") {
    const content = record(fields.content);
    if (str(content.type) !== "text") return null;
    const text = str(content.text);
    if (!text) return null;
    return sessionUpdate === "agent_thought_chunk"
      ? { kind: "thought", text }
      : { kind: "text", text };
  }
  if (sessionUpdate === "tool_call" || sessionUpdate === "tool_call_update") {
    const id = str(fields.toolCallId) ?? "";
    // NOT defaulted to the id: an update that carries only a status must not
    // overwrite the title the opening call gave, and it would if the id stood
    // in for a missing title.
    const title = str(fields.title) ?? str(fields.kind) ?? "";
    if (!id && !title) return null;
    const status = str(fields.status);
    const tool: AgentTool = { kind: "tool", toolCallId: id || title, title, status };
    const reason = status === "failed" ? saidText(fields.content) : null;
    if (reason) tool.reason = reason;
    const locations = Array.isArray(fields.locations) ? fields.locations : [];
    const path = str(record(locations[0]).path);
    if (path) tool.path = path;
    return tool;
  }
  if (sessionUpdate === "plan") {
    const entries = Array.isArray(fields.entries) ? fields.entries : [];
    return {
      kind: "plan",
      entries: entries.map((entry) => str(record(entry).content) ?? flatten(entry)),
    };
  }

  // The level-3 dialect: `map_headless_line` delivers `{type, ...}` prose.
  const mapped = str(fields.type);
  if (mapped === "text" || mapped === "message") {
    const text = str(fields.text) ?? str(fields.message);
    return text ? { kind: "text", text } : null;
  }
  return null;
}

/**
 * A fragment the agent sent with nothing written in it: an empty thought, or a
 * line break on its own. Known, and with nothing to say — which is not the same
 * as not being understood, the case that keeps its line (pulido-de-la-sesion D4).
 */
function blankChunk(payload: unknown): AgentText | AgentThought | null {
  const fields = record(record(payload).update);
  const kind =
    fields.sessionUpdate === "agent_message_chunk"
      ? "text"
      : fields.sessionUpdate === "agent_thought_chunk"
        ? "thought"
        : null;
  const content = record(fields.content);
  if (!kind || content.type !== "text" || typeof content.text !== "string") return null;
  return content.text.trim() === "" ? { kind, text: content.text } : null;
}

/** Folds the transcript into a conversation. Nothing handed in is dropped. */
export function fold(events: FoldEvent[]): ConversationItem[] {
  const items: ConversationItem[] = [];
  let open: AgentTurn | null = null;
  let facts: SessionFacts | null = null;
  // One call is one row for as long as the session lasts, whatever came between
  // its announcement and its end.
  const tools = new Map<string, { part: AgentTool; turn: AgentTurn }>();
  const undecided: { permission: Permission; owner: Accounted }[] = [];
  // The last one decided: the rule made with a decision is recorded just before
  // or just after it.
  let settled: { permission: Permission; owner: Accounted } | null = null;
  /** The agent's turns since the last instruction: what a close closes. */
  let since: AgentTurn[] = [];
  // What the thread knows of the stretch it is reading, to place its ending the
  // way the daemon does (conversacion-que-continua D3).
  let started = false;
  let prompts = 0;
  let promptOpen = false;
  let lastPhase: FailurePhase | null = null;
  let lastTs: string | null = null;
  let lastActivity: string | null = null;
  /** The pause the last ending left, until a stretch continues it. */
  let pause: PauseItem | null = null;

  /** A new stretch begins: what was open in the last one is over. */
  const stretch = () => {
    for (const turn of since) turn.closed = true;
    since = [];
    open = null;
    facts = null;
    prompts = 0;
    promptOpen = false;
    lastPhase = null;
    pause = null;
  };

  /** The instruction an event names, else one from before ids by its text. */
  const instruction = (id: string | null, text: string | null): HumanTurn | undefined =>
    (id
      ? items.find((item) => item.kind === "human" && item.instructionId === id)
      : items.find(
          (item) =>
            item.kind === "human" && item.pending && !item.instructionId && item.text === text,
        )) as HumanTurn | undefined;

  const line = (event: FoldEvent): SystemLine => ({
    kind: "system",
    id: event.id,
    ts: event.ts,
    type: event.type,
    text: flatten(event.payload),
    payload: event.payload,
    eventIds: [event.id],
  });

  const system = (event: FoldEvent) => {
    open = null;
    items.push(line(event));
  };

  const begin = (event: FoldEvent): AgentTurn => {
    const turn: AgentTurn = {
      kind: "agent",
      id: event.id,
      ts: event.ts,
      parts: [],
      stopReason: null,
      closed: false,
      eventIds: [],
    };
    items.push(turn);
    since.push(turn);
    return turn;
  };

  for (const event of events) {
    const payload = record(event.payload);
    const previousTs = lastTs;
    lastTs = event.ts || lastTs;
    if (event.type !== "session_ended" && event.type !== "instruction_unsent") {
      lastActivity = event.ts || lastActivity;
    }

    if (event.type === "session_started" && started) {
      // A later stretch of the same conversation. Its separator says how it
      // continued; a stretch that never recorded its end left with the daemon.
      if (!pause) {
        pause = {
          kind: "pause",
          id: event.id,
          ts: event.ts,
          since: previousTs ?? event.ts,
          reason: "daemon_crashed",
          lostTurn: promptOpen,
          idleMinutes: null,
          continued: null,
          eventIds: [],
        };
        items.push(pause);
      }
      pause.continued = {
        ts: event.ts,
        continuity: continuityOf(payload),
        model: str(payload.model),
        effort: str(payload.effort),
      };
      pause.eventIds.push(event.id);
      stretch();
      continue;
    }
    if (event.type === "session_started") started = true;

    const said = str(record(payload.update).sessionUpdate);
    if (FACTS.has(event.type) || (event.type === "agent_update" && said && FACT_UPDATES.has(said))) {
      if (!facts) {
        facts = { kind: "facts", id: event.id, ts: event.ts, lines: [], eventIds: [] };
        items.push(facts);
      }
      // What the agent says about itself is named by what it says.
      facts.lines.push(
        event.type === "agent_update" && said
          ? { ...line(event), type: said, payload: payload.update }
          : line(event),
      );
      facts.eventIds.push(event.id);
      continue;
    }

    if (event.type === "instruction_queued") {
      open = null;
      const human: HumanTurn = {
        kind: "human",
        id: event.id,
        ts: event.ts,
        text: str(payload.instruction) ?? "",
        pending: true,
        eventIds: [event.id],
      };
      const id = str(payload.id);
      if (id) human.instructionId = id;
      const handoff = str(payload.handoff);
      if (handoff) human.handoff = handoff;
      items.push(human);
      continue;
    }

    if (event.type === "instruction_unsent") {
      // Accepted, and the stretch ended before it went out: it stays where it
      // was written, said as not sent, never as queued (D6).
      const unsent = { reason: pauseOfEnding(str(payload.reason), lastPhase, prompts) };
      const known = instruction(str(payload.id), str(payload.instruction));
      if (known) {
        known.pending = false;
        known.unsent = unsent;
        known.eventIds.push(event.id);
        continue;
      }
      open = null;
      items.push({
        kind: "human",
        id: event.id,
        ts: event.ts,
        text: str(payload.instruction) ?? "",
        pending: false,
        unsent,
        eventIds: [event.id],
      });
      continue;
    }

    if (event.type === "prompt_sent") {
      open = null;
      since = [];
      prompts += 1;
      promptOpen = true;
      const text = str(payload.text) ?? "";
      // A queued instruction that now became the prompt resolves in place. The
      // prompt names its instruction: what went out carries expanded
      // references and notes, so it is not what was written (D6). Only a log
      // from before the names is paired by its text.
      const queued = instruction(str(payload.instructionId), text);
      if (queued && queued.pending) {
        queued.pending = false;
        queued.eventIds.push(event.id);
        continue;
      }
      items.push({
        kind: "human",
        id: event.id,
        ts: event.ts,
        text,
        pending: false,
        eventIds: [event.id],
      });
      continue;
    }

    if (event.type === "agent_update") {
      const blank = blankChunk(event.payload);
      if (blank) {
        // It splits nothing and draws nothing. A break between two fragments of
        // the same prose is part of the prose; anywhere else it is only counted,
        // on the item it came after, so the wait for the first words goes on.
        const last = open?.parts[open.parts.length - 1];
        if (last && last.kind === blank.kind) last.text += blank.text;
        if (!open && items.length === 0) open = begin(event);
        (open ?? items[items.length - 1]).eventIds.push(event.id);
        continue;
      }
      const part = classifyUpdate(event.payload);
      if (!part) {
        system(event);
        // A fragment that is not text — an image, say — is told by what it is.
        // Its content is for the log.
        if (said === "agent_message_chunk" || said === "agent_thought_chunk") {
          const brought = record(record(payload.update).content);
          (items[items.length - 1] as SystemLine).text = str(brought.type) ?? "";
        }
        continue;
      }
      if (part.kind === "tool") {
        const known = tools.get(part.toolCallId);
        // A call announced again under an id of an earlier turn is another call:
        // agents reuse them.
        if (known && (said !== "tool_call" || known.turn === open)) {
          known.part.title = part.title || known.part.title;
          known.part.status = part.status ?? known.part.status;
          if (part.reason) known.part.reason = part.reason;
          // An update that only says how it ended keeps where it acts.
          if (part.path) known.part.path = part.path;
          known.turn.eventIds.push(event.id);
          continue;
        }
      }
      open ??= begin(event);
      open.eventIds.push(event.id);
      if (part.kind === "tool") tools.set(part.toolCallId, { part, turn: open });
      if (part.kind === "text" || part.kind === "thought") {
        const last = open.parts[open.parts.length - 1];
        if (last && last.kind === part.kind) {
          // Chunks are chunks: prose accumulates, and thinking accumulates
          // apart from it — never concatenated into the answer.
          last.text += part.text;
          continue;
        }
      }
      open.parts.push(part);
      continue;
    }

    if (event.type === "permission_requested") {
      const request = record(payload.request);
      const toolCall = record(request.toolCall);
      const permission: Permission = {
        id: event.id,
        title: str(toolCall.title) ?? str(toolCall.kind) ?? "",
        options: Array.isArray(request.options) ? (request.options as Permission["options"]) : [],
        decided: null,
      };
      const asker = tools.get(str(toolCall.toolCallId) ?? "");
      if (asker && asker.turn === open && !asker.part.permission) {
        asker.part.permission = permission;
        asker.turn.eventIds.push(event.id);
        undecided.push({ permission, owner: asker.turn });
        continue;
      }
      open = null;
      const card: PermissionCard = {
        kind: "permission",
        ...permission,
        ts: event.ts,
        eventIds: [event.id],
      };
      items.push(card);
      undecided.push({ permission: card, owner: card });
      continue;
    }

    if (event.type === "permission_decided") {
      const last = undecided.pop();
      if (!last) {
        // A decision with no request in view still has to be seen.
        system(event);
        continue;
      }
      last.permission.decided = {
        by: str(payload.decidedBy) ?? "",
        denied: typeof payload.denied === "boolean" ? payload.denied : null,
        rule: ruleOf(payload.rule),
      };
      last.owner.eventIds.push(event.id);
      settled = last;
      continue;
    }

    if (event.type === "permission_rule_added") {
      const about = undecided[undecided.length - 1] ?? settled;
      const rule = ruleOf(payload.rule);
      if (about && rule && payload.saved !== false) {
        about.permission.made = rule;
        about.owner.eventIds.push(event.id);
        continue;
      }
      // One that was not kept is worth its own line.
      system(event);
      continue;
    }

    if (event.type === "turn_empty") {
      open = null;
      items.push({
        kind: "empty",
        id: event.id,
        ts: event.ts,
        stopReason: str(payload.stopReason),
        eventIds: [event.id],
      });
      continue;
    }

    if (event.type === "lever_refused") {
      open = null;
      const values = Array.isArray(payload.values)
        ? payload.values.filter((value): value is string => typeof value === "string")
        : [];
      const options = Array.isArray(payload.options) ? payload.options.map(record) : [];
      const all =
        values.length > 0
          ? values
          : options.map((option) => {
              const id = str(option.id) ?? "";
              const name = str(option.name);
              return name ? `${id} (${name})` : id;
            });
      const listed = all.slice(0, LEVER_LISTED);
      const declaredMore = typeof payload.more === "number" ? payload.more : 0;
      items.push({
        kind: "lever",
        id: event.id,
        ts: event.ts,
        lever: str(payload.lever) ?? "",
        requested: str(payload.requested) ?? "",
        reason: str(payload.reason) ?? "",
        announced: listed,
        more: all.length - listed.length + declaredMore,
        left: str(payload.left),
        eventIds: [event.id],
      });
      continue;
    }

    if (CLOSERS.has(event.type)) {
      // A turn that a card split is still one turn, and this is its end.
      const closing = since.filter((turn) => !turn.closed);
      for (const turn of closing) turn.closed = true;
      open = null;
      const last = closing[closing.length - 1];
      if (event.type === "turn_completed" && last) {
        last.stopReason = str(payload.stopReason);
        last.eventIds.push(event.id);
        continue;
      }
      const before = items[items.length - 1];
      if (event.type === "turn_completed" && before?.kind === "empty") {
        // The empty turn already says how it ended.
        before.eventIds.push(event.id);
        promptOpen = false;
        continue;
      }
      if (event.type === "turn_completed") promptOpen = false;
      if (event.type === "error") {
        // Said by its class and its phase, never deduced from its text (D7).
        lastPhase = phaseOf(payload.phase) ?? lastPhase;
        items.push({
          kind: "failure",
          id: event.id,
          ts: event.ts,
          failure: failureOf(event.payload, prompts),
          eventIds: [event.id],
        });
        continue;
      }
      if (event.type === "session_ended") {
        // Nothing ends: the stretch does, and the conversation pauses (D3).
        const reason = pauseOfEnding(str(payload.reason), lastPhase, prompts);
        const waited =
          reason === "idle_timeout" && lastActivity
            ? Math.round((Date.parse(event.ts) - Date.parse(lastActivity)) / 60000)
            : null;
        pause = {
          kind: "pause",
          id: event.id,
          ts: event.ts,
          since: event.ts,
          reason,
          lostTurn: false,
          idleMinutes: waited !== null && Number.isFinite(waited) ? waited : null,
          continued: null,
          eventIds: [event.id],
        };
        items.push(pause);
        continue;
      }
      system(event);
      continue;
    }

    system(event);
  }

  return items;
}

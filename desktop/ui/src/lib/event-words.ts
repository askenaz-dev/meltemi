// SPDX-License-Identifier: Apache-2.0
// Which data of an event is worth saying, and how a tool's title reads
// (conversacion-en-calma D4). No words of its own: what comes out of here is
// what the log says — names, paths, reasons — and the view puts the catalogue's
// words around it.

/** The rule that resolved a permission, field by field: the view words it. */
export interface DecidingRule {
  scope: string | null;
  tool: string | null;
  commandPrefix: string | null;
  pathPrefix: string | null;
}

function record(value: unknown): Record<string, unknown> {
  return value && typeof value === "object" ? (value as Record<string, unknown>) : {};
}

/** The parts that say something, in one line. */
function join(...parts: unknown[]): string {
  return parts
    .filter((part) => (typeof part === "string" && part !== "") || typeof part === "number")
    .join(" · ");
}

/**
 * A text with every path inside the project written from its root. Both slashes
 * and either case, because an agent on Windows writes the same root three ways.
 */
export function fromProject(text: string, root: string | null): string {
  if (!root) return text;
  const bare = root.replace(/[\\/]+$/, "");
  if (bare === "") return text;
  const shape = bare
    .split(/[\\/]+/)
    .map((piece) => piece.replace(/[.*+?^${}()|[\]]/g, "\\$&"))
    .join("[\\\\/]+");
  return text.replace(new RegExp(`${shape}[\\\\/]+`, "gi"), "");
}

export interface ToolLabel {
  name: string;
  /** What it acts on, when the title says so. */
  target: string;
  /** The server it belongs to, when it is an MCP tool. */
  server: string;
}

/**
 * A tool call's title, read. Only two shapes are taken apart, `Name: target` and
 * `mcp__server__tool`; anything else is the agent's own sentence and stays whole.
 */
export function toolLabel(title: string, root: string | null): ToolLabel {
  const [, head, target] = /^([\w-]+): ([\s\S]+)$/.exec(title) ?? [null, title, ""];
  const mcp = /^mcp__(.+?)__(.+)$/.exec(head);
  return {
    name: mcp ? mcp[2] : fromProject(head, root),
    target: fromProject(target, root),
    server: mcp ? mcp[1] : "",
  };
}

function ruleText(value: unknown): string {
  const rule = record(value);
  return join(rule.commandPrefix ?? rule.pathPrefix ?? rule.tool);
}

/** What a rule covers: the tool, the command, the path. Empty means everything. */
export function ruleCovers(rule: DecidingRule, root: string | null): string {
  return join(rule.tool, rule.commandPrefix, rule.pathPrefix && fromProject(rule.pathPrefix, root));
}

/**
 * What decided a request nobody was asked about. The daemon names the project's
 * reads, the agent's internal tools and the session's autonomy in the rule's
 * place, because the log has to say what it was and none is a rule somebody
 * wrote.
 */
export function decidedWithoutAsking(
  rule: DecidingRule | null,
): { by: "read" } | { by: "internal" } | { by: "mode"; mode: string } | null {
  // The ledger's own entry reaches nothing: a rule somebody made, which says a
  // command or a path, is a rule whatever its tool is called.
  if (rule?.commandPrefix || rule?.pathPrefix) return null;
  if (rule?.tool === "read:project") return { by: "read" };
  if (rule?.tool === "internal") return { by: "internal" };
  const mode = /^mode:(.+)$/.exec(rule?.tool ?? "");
  return mode ? { by: "mode", mode: mode[1] } : null;
}

/** A rule's reach alone: what it allows, without the kind of operation. */
export function ruleReach(rule: DecidingRule, root: string | null): string {
  return rule.commandPrefix ?? (rule.pathPrefix && fromProject(rule.pathPrefix, root)) ?? rule.tool ?? "";
}

const DETAIL: Record<string, (payload: Record<string, unknown>) => string> = {
  permission_rule_added: (p) => ruleText(p.rule),
  permission_rule_removed: (p) => ruleText(p.rule),
  permission_rules_accepted: (p) => (Array.isArray(p.rules) ? p.rules.map(ruleText).join(", ") : ""),
  permission_rules_withdrawn: (p) => (Array.isArray(p.rules) ? p.rules.map(ruleText).join(", ") : ""),
  refs_expanded: (p) =>
    (Array.isArray(p.expansions) ? p.expansions : []).map((one) => record(one).path).join(", "),
  mcp_injected: (p) => (Array.isArray(p.servers) ? p.servers.join(", ") : ""),
  mcp_not_delivered: (p) => join(p.reason),
  session_started: () => "",
  session_info_update: (p) => {
    const provider = record(record(p._meta).meltemi);
    return join(p.title, provider.providerVersion, provider.providerModel);
  },
  available_commands_update: (p) =>
    (Array.isArray(p.availableCommands) ? p.availableCommands : [])
      .map((one) => record(one).name)
      .join(", "),
  config_option_update: () => "",
  current_mode_update: (p) => join(p.currentModeId),
  usage_update: (p) => join(p.used, p.size),
  agent_resolved: (p) => join(p.agentId, p.profile, p.model, p.effort),
  agent_process: (p) => join(p.pid),
  config_options_announced: (p) =>
    (Array.isArray(p.options) ? p.options : []).map((one) => record(one).name).join(", "),
  turn_interrupted: (p) => join(p.instruction),
  turn_completed: () => "",
  checkpoint_created: () => "",
  checkpoint_restored: (p) => (Array.isArray(p.irreversible) ? p.irreversible.join(", ") : ""),
  task_started: (p) => join(p.change, p.task, p.agent),
  task_committed: (p) => join(p.change, p.task, typeof p.sha === "string" && p.sha.slice(0, 8)),
  usage_reported: (p) => join(p.model, p.totalTokens),
  human_edit: (p) => join(p.file),
  session_cancelled: () => "",
  error: (p) => join(p.detail),
};

/** What a known event says besides its name; `null` when its type is unknown. */
export function eventDetail(type: string, payload: unknown): string | null {
  return DETAIL[type]?.(record(payload)) ?? null;
}

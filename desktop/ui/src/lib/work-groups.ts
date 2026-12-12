// SPDX-License-Identifier: Apache-2.0
export type WorkGroups = Record<string, string[][]>;

// Never persist command lines, SSH arguments or project paths in the group index.
export async function scopeKey(endpoint: string, project: string): Promise<string> {
  const bytes = new TextEncoder().encode(JSON.stringify([endpoint, project]));
  const digest = await crypto.subtle.digest("SHA-256", bytes);
  return Array.from(new Uint8Array(digest), b => b.toString(16).padStart(2, "0")).join("");
}

export function membersOf(groups: WorkGroups, scope: string, id: string): string[] {
  return groups[scope]?.find(ids => ids.includes(id)) ?? [id];
}

export function joinWork(groups: WorkGroups, scope: string, parent: string, child: string): WorkGroups {
  const rows = groups[scope] ?? [];
  if (!scope || !parent || !child || parent === child || rows.some(ids => ids.includes(child))) return groups;
  const existing = rows.find(ids => ids.includes(parent));
  return { ...groups, [scope]: existing
    ? rows.map(ids => ids === existing ? [...ids, child] : ids)
    : [...rows, [parent, child]] };
}

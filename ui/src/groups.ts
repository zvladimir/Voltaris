// Read-only helpers for groups and their clones. The ops (group, clone, ungroup, rename) come
// from the core: see `planGroup` and the others in ipc.ts.
import type { Block, Group, Project } from "./ipc";

export function membersOf(project: Project, groupId: string): Block[] {
  return project.blocks.filter((b) => b.group === groupId);
}

/** How many groups (this one included) are clones of each other. */
export function familySize(project: Project, group: Group): number {
  return project.groups.filter((g) => g.family === group.family).length;
}

/** The group every one of `ids` belongs to, if they all belong to the same one. */
export function commonGroup(project: Project, ids: string[]): string | null {
  let found: string | null = null;
  for (const id of ids) {
    const g = project.blocks.find((b) => b.id === id)?.group ?? null;
    if (g === null || (found !== null && g !== found)) return null;
    found = g;
  }
  return found;
}

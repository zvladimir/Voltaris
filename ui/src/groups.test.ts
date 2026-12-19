import { assertEquals } from "jsr:@std/assert@1";
import { commonGroup, familySize, membersOf } from "./groups.ts";
import type { Block, Project } from "./ipc.ts";

function block(id: string, group: string | null): Block {
  return { id, group } as unknown as Block;
}

function project(): Project {
  return {
    blocks: [block("a", null), block("b", "g1"), block("c", "g1"), block("d", "g2")],
    groups: [
      { id: "g1", name: "Channel 1", family: "g1" },
      { id: "g2", name: "Channel 2", family: "g1" },
    ],
  } as unknown as Project;
}

// The recipes (group, clone, ungroup, rename) are tested in the model: group_ops.rs.
Deno.test("members, family size and the common group", () => {
  const p = project();
  assertEquals(membersOf(p, "g1").map((b) => b.id), ["b", "c"]);
  assertEquals(familySize(p, p.groups[0]), 2);
  assertEquals(commonGroup(p, ["b", "c"]), "g1");
  assertEquals(commonGroup(p, ["a", "b"]), null);
  assertEquals(commonGroup(p, ["b", "d"]), null);
  assertEquals(commonGroup(p, []), null);
});

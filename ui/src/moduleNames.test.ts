import { assertEquals } from "jsr:@std/assert@1";

/** Module resolution must also work on case-insensitive Windows and macOS filesystems. */
Deno.test("TypeScript module names do not collide on case-insensitive filesystems", () => {
  const names = new Map<string, string>();
  const collisions: string[] = [];

  function visit(dir: URL, prefix = "") {
    for (const entry of Deno.readDirSync(dir)) {
      const path = prefix + entry.name;
      if (entry.isDirectory) {
        visit(new URL(entry.name + "/", dir), path + "/");
      } else if (/\.tsx?$/i.test(entry.name)) {
        const key = path.replace(/\.tsx?$/i, "").toLowerCase();
        const previous = names.get(key);
        if (previous !== undefined) collisions.push(`${previous} and ${path}`);
        names.set(key, path);
      }
    }
  }

  visit(new URL(".", import.meta.url));
  assertEquals(collisions, []);
});

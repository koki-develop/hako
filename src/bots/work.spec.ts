import { expect, test } from "vitest";

import type { Item, What } from "./backend";
import type { Talk } from "./talk";
import { duration, saying, workOf } from "./work";

const AT = "2026-12-24T00:00:00Z";
const item = (id: string, what: What, at: string | null = AT): Item => ({ id, at, what });
const said = item("said", { type: "said", parts: [] });
const step = (id: string, ended: string | null) =>
  item(id, {
    type: "step",
    tool: { type: "run", command: id },
    end: ended ? { at: ended, outcome: "done", created: false, added: 0, removed: 0 } : null,
  });

function work(items: Item[], more: Partial<Talk> = {}) {
  return workOf({ bot: "a", items, writing: "", state: { type: "working" }, ...more });
}

test("says how long something took, the shorter the less it matters", () => {
  const seconds = (count: number) => duration(count * 1000);
  expect([2.9, 3, 59, 60, 72, 599, 600, 3599, 3600, 3900].map(seconds)).toEqual([
    null,
    "3秒",
    "59秒",
    "1分",
    "1分12秒",
    "9分59秒",
    "10分",
    "59分",
    "1時間",
    "1時間5分",
  ]);
});

test("is the last thing that goes on, from when it began", () => {
  const since = Date.parse(AT);
  expect(work([said])).toMatchObject({ asked: true, tool: null, since });
  const two = work([said, step("ls", null), step("cat", null)]);
  expect(two).toMatchObject({ id: "cat", asked: false, since });
  expect(work([said, step("ls", null), step("cat", AT)])?.id).toBe("ls");
  const thinks = work([said, step("ls", "2026-12-24T00:00:09Z")]);
  expect(thinks).toMatchObject({ tool: null, asked: false, since: since + 9000 });
});

test("is nothing while Claude writes, or when there is nothing to do", () => {
  expect(work([said], { writing: "こん" })).toBeNull();
  expect(work([said], { state: { type: "idle" } })).toBeNull();
  expect(work([], { state: { type: "preparing" } })).toBeNull();
  expect(work([said], { state: { type: "preparing" } })).toMatchObject({ asked: true });
});

test("says the name of what it works on", () => {
  const words = (tool: Parameters<typeof saying>[0]) => Object.values(saying(tool)).join(" ");
  expect(words({ type: "run", command: "cargo test \\\n  --lib" })).toBe("cargo test \\ ");
  expect(words({ type: "edit", path: "/a/launcher.rs" })).toBe("launcher.rs を編集しています");
  expect(words({ type: "write", path: "b.md" })).toBe("b.md を作成しています");
  expect(words({ type: "fetch", url: "https://a.example/b" })).toBe("a.example を読み取っています");
  expect(words({ type: "fetch", url: "?" })).toBe("? を読み取っています");
});

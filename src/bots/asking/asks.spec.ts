import { expect, test } from "vitest";

import type { Tool, What } from "../backend";
import { partsOf } from "../conversation/past";
import { decided } from "./asks";

const refused = (tool: Tool, outcome: "refused" | "done" = "refused"): What => ({
  type: "step",
  tool,
  end: { at: null, outcome, created: false, added: 0, removed: 0, output: false },
});
const line = (what: What) =>
  decided(what)
    ?.words.map((part) => ("code" in part ? `[${part.code}]` : part.text))
    .join("");

test("says what the user refused, and what became of a plan", () => {
  expect(decided(refused({ type: "run", command: " git push\nls " }))?.words).toEqual([
    { code: "git push", goesOn: true },
    { text: "を拒否しました" },
  ]);
  expect(line(refused({ type: "note", path: "/k/a.md" }))).toBe("[a.md]の編集を拒否しました");
  expect(line(refused({ type: "memory", path: "/m/b.md" }))).toBe("[b.md]の編集を拒否しました");
  expect(line(refused({ type: "edit", path: "/a/b.rs" }))).toBe("[b.rs]の編集を拒否しました");
  expect(line(refused({ type: "fetch", url: "https://a.b" }))).toBe(
    "[WebFetch]の使用を拒否しました",
  );
  const plan = (reply: Extract<What, { type: "plan" }>["reply"]) =>
    line({ type: "plan", text: "a", reply });
  expect([plan("approved"), plan("replied"), plan("stopped"), plan("failed"), plan(null)]).toEqual([
    "計画を承認しました",
    "計画に返信しました",
    "計画を中止しました",
    undefined,
    undefined,
  ]);
  expect(line(refused({ type: "run", command: "ls" }, "done"))).toBeUndefined();
});

test("has a line of its own for what was refused", () => {
  const run: Tool = { type: "run", command: "ls" };
  const items = (["done", "refused", "done", "done"] as const).map((outcome, at) => {
    return { id: `${at}`, at: null, what: refused(run, outcome) };
  });
  expect(partsOf(items).map(({ type, id }) => [type, id])).toEqual([
    ["steps", "0"],
    ["item", "1"],
    ["steps", "2"],
  ]);
});

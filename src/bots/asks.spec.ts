import { expect, test } from "vitest";

import { decided, sentence } from "./asks";
import type { Tool, What } from "./backend";
import { partsOf } from "./past";

const refused = (tool: Tool, outcome: "refused" | "done" = "refused"): What => ({
  type: "step",
  tool,
  end: { at: null, outcome, created: false, added: 0, removed: 0, output: false },
});
const line = (what: What) =>
  decided(what)
    ?.words.map((part) => ("code" in part ? `[${part.code}]` : part.text))
    .join("");

test("asks in one sentence", () => {
  expect(sentence({ type: "run" })).toBe("このコマンドの実行を許可しますか？");
  expect(sentence({ type: "use", value: "WebFetch" })).toBe("WebFetch の使用を許可しますか？");
});

test("says what the user refused, and what became of a plan", () => {
  expect(line(refused({ type: "run", command: " git push\nls " }))).toBe(
    "[git push]を拒否しました",
  );
  expect(line(refused({ type: "edit", path: "/a/b.rs" }))).toBe("[b.rs]の書き換えを拒否しました");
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

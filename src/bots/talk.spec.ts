import { expect, test } from "vitest";

import type { Change, Item, News } from "./backend";
import { type Talk, told, withEarlier } from "./talk";

const item = (id: string, text = id): Item => ({
  id,
  at: null,
  what: { type: "answer", text, cut: false },
});
const talk: Talk = {
  bot: "a",
  items: [item("1"), item("2")],
  writing: "",
  state: { type: "idle" },
};

function after(...value: Change[]): Talk {
  return told(talk, "a", { bot: "a", type: "changed", value })!;
}

test("follows each change in order", () => {
  const ids = (talk: Talk) => talk.items.map(({ id }) => id);
  expect(ids(after({ type: "add", value: { item: item("3"), before: null } }))).toEqual([
    "1",
    "2",
    "3",
  ]);
  expect(ids(after({ type: "add", value: { item: item("0"), before: "1" } }))).toEqual([
    "0",
    "1",
    "2",
  ]);
  expect(after({ type: "replace", value: item("2", "新") }).items[1]).toEqual(item("2", "新"));
  expect(ids(after({ type: "remove", value: "1" }))).toEqual(["2"]);
  const wrote = after({ type: "writes", value: "こん" }, { type: "writes", value: "にちは" });
  expect(wrote.writing).toBe("こんにちは");
  const written = told(wrote, "a", { bot: "a", type: "changed", value: [{ type: "written" }] });
  expect(written?.writing).toBe("");
});

test("takes nothing of a Bot that is not open, or not told of yet", () => {
  const now = { bot: "b", type: "now", value: { type: "working" } } as const;
  expect(told(talk, "a", now)).toBe(talk);
  expect(told(null, "b", now)).toBeNull();
  const value: Omit<Talk, "bot"> = {
    items: [item("9")],
    writing: "い",
    state: { type: "working" },
  };
  const opened: News = { bot: "b", type: "opened", value };
  expect(told(talk, "a", opened)).toBe(talk);
  expect(told(null, "b", opened)).toEqual({ bot: "b", ...value });
});

test("puts what came earlier above, unless another one is open by then", () => {
  const ids = withEarlier(talk, "a", [item("0")])?.items.map(({ id }) => id);
  expect(ids).toEqual(["0", "1", "2"]);
  expect(withEarlier(talk, "b", [item("0")])).toBe(talk);
});

import { expect, test, vi } from "vitest";

import type { Change, Did, Item, News, Runs } from "./backend";
import { lastItem, type Talk, told, withEarlier } from "./talk";

const item = (id: string, text = id): Item => ({
  id,
  at: null,
  what: { type: "answer", text, cut: false },
});
const RUNS: Runs = { chosen: { model: null, effort: null }, now: null, models: [] };
const talk: Talk = {
  bot: "a",
  title: null,
  items: [item("1"), item("2")],
  writing: "",
  state: { type: "idle" },
  queue: [],
  runs: RUNS,
  offers: 0,
  whole: false,
  asking: [],
  known: [],
  compacting: null,
  wentOn: 0,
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

test("knows since when the conversation is made shorter, and when that was over", () => {
  vi.setSystemTime(1000);
  const compacts = after({ type: "compacts", value: "t" });
  expect(compacts).toMatchObject({ compacting: "t", wentOn: 0 });
  const over: News = { bot: "a", type: "changed", value: [{ type: "compacts", value: null }] };
  expect(told(compacts, "a", over)).toMatchObject({ compacting: null, wentOn: 1000 });
  vi.useRealTimers();
});

test("takes nothing of a Bot that is not open, or not told of yet", () => {
  const now = { bot: "b", type: "now", value: { type: "working" } } as const;
  expect(told(talk, "a", now)).toBe(talk);
  expect(told(null, "b", now)).toBeNull();
  const value: Omit<Talk, "bot" | "offers" | "whole" | "wentOn"> = {
    title: "ログイン",
    items: [item("9")],
    writing: "い",
    compacting: null,
    state: { type: "working" },
    queue: [{ id: "8", parts: [{ type: "text", value: "う" }] }],
    runs: RUNS,
    asking: [],
    known: [],
  };
  const opened: News = { bot: "b", type: "opened", value };
  expect(told(talk, "a", opened)).toBe(talk);
  expect(told(null, "b", opened)).toEqual({
    bot: "b",
    ...value,
    offers: 0,
    whole: false,
    wentOn: 0,
  });
});

test("puts what came earlier above, unless something else is open by then", () => {
  const more = withEarlier(talk, "a", "1", [item("0")]);
  expect(more?.items.map(({ id }) => id)).toEqual(["0", "1", "2"]);
  expect(more?.whole).toBe(false);
  expect(withEarlier(more, "a", "0", [])?.whole).toBe(true);
  expect(withEarlier(talk, "b", "1", [item("0")])).toBe(talk);
  expect(withEarlier(more, "a", "1", [item("0")])).toBe(more);
});

test("only what came from a worker does not count as the last thing", () => {
  const did = (did: Did): Item => ({
    id: did,
    at: null,
    what: { type: "worker", worker: 1, did, output: false },
  });
  const last = (...items: Item[]) => lastItem(items)?.id;
  const others = [did("done"), did("failed"), did("notAllowed")];
  for (const item of [did("started"), did("messaged"), did("finished")]) {
    expect(last(did("done"), item, ...others)).toBe(item.id);
  }
  expect(last(...others)).toBeUndefined();
});

import { expect, test, vi } from "vitest";

import type { Change, Did, Item, News, Passed, Runs } from "../backend";
import { lastItem, saidIn, type Talk, told, withEarlier } from "./talk";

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
  answers: 0,
  arrived: null,
  came: {},
  state: { type: "idle" },
  queue: [],
  held: null,
  runs: RUNS,
  offers: 0,
  whole: false,
  asking: [],
  known: [],
  awaits: [],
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

test("counts the answers, and knows what the last one became", () => {
  const now = (talk: Talk, ...value: Change[]) =>
    told(talk, "a", { bot: "a", type: "changed", value })!;
  const add = (item: Item): Change => ({ type: "add", value: { item, before: null } });
  const wrote = after({ type: "writes", value: "あ" }, { type: "writes", value: "い" });
  expect(wrote).toMatchObject({ answers: 1, arrived: null });
  const arrived = now(wrote, { type: "written" }, add(item("3")));
  expect(arrived).toMatchObject({ answers: 1, arrived: "3", came: { "3": 1 } });
  const removed = now(wrote, { type: "written" }, { type: "remove", value: "1" }, add(item("3")));
  expect(removed.arrived).toBe("3");
  expect(now(arrived, { type: "writes", value: "う" })).toMatchObject({
    answers: 2,
    arrived: null,
    came: { "3": 1 },
  });
  // Neither was one to its end.
  const cut: Item = { ...item("3"), what: { type: "answer", text: "あい", cut: true } };
  expect(now(wrote, { type: "written" }, add(cut)).arrived).toBeNull();
  expect(now(wrote, { type: "written" }).arrived).toBeNull();
});

test("goes on with the same answer when the same Bot is opened again", () => {
  const open = (from: Talk, writing: string) =>
    told(from, "a", { bot: "a", type: "opened", value: { ...talk, writing } });
  const wrote = after({ type: "writes", value: "あ" });
  expect(open(wrote, "あい")?.answers).toBe(1);
  expect(open(wrote, "う")?.answers).toBe(2);
  expect(open({ ...talk, answers: 1, arrived: "2" }, "")).toMatchObject({
    answers: 1,
    arrived: "2",
  });
});

test("keeps what came from above when the same Bot is opened again", () => {
  const open = (from: Talk, items: Item[]) => {
    const now = told(from, "a", { bot: "a", type: "opened", value: { ...talk, items } })!;
    return [now.items.map(({ id, what }) => (what.type === "answer" ? what.text : id)), now.whole];
  };
  const all = { ...talk, items: [item("0"), ...talk.items], whole: true };
  expect(open(all, [item("1", "新"), item("2")])).toEqual([["0", "新", "2"], true]);
  // The conversation is another one.
  expect(open(all, [item("8")])).toEqual([["8"], false]);
  expect(open(all, [])).toEqual([[], false]);
});

test("takes nothing of a Bot that is not open, or not told of yet", () => {
  const now = { bot: "b", type: "now", value: { type: "working" } } as const;
  expect(told(talk, "a", now)).toBe(talk);
  expect(told(null, "b", now)).toBeNull();
  const value: Omit<Talk, "bot" | "answers" | "arrived" | "came" | "offers" | "whole" | "wentOn"> =
    {
      title: "ログイン",
      items: [item("9")],
      writing: "い",
      compacting: null,
      state: { type: "working" },
      queue: [{ id: "8", parts: [{ type: "text", value: "う" }] }],
      held: null,
      runs: RUNS,
      asking: [],
      known: [],
      awaits: [],
    };
  const opened: News = { bot: "b", type: "opened", value };
  expect(told(talk, "a", opened)).toBe(talk);
  expect(told(null, "b", opened)).toEqual({
    bot: "b",
    ...value,
    answers: 1,
    arrived: null,
    came: {},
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

test("what was said is what the user may have to know, and not what goes on", () => {
  const of = (what: Item["what"]): Item => ({ id: what.type, at: null, what });
  const items = [
    item("answer"),
    { ...item("cut"), what: { type: "answer", text: "途中", cut: true } } as Item,
    of({ type: "said", parts: [] }),
    of({ type: "printed", text: "" }),
    of({ type: "unknown" }),
    of({ type: "cleared" }),
    of({ type: "trouble", says: "", why: null, files: [], goesOn: null }),
  ];
  const asking = [{ question: { id: "w" } }] as Talk["asking"];
  expect([...saidIn({ ...talk, items, asking }, null, "q")]).toEqual([
    "answer",
    "printed",
    "unknown",
    "trouble",
    "asks-w",
    "asks-q",
  ]);
  // One that came in sight has the name it had then.
  expect([...saidIn({ ...talk, items: [item("1")], came: { 1: 1 } }, 2, null)]).toEqual([
    "answer-1",
    "answer-2",
  ]);
});

test("only what came from a worker does not count as the last thing", () => {
  const did = (did: Did): Item => ({
    id: did,
    at: null,
    what: { type: "worker", worker: 1, did, output: false },
  });
  const last = (...items: Item[]) => lastItem(items)?.id;
  const passed = (did: Passed["did"]): Item => ({
    id: did,
    at: null,
    what: { type: "message", bot: "b", name: "", did, request: "r", output: false },
  });
  const others = [
    did("done"),
    did("failed"),
    did("notAllowed"),
    passed("received"),
    passed("gotReply"),
    passed("ended"),
  ];
  const own = [passed("sent"), passed("replied")];
  for (const item of [did("started"), did("messaged"), did("finished"), ...own]) {
    expect(last(did("done"), item, ...others)).toBe(item.id);
  }
  expect(last(...others)).toBeUndefined();
});

import { beforeEach, expect, test, vi } from "vitest";

import { makeLively } from "./lively";

const SECOND = 1000;
// How long a box moves here.
const MOVES = 1500;

type Did = { at: number; id: string; what: "blinks" | "looks" | "looksAhead" | "moves" | "stops" };
let did: Did[];
let begunAt: number;
// Each time that something of a mark is drawn otherwise.
let pictures: { at: number; id: string; of: string }[];
let lively: ReturnType<typeof makeLively>;

beforeEach(() => {
  vi.useFakeTimers();
  did = [];
  pictures = [];
  begunAt = performance.now();
  // The same numbers each time, spread as those of the browser are.
  let seed = 7;
  vi.spyOn(Math, "random").mockImplementation(() => {
    seed = (seed * 16807) % 2147483647;
    return seed / 2147483647;
  });
  lively = makeLively();
  return () => {
    lively.stop();
    vi.useRealTimers();
  };
});

const seconds = () => (performance.now() - begunAt) / SECOND;

/** A mark that writes down what it is told to do, as jsdom moves nothing. */
function mark(id: string) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.innerHTML = '<g class="blink"><g class="look" /></g>';
  const write = (what: Did["what"]) => did.push({ at: seconds(), id, what });
  const [blink, look] = svg.querySelectorAll("g");
  let far = "";
  Object.defineProperty(blink, "style", {
    value: {
      set transform(value: string) {
        if (value !== far) pictures.push({ at: seconds(), id, of: value });
        if (value === "scaleY(0.5)") write("blinks");
        far = value;
      },
    },
  });
  const turned = new Map<string, string>();
  const turn = (change: () => void) => {
    const was = turned.size;
    change();
    if (was === 0 && turned.size > 0) write("looks");
    if (was > 0 && turned.size === 0) write("looksAhead");
  };
  const style = {
    setProperty: (name: string, value: string) => {
      turn(() => turned.set(name, value));
      pictures.push({ at: seconds(), id, of: `${name} ${Number(value).toFixed(2)}` });
    },
    removeProperty: (name: string) => turn(() => turned.delete(name)),
  };
  Object.defineProperty(look, "style", { value: style });
  const dataset = new Proxy(svg.dataset, {
    set(all, name: string, value: string) {
      all[name] = value;
      write("moves");
      return true;
    },
    deleteProperty(all, name: string) {
      if (name in all) write("stops");
      return delete all[name];
    },
  });
  Object.defineProperty(svg, "dataset", { value: dataset });
  svg.getAnimations = () => {
    const finished = new Promise((resolve) => setTimeout(resolve, MOVES));
    return [{ finished }] as unknown as Animation[];
  };
  return svg;
}

const row = (id: string, more = {}) => ({ id, mark: 0, unread: false, atWork: false, ...more });

/** Bots with these IDs are in the list. */
function list(...ids: string[]) {
  const leave = ids.map((id) => lively.draws(id, mark(id)));
  lively.follow(ids.map((id) => row(id)));
  return leave;
}

const passes = (time: number) => vi.advanceTimersByTimeAsync(time * SECOND);
const those = (what: Did["what"], id?: string) =>
  did.filter((is) => is.what === what && (id === undefined || is.id === id));
const moves = () => those("moves").map(({ id }) => id);

function answers(...ids: string[]) {
  const shown = [...new Set([...ids, "a", "b", "c"])];
  lively.follow(shown.map((id) => row(id, { unread: ids.includes(id) })));
  for (const id of ids) lively.answered(id);
}

test("has each Bot blink and look elsewhere in its own time, and no box move", async () => {
  list("a", "b", "c");
  lively.start();
  await passes(3600);
  for (const id of ["a", "b", "c"]) {
    const blinks = those("blinks", id);
    expect(blinks.length / 60).toBeGreaterThan(14);
    expect(blinks.length / 60).toBeLessThan(20);
    const gaps = blinks.slice(1).map(({ at }, before) => at - blinks[before].at);
    // More than the average and its spread are only where two would blink at once.
    expect(Math.max(...gaps)).toBeLessThan(8);
    // It blinks twice now and then.
    const again = gaps.filter((gap) => gap < 1);
    expect(again.length / gaps.length).toBeGreaterThan(0.05);
    expect(again.length / gaps.length).toBeLessThan(0.2);
    for (const gap of again) expect(gap).toBeCloseTo(0.375, 2);
    expect(new Set(gaps.map((gap) => gap.toFixed(1))).size).toBeGreaterThan(20);
    expect(those("looks", id).length / 60).toBeGreaterThan(4);
    expect(those("looks", id).length / 60).toBeLessThan(8);
  }
  expect(moves()).toEqual([]);
});

test("has the mark on the box blink along with the one in the list, and only blink", async () => {
  list("a", "b");
  const leave = lively.perches("a", mark("a on the box"));
  lively.start();
  await passes(600);
  const when = (id: string) => pictures.filter((is) => is.id === id && !is.of.startsWith("--"));
  expect(when("a on the box").length).toBeGreaterThan(100);
  expect(when("a on the box").map(({ at, of }) => [at, of])).toEqual(
    when("a").map(({ at, of }) => [at, of]),
  );
  expect(those("looks", "a").length).toBeGreaterThan(20);
  expect(those("looks", "a on the box")).toEqual([]);

  // It goes down in the middle of a blink.
  const last = (id: string) => when(id).pop()!.of;
  while (last("a") === "") await passes(0.05);
  const far = last("a");
  leave();
  expect(last("a on the box")).toBe("");
  expect(last("a")).toBe(far);
  const before = when("a on the box").length;
  await passes(60);
  expect(when("a on the box")).toHaveLength(before);
});

test("does not have two blink at once, and has all of many blink as often", async () => {
  const ids = Array.from({ length: 24 }, (_, at) => `${at}`);
  list(...ids);
  lively.start();
  await passes(1200);
  // Without the second ones of those that blink twice.
  const first = those("blinks").filter(
    ({ id, at }, index, all) => !all.slice(0, index).some((is) => is.id === id && at - is.at < 1),
  );
  const gaps = first.slice(1).map(({ at }, before) => at - first[before].at);
  expect(Math.min(...gaps)).toBeGreaterThan(0.12);
  for (const id of ids) {
    const mean = 1200 / first.filter((is) => is.id === id).length;
    expect(mean).toBeGreaterThan(3.6);
    expect(mean).toBeLessThan(4.8);
  }
});

test("blinks and turns the eyes in pictures that change at the same moments for all", async () => {
  list("a", "b", "c");
  lively.start();
  for (let at = 0; at < 60; at++) {
    await passes(10.007);
    lively.hold();
  }
  // Half shut, to a line, and open again within a quarter of a second.
  const [first] = those("blinks", "a");
  const blink = pictures.filter(({ id, at, of }) => {
    return id === "a" && /^$|scale/.test(of) && at >= first.at && at < first.at + 0.3;
  });
  const open = ["scaleY(0.5)", "scaleY(0.16)", "scaleY(0.35)", "scaleY(0.75)", ""];
  expect(blink.map(({ of }) => of)).toEqual(open);
  expect(blink[blink.length - 1].at - first.at).toBeCloseTo(0.25, 2);

  const looks = those("looks", "b")[0];
  const turn = pictures.filter(({ id, at, of }) => {
    return id === "b" && of.startsWith("--") && at >= looks.at && at < looks.at + 0.2;
  });
  expect(turn.map(({ of }) => of.split(" ")[1])).toEqual(["0.33", "0.67", "1.00"]);
  expect(turn[turn.length - 1].at - looks.at).toBeCloseTo(0.125, 2);

  // Each moment costs, so that there are few of them.
  const since = begunAt / SECOND;
  for (const { at } of pictures) {
    const moment = (at + since) / 0.0625;
    expect(Math.abs(moment - Math.round(moment))).toBeLessThan(0.02);
  }
});

test("looks ahead again after a moment", async () => {
  list("a");
  lively.start();
  await passes(600);
  const turned = pictures.filter(({ of }) => of.startsWith("--"));
  turned.forEach(({ of, at }, index) => {
    const next = turned[index + 1];
    // Up to two pictures more than how long it may look there.
    if (of.endsWith("1.00") && next) expect(next.at - at).toBeLessThan(2.4 + 0.125);
  });
  expect(those("looksAhead").length).toBeGreaterThan(20);
});

test("moves the box once when the Bot is done with an answer", async () => {
  list("a", "b", "c");
  lively.start();
  await passes(10);
  answers("b");
  await passes(0.39);
  expect(moves()).toEqual([]);
  await passes(0.02);
  expect(moves()).toEqual(["b"]);
  await passes(1.4);
  expect(those("stops")).toEqual([]);
  await passes(0.2);
  expect(those("stops", "b")).toHaveLength(1);
  // Its eyes were still, and go on.
  await passes(60);
  expect(moves()).toEqual(["b"]);
  expect(those("blinks", "b").some(({ at }) => at > 12)).toBe(true);
});

test("has several move one after another", async () => {
  list("a", "b", "c");
  lively.start();
  await passes(5);
  answers("c", "a", "b");
  await passes(20);
  expect(moves()).toEqual(["c", "a", "b"]);
  const [first, second, third] = those("moves").map(({ at }) => at);
  expect(second - first).toBeCloseTo(1.5 + 1, 1);
  expect(third - second).toBeCloseTo(1.5 + 1, 1);
});

test("moves once for answers that come while the Bot moves or waits for its turn", async () => {
  list("a", "b", "c");
  lively.start();
  answers("a", "b");
  lively.answered("b");
  await passes(1);
  lively.answered("a");
  await passes(20);
  expect(moves()).toEqual(["a", "b"]);
  lively.answered("a");
  await passes(5);
  expect(moves()).toEqual(["a", "b", "a"]);
});

const OVER = [
  ["the user saw the answer", { unread: false }],
  ["the Bot is at work again", { unread: true, atWork: true }],
  ["the Bot has another mark", { unread: true, mark: 3 }],
  ["the Bot is gone", null],
] as const;
test.each([
  ...OVER.map(([what, is]) => [what, "while its eyes look ahead", is, ["a", "b"], 0.2] as const),
  ...OVER.map(([what, is]) => [what, "while another moves", is, ["b", "a"], 1] as const),
])("does not move when %s %s", async (_, _when, is, ids, after) => {
  list("a", "b", "c");
  lively.start();
  answers(...ids);
  await passes(after);
  lively.follow([row("b", { unread: true }), row("c"), ...(is ? [row("a", is)] : [])]);
  await passes(10);
  expect(moves()).toEqual(["b"]);
});

test("ends what it began when the user sees the answer meanwhile", async () => {
  list("a", "b", "c");
  lively.start();
  answers("a");
  await passes(1);
  lively.follow(["a", "b", "c"].map((id) => row(id)));
  lively.hold();
  await passes(0.8);
  expect(those("stops")).toEqual([]);
  await passes(0.2);
  expect(those("stops")).toHaveLength(1);
});

test("goes on with the next one when the Bot that moves is gone or looks different", async () => {
  list("a", "b", "c");
  lively.start();
  answers("a", "b", "c");
  await passes(1);
  lively.follow([row("b", { unread: true }), row("c", { unread: true })]);
  expect(those("stops", "a")).toHaveLength(1);
  await passes(1.5);
  expect(moves()).toEqual(["a", "b"]);
  lively.follow([row("b", { unread: true, mark: 4 }), row("c", { unread: true })]);
  expect(those("stops", "b")).toHaveLength(1);
  await passes(5);
  expect(moves()).toEqual(["a", "b", "c"]);
});

test("has the eyes of another mark look ahead", async () => {
  list("a");
  lively.start();
  while (those("looks").length === those("looksAhead").length) await passes(0.1);
  lively.follow([row("a", { mark: 4 })]);
  expect(those("looksAhead")).toHaveLength(those("looks").length);
});

test("keeps the turns and the beat of a Bot whose row is drawn anew", async () => {
  const [leaveA, leaveB] = list("a", "b", "c");
  lively.start();
  answers("a", "b");
  await passes(1);
  // As when the user renames it, and as when all of the list is.
  leaveB();
  lively.draws("b", mark("b"));
  await passes(6);
  expect(moves()).toEqual(["a", "b"]);

  did = [];
  answers("a", "b");
  lively.answered("c");
  await passes(1);
  expect(moves()).toEqual(["a"]);
  // The one that moves cannot go on in another picture.
  leaveA();
  lively.draws("a", mark("a"));
  await passes(1.5);
  expect(moves()).toEqual(["a", "b"]);

  const before = those("blinks", "a").length;
  await passes(60);
  expect(those("blinks", "a").length).toBeGreaterThan(before + 10);
});

test("only blinks while the user writes, and forgets what came meanwhile", async () => {
  list("a", "b", "c");
  lively.start();
  // Until one looks elsewhere.
  while (those("looks").length === those("looksAhead").length) await passes(0.1);
  lively.hold();
  await passes(0.2);
  expect(those("looksAhead")).toHaveLength(those("looks").length);
  answers("a", "b");
  await passes(1);
  did = [];
  for (let at = 0; at < 60; at++) {
    lively.hold();
    if (at === 30) answers("c");
    await passes(1);
  }
  expect(moves()).toEqual([]);
  expect([...those("looks"), ...those("looksAhead")]).toEqual([]);
  expect(those("blinks", "b").length).toBeGreaterThan(8);
  await passes(2.1);
  answers("c");
  await passes(1);
  expect(moves()).toEqual(["c"]);
  await passes(60);
  expect(those("looks").length).toBeGreaterThan(5);
});

test("is still at once when it stops, with no timer left, and begins again", async () => {
  list("a", "b", "c");
  lively.start();
  await passes(10);
  answers("a", "b");
  await passes(1);
  expect(moves()).toEqual(["a"]);
  lively.stop();
  expect(those("stops", "a")).toHaveLength(1);
  // The one of the picture here, which would have ended by itself.
  await passes(MOVES / SECOND);
  expect(vi.getTimerCount()).toBe(0);
  did = [];
  lively.answered("c");
  await passes(60);
  expect(did).toEqual([]);

  lively.start();
  await passes(60);
  expect(moves()).toEqual([]);
  expect(those("blinks").length).toBeGreaterThan(30);
});

test("does not move after it stopped while the eyes looked ahead first", async () => {
  list("a", "b", "c");
  lively.start();
  answers("a");
  await passes(0.1);
  lively.stop();
  lively.start();
  await passes(5);
  expect(moves()).toEqual([]);
});

test("needs no timer without a Bot, and has one that comes blink", async () => {
  lively.start();
  lively.follow([]);
  expect(vi.getTimerCount()).toBe(0);
  list("a");
  await passes(60);
  expect(those("blinks", "a").length).toBeGreaterThan(10);
  lively.follow([]);
  expect(vi.getTimerCount()).toBe(0);
});

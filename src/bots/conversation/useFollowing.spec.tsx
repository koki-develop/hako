import { act, render } from "@testing-library/react";
import { createRef } from "react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Change, Did, Item, Question, State } from "../backend";
import { Conversation, type End } from "./Conversation";
import { type Talk, told } from "./talk";
import type { Below } from "./useFollowing";

// How high the window is, and each line of an answer. jsdom lays nothing out.
const WINDOW = 500;
const LINE = 27;
// How high all but the answer that comes in sight is, below and above it.
let others: number;
let top: number;
// Whether macOS has less motion.
let isStill: boolean;

const linesOf = (view: Element) => view.querySelectorAll(".arriving p").length;
const heightOf = (view: Element) => others + LINE * linesOf(view);

let resized = () => {};
beforeEach(() => {
  others = 1000;
  top = 0;
  isStill = false;
  vi.useFakeTimers();
  vi.stubGlobal("matchMedia", () => ({
    matches: isStill,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: () => void) {
        resized = callback;
      }
      observe() {}
      disconnect() {}
    },
  );
  Range.prototype.getClientRects = () => [] as never;
  const own = (name: string, attributes: PropertyDescriptor) =>
    Object.defineProperty(HTMLElement.prototype, name, { configurable: true, ...attributes });
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.matches(".arriving") ? LINE * this.querySelectorAll("p").length : 0;
  });
  own("clientHeight", { get: () => WINDOW });
  own("scrollHeight", {
    get(this: HTMLElement) {
      return heightOf(this);
    },
  });
  own("scrollTop", {
    get(this: HTMLElement) {
      top = Math.min(top, Math.max(0, heightOf(this) - WINDOW));
      return top;
    },
    set(this: HTMLElement, to: number) {
      top = Math.max(0, Math.min(to, heightOf(this) - WINDOW));
    },
  });
  return () => {
    vi.useRealTimers();
    for (const name of ["clientHeight", "scrollHeight", "scrollTop"]) {
      Reflect.deleteProperty(HTMLElement.prototype, name);
    }
  };
});

const answer = (id: string, text: string, cut = false): Item => ({
  id,
  at: null,
  what: { type: "answer", text, cut },
});
const command: Item = {
  id: "ran",
  at: null,
  what: { type: "step", tool: { type: "run", command: "ls" }, end: null },
};
const question = { id: "q", item: null, sentence: "?", shown: { type: "command", command: "ls" } };

const nothing = () => {};
const COVERED = 100;
function start() {
  let talk = told(null, "a", {
    bot: "a",
    type: "opened",
    value: {
      title: null,
      items: [answer("0", "前の返答")],
      writing: "",
      compacting: null,
      state: { type: "working" },
      queue: [],
      held: null,
      runs: { chosen: { model: null, effort: null }, now: null, models: [] },
      asking: [],
      known: [],
      awaits: [],
    },
  })!;
  let asked: Question | null = null;
  let below: Below = null;
  const end = createRef<End>();
  const bot = { id: "a", name: "Hako", mark: 0 } as never;
  const frames = createRef<HTMLDivElement>();
  const drawn = (talk: Talk) => (
    <Conversation
      ref={end}
      talk={talk}
      bots={[bot]}
      bot={bot}
      name="Hako"
      atWork
      toEnd={0}
      covered={COVERED}
      isAlone={false}
      onNearTop={nothing}
      onBelow={(now) => (below = now)}
      question={asked}
      frames={frames}
      onAnswer={nothing}
      choosings={{}}
      onChoosing={nothing}
      filled={{}}
      onFill={nothing}
      onOpenPage={async () => {}}
      onRevise={nothing}
      onOpenWorker={nothing}
      onSetup={nothing}
      onOpenFile={nothing}
      onGoOn={nothing}
      onBack={nothing}
    />
  );
  const { container, rerender } = render(drawn(talk));
  const view = container.querySelector<HTMLElement>(".conversation")!;
  return {
    view,
    // What the button to go back to the end is told.
    below: () => below,
    toEnd: () => act(() => end.current!.show()),
    changes(...value: Change[]) {
      talk = told(talk, "a", { bot: "a", type: "changed", value })!;
      rerender(drawn(talk));
    },
    asks() {
      asked = question as never;
      rerender(drawn(talk));
    },
    now(value: State) {
      talk = told(talk, "a", { bot: "a", type: "now", value })!;
      rerender(drawn(talk));
    },
    // As the user does, and then the browser tells the page.
    scroll(by: number) {
      view.scrollTop += by;
      view.dispatchEvent(new Event("scroll", { bubbles: true }));
    },
  };
}

function pass(time: number) {
  for (let to = 0; to < time; to += 16) act(() => vi.advanceTimersByTime(16));
}

const writes = (value: string): Change => ({ type: "writes", value });
const LINES = "あい う\n\n".repeat(10);
const rest = (view: HTMLElement) => view.scrollHeight - WINDOW - view.scrollTop;

test("lines of an answer glide up, and are all there in the end", () => {
  const { view, changes } = start();
  expect(rest(view)).toBe(0);
  changes(writes(LINES));
  const steps: number[] = [];
  for (let time = 0; time < 1500; time += 16) {
    const before = view.scrollTop;
    pass(16);
    steps.push(view.scrollTop - before);
  }
  expect(linesOf(view)).toBeGreaterThan(5);
  expect(Math.min(...steps)).toBeGreaterThanOrEqual(0);
  expect(Math.max(...steps.slice(5))).toBeLessThan(LINE / 2);
  pass(3000);
  expect(rest(view)).toBeLessThan(1);
});

test("what comes below an answer moves it at once", () => {
  const { view, changes } = start();
  changes(writes(LINES));
  pass(1000);
  const before = rest(view);
  others += 100;
  resized();
  expect(rest(view)).toBeCloseTo(before);
});

test("stays where the user goes, however little, until they are back at the end", () => {
  const { view, changes, scroll } = start();
  changes(writes(LINES));
  pass(500);
  scroll(-2);
  const { scrollTop } = view;
  changes(writes(LINES));
  pass(1000);
  expect(view.scrollTop).toBe(scrollTop);
  scroll(10_000);
  changes(writes(LINES));
  pass(3000);
  expect(rest(view)).toBeLessThan(1);
});

test("sees that the user went up before the page hears of it", () => {
  const { view, changes } = start();
  changes(writes(LINES));
  pass(500);
  view.scrollTop -= 2;
  const { scrollTop } = view;
  pass(16);
  // Something is drawn, and only then the page hears of it.
  changes(writes("あ"));
  view.dispatchEvent(new Event("scroll", { bubbles: true }));
  changes(writes(LINES));
  pass(500);
  expect(view.scrollTop).toBe(scrollTop);
});

const said = (id: string): Change => ({
  type: "add",
  value: {
    item: { id, at: null, what: { type: "said", parts: [{ type: "text", value: "次" }] } },
    before: null,
  },
});

test("what the user sent has the conversation glide to its end", () => {
  const { view, changes } = start();
  others += 100;
  changes(said("1"));
  expect(rest(view)).toBeCloseTo(100);
  pass(48);
  expect(rest(view)).toBeLessThan(100);
  expect(rest(view)).toBeGreaterThan(0);
  pass(1000);
  expect(rest(view)).toBeLessThan(1);
});

test("what the user sent does not take them from where they read", () => {
  const { view, changes, scroll } = start();
  scroll(-300);
  const { scrollTop } = view;
  changes(said("1"));
  pass(500);
  expect(view.scrollTop).toBe(scrollTop);
});

test("what the user said before is there at once as it comes above the rest", () => {
  const { view, changes } = start();
  others += 100;
  changes({
    type: "add",
    value: { item: (said("-1") as { value: { item: Item } }).value.item, before: "0" },
  });
  expect(rest(view)).toBe(0);
});

test("with Reduce Motion what the user sent is there at once", () => {
  isStill = true;
  const { view, changes } = start();
  others += 100;
  changes(said("1"));
  expect(rest(view)).toBe(0);
});

// WebKit lays out a page without them for a moment.
test("nothing an answer is drawn in is new as it becomes an item, or is all in sight", () => {
  const { view, changes } = start();
  changes(writes("これは **太字** で、その次の文。"));
  pass(900);
  const all = () => [...view.querySelectorAll(".answer")[1].querySelectorAll("*")];
  const before = all();
  expect(before).toHaveLength(5);
  const item = answer("1", "これは **太字** で、その次の文。");
  changes({ type: "written" }, { type: "add", value: { item, before: null } });
  pass(1500);
  expect(view.querySelector(".arriving")).toBeNull();
  expect(all().every((element, at) => element === before[at])).toBe(true);
  changes(writes("次"));
  pass(300);
  expect(all().every((element, at) => element === before[at])).toBe(true);
});

test("that something is new is not the user", () => {
  const { view, changes } = start();
  changes(writes(LINES));
  pass(3000);
  view.scrollTop -= 300;
  changes({ type: "add", value: { item: command, before: null } });
  expect(rest(view)).toBeLessThan(1);
});

test("less than there was is not the user", () => {
  const { view, changes } = start();
  changes(writes(LINES));
  pass(3000);
  others -= 50;
  view.dispatchEvent(new Event("scroll", { bubbles: true }));
  others += 100;
  resized();
  expect(rest(view)).toBeLessThan(1);
});

test("a button to answer with stays where it is", () => {
  const { view, changes, asks } = start();
  changes(writes(LINES));
  pass(300);
  asks();
  // Its place goes by the end of the conversation.
  Object.defineProperty(view.querySelector(".asked")!.children[0], "offsetTop", {
    get: () => view.scrollHeight,
  });
  changes(writes(LINES));
  for (let time = 0; time < 500; time += 16) {
    pass(16);
    expect(rest(view)).toBe(0);
  }
});

test("says that it thinks until the first letter comes", () => {
  const { view, changes } = start();
  pass(600);
  const thinks = () => view.querySelector(".working") !== null;
  expect(thinks()).toBe(true);
  changes(writes("| あ | い |"));
  pass(500);
  expect(thinks()).toBe(true);
  changes(writes("\n| - | - |\n"));
  pass(100);
  expect(thinks()).toBe(false);
});

test("what is done next shows below an answer that still comes in sight", () => {
  const { view, changes } = start();
  changes(writes("これから見ます。"));
  pass(200);
  changes(
    { type: "written" },
    { type: "add", value: { item: answer("1", "これから見ます。"), before: null } },
    { type: "add", value: { item: command, before: null } },
  );
  pass(48);
  expect(view.querySelector(".arriving")?.textContent).toBe("これから見ます。");
  expect(view.querySelector(".working")).toBeNull();
  pass(900);
  expect(view.querySelector(".arriving")).toBeNull();
  expect(view.querySelectorAll(".answer")[1].textContent).toBe("これから見ます。");
  pass(600);
  expect(view.querySelector(".working")?.textContent).toContain("ls");
});

test("one that was stopped or given up does not go on", () => {
  const { view, changes } = start();
  changes(writes("これから見ます。"));
  pass(200);
  changes(
    { type: "written" },
    { type: "add", value: { item: answer("1", "これから見ます", true), before: null } },
  );
  expect(view.querySelector(".arriving")).toBeNull();
  expect(view.querySelector("[data-cut=true]")?.textContent).toBe("これから見ます…");
  changes(writes("もう一度"));
  pass(200);
  expect(view.querySelector(".arriving")).not.toBeNull();
  changes({ type: "written" });
  expect(view.querySelector(".arriving")).toBeNull();
});

// Half of what shows: the window but for what the box covers.
const HALF = (WINDOW - COVERED) / 2;

test("offers the way back once the end is out of sight, until the user is there", () => {
  const { below, scroll } = start();
  expect(below()).toBeNull();
  scroll(-HALF);
  expect(below()).toBeNull();
  scroll(-1);
  expect(below()).toBe("read");
  // It does not go halfway.
  scroll(HALF - 10);
  expect(below()).toBe("read");
  scroll(100);
  expect(below()).toBeNull();
});

const add = (item: Item, before: string | null = null): Change => ({
  type: "add",
  value: { item, before },
});
const item = (id: string, what: Item["what"]): Item => ({ id, at: null, what });
const byWorker = (did: Did) => item(did, { type: "worker", worker: 1, did, output: false });
const failed = { says: "失敗", why: null, files: [], goesOn: null };

test.each<[string, Change]>([
  ["an answer", add(answer("1", "はい"))],
  ["what failed", add(item("t", { type: "trouble", ...failed } as Item["what"]))],
  ["that a worker is done", add(byWorker("finished"))],
])("says that %s is new, however little the user went up", (_, change) => {
  const { below, changes, scroll } = start();
  scroll(-20);
  expect(below()).toBeNull();
  changes(change);
  expect(below()).toBe("new");
  scroll(1000);
  expect(below()).toBeNull();
  // It was seen.
  scroll(-300);
  expect(below()).toBe("read");
});

test("says that a question is new", () => {
  const { below, asks, scroll } = start();
  scroll(-300);
  // Its place is by the end.
  vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockReturnValue(others);
  asks();
  expect(below()).toBe("new");
});

test("an answer is new from its first letter, and only once", () => {
  const { below, changes, scroll } = start();
  scroll(-300);
  changes(writes(" "));
  pass(100);
  expect(below()).toBe("read");
  changes(writes(LINES));
  pass(100);
  expect(below()).toBe("new");
  scroll(10_000);
  scroll(-300);
  expect(below()).toBe("read");
  changes(writes("続き"), { type: "written" }, add(answer("1", `${LINES}続き`)));
  pass(5000);
  expect(below()).toBe("read");
});

test.each<[string, Change]>([
  ["what a Bot does", add(command)],
  ["what a Bot does with a worker", add(byWorker("started"))],
  ["what was said before", add(answer("before", "前の前"), "0")],
])("does not say that %s is new", (_, change) => {
  const { below, changes, scroll } = start();
  scroll(-300);
  changes(change);
  expect(below()).toBe("read");
});

test("a failure is new each time", () => {
  const { below, now, scroll } = start();
  now({ type: "failed", value: failed });
  scroll(-20);
  now({ type: "working" });
  expect(below()).toBeNull();
  now({ type: "failed", value: failed });
  expect(below()).toBe("new");
});

test("does not offer the way to an end that is in sight again", () => {
  const { below, scroll } = start();
  scroll(-20);
  others += 300;
  resized();
  expect(below()).toBe("read");
  others -= 320;
  resized();
  expect(below()).toBeNull();
});

test("goes back to the end by a glide of the last window, and follows again", () => {
  others = 5000;
  const { view, below, changes, scroll, toEnd } = start();
  scroll(-4000);
  toEnd();
  expect(below()).toBeNull();
  expect(rest(view)).toBe(WINDOW);
  pass(100);
  expect(rest(view)).toBeGreaterThan(WINDOW / 10);
  expect(rest(view)).toBeLessThan(WINDOW / 2);
  pass(1000);
  expect(rest(view)).toBeLessThan(1);
  changes(writes(LINES));
  pass(3000);
  expect(rest(view)).toBeLessThan(1);
  expect(below()).toBeNull();
});

test("the user can stop it on the way", () => {
  others = 5000;
  const { view, scroll, toEnd } = start();
  scroll(-4000);
  toEnd();
  pass(50);
  scroll(-30);
  const { scrollTop } = view;
  pass(1000);
  expect(view.scrollTop).toBe(scrollTop);
});

test("is at the end at once with less motion", () => {
  isStill = true;
  const { view, scroll, toEnd } = start();
  scroll(-500);
  toEnd();
  expect(rest(view)).toBe(0);
});

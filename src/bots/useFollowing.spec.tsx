import { act, render } from "@testing-library/react";
import { createRef } from "react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Change, Item, Question } from "./backend";
import { Conversation } from "./Conversation";
import { type Talk, told } from "./talk";

// How high the window is, and each line of an answer. jsdom lays nothing out.
const WINDOW = 500;
const LINE = 27;
// How high all but the answer that comes in sight is, below and above it.
let others: number;
let top: number;

const linesOf = (view: Element) => view.querySelectorAll(".arriving p").length;
const heightOf = (view: Element) => others + LINE * linesOf(view);

let resized = () => {};
beforeEach(() => {
  others = 1000;
  top = 0;
  vi.useFakeTimers();
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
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
    },
  })!;
  let asked: Question | null = null;
  const bot = { id: "a", name: "Hako", mark: 0 } as never;
  const frames = createRef<HTMLDivElement>();
  const drawn = (talk: Talk) => (
    <Conversation
      talk={talk}
      bots={[bot]}
      bot={bot}
      name="Hako"
      atWork
      toEnd={0}
      covered={0}
      isAlone={false}
      onNearTop={nothing}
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
    changes(...value: Change[]) {
      talk = told(talk, "a", { bot: "a", type: "changed", value })!;
      rerender(drawn(talk));
    },
    asks() {
      asked = question as never;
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

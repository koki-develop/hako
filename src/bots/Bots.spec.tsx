import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Asked } from "./asking/choosing";
import type {
  Awaited,
  Became,
  Did,
  Begin,
  Change,
  Changes,
  Command,
  Field,
  Item,
  Note,
  News,
  OfBot,
  Output,
  Part,
  OfSchedule,
  Passed,
  Question,
  Row,
  Schedule,
  Runs,
  State,
  Tool,
  Trouble,
  Waiting,
  Wanted,
  What,
  WorkerAsks,
  WorkerRow,
} from "./backend";
import { Bots } from "./Bots";
import { named } from "./who";

type Call = { command: string; args: Record<string, unknown> };

const row = (id: string, name: string, more: Partial<Row> = {}): Row => ({
  id,
  name,
  mark: 0,
  says: "",
  asks: false,
  unread: false,
  atWork: false,
  awaits: false,
  workers: [],
  expanded: false,
  ...more,
});
const plain = (value: string): Part[] => [{ type: "text", value }];
const answer = (id: string, text: string): Item => ({
  id,
  at: null,
  what: { type: "answer", text, cut: false },
});
const trouble = (says: string, more: Partial<Trouble> = {}): Trouble => ({
  says,
  why: null,
  files: [],
  goesOn: null,
  ...more,
});
const UNKNOWN: Runs = { chosen: { model: null, effort: null }, now: null, models: [] };

const step = (id: string, tool: Tool, end: object | null = {}): Item => {
  const done = { at: null, outcome: "done", created: false, added: 0, removed: 0, output: true };
  const what = { type: "step", tool, end: end && { ...done, ...end } };
  return { id, at: null, what: what as Item["what"] };
};

let calls: Call[];
let begins: Runs;
let states: Record<string, State>;
let outputs: Record<string, Output>;
const scrollIntoView = vi.fn();
let begin: Begin;
let kept: Record<string, Item[]>;
// The mark that the next Bot gets.
let nextMark: number;
let takes: boolean | Promise<boolean>;
// What the Bots are to do, and whether changes to them are kept.
let tasks: Record<string, string>;
let keeps: boolean;
let notes: Note[];
let schedules: Schedule[];
// When what there is to change is there.
let answers: Promise<void> | undefined;
let opens: Promise<void> | undefined;
// Whether macOS has a browser that opens a page.
let opensPage: boolean;
let earlier: Item[][];
let news: Channel<News>;
// What Rust finds for what is typed after a slash, and when.
let commands: (typed: string, first: boolean) => Command[] | Promise<Command[]>;

beforeEach(() => {
  // There is nothing to scroll in jsdom.
  Element.prototype.scrollIntoView = scrollIntoView;
  scrollIntoView.mockClear();
  calls = [];
  begins = UNKNOWN;
  states = {};
  begin = {
    rows: [row("a", "Hako"), row("b", "ghasec", { mark: 1 })],
    open: "a",
    setup: null,
    drafts: {},
    choosings: {},
    returned: {},
  };
  kept = { a: [], b: [answer("b1", "**二つ目**です")] };
  nextMark = 2;
  takes = true;
  tasks = { b: "短く。" };
  keeps = true;
  notes = [];
  schedules = [];
  answers = undefined;
  opens = undefined;
  opensPage = true;
  outputs = {};
  earlier = [];
  commands = () => [];
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  Object.defineProperty(document, "fonts", {
    value: { ready: Promise.resolve() },
    configurable: true,
  });
  // jsdom lays nothing out, and ProseMirror asks where the letters are.
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  Range.prototype.getBoundingClientRect = () => new DOMRect();
  mockIPC((command, args) => {
    calls.push({ command, args: args as Record<string, unknown> });
    const { id } = args as { id: string };
    if (command === "follow_bots") {
      news = (args as { news: Channel<News> }).news;
      return begin;
    }
    if (command === "open_bot") {
      const tells = () => tell(id, "opened", kept[id] ?? []);
      return opens ? opens.then(tells) : tells();
    }
    if (command === "say_to_bot") return takes;
    if (command === "open_page_of_question" && !opensPage) throw new Error("no browser");
    if (command === "commands_of_bot") {
      const { typed, first } = args as { typed: string; first: boolean };
      return commands(typed, first);
    }
    if (command === "free_mark_for_bot") return nextMark;
    if (command === "make_bot") {
      const { name, mark } = args as { name: string; mark: number };
      kept.c = [];
      return name === "\u200b" ? null : row("c", name, { mark });
    }
    if (command === "setup_of_bot") {
      const setup = { task: tasks[id] ?? "", schedules, notes };
      return answers ? answers.then(() => setup) : setup;
    }
    if (command === "set_up_bot") {
      if (!keeps) throw new Error("no room");
      const { name = "", mark } = (args as { changes: Changes }).changes;
      const is = begin.rows.find((row) => row.id === id)!;
      return { ...is, name: name.trim() || is.name, mark: mark ?? is.mark };
    }
    if (command === "output_of_step") return outputs[(args as { step: string }).step] ?? null;
    if (command === "earlier_with_bot") return earlier.shift() ?? [];
  });
});

function tell(bot: string, type: "opened", items: Item[]) {
  news.onmessage({
    bot,
    type,
    value: {
      title: [LOGIN, TESTS].find(({ id }) => id === bot)?.title ?? null,
      items,
      writing: "",
      compacting: null,
      state: states[bot] ?? { type: "idle" },
      queue: [],
      held: null,
      runs: begins,
      asking: [],
      known: [],
      awaits: [],
    },
  });
}

async function settle() {
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
}

async function start() {
  render(<Bots />);
  await settle();
}

async function changes(...value: Change[]) {
  news.onmessage({ bot: "a", type: "changed", value });
  await settle();
}

async function queued(...texts: string[]) {
  const value: Waiting[] = texts.map((text) => ({ id: `id-${text}`, parts: plain(text) }));
  news.onmessage({ bot: "a", type: "queue", value });
  await settle();
}

async function runs(value: Runs) {
  news.onmessage({ bot: "a", type: "runs", value });
  await settle();
}

async function returns(bot: string, number: number, text: string) {
  news.onmessage({ bot, type: "returned", value: { number, parts: plain(text) } });
  await settle();
}

async function now(value: State, atWork: boolean) {
  news.onmessage({ bot: "a", type: "now", value });
  news.onmessage({ bot: "a", type: "row", value: row("a", "Hako", { atWork }) });
  await settle();
}

function callsOf(command: string) {
  return calls.filter((call) => call.command === command).map(({ args }) => args);
}

// The lines in the box to write in.
function lines(of = box()): string[] {
  return [...of.querySelectorAll("p")].map(({ textContent }) => textContent ?? "");
}

function box(name = "Hako"): HTMLElement {
  return screen.getByRole("textbox", { name: `${named(name)}にメッセージ` });
}

async function write(text: string, to = box()) {
  const event = new Event("paste", { cancelable: true, bubbles: true });
  const getData = (type: string) => (type === "text/plain" ? text : "");
  const clipboardData = { getData, files: [] };
  fireEvent(to, Object.assign(event, { clipboardData }));
  await settle();
}

async function empty() {
  fireEvent.keyDown(box(), { key: "a", ctrlKey: true });
  fireEvent.keyDown(box(), { key: "Backspace" });
  await settle();
}

const send = () => screen.getByRole<HTMLButtonElement>("button", { name: "送信" });

// Whether the Bot stands on the box to write in.
function stands(): boolean {
  return document.querySelector<HTMLElement>(".composer .perched")?.dataset.up === "true";
}

test("shows each line that a command printed on its own, and an answer as Markdown has it", async () => {
  const text = "Usage: a\n  b=1\n  c=2";
  kept.a = [{ id: "0", at: null, what: { type: "printed", text } }, answer("1", text)];
  await start();
  const breaks = [...document.querySelectorAll(".answer")].map(
    (shown) => shown.querySelectorAll("br").length,
  );
  expect(breaks).toEqual([2, 0]);
});

test("has the Bot stand on the box until something is said", async () => {
  await start();
  expect(stands()).toBe(true);
  await write("やあ");
  expect(stands()).toBe(true);
  const said: Item = { id: "1", at: null, what: { type: "said", parts: plain("やあ") } };
  await changes({ type: "add", value: { item: said, before: null } });
  expect(stands()).toBe(false);
  // It was held back, and is in the box again.
  await changes({ type: "remove", value: "1" });
  expect(stands()).toBe(true);
  await queued("まだ");
  expect(stands()).toBe(false);
  await queued();
  expect(stands()).toBe(true);
});

test("has the Bot that is open stand there, and none where something was said", async () => {
  kept.b = [];
  await start();
  const shown = () => document.querySelector(".perched svg")!.getAttribute("data-kind");
  expect(shown()).toBe("box");
  fireEvent.click(screen.getByRole("button", { name: "ghasec" }));
  await settle();
  expect(shown()).toBe("post");
  expect(stands()).toBe(true);
  cleanup();
  kept.b = [answer("b1", "はい")];
  begin.open = "b";
  await start();
  expect(stands()).toBe(false);
});

test("has the Bot stand there while it gets ready, and not while something shows", async () => {
  await start();
  await now({ type: "preparing" }, false);
  expect(stands()).toBe(true);
  await now({ type: "working" }, true);
  expect(stands()).toBe(false);
});

test("opens the Bot that was open last, and shows the window with it", async () => {
  begin.open = "b";
  await start();
  expect(screen.getByText("二つ目").tagName).toBe("STRONG");
  expect(callsOf("window_ready")).toHaveLength(1);
  const current = screen.getByRole("button", { current: true });
  expect(current.textContent).toContain("ghasec");
});

test("opens the worker that was open before Hako restarted", async () => {
  kept["a/w1"] = [answer("2", "直しました")];
  begin.rows = [row("a", "Hako", { workers: [LOGIN], expanded: true })];
  begin.open = "a/w1";
  await start();
  expect(callsOf("open_bot")).toEqual([{ id: "a/w1" }]);
  expect(callsOf("window_ready")).toHaveLength(1);
  expect(current()).toBe(LOGIN.title);
});

test("goes to the Bot of a notice, and to the end of what it said", async () => {
  await start();
  const opened = () =>
    calls.filter(({ command }) => command === "open_bot").map(({ args }) => args.id);
  await act(async () => news.onmessage({ bot: "b", type: "goTo" }));
  await settle();
  expect(opened()).toEqual(["a", "b"]);
  expect(screen.getByRole("main").textContent).toContain("二つ目です");

  const view = document.querySelector(".conversation")!;
  Object.defineProperties(view, { scrollHeight: { value: 1000 }, clientHeight: { value: 100 } });
  const says = async (id: string) => {
    const add: Change = { type: "add", value: { item: answer(id, id), before: null } };
    news.onmessage({ bot: "b", type: "changed", value: [add] });
    await settle();
  };
  await says("b2");
  expect(view.scrollTop).toBe(900);
  // The user reads what is above.
  view.scrollTop = 200;
  fireEvent.scroll(view);
  await says("b3");
  expect(view.scrollTop).toBe(200);
  await act(async () => news.onmessage({ bot: "b", type: "goTo" }));
  await settle();
  expect(view.scrollTop).toBe(900);
});

// The way back to the end, which stays in the page as it fades.
const toEnd = () => document.querySelector<HTMLButtonElement>(".to-end")!;
const offersEnd = () => toEnd().dataset.below !== undefined;

// Has the conversation be higher than the window, which jsdom has no way to tell.
async function goUp() {
  const view = document.querySelector(".conversation")!;
  Object.defineProperties(view, {
    scrollHeight: { value: 1000, configurable: true },
    clientHeight: { value: 400, configurable: true },
  });
  view.scrollTop = 600;
  fireEvent.scroll(view);
  view.scrollTop = 100;
  fireEvent.scroll(view);
  await settle();
  return view;
}

test("a button goes back to the end, and leaves the keyboard in the box", async () => {
  kept.a = [answer("0", "前の返答")];
  await start();
  await write("書きかけ");
  box().focus();
  expect(offersEnd()).toBe(false);
  const view = await goUp();
  expect(offersEnd()).toBe(true);
  expect(toEnd().getAttribute("aria-label")).toBe("一番下に移動");
  await changes({ type: "add", value: { item: answer("1", "はい"), before: null } });
  expect(toEnd().getAttribute("aria-label")).toBe("一番下に移動、未読あり");
  // As the pointer is over it, and for Tab.
  fireEvent.wheel(toEnd(), { deltaY: 50 });
  expect(view.scrollTop).toBe(150);
  const { DOCUMENT_POSITION_FOLLOWING } = Node;
  expect(view.compareDocumentPosition(toEnd())).toBe(DOCUMENT_POSITION_FOLLOWING);
  expect(toEnd().compareDocumentPosition(box())).toBe(DOCUMENT_POSITION_FOLLOWING);
  // A press that is not prevented would take the keyboard.
  expect(fireEvent.mouseDown(toEnd())).toBe(false);
  fireEvent.click(toEnd());
  await settle();
  expect(view.scrollTop).toBeGreaterThan(100);
  expect(offersEnd()).toBe(false);
  expect(document.activeElement).toBe(box());
  expect(box().textContent).toBe("書きかけ");
});

test("the button to the end gives the keyboard to the box as it goes", async () => {
  await start();
  await goUp();
  toEnd().focus();
  fireEvent.click(toEnd());
  await settle();
  expect(document.activeElement).toBe(box());
});

test("the button to the end is of the conversation that shows", async () => {
  await start();
  await goUp();
  expect(offersEnd()).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "ghasec" }));
  await settle();
  expect(offersEnd()).toBe(false);
});

test("a notice closes what was open in the list, and the place to make a Bot", async () => {
  await start();
  const goTo = async (bot: string) => {
    await act(async () => news.onmessage({ bot, type: "goTo" }));
    await settle();
  };
  await menuOf(/^ghasec$/, "名前を変更");
  expect(nameField().value).toBe("ghasec");
  await goTo("a");
  expect(screen.queryByRole("textbox", { name: "名前" })).toBeNull();
  expect(document.activeElement).toBe(box());

  await asksToMake();
  nameField();
  await goTo("b");
  expect(screen.queryByRole("textbox", { name: "名前" })).toBeNull();
  expect(screen.getByRole("main").textContent).toContain("二つ目です");

  // Two at once: the last one shows.
  await act(async () => {
    news.onmessage({ bot: "a", type: "goTo" });
    news.onmessage({ bot: "b", type: "goTo" });
  });
  await settle();
  expect(screen.getByRole("main").textContent).toContain("二つ目です");
});

test("goes to the Bot of a notice that was pressed before the page was there", async () => {
  const begins = begin;
  let answers = () => {};
  begin = new Promise<Begin>((resolve) => {
    answers = () => resolve(begins);
  }) as unknown as Begin;
  render(<Bots />);
  await settle();
  news.onmessage({ bot: "b", type: "goTo" });
  answers();
  await settle();
  const opened = calls.filter(({ command }) => command === "open_bot");
  expect(opened.map(({ args }) => args.id)).toEqual(["b"]);
});

test("sends what is written with Return, and is empty then", async () => {
  await start();
  await write("やあ\n\n元気？");
  expect(callsOf("keep_draft").pop()).toEqual({
    id: "a",
    draft: plain("やあ\n\n元気？"),
    took: null,
  });
  fireEvent.keyDown(box(), { key: "Enter" });
  await settle();
  expect(callsOf("say_to_bot")).toEqual([
    { id: "a", parts: plain("やあ\n\n元気？"), answers: false },
  ]);
  expect(box().textContent).toBe("");
  expect(callsOf("keep_draft").pop()).toEqual({ id: "a", draft: null, took: null });
});

test("does not send with the Return that ends a conversion, nor what is blank", async () => {
  await start();
  expect(send().disabled).toBe(true);
  await write(" \n ");
  expect(send().disabled).toBe(true);
  fireEvent.keyDown(box(), { key: "Enter" });
  await write("変換");
  fireEvent.keyDown(box(), { key: "Enter", keyCode: 229 });
  fireEvent.keyDown(box(), { key: "Enter", isComposing: true });
  await settle();
  expect(callsOf("say_to_bot")).toEqual([]);
  expect(send().disabled).toBe(false);
});

test("sends with a Return that comes right after a conversion", async () => {
  await start();
  await write("変換");
  fireEvent.compositionStart(box());
  fireEvent.compositionEnd(box());
  fireEvent.keyDown(box(), { key: "Enter", keyCode: 229 });
  expect(callsOf("say_to_bot")).toEqual([]);
  fireEvent.keyDown(box(), { key: "Enter", metaKey: true });
  expect(callsOf("say_to_bot")).toEqual([]);
  fireEvent.keyDown(box(), { key: "Enter" });
  await settle();
  expect(callsOf("say_to_bot")).toEqual([{ id: "a", parts: plain("変換"), answers: false }]);
});

test("does not keep what was sent when another Bot is opened at once", async () => {
  let reply: (said: boolean) => void = () => {};
  takes = new Promise((resolve) => (reply = resolve));
  await start();
  await write("やあ");
  fireEvent.click(send());
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "ghasec" }));
  await settle();
  reply(true);
  await settle();
  expect(box("ghasec")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Hako" }));
  await settle();
  expect(box().textContent).toBe("");
});

test("asks for what is above until there is enough to scroll, or no more", async () => {
  kept.a = [{ id: "3", at: null, what: { type: "trouble", ...trouble("") } }];
  earlier = [[answer("2", "二")], [answer("1", "一")]];
  await start();
  const asked = callsOf("earlier_with_bot").map(({ before }) => before);
  expect(asked).toEqual(["3", "2", "1"]);
  const shown = [...document.querySelectorAll(".answer")].map(({ textContent }) => textContent);
  expect(shown).toEqual(["一", "二"]);

  // Opened again, it has only the last ones again.
  fireEvent.click(screen.getByRole("button", { name: "ghasec" }));
  await settle();
  earlier = [[answer("2", "二")]];
  fireEvent.click(screen.getByRole("button", { name: "Hako" }));
  await settle();
  expect(document.querySelectorAll(".answer")).toHaveLength(1);
});

test("keeps what came from above when the Bot that is open is pressed again", async () => {
  kept.a = [answer("3", "三")];
  earlier = [[answer("2", "二")], [answer("1", "一")]];
  await start();
  const shown = () =>
    [...document.querySelectorAll(".answer")].map(({ textContent }) => textContent);
  expect(shown()).toEqual(["一", "二", "三"]);
  fireEvent.click(screen.getByRole("button", { name: "Hako" }));
  await settle();
  expect(shown()).toEqual(["一", "二", "三"]);
  // It gets ready again if it is not.
  expect(callsOf("open_bot")).toEqual([{ id: "a" }, { id: "a" }]);
  expect(callsOf("earlier_with_bot")).toHaveLength(3);
});

test("sends while the Bot is at work, and stops it when nothing is written", async () => {
  await start();
  expect(screen.queryByRole("button", { name: "停止" })).toBeNull();
  await now({ type: "working" }, true);
  fireEvent.click(screen.getByRole("button", { name: "停止" }));
  await settle();
  expect(callsOf("stop_bot")).toEqual([{ id: "a" }]);

  await write("次");
  fireEvent.click(send(), { detail: 1 });
  await settle();
  expect(callsOf("say_to_bot")).toEqual([{ id: "a", parts: plain("次"), answers: false }]);
  expect(callsOf("stop_bot")).toHaveLength(1);
  // The second click of a double click is on another button by now.
  fireEvent.click(screen.getByRole("button", { name: "停止" }), { detail: 2 });
  await settle();
  expect(callsOf("stop_bot")).toHaveLength(1);
});

test("stops with Escape, also when something is written, and not in a conversion", async () => {
  await start();
  await write("途中");
  fireEvent.keyDown(box(), { key: "Escape" });
  await now({ type: "working" }, true);
  fireEvent.keyDown(box(), { key: "Escape", isComposing: true });
  fireEvent.keyDown(box(), { key: "Escape", keyCode: 229 });
  await settle();
  expect(callsOf("stop_bot")).toEqual([]);
  fireEvent.keyDown(box(), { key: "Escape" });
  await settle();
  expect(callsOf("stop_bot")).toHaveLength(1);
  expect(lines()).toEqual(["途中"]);
});

test("stops with Escape from anywhere, unless it was for something there or is held", async () => {
  await start();
  await now({ type: "working" }, true);
  await queued("一");
  const conversation = document.querySelector<HTMLElement>(".conversation")!;
  conversation.focus();
  fireEvent.keyDown(conversation, { key: "Escape", isComposing: true });
  fireEvent.keyDown(conversation, { key: "Escape", repeat: true });
  fireEvent.keyDown(screen.getByRole("listitem", { name: "一" }), { key: "Escape" });
  // The key is still down, and the box has the keyboard again.
  fireEvent.keyDown(box(), { key: "Escape", repeat: true });
  await settle();
  expect(callsOf("stop_bot")).toEqual([]);
  fireEvent.keyDown(conversation, { key: "Escape" });
  await settle();
  expect(callsOf("stop_bot")).toHaveLength(1);
});

test("does not send what comes back with the second press of the button", async () => {
  await start();
  await now({ type: "working" }, true);
  const button = screen.getByRole("button", { name: "停止" });
  button.focus();
  // With the keyboard, which counts no presses.
  fireEvent.click(button, { detail: 0 });
  await returns("a", 1, "一");
  fireEvent.click(send(), { detail: 0 });
  await settle();
  expect(callsOf("say_to_bot")).toEqual([]);
  // The box has the keyboard by now.
  fireEvent.keyDown(box(), { key: "Enter" });
  await settle();
  expect(callsOf("say_to_bot")).toEqual([]);
  await write("二");
  fireEvent.click(send(), { detail: 0 });
  await settle();
  expect(callsOf("say_to_bot")).toHaveLength(1);
});

test("a press beside the text gives the box the keyboard", async () => {
  await start();
  await now({ type: "working" }, true);
  document.querySelector<HTMLElement>(".conversation")!.focus();
  fireEvent.mouseDown(document.querySelector(".controls")!);
  expect(document.activeElement).toBe(box());
  await queued("一");
  document.querySelector<HTMLElement>(".conversation")!.focus();
  fireEvent.mouseDown(screen.getByText("送信待ち"));
  expect(document.activeElement).toBe(box());
});

test("says above the box why a hook held back what is in it again", async () => {
  await start();
  const says = () => document.querySelector(".composer [role=status]")?.textContent;
  expect(says()).toBe("");
  await act(async () => news.onmessage({ bot: "a", type: "held", value: ["だめ", "ほか"] }));
  await returns("a", 1, "一");
  expect(says()).toBe("Claude Code の hook がメッセージをブロックしました。だめほか");
  // The reasons can be selected, which a press does.
  expect(fireEvent.mouseDown(screen.getByText("ほか"))).toBe(true);
  await act(async () => news.onmessage({ bot: "a", type: "held", value: null }));
  expect(says()).toBe("");
});

test("a press on empty space leaves the keyboard where the user writes", async () => {
  begin.rows = [row("a", "Hako", { expanded: true }), row("b", "ghasec")];
  kept.a = [answer("a1", "一つ目")];
  await start();
  // jsdom moves no keyboard with a press: whether the browser would is what it gets back.
  const list = screen.getByRole("list", { name: "Bot" });
  const sidebar = screen.getByRole("complementary");
  for (const space of [list, screen.getByText("ワーカーはありません"), sidebar]) {
    expect(fireEvent.mouseDown(space)).toBe(false);
  }
  // Where the user selects what was said, and scrolls with the keys.
  for (const place of [".answer", ".conversation"]) {
    expect(fireEvent.mouseDown(document.querySelector(place)!)).toBe(true);
  }

  await asksToMake();
  expect(fireEvent.mouseDown(screen.getByRole("main"))).toBe(false);
  expect(fireEvent.mouseDown(nameField())).toBe(true);
});

test("so does one in the setup of a Bot, but for the text of its notes", async () => {
  notes = [note("a.md", "一")];
  await start();
  await menuOf(/^ghasec$/, "設定");
  for (const space of [document.querySelector(".setup")!, screen.getByText("メモ")]) {
    expect(fireEvent.mouseDown(space)).toBe(false);
  }
  fireEvent.click(screen.getByRole("button", { name: "一 2025/12/24" }));
  expect(fireEvent.mouseDown(screen.getByText("Why:"))).toBe(true);
});

test("a press on who is open already gives the box the keyboard back", async () => {
  await start();
  await has([LOGIN]);
  for (const name of [/^Hako$/, new RegExp(LOGIN.title), new RegExp(LOGIN.title)]) {
    // WebKit takes it from the box, and gives it to no button.
    (document.activeElement as HTMLElement).blur();
    fireEvent.click(screen.getByRole("button", { name }));
    await settle();
    expect(document.activeElement?.getAttribute("role")).toBe("textbox");
  }
});

test("the box has the keyboard after the button was pressed with it", async () => {
  await start();
  await write("一");
  send().focus();
  fireEvent.click(send(), { detail: 0 });
  await settle();
  expect(document.activeElement).toBe(box());
});

test("is empty at once, and has what was not sent back", async () => {
  let reply: (said: boolean) => void = () => {};
  takes = new Promise((resolve) => (reply = resolve));
  await start();
  await write("やあ");
  fireEvent.click(send());
  expect(lines()).toEqual([""]);
  await write("次");
  reply(false);
  await settle();
  expect(lines()).toEqual(["やあ", "次"]);
});

test("shows the queue, has it read, and takes one out", async () => {
  await start();
  expect(screen.queryByRole("region", { name: "送信待ち" })).toBeNull();
  await now({ type: "working" }, true);
  await queued("一", "二");
  const rows = screen.getAllByRole("listitem", { name: /一|二/ });
  expect(rows.map((row) => row.firstChild?.textContent)).toEqual(["一", "二"]);
  fireEvent.click(screen.getAllByRole("button", { name: "入力欄に戻す" })[0]);
  fireEvent.click(screen.getAllByRole("button", { name: "送信を取り消す" })[1]);
  await settle();
  expect(callsOf("take_out_of_queue")).toEqual([
    { id: "a", said: "id-一", back: true },
    { id: "a", said: "id-二", back: false },
  ]);

  fireEvent.click(screen.getByRole("button", { name: "今すぐ送信" }));
  fireEvent.keyDown(box(), { key: "Enter", metaKey: true });
  await settle();
  expect(callsOf("read_queue_now")).toEqual([{ id: "a" }, { id: "a" }]);
  await write("途中");
  fireEvent.keyDown(box(), { key: "Enter", metaKey: true });
  await queued();
  await empty();
  fireEvent.keyDown(box(), { key: "Enter", metaKey: true });
  await settle();
  expect(callsOf("read_queue_now")).toHaveLength(2);
  expect(callsOf("say_to_bot")).toEqual([]);
});

test("has a text of the queue in the conversation once it is read", async () => {
  await start();
  await now({ type: "working" }, true);
  await queued("一", "二");
  expect(screen.getAllByText("一")).toHaveLength(1);
  const what: What = { type: "said", parts: [{ type: "text", value: "一" }] };
  await changes({ type: "add", value: { item: { id: "id-一", at: null, what }, before: null } });
  await queued("二");
  const read = screen.getAllByText("一");
  expect(read.map((text) => text.closest(".queue"))).toEqual([null]);
  expect(screen.getByText("二").closest(".queue")).not.toBeNull();
});

test("takes one out of the queue with a double click, and not the next one", async () => {
  await start();
  await now({ type: "working" }, true);
  await queued("一", "二");
  for (const name of ["送信を取り消す", "入力欄に戻す"]) {
    const [button, next] = screen.getAllByRole("button", { name });
    fireEvent.click(button, { detail: 1 });
    fireEvent.click(next, { detail: 2 });
  }
  await settle();
  expect(callsOf("take_out_of_queue").map(({ said }) => said)).toEqual(["id-一", "id-一"]);
});

test("has back all that was not sent, also at the same moment", async () => {
  const replies: ((said: boolean) => void)[] = [];
  await start();
  for (const text of ["一", "二"]) {
    takes = new Promise((resolve) => replies.push(resolve));
    await write(text);
    fireEvent.keyDown(box(), { key: "Enter" });
    await settle();
  }
  replies.forEach((reply) => reply(false));
  await settle();
  expect(lines()).toHaveLength(2);
  expect(lines()).toEqual(expect.arrayContaining(["一", "二"]));
  expect(callsOf("keep_draft").every(({ took }) => took === null)).toBe(true);
});

test("puts what comes back above what is written, once", async () => {
  begin.returned = { a: [{ number: 1, parts: plain("一\n二") }] };
  begin.drafts = { a: plain("途中") };
  await start();
  expect(lines()).toEqual(["一", "二", "途中"]);
  expect(callsOf("keep_draft").pop()).toEqual({ id: "a", draft: plain("一\n二\n途中"), took: 1 });
  await returns("a", 2, "零");
  expect(lines()).toEqual(["零", "一", "二", "途中"]);
  expect(callsOf("keep_draft").pop()?.took).toBe(2);
  await write("。");
  expect(callsOf("keep_draft").pop()?.took).toBeNull();
});

test("takes back only once what Rust tells and begins with", async () => {
  const answered = { ...begin, returned: { a: [{ number: 1, parts: plain("一") }] } };
  let resolve: (begin: Begin) => void = () => {};
  begin = new Promise((answer) => (resolve = answer)) as unknown as Begin;
  render(<Bots />);
  await returns("a", 1, "一");
  resolve(answered);
  await settle();
  expect(lines()).toEqual(["一"]);
});

test("does not take in twice what Rust tells late, and does not undo it", async () => {
  begin.returned = { a: [{ number: 1, parts: plain("一") }] };
  await start();
  await returns("a", 1, "一");
  expect(lines()).toEqual(["一"]);
  const undo = () => {
    fireEvent.keyDown(box(), { key: "z", metaKey: true });
    fireEvent.keyDown(box(), { key: "z", ctrlKey: true });
  };
  undo();
  expect(lines()).toEqual(["一"]);
  // Nor with what was there before the box was empty.
  await write("途中");
  await empty();
  expect(lines()).toEqual([""]);
  await returns("a", 2, "二");
  expect(lines()).toEqual(["二"]);
  undo();
  expect(lines()).toEqual(["二"]);
});

test("gives each Bot back its own once it is open, and not in a conversion", async () => {
  begin.open = "b";
  await start();
  await returns("a", 1, "一");
  expect(box("ghasec").textContent).toBe("");
  expect(callsOf("keep_draft")).toEqual([]);
  fireEvent.click(screen.getByRole("button", { name: "Hako" }));
  await settle();
  expect(lines()).toEqual(["一"]);

  fireEvent.compositionStart(box());
  await returns("a", 2, "二");
  expect(lines()).toEqual(["一"]);
  fireEvent.compositionEnd(box());
  await act(() => new Promise((resolve) => setTimeout(resolve, 100)));
  expect(lines()).toEqual(["二", "一"]);
});

test("goes on with what is written when the Bot gets another name", async () => {
  await start();
  await write("途中");
  const before = box();
  fireEvent.compositionStart(before);
  news.onmessage({ bot: "a", type: "row", value: row("a", "箱") });
  await returns("a", 1, "戻る");
  expect(box("箱")).toBe(before);
  expect(lines(box("箱"))).toEqual(["途中"]);
  fireEvent.compositionEnd(before);
  await act(() => new Promise((resolve) => setTimeout(resolve, 100)));
  expect(lines(box("箱"))).toEqual(["戻る", "途中"]);
  fireEvent.keyDown(before, { key: "z", ctrlKey: true });
  await settle();
  expect(lines(box("箱"))).toEqual(["戻る", ""]);
});

test("leaves the keyboard where the user answers when the Bot gets another name", async () => {
  await start();
  await asks(choices);
  free().focus();
  news.onmessage({ bot: "a", type: "row", value: row("a", "箱", { asks: true }) });
  await settle();
  expect(box("箱")).toBeTruthy();
  expect(document.activeElement).toBe(free());
});

test("the queue can be used with the keyboard alone", async () => {
  await start();
  const up = () => fireEvent.keyDown(box(), { key: "Tab", shiftKey: true });
  const focused = () => document.activeElement?.getAttribute("aria-label");
  const press = async (key: string) => {
    fireEvent.keyDown(document.activeElement!, { key });
    await settle();
  };
  up();
  await settle();
  expect(document.activeElement).toBe(box());
  await now({ type: "working" }, true);
  await queued("一", "二", "三");
  up();
  await settle();
  expect(focused()).toBe("三");
  await press("ArrowDown");
  await press("ArrowUp");
  expect(focused()).toBe("二");
  await press("Delete");
  expect(callsOf("take_out_of_queue").pop()).toEqual({ id: "a", said: "id-二", back: false });
  // Before it is gone, the next press is for the next one.
  expect(focused()).toBe("三");
  // It is gone, or was read.
  await queued("一", "三");
  expect(focused()).toBe("三");
  await queued("一");
  expect(focused()).toBe("一");
  await press("Escape");
  expect(document.activeElement).toBe(box());
  expect(callsOf("stop_bot")).toEqual([]);

  up();
  await settle();
  await press("Enter");
  expect(callsOf("take_out_of_queue").pop()).toEqual({ id: "a", said: "id-一", back: true });
  expect(document.activeElement).toBe(box());
  up();
  await settle();
  fireEvent.keyDown(document.activeElement!, { key: "Enter", metaKey: true });
  await settle();
  expect(callsOf("read_queue_now")).toHaveLength(1);
  await queued();
  expect(document.activeElement).toBe(box());

  // VoiceOver can go to a button in a text, and presses that then.
  await queued("三");
  const drop = screen.getByRole("button", { name: "送信を取り消す" });
  drop.focus();
  await settle();
  expect(document.activeElement).toBe(drop);
  const asked = callsOf("take_out_of_queue").length;
  expect(fireEvent.keyDown(drop, { key: "Enter" })).toBe(true);
  await settle();
  expect(callsOf("take_out_of_queue")).toHaveLength(asked);

  // The button goes away with the queue.
  await queued("四");
  screen.getByRole("button", { name: "今すぐ送信" }).focus();
  await queued();
  expect(document.activeElement).toBe(box());
});

const KNOWN: Runs = {
  chosen: { model: null, effort: null },
  now: { model: "opus-5", effort: "high" },
  models: [
    { value: "default", id: "sonnet-5", name: "Default", efforts: ["low", "high"] },
    { value: "opus", id: "opus-5", name: "Opus", efforts: ["low", "high"] },
    { value: "haiku", id: "haiku-5", name: "Haiku", efforts: [] },
  ],
};

test("shows what a Bot runs with once it is known, and chooses something else", async () => {
  await start();
  expect(screen.queryByRole("button", { name: /モデル|effort/ })).toBeNull();
  await runs(KNOWN);
  fireEvent.click(screen.getByRole("button", { name: "モデル Opus" }), { detail: 1 });
  const rows = screen.getAllByRole("menuitemradio");
  expect(rows.map(({ textContent }) => textContent)).toEqual(["デフォルト", "Opus", "Haiku"]);
  expect(rows.map((row) => row.getAttribute("aria-checked"))).toEqual(["true", "false", "false"]);
  fireEvent.click(rows[2]);
  await settle();
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(box());
  const chosen = { model: "haiku", effort: null };
  expect(callsOf("choose_for_bot")).toEqual([{ id: "a", choice: chosen }]);

  await runs({ ...KNOWN, chosen, now: { model: "haiku-5", effort: null } });
  expect(screen.getByRole("button", { name: "モデル Haiku" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /effort/ })).toBeNull();
});

test("closes a menu without a choice, and Escape stops nothing then", async () => {
  await start();
  await now({ type: "working" }, true);
  await runs(KNOWN);
  const model = () => fireEvent.click(screen.getByRole("button", { name: "モデル Opus" }));
  const menu = () => screen.queryByRole("menu")?.getAttribute("aria-label") ?? null;
  model();
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(box());
  model();
  expect(menu()).toBe("モデル");
  model();
  expect(menu()).toBeNull();
  model();
  fireEvent.mouseDown(document.body);
  expect(menu()).toBeNull();
  fireEvent.click(document.body);
  model();
  fireEvent.blur(window);
  expect(menu()).toBeNull();
  // Nothing is lit once the pointer left the menu.
  fireEvent.click(screen.getByRole("button", { name: "モデル Opus" }), { detail: 1 });
  fireEvent.mouseMove(screen.getByRole("menuitemradio", { name: "Haiku" }));
  fireEvent.mouseLeave(screen.getByRole("menu"));
  fireEvent.keyDown(document.activeElement!, { key: "Enter" });
  await settle();
  expect(menu()).toBeNull();
  expect(callsOf("choose_for_bot")).toEqual([]);
  expect(callsOf("stop_bot")).toEqual([]);
});

test("a press on a link only closes the menu, and the window stays what it is", async () => {
  kept.a = [answer("1", "[行き先](https://a.example/)")];
  await start();
  await runs(KNOWN);
  fireEvent.click(screen.getByRole("button", { name: "モデル Opus" }));
  const link = screen.getByRole("link", { name: "行き先" });
  fireEvent.mouseDown(link);
  // False when the page does not go there.
  expect(fireEvent.click(link)).toBe(false);
  expect(screen.queryByRole("menu")).toBeNull();
  expect(callsOf("open_link")).toEqual([]);

  // One of the right button ends in no click, and the next click is for the page.
  fireEvent.click(screen.getByRole("button", { name: "モデル Opus" }));
  fireEvent.mouseDown(link, { button: 2 });
  expect(screen.queryByRole("menu")).toBeNull();
  fireEvent.click(link);
  expect(callsOf("open_link")).toHaveLength(1);
});

test("a menu is open anew when there is something else to choose", async () => {
  await start();
  await now({ type: "working" }, true);
  await runs({ ...KNOWN, chosen: { model: null, effort: "high" } });
  fireEvent.click(screen.getByRole("button", { name: "effort High" }), { detail: 0 });
  expect(document.activeElement?.textContent).toBe("High");
  const models = KNOWN.models.map((model) => ({ ...model, efforts: ["low"] }));
  await runs({ ...KNOWN, models, now: { model: "opus-5", effort: "low" } });
  expect(document.activeElement?.textContent).toBe("デフォルト");
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  await settle();
  expect(screen.queryByRole("menu")).toBeNull();
  expect(callsOf("stop_bot")).toEqual([]);
});

test("goes back to the choice after `/model`, though it is still the one chosen", async () => {
  await start();
  const chosen = { model: "opus", effort: null };
  await runs({ ...KNOWN, chosen, now: { model: "haiku-5", effort: null } });
  fireEvent.click(screen.getByRole("button", { name: "モデル Haiku" }));
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Opus" }));
  await settle();
  expect(callsOf("choose_for_bot")).toEqual([{ id: "a", choice: chosen }]);
});

test("gives the box the keyboard when a menu or its button goes away", async () => {
  await start();
  await runs(KNOWN);
  fireEvent.click(screen.getByRole("button", { name: "effort High" }));
  await runs({ ...KNOWN, now: { model: "haiku-5", effort: null } });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(box());
  // The text that had it was read meanwhile.
  await now({ type: "working" }, true);
  await queued("一");
  screen.getByRole("listitem", { name: "一" }).focus();
  fireEvent.click(screen.getByRole("button", { name: "モデル Haiku" }));
  await queued();
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(document.activeElement).toBe(box());
});

test("begins with what a Bot runs with when it is opened again", async () => {
  begins = { ...KNOWN, chosen: { model: "opus", effort: "low" } };
  await start();
  fireEvent.click(screen.getByRole("button", { name: "モデル Opus" }));
  expect(screen.getByRole("menuitemradio", { checked: true }).textContent).toBe("Opus");
});

test("a press on the other button only closes the menu", async () => {
  await start();
  await runs(KNOWN);
  const press = (name: string) => {
    const button = screen.getByRole("button", { name });
    fireEvent.mouseDown(button);
    fireEvent.click(button);
    return screen.queryAllByRole("menu").map((menu) => menu.getAttribute("aria-label"));
  };
  expect(press("モデル Opus")).toEqual(["モデル"]);
  expect(press("effort High")).toEqual([]);
  expect(press("effort High")).toEqual(["effort"]);
  expect(press("effort High")).toEqual([]);
});

test("a menu can be used with the keyboard alone", async () => {
  await start();
  await runs(KNOWN);
  const button = screen.getByRole("button", { name: "effort High" });
  button.focus();
  fireEvent.click(button, { detail: 0 });
  const press = (key: string, more = {}) =>
    fireEvent.keyDown(document.activeElement!, { key, ...more });
  const focused = () => document.activeElement?.textContent;
  expect(focused()).toBe("デフォルト");
  // The press that opened it.
  press("Enter", { repeat: true });
  press("ArrowUp");
  expect(focused()).toBe("デフォルト");
  press("End");
  press("ArrowDown");
  expect(focused()).toBe("High");
  press("ArrowUp");
  expect(focused()).toBe("Low");
  press("Enter");
  await settle();
  const choice = { model: null, effort: "low" };
  expect(callsOf("choose_for_bot")).toEqual([{ id: "a", choice }]);
  expect(document.activeElement).toBe(button);
});

test("keeps what is written to each Bot", async () => {
  begin.drafts = { b: plain("前の") };
  await start();
  await write("途中");
  fireEvent.click(screen.getByRole("button", { name: "ghasec" }));
  await settle();
  expect(box("ghasec").textContent).toBe("前の");
  fireEvent.click(screen.getByRole("button", { name: "Hako" }));
  await settle();
  expect(box().textContent).toBe("途中");
});

test("shows what comes of it", async () => {
  await start();
  const said: Item = {
    id: "1",
    at: null,
    what: {
      type: "said",
      parts: [
        { type: "command", value: "/release" },
        { type: "text", value: " 0.6.0" },
      ],
    },
  };
  await changes({ type: "add", value: { item: said, before: null } });
  await now({ type: "working" }, true);
  expect(document.querySelector(".said")?.innerHTML).toBe(
    "<code>/release</code><span> 0.6.0</span>",
  );
  expect(document.querySelector(".working")?.textContent).toBe("");
  await changes({ type: "writes", value: "**こ" }, { type: "writes", value: "ん" });
  expect(document.querySelector(".working")).toBeNull();
  // What comes next can belong to the last letter, which waits for it.
  expect(screen.getByText("こ").closest("strong")).not.toBeNull();
  await changes(
    { type: "written" },
    { type: "add", value: { item: answer("2", "**こんにちは**"), before: null } },
  );
  await now({ type: "idle" }, false);
  expect(screen.queryByText("こ")).toBeNull();
  expect(document.querySelectorAll(".answer")).toHaveLength(1);
});

test("opens what was done, and what came out of it", async () => {
  outputs.edit = {
    type: "changes",
    value: { created: false, hunks: [{ oldStart: 3, newStart: 3, lines: ["-a", "+b"] }] },
  };
  outputs.run = { type: "text", value: "ok\n" };
  outputs.long = { type: "text", value: "" };
  const at = "2026-12-24T00:00:00Z";
  kept.a = [
    { ...step("read", { type: "read", path: "/a.md" }, { output: false }), at },
    step("edit", { type: "edit", path: "/a/tray.rs" }, { added: 1, removed: 1 }),
    step(
      "run",
      { type: "run", command: "cargo test" },
      { outcome: "failed", at: "2026-12-24T00:02:00Z" },
    ),
    step("stopped", { type: "run", command: "sleep 9" }, { outcome: "stopped", output: false }),
  ];
  await start();
  const line = screen.getByRole("button", { name: /^tray\.rsを編集し/, expanded: false });
  expect(line.textContent).toBe(
    "tray.rsを編集し、2件のコマンドを実行しました +1 −1 1件失敗しました  2分",
  );
  fireEvent.click(line);
  // After the two Bots.
  const said = () => {
    const items = screen.getAllByRole("listitem").slice(2);
    return items.map((item) => item.textContent.replace(/ +/g, " ").trim());
  };
  expect(said()).toEqual([
    "a.mdを読み取りました",
    "tray.rsを編集しました +1 −1",
    "cargo test 失敗しました",
    "sleep 9 停止しました",
  ]);
  expect(screen.queryByRole("button", { name: /a\.md/ })).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: /^tray\.rsを編集しました/ }));
  scrollIntoView.mockClear();
  fireEvent.click(screen.getByRole("button", { name: /^cargo test/ }));
  await settle();
  // Out from behind the box to write in.
  const shown = scrollIntoView.mock.contexts.map((it) => (it as Element).textContent);
  expect(shown).toEqual([expect.stringMatching(/^tray/), expect.stringMatching(/ok\n$/)]);
  expect(said()[1]).toBe("tray.rsを編集しました +1 −1 3−a3+b");
  fireEvent.click(screen.getByRole("button", { name: "出力をコピー" }));
  expect(calls[calls.length - 1]).toMatchObject({
    command: "copy_from_bot",
    args: { text: "ok\n" },
  });

  const long = step("long", { type: "run", command: "ls\npwd" });
  await changes({ type: "add", value: { item: long, before: null } });
  fireEvent.click(screen.getByRole("button", { name: /^ls/ }));
  await settle();
  expect(said()[4]).toBe("ls lspwd出力はありません");

  outputs.several = { type: "text", value: "a.md\n" };
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(236);
  vi.spyOn(Element.prototype, "scrollHeight", "get").mockReturnValue(400);
  const several = step("several", { type: "run", command: "cd /a\nls" });
  await changes({ type: "add", value: { item: several, before: null } });
  fireEvent.click(screen.getByRole("button", { name: /^cd/ }));
  await settle();
  expect(said()[5]).toBe("cd /a cd /alsa.md");
  // It fades out below, where there is more of it.
  const whole = screen.getAllByRole("region", { name: "コマンド" }).pop()!;
  expect(whole.dataset).toMatchObject({ from: "start", more: "true" });

  // Nothing came out that Hako could ask for.
  const asked = calls.length;
  fireEvent.click(screen.getByRole("button", { name: /^sleep 9/ }));
  expect(said()[3]).toBe("sleep 9 停止しました sleep 9");
  expect(calls).toHaveLength(asked);
  fireEvent.click(screen.getByRole("button", { name: /^sleep 9/ }));
  expect(said()[3]).toBe("sleep 9 停止しました");
});

test("leaves what is open as it is while more ends", async () => {
  outputs.two = { type: "text", value: "ok" };
  const one = (end: object | null) => step("one", { type: "run", command: "one" }, end);
  kept.a = [one(null), step("two", { type: "run", command: "two" })];
  await start();
  fireEvent.click(screen.getByRole("button", { name: "two" }));
  await settle();
  const output = screen.getByText("ok");

  // The first one took longer.
  await changes({ type: "replace", value: one({}) });
  await changes({
    type: "add",
    value: { item: step("three", { type: "read", path: "/a" }), before: null },
  });
  expect(screen.getByRole("button", { name: "2件のコマンドを実行しました" })).toBeTruthy();
  expect(screen.getByText("ok")).toBe(output);
  expect(calls.filter(({ command }) => command === "output_of_step")).toHaveLength(1);
});

test("says in the list what each Bot does and whether there is something new", async () => {
  await start();
  expect(screen.queryByRole("img")).toBeNull();
  news.onmessage({ bot: "b", type: "row", value: row("b", "ghasec", { atWork: true }) });
  await settle();
  expect(screen.getByRole("img", { name: "実行中" })).toBeTruthy();
  const says = "見つけた a です";
  news.onmessage({ bot: "b", type: "row", value: row("b", "ghasec", { unread: true, says }) });
  await settle();
  expect(screen.getByRole("img", { name: "未読" })).toBeTruthy();
  expect(screen.getByText("見つけた a です")).toBeTruthy();
});

test("does not lose what Rust tells before it answers with the list", async () => {
  const answered = begin;
  let resolve: (begin: Begin) => void = () => {};
  begin = new Promise((answer) => (resolve = answer)) as unknown as Begin;
  render(<Bots />);
  await settle();
  news.onmessage({ bot: "b", type: "row", value: row("b", "ghasec", { says: "一言" }) });
  resolve(answered);
  await settle();
  expect(screen.getByText("一言")).toBeTruthy();
});

test("tells Rust whether the user looks at it", async () => {
  await start();
  calls = [];
  fireEvent.blur(window);
  fireEvent.focus(window);
  await settle();
  expect(callsOf("bots_in_front")).toEqual([{ inFront: false }, { inFront: true }]);
});

const command: Question = {
  id: "q1",
  item: null,
  filled: null,
  sentence: "このコマンドの実行を許可しますか？",
  description: "push する",
  shown: { type: "code", text: "git push\nls" },
};
const plan: Question = {
  id: "q2",
  item: null,
  filled: null,
  sentence: "この計画で進めますか？",
  description: null,
  shown: { type: "plan", text: "# 計画\n\n1. 読む\n\n```sh\nls\n```" },
};

async function asks(value: Question) {
  news.onmessage({ bot: "a", type: "now", value: { type: "asks", value } });
  news.onmessage({ bot: "a", type: "row", value: row("a", "Hako", { says: value.sentence }) });
  await settle();
}

const pressed = (name: string) => screen.getByRole("button", { name });
// A press does nothing right after the question came.
const later = () => act(() => new Promise((resolve) => setTimeout(resolve, 520)));

test("asks before it runs a command, and takes no press that was not meant for it", async () => {
  await start();
  await asks(command);
  const frame = screen.getByRole("form", { name: "このコマンドの実行を許可しますか？" });
  expect(frame.textContent).toContain("push する");
  expect(frame.querySelector("pre")?.textContent).toBe("git pushls");
  // In the list too.
  expect(screen.getAllByText("このコマンドの実行を許可しますか？").length).toBeGreaterThan(1);
  fireEvent.click(pressed("許可"));
  await settle();
  expect(callsOf("answer_bot")).toEqual([]);
  await later();
  fireEvent.click(pressed("許可"));
  await settle();
  expect(callsOf("answer_bot")).toEqual([{ id: "a", question: "q1", answer: { type: "yes" } }]);
});

test("takes an answer from the keyboard, but not with Return alone", async () => {
  await start();
  await asks(command);
  await later();
  fireEvent.keyDown(box(), { key: "Enter" });
  await settle();
  expect(callsOf("answer_bot")).toEqual([]);
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  expect(document.activeElement).toBe(pressed("許可"));
  fireEvent.keyDown(pressed("許可"), { key: "ArrowLeft" });
  expect(document.activeElement).toBe(pressed("拒否"));
  fireEvent.keyDown(pressed("拒否"), { key: "Escape" });
  expect(document.activeElement).toBe(box());
  // Only back to the box, where Escape stops the Bot.
  expect(callsOf("stop_bot")).toEqual([]);
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  fireEvent.keyDown(pressed("許可"), { key: "ArrowLeft" });
  fireEvent.click(pressed("拒否"));
  await settle();
  expect(callsOf("answer_bot")).toEqual([{ id: "a", question: "q1", answer: { type: "no" } }]);
  expect(document.activeElement).toBe(box());
});

test("gives the keyboard back when nothing waits for an answer any more", async () => {
  await start();
  await asks(command);
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  await now({ type: "working" }, true);
  expect(document.activeElement).toBe(box());
});

test("goes between the answers to a plan, and not to the code in it", async () => {
  await start();
  await asks(plan);
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  fireEvent.keyDown(pressed("承認"), { key: "ArrowLeft" });
  expect(document.activeElement).toBe(pressed("修正を依頼"));
});

test("sends what was written before the question came as usual", async () => {
  await start();
  await write("途中");
  await later();
  await later();
  await asks(command);
  expect(screen.getByRole("form")).toBeTruthy();
  fireEvent.click(send());
  await settle();
  expect(callsOf("say_to_bot")).toEqual([{ id: "a", parts: plain("途中"), answers: false }]);
});

test("sends what is written in the place of an answer", async () => {
  await start();
  await asks(plan);
  await later();
  expect(screen.getByRole("heading", { name: "計画" })).toBeTruthy();
  fireEvent.click(pressed("修正を依頼"));
  await settle();
  expect(callsOf("answer_bot")).toEqual([]);
  expect(document.activeElement).toBe(box());
  expect(screen.getByText("修正内容を入力")).toBeTruthy();
  expect(box().getAttribute("aria-placeholder")).toBe("修正内容を入力");
  await write("1 はやめて");
  fireEvent.click(send());
  await now({ type: "working" }, true);
  expect(callsOf("say_to_bot")).toEqual([{ id: "a", parts: plain("1 はやめて"), answers: true }]);
  expect(screen.queryByRole("form")).toBeNull();
  expect(screen.queryByText("修正内容を入力")).toBeNull();
});

test("does not ask while the user writes something else", async () => {
  await start();
  await write("途中");
  await asks(command);
  expect(screen.queryByRole("form")).toBeNull();
  await later();
  await write("まだ");
  await later();
  expect(screen.queryByRole("form")).toBeNull();
  // It answers nothing, as the user has not seen what is asked.
  fireEvent.click(send());
  await settle();
  expect(callsOf("say_to_bot")).toMatchObject([{ answers: false }]);
  await later();
  expect(screen.getByRole("form")).toBeTruthy();
});

test("stops a Bot that asks", async () => {
  await start();
  await asks(command);
  const stop = screen.getByRole("button", { name: "停止" });
  expect(stop.dataset.quiet).toBe("true");
  fireEvent.click(stop);
  fireEvent.keyDown(box(), { key: "Escape" });
  await settle();
  expect(callsOf("stop_bot")).toHaveLength(2);
});

test("keeps a line of what was refused and of a plan, which opens", async () => {
  const refused = step("1", { type: "run", command: "git push\nls" }, { outcome: "refused" });
  const approved: Item = {
    id: "2",
    at: null,
    what: { type: "plan", text: "# 計画", reply: "approved" },
  };
  kept.a = [refused, approved];
  await start();
  fireEvent.click(pressed("git pushを拒否しました"));
  expect(document.querySelector("pre")?.textContent).toBe("git pushls");
  fireEvent.click(pressed("計画を承認しました"));
  expect(screen.getByRole("heading", { name: "計画" })).toBeTruthy();
});

const typed = (id: string, value: string): Item => ({
  id,
  at: null,
  what: { type: "said", parts: [{ type: "command", value }] },
});

test("says that the conversation is made shorter, and has the summary then", async () => {
  outputs.sum = { type: "text", value: "1. **やること**\n   直す" };
  kept.a = [typed("1", "/compact")];
  await start();
  await now({ type: "working" }, true);
  await changes({ type: "compacts", value: new Date(Date.now() - 12_000).toISOString() });
  const working = () => document.querySelector(".working")?.textContent;
  // It counts once a second.
  await vi.waitFor(() => expect(working()).toMatch(/^コンテキストを圧縮しています1[123]秒$/));

  const item: Item = { id: "sum", at: null, what: { type: "compacted", took: 38_400 } };
  await changes({ type: "compacts", value: null }, { type: "add", value: { item, before: null } });
  await now({ type: "idle" }, false);
  expect(working()).toBeUndefined();
  const line = pressed("コンテキストを圧縮しました 38秒");
  expect(calls.some(({ command }) => command === "output_of_step")).toBe(false);
  fireEvent.click(line);
  await settle();
  expect(screen.getByText("やること").tagName).toBe("STRONG");
  fireEvent.click(line);
  expect(screen.queryByText("やること")).toBeNull();
});

test("opens an answer in a form that it does not know", async () => {
  outputs.chart = { type: "text", value: '{\n  "type": "chart"\n}' };
  kept.a = [{ id: "chart", at: null, what: { type: "unknown" } }];
  await start();
  const line = pressed("Hako が対応していない形式の返答です");
  expect(screen.getAllByRole("status")[0].textContent).toBe(line.textContent);
  fireEvent.click(line);
  await settle();
  expect(document.querySelector("pre")!.textContent).toBe(outputs.chart.value);
  fireEvent.click(line);
  expect(document.querySelector("pre")).toBeNull();
});

test("says why the conversation is not shorter, and that it was cleared", async () => {
  const failed = trouble("コンテキストを圧縮できませんでした。", { why: "API Error: 500" });
  kept.a = [
    { id: "1", at: null, what: { type: "trouble", ...failed } },
    typed("4", "/clear"),
    { id: "5", at: null, what: { type: "cleared" } },
  ];
  await start();
  const said = [...document.querySelector(".column")!.children].map((item) => item.textContent);
  expect(said).toEqual([
    "コンテキストを圧縮できませんでした。API Error: 500",
    "/clear",
    "会話をリセットしました",
  ]);
});

const choices: Question = {
  id: "q3",
  item: "asked",
  filled: null,
  sentence: "色は？",
  description: null,
  shown: {
    type: "choices",
    questions: [
      {
        question: "色は？",
        several: false,
        options: [
          { label: "赤", description: "明るい" },
          { label: "青", description: null },
        ],
      },
      { question: "形は？", several: true, options: [{ label: "丸", description: null }] },
    ],
  },
};
const asked = (reply: Extract<Item["what"], { type: "asked" }>["reply"]): Item => ({
  id: "asked",
  at: null,
  what: { type: "asked", questions: ["色は？", "形は？"], reply },
});
const free = () => screen.getByPlaceholderText<HTMLTextAreaElement>("自由に入力");
const active = () => document.activeElement?.textContent;

test("lets the user choose, one question at a time", async () => {
  await start();
  await asks(choices);
  await later();
  const sends = () => screen.getAllByRole<HTMLButtonElement>("button", { name: "送信" })[0];
  expect(sends().disabled).toBe(true);
  fireEvent.click(screen.getByRole("radio", { name: /青/ }));
  expect(screen.getByRole("form", { name: "形は？" })).toBeTruthy();
  expect(screen.getByText("2 / 2")).toBeTruthy();
  fireEvent.click(screen.getByRole("checkbox", { name: "丸" }));
  fireEvent.change(free(), { target: { value: "三角" } });
  fireEvent.click(pressed("前の質問"));
  expect(screen.getByRole("radio", { name: /青/, checked: true })).toBeTruthy();
  fireEvent.click(sends());
  await settle();
  const answer = { type: "chosen", value: [["青"], ["丸", "三角"]] };
  expect(callsOf("answer_bot")).toEqual([{ id: "a", question: "q3", answer }]);
});

test("lets the user choose with the keyboard alone", async () => {
  await start();
  await asks(choices);
  await later();
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  expect(document.activeElement).toBe(free());
  fireEvent.keyDown(free(), { key: "ArrowUp" });
  expect(active()).toBe("青");
  fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
  fireEvent.keyDown(free(), { key: "ArrowDown" });
  expect(document.activeElement).toBe(box());
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  fireEvent.change(free(), { target: { value: "緑" } });
  fireEvent.keyDown(free(), { key: "Enter" });
  expect(active()).toBe("丸");
  fireEvent.click(document.activeElement!);
  fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
  fireEvent.keyDown(free(), { key: "Enter" });
  await settle();
  expect(callsOf("answer_bot")).toMatchObject([{ answer: { value: [["緑"], ["丸"]] } }]);
  expect(document.activeElement).toBe(box());
});

test("shows what was answered, and what was not with what was chosen by then", async () => {
  await start();
  await asks(choices);
  fireEvent.click(screen.getByRole("radio", { name: /赤/ }));
  await now({ type: "working" }, true);
  await changes({ type: "add", value: { item: asked({ type: "skipped" }), before: null } });
  fireEvent.click(pressed("2件の質問をスキップしました"));
  expect(screen.getByText("赤").tagName).toBe("DD");
  const value = [["青"], ["丸", "三角"]];
  await changes({ type: "replace", value: asked({ type: "answers", value }) });
  expect(screen.getByRole("group", { name: "自分" }).textContent).toBe("色は？青形は？丸、三角");
});

test("shows what the workers wait for below all else, each answered on its own", async () => {
  const waits = (number: number): WorkerAsks => ({
    worker: `a/w${number}`,
    title: `仕事${number}`,
    wish: "のワーカーがコマンドの実行の許可を求めています",
    question: { ...command, id: `w${number}` },
  });
  await start();
  await asks(command);
  news.onmessage({ bot: "a", type: "asking", value: [waits(2), waits(1)] });
  await settle();
  const names = () => screen.getAllByRole("form").map((form) => form.getAttribute("aria-label"));
  expect(names()).toEqual([
    "このコマンドの実行を許可しますか？",
    "「仕事2」のワーカーがコマンドの実行の許可を求めています",
    "「仕事1」のワーカーがコマンドの実行の許可を求めています",
  ]);
  await later();
  const yes = () => screen.getAllByRole("button", { name: "許可" });
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  expect(document.activeElement).toBe(yes()[2]);
  // It can be behind the box to write in.
  expect(scrollIntoView.mock.contexts).toEqual([screen.getAllByRole("form")[2], yes()[2]]);
  fireEvent.keyDown(yes()[2], { key: "ArrowUp" });
  expect(document.activeElement).toBe(yes()[1]);
  fireEvent.keyDown(yes()[1], { key: "ArrowDown" });
  fireEvent.keyDown(yes()[2], { key: "ArrowDown" });
  expect(document.activeElement).toBe(box());

  fireEvent.click(yes()[2]);
  news.onmessage({ bot: "a", type: "asking", value: [waits(2)] });
  await settle();
  // The next one is in its place, and was not meant.
  fireEvent.click(yes()[1]);
  await settle();
  const answer = { type: "yes" };
  expect(callsOf("answer_bot")).toEqual([{ id: "a/w1", question: "w1", answer }]);
});

test("has what was chosen when the window opens again", async () => {
  await start();
  await asks(choices);
  fireEvent.click(screen.getByRole("radio", { name: /青/ }));
  await settle();
  const [{ item, asked: chosen }] = callsOf("keep_choosing");
  cleanup();
  begin = { ...begin, choosings: { [item as string]: chosen as Asked } };
  await start();
  await asks(choices);
  expect(screen.getByRole("form", { name: "形は？" })).toBeTruthy();
});

test("the keyboard goes along to the question before and after", async () => {
  await start();
  await asks(choices);
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  fireEvent.change(free(), { target: { value: "緑" } });
  fireEvent.click(pressed("次の質問"));
  expect(active()).toBe("丸");
  fireEvent.click(pressed("前の質問"));
  expect(active()).toBe("赤明るい");
  // Not when it is elsewhere.
  box().focus();
  fireEvent.click(pressed("次の質問"));
  expect(document.activeElement).toBe(box());
});

test("answers with what is written where the user presses Return, not with what was chosen", async () => {
  await start();
  await asks(choices);
  fireEvent.click(pressed("次の質問"));
  fireEvent.click(screen.getByRole("checkbox", { name: "丸" }));
  // There is still the one before.
  fireEvent.click(pressed("次の質問"));
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  fireEvent.change(free(), { target: { value: "緑" } });
  fireEvent.click(screen.getByRole("radio", { name: /青/ }));
  await later();
  free().focus();
  fireEvent.keyDown(free(), { key: "Enter" });
  expect(active()).toBe("送信");
  fireEvent.click(document.activeElement!);
  await settle();
  expect(callsOf("answer_bot")).toMatchObject([{ answer: { value: [["緑"], ["丸"]] } }]);
});

test("takes nothing for an answer that was not meant as one", async () => {
  await start();
  await asks(choices);
  await later();
  // The second press of a double click is where the next question shows by then.
  fireEvent.click(screen.getByRole("radio", { name: /青/ }), { detail: 1 });
  fireEvent.click(screen.getByRole("checkbox", { name: "丸" }), { detail: 2 });
  expect(screen.getByRole("checkbox", { name: "丸", checked: false })).toBeTruthy();
  // Return is held down.
  const option = screen.getByRole("checkbox", { name: "丸" });
  expect(fireEvent.keyDown(option, { key: "Enter", repeat: true })).toBe(false);
  // Escape gives up a conversion.
  free().focus();
  fireEvent.keyDown(free(), { key: "Escape", isComposing: true });
  expect(document.activeElement).toBe(free());
});

test("goes through the lines of what is written before it leaves it", async () => {
  await start();
  await asks(choices);
  free().focus();
  fireEvent.change(free(), { target: { value: "一\n二" } });
  free().setSelectionRange(0, 0);
  expect(fireEvent.keyDown(free(), { key: "ArrowDown" })).toBe(true);
  expect(document.activeElement).toBe(free());
  free().setSelectionRange(3, 3);
  fireEvent.keyDown(free(), { key: "ArrowDown" });
  expect(document.activeElement).toBe(box());
});

test("the keys stay in what is written while a worker waits below it", async () => {
  await start();
  await asks(choices);
  const question = { ...command, id: "w1" };
  news.onmessage({
    bot: "a",
    type: "asking",
    value: [{ worker: "a/w1", title: "仕事", wish: "", question }],
  });
  await settle();
  free().focus();
  fireEvent.change(free(), { target: { value: "一\n二" } });
  free().setSelectionRange(0, 0);
  fireEvent.keyDown(free(), { key: "ArrowDown" });
  expect(document.activeElement).toBe(free());
  free().setSelectionRange(3, 3);
  fireEvent.keyDown(free(), { key: "ArrowDown", isComposing: true });
  expect(document.activeElement).toBe(free());
  fireEvent.keyDown(free(), { key: "ArrowDown" });
  expect(active()).toBe("許可");
  // The pointer answers it, and the user goes on writing.
  free().focus();
  await later();
  fireEvent.click(pressed("許可"));
  await settle();
  expect(callsOf("answer_bot")).toMatchObject([{ id: "a/w1" }]);
  expect(document.activeElement).toBe(free());
  pressed("許可").focus();
  // It ends, and nothing is left to answer there.
  news.onmessage({ bot: "a", type: "asking", value: [] });
  await settle();
  expect(document.activeElement).toBe(box());
});

test("chooses and sends at once, as nothing moved", async () => {
  await start();
  const one = { ...choices, shown: { ...choices.shown, questions: [question("色は？")] } };
  await asks(one as Question);
  await later();
  fireEvent.click(screen.getByRole("radio", { name: "青" }), { detail: 1 });
  fireEvent.click(screen.getAllByRole("button", { name: "送信" })[0], { detail: 1 });
  await settle();
  expect(callsOf("answer_bot")).toMatchObject([{ answer: { value: [["青"]] } }]);
});

function question(question: string) {
  return { question, several: false, options: [{ label: "青", description: null }] };
}

const nameField = () => screen.getByRole<HTMLInputElement>("textbox", { name: "名前" });
const makeButton = () => screen.getByRole("button", { name: "作成" });
async function asksToMake() {
  fireEvent.click(makeButton(), { detail: 1 });
  fireEvent.click(screen.getByRole("menuitem", { name: "Bot を作成…" }));
  await settle();
}

test("says what is made before it goes there, and closes without it", async () => {
  await start();
  const isOpen = () => makeButton().getAttribute("aria-expanded") === "true";
  const closes = [
    () => fireEvent.click(makeButton(), { detail: 1 }),
    () => fireEvent.keyDown(document.activeElement!, { key: "Escape" }),
    () => fireEvent.mouseDown(document.body),
  ];
  for (const close of closes) {
    fireEvent.click(makeButton(), { detail: 1 });
    await settle();
    expect(isOpen()).toBe(true);
    expect(screen.getByRole("menu", { name: "作成" }).textContent).toBe("Bot を作成…");
    expect(screen.queryByRole("textbox", { name: "名前" })).toBeNull();
    close();
    await settle();
    expect(isOpen()).toBe(false);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(document.activeElement).toBe(box());
  }
  // The press outside ends in a click, which is not for what is there.
  fireEvent.click(document.body);
});

test("goes there with the keyboard alone, and keeps what is written when asked again", async () => {
  await start();
  makeButton().focus();
  // As Return on the button does.
  fireEvent.click(makeButton(), { detail: 0 });
  fireEvent.keyDown(document.activeElement!, { key: "Enter" });
  await settle();
  expect(document.activeElement).toBe(nameField());
  expect(makeButton().getAttribute("aria-expanded")).toBe("false");
  fireEvent.change(nameField(), { target: { value: "調べ" } });
  makeButton().focus();
  await asksToMake();
  expect(document.activeElement).toBe(nameField());
  expect(nameField().value).toBe("調べ");
});

test("makes a Bot, and goes to it", async () => {
  await start();
  await asksToMake();
  expect(screen.queryByRole("button", { current: true })).toBeNull();
  expect(document.activeElement).toBe(nameField());
  await settle();
  expect(callsOf("bots_in_front").pop()).toEqual({ inFront: false });
  expect(nameField().placeholder).toBe("Bot の名前");
  const form = nameField().form!;
  const submit = form.querySelector<HTMLButtonElement>('button[type="submit"]')!;
  expect(submit.textContent).toBe("Bot を作成");
  expect(submit.disabled).toBe(true);
  fireEvent.change(nameField(), { target: { value: "調べもの" } });
  const task = screen.getByRole("textbox", { name: "役割とルール" });
  fireEvent.change(task, { target: { value: "比べる。\n短く。" } });
  const shown = form.querySelector(".bot-mark")!.innerHTML;
  fireEvent.submit(form);
  fireEvent.submit(form);
  await settle();
  // The first mark that neither of the two has.
  expect(callsOf("make_bot")).toEqual([{ name: "調べもの", mark: 2, task: "比べる。\n短く。" }]);
  const row = screen.getByRole("button", { name: "調べもの" });
  expect(row.querySelector(".bot-mark")!.innerHTML).toBe(shown);
  expect(callsOf("open_bot").pop()).toEqual({ id: "c" });
  expect(document.activeElement).toBe(box("調べもの"));
  expect(callsOf("bots_in_front").pop()).toEqual({ inFront: true });
});

const markButton = () => screen.getByRole("button", { name: /^アイコン/ });

test("makes a Bot with the mark that the user chose", async () => {
  await start();
  await asksToMake();
  // The first that neither of the two has, until another is chosen.
  expect(markButton().getAttribute("aria-label")).toBe("アイコン 宝箱");
  fireEvent.click(markButton());
  fireEvent.click(screen.getByRole("menuitemradio", { name: "鍋" }));
  expect(markButton().getAttribute("aria-label")).toBe("アイコン 鍋");
  expect(document.activeElement).toBe(nameField());
  // A colour that the pot alone has.
  expect(markButton().querySelector(".bot-mark")!.innerHTML).toContain("#e9b93b");
  fireEvent.change(nameField(), { target: { value: "調べもの" } });
  fireEvent.submit(nameField().form!);
  await settle();
  expect(callsOf("make_bot")).toEqual([{ name: "調べもの", mark: 10, task: "" }]);
  const row = screen.getByRole("button", { name: "調べもの" });
  expect(row.querySelector(".bot-mark")!.innerHTML).toContain("#e9b93b");
});

test("closes the marks alone with Escape, and the place to make a Bot with the next", async () => {
  await start();
  await asksToMake();
  fireEvent.click(markButton());
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(markButton().getAttribute("aria-label")).toBe("アイコン 宝箱");
  expect(document.activeElement).toBe(nameField());
  fireEvent.keyDown(nameField(), { key: "Escape" });
  await settle();
  expect(screen.queryByRole("textbox", { name: "名前" })).toBeNull();
});

test("goes back with Escape or to another Bot, and makes nothing", async () => {
  await start();
  await write("書きかけ");
  await asksToMake();
  fireEvent.keyDown(nameField(), { key: "Escape", isComposing: true });
  fireEvent.keyDown(nameField(), { key: "Escape", repeat: true });
  expect(nameField()).toBeTruthy();
  fireEvent.keyDown(nameField(), { key: "Escape" });
  await settle();
  expect(lines()).toEqual(["書きかけ"]);
  expect(callsOf("stop_bot")).toEqual([]);
  await asksToMake();
  fireEvent.click(screen.getByRole("button", { name: "ghasec" }));
  await settle();
  expect(box("ghasec")).toBeTruthy();
  expect(callsOf("make_bot")).toEqual([]);
});

test("has only the place to make a Bot when there is none", async () => {
  begin.rows = [];
  begin.open = null;
  await start();
  expect(callsOf("window_ready")).toHaveLength(1);
  fireEvent.keyDown(nameField(), { key: "Escape" });
  expect(nameField()).toBeTruthy();
});

test("stays when there is nothing to see in the name", async () => {
  await start();
  await asksToMake();
  fireEvent.change(nameField(), { target: { value: "\u200b" } });
  fireEvent.submit(nameField().form!);
  await settle();
  expect(nameField().value).toBe("\u200b");
});

test("cuts a long name, but not in the middle of a conversion", async () => {
  await start();
  await asksToMake();
  const long = "あ".repeat(50);
  fireEvent.compositionStart(nameField());
  fireEvent.input(nameField(), { target: { value: long } });
  expect(nameField().value).toBe(long);
  fireEvent.compositionEnd(nameField());
  expect(nameField().value).toBe("あ".repeat(40));
  fireEvent.input(nameField(), { target: { value: long } });
  expect(nameField().value).toBe("あ".repeat(40));
});

async function menuOf(name: RegExp, item: string) {
  fireEvent.contextMenu(screen.getByRole("button", { name }), { button: 2 });
  fireEvent.click(screen.getByRole("menuitem", { name: item }));
  await settle();
}

async function gone(bot: string) {
  news.onmessage({ bot, type: "gone" });
  await settle();
}

const dialog = () => screen.queryByRole("alertdialog");

test("asks before it deletes a Bot, and opens the one below or above", async () => {
  begin.rows = [
    row("a", "Hako"),
    row("b", "ghasec", { workers: [{ ...TESTS, id: "b/w1", runs: false, asks: true }] }),
    row("d", "ブログ"),
  ];
  begin.open = "b";
  kept.d = [];
  await start();
  await menuOf(/ghasec返事待ち/, "削除…");
  expect(dialog()!.textContent).toContain("「ghasec」を削除しますか？");
  expect(dialog()!.textContent).toContain(
    "会話とメモが削除されます。\nこの操作は取り消せません。\n実行中のワーカーも停止します。",
  );
  // Return is for no button, and Escape does not stop the Bot too.
  expect(document.activeElement).toBe(dialog());
  fireEvent.keyDown(dialog()!, { key: "Escape" });
  await settle();
  expect(dialog()).toBeNull();
  expect(callsOf("stop_bot")).toEqual([]);
  expect(document.activeElement).toBe(box("ghasec"));

  await menuOf(/ghasec返事待ち/, "削除…");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  await settle();
  expect(callsOf("delete_bot")).toEqual([{ id: "b" }]);
  await gone("b");
  expect(box("ブログ")).toBeTruthy();
  expect(document.activeElement).toBe(box("ブログ"));

  await menuOf(/^ブログ$/, "削除…");
  expect(dialog()!.textContent).not.toContain("ワーカー");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  await gone("d");
  expect(box("Hako")).toBeTruthy();
});

test("deletes several, and keeps the question, while the next one is not there yet", async () => {
  begin.rows = [row("a", "Hako"), row("b", "ghasec"), row("d", "ブログ")];
  kept.d = [];
  await start();
  let there = () => {};
  opens = new Promise((resolve) => (there = resolve));
  await menuOf(/^Hako$/, "削除…");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  expect(screen.queryByText("Hako")).toBeNull();
  await menuOf(/^ghasec$/, "削除…");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  await menuOf(/^ブログ$/, "削除…");
  there();
  await settle();
  expect(callsOf("delete_bot")).toEqual([{ id: "a" }, { id: "b" }]);
  expect(document.activeElement).toBe(dialog());
  fireEvent.keyDown(dialog()!, { key: "Escape" });
  await gone("a");
  await gone("b");
  expect(box("ブログ")).toBeTruthy();
});

test("goes to the next Bot from the place to make one when the open one is deleted", async () => {
  await start();
  await asksToMake();
  await menuOf(/^Hako$/, "削除…");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  await gone("a");
  fireEvent.keyDown(nameField(), { key: "Escape" });
  await settle();
  expect(box("ghasec")).toBeTruthy();
});

test("has only the place to make a Bot once the last one is deleted", async () => {
  begin.rows = [row("a", "Hako")];
  await start();
  await menuOf(/^Hako$/, "削除…");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  await gone("a");
  fireEvent.keyDown(nameField(), { key: "Escape" });
  expect(document.activeElement).toBe(nameField());
  // It could not be deleted.
  news.onmessage({ bot: "a", type: "row", value: row("a", "Hako") });
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "Hako" }));
  await settle();
  expect(box()).toBeTruthy();
});

test("leaves what is open when another Bot is deleted, which can come back", async () => {
  await start();
  await write("途中");
  await menuOf(/^ghasec$/, "削除…");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  await gone("b");
  expect(lines()).toEqual(["途中"]);
  expect(screen.queryByText("ghasec")).toBeNull();
  news.onmessage({ bot: "0", type: "row", value: row("0", "前") });
  await settle();
  const names = [...document.querySelectorAll(".bot strong")].map((name) => name.textContent);
  expect(names).toEqual(["前", "Hako"]);
});

async function rename(name: string) {
  fireEvent.contextMenu(screen.getByRole("button", { name }), { button: 2 });
  fireEvent.click(screen.getByRole("menuitem", { name: "名前を変更" }));
  await settle();
}

test("gives a Bot another name", async () => {
  await start();
  await rename("Hako");
  expect(document.activeElement).toBe(nameField());
  fireEvent.change(nameField(), { target: { value: "箱" } });
  fireEvent.keyDown(nameField(), { key: "Enter", keyCode: 229 });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  await settle();
  expect(callsOf("set_up_bot")).toEqual([{ id: "a", changes: { name: "箱" } }]);
  expect(box("箱")).toBeTruthy();
  // As Rust has it in the end.
  news.onmessage({ bot: "a", type: "row", value: row("a", "箱2") });
  await settle();
  expect(screen.getByRole("button", { name: "箱2" })).toBeTruthy();
});

const taskField = () =>
  screen.getByRole<HTMLTextAreaElement>("textbox", {
    name: "役割とルール",
  });
const save = () => screen.getByRole<HTMLButtonElement>("button", { name: "保存" });
const isCurrent = () => screen.getByRole("button", { current: true }).textContent;

test("shows what a Bot is, and keeps only what the user changed", async () => {
  await start();
  await menuOf(/^ghasec$/, "設定");
  expect(callsOf("setup_of_bot")).toEqual([{ id: "b" }]);
  expect(document.activeElement).toBe(nameField());
  expect(nameField().value).toBe("ghasec");
  expect(taskField().value).toBe("短く。");
  expect(markButton().getAttribute("aria-label")).toBe("アイコン 郵便ポスト");
  expect(isCurrent()).toContain("ghasec");
  expect(save().disabled).toBe(true);

  fireEvent.change(taskField(), { target: { value: "" } });
  expect(save().disabled).toBe(false);
  // As it was.
  fireEvent.change(taskField(), { target: { value: "短く。" } });
  expect(save().disabled).toBe(true);
  fireEvent.change(taskField(), { target: { value: "" } });
  fireEvent.click(save());
  await settle();
  expect(taskField().value).toBe("");
  expect(save().disabled).toBe(true);

  fireEvent.change(nameField(), { target: { value: " 箱 " } });
  fireEvent.click(markButton());
  fireEvent.click(screen.getByRole("menuitemradio", { name: "鍋" }));
  fireEvent.submit(nameField().form!);
  await settle();
  expect(callsOf("set_up_bot")).toEqual([
    { id: "b", changes: { task: "" } },
    { id: "b", changes: { name: " 箱 ", mark: 10 } },
  ]);
  expect(nameField().value).toBe("箱");
  expect(save().disabled).toBe(true);
  expect(isCurrent()).toContain("箱");
  expect(callsOf("open_bot")).toEqual([{ id: "a" }]);
});

test("does not give a Bot the name back that it had when its setup was opened", async () => {
  await start();
  await menuOf(/^ghasec$/, "設定");
  fireEvent.change(taskField(), { target: { value: "長く。" } });
  news.onmessage({ bot: "b", type: "row", value: row("b", "箱", { mark: 3 }) });
  await settle();
  expect(nameField().value).toBe("箱");
  fireEvent.click(save());
  await settle();
  expect(callsOf("set_up_bot")).toEqual([{ id: "b", changes: { task: "長く。" } }]);
});

test("takes a name that is as it was for none that the user changed", async () => {
  await start();
  await menuOf(/^ghasec$/, "設定");
  fireEvent.change(nameField(), { target: { value: "ghasec2" } });
  fireEvent.change(nameField(), { target: { value: "ghasec" } });
  news.onmessage({ bot: "b", type: "row", value: row("b", "箱") });
  await settle();
  expect(nameField().value).toBe("箱");
  expect(save().disabled).toBe(true);
  // No file is left of that.
  fireEvent.change(taskField(), { target: { value: " \n" } });
  fireEvent.click(save());
  await settle();
  expect(callsOf("set_up_bot")).toEqual([{ id: "b", changes: { task: " \n" } }]);
  expect(taskField().value).toBe("");
});

const daily = (id: string, name: string, paused = false): Schedule => ({
  id,
  name,
  when: "毎日 9:00",
  prompt: `${name}を**見て**`,
  paused,
});

test("shows what a Bot does at set times, which the user stops and deletes there", async () => {
  schedules = [daily("s1", "朝"), daily("s2", "夜", true)];
  await start();
  await menuOf(/^ghasec$/, "設定");
  const list = within(screen.getByRole("region", { name: "スケジュール" }));
  const lines = () => list.getAllByRole("listitem").map((line) => line.textContent);
  const isOn = () =>
    list.getAllByRole("switch").map((each) => each.getAttribute("aria-checked") === "true");
  expect(lines()).toEqual(["朝 毎日 9:00", "夜 毎日 9:00"]);
  expect(isOn()).toEqual([true, false]);

  fireEvent.click(list.getByRole("button", { name: "朝 毎日 9:00" }));
  expect(lines()[0]).toContain("朝を見て");

  // Rust says what comes of it.
  fireEvent.click(list.getByRole("switch", { name: "朝" }));
  await settle();
  expect(callsOf("pause_schedule")).toEqual([{ bot: "b", id: "s1", paused: true }]);
  expect(isOn()).toEqual([true, false]);
  const now = async (...value: Schedule[]) => {
    news.onmessage({ bot: "b", type: "schedules", value });
    await settle();
  };
  await now(daily("s1", "朝", true), daily("s2", "夜", true));
  expect(isOn()).toEqual([false, false]);
  fireEvent.click(list.getByRole("switch", { name: "夜" }));
  await settle();
  expect(callsOf("pause_schedule")[1]).toEqual({ bot: "b", id: "s2", paused: false });

  fireEvent.contextMenu(list.getByRole("button", { name: /^夜/ }), { button: 2 });
  fireEvent.click(screen.getByRole("menuitem", { name: "削除" }));
  await settle();
  expect(callsOf("delete_schedule")).toEqual([{ bot: "b", id: "s2" }]);
  expect(screen.queryByRole("menu")).toBeNull();
  await now();
  expect(list.queryAllByRole("listitem")).toHaveLength(0);
  expect(list.getByRole("status").textContent).toBe("スケジュールはありません");
});

test("shows a schedule that was made while that was on its way", async () => {
  await start();
  let answer!: () => void;
  answers = new Promise((resolve) => (answer = resolve));
  await menuOf(/^ghasec$/, "設定");
  news.onmessage({ bot: "b", type: "schedules", value: [daily("s1", "朝")] });
  answer();
  await settle();
  expect(screen.getByRole("switch", { name: "朝" })).toBeTruthy();
});

test("goes to what a Bot is once the rows are there", async () => {
  let answer!: () => void;
  const comes = new Promise<void>((resolve) => (answer = resolve));
  const found = begin;
  begin = comes.then(() => found) as unknown as Begin;
  render(<Bots />);
  await settle();
  news.onmessage({ bot: "b", type: "setup" });
  answer();
  await settle();
  expect(nameField().value).toBe("ghasec");
  fireEvent.click(screen.getByRole("button", { name: "閉じる" }));
  await settle();
  // The one that was open is behind it.
  expect(isCurrent()).toContain("Hako");
});

test("goes to what a Bot is from the launcher and from the line of a schedule", async () => {
  begin.setup = "a";
  await start();
  await settle();
  expect(nameField().value).toBe("Hako");
  await act(async () => {
    news.onmessage({ bot: "b", type: "setup" });
  });
  await settle();
  expect(nameField().value).toBe("ghasec");
  // The user reads no conversation on the way.
  expect(callsOf("open_bot")).toEqual([{ id: "a" }]);
  // Once more, from the launcher.
  fireEvent.change(taskField(), { target: { value: "書きかけ" } });
  await act(async () => news.onmessage({ bot: "b", type: "setup" }));
  await settle();
  expect(taskField().value).toBe("書きかけ");

  const what = {
    name: "朝",
    before: null,
    did: "created",
    when: "毎日 9:00",
    output: true,
  } as const;
  kept.a = [{ id: "1", at: null, what: { type: "schedule", ...what } }];
  fireEvent.click(screen.getByRole("button", { name: "Hako" }));
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "「Hako」の設定" }));
  await settle();
  expect(nameField().value).toBe("Hako");
});

test("gives the keyboard back to where the user wrote in the setup of a Bot", async () => {
  await start();
  await menuOf(/^ghasec$/, "設定");
  taskField().focus();
  fireEvent.contextMenu(screen.getByRole("button", { name: /^Hako$/ }), { button: 2 });
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(document.activeElement).toBe(taskField());
  // A button that is dimmed would keep it.
  fireEvent.change(taskField(), { target: { value: "x" } });
  save().focus();
  fireEvent.click(save());
  await settle();
  expect(document.activeElement).toBe(taskField());

  // It ends a conversion as it takes the keyboard.
  fireEvent.change(taskField(), { target: { value: "y" } });
  expect(fireEvent.mouseDown(save())).toBe(false);
  fireEvent.compositionStart(taskField());
  expect(fireEvent.mouseDown(save())).toBe(true);
  fireEvent.compositionEnd(taskField());
  expect(fireEvent.mouseDown(save())).toBe(false);
});

test("does not open the setup of a Bot when the user went on before it is there", async () => {
  await start();
  let answer = () => {};
  const late = async () => {
    answers = new Promise((resolve) => (answer = resolve));
    await menuOf(/^ghasec$/, "設定");
  };
  await late();
  await asksToMake();
  fireEvent.change(nameField(), { target: { value: "新" } });
  answer();
  await settle();
  expect(nameField().value).toBe("新");
  await late();
  fireEvent.click(screen.getByRole("button", { name: /^Hako$/ }));
  answer();
  await settle();
  expect(screen.queryByRole("button", { name: "保存" })).toBeNull();
  await late();
  answer();
  await settle();
  expect(save()).toBeTruthy();
});

test("keeps no Bot without a name, and what is written when it could not be kept", async () => {
  await start();
  await menuOf(/^ghasec$/, "設定");
  fireEvent.change(nameField(), { target: { value: " " } });
  expect(save().disabled).toBe(true);
  fireEvent.submit(nameField().form!);
  await settle();
  expect(callsOf("set_up_bot")).toEqual([]);

  fireEvent.change(nameField(), { target: { value: "箱" } });
  keeps = false;
  fireEvent.click(save());
  await settle();
  expect(nameField().value).toBe("箱");
  expect(save().disabled).toBe(false);
});

test("goes from the setup of a Bot back to the conversation that was open", async () => {
  await start();
  await write("書きかけ");
  for (const close of [
    () => fireEvent.click(screen.getByRole("button", { name: "閉じる" })),
    () => fireEvent.keyDown(nameField(), { key: "Escape" }),
    () => fireEvent.click(screen.getByRole("button", { name: /^Hako$/ })),
  ]) {
    await menuOf(/^ghasec$/, "設定");
    // Nobody sees what comes in the conversation.
    expect(callsOf("bots_in_front").pop()).toEqual({ inFront: false });
    expect(screen.queryByRole("textbox", { name: "Hakoにメッセージ" })).toBeNull();
    fireEvent.change(taskField(), { target: { value: "x" } });
    close();
    await settle();
    expect(screen.queryByRole("button", { name: "保存" })).toBeNull();
    expect(lines()).toEqual(["書きかけ"]);
    expect(document.activeElement).toBe(box());
    expect(isCurrent()).toContain("Hako");
    expect(callsOf("bots_in_front").pop()).toEqual({ inFront: true });
  }
  expect(callsOf("set_up_bot")).toEqual([]);
  expect(callsOf("stop_bot")).toEqual([]);

  // What was not kept is gone.
  await menuOf(/^ghasec$/, "設定");
  expect(taskField().value).toBe("短く。");
  await menuOf(/^Hako$/, "設定");
  expect(nameField().value).toBe("Hako");
  await asksToMake();
  expect(screen.queryByRole("button", { name: "保存" })).toBeNull();
  expect(nameField().value).toBe("");
});

test("a notice closes the setup of a Bot, and so does deleting that one", async () => {
  await start();
  await menuOf(/^Hako$/, "設定");
  news.onmessage({ bot: "b", type: "goTo" });
  await settle();
  expect(document.activeElement).toBe(box("ghasec"));

  await menuOf(/^Hako$/, "設定");
  await menuOf(/^Hako$/, "削除…");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  await gone("a");
  expect(box("ghasec")).toBeTruthy();
  // It could not be deleted.
  news.onmessage({ bot: "a", type: "row", value: row("a", "Hako") });
  await settle();
  expect(box("ghasec")).toBeTruthy();
});

const note = (file: string, about: string, more: Partial<Note> = {}): Note => ({
  file,
  about,
  when: null,
  source: null,
  text: `${about}。\n\n**Why:** 遅い  \n**How to apply:** 足さない\n使わない\n\n- 一\n  二`,
  at: new Date(2025, 11, 24).getTime(),
  ...more,
});
const noted = () => {
  const list = within(screen.getByRole("region", { name: "メモ" }));
  return list.queryAllByRole("button", { expanded: false }).map(({ textContent }) => textContent);
};
const search = () => screen.getByRole<HTMLInputElement>("searchbox", { name: "メモを検索" });

test("shows what a Bot noted down, and opens each on its own", async () => {
  notes = [note("a.md", "短く書く"), note("b.md", "b.md")];
  await start();
  await menuOf(/^ghasec$/, "設定");
  expect(noted()).toEqual(["短く書く 2025/12/24", "b.md 2025/12/24"]);
  const first = screen.getByRole("button", { name: "短く書く 2025/12/24" });
  fireEvent.click(first);
  expect(first.getAttribute("aria-expanded")).toBe("true");
  expect(screen.getByText("Why:").tagName).toBe("STRONG");
  // Each line is on one of its own, as in the file.
  const shown = [...document.querySelectorAll(".notes .answer :is(p, li)")];
  expect(shown.map((it) => it.querySelectorAll("br").length)).toEqual([0, 2, 1]);
  expect(document.querySelector(".notes dl")).toBeNull();
  expect(noted()).toEqual(["b.md 2025/12/24"]);
  fireEvent.click(first);
  expect(screen.queryByText("Why:")).toBeNull();
  // The user writes above it first, and changes nothing here.
  expect(document.activeElement).not.toBe(search());
  expect(screen.queryByRole("button", { name: /削除/ })).toBeNull();
});

test("says of a note when it is of use, where it is from and where it is", async () => {
  notes = [
    note("x/y/a.md", "一", { when: "公開するとき", source: "https://docs.a.example/b?c=d" }),
    note("b.md", "二", { source: "会議" }),
  ];
  await start();
  await menuOf(/^ghasec$/, "設定");
  const facts = () => {
    const parts = document.querySelectorAll(".notes dl > *");
    return [...parts].map(({ textContent }) => textContent);
  };
  fireEvent.click(screen.getByRole("button", { name: /^一/ }));
  const all = ["Bot が使う場面", "公開するとき", "出典", "docs.a.example", "フォルダ", "x/y"];
  expect(facts()).toEqual(all);
  fireEvent.click(screen.getByRole("link", { name: "docs.a.example" }));
  expect(callsOf("open_link")).toEqual([{ address: "https://docs.a.example/b?c=d" }]);

  fireEvent.click(screen.getByRole("button", { name: /^一/ }));
  fireEvent.click(screen.getByRole("button", { name: /^二/ }));
  expect(facts()).toEqual(["出典", "会議"]);
  expect(screen.queryByRole("link")).toBeNull();
});

test("finds the notes that have each of the words, however they are written", async () => {
  notes = [
    note("a.md", "タグは Ｖ1", { text: "メモ" }),
    note("rules/b.md", "二", { text: "タグ", when: "公開" }),
    note("c.md", "三", { text: "なし" }),
  ];
  await start();
  await menuOf(/^ghasec$/, "設定");
  const find = (typed: string) => {
    fireEvent.change(search(), { target: { value: typed } });
    return noted().map((row) => row?.split(" 2025")[0]);
  };
  const [a, b, c] = ["タグは Ｖ1", "二", "三"];
  expect(find("たぐ")).toEqual([a, b]);
  expect(find("ﾀｸﾞ v1")).toEqual([a]);
  expect(find("めも")).toEqual([a]);
  expect(find("　公開　RULES ")).toEqual([b]);
  // No word is in two of them.
  expect(find("二タグ")).toEqual([]);
  const memos = within(screen.getByRole("region", { name: "メモ" }));
  expect(memos.getByRole("status").textContent).toBe("見つかりません");
  fireEvent.click(screen.getByRole("button", { name: "検索を消去" }));
  expect(document.activeElement).toBe(search());
  expect(noted()).toHaveLength(3);
  expect(find(" ")).toEqual([a, b, c]);
});

test("Escape takes back what was typed to find a note, and then goes back", async () => {
  notes = [note("a.md", "一")];
  await start();
  await menuOf(/^ghasec$/, "設定");
  const escape = (more = {}) => fireEvent.keyDown(search(), { key: "Escape", ...more });
  search().focus();
  fireEvent.change(search(), { target: { value: "に" } });
  escape({ isComposing: true });
  escape({ keyCode: 229 });
  expect(search().value).toBe("に");
  escape();
  expect(search().value).toBe("");
  // It was held down.
  escape({ repeat: true });
  expect(noted()).toHaveLength(1);
  escape();
  await settle();
  expect(box()).toBeTruthy();
});

test("says that there are no notes yet, and has nothing to find then", async () => {
  await start();
  await menuOf(/^ghasec$/, "設定");
  expect(screen.getByText("Bot が保存したメモはありません")).toBeTruthy();
  expect(screen.queryByRole("searchbox")).toBeNull();
});

test("shows what a Bot changed once it is done, and leaves what the user writes", async () => {
  notes = [note("a.md", "一")];
  await start();
  await menuOf(/^ghasec$/, "設定");
  const works = (atWork: boolean, id = "b") =>
    act(async () => news.onmessage({ bot: id, type: "row", value: row(id, "ghasec", { atWork }) }));
  fireEvent.change(nameField(), { target: { value: "新" } });
  await works(true);
  notes = [note("b.md", "二"), ...notes];
  tasks.b = "英語で。";
  await settle();
  expect(noted()).toHaveLength(1);
  await works(false);
  await settle();
  expect(noted()).toHaveLength(2);
  expect(taskField().value).toBe("英語で。");
  expect(nameField().value).toBe("新");

  // Another one is no reason to read it again.
  calls = [];
  await works(true, "a");
  await works(false, "a");
  expect(callsOf("setup_of_bot")).toEqual([]);
});

test("the first note of a Bot leaves the user where they write", async () => {
  await start();
  await menuOf(/^ghasec$/, "設定");
  const works = (atWork: boolean) =>
    act(async () =>
      news.onmessage({ bot: "b", type: "row", value: row("b", "ghasec", { atWork }) }),
    );
  await works(true);
  const field = taskField();
  field.focus();
  fireEvent.change(field, { target: { value: "書きかけ" } });
  notes = [note("a.md", "一")];
  tasks.b = "英語で。";
  await works(false);
  await settle();
  expect(search()).toBeTruthy();
  expect(document.activeElement).toBe(field);
  expect(taskField()).toBe(field);
  expect(field.value).toBe("書きかけ");
});

test("does not read what a Bot is once its settings are closed", async () => {
  await start();
  await menuOf(/^ghasec$/, "設定");
  await act(async () =>
    news.onmessage({ bot: "b", type: "row", value: row("b", "ghasec", { atWork: true }) }),
  );
  calls = [];
  await menuOf(/^ghasec実行中/, "削除…");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  await settle();
  expect(callsOf("delete_bot")).toEqual([{ id: "b" }]);
  expect(callsOf("setup_of_bot")).toEqual([]);
});

test("opens the menu of a Bot with the keyboard too", async () => {
  await start();
  fireEvent.contextMenu(screen.getByRole("button", { name: "Hako" }));
  const items = screen.getAllByRole("menuitem").map(({ textContent }) => textContent);
  expect(items).toEqual(["名前を変更", "設定", "削除…"]);
  fireEvent.keyDown(document.activeElement!, { key: "Enter" });
  await settle();
  expect(document.activeElement).toBe(nameField());
});

test("the first arrow in a menu goes to its first row, where the pointer opened it", async () => {
  await start();
  fireEvent.contextMenu(screen.getByRole("button", { name: "Hako" }), { button: 2 });
  fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
  fireEvent.keyDown(document.activeElement!, { key: "Enter" });
  await settle();
  expect(document.activeElement).toBe(nameField());
});

test("leaves the name with Escape, and takes it with a press elsewhere", async () => {
  await start();
  fireEvent.doubleClick(screen.getByText("ghasec"));
  await settle();
  fireEvent.change(nameField(), { target: { value: "x" } });
  fireEvent.keyDown(nameField(), { key: "Escape" });
  await settle();
  expect(callsOf("set_up_bot")).toEqual([]);
  expect(callsOf("stop_bot")).toEqual([]);
  expect(document.activeElement).toBe(box());

  fireEvent.doubleClick(screen.getByText("ghasec"));
  await settle();
  fireEvent.change(nameField(), { target: { value: "" } });
  // The box has the keyboard after it too.
  expect(fireEvent.mouseDown(screen.getByRole("list", { name: "Bot" }))).toBe(false);
  await settle();
  expect(callsOf("set_up_bot")).toEqual([{ id: "b", changes: { name: "" } }]);
  expect(document.activeElement).toBe(box());
  expect(screen.getByText("ghasec")).toBeTruthy();
});

const notices = () => [...document.querySelectorAll(".trouble")].map((it) => it.textContent);

test("says what went wrong, and goes on once the user wants that", async () => {
  await start();
  await write("途中");
  const broke = trouble("異常終了しました。", { why: "signal: 9 (SIGKILL)", goesOn: "再開" });
  await now({ type: "failed", value: broke }, false);
  expect(notices()).toEqual(["異常終了しました。signal: 9 (SIGKILL)再開"]);
  expect(stands()).toBe(false);
  expect(screen.getAllByRole("status").map((it) => it.textContent)).toContain("異常終了しました。");
  expect(screen.queryByRole("button", { name: "停止" })).toBeNull();
  pressed("再開").focus();
  fireEvent.click(pressed("再開"));
  await now({ type: "working" }, true);
  expect(callsOf("go_on_with_bot")).toEqual([{ id: "a" }]);
  expect(notices()).toEqual([]);
  expect(document.activeElement).toBe(box());
  expect(lines()).toEqual(["途中"]);
});

test("shows each setting that cannot be read, and opens the file", async () => {
  await start();
  const files = [
    {
      name: "~/.claude/settings.json",
      errors: [
        { setting: "one", message: "is wrong" },
        { setting: "", message: "is broken" },
      ],
    },
    { name: "/a.json", errors: [{ setting: "two", message: "too" }] },
  ];
  await now({ type: "failed", value: trouble("設定", { files, goesOn: "再試行" }) }, false);
  expect(notices()).toEqual([
    "設定~/.claude/settings.jsononeis wrongis broken/a.jsontwotooファイルを開く再試行",
  ]);
  expect(screen.getAllByRole("term")).toHaveLength(2);
  fireEvent.click(pressed("ファイルを開く"));
  fireEvent.click(pressed("再試行"));
  await settle();
  expect(callsOf("open_settings_of_bot")).toEqual([{ id: "a" }]);
  expect(callsOf("go_on_with_bot")).toHaveLength(1);
});

test("keeps what came in the place of an answer, with nothing to press", async () => {
  const what: Item["what"] = { type: "trouble", ...trouble("エラー", { why: "400" }) };
  kept.a = [{ id: "1", at: null, what }];
  await start();
  expect(notices()).toEqual(["エラー400"]);
  const read = () => screen.getAllByRole("status").map((it) => it.textContent);
  expect(read()).toContain("エラー");
  await changes({ type: "add", value: { item: answer("2", "はい"), before: null } });
  expect(notices()).toEqual(["エラー400"]);
  expect(read()).not.toContain("エラー");
});

test("says what the Bot waits for in the place of what it does", async () => {
  await start();
  await now({ type: "working" }, true);
  const says = "Claude Code をダウンロードしています";
  await now({ type: "heldUp", value: { says, soFar: "126 / 332 MB" } }, true);
  const working = () => [...document.querySelectorAll(".working")].map((it) => it.textContent);
  expect(working()).toEqual([`${says}126 / 332 MB`]);
  expect(stands()).toBe(false);
  const read = () => screen.getAllByRole("status").map((it) => it.textContent);
  expect(read()).toContain(says);
  await write("次");
  fireEvent.click(send());
  await settle();
  expect(callsOf("say_to_bot")).toHaveLength(1);
  await now({ type: "idle" }, false);
  expect(working()).toEqual([]);
});

const DEV: Command = { name: "dev-flow", description: "開発の流れ", hint: null };
const NOTE: Command = { name: "release-note", description: "下書きを書く", hint: "[バージョン]" };
const CLEAR: Command = { name: "clear", description: "会話をリセット", hint: null };
const ALL = [DEV, NOTE, CLEAR];

// Finds those whose names have it, and the ones of the user inside a text.
function findByName(typed: string, first: boolean): Command[] {
  return ALL.filter((command) => command.name.includes(typed) && (first || command !== CLEAR));
}

// The box while something is offered.
const combo = () => screen.getByRole("combobox", { name: "Hako にメッセージ" });

// The names that show, with the selected one in brackets.
function offered(): string[] {
  return screen.queryAllByRole("option").map((row) => {
    const name = row.querySelector("code")!.textContent;
    return row.ariaSelected === "true" ? `[${name}]` : name;
  });
}

async function press(key: string, more: object = {}) {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...more });
  document.querySelector(".ProseMirror")!.dispatchEvent(event);
  await settle();
  return event.defaultPrevented;
}

async function put(text: string) {
  const event = new Event("paste", { cancelable: true, bubbles: true });
  const getData = (type: string) => (type === "text/plain" ? text : "");
  const clipboardData = { getData, files: [] };
  fireEvent(document.querySelector(".ProseMirror")!, Object.assign(event, { clipboardData }));
  await settle();
}

const written = () =>
  [...document.querySelectorAll(".ProseMirror p")].map(({ textContent }) => textContent);

test("offers what there is after a slash, and only puts it into the box", async () => {
  commands = findByName;
  await start();
  await put("/");
  expect(callsOf("commands_of_bot")).toEqual([{ id: "a", typed: "", first: true }]);
  expect(offered()).toEqual(["[/dev-flow]", "/release-note", "/clear"]);
  expect(screen.getByRole("option", { selected: true }).textContent).toBe("/dev-flow開発の流れ");
  await put("r");
  expect(offered()).toEqual(["[/release-note]", "/clear"]);
  await press("Enter");
  expect(written()).toEqual(["/release-note "]);
  expect(offered()).toEqual([]);
  expect(callsOf("say_to_bot")).toEqual([]);
  await press("Enter");
  expect(callsOf("say_to_bot")).toEqual([
    { id: "a", parts: plain("/release-note "), answers: false },
  ]);
});

test("picks with Tab and with a click, and has the keyboard stay in the box", async () => {
  commands = findByName;
  await start();
  await put("/cl");
  await press("Tab");
  expect(written()).toEqual(["/clear "]);
  await put("/");
  const row = screen.getAllByRole("option")[1];
  expect(fireEvent.mouseDown(row)).toBe(false);
  fireEvent.click(row);
  await settle();
  expect(written()).toEqual(["/clear /release-note "]);
  expect(callsOf("say_to_bot")).toEqual([]);
});

test("does not send with the Return that is still down after it picked", async () => {
  commands = findByName;
  await start();
  await put("/dev");
  await press("Enter");
  await press("Enter", { repeat: true });
  expect(callsOf("say_to_bot")).toEqual([]);
});

test("goes along the rows with the keys, and with a pointer that moves", async () => {
  commands = findByName;
  await start();
  await put("/");
  const first = ["[/dev-flow]", "/release-note", "/clear"];
  await press("ArrowUp");
  expect(offered()).toEqual(first);
  await press("ArrowDown");
  await press("n", { ctrlKey: true });
  await press("ArrowDown");
  expect(offered()).toEqual(["/dev-flow", "/release-note", "[/clear]"]);
  await press("p", { ctrlKey: true });
  expect(offered()).toEqual(["/dev-flow", "[/release-note]", "/clear"]);
  // It comes under a pointer that rests.
  const [row] = screen.getAllByRole("option");
  fireEvent.mouseMove(row, { movementX: 0, movementY: 0 });
  expect(offered()).toEqual(["/dev-flow", "[/release-note]", "/clear"]);
  fireEvent.mouseMove(row, { movementX: 3, movementY: 0 });
  expect(offered()).toEqual(first);
  // Other letters begin at the first row.
  await press("ArrowDown");
  await put("e");
  expect(offered()).toEqual(first);
});

test("offers what can be inside a text there, and nothing for what is no word", async () => {
  commands = findByName;
  await start();
  await put("見て /");
  expect(callsOf("commands_of_bot")).toEqual([{ id: "a", typed: "", first: false }]);
  expect(offered()).toEqual(["[/dev-flow]", "/release-note"]);
  await put("Users");
  expect(offered()).toEqual([]);
  expect(box()).toBeTruthy();
  await press("Enter");
  expect(callsOf("say_to_bot")).toEqual([{ id: "a", parts: plain("見て /Users"), answers: false }]);
});

test("goes away with a space, with what has the keyboard, and with Escape", async () => {
  commands = findByName;
  begin.rows = [row("a", "Hako", { atWork: true }), row("b", "ghasec")];
  await start();
  await put("/dev-flow");
  await put(" ");
  expect(offered()).toEqual([]);

  await put("/");
  fireEvent.blur(document.querySelector(".ProseMirror")!);
  await settle();
  expect(offered()).toEqual([]);
  await put("d");
  expect(offered()).toEqual(["[/dev-flow]"]);

  expect(await press("Escape")).toBe(true);
  expect(offered()).toEqual([]);
  expect(callsOf("stop_bot")).toEqual([]);
  await put("e");
  expect(offered()).toEqual([]);
  await press("Escape");
  expect(callsOf("stop_bot")).toEqual([{ id: "a" }]);
  await put(" /");
  expect(offered()).toEqual(["[/dev-flow]", "/release-note"]);
});

test("holds a Return until it is known what there is", async () => {
  let answer: (commands: Command[]) => void = () => {};
  commands = () => new Promise((resolve) => (answer = resolve));
  await start();
  await put("/de");
  await press("Enter");
  expect(callsOf("say_to_bot")).toEqual([]);
  answer([DEV]);
  await settle();
  expect(written()).toEqual(["/dev-flow "]);
  expect(callsOf("say_to_bot")).toEqual([]);

  await put("/x");
  await press("Enter");
  answer([]);
  await settle();
  expect(callsOf("say_to_bot")).toEqual([
    { id: "a", parts: plain("/dev-flow /x"), answers: false },
  ]);

  // Something else was written since.
  await put("/x");
  await press("Enter");
  await put("y");
  answer([DEV]);
  await settle();
  expect(written()).toEqual(["/xy"]);
  expect(offered()).toEqual(["[/dev-flow]"]);
});

test("goes by the last letters when the answers come late", async () => {
  const answers: Record<string, (commands: Command[]) => void> = {};
  commands = (typed) => new Promise((resolve) => (answers[typed] = resolve));
  await start();
  await put("/");
  await put("r");
  answers.r([NOTE]);
  await settle();
  answers[""](ALL);
  await settle();
  expect(offered()).toEqual(["[/release-note]"]);
  // What shows stays until there is something else, and Return is for that.
  await put("e");
  expect(offered()).toEqual(["[/release-note]"]);
  await press("Enter");
  expect(written()).toEqual(["/release-note "]);
});

test("takes in what there is anew, with the same one selected", async () => {
  let all: Command[] = [];
  commands = () => all;
  await start();
  await put("/");
  expect(offered()).toEqual([]);
  const changed = async (...now: Command[]) => {
    all = now;
    news.onmessage({ bot: "a", type: "commands" });
    await settle();
  };
  await changed(DEV, NOTE);
  await press("ArrowDown");
  await changed(CLEAR, DEV, NOTE);
  expect(offered()).toEqual(["/clear", "/dev-flow", "[/release-note]"]);
  await changed(CLEAR, DEV);
  expect(offered()).toEqual(["[/clear]", "/dev-flow"]);
});

test("leaves the list alone during a conversion", async () => {
  commands = findByName;
  await start();
  await put("/");
  const editable = document.querySelector(".ProseMirror")!;
  fireEvent.compositionStart(editable);
  await press("ArrowDown", { keyCode: 229 });
  await press("Enter", { isComposing: true });
  await press("Escape", { isComposing: true });
  await put("dev");
  expect(offered()).toEqual(["[/dev-flow]", "/release-note", "/clear"]);
  // Nor is anything picked with a click.
  fireEvent.click(screen.getAllByRole("option")[1]);
  expect(written()).toEqual(["/dev"]);
  fireEvent.compositionEnd(editable);
  await settle();
  expect(offered()).toEqual(["[/dev-flow]"]);
});

test("sends what is written as it is with the button", async () => {
  commands = findByName;
  await start();
  await put("/dev");
  fireEvent.click(send());
  await settle();
  expect(callsOf("say_to_bot")).toEqual([{ id: "a", parts: plain("/dev"), answers: false }]);
  expect(offered()).toEqual([]);
});

test("does not open for a draft that was there", async () => {
  commands = findByName;
  begin.drafts = { a: plain("/dev") };
  await start();
  expect(offered()).toEqual([]);
  expect(callsOf("commands_of_bot")).toEqual([]);
});

test("offers what can be inside a text once something comes back above it", async () => {
  commands = findByName;
  await start();
  await put("/");
  await returns("a", 1, "やあ");
  expect(written()).toEqual(["やあ", "/"]);
  expect(offered()).toEqual(["[/dev-flow]", "/release-note"]);
});

test("says what to write after what the text starts with, until something is", async () => {
  commands = findByName;
  await start();
  const wants = () => document.querySelector(".wants");
  await put("/rel");
  await press("Enter");
  expect(wants()?.textContent).toBe("/release-note [バージョン]");
  await put("0");
  expect(wants()).toBeNull();
  await press("a", { ctrlKey: true });
  await put("/release-note ");
  expect(written()).toEqual(["/release-note "]);
  expect(wants()).toBeNull();
  await put("0");
  await put(" /rel");
  await press("Enter");
  expect(written()).toEqual(["/release-note 0 /release-note "]);
  expect(wants()).toBeNull();
});

test("has the box say which row is selected while there are any", async () => {
  commands = findByName;
  await start();
  expect(box().ariaMultiLine).toBe("true");
  await put("/");
  const list = screen.getByRole("listbox", { name: "スキルとコマンド" });
  expect(combo().getAttribute("aria-controls")).toBe(list.id);
  expect(combo().ariaExpanded).toBe("true");
  expect(combo().ariaMultiLine).toBeNull();
  for (const key of ["ArrowDown", "ArrowUp"]) {
    await press(key);
    const { id } = screen.getByRole("option", { selected: true });
    expect(combo().getAttribute("aria-activedescendant")).toBe(id);
  }
  await press("Escape");
  expect(box().ariaMultiLine).toBe("true");
  expect(box().hasAttribute("aria-activedescendant")).toBe(false);
});

const worker = (number: number, title: string, more: Partial<WorkerRow> = {}): WorkerRow => ({
  id: `a/w${number}`,
  title,
  runs: false,
  atWork: false,
  asks: false,
  ...more,
});
const LOGIN = worker(1, "ログインを直す");
const TESTS = worker(2, "テストを足す", { runs: true });

// The first Bot has these workers, which the list shows.
async function has(workers: WorkerRow[], more: Partial<Row> = {}) {
  const value = row("a", "Hako", { workers, expanded: true, ...more });
  news.onmessage({ bot: "a", type: "row", value });
  await settle();
}

async function openWorker(title: string) {
  fireEvent.click(screen.getByRole("button", { name: new RegExp(title) }));
  await settle();
}

const current = () => screen.getByRole("button", { current: true }).textContent;
const writesToWorker = () => screen.queryByRole("textbox", { name: "ワーカーにメッセージ" });

test("shows the workers of a Bot below it, or what they do in its place", async () => {
  await start();
  await has([LOGIN, TESTS], { expanded: false });
  const fold = screen.getByRole("button", { name: "Hako のワーカーを表示", expanded: false });
  expect(screen.queryByRole("list", { name: "Hako のワーカー" })).toBeNull();
  // One of them is enough.
  expect(screen.getByRole("img", { name: "実行中" })).toBeTruthy();
  await has([LOGIN], { expanded: false });
  expect(screen.getByRole("img", { name: "停止中" })).toBeTruthy();
  await has([LOGIN, TESTS], { expanded: false, unread: true });
  expect(screen.getAllByRole("img").map(({ ariaLabel }) => ariaLabel)).toEqual(["未読"]);

  fireEvent.click(fold);
  await settle();
  expect(callsOf("expand_bot")).toEqual([{ id: "a", expanded: true }]);
  expect(fold.ariaExpanded).toBe("true");
  // It is not to open the Bot too.
  expect(callsOf("open_bot")).toHaveLength(1);
  const items = [...document.querySelectorAll(".workers li")];
  expect(items.map(({ textContent }) => textContent)).toEqual([LOGIN.title, TESTS.title]);
  const signs = screen.getAllByRole("img").map((sign) => sign.getAttribute("aria-label"));
  expect(signs).toEqual(["未読", "停止中", "実行中"]);
});

const signs = () => screen.queryAllByRole("img").map(({ ariaLabel }) => ariaLabel);

test("shows what waits for an answer, on the row of the one that asks if that shows", async () => {
  await start();
  const ASKS = worker(3, "公開する", { asks: true });
  await has([LOGIN, TESTS, ASKS]);
  expect(signs()).toEqual(["停止中", "実行中", "返事待ち"]);
  // Below the Bot there are no rows for them then, and this comes before all else.
  await has([LOGIN, TESTS, ASKS], { expanded: false });
  expect(signs()).toEqual(["返事待ち"]);
  await has([ASKS], { expanded: false, unread: true, atWork: true });
  expect(signs()).toEqual(["返事待ち"]);
  // What the Bot itself said is on its own row all the same.
  await has([ASKS], { unread: true });
  expect(signs()).toEqual(["未読", "返事待ち"]);
  await has([ASKS], { asks: true, says: "色は？", unread: true });
  expect(signs()).toEqual(["返事待ち", "返事待ち"]);

  // One is answered, and another still waits.
  await has([worker(1, "ログインを直す", { asks: true }), ASKS], { expanded: false });
  await has([worker(1, "ログインを直す", { runs: true }), ASKS], { expanded: false });
  expect(signs()).toEqual(["返事待ち"]);
  await has([TESTS], { expanded: false });
  expect(signs()).toEqual(["実行中"]);
});

test("has the question in the conversation of a Bot with the sign, and until the answer", async () => {
  await start();
  const ASKS = worker(1, "ログインを直す", { asks: true });
  const question = { ...command, id: "w1" };
  news.onmessage({ bot: "b", type: "row", value: row("b", "ghasec", { workers: [ASKS] }) });
  await settle();
  expect(signs()).toEqual(["返事待ち"]);
  fireEvent.click(screen.getByRole("button", { name: /^ghasec返事待ち/ }));
  await settle();
  const value = [{ worker: ASKS.id, title: ASKS.title, wish: "のワーカーが", question }];
  news.onmessage({ bot: "b", type: "asking", value });
  await settle();
  expect(screen.getByRole("form", { name: /ログインを直す/ })).toBeTruthy();
  // It was seen, which is no answer.
  expect(signs()).toEqual(["返事待ち"]);
});

const NO_WORKERS = "ワーカーはありません";

test("says that a Bot has no workers where they would be, once that is opened", async () => {
  await start();
  const fold = screen.getByRole("button", { name: "Hako のワーカーを表示", expanded: false });
  expect(screen.queryByText(NO_WORKERS)).toBeNull();
  fireEvent.click(fold);
  await settle();
  expect(fold.ariaExpanded).toBe("true");
  // Nothing to press, and no list that would be read out with something in it.
  expect(screen.getByText(NO_WORKERS).closest("button, ul.workers")).toBeNull();
  expect(screen.queryByRole("list", { name: "Hako のワーカー" })).toBeNull();
  fireEvent.click(fold);
  await settle();
  expect(screen.queryByText(NO_WORKERS)).toBeNull();
  expect(callsOf("expand_bot")).toEqual([
    { id: "a", expanded: true },
    { id: "a", expanded: false },
  ]);
  expect(callsOf("open_bot")).toHaveLength(1);
});

test("stays open or closed as the last worker of a Bot goes", async () => {
  await start();
  const fold = () => screen.getByRole("button", { name: "Hako のワーカーを表示" });
  await has([LOGIN]);
  expect(screen.queryByText(NO_WORKERS)).toBeNull();
  await has([]);
  expect(screen.queryByRole("list", { name: "Hako のワーカー" })).toBeNull();
  expect(screen.getByText(NO_WORKERS)).toBeTruthy();
  expect(fold().ariaExpanded).toBe("true");

  await has([LOGIN], { expanded: false });
  expect(screen.getByRole("img", { name: "停止中" })).toBeTruthy();
  await has([], { expanded: false });
  expect(screen.queryByRole("img", { name: "停止中" })).toBeNull();
  expect(screen.queryByText(NO_WORKERS)).toBeNull();
  expect(fold().ariaExpanded).toBe("false");
});

test("what a Bot tells its worker is a line, which opens all of it", async () => {
  const told = (id: string, text: string): Item => ({ id, at: null, what: { type: "told", text } });
  kept["a/w1"] = [
    told("1", "**直して**ください\nテストも"),
    answer("2", "直しました"),
    told("3", "PR も"),
  ];
  await start();
  await has([LOGIN]);
  await openWorker(LOGIN.title);
  // Only what the user said is in a bubble.
  expect(document.querySelector(".said")).toBeNull();
  const lines = () => [...document.querySelectorAll(".of-message .line")];
  const words = () => lines().map((line) => line.textContent);
  expect(words()).toEqual(Array(2).fill("Hako からメッセージが届きました"));
  expect(lines()[0].querySelector(".bot-mark")).toBeTruthy();
  expect(screen.queryByText("直して")).toBeNull();

  fireEvent.click(lines()[0]);
  const [first, second] = lines().map((line) => line.closest(".steps")!);
  expect(first.querySelector(".answer")!.innerHTML).toContain("<strong>直して</strong>");
  expect(first.querySelector("br")).toBeTruthy();
  expect(second.textContent).not.toContain("PR も");
  expect(lines().map((line) => line.ariaExpanded)).toEqual(["true", "false"]);
  fireEvent.click(lines()[0]);
  expect(first.querySelector(".answer")).toBeNull();

  await has([LOGIN], { name: "レビュー係" });
  expect(words()).toEqual(Array(2).fill("レビュー係からメッセージが届きました"));
});

test("the conversation with a worker is as the one with a Bot", async () => {
  kept["a/w1"] = [
    { id: "1", at: null, what: { type: "told", text: "直してください" } },
    answer("2", "直しました"),
  ];
  await start();
  await has([{ ...LOGIN, runs: true, atWork: true }, TESTS]);
  await openWorker(LOGIN.title);
  expect(callsOf("open_bot").pop()).toEqual({ id: "a/w1" });
  expect(current()).toBe(LOGIN.title);
  expect(screen.getByRole("group", { name: "ワーカー" }).textContent).toBe("直しました");

  fireEvent.click(screen.getByRole("button", { name: "停止" }));
  expect(writesToWorker()).toBeTruthy();
  news.onmessage({ bot: "a/w1", type: "now", value: { type: "asks", value: command } });
  await settle();
  await later();
  fireEvent.click(pressed("許可"));
  await settle();
  expect(callsOf("stop_bot")).toEqual([{ id: "a/w1" }]);
  expect(callsOf("answer_bot")).toEqual([
    { id: "a/w1", question: command.id, answer: { type: "yes" } },
  ]);

  // What is only left running is none of its answer.
  await openWorker(TESTS.title);
  expect(screen.queryByRole("button", { name: "停止" })).toBeNull();
  // Hidden, it is in its Bot.
  await has([LOGIN, TESTS], { expanded: false });
  expect(current()).toContain("Hako");
  fireEvent.click(screen.getByRole("button", { current: true }));
  await settle();
  expect(callsOf("open_bot").pop()).toEqual({ id: "a" });
  expect(box()).toBeTruthy();
});

test("has nobody stand on the box to write to a worker", async () => {
  kept["a/w1"] = [];
  await start();
  await has([LOGIN]);
  expect(stands()).toBe(true);
  await openWorker(LOGIN.title);
  expect(document.querySelector(".composer")).toBeTruthy();
  expect(document.querySelector(".perched")).toBeNull();
});

test("what is written to a worker is not what is written to its Bot", async () => {
  await start();
  await has([LOGIN]);
  await put("Bot に");
  await openWorker(LOGIN.title);
  expect(writesToWorker()!.textContent).toBe("");
  await put("ワーカーに");
  fireEvent.click(screen.getByRole("button", { name: "Hako" }));
  await settle();
  expect(box().textContent).toBe("Bot に");
  await openWorker(LOGIN.title);
  expect(writesToWorker()!.textContent).toBe("ワーカーに");
});

test("a worker that its Bot is done with can only be read", async () => {
  kept["a/w1"] = [answer("1", "直しました")];
  await start();
  await has([LOGIN]);
  await openWorker(LOGIN.title);
  const written = writesToWorker()!;
  await put("書きかけ");
  expect(send().disabled).toBe(false);

  // It stays open, and so does what was written, for the user to take elsewhere.
  news.onmessage({ bot: "a/w1", type: "now", value: { type: "stopped" } });
  await has([]);
  expect(current()).toContain("Hako");
  expect(screen.getByRole("group", { name: "ワーカー" }).textContent).toBe("直しました");
  expect(written.textContent).toBe("書きかけ");
  expect(send().disabled).toBe(true);
  fireEvent.keyDown(written, { key: "Enter" });
  await settle();
  expect(callsOf("say_to_bot")).toEqual([]);
  expect(written.textContent).toBe("書きかけ");
  fireEvent.keyDown(written, { key: "a", ctrlKey: true });
  fireEvent.keyDown(written, { key: "Backspace" });
  await settle();
  expect(writesToWorker()).toBeNull();

  // With no box, the button to the end gives the keyboard to the conversation.
  const view = await goUp();
  toEnd().focus();
  fireEvent.click(toEnd());
  await settle();
  expect(document.activeElement).toBe(view);

  states["a/w1"] = { type: "stopped" };
  fireEvent.click(screen.getByRole("button", { current: true }));
  await settle();
  expect(box()).toBeTruthy();
});

test("the conversation has the keyboard once a worker stops that nothing is written to", async () => {
  await start();
  await has([LOGIN]);
  await openWorker(LOGIN.title);
  expect(document.activeElement).toBe(writesToWorker());
  const focus = vi.spyOn(HTMLElement.prototype, "focus");
  news.onmessage({ bot: "a/w1", type: "now", value: { type: "stopped" } });
  await has([]);
  expect(writesToWorker()).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole("region", { name: "ワーカー" }));
  // The user did not go there with the keys.
  expect(focus).toHaveBeenLastCalledWith(expect.objectContaining({ focusVisible: false }));
});

test("a line says what the Bot and a worker said, and opens it", async () => {
  const did = (id: string, did: Did, output = true): Item => ({
    id,
    at: null,
    what: { type: "worker", worker: 1, did, output },
  });
  kept.a = [
    did("s", "started"),
    did("m", "messaged"),
    did("d", "done"),
    did("e", "done", false),
    did("f", "failed"),
    did("n", "notAllowed", false),
  ];
  outputs.f = { type: "text", value: "# Fatal *a* in /b/__c__/d\n  at e <f>" };
  outputs.d = { type: "text", value: "**直しました**" };
  outputs.s = { type: "text", value: "直して\nテストも" };
  await start();
  const worker = { number: 1, worker: "a/w1", title: LOGIN.title, worked: 0 };
  news.onmessage({ bot: "a", type: "known", value: [worker] });
  await settle();
  const lines = () => [...document.querySelectorAll(".of-worker .line")];
  const of = `「${LOGIN.title}」のワーカー`;
  expect(lines().map((line) => line.textContent)).toEqual([
    `${of}を起動しました`,
    `${of}にメッセージを送信しました`,
    `${of}からメッセージが届きました`,
    `${of}からメッセージが届きました`,
    `${of}でエラーが発生しました`,
    `${of}が停止しました`,
  ]);
  // There is nothing in the others.
  const opens = lines().map(({ tagName }) => tagName === "BUTTON");
  expect(opens).toEqual([true, true, true, false, true, false]);
  const red = lines().map((line) => line.closest(".failed") !== null);
  expect(red).toEqual([false, false, false, false, true, false]);

  const text = () => document.querySelector(".of-worker .answer");
  fireEvent.click(lines()[2]);
  await settle();
  expect(lines()[2].getAttribute("aria-expanded")).toBe("true");
  expect(text()!.innerHTML).toContain("<strong>直しました</strong>");
  fireEvent.click(lines()[2]);
  await settle();
  expect(text()).toBeNull();
  // Each line that the Bot wrote stays one.
  fireEvent.click(lines()[0]);
  await settle();
  expect(text()!.querySelector("br")).toBeTruthy();
  fireEvent.click(lines()[0]);
  await settle();
  fireEvent.click(lines()[4]);
  await settle();
  // It is no Markdown.
  expect(text()!.textContent).toBe("# Fatal *a* in /b/__c__/d\n  at e <f>");
});

test("a line says that the Bot is done with a worker, and opens it", async () => {
  kept.a = [
    { id: "f", at: null, what: { type: "worker", worker: 1, did: "finished", output: false } },
    answer("1", "直しました"),
  ];
  kept["a/w1"] = [answer("2", "見つけました")];
  states["a/w1"] = { type: "stopped" };
  await start();
  const line = () => screen.queryByRole("button", { name: /ログインを直す/ });
  expect(line()).toBeNull();
  const finished = (worked: number) => ({
    bot: "a",
    type: "known" as const,
    value: [{ number: 1, worker: "a/w1", title: LOGIN.title, worked }],
  });
  news.onmessage(finished(38_000));
  await settle();
  expect(line()!.textContent).toBe("「ログインを直す」のワーカーを終了しました 38秒");
  news.onmessage(finished(72_000));
  await settle();
  expect(line()!.textContent).toBe("「ログインを直す」のワーカーを終了しました 1分");

  const focus = vi.spyOn(HTMLElement.prototype, "focus");
  fireEvent.click(line()!);
  await settle();
  expect(callsOf("open_bot").pop()).toEqual({ id: "a/w1" });
  expect(screen.getByRole("group", { name: "ワーカー" }).textContent).toBe("見つけました");
  expect(writesToWorker()).toBeNull();
  // For the keys that scroll.
  expect(document.activeElement).toBe(screen.getByRole("region", { name: "ワーカー" }));
  // The user did not go there with the keys.
  expect(focus).toHaveBeenLastCalledWith(expect.objectContaining({ focusVisible: false }));
});

test("says above the conversation with a worker whose it is, and goes back", async () => {
  await start();
  await has([LOGIN, TESTS]);
  const back = () => screen.queryByRole("button", { name: "Hako に戻る" });
  const above = () => back()!.parentElement!.textContent;
  expect(back()).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: /^テストを足す/ }));
  await settle();
  expect(above()).toBe("Hakoテストを足す");
  fireEvent.click(back()!);
  await settle();
  expect(callsOf("open_bot").pop()).toEqual({ id: "a" });
  expect(back()).toBeNull();
  expect(document.activeElement).toBe(box());

  // The list does not have one that the Bot is done with.
  await has([]);
  states["a/w1"] = { type: "stopped" };
  await act(async () => news.onmessage({ bot: "a/w1", type: "goTo" }));
  await settle();
  expect(above()).toBe("Hakoログインを直す");
  expect(writesToWorker()).toBeNull();
});

test("goes to a worker from what it waits for", async () => {
  const waits = (question: Question): WorkerAsks => ({
    worker: "a/w1",
    title: LOGIN.title,
    wish: "のワーカーが計画の確認を求めています",
    question,
  });
  await start();
  await has([LOGIN]);
  news.onmessage({ bot: "a", type: "asking", value: [waits(plan)] });
  await settle();
  const title = () => screen.getByRole("link", { name: LOGIN.title });
  // It was not there yet.
  fireEvent.click(title());
  await settle();
  expect(callsOf("open_bot")).toHaveLength(1);
  await later();
  fireEvent.click(title());
  await settle();
  expect(callsOf("open_bot").pop()).toEqual({ id: "a/w1" });

  fireEvent.click(screen.getByRole("button", { name: "Hako" }));
  await settle();
  news.onmessage({ bot: "a", type: "asking", value: [waits(plan)] });
  await settle();
  await later();
  await write("あと");
  states["a/w1"] = { type: "asks", value: plan };
  fireEvent.click(pressed("修正を依頼"));
  await settle();
  // What is to be different is said to the worker.
  expect(callsOf("open_bot").pop()).toEqual({ id: "a/w1" });
  expect(callsOf("answer_bot")).toEqual([]);
  expect(document.activeElement).toBe(writesToWorker());
  // Also when the user wrote to the Bot just before.
  expect(screen.getByText("修正内容を入力")).toBeTruthy();
  await write("先に調べて", writesToWorker()!);
  fireEvent.keyDown(writesToWorker()!, { key: "Enter" });
  await settle();
  expect(callsOf("say_to_bot")).toEqual([
    { id: "a/w1", parts: [{ type: "text", value: "先に調べて" }], answers: true },
  ]);

  fireEvent.click(screen.getByRole("button", { name: "Hako" }));
  await settle();
  const again = { ...plan, id: "again" };
  news.onmessage({ bot: "a", type: "asking", value: [waits(again)] });
  await settle();
  await later();
  fireEvent.click(pressed("承認"));
  await settle();
  const answer = { type: "yes" };
  expect(callsOf("answer_bot")).toEqual([{ id: "a/w1", question: "again", answer }]);
});

test("a Bot goes with the worker that is open, and keeps its workers under another name", async () => {
  await start();
  await has([LOGIN]);
  await openWorker(LOGIN.title);
  await menuOf(/^Hako$/, "名前を変更");
  expect(screen.getByRole("textbox", { name: "名前" })).toBeTruthy();
  expect(current()).toBe(LOGIN.title);
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  await settle();
  expect(document.activeElement).toBe(writesToWorker());

  await menuOf(/^Hako$/, "削除…");
  expect(dialog()!.textContent).not.toContain("ワーカー");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  await gone("a");
  expect(box("ghasec")).toBeTruthy();
});

test("has the user sign in from the line that says so, as long as that came last", async () => {
  const what: Item["what"] = {
    type: "trouble",
    ...trouble("Claude へのサインインが必要です。", { goesOn: "サインイン" }),
  };
  kept.a = [{ id: "1", at: null, what }];
  await start();
  const signIn = () => screen.queryByRole("button", { name: "サインイン" });
  fireEvent.click(signIn()!);
  await settle();
  // Nothing tells of a page in the browser that the user closed.
  fireEvent.click(signIn()!);
  await settle();
  expect(callsOf("go_on_with_bot")).toEqual([{ id: "a" }, { id: "a" }]);
  expect(document.activeElement).toBe(box());
  // What came of a worker since is no answer to it.
  const done: Item["what"] = { type: "worker", worker: 1, did: "done", output: true };
  const item: Item = { id: "w", at: null, what: done };
  await changes({ type: "add", value: { item, before: null } });
  expect(signIn()).toBeTruthy();
  await now({ type: "working" }, true);
  expect(signIn()).toBeNull();
  await now({ type: "idle" }, false);
  await changes({ type: "add", value: { item: answer("2", "はい"), before: null } });
  expect(signIn()).toBeNull();
});

const ofBot = (id: string, more: Partial<OfBot>): Item => ({
  id,
  at: null,
  what: {
    type: "bot",
    bot: "b",
    name: "ghasec",
    before: null,
    created: false,
    added: 0,
    removed: 0,
    output: false,
    ...more,
  },
});

const hunk = (...lines: string[]) => ({ oldStart: 1, newStart: 1, lines });

test("says which Bots a Bot made and changed, and shows what they are to do", async () => {
  kept.a = [
    ofBot("1", { created: true, added: 2, output: true }),
    ofBot("2", { added: 1, removed: 1, output: true }),
    ofBot("3", { before: "調べもの", added: 1, output: true }),
    ofBot("4", { before: "調べもの" }),
  ];
  const changes = (created: boolean, ...hunks: ReturnType<typeof hunk>[]): Output => ({
    type: "changes",
    value: { created, hunks },
  });
  outputs = {
    1: changes(true, hunk("+短く。", "+")),
    2: changes(false, hunk(" 一", "-二", "+三"), hunk("-四")),
  };
  await start();
  const lines = [...document.querySelectorAll<HTMLElement>(".of-bot .line")];
  expect(lines.map(({ textContent }) => textContent)).toEqual([
    "Bot「ghasec」を作成しました",
    "Bot「ghasec」を更新しました+1 −1",
    "Bot「調べもの」の名前を「ghasec」に変更しました+1 ",
    "Bot「調べもの」の名前を「ghasec」に変更しました",
  ]);
  expect(lines.map(({ tagName }) => tagName)).toEqual(["BUTTON", "BUTTON", "BUTTON", "DIV"]);

  const shown = () =>
    [...document.querySelectorAll(".task-lines .hunk")].map((hunk) =>
      [...hunk.children].map(({ textContent }) => textContent),
    );
  fireEvent.click(lines[0]);
  await settle();
  expect(shown()).toEqual([["短く。", "\n"]]);
  fireEvent.click(lines[0]);
  await settle();
  expect(shown()).toEqual([]);
  fireEvent.click(lines[1]);
  await settle();
  expect(shown()).toEqual([[" 一", "−二", "+三"], ["−四"]]);
});

test("goes from there to the setup of the Bot, as long as there is one", async () => {
  kept.a = [ofBot("1", { created: true, name: "レビュー" })];
  await start();
  const gear = () => screen.queryByRole("button", { name: "「レビュー」の設定" });
  fireEvent.click(gear()!);
  await settle();
  expect(nameField().value).toBe("ghasec");
  expect(taskField().value).toBe("短く。");
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  await settle();
  expect(document.activeElement).toBe(box());
  await act(async () => news.onmessage({ bot: "b", type: "gone" }));
  expect(gear()).toBeNull();
  expect(screen.getByText("レビュー")).toBeTruthy();
});

// A Bot does that, also while the user is in the middle of it.
test("has what a Bot is to do in its setup as it is now, and what the user wrote", async () => {
  await start();
  const tellTask = (value: string) =>
    act(async () => news.onmessage({ bot: "b", type: "task", value }));
  let answer = () => {};
  answers = new Promise((resolve) => (answer = resolve));
  await menuOf(/^ghasec$/, "設定");
  // What was read before that comes after it.
  await tellTask("二");
  answer();
  await settle();
  expect(taskField().value).toBe("二");
  expect(save().disabled).toBe(true);
  await tellTask("三");
  expect(taskField().value).toBe("三");

  fireEvent.change(taskField(), { target: { value: "三、四" } });
  await tellTask("五");
  expect(taskField().value).toBe("三、四");
  expect(save().disabled).toBe(false);
});

test("asks whether a Bot may change another one with the lines that change", async () => {
  await start();
  const question: Question = {
    id: "q",
    item: "i",
    filled: null,
    sentence: "Bot「ghasec」の更新を許可しますか？",
    description: null,
    shown: { type: "change", path: null, renamed: null, lines: [" 一", "+二"] },
  };
  await now({ type: "asks", value: question }, false);
  const form = screen.getByRole("form", { name: question.sentence });
  expect(form.textContent).toContain("+二");
  expect(form.querySelector("code")).toBeNull();
});

test("asks whether a Bot may get another name with both of them", async () => {
  await start();
  const question: Question = {
    id: "q",
    item: "i",
    filled: null,
    sentence: "Bot「ghasec」の名前の変更を許可しますか？",
    description: null,
    shown: { type: "change", path: null, renamed: ["ghasec", "調べもの"], lines: [] },
  };
  await now({ type: "asks", value: question }, false);
  const form = screen.getByRole("form", { name: question.sentence });
  expect(form.textContent).toContain("ghasec → 調べもの");
  expect(form.querySelector("figure")).toBeNull();
});

type Shows = Extract<Question["shown"], { type: "form" | "link" }>;
const ofServer = (shown: Shows, sentence = "どれにしますか？", id = "s1"): Question => ({
  id,
  item: null,
  filled: null,
  sentence,
  description: null,
  shown,
});
const field = { label: null, description: null, required: true };
const tag: Field = {
  ...field,
  type: "text",
  format: null,
  min: null,
  max: null,
  value: null,
  key: "tag",
  label: "タグ",
};
const memo: Field = { ...tag, key: "memo", label: "メモ", required: false };
const count: Field = {
  ...field,
  type: "number",
  key: "count",
  label: "台数",
  whole: true,
  min: 1,
  max: 10,
  value: 2,
};
const picks = (...labels: string[]) => labels.map((label) => ({ value: label[0], label }));
const zone: Field = {
  ...field,
  type: "one",
  key: "zone",
  label: "場所",
  options: picks("東京", "大阪", "福岡"),
  value: null,
};
const release = ofServer({ type: "form", server: "deploy", fields: [zone, tag, count, memo] });
const key = (key: string) => fireEvent.keyDown(document.activeElement!, { key });
const given = (label: string) => screen.getByLabelText<HTMLInputElement>(label);
const fillIn = (label: string, value: string) =>
  fireEvent.change(given(label), { target: { value } });
const inForm = (name: string) =>
  within(screen.getAllByRole("form")[0]).getByRole<HTMLButtonElement>("button", { name });

test("says which MCP server asks, and sends what is filled in as it is", async () => {
  await start();
  await asks(release);
  await later();
  const name = "MCP サーバー「deploy」からの質問 どれにしますか？";
  expect(screen.getByRole("form", { name })).toBeTruthy();
  expect(inForm("送信").disabled).toBe(true);
  fireEvent.click(screen.getByRole("radio", { name: "大阪" }));
  fillIn("タグ", "v1");
  expect(inForm("送信").disabled).toBe(false);
  fillIn("台数", "20");
  expect(inForm("送信").disabled).toBe(true);
  // Not while the user is at it, and what it takes was there before.
  expect(screen.getByText("1〜10 の整数を入力してください")).toBeTruthy();
  expect(given("台数").getAttribute("aria-invalid")).toBe("true");
  fillIn("台数", "3");
  fireEvent.click(inForm("送信"));
  await settle();
  const answer = { type: "filled", value: { zone: "大", tag: "v1", count: 3 } };
  expect(callsOf("answer_bot")).toEqual([{ id: "a", question: "s1", answer }]);
});

test("says what is wrong with a text once the user left it, or when it was there", async () => {
  await start();
  const short: Field = { ...tag, min: 3 };
  const there: Field = { ...tag, key: "b", label: "名前", max: 2, value: "abc" };
  await asks(ofServer({ type: "form", server: "deploy", fields: [short, there] }));
  expect(screen.getByRole("alert").textContent).toBe("2文字以内で入力してください");
  fillIn("タグ", "a");
  expect(screen.getAllByRole("alert")).toHaveLength(1);
  fireEvent.blur(given("タグ"));
  expect(given("タグ").getAttribute("aria-describedby")).toContain(
    screen.getByText("3文字以上で入力してください").id,
  );
});

test("goes through what an MCP server asks with the keyboard, and sends nothing on the way", async () => {
  await start();
  await asks(release);
  await later();
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  // Not all of it is there yet.
  expect(active()).toBe("東京");
  key("ArrowRight");
  key("ArrowRight");
  key("ArrowRight");
  expect(active()).toBe("福岡");
  key("ArrowLeft");
  fireEvent.click(document.activeElement!);
  key("ArrowDown");
  expect(document.activeElement).toBe(given("タグ"));
  fireEvent.keyDown(given("タグ"), { key: "Enter", isComposing: true });
  expect(document.activeElement).toBe(given("タグ"));
  key("Enter");
  key("Enter");
  expect(document.activeElement).toBe(given("メモ"));
  // It would say no.
  key("Enter");
  expect(document.activeElement).toBe(given("メモ"));
  key("ArrowDown");
  expect(active()).toBe("回答しない");
  key("ArrowUp");
  fillIn("タグ", "v1");
  key("Enter");
  expect(active()).toBe("送信");
  // Return is still down from the field before.
  expect(fireEvent.keyDown(inForm("送信"), { key: "Enter", repeat: true })).toBe(false);
  key("ArrowLeft");
  expect(active()).toBe("回答しない");
  key("ArrowDown");
  expect(document.activeElement).toBe(box());
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  expect(active()).toBe("送信");
  key("ArrowUp");
  key("ArrowUp");
  key("ArrowUp");
  key("ArrowUp");
  expect(active()).toBe("大阪");
  key("Escape");
  expect(document.activeElement).toBe(box());
  expect(callsOf("answer_bot").concat(callsOf("say_to_bot"), callsOf("stop_bot"))).toEqual([]);
});

test("goes from one form into the one below it", async () => {
  const waits = (id: string): WorkerAsks => ({
    worker: `a/${id}`,
    title: id,
    wish: "のワーカーが MCP サーバー「deploy」からの質問への回答を求めています",
    question: ofServer({ type: "form", server: "deploy", fields: [tag, memo] }, "タグは？", id),
  });
  await start();
  news.onmessage({ bot: "a", type: "asking", value: [waits("w2"), waits("w1")] });
  await settle();
  await later();
  const [first, second] = screen.getAllByRole("form");
  expect(first.textContent).toContain("「w2」のワーカーが使う MCP サーバー「deploy」からの質問");
  const of = (form: HTMLElement) => within(form);
  of(first).getByLabelText("メモ").focus();
  key("ArrowDown");
  key("ArrowDown");
  expect(document.activeElement).toBe(of(second).getByLabelText("タグ"));

  const written = of(second).getByLabelText<HTMLInputElement>("タグ");
  fireEvent.change(written, { target: { value: "v1" } });
  // Something else that comes does not take it back.
  news.onmessage({ bot: "a", type: "asking", value: [waits("w1")] });
  await settle();
  await later();
  const [left] = screen.getAllByRole("form");
  expect(of(left).getByLabelText<HTMLInputElement>("タグ").value).toBe("v1");
  fireEvent.click(inForm("送信"));
  await settle();
  const answer = { type: "filled", value: { tag: "v1" } };
  expect(callsOf("answer_bot")).toEqual([{ id: "a/w1", question: "w1", answer }]);
  const filled = { tag: ["v1"], memo: [] };
  expect(callsOf("keep_filled")).toEqual([{ id: "a/w1", question: "w1", filled }]);
});

test("has what was filled in when the user comes back, but not for the next question", async () => {
  states.a = { type: "asks", value: release };
  await start();
  fillIn("タグ", "v1");
  await menuOf(/^ghasec$/, "設定");
  await menuOf(/^Hako$/, "設定");
  fireEvent.click(pressed("閉じる"));
  await settle();
  expect(given("タグ").value).toBe("v1");

  states.a = { type: "asks", value: { ...release, id: "s2" } };
  await now(states.a, false);
  expect(given("タグ").value).toBe("");
  // Rust has it when the window opens again.
  cleanup();
  const filled = { zone: [], tag: ["v2"], count: ["2"], memo: [] };
  states.a = { type: "asks", value: { ...release, filled } };
  await start();
  expect(given("タグ").value).toBe("v2");
});

test("answers a yes or a no with one press, and a confirmation without a form", async () => {
  await start();
  const go: Field = { ...field, type: "yesNo", key: "go", value: null };
  await asks(ofServer({ type: "form", server: "deploy", fields: [go] }));
  await later();
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  expect(active()).toBe("いいえ");
  fireEvent.click(inForm("はい"));
  await asks(ofServer({ type: "form", server: "deploy", fields: [] }, "始めます。", "s2"));
  await later();
  const name = "MCP サーバー「deploy」からの確認 始めます。";
  expect(screen.getByRole("form", { name })).toBeTruthy();
  fireEvent.click(inForm("承認"));
  await asks(ofServer({ type: "form", server: "deploy", fields: [] }, "始めます。", "s3"));
  await later();
  fireEvent.click(inForm("拒否"));
  await settle();
  expect(callsOf("answer_bot").map(({ answer }) => answer)).toEqual([
    { type: "filled", value: { go: true } },
    { type: "yes" },
    { type: "no" },
  ]);
});

test("has a menu for many options, and takes no more of several than there can be", async () => {
  await start();
  const options = picks("1", "2", "3", "4", "5", "6", "7");
  const many: Field = { ...zone, label: "どれ", options, required: false };
  const two: Field = {
    ...field,
    type: "several",
    key: "s",
    label: "色",
    required: false,
    options,
    min: null,
    max: 2,
    value: [],
  };
  await asks(ofServer({ type: "form", server: "deploy", fields: [many, two] }));
  await later();
  const menu = screen.getByRole<HTMLSelectElement>("combobox", { name: "どれ" });
  const last = within(menu).getByRole<HTMLOptionElement>("option", { name: "7" });
  fireEvent.change(menu, { target: { value: last.value } });
  expect(screen.getByRole("group", { name: "色 任意" })).toBeTruthy();
  const box = (name: string) => screen.getByRole<HTMLButtonElement>("checkbox", { name });
  fireEvent.click(box("3"));
  fireEvent.click(box("1"));
  expect(box("2").disabled).toBe(true);
  expect(screen.getByText("2つまで")).toBeTruthy();
  fireEvent.click(inForm("送信"));
  await settle();
  expect(callsOf("answer_bot")).toMatchObject([
    { answer: { value: { zone: "7", s: ["1", "3"] } } },
  ]);
});

const link = (looks: string | null, opened = false): Question => {
  const host = looks === null ? "github.com" : "xn--gthub-n4a.com";
  const page = { url: `https://${host}/login?to=${host}`, host, looks };
  return ofServer({ type: "link", server: "github", page, opened }, "接続してください", "l1");
};

test("opens a page in the browser, and goes on when the user says so", async () => {
  await start();
  await asks(link(null));
  const name = "MCP サーバー「github」からのリンク 接続してください";
  expect(screen.getByRole("form", { name })).toBeTruthy();
  expect(screen.getByText("github.com").tagName).toBe("B");
  // It just came.
  fireEvent.click(inForm("ブラウザで開く"));
  await later();
  opensPage = false;
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  fireEvent.click(inForm("ブラウザで開く"));
  await settle();
  expect(screen.getByRole("alert").textContent).toBe("ブラウザで開けませんでした");
  opensPage = true;
  // A double click opens it once.
  fireEvent.click(inForm("ブラウザで開く"));
  fireEvent.click(inForm("ブラウザで開く"));
  await asks(link(null, true));
  expect(screen.queryByRole("alert")).toBeNull();
  expect(active()).toBe("続行");
  // The second press of two is for none of them.
  for (const second of ["続行", "拒否", "再度開く"]) fireEvent.click(inForm(second));
  await later();
  fireEvent.click(inForm("再度開く"));
  fireEvent.click(inForm("再度開く"));
  fireEvent.click(inForm("続行"));
  await settle();
  const page = { id: "a", question: "l1" };
  expect(callsOf("open_page_of_question")).toEqual([page, page, page]);
  expect(callsOf("answer_bot")).toEqual([{ ...page, answer: { type: "yes" } }]);
});

test("warns of an address that can look like another one", async () => {
  await start();
  await asks(link("gıthub.com"));
  await later();
  const says = "「gıthub.com（xn--gthub-n4a.com）」は別のサイトに似せたドメインの可能性があります";
  expect(screen.getByText(says)).toBeTruthy();
  expect(inForm("ブラウザで開く").className).toBe("");
  fireEvent.keyDown(box(), { key: "ArrowUp" });
  expect(active()).toBe("拒否");
});

test("shows what became of what MCP servers asked", async () => {
  const was = (id: string, became: Became, wanted: Wanted = "answer"): Item => ({
    id,
    at: null,
    what: { type: "server", server: "deploy", message: "**どこ**？", wanted, became },
  });
  const all = [
    { label: "場所", value: "東京" },
    { label: "タグ", value: "v1" },
  ];
  kept.a = [
    was("1", { type: "answered", value: all }),
    was("2", { type: "answered", value: all.slice(0, 1) }),
    was("3", { type: "answered", value: [] }),
    was("4", { type: "declined" }),
    was("5", { type: "declined" }, "confirmation"),
    was("6", { type: "accepted" }, "confirmation"),
    was("7", { type: "opened", value: "github.com" }, "visit"),
    was("8", { type: "skipped" }, "visit"),
    was("9", { type: "takenBack" }),
    was("10", { type: "unknown" }),
  ];
  await start();
  const said = [...document.querySelector(".column")!.children].map((item) => item.textContent);
  const from = "MCP サーバー「deploy」からの";
  expect(said).toEqual([
    `${from}質問に回答**どこ**？場所東京タグv1`,
    `${from}質問に回答**どこ**？東京`,
    `${from}質問に回答**どこ**？入力なし`,
    `${from}質問に回答しませんでした`,
    `${from}確認を拒否しました`,
    `${from}確認を承認しました`,
    "github.com をブラウザで開きました",
    `${from}リンクをスキップしました`,
    `${from}質問が取り消されました`,
    `${from}質問は Hako が対応していない形式です`,
  ]);
  fireEvent.click(pressed(`${from}質問が取り消されました`));
  // Nothing of it is Markdown.
  expect([...screen.getAllByText("**どこ**？")].pop()?.tagName).toBe("P");
});

const passed = (id: string, did: Passed["did"], request: string, output = true): Item => ({
  id,
  at: null,
  what: { type: "message", bot: "b", name: "ghasec", did, request, output },
});
const ofBots = () => [...document.querySelectorAll(".of-message .line")];

test("what goes between two Bots is a line each, which opens the message", async () => {
  kept.a = [
    passed("1", "received", "r1"),
    passed("2", "replied", "r1"),
    passed("3", "sent", "r2"),
    passed("4", "gotReply", "r2"),
    passed("5", "ended", "r3", false),
  ];
  outputs["3"] = { type: "text", value: "**見て**ください\nテストも" };
  await start();
  expect(ofBots().map((line) => line.textContent)).toEqual([
    "ghasec からメッセージが届きました",
    "ghasec に返事を送信しました",
    "ghasec にメッセージを送信しました",
    "ghasec から返事が届きました",
    "ghasec から返事は届きませんでした",
  ]);
  expect(document.querySelectorAll(".of-message .bot-mark")).toHaveLength(5);
  // Only that one starts something new.
  expect(ofBots().map((line) => line.closest(".begins") !== null)).toEqual([
    true,
    false,
    false,
    false,
    false,
  ]);
  expect(ofBots()[4].tagName).toBe("DIV");

  fireEvent.click(ofBots()[2]);
  await settle();
  const text = document.querySelector(".of-message .answer")!;
  expect(text.innerHTML).toContain("<strong>見て</strong>");
  expect(text.querySelector("br")).toBeTruthy();
  fireEvent.click(ofBots()[2]);
  await settle();
  expect(document.querySelector(".of-message .answer")).toBeNull();

  // The face goes with the Bot, and what was said stays.
  news.onmessage({ bot: "b", type: "gone" });
  await settle();
  expect(ofBots()).toHaveLength(5);
  expect(document.querySelector(".of-message .bot-mark")).toBeNull();
});

test("what a Bot does at set times is a line each, which opens what is to be done", async () => {
  const schedule = (id: string, of: Partial<OfSchedule>): Item => ({
    id,
    at: null,
    what: {
      type: "schedule",
      name: "朝のまとめ",
      before: null,
      did: "created",
      when: "毎日 9:00",
      output: true,
      ...of,
    },
  });
  const what = { type: "scheduled", name: "daily", due: "2026-12-30T09:00", output: true } as const;
  kept.a = [
    schedule("1", {}),
    schedule("2", { did: "changed", when: "平日 9:00" }),
    schedule("3", { did: "changed", before: "朝" }),
    schedule("4", { did: "deleted", output: false }),
    { id: "5", at: null, what },
  ];
  outputs["5"] = { type: "text", value: "昨日のコミットを\n見て" };
  await start();
  const lines = [...document.querySelectorAll(".steps .line")];
  expect(lines.map((line) => line.textContent)).toEqual([
    "スケジュール「朝のまとめ」を作成しました毎日 9:00",
    "スケジュール「朝のまとめ」を更新しました平日 9:00",
    "スケジュール「朝」の名前を「朝のまとめ」に変更しました毎日 9:00",
    "スケジュール「朝のまとめ」を削除しました",
    "daily を開始しました12/30 9:00",
  ]);
  expect(lines.map((line) => line.tagName === "BUTTON")).toEqual([true, true, true, false, true]);
  // Only what begins has the mark, and starts something new.
  expect(document.querySelectorAll(".clock")).toHaveLength(1);
  expect(lines[4].closest(".begins")?.querySelector(".clock")).toBeTruthy();

  fireEvent.click(lines[4]);
  await settle();
  expect(document.querySelector(".answer")?.textContent).toContain("昨日のコミットを");
});

test("asks whether a Bot may make a schedule with all that it is to be", async () => {
  await start();
  const question: Question = {
    id: "q",
    item: "i",
    filled: null,
    sentence: "スケジュール「夜」の更新を許可しますか？",
    description: null,
    shown: { type: "schedule", renamed: ["夜", "朝"], when: "毎日 9:00", text: "見て\n出して" },
  };
  await now({ type: "asks", value: question }, false);
  const form = screen.getByRole("form", { name: question.sentence });
  const said = [...form.querySelectorAll(".for")].map((line) => line.textContent);
  expect(said).toEqual(["夜 → 朝", "毎日 9:00"]);
  expect(form.textContent).toContain("見て出して");
});

test("a line says that the Bot waits for the reply, and since when", async () => {
  kept.a = [passed("1", "sent", "r1"), passed("2", "sent", "r2")];
  outputs["2"] = { type: "text", value: "見て" };
  await start();
  const awaits = async (...value: Awaited[]) => {
    news.onmessage({ bot: "a", type: "awaits", value });
    await settle();
    return ofBots().map((line) => line.textContent);
  };
  const sent = "ghasec にメッセージを送信しました";
  const waits = "ghasec の返事を待っています";
  expect(await awaits({ request: "r2", since: Date.now() })).toEqual([sent, `${waits} `]);
  expect(ofBots()[1].querySelector(".spinner")).toBeTruthy();
  expect(await awaits({ request: "r2", since: Date.now() - 125_000 })).toEqual([
    sent,
    `${waits} 2分`,
  ]);
  // It goes by the name it has now.
  news.onmessage({ bot: "b", type: "row", value: row("b", "レビュー") });
  const sentNow = "レビューにメッセージを送信しました";
  const waitsNow = "レビューの返事を待っています ";
  expect(await awaits({ request: "r2", since: Date.now() })).toEqual([sentNow, waitsNow]);
  // The text stays open when the reply is there.
  fireEvent.click(ofBots()[1]);
  await settle();
  expect(document.querySelector(".of-message .answer")).toBeTruthy();
  expect(await awaits()).toEqual([sentNow, sentNow]);
  expect(document.querySelector(".of-message .answer")).toBeTruthy();
  expect(document.querySelector(".spinner")).toBeNull();

  // One that broke off goes on only once the user has it do so.
  await awaits({ request: "r2", since: Date.now() });
  const broke = trouble("異常終了しました。", { why: "", goesOn: "再開" });
  await now({ type: "failed", value: broke }, false);
  await settle();
  expect(ofBots().map((line) => line.textContent)).toEqual([sentNow, sentNow]);
});

test("the list shows that a Bot waits for another one, but not over what is new", async () => {
  await start();
  const is = async (more: Partial<Row>) => {
    news.onmessage({ bot: "a", type: "row", value: row("a", "Hako", more) });
    await settle();
    const signs = document.querySelectorAll(".bots .sign [role=img]");
    return [...signs].map((sign) => sign.ariaLabel);
  };
  expect(await is({ awaits: true })).toEqual(["ほかの Bot の返事待ち"]);
  expect(await is({ awaits: true, atWork: true })).toEqual(["実行中"]);
  expect(await is({ awaits: true, unread: true })).toEqual(["未読"]);
  expect(await is({})).toEqual([]);
});

test("asks whether a message may go to a Bot with all of it", async () => {
  await start();
  await asks({
    id: "q",
    item: "i",
    filled: null,
    sentence: "Bot「ghasec」へのメッセージの送信を許可しますか？",
    description: null,
    shown: { type: "message", text: "**見て**\n<b>" },
  });
  const frame = screen.getByRole("form", {
    name: "Bot「ghasec」へのメッセージの送信を許可しますか？",
  });
  const lines = [...frame.querySelectorAll("pre > div")].map((line) => line.textContent);
  expect(lines).toEqual(["**見て**", "<b>"]);
});

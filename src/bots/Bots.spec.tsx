import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type {
  Begin,
  Change,
  Item,
  News,
  Output,
  Question,
  Row,
  State,
  Tool,
  WorkerAsks,
} from "./backend";
import { Bots } from "./Bots";
import type { Asked } from "./choosing";

type Call = { command: string; args: Record<string, unknown> };

const row = (id: string, name: string, more: Partial<Row> = {}): Row => ({
  id,
  name,
  mark: 0,
  last: null,
  unread: false,
  atWork: false,
  asks: null,
  ...more,
});
const answer = (id: string, text: string): Item => ({
  id,
  at: null,
  what: { type: "answer", text, cut: false },
});

const step = (id: string, tool: Tool, end: object | null = {}): Item => {
  const done = { at: null, outcome: "done", created: false, added: 0, removed: 0, output: true };
  const what = { type: "step", tool, end: end && { ...done, ...end } };
  return { id, at: null, what: what as Item["what"] };
};

let calls: Call[];
let outputs: Record<string, Output>;
const scrollIntoView = vi.fn();
let begin: Begin;
let kept: Record<string, Item[]>;
let takes: boolean | Promise<boolean>;
let earlier: Item[][];
let news: Channel<News>;

beforeEach(() => {
  // There is nothing to scroll in jsdom.
  Element.prototype.scrollIntoView = scrollIntoView;
  scrollIntoView.mockClear();
  calls = [];
  begin = { rows: [row("a", "Hako"), row("b", "ghasec")], open: "a", drafts: {}, choosings: {} };
  kept = { a: [], b: [answer("b1", "**二つ目**です")] };
  takes = true;
  outputs = {};
  earlier = [];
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
    if (command === "open_bot") tell(id, "opened", kept[id]);
    if (command === "say_to_bot") return takes;
    if (command === "output_of_step") return outputs[(args as { step: string }).step] ?? null;
    if (command === "earlier_with_bot") return earlier.shift() ?? [];
  });
});

function tell(bot: string, type: "opened", items: Item[]) {
  news.onmessage({
    bot,
    type,
    value: { items, writing: "", state: { type: "idle" }, asking: [] },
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

async function now(value: State, atWork: boolean) {
  news.onmessage({ bot: "a", type: "now", value });
  news.onmessage({ bot: "a", type: "row", value: row("a", "Hako", { atWork }) });
  await settle();
}

function callsOf(command: string) {
  return calls.filter((call) => call.command === command).map(({ args }) => args);
}

function box(name = "Hako"): HTMLElement {
  return screen.getByRole("textbox", { name: `${name} にメッセージ` });
}

async function write(text: string) {
  const event = new Event("paste", { cancelable: true, bubbles: true });
  const clipboardData = { getData: () => text, files: [] };
  fireEvent(box(), Object.assign(event, { clipboardData }));
  await settle();
}

const send = () => screen.getByRole<HTMLButtonElement>("button", { name: "送信" });

test("opens the Bot that was open last, and shows the window with it", async () => {
  begin.open = "b";
  await start();
  expect(screen.getByText("二つ目").tagName).toBe("STRONG");
  expect(callsOf("window_ready")).toHaveLength(1);
  const current = screen.getByRole("button", { current: true });
  expect(current.textContent).toContain("ghasec");
});

test("sends what is written with Return, and is empty then", async () => {
  await start();
  await write("やあ\n\n元気？");
  expect(callsOf("keep_draft").pop()).toEqual({ id: "a", draft: "やあ\n\n元気？" });
  fireEvent.keyDown(box(), { key: "Enter" });
  await settle();
  expect(callsOf("say_to_bot")).toEqual([{ id: "a", text: "やあ\n\n元気？", answers: false }]);
  expect(box().textContent).toBe("");
  expect(callsOf("keep_draft").pop()).toEqual({ id: "a", draft: null });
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
  expect(callsOf("say_to_bot")).toEqual([{ id: "a", text: "変換", answers: false }]);
});

test("does not keep what was sent when another Bot is opened at once", async () => {
  let reply: (said: boolean) => void = () => {};
  takes = new Promise((resolve) => (reply = resolve));
  await start();
  await write("やあ");
  fireEvent.click(send());
  await settle();
  fireEvent.click(screen.getByRole("button", { name: /ghasec/ }));
  await settle();
  reply(true);
  await settle();
  expect(box("ghasec")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: /Hako/ }));
  await settle();
  expect(box().textContent).toBe("");
});

test("asks for what is above until there is enough to scroll, or no more", async () => {
  kept.a = [{ id: "3", at: null, what: { type: "trouble", error: "", text: "" } }];
  earlier = [[answer("2", "二")], [answer("1", "一")]];
  await start();
  const asked = callsOf("earlier_with_bot").map(({ before }) => before);
  expect(asked).toEqual(["3", "2", "1"]);
  const shown = [...document.querySelectorAll(".answer")].map(({ textContent }) => textContent);
  expect(shown).toEqual(["一", "二"]);

  // Opened again, it has only the last ones again.
  fireEvent.click(screen.getByRole("button", { name: /ghasec/ }));
  await settle();
  earlier = [[answer("2", "二")]];
  fireEvent.click(screen.getByRole("button", { name: /Hako/ }));
  await settle();
  expect(document.querySelectorAll(".answer")).toHaveLength(1);
});

test("keeps what is written while the Bot is at work", async () => {
  await start();
  await now({ type: "working" }, true);
  await write("次");
  expect(send().disabled).toBe(true);
  fireEvent.keyDown(box(), { key: "Enter" });
  await now({ type: "idle" }, false);
  expect(callsOf("say_to_bot")).toEqual([]);
  // Rust knows better, such as when something else was said just now.
  takes = false;
  fireEvent.click(send());
  await settle();
  expect(callsOf("say_to_bot")).toHaveLength(1);
  expect(box().textContent).toBe("次");
});

test("keeps what is written to each Bot", async () => {
  begin.drafts = { b: "前の" };
  await start();
  await write("途中");
  fireEvent.click(screen.getByRole("button", { name: /ghasec/ }));
  await settle();
  expect(box("ghasec").textContent).toBe("前の");
  fireEvent.click(screen.getByRole("button", { name: /Hako/ }));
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
  expect(screen.getByText("こん").tagName).toBe("STRONG");
  await changes(
    { type: "written" },
    { type: "add", value: { item: answer("2", "**こんにちは**"), before: null } },
  );
  await now({ type: "idle" }, false);
  expect(screen.queryByText("こん")).toBeNull();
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
  const line = screen.getByRole("button", { expanded: false });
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
  expect(screen.queryByRole("button", { name: /a\.md|sleep/ })).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: /^tray\.rsを編集しました/ }));
  fireEvent.click(screen.getByRole("button", { name: /^cargo test/ }));
  await settle();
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
  expect(said()[4]).toBe("ls ls\npwd出力はありません");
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
  expect(screen.getByRole("img", { name: "動作中" })).toBeTruthy();
  const last = "# 見つけた\n`a` です";
  news.onmessage({ bot: "b", type: "row", value: row("b", "ghasec", { unread: true, last }) });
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
  news.onmessage({ bot: "b", type: "row", value: row("b", "ghasec", { last: "一言" }) });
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
  about: { type: "run" },
  description: "push する",
  shown: { type: "code", text: "git push\nls" },
};
const plan: Question = {
  id: "q2",
  item: null,
  about: { type: "plan" },
  description: null,
  shown: { type: "plan", text: "# 計画\n\n1. 読む\n\n```sh\nls\n```" },
};

async function asks(value: Question) {
  news.onmessage({ bot: "a", type: "now", value: { type: "asks", value } });
  news.onmessage({ bot: "a", type: "row", value: row("a", "Hako", { asks: value.about }) });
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
  expect(callsOf("say_to_bot")).toEqual([{ id: "a", text: "途中", answers: false }]);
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
  expect(screen.getByText("修正してほしいことを入力")).toBeTruthy();
  expect(box().getAttribute("aria-placeholder")).toBe("修正してほしいことを入力");
  await write("1 はやめて");
  fireEvent.click(send());
  await now({ type: "working" }, true);
  expect(callsOf("say_to_bot")).toEqual([{ id: "a", text: "1 はやめて", answers: true }]);
  expect(screen.queryByRole("form")).toBeNull();
  expect(screen.queryByText("修正してほしいことを入力")).toBeNull();
});

test("does not ask while the user writes something else", async () => {
  await start();
  await write("途中");
  await asks(command);
  expect(screen.queryByRole("form")).toBeNull();
  // It would answer what the user has not seen.
  expect(send().disabled).toBe(true);
  await later();
  await write("まだ");
  await later();
  expect(screen.queryByRole("form")).toBeNull();
  await later();
  expect(screen.getByRole("form")).toBeTruthy();
  expect(send().disabled).toBe(false);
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

const choices: Question = {
  id: "q3",
  item: "asked",
  about: { type: "ask", value: "色は？" },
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
    value: [{ worker: "a/w1", title: "仕事", question }],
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

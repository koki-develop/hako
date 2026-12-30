import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type {
  Begin,
  Item,
  News,
  Part,
  Question,
  Row,
  Runs,
  State,
  Waiting,
  WorkerAsks,
} from "./backend";
import { Bots } from "./Bots";

import values from "../shared/style/values.css?raw";
import css from "./style.css?raw";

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
const worker = { id: "a/1", title: "調べる", runs: true, atWork: true, asks: false };
const begin: Begin = {
  rows: [row("a", "Hako", { workers: [worker], expanded: true }), row("b", "ghasec")],
  open: "a",
  setup: false,
  // So that it can be sent.
  drafts: { a: [{ type: "text", value: "x" }] },
  choosings: {},
  returned: {},
};
const said: Part[] = [
  { type: "text", value: "見て" },
  { type: "file", value: { path: "/a.md" } },
  { type: "image", value: { id: "1", path: null, width: 100, height: 50 } },
];
const done = { at: null, outcome: "done", created: false, added: 0, removed: 0, output: true };
const items = [
  { id: "1", at: null, what: { type: "said", parts: said } },
  { id: "2", at: null, what: { type: "step", tool: { type: "run", command: "ls" }, end: done } },
  {
    id: "3",
    at: null,
    what: { type: "answer", cut: false, text: "[ここ](https://a.example)\n\n```\na\n```" },
  },
] as Item[];
const runs: Runs = {
  chosen: { model: "opus", effort: "high" },
  now: { model: "opus-1", effort: "high" },
  models: ["default", "opus"].map((value) => ({
    value,
    id: `${value}-1`,
    name: value,
    efforts: ["low", "high"],
  })),
};
const allows: Question = {
  id: "w",
  item: null,
  filled: null,
  sentence: "許可しますか？",
  description: null,
  shown: { type: "code", text: "ls" },
};
const asks = (shown: Question["shown"]): State => ({
  type: "asks",
  value: { id: "q", item: null, filled: null, sentence: "進めますか？", description: null, shown },
});

/** The style sheet, with an attribute in the place of the pointer: jsdom has none. */
const sheet = document.createElement("style");
sheet.textContent = (values + css).replace(/:hover/g, "[data-pointed]");

let root: HTMLElement;
let state: State;
let queue: Waiting[];
let asking: WorkerAsks[];

beforeEach(() => {
  state = { type: "idle" };
  queue = [];
  asking = [];
  root = document.createElement("div");
  root.id = "root";
  document.body.replaceChildren(root);
  document.head.replaceChildren(sheet);
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  Element.prototype.scrollIntoView = () => {};
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  Range.prototype.getBoundingClientRect = () => new DOMRect();
  Object.defineProperty(document, "fonts", {
    value: { ready: Promise.resolve() },
    configurable: true,
  });
  mockIPC((command, args) => {
    const { news, id } = args as { news: Channel<News>; id: string };
    if (command === "follow_bots") {
      tell = (value) => news.onmessage(value);
      return begin;
    }
    if (command === "open_bot") {
      const title = id === worker.id ? worker.title : null;
      const value = { title, items, writing: "", compacting: null, state, queue, held: null, runs };
      const known = [{ number: 1, worker: "a/9", title: "調べた", worked: 1000 }];
      tell({ bot: id, type: "opened", value: { ...value, asking, known, awaits: [] } });
    }
    if (command === "setup_of_bot") {
      const [when, source] = [null, "https://a.example/b"];
      const note = { file: "a.md", about: "短く", when, source, text: "短く。", at: 0 };
      const does = { id: "s", name: "朝", when: "毎日 9:00", prompt: "見て", paused: false };
      const paused = { ...does, id: "t", name: "夜", paused: true };
      return { task: "", schedules: [does, paused], notes: [note] };
    }
    return [];
  });
});

let tell: (news: News) => void;

async function settle() {
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
}

async function press(name: string | RegExp) {
  fireEvent.click(screen.getByRole("button", { name }));
  await settle();
}

async function choose(item: string) {
  fireEvent.contextMenu(screen.getByRole("button", { name: "ghasec" }), { button: 2 });
  fireEvent.click(screen.getByRole("menuitem", { name: item }));
  await settle();
}

/** How something looks, with what is in it and what it is in. */
function look(element: Element): string {
  return [element, ...element.querySelectorAll("*"), element.parentElement!]
    .map((part) => {
      const { backgroundColor, color, borderColor, textDecorationColor, filter, opacity } =
        getComputedStyle(part);
      return [backgroundColor, color, borderColor, textDecorationColor, filter, opacity].join();
    })
    .join("\n");
}

/** How much of what is behind it the background of something covers, by how it looks. */
function solid(looks: string): number {
  const [, share = "1"] = /^(?:rgba\(.*?, |color\([^)]*\/ )([\d.]+)\)/.exec(looks) ?? [];
  return Number(share);
}

/** How it looks with the pointer on it, or beside it in the same row. */
function pointed(element: Element, at: Element = element): string {
  const under: Element[] = [];
  for (let one: Element | null = at; one; one = one.parentElement) under.push(one);
  for (const one of under) one.setAttribute("data-pointed", "");
  const looks = look(element);
  for (const one of under) one.removeAttribute("data-pointed");
  return looks;
}

/** How it looks before the pointer is on it. Some show only once it is in their row. */
function before(element: Element): string {
  const isThere = getComputedStyle(element).opacity !== "0";
  return isThere ? look(element) : pointed(element, element.parentElement!);
}

const CHOSEN = [
  '[aria-current="true"]',
  // A switch that is on can still be pressed.
  '[aria-checked="true"]:not([role="switch"])',
  '[aria-haspopup][aria-expanded="true"]',
  '[data-checked="true"]',
].join();
// It is lit already, and the question is over it.
const LIT = '[data-menu="true"]';

test.each<{
  has: string;
  asking?: boolean;
  state?: State;
  queue?: Waiting[];
  act?: () => Promise<void>;
}>([
  { has: "コードをコピー" },
  {
    has: "次の質問",
    state: asks({ type: "choices", questions: ["一", "二"].map(question) }),
    // It goes on only with a press on this then.
    act: async () => {
      fireEvent.click(screen.getByRole("checkbox", { name: "A" }));
      const free = screen.getByPlaceholderText("自由に入力");
      fireEvent.change(free, { target: { value: "x" } });
      await settle();
    },
  },
  { has: "許可", state: asks({ type: "code", text: "ls" }) },
  { has: "承認", state: asks({ type: "plan", text: "進める" }) },
  {
    has: "再試行",
    state: {
      type: "failed",
      value: {
        says: "読めません",
        why: null,
        goesOn: "再試行",
        files: [{ name: "settings.json", errors: [{ setting: "", message: "x" }] }],
      },
    },
  },
  { has: "拒否", asking: true },
  { has: "今すぐ送信", state: { type: "working" }, queue: [{ id: "1", parts: said }] },
  {
    has: "保存",
    act: async () => {
      await choose("設定");
      fireEvent.change(screen.getByRole("textbox", { name: "名前" }), { target: { value: "x" } });
    },
  },
  {
    has: "検索を消去",
    act: async () => {
      await choose("設定");
      await press(/^短く/);
      fireEvent.change(screen.getByRole("searchbox"), { target: { value: "短" } });
    },
  },
  { has: "キャンセル", act: () => choose("削除…") },
  { has: "effort High", act: () => press("effort High") },
  { has: "調べる 実行中", act: () => press("調べる 実行中") },
  {
    has: "Bot を作成",
    act: async () => {
      await press("作成");
      fireEvent.click(screen.getByRole("menuitem", { name: "Bot を作成…" }));
      await settle();
      await press(/^アイコン/);
    },
  },
  { has: "作成", act: () => press("作成") },
])("what can be pressed changes under the pointer, beside 「$has」", async (scene) => {
  state = scene.state ?? state;
  queue = scene.queue ?? queue;
  const wish = "がコマンドの実行の許可を求めています";
  if (scene.asking) asking = [{ worker: "a/1", title: "調べる", wish, question: allows }];
  render(<Bots />, { container: root });
  await settle();
  await scene.act?.();
  expect(screen.queryAllByRole("button", { name: scene.has })).not.toEqual([]);

  const all = [...document.body.querySelectorAll<HTMLElement>("button, a[href], label.option")];
  const stays = (element: HTMLElement) => element.matches(`:disabled, ${CHOSEN}, ${LIT}`);
  const changes = (element: HTMLElement) => before(element) !== pointed(element);
  expect(all.filter((element) => !stays(element) && !changes(element)).map(outer)).toEqual([]);
  expect(all.filter((element) => stays(element) && changes(element)).map(outer)).toEqual([]);
  // Neither does a strong one turn pale.
  const pales = (element: HTMLElement) => solid(pointed(element)) < solid(before(element));
  expect(all.filter(pales).map(outer)).toEqual([]);
  // What is chosen stands out more than a row under the pointer.
  const lit = solid(pointed(root.appendChild(document.createElement("button"))));
  const chosen = all.filter((element) => element.matches(CHOSEN));
  expect(chosen.filter((element) => solid(look(element)) <= lit).map(outer)).toEqual([]);
});

function question(question: string) {
  return {
    question,
    several: true,
    options: ["A", "B"].map((label) => ({ label, description: null })),
  };
}

function outer(element: HTMLElement) {
  return (element.cloneNode() as HTMLElement).outerHTML + element.textContent;
}

import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Begin, Item, News, Part, Question, Row, Runs, State, Waiting } from "./backend";
import { Bots } from "./Bots";

import css from "./style.css?raw";

const row = (id: string, name: string, more: Partial<Row> = {}): Row => ({
  id,
  name,
  mark: 0,
  says: "",
  unread: false,
  atWork: false,
  workers: [],
  expanded: false,
  ...more,
});
const worker = { id: "a/1", title: "調べる", runs: true, atWork: true, asks: false };
const begin: Begin = {
  rows: [row("a", "Hako", { workers: [worker], expanded: true }), row("b", "ghasec")],
  open: "a",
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
const asks = (shown: Question["shown"]): State => ({
  type: "asks",
  value: { id: "q", item: null, sentence: "進めますか？", description: null, shown },
});

/** The style sheet, with an attribute in the place of the pointer: jsdom has none. */
const sheet = document.createElement("style");
sheet.textContent = css.replace(/:hover/g, "[data-pointed]");

let root: HTMLElement;
let state: State;
let queue: Waiting[];

beforeEach(() => {
  state = { type: "idle" };
  queue = [];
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
      const value = { items, writing: "", compacting: null, state, queue, runs };
      const finished = [{ number: 1, worker: "a/9", title: "調べた", worked: 1000 }];
      tell({ bot: id, type: "opened", value: { ...value, asking: [], finished } });
    }
    if (command === "setup_of_bot") {
      return { task: "", memories: [{ file: "a.md", about: "短く", text: "短く。", at: 0 }] };
    }
    return [];
  });
});

let tell: (news: News) => void;

async function settle() {
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
}

async function press(name: string) {
  fireEvent.click(screen.getByRole("button", { name }));
  await settle();
}

async function choose(item: string) {
  fireEvent.contextMenu(screen.getByRole("button", { name: "ghasec" }), { button: 2 });
  fireEvent.click(screen.getByRole("menuitem", { name: item }));
  await settle();
}

/** How something looks, with what is in it and the row that it is in. */
function look(element: Element): string {
  return [element, ...element.querySelectorAll("*"), element.closest(".head, .bots > li > *")]
    .filter((part) => part !== null)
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

/** How it looks with the pointer on it. */
function pointed(element: Element): string {
  const under: Element[] = [];
  for (let at: Element | null = element; at; at = at.parentElement) under.push(at);
  for (const at of under) at.setAttribute("data-pointed", "");
  const looks = look(element);
  for (const at of under) at.removeAttribute("data-pointed");
  return looks;
}

const CHOSEN = [
  '[aria-current="true"]',
  '[aria-checked="true"]',
  '[aria-pressed="true"]',
  '[aria-haspopup][aria-expanded="true"]',
  // It is lit already, and the question is over it.
  '[data-menu="true"]',
].join();

test.each<{ has: string; state?: State; queue?: Waiting[]; act?: () => Promise<void> }>([
  { has: "コードをコピー" },
  {
    has: "次の質問",
    state: asks({ type: "choices", questions: ["一", "二"].map(question) }),
    // It goes on only with a press on this then.
    act: async () => void fireEvent.click(screen.getByRole("checkbox", { name: "A" })),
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
  { has: "今すぐ送信", state: { type: "working" }, queue: [{ id: "1", parts: said }] },
  {
    has: "保存",
    act: async () => {
      await choose("設定");
      fireEvent.change(screen.getByRole("textbox", { name: "名前" }), { target: { value: "x" } });
    },
  },
  { has: "キャンセル", act: () => choose("削除…") },
  { has: "effort High", act: () => press("effort High") },
])("what can be pressed changes under the pointer, beside 「$has」", async (scene) => {
  state = scene.state ?? state;
  queue = scene.queue ?? queue;
  render(<Bots />, { container: root });
  await settle();
  await scene.act?.();
  screen.getByRole("button", { name: scene.has });

  const all = [...document.body.querySelectorAll<HTMLElement>("button, a[href], label.option")];
  const [still, live] = [true, false].map((is) =>
    all.filter((element) => element.matches(`:disabled, ${CHOSEN}`) === is),
  );
  const changes = (element: HTMLElement) => look(element) !== pointed(element);
  expect(live.filter((element) => !changes(element)).map(outer)).toEqual([]);
  expect(still.filter(changes).map(outer)).toEqual([]);
  // Neither does a strong one turn pale.
  const pales = (element: HTMLElement) => solid(pointed(element)) < solid(look(element));
  expect(live.filter(pales).map(outer)).toEqual([]);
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

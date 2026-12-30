import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, createEvent, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Begin, Command, News, Part, Question, Row } from "../backend";
import { Bots } from "../Bots";

type Invoke = (command: string, args: unknown, options?: { headers: unknown }) => unknown;
type Call = { command: string; args: unknown };

const image = (id: string, path: string | null = null): Part => ({
  type: "image",
  value: { id, path, width: 1200, height: 800 },
});
const file = (path: string): Part => ({ type: "file", value: { path } });
const text = (value: string): Part => ({ type: "text", value });
const row = (id: string, name: string): Row => ({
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
});

let calls: Call[];
let headers: unknown[];
let news: Channel<News>;
let begin: Begin;
// The URLs that macOS has, and what Rust finds at each and in what has none.
let urls: string[];
let there: Record<string, Part | null | Promise<Part | null>>;
let inData: Part | null | Promise<Part | null>;
let commands: Command[];

beforeEach(() => {
  Element.prototype.scrollIntoView = () => {};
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
  // jsdom lays nothing out, and has no dialogs.
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  Range.prototype.getBoundingClientRect = () => new DOMRect();
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
  calls = [];
  headers = [];
  begin = {
    rows: [row("a", "Hako"), row("b", "ghasec")],
    open: "a",
    setup: false,
    drafts: {},
    choosings: {},
    returned: {},
  };
  urls = [];
  there = {};
  inData = null;
  commands = [];
  mockIPC((command, args) => {
    calls.push({ command, args });
    const { id, url } = args as { id: string; url: string };
    if (command === "follow_bots") {
      news = (args as { news: Channel<News> }).news;
      return begin;
    }
    if (command === "open_bot") tellOfTalk(id);
    if (command === "say_to_bot") return true;
    if (command === "setup_of_bot") return { task: "", schedules: [], notes: [] };
    if (command === "commands_of_bot") return commands;
    if (["pasted_files", "dropped_files", "choose_files"].includes(command)) return urls;
    if (command === "attach_file") return there[url] ?? null;
    if (command === "attach_data") return inData;
  });
  // What stands in for Rust gets no headers.
  const { __TAURI_INTERNALS__: tauri } = window as unknown as Record<string, { invoke: Invoke }>;
  const { invoke } = tauri;
  tauri.invoke = (command, args, options) => {
    if (options?.headers) headers.push(options.headers);
    return invoke(command, args, options);
  };
});

function tellOfTalk(bot: string) {
  news.onmessage({
    bot,
    type: "opened",
    value: {
      title: null,
      items: [],
      writing: "",
      compacting: null,
      state: { type: "idle" },
      queue: [],
      held: null,
      runs: { chosen: { model: null, effort: null }, now: null, models: [] },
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

const box = () => document.querySelector<HTMLElement>(".ProseMirror")!;
const name = () => screen.queryAllByRole("button", { name: /、(画像|ファイル|フォルダ)$/ });
const names = () => name().map((chip) => chip.getAttribute("aria-label"));
const chips = () => Array.from(box().querySelectorAll(".chip"), (chip) => chip.textContent);
const said = () =>
  calls.flatMap(({ command, args }) =>
    command === "say_to_bot" ? [(args as { parts: Part[] }).parts] : [],
  );
const kept = () =>
  calls.flatMap(({ command, args }) =>
    command === "keep_draft" ? [(args as { draft: Part[] | null }).draft] : [],
  );

// What the clipboard or a drag has, with files as WebKit makes them.
function dataOf(all: Record<string, string>, files: string[] = []) {
  const types = [...Object.keys(all), ...(files.length > 0 ? ["Files"] : [])];
  return {
    types,
    files: files.map((name) => new File(["a"], name)),
    getData: (type: string) => all[type] ?? "",
    setData: (type: string, value: string) => (all[type] = value),
    clearData: () => {
      for (const type of Object.keys(all)) delete all[type];
    },
  };
}

async function clipboard(type: "paste" | "copy" | "cut", clipboardData: object) {
  const event = new Event(type, { cancelable: true, bubbles: true });
  fireEvent(box(), Object.assign(event, { clipboardData }));
  await settle();
}

const write = (value: string) => clipboard("paste", dataOf({ "text/plain": value }));
const paste = (...files: string[]) => clipboard("paste", dataOf({}, files));

async function press(key: string, more: object = {}) {
  fireEvent.keyDown(box(), { key, ...more });
  await settle();
}

async function drag(type: "dragOver" | "drop" | "dragLeave", over: Element, dataTransfer: object) {
  const event = createEvent[type](over, { dataTransfer });
  fireEvent(over, event);
  await settle();
  return event;
}

function later<Value>() {
  let give: (value: Value) => void;
  const value = new Promise<Value>((resolve) => (give = resolve));
  return { value, give: give! };
}

test("puts a pasted image and file where the caret is, and sends all of it in its order", async () => {
  await start();
  await write("⌘K の");
  inData = image("1");
  await paste("image.png");
  await write("は切れてる。ログは");
  urls = ["file:///x/hako.log"];
  there = { "file:///x/hako.log": file("/x/hako.log") };
  await paste("hako.log");

  expect(names()).toEqual(["画像1、画像", "hako.log、ファイル"]);
  await press("Enter");

  // Claude Code only reads a file that a space is before.
  const all = [text("⌘K の"), image("1"), text("は切れてる。ログは "), file("/x/hako.log")];
  expect(said()).toEqual([all]);
  expect(chips()).toEqual([]);
  expect(headers).toEqual([{ bot: "a", name: "image.png" }]);
});

test("shows several at once, each with a space before a file", async () => {
  await start();
  urls = ["file:///x/a.log", "file:///x/b/", "file:///x/c.png"];
  there = {
    "file:///x/a.log": file("/x/a.log"),
    "file:///x/b/": file("/x/b/"),
    "file:///x/c.png": image("1", "/x/c.png"),
  };
  await paste("a.log", "b", "c.png");

  expect(names()).toEqual(["a.log、ファイル", "b、フォルダ", "c.png、画像"]);
  await press("Enter");
  expect(said()).toEqual([[file("/x/a.log"), text(" "), file("/x/b/"), image("1", "/x/c.png")]]);
});

test("takes the text that comes with an image, unless that is its address", async () => {
  await start();
  inData = image("1");
  await clipboard("paste", dataOf({ "text/plain": "3\t4" }, ["image.png"]));
  expect(box().textContent).toBe("3\t4");
  expect(names()).toEqual([]);

  // Also when it is an address.
  await press("a", { ctrlKey: true });
  const cell = { "text/plain": "https://a.example/", "text/html": "<table><td>" };
  await clipboard("paste", dataOf(cell, ["image.png"]));
  expect(box().textContent).toBe("https://a.example/");

  const address = { "text/plain": "https://example.com/a.png" };
  await clipboard("paste", dataOf(address, ["image.png"]));
  expect(names()).toEqual(["画像1、画像"]);
});

test("keeps a file that is nowhere under its name", async () => {
  await start();
  inData = file("/bots/a/attached/1/見積.pdf");
  await paste("見積.pdf");

  expect(names()).toEqual(["見積.pdf、ファイル"]);
  expect(headers).toEqual([{ bot: "a", name: encodeURIComponent("見積.pdf") }]);
});

test("shows what is loading at once, and sends it once it is there", async () => {
  await start();
  const { value, give } = later<Part>();
  inData = value;
  await write("これ");
  await paste("image.png");
  expect(chips()).toEqual(["画像1"]);
  // Rust knows nothing of it yet.
  expect(kept().slice(-1)).toEqual([[text("これ")]]);

  await press("Enter");
  expect(said()).toEqual([]);
  give(image("1"));
  await settle();
  expect(said()).toEqual([[text("これ"), image("1")]]);
});

test("does not send what is loading when the user writes until it is there", async () => {
  await start();
  const { value, give } = later<Part>();
  inData = value;
  await paste("image.png");
  await press("Enter");
  await write("も");
  give(image("1"));
  await settle();

  expect(said()).toEqual([]);
  expect(names()).toEqual(["画像1、画像"]);
});

test("does not send the rest when something could not be attached", async () => {
  await start();
  const { value, give } = later<Part | null>();
  inData = value;
  await write("これ");
  await paste("image.png");
  await press("Enter");
  give(null);
  await settle();

  expect(chips()).toEqual([]);
  expect(said()).toEqual([]);
  expect(box().textContent).toBe("これ");
});

test("does not send the rest either once what comes after that is there", async () => {
  await start();
  const later1 = later<Part | null>();
  const later2 = later<Part | null>();
  urls = ["file:///x/a", "file:///x/b"];
  there = { "file:///x/a": later1.value, "file:///x/b": later2.value };
  await paste("a", "b");
  await press("Enter");
  later1.give(null);
  await settle();
  later2.give(file("/x/b"));
  await settle();

  expect(names()).toEqual(["b、ファイル"]);
  expect(said()).toEqual([]);
});

async function askNow(id: string) {
  const question: Question = {
    id,
    item: null,
    filled: null,
    sentence: "このコマンドの実行を許可しますか？",
    description: null,
    shown: { type: "code", text: "ls" },
  };
  news.onmessage({ bot: "a", type: "now", value: { type: "asks", value: question } });
  // It shows a while after the user wrote, and is what is meant a while after that.
  await act(() => new Promise((resolve) => setTimeout(resolve, 1100)));
  await act(() => new Promise((resolve) => setTimeout(resolve, 600)));
  expect(screen.getByRole("form")).toBeTruthy();
}

const answers = () =>
  calls.flatMap(({ command, args }) =>
    command === "say_to_bot" ? [(args as { answers: boolean }).answers] : [],
  );

test("does not answer what a Bot asks with what was sent before it asked", async () => {
  await start();
  const { value, give } = later<Part>();
  inData = value;
  await paste("image.png");
  await press("Enter");
  await askNow("q");
  give(image("1"));
  await settle();
  expect(answers()).toEqual([false]);
});

test("answers only the question that was there when it was sent", async () => {
  for (const next of ["q1", "q2"]) {
    await start();
    await askNow("q1");
    const { value, give } = later<Part>();
    inData = value;
    await paste("image.png");
    await press("Enter");
    if (next === "q2") await askNow(next);
    give(image("1"));
    await settle();
    cleanup();
  }
  expect(answers()).toEqual([true, false]);
}, 10_000);

test("has what was loading there when the user comes back to the Bot", async () => {
  await start();
  const { value, give } = later<Part>();
  inData = value;
  await paste("image.png");
  await press("Enter");
  fireEvent.click(screen.getByText("ghasec"));
  await settle();
  give(image("1"));
  await settle();
  expect(chips()).toEqual([]);

  fireEvent.click(screen.getByText("Hako"));
  await settle();
  expect(names()).toEqual(["画像1、画像"]);
  expect(said()).toEqual([]);
  expect(kept().slice(-1)).toEqual([[image("1")]]);
});

test("keeps in the draft what was there only once the user went to another Bot", async () => {
  await start();
  const { value, give } = later<Part>();
  inData = value;
  await write("これ");
  await paste("image.png");
  fireEvent.click(screen.getByRole("button", { name: "ghasec" }));
  await settle();
  give(image("1"));
  await settle();
  expect(kept().slice(-1)).toEqual([[text("これ"), image("1")]]);
});

test("deletes an image like a letter, and ⌘Z brings it back, also when it was loading", async () => {
  await start();
  const { value, give } = later<Part>();
  inData = value;
  await paste("image.png");
  // What comes right after each other is undone together.
  await act(() => new Promise((resolve) => setTimeout(resolve, 520)));
  await press("Backspace", { keyCode: 8 });
  expect(chips()).toEqual([]);
  give(image("1"));
  await settle();

  await press("z", { ctrlKey: true });
  expect(names()).toEqual(["画像1、画像"]);
});

test("copies images and files with the text, and only their names for other apps", async () => {
  begin.drafts = { a: [text("この"), image("1"), text("と\n"), file("/x/hako.log")] };
  await start();
  await press("a", { ctrlKey: true });
  const copied: Record<string, string> = { "text/html": "<b>" };
  await clipboard("cut", dataOf(copied));
  expect(copied["text/plain"]).toBe("この画像1と\nhako.log");
  expect(copied["text/html"]).toBeUndefined();
  expect(chips()).toEqual([]);

  await clipboard("paste", dataOf(copied));
  expect(names()).toEqual(["画像1、画像", "hako.log、ファイル"]);
  await press("Enter");
  expect(said()).toEqual([begin.drafts.a]);
});

test("has only the name of an image that is gone", async () => {
  begin.drafts = { a: [text("この"), image("1"), text("は")] };
  await start();
  fireEvent.error(box().querySelector("img.picture")!);
  await settle();
  await press("Enter");
  expect(said()).toEqual([[text("この画像1は")]]);
});

test("takes files that are dropped anywhere in the conversation, and none over the list", async () => {
  await start();
  await write("これ");
  urls = ["file:///x/hako.log"];
  there = { "file:///x/hako.log": file("/x/hako.log") };
  const files = dataOf({ "text/uri-list": "file:///x/hako.log" }, ["hako.log"]);
  const main = screen.getByRole("main");
  const isOver = () => document.querySelector(".box")!.getAttribute("data-over");

  await drag("dragOver", main, files);
  expect(isOver()).toBe("true");
  // It leaves one thing for another all the time.
  fireEvent(main, createEvent.dragLeave(main, { dataTransfer: files }));
  await drag("dragOver", main, files);
  await act(() => new Promise((resolve) => setTimeout(resolve, 120)));
  expect(isOver()).toBe("true");

  const list = screen.getByText("ghasec");
  await drag("dragOver", list, files);
  expect(isOver()).toBe("false");
  // WebKit would open the file.
  expect((await drag("drop", list, files)).defaultPrevented).toBe(true);
  expect(names()).toEqual([]);

  await drag("dragOver", main, files);
  expect((await drag("drop", main, files)).defaultPrevented).toBe(true);
  expect(isOver()).toBe("false");
  expect(names()).toEqual(["hako.log、ファイル"]);
  await press("Enter");
  expect(said()).toEqual([[text("これ "), file("/x/hako.log")]]);
});

test("takes no file in the place of the conversation", async () => {
  await start();
  urls = ["file:///x/hako.log"];
  there = { "file:///x/hako.log": file("/x/hako.log") };
  const files = dataOf({ "text/uri-list": "file:///x/hako.log" }, ["hako.log"]);
  fireEvent.contextMenu(screen.getByText("ghasec"), { button: 2 });
  fireEvent.click(screen.getByRole("menuitem", { name: "設定" }));
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
  const main = screen.getByRole("main");
  await drag("dragOver", main, files);
  expect((await drag("drop", main, files)).defaultPrevented).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "閉じる" }));
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
  expect(names()).toEqual([]);
});

test("lets nothing else be dropped but a text into the box", async () => {
  await start();
  const link = dataOf({ "text/plain": "https://example.com/", "text/uri-list": "" });
  const main = screen.getByRole("main");
  expect((await drag("dragOver", main, link)).defaultPrevented).toBe(true);
  expect(link).toHaveProperty("dropEffect", "none");
  // It comes even so, and WebKit would go to the address.
  expect((await drag("drop", main, link)).defaultPrevented).toBe(true);
  expect((await drag("drop", screen.getByText("ghasec"), link)).defaultPrevented).toBe(true);
  expect(document.querySelector(".box")!.getAttribute("data-over")).toBe("false");

  // jsdom does not know what is at a point.
  document.elementFromPoint = () => box().querySelector("p");
  document.caretPositionFromPoint = () => null;
  await drag("drop", box(), link);
  expect(box().textContent).toBe("https://example.com/");
});

test("takes nothing for a worker that is not there any more", async () => {
  begin.drafts = { a: [text("途中")] };
  await start();
  news.onmessage({ bot: "a", type: "now", value: { type: "stopped" } });
  await settle();
  const files = dataOf({}, ["a"]);
  const main = screen.getByRole("main");
  await drag("dragOver", main, files);
  expect(files).toHaveProperty("dropEffect", "none");
  await drag("drop", main, files);
  expect(chips()).toEqual([]);
  expect(screen.queryByRole("button", { name: "ファイルを追加" })).toBeNull();
});

test("is not over the conversation any more once the drag left the window", async () => {
  await start();
  const files = dataOf({}, ["a"]);
  const main = screen.getByRole("main");
  await drag("dragOver", main, files);
  await drag("dragLeave", main, files);
  await act(() => new Promise((resolve) => setTimeout(resolve, 120)));
  expect(document.querySelector(".box")!.getAttribute("data-over")).toBe("false");
});

test("puts in what the user chooses", async () => {
  await start();
  urls = ["file:///x/%E6%A4%9C%E7%B4%A2/"];
  there = { [urls[0]]: file("/x/検索/") };
  fireEvent.click(screen.getByRole("button", { name: "ファイルを追加" }));
  await settle();
  expect(names()).toEqual(["検索、フォルダ"]);
});

test("asks only once at a time what to choose", async () => {
  await start();
  const add = screen.getByRole("button", { name: "ファイルを追加" });
  const asked = () => calls.filter(({ command }) => command === "choose_files").length;
  fireEvent.click(add);
  fireEvent.click(add);
  await settle();
  expect(asked()).toBe(1);
  fireEvent.click(add);
  await settle();
  expect(asked()).toBe(2);
});

test("keeps what is selected when a file is dropped beside the box", async () => {
  await start();
  await write("これ");
  await press("a", { ctrlKey: true });
  urls = ["file:///x/a"];
  there = { "file:///x/a": file("/x/a") };
  await drag("drop", screen.getByRole("main"), dataOf({}, ["a"]));
  await press("Enter");
  expect(said()).toEqual([[text("これ "), file("/x/a")]]);
});

test("keeps what is selected when the user chooses nothing", async () => {
  await start();
  await write("これ");
  await press("a", { ctrlKey: true });
  fireEvent.click(screen.getByRole("button", { name: "ファイルを追加" }));
  await settle();
  expect(box().textContent).toBe("これ");
});

test("puts in what was chosen after a conversion that ended in between", async () => {
  await start();
  const { value, give } = later<string[]>();
  urls = value as unknown as string[];
  there = { "file:///x/a": file("/x/a") };
  fireEvent.compositionStart(box());
  fireEvent.click(screen.getByRole("button", { name: "ファイルを追加" }));
  await settle();
  fireEvent.compositionEnd(box());
  await settle();
  give(["file:///x/a"]);
  await settle();
  expect(names()).toEqual(["a、ファイル"]);
});

test("waits for the end of a conversion", async () => {
  await start();
  urls = ["file:///x/a"];
  there = { "file:///x/a": file("/x/a") };
  fireEvent.compositionStart(box());
  fireEvent.click(screen.getByRole("button", { name: "ファイルを追加" }));
  await settle();
  expect(chips()).toEqual([]);
  fireEvent.compositionEnd(box());
  await settle();
  expect(names()).toEqual(["a、ファイル"]);
});

test("shows an image large, and a file in the Finder", async () => {
  begin.drafts = { a: [image("1"), file("/x/a")] };
  await start();
  const [first, second] = name();
  fireEvent.keyDown(second, { key: "Enter" });
  await settle();
  expect(said()).toEqual([]);
  fireEvent.click(second);
  expect(calls.slice(-1)[0]).toMatchObject({ command: "show_file", args: { path: "/x/a" } });
  fireEvent.click(first);
  const dialog = screen.getByRole("dialog", { name: "画像1、画像" });
  expect(dialog.querySelector("img")!.src).toBe("picture://localhost/1");
  fireEvent.click(dialog);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("shows an image larger under the pointer, and where the arrow keys go to", async () => {
  begin.drafts = { a: [file("/x/a"), text("と"), image("1")] };
  await start();
  const peek = () => document.querySelector<HTMLImageElement>(".peek");
  const [first, second] = name();
  fireEvent.mouseEnter(first);
  expect(peek()).toBeNull();
  fireEvent.mouseEnter(second);
  expect(peek()!.src).toBe("picture://localhost/1");
  expect([peek()!.width, peek()!.height]).toEqual([300, 200]);
  fireEvent.mouseLeave(second);
  expect(peek()).toBeNull();

  await press("ArrowLeft", { keyCode: 37 });
  expect(peek()).not.toBeNull();
  await press("Backspace", { keyCode: 8 });
  expect(peek()).toBeNull();
  expect(names()).toEqual(["a、ファイル"]);
});

test("puts back what a Bot did not read above what is written", async () => {
  begin.drafts = { a: [image("2")] };
  begin.returned = { a: [{ number: 1, parts: [text("前の"), image("1")] }] };
  await start();
  await press("Enter");
  expect(said()).toEqual([[text("前の"), image("1"), text("\n"), image("2")]]);
});

test("offers commands after a slash that a space is before, also after an image", async () => {
  commands = [{ name: "compact", hint: "" } as Command];
  begin.drafts = { a: [image("1"), text(" ")] };
  await start();
  await write("/com");
  expect(calls.find(({ command }) => command === "commands_of_bot")!.args).toMatchObject({
    typed: "com",
    first: false,
  });
  await press("Enter");
  await press("Enter");
  expect(said()).toEqual([[image("1"), text(" /compact ")]]);
  cleanup();
});

test("says what to write only while there is nothing at all", async () => {
  begin.drafts = { a: [image("1")] };
  await start();
  expect(document.querySelector(".placeholder")).toBeNull();
  expect(screen.getByRole("button", { name: "送信" })).toHaveProperty("disabled", false);
});

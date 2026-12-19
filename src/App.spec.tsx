import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import App from "./App";

type Hit = { name: string; path: string; icon: string };
type Call = { command: string; args: Record<string, unknown> };

const notes: Hit = {
  name: "メモ",
  path: "/System/Applications/Notes.app",
  icon: "icon://localhost/%2FSystem%2FApplications%2FNotes%2Eapp?v=1",
};
const numbers: Hit = {
  name: "Numbers",
  path: "/Applications/Numbers.app",
  icon: "icon://localhost/%2FApplications%2FNumbers%2Eapp?v=2",
};
const nova: Hit = {
  name: "Nova",
  path: "/Applications/Nova.app",
  icon: "icon://localhost/%2FApplications%2FNova%2Eapp?v=3",
};

let calls: Call[];
let commands: string[];
// What search_apps answers. A test can hand back a promise to decide when the
// answer arrives.
let answer: (query: string) => Hit[] | Promise<Hit[]>;

// Each test gets a fresh mock. The previous one is left in place rather than
// cleared, because the component stops listening through it after unmount.
beforeEach(() => {
  calls = [];
  commands = [];
  answer = () => [notes, numbers, nova];
  mockIPC(
    (command, args) => {
      calls.push({ command, args: args as Record<string, unknown> });
      commands.push(command);
      if (command === "search_apps") return answer((args as { query: string }).query);
    },
    { shouldMockEvents: true },
  );

  // jsdom lays nothing out, so the launcher measures as the input, 60 high,
  // and 40 more for each app listed.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const rows = this.querySelectorAll('[role="option"]').length;
    return DOMRect.fromRect({ width: 720, height: 60 + 40 * rows });
  });
});

function searchInput(): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("textbox");
}

async function type(text: string) {
  await act(async () => {
    fireEvent.change(searchInput(), { target: { value: text } });
  });
}

// Fires a key on the input and says whether the page let the browser act on it.
function press(init: KeyboardEventInit & { keyCode?: number }): boolean {
  return fireEvent.keyDown(searchInput(), init);
}

function listed(): string[] {
  return screen.queryAllByRole("option").map((option) => option.textContent ?? "");
}

function selected(): string | undefined {
  return screen
    .queryAllByRole("option")
    .find((option) => option.getAttribute("aria-selected") === "true")?.textContent;
}

function callsOf(command: string): Call[] {
  return calls.filter((call) => call.command === command);
}

test("shows the search input", () => {
  render(<App />);

  expect(searchInput().placeholder).toBe("検索");
});

test("names the search input for assistive technology", () => {
  render(<App />);

  expect(screen.getByRole("textbox", { name: "検索" })).toBe(searchInput());
});

test("focuses the search input from the start", () => {
  render(<App />);

  expect(document.activeElement).toBe(searchInput());
});

test("lists the apps that match what is typed, with the first one selected", async () => {
  render(<App />);

  await type("n");

  expect(callsOf("search_apps")).toEqual([{ command: "search_apps", args: { query: "n" } }]);
  expect(listed()).toEqual(["メモ", "Numbers", "Nova"]);
  expect(selected()).toBe("メモ");
});

test("shows the icon of each app before its name, from the address Rust gave", async () => {
  render(<App />);

  await type("n");

  const icons = screen.getAllByRole("option").map((option) => {
    const icon = option.querySelector("img");
    // The icon comes first in the row, so the names start at the same place.
    expect(option.firstElementChild).toBe(icon);
    return icon?.getAttribute("src");
  });
  expect(icons).toEqual([notes.icon, numbers.icon, nova.icon]);
  expect(listed()).toEqual(["メモ", "Numbers", "Nova"]);
});

test("names each row by its app alone for assistive technology", async () => {
  render(<App />);

  await type("n");

  // The icon says nothing the name does not, so it is decoration.
  expect(screen.queryAllByRole("img")).toEqual([]);
  expect(screen.getByRole("option", { name: "メモ" })).toBe(screen.getAllByRole("option")[0]);
});

test("lists nothing and asks for nothing when the input is emptied", async () => {
  render(<App />);
  await type("n");

  await type("");

  expect(listed()).toEqual([]);
  expect(callsOf("search_apps").map((call) => call.args.query)).toEqual(["n"]);
});

test("lists nothing and asks for nothing when only spaces are left", async () => {
  render(<App />);
  await type("n");

  await type(" \u3000");

  expect(listed()).toEqual([]);
  expect(callsOf("search_apps").map((call) => call.args.query)).toEqual(["n"]);
});

test("moves the selection one app with ctrl+n and ctrl+p, and stops at the ends", async () => {
  render(<App />);
  await type("n");

  const moved = press({ key: "p", ctrlKey: true });
  expect(selected()).toBe("メモ");
  press({ key: "n", ctrlKey: true });
  expect(selected()).toBe("Numbers");
  press({ key: "n", ctrlKey: true });
  press({ key: "n", ctrlKey: true });
  expect(selected()).toBe("Nova");
  press({ key: "p", ctrlKey: true });
  expect(selected()).toBe("Numbers");

  // The browser would otherwise move the cursor in the input.
  expect(moved).toBe(false);
});

test("moves the selection with ctrl+n and ctrl+p while Caps Lock is on", async () => {
  render(<App />);
  await type("n");

  press({ key: "N", ctrlKey: true });
  press({ key: "N", ctrlKey: true });
  press({ key: "P", ctrlKey: true });

  expect(selected()).toBe("Numbers");
});

test.each([
  { name: "ctrl+shift+n", init: { key: "N", ctrlKey: true, shiftKey: true } },
  { name: "ctrl+alt+n", init: { key: "n", ctrlKey: true, altKey: true } },
  { name: "cmd+ctrl+n", init: { key: "n", ctrlKey: true, metaKey: true } },
  { name: "a plain n", init: { key: "n" } },
])("keeps the selection on $name", async ({ init }) => {
  render(<App />);
  await type("n");

  expect(press(init)).toBe(true);

  expect(selected()).toBe("メモ");
});

test("selects the first app again after more is typed", async () => {
  render(<App />);
  await type("n");
  press({ key: "n", ctrlKey: true });

  await type("no");

  expect(selected()).toBe("メモ");
});

test("ignores an answer that comes after the answer to a later query", async () => {
  let answerFirst: (hits: Hit[]) => void = () => {};
  answer = (query) => (query === "n" ? new Promise((resolve) => (answerFirst = resolve)) : [nova]);
  render(<App />);
  await type("n");
  await type("nov");

  await act(async () => answerFirst([notes, numbers]));

  expect(listed()).toEqual(["Nova"]);
});

test("ignores an answer that comes after the input is emptied", async () => {
  let answerFirst: (hits: Hit[]) => void = () => {};
  answer = () => new Promise((resolve) => (answerFirst = resolve));
  render(<App />);
  await type("n");
  await type("");

  await act(async () => answerFirst([notes, numbers]));

  expect(listed()).toEqual([]);
});

test("searches again when the apps change, keeping the selected app", async () => {
  render(<App />);
  await type("n");
  press({ key: "n", ctrlKey: true });
  answer = () => [nova, notes, numbers];

  await act(async () => {
    await emit("apps-changed");
  });

  expect(callsOf("search_apps").map((call) => call.args.query)).toEqual(["n", "n"]);
  expect(listed()).toEqual(["Nova", "メモ", "Numbers"]);
  expect(selected()).toBe("Numbers");
});

test("selects the first app when the apps change before more typed text is answered", async () => {
  render(<App />);
  await type("n");
  press({ key: "n", ctrlKey: true });
  let asked = 0;
  // The answer to the typing never arrives: the search after the change
  // replaces it.
  answer = () => (++asked === 1 ? new Promise(() => {}) : [notes, numbers]);
  await type("nu");

  await act(async () => {
    await emit("apps-changed");
  });

  expect(listed()).toEqual(["メモ", "Numbers"]);
  expect(selected()).toBe("メモ");
});

test("selects the first app when the selected app is gone after the apps change", async () => {
  render(<App />);
  await type("n");
  press({ key: "n", ctrlKey: true });
  answer = () => [nova, notes];

  await act(async () => {
    await emit("apps-changed");
  });

  expect(selected()).toBe("Nova");
});

test("asks for nothing when the apps change while the input is empty", async () => {
  render(<App />);

  await act(async () => {
    await emit("apps-changed");
  });

  expect(callsOf("search_apps")).toEqual([]);
});

test("opens the selected app on Enter", async () => {
  render(<App />);
  await type("n");
  press({ key: "n", ctrlKey: true });

  press({ key: "Enter" });

  expect(callsOf("open_app")).toEqual([{ command: "open_app", args: { path: numbers.path } }]);
});

test("opens nothing on Enter when no app matches", async () => {
  answer = () => [];
  render(<App />);
  await type("zzz");

  press({ key: "Enter" });

  expect(callsOf("open_app")).toEqual([]);
});

test.each([
  { name: "Enter while composing", init: { key: "Enter", isComposing: true } },
  { name: "ctrl+n while composing", init: { key: "n", ctrlKey: true, isComposing: true } },
  { name: "ctrl+p while composing", init: { key: "p", ctrlKey: true, isComposing: true } },
  // WebKit reports the key that ends a composition with keyCode 229 after
  // isComposing has already gone back to false.
  { name: "the Enter that ends a composition", init: { key: "Enter", keyCode: 229 } },
])("leaves $name to the input method", async ({ init }) => {
  render(<App />);
  await type("n");
  press({ key: "n", ctrlKey: true });

  press(init);

  expect(selected()).toBe("Numbers");
  expect(callsOf("open_app")).toEqual([]);
});

test("hides the launcher on Escape", () => {
  render(<App />);

  fireEvent.keyDown(searchInput(), { key: "Escape" });

  expect(commands).toEqual(["hide_launcher"]);
});

test("hides the launcher on Escape while apps are listed", async () => {
  render(<App />);
  await type("n");

  press({ key: "Escape" });

  expect(callsOf("hide_launcher")).toHaveLength(1);
  expect(callsOf("open_app")).toEqual([]);
});

test.each([
  { name: "while composing", init: { key: "Escape", isComposing: true } },
  // WebKit reports the key that ends a composition with keyCode 229 after
  // isComposing has already gone back to false.
  { name: "on the key that ends a composition", init: { key: "Escape", keyCode: 229 } },
])("keeps the launcher on Escape $name", ({ init }) => {
  render(<App />);

  fireEvent.keyDown(searchInput(), init);

  expect(commands).toEqual([]);
});

test("keeps the launcher on other keys", () => {
  render(<App />);

  fireEvent.keyDown(searchInput(), { key: "a" });

  expect(commands).toEqual([]);
});

test("clears the input and the apps, and focuses the input, each time the launcher is shown", async () => {
  render(<App />);
  await type("n");
  const input = searchInput();
  input.blur();

  await act(async () => {
    await emit("launcher-shown");
  });

  expect(input.value).toBe("");
  expect(listed()).toEqual([]);
  expect(document.activeElement).toBe(input);
});

test("fits the window to the apps listed", async () => {
  render(<App />);

  await type("n");
  await type("");

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([180, 60]);
});

test("fits the window again after the launcher is shown again", async () => {
  render(<App />);
  await type("n");
  await act(async () => {
    await emit("launcher-shown");
  });

  await type("n");

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([180, 180]);
});

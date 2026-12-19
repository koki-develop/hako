import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import App from "./App";

type Hit = { id: string; name: string; icon: string };
type Call = { command: string; args: Record<string, unknown> };

const notes: Hit = {
  name: "メモ",
  id: "app:/System/Applications/Notes.app",
  icon: "icon://localhost/%2FSystem%2FApplications%2FNotes%2Eapp?v=1",
};
const numbers: Hit = {
  name: "Numbers",
  id: "app:/Applications/Numbers.app",
  icon: "icon://localhost/%2FApplications%2FNumbers%2Eapp?v=2",
};
const nova: Hit = {
  name: "Nova",
  id: "app:/Applications/Nova.app",
  icon: "icon://localhost/%2FApplications%2FNova%2Eapp?v=3",
};
const calendar: Hit = {
  name: "カレンダー",
  id: "app:/System/Applications/Calendar.app",
  icon: "icon://localhost/%2FSystem%2FApplications%2FCalendar%2Eapp?v=4",
};
// What Rust lists for an empty input: every app, the ones used lately first.
const everyApp: Hit[] = [numbers, calendar, notes, nova];
const everyName = ["Numbers", "カレンダー", "メモ", "Nova"];
// App 01 to App 30: more apps than the eight the list shows at once.
const many: Hit[] = Array.from({ length: 30 }, (_, index) => {
  const name = `App ${String(index + 1).padStart(2, "0")}`;
  return { id: `app:/Applications/${name}.app`, name, icon: `icon://localhost/${index + 1}` };
});

let calls: Call[];
let commands: string[];
// What search_items answers. A test can hand back a promise to decide when the
// answer arrives.
let answer: (query: string) => Hit[] | Promise<Hit[]>;

// Each test gets a fresh mock. The previous one is left in place rather than
// cleared, because the component stops listening through it after unmount.
beforeEach(() => {
  calls = [];
  commands = [];
  answer = (query) => (query.trim() === "" ? everyApp : [notes, numbers, nova]);
  mockIPC(
    (command, args) => {
      calls.push({ command, args: args as Record<string, unknown> });
      commands.push(command);
      if (command === "search_items") return answer((args as { query: string }).query);
    },
    { shouldMockEvents: true },
  );

  // jsdom lays nothing out, so the launcher measures as the input, 60 high,
  // and 40 more for each app listed, up to the eight the list shows at once.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const rows = this.querySelectorAll('[role="option"]').length;
    return DOMRect.fromRect({ width: 720, height: 60 + 40 * Math.min(rows, 8) });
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

// What the page asked of Rust besides the list, which it asks for from the
// start.
function asked(): string[] {
  return commands.filter((command) => command !== "search_items");
}

// What the page searched for, in order.
function queries(): unknown[] {
  return callsOf("search_items").map((call) => call.args.query);
}

async function hide() {
  await act(async () => {
    await emit("launcher-hidden");
  });
}

async function show() {
  await act(async () => {
    await emit("launcher-shown");
  });
}

async function itemsChanged() {
  await act(async () => {
    await emit("items-changed");
  });
}

// Presses ctrl+n as many times.
function down(times: number) {
  for (let i = 0; i < times; i++) press({ key: "n", ctrlKey: true });
}

// What scrolls the apps.
function list(): HTMLElement {
  const scroller = screen.getByRole("listbox").parentElement;
  if (!scroller) throw new Error("the list is not in the page");
  return scroller;
}

// Scrolls the list as a wheel or a drag does: the list is already there when
// the page hears of it.
function scrollByHand(top: number) {
  list().scrollTop = top;
  fireEvent.scroll(list());
}

// Collects each place the page scrolls the list to from here on.
function placements(): number[] {
  const element = list();
  const tops: number[] = [];
  let current = element.scrollTop;
  Object.defineProperty(element, "scrollTop", {
    configurable: true,
    get: () => current,
    set: (top: number) => {
      tops.push(top);
      current = top;
    },
  });
  return tops;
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

  expect(queries()).toEqual(["", "n"]);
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

test("lists every app, with the first one selected, before anything is typed", async () => {
  render(<App />);
  await act(async () => {});

  expect(queries()).toEqual([""]);
  expect(listed()).toEqual(everyName);
  expect(selected()).toBe("Numbers");
});

test("lists every app again when the input is emptied", async () => {
  render(<App />);
  await type("n");

  await type("");

  expect(listed()).toEqual(everyName);
  expect(queries()).toEqual(["", "n", ""]);
});

test("lists every app when only spaces are left", async () => {
  render(<App />);
  await type("n");

  await type(" \u3000");

  expect(listed()).toEqual(everyName);
  expect(queries()).toEqual(["", "n", " \u3000"]);
});

test("opens the first app listed on Enter before anything is typed", async () => {
  render(<App />);
  await act(async () => {});

  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: numbers.id } }]);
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
  answer = (query) =>
    query === "n" ? new Promise((resolve) => (answerFirst = resolve)) : everyApp;
  render(<App />);
  await type("n");
  await type("");

  await act(async () => answerFirst([notes, numbers]));

  expect(listed()).toEqual(everyName);
});

test("searches again when the apps change, keeping the selected app", async () => {
  render(<App />);
  await type("n");
  press({ key: "n", ctrlKey: true });
  answer = () => [nova, notes, numbers];

  await act(async () => {
    await emit("items-changed");
  });

  expect(queries()).toEqual(["", "n", "n"]);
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
    await emit("items-changed");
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
    await emit("items-changed");
  });

  expect(selected()).toBe("Nova");
});

test("lists every app again when the apps change while the input is empty, keeping the selected app", async () => {
  render(<App />);
  await act(async () => {});
  press({ key: "n", ctrlKey: true });
  answer = () => [nova, calendar, numbers];

  await itemsChanged();

  expect(queries()).toEqual(["", ""]);
  expect(listed()).toEqual(["Nova", "カレンダー", "Numbers"]);
  expect(selected()).toBe("カレンダー");
});

test("puts a new image in a row whose icon has a new address, and keeps the image of one whose address stays", async () => {
  render(<App />);
  await act(async () => {});
  const icon = (name: string) =>
    screen.getByRole("option", { name }).querySelector("img") as HTMLImageElement;
  const notesBefore = icon("メモ");
  const numbersBefore = icon("Numbers");
  // The look of the Mac changed for Notes alone: its icon has a new address.
  const restyled: Hit = { ...notes, icon: `${notes.icon}.1` };
  answer = () => [numbers, calendar, restyled, nova];

  await itemsChanged();

  // A browser shows the picture an image had until the new one has loaded:
  // only a new image never shows the icon in the earlier look.
  expect(icon("メモ")).not.toBe(notesBefore);
  expect(icon("メモ").getAttribute("src")).toBe(restyled.icon);
  expect(icon("Numbers")).toBe(numbersBefore);
});

test("opens the selected app on Enter", async () => {
  render(<App />);
  await type("n");
  press({ key: "n", ctrlKey: true });

  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: numbers.id } }]);
});

test("keeps the selected item by its id when two items share a name", async () => {
  const first: Hit = { id: "app:/Applications/Dup.app", name: "Dup", icon: "icon://localhost/a" };
  const second: Hit = {
    id: "app:/Users/koki/Applications/Dup.app",
    name: "Dup",
    icon: "icon://localhost/b",
  };
  answer = () => [first, second];
  render(<App />);
  await type("d");
  press({ key: "n", ctrlKey: true });
  // The second is selected. Kept by name or by place, the first would be
  // selected once the order changes.
  answer = () => [second, first];

  await act(async () => {
    await emit("items-changed");
  });
  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: second.id } }]);
});

test("names the list of items for assistive technology", async () => {
  render(<App />);
  await type("n");

  expect(screen.getByRole("listbox", { name: "候補" })).toBeDefined();
});

test("opens nothing on Enter when no app matches", async () => {
  answer = () => [];
  render(<App />);
  await type("zzz");

  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([]);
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
  expect(callsOf("run_item")).toEqual([]);
});

test("hides the launcher on Escape", () => {
  render(<App />);

  fireEvent.keyDown(searchInput(), { key: "Escape" });

  expect(asked()).toEqual(["hide_launcher"]);
});

test("hides the launcher on Escape while apps are listed", async () => {
  render(<App />);
  await type("n");

  press({ key: "Escape" });

  expect(callsOf("hide_launcher")).toHaveLength(1);
  expect(callsOf("run_item")).toEqual([]);
});

test.each([
  { name: "while composing", init: { key: "Escape", isComposing: true } },
  // WebKit reports the key that ends a composition with keyCode 229 after
  // isComposing has already gone back to false.
  { name: "on the key that ends a composition", init: { key: "Escape", keyCode: 229 } },
])("keeps the launcher on Escape $name", ({ init }) => {
  render(<App />);

  fireEvent.keyDown(searchInput(), init);

  expect(asked()).toEqual([]);
});

test("keeps the launcher on other keys", () => {
  render(<App />);

  fireEvent.keyDown(searchInput(), { key: "a" });

  expect(asked()).toEqual([]);
});

test("focuses the input each time the launcher is shown", async () => {
  render(<App />);
  await hide();
  const input = searchInput();
  input.blur();

  await show();

  expect(document.activeElement).toBe(input);
});

test("empties text that reached the input after the launcher was hidden, when it is shown", async () => {
  render(<App />);
  await hide();
  await type("n");

  await show();

  expect(searchInput().value).toBe("");
  expect(listed()).toEqual(everyName);
});

test("keeps the list made while the launcher was hidden, and a selection moved since it was shown", async () => {
  render(<App />);
  await hide();
  await show();

  press({ key: "n", ctrlKey: true });
  await act(async () => {});

  expect(queries()).toEqual(["", ""]);
  expect(selected()).toBe("カレンダー");
});

test("lists every app at once when the launcher is hidden, before the new list comes", async () => {
  render(<App />);
  await act(async () => {});
  await type("n");
  // The list asked for when the launcher is hidden never comes.
  answer = () => new Promise(() => {});

  await hide();

  expect(searchInput().value).toBe("");
  expect(listed()).toEqual(everyName);
  expect(selected()).toBe("Numbers");
});

test("lists every app again when the launcher is hidden, with the first selected", async () => {
  render(<App />);
  await act(async () => {});
  press({ key: "n", ctrlKey: true });
  answer = () => [nova, numbers];

  await hide();

  expect(queries()).toEqual(["", ""]);
  expect(listed()).toEqual(["Nova", "Numbers"]);
  expect(selected()).toBe("Nova");
});

test("fits the window to every app when the launcher is hidden", async () => {
  render(<App />);
  await act(async () => {});
  await type("n");

  await hide();

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 180, 220]);
});

test("ignores an answer that comes after the launcher is hidden", async () => {
  let answerFirst: (hits: Hit[]) => void = () => {};
  answer = (query) =>
    query === "n" ? new Promise((resolve) => (answerFirst = resolve)) : everyApp;
  render(<App />);
  await type("n");
  await hide();

  await act(async () => answerFirst([notes, numbers]));

  expect(listed()).toEqual(everyName);
});

test("selects the first app when the apps change their order under a selection nobody moved", async () => {
  render(<App />);
  await act(async () => {});
  // An app opened from the launcher is recorded as used after it is shown again.
  answer = () => [nova, numbers, calendar, notes];

  await itemsChanged();

  expect(listed()).toEqual(["Nova", "Numbers", "カレンダー", "メモ"]);
  expect(selected()).toBe("Nova");
});

test("keeps a selection moved right after the launcher is shown, when the list asked for on hiding comes late", async () => {
  render(<App />);
  await act(async () => {});
  let answerHidden: (hits: Hit[]) => void = () => {};
  answer = () => new Promise((resolve) => (answerHidden = resolve));
  await hide();
  await show();
  press({ key: "n", ctrlKey: true });

  await act(async () => answerHidden([nova, calendar, numbers]));

  expect(listed()).toEqual(["Nova", "カレンダー", "Numbers"]);
  expect(selected()).toBe("カレンダー");
});

test("selects the first app when the apps change while the launcher is hidden", async () => {
  render(<App />);
  await hide();
  // An app opened from the launcher is now used the most.
  answer = () => [nova, numbers, calendar, notes];

  await itemsChanged();

  expect(listed()).toEqual(["Nova", "Numbers", "カレンダー", "メモ"]);
  expect(selected()).toBe("Nova");
});

test("starts the list at the top, with the first app selected, when the launcher comes back", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  down(12);
  expect(list().scrollTop).toBe(200);
  await act(async () => {
    await emit("launcher-hidden");
  });
  await act(async () => {
    await emit("launcher-shown");
  });

  await type("app");

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

test("fits the window to the apps listed", async () => {
  render(<App />);
  await act(async () => {});

  await type("n");
  await type("");

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 180, 220]);
});

test("fits the window as it was left when the launcher is shown again", async () => {
  render(<App />);
  await hide();

  await show();
  await type("n");

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 180]);
});

test("lists every app that matches, and draws only the ones near the window", async () => {
  answer = () => many;
  render(<App />);

  await type("app");

  const options = screen.getAllByRole("option");
  expect(listed()).toEqual(many.slice(0, 17).map((hit) => hit.name));
  expect(options.map((option) => option.getAttribute("aria-setsize"))).toEqual(
    options.map(() => "30"),
  );
  expect(options.map((option) => option.getAttribute("aria-posinset"))).toEqual(
    options.map((_, index) => String(index + 1)),
  );
});

test("scrolls the list when the selection moves past the window", async () => {
  answer = () => many;
  render(<App />);
  await type("app");

  down(7);
  expect(selected()).toBe("App 08");
  expect(list().scrollTop).toBe(0);

  down(1);
  expect(selected()).toBe("App 09");
  expect(list().scrollTop).toBe(40);

  press({ key: "p", ctrlKey: true });
  expect(list().scrollTop).toBe(40);
});

test("reaches the last app of a long list, and opens it", async () => {
  answer = () => many;
  render(<App />);
  await type("app");

  down(40);
  expect(selected()).toBe("App 30");
  expect(list().scrollTop).toBe(880);
  expect(listed()).toContain("App 30");

  press({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: many[29].id } }]);
});

test("leaves the list where a scroll by hand put it", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  list().scrollTop = 400;
  const placed = placements();

  fireEvent.scroll(list());

  expect(placed).toEqual([]);
  expect(listed()).toContain("App 20");
  expect(listed()).not.toContain("App 01");
});

test("opens the selected app on Enter after a scroll by hand took it out of the window", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  press({ key: "n", ctrlKey: true });
  scrollByHand(880);

  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: many[1].id } }]);
});

test("comes back to the selection on the next move after a scroll by hand", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  scrollByHand(880);

  press({ key: "n", ctrlKey: true });

  expect(selected()).toBe("App 02");
  expect(list().scrollTop).toBe(40);
});

test("comes back to the selection after a scroll by hand the page has not heard of yet", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  list().scrollTop = 880;

  press({ key: "n", ctrlKey: true });

  expect(selected()).toBe("App 02");
  expect(list().scrollTop).toBe(40);
});

test("starts the list at the top again after more is typed", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  down(12);
  expect(list().scrollTop).toBe(200);

  await type("app ");

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

test("starts the list at the top again after more is typed, wherever a scroll by hand left it", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  list().scrollTop = 400;

  await type("app ");

  expect(list().scrollTop).toBe(0);
});

test("leaves the list where it is when the apps change and the selected app is still listed", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  down(12);
  scrollByHand(600);
  const placed = placements();

  await act(async () => {
    await emit("items-changed");
  });

  expect(placed).toEqual([]);
  expect(list().scrollTop).toBe(600);
  press({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: many[12].id } }]);
});

test("starts the list at the top when the selected app is gone after the apps change", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  down(12);
  answer = () => many.filter((hit) => hit !== many[12]);

  await act(async () => {
    await emit("items-changed");
  });

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

test("keeps the keyboard in the input when anything but the input is pressed", async () => {
  render(<App />);
  await type("n");

  // The browser would otherwise take the focus from the input.
  expect(fireEvent.mouseDown(screen.getAllByRole("option")[1])).toBe(false);
  expect(fireEvent.mouseDown(screen.getByRole("listbox"))).toBe(false);
  expect(fireEvent.mouseDown(list())).toBe(false);
  expect(fireEvent.mouseDown(document.body)).toBe(false);
  expect(fireEvent.mouseDown(searchInput())).toBe(true);
});

test("opens the app in a row that is clicked, whichever app is selected", async () => {
  render(<App />);
  await type("n");

  fireEvent.click(screen.getAllByRole("option")[1]);

  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: numbers.id }]);
  expect(selected()).toBe("メモ");
});

test("opens the app whose name is clicked in a row far down a list scrolled by hand", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  scrollByHand(800);

  fireEvent.click(screen.getByText("App 21"));

  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: many[20].id }]);
});

test("opens nothing when the list is clicked outside its rows", async () => {
  render(<App />);
  await type("n");

  fireEvent.click(screen.getByRole("listbox"));
  fireEvent.click(list());

  expect(callsOf("run_item")).toEqual([]);
});

// Whether the row under the pointer is lit: the launcher says so for its rows
// to style themselves by.
function pointerLit(): boolean {
  const launcher = searchInput().parentElement;
  if (!launcher) throw new Error("the input is not in the launcher");
  return launcher.hasAttribute("data-pointer");
}

test("leaves the selection where it is when the pointer moves over a row", async () => {
  render(<App />);
  await type("n");
  const nova = screen.getAllByRole("option")[2];

  fireEvent.mouseOver(nova);
  fireEvent.mouseMove(nova, { movementX: 5 });

  expect(pointerLit()).toBe(true);
  expect(selected()).toBe("メモ");
  press({ key: "n", ctrlKey: true });
  expect(selected()).toBe("Numbers");
  press({ key: "Enter" });
  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: numbers.id }]);
});

test("lights the row under the pointer once the pointer moves, and not when the list moves under it", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  const row = screen.getAllByRole("option")[2];
  expect(pointerLit()).toBe(false);

  // WebKit says the pointer moved when the list scrolls or grows under it, at
  // another place in the page, but by nothing.
  fireEvent.mouseMove(row, { clientX: 300, clientY: 140 });
  fireEvent.mouseMove(row, { clientX: 300, clientY: 180 });
  expect(pointerLit()).toBe(false);

  fireEvent.mouseMove(row, { clientX: 300, clientY: 183, movementY: 3 });
  expect(pointerLit()).toBe(true);
});

test("lights the row under the pointer once the list is scrolled with the wheel", async () => {
  answer = () => many;
  render(<App />);
  await type("app");

  fireEvent.wheel(list(), { deltaY: 40 });

  expect(pointerLit()).toBe(true);
});

test.each([
  ["a letter", { key: "a" }],
  ["ctrl+n", { key: "n", ctrlKey: true }],
  ["a key an input method takes", { key: "a", keyCode: 229 }],
  ["Enter while composing", { key: "Enter", isComposing: true }],
  ["the Enter that ends a composition", { key: "Enter", keyCode: 229 }],
])("stops lighting the row under the pointer when %s is pressed", async (_, init) => {
  render(<App />);
  await type("n");
  fireEvent.mouseMove(screen.getAllByRole("option")[1], { movementX: 4 });
  expect(pointerLit()).toBe(true);

  press(init);

  expect(pointerLit()).toBe(false);
});

test("stops lighting the row under the pointer when the launcher is hidden", async () => {
  render(<App />);
  await type("n");
  fireEvent.mouseMove(screen.getAllByRole("option")[1], { movementX: 4 });
  expect(pointerLit()).toBe(true);

  await act(async () => {
    await emit("launcher-hidden");
  });

  expect(pointerLit()).toBe(false);
});

test("starts a new list at the top even when a key comes before the list is drawn", async () => {
  let answerMore: (hits: Hit[]) => void = () => {};
  answer = (query) => (query === "app" ? many : new Promise((resolve) => (answerMore = resolve)));
  render(<App />);
  await type("app");
  down(20);
  expect(list().scrollTop).toBe(520);
  await type("app ");

  // The answer arrives, and the key is pressed before the page draws it.
  await act(async () => {
    answerMore(many);
    await new Promise((resolve) => setTimeout(resolve, 0));
    press({ key: "n", ctrlKey: true });
  });

  expect(selected()).toBe("App 02");
  expect(list().scrollTop).toBe(0);
});

test("leaves room for the apps it does not draw, above and below", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  const rows = screen.getByRole("listbox");

  // 17 apps drawn: the padding above the list, and 13 rows and the padding below.
  expect([rows.style.paddingTop, rows.style.paddingBottom]).toEqual(["6px", "528px"]);

  scrollByHand(880);

  // 17 apps drawn from the 14th: 13 rows and the padding above, the padding below.
  expect([rows.style.paddingTop, rows.style.paddingBottom]).toEqual(["526px", "8px"]);
});

test("starts the list at the top when the apps change before more typed text is answered", async () => {
  answer = () => many;
  render(<App />);
  await type("app");
  down(12);
  let asked = 0;
  // The answer to the typing never arrives: the search after the change
  // replaces it.
  answer = () => (++asked === 1 ? new Promise(() => {}) : many);
  await type("app ");

  await act(async () => {
    await emit("items-changed");
  });

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

import { emit } from "@tauri-apps/api/event";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { StrictMode } from "react";
import { beforeEach, expect, test, vi } from "vitest";

import Launcher from "./Launcher";
import {
  alone,
  asked,
  calendar,
  callsOf,
  down,
  everyApp,
  everyName,
  hide,
  Hit,
  itemsChanged,
  list,
  listed,
  loadIcons,
  many,
  notes,
  nova,
  numbers,
  press,
  rust,
  searchInput,
  selected,
  show,
  standInForRust,
  start,
  told,
  type,
} from "./testing";

beforeEach(standInForRust);

// What the page searched for, in order.
function queries(): unknown[] {
  return callsOf("search_items").map((call) => call.args.query);
}

test("lists the apps that match what is typed, with the first one selected", async () => {
  await start();

  await type("n");

  expect(queries()).toEqual(["", "n"]);
  expect(listed()).toEqual(["メモ", "Numbers", "Nova"]);
  expect(selected()).toBe("メモ");
});

test("lists every app, with the first one selected, before anything is typed", async () => {
  await start();

  expect(queries()).toEqual([""]);
  expect(listed()).toEqual(everyName);
  expect(selected()).toBe("Numbers");
});

test("lists every app again when the input is emptied", async () => {
  await start();
  await type("n");

  await type("");

  expect(listed()).toEqual(everyName);
  expect(queries()).toEqual(["", "n", ""]);
});

test("lists every app when only spaces are left", async () => {
  await start();
  await type("n");

  await type(" \u3000");

  expect(listed()).toEqual(everyName);
  expect(queries()).toEqual(["", "n", " \u3000"]);
});

test("opens the first app listed on Enter before anything is typed", async () => {
  await start();

  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: numbers.id } }]);
});

test("moves the selection one app with ctrl+n and ctrl+p, and stops at the ends", async () => {
  await start();
  await type("n");

  const up = press({ key: "p", ctrlKey: true });
  expect(selected()).toBe("メモ");
  const down = press({ key: "n", ctrlKey: true });
  expect(selected()).toBe("Numbers");
  press({ key: "n", ctrlKey: true });
  press({ key: "n", ctrlKey: true });
  expect(selected()).toBe("Nova");
  press({ key: "p", ctrlKey: true });
  expect(selected()).toBe("Numbers");

  // The browser would otherwise move the cursor in the input.
  expect([up, down]).toEqual([false, false]);
});

test("moves the selection one app with the down and up arrows, and stops at the ends", async () => {
  await start();
  await type("n");

  const up = press({ key: "ArrowUp" });
  expect(selected()).toBe("メモ");
  const down = press({ key: "ArrowDown" });
  expect(selected()).toBe("Numbers");
  press({ key: "ArrowDown" });
  press({ key: "ArrowDown" });
  expect(selected()).toBe("Nova");
  press({ key: "ArrowUp" });
  expect(selected()).toBe("Numbers");

  // The browser would otherwise move the cursor in the input.
  expect([up, down]).toEqual([false, false]);
});

test("moves the selection with ctrl+n and ctrl+p while Caps Lock is on", async () => {
  await start();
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
  { name: "shift+down", init: { key: "ArrowDown", shiftKey: true } },
  { name: "alt+down", init: { key: "ArrowDown", altKey: true } },
  { name: "cmd+down", init: { key: "ArrowDown", metaKey: true } },
  { name: "ctrl+down", init: { key: "ArrowDown", ctrlKey: true } },
  { name: "shift+up", init: { key: "ArrowUp", shiftKey: true } },
  { name: "alt+up", init: { key: "ArrowUp", altKey: true } },
  { name: "cmd+up", init: { key: "ArrowUp", metaKey: true } },
  { name: "ctrl+up", init: { key: "ArrowUp", ctrlKey: true } },
  { name: "Page Down", init: { key: "PageDown" } },
  { name: "Page Up", init: { key: "PageUp" } },
  { name: "End", init: { key: "End" } },
  { name: "Home", init: { key: "Home" } },
])("keeps the selection on $name, and leaves the key to the input", async ({ init }) => {
  await start();
  await type("n");
  // From the middle of the list, so that a move either way shows.
  press({ key: "n", ctrlKey: true });

  expect(press(init)).toBe(true);

  expect(selected()).toBe("Numbers");
});

test("selects the first app again after more is typed", async () => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });

  await type("no");

  expect(selected()).toBe("メモ");
});

test("ignores an answer that comes after the answer to a later query", async () => {
  let answerFirst: (hits: Hit[]) => void = () => {};
  rust.answer = (query) =>
    query === "n" ? new Promise((resolve) => (answerFirst = resolve)) : [nova];
  await start();
  await type("n");
  await type("nov");

  await act(async () => answerFirst([notes, numbers]));

  expect(listed()).toEqual(["Nova"]);
});

test("ignores an answer that comes after the input is emptied", async () => {
  let answerFirst: (hits: Hit[]) => void = () => {};
  rust.answer = (query) =>
    query === "n" ? new Promise((resolve) => (answerFirst = resolve)) : everyApp;
  await start();
  await type("n");
  await type("");

  await act(async () => answerFirst([notes, numbers]));

  expect(listed()).toEqual(everyName);
});

test("searches again when the apps change, keeping the selected app", async () => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });
  rust.answer = () => [nova, notes, numbers];

  await itemsChanged();

  expect(queries()).toEqual(["", "n", "n"]);
  expect(listed()).toEqual(["Nova", "メモ", "Numbers"]);
  expect(selected()).toBe("Numbers");
});

test("searches once for each change of the apps after it was taken off the page and put back", async () => {
  // Strict mode does that to every component while Hako is developed.
  render(
    <StrictMode>
      <Launcher />
    </StrictMode>,
  );
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  expect(queries()).toEqual([""]);

  await itemsChanged();

  expect(queries()).toEqual(["", ""]);
  // It still says it is ready.
  await loadIcons();
  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("selects the first app when the apps change before more typed text is answered", async () => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });
  let asked = 0;
  // The answer to the typing never arrives: the search after the change
  // replaces it.
  rust.answer = () => (++asked === 1 ? new Promise(() => {}) : [notes, numbers]);
  await type("nu");

  await itemsChanged();

  expect(listed()).toEqual(["メモ", "Numbers"]);
  expect(selected()).toBe("メモ");
});

test("selects the first app when the selected app is gone after the apps change", async () => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });
  rust.answer = () => [nova, notes];

  await itemsChanged();

  expect(selected()).toBe("Nova");
});

test("lists every app again when the apps change while the input is empty, keeping the selected app", async () => {
  await start();
  press({ key: "n", ctrlKey: true });
  rust.answer = () => [nova, calendar, numbers];

  await itemsChanged();

  expect(queries()).toEqual(["", ""]);
  expect(listed()).toEqual(["Nova", "カレンダー", "Numbers"]);
  expect(selected()).toBe("カレンダー");
});

test("opens the selected app on Enter", async () => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });

  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: numbers.id } }]);
});

test("opens the selected app once while Enter is held down", async () => {
  await start();
  await type("n");

  press({ key: "Enter" });
  press({ key: "Enter", repeat: true });

  expect(callsOf("run_item")).toHaveLength(1);
});

test("keeps the selected item by its id when two items share a name", async () => {
  const first: Hit = {
    id: "app:/Applications/Dup.app",
    name: "Dup",
    icon: "icon://localhost/a",
    ...alone,
  };
  const second: Hit = {
    id: "app:/Users/koki/Applications/Dup.app",
    name: "Dup",
    icon: "icon://localhost/b",
    ...alone,
  };
  rust.answer = () => [first, second];
  await start();
  await type("d");
  press({ key: "n", ctrlKey: true });
  // The second is selected. Kept by name or by place, the first would be
  // selected once the order changes.
  rust.answer = () => [second, first];

  await itemsChanged();
  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: second.id } }]);
});

test("shows no list, and opens nothing on Enter, when no app matches", async () => {
  rust.answer = (query) => (query === "zzz" ? [] : everyApp);
  await start();
  await show();
  await type("zzz");

  // Even with no row in it, the list would draw the line above it.
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(document.querySelector(".hits")).toBeNull();

  press({ key: "Enter" });
  press({ key: "ArrowDown" });
  press({ key: "ArrowUp" });
  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([]);
  expect(told()).toBe("見つかりません");
});

test("hides the launcher on Escape", () => {
  render(<Launcher />);

  fireEvent.keyDown(searchInput(), { key: "Escape" });

  expect(asked()).toEqual(["hide_launcher"]);
});

test("hides the launcher on Escape while apps are listed", async () => {
  await start();
  await type("n");

  press({ key: "Escape" });

  expect(callsOf("hide_launcher")).toHaveLength(1);
  expect(callsOf("run_item")).toEqual([]);
});

test("keeps the keys it does something with from the input", async () => {
  await start();

  for (const key of [
    { key: "Escape" },
    { key: "Enter" },
    { key: "Enter", repeat: true },
    { key: "k", metaKey: true },
  ]) {
    expect(press(key)).toBe(false);
  }
});

test.each([
  { name: "while composing", init: { key: "Escape", isComposing: true } },
  // WebKit reports the key that ends a composition with keyCode 229 after
  // isComposing has already gone back to false.
  { name: "on the key that ends a composition", init: { key: "Escape", keyCode: 229 } },
  // It was pressed in a screen that went back to this one, and is still down.
  { name: "held down", init: { key: "Escape", repeat: true } },
])("keeps the launcher on Escape $name", ({ init }) => {
  render(<Launcher />);

  fireEvent.keyDown(searchInput(), init);

  expect(asked()).toEqual([]);
});

test("keeps the launcher on other keys", () => {
  render(<Launcher />);

  fireEvent.keyDown(searchInput(), { key: "a" });

  expect(asked()).toEqual([]);
});

test("focuses the input each time the launcher is shown", async () => {
  await start();
  await hide();
  const input = searchInput();
  input.blur();

  await show();

  expect(document.activeElement).toBe(input);
});

test("empties text that reached the input after the launcher was hidden, when it is shown", async () => {
  await start();
  await hide();
  await type("n");

  await show();

  expect(searchInput().value).toBe("");
  expect(listed()).toEqual(everyName);
});

test("keeps the list made while the launcher was hidden, and a selection moved since it was shown", async () => {
  await start();
  await hide();
  await show();

  press({ key: "n", ctrlKey: true });
  await act(async () => {});

  expect(queries()).toEqual(["", ""]);
  expect(selected()).toBe("カレンダー");
});

test("lists every app at once when the launcher is hidden, before the new list comes", async () => {
  await start();
  await type("n");
  // The list asked for when the launcher is hidden never comes.
  rust.answer = () => new Promise(() => {});

  await hide();

  expect(searchInput().value).toBe("");
  expect(listed()).toEqual(everyName);
  expect(selected()).toBe("Numbers");
});

test("lists every app again when the launcher is hidden, with the first selected", async () => {
  await start();
  press({ key: "n", ctrlKey: true });
  rust.answer = () => [nova, numbers];

  await hide();

  expect(queries()).toEqual(["", ""]);
  expect(listed()).toEqual(["Nova", "Numbers"]);
  expect(selected()).toBe("Nova");
});

test("ignores an answer that comes after the launcher is hidden", async () => {
  let answerFirst: (hits: Hit[]) => void = () => {};
  rust.answer = (query) =>
    query === "n" ? new Promise((resolve) => (answerFirst = resolve)) : everyApp;
  await start();
  await type("n");
  await hide();

  await act(async () => answerFirst([notes, numbers]));

  expect(listed()).toEqual(everyName);
});

test("selects the first app when the apps change their order under a selection nobody moved", async () => {
  await start();
  // An app opened from the launcher is recorded as used after it is shown again.
  rust.answer = () => [nova, numbers, calendar, notes];

  await itemsChanged();

  expect(listed()).toEqual(["Nova", "Numbers", "カレンダー", "メモ"]);
  expect(selected()).toBe("Nova");
});

test("keeps a selection moved right after the launcher is shown, when the list asked for on hiding comes late", async () => {
  await start();
  let answerHidden: (hits: Hit[]) => void = () => {};
  rust.answer = () => new Promise((resolve) => (answerHidden = resolve));
  await hide();
  await show();
  press({ key: "n", ctrlKey: true });

  await act(async () => answerHidden([nova, calendar, numbers]));

  expect(listed()).toEqual(["Nova", "カレンダー", "Numbers"]);
  expect(selected()).toBe("カレンダー");
});

test("selects the first app when the apps change while the launcher is hidden", async () => {
  await start();
  await hide();
  // An app opened from the launcher is now used the most.
  rust.answer = () => [nova, numbers, calendar, notes];

  await itemsChanged();

  expect(listed()).toEqual(["Nova", "Numbers", "カレンダー", "メモ"]);
  expect(selected()).toBe("Nova");
});

test("starts the list at the top, with the first app selected, when the launcher comes back", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  down(12);
  expect(list().scrollTop).toBe(240);
  await hide();
  await show();

  await type("app");

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

async function draw() {
  await act(async () => {
    await emit("launcher-draw");
  });
}

test("says it has drawn two frames after Rust asks it to draw", async () => {
  await start();
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
    frames.push(callback);
    return frames.length;
  });

  await draw();
  expect(callsOf("launcher_drawn")).toEqual([]);
  await act(async () => frames.shift()?.(0));
  expect(callsOf("launcher_drawn")).toEqual([]);
  await act(async () => frames.shift()?.(16));

  expect(callsOf("launcher_drawn")).toHaveLength(1);
});

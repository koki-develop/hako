import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import App from "./App";

let commands: string[];

// Each test gets a fresh mock. The previous one is left in place rather than
// cleared, because the component stops listening through it after unmount.
beforeEach(() => {
  commands = [];
  mockIPC(
    (command) => {
      commands.push(command);
    },
    { shouldMockEvents: true },
  );
});

function searchInput(): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("textbox");
}

test("shows the search input", () => {
  render(<App />);

  expect(searchInput().placeholder).toBe("検索");
});

test("hides the launcher on Escape", () => {
  render(<App />);

  fireEvent.keyDown(searchInput(), { key: "Escape" });

  expect(commands).toEqual(["hide_launcher"]);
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

test("clears and focuses the input each time the launcher is shown", async () => {
  render(<App />);
  const input = searchInput();
  fireEvent.change(input, { target: { value: "safari" } });
  input.blur();

  await act(async () => {
    await emit("launcher-shown");
  });

  expect(input.value).toBe("");
  expect(document.activeElement).toBe(input);
});

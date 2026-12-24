import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";

import { ignoreRightClicks } from "./rightClick";

let field: HTMLInputElement;
let button: HTMLButtonElement;
// How often the button was clicked, as far as the page knows.
let clicks: number;
let stop: () => void;

beforeEach(() => {
  document.body.innerHTML = `<input type="text"><textarea></textarea><button type="button"><b>開く</b></button>`;
  field = document.querySelector("input") as HTMLInputElement;
  button = document.querySelector("button") as HTMLButtonElement;
  clicks = 0;
  button.addEventListener("click", () => clicks++);
  stop = ignoreRightClicks();
});

afterEach(() => {
  stop();
  document.body.innerHTML = "";
});

test("opens a menu in a text field alone", () => {
  expect(fireEvent.contextMenu(field)).toBe(true);
  expect(fireEvent.contextMenu(document.querySelector("textarea")!)).toBe(true);
  expect(fireEvent.contextMenu(button)).toBe(false);
  expect(fireEvent.contextMenu(document.body)).toBe(false);
});

test("keeps the click a ctrl+click ends in from the page", () => {
  const name = document.querySelector("b") as HTMLElement;
  fireEvent.mouseDown(name, { ctrlKey: true });

  expect(fireEvent.click(name, { ctrlKey: true, detail: 1 })).toBe(false);
  expect(clicks).toBe(0);
});

test("keeps the click from the page when ctrl is let go before the button", () => {
  fireEvent.mouseDown(button, { ctrlKey: true });
  fireEvent.click(button, { detail: 1 });

  expect(clicks).toBe(0);
});

test("leaves the page a plain click, after a ctrl+click too", () => {
  fireEvent.mouseDown(button, { ctrlKey: true });
  fireEvent.mouseDown(button);
  expect(fireEvent.click(button, { detail: 1 })).toBe(true);

  expect(clicks).toBe(1);
});

test("leaves the page a click that a key makes, whatever was pressed before", () => {
  fireEvent.mouseDown(button, { ctrlKey: true });
  fireEvent.click(button, { detail: 0 });

  expect(clicks).toBe(1);
});

test("leaves everything to the page once stopped", () => {
  stop();
  fireEvent.mouseDown(button, { ctrlKey: true });
  fireEvent.click(button, { detail: 1 });

  expect(fireEvent.contextMenu(button)).toBe(true);
  expect(clicks).toBe(1);
});

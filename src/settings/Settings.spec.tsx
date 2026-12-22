import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import Settings from "./Settings";

type Values = { launchAtLogin: boolean };
type Call = { command: string; args: Record<string, unknown> };

let calls: Call[];
// What Rust has, and how it answers. A test can hand back a promise to decide
// when the answer arrives.
let kept: Values;
let version: () => string | Promise<string>;
let read: () => Values | Promise<Values>;
let change: (change: Partial<Values>) => Values | Promise<Values>;

beforeEach(() => {
  calls = [];
  kept = { launchAtLogin: false };
  version = () => "0.3.0";
  read = () => kept;
  change = (wanted) => {
    kept = { ...kept, ...wanted };
    return kept;
  };
  mockIPC(async (command, args) => {
    calls.push({ command, args: args as Record<string, unknown> });
    if (command === "plugin:app|version") return version();
    if (command === "read_settings") return read();
    if (command === "change_settings") return change((args as { change: Partial<Values> }).change);
  });
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function start() {
  render(<Settings />);
  await settle();
}

function launchAtLogin(): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("switch", { name: "ログイン時に起動" });
}

function isOn(): boolean {
  return launchAtLogin().getAttribute("aria-checked") === "true";
}

function callsOf(command: string): Call[] {
  return calls.filter((call) => call.command === command);
}

// A promise and what settles it.
function later<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

test.each([true, false])("shows whether Hako starts at login: %s", async (launchAtLoginNow) => {
  kept = { launchAtLogin: launchAtLoginNow };
  await start();
  expect(isOn()).toBe(launchAtLoginNow);
  expect(launchAtLogin().disabled).toBe(false);
});

test("shows the version of Hako", async () => {
  await start();
  expect(screen.getByText("Hako 0.3.0")).toBeTruthy();
});

test("asks to be shown with the name of Hako alone when the version cannot be read", async () => {
  version = () => Promise.reject(new Error("no"));
  await start();
  expect(screen.getByText("Hako")).toBeTruthy();
  expect(callsOf("settings_ready")).toHaveLength(1);
});

test("says which category is shown, in the list and over its settings", async () => {
  await start();
  expect(screen.getByRole("button", { current: "page" }).textContent).toBe("一般");
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("一般");
});

test("asks to be shown once, when it has the settings and the version", async () => {
  const values = later<Values>();
  read = () => values.promise;
  await start();
  expect(callsOf("settings_ready")).toHaveLength(0);

  values.resolve({ launchAtLogin: true });
  await settle();
  expect(callsOf("settings_ready")).toHaveLength(1);

  fireEvent.click(launchAtLogin());
  await settle();
  expect(callsOf("settings_ready")).toHaveLength(1);
});

test("asks to be shown with a switch that cannot be pressed when the settings cannot be read", async () => {
  read = () => Promise.reject(new Error("no"));
  await start();
  expect(launchAtLogin().disabled).toBe(true);
  expect(callsOf("settings_ready")).toHaveLength(1);
});

test("a press turns the setting on at once, and another turns it off", async () => {
  await start();
  const answer = later<Values>();
  change = () => answer.promise;
  fireEvent.click(launchAtLogin());
  expect(isOn()).toBe(true);
  answer.resolve({ launchAtLogin: true });
  await settle();
  expect(isOn()).toBe(true);

  change = () => ({ launchAtLogin: false });
  fireEvent.click(launchAtLogin());
  await settle();
  expect(isOn()).toBe(false);
  expect(callsOf("change_settings").map((call) => call.args)).toEqual([
    { change: { launchAtLogin: true } },
    { change: { launchAtLogin: false } },
  ]);
});

test("shows what Rust says came of a change", async () => {
  await start();
  change = () => ({ launchAtLogin: false });
  fireEvent.click(launchAtLogin());
  await settle();
  expect(isOn()).toBe(false);
});

test("pressed many times, it keeps the last choice whatever order the answers come in", async () => {
  await start();
  const answers = [later<Values>(), later<Values>(), later<Values>()];
  let next = 0;
  change = () => answers[next++].promise;
  for (const _ of answers) fireEvent.click(launchAtLogin());
  expect(isOn()).toBe(true);

  answers[2].resolve({ launchAtLogin: true });
  await settle();
  answers[1].resolve({ launchAtLogin: false });
  await settle();
  answers[0].reject(new Error("no"));
  await settle();
  expect(isOn()).toBe(true);
});

test("goes back to what the setting is when the change fails", async () => {
  await start();
  change = () => Promise.reject(new Error("no"));
  fireEvent.click(launchAtLogin());
  expect(isOn()).toBe(true);
  await settle();
  expect(isOn()).toBe(false);
  expect(launchAtLogin().disabled).toBe(false);
});

test("the keyboard reaches everything there is to press, in the order it is read", async () => {
  await start();
  const pressed = [...document.querySelectorAll<HTMLElement>("button, a, input, [role]")];
  expect(pressed.map((button) => button.textContent || button.getAttribute("role"))).toEqual([
    "一般",
    "GitHub",
    "switch",
  ]);
  for (const button of pressed) {
    expect(button.tagName).toBe("BUTTON");
    expect(button.tabIndex).toBe(0);
  }
});

test("GitHub is opened by Rust, and the page goes nowhere", async () => {
  await start();
  const before = location.href;
  fireEvent.click(screen.getByRole("button", { name: "GitHub" }));
  await settle();
  expect(callsOf("open_repository")).toHaveLength(1);
  expect(location.href).toBe(before);
  expect(document.querySelector("a")).toBeNull();
});

test("tells the window in front from one behind another", async () => {
  // As while the window is out of sight.
  vi.spyOn(document, "hasFocus").mockReturnValue(false);
  await start();
  const page = document.querySelector<HTMLElement>("[data-in-front]");
  expect(page?.dataset.inFront).toBe("true");
  fireEvent.blur(window);
  expect(page?.dataset.inFront).toBe("false");
  fireEvent.focus(window);
  expect(page?.dataset.inFront).toBe("true");
});

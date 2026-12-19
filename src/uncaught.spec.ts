import { mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, test } from "vitest";

import { recordUncaught } from "./uncaught";

// The messages the page asked Rust to record, in order.
let recorded: string[];
// Whether Rust fails to take a message.
let failing: boolean;
let stop: () => void;

beforeEach(() => {
  recorded = [];
  failing = false;
  mockIPC((command, args) => {
    if (command !== "record_page_error") return;
    recorded.push((args as { message: string }).message);
    if (failing) throw new Error("Rust could not take it");
  });
  stop = recordUncaught();
});

afterEach(() => {
  stop();
});

// Lets the asks to Rust go out and their answers come back.
async function settle() {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

// A rejection already handled, so that only the event says it was not.
function rejection(reason: unknown): PromiseRejectionEvent {
  const promise = Promise.reject(reason);
  promise.catch(() => {});
  return new PromiseRejectionEvent("unhandledrejection", { promise, reason });
}

test("records an error nothing on the page caught", async () => {
  window.dispatchEvent(new ErrorEvent("error", { error: new TypeError("x is undefined") }));
  await settle();

  expect(recorded).toEqual(["uncaught error: TypeError: x is undefined"]);
});

test("records the message of an error event that carries no error", async () => {
  window.dispatchEvent(new ErrorEvent("error", { message: "Script error." }));
  await settle();

  expect(recorded).toEqual(["uncaught error: Script error."]);
});

test("records a rejection nothing on the page handled, whatever it was rejected with", async () => {
  window.dispatchEvent(rejection(new Error("macOS could not open /Applications/Foo.app")));
  window.dispatchEvent(rejection("macOS could not open /Applications/Bar.app"));
  window.dispatchEvent(rejection(42));
  await settle();

  expect(recorded).toEqual([
    "unhandled rejection: Error: macOS could not open /Applications/Foo.app",
    "unhandled rejection: macOS could not open /Applications/Bar.app",
    "unhandled rejection: 42",
  ]);
});

test("lets nothing out when Rust fails to take a message", async () => {
  failing = true;
  window.dispatchEvent(rejection("macOS could not open /Applications/Foo.app"));
  await settle();
  await settle();

  // A failure let out would be one more unhandled rejection, recorded again.
  expect(recorded).toEqual(["unhandled rejection: macOS could not open /Applications/Foo.app"]);
});

test("records nothing once stopped", async () => {
  stop();
  // An error event no one listens for would fail the test run as uncaught.
  window.dispatchEvent(rejection("after the stop"));
  await settle();

  expect(recorded).toEqual([]);
});

import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render } from "@testing-library/react";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";

import Launcher from "./Launcher";
import {
  callsOf,
  everyApp,
  hide,
  itemOf,
  itemsChanged,
  loadIcons,
  rust,
  show,
  standInForRust,
  start,
  type,
} from "./testing";

beforeEach(standInForRust);

test("says it is ready once the window is sized to the full list and its icons have loaded", async () => {
  await start();
  expect(callsOf("launcher_ready")).toEqual([]);

  await loadIcons();

  expect(callsOf("launcher_ready").map(({ args }) => args)).toEqual([{ gaveUpAfter: null }]);
  // After the window was sized to the list.
  const commands = rust.calls.map(({ command }) => command);
  expect(commands.indexOf("launcher_ready")).toBeGreaterThan(commands.indexOf("resize_launcher"));
});

test("does not say it is ready while a kind of item is not listed yet", async () => {
  rust.complete = false;
  await start();
  await loadIcons();
  expect(callsOf("launcher_ready")).toEqual([]);

  // The same apps, now that every kind is listed: the window keeps its height.
  rust.complete = true;
  await itemsChanged();
  await loadIcons();

  expect(callsOf("resize_launcher")).toHaveLength(1);
  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("does not say it is ready with the list of what is typed already", async () => {
  rust.complete = false;
  await start();
  rust.complete = true;
  await type("n");
  await loadIcons();
  expect(callsOf("launcher_ready")).toEqual([]);

  await type("");
  await loadIcons();
  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("says it is ready with nothing to list", async () => {
  rust.answer = () => [];
  await start();

  expect(callsOf("resize_launcher")).toEqual([]);
  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("says it is ready once", async () => {
  await start();
  await loadIcons();
  await itemsChanged();
  await loadIcons();
  await hide();
  await show();
  await loadIcons();

  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("says it is ready without the icons that have not loaded after three seconds", async () => {
  vi.useFakeTimers();
  onTestFinished(() => {
    vi.useRealTimers();
  });
  render(<Launcher />);
  // The page has its list, and waits for the icons from here on.
  await act(() => vi.advanceTimersByTimeAsync(0));
  await act(() => vi.advanceTimersByTimeAsync(2999));
  expect(callsOf("launcher_ready")).toEqual([]);

  await act(() => vi.advanceTimersByTimeAsync(1));

  expect(callsOf("launcher_ready").map(({ args }) => args)).toEqual([{ gaveUpAfter: 3000 }]);
});

test("does not wait for an icon that cannot be loaded before it says it is ready", async () => {
  await start();
  const [failing, ...loading] = document.querySelectorAll("img");
  await act(async () => {
    for (const icon of loading) fireEvent.load(icon);
  });
  expect(callsOf("launcher_ready")).toEqual([]);

  await act(async () => {
    fireEvent.error(failing);
  });

  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("does not wait for icons that had loaded before it looks at them", async () => {
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(true);

  await start();

  expect(callsOf("launcher_ready")).toHaveLength(1);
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

test("says it is ready only once the window has been sized", async () => {
  let sized = () => {};
  const resizing = new Promise<void>((resolve) => {
    sized = resolve;
  });
  mockIPC(
    (command, args) => {
      rust.calls.push({ command, args: args as Record<string, unknown> });
      if (command === "search_items") {
        return { hits: everyApp.map(itemOf), complete: true, calculation: { state: "other" } };
      }
      if (command === "resize_launcher") return resizing;
    },
    { shouldMockEvents: true },
  );
  await start();
  await loadIcons();
  expect(callsOf("launcher_ready")).toEqual([]);

  await act(async () => sized());

  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("says it is ready even when the list changes while its icons load", async () => {
  await start();
  await itemsChanged();
  await loadIcons();

  expect(callsOf("launcher_ready")).toHaveLength(1);
});

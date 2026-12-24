import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { Heard, Tile } from "./backend";
import { Switcher } from "./Switcher";

let calls: { command: string; args: unknown }[];

beforeEach(() => {
  calls = [];
  mockIPC(
    (command, args) => {
      calls.push({ command, args });
    },
    { shouldMockEvents: true },
  );
  // jsdom loads no image.
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(true);
});

afterEach(() => {
  vi.useRealTimers();
});

function tile(id: number, more: Partial<Tile> = {}): Tile {
  return {
    id,
    title: `窓 ${id}`,
    app: "メモ",
    icon: `icon:${id}`,
    picture: `window:${id}`,
    left: id * 100,
    top: 0,
    width: 96,
    pictureWidth: 76,
    pictureHeight: 50,
    ...more,
  };
}

async function open() {
  render(<Switcher />);
  await waitFor(() => expect(called("switcher_ready")).toHaveLength(1));
}

function tell(heard: Heard) {
  return act(() => emit("switcher", heard));
}

function draw(round: number, tiles: Tile[]) {
  return tell({ kind: "draw", round, roomHeight: 60, tiles, chosen: tiles[1].id, scrolled: 0 });
}

// Lets that many milliseconds pass.
function pass(ms: number) {
  return act(() => vi.advanceTimersByTimeAsync(ms));
}

function called(command: string) {
  return calls.filter((call) => call.command === command);
}

function chosen() {
  return screen.getByRole("option", { selected: true });
}

test("draws the windows with the chosen one, and says so once", async () => {
  await open();
  await draw(1, [tile(1), tile(2), tile(3)]);

  expect(screen.getAllByRole("option").map((option) => option.textContent)).toEqual([
    "窓 1",
    "窓 2",
    "窓 3",
  ]);
  expect(chosen().textContent).toBe("窓 2");
  await waitFor(() => expect(called("switcher_drawn")).toHaveLength(1));
  expect(called("switcher_drawn")[0].args).toEqual({ round: 1 });
});

test("moves the choice, and scrolls to it", async () => {
  await open();
  await draw(1, [tile(1), tile(2), tile(3)]);
  await tell({ kind: "choose", round: 1, chosen: 3, scrolled: 140 });

  expect(chosen().textContent).toBe("窓 3");
  expect(screen.getByRole("listbox").getAttribute("aria-activedescendant")).toBe(chosen().id);
  expect(chosen().parentElement?.style.transform).toBe("translateY(-140px)");
});

test("lays each window out where and as large as it was told", async () => {
  await open();
  const wide = { left: 120, top: 162, width: 188, pictureWidth: 168, pictureHeight: 40 };
  await draw(1, [tile(1), tile(2, wide)]);

  const { style } = chosen();
  expect([style.left, style.top, style.width]).toEqual(["120px", "162px", "188px"]);
  expect(chosen().querySelector<HTMLElement>(".room")?.style.height).toBe("60px");
  const picture = chosen().querySelector<HTMLImageElement>(".picture");
  expect([picture?.width, picture?.height]).toEqual([168, 40]);

  await draw(2, [tile(1), tile(2, { ...wide, picture: null })]);
  const none = chosen().querySelector<HTMLElement>(".picture")?.style;
  expect([none?.width, none?.height]).toEqual(["168px", "40px"]);
});

test("says the app of each window, once where that is all its name", async () => {
  await open();
  await draw(1, [tile(1), tile(2, { title: "メモ" })]);

  expect(screen.getAllByRole("option").map((option) => option.ariaLabel)).toEqual([
    "窓 1、メモ",
    "メモ",
  ]);
});

test("says it has drawn a list once, also when the choice moves or a window closes", async () => {
  await open();
  vi.useFakeTimers();
  await draw(1, [tile(1), tile(2), tile(3)]);
  await pass(50);
  expect(called("switcher_drawn")).toHaveLength(1);
  await tell({ kind: "choose", round: 1, chosen: 3, scrolled: 0 });
  await draw(1, [tile(1), tile(2)]);
  await pass(200);

  expect(called("switcher_drawn")).toHaveLength(1);
});

test("waits for the pictures it was given before it says it has drawn", async () => {
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(false);
  await open();
  vi.useFakeTimers();
  await draw(1, [tile(1), tile(2)]);
  for (const icon of document.querySelectorAll(".name img")) fireEvent.load(icon);
  await pass(40);
  expect(called("switcher_drawn")).toHaveLength(0);
  for (const picture of document.querySelectorAll(".picture")) fireEvent.load(picture);
  await pass(40);

  expect(called("switcher_drawn")).toHaveLength(1);
});

test("waits no longer than a moment for a picture that does not come", async () => {
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(false);
  await open();
  vi.useFakeTimers();
  await draw(1, [tile(1), tile(2)]);
  await pass(99);
  expect(called("switcher_drawn")).toHaveLength(0);
  await pass(50);

  expect(called("switcher_drawn")).toHaveLength(1);
});

test("does not say it has drawn a list that was over before", async () => {
  await open();
  vi.useFakeTimers();
  await draw(1, [tile(1), tile(2)]);
  await tell({ kind: "over" });
  await pass(200);

  expect(called("switcher_drawn")).toHaveLength(0);
});

test("has the focus in each list, also after a click took it away", async () => {
  await open();
  await draw(1, [tile(1), tile(2)]);
  const list = screen.getByRole("listbox");
  expect(document.activeElement).toBe(list);
  list.blur();
  await draw(2, [tile(1), tile(2)]);

  expect(document.activeElement).toBe(list);
});

test("a choice in a list that is over changes nothing in the next", async () => {
  await open();
  await draw(2, [tile(1), tile(2), tile(3)]);
  await tell({ kind: "choose", round: 1, chosen: 3, scrolled: 0 });

  expect(chosen().textContent).toBe("窓 2");
});

test("shows the icon of the app until there is a picture", async () => {
  await open();
  await draw(1, [tile(1, { picture: null }), tile(2)]);
  const first = screen.getAllByRole("option")[0];
  const sources = () => Array.from(first.querySelectorAll("img"), (image) => image.src);
  expect(sources()).toEqual(["icon:1", "icon:1"]);

  await tell({ kind: "picture", id: 1, picture: "window:1?2" });
  expect(sources()).toEqual(["window:1?2", "icon:1"]);
});

test("a click switches to the window", async () => {
  await open();
  await draw(1, [tile(1), tile(2)]);
  fireEvent.click(screen.getAllByRole("option")[0]);

  expect(called("switch_to")[0].args).toEqual({ id: 1 });
});

test("keeps nothing of the windows once it is over", async () => {
  await open();
  await draw(1, [tile(1), tile(2)]);
  await tell({ kind: "over" });
  await tell({ kind: "picture", id: 1, picture: "window:1?2" });

  expect(screen.getByRole("listbox").childElementCount).toBe(0);
});

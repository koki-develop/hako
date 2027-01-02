import { act } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import config from "../../src-tauri/tauri.conf.json";
import { moves } from "../shared/motion/testing";
import {
  callsOf,
  hide,
  itemsChanged,
  many,
  menu,
  press,
  pressCommandK,
  pressInMenu,
  rust,
  screenRows,
  searchInput,
  show,
  standInForRust,
  start,
  type,
  typeInActions,
} from "./testing";

import style from "./style.css?raw";

beforeEach(standInForRust);

test("fits the window to every app when the launcher is hidden", async () => {
  await start();
  await type("n");

  await hide();

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 180, 220]);
});

test("fits the window to the apps listed", async () => {
  await start();

  await type("n");
  await type("");

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 180, 220]);
});

test("fits the window as it was left when the launcher is shown again", async () => {
  await start();
  await hide();

  await show();
  await type("n");

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 180]);
});

test("makes the window tall enough for a page whose height is not whole", async () => {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(
    DOMRect.fromRect({ width: 720, height: 220.25 }),
  );

  await start();

  expect(callsOf("resize_launcher").map((call) => call.args)).toEqual([{ height: 221, below: 0 }]);
});

test("starts from the height the window and the input are given", async () => {
  // The page asks for no other height while it shows the input alone, so the
  // window has to be made as tall as the input is drawn.
  const { height } = config.app.windows[0];
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(
    DOMRect.fromRect({ width: 720, height }),
  );
  rust.answer = () => [];

  await start();

  expect(callsOf("resize_launcher")).toEqual([]);
  expect(style).toMatch(new RegExp(`\\.search \\{[^}]*\\sheight: ${height}px;`));
});

// Lays out `count` rows and the actions, 243 high: 8 under the launcher, or in it.
function layOut() {
  vi.mocked(Element.prototype.getBoundingClientRect).mockImplementation(function (this: Element) {
    const rows = Math.min(screenRows().length, 7);
    const height = 60 + 1 + 6 + 40 * rows + 38;
    const isBelow = document.querySelector('[data-actions="below"]') !== null;
    if (/actions(-place)?$/.test(this.className))
      return DOMRect.fromRect({ y: isBelow ? height + 8 : height - 281, height: 243 });
    return DOMRect.fromRect({ width: 750, height });
  });
}

const lastSize = () => callsOf("resize_launcher").slice(-1)[0]?.args;

test.each([
  [1, 145, "below"],
  [5, 305, "below"],
  [6, 345, "below"],
  [7, 385, "over"],
  [8, 385, "over"],
])(
  "with %d listed, the launcher stays %d high with the actions %s",
  async (count, height, place) => {
    await start();
    layOut();
    rust.answer = () => many.slice(0, count);
    await type("app");
    expect(lastSize()).toEqual({ height, below: 0 });

    await pressCommandK();
    expect(menu()?.closest<HTMLElement>(".launcher")?.dataset.actions).toBe(place);
    // Where they are below: 8 between the two, and 1 for their edge.
    const below = place === "below" ? 8 + 243 + 1 : 0;
    expect(lastSize()).toEqual({ height, below });

    await pressInMenu({ key: "Escape" });
    expect(lastSize()).toEqual({ height, below: 0 });
  },
);

test("has the actions where the list leaves room for them when it changes under them", async () => {
  rust.answer = () => many.slice(0, 5);
  await start();
  layOut();
  await pressCommandK();
  rust.answer = () => many.slice(0, 7);
  await itemsChanged();
  expect(menu()?.closest<HTMLElement>(".launcher")?.dataset.actions).toBe("over");
  expect(lastSize()).toEqual({ height: 385, below: 0 });

  rust.answer = () => many.slice(0, 2);
  await itemsChanged();
  expect(menu()?.closest<HTMLElement>(".launcher")?.dataset.actions).toBe("below");
  expect(lastSize()).toEqual({ height: 185, below: 252 });
});

test("scrolls nothing as the actions take the keyboard, before the window has room for them", async () => {
  await start();
  const focus = vi.spyOn(HTMLElement.prototype, "focus");
  await pressCommandK();
  await pressInMenu({ key: "ArrowDown" });
  expect(focus.mock.calls).toEqual([[{ preventScroll: true }]]);
});

/** The actions of one app below the launcher, on a page that moves. */
async function openBelow() {
  const page = moves();
  vi.spyOn(HTMLElement.prototype, "offsetParent", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.parentElement;
  });
  // As `layOut` has them, and the choice of a hotkey is less high.
  const isChoice = () => document.querySelector(".hotkey-choice") !== null;
  vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockReturnValue(145 + 8);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(() =>
    isChoice() ? 90 : 243,
  );
  rust.answer = () => many.slice(0, 1);
  await start();
  layOut();
  await type("app");
  await pressCommandK();
  return page;
}
const gone = () => document.querySelectorAll("[data-gone]").length;

test("the window keeps its room below until what was there is out of sight", async () => {
  const page = await openBelow();
  expect(lastSize()).toEqual({ height: 145, below: 252 });
  await page.ends();

  await pressInMenu({ key: "Escape" });
  expect(menu()).toBeNull();
  expect(gone()).toBe(1);
  expect(lastSize()).toEqual({ height: 145, below: 252 });

  await act(page.ends);
  await vi.waitFor(() => expect(lastSize()).toEqual({ height: 145, below: 0 }));
  expect(gone()).toBe(0);
});

test("the window is not made smaller under actions that open again", async () => {
  const page = await openBelow();
  await page.ends();
  await pressInMenu({ key: "Escape" });
  await pressCommandK();
  const before = callsOf("resize_launcher").length;
  await act(page.ends);
  await vi.waitFor(() => expect(callsOf("resize_launcher").length).toBeGreaterThan(before));
  for (const { args } of callsOf("resize_launcher").slice(before)) {
    expect(args).toEqual({ height: 145, below: 252 });
  }
});

test("the window keeps its room with what takes the place of the actions, and has its shadow drawn anew", async () => {
  rust.actions = () => [];
  rust.canHaveHotkeys = true;
  const page = await openBelow();
  await page.ends();
  await pressInMenu({ key: "ArrowDown" });
  await pressInMenu({ key: "Enter" });
  expect(document.querySelector(".hotkey-choice")).not.toBeNull();
  const before = callsOf("resize_launcher").length;
  await act(page.ends);
  await vi.waitFor(() => expect(callsOf("resize_launcher").length).toBeGreaterThan(before));
  expect(lastSize()).toEqual({ height: 145, below: 252 });
});

test("nothing that goes out of sight is left once the launcher hides", async () => {
  const page = await openBelow();
  await page.ends();
  await pressInMenu({ key: "Escape" });
  await hide();
  expect(gone()).toBe(0);
  await vi.waitFor(() => expect(lastSize()?.below).toBe(0));

  await show();
  await pressCommandK();
  await hide();
  expect(gone()).toBe(0);
  await vi.waitFor(() => expect(lastSize()?.below).toBe(0));
});

test("a key right after they close is for the list", async () => {
  await openBelow();
  await pressInMenu({ key: "Escape" });
  expect(gone()).toBe(1);
  expect(document.activeElement).toBe(searchInput());
  press({ key: "Enter" });
  await vi.waitFor(() => expect(callsOf("run_item")).toHaveLength(1));
});

test("the shadow of the actions below is drawn anew as what is typed makes them fewer, in as much room", async () => {
  await start();
  layOut();
  rust.answer = () => many.slice(0, 1);
  await type("app");
  await pressCommandK();
  const before = callsOf("resize_launcher").length;
  await typeInActions("quit");
  await typeInActions("qui");
  await typeInActions("");
  const sizes = callsOf("resize_launcher").slice(before);
  expect(sizes.map(({ args }) => args)).toEqual(Array(2).fill({ height: 145, below: 252 }));
});

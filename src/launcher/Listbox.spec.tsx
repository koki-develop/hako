import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import { PADDING_TOP, ROW_HEIGHT } from "./list";
import {
  callsOf,
  down,
  hide,
  Hit,
  itemsChanged,
  list,
  listed,
  many,
  nova,
  numbers,
  press,
  rust,
  scrollByHand,
  searchInput,
  selected,
  show,
  standInForRust,
  start,
  type,
} from "./testing";

import style from "./style.css?raw";

beforeEach(standInForRust);

test("lists every app that matches, and draws only the ones near the window", async () => {
  rust.answer = () => many;
  await start();

  await type("app");

  const options = screen.getAllByRole("option");
  expect(listed()).toEqual(many.slice(0, 14).map((hit) => hit.name));
  expect(options.map((option) => option.getAttribute("aria-setsize"))).toEqual(
    options.map(() => "30"),
  );
  expect(options.map((option) => option.getAttribute("aria-posinset"))).toEqual(
    options.map((_, index) => String(index + 1)),
  );
});

test("scrolls the list when the selection moves past the window", async () => {
  rust.answer = () => many;
  await start();
  await type("app");

  down(6);
  expect(selected()).toBe("App 07");
  expect(list().scrollTop).toBe(0);

  down(1);
  expect(selected()).toBe("App 08");
  expect(list().scrollTop).toBe(40);

  press({ key: "p", ctrlKey: true });
  expect(list().scrollTop).toBe(40);
});

test("reaches the last app of a long list, and opens it", async () => {
  rust.answer = () => many;
  await start();
  await type("app");

  down(40);
  expect(selected()).toBe("App 30");
  expect(list().scrollTop).toBe(920);
  expect(listed()).toContain("App 30");

  press({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: many[29].id } }]);
});

test("tells assistive technology the place of each app in the whole list, however far it is scrolled", async () => {
  rust.answer = () => many;
  await start();
  await show();

  scrollByHand(600);

  const drawn = screen.getAllByRole("option", { hidden: false });
  expect(drawn[1].textContent).not.toBe("App 02");
  for (const option of drawn) {
    const place = many.findIndex((hit) => hit.name === option.textContent) + 1;
    expect(option.getAttribute("aria-posinset")).toBe(String(place));
    expect(option.getAttribute("aria-setsize")).toBe("30");
  }
});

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

test("leaves the list where a scroll by hand put it", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  list().scrollTop = 600;
  const placed = placements();

  fireEvent.scroll(list());

  expect(placed).toEqual([]);
  expect(listed()).toContain("App 20");
  expect(listed()).not.toContain("App 02");
});

test("opens the selected app on Enter after a scroll by hand took it out of the window", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  press({ key: "n", ctrlKey: true });
  scrollByHand(880);

  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: many[1].id } }]);
});

test("comes back to the selection on the next move after a scroll by hand", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  scrollByHand(880);

  press({ key: "n", ctrlKey: true });

  expect(selected()).toBe("App 02");
  expect(list().scrollTop).toBe(40);
});

test("comes back to the selection after a scroll by hand the page has not heard of yet", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  list().scrollTop = 880;

  press({ key: "n", ctrlKey: true });

  expect(selected()).toBe("App 02");
  expect(list().scrollTop).toBe(40);
});

test("starts the list at the top again after more is typed", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  down(12);
  expect(list().scrollTop).toBe(240);

  await type("app ");

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

test("starts the list at the top again after more is typed, wherever a scroll by hand left it", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  list().scrollTop = 400;

  await type("app ");

  expect(list().scrollTop).toBe(0);
});

test("leaves the list where it is when the apps change and the selected app is still listed", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  down(12);
  scrollByHand(600);
  const placed = placements();

  await itemsChanged();

  expect(placed).toEqual([]);
  expect(list().scrollTop).toBe(600);
  press({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: many[12].id } }]);
});

test("leaves the list where a scroll by hand put it when the same apps are listed again", async () => {
  rust.answer = () => many;
  await start();
  scrollByHand(400);
  const placed = placements();

  await itemsChanged();

  expect(placed).toEqual([]);
  expect(list().scrollTop).toBe(400);
});

test("leaves the list where a scroll by hand the page has not heard of yet put it when the apps change", async () => {
  rust.answer = () => many;
  await start();
  list().scrollTop = 400;
  const placed = placements();

  await itemsChanged();

  expect(placed).toEqual([]);
  expect(list().scrollTop).toBe(400);
});

test("leaves the list where a scroll by hand put it, with the first app selected, when the apps change", async () => {
  rust.answer = () => many;
  await start();
  scrollByHand(400);
  const placed = placements();
  // An app that comes first was installed.
  rust.answer = () => [nova, ...many];

  await itemsChanged();

  expect(placed).toEqual([]);
  press({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: nova.id } }]);
});

test("starts the list at the top when the launcher is shown again after a scroll by hand", async () => {
  rust.answer = () => many;
  await start();
  scrollByHand(400);

  await hide();
  await show();

  expect(list().scrollTop).toBe(0);
  expect(selected()).toBe("App 01");
});

test("starts the list at the top when the selected app is gone after the apps change", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  down(12);
  rust.answer = () => many.filter((hit) => hit !== many[12]);

  await itemsChanged();

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

test("keeps the keyboard in the input when anything but the input is pressed", async () => {
  await start();
  await type("n");

  // The browser would otherwise take the focus from the input.
  expect(fireEvent.mouseDown(screen.getAllByRole("option")[1])).toBe(false);
  expect(fireEvent.mouseDown(screen.getByRole("listbox"))).toBe(false);
  expect(fireEvent.mouseDown(list())).toBe(false);
  expect(fireEvent.mouseDown(document.body)).toBe(false);
  expect(fireEvent.mouseDown(searchInput())).toBe(true);
});

test("opens the app in a row that is clicked, whichever app is selected", async () => {
  await start();
  await type("n");

  fireEvent.click(screen.getAllByRole("option")[1]);

  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: numbers.id }]);
  expect(selected()).toBe("メモ");
});

test("opens the app whose name is clicked in a row far down a list scrolled by hand", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  scrollByHand(800);

  fireEvent.click(screen.getByText("App 21"));

  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: many[20].id }]);
});

test("opens nothing when the list is clicked outside its rows", async () => {
  await start();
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
  await start();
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
  rust.answer = () => many;
  await start();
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
  rust.answer = () => many;
  await start();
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
  await start();
  await type("n");
  fireEvent.mouseMove(screen.getAllByRole("option")[1], { movementX: 4 });
  expect(pointerLit()).toBe(true);

  press(init);

  expect(pointerLit()).toBe(false);
});

test("stops lighting the row under the pointer when the launcher is hidden", async () => {
  await start();
  await type("n");
  fireEvent.mouseMove(screen.getAllByRole("option")[1], { movementX: 4 });
  expect(pointerLit()).toBe(true);

  await hide();

  expect(pointerLit()).toBe(false);
});

test("starts a new list at the top even when a key comes before the list is drawn", async () => {
  let answerMore: (hits: Hit[]) => void = () => {};
  rust.answer = (query) =>
    query === "app" ? many : new Promise((resolve) => (answerMore = resolve));
  await start();
  await type("app");
  down(20);
  expect(list().scrollTop).toBe(560);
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

test("leaves room for the apps it does not draw, above, below and beside the selected one", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  const rows = screen.getByRole("listbox");
  const gaps = () =>
    screen
      .getAllByRole("option")
      .filter((option) => parseFloat(option.style.marginTop) > 0)
      .map((option) => [option.textContent, option.style.marginTop]);

  // The padding above the first app, which style.css takes from the page.
  expect(list().style.getPropertyValue("--list-padding-top")).toBe("6px");
  expect(style).toMatch(/\.rows \{[^}]*\spadding: var\(--list-padding-top\) 8px 0;/);
  // 14 apps drawn, and room for the other 16.
  expect(gaps()).toEqual([]);
  expect(rows.style.paddingBottom).toBe("640px");

  scrollByHand(920);

  // The selected app and 15 from the 16th: 14 rows between them.
  expect(listed()).toEqual([many[0], ...many.slice(15)].map((hit) => hit.name));
  expect(gaps()).toEqual([["App 16", "560px"]]);
  expect(rows.style.paddingBottom).toBe("0px");
});

test("starts the list at the top when the apps change before more typed text is answered", async () => {
  rust.answer = () => many;
  await start();
  await type("app");
  down(12);
  let asked = 0;
  // The answer to the typing never arrives: the search after the change
  // replaces it.
  rust.answer = () => (++asked === 1 ? new Promise(() => {}) : many);
  await type("app ");

  await itemsChanged();

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

test("draws the rows as high as the scrolling is worked out for", () => {
  // The sizes that are worked out in list.ts and written again in the style.
  expect([PADDING_TOP, ROW_HEIGHT]).toEqual([6, 40]);
});

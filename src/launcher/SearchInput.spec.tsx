import { render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import Launcher from "./Launcher";
import {
  callsOf,
  down,
  everyApp,
  everyName,
  hide,
  itemsChanged,
  list,
  listed,
  many,
  notes,
  nova,
  numbers,
  pointedAt,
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

beforeEach(standInForRust);

test("shows the search input", () => {
  render(<Launcher />);

  expect(searchInput().placeholder).toBe("検索");
});

test("names the search input for assistive technology", () => {
  render(<Launcher />);

  expect(screen.getByRole("combobox", { name: "検索" })).toBe(searchInput());
});

test("focuses the search input from the start", () => {
  render(<Launcher />);

  expect(document.activeElement).toBe(searchInput());
});

test("takes what is typed as it is, with nothing corrected or filled in", () => {
  render(<Launcher />);

  const input = searchInput();
  expect(input.getAttribute("spellcheck")).toBe("false");
  expect(input.getAttribute("autocorrect")).toBe("off");
  expect(input.getAttribute("autocomplete")).toBe("off");
  expect(input.getAttribute("autocapitalize")).toBe("off");
});

test("names the list of items for assistive technology", async () => {
  await start();
  await show();
  await type("n");

  expect(screen.getByRole("listbox", { name: "候補", hidden: false })).toBeDefined();
});

test.each([
  { name: "Enter while composing", init: { key: "Enter", isComposing: true } },
  { name: "ctrl+n while composing", init: { key: "n", ctrlKey: true, isComposing: true } },
  { name: "ctrl+p while composing", init: { key: "p", ctrlKey: true, isComposing: true } },
  // As WebKit reports the arrows that move through what an input method offers.
  { name: "down while composing", init: { key: "ArrowDown", keyCode: 229, isComposing: true } },
  { name: "up while composing", init: { key: "ArrowUp", keyCode: 229, isComposing: true } },
  // WebKit reports the key that ends a composition with keyCode 229 after
  // isComposing has already gone back to false.
  { name: "the Enter that ends a composition", init: { key: "Enter", keyCode: 229 } },
])("leaves $name to the input method", async ({ init }) => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });

  press(init);

  expect(selected()).toBe("Numbers");
  expect(callsOf("run_item")).toEqual([]);
});

test("keeps the keyboard in the input on Tab, but for the input method's own", async () => {
  await start();
  await type("n");

  // The browser would otherwise move the focus out of the input.
  expect(press({ key: "Tab" })).toBe(false);
  expect(press({ key: "Tab", shiftKey: true })).toBe(false);
  expect(press({ key: "Tab", isComposing: true })).toBe(true);
  expect(press({ key: "Tab", keyCode: 229 })).toBe(true);
});

test("is a combobox that completes nothing in the input itself, for assistive technology", async () => {
  await start();

  expect(searchInput().getAttribute("aria-autocomplete")).toBe("list");
});

test("tells assistive technology which list the input has, and that there is none when no app matches", async () => {
  rust.answer = (query) => (query === "zzz" ? [] : everyApp);
  await start();
  await show();
  const input = searchInput();
  expect(input.getAttribute("aria-expanded")).toBe("true");
  expect(document.getElementById(input.getAttribute("aria-controls") ?? "")).toBe(
    screen.getByRole("listbox"),
  );

  await type("zzz");

  expect(input.getAttribute("aria-expanded")).toBe("false");
  expect(input.hasAttribute("aria-controls")).toBe(false);
  expect(pointedAt()).toBeUndefined();

  // The first app is the one selected before the list went away.
  await type("");

  expect(input.getAttribute("aria-expanded")).toBe("true");
  expect(pointedAt()).toBe("Numbers");
});

test("points the input at the selected app as the selection and the list change", async () => {
  await start();
  await show();
  expect(pointedAt()).toBe("Numbers");

  press({ key: "n", ctrlKey: true });
  expect(pointedAt()).toBe("カレンダー");

  await type("n");
  expect(pointedAt()).toBe("メモ");

  press({ key: "ArrowDown" });
  expect(pointedAt()).toBe("Numbers");

  rust.answer = () => [nova, notes, numbers];
  await itemsChanged();
  expect(pointedAt()).toBe("Numbers");
});

// WebKit looks for the row as the attribute is written, and tells VoiceOver
// nothing when it is not in the page yet or when the value stays the same.
test("points the input at a new first app only once its row is in the page, by another name", async () => {
  await start();
  await show();
  const before = searchInput().getAttribute("aria-activedescendant");
  // No row of the list before is one of these.
  rust.answer = () => many;
  const written: { id: string; inPage: boolean }[] = [];
  const setAttribute = Element.prototype.setAttribute;
  vi.spyOn(Element.prototype, "setAttribute").mockImplementation(function (
    this: Element,
    name: string,
    value: string,
  ) {
    if (name === "aria-activedescendant") {
      written.push({ id: value, inPage: document.getElementById(value) !== null });
    }
    setAttribute.call(this, name, value);
  });

  await type("app");

  expect(written).toEqual([{ id: screen.getAllByRole("option")[0].id, inPage: true }]);
  expect(written[0].id).not.toBe(before);
});

test("tells assistive technology of no selected app while the launcher is hidden", async () => {
  const readable = () => screen.queryAllByRole("option", { hidden: false }).length > 0;
  await start();
  // Hako starts with the launcher hidden.
  expect([pointedAt(), readable()]).toEqual([undefined, false]);
  expect(searchInput().getAttribute("aria-expanded")).toBe("false");
  await show();
  expect([pointedAt(), readable()]).toEqual(["Numbers", true]);
  await type("n");
  press({ key: "n", ctrlKey: true });

  await hide();
  expect([pointedAt(), readable()]).toEqual([undefined, false]);

  rust.answer = () => [nova, numbers];
  await itemsChanged();
  expect([pointedAt(), readable()]).toEqual([undefined, false]);
  // The launcher is shown with what it drew last, so the row is lit already.
  expect(selected()).toBe("Nova");

  await show();
  expect(pointedAt()).toBe("Nova");
});

test.each([
  { name: "apps are listed", text: "n", expanded: "true" },
  { name: "no app is listed", text: "zzz", expanded: "false" },
])(
  "tells assistive technology that the list opens only as the launcher shows, when it was hidden while $name",
  async ({ text, expanded }) => {
    rust.answer = (query) => (query === "zzz" ? [] : everyApp);
    await start();
    await show();
    await type(text);

    await hide();
    // Every app is listed again, out of sight.
    expect(listed()).toEqual(everyName);
    expect(searchInput().getAttribute("aria-expanded")).toBe(expanded);

    await show();
    expect(searchInput().getAttribute("aria-expanded")).toBe("true");
  },
);

test("points the input at an app whose name has spaces", async () => {
  rust.answer = () => many;
  await start();
  await show();

  // An id with a space in it points at nothing.
  expect(searchInput().getAttribute("aria-activedescendant")).not.toMatch(/\s/);
  expect(pointedAt()).toBe("App 01");
});

test.each([
  { name: "above", steps: 1, top: 880, app: "App 02" },
  { name: "below", steps: 29, top: 0, app: "App 30" },
])("still points the input at the selected app far $name after a scroll by hand", async (away) => {
  rust.answer = () => many;
  await start();
  await show();
  down(away.steps);

  scrollByHand(away.top);

  expect(list().scrollTop).toBe(away.top);
  expect(pointedAt()).toBe(away.app);
});

test("still points the input at the selected app far from a scroll by hand when the apps change", async () => {
  rust.answer = () => many;
  await start();
  await show();
  down(1);
  scrollByHand(880);
  // An app that comes first was installed.
  rust.answer = () => [nova, ...many];

  await itemsChanged();

  expect(list().scrollTop).toBe(880);
  expect(pointedAt()).toBe("App 02");
});

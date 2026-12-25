import { render } from "@testing-library/react";
import { expect, test } from "vitest";

import icon from "../../public/bots.svg?raw";
import { BotMark } from "./marks";

const drawn = (mark: number, small = false) =>
  render(<BotMark mark={mark} small={small} />).container.querySelector("svg")!;

// A colour that only this one has, in the order of the numbers that the Bots keep.
const COLOURS = [
  "#d3a063", // A cardboard box.
  "#d9432f", // A mailbox.
  "#7e4f8c", // A treasure chest.
  "#6fa3a0", // A birdhouse.
  "#e7e0cf", // A jar.
  "#c9651f", // A tent.
  "#e08e9a", // A present.
  "#5c8f7b", // A television.
  "#64748a", // A toolbox.
  "#d9a860", // A crate.
  "#e9b93b", // A pot.
  "#3f78a8", // A carton of milk.
];

test("draws the picture of each number, and begins again after the last", () => {
  COLOURS.forEach((colour, mark) => {
    const has = COLOURS.filter((one) => drawn(mark).innerHTML.includes(one));
    expect(has).toEqual([colour]);
  });
  expect(drawn(12).innerHTML).toBe(drawn(0).innerHTML);
  expect(drawn(17).innerHTML).toBe(drawn(5).innerHTML);
});

test("draws the same picture small", () => {
  expect(drawn(3).getAttribute("viewBox")).toBe("0 0 96 96");
  expect(drawn(3, true).getAttribute("viewBox")).toBe("0 0 96 96");
  expect(drawn(3, true).innerHTML).toBe(drawn(3).innerHTML);
});

// What a style says of each shape that has one: the colour in the light, then in the dark.
const inDark = (mark: number) =>
  [...drawn(mark).querySelectorAll<SVGElement>("[style]")].map(({ style }) => style.fill);

test("has other colours in the dark in three of them", () => {
  expect(inDark(1)).toEqual(["light-dark(rgb(142, 33, 24), rgb(176, 47, 36))"]);
  expect(inDark(4)).toEqual([
    "light-dark(rgb(76, 106, 146), rgb(99, 133, 176))",
    "light-dark(rgb(55, 80, 122), rgb(76, 106, 146))",
    "light-dark(rgb(76, 106, 146), rgb(99, 133, 176))",
  ]);
  expect(inDark(11)).toEqual(["light-dark(rgb(251, 244, 227), rgb(241, 232, 212))"]);
  for (const mark of [0, 2, 3, 5, 6, 7, 8, 9, 10]) expect(inDark(mark)).toEqual([]);
});

// The launcher shows the Bots with it, and nobody is to wonder who that is. The icon of their
// app is the same too, in src-tauri/icons/HakoBots.icon, which no test compares.
test("draws the first one as the icon of the Bots in the launcher", () => {
  const shapes = (svg: Element) =>
    [...svg.children].map((shape) => [
      shape.tagName,
      Object.fromEntries([...shape.attributes].map(({ name, value }) => [name, value])),
    ]);
  const { documentElement } = new DOMParser().parseFromString(icon, "image/svg+xml");
  expect(documentElement.getAttribute("viewBox")).toBe(drawn(0).getAttribute("viewBox"));
  expect(shapes(documentElement)).toEqual(shapes(drawn(0)));
});

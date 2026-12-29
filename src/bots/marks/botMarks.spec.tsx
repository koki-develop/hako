import { render } from "@testing-library/react";
import { expect, test } from "vitest";

import icon from "../../../public/bots.svg?raw";
import { BotMark } from "../../shared/ui/BotMark";
import { BOT_MARKS } from "../../shared/ui/botMarks";

import css from "./marks.css?raw";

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
  // In the window its shapes are in groups, by what moves, and one more hides who goes down.
  const shapes = (svg: Element) =>
    [...svg.querySelectorAll(":not(g, .front)")]
      .map((shape) => {
        const has = [...shape.attributes].map(({ name, value }) => `${name}=${value}`);
        return [shape.tagName, ...has.sort()].join(" ");
      })
      .sort();
  const { documentElement } = new DOMParser().parseFromString(icon, "image/svg+xml");
  expect(documentElement.getAttribute("viewBox")).toBe(drawn(0).getAttribute("viewBox"));
  expect(shapes(documentElement)).toEqual(shapes(drawn(0)));
});

test("gives no motion in one line without its name, which the build makes none of", () => {
  expect(css).not.toMatch(/^\s*animation:/m);
});

test.each(BOT_MARKS.map(({ kind }, mark) => [kind, mark] as const))(
  "moves parts that the %s has, from where they are and back",
  (kind, mark) => {
    const svg = drawn(mark);
    expect(svg.dataset.kind).toBe(kind);
    const own = css.split(`[data-kind="${kind}"][data-play] {`)[1].split("\n  }")[0];
    const moves = [...own.matchAll(/& (\.[a-z]+) \{\s+animation-name: ([a-z-]+);/g)];
    expect(moves.length).toBeGreaterThan(1);
    for (const [, part, name] of moves) {
      expect(svg.querySelector(part), part).not.toBeNull();
      const frames = css.split(`@keyframes ${name} {`)[1].split("\n  }")[0];
      const at = (when: string) =>
        [...frames.matchAll(/([^{}]+)\{([^}]*)\}/g)]
          .filter(([, times]) => times.split(",").some((time) => time.trim() === when))
          .map(([, , is]) => is.replace(/\s*animation-timing-function: [^;]+;/, "").trim());
      expect(at("0%"), name).toHaveLength(1);
      expect(at("100%"), name).toEqual(at("0%"));
    }
    // Where the eyes look, what shuts them and where it stands is there for each.
    const places = css.split(`[data-kind="${kind}"] {`)[1].split("}")[0];
    for (const name of ["--eyes", "--ax", "--ay", "--bx", "--by", "--dx", "--dy", "--floor"]) {
      expect(places).toMatch(new RegExp(`${name}: -?[\\d.]+px;`));
    }
    expect(svg.querySelectorAll(".blink").length).toBeGreaterThan(0);
  },
);

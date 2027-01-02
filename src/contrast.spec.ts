import { expect, test } from "vitest";

import bots from "./bots/style.css?raw";
import settings from "./settings/style.css?raw";
import values from "./shared/style/values.css?raw";
import asking from "./shared/ui/asking.css?raw";
import screen from "./shared/ui/screen.css?raw";
import steps from "./steps/style.css?raw";
import translation from "./translation/style.css?raw";

/** Red, green and blue from 0 to 255, and how much of what is below it a colour hides. */
type Color = [number, number, number, number];
type Scheme = "light" | "dark";

/** What text lies on in each window with a sheet of colours. A new surface goes in here, or
    nothing looks at it. One over another is written with a slash. The glass of the launcher is not
    here: how it looks depends on the desktop, and `checks/` looks at that. */
const pages = {
  settings: {
    sheet: settings,
    on: ["var(--page)", "var(--group)", "var(--group) / var(--chosen)", "var(--box)"],
    // Where a sheet gives quiet text the other shade, which values.spec.ts lists.
    over: ["var(--group) / var(--chosen)"],
    // What a field lies on, and what is in it: the edge is seen between the two.
    fields: [
      ["var(--page)", "var(--field)"],
      ["var(--group)", "var(--field)"],
      ["var(--group) / var(--chosen)", "var(--field)"],
    ],
  },
  bots: {
    sheet: bots,
    on: [
      "var(--paper)",
      "var(--frame)",
      "var(--box)",
      "var(--frame) / var(--chosen)",
      "var(--paper) / var(--chosen)",
      "var(--box) / var(--chosen)",
    ],
    over: [
      "var(--frame) / var(--chosen)",
      "var(--paper) / var(--chosen)",
      "var(--box) / var(--chosen)",
    ],
    // What a Bot asks and the search of its notes, which are of one or the other.
    fields: [
      ["var(--box)", "var(--box)"],
      ["var(--paper)", "var(--paper)"],
    ],
  },
  screen: { sheet: screen, on: ["var(--page)"], over: [] as string[], fields: [] },
  steps: { sheet: steps, on: ["var(--page)"], over: [] as string[], fields: [] },
  translation: { sheet: translation, on: ["var(--page)"], over: [] as string[], fields: [] },
  asking: { sheet: asking, on: ["var(--box)"], over: [] as string[], fields: [] },
};
const cases = Object.entries(pages).flatMap(([page, { sheet, ...rest }]) =>
  (["light", "dark"] as const).map((scheme) => ({ page, scheme, ...rest, names: names(sheet) })),
);

test.each(cases)("text can be read, $page $scheme", ({ scheme, on, over, names }) => {
  const pairs = on.flatMap((surface) => [
    ["var(--ink)", surface],
    ["var(--danger)", surface],
    [over.includes(surface) ? "var(--quiet-over)" : "var(--quiet)", surface],
  ]);
  expect(tooFaint(pairs, 4.5, names, scheme)).toEqual([]);
});

test.each(cases.filter(({ page }) => ["bots", "translation"].includes(page)))(
  "what is in a menu can be read, $page $scheme",
  ({ scheme, names }) => {
    const pairs = [
      ["var(--ink)", "var(--menu) / var(--chosen)"],
      ["var(--quiet-over)", "var(--menu) / var(--chosen)"],
      ["var(--danger)", "var(--menu) / var(--menu-danger)"],
    ];
    expect(tooFaint(pairs, 4.5, names, scheme)).toEqual([]);
  },
);

test.each(cases)("the text of a button can be read, $page $scheme", ({ scheme, on, names }) => {
  const grey = ["var(--fill)", "var(--fill-lit)", "var(--fill-pressed)"];
  const strong = ["var(--strong)", "var(--strong-lit)", "var(--strong-pressed)"];
  const red = ["var(--danger-fill)", "var(--danger-fill-lit)", "var(--danger-fill-pressed)"];

  const pairs = [
    ...grey.map((fill) => ["var(--ink)", `${on[0]} / ${fill}`]),
    ...strong.map((fill) => ["var(--on-strong)", fill]),
    ...red.map((fill) => ["#fff", fill]),
    ["var(--on-strong)", "var(--asks)"],
  ];
  expect(tooFaint(pairs, 4.5, names, scheme)).toEqual([]);
});

test.each(cases)("the ring and the edges stand out, $page $scheme", (one) => {
  const { scheme, on, fields, names } = one;
  // An edge is drawn over what is in the field, and is seen against both sides.
  const edges = fields.flatMap(([around, inside]) =>
    [around, inside].map((side) => [`${inside} / var(--field-edge)`, side]),
  );

  const pairs = [...on.map((surface) => ["var(--blue)", surface]), ...edges];
  expect(tooFaint(pairs, 3, names, scheme)).toEqual([]);
});

test.each(["light", "dark"] as const)("the knob of a switch stands out, %s", (scheme) => {
  const own = names(settings);
  // In light the knob that is off is white on a faint grey, and its shadow tells it.
  const pairs = [["var(--on-strong)", "var(--strong)"]];
  if (scheme === "dark") pairs.push(["var(--knob-off)", "var(--group) / var(--switch-off)"]);
  expect(tooFaint(pairs, 3, own, scheme)).toEqual([]);
  // On and off are told by more than the side of the knob.
  const [on, off] = ["var(--strong)", "var(--group) / var(--switch-off)"];
  expect(tooFaint([[on, off]], 3, own, scheme)).toEqual([]);
});

/** Each pair of a colour and what it lies on that has less than the contrast asked for. */
function tooFaint(pairs: string[][], least: number, names: Map<string, string>, scheme: Scheme) {
  // Each surface hides it.
  const white: Color = [255, 255, 255, 1];
  const lay = (layers: string, below: Color) =>
    layers.split(" / ").reduce((under, layer) => over(colorOf(layer, names, scheme), under), below);

  return pairs
    .map(([color, surface]) => {
      const below = lay(surface, white);
      return { color, surface, ratio: contrast(lay(color, below), below) };
    })
    .filter(({ ratio }) => ratio < least)
    .map(({ color, surface, ratio }) => `${color} on ${surface}: ${ratio.toFixed(2)}`);
}

/** The names of `values.css` and those that a sheet has for its whole page. */
function names(sheet: string) {
  const roots = [values, sheet].map(
    (css) => css.replace(/\/\*[\s\S]*?\*\//g, "").match(/:root \{([\s\S]*?)\n\}/)![1],
  );
  return new Map(
    [...roots.join("\n").matchAll(/(--[\w-]+):\s*([^;]+);/g)].map(([, name, is]) => [
      name,
      is.trim().replace(/\s+/g, " "),
    ]),
  );
}

/** Reads the notations of a colour that the sheets use. Another one fails. */
function colorOf(text: string, names: Map<string, string>, scheme: Scheme): Color {
  const read = (part: string) => colorOf(part, names, scheme);
  const isDark = scheme === "dark";
  if (text === "transparent") return [0, 0, 0, 0];
  if (/^#([\da-f]{3}|[\da-f]{6})$/i.test(text)) {
    const hex = text.length === 4 ? text.replace(/[\da-f]/gi, "$&$&") : text;
    const [r, g, b] = hex
      .slice(1)
      .match(/../g)!
      .map((part) => parseInt(part, 16));
    return [r, g, b, 1];
  }

  const [, name, inside] = text.match(/^([\w-]+)\((.*)\)$/) ?? [];
  const parts = split(inside ?? "");
  if (name === "rgb") {
    const [r, g, b, a = 100] = inside
      .match(/^(\d+) (\d+) (\d+)(?: \/ ([\d.]+)%)?$/)!
      .slice(1)
      .map((part) => Number(part ?? 100));
    return [r, g, b, a / 100];
  }
  if (name === "light-dark") return read(parts[isDark ? 1 : 0]);
  if (name === "var" && (names.has(parts[0]) || parts[1])) {
    return read(names.get(parts[0]) ?? parts[1]);
  }
  if (name === "color-mix") {
    const [, color, share] = parts[1].match(/^(.*) ([\d.]+)%$/)!;
    const [one, other, part] = [read(color), read(parts[2]), Number(share) / 100];
    const alpha = one[3] * part + other[3] * (1 - part);
    const mixed = [0, 1, 2].map(
      (at) => (one[at] * one[3] * part + other[at] * other[3] * (1 - part)) / alpha,
    );
    return [mixed[0], mixed[1], mixed[2], alpha];
  }
  throw new Error(`cannot read the colour ${text}`);
}

/** Splits at the commas that are in no brackets. */
function split(text: string) {
  let depth = 0;
  const parts = [""];
  for (const letter of text) {
    if (letter === "(") depth += 1;
    if (letter === ")") depth -= 1;
    if (letter === "," && depth === 0) parts.push("");
    else parts[parts.length - 1] += letter;
  }
  return parts.map((part) => part.trim());
}

function over([r, g, b, a]: Color, [r2, g2, b2]: Color): Color {
  const mix = (top: number, below: number) => top * a + below * (1 - a);
  return [mix(r, r2), mix(g, g2), mix(b, b2), 1];
}

/** As WCAG 2 works it out. */
function contrast(one: Color, other: Color) {
  const lights = [one, other].map((color) => {
    const [r, g, b] = color
      .slice(0, 3)
      .map((part) => part / 255)
      .map((part) => (part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  });
  return (Math.max(...lights) + 0.05) / (Math.min(...lights) + 0.05);
}

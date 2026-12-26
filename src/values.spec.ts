import { expect, test } from "vitest";

import values from "./values.css?raw";

const sheets = import.meta.glob<string>(["./**/*.css", "!./values.css"], {
  query: "?raw",
  import: "default",
  eager: true,
});
const scripts = import.meta.glob<string>(["./**/*.{ts,tsx}", "!./**/*.spec.{ts,tsx}"], {
  query: "?raw",
  import: "default",
  eager: true,
});

const named = new Set([...values.matchAll(/^\s*(--[\w-]+):/gm)].map(([, name]) => name));

/** Each declaration in the sheets of the pages. */
const all = Object.entries(sheets).flatMap(([file, sheet]) =>
  [...sheet.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([\w-]+):\s*([^;{}]+);/g)].map(
    ([, property, value]) => ({ file, property, value: value.trim().replace(/\s+/g, " ") }),
  ),
);

// Else a page could give a shared name another value.
test("only values.css says what its names stand for", () => {
  expect(all.filter(({ property }) => named.has(property))).toEqual([]);
});

test("the ring is the one that values.css names", () => {
  const rings = all.filter(({ property }) => property === "outline");
  const strays = rings.filter(({ value }) => !["var(--focus-ring)", "0", "none"].includes(value));

  const parts = all.filter(({ property }) => /^outline-(color|style|width)$/.test(property));
  const inScripts = Object.keys(scripts).filter((file) => /outline:|boxShadow/.test(scripts[file]));

  expect(rings.length).toBeGreaterThan(0);
  expect(strays).toEqual([]);
  expect(parts).toEqual([]);
  expect(inScripts).toEqual([]);
});

// A shadow with no blur is a line, and a line may be of any strength.
test("a shadow that blurs is one that values.css names", () => {
  const strays = all
    .filter(({ property, value }) => property === "box-shadow" && blurs(value))
    .concat(all.filter(({ value }) => value.includes("drop-shadow(")))
    .map(({ file, value }) => `${file} ${value}`);

  // The knob of a switch, as macOS draws it.
  expect(strays).toEqual([
    "./screen.css 0 0.5px 2px rgb(0 0 0 / 25%)",
    "./settings/style.css 0 0.5px 2px rgb(0 0 0 / 25%)",
    // The pictures of the windows, which are windows and not parts of the page.
    "./switcher/style.css drop-shadow(0 0 0.5px light-dark(rgb(0 0 0 / 50%), rgb(255 255 255 / 50%))) drop-shadow(0 2px 7px light-dark(rgb(0 0 0 / 20%), transparent))",
  ]);
});

// So that the next test can read every colour there is.
test("a colour is written as hex or rgb()", () => {
  const strays = all.filter(({ value }) =>
    /\b(rgba|hsla?|hwb|lab|lch|oklab|oklch|color)\(|(?<![\w-])((dark|indian|orange)?red|crimson|firebrick|maroon|tomato|salmon)(?![\w-])/.test(
      value,
    ),
  );

  expect(strays).toEqual([]);
});

test("a red is one that values.css names", () => {
  const strays = all.flatMap(({ file, property, value }) =>
    [...value.matchAll(/#[\da-f]{3,8}\b|rgb\([^)]*\)/gi)]
      .filter(([color]) => isRed(color))
      .map(([color]) => `${file} ${property}: ${color}`),
  );

  expect([...new Set(strays)].sort()).toEqual([
    // The surface of the lines a change removed, which is no text and no button.
    "./bots/style.css --removed: rgb(240 72 72 / 11%)",
    "./bots/style.css --removed: rgb(248 81 73 / 16%)",
    // The logo.
    "./screen.css --square: #ff3b1f",
    "./screen.css --square: #ff4a2e",
    "./steps/style.css fill: #ff3b1f",
  ]);
});

test("each name of values.css is used, and there is no other of its kind", () => {
  const text = [values, ...Object.values(sheets), ...Object.values(scripts)].join("\n");
  const used = new Set([...text.matchAll(/var\((--[\w-]+)/g)].map(([, name]) => name));
  const kinds = /^--(shadow|focus|edge-float|unread|blue)|^--danger(-|$)/;

  expect([...named].filter((name) => !used.has(name))).toEqual([]);
  expect([...used].filter((name) => kinds.test(name) && !named.has(name))).toEqual([]);
});

/** Whether a layer has a third length, its blur, other than 0. */
function blurs(shadow: string) {
  const lengths = /(?:^|,)\s*(?:inset )?[\d.-]\S* [\d.-]\S* ([\d.]+)/g;
  return [...shadow.matchAll(lengths)].some(([, blur]) => Number(blur) > 0);
}

/** Clearly red to the eye: far more red than green, and no more blue than green by much. */
function isRed(color: string) {
  const [r, g, b] = color.startsWith("#")
    ? (color.length < 6
        ? Array.from(color.slice(1, 4), (c) => c + c)
        : color.slice(1).match(/../g)!
      )
        .slice(0, 3)
        .map((part) => parseInt(part, 16))
    : color.match(/[\d.]+/g)!.map(Number);
  return r > 120 && r - g >= 70 && Math.abs(g - b) < 60;
}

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

/** What a text may be set to: the sizes of `values.css` and two weights. */
const ofText: Record<string, RegExp> = {
  "font-size": /^(var\(--text-[\w-]+\)|inherit|0)$/,
  "font-weight": /^(400|700|inherit)$/,
  // One lower than 1.5 is of a text on one line, which goes by the height of its part.
  "line-height": /^(var\(--(lines-[\w-]+|row-height)\)|inherit|0|1(\.[0-4]\d*)?|\d+px)$/,
  font: /^(inherit|400 var\(--text-[\w-]+\)\/\S+ var\(--mono\))$/,
};

test("a text has a size that values.css names, and is bold or not", () => {
  const strays = all
    .filter(({ property, value }) => ofText[property] && !ofText[property].test(value))
    .map(({ file, property, value }) => `${file} ${property}: ${value}`);
  const inScripts = Object.keys(scripts).filter((file) =>
    /fontSize|fontWeight/.test(scripts[file]),
  );

  // The weights that the file of the font has, not one that a text is set to.
  expect(strays).toEqual(["./bots/fonts.css font-weight: 100 800"]);
  expect(inScripts).toEqual([]);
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

// One that does not react to a press seems not to have heard it.
test("what changes its shade under the pointer has one for a press too", () => {
  const rules = Object.entries(sheets).flatMap(([file, sheet]) =>
    [...sheet.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([^{};]+)\{([^{}]*)\}/g)].map(
      ([, selector, body]) => ({ file, selector: selector.trim().replace(/\s+/g, " "), body }),
    ),
  );
  const pressed = new Set(
    rules
      .filter(({ selector }) => selector.includes(":active"))
      .map(({ file, selector }) => `${file} ${selector}`),
  );
  const strays = rules
    .filter(({ selector }) => /:hover/.test(selector.replace(/:not\([^)]*\)/g, "")))
    .filter(({ body }) => /(^|\s)(background(-color)?|filter):/.test(body))
    .map(({ file, selector }) => `${file} ${selector}`)
    .filter((rule) => !pressed.has(rule.replace(/:hover/g, ":active")));

  expect(strays).toEqual([
    // A press on the button in it shows on the whole row, by a rule of its own.
    './bots/style.css .bot[data-menu="true"], .bots > li:has(.fold button:hover) > .bot',
    // It has one in `--down`, as every button of the Bots.
    "./bots/style.css .copy:is(:hover, :focus-visible)",
    // Its buttons come in sight. It is none itself.
    "./bots/style.css .queue li:is(:hover, :focus-within)",
    // As the first.
    "./bots/style.css .memories .head:is(:hover, :has(:focus-visible))",
    // The launcher is gone, or shows something else, as soon as a row is clicked.
    './launcher/style.css .launcher[data-pointer]:not([data-actions]) .hit:not([aria-selected="true"]):hover',
    // A switch of macOS does not change its shade.
    "./screen.css .switch, .switch:hover, .switch:active",
    // A rule for each of the two.
    './settings/style.css .hotkey-field:hover .hotkey:enabled:not([data-choosing="true"]), .app:not([data-gone]):hover .hotkey:not([data-choosing="true"])',
    // Its menu opens on the press.
    "./settings/style.css .select select:hover",
  ]);
});

test("each name of values.css is used, and there is no other of its kind", () => {
  const text = [values, ...Object.values(sheets), ...Object.values(scripts)].join("\n");
  const used = new Set([...text.matchAll(/var\((--[\w-]+)/g)].map(([, name]) => name));
  const kinds =
    /^--(text|lines|shadow|focus|edge-float|unread|blue|answer)-|^--(edge-float|field-edge|unread|blue|lit|chosen|cannot|on-strong)$|^--(danger|fill|control|strong)(-|$)/;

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

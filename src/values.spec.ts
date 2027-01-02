import { expect, test } from "vitest";

import radius from "./shared/style/radius.css?raw";
import values from "./shared/style/values.css?raw";

const sheets = import.meta.glob<string>(["./**/*.css", "!./shared/style/values.css"], {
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
  const others = all
    .filter(({ property }) => named.has(property))
    .map(({ file, property, value }) => `${file} ${property}: ${value}`);

  expect(others.sort()).toEqual([
    // On what is chosen.
    "./bots/style.css --quiet: var(--quiet-over)",
    // Rows, and hardly a button.
    "./launcher/style.css --cursor-button: default",
    // On glass, where a share of black or white reads over any desktop and a shade does not.
    "./launcher/style.css --line: color-mix(in srgb, CanvasText 12%, transparent)",
    "./launcher/style.css --line: color-mix(in srgb, CanvasText 55%, transparent)",
    "./launcher/style.css --quiet: color-mix(in srgb, CanvasText 74%, transparent)",
    // With Increase Contrast.
    "./settings/style.css --quiet-over: var(--ink)",
    "./settings/style.css --quiet: var(--ink)",
    // Over the material of the sidebar, and on a chosen row.
    "./settings/style.css --quiet: var(--quiet-over)",
    "./settings/style.css --quiet: var(--quiet-over)",
    // With Increase Contrast.
    "./shared/ui/screen.css --line: var(--ink)",
    "./shared/ui/screen.css --quiet: var(--ink)",
  ]);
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
  // What goes out of sight keeps the one it has.
  expect(inScripts).toEqual(["./shared/motion/motion.ts"]);
});

// A shadow with no blur is a line, and a line may be of any strength.
test("a shadow that blurs is one that values.css names", () => {
  const strays = all
    .filter(({ property, value }) => property === "box-shadow" && blurs(value))
    .concat(all.filter(({ value }) => value.includes("drop-shadow(")))
    .map(({ file, value }) => `${file} ${value}`);

  // The knob of a switch, as macOS draws it.
  expect(strays).toEqual([
    "./shared/ui/screen.css 0 0.5px 2px rgb(0 0 0 / 25%)",
    "./shared/ui/switch.css 0 0.5px 2px rgb(0 0 0 / 25%)",
    // The pictures of the windows, which are windows and not parts of the page.
    "./switcher/style.css drop-shadow(0 0 0.5px light-dark(rgb(0 0 0 / 50%), rgb(255 255 255 / 50%))) drop-shadow(0 2px 7px light-dark(rgb(0 0 0 / 20%), transparent))",
  ]);
});

// So that the next test can read every colour there is.
test("a colour is written as hex or rgb()", () => {
  const strays = all.filter(({ value }) =>
    /\b(rgba|hsla?|hwb|lab|lch|oklab|oklch|color)\(|(?<![\w-])[a-z]*(white|black|gr[ae]y|silver|red|blue|green|yellow|orange|gold|pink|purple|violet|brown|cyan|aqua|teal|navy|salmon|coral|crimson|firebrick|maroon|tomato|magenta|fuchsia|indigo|olive|lime)(?![\w-])/.test(
      value,
    ),
  );

  expect(strays).toEqual([]);
});

// Whatever else has a colour takes it, or a share of it, from `values.css`. So a colour in here is
// a picture, or glass, and says why.
test("a colour is one that values.css names", () => {
  const strays = all.flatMap(({ file, property, value }) =>
    [...value.matchAll(/#[\da-f]{3,8}\b|rgb\([^)]*\)/gi)]
      // A mask has no colour, and a shadow is black. How far it blurs is for the test above.
      .filter(
        ([color]) =>
          property !== "mask-image" &&
          (!/shadow|filter/.test(property) || !/^rgb\((0 0 0|255 255 255) /.test(color)),
      )
      .map(([color]) => `${file} ${property}: ${color}`),
  );

  expect([...new Set(strays)].sort()).toEqual([
    // The line of a terminal, in its picture.
    "./ai/style.css stroke: #fff",
    // The lines a change added and removed, the only green there is and a red that is no text.
    "./bots/style.css --added-text: #1c7339",
    "./bots/style.css --added-text: #6cc581",
    "./bots/style.css --added: rgb(46 184 92 / 17%)",
    "./bots/style.css --added: rgb(63 185 80 / 15%)",
    "./bots/style.css --removed: rgb(240 72 72 / 11%)",
    "./bots/style.css --removed: rgb(248 81 73 / 16%)",
    // Behind a picture that is seen large.
    "./bots/style.css background: rgb(0 0 0 / 74%)",
    // White on the red of a button.
    "./launcher/actions.css color: #fff",
    // Glass, and yellow for what a search found.
    "./launcher/clipboard/style.css --edge: rgb(0 0 0 / 25%)",
    "./launcher/clipboard/style.css --edge: rgb(255 255 255 / 28%)",
    "./launcher/clipboard/style.css --found: rgb(255 204 0 / 38%)",
    "./launcher/clipboard/style.css --found: rgb(255 204 0 / 50%)",
    "./launcher/clipboard/style.css --panel: rgb(255 255 255 / 50%)",
    "./launcher/clipboard/style.css --panel: rgb(255 255 255 / 7%)",
    "./launcher/clipboard/style.css background: rgb(255 255 255 / 7%)",
    "./launcher/style.css background: rgb(0 0 0 / 80%)",
    "./launcher/uninstall/uninstall.css color: #fff",
    // The page behind a question.
    "./shared/ui/question.css background: rgb(0 0 0 / 24%)",
    "./shared/ui/question.css background: rgb(0 0 0 / 50%)",
    "./shared/ui/question.css color: #fff",
    // The logo, and the ✓ on it.
    "./shared/ui/screen.css --square: #ff3b1f",
    "./shared/ui/screen.css --square: #ff4a2e",
    "./shared/ui/screen.css stroke: #fff",
    // The pictures of what macOS shows, and of the icon of Hako.
    "./steps/style.css --on: #08f",
    "./steps/style.css --on: #0a84ff",
    "./steps/style.css --press-ink: #1d1d1f",
    "./steps/style.css --press-ink: #fff",
    "./steps/style.css --press: #3f3f42",
    "./steps/style.css --press: #e3e3e7",
    "./steps/style.css background: #fff",
    "./steps/style.css fill: #17181a",
    "./steps/style.css fill: #ff3b1f",
    "./steps/style.css fill: #fff",
    // Glass.
    "./switcher/style.css background: rgb(0 0 0 / 16%)",
    "./switcher/style.css background: rgb(255 255 255 / 20%)",
    "./toast/style.css background: rgb(227 227 227 / 65%)",
    "./toast/style.css background: rgb(41 41 41 / 65%)",
  ]);
});

// The colours of macOS are other ones: its black is no ink, and its blue is none of Hako's.
test("a page takes no colour of macOS, but for the shares on glass", () => {
  const strays = all
    .filter(({ value }) => /AccentColor|-apple-system-|\bCanvas/.test(value))
    .filter(
      ({ file, value }) =>
        !/^\.\/(launcher|switcher)\//.test(file) ||
        /AccentColor|-apple-|\bCanvas/.test(value.replace(/color-mix\(in srgb, CanvasText /g, "")),
    )
    .map(({ file, property, value }) => `${file} ${property}: ${value}`);

  // Its glass lets so much through that only black and white read on it.
  expect(strays).toEqual(["./toast/style.css color: CanvasText"]);
  expect(values).not.toMatch(/AccentColor|Canvas/);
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
    // As the row of a Bot above.
    './bots/style.css .schedule > :first-child:hover, .schedule[data-menu="true"] > :first-child',
    // The launcher is gone, or shows something else, as soon as one of these is clicked.
    './launcher/emoji/style.css .launcher[data-pointer]:not([data-actions]) .emoji-cell:not([aria-selected="true"]):hover',
    './launcher/style.css .launcher[data-pointer]:not([data-actions]) .hit:not([aria-selected="true"]):hover',
    // A rule for each of the two.
    './settings/style.css .hotkey-field:hover .hotkey:enabled:not([data-choosing="true"]), .app:not([data-missing]):hover .hotkey:not([data-choosing="true"])',
    // Its menu opens on the press.
    "./settings/style.css .select select:hover",
    // A switch does not change its shade, as one of macOS does not.
    "./shared/ui/screen.css .switch, .switch:hover, .switch:active",
  ]);
});

test("each name of values.css is used, and there is no other of its kind", () => {
  const text = [values, ...Object.values(sheets), ...Object.values(scripts)].join("\n");
  const used = new Set([...text.matchAll(/var\((--[\w-]+)/g)].map(([, name]) => name));
  const kinds =
    /^--(text|lines|shadow|focus|edge-float|unread|blue|answer)-|^--(edge-float|field-edge|unread|asks|blue|lit|chosen|cannot|on-strong)$|^--(danger|fill|control|strong)(-|$)/;

  expect([...named].filter((name) => !used.has(name))).toEqual([]);
  expect([...used].filter((name) => kinds.test(name) && !named.has(name))).toEqual([]);
});

// A name with a slip in it leaves the part without its colour, and nothing says so.
test("each name a sheet uses is there", () => {
  // A page has the sheets of its folder and those in `shared/`.
  const folder = (file: string) => file.split("/").slice(1, -1)[0];
  const strays = all.flatMap(({ file, value }) => {
    const near = Object.entries({ ...sheets, ...scripts })
      .filter(([other]) => ["shared", folder(file)].includes(folder(other)))
      .map(([, text]) => text);
    const text = [values, radius, ...near].join("\n");
    const there = new Set([...text.matchAll(/(--[\w-]+)"?\]?:/g)].map(([, name]) => name));
    return [...value.matchAll(/var\((--[\w-]+)\)/g)]
      .filter(([, name]) => !there.has(name))
      .map(([, name]) => `${file} ${name}`);
  });

  expect([...new Set(strays)]).toEqual([]);
});

// So that what comes and goes does so in one way everywhere.
test("how long something moves, and its curve, are those that values.css names", () => {
  const own = /^(?!--)(animation|transition)/;
  // What always has them and no movement of its own.
  const none = /^(none|0s|both|var\(--(comes|goes)\))( !important)?$/;
  const strays = all
    .filter(({ file }) => !file.endsWith("/marks.css"))
    .filter(({ property, value }) => own.test(property) && !none.test(value))
    .filter(({ property }) => !/-(name|play-state|fill-mode)$/.test(property))
    .filter(({ value }) =>
      value
        .replace(/cubic-bezier\([^)]*\)/g, "a-curve")
        .split(", ")
        .some((one) => /\d|a-curve|ease|linear|steps/.test(one)),
    )
    .map(({ file, property, value }) => `${file} ${property}: ${value}`);

  expect(strays.sort()).toEqual([
    // How it goes down behind the box.
    "./bots/style.css transition: transform var(--comes) cubic-bezier(0.4, 0, 1, 1), visibility var(--comes)",
    // The sign of the first start, which goes a long way, and what waits for it.
    "./shared/ui/screen.css animation-duration: 0.38s",
    "./shared/ui/screen.css animation-timing-function: cubic-bezier(0.5, 0, 0.3, 1)",
    "./shared/ui/screen.css animation-timing-function: ease-in-out",
    "./shared/ui/screen.css animation: appear var(--comes) 0.08s var(--curve) both",
    "./shared/ui/screen.css animation: check var(--comes) 0.34s var(--curve) both",
    "./shared/ui/screen.css animation: grow 0.42s cubic-bezier(0.4, 0.2, 0.3, 1) both",
    "./shared/ui/screen.css animation: turn 0.42s cubic-bezier(0.35, 0.25, 0.4, 1) both",
    // What goes on for as long as it is there.
    "./shared/ui/spinner.css animation-duration: 3s",
    "./shared/ui/spinner.css animation: spins 0.9s linear infinite",
    // The lines of a translation that is still to come.
    "./translation/card/style.css animation-delay: 0.2s",
    "./translation/card/style.css animation: waits 1.2s ease-in-out infinite alternate",
    "./welcome/style.css animation: appear var(--comes) 0.08s var(--curve) both",
    "./welcome/style.css animation: blink 1.06s step-end infinite",
    // The keys go down and up.
    "./welcome/style.css animation: press var(--comes) ease-out both",
  ]);
});

/** Whether a layer has a third length, its blur, other than 0. */
function blurs(shadow: string) {
  const lengths = /(?:^|,)\s*(?:inset )?[\d.-]\S* [\d.-]\S* ([\d.]+)/g;
  return [...shadow.matchAll(lengths)].some(([, blur]) => Number(blur) > 0);
}

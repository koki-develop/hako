import { expect, test } from "vitest";

import config from "../src-tauri/tauri.conf.json";

import radii from "./shared/style/radius.css?raw";

const sheets = import.meta.glob<string>(["./**/*.css", "!./shared/style/radius.css"], {
  query: "?raw",
  import: "default",
  eager: true,
});
const scripts = import.meta.glob<string>(["./**/*.{ts,tsx}", "!./radius.spec.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** What each name of `radius.css` stands for. */
const named = new Map(
  [...radii.matchAll(/^\s*(--radius-\S+): (.+);$/gm)].map(([, name, is]) => [`var(${name})`, is]),
);

/** What a corner may be beside those names. The one of the logo has a test of its own. */
const others = ["0", "inherit", "var(--corner)"];

test("every corner in the pages is one that radius.css names", () => {
  const corners = Object.entries(sheets).flatMap(([file, sheet]) =>
    [...sheet.matchAll(/^\s*(border[\w-]*-radius|--radius-[\w-]+):([^;]+);/gm)].map(
      ([, property, value]) => ({ file, property, value: value.trim() }),
    ),
  );
  const strays = corners.filter(
    ({ property, value }) =>
      property.startsWith("--") ||
      !value.split(/[\s/]+/).every((corner) => named.has(corner) || others.includes(corner)),
  );
  const inScripts = Object.keys(scripts).filter((file) => scripts[file].includes("borderRadius"));

  expect(corners.length).toBeGreaterThan(0);
  expect(strays).toEqual([]);
  expect(inScripts).toEqual([]);
});

test("only the mark and the large keys have the corner of the logo", () => {
  const withLogo = Object.values(sheets).flatMap((sheet) =>
    [...sheet.matchAll(/([^{}*/]+)\{[^{}]*border-radius: var\(--corner\);/g)].map(([, rule]) =>
      rule.trim(),
    ),
  );

  expect(withLogo.sort()).toEqual([".cap,\n.hole", ".turning"]);
});

// Rust draws the glass, with the corners of tauri.conf.json, and the page is cut to the same ones.
test("the glass of a window has the corners of its page", () => {
  const glass = config.app.windows.filter(
    ({ windowEffects }) => windowEffects?.radius !== undefined,
  );
  const corners = glass.map(({ label, height, windowEffects }) => {
    const pill = windowEffects?.radius === height / 2;
    return [label, pill ? "var(--radius-pill)" : cornerOf(windowEffects?.radius)];
  });

  expect(corners).toEqual([
    ["launcher", "var(--radius-window)"],
    ["switcher", "var(--radius-window)"],
    ["over", "var(--radius-window)"],
    ["toast", "var(--radius-pill)"],
  ]);
  expect(sheets["./launcher/style.css"]).toContain("border-radius: var(--radius-window);");
  expect(sheets["./switcher/style.css"]).toContain("border-radius: var(--radius-window);");
  expect(sheets["./launcher/clipboard/style.css"]).toContain(
    "border-radius: var(--radius-window);",
  );
  expect(sheets["./toast/style.css"]).toContain("border-radius: var(--radius-pill);");
});

function cornerOf(radius: number | undefined) {
  return [...named].find(([, is]) => is === `${radius}px`)?.[0];
}

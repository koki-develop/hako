import { expect, test } from "vitest";

import config from "../src-tauri/tauri.conf.json";

import radii from "./radius.css?raw";

const sheets = import.meta.glob<string>(["./**/*.css", "!./radius.css"], {
  query: "?raw",
  import: "default",
  eager: true,
});
const pages = import.meta.glob<string>("./**/*.tsx", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** What each name of `radius.css` stands for. */
const named = new Map(
  [...radii.matchAll(/^\s*(--radius-\S+): (.+);$/gm)].map(([, name, is]) => [`var(${name})`, is]),
);

/** The corner of the logo is a measure of its drawing, and only for what is part of that. */
const withLogo = ["./screen.css", "./welcome/style.css"];

function isNamed(corner: string, file: string) {
  return (
    named.has(corner) ||
    ["0", "inherit"].includes(corner) ||
    (corner === "var(--corner)" && withLogo.includes(file))
  );
}

test("every corner in the pages is one that radius.css names", () => {
  const corners = Object.entries(sheets).flatMap(([file, sheet]) =>
    [...sheet.matchAll(/^\s*(border[\w-]*-radius|--radius-[\w-]+):([^;]+);/gm)].map(
      ([, property, value]) => ({ file, property, value: value.trim() }),
    ),
  );
  const strays = corners.filter(
    ({ file, property, value }) =>
      property.startsWith("--") || !value.split(/[\s/]+/).every((corner) => isNamed(corner, file)),
  );
  const inPages = Object.keys(pages).filter((file) => pages[file].includes("borderRadius"));

  expect(corners.length).toBeGreaterThan(0);
  expect(strays).toEqual([]);
  expect(inPages).toEqual([]);
});

// Rust draws the glass, with the corners of tauri.conf.json, and the page is cut to the same ones.
test("the glass of a window has the corners of its page", () => {
  const glass = config.app.windows.filter(({ decorations }) => decorations === false);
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

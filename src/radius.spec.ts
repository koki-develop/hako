import { expect, test } from "vitest";

import config from "../src-tauri/tauri.conf.json";

import radii from "./radius.css?raw";

const sheets = import.meta.glob<string>("./**/*.css", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** The names of `radius.css` with what they stand for. */
const named = new Map(
  [...radii.matchAll(/^\s*(--radius-\S+): (.+);$/gm)].map(([, name, is]) => [name, is]),
);

/** What an edge may say beside those names: that of the logo is in `screen.css`. */
const others = ["0", "inherit", "var(--corner)"];

test("every corner in the pages is one that radius.css names", () => {
  const corners = Object.entries(sheets).flatMap(([file, sheet]) =>
    [...sheet.matchAll(/^\s*border[\w-]*-radius:([^;]+);/gm)].map(([, value]) => ({
      file,
      value: value.trim(),
    })),
  );
  const strays = corners.filter(({ value }) =>
    value
      .split(/[\s/]+/)
      .some((one) => !others.includes(one) && !named.has(one.slice("var(".length, -1))),
  );

  expect(corners.length).toBeGreaterThan(0);
  expect(strays).toEqual([]);
});

test("the glass of a window has the corners of its page", () => {
  const glass = config.app.windows.filter((window) => window.windowEffects?.radius !== undefined);

  expect(glass.map(({ label, windowEffects }) => [label, `${windowEffects!.radius}px`])).toEqual(
    glass.map(({ label, height }) =>
      // The notice of a copy is a pill, so its glass is round to half its height.
      [label, label === "toast" ? `${height / 2}px` : named.get("--radius-window")],
    ),
  );
});

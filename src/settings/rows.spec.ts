import { expect, test } from "vitest";

import { inPlace } from "./rows";

// A row for each app, written as its name and its hotkey.
function rows(...apps: string[]) {
  return apps.map((app) => {
    const [id, hotkey = null] = app.split(" ");
    return { id, hotkey };
  });
}

test("leaves a row where it is when its app gets a hotkey", () => {
  const shown = rows("Slack ⌥S", "Safari", "Zoom");

  expect(inPlace(shown, rows("Slack ⌥S", "Zoom ⌥Z", "Safari"))).toEqual(
    rows("Slack ⌥S", "Safari", "Zoom ⌥Z"),
  );
});

test("leaves both rows where they are when an app takes the hotkey of another", () => {
  const shown = rows("Slack ⌥S", "Safari", "Zoom");

  expect(inPlace(shown, rows("Zoom ⌥S", "Safari", "Slack"))).toEqual(
    rows("Slack", "Safari", "Zoom ⌥S"),
  );
});

test("puts an app installed meanwhile at the end", () => {
  const shown = rows("Slack ⌥S", "Zoom");

  expect(inPlace(shown, rows("Slack ⌥S", "Notes", "Mail", "Zoom"))).toEqual(
    rows("Slack ⌥S", "Zoom", "Notes", "Mail"),
  );
});

test("takes away the row of an app that is gone, and leaves the others in order", () => {
  const shown = rows("Zoom", "Slack ⌥S", "Safari");

  expect(inPlace(shown, rows("Safari", "Zoom"))).toEqual(rows("Zoom", "Safari"));
});

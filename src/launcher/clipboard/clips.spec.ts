import { expect, test } from "vitest";

import type { Clips } from "../backend";
import { moved, ROW_HEIGHT, scrolled } from "../list";
import { answered, fresh, type Listed, selectedClip } from "./clips";

function found(...ids: number[]): Clips {
  const clips = ids.map((id) => ({ id, copiedAt: id, kind: "text" as const, line: `${id}` }));
  return { state: "read", clips, total: ids.length };
}

function select(listed: Listed, step: number): Listed {
  return { ...listed, view: moved(listed.view, step) };
}

// 20 to 1.
const many = Array.from({ length: 20 }, (_, index) => 20 - index);

test("starts on the latest", () => {
  expect(selectedClip(fresh("", found(3, 2, 1)))?.id).toBe(3);
});

test("stays on the first row's clip when something is copied", () => {
  const listed = answered(fresh("", found(3, 2, 1)), "", found(4, 3, 2, 1));

  expect(selectedClip(listed)?.id).toBe(3);
  expect(listed.view.selected).toBe(1);
});

test("starts over when what was copied before a time is the latest", () => {
  const listed = fresh("", found(3, 2, 1));

  expect(selectedClip(answered(listed, "", found(5, 3, 2, 1), 5))?.id).toBe(5);
  expect(selectedClip(answered(listed, "", found(6, 3, 2, 1), 5))?.id).toBe(3);
  expect(selectedClip(answered(listed, "", found(), 5))).toBeUndefined();
});

test("keeps the selected clip in sight when rows come in above it", () => {
  const last = select(fresh("", found(...many)), 7);

  const listed = answered(last, "", found(22, 21, ...many));

  expect(selectedClip(listed)?.id).toBe(13);
  expect(listed.view.top).toBe(2 * ROW_HEIGHT);
  expect(listed.view.placed.top).toBe(2 * ROW_HEIGHT);
});

test("leaves the list where a scroll by hand put it, with the selected clip out of sight", () => {
  const listed = fresh("", found(...many));
  const away = { ...listed, view: scrolled(listed.view, 400) };

  expect(answered(away, "", found(21, ...many)).view.top).toBe(400);
});

test("selects what took the place of the selected clip once it is gone", () => {
  const listed = select(fresh("", found(3, 2, 1)), 1);

  expect(selectedClip(answered(listed, "", found(3, 1)))?.id).toBe(1);
});

test("selects the last clip once the last one is gone", () => {
  const listed = select(fresh("", found(3, 2, 1)), 2);

  expect(selectedClip(answered(listed, "", found(3, 2)))?.id).toBe(2);
  expect(selectedClip(answered(listed, "", found()))).toBeUndefined();
});

test("starts over when the text is new", () => {
  const listed = select(fresh("", found(3, 2, 1)), 2);

  expect(selectedClip(answered(listed, "a", found(2, 1)))?.id).toBe(2);
});

test("lists nothing until the history is read, then starts on the latest", () => {
  const reading = fresh("", { state: "reading" });

  expect(selectedClip(reading)).toBeUndefined();
  expect(selectedClip(answered(reading, "", found(2, 1)))?.id).toBe(2);
});

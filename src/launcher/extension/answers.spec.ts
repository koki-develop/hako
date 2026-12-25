import { expect, test } from "vitest";

import type { Came } from "../backend";
import { answered, fresh, saidOf, selectedRow } from "./answers";

function list(...titles: string[]): Came {
  const rows = titles.map((title) => ({ title, subtitle: null, detail: null, actions: [] }));
  return { came: "screen", screen: { type: "list", rows } };
}

test("starts over with each answer", () => {
  const before = fresh(list("a", "b"));
  const moved = { ...before, view: { ...before.view, selected: 1 } };
  expect(selectedRow(moved)?.title).toBe("b");

  const after = answered(moved, list("c", "d"), false);
  expect(selectedRow(after)?.title).toBe("c");
  expect(after.number).toBe(before.number + 1);
});

test("has no row before an answer comes, and without a list", () => {
  expect(selectedRow(fresh(undefined))).toBeUndefined();
  expect(selectedRow(answered(fresh(list("a")), { came: "nothing" }, false))).toBeUndefined();
});

test.each<[Came | undefined, string | undefined]>([
  [undefined, undefined],
  [list("a"), undefined],
  [list(), "見つかりません"],
  [{ came: "nothing" }, undefined],
  [{ came: "failed", said: "npm につながりません" }, "npm につながりません"],
  [{ came: "failed", said: null }, "エラーが発生しました"],
  [{ came: "timedOut" }, "タイムアウトしました"],
])("says of %j: %s", (came, said) => {
  expect(saidOf(fresh(came))).toBe(said);
});

test("does not say that a text being composed finds nothing", () => {
  expect(saidOf(answered(fresh(undefined), list(), true))).toBeUndefined();
  expect(saidOf(answered(fresh(undefined), { came: "timedOut" }, true))).toBe(
    "タイムアウトしました",
  );
});

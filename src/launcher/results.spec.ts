import { expect, test } from "vitest";

import type { Answer } from "./backend";
import { answered, findsNothing, fresh, type Results, seen, selectedEntry } from "./results";

// Items called 1 to `count`.
function items(count: number): Answer {
  const hits = Array.from({ length: count }, (_, index) => {
    const name = String(index + 1);
    return {
      id: `app:${name}`,
      name,
      icon: "",
      place: null,
      inside: false,
      lacksPermission: false,
      opens: true,
      hasActions: true,
      hotkey: null,
    };
  });
  return { hits, complete: true, calculation: { state: "other" } };
}

// Items called 1 to `count`, found by a calculation that comes to `shown`.
function calculated(count: number, shown: string): Answer {
  return { ...items(count), calculation: { state: "answer", shown, copied: shown } };
}

function without(answer: Answer, name: string): Answer {
  return { ...answer, hits: answer.hits.filter((hit) => hit.name !== name) };
}

// What the selected row shows.
function selected(results: Results): string | undefined {
  const entry = selectedEntry(results);
  return entry?.kind === "item" ? entry.hit.name : entry?.shown;
}

// The list of `answer` with its selection moved down `steps` rows.
function movedDown(answer: Answer, steps: number): Results {
  let results = fresh("a", answer);
  for (let i = 0; i < steps; i++) results = seen(results, results.view.top, 1);
  return results;
}

test("lists an answer from the top, with its first item selected", () => {
  const results = fresh("a", items(30));

  expect(results).toMatchObject({ query: "a", complete: true, view: { selected: 0, top: 0 } });
  expect(selected(results)).toBe("1");
});

test("selects nothing when nothing is listed", () => {
  expect(selected(fresh("a", items(0)))).toBeUndefined();
});

test("finds nothing only when something is typed and no item is listed", () => {
  expect(findsNothing(fresh("a", items(0)))).toBe(true);
  expect(findsNothing(fresh("a", items(1)))).toBe(false);
  expect(findsNothing(fresh("", items(0)))).toBe(false);
  expect(findsNothing(fresh("a", { ...items(0), complete: false }))).toBe(false);
});

test("does not find nothing while a calculation is typed", () => {
  const answer = items(0);

  expect(findsNothing(fresh("1", { ...answer, calculation: { state: "unfinished" } }))).toBe(false);
  expect(findsNothing(fresh("1+2", calculated(0, "3")))).toBe(false);
});

test("lists what a calculation comes to above the items, and selects it", () => {
  const results = fresh("1+2", calculated(2, "3"));

  expect(results.view.count).toBe(3);
  expect(selected(results)).toBe("3");
  expect(selected(seen(results, 0, 1))).toBe("1");
});

test("keeps the selected item below what a calculation comes to", () => {
  const current = seen(fresh("1+2", calculated(3, "3")), 0, 2);
  expect(selected(current)).toBe("2");

  const results = answered(current, "1+2", without(calculated(3, "3"), "1"));

  expect(selected(results)).toBe("2");
  expect(results.view.selected).toBe(1);
});

test("tells the answers of two calculations apart, and not the same one twice", () => {
  const id = (shown: string) => selectedEntry(fresh("a", calculated(0, shown)))?.id;

  expect(id("3")).not.toBe(id("31"));
  expect(id("3")).toBe(id("3"));
});

test("keeps the selected item, wherever it is in the new answer to the same search", () => {
  const current = movedDown(items(30), 12);

  const results = answered(current, "a", without(items(30), "2"));

  expect(selected(results)).toBe("13");
  expect(results.view).toMatchObject({ selected: 11, top: current.view.top });
  expect(results.view.placed).toBe(current.view.placed);
});

test("starts over when the selected item is gone", () => {
  const scrolledToo = seen(movedDown(items(30), 12), 400);

  for (const current of [movedDown(items(30), 12), scrolledToo]) {
    const results = answered(current, "a", without(items(30), "13"));

    expect(selected(results)).toBe("1");
    expect(results.view).toMatchObject({ top: 0, placed: { top: 0 } });
  }
});

test("starts over for another search, whatever was selected or scrolled to", () => {
  const current = seen(movedDown(items(30), 12), 400);

  expect(answered(current, "b", items(30))).toEqual(fresh("b", items(30)));
});

test("stays on a first item that was picked, unless the text is new", () => {
  const current = { ...fresh("a", items(3)), picked: true };
  const reordered = { ...items(3), hits: [...items(3).hits].reverse() };

  expect(selected(answered(current, "a", reordered))).toBe("1");
  expect(selected(answered(current, "b", reordered))).toBe("3");
});

test("stays at the top, with its first item selected, when nobody touched the list", () => {
  const results = answered(fresh("a", items(30)), "a", without(items(30), "1"));

  expect(results).toEqual(fresh("a", without(items(30), "1")));
});

test("keeps the place of a list only scrolled by hand, and selects its first item", () => {
  const current = seen(fresh("a", items(30)), 400);

  const results = answered(current, "a", without(items(30), "1"));

  expect(selected(results)).toBe("2");
  expect(results.view.top).toBe(400);
  expect(results.view.placed).toBe(current.view.placed);
});

test("takes whether every kind of item is listed from the latest answer", () => {
  const current = seen(fresh("a", { ...items(30), complete: false }), 400);

  expect(answered(current, "a", items(30)).complete).toBe(true);
});

test("changes nothing when the list is where it was", () => {
  const current = seen(fresh("a", items(30)), 400);

  expect(seen(current, 400)).toBe(current);
});

test("follows a scroll by hand before it moves the selection", () => {
  const results = seen(fresh("a", items(30)), 400, 1);

  // The second row is above the window, so the list goes up to it.
  expect(results.view).toMatchObject({ selected: 1, top: 40, placed: { top: 40 } });
});
